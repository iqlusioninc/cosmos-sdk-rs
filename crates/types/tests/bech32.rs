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
