//! Go stream framing at the SDK snapshot size boundary.

use cosmos_sdk_snapshots::wire::{Error, MAX_ITEM_SIZE, read_item, read_item_buffered};
use std::io::{self, Read};

#[test]
fn prefix_eof_and_single_item_boundaries() -> Result<(), Error> {
    let mut bytes = [0x80, 0x00, 0x00].as_slice();
    // A non-minimal zero-length item leaves the next frame untouched.
    let first = read_item(&mut bytes)?.ok_or_else(|| Error::Decode("missing item".into()))?;
    assert!(first.item.is_none());
    assert_eq!(bytes, [0]);
    assert!(read_item(&mut bytes)?.is_some());
    assert!(read_item(&mut bytes)?.is_none());
    for len in 1..10 {
        let mut truncated = &[0x80; 9][..len];
        assert!(matches!(
            read_item(&mut truncated),
            Err(Error::Decode(detail)) if detail == "truncated length prefix"
        ));
    }
    Ok(())
}

#[test]
fn tenth_byte_overflow_leaves_the_next_byte_for_the_caller() {
    for last in [2, 127, 128, 255] {
        let mut bytes = [0x80; 11];
        bytes[9] = last;
        bytes[10] = 17;
        let mut input = bytes.as_slice();
        let mut buffer = vec![9, 8];
        assert!(matches!(
            read_item_buffered(&mut input, &mut buffer),
            Err(Error::Decode(detail)) if detail == "length prefix overflow"
        ));
        assert_eq!(input, [17]);
        assert_eq!(buffer, [9, 8]);
    }
}

#[test]
fn over_limit_does_not_grow_the_buffer_or_read_a_payload() -> Result<(), Box<dyn std::error::Error>>
{
    let mut bytes = Vec::new();
    prost::encode_length_delimiter(MAX_ITEM_SIZE + 1, &mut bytes)?;
    bytes.push(42);
    let mut input = bytes.as_slice();
    let mut buffer = Vec::new();
    assert!(matches!(
        read_item_buffered(&mut input, &mut buffer),
        Err(Error::Decode(detail)) if detail == "item of 64000001 bytes exceeds limit"
    ));
    assert_eq!(input, [42]);
    assert_eq!(buffer.capacity(), 0);
    Ok(())
}

#[test]
fn preserves_a_reader_error_during_a_length() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }
    let mut input = [0x80].as_slice().chain(Broken);
    assert!(matches!(
        read_item(&mut input),
        Err(Error::Io(error)) if error.kind() == io::ErrorKind::ConnectionReset
    ));
}
