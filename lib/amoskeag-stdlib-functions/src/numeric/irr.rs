//! irr function

use crate::{numeric_array, FunctionError, Value};

/// Calculate internal rate of return for a series of cash flows
/// irr(values: Array) -> Number
///
/// Uses Newton-Raphson method to find the rate where NPV = 0
/// The first value is typically a negative investment, followed by positive returns
///
/// Example: irr([-10000, 3000, 4200, 6800]) = internal rate of return
pub fn irr(values: &Value) -> Result<Value, FunctionError> {
    let (cash_flows, kind) = numeric_array(values)?;

    if cash_flows.is_empty() {
        return Err(FunctionError::ArgumentError {
            message: "values array cannot be empty".to_string(),
        });
    }

    // Check for at least one positive and one negative value
    let has_positive = cash_flows.iter().any(|&v| v > 0.0);
    let has_negative = cash_flows.iter().any(|&v| v < 0.0);

    if !has_positive || !has_negative {
        return Err(FunctionError::ArgumentError {
            message: "cash flows must contain both positive and negative values".to_string(),
        });
    }

    // Newton-Raphson method to find rate where NPV = 0
    let mut rate = 0.1; // Initial guess: 10%
    let tolerance = 1e-6;
    let max_iterations = 100;

    for _ in 0..max_iterations {
        let mut npv = 0.0;
        let mut dnpv = 0.0;

        for (i, &cf) in cash_flows.iter().enumerate() {
            let period = i as f64;
            let factor = (1.0_f64 + rate).powf(period);
            npv += cf / factor;
            dnpv -= period * cf / ((1.0 + rate) * factor);
        }

        if dnpv.abs() < tolerance {
            return Err(FunctionError::ArgumentError {
                message: "IRR calculation did not converge".to_string(),
            });
        }

        let new_rate = rate - npv / dnpv;

        if (new_rate - rate).abs() < tolerance {
            return kind.wrap(new_rate);
        }

        rate = new_rate;

        // Ensure rate stays in reasonable bounds
        if !(-0.99..=100.0).contains(&rate) {
            return Err(FunctionError::ArgumentError {
                message: "IRR calculation did not converge to a reasonable value".to_string(),
            });
        }
    }

    Err(FunctionError::ArgumentError {
        message: "IRR calculation exceeded maximum iterations".to_string(),
    })
}
