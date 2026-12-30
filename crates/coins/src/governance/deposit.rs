//! Deposit checks after coin validation. Inputs are in strictly ascending
//! denomination order, as required by the SDK. The host selects the
//! expedited minimum and checks the proposal's status.

use cosmos_sdk_math::{Int, LegacyDec, Result};
use cosmos_sdk_version::SdkVersion;
use std::iter::Peekable;

/// The message server checks an initial payment before submission. The
/// keeper then checks that same payment and every subsequent deposit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositRule {
    /// Meet every rounded minimum when submitting a proposal.
    Initial,
    /// Meet at least one truncated minimum in a denomination actually paid.
    Each,
}

fn find<'a>(
    paid: &mut Peekable<impl Iterator<Item = (&'a str, &'a Int)>>,
    denom: &str,
) -> Option<&'a Int> {
    while paid.next_if(|(d, _)| *d < denom).is_some() {}
    paid.next_if(|(d, _)| *d == denom).map(|(_, amount)| amount)
}

/// SDK `Coins.IsAllGTE` for sorted coins. An empty payment cannot
/// cover a nonempty minimum, even if all its amounts rounded to zero.
/// A missing denomination in a nonempty payment has amount zero.
pub fn is_all_gte<'a, 'b>(
    paid: impl IntoIterator<Item = (&'a str, &'a Int)>,
    minimum: impl IntoIterator<Item = (&'b str, &'b Int)>,
) -> bool {
    let mut paid = paid.into_iter().peekable();
    let has_payment = paid.peek().is_some();
    minimum.into_iter().all(|(d, n)| {
        has_payment && find(&mut paid, d).map_or_else(|| !n.is_positive(), |amount| amount >= n)
    })
}

/// Only the ordinary minimum sets the accepted denominations, including
/// on expedited proposals. Legacy governance has no such filter.
pub fn deposit_denoms_allowed<'a, 'b>(
    sdk: SdkVersion,
    ordinary: impl IntoIterator<Item = &'a str>,
    paid: impl IntoIterator<Item = &'b str>,
) -> bool {
    if !sdk.restricts_proposal_deposits() {
        return true;
    }
    let mut accepted = ordinary.into_iter().peekable();
    paid.into_iter().all(|denom| {
        while accepted.next_if(|d| *d < denom).is_some() {}
        accepted.next_if(|d| *d == denom).is_some()
    })
}

/// Return the complete list of thresholds for the keeper's error message,
/// or `None` if the payment qualifies. Check the initial ratio before the
/// denomination filter and the per-deposit ratio after it. The latter also
/// applies to the initial payment. A zero ratio skips the corresponding
/// check, and the legacy SDK skips both.
///
/// # Errors
/// Returns the first SDK decimal overflow during threshold calculation.
pub fn deposit_shortfall<'a, 'b>(
    sdk: SdkVersion,
    rule: DepositRule,
    paid: impl IntoIterator<Item = (&'a str, &'a Int)>,
    minimum: impl IntoIterator<Item = (&'b str, &'b Int)>,
    ratio: &LegacyDec,
) -> Result<Option<Vec<(&'b str, Int)>>> {
    if !sdk.restricts_proposal_deposits() || ratio.is_zero() {
        return Ok(None);
    }
    let mut paid = paid.into_iter().peekable();
    let mut thresholds = Vec::new();
    for (denom, n) in minimum {
        let scaled = n.to_legacy_dec().checked_mul(ratio)?;
        let threshold = match rule {
            DepositRule::Initial => scaled.round_int()?,
            DepositRule::Each => {
                let amount = scaled.truncate_int();
                if find(&mut paid, denom).is_some_and(|n| n >= &amount) {
                    return Ok(None);
                }
                amount
            }
        };
        thresholds.push((denom, threshold));
    }
    if rule == DepositRule::Initial && is_all_gte(paid, thresholds.iter().map(|(d, n)| (*d, n))) {
        return Ok(None);
    }
    Ok(Some(thresholds))
}
