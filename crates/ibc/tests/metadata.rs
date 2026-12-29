//! Compare typed metadata with Go before the keeper validates the route.
use cosmos_sdk_ibc::forward::MemoRules;
use cosmos_sdk_json::decode::parse;

#[test]
fn typed_routes_follow_the_selected_middleware() -> Result<(), String> {
    for (rules, cases) in [
        (MemoRules::Upstream, include_str!("metadata-upstream.tsv")),
        (MemoRules::Fork, include_str!("metadata-celestia.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 43);
        for case in cases.lines() {
            let (hex, expected) = case.split_once('\t').ok_or(case)?;
            let bytes = hex::decode(hex).map_err(|e| e.to_string())?;
            let value = parse(&bytes)?;
            let actual = match rules.decode_metadata(&value, &bytes) {
                Err(error) => format!("err:{error}"),
                Ok(None) => String::from("nil"),
                Ok(Some(route)) => {
                    let retries = route
                        .retries
                        .map_or_else(|| "none".into(), |n| n.to_string());
                    let next = match route.next {
                        None => "none".into(),
                        Some(Err(_)) => "invalid".into(),
                        Some(Ok(memo)) => format!("bytes:{}", hex::encode(memo)),
                    };
                    format!(
                        "{},{},{},{},{retries},{next}",
                        hex::encode(route.receiver),
                        hex::encode(route.port),
                        hex::encode(route.channel),
                        route.timeout
                    )
                }
            };
            assert_eq!(
                actual,
                expected,
                "{rules:?} {}",
                String::from_utf8_lossy(&bytes)
            );
        }
    }
    Ok(())
}
