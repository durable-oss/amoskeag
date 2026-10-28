//! Range analysis module
//!
//! Tracks possible value ranges for expressions to detect potential errors.

use amoskeag_parser::{BinaryOp, Expr, ToPrimitive, UnaryOp};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Represents a range of possible values for a numeric expression
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ValueRange {
    /// Exact known value
    Exact(f64),
    /// Range between min and max (inclusive)
    Range { min: f64, max: f64 },
    /// Any possible value
    Any,
    /// Non-numeric value (string, boolean, etc.)
    NonNumeric,
}

impl ValueRange {
    /// Create a range from a minimum and maximum value
    pub fn new(min: f64, max: f64) -> Self {
        if min == max {
            ValueRange::Exact(min)
        } else {
            ValueRange::Range { min, max }
        }
    }

    /// Check if the range contains zero
    pub fn contains_zero(&self) -> bool {
        match self {
            ValueRange::Exact(v) => *v == 0.0,
            ValueRange::Range { min, max } => *min <= 0.0 && *max >= 0.0,
            ValueRange::Any => true,
            ValueRange::NonNumeric => false,
        }
    }

    /// Check if the range contains only positive values
    pub fn is_positive(&self) -> bool {
        match self {
            ValueRange::Exact(v) => *v > 0.0,
            ValueRange::Range { min, .. } => *min > 0.0,
            ValueRange::Any => false,
            ValueRange::NonNumeric => false,
        }
    }

    /// Check if the range contains only negative values
    pub fn is_negative(&self) -> bool {
        match self {
            ValueRange::Exact(v) => *v < 0.0,
            ValueRange::Range { max, .. } => *max < 0.0,
            ValueRange::Any => false,
            ValueRange::NonNumeric => false,
        }
    }

    /// Add two ranges
    pub fn add(&self, other: &ValueRange) -> ValueRange {
        match (self, other) {
            (ValueRange::Exact(a), ValueRange::Exact(b)) => ValueRange::Exact(a + b),
            (ValueRange::Exact(a), ValueRange::Range { min, max })
            | (ValueRange::Range { min, max }, ValueRange::Exact(a)) => ValueRange::Range {
                min: min + a,
                max: max + a,
            },
            (
                ValueRange::Range {
                    min: min1,
                    max: max1,
                },
                ValueRange::Range {
                    min: min2,
                    max: max2,
                },
            ) => ValueRange::Range {
                min: min1 + min2,
                max: max1 + max2,
            },
            _ => ValueRange::Any,
        }
    }

    /// Subtract two ranges
    pub fn subtract(&self, other: &ValueRange) -> ValueRange {
        match (self, other) {
            (ValueRange::Exact(a), ValueRange::Exact(b)) => ValueRange::Exact(a - b),
            (ValueRange::Exact(a), ValueRange::Range { min, max }) => ValueRange::Range {
                min: a - max,
                max: a - min,
            },
            (ValueRange::Range { min, max }, ValueRange::Exact(a)) => ValueRange::Range {
                min: min - a,
                max: max - a,
            },
            (
                ValueRange::Range {
                    min: min1,
                    max: max1,
                },
                ValueRange::Range {
                    min: min2,
                    max: max2,
                },
            ) => ValueRange::Range {
                min: min1 - max2,
                max: max1 - min2,
            },
            _ => ValueRange::Any,
        }
    }

    /// Multiply two ranges
    pub fn multiply(&self, other: &ValueRange) -> ValueRange {
        match (self, other) {
            (ValueRange::Exact(a), ValueRange::Exact(b)) => ValueRange::Exact(a * b),
            (ValueRange::Exact(a), ValueRange::Range { min, max })
            | (ValueRange::Range { min, max }, ValueRange::Exact(a)) => {
                let corners = [a * min, a * max];
                let min_val = corners.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_val = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                ValueRange::Range {
                    min: min_val,
                    max: max_val,
                }
            }
            (
                ValueRange::Range {
                    min: min1,
                    max: max1,
                },
                ValueRange::Range {
                    min: min2,
                    max: max2,
                },
            ) => {
                let corners = [min1 * min2, min1 * max2, max1 * min2, max1 * max2];
                let min_val = corners.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_val = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                ValueRange::Range {
                    min: min_val,
                    max: max_val,
                }
            }
            _ => ValueRange::Any,
        }
    }

