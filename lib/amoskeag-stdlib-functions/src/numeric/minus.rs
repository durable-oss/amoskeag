//! minus function

use crate::{FunctionError, Value};

/// Subtract the second number from the first
/// minus(a, b) -> Number | Integer | Decimal
///
/// Delegates to the `subtract` operator so the function form and the operator form
/// share one promotion lattice: Integer stays exact, Integer promotes into
/// Decimal, and mixing Number with Decimal is refused.
pub fn minus(a: &Value, b: &Value) -> Result<Value, FunctionError> {
    for v in [a, b] {
        if !v.is_numeric() {
            return Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: v.type_name().to_string(),
            });
        }
    }
    amoskeag_stdlib_operators::subtract(a, b).map_err(FunctionError::from)
}
