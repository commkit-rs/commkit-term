use crate::{Action::*, Attribute::*, Color, Erase, Mode, TerminalRx};
use vte::{Params, Perform};

/// Incremental UTF-8 and VT parser. Retain one instance per stream.
/// OSC and device-control strings have no side effects.
#[derive(Default)]
pub struct Parser(vte::Parser<64>);

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn feed(&mut self, bytes: &[u8], sink: &mut impl TerminalRx) {
        self.0.advance(&mut Events(sink), bytes);
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

struct Events<'a, T>(&'a mut T);
fn erase(n: u16) -> Option<Erase> {
    Some(match n {
        0 => Erase::After,
        1 => Erase::Before,
        2 => Erase::All,
        3 => Erase::History,
        _ => return None,
    })
}
fn mode(private: bool, n: u16) -> Option<Mode> {
    Some(match (private, n) {
        (true, 1) => Mode::ApplicationCursor,
        (true, 6) => Mode::Origin,
        (true, 7) => Mode::Wrap,
        (true, 25) => Mode::CursorVisible,
        (true, 47 | 1047 | 1049) => Mode::AlternateScreen,
        (true, 2004) => Mode::BracketedPaste,
        (false, 4) => Mode::Insert,
        (false, 20) => Mode::Newline,
        _ => return None,
    })
}
impl<T: TerminalRx> Perform for Events<'_, T> {
    fn print(&mut self, c: char) {
        self.0.action(Print(c));
    }
    fn execute(&mut self, b: u8) {
        self.0.action(match b {
            7 => Bell,
            8 => Backspace,
            9 => Tab,
            10..=12 => LineFeed,
            13 => CarriageReturn,
            _ => return,
        });
    }
    fn esc_dispatch(&mut self, inter: &[u8], ignore: bool, b: u8) {
        if ignore {
            return;
        }
        self.0.action(match (inter, b) {
            ([], b'7') => SaveCursor,
            ([], b'8') => RestoreCursor,
            ([], b'c') => crate::Action::Reset,
            ([], b'D') => LineFeed,
            ([], b'E') => NextLine,
            ([], b'M') => ReverseIndex,
            (b"(", b'0') => LineDrawing(true),
            (b"(", b'B') => LineDrawing(false),
            _ => return,
        })
    }
    fn csi_dispatch(&mut self, params: &Params, inter: &[u8], ignore: bool, final_byte: char) {
        if ignore {
            return;
        }
        if matches!(final_byte, 'h' | 'l') && matches!(inter, [] | [b'?']) {
            for p in params {
                if let Some(mode) = mode(!inter.is_empty(), p[0]) {
                    self.0.action(SetMode(mode, final_byte == 'h'));
                }
            }
            return;
        }
        if inter == b"?" && final_byte == 'c' && params.iter().eq([&[1][..], &[0][..]]) {
            self.0.action(DeviceReport);
            return;
        }
        if !inter.is_empty() {
            return;
        }
        if final_byte == 'm' {
            sgr(params, self.0);
            return;
        }
        let mut it = params.iter().map(|p| p[0]);
        let raw = it.next().unwrap_or(0);
        let n = raw.max(1);
        let second = it.next().unwrap_or(0);
        let action = match final_byte {
            'A' => Up(n),
            'B' | 'e' => Down(n),
            'C' | 'a' => Right(n),
            'D' => Left(n),
            'E' => Next(n),
            'F' => Previous(n),
            'G' | '`' => Column(n),
            'd' => Row(n),
            'H' | 'f' => Position {
                row: n,
                column: second.max(1),
            },
            'J' | 'K' => {
                let Some(part) = erase(raw) else { return };
                if final_byte == 'J' {
                    EraseDisplay(part)
                } else {
                    EraseLine(part)
                }
            }
            'X' => EraseChars(n),
            '@' => InsertChars(n),
            'P' => DeleteChars(n),
            'L' => InsertLines(n),
            'M' => DeleteLines(n),
            'S' => ScrollUp(n),
            'T' => ScrollDown(n),
            's' => SaveCursor,
            'u' => RestoreCursor,
            'r' => Margins {
                top: n,
                bottom: second,
            },
            'n' if raw == 5 => QueryStatus,
            'n' if raw == 6 => QueryCursor,
            'n' if raw == 0 => StatusOk,
            'c' if raw == 0 => QueryDevice,
            'R' => CursorReport {
                row: n,
                column: second.max(1),
            },
            _ => return,
        };
        self.0.action(action)
    }
}

fn color(mut next: impl FnMut() -> Option<u16>) -> Option<Color> {
    let kind = next()?;
    let mut component = || u8::try_from(next()?).ok();
    match kind {
        5 => Some(Color::Indexed(component()?)),
        2 => Some(Color::Rgb(component()?, component()?, component()?)),
        _ => None,
    }
}

fn sgr(params: &Params, sink: &mut impl TerminalRx) {
    let mut it = params.iter();
    while let Some(p) = it.next() {
        let n = p[0];
        let attr = match n {
            0 => crate::Attribute::Reset,
            1 => Bold,
            2 => Dim,
            22 => NormalIntensity,
            3 | 23 => Italic(n == 3),
            4 | 24 => Underline(n == 4),
            5 | 6 | 25 => Blink(n != 25),
            7 | 27 => Inverse(n == 7),
            8 | 28 => Hidden(n == 8),
            9 | 29 => Strike(n == 9),
            30..=37 => Foreground(Color::Indexed((n - 30) as u8)),
            40..=47 => Background(Color::Indexed((n - 40) as u8)),
            90..=97 => Foreground(Color::Indexed((n - 90 + 8) as u8)),
            100..=107 => Background(Color::Indexed((n - 100 + 8) as u8)),
            39 => Foreground(Color::Default),
            49 => Background(Color::Default),
            38 | 48 => {
                let c = if p.len() > 1 {
                    // Colon notation permits a color-space slot before RGB.
                    let mut sub = p[1..].iter().copied();
                    color(|| {
                        let v = sub.next();
                        if p.len() == 6 && sub.len() == 4 && v == Some(2) {
                            sub.next();
                        }
                        v
                    })
                } else {
                    color(|| it.next().map(|p| p[0]))
                };
                let Some(c) = c else {
                    break;
                };
                if n == 38 {
                    Foreground(c)
                } else {
                    Background(c)
                }
            }
            _ => continue,
        };
        sink.action(Style(attr));
    }
}
