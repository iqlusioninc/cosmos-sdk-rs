//! Compare both bank operations with Go keeper events and staged balances.
//! Regeneration and the trace alphabet are in conformance/bank/README.md.

use cosmos_sdk_coins::bank::{MultiSendStep, RecipientText, SendStep, multi_send, send_coins};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

const SENDER: usize = 5;
const REDIRECT: usize = 10;

#[derive(Default)]
struct Keeper {
    balances: [u64; 11],
    trace: Vec<String>,
}

impl Keeper {
    fn debit(&mut self, n: u64) -> Result<(), ()> {
        if n == 0 || n > self.balances[SENDER] {
            return Err(());
        }
        self.balances[SENDER] -= n;
        self.trace.push("D".into());
        Ok(())
    }

    fn restrict(&mut self, to: usize, scenario: &str) -> Result<(), ()> {
        self.trace.push(format!("R{to}"));
        if scenario == "stop" && to == 3 {
            return Err(());
        }
        Ok(())
    }

    fn send(&mut self, sdk: SdkVersion, n: u64, mut to: usize, scenario: &str) -> Result<(), ()> {
        send_coins(sdk, |step| {
            match step {
                SendStep::Validate => {
                    if n == 0 {
                        return Err(());
                    }
                }
                SendStep::BlockBeforeSend => {
                    self.trace.push(format!("B{to}"));
                    if scenario == "block" {
                        return Err(());
                    }
                }
                SendStep::TrackBeforeSend => self.trace.push(format!("H{to}")),
                SendStep::Restrict => {
                    self.restrict(to, scenario)?;
                    if scenario == "redirect" {
                        to = REDIRECT;
                    }
                }
                SendStep::Debit => self.debit(n)?,
                SendStep::Credit => {
                    self.balances[to] += n;
                    self.trace.push("C".into());
                }
                SendStep::EnsureAccount => self.trace.push(format!("A{to}")),
                SendStep::Events => self.trace.extend([format!("T{to}"), "M".into()]),
            }
            Ok(())
        })
    }

    fn multi(&mut self, sdk: SdkVersion, n: u64, scenario: &str) -> Result<(), ()> {
        let outputs = [1, 2, 3, 4, 1];
        assert_eq!(n, 5);
        multi_send(sdk, &outputs, |step| {
            match step {
                MultiSendStep::BeforeSend(to) => {
                    self.trace.extend([format!("B{to}"), format!("H{to}")]);
                }
                MultiSendStep::Restrict(to) => self.restrict(*to, scenario)?,
                MultiSendStep::Debit => self.debit(n)?,
                MultiSendStep::Message => self.trace.push("M".into()),
                MultiSendStep::EnsureAccount(to) => self.trace.push(format!("A{to}")),
                MultiSendStep::Transfer(to, text) => {
                    self.balances[*to] += 1;
                    let kind = if scenario == "upper" && text == RecipientText::Original {
                        'U'
                    } else {
                        'T'
                    };
                    self.trace.extend(["C".into(), format!("{kind}{to}")]);
                }
            }
            Ok(())
        })
    }
}

#[test]
fn tagged_go_keepers_match_their_rust_profiles() -> Result<(), Box<dyn std::error::Error>> {
    for (expected, data) in [
        (
            SdkVersion::Celestia(CelestiaSdk::V0_52_12),
            include_str!("fixtures/bank-celestia.tsv"),
        ),
        (
            SdkVersion::UpstreamV0_53_9,
            include_str!("fixtures/bank-gaia.tsv"),
        ),
        (
            SdkVersion::OsmosisV0_50_14V30,
            include_str!("fixtures/bank-osmosis.tsv"),
        ),
    ] {
        let mut lines = data.lines();
        let (path, tag) = lines
            .next()
            .and_then(|s| s.split_once('\t'))
            .ok_or("missing SDK identity")?;
        let sdk = SdkVersion::from_module(path, tag).ok_or("unknown SDK")?;
        assert_eq!(sdk, expected);
        assert_eq!(
            lines.next(),
            Some("operation\tamount\twatch\tscenario\tfailed\tsender\twatched\ttrace")
        );
        assert_eq!(lines.clone().count(), 11);
        for line in lines {
            let fields = line.split('\t').collect::<Vec<_>>();
            let [
                operation,
                amount,
                watch,
                scenario,
                failed,
                sender,
                watched,
                trace,
            ]: [&str; 8] = fields.try_into().map_err(|_| "bad keeper record")?;
            let mut keeper = Keeper::default();
            keeper.balances[SENDER] = 64;
            let to: usize = watch.parse()?;
            let result = match operation {
                "send" => keeper.send(sdk, amount.parse()?, to, scenario),
                "multi" => keeper.multi(sdk, amount.parse()?, scenario),
                _ => return Err("unknown operation".into()),
            };
            let watch = if scenario == "redirect" { REDIRECT } else { to };
            assert_eq!(result.is_err(), failed.parse::<bool>()?, "{sdk} {line}");
            assert_eq!(
                keeper.balances[SENDER],
                sender.parse::<u64>()?,
                "{sdk} {line}"
            );
            assert_eq!(
                keeper.balances[watch],
                watched.parse::<u64>()?,
                "{sdk} {line}"
            );
            assert_eq!(
                format!("[{}]", keeper.trace.join(",")),
                trace,
                "{sdk} {line}"
            );
        }
    }
    Ok(())
}
