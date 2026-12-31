//! What keys mean: movement, typed letters and shortcuts.

use kroma_core::input::{Event, Held, Key, Modifiers, Shortcut};
use kroma_core::keys::Keys;
use winit::event::{ElementState, Ime, KeyEvent};
use winit::keyboard::{Key as WindowKey, KeyCode, ModifiersState, NamedKey, PhysicalKey};

/// What a key asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Asked {
    /// Something the elements can do by themselves.
    Events(Vec<Event>),
    /// The text on the clipboard.
    Paste,
}

pub(crate) fn held(modifiers: ModifiersState) -> Held {
    Held {
        shift: modifiers.shift_key(),
        word: if cfg!(target_vendor = "apple") {
            modifiers.alt_key()
        } else {
            modifiers.control_key()
        },
    }
}

/// The same keys for an app that gives them a meaning of its own.
pub(crate) fn modifiers(held: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::NONE;
    modifiers.command = is_command(held);
    modifiers.shift = held.shift_key();
    // The right Alt key of many keyboards comes as Ctrl and Alt together, and types letters.
    modifiers.alt = held.alt_key() && (cfg!(target_vendor = "apple") || !held.control_key());
    modifiers
}

pub(crate) fn translate(event: &KeyEvent, modifiers: ModifiersState, repeats_enter: bool) -> Asked {
    let down = event.state == ElementState::Pressed;
    if is_command(modifiers) {
        match letter(event).filter(|_| down) {
            Some('v') => return Asked::Paste,
            Some(letter) => {
                let shortcut = Shortcut::for_letter(letter, modifiers.shift_key());
                return Asked::Events(shortcut.map(Event::Shortcut).into_iter().collect());
            }
            None => {}
        }
    }
    let key = named(event, modifiers, repeats_enter).map(|key| Event::Key {
        key,
        down,
        held: held(modifiers),
    });
    let typed = typed(event, modifiers).filter(|_| down);
    Asked::Events(key.into_iter().chain(typed).collect())
}

/// The keys as a shortcut of the app would name them.
pub(crate) fn shortcut(event: &KeyEvent, modifiers: ModifiersState) -> Option<Event> {
    let keys = keys(event, modifiers)?;
    Some(if event.repeat {
        Event::KeysAgain(keys)
    } else {
        Event::Keys(keys)
    })
}

fn keys(event: &KeyEvent, modifiers: ModifiersState) -> Option<Keys> {
    if event.state != ElementState::Pressed {
        return None;
    }
    let command = is_command(modifiers);
    let key = match &event.logical_key {
        WindowKey::Character(sign) if &**sign == "+" => "plus".into(),
        WindowKey::Character(sign) => letter(event).filter(|_| command).map_or_else(
            || sign.to_lowercase().into(),
            |letter| letter.to_string().into(),
        ),
        WindowKey::Named(name) => shortcut_name(*name)?.into(),
        _ => return None,
    };
    Some(Keys {
        command,
        shift: modifiers.shift_key(),
        // With Ctrl, the right Alt key writes extra letters.
        alt: modifiers.alt_key() && !modifiers.control_key(),
        key,
    })
}

fn shortcut_name(name: NamedKey) -> Option<&'static str> {
    Some(match name {
        NamedKey::Enter => "enter",
        NamedKey::Space => "space",
        NamedKey::Tab => "tab",
        NamedKey::Escape => "escape",
        NamedKey::Backspace => "backspace",
        NamedKey::Delete => "delete",
        NamedKey::Insert => "insert",
        NamedKey::ArrowLeft => "left",
        NamedKey::ArrowRight => "right",
        NamedKey::ArrowUp => "up",
        NamedKey::ArrowDown => "down",
        NamedKey::Home => "home",
        NamedKey::End => "end",
        NamedKey::PageUp => "pageup",
        NamedKey::PageDown => "pagedown",
        NamedKey::F1 => "f1",
        NamedKey::F2 => "f2",
        NamedKey::F3 => "f3",
        NamedKey::F4 => "f4",
        NamedKey::F5 => "f5",
        NamedKey::F6 => "f6",
        NamedKey::F7 => "f7",
        NamedKey::F8 => "f8",
        NamedKey::F9 => "f9",
        NamedKey::F10 => "f10",
        NamedKey::F11 => "f11",
        NamedKey::F12 => "f12",
        _ => return None,
    })
}

/// Whether the key was let go that opens the menu of what has the keyboard.
pub(crate) fn asks_for_menu(event: &KeyEvent, modifiers: ModifiersState) -> bool {
    let released = event.state == ElementState::Released;
    match event.logical_key {
        WindowKey::Named(NamedKey::ContextMenu) => released,
        WindowKey::Named(NamedKey::F10) => released && modifiers.shift_key(),
        _ => false,
    }
}

/// Letters that take several keys, as in Chinese, or an accent before its letter.
pub(crate) fn translate_composed(ime: &Ime) -> Option<Event> {
    match ime {
        Ime::Preedit(text, caret) => Some(Event::Composing(
            text.as_str().into(),
            caret.map(|(_, end)| end),
        )),
        Ime::Commit(text) => Some(Event::Typed(text.as_str().into())),
        Ime::Disabled => Some(Event::Composing("".into(), None)),
        Ime::Enabled => None,
    }
}

