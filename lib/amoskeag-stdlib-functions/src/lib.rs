//! Amoskeag Standard Library - Functions
//!
//! This crate implements the standard library functions for the Amoskeag language,
//! organized by category: string, numeric, collection, logic, date, and financial functions.

// Re-export the Value type from operators
pub use amoskeag_stdlib_operators::{OperatorError, Value};

// Re-export inventory for function registration
pub use inventory;

pub mod collection;
pub mod date;
pub mod logic;
pub mod numeric;
pub mod string;

/// How a numeric result should be typed when returned to the caller.
///
/// Functions with no exact base-10 algorithm (`pmt`, `sqrt`, `irr`, and the
/// rest of the financial set) compute in `f64` regardless of input type. This
/// records what the caller passed in so the result can be handed back in the
/// same representation, the way a COBOL `COMPUTE` rounds into a `PIC` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericKind {
    /// Caller passed only Number/Integer; return Number.
    Float,
    /// At least one argument was Decimal; return Decimal.
    Exact,
}

impl NumericKind {
    /// Widen to `Exact` if either side is exact.
    pub fn join(self, other: NumericKind) -> NumericKind {
        if self == NumericKind::Exact || other == NumericKind::Exact {
            NumericKind::Exact
        } else {
            NumericKind::Float
        }
    }

    /// Wrap a computed `f64` in the representation the caller asked for.
    ///
    /// Conversion goes through the float's shortest round-trip form, so a
    /// result of 1266.71 comes back as `1266.71` rather than the full binary
    /// expansion. The value is f64-grade either way; this controls its type.
    pub fn wrap(self, value: f64) -> Result<Value, FunctionError> {
        match self {
            NumericKind::Float => Ok(Value::Number(value)),
            NumericKind::Exact => {
                use amoskeag_stdlib_operators::Decimal;
                use std::str::FromStr;

                if !value.is_finite() {
                    return Err(FunctionError::ValueError {
                        message: format!("result {} cannot be represented as Decimal", value),
                    });
                }
                Decimal::from_str(&value.to_string())
                    .map(Value::Decimal)
                    .map_err(|_| FunctionError::ValueError {
                        message: format!("result {} is out of range for Decimal", value),
                    })
            }
        }
    }
}

/// Extract a numeric argument as `f64`, remembering how it was written.
///
/// This is the single place the standard library accepts the three numeric
/// variants, so every function treats `2`, `2.0`, and `2.00d` alike.
///
/// # Errors
///
/// Returns `TypeError` if the value is not numeric.
pub fn numeric_arg(value: &Value) -> Result<(f64, NumericKind), FunctionError> {
    match value {
        Value::Number(n) => Ok((*n, NumericKind::Float)),
        Value::Integer(i) => Ok((*i as f64, NumericKind::Float)),
        Value::Decimal(d) => {
            use amoskeag_stdlib_operators::ToPrimitive;
            let f = d.to_f64().ok_or_else(|| FunctionError::ValueError {
                message: format!("{} is out of range for computation", d),
            })?;
            Ok((f, NumericKind::Exact))
        }
        _ => Err(FunctionError::TypeError {
            expected: "Number".to_string(),
            got: value.type_name().to_string(),
        }),
    }
}

/// Extract an array of numbers as `f64`s, remembering the joined kind.
///
/// Used by the cash-flow functions (`npv`, `irr`, `mirr`). If any element is
/// a Decimal the result is typed Decimal, matching the rule that the caller's
/// representation flows through.
///
/// # Errors
///
/// Returns `TypeError` if the value is not an array, or if any element is not
/// numeric.
pub fn numeric_array(value: &Value) -> Result<(Vec<f64>, NumericKind), FunctionError> {
    let Value::Array(items) = value else {
        return Err(FunctionError::TypeError {
            expected: "Array".to_string(),
            got: value.type_name().to_string(),
        });
    };

    let mut out = Vec::with_capacity(items.len());
    let mut kind = NumericKind::Float;

    for item in items {
        let (f, k) = numeric_arg(item).map_err(|e| match e {
            FunctionError::TypeError { got, .. } => FunctionError::TypeError {
                expected: "Array of Numbers".to_string(),
                got: format!("Array containing {}", got),
            },
            other => other,
        })?;
        out.push(f);
        kind = kind.join(k);
    }

    Ok((out, kind))
}

