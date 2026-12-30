//! Token factory transfer policy at the SDK message boundary.

use cosmos_sdk_types::address::ModuleAccounts;
use cosmos_sdk_types::tokenfactory::force::{AddressError, Error, Keeper, Message, Modules};
use cosmos_sdk_version::TokenFactoryVersion as Version;

const COSMOS: Version = Version::CosmosV0_53_5;
const OSMOSIS: Version = Version::OsmosisV33_0_0;
const TRANSFER: Message<'static> = Message {
    sender: "admin",
    from: "alice",
    to: "bob",
};
const ACCOUNTS: ModuleAccounts = ModuleAccounts {
    permissions: &[("zoo", &["minter", "burner"]), ("auction", &[])],
    receivers: &["zoo"],
    also_blocked: &["retired"],
};

#[test]
fn validate_addresses_stops_at_the_first_invalid_field() {
    for version in [OSMOSIS, COSMOS] {
        let labels = match version {
            OSMOSIS => [
                "Invalid sender address",
                "Invalid address",
                "Invalid address",
            ],
            COSMOS => [
                "Invalid sender address",
                "Invalid from address",
                "Invalid to address",
            ],
        };
        let fields = ["admin", "alice", "bob"];
        for (index, label) in labels.into_iter().enumerate() {
            let mut visited = Vec::new();
            let err = TRANSFER.validate_addresses(version, |field| {
                visited.push(field);
                if field == fields[index] {
                    Err(field)
                } else {
                    Ok(())
                }
            });
            assert_eq!(
                err,
                Err(AddressError {
                    context: label,
                    source: fields[index]
                })
            );
            assert_eq!(visited, &fields[..=index]);
        }
    }
}

#[derive(Default)]
struct Trace {
    calls: Vec<String>,
    fail: Option<&'static str>,
    missing: Option<&'static str>,
}

impl Trace {
    fn record(&mut self, call: &str) -> Result<(), &'static str> {
        self.calls.push(call.to_owned());
        if self.fail == Some(call) {
            return Err("keeper failure");
        }
        Ok(())
    }
}

impl Keeper for Trace {
    type Error = &'static str;
    type Address = String;
    type ModuleAddress = &'static str;

    fn check_admin(&mut self, sender: &str) -> Result<(), Self::Error> {
        self.record(sender)
    }

    fn check_denom(&mut self) -> Result<(), Self::Error> {
        self.record("denom")
    }

    fn account(&mut self, address: &str) -> Result<Self::Address, Self::Error> {
        self.record(address)?;
        Ok(address.to_owned())
    }

    fn module(
        &mut self,
        name: &'static str,
        permissions: &[&str],
    ) -> Result<Option<Self::ModuleAddress>, Self::Error> {
        self.record(name)?;
        if name == "zoo" {
            assert_eq!(permissions, ["minter", "burner"]);
        }
        Ok((self.missing != Some(name)).then_some(name))
    }

    fn blocked(&mut self, to: &Self::Address) -> bool {
        self.calls.push("blocked".to_owned());
        to == "retired"
    }

    fn send(&mut self, _from: &Self::Address, _to: &Self::Address) -> Result<(), Self::Error> {
        self.record("send")
    }
}

#[test]
fn capability_and_bank_policy_are_versioned() {
    let modules = Modules::new(ACCOUNTS);
    let mut trace = Trace::default();
    assert_eq!(
        TRANSFER.execute(COSMOS, false, &modules, &mut trace),
        Err(Error::Capability)
    );
    assert_eq!(trace.calls, Vec::<String>::new());
    let to_module = Message {
        to: "zoo",
        ..TRANSFER
    };
    assert_eq!(
        to_module.execute(OSMOSIS, false, &modules, &mut trace),
        Err(Error::ModuleRecipient)
    );
    assert_eq!(
        trace.calls,
        ["admin", "denom", "alice", "zoo", "auction", "zoo"]
    );
    trace.calls.clear();
    assert_eq!(
        to_module.execute(COSMOS, true, &modules, &mut trace),
        Ok(())
    );
    assert_eq!(
        trace.calls,
        [
            "admin", "denom", "alice", "auction", "zoo", "zoo", "blocked", "send"
        ]
    );
    let retired = Message {
        to: "retired",
        ..TRANSFER
    };
    assert_eq!(
        retired.execute(COSMOS, true, &modules, &mut trace),
        Err(Error::Blocked)
    );
    assert_eq!(
        retired.execute(OSMOSIS, false, &modules, &mut trace),
        Ok(())
    );
}

#[test]
fn sorted_module_reads_preserve_error_precedence() {
    let modules = Modules::new(ACCOUNTS);
    for version in [COSMOS, OSMOSIS] {
        let mut trace = Trace {
            missing: Some("zoo"),
            ..Trace::default()
        };
        let from_module = Message {
            from: "auction",
            ..TRANSFER
        };
        assert_eq!(
            from_module.execute(version, true, &modules, &mut trace),
            Err(Error::ModuleSender)
        );
        assert!(!trace.calls.iter().any(|s| s == "zoo"));
        trace.calls.clear();
        trace.fail = Some("bob");
        let expected = match version {
            OSMOSIS => Error::Keeper("keeper failure"),
            COSMOS => Error::MissingModule("zoo"),
        };
        assert_eq!(
            TRANSFER.execute(version, true, &modules, &mut trace),
            Err(expected)
        );
        trace.missing = None;
        for label in ["admin", "denom", "alice", "bob", "auction", "zoo", "send"] {
            trace.calls.clear();
            trace.fail = Some(label);
            assert_eq!(
                TRANSFER.execute(version, true, &modules, &mut trace),
                Err(Error::Keeper("keeper failure"))
            );
            assert_eq!(trace.calls.last().map(String::as_str), Some(label));
        }
    }
}
