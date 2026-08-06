//! fv function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the future value of an investment
/// fv(rate: Number, nper: Number, pmt: Number, pv: Number) -> Number
///
/// Formula: FV = -PV * (1 + r)^n - PMT * (((1 + r)^n - 1) / r)
/// where r = periodic interest rate, n = number of periods, PMT = payment per period, PV = present value
///
/// Example: fv(0.06/12, 10*12, -100, -1000) = future value of $1000 + $100/month for 10 years at 6% annual rate
pub fn fv(rate: &Value, nper: &Value, pmt: &Value, pv: &Value) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(rate)?;
    let (n, kind_n) = numeric_arg(nper)?;
    let (p, kind_p) = numeric_arg(pmt)?;
    let (v, kind_v) = numeric_arg(pv)?;
    let kind = kind_r.join(kind_n).join(kind_p).join(kind_v);

    if n <= 0.0 {
        return Err(FunctionError::ArgumentError {
            message: "nper must be greater than 0".to_string(),
        });
    }

    // Handle zero interest rate case
    if r == 0.0 {
        return kind.wrap(-v - p * n);
    }

    // Formula: FV = -PV * (1 + r)^n - PMT * (((1 + r)^n - 1) / r)
    let factor = (1.0 + r).powf(n);
    let future_value = -v * factor - p * ((factor - 1.0) / r);

    kind.wrap(future_value)
}
