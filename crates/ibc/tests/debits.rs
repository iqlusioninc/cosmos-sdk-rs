//! Compare outgoing bank calls, first failure and staged state with ibc-go.

use cosmos_sdk_ibc::IbcGo;
use cosmos_sdk_ibc::transfer::{
    SendAction,
    debit::{Error, Operation},
    escrow_address,
};

#[derive(Default)]
struct Ledger {
    calls: Vec<&'static str>,
    paid: u32,
    module: u32,
    escrow: u32,
    added: u32,
}

impl Ledger {
    fn run(&mut self, host: IbcGo, path: &str, fault: &str) -> Result<(), Error<()>> {
        let value = host
            .check_send(
                self,
                |state| {
                    state.calls.push("enabled");
                    if matches!(fault, "disabled" | "both") {
                        Err(())
                    } else {
                        Ok(7)
                    }
                },
                |state| {
                    state.calls.push("blocked");
                    if matches!(fault, "blocked" | "both") {
                        Err(())
                    } else {
                        Ok(())
                    }
                },
            )
            .map_err(Error::Keeper)?;
        let action = match host {
            IbcGo::V8 => SendAction::from_v8_path("transfer", "channel-2", path),
            IbcGo::V10 => {
                let first = path
                    .strip_prefix("transfer/")
                    .and_then(|s| s.split_once('/'))
                    .map(|(channel, _)| ("transfer", channel));
                SendAction::from_v10_hop("transfer", "channel-2", first)
            }
        };
        action.debit(|op| {
            match op {
                Operation::Escrow(address) => {
                    assert_eq!(address, escrow_address("transfer", "channel-2"));
                    self.calls.push("escrow");
                    if fault == "send" {
                        return Err(());
                    }
                    self.paid += value;
                    self.escrow += value;
                }
                Operation::IncreaseEscrow => self.added += value,
                Operation::SendToModule => {
                    self.calls.push("module");
                    if fault == "send" {
                        return Err(());
                    }
                    self.paid += value;
                    self.module += value;
                }
                Operation::Burn => {
                    self.calls.push("burn");
                    if fault == "burn" {
                        return Err(());
                    }
                    self.module -= value;
                }
            }
            Ok(())
        })
    }
}

#[test]
fn outgoing_bank_calls_match_go() -> Result<(), String> {
    for (host, table) in [
        (IbcGo::V8, include_str!("debits-v8.tsv")),
        (IbcGo::V10, include_str!("debits-v10.tsv")),
    ] {
        assert_eq!(table.lines().count(), 16);
        for row in table.lines() {
            let (path, rest) = row.split_once('\t').ok_or(row)?;
            let (fault, expected) = rest.split_once('\t').ok_or(row)?;
            let mut bank = Ledger::default();
            let result = match bank.run(host, path, fault) {
                Ok(()) => "ok",
                Err(Error::Keeper(())) => "error",
                Err(Error::Burn(())) => "panic",
            };
            let actual = format!(
                "{result}\t{}\t{}\t{}\t{}\t{}",
                bank.calls.join(","),
                13 - bank.paid,
                bank.module,
                bank.escrow,
                11 + bank.added
            );
            assert_eq!(actual, expected, "{host:?} {path} {fault}");
        }
    }
    Ok(())
}

#[test]
fn escrow_store_failure_is_returned_after_the_payment() {
    let action = SendAction::Escrow([9; 20]);
    let mut calls = Vec::new();
    let result = action.debit(|op| {
        calls.push(op);
        if op == Operation::IncreaseEscrow {
            Err("aggregate")
        } else {
            Ok(())
        }
    });
    assert_eq!(result, Err(Error::Keeper("aggregate")));
    assert_eq!(
        calls,
        [Operation::Escrow([9; 20]), Operation::IncreaseEscrow]
    );
}