    /// Divide two ranges
    pub fn divide(&self, other: &ValueRange) -> ValueRange {
        // Check for division by zero
        if other.contains_zero() {
            return ValueRange::Any;
        }

        match (self, other) {
            (ValueRange::Exact(a), ValueRange::Exact(b)) if *b != 0.0 => ValueRange::Exact(a / b),
            (ValueRange::Exact(a), ValueRange::Range { min, max })
                if *min != 0.0 && *max != 0.0 =>
            {
                let corners = [a / min, a / max];
                let min_val = corners.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_val = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                ValueRange::Range {
                    min: min_val,
                    max: max_val,
                }
            }
            (ValueRange::Range { min, max }, ValueRange::Exact(a)) if *a != 0.0 => {
                let corners = [min / a, max / a];
                let min_val = corners.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_val = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                ValueRange::Range {
                    min: min_val,
                    max: max_val,
                }
            }
            (
                ValueRange::Range {
                    min: min1,
                    max: max1,
                },
                ValueRange::Range {
                    min: min2,
                    max: max2,
                },
            ) if *min2 != 0.0 && *max2 != 0.0 => {
                let corners = [min1 / min2, min1 / max2, max1 / min2, max1 / max2];
                let min_val = corners.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_val = corners.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                ValueRange::Range {
                    min: min_val,
                    max: max_val,
                }
            }
            _ => ValueRange::Any,
        }
    }

    /// Negate a range
    pub fn negate(&self) -> ValueRange {
        match self {
            ValueRange::Exact(v) => ValueRange::Exact(-v),
            ValueRange::Range { min, max } => ValueRange::Range {
                min: -max,
                max: -min,
            },
            ValueRange::Any => ValueRange::Any,
            ValueRange::NonNumeric => ValueRange::NonNumeric,
        }
    }

    /// Union of two ranges (widening)
    pub fn union(&self, other: &ValueRange) -> ValueRange {
        match (self, other) {
            (ValueRange::Exact(a), ValueRange::Exact(b)) if a == b => ValueRange::Exact(*a),
            (ValueRange::Exact(a), ValueRange::Exact(b)) => ValueRange::Range {
                min: a.min(*b),
                max: a.max(*b),
            },
            (ValueRange::Exact(a), ValueRange::Range { min, max })
            | (ValueRange::Range { min, max }, ValueRange::Exact(a)) => ValueRange::Range {
                min: min.min(*a),
                max: max.max(*a),
            },
            (
                ValueRange::Range {
                    min: min1,
                    max: max1,
                },
                ValueRange::Range {
                    min: min2,
                    max: max2,
                },
            ) => ValueRange::Range {
                min: min1.min(*min2),
                max: max1.max(*max2),
            },
            (ValueRange::NonNumeric, ValueRange::NonNumeric) => ValueRange::NonNumeric,
            _ => ValueRange::Any,
        }
    }
}

/// Range analyzer
pub struct RangeAnalyzer {
    ranges: HashMap<String, ValueRange>,
}

impl RangeAnalyzer {
    /// Create a new range analyzer
    pub fn new() -> Self {
        Self {
            ranges: HashMap::new(),
        }
    }

    /// Analyze an expression and compute value ranges
    pub fn analyze(
        &mut self,
        expr: &Expr,
        context: &HashMap<String, ValueRange>,
    ) -> HashMap<String, ValueRange> {
        self.ranges = context.clone();
        self.analyze_expr(expr);
        self.ranges.clone()
    }

