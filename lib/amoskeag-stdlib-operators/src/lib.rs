//! Amoskeag Standard Library - Operators
//!
//! This crate implements the core operators for the Amoskeag language,
//! including arithmetic, comparison, and logical operators.

use std::collections::HashMap;

pub use rust_decimal::prelude::ToPrimitive;
pub use rust_decimal::Decimal;

/// The core Value type for Amoskeag
/// Represents all possible values in the language
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Binary floating point (IEEE-754 double). Written `1.5`.
    ///
    /// Fast and suitable for statistical or scientific work, but not exact for
    /// decimal fractions: `0.1 + 0.2` is not `0.3`. Do not use for money.
    Number(f64),

    /// Exact base-10 fixed-point. Written `1.50d`.
    ///
    /// Represents decimal fractions without error, which is what monetary and
    /// other regulated calculations require.
    Decimal(Decimal),

    /// Exact 64-bit signed integer. Produced by `Integer(x)`.
    ///
    /// Promotes cleanly into either `Number` or `Decimal`, so integer literals
    /// can be mixed with both.
    Integer(i64),

    String(String),
    Boolean(bool),
    Nil,
    Array(Vec<Value>),
    Dictionary(HashMap<String, Value>),
    Symbol(String),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{}", n),
            // Decimal's Display preserves scale, so 1.50d prints as "1.50"
            // rather than "1.5". That trailing zero is meaningful for money.
            Value::Decimal(d) => write!(f, "{}", d),
            Value::Integer(i) => write!(f, "{}", i),
            Value::String(s) => write!(f, "{}", s),
            Value::Boolean(b) => write!(f, "{}", b),
            Value::Nil => write!(f, "nil"),
            Value::Array(arr) => {
                write!(f, "[")?;
                for (i, v) in arr.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", v)?;
                }
                write!(f, "]")
            }
            Value::Dictionary(dict) => {
                write!(f, "{{")?;
                for (i, (k, v)) in dict.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "\"{}\": {}", k, v)?;
                }
                write!(f, "}}")
            }
            Value::Symbol(s) => write!(f, ":{}", s),
        }
    }
}

/// Error types for operator operations
#[derive(Debug, Clone, PartialEq)]
pub enum OperatorError {
    TypeError {
        expected: String,
        got: String,
    },
    DivisionByZero,
    InvalidOperation {
        op: String,
        left: String,
        right: String,
    },
    /// Binary floating point and exact decimal were combined in one operation.
    ///
    /// Amoskeag refuses this rather than silently picking a winner: promoting
    /// Decimal to Number discards exactness, and promoting Number to Decimal
    /// implies a precision the binary value never had.
    MixedNumericTypes {
        op: String,
    },
    /// A value could not be represented in the requested numeric type.
    NumericConversion {
        from: String,
        to: String,
        reason: String,
    },
}

impl std::fmt::Display for OperatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OperatorError::TypeError { expected, got } => {
                write!(f, "Type error: expected {}, got {}", expected, got)
            }
            OperatorError::DivisionByZero => {
                write!(f, "Division by zero")
            }
            OperatorError::InvalidOperation { op, left, right } => {
                write!(f, "Invalid operation: {} {} {}", left, op, right)
            }
            OperatorError::MixedNumericTypes { op } => {
                write!(
                    f,
                    "Cannot mix Number and Decimal in '{}': convert explicitly \
                     with Decimal(x) or Number(x)",
                    op
                )
            }
            OperatorError::NumericConversion { from, to, reason } => {
                write!(f, "Cannot convert {} to {}: {}", from, to, reason)
            }
        }
    }
}

impl std::error::Error for OperatorError {}

impl Value {
    /// Get the type name of a value
    pub fn type_name(&self) -> &str {
        match self {
            Value::Number(_) => "Number",
            Value::Decimal(_) => "Decimal",
            Value::Integer(_) => "Integer",
            Value::String(_) => "String",
            Value::Boolean(_) => "Boolean",
            Value::Nil => "Nil",
            Value::Array(_) => "Array",
            Value::Dictionary(_) => "Dictionary",
            Value::Symbol(_) => "Symbol",
        }
    }

