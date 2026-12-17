use crate::{Action, Attribute, Color, Mode};
use core::fmt::{self, Display, Write};

/// Write terminal output to any core::fmt::Write sink, including a UART adapter.
pub trait TerminalWrite: Write {
    fn action(&mut self, action: Action) -> fmt::Result {
        write!(self, "{action}")
    }
    fn style(&mut self, attr: Attribute) -> fmt::Result {
        self.action(Action::Style(attr))
    }
    fn position(&mut self, row: u16, column: u16) -> fmt::Result {
        self.action(Action::Position { row, column })
    }
}
impl<W: Write + ?Sized> TerminalWrite for W {}

/// Caller-owned UTF-8 buffer for devices that transmit complete byte slices.
pub struct Buffer<'a> {
    data: &'a mut [u8],
    len: usize,
}
impl<'a> Buffer<'a> {
    pub fn new(data: &'a mut [u8]) -> Self {
        Self { data, len: 0 }
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
    pub fn clear(&mut self) {
        self.len = 0
    }
}
impl Write for Buffer<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let dest = self.data[self.len..].get_mut(..s.len()).ok_or(fmt::Error)?;
        dest.copy_from_slice(s.as_bytes());
        self.len += s.len();
        Ok(())
    }
}

impl Display for Attribute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Attribute::*;
        let code = match *self {
            Reset => 0,
            Bold => 1,
            Dim => 2,
            NormalIntensity => 22,
            Italic(true) => 3,
            Italic(false) => 23,
            Underline(true) => 4,
            Underline(false) => 24,
            Blink(true) => 5,
            Blink(false) => 25,
            Inverse(true) => 7,
            Inverse(false) => 27,
            Hidden(true) => 8,
            Hidden(false) => 28,
            Strike(true) => 9,
            Strike(false) => 29,
            Foreground(color) | Background(color) => {
                let base = if matches!(self, Foreground(_)) {
                    30
                } else {
                    40
                };
                match color {
                    Color::Default => base + 9,
                    Color::Indexed(n @ 0..=7) => base + n,
                    Color::Indexed(n @ 8..=15) => base + 52 + n,
                    Color::Indexed(n) => return write!(f, "\x1b[{};5;{n}m", base + 8),
                    Color::Rgb(r, g, b) => return write!(f, "\x1b[{};2;{r};{g};{b}m", base + 8),
                }
            }
        };
        write!(f, "\x1b[{code}m")
    }
}
impl Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Action::*;
        let s = match *self {
            Print(c) => return f.write_char(c),
            Bell => "\x07",
            Backspace => "\x08",
            Tab => "\t",
            LineFeed => "\n",
            CarriageReturn => "\r",
            NextLine => "\x1bE",
            ReverseIndex => "\x1bM",
            Reset => "\x1bc",
            SaveCursor => "\x1b7",
            RestoreCursor => "\x1b8",
            Up(n) => return write!(f, "\x1b[{n}A"),
            Down(n) => return write!(f, "\x1b[{n}B"),
            Right(n) => return write!(f, "\x1b[{n}C"),
            Left(n) => return write!(f, "\x1b[{n}D"),
            Next(n) => return write!(f, "\x1b[{n}E"),
            Previous(n) => return write!(f, "\x1b[{n}F"),
            Column(n) => return write!(f, "\x1b[{n}G"),
            Row(n) => return write!(f, "\x1b[{n}d"),
            Position { row, column } => return write!(f, "\x1b[{row};{column}H"),
            EraseDisplay(part) => return write!(f, "\x1b[{}J", part as u8),
            EraseLine(part) => return write!(f, "\x1b[{}K", part as u8),
            EraseChars(n) => return write!(f, "\x1b[{n}X"),
            InsertChars(n) => return write!(f, "\x1b[{n}@"),
            DeleteChars(n) => return write!(f, "\x1b[{n}P"),
            InsertLines(n) => return write!(f, "\x1b[{n}L"),
            DeleteLines(n) => return write!(f, "\x1b[{n}M"),
            ScrollUp(n) => return write!(f, "\x1b[{n}S"),
            ScrollDown(n) => return write!(f, "\x1b[{n}T"),
            Margins { top, bottom } => return write!(f, "\x1b[{top};{bottom}r"),
            Style(attr) => return attr.fmt(f),
            SetMode(mode, on) => {
                let code = match mode {
                    Mode::ApplicationCursor => "?1",
                    Mode::Origin => "?6",
                    Mode::Wrap => "?7",
                    Mode::CursorVisible => "?25",
                    Mode::AlternateScreen => "?1049",
                    Mode::BracketedPaste => "?2004",
                    Mode::Insert => "4",
                    Mode::Newline => "20",
                };
                return write!(f, "\x1b[{code}{}", if on { 'h' } else { 'l' });
            }
            LineDrawing(true) => "\x1b(0",
            LineDrawing(false) => "\x1b(B",
            QueryStatus => "\x1b[5n",
            QueryCursor => "\x1b[6n",
            QueryDevice => "\x1b[c",
            DeviceReport => "\x1b[?1;0c",
            StatusOk => "\x1b[0n",
            CursorReport { row, column } => return write!(f, "\x1b[{row};{column}R"),
        };
        f.write_str(s)
    }
}

/// Special keys sent from the terminal to its peer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    PasteStart,
    PasteEnd,
    Function(u8),
}
impl Key {
    pub fn sequence(self, application_cursor: bool) -> Option<&'static str> {
        use Key::*;
        Some(match self {
            Up => {
                if application_cursor {
                    "\x1bOA"
                } else {
                    "\x1b[A"
                }
            }
            Down => {
                if application_cursor {
                    "\x1bOB"
                } else {
                    "\x1b[B"
                }
            }
            Right => {
                if application_cursor {
                    "\x1bOC"
                } else {
                    "\x1b[C"
                }
            }
            Left => {
                if application_cursor {
                    "\x1bOD"
                } else {
                    "\x1b[D"
                }
            }
            Home => {
                if application_cursor {
                    "\x1bOH"
                } else {
                    "\x1b[H"
                }
            }
            End => {
                if application_cursor {
                    "\x1bOF"
                } else {
                    "\x1b[F"
                }
            }
            Insert => "\x1b[2~",
            Delete => "\x1b[3~",
            PasteStart => "\x1b[200~",
            PasteEnd => "\x1b[201~",
            PageUp => "\x1b[5~",
            PageDown => "\x1b[6~",
            Function(n) => *[
                "\x1bOP", "\x1bOQ", "\x1bOR", "\x1bOS", "\x1b[15~", "\x1b[17~", "\x1b[18~",
                "\x1b[19~", "\x1b[20~", "\x1b[21~", "\x1b[23~", "\x1b[24~",
            ]
            .get(n.checked_sub(1)? as usize)?,
        })
    }
}
