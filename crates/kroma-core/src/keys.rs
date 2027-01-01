//! Key combinations that an app gives a meaning, such as Ctrl+S.

use std::fmt;
use std::rc::Rc;
use std::str::FromStr;

/// A key, and what is held with it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Keys {
    /// Ctrl, or Command on a Mac.
    pub command: bool,
    /// Shift.
    pub shift: bool,
    /// Alt, or Option on a Mac.
    pub alt: bool,
    /// The key itself in small letters: `"s"`, `"f5"`, `"delete"`.
    pub key: Rc<str>,
}

/// Why some words name no key combination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownKeys(String);

impl fmt::Display for UnknownKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(
            formatter,
            "\"{}\" is no key combination. Write it like Ctrl+Shift+S, F5 or Delete",
            self.0
        )
    }
}

impl std::error::Error for UnknownKeys {}

/// Every key that has a name instead of a sign, apart from F1 to F24.
pub const NAMED: [&str; 16] = [
    "enter",
    "space",
    "tab",
    "escape",
    "backspace",
    "delete",
    "insert",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
    "plus",
];
const MOST_FUNCTION_KEYS: u32 = 24;

impl FromStr for Keys {
    type Err = UnknownKeys;

    fn from_str(words: &str) -> Result<Self, UnknownKeys> {
        let unknown = || UnknownKeys(words.to_owned());
        let mut keys = Self {
            command: false,
            shift: false,
            alt: false,
            key: Rc::default(),
        };
        let small = words.trim().to_lowercase();
        let mut parts = small.split('+').map(str::trim).peekable();
        while let Some(part) = parts.next() {
            let held = match part {
                "ctrl" | "cmd" | "command" => &mut keys.command,
                "shift" => &mut keys.shift,
                "alt" | "option" => &mut keys.alt,
                key if parts.peek().is_none() && is_key(key) => {
                    keys.key = key.into();
                    return Ok(keys);
                }
                _ => return Err(unknown()),
            };
            if std::mem::replace(held, true) {
                return Err(unknown());
            }
        }
        Err(unknown())
    }
}

fn is_key(key: &str) -> bool {
    let function = |key: &str| {
        let number = key.strip_prefix('f')?.parse::<u32>().ok()?;
        (1..=MOST_FUNCTION_KEYS).contains(&number).then_some(())
    };
    let mut letters = key.chars();
    let is_sign = letters
        .next()
        .is_some_and(|letter| !letter.is_whitespace() && !letter.is_control())
        && letters.next().is_none();
    is_sign || NAMED.contains(&key) || function(key).is_some()
}

impl Keys {
    /// Whether these are the same keys. Signs such as `?` need Shift on some keyboards only.
    pub fn match_with(&self, other: &Self) -> bool {
        let mut letters = self.key.chars();
        let is_sign = &*self.key == "plus"
            || (letters.next().is_some_and(|sign| !sign.is_alphanumeric())
                && letters.next().is_none());
        (self.command, self.alt, &self.key) == (other.command, other.alt, &other.key)
            && (is_sign || self.shift == other.shift)
    }

    /**
        Whether a text field needs these keys for itself. With Shift, the letters that copy and
        paste are free for the app, and only do that as long as it has no other use for them.
    */
    pub fn belongs_to_text(&self) -> bool {
        let is_function_key = self.key.len() > 1 && self.key.starts_with('f');
        if self.command && !self.alt {
            return match &*self.key {
                "a" | "c" | "v" | "x" | "y" => !self.shift,
                "z" | "left" | "right" | "up" | "down" | "home" | "end" | "backspace"
                | "delete" => true,
                _ => false,
            };
        }
        !self.alt && !is_function_key && &*self.key != "escape"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(words: &str) -> Keys {
        words.parse().expect(words)
    }

    #[test]
    fn combinations_are_read_in_any_order_and_case() {
        let save = Keys {
            command: true,
            shift: true,
            alt: false,
            key: "s".into(),
        };
        for words in ["Ctrl+Shift+S", "shift + cmd + s"] {
            assert_eq!(keys(words), save);
        }
        assert_eq!(&*keys("F12").key, "f12");
        assert_eq!(&*keys("Ctrl+Plus").key, "plus");
    }

    #[test]
    fn mistakes_are_named() {
        for words in [
            "",
            "Ctrl",
            "Ctrl+",
            "Strg+S",
            "S+Ctrl",
            "F25",
            "Ctrl+Ctrl+S",
            "Save",
        ] {
            assert_eq!(
                words.parse::<Keys>(),
                Err(UnknownKeys(words.to_owned())),
                "{words}"
            );
        }
    }

    #[test]
    fn typing_wins_over_plain_letters() {
        assert!(keys("B").belongs_to_text() && keys("Ctrl+C").belongs_to_text());
        assert!(!keys("Ctrl+S").belongs_to_text() && !keys("F5").belongs_to_text());
    }

    #[test]
    fn more_held_keys_leave_letters_to_the_app() {
        for free in ["Ctrl+Shift+V", "Ctrl+Shift+X", "Ctrl+Shift+C", "Ctrl+Alt+V"] {
            assert!(!keys(free).belongs_to_text(), "{free}");
        }
        for taken in ["Ctrl+V", "Ctrl+Shift+Z", "Ctrl+Shift+Left", "Shift+V"] {
            assert!(keys(taken).belongs_to_text(), "{taken}");
        }
    }
}
