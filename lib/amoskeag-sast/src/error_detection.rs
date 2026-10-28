//! Error detection module
//!
//! Detects common programming errors in Amoskeag expressions.

use crate::range_analysis::ValueRange;
use amoskeag_parser::{BinaryOp, Expr, ToPrimitive, UnaryOp};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// True if an expression is a literal zero in any numeric representation.
///
/// Integer literals lex as `Expr::Integer`, not `Expr::Number`, so checking a
/// single variant would silently miss `x / 0` — the most important case this
/// analyzer catches.
fn is_zero_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Number(n) => *n == 0.0,
        Expr::Integer(i) => *i == 0,
        Expr::Decimal(d) => d.is_zero(),
        _ => false,
    }
}

/// The `f64` value of a numeric literal, whatever variant it is written as.
///
/// Static analysis reasons in `f64`; a decimal's conversion is approximate but
/// cannot affect evaluation, only this analysis of it.
fn numeric_literal(expr: &Expr) -> Option<f64> {
    match expr {
        Expr::Number(n) => Some(*n),
        Expr::Integer(i) => Some(*i as f64),
        Expr::Decimal(d) => d.to_f64(),
        _ => None,
    }
}

/// Both operands as `f64`, when both are numeric literals.
fn numeric_literal_pair(left: &Expr, right: &Expr) -> Option<(f64, f64)> {
    Some((numeric_literal(left)?, numeric_literal(right)?))
}

/// Severity level of a detected error
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorSeverity {
    /// Critical error that will definitely cause a runtime error
    Critical,
    /// Warning about potential issues
    Warning,
    /// Informational message about code quality
    Info,
}

/// A detected programming error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgrammingError {
    /// Severity of the error
    pub severity: ErrorSeverity,
    /// Error message
    pub message: String,
    /// Error category
    pub category: ErrorCategory,
    /// Location in the source (if available)
    pub location: Option<String>,
    /// Suggestion for fixing the error
    pub suggestion: Option<String>,
}

/// Category of programming error
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCategory {
    /// Division by zero
    DivisionByZero,
    /// Type mismatch
    TypeMismatch,
    /// Undefined variable
    UndefinedVariable,
    /// Unreachable code
    UnreachableCode,
    /// Unused variable
    UnusedVariable,
    /// Infinite loop
    InfiniteLoop,
    /// Null pointer dereference
    NullDereference,
    /// Array out of bounds
    ArrayOutOfBounds,
    /// Integer overflow
    IntegerOverflow,
    /// Complexity warning
    Complexity,
    /// Security issue
    Security,
}

/// Error detector
pub struct ErrorDetector {
    errors: Vec<ProgrammingError>,
    defined_symbols: HashSet<String>,
    used_variables: HashSet<String>,
    defined_variables: HashSet<String>,
}

