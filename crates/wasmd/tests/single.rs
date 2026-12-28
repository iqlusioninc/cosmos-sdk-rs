//! Go's `StakingQuerier` with the real staking conversion and a recorded keeper.
use cosmos_sdk_coins::staking::ExchangeRate;
use cosmos_sdk_math::{Int, LegacyDec};
use cosmos_sdk_wasmd::staking::{Coin, Delegation, DelegationKeeper, Error, delegation};
use cosmos_sdk_wasmd::{AddressApi, Verifier, Version};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Rate = (Int, LegacyDec);

struct View {
    owner: Vec<u8>,
    op: Vec<u8>,
    record: Option<Delegation<LegacyDec>>,
    rate: Option<Rate>,
    denom: String,
    receiving: bool,
    rewards: Vec<Coin>,
    reads: Vec<String>,
    stop: Option<&'static str>,
}

impl View {
    fn record(&mut self, name: &'static str) -> Result<()> {
        self.reads.push(name.to_owned());
        if self.stop == Some(name) {
            return Err(name.into());
        }
        Ok(())
    }
}

impl DelegationKeeper for View {
    type Shares = LegacyDec;
    type Validator = Rate;
    type Error = Box<dyn std::error::Error>;

    fn get_delegation(&mut self, owner: &[u8], op: &[u8]) -> Result<Option<Delegation<LegacyDec>>> {
        assert_eq!(owner, self.owner);
        assert_eq!(op, self.op);
        self.record("delegation")?;
        Ok(self.record.take())
    }

    fn validator(&mut self, op: &[u8]) -> Result<Rate> {
        self.reads.push(hex::encode(op));
        self.rate.take().ok_or_else(|| "unknown validator".into())
    }

    fn bond_denom(&mut self) -> Result<String> {
        self.record("denom")?;
        Ok(self.denom.clone())
    }

    fn tokens((tokens, supply): &Rate, shares: &LegacyDec) -> Result<String> {
        let rate = ExchangeRate {
            tokens,
            shares: supply,
        };
        Ok(rate.tokens_from_shares(shares)?.truncate_int().to_string())
    }

    fn receiving(&mut self, owner: &[u8], op: &[u8]) -> Result<bool> {
        assert_eq!(owner, self.owner);
        assert_eq!(op, self.op);
        self.record("receiving")?;
        Ok(self.receiving)
    }

    fn rewards(&mut self, owner: &[u8], op: &[u8], _: &Rate, _: &LegacyDec) -> Result<Vec<Coin>> {
        assert_eq!(owner, self.owner);
        assert_eq!(op, self.op);
        self.record("rewards")?;
        Ok(std::mem::take(&mut self.rewards))
    }
}

fn fixture(api: AddressApi<'_>, row: &[&str]) -> Result<View> {
    let owner = hex::decode(row[1])?;
    let fields: Vec<_> = row[3].split(',').collect();
    let op = hex::decode(fields[0])?;
    let prefix = format!("{}valoper", api.prefix);
    let operators = AddressApi {
        prefix: &prefix,
        ..api
    };
    let (record, rate) = if fields[1] == "-" {
        (None, None)
    } else {
        (
            Some(Delegation {
                delegator: api.humanize(&owner).0?,
                validator: operators.humanize(&op).0?,
                shares: LegacyDec::unmarshal(fields[3].as_bytes())?,
            }),
            Some((
                Int::unmarshal(fields[1].as_bytes())?,
                LegacyDec::unmarshal(fields[2].as_bytes())?,
            )),
        )
    };
    let mut rewards = Vec::new();
    for value in row[5].split(';').filter(|value| *value != "-") {
        let (denom, scaled) = value.split_once(',').ok_or("reward")?;
        rewards.push(Coin {
            denom: denom.to_owned(),
            amount: LegacyDec::unmarshal(scaled.as_bytes())?
                .truncate_int()
                .to_string(),
        });
    }
    Ok(View {
        owner,
        op,
        record,
        rate,
        denom: row[2].to_owned(),
        receiving: row[4] == "1",
        rewards,
        reads: vec![],
        stop: None,
    })
}

#[test]
fn matches_each_full_delegation_and_its_keeper_reads() -> Result<()> {
    let mut count = 0;
    for line in include_str!("fixtures/single.tsv").lines() {
        let row: Vec<_> = line.split('\t').collect();
        assert_eq!(row.len(), 8);
        for version in [Version::V0_54_12, Version::V0_60_11] {
            let api = AddressApi {
                prefix: row[0],
                version,
                verifier: if row[0] == "osmo" {
                    Verifier::Osmosis
                } else {
                    Verifier::Sdk
                },
            };
            let mut view = fixture(api, &row)?;
            let response = delegation(api, &view.owner.clone(), &view.op.clone(), &mut view)
                .map_err(|e| format!("{e:?}"))?;
            assert_eq!(view.reads.join(","), row[6]);
            assert_eq!(serde_json::to_string(&response)?, row[7]);
            count += 1;
        }
    }
    assert_eq!(count, 24);
    Ok(())
}

#[test]
fn failures_never_start_a_later_read() -> Result<()> {
    let row: Vec<_> = include_str!("fixtures/single.tsv")
        .lines()
        .nth(1)
        .ok_or("no position")?
        .split('\t')
        .collect();
    let api = AddressApi {
        prefix: row[0],
        version: Version::V0_60_11,
        verifier: Verifier::Sdk,
    };
    for stop in ["delegation", "denom", "receiving", "rewards"] {
        let mut view = fixture(api, &row)?;
        view.stop = Some(stop);
        let result = delegation(api, &view.owner.clone(), &view.op.clone(), &mut view);
        assert!(matches!(result, Err(Error::Lookup(_))));
        assert_eq!(view.reads.last().map(String::as_str), Some(stop));
    }
    Ok(())
}
