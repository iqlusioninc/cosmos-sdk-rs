//! Stake-weighted votes and proposal outcomes. Address matching, vote
//! enumeration and the application of passed messages belong to the host.

use crate::staking::ExchangeRate;
use cosmos_sdk_math::{Int, LegacyDec, MathError, Result};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use std::fmt;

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
        let deductions = self.deductions.checked_add(shares)?;
        let power = self.power(shares)?;
        self.deductions = deductions;
        Ok(power)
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
