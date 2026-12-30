//! Compare the projection used at the host boundary with encoding/json.

use cosmos_sdk_json::structure::{Fail, INT, Struct, Type, read};

const ITEM: Type = Type::Struct(&Struct {
    name: "main.Item",
    fields: &[("label", Type::String), ("count", Type::Uint32)],
});
#[test]
fn amounts_and_wasm_arrays_have_their_own_decoders() -> Result<(), Fail> {
    const ENTRY: Type = Type::Struct(&Struct {
        name: "test.Payment",
        fields: &[("amount", INT), ("rows", Type::Array(&ITEM))],
    });
    let raw = br#"{"amount":"0x1e","rows":[{"label":"a"}],"rows":[{"count":1}]}"#;
    assert_eq!(
        read(raw, &ENTRY)?,
        serde_json::json!({"amount":"30","rows":[{"label":"","count":1}]})
    );
    assert!(read(br#"{"amount":null}"#, &ENTRY).is_err());
    assert!(read(br#"{"amount":123}"#, &ENTRY).is_err());
    Ok(())
}

#[test]
fn sdk_integer_diagnostics_and_updates() -> Result<(), Fail> {
    const PAYMENT: Type = Type::Struct(&Struct {
        name: "test.Payment",
        fields: &[("to", Type::String), ("amount", INT)],
    });
    assert!(read(b"{}", &PAYMENT)?["amount"].is_null());
    let updated = read(br#"{"amount":"1","Amount":"0x2a"}"#, &PAYMENT)?;
    assert_eq!(updated["amount"], "42");
    for (raw, expected) in [
        (
            r#"{"amount":null}"#,
            r#"math/big: cannot unmarshal "" into a *big.Int"#,
        ),
        (
            r#"{"to":false,"amount":"-0o8","amount":"2"}"#,
            r#"math/big: cannot unmarshal "-0o8" into a *big.Int"#,
        ),
        (
            r#"{"amount":"a\nb"}"#,
            r#"math/big: cannot unmarshal "a\nb" into a *big.Int"#,
        ),
    ] {
        assert_eq!(
            read(raw.as_bytes(), &PAYMENT)
                .err()
                .map(Fail::into_text)
                .as_deref(),
            Some(expected)
        );
    }
    let overflow = "9".repeat(78);
    let input = format!(r#""{overflow}""#);
    assert_eq!(
        read(input.as_bytes(), &INT).err().map(Fail::into_text),
        Some(format!("integer out of range: {overflow}"))
    );
    Ok(())
}
