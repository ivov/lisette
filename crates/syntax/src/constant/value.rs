use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::ast::Literal;
use crate::lex::{rune_codepoint, string_bytes};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Value {
    Bool(bool),
    String(Vec<u8>),
    Integer(BigInt),
    Rune(BigInt),
    Float(BigRational),
    Complex(BigRational, BigRational),
}

pub fn literal_value(literal: &Literal) -> Option<Value> {
    Some(match literal {
        Literal::Integer { value, text } => {
            Value::Integer(integer_literal(*value, text.as_deref())?)
        }
        Literal::Float { value, text } => Value::Float(
            decimal(text.as_deref().unwrap_or(&value.to_string()))
                .or_else(|| BigRational::from_float(*value))?,
        ),
        Literal::Imaginary(coefficient) => Value::Complex(
            BigRational::zero(),
            decimal(&coefficient.to_string()).or_else(|| BigRational::from_float(*coefficient))?,
        ),
        Literal::Boolean(value) => Value::Bool(*value),
        Literal::String { value, raw } => Value::String(string_bytes(value, *raw)?.into_owned()),
        Literal::Char(text) => Value::Rune(rune_codepoint(text)?.into()),
        Literal::FormatString(_) | Literal::Slice(_) => return None,
    })
}

pub(crate) fn exceeds_u64(text: &str) -> bool {
    integer_literal(0, Some(text)).is_none_or(|value| value > BigInt::from(u64::MAX))
}

fn integer_literal(value: u64, text: Option<&str>) -> Option<BigInt> {
    let Some(text) = text else {
        return Some(value.into());
    };

    let text = text.replace('_', "");
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.as_str()),
    };

    let (radix, digits) = match digits.get(..2) {
        Some("0x" | "0X") => (16, &digits[2..]),
        Some("0o" | "0O") => (8, &digits[2..]),
        Some("0b" | "0B") => (2, &digits[2..]),
        _ => (10, digits),
    };

    let magnitude = match u64::from_str_radix(digits, radix) {
        Ok(small) => BigInt::from(small),
        Err(_) => BigInt::parse_bytes(digits.as_bytes(), radix)?,
    };

    Some(if negative { -magnitude } else { magnitude })
}

fn decimal(text: &str) -> Option<BigRational> {
    let text = text.replace('_', "");
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };

    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], text[at + 1..].parse::<i64>().ok()?),
        None => (text, 0),
    };

    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let significand = BigInt::parse_bytes(digits.as_bytes(), 10)?;
    let scale = exponent - fraction.len() as i64;
    let power = num_traits::pow(
        BigInt::from(10),
        usize::try_from(scale.unsigned_abs()).ok()?,
    );

    let magnitude = if scale < 0 {
        BigRational::new(significand, power)
    } else {
        BigRational::from_integer(significand * power)
    };

    Some(if negative { -magnitude } else { magnitude })
}

impl Value {
    pub fn from_i128(value: i128) -> Self {
        Value::Integer(value.into())
    }

    pub fn from_f64(value: f64) -> Option<Self> {
        BigRational::from_float(value).map(Value::Float)
    }

    pub fn as_integer(&self) -> Option<i128> {
        match self {
            Value::Integer(value) | Value::Rune(value) => value.to_i128(),
            _ => None,
        }
    }

    pub fn as_saturating_integer(&self) -> Option<i128> {
        let (Value::Integer(value) | Value::Rune(value)) = self else {
            return None;
        };
        let saturated = if value.is_negative() {
            i128::MIN
        } else {
            i128::MAX
        };
        Some(value.to_i128().unwrap_or(saturated))
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Value::Integer(value) | Value::Rune(value) => value.is_zero(),
            Value::Float(value) => value.is_zero(),
            Value::Complex(real, imaginary) => real.is_zero() && imaginary.is_zero(),
            Value::Bool(_) | Value::String(_) => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let float = |value: &BigRational| match value.to_f64().filter(|value| value.is_finite()) {
            Some(approximate)
                if approximate != 0.0 && !(1e-6..1e21).contains(&approximate.abs()) =>
            {
                format!("{approximate:e}")
            }
            Some(approximate) => approximate.to_string(),
            None => value.to_integer().to_string(),
        };

        match self {
            Value::Bool(value) => write!(f, "{value}"),
            Value::String(bytes) => write!(f, "{:?}", String::from_utf8_lossy(bytes)),
            Value::Integer(value) | Value::Rune(value) => write!(f, "{value}"),
            Value::Float(value) => write!(f, "{}", float(value)),
            Value::Complex(real, imaginary) => {
                write!(f, "({} + {}i)", float(real), float(imaginary))
            }
        }
    }
}
