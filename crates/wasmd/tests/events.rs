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