    /// True for any of the three numeric variants.
    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            Value::Number(_) | Value::Decimal(_) | Value::Integer(_)
        )
    }

    /// View this value as `f64`, if it is numeric.
    ///
    /// Decimal conversion is lossy by nature; callers that care about exactness
    /// should match on the variant instead. Used by transcendental functions
    /// (`sqrt`, `log`, `irr`) that have no exact decimal algorithm.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Integer(i) => Some(*i as f64),
            Value::Decimal(d) => d.to_f64(),
            _ => None,
        }
    }
}

/// The numeric type two operands agree on, per Amoskeag's promotion lattice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumericPair {
    /// Both operands are exact integers.
    Integers(i64, i64),
    /// At least one operand is an exact decimal; the other was Integer.
    Decimals(Decimal, Decimal),
    /// At least one operand is binary floating point; the other was Integer.
    Floats(f64, f64),
}

/// Coerce two numeric values to a common representation.
///
/// The promotion lattice is:
///
/// - `Integer op Integer` stays exact as `Integer`
/// - `Integer op Decimal` promotes to `Decimal` (exact, always representable)
/// - `Integer op Number`  promotes to `Number`  (standard widening)
/// - `Decimal op Decimal` stays `Decimal`
/// - `Number  op Number`  stays `Number`
/// - `Decimal op Number`  is an error
///
/// The last rule is deliberate. Silently promoting `Decimal` to `Number` throws
/// away the exactness the program asked for, and silently promoting `Number` to
/// `Decimal` claims a precision the binary value never had. Requiring an
/// explicit `Decimal(x)` or `Number(x)` keeps the intent in the source.
///
/// # Errors
///
/// Returns `MixedNumericTypes` if one side is `Decimal` and the other `Number`,
/// `NumericConversion` if an `Integer` is too large to represent exactly as
/// `Decimal`, and `TypeError` if either operand is not numeric.
pub fn coerce_numeric(left: &Value, right: &Value, op: &str) -> Result<NumericPair, OperatorError> {
    use Value::{Decimal as D, Integer as I, Number as N};

    match (left, right) {
        (I(l), I(r)) => Ok(NumericPair::Integers(*l, *r)),
        (N(l), N(r)) => Ok(NumericPair::Floats(*l, *r)),
        (D(l), D(r)) => Ok(NumericPair::Decimals(*l, *r)),

        (I(l), N(r)) => Ok(NumericPair::Floats(*l as f64, *r)),
        (N(l), I(r)) => Ok(NumericPair::Floats(*l, *r as f64)),

        // i64 always fits in Decimal's 96-bit mantissa, so this cannot fail.
        (I(l), D(r)) => Ok(NumericPair::Decimals(Decimal::from(*l), *r)),
        (D(l), I(r)) => Ok(NumericPair::Decimals(*l, Decimal::from(*r))),

        (D(_), N(_)) | (N(_), D(_)) => Err(OperatorError::MixedNumericTypes { op: op.to_string() }),

        _ => Err(OperatorError::TypeError {
            expected: "Number, Decimal, or Integer".to_string(),
            got: if left.is_numeric() {
                right.type_name().to_string()
            } else {
                left.type_name().to_string()
            },
        }),
    }
}

// Arithmetic Operators

/// Addition operator (+)
pub fn add(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    // String concatenation takes priority over numeric addition.
    match (left, right) {
        (Value::String(l), Value::String(r)) => return Ok(Value::String(format!("{}{}", l, r))),
        (Value::String(l), _) => return Ok(Value::String(format!("{}{}", l, right))),
        _ => {}
    }

    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "+".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "+")? {
        NumericPair::Integers(l, r) => l
            .checked_add(r)
            .map(Value::Integer)
            .ok_or_else(|| integer_overflow("+")),
        NumericPair::Decimals(l, r) => l
            .checked_add(r)
            .map(Value::Decimal)
            .ok_or_else(|| decimal_overflow("+")),
        NumericPair::Floats(l, r) => Ok(Value::Number(l + r)),
    }
}

