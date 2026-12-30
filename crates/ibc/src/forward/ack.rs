//! Acknowledgement decisions for a packet with a stored forwarding record.
use super::Middleware;
use crate::IbcGo;
use alloc::vec::Vec;

/// Keeper action after a forwarded packet acknowledgement is decoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AcknowledgementDisposition {
    /// Pass through the successful acknowledgement without a refund.
    Pass,
    /// Refund the forwarded transfer, then pass through its error acknowledgement.
    Refund,
    /// Recover the nonrefundable funds and replace the error with a success acknowledgement.
    RecoverNonrefundable,
}

impl Middleware {
    /// Select the forwarded acknowledgement transition in keeper order.
    ///
    /// Call after the original channel lookup succeeds.
    /// v10 rejects nonrefundable records even for a successful acknowledgement.
    /// v8 recovers them only when the forwarded acknowledgement failed.
    ///
    /// # Errors
    ///
    /// Returns the v10 keeper's unsupported-feature error for nonrefundable records.
    pub fn acknowledgement_disposition(
        self,
        successful: bool,
        nonrefundable: bool,
    ) -> Result<AcknowledgementDisposition, &'static str> {
        self.check_nonrefundable(nonrefundable)?;
        Ok(if successful {
            AcknowledgementDisposition::Pass
        } else if nonrefundable {
            AcknowledgementDisposition::RecoverNonrefundable
        } else {
            AcknowledgementDisposition::Refund
        })
    }

    /// Render the v8 keeper's result payload for a recovered nonrefundable failure.
    ///
    /// # Errors
    ///
    /// Returns the v10 keeper's unsupported-feature error.
    pub fn nonrefundable_failure_result(self, error: &[u8]) -> Result<Vec<u8>, &'static str> {
        self.check_nonrefundable(true)?;
        let mut result = b"packet forward failed after point of no return: ".to_vec();
        result.extend_from_slice(error);
        Ok(result)
    }

    /// Check the stored flag at the host's transfer or acknowledgement boundary.
    ///
    /// # Errors
    ///
    /// v10 rejects records that request nonrefundable forwarding.
    pub fn check_nonrefundable(self, nonrefundable: bool) -> Result<(), &'static str> {
        if nonrefundable && self.host() == IbcGo::V10 {
            return Err("unsupported feature: nonrefundable");
        }
        Ok(())
    }
}
