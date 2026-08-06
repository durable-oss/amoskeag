//! array_max function

use crate::{numeric_value, FunctionError, Value};

/// Return the maximum value in an array of numbers
/// array_max(arr: Array) -> the maximum element, unchanged
///
/// Returns the element itself rather than a converted copy, so an array of
/// Decimals yields a Decimal with its scale intact.
pub fn array_max(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Array(arr) => {
            if arr.is_empty() {
                return Err(FunctionError::ArgumentError {
                    message: "array_max requires a non-empty array".to_string(),
                });
            }

            let mut best = &arr[0];
            let mut best_f = numeric_value(best)?;

            for item in &arr[1..] {
                let f = numeric_value(item)?;
                if f > best_f {
                    best = item;
                    best_f = f;
                }
            }

            Ok(best.clone())
        }
        _ => Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}