/// Error for an `i64` arithmetic result that does not fit in 64 bits.
fn integer_overflow(op: &str) -> OperatorError {
    OperatorError::NumericConversion {
        from: "Integer".to_string(),
        to: "Integer".to_string(),
        reason: format!("'{}' overflowed 64-bit integer range", op),
    }
}

/// Error for a `Decimal` arithmetic result that exceeds representable range.
fn decimal_overflow(op: &str) -> OperatorError {
    OperatorError::NumericConversion {
        from: "Decimal".to_string(),
        to: "Decimal".to_string(),
        reason: format!("'{}' overflowed decimal range", op),
    }
}

/// Subtraction operator (-)
pub fn subtract(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "-".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "-")? {
        NumericPair::Integers(l, r) => l
            .checked_sub(r)
            .map(Value::Integer)
            .ok_or_else(|| integer_overflow("-")),
        NumericPair::Decimals(l, r) => l
            .checked_sub(r)
            .map(Value::Decimal)
            .ok_or_else(|| decimal_overflow("-")),
        NumericPair::Floats(l, r) => Ok(Value::Number(l - r)),
    }
}

/// Multiplication operator (*)
pub fn multiply(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "*".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "*")? {
        NumericPair::Integers(l, r) => l
            .checked_mul(r)
            .map(Value::Integer)
            .ok_or_else(|| integer_overflow("*")),
        NumericPair::Decimals(l, r) => l
            .checked_mul(r)
            .map(Value::Decimal)
            .ok_or_else(|| decimal_overflow("*")),
        NumericPair::Floats(l, r) => Ok(Value::Number(l * r)),
    }
}

/// Division operator (/)
pub fn divide(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "/".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "/")? {
        // Integer division promotes to Number rather than truncating: in a
        // rules language `1 / 2` yielding 0 would be a trap. Use Integer(a / b)
        // when truncation is what you want.
        NumericPair::Integers(l, r) => {
            if r == 0 {
                Err(OperatorError::DivisionByZero)
            } else {
                Ok(Value::Number(l as f64 / r as f64))
            }
        }
        NumericPair::Decimals(l, r) => {
            if r.is_zero() {
                Err(OperatorError::DivisionByZero)
            } else {
                l.checked_div(r)
                    .map(Value::Decimal)
                    .ok_or_else(|| decimal_overflow("/"))
            }
        }
        NumericPair::Floats(l, r) => {
            if r == 0.0 {
                Err(OperatorError::DivisionByZero)
            } else {
                Ok(Value::Number(l / r))
            }
        }
    }
}

/// Exponentiation operator (^)
pub fn power(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "^".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "^")? {
        // Integer powers stay exact when they fit; otherwise widen to Number
        // rather than failing, matching the previous f64 behavior.
        NumericPair::Integers(l, r) => match u32::try_from(r).ok().and_then(|e| l.checked_pow(e)) {
            Some(v) => Ok(Value::Integer(v)),
            None => Ok(Value::Number((l as f64).powf(r as f64))),
        },
        // Decimal exponentiation is exact only for whole-number exponents.
        // A fractional exponent has no exact base-10 result, so refuse rather
        // than silently returning an approximation typed as Decimal.
        NumericPair::Decimals(l, r) => {
            if !r.fract().is_zero() {
                return Err(OperatorError::NumericConversion {
                    from: "Decimal".to_string(),
                    to: "Decimal".to_string(),
                    reason: "fractional exponents have no exact decimal result; \
                             convert with Number(x) to use floating point"
                        .to_string(),
                });
            }
            let exp = r.to_i64().ok_or_else(|| decimal_overflow("^"))?;
            decimal_powi(l, exp).ok_or_else(|| decimal_overflow("^"))
        }
        NumericPair::Floats(l, r) => Ok(Value::Number(l.powf(r))),
    }
}

