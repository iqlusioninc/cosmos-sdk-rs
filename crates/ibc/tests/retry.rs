//! Check timeout retries against the keeper's recorded transfer and store.
use cosmos_sdk_ibc::forward::{
    MemoRules, PacketForwardVersion, remaining_after_retry, timeout_timestamp,
};

#[test]
fn retries_follow_the_linked_keeper() -> Result<(), Box<dyn std::error::Error>> {
    use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
    for &version in PacketForwardVersion::SUPPORTED {
        let table = match version {
            PacketForwardVersion::UpstreamV6_1_2 => continue,
            UpstreamV8_2_0 | UpstreamV10_6_0 => include_str!("retry-upstream.tsv"),
            CelestiaV8_2_1 => include_str!("retry-celestia.tsv"),
        };
        let rules = MemoRules::for_release(version).ok_or("unrecognized retry keeper")?;
        assert_eq!(table.lines().count(), 78);
        for row in table.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let retries = fields.get(1).ok_or("missing counter")?.parse::<i32>()?;
            let remaining = remaining_after_retry(retries, "channel-7", "transfer");
            if let ["stop", _, want] = fields.as_slice() {
                let error = remaining.err().ok_or("expected exhausted counter")?;
                assert_eq!(hex::encode(error), *want);
                continue;
            }
            let after = remaining?;
            let input =
                hex::decode(fields.get(2).ok_or("missing memo")?).map_err(|e| e.to_string())?;
            let next = rules.retry_next(&input);
            match fields.as_slice() {
                ["sent", _, _, memo, left, timeout] => {
                    assert_eq!(after, left.parse::<i32>()?);
                    assert_eq!(
                        timeout_timestamp(123_000_000_456, 9_876_543_210),
                        timeout.parse::<u64>()?
                    );
                    let out = next?.transpose()?.unwrap_or_default();
                    assert_eq!(hex::encode(out), *memo, "{version:?} {row}");
                }
                ["error", _, _, want] => {
                    let message = match next {
                        Err(err) => format!("error unmarshaling memo json: {err}"),
                        Ok(Some(Err(err))) => format!("{err}: failed to marshal JSON bytes"),
                        Ok(_) => return Err(format!("expected retry error for {row}").into()),
                    };
                    assert_eq!(hex::encode(message), *want, "{version:?} {row}");
                }
                _ => return Err(format!("unknown record {row}").into()),
            }
        }
    }
    Ok(())
}
