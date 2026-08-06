//! floor function

use crate::{FunctionError, Value};

/// Round a number down to the nearest integer
/// floor(num: Number | Integer | Decimal) -> same type as input
///
/// Exact for every variant: rust_decimal implements floor natively, so a
/// Decimal keeps its exactness rather than round-tripping through f64.
pub fn floor(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Number(n) => Ok(Value::Number(n.floor())),
        Value::Decimal(d) => Ok(Value::Decimal(d.floor())),
        // Already a whole number.
        Value::Integer(i) => Ok(Value::Integer(*i)),
        _ => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}