/// Raise a `Decimal` to an integer power by exact repeated multiplication.
///
/// Returns `None` on overflow. Negative exponents invert, which can still be
/// exact (`2^-1 == 0.5`) but is not guaranteed to be (`3^-1`).
fn decimal_powi(base: Decimal, exp: i64) -> Option<Value> {
    if exp == 0 {
        return Some(Value::Decimal(Decimal::ONE));
    }

    // Exponentiation by squaring, so the loop is O(log n) rather than O(n).
    // A caller passing 2^9000000000 must not be able to hang the evaluator.
    let mut acc = Decimal::ONE;
    let mut factor = base;
    let mut n = exp.unsigned_abs();

    while n > 0 {
        if n & 1 == 1 {
            acc = acc.checked_mul(factor)?;
        }
        n >>= 1;
        if n > 0 {
            factor = factor.checked_mul(factor)?;
        }
    }

    if exp < 0 {
        Decimal::ONE.checked_div(acc).map(Value::Decimal)
    } else {
        Some(Value::Decimal(acc))
    }
}

/// Modulo operator (%)
pub fn modulo(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    if !left.is_numeric() || !right.is_numeric() {
        return Err(OperatorError::InvalidOperation {
            op: "%".to_string(),
            left: left.type_name().to_string(),
            right: right.type_name().to_string(),
        });
    }

    match coerce_numeric(left, right, "%")? {
        NumericPair::Integers(l, r) => {
            if r == 0 {
                Err(OperatorError::DivisionByZero)
            } else {
                // checked_rem also guards i64::MIN % -1, which overflows.
                l.checked_rem(r)
                    .map(Value::Integer)
                    .ok_or_else(|| integer_overflow("%"))
            }
        }
        NumericPair::Decimals(l, r) => {
            if r.is_zero() {
                Err(OperatorError::DivisionByZero)
            } else {
                l.checked_rem(r)
                    .map(Value::Decimal)
                    .ok_or_else(|| decimal_overflow("%"))
            }
        }
        NumericPair::Floats(l, r) => {
            if r == 0.0 {
                Err(OperatorError::DivisionByZero)
            } else {
                Ok(Value::Number(l % r))
            }
        }
    }
}

// Comparison Operators

/// Equality operator (==)
///
/// Numeric values compare by mathematical value across all three numeric
/// variants, so `1 == 1.0` and `1 == 1.00d` are both true. Without this, the
/// derived `PartialEq` would make `Integer(1)` and `Decimal(1)` unequal, which
/// is a trap for anyone writing `if count == 1`.
///
/// Unlike arithmetic, comparing `Decimal` with `Number` is allowed: reading a
/// value loses nothing, whereas combining them would.
pub fn equal(left: &Value, right: &Value) -> Value {
    if left.is_numeric() && right.is_numeric() {
        return Value::Boolean(numeric_cmp(left, right) == Some(std::cmp::Ordering::Equal));
    }
    Value::Boolean(left == right)
}

/// Inequality operator (!=)
pub fn not_equal(left: &Value, right: &Value) -> Value {
    match equal(left, right) {
        Value::Boolean(b) => Value::Boolean(!b),
        other => other,
    }
}

/// Compare two numeric values by mathematical value.
///
/// Returns `None` only when a comparison is not meaningful, which for floats
/// means NaN was involved.
fn numeric_cmp(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    use Value::{Decimal as D, Integer as I, Number as N};

    match (left, right) {
        (I(l), I(r)) => Some(l.cmp(r)),
        (D(l), D(r)) => Some(l.cmp(r)),
        (N(l), N(r)) => l.partial_cmp(r),

        (I(l), D(r)) => Decimal::from(*l).partial_cmp(r),
        (D(l), I(r)) => l.partial_cmp(&Decimal::from(*r)),

        (I(l), N(r)) => (*l as f64).partial_cmp(r),
        (N(l), I(r)) => l.partial_cmp(&(*r as f64)),

        // Comparing across representations converts the decimal to f64. This
        // is lossy in principle, but comparison cannot corrupt a stored value
        // the way mixed arithmetic can, so it is permitted.
        (D(l), N(r)) => l.to_f64().and_then(|l| l.partial_cmp(r)),
        (N(l), D(r)) => r.to_f64().and_then(|r| l.partial_cmp(&r)),

        _ => None,
    }
}

