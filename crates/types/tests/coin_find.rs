//! SDK denomination lookup parity and comparison bounds.

use cosmos_sdk_types::coins::find;

#[test]
fn sdk_lookup_keeps_the_go_midpoint_on_raw_inputs() -> Result<(), &'static str> {
    let queries = [
        "aa", "aaa", "bbb", "ccc", "ddd", "hhh", "ibc/02", "uosmo", "utia", "zzz",
    ];
    let rows = include_str!("fixtures/find.tsv");
    assert_eq!(rows.lines().count(), 19);
    for line in rows.lines() {
        let mut cells = line.split('\t');
        let row = cells.next().ok_or("missing denominations")?;
        let coins: Vec<_> = row.split_ascii_whitespace().enumerate().collect();
        for query in queries {
            let expected = cells
                .next()
                .ok_or("missing result")?
                .parse::<usize>()
                .map_err(|_| "invalid index")?;
            let matched = find(&coins, query, |pair| pair.1);
            assert_eq!(
                matched.map_or(0, |pair| pair.0 + 1),
                expected,
                "{query} in {row}"
            );
        }
        assert_eq!(cells.next(), None);
    }
    Ok(())
}

#[test]
fn a_lookup_visits_only_one_branch_per_comparison() {
    let coins: Vec<_> = (0..65_535).map(|n| format!("u{n:05}")).collect();
    for target in ["u00000", "u32767", "u65534", "uaaa", ""] {
        let mut visited = 0;
        let answer = find(&coins, target, |denom| {
            visited += 1;
            denom
        });
        assert!(visited <= 16);
        assert_eq!(answer, coins.iter().find(|d| *d == target));
    }
}
