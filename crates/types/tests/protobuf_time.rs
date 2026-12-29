//! Replay the pinned Go results from conformance/time.

use cosmos_sdk_types::time::{
    duration_from_proto, duration_to_proto, format_json_duration, format_json_timestamp,
    go_duration_string, parse_duration, validate_timestamp,
};

fn json(value: Option<String>) -> String {
    value.map_or_else(|| "invalid".into(), |v| format!("\"{v}\""))
}

#[test]
fn cosmos_protobuf_time_and_json() -> Result<(), Box<dyn std::error::Error>> {
    let mut totals = [0; 5];
    for line in include_str!("fixtures/time.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        match row.as_slice() {
            ["timestamp", seconds, nanos, want] => {
                match validate_timestamp(seconds.parse()?, nanos.parse()?) {
                    Ok(()) => assert_eq!(*want, "ok", "{line}"),
                    Err(error) => assert_eq!(error.to_string(), *want, "{line}"),
                }
                totals[4] += 1;
            }
            ["convert", seconds, nanos, want] => {
                let parts = (seconds.parse()?, nanos.parse()?);
                match duration_from_proto(parts.0, parts.1) {
                    Ok(value) => {
                        assert_eq!(value.to_string(), *want, "{line}");
                        assert_eq!(duration_to_proto(value), parts, "{line}");
                    }
                    Err(error) => assert_eq!(error.to_string(), *want, "{line}"),
                }
                totals[3] += 1;
            }
            ["json", seconds, nanos, timestamp, duration] => {
                let s = seconds.parse()?;
                let ns = nanos.parse()?;
                assert_eq!(json(format_json_timestamp(s, ns)), *timestamp, "{line}");
                assert_eq!(json(format_json_duration(s, ns)), *duration, "{line}");
                totals[0] += 1;
            }
            ["parse", source, want, display] => {
                let input = String::from_utf8(hex::decode(source)?)?;
                let all = parse_duration(&input)?;
                assert_eq!(all, want.parse::<i64>()?, "{line}");
                assert_eq!(go_duration_string(i128::from(all)), *display, "{line}");
                assert_eq!(parse_duration(display), Ok(all));
                totals[1] += 1;
            }
            ["error", source, want] => {
                let input = String::from_utf8(hex::decode(source)?)?;
                assert_eq!(parse_duration(&input), Err((*want).into()), "{line}");
                totals[2] += 1;
            }
            _ => return Err(line.into()),
        }
    }
    assert_eq!(totals, [18, 22, 16, 21, 17]);
    Ok(())
}

#[test]
fn sdk_duration_clamps_the_sum_to_go_int64() {
    assert_eq!(go_duration_string(i128::MIN), "-2562047h47m16.854775808s");
    assert_eq!(go_duration_string(i128::MAX), "2562047h47m16.854775807s");
}

#[test]
fn duration_round_trips_across_units() {
    for n in 0..512_i128 {
        for factor in [1, 1_000, 1_000_000, 1_000_000_000, 3_600_000_000_000] {
            for value in [n * factor - 1, n * factor, n * factor + 1] {
                for signed in [value, -value] {
                    let text = go_duration_string(signed);
                    assert_eq!(parse_duration(&text).map(i128::from), Ok(signed), "{text}");
                }
            }
        }
    }
}
