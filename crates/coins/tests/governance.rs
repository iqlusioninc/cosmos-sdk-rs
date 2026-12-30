//! Run the same ballots through the SDK profiles used by the Go keepers.
use cosmos_sdk_coins::governance::{
    SINGLE_WEIGHT, VoteError, valid_option, valid_weighted_option, validate_weighted,
};
use cosmos_sdk_store::{governance, length_prefixed};
use cosmos_sdk_types::address::bech32::Codec;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use prost::Message;
use std::{error::Error, fmt::Write as _};

const PROPOSAL: u64 = 0x0102_0304_0506_0708;

#[derive(Clone, Message)]
struct Vote {
    #[prost(uint64, tag = "1")]
    proposal: u64,
    #[prost(string, tag = "2")]
    voter: String,
    #[prost(message, repeated, tag = "4")]
    options: Vec<OptionVote>,
    #[prost(string, tag = "5")]
    metadata: String,
}

#[derive(Clone, Message)]
struct OptionVote {
    #[prost(int32, tag = "1")]
    option: i32,
    #[prost(string, tag = "2")]
    weight: String,
}

fn hex(bytes: &[u8]) -> Result<String, std::fmt::Error> {
    let mut text = String::new();
    for byte in bytes {
        write!(text, "{byte:02x}")?;
    }
    Ok(text)
}

#[test]
fn matches_the_v1_ballots_keys_and_store_values() -> Result<(), Box<dyn Error>> {
    let address = [0x11; 20];
    let voter = Codec::Sdk("cosmos")
        .encode(&address)
        .map_err(|_| "fixture voter encoding")?;
    let key = governance::vote(PROPOSAL, &length_prefixed(&address)?);
    assert!(key.starts_with(&governance::votes(PROPOSAL)));
    let mut accepted = 0;
    let mut rejected = 0;
    for line in include_str!("fixtures/governance.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [kind, spec, raw_key, raw_vote, status] = fields.as_slice() else {
            return Err("invalid governance vector".into());
        };
        let mut options = Vec::new();
        for pair in spec.split_terminator(',') {
            let (choice, weight) = pair.split_once(':').ok_or("missing separator")?;
            options.push(OptionVote {
                option: choice.parse()?,
                weight: weight.into(),
            });
        }
        let validation = match *kind {
            "weighted" => validate_weighted(options.iter().map(|o| (o.option, o.weight.as_str()))),
            "single" => {
                let only = options.first_mut().ok_or("missing option")?;
                only.weight = SINGLE_WEIGHT.into();
                valid_option(only.option)
                    .then_some(())
                    .ok_or(VoteError::Invalid(0))
            }
            _ => return Err("unknown vote kind".into()),
        };
        match validation {
            Ok(()) => {
                assert_eq!(*status, "ok", "{line}");
                assert_eq!(hex(&key)?, *raw_key);
                for o in &options {
                    assert!(valid_weighted_option(o.option, &o.weight));
                }
                let record = Vote {
                    proposal: PROPOSAL,
                    voter: voter.clone(),
                    options,
                    metadata: "v1".into(),
                };
                assert_eq!(hex(&record.encode_to_vec())?, *raw_vote, "{line}");
                accepted += 1;
            }
            Err(err) => {
                let code = if err == VoteError::Empty {
                    "sdk/18"
                } else {
                    "gov/7"
                };
                for &sdk in SdkVersion::SUPPORTED {
                    let detail = err
                        .detail(sdk)
                        .map_or_else(String::new, |s| format!(" {}", s.to_lowercase()));
                    assert_eq!(format!("{code}{detail}"), *status, "{line}");
                }
                assert_eq!(*raw_key, "");
                assert_eq!(*raw_vote, "");
                rejected += 1;
            }
        }
    }
    assert_eq!(accepted, 14);
    assert_eq!(rejected, 32);
    Ok(())
}

#[test]
fn rejects_the_first_bad_option_and_defers_the_total_check() {
    let malformed = [(1, "1"), (2, "1"), (1, "invalid")];
    assert_eq!(validate_weighted(malformed), Err(VoteError::Invalid(2)));
    assert_eq!(
        validate_weighted([(1, "1"), (1, "1")]),
        Err(VoteError::Duplicate)
    );
    assert_eq!(validate_weighted([(1, "0.5")]), Err(VoteError::BelowOne));
    assert_eq!(
        validate_weighted([(1, "1"), (2, "1")]),
        Err(VoteError::AboveOne)
    );
}

#[test]
fn legacy_validation_precedes_the_collections_voting_index() {
    let legacy = SdkVersion::Celestia(CelestiaSdk::V0_46);
    assert_eq!(
        VoteError::Duplicate.detail(legacy),
        Some("Duplicated vote option")
    );
    for &sdk in SdkVersion::SUPPORTED {
        let voting = governance::voting_period(sdk, PROPOSAL);
        if sdk == legacy {
            assert!(voting.is_none());
        } else {
            assert_eq!(voting, Some([4, 1, 2, 3, 4, 5, 6, 7, 8]));
            assert_eq!(
                VoteError::Duplicate.detail(sdk),
                Some("duplicated vote option")
            );
        }
    }
}
