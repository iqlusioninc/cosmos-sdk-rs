//! Match each application's Go evidence `BeginBlocker`, including early exits.
use cosmos_sdk_slashing::evidence::{self, Equivocation, Error, Keeper, MaxAge, Validator};
use cosmos_sdk_version::EvidenceVersion;
use prost::Message;
use prost_types::Timestamp;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Step<T> = std::result::Result<T, &'static str>;

struct Recording<'a> {
    flag: &'a str,
    calls: Vec<String>,
    fail_at: Option<usize>,
}

impl Recording<'_> {
    fn log(&mut self, name: impl Into<String>) -> Step<()> {
        self.calls.push(name.into());
        if Some(self.calls.len()) == self.fail_at {
            return Err("keeper failed");
        }
        Ok(())
    }
}

impl Keeper for Recording<'_> {
    type Error = &'static str;

    fn validator(&mut self) -> Step<Option<Validator>> {
        self.log("validator")?;
        Ok((self.flag != "missing").then_some(Validator {
            has_operator: self.flag != "no-operator",
            unbonded: self.flag == "unbonded",
            jailed: self.flag == "jailed",
        }))
    }

    fn has_pubkey(&mut self) -> Step<bool> {
        self.log("pubkey")?;
        Ok(self.flag != "no-key")
    }

    fn has_signing_info(&mut self) -> Step<bool> {
        self.log("signing")?;
        Ok(self.flag != "no-info")
    }

    fn is_tombstoned(&mut self) -> Step<bool> {
        self.log("tombstoned")?;
        Ok(self.flag == "tombstone")
    }

    fn slash(&mut self, power: i64, distribution_height: i64) -> Step<()> {
        self.log("fraction")?;
        self.log(format!("slash({power},{distribution_height})"))
    }

    fn jail(&mut self) -> Step<()> {
        self.log("jail")
    }

    fn jail_until(&mut self, seconds: i64) -> Step<()> {
        self.log(format!("until({seconds},0)"))
    }

    fn tombstone(&mut self) -> Step<()> {
        self.log("tombstone")
    }

    fn persist(&mut self) -> Step<()> {
        self.log("store")
    }
}

const INFRACTION: Equivocation = Equivocation {
    kind: 1,
    height: 99,
    power: 31,
    time: (1_700_000_000, 123_456_789),
};

#[derive(Message)]
struct Wire {
    #[prost(int64, tag = "1")]
    height: i64,
    #[prost(message, required, tag = "2")]
    time: Timestamp,
    #[prost(int64, tag = "3")]
    power: i64,
    #[prost(string, tag = "4")]
    address: String,
}

fn check_record(fields: &[&str]) -> Result<()> {
    let ["store", key, value] = *fields else {
        return Err("missing evidence record".into());
    };
    let raw = Wire {
        height: INFRACTION.height,
        time: Timestamp {
            seconds: INFRACTION.time.0,
            nanos: INFRACTION.time.1,
        },
        power: INFRACTION.power,
        address: "cosmosvalcons1zut3w9chzut3w9chzut3w9chzut3w9ch36k0lq".into(),
    }
    .encode_to_vec();
    let (actual_key, actual_value) = evidence::record(raw);
    assert_eq!(hex::encode(actual_key), key);
    assert_eq!(hex::encode(actual_value), value);
    Ok(())
}

#[test]
fn match_begin_block_and_its_evidence_record() -> Result<()> {
    for &version in EvidenceVersion::SUPPORTED {
        let fixture = match version {
            EvidenceVersion::EmbeddedV0_46 => include_str!("evidence/legacy.tsv"),
            EvidenceVersion::CelestiaV0_1_2 => include_str!("evidence/celestia.tsv"),
            EvidenceVersion::UpstreamV0_1_1 | EvidenceVersion::UpstreamV0_2_0 => {
                include_str!("evidence/upstream.tsv")
            }
        };
        let mut lines = fixture.lines();
        check_record(
            &lines
                .next_back()
                .ok_or("empty evidence fixture")?
                .split('\t')
                .collect::<Vec<_>>(),
        )?;
        assert_eq!(lines.clone().count(), 21);
        for line in lines {
            let fields = line.split('\t').collect::<Vec<_>>();
            let [name, kind, blocks, nanos, flag, code, trace] = fields[..] else {
                return Err("bad evidence scenario".into());
            };
            let evidence = Equivocation {
                kind: kind.parse()?,
                ..INFRACTION
            };
            let elapsed: i64 = nanos.parse()?;
            let now = (
                evidence.time.0 + elapsed / 1_000_000_000,
                evidence.time.1 + i32::try_from(elapsed % 1_000_000_000)?,
            );
            let max_age = (flag != "no-params").then_some(MaxAge {
                blocks: 10,
                nanos: 20_000_000_000,
            });
            let mut keeper = Recording {
                flag,
                calls: Vec::new(),
                fail_at: None,
            };
            let result = evidence.handle(
                version,
                &mut keeper,
                99 + blocks.parse::<i64>()?,
                now,
                max_age,
            );
            let got = match result {
                Ok(()) => "ok",
                Err(Error::MissingSigningInfo) => "missing-signing-info",
                Err(Error::MissingValidator) => "missing-validator",
                Err(Error::Keeper(error)) => return Err(error.into()),
            };
            assert_eq!(got, code, "{version:?}/{name}");
            let actual = if keeper.calls.is_empty() {
                "-".into()
            } else {
                keeper.calls.join(",")
            };
            assert_eq!(actual, trace, "{version:?}/{name}");
        }
    }
    Ok(())
}

#[test]
fn each_failed_keeper_access_stops_the_handler() {
    for &version in EvidenceVersion::SUPPORTED {
        for fail in 1..=10 {
            let mut keeper = Recording {
                flag: "normal",
                calls: Vec::new(),
                fail_at: Some(fail),
            };
            assert_eq!(
                INFRACTION.handle(version, &mut keeper, 100, INFRACTION.time, None),
                Err(Error::Keeper("keeper failed"))
            );
            assert_eq!(keeper.calls.len(), fail);
        }
    }
}

#[test]
fn extreme_time_differences_saturate_like_go() {
    let mut keeper = Recording {
        flag: "normal",
        calls: Vec::new(),
        fail_at: None,
    };
    let ev = Equivocation {
        time: (-62_135_596_800, 0),
        ..INFRACTION
    };
    let max = Some(MaxAge {
        blocks: 0,
        nanos: i64::MAX,
    });
    assert_eq!(
        ev.handle(
            EvidenceVersion::UpstreamV0_2_0,
            &mut keeper,
            100,
            (253_402_300_799, 0),
            max
        ),
        Ok(())
    );
    assert_eq!(keeper.calls.last().map(String::as_str), Some("store"));
}
