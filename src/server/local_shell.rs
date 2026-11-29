use crate::paths::get_agent_sock_path;
use crate::protocol::Response;
use crate::protocol::screen_protocol::{Patch, ScreenCell, ScreenState};
use crate::protocol::shell_protocol::{ApplicationSignal, ShellRequest, ShellResponse};
use crate::protocol::style_protocol::{EncodedColor, Size, cursor_from_grid};
use crate::server::{keyboard_encoding, mouse_encoding};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use futures::{Stream, StreamExt};
use rust_pty::{NativePtySystem, PtyConfig, PtySignal, PtySystem, UnixPtyChild, UnixPtyMaster};
use std::collections::{BTreeMap, VecDeque};
use std::env::{current_dir, var_os};
use std::error::Error;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::pin::Pin;
use std::task::{Context, Poll};
use termpane::damage::DirtySpan;
use termpane::{DamageGrid, DirtySpans, PassthroughEvent};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

pub struct Local {
    shells: BTreeMap<u16, LocalShell>,
}

pub struct LocalShell {
    application_cursor_keys: bool,
    child: UnixPtyChild,
    client_sizes: BTreeMap<u16, Size>,
    current_directory: String,
    drag_start: Option<(u16, u16)>,
    events: VecDeque<PassthroughEvent>,
    grid: DamageGrid,
    id: u16,
    master: UnixPtyMaster,
    title: String,
    write_buffer: Option<(Vec<u8>, usize)>,
}
pub enum SpawnType {
    Shell,
    SshAdd,
}

impl LocalShell {
    pub async fn new(id: u16, spawn_type: SpawnType) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let (master, child) = spawn_type
            .spawn(
                PtyConfig::builder()
                    .env("TERM", "xterm-256color")
                    .env("SSH_AUTH_SOCK", get_agent_sock_path())
                    .build(),
            )
            .await?;
        let size = master.get_window_size()?;
        Ok(LocalShell {
            application_cursor_keys: false,
            child,
            master,
            client_sizes: Default::default(),
            current_directory: current_dir()?.display().to_string(),
            drag_start: None,
            events: Default::default(),
            grid: DamageGrid::new(size.rows, size.cols, 0),
            id,
            title: "Untitled".to_string(),
            write_buffer: None,
        })
    }

    pub fn start_new_client(&self) -> Vec<ShellResponse> {
        vec![
            ShellResponse::Refresh(ScreenState::new(&self.grid)),
            ShellResponse::Title(self.title.clone()),
        ]
    }

    fn append_bytes(&mut self, data: Vec<u8>) {
        if let Some((write_buffer, _)) = self.write_buffer.as_mut() {
            write_buffer.extend(data)
        } else {
            self.write_buffer = Some((data, 0))
        }
    }
    fn append_static_bytes(&mut self, data: &[u8]) {
        if let Some((write_buffer, _)) = self.write_buffer.as_mut() {
            write_buffer.extend(data)
        } else {
            self.write_buffer = Some((data.to_vec(), 0))
        }
    }

    pub fn process_request(
        &mut self,
        request: ShellRequest,
        client_id: u16,
    ) -> Result<Option<ShellResponse>, Box<dyn Error + Send + Sync>> {
        match request {
            ShellRequest::PasteText(text) => {
                if self.grid.bracketed_paste() {
                    self.append_static_bytes(b"\x1b[200~");
                }
                self.append_bytes(text.into_bytes());
                if self.grid.bracketed_paste() {
                    self.append_static_bytes(b"\x1b[201~");
                }
                Ok(None)
            }
            ShellRequest::Key(key, modifier) => {
                if let Some(data) =
                    keyboard_encoding::encode_key_press(key, modifier, self.application_cursor_keys)
                {
                    self.append_bytes(data);
                }
                Ok(None)
            }
            ShellRequest::Mouse {
                kind,
                column,
                row,
                modifiers,
            } => {
                if let Some(buffer) = mouse_encoding::handle_mouse(
                    self.grid.mouse_protocol_mode(),
                    self.grid.mouse_protocol_encoding(),
                    MouseEvent {
                        kind,
                        column,
                        row,
                        modifiers: KeyModifiers::from_bits_truncate(modifiers),
                    },
                ) {
                    self.append_bytes(buffer.into_bytes());
                    Ok(None)
                } else if kind == MouseEventKind::Up(MouseButton::Left)
                    && let Some((mut current_row, mut current_column)) = self.drag_start
                {
                    self.drag_start = None;
                    let mut buffer = String::new();
                    while current_row < row || current_column < column {
                        if let Some(cell) = self.grid.cell(current_row, current_column) {
                            buffer.push_str(cell.contents());
                        }
                        current_column += 1;
                        if current_column >= self.grid.size().1 {
                            current_column = 0;
                            current_row += 1;
                        }
                    }
                    if buffer.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(ShellResponse::ClipboardWrite("c".to_string(), buffer)))
                    }
                } else if kind == MouseEventKind::Down(MouseButton::Left)
                    && self.drag_start.is_none()
                {
                    self.drag_start = Some((row, column));
                    Ok(None)
                } else {
                    Ok(None)
                }
            }
            ShellRequest::Signal(signal) => {
                self.child.signal(match signal {
                    ApplicationSignal::Terminate => PtySignal::Terminate,
                    ApplicationSignal::Kill => PtySignal::Kill,
                    ApplicationSignal::Interrupt => PtySignal::Interrupt,
                    ApplicationSignal::User1 => PtySignal::User1,
                    ApplicationSignal::User2 => PtySignal::User2,
                })?;
                Ok(None)
            }
            ShellRequest::Size(size) => {
                self.client_sizes.insert(client_id, size);
                self.update_size()?;
                Ok(None)
            }
            ShellRequest::Quit => {
                self.child.signal(PtySignal::Interrupt)?;
                Ok(None)
            }
        }
    }
    pub async fn disconnect(&mut self, client_id: u16) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.client_sizes.remove(&client_id);
        self.update_size()
    }
    fn update_size(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if self.client_sizes.is_empty() {
            return Ok(());
        }
        let mut smallest = Size {
            rows: u16::MAX,
            cols: u16::MAX,
        };
        for &Size { rows, cols } in self.client_sizes.values() {
            smallest.rows = smallest.rows.min(rows);
            smallest.cols = smallest.cols.min(cols)
        }
        let (current_rows, current_cols) = self.grid.size();
        eprintln!(
            "Smallest size {}x{} and current is {}x{} for {}",
            smallest.cols, smallest.rows, current_cols, current_rows, self.id
        );
        if smallest.rows != current_rows && (1..u16::MAX).contains(&smallest.rows)
            || smallest.cols != current_cols && (1..u16::MAX).contains(&smallest.cols)
        {
            eprintln!("Updating size for {}", self.id);
            self.master.set_window_size(smallest.into())?;
            self.grid.set_size(smallest.rows, smallest.cols);
        }
        Ok(())
    }
}

