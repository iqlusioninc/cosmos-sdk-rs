//! Traces from both Go `CreateDenom` message servers, with keeper callbacks in order.

use cosmos_sdk_types::DenomRules;
use cosmos_sdk_types::tokenfactory::register::{Cost, Error, FeeAction, Keeper, execute};
use cosmos_sdk_version::TokenFactoryVersion::{self, CosmosV0_53_5, OsmosisV33_0_0};

struct Registry<'a> {
    calls: Vec<&'static str>,
    scenario: &'a str,
    denom: String,
}

impl Registry<'_> {
    fn record(&mut self, action: &'static str) -> Result<(), &'static str> {
        self.calls.push(action);
        if self.scenario.strip_suffix("-error") == Some(action) {
            return Err("bank");
        }
        Ok(())
    }
}

impl Keeper for Registry<'_> {
    type Error = &'static str;
    type Fee = u64;

    fn has_supply(&mut self, subdenom: &str) -> Result<bool, Self::Error> {
        assert_eq!(self.denom, format!("factory/creator/{subdenom}"));
        self.record("supply")?;
        Ok(matches!(self.scenario, "native" | "native-invalid"))
    }

    fn has_metadata(&mut self, denom: &str) -> Result<bool, Self::Error> {
        assert_eq!(denom, self.denom);
        let appeared = self.scenario == "appeared" && self.calls.contains(&"gas");
        self.record("metadata")?;
        Ok(appeared || self.scenario == "duplicate")
    }

    fn cost(&mut self) -> Result<Cost<Self::Fee>, Self::Error> {
        Ok(Cost {
            fee: (!matches!(self.scenario, "no-fee" | "empty")).then_some(7),
            gas: if self.scenario == "no-gas" { 0 } else { 1234 },
            community_pool: !matches!(self.scenario, "burn" | "burn-error"),
        })
    }

    fn pay(&mut self, action: FeeAction, creator: &str, amount: &u64) -> Result<(), Self::Error> {
        assert_eq!(creator, "creator");
        assert_eq!(*amount, 7);
        self.record(match action {
            FeeAction::Fund => "fund",
            FeeAction::Debit => "debit-sender",
            FeeAction::Burn => "burn",
        })
    }

    fn consume_gas(&mut self, amount: u64) -> Result<(), Self::Error> {
        assert_eq!(amount, 1234);
        self.record("gas")
    }

    fn install_metadata(&mut self, denom: &str) -> Result<(), Self::Error> {
        assert_eq!(denom, self.denom);
        self.record("install")
    }

    fn set_admin(&mut self, denom: &str, admin: &str) -> Result<(), Self::Error> {
        assert_eq!(denom, self.denom);
        assert_eq!(admin, "creator");
        self.record("admin")
    }

    fn index(&mut self, creator: &str, denom: &str) -> Result<(), Self::Error> {
        assert_eq!(creator, "creator");
        assert_eq!(denom, self.denom);
        self.record("index")
    }
}

fn compare(version: TokenFactoryVersion, rows: &str) {
    let rules = match version {
        CosmosV0_53_5 => DenomRules::Standard,
        OsmosisV33_0_0 => DenomRules::Osmosis,
    };
    assert_eq!(rows.lines().count(), 13);
    for row in rows.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        assert_eq!(fields.len(), 3, "{row}");
        let [scenario, expected, calls] = [fields[0], fields[1], fields[2]];
        let long = "x".repeat(45);
        let subdenom = match scenario {
            "invalid" | "native-invalid" => long.as_str(),
            "slashes" => "a/b",
            _ => "unit",
        };
        let mut keeper = Registry {
            scenario,
            denom: format!("factory/creator/{subdenom}"),
            calls: Vec::new(),
        };
        let result = match execute(version, rules, "creator", subdenom, &mut keeper) {
            Ok(denom) => {
                assert_eq!(denom, keeper.denom);
                "ok"
            }
            Err(Error::Native) => "native",
            Err(Error::Exists) => "duplicate",
            Err(Error::Invalid(_)) => "invalid",
            Err(Error::Keeper(reason)) => reason,
        };
        assert_eq!(result, expected, "{version:?} {scenario}");
        if keeper.calls.is_empty() {
            keeper.calls.push("-");
        }
        assert_eq!(keeper.calls.join(","), calls, "{version:?} {scenario}");
    }
}

#[test]
fn standalone_factory_creation() {
    compare(
        CosmosV0_53_5,
        include_str!("tokenfactory/cosmos-create.tsv"),
    );
}

#[test]
fn osmosis_factory_creation() {
    compare(
        OsmosisV33_0_0,
        include_str!("tokenfactory/osmosis-create.tsv"),
    );
}

#[test]
fn gas_failure_stops_before_any_registration_writes() {
    for version in [CosmosV0_53_5, OsmosisV33_0_0] {
        let mut keeper = Registry {
            scenario: "gas-error",
            denom: "factory/creator/unit".into(),
            calls: Vec::new(),
        };
        let result = execute(
            version,
            DenomRules::Standard,
            "creator",
            "unit",
            &mut keeper,
        );
        assert_eq!(result, Err(Error::Keeper("bank")));
        assert_eq!(keeper.calls.last(), Some(&"gas"));
        assert!(!keeper.calls.contains(&"install"));
    }
}
