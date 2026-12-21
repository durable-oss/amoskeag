//! Numeric type conversions: Decimal(), Number(), Integer()
//!
//! Amoskeag refuses to mix binary floating point with exact decimals in
//! arithmetic, so these functions are how a program moves between them
//! deliberately.

use crate::{FunctionError, Value};
use amoskeag_stdlib_operators::Decimal;
use std::str::FromStr;

/// Convert a value to exact base-10 decimal
/// `Decimal(value: Number | Integer | Decimal | String) -> Decimal`
///
/// Converting from `Number` goes through the float's shortest round-trip
/// decimal representation, so `Decimal(0.1)` is exactly `0.1` rather than the
/// binary value's full expansion (0.1000000000000000055511151231257827...).
/// This is almost always what a caller means, but it is a reinterpretation
/// rather than an exact widening, which is why it must be written explicitly.
///
/// Converting from `String` parses the text, which is the only lossless path
/// from external data. Prefer it when reading money from JSON.
pub fn decimal(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Decimal(d) => Ok(Value::Decimal(*d)),

        // i64 always fits in Decimal's 96-bit mantissa.
        Value::Integer(i) => Ok(Value::Decimal(Decimal::from(*i))),

        Value::Number(n) => {
            if !n.is_finite() {
                return Err(FunctionError::ValueError {
                    message: format!("cannot convert {} to Decimal", n),
                });
            }
            // Formatting through Display gives the shortest representation that
            // round-trips, which matches what the user typed in the source.
            Decimal::from_str(&n.to_string())
                .map(Value::Decimal)
                .map_err(|_| FunctionError::ValueError {
                    message: format!("{} is out of range for Decimal", n),
                })
        }

        Value::String(s) => Decimal::from_str(s.trim())
            .map(Value::Decimal)
            .map_err(|_| FunctionError::ValueError {
                message: format!("'{}' is not a valid decimal", s),
            }),

        _ => Err(FunctionError::TypeError {
            expected: "Number, Integer, Decimal, or String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Convert a value to binary floating point
/// `Number(value: Number | Integer | Decimal | String) -> Number`
///
/// Lossy when converting from `Decimal`: the result is the nearest IEEE-754
/// double. Use this to hand a decimal to a function that has no exact
/// algorithm, such as `sqrt` or `irr`.
pub fn number(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Number(n) => Ok(Value::Number(*n)),
        Value::Integer(i) => Ok(Value::Number(*i as f64)),

        Value::Decimal(d) => {
            use amoskeag_stdlib_operators::ToPrimitive;
            d.to_f64()
                .map(Value::Number)
                .ok_or_else(|| FunctionError::ValueError {
                    message: format!("{} is out of range for Number", d),
                })
        }

        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Value::Number)
            .ok_or_else(|| FunctionError::ValueError {
                message: format!("'{}' is not a valid number", s),
            }),

        _ => Err(FunctionError::TypeError {
            expected: "Number, Integer, Decimal, or String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Convert a value to an exact 64-bit integer
/// `Integer(value: Number | Integer | Decimal | String) -> Integer`
///
/// Truncates toward zero, so `Integer(7.9)` is `7` and `Integer(-7.9)` is `-7`.
/// Values outside the 64-bit range are an error rather than a saturating
/// clamp, because a silently clamped index or count is a bug.
pub fn integer(value: &Value) -> Result<Value, FunctionError> {
    match value {
        Value::Integer(i) => Ok(Value::Integer(*i)),

        Value::Number(n) => {
            if !n.is_finite() {
                return Err(FunctionError::ValueError {
                    message: format!("cannot convert {} to Integer", n),
                });
            }
            let truncated = n.trunc();
            // i64::MIN/MAX are not exactly representable as f64, so compare
            // against the bounds as floats before casting.
            if truncated < i64::MIN as f64 || truncated > i64::MAX as f64 {
                return Err(FunctionError::ValueError {
                    message: format!("{} is out of range for Integer", n),
                });
            }
            Ok(Value::Integer(truncated as i64))
        }

        Value::Decimal(d) => {
            use amoskeag_stdlib_operators::ToPrimitive;
            d.trunc()
                .to_i64()
                .map(Value::Integer)
                .ok_or_else(|| FunctionError::ValueError {
                    message: format!("{} is out of range for Integer", d),
                })
        }

        Value::String(s) => {
            s.trim()
                .parse::<i64>()
                .map(Value::Integer)
                .map_err(|_| FunctionError::ValueError {
                    message: format!("'{}' is not a valid integer", s),
                })
        }

        _ => Err(FunctionError::TypeError {
            expected: "Number, Integer, Decimal, or String".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_from_float_uses_shortest_representation() {
        // The whole point: 0.1 as f64 is not exactly 0.1, but Decimal(0.1)
        // should be the 0.1 the programmer wrote, not the binary expansion.
        let result = decimal(&Value::Number(0.1)).unwrap();
        assert_eq!(result, Value::Decimal(Decimal::from_str("0.1").unwrap()));
    }

    #[test]
    fn decimal_addition_is_exact() {
        let a = decimal(&Value::Number(0.1)).unwrap();
        let b = decimal(&Value::Number(0.2)).unwrap();
        let sum = amoskeag_stdlib_operators::add(&a, &b).unwrap();
        assert_eq!(sum, Value::Decimal(Decimal::from_str("0.3").unwrap()));
    }

    #[test]
    fn float_addition_is_not_exact() {
        // Contrast with the above; this is why Decimal exists.
        let sum = amoskeag_stdlib_operators::add(&Value::Number(0.1), &Value::Number(0.2)).unwrap();
        assert_ne!(sum, Value::Number(0.3));
    }

    #[test]
    fn decimal_from_string_is_lossless() {
        let result = decimal(&Value::String("19.99".to_string())).unwrap();
        assert_eq!(result, Value::Decimal(Decimal::from_str("19.99").unwrap()));
    }

    #[test]
    fn decimal_preserves_trailing_zeros() {
        let result = decimal(&Value::String("1.50".to_string())).unwrap();
        assert_eq!(result.to_string(), "1.50");
    }

    #[test]
    fn decimal_rejects_garbage() {
        assert!(decimal(&Value::String("abc".to_string())).is_err());
    }

    #[test]
    fn decimal_rejects_non_finite() {
        assert!(decimal(&Value::Number(f64::NAN)).is_err());
        assert!(decimal(&Value::Number(f64::INFINITY)).is_err());
    }

    #[test]
    fn integer_truncates_toward_zero() {
        assert_eq!(integer(&Value::Number(7.9)).unwrap(), Value::Integer(7));
        assert_eq!(integer(&Value::Number(-7.9)).unwrap(), Value::Integer(-7));
    }

    #[test]
    fn integer_from_decimal_truncates() {
        let d = Value::Decimal(Decimal::from_str("7.99").unwrap());
        assert_eq!(integer(&d).unwrap(), Value::Integer(7));
    }

    #[test]
    fn integer_rejects_out_of_range() {
        assert!(integer(&Value::Number(1e300)).is_err());
        assert!(integer(&Value::Number(f64::NAN)).is_err());
    }

    #[test]
    fn number_from_decimal_is_lossy_but_close() {
        let d = Value::Decimal(Decimal::from_str("0.1").unwrap());
        assert_eq!(number(&d).unwrap(), Value::Number(0.1));
    }

    #[test]
    fn conversions_round_trip_for_representable_values() {
        let original = Value::Decimal(Decimal::from_str("19.99").unwrap());
        let as_num = number(&original).unwrap();
        let back = decimal(&as_num).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn integer_identity() {
        assert_eq!(integer(&Value::Integer(42)).unwrap(), Value::Integer(42));
    }

    #[test]
    fn rejects_wrong_types() {
        assert!(decimal(&Value::Boolean(true)).is_err());
        assert!(number(&Value::Nil).is_err());
        assert!(integer(&Value::Array(vec![])).is_err());
    }

    fn dec(s: &str) -> Value {
        Value::Decimal(Decimal::from_str(s).unwrap())
    }

    fn non_convertible() -> Vec<Value> {
        vec![
            Value::Boolean(false),
            Value::Nil,
            Value::Array(vec![]),
            Value::Dictionary(std::collections::HashMap::new()),
            Value::Symbol("sym".to_string()),
        ]
    }

    #[test]
    fn decimal_identity_keeps_scale() {
        let result = decimal(&dec("1.50")).unwrap();
        assert_eq!(result.to_string(), "1.50");
    }

    #[test]
    fn decimal_from_integer() {
        assert_eq!(decimal(&Value::Integer(42)).unwrap(), dec("42"));
        assert_eq!(
            decimal(&Value::Integer(i64::MIN)).unwrap(),
            Value::Decimal(Decimal::from(i64::MIN))
        );
    }

    #[test]
    fn decimal_from_negative_float() {
        assert_eq!(decimal(&Value::Number(-2.5)).unwrap(), dec("-2.5"));
    }

    #[test]
    fn decimal_rejects_negative_infinity_and_out_of_range() {
        assert!(matches!(
            decimal(&Value::Number(f64::NEG_INFINITY)),
            Err(FunctionError::ValueError { .. })
        ));
        assert!(matches!(
            decimal(&Value::Number(1e30)),
            Err(FunctionError::ValueError { .. })
        ));
    }

    #[test]
    fn decimal_from_string_trims_whitespace() {
        assert_eq!(
            decimal(&Value::String("  -3.25\n".to_string())).unwrap(),
            dec("-3.25")
        );
        assert!(matches!(
            decimal(&Value::String("".to_string())),
            Err(FunctionError::ValueError { .. })
        ));
    }

    #[test]
    fn decimal_type_errors() {
        for v in non_convertible() {
            assert!(matches!(decimal(&v), Err(FunctionError::TypeError { .. })));
        }
    }

    #[test]
    fn number_conversions() {
        assert_eq!(number(&Value::Number(1.25)).unwrap(), Value::Number(1.25));
        assert_eq!(number(&Value::Integer(-7)).unwrap(), Value::Number(-7.0));
        assert_eq!(number(&dec("2.50")).unwrap(), Value::Number(2.5));
        assert_eq!(
            number(&Value::String(" 3.5 ".to_string())).unwrap(),
            Value::Number(3.5)
        );
        assert_eq!(
            number(&Value::String("1e3".to_string())).unwrap(),
            Value::Number(1000.0)
        );
    }

    #[test]
    fn number_rejects_bad_strings() {
        for s in ["abc", "", "inf", "-inf", "NaN", "1e400"] {
            assert!(
                matches!(
                    number(&Value::String(s.to_string())),
                    Err(FunctionError::ValueError { .. })
                ),
                "expected ValueError for {:?}",
                s
            );
        }
    }

    #[test]
    fn number_type_errors() {
        for v in non_convertible() {
            assert!(matches!(number(&v), Err(FunctionError::TypeError { .. })));
        }
    }

    #[test]
    fn integer_from_number_edges() {
        assert_eq!(integer(&Value::Number(0.0)).unwrap(), Value::Integer(0));
        assert_eq!(integer(&Value::Number(-0.5)).unwrap(), Value::Integer(0));
        assert!(matches!(
            integer(&Value::Number(-1e300)),
            Err(FunctionError::ValueError { .. })
        ));
        assert!(matches!(
            integer(&Value::Number(f64::INFINITY)),
            Err(FunctionError::ValueError { .. })
        ));
        assert!(matches!(
            integer(&Value::Number(f64::NEG_INFINITY)),
            Err(FunctionError::ValueError { .. })
        ));
    }

    #[test]
    fn integer_from_decimal_edges() {
        assert_eq!(integer(&dec("-7.99")).unwrap(), Value::Integer(-7));
        assert!(matches!(
            integer(&dec("10000000000000000000000000000")),
            Err(FunctionError::ValueError { .. })
        ));
    }

    #[test]
    fn integer_from_string() {
        assert_eq!(
            integer(&Value::String(" 42 ".to_string())).unwrap(),
            Value::Integer(42)
        );
        assert_eq!(
            integer(&Value::String("-9".to_string())).unwrap(),
            Value::Integer(-9)
        );
        for s in ["4.2", "abc", "", "99999999999999999999"] {
            assert!(
                matches!(
                    integer(&Value::String(s.to_string())),
                    Err(FunctionError::ValueError { .. })
                ),
                "expected ValueError for {:?}",
                s
            );
        }
    }

    #[test]
    fn integer_type_errors() {
        for v in non_convertible() {
            assert!(matches!(integer(&v), Err(FunctionError::TypeError { .. })));
        }
    }
}
