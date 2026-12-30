//! Compare the receive decision and error bytes for each pinned IBC build.
use cosmos_sdk_ibc::{
    IbcVersion::{
        self, CelestiaV8_7_2, CelestiaV8_7_3, CelestiaV8_8_0, UpstreamV8_7_0, UpstreamV8_8_0,
        UpstreamV10_7_0,
    },
    forward::{
        Middleware,
        PacketForwardVersion::{self, CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0},
        Receive,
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
        ),
        (
            UpstreamV8_2_0,
            CelestiaV8_7_2,
            include_str!("validate-celestia.tsv"),
        ),
        (
            CelestiaV8_2_1,
            CelestiaV8_7_3,
            include_str!("validate-celestia12.tsv"),
        ),
        (
            CelestiaV8_2_1,
            CelestiaV8_8_0,
            include_str!("validate-upgrade.tsv"),
        ),
        (
            UpstreamV8_2_0,
            UpstreamV8_8_0,
            include_str!("validate-osmosis.tsv"),
        ),
        (
            UpstreamV10_6_0,
            UpstreamV10_7_0,
            include_str!("validate-gaia.tsv"),
        ),
    ];
    for &version in PacketForwardVersion::SUPPORTED {
        for &host in IbcVersion::SUPPORTED {
            let pair = Middleware::for_releases(version, host);
            let fixture = cases.iter().find(|&&(v, h, _)| v == version && h == host);
            assert_eq!(pair.is_some(), fixture.is_some(), "{version:?} + {host:?}");
        }
    }
    for (version, host, cases) in cases {
        let m = Middleware::for_releases(version, host).ok_or("unsupported pair")?;
        assert_eq!(
            IbcVersion::from_module(host.module(), host.tag()),
            Some(host)
        );
        assert_eq!(cases.lines().count(), 26);
        for row in cases.lines() {
            let (raw, want) = row.split_once('\t').ok_or(row)?;
            let memo = hex::decode(raw).map_err(|e| e.to_string())?;
            let got = match m.on_recv(&memo) {
                Receive::Forward(_) => "ok".into(),
                Receive::Error(error) => error,
                other => return Err(format!("unexpected routing decision {other:?}")),
            };
            assert_eq!(hex::encode(&got), want, "{version:?} {host:?} {got}");
        }
    }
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
