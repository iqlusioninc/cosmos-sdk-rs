//! Compare the four standard account types with the pinned Go SDKs.

use cosmos_sdk_coins::vesting::{Delegated, Release, Schedule};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::SdkVersion;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn standard_accounts_match_go_at_every_boundary() -> Result {
    let mut count = 0;
    for row in include_str!("fixtures/vesting.tsv").lines() {
        let mut columns = row.split('\t');
        let kind = columns.next().ok_or("missing schedule")?;
        let schedule = match kind {
            "continuous" => Schedule::Continuous {
                start: 100,
                end: 106,
            },
            "periodic" => Schedule::Periodic {
                start: 100,
                end: 106,
            },
            "delayed" => Schedule::Delayed { end: 106 },
            "permanent" => Schedule::Permanent,
            _ => return Err("bad schedule".into()),
        };
        let fields: Vec<_> = columns
            .map(str::parse::<i64>)
            .collect::<std::result::Result<_, _>>()?;
        let [
            total,
            now,
            refund,
            len,
            vested,
            vesting,
            locked,
            dv,
            df,
            during,
            rv,
            rf,
            after,
            ordinary,
            updated,
        ] = fields[..]
        else {
            return Err("bad Go row".into());
        };
        let original = Int::from_i64(total);
        let parts = [total / 3, total / 2, total - total / 3 - total / 2];
        let (length, received) = match schedule.release(now, [1, 2, 3])? {
            Release::None => (0, Int::zero()),
            Release::Full => (1, original.clone()),
            Release::Fraction(s) => (1, s.apply(&original)?),
            Release::Periods(n) => (i64::from(n != 0), Int::from_i64(parts[..n].iter().sum())),
        };
        assert_eq!(
            (length, received.clone()),
            (len, Int::from_i64(vested)),
            "{row}"
        );
        let unvested = original.checked_sub(&received)?;
        assert_eq!(unvested, Int::from_i64(vesting), "{row}");
        let mut state = Delegated {
            vesting: Int::from_i64(2),
            free: Int::from_i64(3),
        };
        assert_eq!(state.locked(&unvested)?, Int::from_i64(locked), "{row}");
        state = state.delegate(&Int::from_i64(45), &unvested, &Int::from_i64(29))?;
        for (state, v, f, l) in [
            (&state, dv, df, during),
            (&state.undelegate(&Int::from_i64(refund))?, rv, rf, after),
        ] {
            assert_eq!(state.vesting, Int::from_i64(v), "{row}");
            assert_eq!(state.free, Int::from_i64(f), "{row}");
            assert_eq!(state.locked(&unvested)?, Int::from_i64(l), "{row}");
        }
        for &sdk in SdkVersion::SUPPORTED {
            let rewards = Int::from_i64(7);
            let expected = match sdk.module() {
                "github.com/celestiaorg/cosmos-sdk" if sdk.tag() != "v1.31.2-sdk-v0.46.16" => {
                    updated
                }
                _ => ordinary,
            };
            assert_eq!(
                schedule.reward(sdk, now, &original, &rewards)?,
                Int::from_i64(expected),
                "{sdk:?} {row}"
            );
            assert_eq!(
                schedule.reward(sdk, now, &Int::zero(), &rewards)?,
                Int::zero()
            );
            count += 1;
        }
    }
    assert_eq!(count, 432 * SdkVersion::SUPPORTED.len());
    Ok(())
}

#[test]
fn invalid_requests_fail_before_updating_either_balance() -> Result {
    let d = Delegated {
        vesting: Int::one(),
        free: Int::zero(),
    };
    assert_eq!(
        d.delegate(&Int::one(), &Int::one(), &Int::zero())
            .err()
            .ok_or("unexpected success")?
            .to_string(),
        "delegation attempt with zero coins or insufficient funds"
    );
    assert!(
        d.delegate(&Int::one(), &Int::one(), &Int::from_i64(2))
            .is_err()
    );
    assert_eq!(
        d.undelegate(&Int::zero())
            .err()
            .ok_or("unexpected success")?
            .to_string(),
        "undelegation attempt with zero coins"
    );
    Ok(())
}

#[test]
fn only_periodic_schedules_look_at_periods_and_stop_at_the_first_open_period() -> Result {
    let mut lengths = [1, 3, 1].into_iter();
    let schedule = Schedule::Periodic {
        start: 100,
        end: 105,
    };
    assert_eq!(schedule.release(100, &mut lengths)?, Release::None);
    assert_eq!(schedule.release(105, &mut lengths)?, Release::Full);
    assert_eq!(schedule.release(102, &mut lengths)?, Release::Periods(1));
    assert_eq!(lengths.len(), 1);
    Ok(())
}

// A grant has no implicit start in modern Celestia releases. Earlier
// keepers and both other applications use the block time in some cases.
#[test]
fn creation_matches_the_stored_account_or_the_first_error() -> Result {
    use cosmos_sdk_coins::vesting::Grant;
    use cosmos_sdk_version::CelestiaSdk;

    for &sdk in SdkVersion::SUPPORTED {
        let table = match sdk {
            SdkVersion::Celestia(CelestiaSdk::V0_46) => {
                include_str!("fixtures/vesting-grant-legacy.tsv")
            }
            SdkVersion::Celestia(_) => include_str!("fixtures/vesting-grant-celestia.tsv"),
            SdkVersion::OsmosisV0_50_14V30 | SdkVersion::UpstreamV0_53_9 => {
                include_str!("fixtures/vesting-grant-block.tsv")
            }
        };
        assert_eq!(table.lines().count(), 30);
        for row in table.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [start, end, now, delayed, expected] = fields.as_slice() else {
                return Err("grant fields".into());
            };
            let result = Grant::for_message(
                sdk,
                start.parse()?,
                end.parse()?,
                now.parse()?,
                delayed.parse()?,
            );
            let actual = match result.map(Grant::schedule) {
                Ok(Schedule::Delayed { end }) => format!("delayed {end}"),
                Ok(Schedule::Continuous { start, end }) => format!("continuous {start} {end}"),
                Ok(_) => return Err("unexpected grant kind".into()),
                Err(error) => error.to_string(),
            };
            assert_eq!(actual, *expected, "{sdk:?} {row}");
        }
    }
    Ok(())
}
