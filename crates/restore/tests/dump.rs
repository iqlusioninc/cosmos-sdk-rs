//! An SDK dump with two stores, including one empty store.
use std::{fs, path::Path};

use anyhow::{Context as _, Result};
use cosmos_sdk_restore::sync::{self, Added, Refusal};
use cosmos_sdk_restore::{open_with_options, restore_for_sdk};
use cosmos_sdk_snapshots::wire::proto::Metadata;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use multistore::StoreOptions;
use prost::Message as _;
use sha2::{Digest as _, Sha256};

mod common;
use common::{STORES, dump};

#[test]
fn two_profiles_reopen_the_committed_database() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("dump");
    let commit = dump(&source)?;
    let options = StoreOptions {
        node_cache_size: 512,
        ..StoreOptions::default()
    };
    for (label, sdk) in [
        ("hub", SdkVersion::UpstreamV0_53_9),
        ("osmosis", SdkVersion::OsmosisV0_50_14V30),
    ] {
        let destination = temp.path().join(label);
        let result = restore_for_sdk(sdk, &source, 1, &commit.hash, STORES, &destination, options)?;
        assert_eq!(result.commit, commit);
        assert_eq!(result.nodes["bank"], 41);
        assert_eq!(result.nodes["params"], 0);
        let reopened = open_with_options(&destination, STORES, options)?;
        assert_eq!(reopened.last_commit_id()?, commit);
        assert_eq!(reopened.working_hash()?, commit.hash);
        assert_eq!(reopened.get_store("bank")?.get(&[18])?, Some(vec![19]));
    }
    Ok(())
}

#[test]
fn inconsistent_snapshots_are_never_published() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("dump");
    let commit = dump(&source)?;
    let destination = temp.path().join("state");
    let options = StoreOptions::default();
    let check = |sdk, names: &[&str], hash: &[u8]| {
        assert!(restore_for_sdk(sdk, &source, 1, hash, names, &destination, options).is_err());
        assert!(!destination.exists());
    };
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    check(sdk, STORES, &[0; 32]);
    check(sdk, &["bank"], &commit.hash);
    check(
        SdkVersion::Celestia(CelestiaSdk::V0_46),
        STORES,
        &commit.hash,
    );
    fs::write(source.join("1"), [1, 2, 3])?;
    check(sdk, STORES, &commit.hash);
    assert_eq!(fs::read_dir(temp.path())?.count(), 1);
    Ok(())
}

fn advertisement(source: &Path) -> Result<sync::Description> {
    let [offer] = sync::list(source)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("expected one offer"))?;
    Ok(offer)
}

fn receive(
    source: &Path,
    target: &Path,
    offer: &sync::Description,
    sdk: SdkVersion,
) -> Result<sync::Incoming> {
    let mut receiver = offer.clone().validate(sdk)?.receive(target)?;
    assert_eq!(receiver.next_index(), 0);
    assert_eq!(receiver.add_at(0, b"wrong")?, Added::Wrong);
    for index in 0..offer.chunks {
        let chunk =
            sync::chunk(source, offer.height, offer.format, index)?.context("missing chunk")?;
        assert_eq!(receiver.add_at(index + 1, &chunk)?, Added::Wrong);
        assert_eq!(receiver.next_index(), index);
        let expected = if index + 1 == offer.chunks {
            Added::Last
        } else {
            Added::More
        };
        assert_eq!(receiver.add_at(index, &chunk)?, expected);
    }
    assert!(receiver.add_at(offer.chunks, b"extra").is_err());
    assert_eq!(sync::list(target)?, Vec::<sync::Description>::new());
    Ok(receiver)
}

