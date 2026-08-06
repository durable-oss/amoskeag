//! max function

use crate::{numeric_value, FunctionError, Value};

/// Calculate the maximum of two numbers
/// max(a, b) -> whichever argument is maximum, unchanged
///
/// Returns one of the operands as-is rather than a converted copy, so a
/// Decimal argument comes back with its exactness and scale intact.
pub fn max(a: &Value, b: &Value) -> Result<Value, FunctionError> {
    let x = numeric_value(a)?;
    let y = numeric_value(b)?;

    // NaN propagates the way f64::max does: the non-NaN operand wins.
    if x.is_nan() {
        return Ok(b.clone());
    }
    if y.is_nan() {
        return Ok(a.clone());
    }

    Ok(if x >= y { a.clone() } else { b.clone() })
}
