//! Go vectors from the two wasmd releases in conformance/wasmd.

use cosmos_sdk_store::{length_prefixed, wasmd};

#[test]
fn keys_match_both_go_modules() -> Result<(), Box<dyn std::error::Error>> {
    let fixtures = include_str!("fixtures/wasmd.tsv");
    assert_eq!(fixtures.lines().count(), 8);
    for line in fixtures.lines() {
        let mut columns = line.split('\t');
        let id = columns.next().ok_or("missing code ID")?.parse()?;
        let contract = hex::decode(columns.next().ok_or("missing contract")?)?;
        let creator = length_prefixed(&hex::decode(columns.next().ok_or("missing creator")?)?)?;
        let pos = wasmd::position(id, !id);
        let expected: Vec<_> = columns.map(hex::decode).collect::<Result<_, _>>()?;
        let records = [
            wasmd::code_key(id),
            wasmd::contract_key(&contract),
            wasmd::storage_prefix(&contract),
            wasmd::pin_key(id),
            wasmd::TX_COUNTER.to_vec(),
            wasmd::history_prefix(&contract),
            wasmd::history_key(&contract, id),
            pos.to_vec(),
            wasmd::by_code_prefix(id),
            wasmd::by_code_key(id, &pos, &contract),
            wasmd::by_creator_prefix(&creator),
            wasmd::by_creator_key(&creator, &pos, &contract),
        ];
        assert_eq!(&records[..], expected, "{line}");
    }
    Ok(())
}

#[test]
fn count_tx_decorator_uses_the_current_height() {
    let value = wasmd::encode_count(0x0102_0304_0506_0708, 0x090a_0b0c);
    assert_eq!(value, (1..=12).collect::<Vec<_>>());
    assert_eq!(
        wasmd::count_at(0x0102_0304_0506_0708, &value),
        Some(0x090a_0b0c)
    );
    assert_eq!(wasmd::count_at(0x0102_0304_0506_0709, &value), None);
    for h in [i64::MIN, -1, 0, 1, i64::MAX] {
        for index in [0, 1, u32::MAX] {
            let mut bytes = wasmd::encode_count(h, index);
            assert_eq!(wasmd::count_at(h, &bytes), Some(index));
            for i in 0..bytes.len() {
                assert_eq!(wasmd::count_at(h, &bytes[..i]), None);
            }
            bytes.push(0);
            assert_eq!(wasmd::count_at(h, &bytes), None);
        }
    }
}
