//! Execute the staking keeper's hook and scan order for every SDK family.

use cosmos_sdk_coins::staking::{BondStatus, PowerReduction, SlashCharge, SlashError, SlashKeeper};
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[derive(Default)]
struct Trace {
    sdk: Option<SdkVersion>,
    steps: Vec<&'static str>,
    fraction: Option<LegacyDec>,
    burn: Option<Int>,
    fail: Option<&'static str>,
    withdrawals: Vec<u64>,
    moves: Vec<u64>,
}

impl Trace {
    fn step(&mut self, name: &'static str) -> Result<(), &'static str> {
        self.steps.push(name);
        if self.fail == Some(name) {
            return Err(name);
        }
        Ok(())
    }
}

impl SlashKeeper for &mut Trace {
    type Error = &'static str;
    type Unbonding = u64;
    type Redelegation = u64;

    fn before_modified(&mut self) -> Result<(), Self::Error> {
        self.step("modify")
    }

    fn unbondings(&mut self) -> Result<Vec<u64>, Self::Error> {
        self.step("withdrawals")?;
        Ok(self.withdrawals.clone())
    }

    fn slash_unbonding(
        &mut self,
        amount: u64,
        height: i64,
        factor: &LegacyDec,
    ) -> Result<Int, Self::Error> {
        self.step("withdrawal")?;
        if let Some(sdk) = self.sdk {
            use cosmos_sdk_coins::staking::{UnbondingEntry, UnbondingSlash};
            let mut slash = UnbondingSlash::new(sdk, height, 5, factor);
            slash
                .apply(
                    UnbondingEntry {
                        creation_height: 6,
                        completion_ns: 6,
                        initial_balance: &Int::from_u64(amount),
                        balance: &Int::zero(),
                    },
                    false,
                )
                .map_err(|_| "withdrawal arithmetic")?;
            assert!(slash.burned().is_zero());
            return Ok(slash.assessed().clone());
        }
        assert_eq!(height, 8);
        assert_eq!(factor, &LegacyDec::one());
        Ok(Int::from_u64(amount))
    }

    fn redelegations(&mut self) -> Result<Vec<u64>, Self::Error> {
        self.step("moves")?;
        Ok(self.moves.clone())
    }

    fn slash_redelegation(
        &mut self,
        amount: u64,
        height: i64,
        factor: &LegacyDec,
    ) -> Result<Int, Self::Error> {
        self.step("move")?;
        if let Some(sdk) = self.sdk {
            use cosmos_sdk_coins::staking::{RedelegationEntry, RedelegationSlash};
            let mut slash = RedelegationSlash::new(sdk, height, 5, factor);
            let shares = LegacyDec::from_str_go("10.5").map_err(|_| "shares")?;
            slash
                .assess(RedelegationEntry {
                    creation_height: 8,
                    completion_ns: 7,
                    on_hold: false,
                    initial_balance: &Int::from_u64(amount),
                    shares_dst: &shares,
                })
                .map_err(|_| "redelegation arithmetic")?;
            return Ok(slash.finish().assessed);
        }
        assert_eq!(height, 8);
        assert_eq!(factor, &LegacyDec::one());
        Ok(Int::from_u64(amount))
    }

    fn before_slashed(&mut self, fraction: &LegacyDec) -> Result<(), Self::Error> {
        self.step("slash")?;
        self.fraction = Some(fraction.clone());
        Ok(())
    }

    fn remove_and_burn(self, tokens: &Int) -> Result<(), Self::Error> {
        self.step("remove")?;
        self.burn = Some(tokens.clone());
        Ok(())
    }
}

#[test]
fn current_height_matches_each_go_keeper() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let legacy = sdk == SdkVersion::Celestia(CelestiaSdk::V0_46);
        let rows = if legacy {
            include_str!("fixtures/validator-slash-legacy.tsv")
        } else {
            include_str!("fixtures/validator-slash.tsv")
        };
        for row in rows.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let &[status, tokens, power, factor, expected, hook, pool] = fields.as_slice() else {
                return Err("bad keeper row".into());
            };
            let factor = LegacyDec::from_str_go(factor)?;
            let mut trace = Trace::default();
            let charge =
                SlashCharge::new(sdk, &PowerReduction::default(), 8, power.parse()?, &factor)?;
            let burned = charge
                .execute(8, &Int::unmarshal(tokens.as_bytes())?, &mut trace)
                .map_err(|e| format!("{e:?}"))?;
            assert_eq!(burned.to_string(), expected);
            assert_eq!(
                trace.fraction.map(|f| f.to_string()).unwrap_or_default(),
                hook
            );
            assert_eq!(trace.burn.is_some(), legacy || burned.is_positive());
            assert!(!trace.steps.contains(&"withdrawals"));
            assert!(!trace.steps.contains(&"moves"));
            let burned_from = if burned.is_positive() {
                BondStatus::from_i32(status.parse()?)
                    .pool()
                    .ok_or("missing pool")?
            } else {
                "-"
            };
            assert_eq!(burned_from, pool);
        }
    }
    Ok(())
}

