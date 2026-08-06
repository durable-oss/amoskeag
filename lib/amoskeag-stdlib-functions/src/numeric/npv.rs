//! npv function

use crate::{numeric_arg, numeric_array, FunctionError, Value};

/// Calculate net present value of a series of cash flows
/// npv(rate: Number, values: Array) -> Number
///
/// Formula: NPV = sum(values[i] / (1 + rate)^(i+1))
/// where i goes from 0 to n-1
///
/// Note: The first value is at period 1, not period 0. Add initial investment separately.
///
/// Example: npv(0.1, [3000, 4200, 6800]) = net present value at 10% discount rate
pub fn npv(rate: &Value, values: &Value) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(rate)?;
    let (flows, kind_v) = numeric_array(values)?;
    let kind = kind_r.join(kind_v);

    if flows.is_empty() {
        return Err(FunctionError::ArgumentError {
            message: "values array cannot be empty".to_string(),
        });
    }

    let mut npv = 0.0;
    for (i, v) in flows.iter().enumerate() {
        let period = (i + 1) as f64;
        npv += v / (1.0 + r).powf(period);
    }

    kind.wrap(npv)
}
