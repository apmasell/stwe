use crate::protocol::style_protocol;
use crate::protocol::style_protocol::{Cursor, EncodedColor};
use ratatui::prelude::Modifier;
use serde::{Deserialize, Serialize};
use std::iter::repeat;
use termpane::{Cell, DamageGrid, SnapCell};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScreenState {
    pub rows: u16,
    pub cols: u16,
    pub cursor: Option<(Cursor, u16, u16)>,
    pub cells: Vec<ScreenCell>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ScreenCell(pub String, pub EncodedColor, pub EncodedColor, pub Modifier);

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Patch(pub u16, pub u16, pub Vec<ScreenCell>);

impl ScreenState {
    pub fn new(grid: &DamageGrid) -> Self {
        let (rows, cols) = grid.size();

        ScreenState {
            rows,
            cols,
            cursor: style_protocol::cursor_from_grid(grid),
            cells: grid
                .dump()
                .cells
                .into_iter()
                .flat_map(|row| {
                    row.into_iter()
                        .map(|cell| cell.into())
                        .chain(repeat(ScreenCell(
                            String::new(),
                            EncodedColor::Z,
                            EncodedColor::Z,
                            Modifier::default(),
                        )))
                        .take(cols as usize)
                })
                .collect(),
        }
    }
}

impl From<SnapCell> for ScreenCell {
    fn from(value: SnapCell) -> Self {
        let mut modifiers = Modifier::empty();
        if value.attributes.bold {
            modifiers.insert(Modifier::BOLD);
        }
        if value.attributes.italic {
            modifiers.insert(Modifier::ITALIC);
        }
        if value.attributes.dim {
            modifiers.insert(Modifier::DIM);
        }
        if value.attributes.strikethrough {
            modifiers.insert(Modifier::CROSSED_OUT);
        }
        if value.attributes.conceal {
            modifiers.insert(Modifier::HIDDEN);
        }
        if value.attributes.inverse {
            modifiers.insert(Modifier::REVERSED);
        }
        if value.attributes.rapid_blink {
            modifiers.insert(Modifier::RAPID_BLINK);
        }
        if value.attributes.slow_blink {
            modifiers.insert(Modifier::SLOW_BLINK);
        }
        Self(
            value.text.into(),
            value.fg.into(),
            value.bg.into(),
            modifiers,
        )
    }
}

impl From<&Cell> for ScreenCell {
    fn from(value: &Cell) -> Self {
        let mut modifiers = Modifier::empty();
        if value.attrs.bold {
            modifiers.insert(Modifier::BOLD);
        }
        if value.attrs.italic {
            modifiers.insert(Modifier::ITALIC);
        }
        if value.attrs.dim {
            modifiers.insert(Modifier::DIM);
        }
        if value.attrs.strikethrough {
            modifiers.insert(Modifier::CROSSED_OUT);
        }
        if value.attrs.conceal {
            modifiers.insert(Modifier::HIDDEN);
        }
        if value.attrs.inverse {
            modifiers.insert(Modifier::REVERSED);
        }
        if value.attrs.rapid_blink {
            modifiers.insert(Modifier::RAPID_BLINK);
        }
        if value.attrs.slow_blink {
            modifiers.insert(Modifier::SLOW_BLINK);
        }
        Self(
            value.contents.to_string(),
            value.attrs.foreground.into(),
            value.attrs.background.into(),
            modifiers,
        )
    }
}
