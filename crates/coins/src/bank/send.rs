//! Sequence the single-recipient bank keeper from x/bank/keeper/send.go.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// One operation of the SDK's ordinary `SendCoins` path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendStep {
    /// The v0.53 keeper rejects invalid coins before checking restrictions.
    Validate,
    /// Run Osmosis's blocking hook against the original recipient.
    BlockBeforeSend,
    /// Run Osmosis's tracking hook after the blocking hook succeeds.
    TrackBeforeSend,
    /// Subtract unlocked coins and emit the spent event.
    Debit,
    /// Apply the restrictions and retain the resulting recipient.
    Restrict,
    /// Add coins to the final recipient and emit the received event.
    Credit,
    /// Check the final recipient's account and create one if necessary.
    EnsureAccount,
    /// Emit transfer followed by message, using canonical addresses.
    Events,
}

/// Run a single bank send in the selected SDK's keeper order.
///
/// The caller supplies the original parties and coins through `apply`.
/// If a restriction redirects the recipient, keep the new address for all
/// following steps. The caller owns the transaction cache and gas meter.
/// Message-level checks such as blocked addresses precede this keeper call.
///
/// # Errors
///
/// Returns the first callback error. The caller must discard staged changes
/// on failure, including when a restriction runs after the debit.
pub fn send_coins<E>(
    sdk: SdkVersion,
    mut apply: impl FnMut(SendStep) -> Result<(), E>,
) -> Result<(), E> {
    use SendStep::{
        BlockBeforeSend, Credit, Debit, EnsureAccount, Events, Restrict, TrackBeforeSend, Validate,
    };
    match sdk {
        SdkVersion::UpstreamV0_53_9 => {
            apply(Validate)?;
            apply(Restrict)?;
            apply(Debit)?;
        }
        SdkVersion::OsmosisV0_50_14V30 => {
            apply(BlockBeforeSend)?;
            apply(TrackBeforeSend)?;
            apply(Debit)?;
            apply(Restrict)?;
        }
        SdkVersion::Celestia(CelestiaSdk::V0_46) => apply(Debit)?,
        SdkVersion::Celestia(_) => {
            apply(Debit)?;
            apply(Restrict)?;
        }
    }
    apply(Credit)?;
    apply(EnsureAccount)?;
    apply(Events)
}

#[cfg(test)]
mod tests {
    use super::SendStep::*;
    use super::*;

    fn check(version: SdkVersion, expected: &[SendStep]) {
        for stop in 0..=expected.len() {
            let mut steps = Vec::new();
            let result = send_coins(version, |step| {
                steps.push(step);
                if steps.len() == stop + 1 {
                    Err(step)
                } else {
                    Ok(())
                }
            });
            assert_eq!(steps, expected[..(stop + 1).min(expected.len())]);
            assert_eq!(result.err().as_ref(), expected.get(stop));
        }
    }

    #[test]
    fn celestia_restricts_after_debit_except_on_legacy() {
        check(
            SdkVersion::Celestia(CelestiaSdk::V0_46),
            &[Debit, Credit, EnsureAccount, Events],
        );
        for version in [
            CelestiaSdk::V0_50Celestia1_29,
            CelestiaSdk::V0_50Celestia1_31,
            CelestiaSdk::V0_51_8,
            CelestiaSdk::V0_52_1,
            CelestiaSdk::V0_52_6,
            CelestiaSdk::V0_52_8,
            CelestiaSdk::V0_52_12,
            CelestiaSdk::V0_53_11,
        ] {
            check(
                SdkVersion::Celestia(version),
                &[Debit, Restrict, Credit, EnsureAccount, Events],
            );
        }
    }

    #[test]
    fn upstream_validates_and_restricts_before_debit() {
        check(
            SdkVersion::UpstreamV0_53_9,
            &[Validate, Restrict, Debit, Credit, EnsureAccount, Events],
        );
    }

    #[test]
    fn osmosis_runs_both_hooks_before_debit() {
        check(
            SdkVersion::OsmosisV0_50_14V30,
            &[
                BlockBeforeSend,
                TrackBeforeSend,
                Debit,
                Restrict,
                Credit,
                EnsureAccount,
                Events,
            ],
        );
    }
}
