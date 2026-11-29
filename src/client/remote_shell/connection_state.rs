use crate::packet::{MessagePack, PacketReader, PacketWriter};
use crate::protocol::{Request, Response};
use futures::future::BoxFuture;
use futures::stream::BoxStream;
use futures::{FutureExt, Stream, StreamExt, stream};
use std::error::Error;
use std::pin::Pin;
use std::task::{Context, Poll};

pub enum ConnectionState {
    Disconnected,
    Connecting(BoxFuture<'static, Result<ConnectionState, Box<dyn Error>>>),
    Connected(
        BoxStream<'static, Response>,
        PacketWriter<MessagePack<Request>>,
    ),
}

impl Stream for ConnectionState {
    type Item = Response;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let s = self.get_mut();
        let (new, result) = match s {
            ConnectionState::Disconnected => return Poll::Pending,
            ConnectionState::Connecting(connecting) => {
                let Poll::Ready(result) = connecting.poll_unpin(cx) else {
                    return Poll::Pending;
                };
                match result {
                    Ok(connection) => (Some(connection), Poll::Pending),
                    Err(e) => (
                        Some(ConnectionState::Disconnected),
                        Poll::Ready(Some(Response::Error(e.to_string()))),
                    ),
                }
            }
            ConnectionState::Connected(input, _) => {
                let result = input.poll_next_unpin(cx);
                let connection = if result == Poll::Ready(None) {
                    Some(ConnectionState::Disconnected)
                } else {
                    None
                };
                (connection, result)
            }
        };
        if let Some(new) = new {
            cx.waker().wake_by_ref();
            *s = new
        }
        result
    }
}

pub fn stream_for_reader(rx: PacketReader<MessagePack<Response>>) -> BoxStream<'static, Response> {
    stream::unfold::<_, _, _, Response>(Some(rx), move |rx| {
        async move {
            if let Some(mut rx) = rx {
                let result = rx
                    .read_request()
                    .await
                    .map(|r| r.map(|MessagePack(r)| r))
                    .unwrap_or_else(|e| Some(Response::Error(e.to_string())));
                match result {
                    None => None,
                    Some(result) => Some((result, Some(rx))),
                }
            } else {
                None
            }
        }
        .boxed()
    })
    .boxed()
}
