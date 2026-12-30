//! Compare the receive decision and error bytes for each pinned IBC build.
use cosmos_sdk_ibc::{
    IbcVersion::{
        self, CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
        UpstreamV10_7_0,
    },
    forward::{
        Middleware,
        PacketForwardVersion::{self, CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0},
        Receive, ReceiveRules,
    },
    transfer::MAX_MEMO_BYTES,
};

#[test]
fn each_validated_middleware_and_host_pair_has_go_diagnostics() -> Result<(), String> {
    let cases = [
        (
            UpstreamV8_2_0,
            UpstreamV8_7_0,
            include_str!("validate-v8.7.0.tsv"),
            include_str!("forward-acks-v8.7.0.txt"),
        ),
        (
            UpstreamV8_2_0,
            CelestiaV8_7_2,
            include_str!("validate-celestia.tsv"),
            include_str!("forward-acks-celestia.txt"),
        ),
        (
            CelestiaV8_2_1,
            CelestiaV8_7_3,
            include_str!("validate-celestia12.tsv"),
            include_str!("forward-acks-fork.txt"),
        ),
        (
            CelestiaV8_2_1,
            CelestiaV8_8_0,
            include_str!("validate-upgrade.tsv"),
            include_str!("forward-acks-fork.txt"),
        ),
        (
            UpstreamV8_2_0,
            UpstreamV8_8_0,
            include_str!("validate-osmosis.tsv"),
            include_str!("forward-acks-osmosis.txt"),
        ),
        (
            UpstreamV10_6_0,
            UpstreamV10_7_0,
            include_str!("validate-gaia.tsv"),
            include_str!("forward-acks-gaia.txt"),
        ),
    ];
    for &version in PacketForwardVersion::SUPPORTED {
        for &host in IbcVersion::SUPPORTED {
            let pair = Middleware::for_releases(version, host);
            let fixture = cases
                .iter()
                .find(|&&(v, h, _, _)| v == version && h == host);
            assert_eq!(pair.is_some(), fixture.is_some(), "{version:?} + {host:?}");
        }
    }
    for (version, host, cases, acks) in cases {
        let m = Middleware::for_releases(version, host).ok_or("unsupported pair")?;
        assert_eq!(
            IbcVersion::from_module(host.module(), host.tag()),
            Some(host)
        );
        assert_eq!(cases.lines().count(), 26);
        assert_eq!(acks.lines().count(), cases.lines().count());
        for (row, commitment) in cases.lines().zip(acks.lines()) {
            let (raw, want) = row.split_once('\t').ok_or(row)?;
            let memo = hex::decode(raw).map_err(|e| e.to_string())?;
            let got = match m.on_recv(&memo) {
                Receive::Forward(_) => {
                    assert_eq!(commitment, "-");
                    "ok".into()
                }
                Receive::Error(error) => {
                    let ack = m.error_acknowledgement(error.as_bytes());
                    let hash = cosmos_sdk_ibc::packet::commit_acknowledgement(&ack);
                    assert_eq!(
                        hex::encode(hash),
                        commitment,
                        "{version:?} {host:?} {error}"
                    );
                    error
                }
                other => return Err(format!("unexpected routing decision {other:?}")),
            };
            assert_eq!(hex::encode(&got), want, "{version:?} {host:?} {got}");
        }
    }
    Ok(())
}

#[test]
fn host_formats_go_bytes_after_the_middleware_selects_the_message() -> Result<(), String> {
    let v8 = Middleware::for_releases(UpstreamV8_2_0, UpstreamV8_8_0).ok_or("v8")?;
    let v10 = Middleware::for_releases(UpstreamV10_6_0, UpstreamV10_7_0).ok_or("v10")?;
    let fork = Middleware::for_releases(CelestiaV8_2_1, CelestiaV8_8_0).ok_or("fork")?;
    let reason = b"go\xff<&";
    assert_eq!(
        v8.rules().error_message(reason),
        b"packet-forward-middleware error: go\xff<&"
    );
    assert_eq!(
        v8.error_acknowledgement(reason),
        r#"{"error":"packet-forward-middleware error: go�\u003c\u0026"}"#.as_bytes()
    );
    assert_eq!(
        v10.error_acknowledgement(reason),
        br#"{"error":"packet-forward-middleware error: go\ufffd\u003c\u0026"}"#
    );
    assert_eq!(
        fork.error_acknowledgement(reason),
        br#"{"error":"packet-forward-middleware error: forward failed"}"#
    );
    Ok(())
}

