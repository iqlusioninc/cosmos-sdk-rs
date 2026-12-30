//! Compare public message handlers using the same recording bank as the Go drivers.

use cosmos_sdk_types::tokenfactory::supply::{Action, BurnCheck, Keeper, execute};
use cosmos_sdk_version::TokenFactoryVersion as Version;

const COSMOS: Version = Version::CosmosV0_53_5;
const OSMOSIS: Version = Version::OsmosisV33_0_0;

struct Bank<'a> {
    calls: Vec<String>,
    scenario: &'a str,
    enabled: bool,
    version: Version,
}

impl Bank<'_> {
    fn record(&mut self, label: &str) -> Result<(), &'static str> {
        self.calls.push(label.to_string());
        if self.scenario.strip_suffix("-error") == Some(label) {
            return Err("bank");
        }
        Ok(())
    }
}

impl Keeper for Bank<'_> {
    type Error = &'static str;
    type Address = String;

    fn check_metadata(&mut self) -> Result<(), Self::Error> {
        self.record("metadata")?;
        if self.scenario == "missing" {
            return Err("missing");
        }
        Ok(())
    }

    fn check_admin(&mut self, sender: &str) -> Result<(), Self::Error> {
        assert_eq!(sender, "sender");
        if matches!(self.scenario, "missing" | "unauthorized") {
            return Err("unauthorized");
        }
        Ok(())
    }

    fn check_denom(&mut self) -> Result<(), Self::Error> {
        if self.scenario == "denom" {
            return Err("denom");
        }
        Ok(())
    }

    fn check_burn_source(&mut self, check: BurnCheck<'_>) -> Result<(), Self::Error> {
        match check {
            BurnCheck::RequireBurnFrom if !self.enabled => Err("capability"),
            BurnCheck::RequireBurnFrom => Ok(()),
            BurnCheck::TextAccount(bytes) => {
                let owner = core::str::from_utf8(bytes).map_err(|_| "bad key")?;
                self.record(&format!("text-{owner}"))?;
                if self.scenario == "module-query" {
                    return Err("module");
                }
                Ok(())
            }
        }
    }

    fn account(&mut self, _: Action, owner: &str) -> Result<Self::Address, Self::Error> {
        if owner == "invalid" {
            return Err("address");
        }
        if self.version == COSMOS {
            self.record(&format!("blocked-{owner}"))?;
            if owner == "module" {
                return Err("blocked");
            }
        } else if owner == "module" {
            return Err("module");
        }
        Ok(owner.to_owned())
    }

    fn mint(&mut self) -> Result<Self::Address, Self::Error> {
        self.record("mint")?;
        Ok("factory".into())
    }

    fn credit(
        &mut self,
        module: &Self::Address,
        recipient: &Self::Address,
    ) -> Result<(), Self::Error> {
        assert_eq!(module, "factory");
        self.record(&format!("credit-{recipient}"))
    }

    fn debit(&mut self, source: &Self::Address) -> Result<(), Self::Error> {
        self.record(&format!("debit-{source}"))
    }

    fn burn(&mut self) -> Result<(), Self::Error> {
        self.record("burn")
    }
}

#[test]
fn resolve_release_independently_of_the_sdk() {
    assert_eq!(
        Version::from_module("github.com/cosmos/tokenfactory", "v0.53.5"),
        Some(COSMOS)
    );
    assert_eq!(
        Version::from_module("github.com/osmosis-labs/osmosis/v33", "v33.0.0"),
        Some(OSMOSIS)
    );
    assert_eq!(Version::from_module(COSMOS.module(), OSMOSIS.tag()), None);
    assert_eq!(Version::from_module(OSMOSIS.module(), COSMOS.tag()), None);
    assert_eq!(Version::from_module(COSMOS.module(), "v0.53.6"), None);
}

#[test]
fn supply_order_and_first_failure_match_both_keepers() -> Result<(), &'static str> {
    for (version, rows) in [
        (COSMOS, include_str!("tokenfactory/cosmos.tsv")),
        (OSMOSIS, include_str!("tokenfactory/osmosis.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 24);
        for row in rows.lines() {
            let fields = row.split('\t').collect::<Vec<_>>();
            let [op, scenario, enabled, outcome, calls] = fields.as_slice() else {
                return Err("invalid row");
            };
            let action = match *op {
                "mint" => Action::Mint,
                "burn" => Action::Burn,
                _ => return Err("unknown operation"),
            };
            let account = match *scenario {
                "same" => "sender",
                "named" | "unauthorized" | "module-query" => "other",
                "module" => "module",
                "invalid" => "invalid",
                _ => "",
            };
            let mut bank = Bank {
                calls: Vec::new(),
                scenario,
                enabled: enabled.parse().map_err(|_| "invalid flag")?,
                version,
            };
            let result = execute(version, action, "sender", account, &mut bank);
            if let Ok(owner) = result {
                assert_eq!(
                    owner,
                    if account.is_empty() {
                        "sender"
                    } else {
                        account
                    },
                    "{row}"
                );
            }
            assert_eq!(result.err().unwrap_or("ok"), *outcome, "{version:?} {row}");
            let got = bank.calls.join(",");
            assert_eq!(
                if got.is_empty() { "-" } else { got.as_str() },
                *calls,
                "{version:?} {row}"
            );
        }
    }
    Ok(())
}
