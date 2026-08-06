//! modulo function

use crate::{FunctionError, Value};

/// Calculate the remainder of dividing the first number by the second
/// modulo(a, b) -> Number | Integer | Decimal
///
/// Delegates to the `%` operator so the function form and the operator form
/// agree on promotion and on division-by-zero handling.
pub fn modulo_fn(a: &Value, b: &Value) -> Result<Value, FunctionError> {
    for v in [a, b] {
        if !v.is_numeric() {
            return Err(FunctionError::TypeError {
                expected: "Number".to_string(),
                got: v.type_name().to_string(),
            });
        }
    }
    amoskeag_stdlib_operators::modulo(a, b).map_err(|e| match e {
        amoskeag_stdlib_operators::OperatorError::DivisionByZero => {
            FunctionError::InvalidOperation {
                message: "Modulo by zero".to_string(),
            }
        }
        other => FunctionError::from(other),
    })
}
