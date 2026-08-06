//! db function

use crate::{numeric_arg, FunctionError, Value};

/// Calculate declining balance depreciation
/// db(cost: Number, salvage: Number, life: Number, period: Number, month: Number) -> Number
///
/// Returns the depreciation of an asset for a specified period using the fixed-declining balance method
///
/// Example: db(1000000, 100000, 6, 1, 7) = depreciation for first year with 7 months in first year
pub fn db(
    cost: &Value,
    salvage: &Value,
    life: &Value,
    period: &Value,
    month: &Value,
) -> Result<Value, FunctionError> {
    let (c, kind_c) = numeric_arg(cost)?;
    let (s, kind_s) = numeric_arg(salvage)?;
    let (l, kind_l) = numeric_arg(life)?;
    let (p, kind_p) = numeric_arg(period)?;
    let (m, kind_m) = numeric_arg(month)?;
    let kind = kind_c.join(kind_s).join(kind_l).join(kind_p).join(kind_m);

    if l <= 0.0 {
        return Err(FunctionError::ArgumentError {
            message: "life must be greater than 0".to_string(),
        });
    }

    if p < 1.0 || p > l + 1.0 {
        return Err(FunctionError::ArgumentError {
            message: format!("period must be between 1 and {}", l + 1.0),
        });
    }

    if !(1.0..=12.0).contains(&m) {
        return Err(FunctionError::ArgumentError {
            message: "month must be between 1 and 12".to_string(),
        });
    }

    if p != (p as i32 as f64) {
        return Err(FunctionError::ArgumentError {
            message: "period must be an integer".to_string(),
        });
    }

    if s >= c {
        return kind.wrap(0.0);
    }

    // Calculate the fixed rate
    let rate = 1.0 - (s / c).powf(1.0 / l);
    let rate = (rate * 1000.0).round() / 1000.0; // Round to 3 decimal places

    let mut temp_total = 0.0;
    let mut depreciation;

    // First period (partial year if month != 12)
    if p == 1.0 {
        depreciation = c * rate * m / 12.0;
    } else {
        // Calculate depreciation for previous periods

        // First period
        let first_depr = c * rate * m / 12.0;
        temp_total += first_depr;

        // Full years
        for _i in 2..(p as i32) {
            let depr = (c - temp_total) * rate;
            temp_total += depr;
        }

        // Current period
        if p < l + 1.0 {
            depreciation = (c - temp_total) * rate;
        } else {
            // Last period (partial year)
            depreciation = (c - temp_total) * rate * (12.0 - m) / 12.0;
        }
    }

    let current_book_value = c - temp_total;
    if current_book_value - depreciation < s {
        depreciation = (current_book_value - s).max(0.0);
    }

    kind.wrap(depreciation)
}
