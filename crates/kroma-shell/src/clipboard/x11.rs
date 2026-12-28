//! The clipboard of X11. There, copied text stays with the program it came from, which hands it to
//! every program that asks. So a thread waits for those questions while the window sleeps.

use std::error::Error;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt, CreateWindowAux, EventMask, PropMode, Property,
    SelectionNotifyEvent, SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

/// How long another program may take to hand over what it holds.
const PATIENCE: Duration = Duration::from_millis(500);
/// Bytes that a request needs besides the text in it.
const REQUEST_HEAD: usize = 64;
/// The most text that is asked for at once, in units of four bytes.
const MOST_UNITS: u32 = u32::MAX / 4;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        UTF8_STRING,
        TARGETS,
        INCR,
        KROMA_PASTE,
        PNG: b"image/png",
        JPEG: b"image/jpeg",
    }
}

/// What the window and the thread share.
struct Shared {
    connection: RustConnection,
    /// An invisible window that stands for this program.
    window: Window,
    atoms: Atoms,
    /// The text this program copied, as long as nobody copied anything after it.
    own: Mutex<Option<String>>,
}

pub(super) struct X11 {
    shared: Arc<Shared>,
    pasted: Receiver<Option<Vec<u8>>>,
}

impl X11 {
    pub fn connect() -> Result<Self, Box<dyn Error>> {
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let window = connection.generate_id()?;
        let events = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        connection.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &events,
        )?;
        let atoms = Atoms::new(&connection)?.reply()?;
        let shared = Arc::new(Shared {
            connection,
            window,
            atoms,
            own: Mutex::new(None),
        });
        let (sender, pasted) = channel();
        let served = shared.clone();
        thread::Builder::new()
            .name("clipboard".to_owned())
            .spawn(move || served.serve(&sender))?;
        Ok(Self { shared, pasted })
    }

    pub fn write(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        let Shared {
            connection,
            window,
            atoms,
            own,
        } = &*self.shared;
        *own.lock().unwrap_or_else(PoisonError::into_inner) = Some(text.to_owned());
        connection.set_selection_owner(*window, atoms.CLIPBOARD, CURRENT_TIME)?;
        connection.flush()?;
        Ok(())
    }

    pub fn read(&mut self) -> Option<String> {
        if let Some(own) = &*self.shared.own() {
            return Some(own.clone());
        }
        let bytes = self.ask(self.shared.atoms.UTF8_STRING)?;
        String::from_utf8(bytes).ok()
    }

    /// The bytes of a picture's file.
    pub fn read_image(&mut self) -> Option<Vec<u8>> {
        if self.shared.own().is_some() {
            return None;
        }
        let atoms = self.shared.atoms;
        self.ask(atoms.PNG).or_else(|| self.ask(atoms.JPEG))
    }

    /// Asks the program that has the clipboard for one kind of what it holds.
    fn ask(&mut self, kind: Atom) -> Option<Vec<u8>> {
        // An answer that came too late belongs to a question from before.
        while self.pasted.try_recv().is_ok() {}
        self.shared.ask(kind).ok()?;
        self.pasted.recv_timeout(PATIENCE).ok().flatten()
    }
}

impl Shared {
    fn own(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.own.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ask(&self, kind: Atom) -> Result<(), Box<dyn Error>> {
        self.connection.convert_selection(
            self.window,
            self.atoms.CLIPBOARD,
            kind,
            self.atoms.KROMA_PASTE,
            CURRENT_TIME,
        )?;
        self.connection.flush()?;
        Ok(())
    }

    /// Answers other programs, and passes on their answers, until the connection ends.
    fn serve(&self, pasted: &Sender<Option<Vec<u8>>>) {
        // Something long arrives piece by piece.
        let mut pieces: Option<Vec<u8>> = None;
        while let Ok(event) = self.connection.wait_for_event() {
            let done = match event {
                Event::SelectionRequest(request) => {
                    // The other program may be gone by now, which is no reason to stop.
                    let _ = self.answer(&request);
                    None
                }
                Event::SelectionClear(_) => {
                    *self.own() = None;
                    None
                }
                Event::SelectionNotify(notice) if notice.property == NONE => Some(None),
                Event::SelectionNotify(_) => match self.take() {
                    Some((kind, _)) if kind == self.atoms.INCR => {
                        pieces = Some(Vec::new());
                        None
                    }
                    found => Some(found.map(|(_, bytes)| bytes)),
                },
                Event::PropertyNotify(change)
                    if change.atom == self.atoms.KROMA_PASTE
                        && change.state == Property::NEW_VALUE
                        && pieces.is_some() =>
                {
                    match (self.take(), &mut pieces) {
                        (Some((_, piece)), Some(whole)) if !piece.is_empty() => {
                            whole.extend(piece);
                            None
                        }
                        // An empty piece is the last one.
                        _ => Some(pieces.take()),
                    }
                }
                _ => None,
            };
            if let Some(bytes) = done
                && pasted.send(bytes).is_err()
            {
                return;
            }
        }
    }

    /// Takes what another program left for this one, which also asks for the next piece.
    fn take(&self) -> Option<(Atom, Vec<u8>)> {
        let property = self.atoms.KROMA_PASTE;
        let asked =
            self.connection
                .get_property(true, self.window, property, AtomEnum::ANY, 0, MOST_UNITS);
        let reply = asked.ok()?.reply().ok()?;
        Some((reply.type_, reply.value))
    }

    fn answer(&self, request: &SelectionRequestEvent) -> Result<(), Box<dyn Error>> {
        let Self {
            connection, atoms, ..
        } = self;
        // Very old programs leave the place to put the text open.
        let property = if request.property == NONE {
            request.target
        } else {
            request.property
        };
        let window = request.requestor;
        let own = self.own();
        let given = match &*own {
            Some(_) if request.target == atoms.TARGETS => {
                let kinds = [atoms.TARGETS, atoms.UTF8_STRING];
                connection.change_property32(
                    PropMode::REPLACE,
                    window,
                    property,
                    AtomEnum::ATOM,
                    &kinds,
                )?;
                true
            }
            Some(text)
                if request.target == atoms.UTF8_STRING
                    && text.len() + REQUEST_HEAD <= connection.maximum_request_bytes() =>
            {
                connection.change_property8(
                    PropMode::REPLACE,
                    window,
                    property,
                    atoms.UTF8_STRING,
                    text.as_bytes(),
                )?;
                true
            }
            _ => false,
        };
        let notice = SelectionNotifyEvent {
            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: window,
            selection: request.selection,
            target: request.target,
            property: if given { property } else { NONE },
        };
        connection.send_event(false, window, EventMask::NO_EVENT, notice)?;
        connection.flush()?;
        Ok(())
    }
}
