//! Interpreter backend implementation
//!
//! This module implements the Backend trait for the tree-walking interpreter.

use super::{Backend, BackendError, BackendResult, PerformanceTier};
use amoskeag_parser::Expr;
use amoskeag_stdlib_operators::Value;
use std::collections::HashMap;

/// A simpler, direct interpreter backend that doesn't require re-parsing
pub struct DirectInterpreterBackend;

impl DirectInterpreterBackend {
    /// Create a new direct interpreter backend
    pub fn new() -> Self {
        Self
    }

    /// Get the capabilities of this backend
    pub fn capabilities() -> super::BackendCapabilities {
        super::BackendCapabilities {
            name: "direct-interpreter".to_string(),
            description: "Direct AST interpreter (no re-parsing required)".to_string(),
            supported_features: vec![
                "numbers".to_string(),
                "strings".to_string(),
                "booleans".to_string(),
                "symbols".to_string(),
                "arrays".to_string(),
                "dictionaries".to_string(),
                "arithmetic".to_string(),
                "comparisons".to_string(),
                "logic".to_string(),
                "if_expressions".to_string(),
                "let_bindings".to_string(),
                "function_calls".to_string(),
                "pipe_expressions".to_string(),
                "safe_navigation".to_string(),
            ],
            performance_tier: PerformanceTier::Standard,
            requires_external_deps: false,
        }
    }
}

impl Default for DirectInterpreterBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Wrapper for an AST expression as "compiled" output
pub struct DirectCompiledProgram {
    expr: Expr,
}

impl Backend for DirectInterpreterBackend {
    type CompiledOutput = DirectCompiledProgram;
    type ExecutionResult = Value;

    fn name(&self) -> &str {
        "direct-interpreter"
    }

    fn compile(&self, expr: &Expr, _symbols: &[&str]) -> BackendResult<Self::CompiledOutput> {
        // Symbol validation would happen here in a real implementation
        Ok(DirectCompiledProgram { expr: expr.clone() })
    }

    fn execute(
        &self,
        compiled: &Self::CompiledOutput,
        data: &HashMap<String, Value>,
    ) -> BackendResult<Self::ExecutionResult> {
        use crate::{eval_expr, Context};

        let context = Context::new(data.clone());
        eval_expr(&compiled.expr, &context).map_err(BackendError::EvalError)
    }

    fn supports(&self, _expr: &Expr) -> bool {
        true
    }

    fn description(&self) -> &str {
        "Direct AST interpreter (no re-parsing required)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amoskeag_lexer::Lexer;
    use amoskeag_parser::Parser;

    fn parse_expr(source: &str) -> Expr {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse().unwrap()
    }

    #[test]
    fn test_direct_interpreter_backend() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("2 + 3");
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(result, Value::Integer(5));
    }

    #[test]
    fn test_backend_supports_all() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("if true 1 else 0 end");

