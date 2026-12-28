//! Read the stream emitted by the SDK's "snapshots dump" command.
//! Only the descriptor and the advertised numbered files are accepted.
//! Archive names, permissions, link targets and owners are never applied.

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use cosmos_sdk_snapshots::wire::proto;
use cosmos_sdk_snapshots::{CHUNK_SIZE, open_snapshot_file};
use cosmos_sdk_version::SdkVersion;
use flate2::bufread::GzDecoder;
use prost::Message as _;
use tar::Archive;

use crate::DESCRIPTOR_FILE;
use crate::sync::{Added, Description, Incoming};

const DESCRIPTOR_BYTES_MAX: usize = 1 << 20;
const TAR_BLOCK: usize = 512;

fn read_entry(
    entries: &mut tar::Entries<'_, impl std::io::Read>,
    expected: &str,
    limit: usize,
    buffer: &mut Vec<u8>,
) -> Result<()> {
    let mut entry = entries.next().context("missing SDK archive entry")??;
    ensure!(
        entry.header().entry_type().is_file(),
        "expected a regular SDK archive entry"
    );
    ensure!(
        entry.path_bytes().as_ref() == expected.as_bytes(),
        "expected archive entry {expected}"
    );
    let size = usize::try_from(entry.size())?;
    ensure!(
        (1..=limit).contains(&size),
        "invalid size for archive entry {expected}"
    );
    buffer.resize(size, 0);
    entry.read_exact(buffer)?;
    Ok(())
}

pub(super) fn receive(
    sdk: SdkVersion,
    archive: &Path,
    height: u64,
    directory: &Path,
) -> Result<Incoming> {
    let input = BufReader::new(open_snapshot_file(archive)?);
    let mut tar = Archive::new(GzDecoder::new(input));
    let incoming = {
        // Raw iteration exposes extended headers and sparse entries so
        // we can reject them before processing any auxiliary payload.
        let mut entries = tar.entries()?.raw(true);
        let mut buffer = Vec::new();
        read_entry(
            &mut entries,
            DESCRIPTOR_FILE,
            DESCRIPTOR_BYTES_MAX,
            &mut buffer,
        )?;
        let snapshot = proto::Snapshot::decode(buffer.as_slice())?;
        ensure!(snapshot.height == height, "unexpected archive height");
        let offer = Description {
            height,
            format: snapshot.format,
            chunks: snapshot.chunks,
            hash: snapshot.hash,
            metadata: snapshot
                .metadata
                .context("missing snapshot metadata")?
                .encode_to_vec(),
        };
        let mut incoming = offer.validate(sdk)?.receive(directory)?;
        for index in 0..snapshot.chunks {
            read_entry(&mut entries, &index.to_string(), CHUNK_SIZE, &mut buffer)?;
            ensure!(
                incoming.add_at(index, &buffer)? != Added::Wrong,
                "invalid snapshot chunk {index}"
            );
        }
        ensure!(
            entries.next().transpose()?.is_none(),
            "extra SDK archive entry"
        );
        incoming
    };

    // Go writes two zero blocks. The iterator consumed the first. Read
    // through gzip EOF to verify the CRC, size and absence of extra members.
    let mut decoder = tar.into_inner();
    let mut end = [0; TAR_BLOCK];
    decoder.read_exact(&mut end)?;
    ensure!(end == [0; TAR_BLOCK], "invalid SDK tar trailer");
    ensure!(decoder.read(&mut end)? == 0, "trailing SDK tar bytes");
    ensure!(
        decoder.into_inner().fill_buf()?.is_empty(),
        "trailing SDK gzip bytes"
    );
    Ok(incoming)
}
