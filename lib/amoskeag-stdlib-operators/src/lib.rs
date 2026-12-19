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
            // A negative power inverts the base, so zero must be caught here:
            // otherwise the inner 1 / 0 surfaces as a range overflow.
            if exp < 0 && l.is_zero() {
                return Err(OperatorError::DivisionByZero);
            }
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
///
/// The same rule applies inside arrays and dictionaries, so `[1] == [1.0]`
/// agrees with `1 == 1.0`.
pub fn equal(left: &Value, right: &Value) -> Value {
    Value::Boolean(values_equal(left, right))
}

/// Structural equality with numeric promotion at every level.
fn values_equal(left: &Value, right: &Value) -> bool {
    if left.is_numeric() && right.is_numeric() {
        return numeric_cmp(left, right) == Some(std::cmp::Ordering::Equal);
    }
    match (left, right) {
        (Value::Array(l), Value::Array(r)) => {
            l.len() == r.len() && l.iter().zip(r).all(|(a, b)| values_equal(a, b))
        }
        (Value::Dictionary(l), Value::Dictionary(r)) => {
            l.len() == r.len()
                && l.iter()
                    .all(|(k, v)| r.get(k).is_some_and(|other| values_equal(v, other)))
        }
        _ => left == right,
    }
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

    // ---- Helpers for the expanded suite ----

    fn int(i: i64) -> Value {
        Value::Integer(i)
    }

    fn num(n: f64) -> Value {
        Value::Number(n)
    }

    fn dec(s: &str) -> Value {
        Value::Decimal(s.parse::<Decimal>().unwrap())
    }

    fn string(s: &str) -> Value {
        Value::String(s.to_string())
    }

    fn non_numeric_values() -> Vec<Value> {
        vec![
            string("x"),
            Value::Boolean(true),
            Value::Nil,
            Value::Array(vec![int(1)]),
            Value::Dictionary(HashMap::new()),
            Value::Symbol("sym".to_string()),
        ]
    }

    fn is_overflow(result: &Result<Value, OperatorError>) -> bool {
        matches!(result, Err(OperatorError::NumericConversion { .. }))
    }

    // ---- Display ----

    #[test]
    fn test_display_scalars() {
        assert_eq!(num(1.5).to_string(), "1.5");
        assert_eq!(dec("1.50").to_string(), "1.50");
        assert_eq!(int(-42).to_string(), "-42");
        assert_eq!(string("hi").to_string(), "hi");
        assert_eq!(Value::Boolean(false).to_string(), "false");
        assert_eq!(Value::Nil.to_string(), "nil");
        assert_eq!(Value::Symbol("ok".to_string()).to_string(), ":ok");
    }

    #[test]
    fn test_display_array() {
        assert_eq!(Value::Array(vec![]).to_string(), "[]");
        let arr = Value::Array(vec![int(1), string("a"), Value::Nil]);
        assert_eq!(arr.to_string(), "[1, a, nil]");
        let nested = Value::Array(vec![Value::Array(vec![int(1), int(2)])]);
        assert_eq!(nested.to_string(), "[[1, 2]]");
    }

    #[test]
    fn test_display_dictionary() {
        assert_eq!(Value::Dictionary(HashMap::new()).to_string(), "{}");

        let mut one = HashMap::new();
        one.insert("a".to_string(), int(1));
        assert_eq!(Value::Dictionary(one).to_string(), "{\"a\": 1}");

        let mut two = HashMap::new();
        two.insert("a".to_string(), int(1));
        two.insert("b".to_string(), int(2));
        let shown = Value::Dictionary(two).to_string();
        // HashMap order is unspecified, so accept either.
        assert!(shown == "{\"a\": 1, \"b\": 2}" || shown == "{\"b\": 2, \"a\": 1}");
    }

    #[test]
    fn test_operator_error_display_numeric_variants() {
        let err = OperatorError::MixedNumericTypes {
            op: "+".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "Cannot mix Number and Decimal in '+': convert explicitly with Decimal(x) or Number(x)"
        );

        let err = OperatorError::NumericConversion {
            from: "Decimal".to_string(),
            to: "Integer".to_string(),
            reason: "too large".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "Cannot convert Decimal to Integer: too large"
        );

        let boxed: Box<dyn std::error::Error> = Box::new(OperatorError::DivisionByZero);
        assert_eq!(boxed.to_string(), "Division by zero");
    }

    // ---- Value helpers ----

    #[test]
    fn test_type_name_numeric_variants() {
        assert_eq!(dec("1").type_name(), "Decimal");
        assert_eq!(int(1).type_name(), "Integer");
        assert_eq!(Value::Symbol("s".to_string()).type_name(), "Symbol");
        assert_eq!(Value::Dictionary(HashMap::new()).type_name(), "Dictionary");
    }

    #[test]
    fn test_is_numeric() {
        assert!(int(1).is_numeric());
        assert!(num(1.0).is_numeric());
        assert!(dec("1").is_numeric());
        for v in non_numeric_values() {
            assert!(!v.is_numeric(), "{:?} should not be numeric", v);
        }
    }

    #[test]
    fn test_as_f64() {
        assert_eq!(num(2.5).as_f64(), Some(2.5));
        assert_eq!(int(3).as_f64(), Some(3.0));
        assert_eq!(dec("1.25").as_f64(), Some(1.25));
        for v in non_numeric_values() {
            assert_eq!(v.as_f64(), None);
        }
    }

    // ---- coerce_numeric ----

    #[test]
    fn test_coerce_numeric_lattice() {
        assert_eq!(
            coerce_numeric(&int(1), &int(2), "+").unwrap(),
            NumericPair::Integers(1, 2)
        );
        assert_eq!(
            coerce_numeric(&num(1.0), &num(2.0), "+").unwrap(),
            NumericPair::Floats(1.0, 2.0)
        );
        assert_eq!(
            coerce_numeric(&int(1), &num(2.5), "+").unwrap(),
            NumericPair::Floats(1.0, 2.5)
        );
        assert_eq!(
            coerce_numeric(&num(2.5), &int(1), "+").unwrap(),
            NumericPair::Floats(2.5, 1.0)
        );
        assert_eq!(
            coerce_numeric(&dec("1.5"), &dec("2"), "+").unwrap(),
            NumericPair::Decimals(Decimal::new(15, 1), Decimal::from(2))
        );
        assert_eq!(
            coerce_numeric(&int(3), &dec("1.5"), "+").unwrap(),
            NumericPair::Decimals(Decimal::from(3), Decimal::new(15, 1))
        );
        assert_eq!(
            coerce_numeric(&dec("1.5"), &int(3), "+").unwrap(),
            NumericPair::Decimals(Decimal::new(15, 1), Decimal::from(3))
        );
    }

    #[test]
    fn test_coerce_numeric_integer_extremes_to_decimal() {
        assert_eq!(
            coerce_numeric(&int(i64::MAX), &dec("0"), "+").unwrap(),
            NumericPair::Decimals(Decimal::from(i64::MAX), Decimal::ZERO)
        );
        assert_eq!(
            coerce_numeric(&dec("0"), &int(i64::MIN), "+").unwrap(),
            NumericPair::Decimals(Decimal::ZERO, Decimal::from(i64::MIN))
        );
    }

    #[test]
    fn test_coerce_numeric_mixed_decimal_number() {
        assert_eq!(
            coerce_numeric(&dec("1"), &num(1.0), "*"),
            Err(OperatorError::MixedNumericTypes {
                op: "*".to_string()
            })
        );
        assert_eq!(
            coerce_numeric(&num(1.0), &dec("1"), "-"),
            Err(OperatorError::MixedNumericTypes {
                op: "-".to_string()
            })
        );
    }

    #[test]
    fn test_coerce_numeric_type_error_reports_offending_side() {
        // Left numeric, right not: the right type is reported.
        assert_eq!(
            coerce_numeric(&int(1), &string("x"), "+"),
            Err(OperatorError::TypeError {
                expected: "Number, Decimal, or Integer".to_string(),
                got: "String".to_string(),
            })
        );
        // Left not numeric: the left type is reported.
        assert_eq!(
            coerce_numeric(&Value::Nil, &int(1), "+"),
            Err(OperatorError::TypeError {
                expected: "Number, Decimal, or Integer".to_string(),
                got: "Nil".to_string(),
            })
        );
        assert_eq!(
            coerce_numeric(&Value::Boolean(true), &Value::Nil, "+"),
            Err(OperatorError::TypeError {
                expected: "Number, Decimal, or Integer".to_string(),
                got: "Boolean".to_string(),
            })
        );
    }

    // ---- add ----

    #[test]
    fn test_add_integers() {
        assert_eq!(add(&int(2), &int(3)).unwrap(), int(5));
        assert_eq!(add(&int(-2), &int(-3)).unwrap(), int(-5));
    }

    #[test]
    fn test_add_decimals_exact() {
        assert_eq!(add(&dec("0.1"), &dec("0.2")).unwrap(), dec("0.3"));
        assert_eq!(add(&dec("1.50"), &dec("1.25")).unwrap().to_string(), "2.75");
    }

    #[test]
    fn test_add_mixed_promotions() {
        assert_eq!(add(&int(1), &num(0.5)).unwrap(), num(1.5));
        assert_eq!(add(&num(0.5), &int(1)).unwrap(), num(1.5));
        assert_eq!(add(&int(1), &dec("0.5")).unwrap(), dec("1.5"));
        assert_eq!(add(&dec("0.5"), &int(1)).unwrap(), dec("1.5"));
    }

    #[test]
    fn test_add_decimal_number_rejected() {
        assert_eq!(
            add(&dec("1"), &num(1.0)),
            Err(OperatorError::MixedNumericTypes {
                op: "+".to_string()
            })
        );
        assert_eq!(
            add(&num(1.0), &dec("1")),
            Err(OperatorError::MixedNumericTypes {
                op: "+".to_string()
            })
        );
    }

    #[test]
    fn test_add_integer_overflow() {
        let result = add(&int(i64::MAX), &int(1));
        assert!(is_overflow(&result));
        if let Err(OperatorError::NumericConversion { from, to, reason }) = result {
            assert_eq!(from, "Integer");
            assert_eq!(to, "Integer");
            assert!(reason.contains("'+'"));
        }
        assert!(is_overflow(&add(&int(i64::MIN), &int(-1))));
    }

    #[test]
    fn test_add_decimal_overflow() {
        let result = add(&Value::Decimal(Decimal::MAX), &Value::Decimal(Decimal::MAX));
        assert!(is_overflow(&result));
        if let Err(OperatorError::NumericConversion { from, reason, .. }) = result {
            assert_eq!(from, "Decimal");
            assert!(reason.contains("decimal range"));
        }
    }

    #[test]
    fn test_add_float_overflow_is_infinite() {
        assert_eq!(
            add(&num(f64::MAX), &num(f64::MAX)).unwrap(),
            num(f64::INFINITY)
        );
    }

    #[test]
    fn test_add_string_with_non_string_right() {
        assert_eq!(add(&string("n="), &int(5)).unwrap(), string("n=5"));
        assert_eq!(add(&string("n="), &num(1.5)).unwrap(), string("n=1.5"));
        assert_eq!(add(&string("d="), &dec("1.50")).unwrap(), string("d=1.50"));
        assert_eq!(add(&string("x"), &Value::Nil).unwrap(), string("xnil"));
        assert_eq!(
            add(&string("b"), &Value::Boolean(true)).unwrap(),
            string("btrue")
        );
        assert_eq!(
            add(&string("a"), &Value::Array(vec![int(1), int(2)])).unwrap(),
            string("a[1, 2]")
        );
        assert_eq!(
            add(&string("s"), &Value::Symbol("ok".to_string())).unwrap(),
            string("s:ok")
        );
    }

    #[test]
    fn test_add_non_string_left_with_string_right_is_error() {
        assert_eq!(
            add(&int(1), &string("x")),
            Err(OperatorError::InvalidOperation {
                op: "+".to_string(),
                left: "Integer".to_string(),
                right: "String".to_string(),
            })
        );
    }

    #[test]
    fn test_add_invalid_operand_types() {
        for v in non_numeric_values() {
            if matches!(v, Value::String(_)) {
                continue;
            }
            let result = add(&v, &int(1));
            assert!(
                matches!(result, Err(OperatorError::InvalidOperation { ref op, .. }) if op == "+"),
                "add({:?}, 1) should be InvalidOperation, got {:?}",
                v,
                result
            );
            let result = add(&int(1), &v);
            assert!(matches!(
                result,
                Err(OperatorError::InvalidOperation { .. })
            ));
        }
        assert_eq!(
            add(&Value::Array(vec![]), &Value::Array(vec![])),
            Err(OperatorError::InvalidOperation {
                op: "+".to_string(),
                left: "Array".to_string(),
                right: "Array".to_string(),
            })
        );
    }

    // ---- subtract ----

    #[test]
    fn test_subtract_all_numeric_kinds() {
        assert_eq!(subtract(&int(5), &int(7)).unwrap(), int(-2));
        assert_eq!(subtract(&dec("1.00"), &dec("0.01")).unwrap(), dec("0.99"));
        assert_eq!(subtract(&int(2), &num(0.5)).unwrap(), num(1.5));
        assert_eq!(subtract(&num(2.5), &int(1)).unwrap(), num(1.5));
        assert_eq!(subtract(&int(2), &dec("0.5")).unwrap(), dec("1.5"));
        assert_eq!(subtract(&dec("2.5"), &int(1)).unwrap(), dec("1.5"));
    }

    #[test]
    fn test_subtract_errors() {
        assert_eq!(
            subtract(&dec("1"), &num(1.0)),
            Err(OperatorError::MixedNumericTypes {
                op: "-".to_string()
            })
        );
        assert!(is_overflow(&subtract(&int(i64::MIN), &int(1))));
        assert!(is_overflow(&subtract(
            &Value::Decimal(Decimal::MIN),
            &Value::Decimal(Decimal::MAX)
        )));
        assert_eq!(
            subtract(&string("a"), &string("b")),
            Err(OperatorError::InvalidOperation {
                op: "-".to_string(),
                left: "String".to_string(),
                right: "String".to_string(),
            })
        );
        for v in non_numeric_values() {
            assert!(matches!(
                subtract(&int(1), &v),
                Err(OperatorError::InvalidOperation { .. })
            ));
        }
    }

    // ---- multiply ----

    #[test]
    fn test_multiply_all_numeric_kinds() {
        assert_eq!(multiply(&int(6), &int(-7)).unwrap(), int(-42));
        assert_eq!(multiply(&dec("1.1"), &dec("1.1")).unwrap(), dec("1.21"));
        assert_eq!(multiply(&int(2), &num(1.5)).unwrap(), num(3.0));
        assert_eq!(multiply(&num(1.5), &int(2)).unwrap(), num(3.0));
        assert_eq!(multiply(&int(3), &dec("0.25")).unwrap(), dec("0.75"));
        assert_eq!(multiply(&dec("0.25"), &int(3)).unwrap(), dec("0.75"));
        assert_eq!(multiply(&int(0), &int(i64::MAX)).unwrap(), int(0));
    }

    #[test]
    fn test_multiply_errors() {
        assert_eq!(
            multiply(&num(2.0), &dec("2")),
            Err(OperatorError::MixedNumericTypes {
                op: "*".to_string()
            })
        );
        assert!(is_overflow(&multiply(&int(i64::MAX), &int(2))));
        assert!(is_overflow(&multiply(&int(i64::MIN), &int(-1))));
        assert!(is_overflow(&multiply(
            &Value::Decimal(Decimal::MAX),
            &dec("2")
        )));
        assert_eq!(
            multiply(&string("ab"), &int(3)),
            Err(OperatorError::InvalidOperation {
                op: "*".to_string(),
                left: "String".to_string(),
                right: "Integer".to_string(),
            })
        );
    }

    // ---- divide ----

    #[test]
    fn test_divide_integers_promote_to_number() {
        assert_eq!(divide(&int(1), &int(2)).unwrap(), num(0.5));
        assert_eq!(divide(&int(6), &int(3)).unwrap(), num(2.0));
        assert_eq!(divide(&int(-7), &int(2)).unwrap(), num(-3.5));
    }

    #[test]
    fn test_divide_decimals_and_promotions() {
        assert_eq!(divide(&dec("1"), &dec("4")).unwrap(), dec("0.25"));
        assert_eq!(divide(&int(1), &dec("4")).unwrap(), dec("0.25"));
        assert_eq!(divide(&dec("1"), &int(4)).unwrap(), dec("0.25"));
        assert_eq!(divide(&int(3), &num(2.0)).unwrap(), num(1.5));
        assert_eq!(divide(&num(3.0), &int(2)).unwrap(), num(1.5));
    }

    #[test]
    fn test_divide_by_zero_every_kind() {
        let zeros = [int(0), num(0.0), num(-0.0), dec("0"), dec("0.00")];
        let nums = [int(1), num(1.0), dec("1")];
        for n in &nums {
            for z in &zeros {
                let result = divide(n, z);
                if let Err(OperatorError::MixedNumericTypes { .. }) = result {
                    continue;
                }
                assert_eq!(
                    result,
                    Err(OperatorError::DivisionByZero),
                    "{:?} / {:?}",
                    n,
                    z
                );
            }
        }
    }

    #[test]
    fn test_divide_errors() {
        assert_eq!(
            divide(&dec("1"), &num(2.0)),
            Err(OperatorError::MixedNumericTypes {
                op: "/".to_string()
            })
        );
        assert!(is_overflow(&divide(
            &Value::Decimal(Decimal::MAX),
            &dec("0.1")
        )));
        assert!(matches!(
            divide(&Value::Nil, &int(1)),
            Err(OperatorError::InvalidOperation { ref op, .. }) if op == "/"
        ));
    }

    // ---- power ----

    #[test]
    fn test_power_integers_exact() {
        assert_eq!(power(&int(2), &int(10)).unwrap(), int(1024));
        assert_eq!(power(&int(-3), &int(3)).unwrap(), int(-27));
        assert_eq!(power(&int(5), &int(0)).unwrap(), int(1));
        assert_eq!(power(&int(0), &int(0)).unwrap(), int(1));
    }

    #[test]
    fn test_power_integers_widen_to_number() {
        // Negative exponent cannot be u32, so the result is floating point.
        assert_eq!(power(&int(2), &int(-1)).unwrap(), num(0.5));
        // Overflow widens rather than erroring.
        assert_eq!(power(&int(2), &int(64)).unwrap(), num(2f64.powi(64)));
        assert_eq!(power(&int(10), &int(i64::MAX)).unwrap(), num(f64::INFINITY));
    }

    #[test]
    fn test_power_floats_and_promotions() {
        assert_eq!(power(&num(4.0), &num(0.5)).unwrap(), num(2.0));
        assert_eq!(power(&int(4), &num(0.5)).unwrap(), num(2.0));
        assert_eq!(power(&num(1.5), &int(2)).unwrap(), num(2.25));
        match power(&num(-1.0), &num(0.5)).unwrap() {
            Value::Number(n) => assert!(n.is_nan()),
            other => panic!("expected Number, got {:?}", other),
        }
    }

    #[test]
    fn test_power_decimals() {
        assert_eq!(power(&dec("1.1"), &dec("2")).unwrap(), dec("1.21"));
        assert_eq!(power(&dec("1.5"), &int(3)).unwrap(), dec("3.375"));
        assert_eq!(power(&int(2), &dec("3")).unwrap(), dec("8"));
        assert_eq!(power(&dec("7.5"), &dec("0")).unwrap(), dec("1"));
        assert_eq!(power(&dec("2"), &dec("-1")).unwrap(), dec("0.5"));
        assert_eq!(power(&dec("2"), &int(-2)).unwrap(), dec("0.25"));
        assert_eq!(power(&dec("2"), &dec("2.0")).unwrap(), dec("4"));
    }

    #[test]
    fn test_power_decimal_large_exponent_does_not_hang() {
        assert_eq!(power(&dec("1"), &int(9_000_000_000)).unwrap(), dec("1"));
        assert!(is_overflow(&power(&dec("2"), &int(9_000_000_000))));
    }

    #[test]
    fn test_power_decimal_fractional_exponent_rejected() {
        let result = power(&dec("4"), &dec("0.5"));
        match result {
            Err(OperatorError::NumericConversion { from, to, reason }) => {
                assert_eq!(from, "Decimal");
                assert_eq!(to, "Decimal");
                assert!(reason.contains("fractional exponents"));
            }
            other => panic!("expected NumericConversion, got {:?}", other),
        }
    }

    #[test]
    fn test_power_errors() {
        assert_eq!(
            power(&dec("2"), &num(2.0)),
            Err(OperatorError::MixedNumericTypes {
                op: "^".to_string()
            })
        );
        assert!(is_overflow(&power(&dec("10"), &int(100))));
        assert!(matches!(
            power(&string("a"), &int(2)),
            Err(OperatorError::InvalidOperation { ref op, .. }) if op == "^"
        ));
        assert!(matches!(
            power(&int(2), &Value::Nil),
            Err(OperatorError::InvalidOperation { .. })
        ));
    }

    // ---- modulo ----

    #[test]
    fn test_modulo_integers() {
        assert_eq!(modulo(&int(10), &int(3)).unwrap(), int(1));
        assert_eq!(modulo(&int(-10), &int(3)).unwrap(), int(-1));
        assert_eq!(modulo(&int(10), &int(-3)).unwrap(), int(1));
        assert_eq!(modulo(&int(0), &int(5)).unwrap(), int(0));
    }

    #[test]
    fn test_modulo_integer_min_by_negative_one_overflows() {
        assert!(is_overflow(&modulo(&int(i64::MIN), &int(-1))));
    }

    #[test]
    fn test_modulo_decimals_and_promotions() {
        assert_eq!(modulo(&dec("10.5"), &dec("3")).unwrap(), dec("1.5"));
        assert_eq!(modulo(&int(10), &dec("3")).unwrap(), dec("1"));
        assert_eq!(modulo(&dec("10.5"), &int(3)).unwrap(), dec("1.5"));
        assert_eq!(modulo(&int(10), &num(4.0)).unwrap(), num(2.0));
        assert_eq!(modulo(&num(10.5), &int(3)).unwrap(), num(1.5));
    }

    #[test]
    fn test_modulo_by_zero_every_kind() {
        assert_eq!(modulo(&int(1), &int(0)), Err(OperatorError::DivisionByZero));
        assert_eq!(
            modulo(&dec("1"), &dec("0")),
            Err(OperatorError::DivisionByZero)
        );
        assert_eq!(
            modulo(&int(1), &dec("0.0")),
            Err(OperatorError::DivisionByZero)
        );
        assert_eq!(
            modulo(&num(1.0), &num(0.0)),
            Err(OperatorError::DivisionByZero)
        );
        assert_eq!(
            modulo(&num(1.0), &int(0)),
            Err(OperatorError::DivisionByZero)
        );
    }

    #[test]
    fn test_modulo_errors() {
        assert_eq!(
            modulo(&dec("1"), &num(1.0)),
            Err(OperatorError::MixedNumericTypes {
                op: "%".to_string()
            })
        );
        assert!(matches!(
            modulo(&Value::Boolean(true), &int(2)),
            Err(OperatorError::InvalidOperation { ref op, .. }) if op == "%"
        ));
    }

    // ---- equality ----

    #[test]
    fn test_equal_across_numeric_variants() {
        assert_eq!(equal(&int(1), &num(1.0)), Value::Boolean(true));
        assert_eq!(equal(&num(1.0), &int(1)), Value::Boolean(true));
        assert_eq!(equal(&int(1), &dec("1.00")), Value::Boolean(true));
        assert_eq!(equal(&dec("1.00"), &int(1)), Value::Boolean(true));
        assert_eq!(equal(&dec("1.50"), &dec("1.5")), Value::Boolean(true));
        assert_eq!(equal(&dec("0.5"), &num(0.5)), Value::Boolean(true));
        assert_eq!(equal(&num(0.5), &dec("0.5")), Value::Boolean(true));
        assert_eq!(equal(&int(1), &num(1.5)), Value::Boolean(false));
        assert_eq!(equal(&int(2), &dec("2.01")), Value::Boolean(false));
        assert_eq!(equal(&int(3), &int(4)), Value::Boolean(false));
    }

    #[test]
    fn test_equal_nan() {
        assert_eq!(equal(&num(f64::NAN), &num(f64::NAN)), Value::Boolean(false));
        assert_eq!(
            not_equal(&num(f64::NAN), &num(f64::NAN)),
            Value::Boolean(true)
        );
        assert_eq!(equal(&num(f64::NAN), &int(0)), Value::Boolean(false));
    }

    #[test]
    fn test_equal_signed_zero() {
        assert_eq!(equal(&num(0.0), &num(-0.0)), Value::Boolean(true));
        assert_eq!(equal(&int(0), &num(-0.0)), Value::Boolean(true));
    }

    #[test]
    fn test_equal_non_numeric_kinds() {
        assert_eq!(equal(&string("a"), &string("a")), Value::Boolean(true));
        assert_eq!(equal(&string("a"), &string("b")), Value::Boolean(false));
        assert_eq!(
            equal(&Value::Boolean(true), &Value::Boolean(true)),
            Value::Boolean(true)
        );
        assert_eq!(
            equal(&Value::Boolean(true), &Value::Boolean(false)),
            Value::Boolean(false)
        );
        assert_eq!(
            equal(
                &Value::Symbol("a".to_string()),
                &Value::Symbol("a".to_string())
            ),
            Value::Boolean(true)
        );
        assert_eq!(
            equal(&Value::Symbol("a".to_string()), &string("a")),
            Value::Boolean(false)
        );
        let mut d1 = HashMap::new();
        d1.insert("k".to_string(), int(1));
        let d2 = d1.clone();
        assert_eq!(
            equal(&Value::Dictionary(d1), &Value::Dictionary(d2)),
            Value::Boolean(true)
        );
    }

    #[test]
    fn test_equal_numeric_vs_non_numeric() {
        assert_eq!(equal(&int(1), &string("1")), Value::Boolean(false));
        assert_eq!(equal(&int(0), &Value::Nil), Value::Boolean(false));
        assert_eq!(equal(&int(1), &Value::Boolean(true)), Value::Boolean(false));
        assert_eq!(
            equal(&Value::Nil, &Value::Boolean(false)),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_not_equal_across_kinds() {
        assert_eq!(not_equal(&int(1), &dec("1.0")), Value::Boolean(false));
        assert_eq!(not_equal(&int(1), &string("1")), Value::Boolean(true));
        assert_eq!(not_equal(&Value::Nil, &Value::Nil), Value::Boolean(false));
    }

    // ---- ordering ----

    #[test]
    fn test_ordering_across_numeric_variants() {
        assert_eq!(less_than(&int(1), &num(1.5)).unwrap(), Value::Boolean(true));
        assert_eq!(less_than(&num(0.5), &int(1)).unwrap(), Value::Boolean(true));
        assert_eq!(
            less_than(&int(1), &dec("1.01")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&dec("0.99"), &int(1)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&dec("0.5"), &num(0.75)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&num(0.75), &dec("0.5")).unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            less_than(&dec("1"), &dec("2")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than(&int(3), &int(2)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than(&dec("3"), &num(2.0)).unwrap(),
            Value::Boolean(true)
        );
    }

    #[test]
    fn test_ordering_boundaries() {
        assert_eq!(less_than(&int(2), &int(2)).unwrap(), Value::Boolean(false));
        assert_eq!(
            greater_than(&int(2), &int(2)).unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            less_than_or_equal(&int(2), &dec("2.00")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than_or_equal(&num(2.0), &int(2)).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than_or_equal(&int(3), &int(2)).unwrap(),
            Value::Boolean(false)
        );
        assert_eq!(
            greater_than_or_equal(&int(1), &int(2)).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_ordering_nan_is_always_false() {
        let nan = num(f64::NAN);
        for other in [num(1.0), int(1), dec("1"), num(f64::NAN)] {
            assert_eq!(less_than(&nan, &other).unwrap(), Value::Boolean(false));
            assert_eq!(greater_than(&nan, &other).unwrap(), Value::Boolean(false));
            assert_eq!(
                less_than_or_equal(&nan, &other).unwrap(),
                Value::Boolean(false)
            );
            assert_eq!(
                greater_than_or_equal(&other, &nan).unwrap(),
                Value::Boolean(false)
            );
        }
    }

    #[test]
    fn test_ordering_strings() {
        assert_eq!(
            less_than(&string("a"), &string("b")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&string("B"), &string("a")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than(&string("ab"), &string("abc")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than(&string("b"), &string("a")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            less_than_or_equal(&string("a"), &string("a")).unwrap(),
            Value::Boolean(true)
        );
        assert_eq!(
            greater_than_or_equal(&string(""), &string("a")).unwrap(),
            Value::Boolean(false)
        );
    }

    #[test]
    fn test_ordering_type_errors_report_operator() {
        type OrderingFn = fn(&Value, &Value) -> Result<Value, OperatorError>;
        let cases: [(OrderingFn, &str); 4] = [
            (less_than, "<"),
            (greater_than, ">"),
            (less_than_or_equal, "<="),
            (greater_than_or_equal, ">="),
        ];
        for (f, op_name) in cases {
            assert_eq!(
                f(&int(1), &string("1")),
                Err(OperatorError::InvalidOperation {
                    op: op_name.to_string(),
                    left: "Integer".to_string(),
                    right: "String".to_string(),
                })
            );
            assert!(f(&Value::Nil, &Value::Nil).is_err());
            assert!(f(&Value::Boolean(false), &Value::Boolean(true)).is_err());
            assert!(f(&Value::Array(vec![]), &Value::Array(vec![])).is_err());
            assert!(f(
                &Value::Symbol("a".to_string()),
                &Value::Symbol("b".to_string())
            )
            .is_err());
        }
    }

    // ---- logical ----

    #[test]
    fn test_logical_truthiness_of_every_kind() {
        let truthy = [
            int(0),
            num(0.0),
            dec("0"),
            string(""),
            Value::Boolean(true),
            Value::Array(vec![]),
            Value::Dictionary(HashMap::new()),
            Value::Symbol("x".to_string()),
        ];
        for v in &truthy {
            assert_eq!(logical_not(v), Value::Boolean(false), "{:?}", v);
            assert_eq!(
                logical_and(v, &Value::Boolean(true)).unwrap(),
                Value::Boolean(true)
            );
            assert_eq!(logical_or(v, &Value::Nil).unwrap(), Value::Boolean(true));
        }
        for v in [Value::Nil, Value::Boolean(false)] {
            assert_eq!(logical_not(&v), Value::Boolean(true));
            assert_eq!(logical_and(&v, &int(1)).unwrap(), Value::Boolean(false));
            assert_eq!(logical_or(&v, &Value::Nil).unwrap(), Value::Boolean(false));
        }
    }

    #[test]
    fn test_logical_truth_tables() {
        let t = Value::Boolean(true);
        let f = Value::Boolean(false);
        assert_eq!(logical_and(&t, &t).unwrap(), t);
        assert_eq!(logical_and(&t, &f).unwrap(), f);
        assert_eq!(logical_and(&f, &t).unwrap(), f);
        assert_eq!(logical_and(&f, &f).unwrap(), f);
        assert_eq!(logical_or(&t, &t).unwrap(), t);
        assert_eq!(logical_or(&t, &f).unwrap(), t);
        assert_eq!(logical_or(&f, &t).unwrap(), t);
        assert_eq!(logical_or(&f, &f).unwrap(), f);
    }

    #[test]
    fn test_power_decimal_zero_negative_exponent_is_division_by_zero() {
        let zero = Value::Decimal(Decimal::ZERO);
        assert_eq!(
            power(&zero, &Value::Integer(-1)),
            Err(OperatorError::DivisionByZero)
        );
        assert_eq!(
            power(&Value::Integer(0), &Value::Decimal("-2".parse().unwrap())),
            Err(OperatorError::DivisionByZero)
        );
        // Zero to a positive power is still fine.
        assert_eq!(
            power(&zero, &Value::Integer(3)).unwrap(),
            Value::Decimal(Decimal::ZERO)
        );
    }

    #[test]
    fn test_equal_nested_numeric_promotion() {
        let ints = Value::Array(vec![Value::Integer(1), Value::Integer(2)]);
        let floats = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        let decs = Value::Array(vec![
            Value::Decimal("1.00".parse().unwrap()),
            Value::Decimal("2".parse().unwrap()),
        ]);
        assert_eq!(equal(&ints, &floats), Value::Boolean(true));
        assert_eq!(equal(&ints, &decs), Value::Boolean(true));
        assert_eq!(not_equal(&ints, &floats), Value::Boolean(false));

        let mut a = HashMap::new();
        a.insert("n".to_string(), Value::Integer(1));
        let mut b = HashMap::new();
        b.insert("n".to_string(), Value::Decimal("1.00".parse().unwrap()));
        assert_eq!(
            equal(&Value::Dictionary(a.clone()), &Value::Dictionary(b)),
            Value::Boolean(true)
        );

        // Different lengths, values or keys are still unequal.
        let short = Value::Array(vec![Value::Number(1.0)]);
        assert_eq!(equal(&ints, &short), Value::Boolean(false));
        let mut c = HashMap::new();
        c.insert("m".to_string(), Value::Integer(1));
        assert_eq!(
            equal(&Value::Dictionary(a), &Value::Dictionary(c)),
            Value::Boolean(false)
        );

        // Non-numeric nested values still compare by variant.
        let strs = Value::Array(vec![Value::String("1".to_string())]);
        assert_eq!(equal(&strs, &short), Value::Boolean(false));
    }
}
