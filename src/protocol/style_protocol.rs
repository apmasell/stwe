use crossterm::cursor::SetCursorStyle;
use ratatui::prelude::Color;
use rust_pty::WindowSize;
use serde::{Deserialize, Serialize};
use termpane::{Color as TColor, DamageGrid};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum EncodedColor {
    Z,
    I(u8),
    C(u8, u8, u8),
}

#[derive(Copy, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Cursor {
    Block,
    BlinkingBlock,
    Underline,
    BlinkingUnderline,
    Beam,
    BlinkingBeam,
}

impl From<WindowSize> for Size {
    fn from(value: WindowSize) -> Self {
        Size {
            rows: value.rows,
            cols: value.cols,
        }
    }
}

impl From<ratatui::layout::Size> for Size {
    fn from(value: ratatui::layout::Size) -> Self {
        Self {
            cols: value.width,
            rows: value.height,
        }
    }
}

impl From<TColor> for EncodedColor {
    fn from(value: TColor) -> Self {
        match value {
            TColor::Default => EncodedColor::Z,
            TColor::Idx(i) => EncodedColor::I(i),
            TColor::Rgb(r, g, b) => EncodedColor::C(r, g, b),
        }
    }
}

pub fn cursor_from_grid(grid: &DamageGrid) -> Option<(Cursor, u16, u16)> {
    if grid.hide_cursor() {
        None
    } else {
        let (y, x) = grid.cursor_position();
        Some((
            match grid.cursor_style() {
                2 => Cursor::Block,
                3 => Cursor::BlinkingUnderline,
                4 => Cursor::Underline,
                5 => Cursor::BlinkingBeam,
                6 => Cursor::Beam,
                _ => Cursor::BlinkingBlock,
            },
            x,
            y,
        ))
    }
}

impl From<Size> for WindowSize {
    fn from(value: Size) -> Self {
        WindowSize {
            cols: value.cols,
            rows: value.rows,
            xpixel: 0,
            ypixel: 0,
        }
    }
}

impl From<Size> for ratatui::layout::Size {
    fn from(value: Size) -> Self {
        Self {
            width: value.cols,
            height: value.rows,
        }
    }
}

impl From<Cursor> for SetCursorStyle {
    fn from(value: Cursor) -> Self {
        match value {
            Cursor::Block => SetCursorStyle::SteadyBlock,
            Cursor::BlinkingBlock => SetCursorStyle::BlinkingBlock,
            Cursor::Underline => SetCursorStyle::SteadyUnderScore,
            Cursor::BlinkingUnderline => SetCursorStyle::BlinkingUnderScore,
            Cursor::Beam => SetCursorStyle::SteadyBar,
            Cursor::BlinkingBeam => SetCursorStyle::BlinkingBar,
        }
    }
}

impl From<EncodedColor> for Color {
    fn from(value: EncodedColor) -> Self {
        match value {
            EncodedColor::Z => Color::Reset,
            EncodedColor::I(i) => Color::Indexed(i),
            EncodedColor::C(r, g, b) => Color::Rgb(r, g, b),
        }
    }
}
