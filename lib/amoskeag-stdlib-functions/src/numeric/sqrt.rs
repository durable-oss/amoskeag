//! sqrt function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the square root of a number
/// sqrt(num: Number | Integer | Decimal) -> Number | Decimal
///
/// Square roots are irrational in general, so this computes in `f64` and
/// converts back. A Decimal argument returns a Decimal, but the value carries
/// f64 precision, not 28 significant digits.
pub fn sqrt(value: &Value) -> Result<Value, FunctionError> {
    let (n, kind) = numeric_arg(value)?;

    if n < 0.0 {
        return Err(FunctionError::ValueError {
            message: format!("Cannot take square root of negative number: {}", n),
        });
    }

    kind.wrap(n.sqrt())
}
