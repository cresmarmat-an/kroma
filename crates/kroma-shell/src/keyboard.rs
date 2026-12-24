//! What keys mean: movement, typed letters and shortcuts.

use kroma_core::input::{Event, Held, Key, Shortcut};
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

pub(crate) fn translate(event: &KeyEvent, modifiers: ModifiersState) -> Asked {
    let down = event.state == ElementState::Pressed;
    if is_command(modifiers) {
        match letter(event).filter(|_| down) {
            Some('v') => return Asked::Paste,
            Some(letter) => {
                let shortcut = shortcut(letter, modifiers.shift_key());
                return Asked::Events(shortcut.map(Event::Shortcut).into_iter().collect());
            }
            None => {}
        }
    }
    let key = named(event, modifiers).map(|key| Event::Key {
        key,
        down,
        held: held(modifiers),
    });
    let typed = typed(event, modifiers).filter(|_| down);
    Asked::Events(key.into_iter().chain(typed).collect())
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
        PhysicalKey::Code(KeyCode::KeyC) => Some('c'),
        PhysicalKey::Code(KeyCode::KeyV) => Some('v'),
        PhysicalKey::Code(KeyCode::KeyX) => Some('x'),
        PhysicalKey::Code(KeyCode::KeyY) => Some('y'),
        PhysicalKey::Code(KeyCode::KeyZ) => Some('z'),
        _ => None,
    }
}

fn shortcut(letter: char, shift: bool) -> Option<Shortcut> {
    match (letter, shift) {
        ('a', _) => Some(Shortcut::SelectAll),
        ('c', _) => Some(Shortcut::Copy),
        ('x', _) => Some(Shortcut::Cut),
        ('z', false) => Some(Shortcut::Undo),
        ('z', true) | ('y', _) => Some(Shortcut::Redo),
        _ => None,
    }
}

fn named(event: &KeyEvent, modifiers: ModifiersState) -> Option<Key> {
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
        _ => return None,
    };
    // A held Enter would click a button many times a second. Held arrows should keep going.
    let clicks = matches!(key, Key::Enter | Key::Space);
    (!event.repeat || !clicks).then_some(key)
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
    fn shift_turns_undo_into_redo() {
        assert_eq!(shortcut('z', false), Some(Shortcut::Undo));
        assert_eq!(shortcut('z', true), Some(Shortcut::Redo));
        assert_eq!(shortcut('b', false), None);
    }

    #[test]
    fn the_right_alt_key_types_letters_instead_of_giving_commands() {
        let both = ModifiersState::CONTROL | ModifiersState::ALT;
        assert!(!is_command(both));
    }

    #[test]
    fn composed_letters_arrive_in_two_steps() {
        let composing = translate_composed(&Ime::Preedit("ni".to_owned(), Some((1, 2))));
        assert_eq!(composing, Some(Event::Composing("ni".into(), Some(2))));
        let done = translate_composed(&Ime::Commit("你".to_owned()));
        assert_eq!(done, Some(Event::Typed("你".into())));
    }
}
