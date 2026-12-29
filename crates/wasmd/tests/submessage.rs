//! Reference vectors from both pinned wasmd message dispatchers.

use cosmos_sdk_wasmd::{
    errors::{self, CODESPACE, EXECUTE_FAILED},
    submessage::{Action, ReplyError, ReplyOn},
};

#[test]
fn decisions_and_error_text_match_both_go_keepers() -> Result<(), String> {
    let cases = include_str!("fixtures/replies.tsv");
    assert_eq!(cases.lines().count(), 20);
    for case in cases.lines() {
        let mut fields = case.split('\t');
        let mode = match fields.next() {
            Some("never") => ReplyOn::Never,
            Some("success") => ReplyOn::Success,
            Some("error") => ReplyOn::Error,
            Some("always") => ReplyOn::Always,
            _ => return Err(case.to_owned()),
        };
        let result = match fields.next() {
            Some("success") => Ok(17),
            Some("execution") => Err(ReplyError::Deterministic(
                errors::log(EXECUTE_FAILED, "rejected").ok_or("unknown wasm error")?,
            )),
            Some("ordinary" | "reply") => Err(ReplyError::Redacted {
                codespace: CODESPACE,
                code: EXECUTE_FAILED,
            }),
            Some("unknown") => Err(ReplyError::Redacted {
                codespace: "undefined",
                code: 1,
            }),
            _ => return Err(case.to_owned()),
        };
        let success = result.is_ok();
        let action = mode.after(result);
        assert_eq!(action.commits(), success);
        assert_eq!(
            fields.next(),
            Some(if action.commits() { "1" } else { "0" }),
            "{case}"
        );
        let (name, text) = match action {
            Action::Continue => ("continue", String::from("-")),
            Action::Abort(_) => ("abort", String::from("-")),
            Action::Reply(Ok(value)) => {
                assert_eq!(value, 17);
                ("success", String::from("-"))
            }
            Action::Reply(Err(err)) => ("error", err.into_text()),
        };
        assert_eq!(fields.next(), Some(name), "{case}");
        assert_eq!(fields.next(), Some(text.as_str()), "{case}");
        assert!(fields.next().is_none());
    }
    Ok(())
}