#[test]
fn each_format_three_profile_can_verify_then_serve() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("source");
    fs::create_dir(&source)?;
    let commit = dump(&source.join("1"))?;
    let offer = advertisement(&source)?;
    for (name, sdk) in [
        ("gaia", SdkVersion::UpstreamV0_53_9),
        ("osmosis", SdkVersion::OsmosisV0_50_14V30),
        ("celestia", SdkVersion::Celestia(CelestiaSdk::V0_52_12)),
    ] {
        let root = temp.path().join(name);
        let snapshots = root.join("snapshots");
        let mut receiver = receive(&source, &snapshots, &offer, sdk)?;
        let restored = receiver.restore(
            1,
            &commit.hash,
            STORES,
            &root.join("state"),
            StoreOptions::default(),
        )?;
        assert_eq!(restored.commit, commit);
        assert_eq!(sync::list(&snapshots)?, Vec::<sync::Description>::new());
        receiver.publish()?;
        assert_eq!(advertisement(&snapshots)?, offer);
        assert_eq!(
            sync::chunk(&snapshots, 1, 3, 0)?,
            sync::chunk(&source, 1, 3, 0)?
        );
        assert_eq!(sync::chunk(&snapshots, 1, 3, offer.chunks)?, None);
        assert_eq!(sync::chunk(&snapshots, 1, 2, 0)?, None);
        fs::write(snapshots.join("1/0"), b"changed")?;
        assert!(sync::chunk(&snapshots, 1, 3, 0).is_err());
    }
    Ok(())
}

#[test]
fn incomplete_or_unverified_receivers_cannot_publish() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let source = root.join("source");
    fs::create_dir(&source)?;
    let commit = dump(&source.join("1"))?;
    let offer = advertisement(&source)?;
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    let target = root.join("snapshots");
    let output = root.join("state");
    let opts = StoreOptions::default();
    let mut partial = offer.clone().validate(sdk)?.receive(&target)?;
    assert!(
        partial
            .restore(1, &commit.hash, STORES, &output, opts)
            .is_err()
    );
    partial.discard()?;
    let mut wrong = offer.clone();
    wrong.hash[0] ^= 1;
    let mut invalid = receive(&source, &target, &wrong, sdk)?;
    assert!(
        invalid
            .restore(1, &commit.hash, STORES, &output, opts)
            .is_err()
    );
    assert!(invalid.publish().is_err());
    let mut receiver = receive(&source, &target, &offer, sdk)?;
    assert!(
        receiver
            .restore(2, &commit.hash, STORES, &output, opts)
            .is_err()
    );
    assert!(
        receiver
            .restore(1, &[0; 32], STORES, &output, opts)
            .is_err()
    );
    assert!(!output.exists());
    receiver.restore(1, &commit.hash, STORES, &output, opts)?;
    assert!(
        receiver
            .restore(1, &[0; 32], STORES, &root.join("other"), opts)
            .is_err()
    );
    assert!(receiver.publish().is_err());
    assert_eq!(fs::read_dir(target)?.count(), 0);
    Ok(())
}

#[test]
fn offers_are_isolated_and_the_first_publication_wins() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let source = root.join("source");
    fs::create_dir(&source)?;
    let commit = dump(&source.join("1"))?;
    let offer = advertisement(&source)?;
    let sdk = SdkVersion::UpstreamV0_53_9;
    let target = root.join("snapshots");
    let mut first = receive(&source, &target, &offer, sdk)?;
    let mut second = receive(&source, &target, &offer, sdk)?;
    let options = StoreOptions::default();
    first.restore(1, &commit.hash, STORES, &root.join("first"), options)?;
    second.restore(1, &commit.hash, STORES, &root.join("second"), options)?;
    first.publish()?;
    let marker = target.join("1/marker");
    fs::write(&marker, b"first")?;
    assert!(second.publish().is_err());
    assert_eq!(fs::read(marker)?, b"first");
    assert_eq!(fs::read_dir(&target)?.count(), 1);
    assert!(offer.validate(sdk)?.receive(&target).is_err());
    Ok(())
}

#[test]
fn validate_before_allocating_staging_space() -> Result<()> {
    let temp = tempfile::tempdir()?;
    dump(&temp.path().join("1"))?;
    let offer = advertisement(temp.path())?;
    assert!(matches!(
        offer
            .clone()
            .validate(SdkVersion::Celestia(CelestiaSdk::V0_46)),
        Err(Refusal::Format(3))
    ));
    let mut invalid = [(); 5].map(|()| offer.clone());
    invalid[0].chunks += 1;
    invalid[1].height = u64::MAX;
    invalid[2].metadata = vec![0];
    invalid[3].hash.truncate(31);
    invalid[4].chunks = 16_385;
    invalid[4].metadata = Metadata {
        chunk_hashes: vec![vec![7; 32]; 16_385],
    }
    .encode_to_vec();
    for invalid in invalid {
        assert!(matches!(
            invalid.validate(SdkVersion::UpstreamV0_53_9),
            Err(Refusal::Invalid(_))
        ));
    }
    Ok(())
}

