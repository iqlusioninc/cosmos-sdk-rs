//! Sign document byte fixtures, string encoding and error precedence.

use cosmos_sdk_signing::{Extensions, SignDoc, json_bytes, json_string};

fn doc() -> SignDoc<'static, &'static str, &'static str> {
    SignDoc {
        account_number: 0,
        chain_id: "chain-1",
        amount: &[],
        gas: 0,
        granter: "",
        payer: "",
        memo: "",
        messages: &[],
        sequence: 0,
        timeout_height: 0,
    }
}

#[test]
fn empty_lists_have_distinct_encodings() -> Result<(), &'static str> {
    let actual = doc().encode(
        json_string,
        |_, _| Err("no coins"),
        |_, _, _| Err("no messages"),
        || Ok(Extensions::default()),
    )?;
    assert_eq!(
        actual,
        r#"{"account_number":"0","chain_id":"chain-1","fee":{"amount":[],"gas":"0"},"memo":"","msgs":null,"sequence":"0"}"#
    );
    Ok(())
}

#[test]
fn orders_fields_and_keeps_message_order() -> Result<(), &'static str> {
    let doc = SignDoc {
        account_number: u64::MAX,
        chain_id: "chain-1",
        amount: &[
            r#"{"amount":"1","denom":"stake"}"#,
            r#"{"amount":"7","denom":"uatom"}"#,
        ],
        gas: 120_000,
        granter: "g",
        payer: "p",
        memo: "<memo>&\n",
        messages: &[r#"{"type":"B","value":{}}"#, r#"{"type":"A","value":{}}"#],
        sequence: 97,
        timeout_height: 111,
    };
    let mut next = 0;
    let actual = doc.encode(
        json_string,
        |coin, out| {
            out.push_str(coin);
            Ok(())
        },
        |i, msg, out| {
            assert_eq!(i, next);
            next += 1;
            out.push_str(msg);
            Ok(())
        },
        || {
            Ok(Extensions {
                timeout_timestamp: Some("2026-01-01T00:00:00Z".into()),
                unordered: true,
            })
        },
    )?;
    assert_eq!(
        actual,
        concat!(
            r#"{"account_number":"18446744073709551615","chain_id":"chain-1","fee":{"amount":["#,
            r#"{"amount":"1","denom":"stake"},{"amount":"7","denom":"uatom"}],"gas":"120000","granter":"g","payer":"p"},"#,
            r#""memo":"\u003cmemo\u003e\u0026\n","msgs":[{"type":"B","value":{}},{"type":"A","value":{}}],"sequence":"97","#,
            r#""timeout_height":"111","timeout_timestamp":"2026-01-01T00:00:00Z","unordered":true}"#
        )
    );
    Ok(())
}

#[test]
fn preserves_the_first_error() {
    let bad = SignDoc {
        amount: &["bad"],
        messages: &["bad"],
        ..doc()
    };
    let encode = |d: SignDoc<'_, &str, &str>| {
        d.encode(
            json_string,
            |_, _| Err("coin"),
            |_, _, _| Err("message"),
            || Err("extension"),
        )
    };
    assert_eq!(encode(bad), Err("coin"));
    assert_eq!(
        encode(SignDoc {
            messages: &["bad"],
            ..doc()
        }),
        Err("message")
    );
    assert_eq!(encode(doc()), Err("extension"));
}

#[test]
fn go_strings_distinguish_invalid_bytes_from_literal_replacements() {
    let mut out = String::new();
    json_bytes(
        &mut out,
        b"\x00\x1f\x08\x0c\r\t\"\\\xf0\x9f\xef\xbf\xbd",
        String::push,
    );
    assert_eq!(out, r#""\u0000\u001f\b\f\r\t\"\\\ufffd\ufffd�""#);
    out.clear();
    json_string(&mut out, "必\u{2028}\u{2029}");
    assert_eq!(out, r#""必\u2028\u2029""#);
}
