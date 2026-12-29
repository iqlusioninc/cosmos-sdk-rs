//! Pinned ibc-go `Params.Validate` and `IsAllowedClient` decisions.

use cosmos_sdk_ibc::{IbcGo, client::is_allowed_client};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn text(input: &str) -> Result<String> {
    let raw = input.strip_prefix('x').ok_or("missing byte marker")?;
    Ok(String::from_utf8(
        hex::decode(raw).map_err(|_| "invalid hex")?,
    )?)
}

#[test]
fn pinned_client_parameters_and_queries() -> Result<()> {
    for (host, cases) in [
        (IbcGo::V8, include_str!("clients-v8.tsv")),
        (IbcGo::V10, include_str!("clients-v10.tsv")),
    ] {
        assert_eq!(cases.lines().count(), 20);
        for row in cases.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [count, extra, query, allowed, validation] = fields.as_slice() else {
                return Err("invalid client vector".into());
            };
            let mut names: Vec<_> = (0..count.parse::<usize>()?)
                .map(|i| format!("client-{i}"))
                .collect();
            for name in extra.split(',').filter(|s| !s.is_empty()) {
                names.push(text(name)?);
            }
            assert_eq!(
                is_allowed_client(&names, &text(query)?),
                allowed.parse::<bool>()?,
                "{row}"
            );
            let result = host
                .validate_clients(&names)
                .map_or_else(|e| e.to_string(), |()| "ok".to_owned());
            assert_eq!(result, *validation, "{row}");
        }
    }
    Ok(())
}

#[test]
fn keeper_client_ids_preserve_aliases_and_error_kind() -> Result<()> {
    use cosmos_sdk_ibc::client::{format_identifier, is_identifier_format, parse_identifier};

    let cases = include_str!("client-ids.tsv");
    assert_eq!(cases.lines().count(), 30);
    for row in cases.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [raw, format, name, n, formatted, status] = fields.as_slice() else {
            return Err(row.into());
        };
        assert_eq!(is_identifier_format(raw), format.parse::<bool>()?, "{raw}");
        match parse_identifier(raw) {
            Ok((kind, sequence)) => {
                assert_eq!(*status, "ok", "{raw}");
                assert_eq!(kind, *name, "{raw}");
                assert_eq!(sequence, n.parse::<u64>()?, "{raw}");
                assert_eq!(format_identifier(kind, sequence), *formatted, "{raw}");
            }
            Err(error) => assert_eq!(error.to_string(), *status, "{raw}"),
        }
    }
    Ok(())
}
