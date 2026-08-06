//! times function

use crate::{FunctionError, Value};

/// Multiply two numbers
/// times(a, b) -> Number | Integer | Decimal
///
/// Delegates to the `multiply` operator so the function form and the operator form
/// share one promotion lattice: Integer stays exact, Integer promotes into
/// Decimal, and mixing Number with Decimal is refused.
pub fn times(a: &Value, b: &Value) -> Result<Value, FunctionError> {
    for v in [a, b] {
        if !v.is_numeric() {
            return Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: v.type_name().to_string(),
            });
        }
    }
    amoskeag_stdlib_operators::multiply(a, b).map_err(FunctionError::from)
}
