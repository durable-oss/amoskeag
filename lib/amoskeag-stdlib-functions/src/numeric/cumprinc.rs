//! cumprinc function

use super::ppmt::ppmt;
use crate::{numeric_arg, FunctionError, Value};

/// Calculate cumulative principal paid between two periods
/// cumprinc(rate: Number, nper: Number, pv: Number, start_period: Number, end_period: Number, type_: Number) -> Number
///
/// type: 0 = payment at end of period, 1 = payment at beginning of period
///
/// Example: cumprinc(0.09/12, 30*12, 125000, 1, 12, 0) = total principal paid in first year
pub fn cumprinc(
    rate: &Value,
    nper: &Value,
    pv: &Value,
    start_period: &Value,
    end_period: &Value,
    type_: &Value,
) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(rate)?;
    let (n, kind_n) = numeric_arg(nper)?;
    let (v, kind_v) = numeric_arg(pv)?;
    let (sp, kind_sp) = numeric_arg(start_period)?;
    let (ep, kind_ep) = numeric_arg(end_period)?;
    let (t, kind_t) = numeric_arg(type_)?;
    let kind = kind_r
        .join(kind_n)
        .join(kind_v)
        .join(kind_sp)
        .join(kind_ep)
        .join(kind_t);

    if sp < 1.0 || sp > n {
        return Err(FunctionError::ArgumentError {
            message: format!("start_period must be between 1 and {}", n),
        });
    }

    if ep < sp || ep > n {
        return Err(FunctionError::ArgumentError {
            message: format!("end_period must be between {} and {}", sp, n),
        });
    }

    if t != 0.0 && t != 1.0 {
        return Err(FunctionError::ArgumentError {
            message: "type must be 0 or 1".to_string(),
        });
    }

    let mut total_principal = 0.0;

    for period in (sp as i32)..=(ep as i32) {
        let principal = crate::numeric_value(&ppmt(
            &Value::Number(r),
            &Value::Number(period as f64),
            &Value::Number(n),
            &Value::Number(v),
            &Value::Number(t),
        )?)?;

        total_principal += principal;
    }

    kind.wrap(total_principal)
}
