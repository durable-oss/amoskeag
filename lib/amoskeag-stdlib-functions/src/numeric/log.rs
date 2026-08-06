//! log, log10, and ln functions

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the base-2 logarithm of a number
/// log(num: Number | Integer | Decimal) -> Number | Decimal
///
/// Logarithms are irrational in general, so this computes in `f64` and
/// converts back. A Decimal argument returns a Decimal carrying f64 precision.
pub fn log(value: &Value) -> Result<Value, FunctionError> {
    let (n, kind) = numeric_arg(value)?;

    if n <= 0.0 {
        return Err(FunctionError::ValueError {
            message: format!("Cannot take logarithm of non-positive number: {}", n),
        });
    }

    kind.wrap(n.log2())
}

/// Calculate the base-10 logarithm of a number
/// log10(num: Number | Integer | Decimal) -> Number | Decimal
///
/// Logarithms are irrational in general, so this computes in `f64` and
/// converts back. A Decimal argument returns a Decimal carrying f64 precision.
pub fn log10(value: &Value) -> Result<Value, FunctionError> {
    let (n, kind) = numeric_arg(value)?;

    if n <= 0.0 {
        return Err(FunctionError::ValueError {
            message: format!("Cannot take logarithm of non-positive number: {}", n),
        });
    }

    kind.wrap(n.log10())
}

/// Calculate the natural logarithm (base-e) of a number
/// ln(num: Number | Integer | Decimal) -> Number | Decimal
///
/// Logarithms are irrational in general, so this computes in `f64` and
/// converts back. A Decimal argument returns a Decimal carrying f64 precision.
pub fn ln(value: &Value) -> Result<Value, FunctionError> {
    let (n, kind) = numeric_arg(value)?;

    if n <= 0.0 {
        return Err(FunctionError::ValueError {
            message: format!("Cannot take logarithm of non-positive number: {}", n),
        });
    }

    kind.wrap(n.ln())
}
