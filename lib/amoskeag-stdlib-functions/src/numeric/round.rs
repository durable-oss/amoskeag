//! round function

use crate::{numeric_value, FunctionError, Value};
use amoskeag_stdlib_operators::Decimal;

/// Round a number to a specified number of decimal places
/// round(num: Number | Integer | Decimal, digits: Number) -> same type as input
///
/// Decimal rounding is exact and happens in base 10. `round(2.675d, 2)` is
/// 2.68 because the value really is 2.675. The f64 path also returns 2.68
/// here, but only by accident: 2.675 as a double is 2.674999999999999822, and
/// multiplying by 100 rounds it back up before `.round()` sees it. That
/// coincidence does not hold in general, which is why money should be rounded
/// as a Decimal.
pub fn round(value: &Value, digits: &Value) -> Result<Value, FunctionError> {
    let d = numeric_value(digits)?;
    if !d.is_finite() {
        return Err(FunctionError::ArgumentError {
            message: "digits must be finite".to_string(),
        });
    }
    let decimal_places = (d as i32).clamp(-20, 20);

    match value {
        Value::Decimal(dec) => Ok(Value::Decimal(round_decimal(*dec, decimal_places)?)),

        // Already whole; rounding to a negative scale still changes it.
        Value::Integer(i) => {
            if decimal_places >= 0 {
                return Ok(Value::Integer(*i));
            }
            let rounded = round_decimal(Decimal::from(*i), decimal_places)?;
            i64::try_from(rounded)
                .map(Value::Integer)
                .map_err(|_| FunctionError::ValueError {
                    message: format!("rounding {} overflowed integer range", i),
                })
        }

        Value::Number(n) => {
            let multiplier = 10_f64.powi(decimal_places.abs());
            let rounded = if decimal_places >= 0 {
                (n * multiplier).round() / multiplier
            } else {
                // For negative decimal places, round to tens, hundreds, etc.
                (n / multiplier).round() * multiplier
            };
            Ok(Value::Number(rounded))
        }

        _ => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Round a `Decimal` to a scale, supporting negative scales (tens, hundreds).
fn round_decimal(value: Decimal, places: i32) -> Result<Decimal, FunctionError> {
    if places >= 0 {
        // rust_decimal caps scale at 28; beyond that the value is unchanged.
        let scale = places.min(28) as u32;
        return Ok(value.round_dp(scale));
    }

    let factor = Decimal::from(10_i64.pow(places.unsigned_abs().min(18)));
    let scaled = value
        .checked_div(factor)
        .ok_or_else(|| FunctionError::ValueError {
            message: "rounding overflowed decimal range".to_string(),
        })?;
    scaled
        .round()
        .checked_mul(factor)
        .ok_or_else(|| FunctionError::ValueError {
            message: "rounding overflowed decimal range".to_string(),
        })
}
