//! Packet-forward module selection, duration and memo fixtures.
use cosmos_sdk_ibc::forward::{MemoRules, PacketForwardVersion};
use cosmos_sdk_json::decode::parse;

#[test]
fn replacement_path_and_tag_select_memo_rules() {
    use PacketForwardVersion::{CelestiaV8_2_1, UpstreamV8_2_0, UpstreamV10_6_0};
    let cases = [
        (
            "cosmos",
            "v8",
            "v8.2.0",
            UpstreamV8_2_0,
            MemoRules::Upstream,
        ),
        (
            "cosmos",
            "v10",
            "v10.6.0",
            UpstreamV10_6_0,
            MemoRules::Upstream,
        ),
        (
            "celestiaorg",
            "v8",
            "v8.2.1-celestia",
            CelestiaV8_2_1,
            MemoRules::Fork,
        ),
    ];
    let legacy = PacketForwardVersion::UpstreamV6_1_2;
    assert_eq!(MemoRules::for_release(legacy), None);
    assert_eq!(PacketForwardVersion::SUPPORTED.len(), cases.len() + 1);
    for (owner, major, tag, version, rules) in cases {
        let path =
            format!("github.com/{owner}/ibc-apps/middleware/packet-forward-middleware/{major}");
        assert_eq!(PacketForwardVersion::from_module(&path, tag), Some(version));
        assert_eq!(PacketForwardVersion::from_module(&path, "v8.2.1"), None);
        assert_eq!(MemoRules::for_release(version), Some(rules));
    }
    assert_eq!(
        PacketForwardVersion::from_module(UpstreamV8_2_0.module(), CelestiaV8_2_1.tag()),
        None
    );
    assert_eq!(
        PacketForwardVersion::from_module(CelestiaV8_2_1.module(), UpstreamV8_2_0.tag()),
        None
    );
}

#[test]
fn timeout_and_next_match_the_selected_keeper() -> Result<(), String> {
    for (rules, cases) in [
        (MemoRules::Upstream, include_str!("memo-upstream-amd64.tsv")),
        (MemoRules::Fork, include_str!("memo-celestia.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 54);
        for case in cases.lines() {
            let mut cols = case.split('\t');
            let kind = cols.next().ok_or(case)?;
            let input = hex::decode(cols.next().ok_or(case)?).map_err(|e| e.to_string())?;
            let expected = cols.next().ok_or(case)?;
            let value = parse(&input)?;
            let actual = match kind {
                "route" => cosmos_sdk_ibc::forward::forward_field(&value)
                    .is_some()
                    .to_string(),
                "timeout" => rules
                    .duration(&value)
                    .map_or_else(|e| format!("err:{e}"), |t| t.to_string()),
                "next" => match rules.next_memo(&value, &input) {
                    Ok(None) => "none".into(),
                    Ok(Some(bytes)) => format!("bytes:{}", hex::encode(bytes)),
                    Err(_) => "invalid".into(),
                },
                _ => return Err(case.into()),
            };
            assert_eq!(actual, expected, "{rules:?}: {case}");
        }
    }
    Ok(())
}
