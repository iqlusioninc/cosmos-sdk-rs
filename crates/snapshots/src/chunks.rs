//! Split an SDK snapshot stream into consecutive files while hashing it.

use sha2::{Digest as _, Sha256};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Size in bytes of a full Cosmos SDK snapshot chunk.
pub const CHUNK_SIZE: usize = 10_000_000;

/// Check a chunk's size and SHA-256 digest against its descriptor.
#[must_use]
pub fn chunk_matches(bytes: &[u8], expected: &[u8]) -> bool {
    (1..=CHUNK_SIZE).contains(&bytes.len()) && Sha256::digest(bytes).as_slice() == expected
}

/// Read a numbered chunk from a snapshot directory. Check its size and
/// checksum before handing it to the importer or peer transport.
///
/// # Errors
/// Returns an error for an invalid file, I/O failure or digest mismatch.
pub fn read_chunk(dir: &Path, index: usize, expected: &[u8]) -> io::Result<Vec<u8>> {
    let bytes = crate::read_snapshot_file(&dir.join(index.to_string()), CHUNK_SIZE)?;
    if !chunk_matches(&bytes, expected) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("chunk {index} hash mismatch"),
        ));
    }
    Ok(bytes)
}

/// Digests of the exact bytes emitted by a completed writer.
#[derive(Debug, PartialEq, Eq)]
pub struct ChunkHashes {
    /// SHA-256 of all chunks concatenated in file order.
    pub hash: Vec<u8>,
    /// SHA-256 of each chunk, starting at file 0.
    pub chunk_hashes: Vec<Vec<u8>>,
}

/// Writes compressed bytes to files 0, 1, ... in a private dump directory.
/// The caller publishes metadata only after a successful finish.
pub struct ChunkWriter<'a> {
    dir: &'a Path,
    size: usize,
    cancel: &'a AtomicBool,
    file: Option<(BufWriter<File>, usize)>,
    hash: Sha256,
    all: Sha256,
    hashes: Vec<Vec<u8>>,
}

impl<'a> ChunkWriter<'a> {
    /// Open the first file lazily. As in the Celestia writer, a zero
    /// requested chunk size is treated as a one-byte chunk.
    #[must_use]
    pub fn new(dir: &'a Path, size: usize, cancel: &'a AtomicBool) -> Self {
        Self {
            dir,
            size: size.max(1),
            cancel,
            file: None,
            hash: Sha256::new(),
            all: Sha256::new(),
            hashes: vec![],
        }
    }

    fn close(&mut self) -> io::Result<()> {
        if let Some((mut file, _)) = self.file.take() {
            file.flush()?;
            let hash = core::mem::take(&mut self.hash).finalize();
            self.hashes.push(hash.to_vec());
        }
        Ok(())
    }

    /// Flush the final partial file without adding an empty trailer.
    ///
    /// # Errors
    /// Propagates write errors before returning any digests.
    pub fn finish(mut self) -> io::Result<ChunkHashes> {
        self.close()?;
        Ok(ChunkHashes {
            hash: self.all.finalize().to_vec(),
            chunk_hashes: self.hashes,
        })
    }
}

impl Write for ChunkWriter<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("snapshot cancelled"));
        }
        if self.file.as_ref().is_some_and(|(_, room)| *room == 0) {
            self.close()?;
        }
        let (file, room) = if let Some(current) = &mut self.file {
            current
        } else {
            let file = File::create_new(self.dir.join(self.hashes.len().to_string()))?;
            self.file.insert((BufWriter::new(file), self.size))
        };
        let part = &data[..data.len().min(*room)];
        file.write_all(part)?;
        *room -= part.len();
        self.hash.update(part);
        self.all.update(part);
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some((file, _)) = &mut self.file {
            file.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail by panicking")]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn cuts_chunks_of_the_same_size() {
        for (length, chunks) in [(0u8, 0), (1, 1), (4, 1), (5, 2), (8, 2), (9, 3)] {
            let dir = tempfile::tempdir().unwrap();
            let bytes: Vec<u8> = (0..length).collect();
            let cancel = AtomicBool::new(false);
            let mut out = ChunkWriter::new(dir.path(), 4, &cancel);
            for part in bytes.chunks(3) {
                out.write_all(part).unwrap();
            }
            let summary = out.finish().unwrap();
            assert_eq!(summary.chunk_hashes.len(), chunks);
            assert_eq!(summary.hash, Sha256::digest(&bytes).to_vec());
            let hashes = summary.chunk_hashes;
            for (i, chunk) in bytes.chunks(4).enumerate() {
                assert_eq!(fs::read(dir.path().join(i.to_string())).unwrap(), chunk);
                assert_eq!(hashes[i], Sha256::digest(chunk).to_vec());
            }
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), hashes.len());
        }
    }

    #[test]
    fn stops_between_chunks_without_overwriting_files() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let cancel = AtomicBool::new(false);
        let mut out = ChunkWriter::new(dir.path(), 0, &cancel);
        out.write_all(b"a")?;
        out.flush()?;
        assert_eq!(fs::read(dir.path().join("0"))?, b"a");
        cancel.store(true, Ordering::Relaxed);
        assert!(out.write_all(b"b").is_err());
        assert!(!dir.path().join("1").exists());
        cancel.store(false, Ordering::Relaxed);
        fs::write(dir.path().join("1"), b"existing")?;
        assert!(out.write_all(b"b").is_err());
        assert_eq!(fs::read(dir.path().join("1"))?, b"existing");
        Ok(())
    }
}
