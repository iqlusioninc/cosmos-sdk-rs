//! Ordered keeper operations from the pinned token factory message servers.

use cosmos_sdk_types::tokenfactory::authority::{
    Error, Keeper, MetadataKeeper, change_admin, set_metadata,
};
use cosmos_sdk_version::TokenFactoryVersion::{self, CosmosV0_53_5, OsmosisV33_0_0};

struct Log<'a> {
    scenario: &'a str,
    calls: Vec<&'static str>,
}

impl Keeper for Log<'_> {
    type Error = &'static str;

    fn read_admin(&mut self, denom: &str) -> Result<String, Self::Error> {
        assert_eq!(denom, "factory/sender/coin");
        self.calls.push("read");
        match self.scenario {
            "missing" => Ok(String::new()),
            "unauthorized" => Ok("other".into()),
            "bad-read" => Err("decode"),
            "bad-reload" if self.calls.len() == 2 => Err("decode"),
            _ => Ok("sender".into()),
        }
    }

    fn write_admin(&mut self, denom: &str, admin: &str) -> Result<(), Self::Error> {
        assert_eq!(denom, "factory/sender/coin");
        if admin == "invalid" {
            return Err("address");
        }
        assert_eq!(
            admin,
            if self.scenario == "same" {
                "sender"
            } else {
                "other"
            }
        );
        self.calls.push("admin");
        Ok(())
    }
}

impl MetadataKeeper for Log<'_> {
    type Metadata = str;

    fn validate<'a>(&mut self, metadata: &'a str) -> Result<&'a str, Self::Error> {
        if self.scenario.ends_with("invalid") {
            return Err("invalid");
        }
        Ok(metadata)
    }

    fn install(&mut self, metadata: &str) -> Result<(), Self::Error> {
        assert_eq!(metadata, "factory/sender/coin");
        self.calls.push("install");
        Ok(())
    }
}

fn compare(version: TokenFactoryVersion, table: &str) {
    assert_eq!(table.lines().count(), 15);
    for row in table.lines() {
        let fields = row.split('\t').collect::<Vec<_>>();
        assert_eq!(fields.len(), 4, "{row}");
        let [op, scenario, expected, calls] = [fields[0], fields[1], fields[2], fields[3]];
        let mut log = Log {
            scenario,
            calls: vec![],
        };
        let denom = "factory/sender/coin";
        let result = if op == "admin" {
            let admin = match scenario {
                "same" => "sender",
                "invalid" => "invalid",
                _ => "other",
            };
            change_admin(version, "sender", denom, admin, &mut log)
        } else {
            assert_eq!(op, "metadata");
            set_metadata(
                version,
                !scenario.starts_with("disabled"),
                "sender",
                denom,
                &mut log,
            )
        };
        let actual = match result {
            Ok(()) => "ok",
            Err(Error::Unauthorized) => "unauthorized",
            Err(Error::Capability) => "capability",
            Err(Error::Keeper(reason)) => reason,
        };
        assert_eq!(actual, expected, "{row}");
        if log.calls.is_empty() {
            log.calls.push("-");
        }
        assert_eq!(log.calls.join(","), calls, "{row}");
    }
}

#[test]
fn standalone_authority_matches_go() {
    compare(
        CosmosV0_53_5,
        include_str!("tokenfactory/cosmos-authority.tsv"),
    );
}

#[test]
fn osmosis_authority_matches_go() {
    compare(
        OsmosisV33_0_0,
        include_str!("tokenfactory/osmosis-authority.tsv"),
    );
}
