//! Amoskeag to Rust Transpiler
//!
//! This crate provides functionality to transpile Amoskeag AST into Rust source code.
//! The generated Rust code uses the amoskeag-stdlib-operators and amoskeag-stdlib-functions
//! to maintain semantic equivalence with the interpreted version.

use amoskeag_parser::{BinaryOp, Expr, UnaryOp};
use std::fmt::Write;
use thiserror::Error;

/// Errors that can occur during transpilation
#[derive(Error, Debug)]
pub enum TranspileError {
    #[error("Formatting error: {0}")]
    FormatError(#[from] std::fmt::Error),

    #[error("Unsupported expression: {0}")]
    UnsupportedExpression(String),
}

/// Configuration for the transpiler
#[derive(Debug, Clone)]
pub struct TranspilerConfig {
    /// Generate code with runtime type checking
    pub type_checking: bool,
    /// Add comments to the generated code
    pub add_comments: bool,
    /// Indentation string (default: 4 spaces)
    pub indent: String,
}

impl Default for TranspilerConfig {
    fn default() -> Self {
        Self {
            type_checking: true,
            add_comments: true,
            indent: "    ".to_string(),
        }
    }
}

/// The Amoskeag to Rust transpiler
pub struct Transpiler {
    config: TranspilerConfig,
    indent_level: usize,
}

impl Transpiler {
    /// Create a new transpiler with the default configuration
    pub fn new() -> Self {
        Self {
            config: TranspilerConfig::default(),
            indent_level: 0,
        }
    }

    /// Create a new transpiler with a custom configuration
    pub fn with_config(config: TranspilerConfig) -> Self {
        Self {
            config,
            indent_level: 0,
        }
    }

    /// Transpile an Amoskeag AST to Rust code
    ///
    /// # Arguments
    ///
    /// * `expr` - The root expression to transpile
    ///
    /// # Returns
    ///
    /// A string containing the generated Rust code
    pub fn transpile(&mut self, expr: &Expr) -> Result<String, TranspileError> {
        let mut output = String::new();

        // Add necessary imports
        writeln!(output, "use amoskeag_stdlib_operators::{{Value, *}};")?;
        writeln!(output, "use amoskeag_stdlib_functions::*;")?;
        writeln!(output, "use std::collections::HashMap;")?;
        writeln!(output)?;

        // Generate the main evaluation function
        writeln!(output, "pub fn evaluate(context: &HashMap<String, Value>) -> Result<Value, Box<dyn std::error::Error>> {{")?;
        self.indent_level += 1;

        // Generate the expression
        let expr_code = self.transpile_expr(expr)?;
        writeln!(output, "{}Ok({})", self.indent(), expr_code)?;

        self.indent_level -= 1;
        writeln!(output, "}}")?;

        Ok(output)
    }

    /// Get the current indentation string
    fn indent(&self) -> String {
        self.config.indent.repeat(self.indent_level)
    }

    /// Transpile a single expression
    fn transpile_expr(&mut self, expr: &Expr) -> Result<String, TranspileError> {
        match expr {
            Expr::Number(n) => Ok(format!("Value::Number({})", n)),
            // Parsed at runtime from the literal text so the generated code
            // keeps the exact scale without depending on a decimal macro.
            Expr::Decimal(d) => Ok(format!(
                "Value::Decimal(\"{}\".parse::<Decimal>().unwrap())",
                d
            )),
            Expr::Integer(i) => Ok(format!("Value::Integer({})", i)),
            Expr::String(s) => Ok(format!("Value::String({:?}.to_string())", s)),
            Expr::Boolean(b) => Ok(format!("Value::Boolean({})", b)),
            Expr::Nil => Ok("Value::Nil".to_string()),
            Expr::Symbol(s) => Ok(format!("Value::Symbol({:?}.to_string())", s)),

            Expr::Array(exprs) => self.transpile_array(exprs),
            Expr::Dictionary(pairs) => self.transpile_dictionary(pairs),
            Expr::Variable(path) => self.transpile_variable(path),
            Expr::FunctionCall { name, args } => self.transpile_function_call(name, args),
            Expr::Let { name, value, body } => self.transpile_let(name, value, body),
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => self.transpile_if(condition, then_branch, else_branch),
            Expr::Binary { op, left, right } => self.transpile_binary(*op, left, right),
            Expr::Unary { op, operand } => self.transpile_unary(*op, operand),
            Expr::Pipe { left, right } => self.transpile_pipe(left, right),
        }
    }

