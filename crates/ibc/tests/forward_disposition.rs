//! Results from the actual packet-forward acknowledgement keepers.
use cosmos_sdk_ibc::{
    IbcGo, IbcVersion,
    acknowledgement::Response,
    forward::{
        AcknowledgementDisposition, Middleware, PacketForwardVersion, RefundAction, RefundOperation,
    },
};

fn token_steps(action: RefundAction) -> Result<Vec<&'static str>, &'static str> {
    let mut steps = Vec::new();
    action.apply(|op| {
        steps.push(match op {
            RefundOperation::MoveEscrow => "move",
            RefundOperation::SendToModule => "deposit",
            RefundOperation::Burn => "burn",
            RefundOperation::DecreaseEscrow => "read,7",
            RefundOperation::Mint => "mint",
            RefundOperation::PayEscrow => "withdraw",
            RefundOperation::IncreaseEscrow => "read,13",
        });
        Ok(())
    })?;
    Ok(steps)
}

fn compare(keeper: Middleware, host: IbcGo, line: &str) -> Result<(), &'static str> {
    let cols = line.split('\t').collect::<Vec<_>>();
    let [input, flag, denom, calls, ack, status] = cols.as_slice() else {
        return Err("unexpected disposition fixture");
    };
    let response = match *input {
        "result" => Response::Result(Some(&[1, 2])),
        "nil" => Response::Result(None),
        "error" => Response::Error(b"rejected <&>"),
        "empty" => Response::Empty,
        _ => return Err("unknown acknowledgement"),
    };
    let flag = flag.parse().map_err(|_| "invalid flag")?;
    let outcome = keeper.acknowledgement_disposition(response.success(), flag);
    let mut steps = Vec::new();
    let result = match outcome {
        Err(e) => {
            assert_eq!(e, *status, "{line}");
            assert_eq!(*calls, "", "{line}");
            assert_eq!(*ack, "", "{line}");
            return Ok(());
        }
        Ok(AcknowledgementDisposition::Pass) => response.acknowledgement(host),
        Ok(AcknowledgementDisposition::Refund) => {
            let plan = keeper.refund(("transfer", "channel-19"), ("transfer", "channel-7"), denom);
            steps = token_steps(plan.action)?;
            response.acknowledgement(host)
        }
        Ok(AcknowledgementDisposition::RecoverNonrefundable) => {
            let error = match response {
                Response::Error(error) => error,
                Response::Empty => b"",
                Response::Result(_) => return Err("recovery after success"),
            };
            // Recovery credits the user instead of the incoming escrow.
            if cosmos_sdk_ibc::transfer::sender_chain_is_source("transfer", "channel-19", denom) {
                steps.extend(["move", "read,7"]);
            } else {
                steps.extend(["mint", "withdraw"]);
            }
            let data = keeper.nonrefundable_failure_result(error)?;
            Response::Result(Some(&data)).acknowledgement(host)
        }
    };
    steps.push("ack");
    assert_eq!(steps.join(","), *calls, "{line}");
    assert_eq!(hex::encode(result), *ack, "{line}");
    assert_eq!(*status, "ok", "{line}");
    Ok(())
}

#[test]
fn forwarded_acknowledgements_match_the_keeper() -> Result<(), &'static str> {
    use IbcVersion::{
        CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
        UpstreamV10_7_0,
    };
    use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
    let v8 = include_str!("forward-disposition-v8.tsv");
    let v10 = include_str!("forward-disposition-v10.tsv");
    for (version, host, cases) in [
        (UpstreamV8_2_0, UpstreamV8_7_0, v8),
        (UpstreamV8_2_0, CelestiaV8_7_2, v8),
        (UpstreamV8_2_0, UpstreamV8_8_0, v8),
        (CelestiaV8_2_1, CelestiaV8_7_3, v8),
        (CelestiaV8_2_1, CelestiaV8_8_0, v8),
        (UpstreamV10_6_0, UpstreamV10_7_0, v10),
    ] {
        let keeper = Middleware::for_releases(version, host).ok_or("unknown release")?;
        let ibc = if host == UpstreamV10_7_0 {
            IbcGo::V10
        } else {
            IbcGo::V8
        };
        assert_eq!(cases.lines().count(), 24);
        for line in cases.lines() {
            compare(keeper, ibc, line)?;
        }
    }
    Ok(())
}

#[test]
fn refund_stops_at_each_failed_bank_call() {
    use RefundOperation::{
        Burn, DecreaseEscrow, IncreaseEscrow, Mint, MoveEscrow, PayEscrow, SendToModule,
    };
    for (action, operations) in [
        (RefundAction::MoveEscrow, &[MoveEscrow][..]),
        (
            RefundAction::BurnEscrow,
            &[SendToModule, Burn, DecreaseEscrow][..],
        ),
        (
            RefundAction::MintToEscrow,
            &[Mint, PayEscrow, IncreaseEscrow][..],
        ),
    ] {
        for (i, failing) in operations.iter().enumerate() {
            let mut seen = Vec::new();
            let result = action.apply(|op| {
                seen.push(op);
                if op == *failing { Err(op) } else { Ok(()) }
            });
            assert_eq!(result, Err(*failing));
            assert_eq!(seen, &operations[..=i]);
        }
    }
}
