//! Framing and compression checks for the SDK store item stream.

use go_compat_binary::{ReadError, read_uvarint};
use prost::Message as _;
use std::io::{self, BufRead, BufReader, Read, Write};

use super::proto::snapshot_item::Item;
use super::{Error, MAX_ITEM_SIZE, Result, proto};

/// Write one length-delimited snapshot message.
///
/// # Errors
/// Reports items outside the SDK bound or an output error.
pub fn write_item(out: &mut impl Write, item: Item) -> io::Result<()> {
    let item = proto::SnapshotItem { item: Some(item) };
    if item.encoded_len() > MAX_ITEM_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "snapshot item exceeds limit",
        ));
    }
    out.write_all(&item.encode_length_delimited_to_vec())
}

/// Reads one length-delimited item; `None` at a clean end of stream.
///
/// # Errors
/// Rejects malformed lengths, oversize items and protobuf decoding errors.
pub fn read_item(input: &mut impl Read) -> Result<Option<proto::SnapshotItem>> {
    read_item_buffered(input, &mut Vec::new())
}

/// Reuse the caller's item buffer when reading a length-delimited message.
///
/// # Errors
/// Rejects malformed lengths, oversize items and protobuf decoding errors.
pub fn read_item_buffered(
    input: &mut impl Read,
    buf: &mut Vec<u8>,
) -> Result<Option<proto::SnapshotItem>> {
    let len = match read_uvarint(|| {
        let mut byte = [0];
        input.read(&mut byte).map(|n| (n != 0).then_some(byte[0]))
    }) {
        Ok((len, _)) => len,
        Err(failure) => match failure.error {
            ReadError::Eof => return Ok(None),
            ReadError::UnexpectedEof => {
                return Err(Error::Decode("truncated length prefix".into()));
            }
            ReadError::Overflow => return Err(Error::Decode("length prefix overflow".into())),
            ReadError::Reader(error) => return Err(error.into()),
        },
    };
    let len = usize::try_from(len).map_err(|_| Error::Decode("item too large".into()))?;
    if len > MAX_ITEM_SIZE {
        return Err(Error::Decode(format!("item of {len} bytes exceeds limit")));
    }
    buf.resize(len, 0);
    input.read_exact(buf)?;
    proto::SnapshotItem::decode(buf.as_slice())
        .map(Some)
        .map_err(|e| Error::Decode(e.to_string()))
}

/// Adler-32 of everything read through it (the zlib trailer's checksum).
struct Adler32<R> {
    inner: R,
    a: u32,
    b: u32,
}

impl<R: Read> Read for Adler32<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        const MOD: u32 = 65_521;
        let n = self.inner.read(buf)?;
        for block in buf[..n].chunks(5552) {
            for &x in block {
                self.a += u32::from(x);
                self.b += self.a;
            }
            self.a %= MOD;
            self.b %= MOD;
        }
        Ok(n)
    }
}

/// Inflates a zlib stream and, unlike `flate2`'s readers, refuses one
/// that ends early. Go's `compress/zlib` reports `unexpected EOF` when
/// the deflate data or the Adler-32 trailer is cut short; `flate2`
/// reports a clean end of file, so a snapshot without its last bytes
/// would restore.
struct Inflate<R> {
    input: R,
    state: flate2::Decompress,
    done: bool,
}

impl<R: BufRead> Inflate<R> {
    fn new(input: R) -> Self {
        Self {
            input,
            state: flate2::Decompress::new(true),
            done: false,
        }
    }

    /// The reader, positioned after the bytes the zlib stream used.
    fn into_inner(self) -> R {
        self.input
    }
}

impl<R: BufRead> Read for Inflate<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        loop {
            let input = self.input.fill_buf()?;
            let end_of_input = input.is_empty();
            let (used_before, made_before) = (self.state.total_in(), self.state.total_out());
            let status = self
                .state
                .decompress(input, buf, flate2::FlushDecompress::None)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
            let used = usize::try_from(self.state.total_in() - used_before).unwrap_or(0);
            let made = usize::try_from(self.state.total_out() - made_before).unwrap_or(0);
            self.input.consume(used);
            if status == flate2::Status::StreamEnd {
                self.done = true;
                return Ok(made);
            }
            if made > 0 {
                return Ok(made);
            }
            if end_of_input {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "unexpected EOF in the zlib stream",
                ));
            }
        }
    }
}

/// The decompressed item stream of a snapshot's chunks. After the zlib
/// stream only Go's duplicated Adler-32 trailer may follow: cosmos-sdk
/// `StreamWriter.Close` closes its zlib writer twice (the delimited
/// writer closes it, then `Close` closes it again), so every Go snapshot
/// ends with the 4 trailer bytes written a second time. Go's reader stops
/// at the end of the zlib stream. Other trailing bytes and incomplete
/// zlib streams are rejected.
pub struct ItemStream<R: Read> {
    decoder: BufReader<Adler32<Inflate<BufReader<R>>>>,
    remaining: Option<u64>,
}

impl<R: Read> ItemStream<R> {
    /// Decode a trusted local stream. Read to EOF and call `finish`.
    pub fn new(chunks: R) -> Self {
        Self::with_limit(None, chunks)
    }

    /// Decode the chunk stream with an optional total decompressed byte limit.
    pub fn with_limit(remaining: Option<u64>, chunks: R) -> Self {
        Self {
            decoder: BufReader::new(Adler32 {
                inner: Inflate::new(BufReader::new(chunks)),
                a: 1,
                b: 0,
            }),
            remaining,
        }
    }

    /// Check that the caller consumed the last item and verify the trailer.
    ///
    /// # Errors
    /// Rejects incomplete streams and unexpected trailing data.
    pub fn finish(mut self) -> Result<()> {
        // The decoder may have read ahead past a complete item. Dropping
        // the buffer before checking it would lose that unread suffix.
        if self.read(&mut [0])? != 0 {
            return Err(Error::Decode("unread snapshot data".into()));
        }
        let adler = self.decoder.into_inner();
        let checksum = (adler.b << 16) | adler.a;
        let mut rest = Vec::new();
        adler.inner.into_inner().take(5).read_to_end(&mut rest)?;
        if rest.is_empty() || rest == checksum.to_be_bytes() {
            Ok(())
        } else {
            Err(Error::Decode(format!(
                "{} trailing bytes after the zlib stream (only Go's duplicated Adler-32 trailer {checksum:08x} is accepted)",
                if rest.len() > 4 {
                    "more than 4".to_string()
                } else {
                    rest.len().to_string()
                }
            )))
        }
    }
}

impl<R: Read> Read for ItemStream<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(remaining) = self.remaining.as_mut() else {
            return self.decoder.read(buf);
        };
        if buf.is_empty() {
            return Ok(0);
        }
        if *remaining == 0 {
            return if self.decoder.read(&mut [0])? == 0 {
                Ok(0)
            } else {
                Err(io::Error::other(
                    "snapshot exceeds the decompressed byte budget",
                ))
            };
        }
        let len = buf
            .len()
            .min(usize::try_from(*remaining).unwrap_or(usize::MAX));
        let read = self.decoder.read(&mut buf[..len])?;
        *remaining -= read as u64;
        Ok(read)
    }
}