/// Extract a numeric argument as `f64`, discarding the representation.
///
/// For arguments that are inherently counts or flags (`nper`, `type_`,
/// `digits`), where the caller's choice of literal form carries no meaning.
///
/// # Errors
///
/// Returns `TypeError` if the value is not numeric.
pub fn numeric_value(value: &Value) -> Result<f64, FunctionError> {
    numeric_arg(value).map(|(f, _)| f)
}

/// Error types for function operations
#[derive(Debug, Clone, PartialEq)]
pub enum FunctionError {
    TypeError { expected: String, got: String },
    ArgumentError { message: String },
    IndexOutOfBounds { index: usize, len: usize },
    InvalidOperation { message: String },
    ValueError { message: String },
}

impl std::fmt::Display for FunctionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FunctionError::TypeError { expected, got } => {
                write!(f, "Type error: expected {}, got {}", expected, got)
            }
            FunctionError::ArgumentError { message } => {
                write!(f, "Argument error: {}", message)
            }
            FunctionError::IndexOutOfBounds { index, len } => {
                write!(
                    f,
                    "Index out of bounds: index {} out of length {}",
                    index, len
                )
            }
            FunctionError::InvalidOperation { message } => {
                write!(f, "Invalid operation: {}", message)
            }
            FunctionError::ValueError { message } => {
                write!(f, "Value error: {}", message)
            }
        }
    }
}

impl std::error::Error for FunctionError {}

impl From<OperatorError> for FunctionError {
    /// Carry an operator error through the function layer.
    ///
    /// Function forms like `plus(a, b)` delegate to the operators, so their
    /// failures (mixed Number/Decimal, division by zero, overflow) should
    /// surface with the operator's wording rather than a vaguer restatement.
    fn from(err: OperatorError) -> Self {
        match err {
            OperatorError::TypeError { expected, got } => {
                FunctionError::TypeError { expected, got }
            }
            OperatorError::DivisionByZero => FunctionError::InvalidOperation {
                message: "Division by zero".to_string(),
            },
            other => FunctionError::InvalidOperation {
                message: other.to_string(),
            },
        }
    }
}

// Re-export all public functions for convenience
pub use collection::*;
pub use date::*;
pub use logic::*;
pub use numeric::*;
pub use string::*;

#[cfg(test)]
mod tests {
    use super::*;
    use amoskeag_stdlib_operators::Decimal;
    use std::collections::HashMap;
    use std::str::FromStr;

    fn dec(s: &str) -> Value {
        Value::Decimal(Decimal::from_str(s).unwrap())
    }

    #[test]
    fn test_numeric_kind_join() {
        use NumericKind::{Exact, Float};
        assert_eq!(Float.join(Float), Float);
        assert_eq!(Float.join(Exact), Exact);
        assert_eq!(Exact.join(Float), Exact);
        assert_eq!(Exact.join(Exact), Exact);
    }

