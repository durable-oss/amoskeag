//! Rounding modes shared by round(), quantize() and numeric()
//!
//! The mode names follow Python's `decimal` module (ROUND_HALF_UP and so on,
//! lowercased), which is also what Java's `RoundingMode` uses. Keeping one
//! well-known vocabulary means a transpiled program can map the mode across
//! without a translation table.

use crate::{FunctionError, Value};
use amoskeag_stdlib_operators::{Decimal, ToPrimitive};
use rust_decimal::RoundingStrategy;

/// How to resolve a value that lies between two representable results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    /// Nearest; ties go away from zero. 2.5 -> 3, -2.5 -> -3. The default,
    /// matching Postgres `round(numeric)` and spreadsheet ROUND.
    HalfUp,
    /// Nearest; ties go to the even neighbor. 2.5 -> 2, 3.5 -> 4. Banker's
    /// rounding: unbiased over many values.
    HalfEven,
    /// Nearest; ties go toward zero. 2.5 -> 2, -2.5 -> -2.
    HalfDown,
    /// Away from zero. 2.1 -> 3, -2.1 -> -3.
    Up,
    /// Toward zero (truncate). 2.9 -> 2, -2.9 -> -2.
    Down,
    /// Toward positive infinity. 2.1 -> 3, -2.9 -> -2.
    Ceiling,
    /// Toward negative infinity. 2.9 -> 2, -2.1 -> -3.
    Floor,
}

const MODE_NAMES: &str = ":half_up, :half_even, :half_down, :up, :down, :ceiling, :floor";

impl RoundingMode {
    /// The mode used when a caller does not name one.
    pub const DEFAULT: RoundingMode = RoundingMode::HalfUp;

    /// Read a mode from a symbol such as `:half_even`. Strings are accepted
    /// too, so a mode can come from input data, where symbols cannot.
    pub fn from_value(value: &Value) -> Result<Self, FunctionError> {
        let name = match value {
            Value::Symbol(s) | Value::String(s) => s.trim_start_matches(':'),
            _ => {
                return Err(FunctionError::TypeError {
                    expected: format!("rounding mode symbol ({})", MODE_NAMES),
                    got: value.type_name().to_string(),
                })
            }
        };
        match name {
            "half_up" => Ok(RoundingMode::HalfUp),
            "half_even" => Ok(RoundingMode::HalfEven),
            "half_down" => Ok(RoundingMode::HalfDown),
            "up" => Ok(RoundingMode::Up),
            "down" => Ok(RoundingMode::Down),
            "ceiling" => Ok(RoundingMode::Ceiling),
            "floor" => Ok(RoundingMode::Floor),
            other => Err(FunctionError::ArgumentError {
                message: format!(
                    "unknown rounding mode '{}'; expected one of {}",
                    other, MODE_NAMES
                ),
            }),
        }
    }

    /// The equivalent `rust_decimal` strategy.
    pub fn strategy(self) -> RoundingStrategy {
        match self {
            RoundingMode::HalfUp => RoundingStrategy::MidpointAwayFromZero,
            RoundingMode::HalfEven => RoundingStrategy::MidpointNearestEven,
            RoundingMode::HalfDown => RoundingStrategy::MidpointTowardZero,
            RoundingMode::Up => RoundingStrategy::AwayFromZero,
            RoundingMode::Down => RoundingStrategy::ToZero,
            RoundingMode::Ceiling => RoundingStrategy::ToPositiveInfinity,
            RoundingMode::Floor => RoundingStrategy::ToNegativeInfinity,
        }
    }

    /// Round an f64 to a whole number under this mode.
    ///
    /// Midpoint detection here is on the binary value, so it is only as good
    /// as the f64 the caller has. That is the documented limit of Number.
    pub fn round_f64(self, x: f64) -> f64 {
        let is_tie = (x - x.trunc()).abs() == 0.5;
        match self {
            RoundingMode::HalfUp => x.round(),
            RoundingMode::HalfEven => x.round_ties_even(),
            RoundingMode::HalfDown => {
                if is_tie {
                    x.trunc()
                } else {
                    x.round()
                }
            }
            RoundingMode::Up => {
                if x >= 0.0 {
                    x.ceil()
                } else {
                    x.floor()
                }
            }
            RoundingMode::Down => x.trunc(),
            RoundingMode::Ceiling => x.ceil(),
            RoundingMode::Floor => x.floor(),
        }
    }
}

/// Read a whole-number argument such as a scale or precision.
///
/// Accepts an Integer, or a Number or Decimal with no fractional part, so
/// `quantize(x, 2)`, `quantize(x, 2.0)` and `quantize(x, 2d)` all work. A
/// fractional value is an error rather than being truncated: `quantize(x, 2.5)`
/// has no sensible meaning.
pub fn whole_arg(what: &str, value: &Value) -> Result<i64, FunctionError> {
    let not_whole = || FunctionError::ArgumentError {
        message: format!("{} must be a whole number, got {}", what, value),
    };
    match value {
        Value::Integer(i) => Ok(*i),
        Value::Decimal(d) => {
            if d.fract().is_zero() {
                d.to_i64().ok_or_else(not_whole)
            } else {
                Err(not_whole())
            }
        }
        Value::Number(n) => {
            if n.is_finite() && n.fract() == 0.0 && n.abs() < 9.0e15 {
                Ok(*n as i64)
            } else {
                Err(not_whole())
            }
        }
        _ => Err(FunctionError::TypeError {
            expected: format!("Integer for {}", what),
            got: value.type_name().to_string(),
        }),
    }
}

/// Round a `Decimal` to `places` digits after the point, under `mode`.
///
/// Negative places round to tens, hundreds and so on. Places beyond 28, the
/// most `Decimal` can hold, leave the value unchanged.
pub fn round_decimal(
    value: Decimal,
    places: i32,
    mode: RoundingMode,
) -> Result<Decimal, FunctionError> {
    if places >= 0 {
        let scale = places.min(28) as u32;
        return Ok(value.round_dp_with_strategy(scale, mode.strategy()));
    }

    let overflow = || FunctionError::ValueError {
        message: "rounding overflowed decimal range".to_string(),
    };
    let factor = Decimal::from(10_i64.pow(places.unsigned_abs().min(18)));
    value
        .checked_div(factor)
        .ok_or_else(overflow)?
        .round_dp_with_strategy(0, mode.strategy())
        .checked_mul(factor)
        .ok_or_else(overflow)
}
