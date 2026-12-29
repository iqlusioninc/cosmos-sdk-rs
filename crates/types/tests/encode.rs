//! Raw Bech32 and account encodings from every supported Go SDK.
use cosmos_sdk_types::address::bech32::{
    Codec, Error, MAX_ADDRESS_LEN, convert_and_encode, decode_and_convert,
};

#[test]
fn sdk_account_encodings_match_go() -> Result<(), String> {
    let rows = include_str!("fixtures/encode.tsv");
    assert_eq!(rows.lines().count(), 96);
    for (index, row) in rows.lines().enumerate() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [prefix, size, raw, account] = fields.as_slice() else {
            return Err(row.into());
        };
        let size: usize = size.parse().map_err(|_| row.to_owned())?;
        let input: Vec<u8> = (0..size)
            .map(|pos| (17 * (index / 16) + 37 * pos).to_le_bytes()[0])
            .collect();
        let text = convert_and_encode(prefix, &input).map_err(|e| e.to_string())?;
        assert_eq!(text, *raw, "{prefix} {size}");
        let (hrp, decoded) = decode_and_convert(text.as_bytes())?;
        assert_eq!(hrp, *prefix);
        assert_eq!(decoded, input);
        let expected = if *account == "-" { "" } else { account };
        for codec in [Codec::Sdk(prefix), Codec::Auth(prefix)] {
            assert_eq!(codec.encode(&input).map_err(|e| e.to_string())?, expected);
            let decoded = codec.decode(text.as_bytes());
            match size {
                0 => assert_eq!(decoded, Err(Error::Empty)),
                1..=MAX_ADDRESS_LEN => assert_eq!(decoded.as_deref(), Ok(input.as_slice())),
                _ => assert_eq!(decoded, Err(Error::TooLong(size))),
            }
        }
    }
    Ok(())
}