impl ErrorDetector {
    /// Create a new error detector
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            defined_symbols: HashSet::new(),
            used_variables: HashSet::new(),
            defined_variables: HashSet::new(),
        }
    }

    /// Detect errors in an expression
    pub fn detect(
        &mut self,
        expr: &Expr,
        symbols: &[&str],
        ranges: &HashMap<String, ValueRange>,
    ) -> Vec<ProgrammingError> {
        self.errors.clear();
        self.defined_symbols = symbols.iter().map(|s| s.to_string()).collect();
        self.used_variables.clear();
        self.defined_variables.clear();

        self.analyze_expr(expr, ranges);

        // Check for unused variables
        self.check_unused_variables();

        self.errors.clone()
    }

    fn analyze_expr(&mut self, expr: &Expr, ranges: &HashMap<String, ValueRange>) {
        match expr {
            Expr::Number(_)
            | Expr::Decimal(_)
            | Expr::Integer(_)
            | Expr::String(_)
            | Expr::Boolean(_)
            | Expr::Nil => {
                // Literals are always safe
            }

            Expr::Symbol(s) => {
                // Check if symbol is defined
                if !self.defined_symbols.contains(s) {
                    self.errors.push(ProgrammingError {
                        severity: ErrorSeverity::Warning,
                        message: format!(
                            "Symbol '{}' may not be defined in the runtime context",
                            s
                        ),
                        category: ErrorCategory::UndefinedVariable,
                        location: Some(format!("symbol: {}", s)),
                        suggestion: Some(format!(
                            "Ensure symbol '{}' is in the allowed symbols list",
                            s
                        )),
                    });
                }
            }

            Expr::Variable(parts) => {
                let var_name = parts.join(".");
                self.used_variables.insert(var_name.clone());

                // Check for potential null dereference on nested access
                if parts.len() > 1 {
                    self.errors.push(ProgrammingError {
                        severity: ErrorSeverity::Info,
                        message: format!(
                            "Nested property access '{}' may fail if intermediate values are nil",
                            var_name
                        ),
                        category: ErrorCategory::NullDereference,
                        location: Some(format!("variable: {}", var_name)),
                        suggestion: Some(
                            "Consider using defensive checks or coalesce function".to_string(),
                        ),
                    });
                }
            }

            Expr::Array(elements) => {
                for elem in elements {
                    self.analyze_expr(elem, ranges);
                }

                // Check for large arrays
                if elements.len() > 1000 {
                    self.errors.push(ProgrammingError {
                        severity: ErrorSeverity::Warning,
                        message: format!(
                            "Large array literal with {} elements may impact performance",
                            elements.len()
                        ),
                        category: ErrorCategory::Complexity,
                        location: Some("array literal".to_string()),
                        suggestion: Some(
                            "Consider generating arrays programmatically or using smaller datasets"
                                .to_string(),
                        ),
                    });
                }
            }

            Expr::Dictionary(pairs) => {
                for (_, value) in pairs {
                    self.analyze_expr(value, ranges);
                }

                // Check for large dictionaries
                if pairs.len() > 100 {
                    self.errors.push(ProgrammingError {
                        severity: ErrorSeverity::Warning,
                        message: format!("Large dictionary literal with {} entries may impact performance", pairs.len()),
                        category: ErrorCategory::Complexity,
                        location: Some("dictionary literal".to_string()),
                        suggestion: Some("Consider using smaller dictionaries or breaking into multiple smaller structures".to_string()),
                    });
                }

                // Check for duplicate keys
                let mut keys = HashSet::new();
                for (key, _) in pairs {
                    if !keys.insert(key) {
                        self.errors.push(ProgrammingError {
                            severity: ErrorSeverity::Warning,
                            message: format!("Duplicate key '{}' in dictionary literal", key),
                            category: ErrorCategory::Security,
                            location: Some(format!("dictionary key: {}", key)),
                            suggestion: Some("Remove duplicate keys".to_string()),
                        });
                    }
                }
            }

            Expr::FunctionCall { name, args } => {
                // Analyze arguments
                for arg in args {
                    self.analyze_expr(arg, ranges);
                }

                // Check for specific risky function patterns
                self.check_function_call(name, args, ranges);
            }

            Expr::Let { name, value, body } => {
                self.defined_variables.insert(name.clone());
                self.analyze_expr(value, ranges);
                self.analyze_expr(body, ranges);
            }

            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.analyze_expr(condition, ranges);

                // Check for constant conditions
                if let Some(const_val) = self.is_constant_boolean(condition) {
                    let dead_branch = if const_val { "else" } else { "then" };
                    self.errors.push(ProgrammingError {
                        severity: ErrorSeverity::Warning,
                        message: format!(
                            "Condition is always {}, {} branch is unreachable",
                            const_val, dead_branch
                        ),
                        category: ErrorCategory::UnreachableCode,
                        location: Some("if expression".to_string()),
                        suggestion: Some(format!(
                            "Remove the if expression and keep only the {} branch",
                            if const_val { "then" } else { "else" }
                        )),
                    });
                }

                self.analyze_expr(then_branch, ranges);
                self.analyze_expr(else_branch, ranges);
            }

            Expr::Binary { op, left, right } => {
                self.analyze_expr(left, ranges);
                self.analyze_expr(right, ranges);

                // Check for division by zero
                if matches!(op, BinaryOp::Divide | BinaryOp::Modulo) {
                    if is_zero_literal(right) {
                        self.errors.push(ProgrammingError {
                            severity: ErrorSeverity::Critical,
                            message: "Division by zero".to_string(),
                            category: ErrorCategory::DivisionByZero,
                            location: Some(format!(
                                "{} by zero",
                                if matches!(op, BinaryOp::Divide) {
                                    "division"
                                } else {
                                    "modulo"
                                }
                            )),
                            suggestion: Some(
                                "Replace divisor with a non-zero value or add a check".to_string(),
                            ),
                        });
                    } else {
                        // Check if right side could be zero based on range analysis
                        if let Some(var_name) = self.extract_variable_name(right) {
                            if let Some(range) = ranges.get(&var_name) {
                                if range.contains_zero() {
                                    self.errors.push(ProgrammingError {
                                        severity: ErrorSeverity::Warning,
                                        message: format!("Potential division by zero: variable '{}' may be zero", var_name),
                                        category: ErrorCategory::DivisionByZero,
                                        location: Some(format!("division by variable '{}'", var_name)),
                                        suggestion: Some(format!("Add a check to ensure '{}' is not zero before division", var_name)),
                                    });
                                }
                            }
                        }
                    }
                }

                // Check for integer overflow
                if matches!(op, BinaryOp::Multiply | BinaryOp::Add) {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        if a.is_finite() && b.is_finite() {
                            let result = match op {
                                BinaryOp::Multiply => a * b,
                                BinaryOp::Add => a + b,
                                _ => 0.0,
                            };
                            if !result.is_finite() {
                                self.errors.push(ProgrammingError {
                                    severity: ErrorSeverity::Warning,
                                    message: format!(
                                        "Arithmetic operation results in overflow: {} {} {}",
                                        a, op, b
                                    ),
                                    category: ErrorCategory::IntegerOverflow,
                                    location: Some("arithmetic expression".to_string()),
                                    suggestion: Some(
                                        "Use smaller values or check for overflow".to_string(),
                                    ),
                                });
                            }
                        }
                    }
                }

                // Check for suspicious comparisons
                if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        if (a - b).abs() < f64::EPSILON && a != b {
                            self.errors.push(ProgrammingError {
                                severity: ErrorSeverity::Info,
                                message: "Floating-point equality comparison may be unreliable".to_string(),
                                category: ErrorCategory::TypeMismatch,
                                location: Some("comparison".to_string()),
                                suggestion: Some("Consider using a threshold-based comparison for floating-point values".to_string()),
                            });
                        }
                    }
                }
            }

            Expr::Unary { op, operand } => {
                self.analyze_expr(operand, ranges);

                // Check for double negation
                if let UnaryOp::Negate = op {
                    if let Expr::Unary {
                        op: UnaryOp::Negate,
                        ..
                    } = **operand
                    {
                        self.errors.push(ProgrammingError {
                            severity: ErrorSeverity::Info,
                            message: "Double negation can be simplified".to_string(),
                            category: ErrorCategory::Complexity,
                            location: Some("unary negation".to_string()),
                            suggestion: Some("Remove double negation".to_string()),
                        });
                    }
                }
            }

            Expr::Pipe { left, right } => {
                self.analyze_expr(left, ranges);
                self.analyze_expr(right, ranges);
            }
        }
    }

    fn check_function_call(
        &mut self,
        name: &str,
        args: &[Expr],
        _ranges: &HashMap<String, ValueRange>,
    ) {
        // Check for common risky patterns
        match name {
            "at" => {
                // Array access function - check for out of bounds
                if args.len() >= 2 {
                    if let (Expr::Array(arr), Some(idx)) = (&args[0], numeric_literal(&args[1])) {
                        let index = idx as i64;
                        if index < 0 || index >= arr.len() as i64 {
                            self.errors.push(ProgrammingError {
                                severity: ErrorSeverity::Critical,
                                message: format!(
                                    "Array index {} out of bounds (array length: {})",
                                    index,
                                    arr.len()
                                ),
                                category: ErrorCategory::ArrayOutOfBounds,
                                location: Some(format!("at({}, {})", arr.len(), index)),
                                suggestion: Some("Use an index within array bounds".to_string()),
                            });
                        }
                    }
                }
            }
            // Check for division by zero
            "divided_by" if args.len() >= 2 && is_zero_literal(&args[1]) => {
                self.errors.push(ProgrammingError {
                    severity: ErrorSeverity::Critical,
                    message: "Division by zero in divided_by function".to_string(),
                    category: ErrorCategory::DivisionByZero,
                    location: Some("divided_by function".to_string()),
                    suggestion: Some("Use a non-zero divisor".to_string()),
                });
            }
            _ => {}
        }
    }

    fn is_constant_boolean(&self, expr: &Expr) -> Option<bool> {
        match expr {
            Expr::Boolean(b) => Some(*b),
            Expr::Binary { op, left, right } => match op {
                BinaryOp::Equal => {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        Some(a == b)
                    } else {
                        None
                    }
                }
                BinaryOp::NotEqual => {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        Some(a != b)
                    } else {
                        None
                    }
                }
                BinaryOp::Less => {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        Some(a < b)
                    } else {
                        None
                    }
                }
                BinaryOp::Greater => {
                    if let Some((a, b)) = numeric_literal_pair(left, right) {
                        Some(a > b)
                    } else {
                        None
                    }
                }
                BinaryOp::LessEqual => {
                    if let (Expr::Number(a), Expr::Number(b)) = (&**left, &**right) {
                        Some(a <= b)
                    } else {
                        None
                    }
                }
                BinaryOp::GreaterEqual => {
                    if let (Expr::Number(a), Expr::Number(b)) = (&**left, &**right) {
                        Some(a >= b)
                    } else {
                        None
                    }
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn extract_variable_name(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Variable(parts) => Some(parts.join(".")),
            _ => None,
        }
    }

    fn check_unused_variables(&mut self) {
        for defined in &self.defined_variables {
            if !self.used_variables.contains(defined) {
                self.errors.push(ProgrammingError {
                    severity: ErrorSeverity::Info,
                    message: format!("Variable '{}' is defined but never used", defined),
                    category: ErrorCategory::UnusedVariable,
                    location: Some(format!("let binding: {}", defined)),
                    suggestion: Some(format!(
                        "Remove unused variable '{}' or use it in the expression",
                        defined
                    )),
                });
            }
        }
    }
}

