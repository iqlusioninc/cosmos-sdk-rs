//! Compare reward period retention and serialized event writes with
//! `BeforeValidatorSlashed` in the ten supported Go module graphs.
use cosmos_sdk_coins::distribution::{RetainError, SlashError, SlashKeeper, record_slash};
use cosmos_sdk_math::LegacyDec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

struct Trace<'a> {
    failure: &'a str,
    writes: Vec<&'static str>,
    event: Vec<u8>,
    height: u64,
}

impl SlashKeeper for Trace<'_> {
    type Error = &'static str;

    fn close_period(&mut self) -> Result<u64, Self::Error> {
        self.writes.push("del05");
        if self.failure == "close" {
            return Err("error");
        }
        self.writes.extend(["set05", "set06"]);
        Ok(1)
    }

    fn retain_period(&mut self, period: u64) -> Result<(), RetainError<Self::Error>> {
        assert_eq!(period, 1);
        match self.failure {
            "panic" => return Err(RetainError::Fatal("panic")),
            "retain" => return Err(RetainError::Returned("error")),
            _ => {}
        }
        self.writes.push("set05");
        Ok(())
    }

    fn write_event(&mut self, height: u64, period: u64, value: Vec<u8>) -> Result<(), Self::Error> {
        assert_eq!(height, self.height);
        assert_eq!(period, 1);
        if self.failure == "event" {
            return Err("error");
        }
        self.writes.push("set08");
        self.event = value;
        Ok(())
    }
}

#[test]
fn all_release_profiles_match_the_go_slash_hook() -> Result<(), Box<dyn std::error::Error>> {
    let mut count = 0;
    for row in include_str!("fixtures/slash-events.tsv").lines() {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 9);
        let height = fields[0].parse::<i64>()?;
        let fraction = LegacyDec::from_str_go(fields[1])?;
        for &sdk in SdkVersion::SUPPORTED {
            let mut keeper = Trace {
                failure: fields[2],
                writes: vec![],
                event: vec![],
                height: height.cast_unsigned(),
            };
            let result = record_slash(sdk, height, &fraction, &mut keeper);
            let status = match result {
                Ok(()) => "ok",
                Err(SlashError::InvalidFraction) => "invalid",
                Err(SlashError::Keeper(error)) => error,
            };
            let offset = match sdk {
                SdkVersion::UpstreamV0_53_9 | SdkVersion::Celestia(CelestiaSdk::V0_46) => 6,
                _ => 3,
            };
            assert_eq!(status, fields[offset], "{sdk:?} {row}");
            assert_eq!(keeper.writes.join(","), fields[offset + 1], "{sdk:?} {row}");
            let mut encoded = String::from("x");
            for b in keeper.event {
                use std::fmt::Write as _;
                write!(encoded, "{b:02x}")?;
            }
            assert_eq!(encoded, fields[offset + 2], "{sdk:?} {row}");
            count += 1;
        }
    }
    assert_eq!(count, 10 * SdkVersion::SUPPORTED.len());
    Ok(())
}