#[test]
fn map_check_precedes_the_fork_length_and_pointer_guards() -> Result<(), String> {
    let old = Middleware::for_releases(UpstreamV8_2_0, CelestiaV8_7_2).ok_or("legacy")?;
    let new = Middleware::for_releases(CelestiaV8_2_1, CelestiaV8_7_3).ok_or("fork")?;
    for memo in [
        r#"{"Forward":{}}"#,
        r#"{"forward":null}"#,
        r#"{"forward":{},"x":1e999}"#,
        "broken",
    ] {
        for m in [old, new] {
            assert_eq!(m.on_recv(memo.as_bytes()), Receive::NotForward);
        }
    }
    let nil = br#"{"forward":{},"Forward":null}"#;
    assert_eq!(old.on_recv(nil), Receive::NilForwardPanic);
    assert_eq!(
        new.on_recv(nil),
        Receive::Error("forward metadata is null".into())
    );
    let mut memo =
        br#"{"forward":{"receiver":"x","port":"transfer","channel":"channel-1"}}"#.to_vec();
    memo.resize(MAX_MEMO_BYTES, b' ');
    assert!(matches!(new.on_recv(&memo), Receive::Forward(_)));
    memo.push(b' ');
    assert_eq!(
        new.on_recv(&memo),
        Receive::Error(format!(
            "forward memo length {} exceeds {MAX_MEMO_BYTES} bytes",
            memo.len()
        ))
    );
    assert!(matches!(old.on_recv(&memo), Receive::Forward(_)));
    memo.fill(b' ');
    memo[..2].copy_from_slice(b"{}");
    assert_eq!(new.on_recv(&memo), Receive::NotForward);
    assert_eq!(
        old.on_recv(br#"{"forward":{"timeout":false}}"#),
        Receive::Error("error parsing forward metadata: invalid duration".into())
    );
    Ok(())
}

#[test]
fn forwarding_uses_the_two_modules_from_the_same_binary() {
    use cosmos_sdk_version::{EvidenceVersion, ModuleVersions, SdkVersion};
    const GAIA: ModuleVersions = ModuleVersions {
        sdk: SdkVersion::UpstreamV0_53_9,
        ibc: UpstreamV10_7_0,
        evidence: EvidenceVersion::UpstreamV0_2_0,
        wasmd: None,
        token_factory: Some(cosmos_sdk_version::TokenFactoryVersion::CosmosV0_53_5),
        packet_forward: Some(UpstreamV10_6_0),
    };
    const ACTIVE: Option<Middleware> = Middleware::for_modules(GAIA);
    assert!(ACTIVE.is_some());
    assert_eq!(
        ReceiveRules::for_modules(GAIA),
        ACTIVE.map(Middleware::receive_rules)
    );
    assert_eq!(ACTIVE, Middleware::for_releases(UpstreamV10_6_0, GAIA.ibc));
    assert_eq!(
        Middleware::for_modules(ModuleVersions {
            packet_forward: None,
            ..GAIA
        }),
        None
    );
    assert_eq!(
        Middleware::for_modules(ModuleVersions {
            packet_forward: Some(UpstreamV8_2_0),
            ..GAIA
        }),
        None
    );
}

/// The legacy driver commits the complete JSON returned by PFM v6.1.2.
#[test]
fn legacy_receive_matches_the_linked_host() -> Result<(), String> {
    use cosmos_sdk_version::{CelestiaSdk, EvidenceVersion, ModuleVersions, SdkVersion};

    const LEGACY: ModuleVersions = ModuleVersions {
        sdk: SdkVersion::Celestia(CelestiaSdk::V0_46),
        ibc: IbcVersion::CelestiaV6_3_0,
        evidence: EvidenceVersion::EmbeddedV0_46,
        wasmd: None,
        token_factory: None,
        packet_forward: Some(PacketForwardVersion::UpstreamV6_1_2),
    };
    const ACTIVE: Option<ReceiveRules> = ReceiveRules::for_modules(LEGACY);
    let receiver = ACTIVE.ok_or("legacy receiver")?;
    assert_eq!(Middleware::for_modules(LEGACY), None);
    assert_eq!(
        ReceiveRules::for_modules(ModuleVersions {
            ibc: CelestiaV8_7_2,
            ..LEGACY
        }),
        None
    );
    assert_eq!(
        ReceiveRules::for_modules(ModuleVersions {
            packet_forward: Some(UpstreamV8_2_0),
            ..LEGACY
        }),
        None
    );
    assert_eq!(
        ReceiveRules::for_modules(ModuleVersions {
            packet_forward: None,
            ..LEGACY
        }),
        None
    );
    assert_eq!(receiver.on_recv(b"{}"), Receive::NotForward);
    let memo = br#"{"forward":{"receiver":"dest","port":"transfer","channel":"channel-0"}}"#;
    assert!(matches!(receiver.on_recv(memo), Receive::Forward(_)));

    let cases = include_str!("validate-v6.tsv");
    assert_eq!(cases.lines().count(), 14);
    for row in cases.lines() {
        let (raw, expected) = row.split_once('\t').ok_or(row)?;
        let memo = hex::decode(raw).map_err(|error| error.to_string())?;
        let Receive::Error(cause) = receiver.on_recv(&memo) else {
            return Err(format!("expected rejection for {raw}"));
        };
        let ack = receiver.error_acknowledgement(cause.as_bytes());
        assert_eq!(String::from_utf8(ack).map_err(|e| e.to_string())?, expected);
    }
    Ok(())
}
