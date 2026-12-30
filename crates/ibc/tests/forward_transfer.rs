//! Forwarding and retry results from the pinned Go transfer keepers.

use cosmos_sdk_ibc::{
    Height, IbcVersion,
    events::Packet,
    forward::{
        DEFAULT_FORWARD_TIMEOUT_NS, ForwardMetadata, InFlight, Middleware, PacketForwardVersion,
    },
};

fn original() -> Packet<'static> {
    Packet {
        sequence: 41,
        source_port: "transfer",
        source_channel: "channel-1",
        destination_port: "transfer",
        destination_channel: "channel-2",
        data: br#"{"denom":"uatom","amount":"25","sender":"source-sender","receiver":"original-receiver","memo":"original-memo"}"#,
        timeout_height: Height::new(2,99),
        timeout_timestamp: 9_876_543_210,
        connection: "",
        ordering: "",
    }
}

fn metadata(keeper: Middleware, case: &str) -> Result<ForwardMetadata, String> {
    let (channel, next) = match case {
        "override" => ("channel-9", r#"{ "z": 1.0, "a": [true, {"x":"<>&"}] }"#),
        "retry" | "failed-retry" => ("channel-10", r#"{"retry": { "z":2.0, "a":"<>&" }}"#),
        _ => ("channel-9", ""),
    };
    let memo = if next.is_empty() {
        None
    } else {
        let bytes = next.as_bytes();
        let value = cosmos_sdk_json::decode::parse(bytes)?;
        let first = keeper
            .rules()
            .next_memo(&value, bytes)?
            .ok_or("missing next")?;
        if channel == "channel-10" {
            keeper.rules().retry_next(&first)?
        } else {
            Some(Ok(first))
        }
    };
    Ok(ForwardMetadata {
        receiver: "remote-receiver".into(),
        port: "transfer".into(),
        channel: channel.into(),
        next: memo,
        ..ForwardMetadata::default()
    })
}

#[derive(Default)]
struct Cache {
    calls: u32,
    key: Option<Vec<u8>>,
    record: Option<Vec<u8>>,
}

fn check(keeper: Middleware, line: &str) -> Result<(), String> {
    let (case, expect) = line.split_once('\t').ok_or(line)?;
    let route = metadata(keeper, case)?;
    let (timeout, retries) = match case {
        "override" => (23_000_000_000_i64, 7),
        "exhausted" => (DEFAULT_FORWARD_TIMEOUT_NS, 0),
        _ => (DEFAULT_FORWARD_TIMEOUT_NS, 4),
    };
    let flag = case == "nonrefundable";
    let request = keeper.forward_transfer(
        &route,
        ("uatom", 25),
        "override-receiver",
        123_000_000_456,
        timeout,
        flag,
    );
    let mut cache = Cache::default();
    let mut message = "-".to_string();
    let result = match request {
        Err(error) => Err(error.to_string()),
        Ok(t) => {
            let retry = matches!(case, "retry" | "failed-retry");
            let record = InFlight::from_packet(
                original(),
                "source-sender",
                timeout.cast_unsigned(),
                retries,
                flag,
            );
            let record = if retry { record.retry()? } else { record };
            let sent = route.send_then_record(
                &mut cache,
                |pending| {
                    pending.calls += 1;
                    message = format!(
                        "{}/{} {} {} {} {} {} {} <{}>",
                        t.port,
                        t.channel,
                        t.token.0,
                        t.token.1,
                        t.sender,
                        t.receiver,
                        t.timeout_height,
                        t.timeout_timestamp,
                        hex::encode(t.memo.map_or(&[][..], Vec::as_slice))
                    );
                    if matches!(case, "failed" | "failed-retry") {
                        return Err(
                            "synthetic transfer send failure: insufficient funds".to_string()
                        );
                    }
                    Ok(if retry { 74 } else { 73 })
                },
                |pending, key| {
                    pending.key = Some(key);
                    pending.record = Some(record.encode_to_vec());
                    Ok(())
                },
            );
            if case == "exhausted" {
                sent.and_then(|()| record.retry().map(drop))
            } else {
                sent
            }
        }
    };
    let status = result.err().unwrap_or_else(|| "ok".into());
    let bytes = |value: Option<Vec<u8>>| value.map_or_else(|| "-".into(), hex::encode);
    let actual = format!(
        "{status}\t{}\t{message}\t{}\t{}",
        cache.calls,
        bytes(cache.key),
        bytes(cache.record)
    );
    assert_eq!(actual, expect, "{keeper:?} {case}");
    Ok(())
}

#[test]
fn forwarded_message_and_written_record_match_go() -> Result<(), String> {
    use IbcVersion::{
        CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
        UpstreamV10_7_0,
    };
    use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
    let v8 = include_str!("forward-transfer-v8.tsv");
    let v10 = include_str!("forward-transfer-v10.tsv");
    let fork = include_str!("forward-transfer-fork.tsv");
    for (version, host, table) in [
        (UpstreamV8_2_0, UpstreamV8_7_0, v8),
        (UpstreamV8_2_0, UpstreamV8_8_0, v8),
        (UpstreamV8_2_0, CelestiaV8_7_2, v8),
        (CelestiaV8_2_1, CelestiaV8_7_3, fork),
        (CelestiaV8_2_1, CelestiaV8_8_0, fork),
        (UpstreamV10_6_0, UpstreamV10_7_0, v10),
    ] {
        let keeper = Middleware::for_releases(version, host).ok_or("unsupported keeper")?;
        assert_eq!(table.lines().count(), 7);
        for row in table.lines() {
            check(keeper, row)?;
        }
    }
    Ok(())
}

#[test]
fn transfer_construction_defers_saved_marshal_errors_until_after_the_feature_check()
-> Result<(), String> {
    let v10 = Middleware::for_releases(
        PacketForwardVersion::UpstreamV10_6_0,
        IbcVersion::UpstreamV10_7_0,
    )
    .ok_or("v10")?;
    let route = ForwardMetadata::<String> {
        next: Some(Err("bad next".to_owned())),
        ..Default::default()
    };
    let request = |flag| v10.forward_transfer(&route, (), "sender", 0, 1, flag);
    assert_eq!(request(false), Err("bad next"));
    assert_eq!(request(true), Err("unsupported feature: nonrefundable"));
    Ok(())
}
