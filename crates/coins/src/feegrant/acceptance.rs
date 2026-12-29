//! Basic and periodic fee deductions. The adapter supplies the application's
//! coin validation and subtraction so a rejected payment observes the same
//! decode and mutation order as the Go module.

/// Which allowance produced a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// A standalone basic allowance.
    Basic,
    /// The current period within a periodic allowance.
    Period,
    /// The lifetime limit of a periodic allowance.
    Absolute,
}

/// The keeper's removal flag and reason. Only successful deductions may
/// be committed by the enclosing transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Successful payment, grant remains active.
    Keep,
    /// Successful payment that consumed the absolute balance.
    Remove,
    /// The grant expired. The keeper requests removal and returns an error.
    Expired(Limit),
    /// A payment exceeded the available funds. Keep the stored grant.
    Exceeded(Limit),
}

/// A borrowed basic grant. Nil grants are unrestricted and explicitly
/// empty grants have a zero budget. Use the chain's decoded representation
/// to distinguish these states.
pub struct Basic<'a, C> {
    /// Optional end time in Unix nanoseconds. The endpoint is inclusive.
    pub expiration_ns: Option<i128>,
    /// A finite balance, or none for an unrestricted grant.
    pub spend_limit: Option<&'a mut Vec<C>>,
}

impl<C> Basic<'_, C> {
    fn expired(&self, now_ns: i128) -> bool {
        self.expiration_ns.is_some_and(|end| now_ns > end)
    }

    /// Deduct a payment. Supply the application's `Coins.SafeSub`,
    /// returning the difference and whether it contains a negative coin.
    ///
    /// # Errors
    /// Propagates the first coin or arithmetic error from subtraction.
    pub fn accept<E>(
        self,
        now_ns: i128,
        fee: &[C],
        mut subtract: impl FnMut(&[C], &[C]) -> Result<(Vec<C>, bool), E>,
    ) -> Result<Decision, E> {
        if self.expired(now_ns) {
            return Ok(Decision::Expired(Limit::Basic));
        }
        let Some(limit) = self.spend_limit else {
            return Ok(Decision::Keep);
        };
        let (left, negative) = subtract(limit, fee)?;
        if negative {
            return Ok(Decision::Exceeded(Limit::Basic));
        }
        *limit = left;
        Ok(after_deduction(limit))
    }
}

fn after_deduction<C>(limit: &[C]) -> Decision {
    if limit.is_empty() {
        Decision::Remove
    } else {
        Decision::Keep
    }
}

/// A periodic grant with a per-period and an optional lifetime budget.
pub struct Periodic<'a, C> {
    /// Lifetime budget and expiration.
    pub basic: Basic<'a, C>,
    /// Period duration in nanoseconds.
    pub period_ns: i128,
    /// Next reset time in Unix nanoseconds.
    pub reset_ns: i128,
    /// Budget allocated at the start of each period.
    pub spend_limit: &'a [C],
    /// Spendable budget for the current period.
    pub can_spend: &'a mut Vec<C>,
}

impl<C: Clone> Periodic<'_, C> {
    /// Apply expiration, reset, period and lifetime checks in keeper order.
    /// The periodic keeper assigns each subtraction before checking for
    /// negative balances. Discard mutations if the enclosing call fails.
    ///
    /// # Errors
    /// Propagates the first coin or arithmetic error from `Coins.SafeSub`.
    pub fn accept<E>(
        &mut self,
        now_ns: i128,
        fee: &[C],
        mut subtract: impl FnMut(&[C], &[C]) -> Result<(Vec<C>, bool), E>,
    ) -> Result<Decision, E> {
        if self.basic.expired(now_ns) {
            return Ok(Decision::Expired(Limit::Absolute));
        }
        if now_ns >= self.reset_ns {
            let lifetime = self
                .basic
                .spend_limit
                .as_deref()
                .map_or(&[][..], Vec::as_slice);
            let (_, exceeds) = subtract(lifetime, self.spend_limit)?;
            // If any denomination would exceed the remaining balance,
            // the Go keeper switches to the entire lifetime list.
            let refill = if exceeds && !lifetime.is_empty() {
                lifetime
            } else {
                self.spend_limit
            };
            self.can_spend.clear();
            self.can_spend.extend_from_slice(refill);
            let next = self.reset_ns.saturating_add(self.period_ns);
            self.reset_ns = if now_ns > next {
                now_ns.saturating_add(self.period_ns)
            } else {
                next
            };
        }
        let (left, negative) = subtract(self.can_spend, fee)?;
        *self.can_spend = left;
        if negative {
            return Ok(Decision::Exceeded(Limit::Period));
        }
        let Some(limit) = self.basic.spend_limit.as_deref_mut() else {
            return Ok(Decision::Keep);
        };
        let (left, negative) = subtract(limit, fee)?;
        *limit = left;
        if negative {
            return Ok(Decision::Exceeded(Limit::Absolute));
        }
        Ok(after_deduction(limit))
    }
}