    fn analyze_expr(&mut self, expr: &Expr) -> ValueRange {
        match expr {
            Expr::Number(n) => ValueRange::Exact(*n),

            Expr::Integer(i) => ValueRange::Exact(*i as f64),

            // Range analysis works in f64. A decimal's value converts closely
            // enough to bound-check against (division by zero, out-of-range
            // comparisons); the conversion cannot affect the evaluated result,
            // only this static approximation of it.
            Expr::Decimal(d) => match d.to_f64() {
                Some(v) => ValueRange::Exact(v),
                None => ValueRange::Any,
            },

            Expr::String(_) | Expr::Boolean(_) | Expr::Symbol(_) => ValueRange::NonNumeric,

            Expr::Nil => ValueRange::NonNumeric,

            Expr::Variable(parts) => {
                let var_name = parts.join(".");
                self.ranges
                    .get(&var_name)
                    .cloned()
                    .unwrap_or(ValueRange::Any)
            }

            Expr::Array(elements) => {
                // Analyze all elements
                for elem in elements {
                    self.analyze_expr(elem);
                }
                ValueRange::NonNumeric
            }

            Expr::Dictionary(pairs) => {
                // Analyze all values
                for (_, value) in pairs {
                    self.analyze_expr(value);
                }
                ValueRange::NonNumeric
            }

            Expr::FunctionCall { args, .. } => {
                // Analyze arguments
                for arg in args {
                    self.analyze_expr(arg);
                }
                // Most functions return any value
                ValueRange::Any
            }

            Expr::Let { name, value, body } => {
                let value_range = self.analyze_expr(value);
                self.ranges.insert(name.clone(), value_range);
                self.analyze_expr(body)
            }

            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.analyze_expr(condition);
                let then_range = self.analyze_expr(then_branch);
                let else_range = self.analyze_expr(else_branch);
                then_range.union(&else_range)
            }

            Expr::Binary { op, left, right } => {
                let left_range = self.analyze_expr(left);
                let right_range = self.analyze_expr(right);

                match op {
                    BinaryOp::Add => left_range.add(&right_range),
                    BinaryOp::Subtract => left_range.subtract(&right_range),
                    BinaryOp::Multiply => left_range.multiply(&right_range),
                    BinaryOp::Divide | BinaryOp::Modulo | BinaryOp::Power => {
                        left_range.divide(&right_range)
                    }
                    BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::Less
                    | BinaryOp::Greater
                    | BinaryOp::LessEqual
                    | BinaryOp::GreaterEqual
                    | BinaryOp::And
                    | BinaryOp::Or => ValueRange::NonNumeric,
                }
            }

            Expr::Unary { op, operand } => {
                let operand_range = self.analyze_expr(operand);
                match op {
                    UnaryOp::Negate => operand_range.negate(),
                    UnaryOp::Not => ValueRange::NonNumeric,
                }
            }

            Expr::Pipe { left, right } => {
                self.analyze_expr(left);
                self.analyze_expr(right)
            }
        }
    }
}

