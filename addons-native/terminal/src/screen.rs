//! Turns what a shell writes into plain lines: escape sequences are dropped,
//! carriage return and backspace are applied to the current line. No cursor
//! movement, so full-screen programs do not display well (a line terminal).

use std::collections::VecDeque;

/// Lines kept; older ones are dropped.
pub const MAX_LINES: usize = 300;
/// Bytes kept per line; the rest of a long line is dropped.
pub const MAX_LINE: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Esc {
    None,
    Start,
    Csi,
    Osc,
    /// ESC inside an OSC: maybe its end.
    OscStart,
}

#[derive(Debug)]
pub struct Screen {
    lines: VecDeque<String>,
    current: Vec<u8>,
    /// A carriage return was seen: the next text starts the line again.
    cr: bool,
    esc: Esc,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            lines: VecDeque::new(),
            current: Vec::new(),
            cr: false,
            esc: Esc::None,
        }
    }
}

impl Screen {
    pub fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            match self.esc {
                Esc::Start => {
                    self.esc = match b {
                        b'[' => Esc::Csi,
                        b']' => Esc::Osc,
                        _ => Esc::None,
                    };
                    continue;
                }
                Esc::Csi => {
                    if (0x40..=0x7e).contains(&b) {
                        self.esc = Esc::None;
                    }
                    continue;
                }
                Esc::Osc => {
                    self.esc = match b {
                        0x07 => Esc::None,
                        0x1b => Esc::OscStart,
                        _ => Esc::Osc,
                    };
                    continue;
                }
                Esc::OscStart => {
                    self.esc = if b == b'\\' { Esc::None } else { Esc::Osc };
                    continue;
                }
                Esc::None => {}
            }
            match b {
                0x1b => self.esc = Esc::Start,
                b'\n' => self.newline(),
                b'\r' => self.cr = true,
                0x08 => self.backspace(),
                b'\t' => self.push(b"    "),
                0..=0x1f | 0x7f => {}
                _ => self.push(&[b]),
            }
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        if self.cr {
            self.current.clear();
            self.cr = false;
        }
        if self.current.len() + bytes.len() <= MAX_LINE {
            self.current.extend_from_slice(bytes);
        }
    }

    fn newline(&mut self) {
        self.cr = false;
        let line = String::from_utf8_lossy(&self.current).into_owned();
        self.current.clear();
        self.lines.push_back(line);
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }

    /// Removes the last character, UTF-8 aware.
    fn backspace(&mut self) {
        while let Some(b) = self.current.pop() {
            if b & 0b1100_0000 != 0b1000_0000 {
                break;
            }
        }
    }

    /// Every line, the unfinished one last.
    pub fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = self.lines.iter().cloned().collect();
        if !self.current.is_empty() {
            out.push(String::from_utf8_lossy(&self.current).into_owned());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(input: &[u8]) -> Vec<String> {
        let mut s = Screen::default();
        s.feed(input);
        s.lines()
    }

    #[test]
    fn escapes_are_dropped() {
        assert_eq!(
            screen(b"\x1b[1;32mgreen\x1b[0m text\n\x1b]0;title\x07$ "),
            ["green text", "$ "]
        );
        assert_eq!(screen(b"\x1b]2;t\x1b\\ok\n"), ["ok"]);
    }

    #[test]
    fn carriage_return_and_backspace_apply() {
        assert_eq!(screen(b"50%\r100%\r\n"), ["100%"]);
        assert_eq!(screen("abé\x08\x08c\n".as_bytes()), ["ac"]);
    }

    #[test]
    fn utf8_split_across_feeds_stays_whole() {
        let mut s = Screen::default();
        let e = "é".as_bytes();
        s.feed(&e[..1]);
        s.feed(&e[1..]);
        s.feed(b"\n");
        assert_eq!(s.lines(), ["é"]);
    }

    #[test]
    fn old_lines_and_long_lines_are_cut() {
        let mut s = Screen::default();
        for i in 0..MAX_LINES + 10 {
            s.feed(format!("{i}\n").as_bytes());
        }
        assert_eq!(s.lines().len(), MAX_LINES);
        assert_eq!(s.lines()[0], "10");
        let long = vec![b'x'; MAX_LINE + 50];
        assert_eq!(screen(&long)[0].len(), MAX_LINE);
    }
}
