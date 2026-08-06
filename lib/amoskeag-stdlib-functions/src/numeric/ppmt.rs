//! ppmt function

use super::ipmt::ipmt;
use super::pmt::pmt;
use crate::{numeric_arg, FunctionError, Value};

/// Calculate the principal payment for a given period
/// ppmt(rate: Number, per: Number, nper: Number, pv: Number, type_: Number) -> Number
///
/// type_: 0 = payment at end of period, 1 = payment at beginning of period
///
/// Returns the principal payment for a given period for an investment based on periodic, constant payments and a constant interest rate
///
/// Example: ppmt(0.1/12, 1, 3*12, 8000, 0) = principal payment for first month of a 3-year loan
pub fn ppmt(
    rate: &Value,
    per: &Value,
    nper: &Value,
    pv: &Value,
    type_: &Value,
) -> Result<Value, FunctionError> {
    let (_, kind_r) = numeric_arg(rate)?;
    let (p, kind_p) = numeric_arg(per)?;
    let (n, kind_n) = numeric_arg(nper)?;
    let (_, kind_v) = numeric_arg(pv)?;
    let (t, kind_t) = numeric_arg(type_)?;
    let kind = kind_r.join(kind_p).join(kind_n).join(kind_v).join(kind_t);

    if p < 1.0 || p > n {
        return Err(FunctionError::ArgumentError {
            message: format!("per must be between 1 and {}", n),
        });
    }

    if t != 0.0 && t != 1.0 {
        return Err(FunctionError::ArgumentError {
            message: "type must be 0 or 1".to_string(),
        });
    }

    // Both helpers return whichever representation the caller passed in, so
    // read them back through numeric_arg rather than matching on Number.
    let payment = crate::numeric_value(&pmt(rate, nper, pv, type_)?)?;
    let interest = crate::numeric_value(&ipmt(rate, per, nper, pv, type_)?)?;

    // Principal = Total Payment - Interest
    let principal = payment - interest;

    kind.wrap(principal)
}
