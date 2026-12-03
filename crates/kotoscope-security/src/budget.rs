//! Byte budget: bounds the total number of bytes read while scanning a source.

use crate::policy::ScanPolicy;
use kotoscope_core::{KotoError, Result};

/// Tracks how many bytes were read and refuses to go over a fixed limit.
///
/// A failed [`ByteBudget::charge`] leaves the budget unchanged, so the caller can skip the
/// oversized item and keep going with smaller ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteBudget {
    limit: u64,
    used: u64,
}

impl ByteBudget {
    /// A budget that allows at most `limit` bytes in total.
    pub fn new(limit: u64) -> Self {
        Self { limit, used: 0 }
    }

    /// A budget for [`ScanPolicy::max_total_bytes`].
    pub fn from_policy(policy: &ScanPolicy) -> Self {
        Self::new(policy.max_total_bytes)
    }

    /// Record `n` more bytes. Fails with [`kotoscope_core::ErrorCode::LimitExceeded`] when the
    /// total would go over the limit; in that case nothing is recorded.
    pub fn charge(&mut self, n: u64) -> Result<()> {
        match self.used.checked_add(n) {
            Some(total) if total <= self.limit => {
                self.used = total;
                Ok(())
            }
            _ => Err(KotoError::limit_exceeded(format!(
                "read budget exceeded: {} of {} bytes used, {n} more requested",
                self.used, self.limit
            ))),
        }
    }

    /// Bytes recorded so far.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// The configured limit.
    pub fn limit(&self) -> u64 {
        self.limit
    }

    /// Bytes that can still be charged.
    pub fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }

    /// `true` once no more bytes can be charged.
    pub fn is_exhausted(&self) -> bool {
        self.remaining() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    #[test]
    fn charges_up_to_the_limit_inclusive() {
        let mut b = ByteBudget::new(10);
        b.charge(4).unwrap();
        b.charge(6).unwrap();
        assert_eq!(b.used(), 10);
        assert_eq!(b.remaining(), 0);
        assert!(b.is_exhausted());
    }

    #[test]
    fn over_limit_is_rejected_and_not_recorded() {
        let mut b = ByteBudget::new(10);
        b.charge(7).unwrap();
        let e = b.charge(4).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        assert_eq!(b.used(), 7);
        assert_eq!(b.remaining(), 3);
        assert!(!b.is_exhausted());
        b.charge(3).unwrap();
    }

    #[test]
    fn overflow_is_rejected() {
        let mut b = ByteBudget::new(u64::MAX);
        b.charge(u64::MAX - 1).unwrap();
        assert_eq!(
            b.charge(u64::MAX).unwrap_err().code,
            ErrorCode::LimitExceeded
        );
        assert_eq!(b.used(), u64::MAX - 1);
    }

    #[test]
    fn zero_limit_allows_only_zero() {
        let mut b = ByteBudget::new(0);
        b.charge(0).unwrap();
        assert!(b.is_exhausted());
        assert!(b.charge(1).is_err());
    }

    #[test]
    fn from_policy_uses_max_total_bytes() {
        let p = ScanPolicy {
            max_total_bytes: 123,
            ..ScanPolicy::default()
        };
        let b = ByteBudget::from_policy(&p);
        assert_eq!(b.limit(), 123);
        assert_eq!(b.used(), 0);
    }
}