impl Stream for LocalShell {
    type Item = Vec<ShellResponse>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let shell = self.get_mut();
        loop {
            shell.events.extend(shell.grid.drain_passthrough());
            let mut output = Vec::new();
            while let Some(event) = shell.events.pop_front() {
                match event {
                    PassthroughEvent::Bell => output.push(ShellResponse::Bell),
                    PassthroughEvent::TitleChanged(t) => {
                        shell.title.clear();
                        shell.title.push_str(&t);
                        output.push(ShellResponse::Title(t))
                    }
                    PassthroughEvent::ClipboardWrite(text) => {
                        let mut split = text.split(";");
                        let (Some(target), Some(data), None) =
                            (split.next(), split.next(), split.next())
                        else {
                            continue;
                        };
                        let Some(data) = BASE64_STANDARD
                            .decode(data)
                            .ok()
                            .map(|data| String::from_utf8(data).ok())
                            .flatten()
                        else {
                            continue;
                        };
                        output.push(ShellResponse::ClipboardWrite(target.to_string(), data))
                    }
                    PassthroughEvent::CwdChanged(directory) => shell.current_directory = directory,
                    PassthroughEvent::Notification(notification) => {
                        output.push(ShellResponse::Notification(notification))
                    }
                    PassthroughEvent::ApplicationCursorKeys(keys) => {
                        shell.application_cursor_keys = keys
                    }
                    PassthroughEvent::Hyperlink { .. } => {}
                    PassthroughEvent::Reply(reply) => shell.append_bytes(reply),
                    PassthroughEvent::BracketedPaste(_)
                    | PassthroughEvent::DroppedCsi(_)
                    | PassthroughEvent::FocusEvents(_)
                    | PassthroughEvent::IconNameChanged(_)
                    | PassthroughEvent::ScrollbackClear
                    | PassthroughEvent::UnhandledCsi(_) => (),
                }
            }
            if !output.is_empty() {
                return Poll::Ready(Some(output));
            }
            let reset_write = if let Some((write_buffer, position)) = &mut shell.write_buffer {
                while *position < write_buffer.len() {
                    let Poll::Ready(result) =
                        Pin::new(&mut shell.master).poll_write(cx, &write_buffer[*position..])
                    else {
                        return Poll::Pending;
                    };
                    match result {
                        Ok(written) => *position += written,
                        Err(e) => {
                            return Poll::Ready(Some(vec![ShellResponse::Error(e.to_string())]));
                        }
                    }
                }
                let Poll::Ready(result) = Pin::new(&mut shell.master).poll_flush(cx) else {
                    return Poll::Pending;
                };
                if let Err(e) = result {
                    return Poll::Ready(Some(vec![ShellResponse::Error(e.to_string())]));
                }
                true
            } else {
                false
            };
            if reset_write {
                shell.write_buffer = None;
            }

            let mut raw_buffer = [0_u8; 1024];
            let mut buffer = ReadBuf::new(&mut raw_buffer);
            let Poll::Ready(result) = Pin::new(&mut shell.master).poll_read(cx, &mut buffer) else {
                return Poll::Pending;
            };
            return match result {
                Ok(()) => {
                    shell.grid.process(buffer.filled());
                    let scrolls = shell.grid.drain_scroll_ops();
                    if !scrolls.is_empty() {
                        eprintln!("Scrolls: {:?}", scrolls);
                    }
                    let spans = shell.grid.dirty_spans();
                    match spans {
                        DirtySpans::Rows(rows) => {
                            let patches = rows
                                .iter()
                                .map(
                                    |DirtySpan {
                                         row,
                                         start_col,
                                         end_col,
                                     }| {
                                        let cells = (start_col..end_col.min(shell.grid.size().1))
                                            .into_iter()
                                            .map(|col| match shell.grid.cell(row, col) {
                                                Some(cell) => cell.into(),
                                                None => ScreenCell(
                                                    String::new(),
                                                    EncodedColor::Z,
                                                    EncodedColor::Z,
                                                    Default::default(),
                                                ),
                                            })
                                            .collect();
                                        Patch(row, start_col, cells)
                                    },
                                )
                                .collect();
                            Poll::Ready(Some(vec![ShellResponse::Patch(
                                patches,
                                cursor_from_grid(&shell.grid),
                            )]))
                        }
                        DirtySpans::All => Poll::Ready(Some(vec![ShellResponse::Refresh(
                            ScreenState::new(&shell.grid),
                        )])),
                    }
                }
                Err(e) if e.kind() == ErrorKind::InputOutputError => Poll::Ready(None),
                Err(e) => Poll::Ready(Some(vec![ShellResponse::Error(e.to_string())])),
            };
        }
    }
}