/// Whether the key that makes shortcuts is held. The right Alt key of many keyboards types extra
/// letters, and Windows reports it as Ctrl and Alt together.
fn is_command(modifiers: ModifiersState) -> bool {
    if cfg!(target_vendor = "apple") {
        modifiers.super_key()
    } else {
        modifiers.control_key() && !modifiers.alt_key()
    }
}

/// The Latin letter of a key. On a keyboard for another script, its place decides.
fn letter(event: &KeyEvent) -> Option<char> {
    if let WindowKey::Character(typed) = &event.logical_key
        && let Some(letter) = typed.chars().next().filter(char::is_ascii_alphabetic)
    {
        return Some(letter.to_ascii_lowercase());
    }
    match event.physical_key {
        PhysicalKey::Code(KeyCode::KeyA) => Some('a'),
        PhysicalKey::Code(KeyCode::KeyB) => Some('b'),
        PhysicalKey::Code(KeyCode::KeyC) => Some('c'),
        PhysicalKey::Code(KeyCode::KeyD) => Some('d'),
        PhysicalKey::Code(KeyCode::KeyE) => Some('e'),
        PhysicalKey::Code(KeyCode::KeyF) => Some('f'),
        PhysicalKey::Code(KeyCode::KeyG) => Some('g'),
        PhysicalKey::Code(KeyCode::KeyH) => Some('h'),
        PhysicalKey::Code(KeyCode::KeyI) => Some('i'),
        PhysicalKey::Code(KeyCode::KeyJ) => Some('j'),
        PhysicalKey::Code(KeyCode::KeyK) => Some('k'),
        PhysicalKey::Code(KeyCode::KeyL) => Some('l'),
        PhysicalKey::Code(KeyCode::KeyM) => Some('m'),
        PhysicalKey::Code(KeyCode::KeyN) => Some('n'),
        PhysicalKey::Code(KeyCode::KeyO) => Some('o'),
        PhysicalKey::Code(KeyCode::KeyP) => Some('p'),
        PhysicalKey::Code(KeyCode::KeyQ) => Some('q'),
        PhysicalKey::Code(KeyCode::KeyR) => Some('r'),
        PhysicalKey::Code(KeyCode::KeyS) => Some('s'),
        PhysicalKey::Code(KeyCode::KeyT) => Some('t'),
        PhysicalKey::Code(KeyCode::KeyU) => Some('u'),
        PhysicalKey::Code(KeyCode::KeyV) => Some('v'),
        PhysicalKey::Code(KeyCode::KeyW) => Some('w'),
        PhysicalKey::Code(KeyCode::KeyX) => Some('x'),
        PhysicalKey::Code(KeyCode::KeyY) => Some('y'),
        PhysicalKey::Code(KeyCode::KeyZ) => Some('z'),
        _ => None,
    }
}

fn named(event: &KeyEvent, modifiers: ModifiersState, repeats_enter: bool) -> Option<Key> {
    let name = match &event.logical_key {
        WindowKey::Named(name) => name,
        // The iPhone's keyboard has no keys, only text, and Enter is a line break in it.
        WindowKey::Character(text) if text == "\n" => &NamedKey::Enter,
        _ => return None,
    };
    // Macs have no Home and End keys on most keyboards.
    let to_edge = cfg!(target_vendor = "apple") && modifiers.super_key();
    let key = match name {
        NamedKey::ArrowLeft if to_edge => Key::Home,
        NamedKey::ArrowRight if to_edge => Key::End,
        NamedKey::Tab => Key::Tab,
        NamedKey::Enter => Key::Enter,
        NamedKey::Space => Key::Space,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::Escape => Key::Escape,
        _ => return None,
    };
    // A held Enter would click a button many times a second. Held arrows should keep going.
    let is_once = key == Key::Space || (key == Key::Enter && !repeats_enter);
    (!event.repeat || !is_once).then_some(key)
}

fn typed(event: &KeyEvent, modifiers: ModifiersState) -> Option<Event> {
    let commands = is_command(modifiers)
        || (modifiers.alt_key() && !modifiers.control_key() && !cfg!(target_vendor = "apple"));
    if commands {
        return None;
    }
    // Phones don't always say what a key types.
    let text = event.text.as_ref().or(match &event.logical_key {
        WindowKey::Character(letters) => Some(letters),
        _ => None,
    })?;
    // Enter, Tab and Backspace also come with a sign, but not one to write down.
    let visible = !text.is_empty() && !text.contains(char::is_control);
    visible.then(|| Event::Typed(text.as_str().into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_alt_key_types_letters_instead_of_giving_commands() {
        let both = ModifiersState::CONTROL | ModifiersState::ALT;
        assert!(!is_command(both));
        assert_eq!(modifiers(both).alt, cfg!(target_vendor = "apple"));
    }

    #[test]
    fn composed_letters_arrive_in_two_steps() {
        let composing = translate_composed(&Ime::Preedit("ni".to_owned(), Some((1, 2))));
        assert_eq!(composing, Some(Event::Composing("ni".into(), Some(2))));
        let done = translate_composed(&Ime::Commit("你".to_owned()));
        assert_eq!(done, Some(Event::Typed("你".into())));
    }
}
