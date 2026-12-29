//! Wasmd keeper outputs captured from the Gaia and Osmosis Go builds.
use cosmos_sdk_wasmd::events::{contract_attributes, custom_type, event_costs, reply_costs};

fn decode(input: &str) -> Result<String, String> {
    let bytes =
        hex::decode(input.strip_prefix('x').ok_or("bad input")?).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[test]
fn custom_events_match_both_keepers() -> Result<(), String> {
    let mut count = 0;
    for row in include_str!("fixtures/events.tsv")
        .lines()
        .filter(|row| !row.starts_with("gas\t"))
    {
        let columns: Vec<_> = row.split('\t').collect();
        let &[name, key, value, status, ref rest @ ..] = columns.as_slice() else {
            return Err(format!("bad event {row}"));
        };
        let name = decode(name)?;
        let key = decode(key)?;
        let value = decode(value)?;
        let event = || {
            let ty = custom_type(&name)?;
            let attrs = contract_attributes("sender", [(key.as_str(), value.as_str())])?;
            Ok::<_, cosmos_sdk_wasmd::events::InvalidEvent<'_>>((ty, attrs.collect::<Vec<_>>()))
        };
        match event() {
            Err(err) => {
                assert_eq!(status, "error");
                assert_eq!(rest.len(), 1);
                assert_eq!(err.to_string(), decode(rest[0])?);
            }
            Ok((kind, attrs)) => {
                assert_eq!(status, "ok");
                assert_eq!(rest.len(), 3);
                assert_eq!(kind, decode(rest[0])?);
                assert_eq!(attrs.len(), 2);
                assert_eq!(attrs[0], ("_contract_address", "sender"));
                assert_eq!(attrs[1].0, decode(rest[1])?);
                assert_eq!(attrs[1].1, decode(rest[2])?);
            }
        }
        count += 1;
    }
    assert_eq!(count, 108);
    Ok(())
}

#[test]
fn event_and_reply_gas_match_the_go_registers() -> Result<(), String> {
    let mut count = 0;
    for row in include_str!("fixtures/events.tsv")
        .lines()
        .filter(|row| row.starts_with("gas\t"))
    {
        let numbers = row
            .split('\t')
            .skip(1)
            .map(str::parse::<usize>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let &[size, n, emit, discounted, regular] = numbers.as_slice() else {
            return Err(format!("bad gas row {row}"));
        };
        let text = "a".repeat(size);
        let attr = ("k", text.as_str());
        let attrs = [attr, attr];
        let all = [
            (" swap ", &attrs[..1]),
            ("猫", &attrs[..]),
            ("more", &attrs[..0]),
        ];
        let events = || {
            all[..n]
                .iter()
                .map(|(kind, items)| (*kind, items.iter().copied()))
        };
        assert_eq!(event_costs([attr], events()), emit as u64);
        assert_eq!(reply_costs(true, events()), discounted as u64);
        assert_eq!(reply_costs(false, events()), regular as u64);
        count += 1;
    }
    assert_eq!(count, 44);
    Ok(())
}

#[test]
fn response_order_and_failures_match_both_keepers() {
    let good = (" k ", " value ");
    let bad = (" _reserved ", " value ");
    let first = (" swap ", &[good, good][..]);
    let short = (" é ", &[bad][..]);
    let invalid = ("bank", &[bad][..]);
    let attrs = [&[][..], &[good, good], &[bad], &[("", " empty ")]];
    let groups = [
        &[][..],
        &[first],
        &[first, ("猫", &[])],
        &[first, short],
        &[first, invalid],
        &[invalid, short],
    ];
    let mut rows = include_str!("fixtures/responses.tsv").lines();
    for (i, fields) in attrs.iter().enumerate() {
        for (j, group) in groups.iter().enumerate() {
            let mut sent = Vec::new();
            let result = cosmos_sdk_wasmd::events::emit_response(
                "sender",
                fields.iter().copied(),
                group
                    .iter()
                    .map(|&(kind, fields)| (kind, fields.iter().copied())),
                |err| err.to_string(),
                |kind, normalized| {
                    let mut expected = vec![("_contract_address", "sender")];
                    if kind != "wasm-猫" {
                        expected.extend([("k", "value"); 2]);
                    }
                    assert_eq!(normalized.collect::<Vec<_>>(), expected);
                    sent.push(kind.to_owned());
                    Ok(())
                },
            );
            let reason = hex::encode(result.err().unwrap_or_default());
            let row = format!("{i}\t{j}\t{}\tx{reason}", sent.join(","));
            assert_eq!(rows.next(), Some(row.as_str()));
        }
    }
    assert_eq!(rows.next(), None);
}

#[test]
fn response_sink_failures_stop_the_batch() {
    let mut seen = Vec::new();
    let result = cosmos_sdk_wasmd::events::emit_response(
        "sender",
        [("k", "v")],
        [("one", []), ("two", [])],
        |_| "invalid event",
        |kind, _| {
            seen.push(kind.to_owned());
            if kind == "wasm-one" {
                return Err("event limit");
            }
            Ok(())
        },
    );
    assert_eq!(result, Err("event limit"));
    assert_eq!(seen, ["wasm", "wasm-one"]);
}
