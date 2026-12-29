//! Sequence the single-input bank keeper after validating all amounts.
//! See x/bank/keeper/send.go, `InputOutputCoins`, in the selected SDK.

use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

/// Text for the recipient attribute on a transfer event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipientText {
    /// The original address string supplied in the output.
    Original,
    /// The canonical form of the address after send restrictions.
    Canonical,
}

/// One action in a validated multi-send. Each reference is to the original
/// output, including when the same recipient occurs more than once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiSendStep<'a, T> {
    /// Run Osmosis's blocking and tracking hooks, in that order.
    BeforeSend(&'a T),
    /// Subtract all unlocked input coins and emit the spent event.
    Debit,
    /// Emit the message event with the input address.
    Message,
    /// Apply the keeper's send restrictions for this output.
    Restrict(&'a T),
    /// Look up the recipient account and create it if missing.
    EnsureAccount(&'a T),
    /// Add the coins, emit the received event, then the transfer event.
    Transfer(&'a T, RecipientText),
}

/// Run the keeper steps in revision order, without copying or merging outputs.
///
/// The caller validates the single input, totals, send flags and blocked
/// addresses first. It owns the transaction cache and must discard it on
/// failure. If a restriction redirects a payment, retain that address for
/// the later operations on that output. The input and event text stay intact.
///
/// # Errors
///
/// Stops immediately at the first failing step and preserves its error.
pub fn multi_send<'a, T, E>(
    sdk: SdkVersion,
    outputs: &'a [T],
    mut apply: impl FnMut(MultiSendStep<'a, T>) -> Result<(), E>,
) -> Result<(), E> {
    use MultiSendStep::{BeforeSend, Debit, EnsureAccount, Message, Restrict, Transfer};

    // In v0.53 all recipients are prepared before the first balance change.
    let recipient = match sdk {
        SdkVersion::UpstreamV0_53_9 => {
            apply(Message)?;
            for output in outputs {
                apply(Restrict(output))?;
                apply(EnsureAccount(output))?;
            }
            apply(Debit)?;
            for output in outputs {
                apply(Transfer(output, RecipientText::Original))?;
            }
            return Ok(());
        }
        SdkVersion::OsmosisV0_50_14V30 => {
            for output in outputs {
                apply(BeforeSend(output))?;
            }
            RecipientText::Canonical
        }
        SdkVersion::Celestia(CelestiaSdk::V0_46) => RecipientText::Original,
        SdkVersion::Celestia(_) => RecipientText::Canonical,
    };

    apply(Debit)?;
    apply(Message)?;
    for output in outputs {
        if sdk != SdkVersion::Celestia(CelestiaSdk::V0_46) {
            apply(Restrict(output))?;
        }
        apply(Transfer(output, recipient))?;
        apply(EnsureAccount(output))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::MultiSendStep::{BeforeSend, Debit, EnsureAccount, Message, Restrict, Transfer};
    use super::RecipientText::{Canonical, Original};
    use super::*;

    fn check(sdk: SdkVersion, expected: &[MultiSendStep<'_, u8>]) {
        for stop in 0..=expected.len() {
            let mut steps = Vec::new();
            let result = multi_send(sdk, &[1, 2], |step| {
                let index = steps.len();
                steps.push(step);
                if index == stop { Err(index) } else { Ok(()) }
            });
            if stop == expected.len() {
                assert_eq!(result, Ok(()));
                assert_eq!(steps, expected);
            } else {
                assert_eq!(result, Err(stop));
                assert_eq!(steps, &expected[..=stop]);
            }
        }
    }

    #[test]
    fn celestia_legacy_preserves_recipient_text() {
        check(
            SdkVersion::Celestia(CelestiaSdk::V0_46),
            &[
                Debit,
                Message,
                Transfer(&1, Original),
                EnsureAccount(&1),
                Transfer(&2, Original),
                EnsureAccount(&2),
            ],
        );
    }

    #[test]
    fn celestia_checks_each_recipient_before_credit() {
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
                &[
                    Debit,
                    Message,
                    Restrict(&1),
                    Transfer(&1, Canonical),
                    EnsureAccount(&1),
                    Restrict(&2),
                    Transfer(&2, Canonical),
                    EnsureAccount(&2),
                ],
            );
        }
    }

    #[test]
    fn osmosis_runs_all_hooks_before_debit() {
        check(
            SdkVersion::OsmosisV0_50_14V30,
            &[
                BeforeSend(&1),
                BeforeSend(&2),
                Debit,
                Message,
                Restrict(&1),
                Transfer(&1, Canonical),
                EnsureAccount(&1),
                Restrict(&2),
                Transfer(&2, Canonical),
                EnsureAccount(&2),
            ],
        );
    }

    #[test]
    fn upstream_creates_accounts_before_debit() {
        check(
            SdkVersion::UpstreamV0_53_9,
            &[
                Message,
                Restrict(&1),
                EnsureAccount(&1),
                Restrict(&2),
                EnsureAccount(&2),
                Debit,
                Transfer(&1, Original),
                Transfer(&2, Original),
            ],
        );
    }

    #[test]
    fn repeated_recipients_are_separate_operations() {
        let outputs = [7, 7];
        let mut credits = Vec::new();
        let result = multi_send(SdkVersion::UpstreamV0_53_9, &outputs, |step| {
            if let Transfer(output, _) = step {
                credits.push(output);
            }
            Ok::<_, ()>(())
        });
        assert!(result.is_ok());
        assert_eq!(credits.len(), outputs.len());
        assert!(core::ptr::eq(credits[0], &raw const outputs[0]));
        assert!(core::ptr::eq(credits[1], &raw const outputs[1]));
    }
}
