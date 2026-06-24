use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use schemars::JsonSchema;
use std::fmt;
use uuid::Uuid;

pub type Timestamp = DateTime<Utc>;
pub type EntityId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct CUIT(String);

impl CUIT {
    pub fn new(value: String) -> Result<Self, CUITError> {
        let cleaned: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
        if cleaned.len() != 11 {
            return Err(CUITError::InvalidLength(cleaned.len()));
        }
        if !Self::validate_checksum(&cleaned) {
            return Err(CUITError::InvalidChecksum);
        }
        Ok(Self(cleaned))
    }

    fn validate_checksum(digits: &str) -> bool {
        if digits.len() != 11 {
            return false;
        }
        let multipliers = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];
        let sum: u32 = digits
            .chars()
            .take(10)
            .enumerate()
            .filter_map(|(i, c)| {
                c.to_digit(10).map(|d| d * multipliers[i])
            })
            .sum();
        let remainder = sum % 11;
        let expected_digit = 11 - remainder;
        let expected_digit = match expected_digit {
            11 => 0,
            _ => expected_digit,
        };
        digits.chars().last().and_then(|c| c.to_digit(10)) == Some(expected_digit)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CUIT {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CUITError {
    #[error("CUIT must have 11 digits, got {0}")]
    InvalidLength(usize),
    #[error("CUIT checksum validation failed")]
    InvalidChecksum,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Money {
    pub amount: Decimal,
    #[serde(default = "default_currency")]
    pub currency: String,
}

fn default_currency() -> String {
    "ARS".to_string()
}

impl Default for Money {
    fn default() -> Self {
        Self::zero()
    }
}

impl Money {
    pub fn ars(amount: Decimal) -> Self {
        Self {
            amount: amount.round_dp(2),
            currency: "ARS".to_string(),
        }
    }

    pub fn ars_exact(amount: Decimal) -> Result<Self, String> {
        let normalized = amount.round_dp(2);
        if normalized != amount {
            return Err(format!(
                "Money amount must have at most 2 decimal places, got {amount}"
            ));
        }
        Ok(Self {
            amount: normalized,
            currency: "ARS".to_string(),
        })
    }

    pub fn zero() -> Self {
        Self::ars(Decimal::ZERO)
    }

    pub fn is_positive(&self) -> bool {
        self.amount > Decimal::ZERO
    }

    pub fn is_negative(&self) -> bool {
        self.amount < Decimal::ZERO
    }

    pub fn is_zero(&self) -> bool {
        self.amount == Decimal::ZERO
    }
}

impl std::ops::Add for Money {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        assert_eq!(self.currency, rhs.currency);
        Self {
            amount: (self.amount + rhs.amount).round_dp(2),
            currency: self.currency,
        }
    }
}

impl std::ops::Sub for Money {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        assert_eq!(self.currency, rhs.currency);
        Self {
            amount: (self.amount - rhs.amount).round_dp(2),
            currency: self.currency,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
pub struct Percentage(Decimal);

impl Percentage {
    pub fn new(value: Decimal) -> Result<Self, PercentageError> {
        if value < Decimal::ZERO || value > Decimal::ONE_HUNDRED {
            return Err(PercentageError::OutOfRange(value));
        }
        Ok(Self(value.round_dp(2)))
    }

    pub fn value(&self) -> Decimal {
        self.0
    }
}

impl fmt::Display for Percentage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}%", self.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PercentageError {
    #[error("Percentage must be between 0.00 and 100.00, got {0}")]
    OutOfRange(Decimal),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct YYYYMM(String);

impl YYYYMM {
    pub fn new(value: String) -> Result<Self, YYYYMMError> {
        if value.len() != 6 || !value.chars().all(|c| c.is_ascii_digit()) {
            return Err(YYYYMMError::InvalidFormat);
        }
        let year: u16 = value[0..4]
            .parse()
            .map_err(|_| YYYYMMError::InvalidFormat)?;
        let month: u8 = value[4..6]
            .parse()
            .map_err(|_| YYYYMMError::InvalidFormat)?;
        if year < 2000 || year > 2099 {
            return Err(YYYYMMError::InvalidYear(year));
        }
        if month < 1 || month > 12 {
            return Err(YYYYMMError::InvalidMonth(month));
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn year(&self) -> u16 {
        self.0[0..4].parse().unwrap()
    }

    pub fn month(&self) -> u8 {
        self.0[4..6].parse().unwrap()
    }

    #[allow(dead_code)]
    pub fn next(&self) -> Result<Self, YYYYMMError> {
        let mut year = self.year();
        let mut month = self.month();
        month += 1;
        if month > 12 {
            month = 1;
            year += 1;
        }
        Self::new(format!("{:04}{:02}", year, month))
    }
}

impl fmt::Display for YYYYMM {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum YYYYMMError {
    #[error("YYYMM must be exactly 6 digits in YYYYMM format")]
    InvalidFormat,
    #[error("Year must be between 2000 and 2099, got {0}")]
    InvalidYear(u16),
    #[error("Month must be between 01 and 12, got {0}")]
    InvalidMonth(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum IvaCondition {
    #[serde(rename = "RI")]
    ResponsableInscripto,
    #[serde(rename = "EXENTO")]
    Exento,
    #[serde(rename = "MONOTRIBUTISTA")]
    Monotributista,
    #[serde(rename = "CF")]
    ConsumidorFinal,
    #[serde(rename = "NO_RESPONSABLE")]
    NoResponsable,
}

impl fmt::Display for IvaCondition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IvaCondition::ResponsableInscripto => write!(f, "RI"),
            IvaCondition::Exento => write!(f, "EXENTO"),
            IvaCondition::Monotributista => write!(f, "MONOTRIBUTISTA"),
            IvaCondition::ConsumidorFinal => write!(f, "CF"),
            IvaCondition::NoResponsable => write!(f, "NO_RESPONSABLE"),
        }
    }
}

impl IvaCondition {
    pub fn from_code(code: &str) -> Result<Self, String> {
        match code {
            "RI" => Ok(IvaCondition::ResponsableInscripto),
            "EXENTO" => Ok(IvaCondition::Exento),
            "MONOTRIBUTISTA" => Ok(IvaCondition::Monotributista),
            "CF" => Ok(IvaCondition::ConsumidorFinal),
            "NO_RESPONSABLE" => Ok(IvaCondition::NoResponsable),
            other => Err(format!(
                "Invalid iva_condition: {other}. Expected RI, EXENTO, MONOTRIBUTISTA, CF, or NO_RESPONSABLE"
            )),
        }
    }

    pub fn recibo_type(&self) -> &'static str {
        match self {
            IvaCondition::ResponsableInscripto => "B",
            _ => "C",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum TaxId {
    CUIT(String),
    CUIL(String),
    DNI(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    #[test]
    fn valid_cuit_checksum() {
        let cuit = CUIT::new("12345678903".to_string()).unwrap();
        assert_eq!(cuit.as_str(), "12345678903");
    }

    #[test]
    fn cuit_invalid_checksum() {
        let result = CUIT::new("30712345670".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn cuit_invalid_length() {
        let result = CUIT::new("123".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn money_ars_rounds_to_2dp() {
        let m = Money::ars(Decimal::new(12355, 3)); // 12.355
        assert_eq!(m.amount, Decimal::new(1236, 2)); // 12.36
    }

    #[test]
    fn percentage_valid() {
        let p = Percentage::new(Decimal::new(5000, 2)).unwrap(); // 50.00
        assert_eq!(p.value(), Decimal::new(5000, 2));
    }

    #[test]
    fn percentage_out_of_range() {
        let result = Percentage::new(Decimal::new(10001, 2)); // 100.01
        assert!(result.is_err());
    }

    #[test]
    fn percentage_negative() {
        let result = Percentage::new(Decimal::new(-1, 2)); // -0.01
        assert!(result.is_err());
    }

    #[test]
    fn yyyyymm_valid() {
        let period = YYYYMM::new("202606".to_string()).unwrap();
        assert_eq!(period.year(), 2026);
        assert_eq!(period.month(), 6);
    }

    #[test]
    fn yyyyymm_invalid_month() {
        assert!(YYYYMM::new("202613".to_string()).is_err());
    }

    #[test]
    fn yyyyymm_invalid_format() {
        assert!(YYYYMM::new("abc".to_string()).is_err());
    }

    #[test]
    fn yyyyymm_next_period() {
        let period = YYYYMM::new("202612".to_string()).unwrap();
        let next = period.next().unwrap();
        assert_eq!(next.as_str(), "202701");
    }
}