/// Less than operator (<)
pub fn less_than(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    ordering_op(left, right, "<", |o| o == std::cmp::Ordering::Less)
}

/// Greater than operator (>)
pub fn greater_than(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    ordering_op(left, right, ">", |o| o == std::cmp::Ordering::Greater)
}

/// Less than or equal operator (<=)
pub fn less_than_or_equal(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    ordering_op(left, right, "<=", |o| o != std::cmp::Ordering::Greater)
}

/// Greater than or equal operator (>=)
pub fn greater_than_or_equal(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    ordering_op(left, right, ">=", |o| o != std::cmp::Ordering::Less)
}

/// Shared implementation for `<`, `>`, `<=`, `>=`.
///
/// Numbers compare across all three numeric variants; strings compare
/// lexicographically. An unorderable pair (NaN) is false rather than an error,
/// matching IEEE-754 semantics.
fn ordering_op(
    left: &Value,
    right: &Value,
    op: &str,
    accept: fn(std::cmp::Ordering) -> bool,
) -> Result<Value, OperatorError> {
    if left.is_numeric() && right.is_numeric() {
        return Ok(Value::Boolean(numeric_cmp(left, right).is_some_and(accept)));
    }

    if let (Value::String(l), Value::String(r)) = (left, right) {
        return Ok(Value::Boolean(accept(l.cmp(r))));
    }

    Err(OperatorError::InvalidOperation {
        op: op.to_string(),
        left: left.type_name().to_string(),
        right: right.type_name().to_string(),
    })
}

// Logical Operators

/// Logical AND operator
pub fn logical_and(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    let left_bool = to_boolean(left);
    let right_bool = to_boolean(right);
    Ok(Value::Boolean(left_bool && right_bool))
}

/// Logical OR operator
pub fn logical_or(left: &Value, right: &Value) -> Result<Value, OperatorError> {
    let left_bool = to_boolean(left);
    let right_bool = to_boolean(right);
    Ok(Value::Boolean(left_bool || right_bool))
}

/// Logical NOT operator
pub fn logical_not(value: &Value) -> Value {
    Value::Boolean(!to_boolean(value))
}

