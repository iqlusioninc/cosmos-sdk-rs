//! Stake-weighted votes and proposal outcomes. Address conversion,
//! state iteration and proposal execution belong to the host.

use crate::staking::ExchangeRate;
use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::{collections::BTreeMap, fmt};

/// The upstream keeper saves vote keys and deletes them after closing
/// the iterator. The other SDKs delete each key as they walk the votes.
#[must_use]
pub const fn defer_vote_removal(sdk: SdkVersion) -> bool {
    matches!(sdk, SdkVersion::UpstreamV0_53_9)
}

/// A bonded validator's exchange rate and the shares whose owners voted
/// directly. Deduct shares before conversion to avoid rounding twice.
#[derive(Debug, Clone)]
pub struct ValidatorPower {
    tokens: Int,
    shares: LegacyDec,
    deductions: LegacyDec,
}

impl ValidatorPower {
    /// Start from the bonded tokens and all shares at tally time.
    #[must_use]
    pub fn new(tokens: Int, shares: LegacyDec) -> Self {
        Self {
            tokens,
            shares,
            deductions: LegacyDec::zero(),
        }
    }

    fn power(&self, shares: &LegacyDec) -> Result<LegacyDec> {
        ExchangeRate {
            tokens: &self.tokens,
            shares: &self.shares,
        }
        .tokens_from_shares(shares)
    }

    /// Account for one delegation whose owner voted directly. This also
    /// applies when the owner votes with a self-delegation.
    ///
    /// # Errors
    /// Returns a decimal overflow or a zero denominator.
    pub fn delegate(&mut self, shares: &LegacyDec) -> Result<LegacyDec> {
        let (deductions, power) = self.delegation(shares)?;
        self.deductions = deductions;
        Ok(power)
    }

    fn delegation(&self, shares: &LegacyDec) -> Result<(LegacyDec, LegacyDec)> {
        let deductions = self.deductions.checked_add(shares)?;
        Ok((deductions, self.power(shares)?))
    }

    /// Voting power inherited by the validator's own ballot, if any.
    ///
    /// # Errors
    /// Returns a decimal overflow or a zero denominator.
    pub fn remaining(&self) -> Result<LegacyDec> {
        self.power(&self.shares.checked_sub(&self.deductions)?)
    }
}

/// Configuration supplied by the governance keeper. Legacy proposals
/// always use the ordinary threshold and have fixed deposit rules.
#[derive(Debug, Clone)]
pub struct TallyParams {
    /// Minimum participation among all bonded tokens.
    pub quorum: LegacyDec,
    /// A yes fraction equal to this threshold fails.
    pub threshold: LegacyDec,
    /// Alternative threshold for expedited proposals.
    pub expedited_threshold: LegacyDec,
    /// A veto must strictly exceed this fraction of participating power.
    pub veto_threshold: LegacyDec,
    /// Burn deposits when participation falls short.
    pub burn_vote_quorum: bool,
    /// Burn deposits when veto power exceeds its threshold.
    pub burn_vote_veto: bool,
}

/// The keeper decides both outcomes before executing a passed proposal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Decision {
    /// Whether the proposal passed the voting phase.
    pub passes: bool,
    /// Whether the keeper should burn the deposits.
    pub burn_deposits: bool,
}

/// An invalid stored choice or an arithmetic failure during counting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CountError {
    /// Stored option outside the four recognized choices.
    UnknownChoice(i32),
    /// Invalid decimal, overflow or division by zero.
    Arithmetic(MathError),
}

impl fmt::Display for CountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownChoice(value) => write!(f, "unknown vote option {value}"),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for CountError {}

impl From<MathError> for CountError {
    fn from(error: MathError) -> Self {
        Self::Arithmetic(error)
    }
}

struct ValidatorVote<W> {
    power: ValidatorPower,
    ballot: Vec<W>,
}

/// One proposal's bonded validators and running delegation tally.
/// Each host supplies its own weighted option type and operator addresses.
/// Only bonded validators' ballots need to be retained until the final pass.
pub struct VoteCounter<W> {
    validators: BTreeMap<String, ValidatorVote<W>>,
    option: fn(&W) -> (i32, &str),
    tally: Tally,
}

impl<W> VoteCounter<W> {
    /// Use the last record for a repeated operator, as the SDK map does.
    pub fn new(
        bonded: impl IntoIterator<Item = (String, ValidatorPower)>,
        option: fn(&W) -> (i32, &str),
    ) -> Self {
        let mut validators = BTreeMap::new();
        for (operator, power) in bonded {
            validators.insert(
                operator,
                ValidatorVote {
                    power,
                    ballot: Vec::new(),
                },
            );
        }
        Self {
            validators,
            option,
            tally: Tally::default(),
        }
    }

    /// Retain a voter's choices if the voter is also a bonded validator.
    /// Its own delegation is still counted by `record_delegation`.
    pub fn record_validator(&mut self, voter_operator: &str, ballot: Vec<W>) {
        if let Some(validator) = self.validators.get_mut(voter_operator) {
            validator.ballot = ballot;
        }
    }