#[test]
fn equal_chunk_hashes_do_not_permit_a_replayed_index() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let data = b"same bytes";
    let offer = sync::Description {
        height: 12,
        format: 3,
        chunks: 2,
        hash: Sha256::digest(data.repeat(2)).to_vec(),
        metadata: Metadata {
            chunk_hashes: vec![Sha256::digest(data).to_vec(); 2],
        }
        .encode_to_vec(),
    };
    let mut receiver = offer
        .validate(SdkVersion::UpstreamV0_53_9)?
        .receive(temp.path())?;
    assert_eq!(receiver.add_at(0, data)?, Added::More);
    assert_eq!(receiver.add_at(0, data)?, Added::Wrong);
    assert_eq!(receiver.next_index(), 1);
    assert_eq!(receiver.add_at(1, data)?, Added::Last);
    drop(receiver);
    assert_eq!(fs::read_dir(temp.path())?.count(), 0);
    Ok(())
}

#[cfg(unix)]
#[test]
fn serve_only_canonical_directories() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    dump(&root.join("01"))?;
    std::os::unix::fs::symlink("01", root.join("1"))?;
    assert_eq!(sync::list(root)?, Vec::<sync::Description>::new());
    assert!(sync::chunk(root, 1, 3, 0).is_err());
    Ok(())
}

#[test]
fn interrupted_install_rechecks_the_existing_dump_without_overwriting_it() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let source = root.join("snapshots");
    fs::create_dir(&source)?;
    let commit = dump(&source.join("1"))?;
    let offer = advertisement(&source)?;
    let sdk = SdkVersion::UpstreamV0_53_9;
    let resume = || offer.clone().validate(sdk)?.resume(&source);
    let marker = source.join("1/marker");
    fs::write(&marker, b"first")?;
    resume()?.discard()?;
    assert!(resume()?.publish().is_err());
    let mut different = offer.clone();
    different.hash[0] ^= 1;
    assert!(different.validate(sdk)?.resume(&source).is_err());
    let chunks = (0..offer.chunks)
        .map(|i| sync::chunk(&source, 1, 3, i)?.context("missing chunk"))
        .collect::<Result<Vec<_>>>()?;
    let receive_again = || -> Result<sync::Incoming> {
        let mut recovered = resume()?;
        assert_eq!(recovered.add_at(0, b"wrong")?, Added::Wrong);
        assert_eq!(recovered.next_index(), 0);
        for (index, chunk) in (0..offer.chunks).zip(&chunks) {
            let result = recovered.add_at(index, chunk)?;
            assert_eq!(
                result,
                if index + 1 == offer.chunks {
                    Added::Last
                } else {
                    Added::More
                }
            );
        }
        Ok(recovered)
    };
    let options = StoreOptions::default();
    let destination = root.join("installed");
    let mut recovered = receive_again()?;
    assert!(
        recovered
            .restore(1, &[8; 32], STORES, &destination, options)
            .is_err()
    );
    assert!(!destination.exists());
    assert!(recovered.publish().is_err());
    let mut recovered = receive_again()?;
    recovered.restore(1, &commit.hash, STORES, &destination, options)?;
    recovered.publish()?;
    assert_eq!(fs::read(&marker)?, b"first");

    let mut corrupt = resume()?;
    fs::write(source.join("1/0"), b"damaged")?;
    for (index, chunk) in (0..offer.chunks).zip(&chunks) {
        corrupt.add_at(index, chunk)?;
    }
    assert!(
        corrupt
            .restore(1, &commit.hash, STORES, &root.join("invalid"), options)
            .is_err()
    );
    corrupt.discard()?;
    assert_eq!(fs::read(source.join("1/0"))?, b"damaged");
    assert_eq!(fs::read(marker)?, b"first");
    Ok(())
}