    /// Transpile an array literal
    fn transpile_array(&mut self, exprs: &[Expr]) -> Result<String, TranspileError> {
        let mut items = Vec::new();
        for expr in exprs {
            items.push(self.transpile_expr(expr)?);
        }
        Ok(format!("Value::Array(vec![{}])", items.join(", ")))
    }

    /// Transpile a dictionary literal
    fn transpile_dictionary(&mut self, pairs: &[(String, Expr)]) -> Result<String, TranspileError> {
        let mut output = String::new();
        write!(output, "{{")?;
        write!(output, "let mut map = HashMap::new();")?;

        for (key, value) in pairs {
            let value_code = self.transpile_expr(value)?;
            write!(
                output,
                " map.insert({:?}.to_string(), {});",
                key, value_code
            )?;
        }

        write!(output, " Value::Dictionary(map)")?;
        write!(output, "}}")?;

        Ok(output)
    }

    /// Transpile a variable access (with dot navigation)
    fn transpile_variable(&mut self, path: &[String]) -> Result<String, TranspileError> {
        if path.is_empty() {
            return Ok("Value::Nil".to_string());
        }

        let mut output = String::new();
        write!(output, "{{")?;

        // Look up the root variable
        write!(
            output,
            "let mut current = context.get({:?}).cloned().unwrap_or(Value::Nil);",
            path[0]
        )?;

        // Navigate the path
        for key in &path[1..] {
            write!(
                output,
                " current = match current {{ Value::Dictionary(ref map) => map.get({:?}).cloned().unwrap_or(Value::Nil), _ => Value::Nil }};",
                key
            )?;
        }

        write!(output, " current")?;
        write!(output, "}}")?;

        Ok(output)
    }

    /// Transpile a function call
    fn transpile_function_call(
        &mut self,
        name: &str,
        args: &[Expr],
    ) -> Result<String, TranspileError> {
        reject_unsupported_numeric(name, args.len())?;
        let mut arg_codes = Vec::new();
        for arg in args {
            arg_codes.push(self.transpile_expr(arg)?);
        }

        let args_str = arg_codes.join(", ");

        // Map to the corresponding stdlib function
        let result = match name {
            // Most functions match directly
            "upcase" | "downcase" | "capitalize" | "strip" | "split" | "join" | "truncate"
            | "replace" | "abs" | "ceil" | "floor" | "round" | "plus" | "minus" | "times"
            | "divided_by" | "max" | "min" | "size" | "first" | "last" | "contains" | "sum"
            | "avg" | "sort" | "keys" | "values" | "reverse" | "at" | "choose" | "if_then_else"
            | "is_number" | "is_string" | "is_boolean" | "is_nil" | "is_array"
            | "is_dictionary" | "coalesce" | "default" => {
                format!("{}(&{})?", name, args_str)
            }

            // Special case for modulo (function name vs operator)
            "modulo" => {
                format!("modulo_fn(&{})?", args_str)
            }

            _ => {
                return Err(TranspileError::UnsupportedExpression(format!(
                    "Unknown function: {}",
                    name
                )));
            }
        };

        Ok(result)
    }

    /// Transpile a let binding
    fn transpile_let(
        &mut self,
        name: &str,
        value: &Expr,
        body: &Expr,
    ) -> Result<String, TranspileError> {
        let value_code = self.transpile_expr(value)?;

        let mut output = String::new();
        write!(output, "{{")?;
        write!(output, " let mut new_context = context.clone();")?;
        write!(
            output,
            " new_context.insert({:?}.to_string(), {});",
            name, value_code
        )?;

        // Temporarily use new_context for the body
        let old_body = self.transpile_expr(body)?;
        // Replace context references in body with new_context
        let body_code = old_body.replace("context", "&new_context");

        write!(output, " {}", body_code)?;
        write!(output, " }}")?;

        Ok(output)
    }

