use crate::store::ContentId;
use async_trait::async_trait;
use libp2p::{
    futures::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    request_response::Codec,
    StreamProtocol,
};
use std::io;

pub const PROTOCOL: StreamProtocol = StreamProtocol::new("/anonchamed/content/1");

#[derive(Clone)]
pub struct ContentCodec(pub usize);

#[async_trait]
impl Codec for ContentCodec {
    type Protocol = StreamProtocol;
    type Request = ContentId;
    type Response = Option<Vec<u8>>;

    async fn read_request<T>(&mut self, _: &StreamProtocol, io: &mut T) -> io::Result<ContentId>
    where
        T: AsyncRead + Unpin + Send,
    {
        let mut digest = [0; 32];
        io.read_exact(&mut digest).await?;
        Ok(ContentId(digest))
    }

    async fn read_response<T>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
    ) -> io::Result<Self::Response>
    where
        T: AsyncRead + Unpin + Send,
    {
        let mut status = [0];
        io.read_exact(&mut status).await?;
        match status[0] {
            0 => Ok(None),
            1 => {
                let mut length = [0; 4];
                io.read_exact(&mut length).await?;
                let length = u32::from_be_bytes(length) as usize;
                if length > self.0 {
                    return Err(invalid_frame("response exceeds the size limit"));
                }
                let mut bytes = vec![0; length];
                io.read_exact(&mut bytes).await?;
                Ok(Some(bytes))
            }
            _ => Err(invalid_frame("unknown response status")),
        }
    }

    async fn write_request<T>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        request: ContentId,
    ) -> io::Result<()>
    where
        T: AsyncWrite + Unpin + Send,
    {
        io.write_all(&request.0).await
    }

    async fn write_response<T>(
        &mut self,
        _: &StreamProtocol,
        io: &mut T,
        response: Self::Response,
    ) -> io::Result<()>
    where
        T: AsyncWrite + Unpin + Send,
    {
        let Some(bytes) = response else {
            return io.write_all(&[0]).await;
        };
        if bytes.len() > self.0 {
            return Err(invalid_frame("response exceeds the size limit"));
        }
        io.write_all(&[1]).await?;
        io.write_all(&(bytes.len() as u32).to_be_bytes()).await?;
        io.write_all(&bytes).await
    }
}

fn invalid_frame(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use libp2p::futures::io::Cursor;

    #[tokio::test]
    async fn rejects_oversized_and_truncated_responses() {
        let mut codec = ContentCodec(3);
        let oversized_header = [1, 0, 0, 0, 4];
        let error = codec
            .read_response(&PROTOCOL, &mut Cursor::new(oversized_header))
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        let truncated = [1, 0, 0, 0, 3, b'a'];
        assert!(codec
            .read_response(&PROTOCOL, &mut Cursor::new(truncated))
            .await
            .is_err());

        let mut encoded = Cursor::new(Vec::new());
        codec
            .write_response(&PROTOCOL, &mut encoded, Some(b"abc".to_vec()))
            .await
            .unwrap();
        encoded.set_position(0);
        assert_eq!(
            codec.read_response(&PROTOCOL, &mut encoded).await.unwrap(),
            Some(b"abc".to_vec())
        );
    }
}
