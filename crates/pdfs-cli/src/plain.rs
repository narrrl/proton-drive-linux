//! Text for a terminal, without the codes a file name can hold.
//!
//! A name on Drive can hold any character, and the names in an invitation or a
//! shared folder are another person's choice. A terminal acts on what follows
//! an escape character: it can move the cursor, hide or rewrite what is on the
//! screen, or set the clipboard. So everything this binary prints passes here,
//! through the `print!` macros of `main.rs`, and a control character is shown
//! the way a string literal writes it, `\u{1b}`.
//!
//! JSON has its own way to write one, `\u009b`. serde_json escapes only those
//! below a space, so with `--json` the rest is escaped here, in that form.

use std::borrow::Cow;
use std::io::{self, Write};

/// A writer that shows control characters instead of sending them, except for
/// line breaks and tabs. Meant for `write!`, whose pieces are whole `str`s.
pub(crate) struct Plain<W>(pub(crate) W);

impl<W: Write> Write for Plain<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.write_all(bytes)?;
        Ok(bytes.len())
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        let text = String::from_utf8_lossy(bytes);
        let plain = escaped(&text, crate::json_enabled());
        self.0.write_all(plain.as_bytes())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// `text` with its control characters written out, except for line breaks and
/// tabs. `json`: as JSON writes them, where they can only be inside a string.
fn escaped(text: &str, json: bool) -> Cow<'_, str> {
    let sent = |c: char| !c.is_control() || matches!(c, '\n' | '\t');
    if text.chars().all(sent) {
        return Cow::Borrowed(text);
    }
    let mut plain = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        if sent(c) {
            plain.push(c);
        } else if json {
            plain.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            plain.extend(c.escape_default());
        }
    }
    Cow::Owned(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> String {
        let mut out = Vec::new();
        writeln!(Plain(&mut out), "{text}  [{}]", 7).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn a_name_cannot_send_codes_to_the_terminal() {
        // Colour, the clipboard (OSC 52), a rewritten line, and the one-character
        // form of the escape sequence that a UTF-8 terminal can also take.
        assert_eq!(plain("a\x1b[31mb"), "a\\u{1b}[31mb  [7]\n");
        assert_eq!(
            plain("\x1b]52;c;aGk=\x07"),
            "\\u{1b}]52;c;aGk=\\u{7}  [7]\n"
        );
        assert_eq!(plain("safe\rfake"), "safe\\rfake  [7]\n");
        assert_eq!(plain("\u{9b}2J"), "\\u{9b}2J  [7]\n");
    }

    #[test]
    fn json_stays_json() {
        let name = "a\u{9b}2J\u{7f}\u{1b}[31m";
        let json = serde_json::to_string_pretty(&[name]).unwrap();
        let printed = escaped(&json, true);
        assert!(!printed.contains(|c: char| c.is_control() && c != '\n'));
        assert_eq!(
            serde_json::from_str::<Vec<String>>(&printed).unwrap(),
            [name]
        );
    }

    #[test]
    fn other_text_is_printed_as_it_is() {
        for text in ["räksmörgås.txt", "two\tparts\nand a line", "✓ 写真", ""] {
            assert_eq!(plain(text), format!("{text}  [7]\n"));
        }
    }
}
