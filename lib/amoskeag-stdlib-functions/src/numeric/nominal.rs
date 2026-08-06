//! nominal function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the nominal annual interest rate
/// nominal(effect_rate: Number, npery: Number) -> Number
///
/// Formula: nominal_rate = ((1 + effect_rate)^(1/npery) - 1) * npery
/// where npery is the number of compounding periods per year
///
/// Example: nominal(0.053543, 4) = nominal rate for 5.3543% effective rate compounded quarterly
pub fn nominal(effect_rate: &Value, npery: &Value) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(effect_rate)?;
    let (n, kind_n) = numeric_arg(npery)?;
    let kind = kind_r.join(kind_n);

    if n < 1.0 {
        return Err(FunctionError::ArgumentError {
            message: "npery must be at least 1".to_string(),
        });
    }

    if r <= -1.0 {
        return Err(FunctionError::ArgumentError {
            message: "effect_rate must be greater than -1".to_string(),
        });
    }

    let nominal = ((1.0 + r).powf(1.0 / n) - 1.0) * n;

    kind.wrap(nominal)
}
