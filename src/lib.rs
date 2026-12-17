#![no_std]
//! Transport-independent terminal actions. Positions are one-based on the wire.
//! The caller owns the screen, I/O buffers and policy for answering queries.

mod rx;
mod tx;

pub use rx::Parser;
pub use tx::{Buffer, Key, TerminalWrite};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attribute {
    Reset,
    Bold,
    Dim,
    NormalIntensity,
    Italic(bool),
    Underline(bool),
    Blink(bool),
    Inverse(bool),
    Hidden(bool),
    Strike(bool),
    Foreground(Color),
    Background(Color),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erase {
    After,
    Before,
    All,
    History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    ApplicationCursor,
    Origin,
    Wrap,
    CursorVisible,
    AlternateScreen,
    BracketedPaste,
    Insert,
    Newline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Print(char),
    Bell,
    Backspace,
    Tab,
    LineFeed,
    CarriageReturn,
    NextLine,
    ReverseIndex,
    Reset,
    SaveCursor,
    RestoreCursor,
    Up(u16),
    Down(u16),
    Right(u16),
    Left(u16),
    Next(u16),
    Previous(u16),
    Column(u16),
    Row(u16),
    Position {
        row: u16,
        column: u16,
    },
    EraseDisplay(Erase),
    EraseLine(Erase),
    EraseChars(u16),
    InsertChars(u16),
    DeleteChars(u16),
    InsertLines(u16),
    DeleteLines(u16),
    ScrollUp(u16),
    ScrollDown(u16),
    /// A bottom margin of zero denotes the last row.
    Margins {
        top: u16,
        bottom: u16,
    },
    Style(Attribute),
    SetMode(Mode, bool),
    LineDrawing(bool),
    QueryStatus,
    QueryCursor,
    QueryDevice,
    /// VT100 primary device attributes, with no additional options.
    DeviceReport,
    StatusOk,
    CursorReport {
        row: u16,
        column: u16,
    },
}

/// A consumer can update a screen, collect events, or handle a stream in place.
pub trait TerminalRx {
    fn action(&mut self, action: Action);
}

impl<F: FnMut(Action)> TerminalRx for F {
    fn action(&mut self, action: Action) {
        self(action);
    }
}
