use crate::protocol::screen_protocol::{ScreenCell, ScreenState};
use crate::protocol::style_protocol::Size;
use crossterm::event::MouseEvent;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::prelude::Style;
use ratatui::symbols::DOT;
use ratatui::widgets::StatefulWidget;

impl StatefulWidget for &ScreenState {
    type State = (Option<Size>, Size);

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let current_size: Size = area.as_size().into();
        if area.height < self.rows || area.width < self.cols || state.1 != current_size {
            *state = (Some(current_size), current_size);
        }
        let offscreen = Style::default().dark_gray().on_black();
        for (index, ScreenCell(symbol, fg, bg, modifiers)) in self.cells.iter().enumerate() {
            let position = Position::new(
                index as u16 % self.cols + area.x,
                index as u16 / self.cols + area.y,
            );

            if let Some(cell) = buf.cell_mut(position)
                && area.contains(position)
            {
                cell.set_style(
                    Style::new()
                        .fg((*fg).into())
                        .bg((*bg).into())
                        .add_modifier(*modifiers),
                );
                cell.set_symbol(if symbol.is_empty() { " " } else { symbol });
            }
        }
        for (x, y) in (0..self.rows)
            .into_iter()
            .flat_map(|y| (self.cols..area.width).into_iter().map(move |x| (x, y)))
            .chain(
                (self.rows..area.height)
                    .into_iter()
                    .flat_map(|y| (0..area.width).into_iter().map(move |x| (x, y))),
            )
        {
            if let Some(cell) = buf.cell_mut((x + area.x, y + area.y)) {
                cell.set_style(offscreen);
                cell.set_symbol(DOT);
            }
        }
    }
}

pub fn trim_coordinates(mut event: MouseEvent, mut size: Size) -> Option<(MouseEvent, Size)> {
    if size.rows < 2
        || size.cols < 2
        || event.row == 0
        || event.column == 0
        || event.row == size.rows - 1
        || event.column == size.cols - 1
    {
        None
    } else {
        event.row -= 1;
        event.column -= 1;
        size.cols -= 2;
        Some((event, size))
    }
}