        assert!(backend.supports(&expr));
    }

    #[test]
    fn test_direct_interpreter_with_let() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("let x = 5 in x * 2");
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(result, Value::Integer(10));
    }

    #[test]
    fn test_direct_interpreter_with_if() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("if 10 > 5 :yes else :no end");
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &["yes", "no"]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(result, Value::Symbol("yes".to_string()));
    }

    #[test]
    fn test_direct_interpreter_with_variables() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("user.age");

        let mut user = HashMap::new();
        user.insert("age".to_string(), Value::Integer(25));

        let mut data = HashMap::new();
        data.insert("user".to_string(), Value::Dictionary(user));

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(result, Value::Integer(25));
    }

    #[test]
    fn test_direct_interpreter_safe_navigation() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("missing.nested.key");
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(result, Value::Nil);
    }

    #[test]
    fn test_direct_interpreter_array() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr("[1, 2, 3]");
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        assert_eq!(
            result,
            Value::Array(vec![
                Value::Integer(1),
                Value::Integer(2),
                Value::Integer(3),
            ])
        );
    }

    #[test]
    fn test_direct_interpreter_dictionary() {
        let backend = DirectInterpreterBackend::new();
        let expr = parse_expr(r#"{"name": "Alice", "age": 30}"#);
        let data = HashMap::new();

        let compiled = backend.compile(&expr, &[]).unwrap();
        let result = backend.execute(&compiled, &data).unwrap();

        if let Value::Dictionary(dict) = result {
            assert_eq!(dict.get("name"), Some(&Value::String("Alice".to_string())));
            assert_eq!(dict.get("age"), Some(&Value::Integer(30)));
        } else {
            panic!("Expected dictionary");
        }
    }

    #[test]
    fn test_direct_interpreter_arithmetic() {
        let test_cases = vec![
            ("2 + 3", Value::Integer(5)),
            ("10 - 4", Value::Integer(6)),
            ("3 * 4", Value::Integer(12)),
            // Division always promotes to Number so that 1 / 2 is 0.5.
            ("20 / 5", Value::Number(4.0)),
            ("10 % 3", Value::Integer(1)),
        ];

        let backend = DirectInterpreterBackend::new();
        let data = HashMap::new();

        for (source, expected) in test_cases {
            let expr = parse_expr(source);
            let compiled = backend.compile(&expr, &[]).unwrap();
            let result = backend.execute(&compiled, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_direct_interpreter_comparisons() {
        let test_cases = vec![
            ("5 == 5", Value::Boolean(true)),
            ("5 != 3", Value::Boolean(true)),
            ("5 < 10", Value::Boolean(true)),
            ("10 > 5", Value::Boolean(true)),
            ("5 <= 5", Value::Boolean(true)),
            ("5 >= 5", Value::Boolean(true)),
        ];

        let backend = DirectInterpreterBackend::new();
        let data = HashMap::new();

        for (source, expected) in test_cases {
            let expr = parse_expr(source);
            let compiled = backend.compile(&expr, &[]).unwrap();
            let result = backend.execute(&compiled, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_direct_interpreter_logical() {
        let test_cases = vec![
            ("true and true", Value::Boolean(true)),
            ("true and false", Value::Boolean(false)),
            ("true or false", Value::Boolean(true)),
            ("false or false", Value::Boolean(false)),
            ("not true", Value::Boolean(false)),
            ("not false", Value::Boolean(true)),
        ];

        let backend = DirectInterpreterBackend::new();
        let data = HashMap::new();

        for (source, expected) in test_cases {
            let expr = parse_expr(source);
            let compiled = backend.compile(&expr, &[]).unwrap();
            let result = backend.execute(&compiled, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_backend_name() {
        let backend = DirectInterpreterBackend::new();
        assert_eq!(backend.name(), "direct-interpreter");
    }

    #[test]
    fn test_backend_description() {
        let backend = DirectInterpreterBackend::new();
        assert!(!backend.description().is_empty());
    }

    #[test]
    fn test_backend_capabilities() {
        let caps = DirectInterpreterBackend::capabilities();
        assert_eq!(caps.name, "direct-interpreter");
        assert!(!caps.supported_features.is_empty());
        assert!(!caps.requires_external_deps);
    }

    fn make_default<T: Default>() -> T {
        T::default()
    }

    fn run_direct(source: &str, data: &HashMap<String, Value>) -> BackendResult<Value> {
        let backend = DirectInterpreterBackend::new();
        let compiled = backend.compile(&parse_expr(source), &[]).unwrap();
        backend.execute(&compiled, data)
    }

    #[test]
    fn test_direct_interpreter_default() {
        let backend = DirectInterpreterBackend;
        assert_eq!(
            make_default::<DirectInterpreterBackend>().name(),
            "direct-interpreter"
        );
        assert_eq!(backend.name(), "direct-interpreter");
        assert_eq!(
            backend.description(),
            "Direct AST interpreter (no re-parsing required)"
        );
    }

    #[test]
    fn test_direct_capabilities_details() {
        let caps = DirectInterpreterBackend::capabilities();
        assert_eq!(caps.performance_tier, PerformanceTier::Standard);
        assert!(caps
            .supported_features
            .contains(&"safe_navigation".to_string()));
        assert_eq!(
            caps.description,
            "Direct AST interpreter (no re-parsing required)"
        );
    }

    #[test]
    fn test_direct_interpreter_division_by_zero_is_eval_error() {
        let err = run_direct("10 / 0", &HashMap::new()).unwrap_err();
        assert!(matches!(
            err,
            BackendError::EvalError(crate::EvalError::OperatorError(
                amoskeag_stdlib_operators::OperatorError::DivisionByZero
            ))
        ));
    }

    #[test]
    fn test_direct_interpreter_variable_not_found() {
        let err = run_direct("missing", &HashMap::new()).unwrap_err();
        match err {
            BackendError::EvalError(crate::EvalError::VariableNotFound(name)) => {
                assert_eq!(name, "missing")
            }
            other => panic!("unexpected error {:?}", other),
        }
    }

    #[test]
    fn test_direct_interpreter_type_errors() {
        let data = HashMap::new();
        assert!(matches!(
            run_direct("\"a\" - 1", &data),
            Err(BackendError::EvalError(crate::EvalError::OperatorError(
                amoskeag_stdlib_operators::OperatorError::InvalidOperation { .. }
            )))
        ));
        assert!(matches!(
            run_direct("1.5d + 1.5", &data),
            Err(BackendError::EvalError(crate::EvalError::OperatorError(
                amoskeag_stdlib_operators::OperatorError::MixedNumericTypes { .. }
            )))
        ));
        assert!(matches!(
            run_direct("-\"a\"", &data),
            Err(BackendError::EvalError(crate::EvalError::TypeError { .. }))
        ));
    }

    #[test]
    fn test_direct_interpreter_function_error_propagates() {
        let err = run_direct("upcase(1)", &HashMap::new()).unwrap_err();
        assert!(matches!(
            err,
            BackendError::EvalError(crate::EvalError::FunctionError(_))
        ));
    }

    #[test]
    fn test_direct_interpreter_error_inside_nested_expression() {
        // An error deep in an array, a let value, and an if branch all surface.
        let data = HashMap::new();
        for source in [
            "[1, 2, 1 / 0]",
            "let x = 1 / 0 in 5",
            "if true 1 / 0 else 0 end",
            "{\"a\": 1 % 0}",
        ] {
            assert!(
                matches!(run_direct(source, &data), Err(BackendError::EvalError(_))),
                "expected eval error for {}",
                source
            );
        }
        // The untaken branch is not evaluated.
        assert_eq!(
            run_direct("if false 1 / 0 else 7 end", &data).unwrap(),
            Value::Integer(7)
        );
    }

    #[test]
    fn test_direct_interpreter_pipe_and_function() {
        let data = HashMap::new();
        assert_eq!(
            run_direct("\"abc\" | upcase", &data).unwrap(),
            Value::String("ABC".to_string())
        );
        assert_eq!(
            run_direct("[3, 1, 2] | size", &data).unwrap(),
            Value::Integer(3)
        );
    }

    #[test]
    fn test_direct_interpreter_decimal_and_power() {
        let data = HashMap::new();
        assert_eq!(
            run_direct("19.99d * 3", &data).unwrap().to_string(),
            "59.97"
        );
        assert_eq!(run_direct("2 ^ 10", &data).unwrap(), Value::Integer(1024));
    }

    #[test]
    fn test_direct_interpreter_data_is_not_mutated() {
        let mut data = HashMap::new();
        data.insert("x".to_string(), Value::Integer(1));
        let result = run_direct("let x = 99 in x", &data).unwrap();
        assert_eq!(result, Value::Integer(99));
        assert_eq!(data.get("x"), Some(&Value::Integer(1)));
        assert_eq!(run_direct("x", &data).unwrap(), Value::Integer(1));
    }

    #[test]
    fn test_direct_compile_and_execute() {
        let backend = DirectInterpreterBackend::new();
        let mut data = HashMap::new();
        data.insert("n".to_string(), Value::Integer(4));
        let result = backend
            .compile_and_execute(&parse_expr("n * n"), &[], &data)
            .unwrap();
        assert_eq!(result, Value::Integer(16));

        let err = backend
            .compile_and_execute(&parse_expr("n % 0"), &[], &data)
            .unwrap_err();
        assert!(matches!(err, BackendError::EvalError(_)));
    }
}