/// Convert a value to boolean for logical operations
/// Following common truthiness rules: nil and false are false, everything else is true
fn to_boolean(value: &Value) -> bool {
    match value {
        Value::Boolean(b) => *b,
        Value::Nil => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Arithmetic operator tests
    #[test]
    fn test_add_numbers() {
        let result = add(&Value::Number(2.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(5.0));
    }

    #[test]
    fn test_add_strings() {
        let result = add(
            &Value::String("hello".to_string()),
            &Value::String(" world".to_string()),
        )
        .unwrap();
        assert_eq!(result, Value::String("hello world".to_string()));
    }

    #[test]
    fn test_subtract() {
        let result = subtract(&Value::Number(5.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(2.0));
    }

    #[test]
    fn test_multiply() {
        let result = multiply(&Value::Number(4.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(12.0));
    }

    #[test]
    fn test_divide() {
        let result = divide(&Value::Number(10.0), &Value::Number(2.0)).unwrap();
        assert_eq!(result, Value::Number(5.0));
    }

    #[test]
    fn test_divide_by_zero() {
        let result = divide(&Value::Number(10.0), &Value::Number(0.0));
        assert!(matches!(result, Err(OperatorError::DivisionByZero)));
    }

    #[test]
    fn test_modulo() {
        let result = modulo(&Value::Number(10.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(1.0));
    }

    // Comparison operator tests
    #[test]
    fn test_equal() {
        assert_eq!(
            equal(&Value::Number(5.0), &Value::Number(5.0)),
            Value::Boolean(true)
        );
        assert_eq!(
            equal(&Value::Number(5.0), &Value::Number(3.0)),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_not_equal() {
        assert_eq!(
            not_equal(&Value::Number(5.0), &Value::Number(3.0)),
            Value::Boolean(true)
        );
        assert_eq!(
            not_equal(&Value::Number(5.0), &Value::Number(5.0)),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_less_than() {
        assert_eq!(
            less_than(&Value::Number(3.0), &Value::Number(5.0)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&Value::Number(5.0), &Value::Number(3.0)).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_greater_than() {
        assert_eq!(
            greater_than(&Value::Number(5.0), &Value::Number(3.0)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than(&Value::Number(3.0), &Value::Number(5.0)).unwrap(),
            Value::Boolean(false)
        );
    }

    // Logical operator tests
    #[test]
    fn test_logical_and() {
        assert_eq!(
            logical_and(&Value::Boolean(true), &Value::Boolean(true)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            logical_and(&Value::Boolean(true), &Value::Boolean(false)).unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            logical_and(&Value::Boolean(false), &Value::Boolean(false)).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_logical_or() {
        assert_eq!(
            logical_or(&Value::Boolean(true), &Value::Boolean(false)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            logical_or(&Value::Boolean(false), &Value::Boolean(false)).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_logical_not() {
        assert_eq!(logical_not(&Value::Boolean(true)), Value::Boolean(false));
        assert_eq!(logical_not(&Value::Boolean(false)), Value::Boolean(true));
        assert_eq!(logical_not(&Value::Nil), Value::Boolean(true));
    }

    #[test]
    fn test_to_boolean() {
        assert!(to_boolean(&Value::Boolean(true)));
        assert!(!to_boolean(&Value::Boolean(false)));
        assert!(!to_boolean(&Value::Nil));
        assert!(to_boolean(&Value::Number(0.0)));
        assert!(to_boolean(&Value::String("".to_string())));
    }

    // Additional edge case tests
    #[test]
    fn test_add_type_error() {
        let result = add(&Value::Number(5.0), &Value::String("hello".to_string()));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_subtract_type_error() {
        let result = subtract(&Value::String("hello".to_string()), &Value::Number(5.0));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_multiply_type_error() {
        let result = multiply(&Value::Boolean(true), &Value::Number(5.0));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_divide_type_error() {
        let result = divide(&Value::Number(10.0), &Value::String("2".to_string()));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_modulo_by_zero() {
        let result = modulo(&Value::Number(10.0), &Value::Number(0.0));
        assert!(matches!(result, Err(OperatorError::DivisionByZero)));
    }

    #[test]
    fn test_negative_numbers() {
        let result = add(&Value::Number(-5.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(-2.0));

        let result = multiply(&Value::Number(-2.0), &Value::Number(-3.0)).unwrap();
        assert_eq!(result, Value::Number(6.0));
    }

    #[test]
    fn test_floating_point_operations() {
        let result = divide(&Value::Number(7.0), &Value::Number(2.0)).unwrap();
        assert_eq!(result, Value::Number(3.5));

        let result = add(&Value::Number(0.1), &Value::Number(0.2)).unwrap();
        assert_eq!(result, Value::Number(0.30000000000000004));
    }

    #[test]
    fn test_equal_different_types() {
        assert_eq!(
            equal(&Value::Number(5.0), &Value::String("5".to_string())),
            Value::Boolean(false)
        );

        assert_eq!(
            equal(&Value::Boolean(true), &Value::Number(1.0)),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_equal_arrays() {
        let arr1 = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        let arr2 = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        let arr3 = Value::Array(vec![Value::Number(1.0), Value::Number(3.0)]);

        assert_eq!(equal(&arr1, &arr2), Value::Boolean(true));
        assert_eq!(equal(&arr1, &arr3), Value::Boolean(false));
    }

    #[test]
    fn test_equal_nil() {
        assert_eq!(equal(&Value::Nil, &Value::Nil), Value::Boolean(true));
        assert_eq!(
            equal(&Value::Nil, &Value::Number(0.0)),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_comparison_operators_comprehensive() {
        let test_cases = vec![
            (
                less_than_or_equal(&Value::Number(5.0), &Value::Number(5.0)),
                Ok(Value::Boolean(true)),
            ),
            (
                less_than_or_equal(&Value::Number(3.0), &Value::Number(5.0)),
                Ok(Value::Boolean(true)),
            ),
            (
                less_than_or_equal(&Value::Number(7.0), &Value::Number(5.0)),
                Ok(Value::Boolean(false)),
            ),
            (
                greater_than_or_equal(&Value::Number(5.0), &Value::Number(5.0)),
                Ok(Value::Boolean(true)),
            ),
            (
                greater_than_or_equal(&Value::Number(7.0), &Value::Number(5.0)),
                Ok(Value::Boolean(true)),
            ),
            (
                greater_than_or_equal(&Value::Number(3.0), &Value::Number(5.0)),
                Ok(Value::Boolean(false)),
            ),
        ];

        for (result, expected) in test_cases {
            assert_eq!(result, expected);
        }
    }

    #[test]
    fn test_comparison_type_errors() {
        let result = less_than(&Value::String("a".to_string()), &Value::Number(5.0));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));

        let result = greater_than(&Value::Number(5.0), &Value::Boolean(true));
        assert!(matches!(
            result,
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    #[test]
    fn test_logical_operators_with_coercion() {
        // Logical operators perform automatic type coercion
        let result = logical_and(&Value::Number(5.0), &Value::Boolean(true)).unwrap();
        assert_eq!(result, Value::Boolean(true)); // Numbers are truthy

        let result =
            logical_or(&Value::Boolean(false), &Value::String("hello".to_string())).unwrap();
        assert_eq!(result, Value::Boolean(true)); // Non-empty strings are truthy

        let result = logical_and(&Value::Nil, &Value::Boolean(true)).unwrap();
        assert_eq!(result, Value::Boolean(false)); // Nil is falsy
    }

    #[test]
    fn test_value_type_names() {
        assert_eq!(Value::Number(5.0).type_name(), "Number");
        assert_eq!(Value::String("hello".to_string()).type_name(), "String");
        assert_eq!(Value::Boolean(true).type_name(), "Boolean");
        assert_eq!(Value::Nil.type_name(), "Nil");
        assert_eq!(Value::Array(vec![]).type_name(), "Array");
        assert_eq!(Value::Dictionary(HashMap::new()).type_name(), "Dictionary");
        assert_eq!(Value::Symbol("test".to_string()).type_name(), "Symbol");
    }

    #[test]
    fn test_string_concatenation() {
        let result = add(
            &Value::String("".to_string()),
            &Value::String("hello".to_string()),
        )
        .unwrap();
        assert_eq!(result, Value::String("hello".to_string()));

        let result = add(
            &Value::String("hello".to_string()),
            &Value::String("".to_string()),
        )
        .unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_modulo_negative_numbers() {
        let result = modulo(&Value::Number(-10.0), &Value::Number(3.0)).unwrap();
        assert_eq!(result, Value::Number(-1.0));

        let result = modulo(&Value::Number(10.0), &Value::Number(-3.0)).unwrap();
        assert_eq!(result, Value::Number(1.0));
    }

    #[test]
    fn test_operator_error_display() {
        let err = OperatorError::DivisionByZero;
        assert_eq!(format!("{}", err), "Division by zero");

        let err = OperatorError::TypeError {
            expected: "Number".to_string(),
            got: "String".to_string(),
        };
        assert_eq!(
            format!("{}", err),
            "Type error: expected Number, got String"
        );

        let err = OperatorError::InvalidOperation {
            op: "+".to_string(),
            left: "Number".to_string(),
            right: "String".to_string(),
        };
        assert_eq!(format!("{}", err), "Invalid operation: Number + String");
    }
}
