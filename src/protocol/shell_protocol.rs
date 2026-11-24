use crate::protocol::screen_protocol::{Patch, ScreenState};
use crate::protocol::style_protocol::{Cursor, Size};
use crossterm::event::{KeyCode, MouseEventKind};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum ShellRequest {
    PasteText(String),
    Key(KeyCode, u8),
    Mouse {
        kind: MouseEventKind,
        column: u16,
        row: u16,
        modifiers: u8,
    },
    Signal(ApplicationSignal),
    Size(Size),
    Quit,
}

#[derive(Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum ApplicationSignal {
    Terminate,
    Kill,
    Interrupt,
    User1,
    User2,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ShellResponse {
    ClipboardWrite(String, String),
    Bell,
    Error(String),
    Notification(String),
    Patch(Vec<Patch>, Option<(Cursor, u16, u16)>),
    Quit,
    Refresh(ScreenState),
    Title(String),
}