    /// Transpile an if expression
    fn transpile_if(
        &mut self,
        condition: &Expr,
        then_branch: &Expr,
        else_branch: &Expr,
    ) -> Result<String, TranspileError> {
        let cond_code = self.transpile_expr(condition)?;
        let then_code = self.transpile_expr(then_branch)?;
        let else_code = self.transpile_expr(else_branch)?;

        let mut output = String::new();
        write!(output, "{{")?;
        write!(output, " let cond_value = {};", cond_code)?;
        write!(output, " let is_truthy = match cond_value {{ Value::Boolean(b) => b, Value::Nil => false, _ => true }};")?;
        write!(
            output,
            " if is_truthy {{ {} }} else {{ {} }}",
            then_code, else_code
        )?;
        write!(output, " }}")?;

        Ok(output)
    }

    /// Transpile a binary operation
    fn transpile_binary(
        &mut self,
        op: BinaryOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<String, TranspileError> {
        let left_code = self.transpile_expr(left)?;
        let right_code = self.transpile_expr(right)?;

        let op_fn = match op {
            BinaryOp::Add => "add",
            BinaryOp::Subtract => "subtract",
            BinaryOp::Multiply => "multiply",
            BinaryOp::Divide => "divide",
            BinaryOp::Modulo => "modulo",
            BinaryOp::Power => "power",
            BinaryOp::Equal => "equal",
            BinaryOp::NotEqual => "not_equal",
            BinaryOp::Less => "less_than",
            BinaryOp::Greater => "greater_than",
            BinaryOp::LessEqual => "less_than_or_equal",
            BinaryOp::GreaterEqual => "greater_than_or_equal",
            BinaryOp::And => "logical_and",
            BinaryOp::Or => "logical_or",
        };

        // Equal and not_equal don't return Result
        if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
            Ok(format!("{}(&{}, &{})", op_fn, left_code, right_code))
        } else {
            Ok(format!("{}(&{}, &{})?", op_fn, left_code, right_code))
        }
    }

    /// Transpile a unary operation
    fn transpile_unary(&mut self, op: UnaryOp, operand: &Expr) -> Result<String, TranspileError> {
        let operand_code = self.transpile_expr(operand)?;

        match op {
            UnaryOp::Not => Ok(format!("logical_not(&{})", operand_code)),
            UnaryOp::Negate => {
                let mut output = String::new();
                write!(output, "{{")?;
                write!(output, " let val = {};", operand_code)?;
                write!(output, " match val {{ Value::Number(n) => Value::Number(-n), _ => return Err(\"Type error: expected Number\".into()) }}")?;
                write!(output, " }}")?;
                Ok(output)
            }
        }
    }