#[test]
fn historical_charges_precede_the_effective_fraction() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let mut trace = Trace {
            withdrawals: vec![40, 0, 5],
            moves: vec![5, 10],
            ..Trace::default()
        };
        let reduction = PowerReduction {
            units: Int::from_u64(100),
        };
        let factor = LegacyDec::one();
        let burned = SlashCharge::new(sdk, &reduction, 8, 1, &factor)?
            .execute(9, &Int::from_u64(80), &mut trace)
            .map_err(|e| format!("{e:?}"))?;
        assert_eq!(burned, Int::from_u64(40));
        assert_eq!(trace.fraction, Some(LegacyDec::from_str_go("0.5")?));
        assert_eq!(
            trace.steps,
            [
                "modify",
                "withdrawals",
                "withdrawal",
                "withdrawal",
                "withdrawal",
                "moves",
                "move",
                "move",
                "slash",
                "remove"
            ]
        );
        // Exhausting the validator target never skips charges on other records.
        trace = Trace {
            withdrawals: vec![120],
            moves: vec![1],
            ..Trace::default()
        };
        let burned = SlashCharge::new(sdk, &reduction, 8, 1, &factor)?
            .execute(9, &Int::from_u64(80), &mut trace)
            .map_err(|e| format!("{e:?}"))?;
        assert!(burned.is_zero());
        assert!(trace.steps.contains(&"move"));
        assert_eq!(
            trace.burn.is_some(),
            sdk == SdkVersion::Celestia(CelestiaSdk::V0_46)
        );
    }
    Ok(())
}

#[test]
fn failures_stop_at_the_first_unavailable_step() -> Result<(), Box<dyn std::error::Error>> {
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    let factor = LegacyDec::one();
    let charge = || SlashCharge::new(sdk, &PowerReduction::default(), 8, 1, &factor);
    let tokens = Int::from_u64(10);
    let mut trace = Trace::default();
    assert!(matches!(
        charge()?.execute(7, &tokens, &mut trace),
        Err(SlashError::FutureHeight)
    ));
    assert_eq!(trace.steps, ["modify"]);
    let steps = [
        "modify",
        "withdrawals",
        "withdrawal",
        "moves",
        "move",
        "slash",
        "remove",
    ];
    for (index, step) in steps.iter().copied().enumerate() {
        let mut trace = Trace {
            fail: Some(step),
            withdrawals: vec![1],
            moves: vec![1],
            ..Trace::default()
        };
        let result = charge()?.execute(9, &tokens, &mut trace);
        assert!(matches!(result,Err(SlashError::Keeper(name)) if name==step));
        assert_eq!(trace.steps, steps[..=index]);
    }
    Ok(())
}

#[test]
fn depleted_entries_match_the_full_go_slash() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let rows = if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            include_str!("fixtures/slash-charge-legacy.tsv")
        } else {
            include_str!("fixtures/slash-charge.tsv")
        };
        assert_eq!(rows.lines().count(), 32);
        for row in rows.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let &[height, power, factor, scans, expected, hook] = fields.as_slice() else {
                return Err("bad historical keeper row".into());
            };
            let factor = LegacyDec::from_str_go(factor)?;
            let mut trace = Trace {
                sdk: Some(sdk),
                withdrawals: vec![600_001],
                moves: vec![499_999],
                ..Trace::default()
            };
            let burned = SlashCharge::new(
                sdk,
                &PowerReduction::default(),
                height.parse()?,
                power.parse()?,
                &factor,
            )?
            .execute(42, &Int::from_u64(1_500_000), &mut trace)
            .map_err(|e| format!("{e:?}"))?;
            let indexes = trace
                .steps
                .iter()
                .filter_map(|s| match *s {
                    "withdrawals" => Some("33"),
                    "moves" => Some("35"),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(indexes.join(","), scans);
            assert_eq!(burned.to_string(), expected, "{sdk:?} {row}");
            assert_eq!(
                trace
                    .fraction
                    .map_or_else(|| "-".to_owned(), |f| f.to_string()),
                hook,
                "{sdk:?} {row}"
            );
        }
    }
    Ok(())
}
