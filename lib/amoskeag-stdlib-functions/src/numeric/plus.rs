//! plus function

use crate::{FunctionError, Value};

/// Add two numbers
/// plus(a, b) -> Number | Integer | Decimal
///
/// Delegates to the `add` operator so the function form and the operator form
/// share one promotion lattice: Integer stays exact, Integer promotes into
/// Decimal, and mixing Number with Decimal is refused.
///
/// Unlike the `+` operator, this rejects strings. `plus` is the numeric
/// function; use `+` or `concat` to join strings.
pub fn plus(a: &Value, b: &Value) -> Result<Value, FunctionError> {
    for v in [a, b] {
        if !v.is_numeric() {
            return Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: v.type_name().to_string(),
            });
        }
    }
    amoskeag_stdlib_operators::add(a, b).map_err(FunctionError::from)
}