    /// Transpile a pipe expression
    fn transpile_pipe(&mut self, left: &Expr, right: &Expr) -> Result<String, TranspileError> {
        let left_code = self.transpile_expr(left)?;

        match right {
            Expr::FunctionCall { name, args } => {
                reject_unsupported_numeric(name, args.len() + 1)?;
                // Prepend the left value as the first argument
                let mut all_args = vec![left_code];
                for arg in args {
                    all_args.push(self.transpile_expr(arg)?);
                }

                let args_str = all_args.join(", ");

                // Map to the corresponding stdlib function
                let result = match name.as_str() {
                    "upcase" | "downcase" | "capitalize" | "strip" | "split" | "join"
                    | "truncate" | "replace" | "abs" | "ceil" | "floor" | "round" | "plus"
                    | "minus" | "times" | "divided_by" | "max" | "min" | "size" | "first"
                    | "last" | "contains" | "sum" | "avg" | "sort" | "keys" | "values"
                    | "reverse" | "at" | "choose" | "if_then_else" | "is_number" | "is_string"
                    | "is_boolean" | "is_nil" | "is_array" | "is_dictionary" | "coalesce"
                    | "default" => {
                        format!("{}(&{})?", name, args_str)
                    }
                    "modulo" => {
                        format!("modulo_fn(&{})?", args_str)
                    }
                    _ => {
                        return Err(TranspileError::UnsupportedExpression(format!(
                            "Unknown function in pipe: {}",
                            name
                        )));
                    }
                };

                Ok(result)
            }
            Expr::Variable(path) if path.len() == 1 => {
                // Simple function name without args
                let name = &path[0];
                let result = match name.as_str() {
                    "upcase" | "downcase" | "capitalize" | "strip" | "size" | "first" | "last"
                    | "sum" | "avg" | "sort" | "keys" | "values" | "reverse" | "is_number"
                    | "is_string" | "is_boolean" | "is_nil" | "is_array" | "is_dictionary" => {
                        format!("{}(&{})?", name, left_code)
                    }
                    _ => {
                        return Err(TranspileError::UnsupportedExpression(format!(
                            "Unknown function in pipe: {}",
                            name
                        )));
                    }
                };
                Ok(result)
            }
            _ => Err(TranspileError::UnsupportedExpression(
                "Pipe target must be a function call or function name".to_string(),
            )),
        }
    }
}

impl Default for Transpiler {
    fn default() -> Self {
        Self::new()
    }
}

/// Reject the fixed-point functions this backend cannot emit yet.
///
/// The interpreter supports `quantize`, `numeric`, `scale` and a rounding
/// mode on `round`. Emitting them as ordinary calls would either reference a
/// function that does not exist in the target or silently drop the mode, so
/// refuse them until the Rust runtime has equivalents.
fn reject_unsupported_numeric(name: &str, arg_count: usize) -> Result<(), TranspileError> {
    let what = match (name, arg_count) {
        ("quantize" | "numeric" | "scale", _) => format!("{}()", name),
        ("round", 3) => "round() with a rounding mode".to_string(),
        _ => return Ok(()),
    };
    Err(TranspileError::UnsupportedExpression(format!(
        "{} is not yet supported by the Rust transpiler",
        what
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transpile_number() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Number(42.0);
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::Number(42)"));
    }

    #[test]
    fn test_transpile_string() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::String("hello".to_string());
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::String"));
        assert!(result.contains("hello"));
    }

    #[test]
    fn test_transpile_boolean() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Boolean(true);
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::Boolean(true)"));
    }

    #[test]
    fn test_transpile_nil() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Nil;
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::Nil"));
    }

