//! Compare the hook, account and event traces from the real bank keeper.

use cosmos_sdk_coins::bank::{StakeStep, StakeTransfer, transfer_stake};
use cosmos_sdk_version::SdkVersion;

#[test]
fn transfers_match_the_go_keeper() -> Result<(), Box<dyn std::error::Error>> {
    for &sdk in SdkVersion::SUPPORTED {
        let fixture = if sdk == SdkVersion::OsmosisV0_50_14V30 {
            include_str!("fixtures/stake-osmosis.tsv")
        } else {
            include_str!("fixtures/stake.tsv")
        };
        assert_eq!(fixture.lines().count(), 16);
        for line in fixture.lines() {
            let parts: Vec<_> = line.split('\t').collect();
            let [kind, scenario, ok, events, user, module] = parts.as_slice() else {
                return Err("bad fixture row".into());
            };
            let op = match *kind {
                "delegate" => StakeTransfer::Delegate,
                "refund" => StakeTransfer::Refund,
                _ => return Err("unknown operation".into()),
            };
            let mut bank = Bank::new(op, scenario);
            let result = transfer_stake(sdk, op, |step| bank.apply(step));
            assert_eq!(result.is_ok(), ok.parse::<bool>()?, "{sdk:?} {line}");
            assert_eq!(bank.calls.join(","), *events, "{sdk:?} {line}");
            assert_eq!(bank.user, user.parse::<u8>()?, "{sdk:?} {line}");
            assert_eq!(bank.module, module.parse::<u8>()?, "{sdk:?} {line}");
        }
    }
    Ok(())
}

struct Bank<'a> {
    delegate: bool,
    scenario: &'a str,
    user: u8,
    module: u8,
    amount: u8,
    calls: Vec<&'static str>,
}

impl<'a> Bank<'a> {
    fn new(op: StakeTransfer, scenario: &'a str) -> Self {
        let delegate = op == StakeTransfer::Delegate;
        let amount = match scenario {
            "empty" => 0,
            "over" => 9,
            "full" if delegate => 5,
            "full" => 7,
            _ => 3,
        };
        Self {
            delegate,
            scenario,
            user: 5,
            module: 7,
            amount,
            calls: Vec::new(),
        }
    }

    fn apply(&mut self, step: StakeStep) -> Result<(), ()> {
        use StakeStep::*;
        match step {
            ModuleAccount => {
                self.calls.push("account-module");
                if self.scenario == "missing-module" {
                    return Err(());
                }
            }
            CheckClawback => self.calls.push("account-user"),
            Validate => {
                if self.scenario == "invalid" {
                    return Err(());
                }
            }
            BlockBeforeSend => {
                self.calls
                    .push(if self.delegate { "B-module" } else { "B-user" });
                if self.scenario == "block" {
                    return Err(());
                }
            }
            TrackBeforeSend => self
                .calls
                .push(if self.delegate { "H-module" } else { "H-user" }),
            Debit => {
                let source = if self.delegate {
                    &mut self.user
                } else {
                    self.calls.push("account-module");
                    &mut self.module
                };
                *source = source.checked_sub(self.amount).ok_or(())?;
            }
            TrackVesting => {
                self.calls.push("account-user");
                if self.scenario == "missing-user" {
                    return Err(());
                }
            }
            Spent => self.calls.push("coin_spent"),
            Credit => {
                let destination = if self.delegate {
                    &mut self.module
                } else {
                    &mut self.user
                };
                *destination += self.amount;
                self.calls.push("coin_received");
            }
        }
        Ok(())
    }
}

#[test]
fn first_error_stops_every_transfer() {
    for &sdk in SdkVersion::SUPPORTED {
        for direction in [StakeTransfer::Delegate, StakeTransfer::Refund] {
            let mut steps = Vec::new();
            let complete = transfer_stake(sdk, direction, |step| {
                steps.push(step);
                Ok::<_, StakeStep>(())
            });
            assert_eq!(complete, Ok(()));
            for (index, &failed) in steps.iter().enumerate() {
                let mut observed = Vec::new();
                let result = transfer_stake(sdk, direction, |step| {
                    observed.push(step);
                    if step == failed { Err(step) } else { Ok(()) }
                });
                assert_eq!(result, Err(failed));
                assert_eq!(observed, steps[..=index]);
            }
        }
    }
}
