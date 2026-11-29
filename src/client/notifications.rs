use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::prelude::Style;
use ratatui::style::Styled;
use ratatui::text::ToLine;
use ratatui::widgets::Widget;
use std::collections::VecDeque;
use std::time::Duration;
use tokio::time::Instant;

pub struct StatusLine {
    blank_line: &'static str,
    errors: VecDeque<(String, StatusKind)>,
    current_error: Option<(Instant, String, StatusKind)>,
}
impl StatusLine {
    pub fn new(blank_line: &'static str) -> Self {
        Self {
            blank_line,
            errors: Default::default(),
            current_error: Default::default(),
        }
    }
    pub fn push(&mut self, message: String, kind: StatusKind) {
        self.errors.push_back((message, kind));
    }
}
impl Widget for &mut StatusLine {
    fn render(self, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        if self
            .current_error
            .as_ref()
            .map(|(expiration, _, _)| expiration.elapsed() > Duration::from_secs(5))
            .unwrap_or(true)
        {
            self.current_error = self
                .errors
                .pop_front()
                .map(|(error, kind)| (Instant::now(), error, kind))
        }
        if let Some((_, error, kind)) = self.current_error.as_ref() {
            format!(" {}", error)
                .to_line()
                .set_style(*kind)
                .render(area, buf)
        } else {
            self.blank_line
                .to_line()
                .style(Style::default().black().on_gray())
                .render(area, buf)
        }
    }
}
#[derive(Copy, Clone)]
pub enum StatusKind {
    RemoteError,
    LocalError,
    Notification,
}

impl From<StatusKind> for Style {
    fn from(value: StatusKind) -> Self {
        match value {
            StatusKind::RemoteError => Style::default().red().on_gray(),
            StatusKind::LocalError => Style::default().light_red().on_gray(),
            StatusKind::Notification => Style::default().blue().on_gray(),
        }
    }
}
