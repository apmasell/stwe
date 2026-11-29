use crate::client::remote_shell::{Remote, RemoteEvent};
use crate::client::widget::trim_coordinates;
use crate::configuration::Tiling;
use crate::protocol::style_protocol::{Cursor, Size};
use crossterm::event::{KeyEvent, MouseEvent};
use futures::Stream;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::prelude::{StatefulWidget, Stylize, Widget};
use ratatui::widgets::{Fill, Padding};
use std::collections::VecDeque;
use std::error::Error;
use std::pin::Pin;
use std::task::{Context, Poll};

pub struct TilingState {
    pub remotes: Vec<Remote>,
    pub windows: VecDeque<(usize, u16)>,
    pub active: usize,
}

impl TilingState {
    pub fn new(remotes: Vec<Remote>) -> Self {
        Self {
            remotes,
            windows: Default::default(),
            active: 0,
        }
    }
    fn render(&mut self, index: usize, area: Rect, buf: &mut Buffer) {
        if let Some((remote_id, window_id)) = self.windows.get(index).cloned() {
            if let Some(remote) = self.remotes.get_mut(remote_id) {
                if let Some(window) = remote.get_shell(window_id) {
                    window.render(self.active == index, area, buf);
                    return;
                }
            }
        }
        Fill::new(" ").on_blue().render(area, buf)
    }
    pub fn remove(&mut self, predicate: impl RemovalPredicate) {
        self.windows
            .retain(|&(remote, window)| predicate.should_retain(remote, window));
        if !self.windows.is_empty() {
            self.active = 0;
        } else if self.active > self.windows.len() {
            self.active -= 1;
        }
    }
    fn get_active(&mut self) -> Option<(&mut Remote, u16)> {
        self.get_by_position(self.active)
    }
    pub fn get_cursor(&mut self, area: Rect, tiling: Tiling) -> Option<(Position, Cursor)> {
        let (cursor, x, y) = {
            let (remote, window) = self.get_active()?;
            remote.get_shell(window)?.get_cursor()?
        };

        let (x, y) = match tiling {
            Tiling::Single => (x + 1, y + 1),
            Tiling::Vertical => {
                if self.active == 0 {
                    (x + 1, y + 1)
                } else {
                    (x + 1, y + 1 + area.height / 2)
                }
            }
            Tiling::Horizontal => {
                if self.active == 0 {
                    (x + 1, y + 1)
                } else {
                    (x + 1 + area.width / 2, y + 1)
                }
            }
        };
        Some((Position::new(area.x + x, area.y + y), cursor))
    }
    fn get_by_position(&mut self, position: usize) -> Option<(&mut Remote, u16)> {
        self.windows
            .get(position)
            .map(|&(remote, window)| self.remotes.get_mut(remote).map(|remote| (remote, window)))
            .flatten()
    }
    pub async fn handle_key_event(
        &mut self,
        key: KeyEvent,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let Some((remote, window)) = self.get_active() {
            remote.send_key(window, key).await
        } else {
            Ok(())
        }
    }
    pub async fn handle_mouse_event(
        &mut self,
        mut mouse: MouseEvent,
        size: Size,
        tiling: Tiling,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let (position, Some((mouse, _))) = (match tiling {
            Tiling::Single => (0, trim_coordinates(mouse, size, Padding::uniform(1))),
            Tiling::Vertical => {
                if mouse.row > size.rows / 2 {
                    mouse.row -= size.rows / 2;
                    (
                        1,
                        trim_coordinates(
                            mouse,
                            Size {
                                rows: size.rows - size.rows / 2,
                                cols: size.cols,
                            },
                            Padding::uniform(1),
                        ),
                    )
                } else {
                    (
                        0,
                        trim_coordinates(
                            mouse,
                            Size {
                                rows: size.rows / 2,
                                cols: size.cols,
                            },
                            Padding::uniform(1),
                        ),
                    )
                }
            }
            Tiling::Horizontal => {
                if mouse.column > size.cols / 2 {
                    mouse.column -= size.cols / 2;
                    (
                        1,
                        trim_coordinates(
                            mouse,
                            Size {
                                rows: size.rows,
                                cols: size.cols - size.cols / 2,
                            },
                            Padding::uniform(1),
                        ),
                    )
                } else {
                    (
                        0,
                        trim_coordinates(
                            mouse,
                            Size {
                                rows: size.rows,
                                cols: size.cols / 2,
                            },
                            Padding::uniform(1),
                        ),
                    )
                }
            }
        }) else {
            return Ok(());
        };
        self.active = position;
        if let Some((remote, window)) = self.get_by_position(position) {
            remote.send_mouse(window, mouse).await
        } else {
            Ok(())
        }
    }
    pub async fn handle_paste(
        &mut self,
        paste: String,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        if let Some((remote, window)) = self.get_active() {
            remote.send_paste(window, paste).await
        } else {
            Ok(())
        }
    }
}

impl Stream for TilingState {
    type Item = (usize, Vec<RemoteEvent>);

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let TilingState { remotes, .. } = self.get_mut();
        for (id, remote) in remotes.iter_mut().enumerate() {
            let Poll::Ready(Some(events)) = (unsafe { Pin::new_unchecked(remote).poll_next(cx) })
            else {
                continue;
            };
            return Poll::Ready(Some((id, events)));
        }
        Poll::Pending
    }
}

impl StatefulWidget for Tiling {
    type State = TilingState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        match self {
            Tiling::Single => state.render(0, area, buf),
            Tiling::Vertical => {
                let [a, b] =
                    Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
                state.render(0, a, buf);
                state.render(1, b, buf);
            }
            Tiling::Horizontal => {
                let [a, b] =
                    Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
                state.render(0, a, buf);
                state.render(1, b, buf);
            }
        }
    }
}

pub trait RemovalPredicate {
    fn should_retain(&self, remote: usize, window: u16) -> bool;
}

impl RemovalPredicate for usize {
    fn should_retain(&self, remote: usize, _window: u16) -> bool {
        remote != *self
    }
}

impl RemovalPredicate for (usize, u16) {
    fn should_retain(&self, remote: usize, window: u16) -> bool {
        (remote, window) != *self
    }
}
