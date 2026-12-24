//! Colors Rust code while the site is built, so no page needs a script for it.

const KEYWORDS: [&str; 27] = [
    "as", "const", "else", "enum", "false", "fn", "for", "if", "impl", "in", "let", "loop",
    "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static", "struct", "super",
    "true", "use", "while", "Self",
];

/// Makes text safe to put in HTML.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One line of Rust as HTML. Strings and comments that run over several lines aren't colored.
pub fn rust(line: &str) -> String {
    let mut html = String::new();
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        let (length, class) = piece(rest, first);
        let (now, later) = rest.split_at(length);
        match class {
            Some(class) => html += &format!(r#"<span class="{class}">{}</span>"#, escape(now)),
            None => html += &escape(now),
        }
        rest = later;
    }
    html
}

/// How many bytes the next piece takes, and the class of its color.
fn piece(rest: &str, first: char) -> (usize, Option<&'static str>) {
    let run = |fits: fn(char) -> bool| rest.find(|c| !fits(c)).unwrap_or(rest.len());
    if ["//", "#[", "#!["]
        .iter()
        .any(|start| rest.starts_with(start))
    {
        (rest.len(), Some("comment"))
    } else if first == '"' {
        (string_length(rest), Some("string"))
    } else if first.is_ascii_digit() {
        // The dots of a range such as `0..12` are not part of its numbers.
        let whole = run(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
        let length = rest.find("..").map_or(whole, |dots| dots.min(whole));
        (length, Some("number"))
    } else if first.is_alphabetic() || first == '_' {
        let length = run(|c| c.is_alphanumeric() || c == '_');
        (length, word_class(&rest[..length], &rest[length..]))
    } else {
        (first.len_utf8(), None)
    }
}

fn word_class(word: &str, after: &str) -> Option<&'static str> {
    if KEYWORDS.contains(&word) {
        Some("keyword")
    } else if word.starts_with(char::is_uppercase) {
        Some("type")
    } else if after.starts_with('(') || after.starts_with('!') {
        Some("call")
    } else {
        None
    }
}

/// The length of a string that starts here, with both its quotes.
fn string_length(rest: &str) -> usize {
    let mut escaped = false;
    for (place, letter) in rest.char_indices().skip(1) {
        match letter {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return place + 1,
            _ => {}
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_strings_and_numbers_get_their_colors() {
        assert_eq!(
            rust(r#"let a = "x\"<"; // b"#),
            r#"<span class="keyword">let</span> a = <span class="string">&quot;x\&quot;&lt;&quot;</span>; <span class="comment">// b</span>"#
        );
        assert_eq!(
            rust("0..12"),
            r#"<span class="number">0</span>..<span class="number">12</span>"#
        );
        assert_eq!(rust(""), "");
        assert_eq!(
            rust(r#""open"#),
            r#"<span class="string">&quot;open</span>"#
        );
    }
}
