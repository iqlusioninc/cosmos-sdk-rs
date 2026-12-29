//! Transaction signer order from the ten linked Go SDKs.
use cosmos_sdk_signing::transaction_signers;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

const LEGACY: SdkVersion = SdkVersion::Celestia(CelestiaSdk::V0_46);

// The Go driver uses 20 identical bytes and real Bech32 addresses.
// Represent the spelling of each address here by a single letter.
fn address(label: u8) -> Vec<u8> {
    vec![label.to_ascii_lowercase(); 20]
}

fn encode(bytes: &[u8]) -> Result<String, &'static str> {
    let first = bytes.first().ok_or("empty signer")?;
    Ok(char::from(*first).to_string())
}

fn decode(text: &str) -> Result<Vec<u8>, &'static str> {
    if text.len() != 1 {
        return Err("invalid payer");
    }
    Ok(address(text.as_bytes()[0]))
}

#[test]
fn signer_order_matches_every_go_module() -> Result<(), &'static str> {
    let rows = include_str!("fixtures/signers.tsv");
    assert_eq!(rows.lines().count(), 48);
    for &sdk in SdkVersion::SUPPORTED {
        for row in rows.lines() {
            let fields: Vec<_> = row
                .split('\t')
                .map(|s| if s == "-" { "" } else { s })
                .collect();
            let [msgs, payer, current, legacy] = fields.as_slice() else {
                return Err("unexpected columns");
            };
            let messages = msgs
                .split_terminator(',')
                .map(|group| Ok(group.bytes().map(address).collect()));
            let expected = if sdk == LEGACY { legacy } else { current };
            let got = transaction_signers(sdk, messages, payer, encode, decode)?;
            assert_eq!(
                got,
                expected.bytes().map(address).collect::<Vec<_>>(),
                "{sdk:?} {row}"
            );
        }
    }
    Ok(())
}

#[test]
fn signer_errors_preserve_message_order_and_skip_unused_codecs() {
    for &sdk in SdkVersion::SUPPORTED {
        let messages = [Ok(vec![address(b'b')]), Err("first"), Err("second")];
        let result = transaction_signers(sdk, messages, "invalid", encode, |_| {
            Err("unexpected codec call")
        });
        assert_eq!(result, Err("first"));
        let invalid = transaction_signers(sdk, [], "invalid", encode, decode);
        assert_eq!(invalid, Err("invalid payer"));
        let messages = [Ok::<_, &str>(vec![address(b'b')])];
        let no_payer = transaction_signers(
            sdk,
            messages,
            "",
            |_| Err("unexpected codec call"),
            |_| Err("unexpected codec call"),
        );
        assert_eq!(no_payer, Ok(vec![address(b'b')]));
    }
    let values = [Ok::<_, &str>(vec![address(b'a')])];
    let result = transaction_signers(LEGACY, values.clone(), "a", encode, |_| {
        Err("unexpected codec call")
    });
    assert_eq!(result, Ok(vec![address(b'a')]));
    let result = transaction_signers(
        SdkVersion::OsmosisV0_50_14V30,
        values,
        "A",
        |_| Err("unexpected codec call"),
        decode,
    );
    assert_eq!(result, Ok(vec![address(b'a')]));
}
