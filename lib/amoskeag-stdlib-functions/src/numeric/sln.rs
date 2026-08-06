//! sln function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate straight-line depreciation
/// sln(cost: Number, salvage: Number, life: Number) -> Number
///
/// Formula: SLN = (cost - salvage) / life
///
/// Example: sln(30000, 7500, 10) = 2250 (annual depreciation for 10 years)
pub fn sln(cost: &Value, salvage: &Value, life: &Value) -> Result<Value, FunctionError> {
    let (c, kind_c) = numeric_arg(cost)?;
    let (s, kind_s) = numeric_arg(salvage)?;
    let (l, kind_l) = numeric_arg(life)?;
    let kind = kind_c.join(kind_s).join(kind_l);

    if l <= 0.0 {
        return Err(FunctionError::ArgumentError {
            message: "life must be greater than 0".to_string(),
        });
    }

    let depreciation = (c - s) / l;
    kind.wrap(depreciation)
}
