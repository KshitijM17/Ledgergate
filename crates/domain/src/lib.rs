// domain crate
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Represents money in the smallest currency unit (e.g., $19.99 -> 1999 cents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoneyMinor(pub i64);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub amount: MoneyMinor,
    pub currency: String,
    pub status: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("amount must be greater than zero")]
    InvalidAmount,
    #[error("currency must be a 3-letter code")]
    InvalidCurrency,
}

pub fn validate_order_input(amount: MoneyMinor, currency: &str) -> Result<(), DomainError> {
    if amount.0 <= 0 {
        return Err(DomainError::InvalidAmount);
    }
    if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(DomainError::InvalidCurrency);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_or_negative_amount() {
        assert_eq!(
            validate_order_input(MoneyMinor(0), "USD"),
            Err(DomainError::InvalidAmount)
        );
        assert_eq!(
            validate_order_input(MoneyMinor(-500), "INR"),
            Err(DomainError::InvalidAmount)
        );
    }

    #[test]
    fn rejects_invalid_currency() {
        assert_eq!(
            validate_order_input(MoneyMinor(1000), "US"),
            Err(DomainError::InvalidCurrency)
        );
    }

    #[test]
    fn accepts_valid_order_input() {
        assert!(validate_order_input(MoneyMinor(1999), "USD").is_ok());
    }
}