    /// Count one delegation from a voter and deduct its shares from the
    /// corresponding validator. Ignore delegations outside the bonded set.
    ///
    /// # Errors
    /// If the ballot or arithmetic fails, the deductions and tally are unchanged.
    pub fn record_delegation(
        &mut self,
        operator: &str,
        shares: &LegacyDec,
        ballot: &[W],
    ) -> std::result::Result<(), CountError> {
        let Some(validator) = self.validators.get_mut(operator) else {
            return Ok(());
        };
        let (deductions, power) = validator.power.delegation(shares)?;
        self.tally.record(&power, ballot.iter().map(self.option))?;
        validator.power.deductions = deductions;
        Ok(())
    }

    /// Count validator ballots once, after all delegator overrides.
    ///
    /// # Errors
    /// Returns the first arithmetic or ballot error in operator order.
    pub fn finish(mut self) -> std::result::Result<Tally, CountError> {
        for validator in self.validators.into_values() {
            if !validator.ballot.is_empty() {
                let power = validator.power.remaining()?;
                self.tally
                    .record(&power, validator.ballot.iter().map(self.option))?;
            }
        }
        Ok(self.tally)
    }
}

/// Count each participant's power once. Rounding each weighted share
/// separately can make their sum differ from the participation total.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    total: LegacyDec,
    yes: LegacyDec,
    abstain: LegacyDec,
    no: LegacyDec,
    veto: LegacyDec,
}

impl Tally {
    /// Count a stored ballot with its validated option weights. A failed
    /// operation leaves all previous counts intact.
    ///
    /// # Errors
    /// Returns an unsupported choice, malformed decimal or overflow.
    pub fn record<'a>(
        &mut self,
        power: &LegacyDec,
        options: impl IntoIterator<Item = (i32, &'a str)>,
    ) -> std::result::Result<(), CountError> {
        let mut next = self.clone();
        for (choice, weight) in options {
            let weighted = power.checked_mul(&LegacyDec::from_str_go(weight)?)?;
            let count = match choice {
                1 => &mut next.yes,
                2 => &mut next.abstain,
                3 => &mut next.no,
                4 => &mut next.veto,
                _ => return Err(CountError::UnknownChoice(choice)),
            };
            *count = count.checked_add(&weighted)?;
        }
        next.total = self.total.checked_add(power)?;
        *self = next;
        Ok(())
    }

    /// Truncated protobuf counts in yes, abstain, no, veto order.
    /// The actual decision uses the full-precision decimal totals.
    #[must_use]
    pub fn counts(&self) -> [Int; 4] {
        [&self.yes, &self.abstain, &self.no, &self.veto].map(LegacyDec::truncate_int)
    }

    /// Read the inputs in the executing keeper's order. With no bonded
    /// stake, the upstream SDK skips the parameter read. Legacy governance
    /// checks for zero and then reads the bonded tokens again for division.
    ///
    /// # Errors
    /// Propagates store failures immediately and maps decimal errors through
    /// the application's arithmetic error handler.
    pub fn decide<S, E>(
        &self,
        state: &mut S,
        sdk: SdkVersion,
        expedited: bool,
        params: impl FnOnce(&mut S) -> std::result::Result<TallyParams, E>,
        mut bonded: impl FnMut(&mut S) -> std::result::Result<Int, E>,
        arithmetic: impl FnOnce(MathError) -> E,
    ) -> std::result::Result<Decision, E> {
        let (params, tokens) = if matches!(sdk, SdkVersion::UpstreamV0_53_9) {
            let tokens = bonded(state)?;
            if tokens.is_zero() {
                return Ok(Decision::default());
            }
            (params(state)?, tokens)
        } else {
            let params = params(state)?;
            let tokens = bonded(state)?;
            if tokens.is_zero() {
                return Ok(Decision::default());
            }
            (params, tokens)
        };
        let legacy = matches!(sdk, SdkVersion::Celestia(CelestiaSdk::V0_46));
        let tokens = if legacy { bonded(state)? } else { tokens };
        self.evaluate(&tokens, &params, expedited, legacy)
            .map_err(arithmetic)
    }

    fn evaluate(
        &self,
        bonded: &Int,
        params: &TallyParams,
        expedited: bool,
        legacy: bool,
    ) -> Result<Decision> {
        if self.total.checked_quo(&bonded.to_legacy_dec())? < params.quorum {
            return Ok(Decision {
                passes: false,
                burn_deposits: !legacy && params.burn_vote_quorum,
            });
        }
        let active = self.total.checked_sub(&self.abstain)?;
        if active.is_zero() {
            return Ok(Decision::default());
        }
        if self.veto.checked_quo(&self.total)? > params.veto_threshold {
            return Ok(Decision {
                passes: false,
                burn_deposits: legacy || params.burn_vote_veto,
            });
        }
        let threshold = if expedited && !legacy {
            &params.expedited_threshold
        } else {
            &params.threshold
        };
        Ok(Decision {
            passes: &self.yes.checked_quo(&active)? > threshold,
            burn_deposits: false,
        })
    }
}
