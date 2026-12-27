//! The bits-and-blooms binary bitset format used by the Go SDK.

use alloc::vec::Vec;

/// Number of bits in an SDK missed-block chunk.
pub const CHUNK_BITS: i64 = 1024;
const HEADER: usize = 8;
const LENGTH: [u8; HEADER] = CHUNK_BITS.to_be_bytes();
const WORDS: usize = 16;
/// Big-endian bit length followed by sixteen big-endian words.
pub const CHUNK_BYTES: usize = HEADER + WORDS * 8;

/// Malformed bitset or a bit outside the chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidChunk;

impl core::fmt::Display for InvalidChunk {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("failed to decode bitmap chunk")
    }
}

impl core::error::Error for InvalidChunk {}

/// A 1024-bit chunk. Decoding never allocates based on the stored bit length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk([u8; CHUNK_BYTES]);

impl Default for Chunk {
    fn default() -> Self {
        let mut bytes = [0; CHUNK_BYTES];
        bytes[..HEADER].copy_from_slice(&LENGTH);
        Self(bytes)
    }
}

impl Chunk {
    /// Decode the bitset as in the Celestia keeper. Copy up to sixteen
    /// declared words, pad shorter bitsets, and encode a fresh 1024-bit
    /// header on the next write.
    ///
    /// # Errors
    ///
    /// The header and every word needed from the stored bitset must exist.
    pub fn from_bitset(bytes: &[u8]) -> Result<Self, InvalidChunk> {
        let header = bytes.first_chunk::<HEADER>().ok_or(InvalidChunk)?;
        let bits = u64::from_be_bytes(*header);
        let words = usize::try_from(bits.div_ceil(64))
            .unwrap_or(WORDS)
            .min(WORDS);
        let end = HEADER + words * 8;
        let mut result = Self::default();
        result.0[HEADER..end].copy_from_slice(bytes.get(HEADER..end).ok_or(InvalidChunk)?);
        Ok(result)
    }

    /// Read an existing fixed-size record, retaining the original header
    /// bytes on edits. This preserves Gaia's existing fixed-size codec.
    ///
    /// # Errors
    ///
    /// The input must contain exactly one complete record.
    pub fn from_fixed(bytes: &[u8]) -> Result<Self, InvalidChunk> {
        Ok(Self(bytes.try_into().map_err(|_| InvalidChunk)?))
    }

    /// Require both the canonical header and a complete fixed-size chunk.
    ///
    /// # Errors
    ///
    /// A noncanonical length or header is invalid for strict replay.
    pub fn from_canonical(bytes: &[u8]) -> Result<Self, InvalidChunk> {
        let chunk = Self::from_fixed(bytes)?;
        if !chunk.0.starts_with(&LENGTH) {
            return Err(InvalidChunk);
        }
        Ok(chunk)
    }

    /// Encoded bytes for a store write.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        self.0.to_vec()
    }

    fn location(bit: usize) -> Result<(usize, u8), InvalidChunk> {
        if bit >= WORDS * 64 {
            return Err(InvalidChunk);
        }
        // Bit zero is the least significant bit of the first big-endian word.
        Ok((HEADER + ((bit / 8) ^ 7), 1 << (bit % 8)))
    }

    /// Read a zero-based bit within the chunk.
    ///
    /// # Errors
    ///
    /// Fails when the bit is outside this chunk.
    pub fn get(&self, bit: usize) -> Result<bool, InvalidChunk> {
        let (byte, mask) = Self::location(bit)?;
        Ok(self.0[byte] & mask != 0)
    }

    /// Record a vote and return whether its previous value changed.
    ///
    /// # Errors
    ///
    /// Fails when the bit is outside this chunk, leaving the bytes intact.
    pub fn set(&mut self, bit: usize, missed: bool) -> Result<bool, InvalidChunk> {
        let (byte, mask) = Self::location(bit)?;
        if (self.0[byte] & mask != 0) == missed {
            return Ok(false);
        }
        self.0[byte] ^= mask;
        Ok(true)
    }
}