    #[test]
    fn test_transpile_symbol() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Symbol("approve".to_string());
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::Symbol"));
        assert!(result.contains("approve"));
    }

    #[test]
    fn test_transpile_array() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Array(vec![
            Expr::Number(1.0),
            Expr::Number(2.0),
            Expr::Number(3.0),
        ]);
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("Value::Array"));
        assert!(result.contains("vec!"));
    }

    #[test]
    fn test_transpile_variable() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Variable(vec!["driver".to_string(), "age".to_string()]);
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("driver"));
        assert!(result.contains("age"));
    }

    #[test]
    fn test_transpile_function_call() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::FunctionCall {
            name: "upcase".to_string(),
            args: vec![Expr::String("hello".to_string())],
        };
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("upcase"));
    }

    #[test]
    fn test_transpile_binary_op() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::Binary {
            op: BinaryOp::Add,
            left: Box::new(Expr::Number(2.0)),
            right: Box::new(Expr::Number(3.0)),
        };
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("add"));
    }

    #[test]
    fn test_transpile_if() {
        let mut transpiler = Transpiler::new();
        let expr = Expr::If {
            condition: Box::new(Expr::Boolean(true)),
            then_branch: Box::new(Expr::Number(1.0)),
            else_branch: Box::new(Expr::Number(2.0)),
        };
        let result = transpiler.transpile(&expr).unwrap();
        assert!(result.contains("is_truthy"));
    }

    /// Transpile source text and return the single generated `Ok(...)` line,
    /// without the indentation and the `Ok(` / `)` wrapper.
    fn body(source: &str) -> String {
        let expr = amoskeag_parser::parse(source).unwrap();
        let rust = Transpiler::new().transpile(&expr).unwrap();
        let line = rust
            .lines()
            .find(|l| l.trim_start().starts_with("Ok("))
            .unwrap()
            .trim_start();
        line["Ok(".len()..line.len() - 1].to_string()
    }

    fn transpile_err(expr: &Expr) -> String {
        match Transpiler::new().transpile(expr) {
            Err(TranspileError::UnsupportedExpression(msg)) => msg,
            other => panic!("expected UnsupportedExpression, got {:?}", other),
        }
    }

    const VAR_X: &str =
        "{let mut current = context.get(\"x\").cloned().unwrap_or(Value::Nil); current}";

    #[test]
    fn test_transpile_full_output() {
        let rust = Transpiler::new().transpile(&Expr::Nil).unwrap();
        assert_eq!(
            rust,
            "use amoskeag_stdlib_operators::{Value, *};\n\
             use amoskeag_stdlib_functions::*;\n\
             use std::collections::HashMap;\n\
             \n\
             pub fn evaluate(context: &HashMap<String, Value>) -> Result<Value, Box<dyn std::error::Error>> {\n    \
             Ok(Value::Nil)\n\
             }\n"
        );
    }

    #[test]
    fn test_default_config() {
        let config = TranspilerConfig::default();
        assert!(config.type_checking);
        assert!(config.add_comments);
        assert_eq!(config.indent, "    ");
    }

    #[test]
    fn test_with_config_custom_indent() {
        let config = TranspilerConfig {
            indent: "\t".to_string(),
            ..Default::default()
        };
        let rust = Transpiler::with_config(config)
            .transpile(&Expr::Boolean(false))
            .unwrap();
        assert!(rust.contains("\n\tOk(Value::Boolean(false))\n"));
    }

    #[test]
    fn test_default_transpiler_matches_new() {
        let expr = Expr::Integer(7);
        let a = Transpiler::default().transpile(&expr).unwrap();
        let b = Transpiler::new().transpile(&expr).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn test_transpiler_reusable() {
        let mut transpiler = Transpiler::new();
        let first = transpiler.transpile(&Expr::Integer(1)).unwrap();
        let second = transpiler.transpile(&Expr::Integer(1)).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn test_transpile_literals_exact() {
        assert_eq!(body("42"), "Value::Integer(42)");
        assert_eq!(body("3.5"), "Value::Number(3.5)");
        assert_eq!(
            body("1.50d"),
            "Value::Decimal(\"1.50\".parse::<Decimal>().unwrap())"
        );
        assert_eq!(body("true"), "Value::Boolean(true)");
        assert_eq!(body("false"), "Value::Boolean(false)");
        assert_eq!(body("nil"), "Value::Nil");
        assert_eq!(body(":approve"), "Value::Symbol(\"approve\".to_string())");
        assert_eq!(body("\"hello\""), "Value::String(\"hello\".to_string())");
    }

    #[test]
    fn test_transpile_negative_integer_literal_ast() {
        let mut transpiler = Transpiler::new();
        let rust = transpiler.transpile(&Expr::Integer(-9)).unwrap();
        assert!(rust.contains("Ok(Value::Integer(-9))"));
    }

    #[test]
    fn test_transpile_string_escaping() {
        assert_eq!(
            body(r#""a\"b\\c\nd\te\rf""#),
            r#"Value::String("a\"b\\c\nd\te\rf".to_string())"#
        );
    }

    #[test]
    fn test_transpile_string_unicode() {
        assert_eq!(
            body("\"héllo ☃ 😀\""),
            "Value::String(\"héllo ☃ 😀\".to_string())"
        );
    }

    #[test]
    fn test_transpile_string_control_char_ast() {
        let mut transpiler = Transpiler::new();
        let rust = transpiler
            .transpile(&Expr::String("a\u{1}b".to_string()))
            .unwrap();
        assert!(rust.contains(r#"Value::String("a\u{1}b".to_string())"#));
    }

    #[test]
    fn test_transpile_symbol_exact() {
        let mut transpiler = Transpiler::new();
        let rust = transpiler
            .transpile(&Expr::Symbol("approve".to_string()))
            .unwrap();
        assert!(rust.contains("Ok(Value::Symbol(\"approve\".to_string()))"));
    }

    #[test]
    fn test_transpile_array_exact() {
        assert_eq!(body("[]"), "Value::Array(vec![])");
        assert_eq!(
            body("[1, \"a\", [true]]"),
            "Value::Array(vec![Value::Integer(1), Value::String(\"a\".to_string()), \
             Value::Array(vec![Value::Boolean(true)])])"
        );
    }

    #[test]
    fn test_transpile_dictionary_exact() {
        assert_eq!(
            body("{}"),
            "{let mut map = HashMap::new(); Value::Dictionary(map)}"
        );
        assert_eq!(
            body(r#"{a: 1, "b c": "x"}"#),
            "{let mut map = HashMap::new(); \
             map.insert(\"a\".to_string(), Value::Integer(1)); \
             map.insert(\"b c\".to_string(), Value::String(\"x\".to_string())); \
             Value::Dictionary(map)}"
        );
    }

    #[test]
    fn test_transpile_dictionary_key_escaping() {
        assert_eq!(
            body(r#"{"a\"b": nil}"#),
            "{let mut map = HashMap::new(); \
             map.insert(\"a\\\"b\".to_string(), Value::Nil); \
             Value::Dictionary(map)}"
        );
    }

    #[test]
    fn test_transpile_simple_variable_exact() {
        assert_eq!(body("x"), VAR_X);
    }

    #[test]
    fn test_transpile_nested_variable_exact() {
        assert_eq!(
            body("a.b.c"),
            "{let mut current = context.get(\"a\").cloned().unwrap_or(Value::Nil); \
             current = match current { Value::Dictionary(ref map) => map.get(\"b\").cloned().unwrap_or(Value::Nil), _ => Value::Nil }; \
             current = match current { Value::Dictionary(ref map) => map.get(\"c\").cloned().unwrap_or(Value::Nil), _ => Value::Nil }; \
             current}"
        );
    }

    #[test]
    fn test_transpile_empty_variable_path() {
        let mut transpiler = Transpiler::new();
        let rust = transpiler.transpile(&Expr::Variable(vec![])).unwrap();
        assert!(rust.contains("Ok(Value::Nil)"));
    }

    #[test]
    fn test_transpile_if_exact() {
        assert_eq!(
            body("if true then 1 else 2 end"),
            "{ let cond_value = Value::Boolean(true); \
             let is_truthy = match cond_value { Value::Boolean(b) => b, Value::Nil => false, _ => true }; \
             if is_truthy { Value::Integer(1) } else { Value::Integer(2) } }"
        );
    }

    #[test]
    fn test_transpile_nested_if() {
        let out = body("if a then 1 else if b then 2 else 3 end end");
        assert_eq!(out.matches("let is_truthy").count(), 2);
        assert!(out.ends_with(
            "if is_truthy { Value::Integer(1) } else { { let cond_value = \
             {let mut current = context.get(\"b\").cloned().unwrap_or(Value::Nil); current}; \
             let is_truthy = match cond_value { Value::Boolean(b) => b, Value::Nil => false, _ => true }; \
             if is_truthy { Value::Integer(2) } else { Value::Integer(3) } } } }"
        ));
    }

    #[test]
    fn test_transpile_let_binds_value() {
        let out = body("let x = 5 in 1");
        assert_eq!(
            out,
            "{ let mut new_context = context.clone(); \
             new_context.insert(\"x\".to_string(), Value::Integer(5)); \
             Value::Integer(1) }"
        );
    }

    #[test]
    fn test_transpile_binary_operators_exact() {
        let cases = [
            ("1 + 2", "add", true),
            ("1 - 2", "subtract", true),
            ("1 * 2", "multiply", true),
            ("1 / 2", "divide", true),
            ("1 % 2", "modulo", true),
            ("1 ^ 2", "power", true),
            ("1 == 2", "equal", false),
            ("1 != 2", "not_equal", false),
            ("1 < 2", "less_than", true),
            ("1 > 2", "greater_than", true),
            ("1 <= 2", "less_than_or_equal", true),
            ("1 >= 2", "greater_than_or_equal", true),
            ("1 and 2", "logical_and", true),
            ("1 or 2", "logical_or", true),
        ];
        for (source, op_fn, fallible) in cases {
            let expected = format!(
                "{}(&Value::Integer(1), &Value::Integer(2)){}",
                op_fn,
                if fallible { "?" } else { "" }
            );
            assert_eq!(body(source), expected, "source: {}", source);
        }
    }

    #[test]
    fn test_transpile_nested_binary_precedence() {
        assert_eq!(
            body("1 + 2 * 3"),
            "add(&Value::Integer(1), &multiply(&Value::Integer(2), &Value::Integer(3))?)?"
        );
    }

    #[test]
    fn test_transpile_unary_not() {
        assert_eq!(body("not x"), format!("logical_not(&{})", VAR_X));
    }

    #[test]
    fn test_transpile_unary_negate() {
        assert_eq!(
            body("-x"),
            format!(
                "{{ let val = {}; match val {{ Value::Number(n) => Value::Number(-n), \
                 _ => return Err(\"Type error: expected Number\".into()) }} }}",
                VAR_X
            )
        );
    }

    #[test]
    fn test_transpile_single_arg_stdlib_functions() {
        let names = [
            "upcase",
            "downcase",
            "capitalize",
            "strip",
            "abs",
            "ceil",
            "floor",
            "round",
            "size",
            "first",
            "last",
            "sum",
            "avg",
            "sort",
            "keys",
            "values",
            "reverse",
            "is_number",
            "is_string",
            "is_boolean",
            "is_nil",
            "is_array",
            "is_dictionary",
        ];
        for name in names {
            assert_eq!(
                body(&format!("{}(x)", name)),
                format!("{}(&{})?", name, VAR_X),
                "function: {}",
                name
            );
        }
    }

    #[test]
    fn test_transpile_multi_arg_stdlib_names_accepted() {
        // Only the name mapping is asserted here; see the single-arg test for
        // the exact call shape.
        let names = [
            "split",
            "join",
            "truncate",
            "replace",
            "plus",
            "minus",
            "times",
            "divided_by",
            "max",
            "min",
            "contains",
            "at",
            "choose",
            "if_then_else",
            "coalesce",
            "default",
        ];
        for name in names {
            let out = body(&format!("{}(x, 1)", name));
            assert!(
                out.starts_with(&format!("{}(&{}", name, VAR_X)),
                "function: {} -> {}",
                name,
                out
            );
        }
        assert!(body("modulo(x, 2)").starts_with(&format!("modulo_fn(&{}", VAR_X)));
    }

    #[test]
    fn test_transpile_unknown_function_errors() {
        let expr = Expr::FunctionCall {
            name: "mystery".to_string(),
            args: vec![Expr::Integer(1)],
        };
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
    }

    #[test]
    fn test_transpile_unknown_function_error_propagates_from_nested() {
        let expr = amoskeag_parser::parse("[1, if true then mystery(1) else 2 end]").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
        let expr = amoskeag_parser::parse("{a: mystery(1)}").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
        let expr = amoskeag_parser::parse("let x = mystery(1) in x").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
        let expr = amoskeag_parser::parse("1 + mystery(1)").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
        let expr = amoskeag_parser::parse("not mystery(1)").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
        let expr = amoskeag_parser::parse("upcase(mystery(1))").unwrap();
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
    }

    #[test]
    fn test_transpile_parsed_pipe_becomes_call() {
        assert_eq!(body("x | upcase"), format!("upcase(&{})?", VAR_X));
    }

    fn pipe(left: Expr, right: Expr) -> Expr {
        Expr::Pipe {
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    #[test]
    fn test_transpile_pipe_ast_into_function_call() {
        let expr = pipe(
            Expr::String("hi".to_string()),
            Expr::FunctionCall {
                name: "upcase".to_string(),
                args: vec![],
            },
        );
        let rust = Transpiler::new().transpile(&expr).unwrap();
        assert!(rust.contains("Ok(upcase(&Value::String(\"hi\".to_string()))?)"));
    }

    #[test]
    fn test_transpile_pipe_ast_into_modulo_call() {
        let expr = pipe(
            Expr::Integer(5),
            Expr::FunctionCall {
                name: "modulo".to_string(),
                args: vec![],
            },
        );
        let rust = Transpiler::new().transpile(&expr).unwrap();
        assert!(rust.contains("Ok(modulo_fn(&Value::Integer(5))?)"));
    }

    #[test]
    fn test_transpile_pipe_ast_into_bare_name() {
        for name in ["upcase", "size", "reverse", "is_nil"] {
            let expr = pipe(Expr::Integer(1), Expr::Variable(vec![name.to_string()]));
            let rust = Transpiler::new().transpile(&expr).unwrap();
            assert!(
                rust.contains(&format!("Ok({}(&Value::Integer(1))?)", name)),
                "function: {}",
                name
            );
        }
    }

    #[test]
    fn test_transpile_pipe_ast_unknown_function_call() {
        let expr = pipe(
            Expr::Integer(1),
            Expr::FunctionCall {
                name: "mystery".to_string(),
                args: vec![Expr::Integer(2)],
            },
        );
        assert_eq!(transpile_err(&expr), "Unknown function in pipe: mystery");
    }

    #[test]
    fn test_transpile_pipe_ast_unknown_bare_name() {
        // Bare-name pipes only accept single-argument functions.
        let expr = pipe(
            Expr::Integer(1),
            Expr::Variable(vec!["truncate".to_string()]),
        );
        assert_eq!(transpile_err(&expr), "Unknown function in pipe: truncate");
    }

    #[test]
    fn test_transpile_pipe_ast_invalid_target() {
        let expected = "Pipe target must be a function call or function name";
        let expr = pipe(Expr::Integer(1), Expr::Integer(2));
        assert_eq!(transpile_err(&expr), expected);
        let expr = pipe(
            Expr::Integer(1),
            Expr::Variable(vec!["a".to_string(), "b".to_string()]),
        );
        assert_eq!(transpile_err(&expr), expected);
    }

    #[test]
    fn test_transpile_pipe_ast_error_in_left_side() {
        let expr = pipe(
            Expr::FunctionCall {
                name: "mystery".to_string(),
                args: vec![],
            },
            Expr::Variable(vec!["upcase".to_string()]),
        );
        assert_eq!(transpile_err(&expr), "Unknown function: mystery");
    }

    #[test]
    fn test_transpile_error_display() {
        let err = TranspileError::UnsupportedExpression("x".to_string());
        assert_eq!(err.to_string(), "Unsupported expression: x");
        let err = TranspileError::from(std::fmt::Error);
        assert_eq!(
            err.to_string(),
            "Formatting error: an error occurred when formatting an argument"
        );
    }

    #[test]
    fn test_transpile_fixed_point_functions_unsupported() {
        for source in [
            "quantize(1.5d, 2)",
            "numeric(1.5d, 6, 2)",
            "scale(1.5d)",
            "round(2.5d, 0, :half_even)",
        ] {
            let msg = transpile_err(&amoskeag_parser::parse(source).unwrap());
            assert!(
                msg.contains("not yet supported by the Rust transpiler"),
                "{}",
                msg
            );
        }
        // A pipe counts its left side as the first argument.
        let piped = pipe(
            Expr::Decimal("2.5".parse().unwrap()),
            Expr::FunctionCall {
                name: "round".to_string(),
                args: vec![Expr::Integer(0), Expr::Symbol("half_even".to_string())],
            },
        );
        assert!(transpile_err(&piped).contains("round() with a rounding mode"));
    }
}
