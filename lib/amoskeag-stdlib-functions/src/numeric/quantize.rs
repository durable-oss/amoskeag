//! Fixed-point scale control: quantize(), numeric(), scale()
//!
//! A `Decimal` carries its own scale, and arithmetic changes it: `1.10d *
//! 1.10d` is 1.2100, and `round(1.5d, 2)` stays 1.5. These functions are how a
//! program pins a value to an exact number of decimal places, the way a SQL
//! `NUMERIC(p, s)` column or a COBOL `PIC 9(n)V99` field does.

use super::rounding::{whole_arg, RoundingMode};
use crate::{FunctionError, Value};
use amoskeag_stdlib_operators::Decimal;

/// The most digits a `Decimal` can hold after the point, and the largest
/// precision `numeric` accepts.
const MAX_DIGITS: i64 = 28;

/// Set a decimal to exactly `places` digits after the point
/// quantize(value: Decimal | Integer, places: Integer) -> Decimal
///
/// Rounds when the value has more digits than `places` and pads with zeros
/// when it has fewer, so `quantize(1.5d, 2)` is 1.50 and `quantize(1.555d, 2)`
/// is 1.56. Ties round away from zero; see `quantize_with_mode`.
///
/// A `Number` is refused: quantizing it would turn a binary approximation
/// into an exact-looking decimal. Convert with `Decimal(x)` first.
pub fn quantize(value: &Value, places: &Value) -> Result<Value, FunctionError> {
    quantize_in_mode(value, places, RoundingMode::DEFAULT)
}

/// `quantize` with an explicit rounding mode
/// quantize(value: Decimal | Integer, places: Integer, mode: Symbol) -> Decimal
pub fn quantize_with_mode(
    value: &Value,
    places: &Value,
    mode: &Value,
) -> Result<Value, FunctionError> {
    quantize_in_mode(value, places, RoundingMode::from_value(mode)?)
}

/// Fit a value to SQL `NUMERIC(precision, scale)`
/// numeric(value: Decimal | Integer, precision: Integer, scale: Integer) -> Decimal
///
/// Quantizes to `scale` places, then requires the result to have at most
/// `precision` significant digits in all, i.e. at most `precision - scale`
/// digits before the point. A value that does not fit is an error rather
/// than being clipped, matching Postgres's "numeric field overflow".
///
/// `precision` is 1 to 28; `scale` is 0 to `precision`.
pub fn numeric(value: &Value, precision: &Value, scale: &Value) -> Result<Value, FunctionError> {
    numeric_in_mode(value, precision, scale, RoundingMode::DEFAULT)
}

/// `numeric` with an explicit rounding mode
/// numeric(value: Decimal | Integer, precision: Integer, scale: Integer, mode: Symbol) -> Decimal
pub fn numeric_with_mode(
    value: &Value,
    precision: &Value,
    scale: &Value,
    mode: &Value,
) -> Result<Value, FunctionError> {
    numeric_in_mode(value, precision, scale, RoundingMode::from_value(mode)?)
}

/// Number of digits after the decimal point
/// scale(value: Decimal | Integer) -> Integer
///
/// Trailing zeros count: `scale(1.50d)` is 2. An Integer has scale 0. A
/// Number has no decimal scale, so it is refused.
pub fn scale(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Decimal(d) => Ok(Value::Integer(i64::from(d.scale()))),
        Value::Integer(_) => Ok(Value::Integer(0)),
        _ => Err(not_exact(value)),
    }
}

fn quantize_in_mode(
    value: &Value,
    places: &Value,
    mode: RoundingMode,
) -> Result<Value, FunctionError> {
    let places = whole_arg("places", places)?;
    if !(0..=MAX_DIGITS).contains(&places) {
        return Err(FunctionError::ArgumentError {
            message: format!(
                "places must be between 0 and {}, got {}; use round(x, {}) to round to tens or hundreds",
                MAX_DIGITS, places, places
            ),
        });
    }
    let d = exact_decimal(value)?;
    quantize_decimal(d, places as u32, mode).map(Value::Decimal)
}

fn numeric_in_mode(
    value: &Value,
    precision: &Value,
    scale: &Value,
    mode: RoundingMode,
) -> Result<Value, FunctionError> {
    let p = whole_arg("precision", precision)?;
    let s = whole_arg("scale", scale)?;
    if !(1..=MAX_DIGITS).contains(&p) {
        return Err(FunctionError::ArgumentError {
            message: format!("precision must be between 1 and {}, got {}", MAX_DIGITS, p),
        });
    }
    if !(0..=p).contains(&s) {
        return Err(FunctionError::ArgumentError {
            message: format!("scale must be between 0 and precision ({}), got {}", p, s),
        });
    }

    let d = exact_decimal(value)?;
    let q = quantize_decimal(d, s as u32, mode)?;

    // At most p - s digits before the point means |q| < 10^(p - s). p is at
    // most 28, so the bound fits Decimal's 96-bit mantissa.
    let limit = Decimal::from_i128_with_scale(10_i128.pow((p - s) as u32), 0);
    if q.abs() >= limit {
        return Err(FunctionError::ValueError {
            message: format!(
                "numeric field overflow: {} does not fit NUMERIC({}, {}), \
                 which must round to an absolute value less than 10^{}",
                d,
                p,
                s,
                p - s
            ),
        });
    }
    Ok(Value::Decimal(q))
}

/// Round to `places`, then pad with trailing zeros up to `places`.
fn quantize_decimal(d: Decimal, places: u32, mode: RoundingMode) -> Result<Decimal, FunctionError> {
    let mut q = d.round_dp_with_strategy(places, mode.strategy());
    if q.scale() < places {
        // rescale only pads here, never rounds. When the padded mantissa
        // would exceed 96 bits it settles on a smaller scale instead, which
        // the check below turns into an error.
        q.rescale(places);
    }
    if q.scale() != places {
        return Err(FunctionError::ValueError {
            message: format!("{} is too large to carry {} decimal places", d, places),
        });
    }
    Ok(q)
}

fn exact_decimal(value: &Value) -> Result<Decimal, FunctionError> {
    match value {
        Value::Decimal(d) => Ok(*d),
        Value::Integer(i) => Ok(Decimal::from(*i)),
        _ => Err(not_exact(value)),
    }
}

fn not_exact(value: &Value) -> FunctionError {
    let expected = if matches!(value, Value::Number(_)) {
        "Decimal or Integer (convert a Number with Decimal(x) first)"
    } else {
        "Decimal or Integer"
    };
    FunctionError::TypeError {
        expected: expected.to_string(),
        got: value.type_name().to_string(),
    }
}