    #[test]
    fn test_numeric_kind_wrap() {
        assert_eq!(NumericKind::Float.wrap(1.5).unwrap(), Value::Number(1.5));
        assert!(matches!(
            NumericKind::Float.wrap(f64::NAN).unwrap(),
            Value::Number(n) if n.is_nan()
        ));
        assert_eq!(
            NumericKind::Float.wrap(f64::INFINITY).unwrap(),
            Value::Number(f64::INFINITY)
        );

        // Exact uses the shortest round-trip form
        let wrapped = NumericKind::Exact.wrap(1266.71).unwrap();
        assert_eq!(wrapped, dec("1266.71"));
        assert_eq!(wrapped.to_string(), "1266.71");
        assert_eq!(NumericKind::Exact.wrap(-0.1).unwrap(), dec("-0.1"));

        // Non-finite values cannot become Decimal
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(
                NumericKind::Exact.wrap(v),
                Err(FunctionError::ValueError { .. })
            ));
        }

        // Finite but outside Decimal's range
        assert!(matches!(
            NumericKind::Exact.wrap(1e30),
            Err(FunctionError::ValueError { .. })
        ));
    }

    #[test]
    fn test_numeric_arg() {
        assert_eq!(
            numeric_arg(&Value::Number(2.5)).unwrap(),
            (2.5, NumericKind::Float)
        );
        assert_eq!(
            numeric_arg(&Value::Integer(-3)).unwrap(),
            (-3.0, NumericKind::Float)
        );
        assert_eq!(
            numeric_arg(&dec("2.50")).unwrap(),
            (2.5, NumericKind::Exact)
        );

        for v in [
            Value::String("1".to_string()),
            Value::Boolean(true),
            Value::Nil,
            Value::Array(vec![]),
            Value::Dictionary(HashMap::new()),
            Value::Symbol("s".to_string()),
        ] {
            assert_eq!(
                numeric_arg(&v),
                Err(FunctionError::TypeError {
                    expected: "Number".to_string(),
                    got: v.type_name().to_string(),
                })
            );
        }
    }

    #[test]
    fn test_numeric_value() {
        assert_eq!(numeric_value(&Value::Integer(7)).unwrap(), 7.0);
        assert_eq!(numeric_value(&dec("0.25")).unwrap(), 0.25);
        assert!(matches!(
            numeric_value(&Value::Nil),
            Err(FunctionError::TypeError { .. })
        ));
    }

    #[test]
    fn test_numeric_array() {
        // Empty array is fine
        assert_eq!(
            numeric_array(&Value::Array(vec![])).unwrap(),
            (vec![], NumericKind::Float)
        );

        // Floats and integers stay Float
        assert_eq!(
            numeric_array(&Value::Array(vec![Value::Number(1.5), Value::Integer(2)])).unwrap(),
            (vec![1.5, 2.0], NumericKind::Float)
        );

        // Any Decimal makes the kind Exact
        assert_eq!(
            numeric_array(&Value::Array(vec![Value::Integer(1), dec("2.5")])).unwrap(),
            (vec![1.0, 2.5], NumericKind::Exact)
        );

        // Not an array
        assert_eq!(
            numeric_array(&Value::Number(1.0)),
            Err(FunctionError::TypeError {
                expected: "Array".to_string(),
                got: "Number".to_string(),
            })
        );

        // Non-numeric element is reported in array terms
        assert_eq!(
            numeric_array(&Value::Array(vec![
                Value::Number(1.0),
                Value::String("x".to_string())
            ])),
            Err(FunctionError::TypeError {
                expected: "Array of Numbers".to_string(),
                got: "Array containing String".to_string(),
            })
        );
    }

    #[test]
    fn test_function_error_display() {
        assert_eq!(
            FunctionError::TypeError {
                expected: "Number".to_string(),
                got: "String".to_string(),
            }
            .to_string(),
            "Type error: expected Number, got String"
        );
        assert_eq!(
            FunctionError::ArgumentError {
                message: "bad".to_string()
            }
            .to_string(),
            "Argument error: bad"
        );
        assert_eq!(
            FunctionError::IndexOutOfBounds { index: 5, len: 3 }.to_string(),
            "Index out of bounds: index 5 out of length 3"
        );
        assert_eq!(
            FunctionError::InvalidOperation {
                message: "nope".to_string()
            }
            .to_string(),
            "Invalid operation: nope"
        );
        assert_eq!(
            FunctionError::ValueError {
                message: "oops".to_string()
            }
            .to_string(),
            "Value error: oops"
        );

        // Usable as a std error
        let err: Box<dyn std::error::Error> = Box::new(FunctionError::ValueError {
            message: "x".to_string(),
        });
        assert_eq!(err.to_string(), "Value error: x");
    }

    #[test]
    fn test_from_operator_error() {
        assert_eq!(
            FunctionError::from(OperatorError::TypeError {
                expected: "Number".to_string(),
                got: "Nil".to_string(),
            }),
            FunctionError::TypeError {
                expected: "Number".to_string(),
                got: "Nil".to_string(),
            }
        );
        assert_eq!(
            FunctionError::from(OperatorError::DivisionByZero),
            FunctionError::InvalidOperation {
                message: "Division by zero".to_string(),
            }
        );

        // Other variants carry the operator's own wording
        let mixed = OperatorError::MixedNumericTypes {
            op: "+".to_string(),
        };
        let expected = mixed.to_string();
        assert_eq!(
            FunctionError::from(mixed),
            FunctionError::InvalidOperation { message: expected }
        );
        let invalid = OperatorError::InvalidOperation {
            op: "-".to_string(),
            left: "String".to_string(),
            right: "Number".to_string(),
        };
        let expected = invalid.to_string();
        assert_eq!(
            FunctionError::from(invalid),
            FunctionError::InvalidOperation { message: expected }
        );
    }
}
