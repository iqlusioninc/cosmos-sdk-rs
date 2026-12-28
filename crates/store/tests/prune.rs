//! `BeginBlock` expiration cases from the pinned Go keepers.
use cosmos_sdk_store::grants::{self, ExpiredAuthorization, Expiry};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

const TIME: &[u8] = b"2026-12-27T16:00:00.000000123";

#[test]
fn deletion_traces_use_the_selected_keepers_limit() -> Result<(), Box<dyn std::error::Error>> {
    for &version in SdkVersion::SUPPORTED {
        let cases = match version {
            SdkVersion::Celestia(CelestiaSdk::V0_46)
            | SdkVersion::OsmosisV0_50_14V30
            | SdkVersion::UpstreamV0_53_9 => include_str!("fixtures/authz-all.tsv"),
            SdkVersion::Celestia(_) => include_str!("fixtures/authz-capped.tsv"),
        };
        let limit = grants::begin_block_limit(version).unwrap_or(usize::MAX);
        for line in cases.lines() {
            let counts = line
                .split('\t')
                .map(str::parse::<usize>)
                .collect::<Result<Vec<_>, _>>()?;
            let &[due, expected, writes] = counts.as_slice() else {
                return Err("bad trace".into());
            };
            let mut deleted = Vec::new();
            let mut rows = 0;
            for i in 0..due.min(limit) {
                let mut owner = vec![20];
                owner.extend([u8::try_from(i + 1)?; 20]);
                let mut delegate = vec![32];
                delegate.extend([0x5a; 32]);
                let key = grants::authorization_expiry(TIME, &owner, &delegate);
                let urls = &["/a", "/b"][..i % 3];
                let row = ExpiredAuthorization::parse(&key).ok_or("invalid key")?;
                let before = deleted.len();
                row.delete(urls, |k| {
                    deleted.push(k.to_vec());
                    Ok::<(), &'static str>(())
                })?;
                assert_eq!(deleted.get(before), Some(&key));
                for (j, url) in urls.iter().enumerate() {
                    let primary = grants::authorization(&owner, &delegate, url.as_bytes());
                    assert_eq!(deleted.get(before + 1 + j), Some(&primary));
                }
                rows += 1;
            }
            assert_eq!(
                (rows, deleted.len()),
                (expected, writes),
                "{version:?} {due}"
            );
        }
    }
    Ok(())
}

#[test]
fn queue_entries_are_exact_and_delete_stops_at_the_first_error() -> Result<(), &'static str> {
    let mut key = grants::authorization_expiry(TIME, &[2, 1, 2], &[1, 4]);
    assert!(key > Expiry::Authz.scan_end(TIME));
    for end in 0..key.len() {
        assert!(ExpiredAuthorization::parse(&key[..end]).is_none());
    }
    let item = ExpiredAuthorization::parse(&key).ok_or("missing queue item")?;
    let mut deleted = Vec::new();
    let result = item.delete(["/a", "/b", "/c"], |k| {
        deleted.push(k.to_vec());
        if deleted.len() == 2 {
            Err("failed")
        } else {
            Ok(())
        }
    });
    assert_eq!(result, Err("failed"));
    assert_eq!(
        deleted,
        [key.clone(), b"\x01\x02\x01\x02\x01\x04/a".to_vec()]
    );
    for (owner, delegate) in [([0, 1], [1, 2]), ([1, 2], [0, 1])] {
        let invalid = grants::authorization_expiry(TIME, &owner, &delegate);
        assert!(ExpiredAuthorization::parse(&invalid).is_none());
    }
    key.push(0);
    assert!(ExpiredAuthorization::parse(&key).is_none());
    key.pop();
    key[0] = Expiry::Feegrant.prefix();
    assert!(ExpiredAuthorization::parse(&key).is_none());
    key[0] = Expiry::Authz.prefix();
    key[1] = b'x';
    assert!(ExpiredAuthorization::parse(&key).is_none());
    Ok(())
}
