//! Transfer module hash decoding and the key prefix for each IBC release.
use cosmos_sdk_ibc::{
    IbcGo,
    transfer::{parse_hex_hash, voucher_hash},
};

#[test]
fn trace_hashes_match_go_byte_for_byte() -> Result<(), String> {
    let rows = include_str!("hashes.tsv");
    assert_eq!(rows.lines().count(), 274);
    for row in rows.lines() {
        let columns = row.split('\t').collect::<Vec<_>>();
        let &[input, status, expected] = columns.as_slice() else {
            return Err(format!("bad hash row {row}"));
        };
        let input = hex::decode(input.strip_prefix("0x").ok_or("missing prefix")?)
            .map_err(|err| err.to_string())?;
        let (actual_status, bytes) = match parse_hex_hash(&input) {
            Ok(bytes) => ("ok", bytes),
            Err(err) => ("error", err.to_string().into_bytes()),
        };
        assert_eq!(status, actual_status, "{row}");
        assert_eq!(expected, format!("0x{}", hex::encode(&bytes)), "{row}");
    }
    Ok(())
}

#[test]
fn local_voucher_names_and_versioned_store_keys() -> Result<(), String> {
    for native in ["uatom", "factory/sender/share", "IBC/abc", "ibc-denom"] {
        assert_eq!(voucher_hash(native).map_err(|err| err.to_string())?, None);
    }
    for bad in ["ibc", "ibc/", "ibc/ ", "ibc/aa", "ibc/zzf"] {
        assert!(voucher_hash(bad).is_err());
    }
    let name = format!("ibc/{}", "bA".repeat(32));
    let hash = voucher_hash(&name)
        .map_err(|err| err.to_string())?
        .ok_or("no hash")?;
    assert_eq!(hash, [0xba; 32]);
    for (version, prefix) in [(IbcGo::V8, 2u8), (IbcGo::V10, 3)] {
        assert_eq!(version.denom_prefix(), &[prefix]);
        assert_eq!(version.denom_key(&hash), [&[prefix][..], &hash].concat());
        assert_eq!(version.denom_key(&[]), &[prefix]);
    }
    Ok(())
}

#[test]
fn hash_length_does_not_hide_bad_digits() {
    use cosmos_sdk_ibc::transfer::TraceHashError;
    for len in [63, 64, 65, 1024] {
        for offset in [0, 1, len - 2, len - 1] {
            let mut bytes = vec![b'a'; len];
            bytes[offset] = b'?';
            assert_eq!(
                parse_hex_hash(&bytes),
                Err(TraceHashError::InvalidByte(b'?'))
            );
        }
    }
}
