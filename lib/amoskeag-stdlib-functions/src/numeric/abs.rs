//! abs function

use crate::{FunctionError, Value};

/// Return the absolute value of a number
/// abs(num: Number | Integer | Decimal) -> same type as input
///
/// Exact for every variant: absolute value never introduces rounding, so a
/// Decimal in gives a Decimal out with its scale intact.
pub fn abs(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Number(n) => Ok(Value::Number(n.abs())),
        Value::Decimal(d) => Ok(Value::Decimal(d.abs())),
        Value::Integer(i) => {
            i.checked_abs()
                .map(Value::Integer)
                .ok_or_else(|| FunctionError::ValueError {
                    message: format!("abs({}) overflows 64-bit integer range", i),
                })
        }
        _ => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}
