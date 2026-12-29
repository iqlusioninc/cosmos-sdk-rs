//! Packet-forward middleware v8.2.0 and v10.6.0 keeper outputs.
use cosmos_sdk_ibc::forward::{
    DEFAULT_FORWARD_TIMEOUT_NS, MODULE_NAME, STORE_KEY, receiver_address, refund_packet_key,
    timeout_and_retries, timeout_timestamp,
};

#[test]
fn module_values_match_both_packet_forward_versions() -> Result<(), String> {
    let mut counts = [0; 3];
    for line in include_str!("forward.tsv").lines() {
        let columns: Vec<_> = line.split('\t').collect();
        match columns.as_slice() {
            ["config", module, store, timeout] => {
                assert_eq!(MODULE_NAME, *module);
                assert_eq!(STORE_KEY, *store);
                assert_eq!(DEFAULT_FORWARD_TIMEOUT_NS.to_string(), *timeout);
                counts[0] += 1;
            }
            ["receiver", channel, sender, want] => {
                let raw = hex::decode(sender).map_err(|err| err.to_string())?;
                let address = receiver_address(channel.as_bytes(), &raw);
                assert_eq!(hex::encode(address), *want);
                counts[1] += 1;
            }
            ["key", channel, port, sequence, want] => {
                let sequence = sequence.parse::<u64>().map_err(|err| err.to_string())?;
                let key = refund_packet_key(channel, port, sequence);
                assert_eq!(hex::encode(key), *want);
                counts[2] += 1;
            }
            _ => return Err(format!("malformed row {line}")),
        }
    }
    assert_eq!(counts, [1, 21, 24]);
    Ok(())
}

#[test]
fn duration_and_retries_use_independent_fallbacks() {
    assert_eq!(timeout_and_retries(0, None, 90, 3), (90, 3));
    assert_eq!(timeout_and_retries(-1, Some(0), 90, 3), (90, 0));
    assert_eq!(timeout_and_retries(1, None, 90, 3), (1, 3));
    assert_eq!(timeout_and_retries(1, Some(2), 90, 3), (1, 2));
    assert_eq!(timeout_timestamp(-1, 1), 0);
    assert_eq!(timeout_timestamp(i128::from(u64::MAX), 2), 1);
    assert_eq!(
        timeout_timestamp(1_798_382_548_729_522_086, 86_400_000_000_000),
        1_798_468_948_729_522_086
    );
}

// Use the actual JSONObject unmarshal/marshal cycle on each Go branch.
#[test]
fn next_value_matches_both_packet_forward_versions() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_ibc::forward::marshal_next;
    use cosmos_sdk_json::decode::parse;

    let rows = include_str!("forward-next.tsv");
    assert_eq!(rows.lines().count(), 28);
    for (index, row) in rows.lines().enumerate() {
        let (wire, expected) = row.split_once('\t').ok_or(row)?;
        let wire = hex::decode(wire).map_err(|e| e.to_string())?;
        // A decoded member's span is relative to the original memo.
        let mut memo = b"  \n ".to_vec();
        memo.extend_from_slice(&wire);
        let value = parse(&memo)?;
        let result = marshal_next(&value, &memo);
        if let Some(error) = expected.strip_prefix("err:") {
            assert_eq!(result, Err(error.to_owned()), "case {index}");
        } else {
            assert_eq!(hex::encode(result?), expected, "case {index}");
        }
    }
    Ok(())
}

#[test]
fn next_object_preserves_deep_array_order() -> Result<(), String> {
    use cosmos_sdk_ibc::forward::marshal_next;
    use cosmos_sdk_json::decode::{MAX_NESTING_DEPTH, parse};
    let depth = MAX_NESTING_DEPTH - 2;
    let text = format!(
        r#"{{"a":{}{{"x":0,"z":1.50,"x":2}}{}}}"#,
        "[".repeat(depth),
        "]".repeat(depth)
    );
    let expected = text.replace(r#""x":0,"z":1.50"#, r#""z":1.5"#);
    let value = parse(text.as_bytes())?;
    let actual = marshal_next(&value, text.as_bytes())?;
    assert_eq!(actual, expected.as_bytes());
    Ok(())
}