impl Local {
    pub async fn new() -> Result<Self, Box<dyn Error + Send + Sync>> {
        let mut shells = BTreeMap::new();
        shells.insert(0, LocalShell::new(0, SpawnType::SshAdd).await?);
        Ok(Self { shells })
    }
    pub async fn spawn(&mut self) -> Result<Vec<Response>, Box<dyn Error + Send + Sync>> {
        let mut window_id: u16 = self.shells.keys().max().copied().unwrap_or(0);
        while self.shells.contains_key(&window_id) {
            window_id = window_id.wrapping_add(1);
        }
        let shell = LocalShell::new(window_id, SpawnType::Shell).await?;
        let updates = shell.start_new_client();
        self.shells.insert(window_id, shell);
        Ok(vec![
            Response::Spawn(window_id),
            Response::Shell(window_id, updates),
        ])
    }

    pub async fn disconnect(&mut self, client_id: u16) {
        for (id, shell) in &mut self.shells {
            if let Err(e) = shell.disconnect(client_id).await {
                eprintln!(
                    "Failed to disconnect client {} on shell {}: {}",
                    client_id, id, e
                );
            }
        }
    }

    pub fn dispatch(
        &mut self,
        shell_id: u16,
        client: u16,
        request: ShellRequest,
    ) -> Result<Option<ShellResponse>, Box<dyn Error + Send + Sync>> {
        if let Some(shell) = self.shells.get_mut(&shell_id) {
            shell.process_request(request, client)
        } else {
            Ok(None)
        }
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (u16, &mut LocalShell)> {
        self.shells.iter_mut().map(|(k, v)| (*k, v))
    }
    pub async fn spawn_if_empty(&mut self) -> Result<(), Box<dyn Error + Send + Sync>> {
        if self.shells.is_empty() {
            self.spawn().await?;
        }
        Ok(())
    }
}

impl Stream for Local {
    type Item = Response;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let Self { shells } = self.get_mut();
        let mut result = Poll::Pending;
        let mut dead_id: Option<u16> = None;
        for (id, shell) in shells.iter_mut() {
            let Poll::Ready(event) = shell.poll_next_unpin(cx) else {
                continue;
            };
            match event {
                None => {
                    dead_id = Some(*id);
                    result = Poll::Ready(Some(Response::Shell(*id, vec![ShellResponse::Quit])));
                    break;
                }
                Some(events) => {
                    result = Poll::Ready(Some(Response::Shell(*id, events)));
                    break;
                }
            }
        }

        if let Some(dead_id) = dead_id {
            shells.remove(&dead_id);
        }
        result
    }
}
impl SpawnType {
    async fn spawn(&self, config: PtyConfig) -> rust_pty::Result<(UnixPtyMaster, UnixPtyChild)> {
        match self {
            SpawnType::Shell => {
                NativePtySystem::spawn(
                    var_os("SHELL").unwrap_or_else(|| OsString::from("/bin/sh")),
                    [OsString::from("-l")],
                    &config,
                )
                .await
            }
            SpawnType::SshAdd => {
                NativePtySystem::spawn::<_, [OsString; 0]>("ssh-add", [], &config).await
            }
        }
    }
}
