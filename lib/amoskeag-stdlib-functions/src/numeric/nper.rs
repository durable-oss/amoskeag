//! nper function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the number of periods for an investment
/// nper(rate: Number, pmt: Number, pv: Number) -> Number
///
/// Formula: NPER = -log(PMT / (PMT - PV * r)) / log(1 + r)
/// where r = periodic interest rate, PMT = payment per period, PV = present value
///
/// Example: nper(0.075/12, -200, 8000) = number of months to pay off $8000 at 7.5% with $200/month payments
pub fn nper(rate: &Value, pmt: &Value, pv: &Value) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(rate)?;
    let (p, kind_p) = numeric_arg(pmt)?;
    let (v, kind_v) = numeric_arg(pv)?;
    let kind = kind_r.join(kind_p).join(kind_v);

    // Handle zero interest rate case
    if r == 0.0 {
        if p == 0.0 {
            return Err(FunctionError::ArgumentError {
                message: "payment cannot be zero when rate is zero".to_string(),
            });
        }
        return kind.wrap(-v / p);
    }

    // Check for valid parameters
    let denominator = p - v * r;
    if denominator == 0.0 || p / denominator <= 0.0 {
        return Err(FunctionError::ArgumentError {
            message: "invalid payment or present value for given rate".to_string(),
        });
    }

    // Formula: NPER = -log(PMT / (PMT - PV * r)) / log(1 + r)
    let num_periods = -(p / denominator).ln() / (1.0 + r).ln();

    kind.wrap(num_periods)
}
