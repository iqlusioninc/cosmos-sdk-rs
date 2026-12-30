//! Compare SDK message validation and force transfer with the two real keepers.

use cosmos_sdk_types::address::{ModuleAccounts, bech32::Codec};
use cosmos_sdk_types::tokenfactory::force::{Error, Keeper, Message, Modules};
use cosmos_sdk_version::TokenFactoryVersion as Version;

const ACCOUNTS: ModuleAccounts = ModuleAccounts {
    permissions: &[
        ("tokenfactory", &["minter", "burner"]),
        ("auction", &[]),
        ("fixture", &[]),
    ],
    receivers: &[],
    also_blocked: &[],
};

struct Recording<'a> {
    calls: Vec<String>,
    case: &'a str,
}

impl Keeper for Recording<'_> {
    type Error = &'static str;
    type Address = String;
    type ModuleAddress = &'static str;

    fn check_admin(&mut self, sender: &str) -> Result<(), Self::Error> {
        let (expected, _) = addresses().map_err(|_| "codec")?;
        assert_eq!(sender, expected);
        self.calls.push("authority".into());
        if matches!(
            self.case,
            "unauthorized-before-invalid-source" | "missing-record-empty-admin"
        ) {
            return Err("unauthorized");
        }
        Ok(())
    }

    fn check_denom(&mut self) -> Result<(), Self::Error> {
        if self.case == "bad-denom-before-invalid-source" {
            return Err("denom");
        }
        Ok(())
    }

    fn account(&mut self, address: &str) -> Result<Self::Address, Self::Error> {
        if address == "invalid" {
            return Err("address");
        }
        Ok(address.to_owned())
    }

    fn module(
        &mut self,
        name: &'static str,
        _: &[&str],
    ) -> Result<Option<Self::ModuleAddress>, Self::Error> {
        self.calls.push(format!("module-{name}"));
        if self.case == "missing-module" && name == "fixture" {
            return Ok(None);
        }
        Ok(Some(name))
    }

    fn blocked(&mut self, to: &Self::Address) -> bool {
        let role = if to == "tokenfactory" {
            "module-tokenfactory"
        } else {
            "other"
        };
        self.calls.push(format!("blocked-{role}"));
        self.case == "blocked-recipient" || to == "tokenfactory"
    }

    fn send(&mut self, from: &Self::Address, to: &Self::Address) -> Result<(), Self::Error> {
        let (sender, receiver) = addresses().map_err(|_| "codec")?;
        assert_eq!(from, &sender);
        assert_eq!(to, &receiver);
        self.calls.push("send-sender-to-other".into());
        if self.case == "send-error" {
            return Err("bank-error");
        }
        Ok(())
    }
}

fn addresses() -> Result<(String, String), String> {
    let codec = Codec::Sdk("cosmos");
    let encode = |byte| codec.encode(&[byte; 20]).map_err(|e| e.to_string());
    Ok((encode(1)?, encode(2)?))
}

fn run(version: Version, modules: &Modules, line: &str) -> Result<(), String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [provider, capability, case, expected, calls, event] = fields[..] else {
        return Err(line.into());
    };
    let (sender, receiver) = addresses()?;
    let from = match case {
        "bad-denom-before-invalid-source" | "unauthorized-before-invalid-source" | "bad-source" => {
            "invalid"
        }
        "module-source-auction" => "auction",
        _ => sender.as_str(),
    };
    let to = match case {
        "bad-destination" => "invalid",
        "module-destination-tokenfactory" => "tokenfactory",
        _ => receiver.as_str(),
    };
    let message = Message {
        sender: &sender,
        from,
        to,
    };
    let mut bank = Recording {
        calls: Vec::new(),
        case,
    };
    let result = message.execute(version, capability == "enabled", modules, &mut bank);
    let mut emitted = "-".to_owned();
    let outcome = match result {
        Err(Error::Keeper(label)) => label,
        Err(Error::Capability) => "capability",
        Err(Error::MissingModule("fixture")) => "missing-module",
        Err(Error::MissingModule(name)) => return Err(name.into()),
        Err(Error::ModuleSender | Error::ModuleRecipient) => "module",
        Err(Error::Blocked) => "blocked",
        Ok(()) => {
            Message::EVENT_TYPE.clone_into(&mut emitted);
            for (key, value) in message.attributes(&format!("7factory/{sender}/unit")) {
                emitted.push(',');
                emitted.push_str(key);
                emitted.push('=');
                emitted.push_str(value);
            }
            "ok"
        }
    };
    assert_eq!(outcome, expected, "{provider} {case}");
    if bank.calls.is_empty() {
        bank.calls.push("-".into());
    }
    assert_eq!(bank.calls.join(","), calls, "{provider} {case}");
    assert_eq!(emitted, event, "{provider} {case}");
    Ok(())
}

fn validate(version: Version, line: &str) -> Result<(), String> {
    let fields: Vec<_> = line.split('\t').collect();
    let [provider, case, expected] = fields[..] else {
        return Err(line.into());
    };
    let (sender, receiver) = addresses()?;
    let message = Message {
        sender: if case == "bad-sender" {
            "invalid"
        } else {
            &sender
        },
        from: if case == "bad-from" {
            "invalid"
        } else {
            &receiver
        },
        to: if case == "bad-to" { "invalid" } else { &sender },
    };
    let result = message.validate_addresses(version, |s| {
        Codec::Sdk("cosmos").decode(s.as_bytes()).map(drop)
    });
    let detail = result.map_or_else(
        |e| format!("{} ({}): invalid address", e.context, e.source),
        |()| "-".to_owned(),
    );
    assert_eq!(detail, expected, "{provider} {case}");
    Ok(())
}

#[test]
fn compare_pinned_keepers_and_address_diagnostics() -> Result<(), String> {
    let modules = Modules::new(ACCOUNTS);
    for (version, profiles, records, addresses) in [
        (
            Version::CosmosV0_53_5,
            2,
            include_str!("tokenfactory/cosmos-force.tsv"),
            include_str!("tokenfactory/cosmos-validate.tsv"),
        ),
        (
            Version::OsmosisV33_0_0,
            1,
            include_str!("tokenfactory/osmosis-force.tsv"),
            include_str!("tokenfactory/osmosis-validate.tsv"),
        ),
    ] {
        assert_eq!(records.lines().count(), 1 + profiles * 11);
        assert_eq!(addresses.lines().count(), 1 + profiles * 4);
        for line in records.lines().skip(1) {
            run(version, &modules, line)?;
        }
        for line in addresses.lines().skip(1) {
            validate(version, line)?;
        }
    }
    Ok(())
}
