//! SDK bank send defaults, overrides and observable read order.

use cosmos_sdk_coins::bank::first_disabled;

#[test]
fn no_denominations_does_no_work() {
    let mut calls = 0;
    let result = first_disabled(
        &mut calls,
        [],
        |n| {
            *n += 1;
            Err(())
        },
        |n, _| {
            *n += 1;
            Err(())
        },
    );
    assert_eq!(result, Ok(None));
    assert_eq!(calls, 0);
}

#[test]
fn reads_one_default_then_stops_on_the_first_disabled_denom() {
    for (default, denied, reads) in [
        (true, "ucc", vec!["params", "uaa", "ubb", "ucc"]),
        (false, "ubb", vec!["params", "uaa", "ubb"]),
    ] {
        let mut calls = Vec::new();
        let result = first_disabled(
            &mut calls,
            ["uaa", "ubb", "ucc", "udd"],
            |c| {
                c.push("params");
                Ok(default)
            },
            |c, denom| {
                c.push(denom);
                match denom {
                    "uaa" => Ok(Some(true)),
                    "ubb" => Ok(None),
                    "ucc" => Ok(Some(false)),
                    _ => Err("read beyond first disabled"),
                }
            },
        );
        assert_eq!(result, Ok(Some(denied)));
        assert_eq!(calls, reads);
    }
}

#[test]
fn an_unavailable_read_never_substitutes_a_default() {
    let error = first_disabled(
        &mut (),
        ["uosmo"],
        |()| Err("params"),
        |(), _| Ok(Some(true)),
    );
    assert_eq!(error, Err("params"));
    let error = first_disabled(&mut (), ["uosmo"], |()| Ok(true), |(), _| Err("proof"));
    assert_eq!(error, Err("proof"));
    let allowed = first_disabled(
        &mut (),
        ["aab"],
        |()| Ok::<_, ()>(false),
        |(), _| Ok(Some(true)),
    );
    assert_eq!(allowed, Ok(None));
}