impl Default for ErrorDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amoskeag_parser::parse;

    #[test]
    fn test_detect_division_by_zero() {
        let mut detector = ErrorDetector::new();
        let expr = parse("10 / 0").unwrap();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        assert!(!errors.is_empty());
        assert!(errors
            .iter()
            .any(|e| matches!(e.category, ErrorCategory::DivisionByZero)));
    }

    #[test]
    fn test_detect_unreachable_code() {
        let mut detector = ErrorDetector::new();
        let expr = parse("if true :yes else :no end").unwrap();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        assert!(errors
            .iter()
            .any(|e| matches!(e.category, ErrorCategory::UnreachableCode)));
    }

    #[test]
    fn test_detect_unused_variable() {
        let mut detector = ErrorDetector::new();
        let expr = parse("let x = 5 in 10").unwrap();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        assert!(errors
            .iter()
            .any(|e| matches!(e.category, ErrorCategory::UnusedVariable)));
    }

    #[test]
    fn test_no_errors_clean_code() {
        let mut detector = ErrorDetector::new();
        let expr = parse("let x = 5 in x + 10").unwrap();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        let critical_errors: Vec<_> = errors
            .iter()
            .filter(|e| matches!(e.severity, ErrorSeverity::Critical))
            .collect();
        assert_eq!(critical_errors.len(), 0);
    }

    fn detect_source(source: &str, symbols: &[&str]) -> Vec<ProgrammingError> {
        let mut detector = ErrorDetector::new();
        let expr = parse(source).unwrap();
        let ranges = crate::range_analysis::RangeAnalyzer::new().analyze(&expr, &HashMap::new());
        detector.detect(&expr, symbols, &ranges)
    }

    fn count(errors: &[ProgrammingError], category: ErrorCategory) -> usize {
        errors.iter().filter(|e| e.category == category).count()
    }

    #[test]
    fn test_zero_literal_helpers() {
        assert!(is_zero_literal(&Expr::Number(0.0)));
        assert!(is_zero_literal(&Expr::Integer(0)));
        assert!(is_zero_literal(&parse("0.00d").unwrap()));
        assert!(!is_zero_literal(&Expr::Integer(1)));
        assert!(!is_zero_literal(&parse("0.5d").unwrap()));
        assert!(!is_zero_literal(&Expr::String("0".to_string())));
        assert_eq!(numeric_literal(&Expr::Integer(3)), Some(3.0));
        assert_eq!(numeric_literal(&Expr::Number(1.5)), Some(1.5));
        assert_eq!(numeric_literal(&parse("2.25d").unwrap()), Some(2.25));
        assert_eq!(numeric_literal(&Expr::Nil), None);
        assert_eq!(
            numeric_literal_pair(&Expr::Integer(1), &Expr::Number(2.0)),
            Some((1.0, 2.0))
        );
        assert_eq!(numeric_literal_pair(&Expr::Integer(1), &Expr::Nil), None);
    }

    #[test]
    fn test_division_by_zero_all_literal_forms() {
        for source in ["10 / 0", "10 / 0.0", "10 / 0d", "10 % 0"] {
            let errors = detect_source(source, &[]);
            let div: Vec<_> = errors
                .iter()
                .filter(|e| e.category == ErrorCategory::DivisionByZero)
                .collect();
            assert_eq!(div.len(), 1, "{}", source);
            assert_eq!(div[0].severity, ErrorSeverity::Critical);
        }
    }

    #[test]
    fn test_division_by_zero_location_names_operator() {
        let errors = detect_source("10 / 0", &[]);
        assert_eq!(errors[0].location.as_deref(), Some("division by zero"));
        let errors = detect_source("10 % 0", &[]);
        assert_eq!(errors[0].location.as_deref(), Some("modulo by zero"));
    }

    #[test]
    fn test_division_by_non_zero_literal_is_safe() {
        for source in ["10 / 2", "10 % 3", "10 / 0.5", "0 / 5"] {
            let errors = detect_source(source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::DivisionByZero),
                0,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_division_by_zero_nested_expression() {
        let errors = detect_source("1 + (2 * (3 / 0))", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);

        let errors = detect_source("if x > 1 10 / 0 else 1 end", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
    }

    #[test]
    fn test_potential_division_by_zero_from_let_binding() {
        let errors = detect_source("let x = 0 in 10 / x", &[]);
        let div: Vec<_> = errors
            .iter()
            .filter(|e| e.category == ErrorCategory::DivisionByZero)
            .collect();
        assert_eq!(div.len(), 1);
        assert_eq!(div[0].severity, ErrorSeverity::Warning);
        assert!(div[0].message.contains("'x'"));
    }

    #[test]
    fn test_potential_division_by_zero_from_range() {
        let mut detector = ErrorDetector::new();
        let expr = parse("10 % y").unwrap();
        let mut ranges = HashMap::new();
        ranges.insert(
            "y".to_string(),
            ValueRange::Range {
                min: -1.0,
                max: 1.0,
            },
        );
        let errors = detector.detect(&expr, &[], &ranges);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
    }

    #[test]
    fn test_no_division_warning_for_safe_variable() {
        let errors = detect_source("let x = 5 in 10 / x", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 0);

        let errors = detect_source("let s = \"a\" in 10 / s", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 0);
    }

    #[test]
    fn test_no_division_warning_for_unknown_variable() {
        // Unknown inputs have no range entry; the algebraic analyzer reports them.
        let errors = detect_source("10 / y", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 0);
    }

    #[test]
    fn test_no_division_warning_for_non_variable_divisor() {
        let errors = detect_source("10 / f(x)", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 0);
    }

    #[test]
    fn test_overflow_detected() {
        let big = format!("1{}", "0".repeat(308));
        for source in [format!("{} * 10", big), format!("{} + {}", big, big)] {
            let errors = detect_source(&source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::IntegerOverflow),
                1,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_no_overflow_for_small_values() {
        for source in ["2 * 3", "2 + 3", "1.5 * 2.5", "x * 1000"] {
            let errors = detect_source(source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::IntegerOverflow),
                0,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_no_overflow_check_for_subtraction() {
        let big = format!("1{}", "0".repeat(308));
        let errors = detect_source(&format!("-{} - {}", big, big), &[]);
        assert_eq!(count(&errors, ErrorCategory::IntegerOverflow), 0);
    }

    #[test]
    fn test_float_equality_comparison() {
        let errors = detect_source("0.00000000000000000001 == 0.00000000000000000002", &[]);
        assert_eq!(count(&errors, ErrorCategory::TypeMismatch), 1);
        let errors = detect_source("0.00000000000000000001 != 0.00000000000000000002", &[]);
        assert_eq!(count(&errors, ErrorCategory::TypeMismatch), 1);
    }

    #[test]
    fn test_exact_equality_comparison_is_fine() {
        for source in ["1.5 == 1.5", "1 == 2", "x == 1.0", "0.1 != 0.2"] {
            let errors = detect_source(source, &[]);
            assert_eq!(count(&errors, ErrorCategory::TypeMismatch), 0, "{}", source);
        }
    }

    #[test]
    fn test_double_negation() {
        let errors = detect_source("--x", &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 1);
        let errors = detect_source("-x", &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 0);
        let errors = detect_source("not not x", &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 0);
    }

    #[test]
    fn test_undefined_symbol() {
        let errors = detect_source(":approve", &[]);
        assert_eq!(count(&errors, ErrorCategory::UndefinedVariable), 1);
        assert_eq!(errors[0].severity, ErrorSeverity::Warning);
    }

    #[test]
    fn test_defined_symbol() {
        let errors = detect_source(":approve", &["approve"]);
        assert_eq!(count(&errors, ErrorCategory::UndefinedVariable), 0);

        let errors = detect_source("if x :approve else :deny end", &["approve"]);
        assert_eq!(count(&errors, ErrorCategory::UndefinedVariable), 1);
        assert!(errors.iter().any(|e| e.message.contains("'deny'")));
    }

    #[test]
    fn test_nested_property_access() {
        let errors = detect_source("driver.age", &[]);
        assert_eq!(count(&errors, ErrorCategory::NullDereference), 1);
        assert_eq!(errors[0].severity, ErrorSeverity::Info);

        let errors = detect_source("driver", &[]);
        assert_eq!(count(&errors, ErrorCategory::NullDereference), 0);
    }

    #[test]
    fn test_large_array_literal() {
        let large = format!("[{}]", vec!["1"; 1001].join(", "));
        let errors = detect_source(&large, &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 1);

        let limit = format!("[{}]", vec!["1"; 1000].join(", "));
        let errors = detect_source(&limit, &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 0);
    }

    #[test]
    fn test_array_elements_are_analyzed() {
        let errors = detect_source("[1, 2 / 0, :sym]", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
        assert_eq!(count(&errors, ErrorCategory::UndefinedVariable), 1);
    }

    #[test]
    fn test_large_dictionary_literal() {
        let entries: Vec<String> = (0..101).map(|i| format!("k{}: {}", i, i)).collect();
        let errors = detect_source(&format!("{{{}}}", entries.join(", ")), &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 1);

        let entries: Vec<String> = (0..100).map(|i| format!("k{}: {}", i, i)).collect();
        let errors = detect_source(&format!("{{{}}}", entries.join(", ")), &[]);
        assert_eq!(count(&errors, ErrorCategory::Complexity), 0);
    }

    #[test]
    fn test_duplicate_dictionary_key() {
        let errors = detect_source("{a: 1, b: 2, a: 3}", &[]);
        assert_eq!(count(&errors, ErrorCategory::Security), 1);
        assert!(errors.iter().any(|e| e.message.contains("'a'")));

        let errors = detect_source("{a: 1, b: 2}", &[]);
        assert_eq!(count(&errors, ErrorCategory::Security), 0);
    }

    #[test]
    fn test_dictionary_values_are_analyzed() {
        let errors = detect_source("{a: 1 / 0}", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
    }

    #[test]
    fn test_array_index_out_of_bounds() {
        for source in ["at([1, 2, 3], 3)", "at([], 0)", "at([1], 5.0)"] {
            let errors = detect_source(source, &[]);
            let oob: Vec<_> = errors
                .iter()
                .filter(|e| e.category == ErrorCategory::ArrayOutOfBounds)
                .collect();
            assert_eq!(oob.len(), 1, "{}", source);
            assert_eq!(oob[0].severity, ErrorSeverity::Critical);
        }
    }

    #[test]
    fn test_array_index_negative_literal_node() {
        // Built directly: the parser yields `-1` as a unary negation, not a literal.
        let expr = Expr::FunctionCall {
            name: "at".to_string(),
            args: vec![parse("[1, 2, 3]").unwrap(), Expr::Integer(-1)],
        };
        let mut detector = ErrorDetector::new();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        assert_eq!(count(&errors, ErrorCategory::ArrayOutOfBounds), 1);
    }

    #[test]
    fn test_array_index_in_bounds() {
        for source in [
            "at([1, 2, 3], 0)",
            "at([1, 2, 3], 2)",
            "at(arr, 10)",
            "at([1, 2], i)",
            "at([1, 2])",
        ] {
            let errors = detect_source(source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::ArrayOutOfBounds),
                0,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_divided_by_zero_function() {
        let errors = detect_source("divided_by(10, 0)", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);

        let errors = detect_source("x | divided_by(0)", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
    }

    #[test]
    fn test_divided_by_non_zero_function() {
        for source in ["divided_by(10, 2)", "divided_by(10, y)", "divided_by(0)"] {
            let errors = detect_source(source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::DivisionByZero),
                0,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_function_arguments_are_analyzed() {
        let errors = detect_source("round(1 / 0, 2)", &[]);
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
    }

    #[test]
    fn test_unreachable_constant_conditions() {
        for (source, message) in [
            ("if false 1 else 2 end", "always false, then branch"),
            ("if 1 == 1 1 else 2 end", "always true, else branch"),
            ("if 1 == 2 1 else 2 end", "always false, then branch"),
            ("if 1 != 2 1 else 2 end", "always true"),
            ("if 1 != 1 1 else 2 end", "always false"),
            ("if 1 < 2 1 else 2 end", "always true"),
            ("if 2 < 1 1 else 2 end", "always false"),
            ("if 2 > 1 1 else 2 end", "always true"),
            ("if 1 > 2 1 else 2 end", "always false"),
            ("if 1.0 <= 2.0 1 else 2 end", "always true"),
            ("if 3.0 <= 2.0 1 else 2 end", "always false"),
            ("if 2.0 >= 1.0 1 else 2 end", "always true"),
            ("if 1.0 >= 2.0 1 else 2 end", "always false"),
        ] {
            let errors = detect_source(source, &[]);
            let unreachable: Vec<_> = errors
                .iter()
                .filter(|e| e.category == ErrorCategory::UnreachableCode)
                .collect();
            assert_eq!(unreachable.len(), 1, "{}", source);
            assert!(
                unreachable[0].message.contains(message),
                "{}: {}",
                source,
                unreachable[0].message
            );
        }
    }

    #[test]
    fn test_unreachable_suggestion_names_live_branch() {
        let errors = detect_source("if false 1 else 2 end", &[]);
        assert!(errors[0]
            .suggestion
            .as_deref()
            .unwrap()
            .contains("keep only the else branch"));
    }

    #[test]
    fn test_non_constant_conditions() {
        for source in [
            "if x 1 else 2 end",
            "if x > 1 1 else 2 end",
            "if 1 < x 1 else 2 end",
            "if x == y 1 else 2 end",
            "if x != 1 1 else 2 end",
            "if x < 1 1 else 2 end",
            "if x <= 1.0 1 else 2 end",
            "if x >= 1.0 1 else 2 end",
            "if true and x 1 else 2 end",
            "if not true 1 else 2 end",
            "if f() 1 else 2 end",
        ] {
            let errors = detect_source(source, &[]);
            assert_eq!(
                count(&errors, ErrorCategory::UnreachableCode),
                0,
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_nested_if_reports_each_constant_condition() {
        let errors = detect_source("if true if false 1 else 2 end else 3 end", &[]);
        assert_eq!(count(&errors, ErrorCategory::UnreachableCode), 2);
    }

    #[test]
    fn test_used_variable_not_reported() {
        let errors = detect_source("let x = 5 in let y = x in y", &[]);
        assert_eq!(count(&errors, ErrorCategory::UnusedVariable), 0);
    }

    #[test]
    fn test_unused_variable_reports_each() {
        let errors = detect_source("let a = 1 in let b = 2 in 3", &[]);
        assert_eq!(count(&errors, ErrorCategory::UnusedVariable), 2);

        let errors = detect_source("let a = 1 in let b = 2 in a", &[]);
        let unused: Vec<_> = errors
            .iter()
            .filter(|e| e.category == ErrorCategory::UnusedVariable)
            .collect();
        assert_eq!(unused.len(), 1);
        assert!(unused[0].message.contains("'b'"));
    }

    #[test]
    fn test_variable_used_in_branch_is_used() {
        let errors = detect_source("let x = 1 in if y > 0 x else 0 end", &[]);
        assert_eq!(count(&errors, ErrorCategory::UnusedVariable), 0);
    }

    #[test]
    fn test_detector_state_resets_between_runs() {
        let mut detector = ErrorDetector::default();
        let expr = parse("let x = 5 in 1 / 0").unwrap();
        let first = detector.detect(&expr, &[], &HashMap::new());
        assert_eq!(first.len(), 2);

        let clean = parse("1 + 2").unwrap();
        let second = detector.detect(&clean, &[], &HashMap::new());
        assert!(second.is_empty());
    }

    #[test]
    fn test_pipe_node_is_traversed() {
        // The parser lowers `|` into function calls, so build a Pipe node directly.
        let expr = Expr::Pipe {
            left: Box::new(parse("1 / 0").unwrap()),
            right: Box::new(Expr::Symbol("s".to_string())),
        };
        let mut detector = ErrorDetector::new();
        let errors = detector.detect(&expr, &[], &HashMap::new());
        assert_eq!(count(&errors, ErrorCategory::DivisionByZero), 1);
        assert_eq!(count(&errors, ErrorCategory::UndefinedVariable), 1);
    }

    #[test]
    fn test_literals_produce_no_errors() {
        for source in ["1", "1.5", "1.5d", "\"s\"", "true", "nil", "[]", "{}"] {
            assert!(detect_source(source, &[]).is_empty(), "{}", source);
        }
    }
}
