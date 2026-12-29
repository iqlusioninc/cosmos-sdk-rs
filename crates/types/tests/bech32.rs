//! Byte-for-byte Go account, codec and btcutil fixtures.

use cosmos_sdk_types::address::bech32::{Codec, Error, decode_and_convert, decode_to_base256};

fn raw(outcome: Result<(String, Vec<u8>), String>) -> String {
    match outcome {
        Ok((hrp, bytes)) => format!("ok:{hrp}:{}", hex::encode(bytes)),
        Err(text) => format!("error:{}", hex::encode(text)),
    }
}

fn address(outcome: Result<Vec<u8>, Error>) -> String {
    match outcome {
        Ok(bytes) => format!("ok:{}", hex::encode(bytes)),
        Err(error) => format!("error:{}", hex::encode(error.to_string())),
    }
}

fn compare(source: &str) -> Result<usize, Box<dyn std::error::Error>> {
    let mut total = 0;
    for line in source.lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [encoded, sdk, btc, account, auth] = fields.as_slice() else {
            return Err(line.into());
        };
        let input = hex::decode(encoded)?;
        assert_eq!(raw(decode_and_convert(&input)), *sdk, "{encoded}");
        assert_eq!(raw(decode_to_base256(&input)), *btc, "{encoded}");
        assert_eq!(
            address(Codec::Sdk("cosmos").decode(&input)),
            *account,
            "{encoded}"
        );
        assert_eq!(
            address(Codec::Auth("cosmos").decode(&input)),
            *auth,
            "{encoded}"
        );
        total += 1;
    }
    Ok(total)
}

#[test]
fn compare_go_decoders() -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(compare(include_str!("fixtures/address.tsv"))?, 75);
    if let Some(path) = std::env::var_os("COSMOS_ADDRESS_MATRIX") {
        assert_eq!(compare(&std::fs::read_to_string(path)?)?, 1270);
    }
    Ok(())
}

#[test]
fn independent_prefixes_and_error_categories() -> Result<(), Error> {
    for (prefix, text) in [
        ("cosmos", "cosmos1fd95kj6tfd95kj6tfd95kj6tfd95kj6tvfljda"),
        (
            "celestia",
            "celestia1fd95kj6tfd95kj6tfd95kj6tfd95kj6tarwzhs",
        ),
        ("osmo", "osmo1fd95kj6tfd95kj6tfd95kj6tfd95kj6tyjvzm0"),
    ] {
        let raw = text.as_bytes();
        assert!(matches!(
            Codec::Auth("other").decode(raw),
            Err(Error::Logic(_))
        ));
        assert!(matches!(
            Codec::Sdk("other").decode(raw),
            Err(Error::Undefined(_))
        ));
        assert_eq!(Codec::Auth(prefix).decode(raw)?, [0x4b; 20]);
        assert_eq!(Codec::Sdk(prefix).decode(raw)?, [0x4b; 20]);
    }
    Ok(())
}

#[test]
fn default_account_errors_match_the_executing_sdk() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_types::address::bech32::convert_and_encode;
    use cosmos_sdk_version::SdkVersion;

    let mut seen = Vec::new();
    for row in include_str!("fixtures/address-frames.tsv").lines() {
        let (name, data) = row.split_once('\t').ok_or(row)?;
        let (module, tag) = name.split_once('@').ok_or(row)?;
        let sdk = SdkVersion::from_module(module, tag).ok_or(name)?;
        let (size, expected) = data.split_once('\t').ok_or(row)?;
        let size = size.parse::<usize>()?;
        let text = convert_and_encode("cosmos", &vec![1; size]).map_err(|err| err.to_string())?;
        let error = Codec::Sdk("cosmos")
            .decode(text.as_bytes())
            .err()
            .ok_or("decoded invalid length")?;
        assert_eq!(error.sdk_diagnostic(sdk), expected, "{name}");
        assert_eq!(error.to_string(), expected.split_once(" [").ok_or(row)?.0);
        assert!(!seen.contains(&(sdk, size)));
        seen.push((sdk, size));
    }
    for &sdk in SdkVersion::SUPPORTED {
        assert!(seen.contains(&(sdk, 0)));
        assert!(seen.contains(&(sdk, 256)));
        let plain = Codec::Sdk("cosmos")
            .decode(b"")
            .err()
            .ok_or("decoded empty input")?;
        assert_eq!(plain.sdk_diagnostic(sdk), plain.to_string());
    }
    assert_eq!(seen.len(), SdkVersion::SUPPORTED.len() * 2);
    Ok(())
}

#[test]
fn auth_codec_verification_sites_match_go() -> Result<(), Box<dyn std::error::Error>> {
    use cosmos_sdk_types::address::bech32::convert_and_encode;
    use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

    let cases = include_str!("fixtures/address-codec-frames.tsv");
    let mut checked = 0;
    for &sdk in SdkVersion::SUPPORTED {
        if sdk == SdkVersion::Celestia(CelestiaSdk::V0_46) {
            continue;
        }
        for (prefix, size) in [("other", 20), ("cosmos", 0), ("cosmos", 256)] {
            let text = convert_and_encode(prefix, &vec![1; size]).map_err(|e| e.to_string())?;
            let error = Codec::Auth("cosmos")
                .decode(text.as_bytes())
                .err()
                .ok_or("accepted invalid account")?;
            let label = format!("{}@{}\t{prefix}\t{size}\t", sdk.module(), sdk.tag());
            let expected = cases
                .lines()
                .find_map(|line| line.strip_prefix(&label))
                .ok_or_else(|| label.clone())?;
            assert_eq!(error.sdk_diagnostic(sdk), expected, "{label}");
            checked += 1;
        }
    }
    assert_eq!(checked, cases.lines().count());
    Ok(())
}
