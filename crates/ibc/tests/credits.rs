//! Bank operations selected by the two ICS-20 keeper families.

use cosmos_sdk_ibc::IbcGo;
use cosmos_sdk_ibc::transfer::{
    ReceiveAction,
    credit::{Credit, Error, Flow, Operation},
    escrow_address,
    voucher::{Entry, Keeper, Voucher},
};

const PORT: &str = "transfer";
const CHANNEL: &str = "channel-4";

#[test]
fn stop_at_the_first_error_and_keep_the_refund_context() {
    for host in [IbcGo::V8, IbcGo::V10] {
        let pay = match host {
            IbcGo::V8 => Operation::SendFromModule,
            IbcGo::V10 => Operation::SendFromAddress,
        };
        for flow in [Flow::Receipt, Flow::Refund] {
            let mint = Credit {
                host,
                flow,
                action: ReceiveAction::Mint,
            };
            let release = Credit {
                host,
                flow,
                action: ReceiveAction::Unescrow,
            };
            let from = escrow_address(PORT, CHANNEL);
            let (mint_err, send_err) = match flow {
                Flow::Receipt => (Error::ReceiptMint(1), Error::ReceiptSend(2)),
                Flow::Refund => (Error::Keeper(1), Error::RefundSend(2)),
            };
            for (credit, actions, failure, expected) in [
                (mint, [Operation::Mint, pay], 1, mint_err),
                (mint, [Operation::Mint, pay], 2, send_err),
                (
                    release,
                    [Operation::Unescrow(from), Operation::ReduceEscrow],
                    1,
                    Error::Unescrow(1),
                ),
                (
                    release,
                    [Operation::Unescrow(from), Operation::ReduceEscrow],
                    2,
                    Error::Keeper(2),
                ),
            ] {
                let mut calls = Vec::new();
                let result = credit.execute((PORT, CHANNEL), |op| {
                    calls.push(op);
                    if calls.len() == failure {
                        Err(failure)
                    } else {
                        Ok(())
                    }
                });
                assert_eq!(calls, &actions[..failure]);
                assert_eq!(result, Err(expected.clone()));
                assert_eq!(expected.into_inner(), failure);
            }
        }
    }
}

#[test]
fn transfer_module_exemption_is_version_specific() {
    for host in [IbcGo::V8, IbcGo::V10] {
        for flow in [Flow::Receipt, Flow::Refund] {
            for action in [ReceiveAction::Mint, ReceiveAction::Unescrow] {
                let credit = Credit { host, flow, action };
                let v8_check = flow == Flow::Receipt && action == ReceiveAction::Unescrow;
                for (address, is_module) in [(&[1][..], true), (&[2][..], false)] {
                    let mut checked = false;
                    let blocked = credit.blocked(address, &[1], |who| {
                        assert_eq!(who, address);
                        checked = true;
                        true
                    });
                    let expected = match host {
                        IbcGo::V8 => v8_check,
                        IbcGo::V10 => !is_module,
                    };
                    assert_eq!(checked, expected);
                    assert_eq!(blocked, expected);
                }
            }
        }
    }
}

const SRC: (&str, &str) = (PORT, "channel-2");
const DST: (&str, &str) = (PORT, CHANNEL);
const AMOUNT: u64 = 7;

struct Ledger<'a> {
    calls: Vec<&'static str>,
    failure: &'a str,
    bank: u64,
    total: u64,
}

impl Keeper for Ledger<'_> {
    type Error = String;

    fn has(&mut self, entry: Entry<'_>) -> Result<bool, Self::Error> {
        if matches!(entry, Entry::Metadata(_)) {
            self.calls.push("HasDenomMetaData");
        }
        Ok(false)
    }

    fn set(&mut self, entry: Entry<'_>, _value: Vec<u8>) -> Result<(), Self::Error> {
        if matches!(entry, Entry::Metadata(_)) {
            self.calls.push("SetDenomMetaData");
        }
        Ok(())
    }
}

impl Ledger<'_> {
    fn apply(&mut self, op: Operation, channel: (&str, &str)) -> Result<(), &'static str> {
        match op {
            Operation::Mint => {
                self.calls.push("MintCoins");
                if self.failure == "mint" {
                    return Err("mint failure");
                }
            }
            Operation::SendFromModule | Operation::SendFromAddress | Operation::Unescrow(_) => {
                self.calls.push(if op == Operation::SendFromModule {
                    "SendCoinsFromModuleToAccount"
                } else {
                    "SendCoins"
                });
                if self.failure == "send" {
                    return Err("send failure");
                }
                if let Operation::Unescrow(from) = op {
                    assert_eq!(from, escrow_address(channel.0, channel.1));
                    self.bank = self.bank.checked_sub(AMOUNT).ok_or("send failure")?;
                }
            }
            Operation::ReduceEscrow => {
                self.total = self.total.checked_sub(AMOUNT).ok_or("escrow failure")?;
            }
        }
        Ok(())
    }
}

fn check_row(host: IbcGo, row: &str) -> Result<(), String> {
    let fields: Vec<_> = row.split('\t').collect();
    let [
        name,
        method,
        wire,
        target,
        blocked,
        failure,
        initial,
        denom,
        calls,
        outcome,
        balance,
        total,
    ] = fields[..]
    else {
        return Err(row.into());
    };
    let (flow, channel, token) = match method {
        "receive" => (Flow::Receipt, DST, host.receive_denom(SRC, DST, wire)),
        "timeout" => (Flow::Refund, SRC, host.refund_denom(SRC, wire)),
        _ => return Err(row.into()),
    };
    assert_eq!(token.bank_denom(), denom, "{name}");
    let recipient = match target {
        "module" => [1; 20],
        "user" => [2; 20],
        "sender" => [3; 20],
        _ => return Err(row.into()),
    };
    let seed = initial.parse::<u64>().map_err(|e| e.to_string())?;
    let mut ledger = Ledger {
        calls: Vec::new(),
        failure,
        bank: seed,
        total: seed,
    };
    let credit = Credit {
        host,
        flow,
        action: token.action,
    };
    let result = if credit.blocked(&recipient, &[1; 20], |who| {
        assert_eq!(who, recipient);
        ledger.calls.push("BlockedAddr");
        blocked == "1"
    }) {
        "blocked"
    } else {
        if flow == Flow::Receipt && token.action == ReceiveAction::Mint {
            let voucher = Voucher::new(host, &token.path, token.base.as_bytes()).ok_or(name)?;
            voucher.register(&mut ledger)?;
        }
        match credit.execute(channel, |op| ledger.apply(op, channel)) {
            Ok(()) => "ok",
            Err(Error::RefundSend(_)) => "refund panic",
            Err(e) => e.into_inner(),
        }
    };
    assert_eq!(ledger.calls.join(","), calls, "{host:?} {name}");
    assert_eq!(result, outcome, "{host:?} {name}");
    assert_eq!(ledger.bank.to_string(), balance, "{host:?} {name}");
    assert_eq!(ledger.total.to_string(), total, "{host:?} {name}");
    Ok(())
}

#[test]
fn credits_match_pinned_go_keepers() -> Result<(), String> {
    for (host, rows) in [
        (IbcGo::V8, include_str!("credits-v8.tsv")),
        (IbcGo::V10, include_str!("credits-v10.tsv")),
    ] {
        assert_eq!(rows.lines().count(), 19);
        for row in rows.lines().skip(1) {
            check_row(host, row)?;
        }
    }
    Ok(())
}
