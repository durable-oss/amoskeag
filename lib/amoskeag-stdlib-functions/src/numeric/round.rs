//! round function

use super::rounding::{round_decimal, RoundingMode};
use crate::{numeric_value, FunctionError, Value};
use amoskeag_stdlib_operators::Decimal;

/// Round a number to a specified number of decimal places
/// round(num: Number | Integer | Decimal, digits: Number) -> same type as input
///
/// Ties round away from zero (`:half_up`) for every numeric type, so
/// `round(2.5, 0)` and `round(2.5d, 0)` are both 3. Use `round_with_mode` (the
/// three-argument form in Amoskeag) to choose another rule.
///
/// Decimal rounding is exact and happens in base 10. `round(2.675d, 2)` is
/// 2.68 because the value really is 2.675. The f64 path also returns 2.68
/// here, but only by accident: 2.675 as a double is 2.674999999999999822, and
/// multiplying by 100 rounds it back up before `.round()` sees it. That
/// coincidence does not hold in general, which is why money should be rounded
/// as a Decimal.
///
/// Rounding never adds trailing zeros: `round(1.5d, 2)` is 1.5. Use
/// `quantize` when the result must carry an exact scale.
pub fn round(value: &Value, digits: &Value) -> Result<Value, FunctionError> {
    round_in_mode(value, digits, RoundingMode::DEFAULT)
}

/// Round with an explicit rounding mode
/// round(num: Number | Integer | Decimal, digits: Number, mode: Symbol) -> same type as input
///
/// `mode` is one of `:half_up`, `:half_even`, `:half_down`, `:up`, `:down`,
/// `:ceiling` or `:floor`.
pub fn round_with_mode(
    value: &Value,
    digits: &Value,
    mode: &Value,
) -> Result<Value, FunctionError> {
    round_in_mode(value, digits, RoundingMode::from_value(mode)?)
}

fn round_in_mode(
    value: &Value,
    digits: &Value,
    mode: RoundingMode,
) -> Result<Value, FunctionError> {
    let d = numeric_value(digits)?;
    if !d.is_finite() {
        return Err(FunctionError::ArgumentError {
            message: "digits must be finite".to_string(),
        });
    }
    let decimal_places = (d as i32).clamp(-20, 20);

    match value {
        Value::Decimal(dec) => Ok(Value::Decimal(round_decimal(*dec, decimal_places, mode)?)),

        // Already whole; rounding to a negative scale still changes it.
        Value::Integer(i) => {
            if decimal_places >= 0 {
                return Ok(Value::Integer(*i));
            }
            let rounded = round_decimal(Decimal::from(*i), decimal_places, mode)?;
            i64::try_from(rounded)
                .map(Value::Integer)
                .map_err(|_| FunctionError::ValueError {
                    message: format!("rounding {} overflowed integer range", i),
                })
        }

        Value::Number(n) => {
            let multiplier = 10_f64.powi(decimal_places.abs());
            let rounded = if decimal_places >= 0 {
                mode.round_f64(n * multiplier) / multiplier
            } else {
                // For negative decimal places, round to tens, hundreds, etc.
                mode.round_f64(n / multiplier) * multiplier
            };
            Ok(Value::Number(rounded))
        }

        _ => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}
