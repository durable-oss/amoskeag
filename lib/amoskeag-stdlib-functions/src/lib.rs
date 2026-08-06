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
