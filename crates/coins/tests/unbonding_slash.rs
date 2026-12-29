//! The unbonding keeper writes the entire delegation after each changed
//! entry. The charge against the validator uses the assessed amount.
use cosmos_sdk_coins::staking::{UnbondingEntry, UnbondingSlash};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn reductions_and_intermediate_writes_match_the_unbonding_keepers()
-> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let rows = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/unbonding-slash-legacy.tsv")
        } else {
            include_str!("fixtures/unbonding-slash.tsv")
        };
        assert_eq!(rows.lines().count(), 50);
        for row in rows.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [held, height, factor, total, burned, final_state, trace] = fields.as_slice()
            else {
                return Err(row.into());
            };
            let factor = LegacyDec::from_str_go(factor)?;
            let mut slash = UnbondingSlash::new(sdk, height.parse()?, 5, &factor);
            let mut balances = [31, 40, 5, 14, 0].map(Int::from_u64);
            let mut writes = Vec::new();
            let state = |balances: &[Int]| {
                balances
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let entries = [(6, 4, 100), (7, 5, 40), (8, 6, 103), (8, 7, 15), (9, 6, 63)];
            for (i, (created, end, initial)) in entries.into_iter().enumerate() {
                let entry = UnbondingEntry {
                    creation_height: created,
                    completion_ns: end,
                    initial_balance: &Int::from_u64(initial),
                    balance: &balances[i],
                };
                if let Some(next) = slash.apply(entry, i < 2 && held.parse()?)? {
                    balances[i] = next;
                    writes.push(state(&balances));
                }
            }
            assert_eq!(slash.assessed().to_string(), *total, "{row}");
            assert_eq!(slash.burned().to_string(), *burned, "{row}");
            assert_eq!(state(&balances), *final_state, "{row}");
            assert_eq!(format!("[{}]", writes.join(";")), *trace, "{row}");
        }
    }
    Ok(())
}
