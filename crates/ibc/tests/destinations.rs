//! ICS-20 receiver and memo decisions from all three Go module graphs.
use cosmos_sdk_ibc::transfer::validate_destination;

fn field(pattern: &str, count: &str) -> Result<Vec<u8>, String> {
    let bytes = hex::decode(pattern).map_err(|e| e.to_string())?;
    Ok(bytes.repeat(count.parse::<usize>().map_err(|e| e.to_string())?))
}

#[test]
fn destination_checks_match_go_including_error_order() -> Result<(), String> {
    let rows = include_str!("destinations.tsv");
    assert_eq!(rows.lines().count(), 66);
    for row in rows.lines() {
        let columns = row.split('\t').collect::<Vec<_>>();
        let &[r, nr, m, nm, expected] = columns.as_slice() else {
            return Err(format!("bad destination row {row}"));
        };
        let receiver = field(r, nr)?;
        let memo = field(m, nm)?;
        let actual = validate_destination(&receiver, &memo)
            .map_or_else(|err| err.to_string(), |()| "ok".to_owned());
        assert_eq!(actual, expected, "case {row}");
    }
    Ok(())
}
