//! Size-bounded file reads and gzip decoding.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

/// Open a snapshot input as a regular file, rejecting links and special
/// files. The caller must bound the stream as it reads.
///
/// # Errors
/// Returns an I/O error for irregular, missing or inaccessible files.
pub fn open_snapshot_file(path: &Path) -> io::Result<fs::File> {
    ensure_regular(&fs::symlink_metadata(path)?)?;
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};
        // A replacement between the metadata check and open must not make
        // this read follow a link or wait for the other end of a pipe.
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        fs::File::from(open(path, flags, Mode::empty())?)
    };
    #[cfg(not(unix))]
    let file = fs::File::open(path)?;
    let metadata = file.metadata()?;
    ensure_regular(&metadata)?;
    Ok(file)
}

/// Read a nonempty descriptor, chunk or restored extension file from a
/// caller-selected directory. The caller authenticates the returned bytes.
/// Refuse links and special files before reading, and bound the read even
/// when another writer changes the length.
///
/// # Errors
/// Returns an I/O error for a missing, irregular, empty or oversized file.
pub fn read_snapshot_file(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut file = open_snapshot_file(path)?;
    let metadata = file.metadata()?;
    let len = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
    if !(1..=limit).contains(&len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid snapshot file size",
        ));
    }
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes)?;
    if file.read(&mut [0])? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "snapshot file grew during read",
        ));
    }
    Ok(bytes)
}

fn ensure_regular(metadata: &fs::Metadata) -> io::Result<()> {
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a regular snapshot file",
        ));
    }
    Ok(())
}

/// Decode one nonempty gzip member, as used by format-1 Wasm extensions
/// inside an SDK snapshot. Each application supplies its own byte budget
/// and checks the result against the code hash in its restored store.
///
/// # Errors
/// Returns an error for invalid, empty, oversized or concatenated members.
pub fn decode_gzip_extension(payload: &[u8], limit: usize) -> io::Result<Vec<u8>> {
    // The BufRead decoder leaves the first byte after the trailer unread.
    let mut decoder = flate2::bufread::GzDecoder::new(payload);
    let mut data = Vec::new();
    let end = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    decoder.by_ref().take(end).read_to_end(&mut data)?;
    if !(1..=limit).contains(&data.len()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid decoded extension size",
        ));
    }
    if !decoder.into_inner().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "extra bytes after gzip extension",
        ));
    }
    Ok(data)
}