impl Default for RangeAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amoskeag_parser::parse;

    #[test]
    fn test_exact_value() {
        let mut analyzer = RangeAnalyzer::new();
        let expr = parse("42").unwrap();
        let range = analyzer.analyze_expr(&expr);
        assert_eq!(range, ValueRange::Exact(42.0));
    }

    #[test]
    fn test_addition_range() {
        let mut analyzer = RangeAnalyzer::new();
        let expr = parse("10 + 5").unwrap();
        let range = analyzer.analyze_expr(&expr);
        assert_eq!(range, ValueRange::Exact(15.0));
    }

    #[test]
    fn test_contains_zero() {
        let range1 = ValueRange::Exact(0.0);
        assert!(range1.contains_zero());

        let range2 = ValueRange::Range {
            min: -5.0,
            max: 5.0,
        };
        assert!(range2.contains_zero());

        let range3 = ValueRange::Range {
            min: 1.0,
            max: 10.0,
        };
        assert!(!range3.contains_zero());
    }

    #[test]
    fn test_range_arithmetic() {
        let r1 = ValueRange::Range { min: 1.0, max: 5.0 };
        let r2 = ValueRange::Range { min: 2.0, max: 3.0 };

        let sum = r1.add(&r2);
        if let ValueRange::Range { min, max } = sum {
            assert_eq!(min, 3.0);
            assert_eq!(max, 8.0);
        } else {
            panic!("Expected Range");
        }
    }

    fn range(min: f64, max: f64) -> ValueRange {
        ValueRange::Range { min, max }
    }

    fn analyze_source(source: &str) -> ValueRange {
        let mut analyzer = RangeAnalyzer::new();
        let expr = parse(source).unwrap();
        analyzer.analyze_expr(&expr)
    }

    #[test]
    fn test_new_collapses_equal_bounds() {
        assert_eq!(ValueRange::new(3.0, 3.0), ValueRange::Exact(3.0));
        assert_eq!(ValueRange::new(1.0, 2.0), range(1.0, 2.0));
    }

    #[test]
    fn test_contains_zero_any_and_non_numeric() {
        assert!(ValueRange::Any.contains_zero());
        assert!(!ValueRange::NonNumeric.contains_zero());
        assert!(!ValueRange::Exact(0.5).contains_zero());
        assert!(range(0.0, 3.0).contains_zero());
        assert!(range(-3.0, 0.0).contains_zero());
    }

    #[test]
    fn test_is_positive() {
        assert!(ValueRange::Exact(1.0).is_positive());
        assert!(!ValueRange::Exact(0.0).is_positive());
        assert!(!ValueRange::Exact(-1.0).is_positive());
        assert!(range(1.0, 5.0).is_positive());
        assert!(!range(0.0, 5.0).is_positive());
        assert!(!ValueRange::Any.is_positive());
        assert!(!ValueRange::NonNumeric.is_positive());
    }

    #[test]
    fn test_is_negative() {
        assert!(ValueRange::Exact(-1.0).is_negative());
        assert!(!ValueRange::Exact(0.0).is_negative());
        assert!(!ValueRange::Exact(1.0).is_negative());
        assert!(range(-5.0, -1.0).is_negative());
        assert!(!range(-5.0, 0.0).is_negative());
        assert!(!ValueRange::Any.is_negative());
        assert!(!ValueRange::NonNumeric.is_negative());
    }

    #[test]
    fn test_add_exact_and_range() {
        assert_eq!(
            ValueRange::Exact(2.0).add(&range(1.0, 3.0)),
            range(3.0, 5.0)
        );
        assert_eq!(
            range(1.0, 3.0).add(&ValueRange::Exact(2.0)),
            range(3.0, 5.0)
        );
    }

    #[test]
    fn test_add_with_unknown_is_any() {
        assert_eq!(
            ValueRange::Exact(1.0).add(&ValueRange::Any),
            ValueRange::Any
        );
        assert_eq!(
            ValueRange::NonNumeric.add(&ValueRange::Exact(1.0)),
            ValueRange::Any
        );
    }

    #[test]
    fn test_subtract_ranges() {
        assert_eq!(
            ValueRange::Exact(10.0).subtract(&ValueRange::Exact(4.0)),
            ValueRange::Exact(6.0)
        );
        assert_eq!(
            ValueRange::Exact(10.0).subtract(&range(1.0, 3.0)),
            range(7.0, 9.0)
        );
        assert_eq!(
            range(1.0, 3.0).subtract(&ValueRange::Exact(1.0)),
            range(0.0, 2.0)
        );
        assert_eq!(range(1.0, 5.0).subtract(&range(2.0, 3.0)), range(-2.0, 3.0));
        assert_eq!(
            ValueRange::Any.subtract(&ValueRange::Exact(1.0)),
            ValueRange::Any
        );
    }

    #[test]
    fn test_multiply_ranges() {
        assert_eq!(
            ValueRange::Exact(3.0).multiply(&ValueRange::Exact(4.0)),
            ValueRange::Exact(12.0)
        );
        // Negative scalar flips the bounds
        assert_eq!(
            ValueRange::Exact(-2.0).multiply(&range(1.0, 3.0)),
            range(-6.0, -2.0)
        );
        assert_eq!(
            range(1.0, 3.0).multiply(&ValueRange::Exact(2.0)),
            range(2.0, 6.0)
        );
        assert_eq!(
            range(-2.0, 3.0).multiply(&range(-4.0, 5.0)),
            range(-12.0, 15.0)
        );
        assert_eq!(
            ValueRange::Any.multiply(&ValueRange::Exact(2.0)),
            ValueRange::Any
        );
    }

    #[test]
    fn test_divide_by_range_containing_zero_is_any() {
        assert_eq!(
            ValueRange::Exact(1.0).divide(&ValueRange::Exact(0.0)),
            ValueRange::Any
        );
        assert_eq!(
            ValueRange::Exact(1.0).divide(&range(-1.0, 1.0)),
            ValueRange::Any
        );
        assert_eq!(
            ValueRange::Exact(1.0).divide(&ValueRange::Any),
            ValueRange::Any
        );
    }

    #[test]
    fn test_divide_non_zero_ranges() {
        assert_eq!(
            ValueRange::Exact(10.0).divide(&ValueRange::Exact(4.0)),
            ValueRange::Exact(2.5)
        );
        assert_eq!(
            ValueRange::Exact(10.0).divide(&range(2.0, 5.0)),
            range(2.0, 5.0)
        );
        assert_eq!(
            range(2.0, 10.0).divide(&ValueRange::Exact(-2.0)),
            range(-5.0, -1.0)
        );
        assert_eq!(range(2.0, 8.0).divide(&range(1.0, 2.0)), range(1.0, 8.0));
        assert_eq!(
            range(-8.0, 8.0).divide(&range(-4.0, -2.0)),
            range(-4.0, 4.0)
        );
    }

    #[test]
    fn test_divide_non_numeric_is_any() {
        assert_eq!(
            ValueRange::NonNumeric.divide(&ValueRange::Exact(2.0)),
            ValueRange::Any
        );
        assert_eq!(
            ValueRange::Exact(2.0).divide(&ValueRange::NonNumeric),
            ValueRange::Any
        );
    }

    #[test]
    fn test_negate() {
        assert_eq!(ValueRange::Exact(3.0).negate(), ValueRange::Exact(-3.0));
        assert_eq!(range(1.0, 4.0).negate(), range(-4.0, -1.0));
        assert_eq!(ValueRange::Any.negate(), ValueRange::Any);
        assert_eq!(ValueRange::NonNumeric.negate(), ValueRange::NonNumeric);
    }

    #[test]
    fn test_union() {
        assert_eq!(
            ValueRange::Exact(1.0).union(&ValueRange::Exact(1.0)),
            ValueRange::Exact(1.0)
        );
        assert_eq!(
            ValueRange::Exact(5.0).union(&ValueRange::Exact(1.0)),
            range(1.0, 5.0)
        );
        assert_eq!(
            ValueRange::Exact(10.0).union(&range(1.0, 5.0)),
            range(1.0, 10.0)
        );
        assert_eq!(
            range(1.0, 5.0).union(&ValueRange::Exact(-1.0)),
            range(-1.0, 5.0)
        );
        assert_eq!(range(1.0, 5.0).union(&range(3.0, 8.0)), range(1.0, 8.0));
        assert_eq!(
            ValueRange::NonNumeric.union(&ValueRange::NonNumeric),
            ValueRange::NonNumeric
        );
        assert_eq!(
            ValueRange::NonNumeric.union(&ValueRange::Exact(1.0)),
            ValueRange::Any
        );
        assert_eq!(ValueRange::Any.union(&range(1.0, 2.0)), ValueRange::Any);
    }

    #[test]
    fn test_analyze_literals() {
        assert_eq!(analyze_source("2.5"), ValueRange::Exact(2.5));
        assert_eq!(analyze_source("1.50d"), ValueRange::Exact(1.5));
        assert_eq!(analyze_source("\"hello\""), ValueRange::NonNumeric);
        assert_eq!(analyze_source("true"), ValueRange::NonNumeric);
        assert_eq!(analyze_source(":ok"), ValueRange::NonNumeric);
        assert_eq!(analyze_source("nil"), ValueRange::NonNumeric);
    }

    #[test]
    fn test_analyze_unknown_variable_is_any() {
        assert_eq!(analyze_source("x"), ValueRange::Any);
        assert_eq!(analyze_source("driver.age"), ValueRange::Any);
        assert_eq!(analyze_source("x + 1"), ValueRange::Any);
    }

    #[test]
    fn test_analyze_uses_context_ranges() {
        let mut analyzer = RangeAnalyzer::new();
        let mut context = HashMap::new();
        context.insert("driver.age".to_string(), range(16.0, 99.0));
        analyzer.ranges = context;
        let expr = parse("driver.age + 1").unwrap();
        assert_eq!(analyzer.analyze_expr(&expr), range(17.0, 100.0));
    }

    #[test]
    fn test_analyze_returns_context_and_let_bindings() {
        let mut analyzer = RangeAnalyzer::new();
        let mut context = HashMap::new();
        context.insert("y".to_string(), range(1.0, 2.0));
        let expr = parse("let x = 5 in x * y").unwrap();
        let ranges = analyzer.analyze(&expr, &context);
        assert_eq!(ranges.get("x"), Some(&ValueRange::Exact(5.0)));
        assert_eq!(ranges.get("y"), Some(&range(1.0, 2.0)));
    }

    #[test]
    fn test_analyze_let_binding_flows_into_body() {
        assert_eq!(
            analyze_source("let x = 5 in x * 2"),
            ValueRange::Exact(10.0)
        );
        assert_eq!(
            analyze_source("let x = 1 in let y = x + 2 in y - x"),
            ValueRange::Exact(2.0)
        );
    }

    #[test]
    fn test_analyze_if_unions_branches() {
        assert_eq!(analyze_source("if x > 0 1 else 10 end"), range(1.0, 10.0));
        assert_eq!(
            analyze_source("if x > 0 \"a\" else \"b\" end"),
            ValueRange::NonNumeric
        );
        assert_eq!(analyze_source("if x > 0 y else 1 end"), ValueRange::Any);
    }

    #[test]
    fn test_analyze_nested_if_in_arithmetic() {
        assert_eq!(
            analyze_source("(if c 1 else 3 end) + (if d 10 else 20 end)"),
            range(11.0, 23.0)
        );
    }

    #[test]
    fn test_analyze_division() {
        assert_eq!(analyze_source("10 / 4"), ValueRange::Exact(2.5));
        assert_eq!(analyze_source("10 / 0"), ValueRange::Any);
        assert_eq!(analyze_source("10 / x"), ValueRange::Any);
    }

    #[test]
    fn test_analyze_comparison_and_logic_are_non_numeric() {
        for source in [
            "1 == 2", "1 != 2", "1 < 2", "1 > 2", "1 <= 2", "1 >= 2", "a and b", "a or b",
        ] {
            assert_eq!(analyze_source(source), ValueRange::NonNumeric, "{}", source);
        }
    }

    #[test]
    fn test_analyze_unary() {
        assert_eq!(analyze_source("-5"), ValueRange::Exact(-5.0));
        assert_eq!(analyze_source("--5"), ValueRange::Exact(5.0));
        assert_eq!(analyze_source("-x"), ValueRange::Any);
        assert_eq!(analyze_source("not true"), ValueRange::NonNumeric);
    }

    #[test]
    fn test_analyze_collections_are_non_numeric() {
        assert_eq!(analyze_source("[1, 2, 3]"), ValueRange::NonNumeric);
        assert_eq!(analyze_source("{a: 1, b: 2}"), ValueRange::NonNumeric);
    }

    #[test]
    fn test_analyze_collections_record_nested_let_bindings() {
        let mut analyzer = RangeAnalyzer::new();
        let expr = parse("[let a = 3 in a, {k: let b = 4 in b}]").unwrap();
        let ranges = analyzer.analyze(&expr, &HashMap::new());
        assert_eq!(ranges.get("a"), Some(&ValueRange::Exact(3.0)));
        assert_eq!(ranges.get("b"), Some(&ValueRange::Exact(4.0)));
    }

    #[test]
    fn test_analyze_function_call_is_any() {
        assert_eq!(analyze_source("round(1.5)"), ValueRange::Any);
        assert_eq!(analyze_source("x | upcase"), ValueRange::Any);

        let mut analyzer = RangeAnalyzer::new();
        let expr = parse("max(let a = 2 in a, 3)").unwrap();
        let ranges = analyzer.analyze(&expr, &HashMap::new());
        assert_eq!(ranges.get("a"), Some(&ValueRange::Exact(2.0)));
    }

    #[test]
    fn test_analyze_pipe_takes_right_range() {
        // The parser lowers `|` into function calls, so build a Pipe node directly.
        let expr = Expr::Pipe {
            left: Box::new(Expr::Integer(1)),
            right: Box::new(Expr::Integer(7)),
        };
        let mut analyzer = RangeAnalyzer::new();
        assert_eq!(analyzer.analyze_expr(&expr), ValueRange::Exact(7.0));
    }

    #[test]
    fn test_default_analyzer() {
        let mut analyzer = RangeAnalyzer::default();
        let expr = parse("3").unwrap();
        assert_eq!(analyzer.analyze_expr(&expr), ValueRange::Exact(3.0));
    }
}
