//! pv function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate the present value of an investment
/// pv(rate: Number, nper: Number, pmt: Number) -> Number
///
/// Formula: PV = PMT * ((1 - (1 + r)^-n) / r)
/// where r = periodic interest rate, n = number of periods, PMT = payment per period
///
/// Example: pv(0.08/12, 20*12, -1000) = present value of $1000/month for 20 years at 8% annual rate
pub fn pv(rate: &Value, nper: &Value, pmt: &Value) -> Result<Value, FunctionError> {
    let (r, kind_r) = numeric_arg(rate)?;
    let (n, kind_n) = numeric_arg(nper)?;
    let (p, kind_p) = numeric_arg(pmt)?;
    let kind = kind_r.join(kind_n).join(kind_p);

    if n <= 0.0 {
        return Err(FunctionError::ArgumentError {
            message: "nper must be greater than 0".to_string(),
        });
    }

    // Handle zero interest rate case
    if r == 0.0 {
        return kind.wrap(-p * n);
    }

    // Formula: PV = PMT * ((1 - (1 + r)^-n) / r)
    let factor = (1.0 + r).powf(-n);
    let present_value = -p * ((1.0 - factor) / r);

    kind.wrap(present_value)
}
