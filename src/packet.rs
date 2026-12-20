use futures::FutureExt;
use russh::client::{Handle, Handler, Msg};
use russh::keys::ssh_encoding::bytes::{Buf, BufMut, Bytes};
use russh::keys::ssh_encoding::{Decode, Decoder, Encode, Reader, Writer};
use russh::{Channel, ChannelMsg, ChannelReadHalf};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::error::Error;
use std::io;
use std::io::{ErrorKind, Write};
use std::marker::PhantomData;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::UnixStream;

#[derive(Clone, Eq, PartialEq)]
pub struct MessagePack<T: 'static>(pub T);
pub struct PacketWriter<T: 'static>(Box<dyn AsyncWrite + Unpin + Send + 'static>, PhantomData<T>);

impl<T: 'static + Encode> PacketWriter<T> {
    pub async fn write_response(&mut self, item: &T) -> Result<(), Box<dyn Error + Send + Sync>> {
        let mut data = Vec::new();
        item.encode(&mut data)?;
        if data.len() == 0 || data.len() > u32::MAX as usize {
            panic!("Invalid serialization")
        }
        self.0.write_u32(data.len() as u32).await?;
        self.0.write_all(&data).await?;
        self.0.flush().await?;
        Ok(())
    }
}
pub struct PacketReader<T: 'static>(Box<dyn AsyncRead + Unpin + Send + 'static>, PhantomData<T>);

impl<T: 'static + Decode<Error = Box<dyn Error + Send + Sync>>> PacketReader<T> {
    pub async fn read_request(&mut self) -> Result<Option<T>, Box<dyn Error + Send + Sync>> {
        let len = match self.0.read_u32().await {
            Ok(len) => len,
            Err(e) if e.kind() == ErrorKind::UnexpectedEof || e.kind() == ErrorKind::BrokenPipe => {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        };
        if len == 0 {
            return Ok(None);
        }
        let mut buffer = vec![0u8; len as usize];
        match self.0.read_exact(&mut buffer).await {
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::UnexpectedEof || e.kind() == ErrorKind::BrokenPipe => {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        }
        let mut reader = Decoder::from_bytes(buffer.as_slice())?;
        let result = T::decode(&mut reader)?;
        reader.ensure_finished()?;
        Ok(Some(result))
    }
}

pub fn split<TX: 'static + Encode, RX: 'static + Decode>(
    stream: UnixStream,
) -> (PacketWriter<TX>, PacketReader<RX>) {
    let (rx, tx) = stream.into_split();
    (
        PacketWriter(Box::new(tx), PhantomData::default()),
        PacketReader(Box::new(rx), PhantomData::default()),
    )
}
pub fn split_channel<TX: 'static + Encode, RX: 'static + Decode, H: Handler + 'static>(
    channel: Channel<Msg>,
    session: Handle<H>,
) -> (PacketWriter<TX>, PacketReader<RX>) {
    struct Reader<H: Handler + 'static> {
        channel: ChannelReadHalf,
        buffer: Option<Bytes>,
        #[allow(dead_code)]
        session: Handle<H>,
    }
    impl<H: Handler + 'static> AsyncRead for Reader<H> {
        fn poll_read(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            let Reader {
                channel, buffer, ..
            } = self.get_mut();
            loop {
                let erase_buffer = if let Some(buffer) = buffer {
                    let chunk = &buffer.chunk()[..buf.remaining().min(buffer.remaining())];
                    buf.put_slice(chunk);
                    buffer.advance(chunk.len());
                    !buffer.has_remaining()
                } else {
                    false
                };
                if erase_buffer {
                    *buffer = None;
                }
                if !buf.has_remaining_mut() {
                    return Poll::Ready(Ok(()));
                }
                let Poll::Ready(result) = Box::pin(channel.wait()).poll_unpin(cx) else {
                    return Poll::Pending;
                };
                match result {
                    Some(ChannelMsg::Data { data }) => *buffer = Some(data),
                    Some(ChannelMsg::Eof) | None => {
                        return Poll::Ready(Err(io::Error::new(
                            ErrorKind::UnexpectedEof,
                            "End of channel",
                        )));
                    }
                    _ => (),
                }
            }
        }
    }
    let (rx, tx) = channel.split();
    (
        PacketWriter(Box::new(tx.make_writer()), PhantomData::default()),
        PacketReader(
            Box::new(Reader {
                channel: rx,
                buffer: None,
                session,
            }),
            PhantomData::default(),
        ),
    )
}
impl<T: Serialize + 'static> Encode for MessagePack<T> {
    fn encoded_len(&self) -> Result<usize, russh::keys::ssh_encoding::Error> {
        struct Counter(usize);
        impl Write for Counter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0 += buf.len();
                Ok(buf.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut counter = Counter(0);
        self.0
            .serialize(&mut rmp_serde::encode::Serializer::new(&mut counter))
            .expect("failed to encode message pack");
        Ok(counter.0)
    }

    fn encode(&self, writer: &mut impl Writer) -> Result<(), russh::keys::ssh_encoding::Error> {
        let data = rmp_serde::to_vec_named(&self.0).expect("failed to encode message pack");
        writer.write(&data)?;
        Ok(())
    }
}
impl<T: DeserializeOwned + 'static> Decode for MessagePack<T> {
    type Error = Box<dyn Error + Send + Sync + 'static>;

    fn decode(reader: &mut Decoder<impl Reader>) -> Result<Self, Self::Error> {
        let mut buffer = vec![0u8; reader.remaining_len()];
        reader.read(&mut buffer)?;
        Ok(MessagePack(rmp_serde::from_slice(&buffer)?))
    }
}
