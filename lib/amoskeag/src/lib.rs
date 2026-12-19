//! Amoskeag: A Purely Functional, Statically-Validated Evaluation Language
//!
//! This is the main crate that provides the compile and evaluate API for Amoskeag programs.
//! It combines the lexer, parser, and standard library to provide a complete execution environment.

pub mod backend;

use amoskeag_lexer::Lexer;
use amoskeag_parser::{BinaryOp, Expr, Parser, UnaryOp};
use amoskeag_stdlib_functions::FunctionError;
use amoskeag_stdlib_operators::{OperatorError, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use thiserror::Error;

// Re-export the Value type for convenience
pub use amoskeag_stdlib_operators::Value as AmoskeagValue;

// Re-export backend types
pub use backend::{
    Backend, BackendCapabilities, BackendError, BackendRegistry, BackendResult, PerformanceTier,
};

/// Errors that can occur during compilation
#[derive(Error, Debug)]
pub enum CompileError {
    #[error("Lexer error: {0}")]
    LexerError(String),

    #[error("Parser error: {0}")]
    ParserError(String),

    #[error("Symbol '{symbol}' is not defined in the execution contract")]
    UndefinedSymbol { symbol: String },

    #[error("Function '{function}' is not defined")]
    UndefinedFunction { function: String },

    #[error("Function '{function}' expects {expected} arguments, but {actual} were provided")]
    ArityMismatch {
        function: String,
        expected: String,
        actual: usize,
    },

    #[error("Unknown rounding mode ':{mode}'; expected one of :half_up, :half_even, :half_down, :up, :down, :ceiling, :floor")]
    UnknownRoundingMode { mode: String },
}

/// Errors that can occur during evaluation
#[derive(Error, Debug)]
pub enum EvalError {
    #[error("Variable '{0}' not found")]
    VariableNotFound(String),

    #[error("Operator error: {0}")]
    OperatorError(#[from] OperatorError),

    #[error("Function error: {0}")]
    FunctionError(#[from] FunctionError),

    #[error("Type error: expected {expected}, got {got}")]
    TypeError { expected: String, got: String },

    #[error("Invalid dictionary key: {0}")]
    InvalidDictionaryKey(String),
}

/// A compiled Amoskeag program, ready for evaluation
pub struct CompiledProgram {
    ast: Expr,
    #[allow(dead_code)]
    symbols: HashSet<String>,
}

impl CompiledProgram {
    /// Get the AST of the compiled program
    ///
    /// This is useful for backends that need direct access to the AST
    pub fn ast(&self) -> &Expr {
        &self.ast
    }
}

/// The execution context for evaluating an Amoskeag program
///
/// Locals form a parent-pointer scope chain rather than a flat map: each `let`
/// pushes a single binding whose parent is the enclosing scope. Binding is
/// therefore O(1) in both time and memory regardless of how many bindings are
/// already in scope.
///
/// The earlier design cloned the whole local map and the whole data map on
/// every binding. Because `let` nests -- the body of each binding is the rest
/// of the program -- all of those copies stayed live on the evaluation stack
/// at once, making peak memory quadratic in the number of bindings and
/// multiplying it again by the size of the values held. A few hundred bindings
/// of a modest array reached multiple gigabytes from a source file of a few
/// kilobytes.
///
/// Lookup walks the chain from innermost to outermost, so a later binding of
/// the same name shadows an earlier one, matching the previous `insert`
/// behaviour.
pub struct Context {
    /// The innermost local binding, if any. Each scope points at its parent.
    locals: Option<Rc<Scope>>,
    /// The data dictionary (implicit context), shared rather than copied.
    data: Rc<HashMap<String, Value>>,
}

/// A single local binding and a pointer to the scope enclosing it.
struct Scope {
    name: String,
    value: Value,
    parent: Option<Rc<Scope>>,
}

impl Context {
    /// Create a new context with the given data
    pub fn new(data: HashMap<String, Value>) -> Self {
        Self {
            locals: None,
            data: Rc::new(data),
        }
    }

    /// Create a child context with a new local binding
    ///
    /// Shares the parent's scope chain and data map instead of copying them,
    /// so this is O(1) rather than O(size of the environment).
    fn with_local(&self, name: String, value: Value) -> Self {
        Self {
            locals: Some(Rc::new(Scope {
                name,
                value,
                parent: self.locals.clone(),
            })),
            data: Rc::clone(&self.data),
        }
    }

    /// Find a local binding by name, innermost first.
    fn lookup_local(&self, name: &str) -> Option<&Value> {
        let mut scope = self.locals.as_deref();
        while let Some(s) = scope {
            if s.name == name {
                return Some(&s.value);
            }
            scope = s.parent.as_deref();
        }
        None
    }

    /// Look up a variable in the context
    /// Resolution order: locals -> data -> nil
    ///
    /// # Safety
    /// This method implements safe navigation - it never fails,
    /// returning Nil for undefined variables instead of an error.
    fn lookup(&self, name: &str) -> Value {
        debug_assert!(!name.is_empty(), "lookup() called with empty name");

        // 1. Check local scope
        if let Some(value) = self.lookup_local(name) {
            return value.clone();
        }

        // 2. Check data dictionary
        if let Some(value) = self.data.get(name) {
            return value.clone();
        }

        // 3. Return nil if not found (safe navigation)
        Value::Nil
    }

    fn contains(&self, name: &str) -> bool {
        debug_assert!(!name.is_empty(), "contains() called with empty name");
        self.lookup_local(name).is_some() || self.data.contains_key(name)
    }
}

impl Drop for Context {
    /// Unlink the scope chain iteratively.
    ///
    /// The derived drop would recurse once per enclosing scope, so a program
    /// with many bindings would overflow the stack while tearing its own
    /// environment down -- reintroducing the crash this type exists to avoid.
    fn drop(&mut self) {
        let mut current = self.locals.take();
        while let Some(scope) = current {
            // Only the last reference may unlink, otherwise a live child
            // context still needs the chain intact.
            match Rc::try_unwrap(scope) {
                Ok(mut s) => current = s.parent.take(),
                Err(_) => break,
            }
        }
    }
}

/// Compile an Amoskeag program with static validation
///
/// # Arguments
///
/// * `source` - The source code to compile
/// * `symbols` - The list of valid symbol literals for this program
///
/// # Returns
///
/// A compiled program or a compilation error
pub fn compile(source: &str, symbols: &[&str]) -> Result<CompiledProgram, CompileError> {
    // Parse the source code
    let mut lexer = Lexer::new(source);
    let tokens = lexer
        .tokenize()
        .map_err(|e| CompileError::LexerError(e.to_string()))?;

    let mut parser = Parser::new(tokens);
    let ast = parser
        .parse()
        .map_err(|e| CompileError::ParserError(e.to_string()))?;

    // Build the symbol table
    let symbol_table: HashSet<String> = symbols.iter().map(|s| s.to_string()).collect();

    // Validate symbols and functions in the AST
    validate_ast(&ast, &symbol_table)?;

    Ok(CompiledProgram {
        ast,
        symbols: symbol_table,
    })
}

/// Validate the AST for undefined symbols and functions
fn validate_ast(expr: &Expr, symbols: &HashSet<String>) -> Result<(), CompileError> {
    match expr {
        Expr::Symbol(s) => {
            if !symbols.contains(s) {
                return Err(CompileError::UndefinedSymbol { symbol: s.clone() });
            }
            Ok(())
        }

        Expr::Array(exprs) => {
            for e in exprs {
                validate_ast(e, symbols)?;
            }
            Ok(())
        }

        Expr::Dictionary(pairs) => {
            for (_, e) in pairs {
                validate_ast(e, symbols)?;
            }
            Ok(())
        }

        Expr::FunctionCall { name, args } => {
            // Validate function exists and has correct arity
            validate_function_call(name, args.len())?;

            // Validate arguments
            let mode_index = rounding_mode_arg_index(name, args.len());
            for (i, arg) in args.iter().enumerate() {
                match arg {
                    Expr::Symbol(mode) if Some(i) == mode_index => validate_rounding_mode(mode)?,
                    _ => validate_ast(arg, symbols)?,
                }
            }
            Ok(())
        }

        Expr::Let { value, body, .. } => {
            validate_ast(value, symbols)?;
            validate_ast(body, symbols)?;
            Ok(())
        }

        Expr::If {
            condition,
            then_branch,
            else_branch,
        } => {
            validate_ast(condition, symbols)?;
            validate_ast(then_branch, symbols)?;
            validate_ast(else_branch, symbols)?;
            Ok(())
        }

        Expr::Binary { left, right, .. } => {
            validate_ast(left, symbols)?;
            validate_ast(right, symbols)?;
            Ok(())
        }

        Expr::Unary { operand, .. } => validate_ast(operand, symbols),

        Expr::Pipe { left, right } => {
            validate_ast(left, symbols)?;
            validate_ast(right, symbols)?;
            Ok(())
        }

        // Literals and variables don't need validation
        Expr::Number(_)
        | Expr::Decimal(_)
        | Expr::Integer(_)
        | Expr::String(_)
        | Expr::Boolean(_)
        | Expr::Nil
        | Expr::Variable(_) => Ok(()),
    }
}

/// Position of the optional rounding-mode argument, when the call has one.
fn rounding_mode_arg_index(name: &str, arg_count: usize) -> Option<usize> {
    match (name, arg_count) {
        ("round", 3) | ("quantize", 3) => Some(2),
        ("numeric", 4) => Some(3),
        _ => None,
    }
}

/// Check a literal rounding mode such as `:half_even`.
///
/// Rounding modes are part of the language rather than of a host's execution
/// contract, so they are checked against the fixed list of mode names instead
/// of the contract's symbols. A misspelled mode is still a compile error.
fn validate_rounding_mode(mode: &str) -> Result<(), CompileError> {
    amoskeag_stdlib_functions::RoundingMode::from_value(&Value::Symbol(mode.to_string()))
        .map(|_| ())
        .map_err(|_| CompileError::UnknownRoundingMode {
            mode: mode.to_string(),
        })
}

/// Validate a function call (existence and arity)
fn validate_function_call(name: &str, arg_count: usize) -> Result<(), CompileError> {
    // Define function signatures (name -> (min_args, max_args))
    // For variadic functions, min and max are different
    let function_signatures: HashMap<&str, (usize, usize)> = [
        // String functions
        ("upcase", (1, 1)),
        ("downcase", (1, 1)),
        ("capitalize", (1, 1)),
        ("strip", (1, 1)),
        ("split", (2, 2)),
        ("join", (2, 2)),
        ("truncate", (2, 2)),
        ("replace", (3, 3)),
        // Numeric type conversions
        ("Decimal", (1, 1)),
        ("is_decimal", (1, 1)),
        ("is_integer", (1, 1)),
        ("Number", (1, 1)),
        ("Integer", (1, 1)),
        // Numeric functions
        ("abs", (1, 1)),
        ("ceil", (1, 1)),
        ("floor", (1, 1)),
        ("round", (1, 3)),
        ("quantize", (2, 3)),
        ("numeric", (3, 4)),
        ("scale", (1, 1)),
        ("plus", (2, 2)),
        ("minus", (2, 2)),
        ("times", (2, 2)),
        ("divided_by", (2, 2)),
        ("modulo", (2, 2)),
        ("max", (2, 2)),
        ("min", (2, 2)),
        ("array_min", (1, 1)),
        ("array_max", (1, 1)),
        ("power", (2, 2)),
        ("sqrt", (1, 1)),
        ("log", (1, 1)),
        ("log10", (1, 1)),
        ("ln", (1, 1)),
        // Collection functions
        ("size", (1, 1)),
        ("first", (1, 1)),
        ("last", (1, 1)),
        ("contains", (2, 2)),
        ("sum", (1, 1)),
        ("avg", (1, 1)),
        ("sort", (1, 1)),
        ("keys", (1, 1)),
        ("values", (1, 1)),
        ("reverse", (1, 1)),
        ("at", (2, 2)),
        ("uniq", (1, 1)),
        ("group_by", (2, 2)),
        ("map", (2, 2)),
        // Logic functions
        ("choose", (2, 2)),
        ("if_then_else", (3, 3)),
        ("is_number", (1, 1)),
        ("is_string", (1, 1)),
        ("is_boolean", (1, 1)),
        ("is_nil", (1, 1)),
        ("is_array", (1, 1)),
        ("is_dictionary", (1, 1)),
        ("coalesce", (2, 2)),
        ("default", (2, 2)),
        // Financial functions - Time Value of Money
        ("pmt", (4, 4)),
        ("pv", (3, 3)),
        ("fv", (4, 4)),
        ("nper", (3, 3)),
        ("rate", (3, 3)),
        // Financial functions - Investment Analysis
        ("npv", (2, 2)),
        ("irr", (1, 1)),
        ("mirr", (3, 3)),
        // Financial functions - Depreciation
        ("sln", (3, 3)),
        ("ddb", (4, 4)),
        ("db", (5, 5)),
        // Financial functions - Payment Components
        ("ipmt", (5, 5)),
        ("ppmt", (5, 5)),
        ("cumipmt", (6, 6)),
        ("cumprinc", (6, 6)),
        // Financial functions - Interest Rate Conversion
        ("effect", (2, 2)),
        ("nominal", (2, 2)),
        // Date functions
        ("date_now", (0, 0)),
        ("date_format", (2, 2)),
        ("date_trunc", (1, 1)),
        ("date_parse", (1, 1)),
    ]
    .iter()
    .cloned()
    .collect();

    if let Some((min_args, max_args)) = function_signatures.get(name) {
        if arg_count < *min_args || arg_count > *max_args {
            let expected = if min_args == max_args {
                format!("{}", min_args)
            } else {
                format!("{}-{}", min_args, max_args)
            };
            return Err(CompileError::ArityMismatch {
                function: name.to_string(),
                expected,
                actual: arg_count,
            });
        }
        Ok(())
    } else {
        Err(CompileError::UndefinedFunction {
            function: name.to_string(),
        })
    }
}

/// Evaluate a compiled Amoskeag program
///
/// # Arguments
///
/// * `program` - The compiled program to evaluate
/// * `data` - The data dictionary (execution context)
///
/// # Returns
///
/// The result of the evaluation
pub fn evaluate(
    program: &CompiledProgram,
    data: &HashMap<String, Value>,
) -> Result<Value, EvalError> {
    let context = Context::new(data.clone());
    eval_expr(&program.ast, &context)
}

/// Evaluate an expression in a given context
///
/// This function is public to allow backend implementations to use it directly.
pub fn eval_expr(expr: &Expr, context: &Context) -> Result<Value, EvalError> {
    match expr {
        // Literals
        Expr::Number(n) => Ok(Value::Number(*n)),
        Expr::Decimal(d) => Ok(Value::Decimal(*d)),
        Expr::Integer(i) => Ok(Value::Integer(*i)),
        Expr::String(s) => Ok(Value::String(s.clone())),
        Expr::Boolean(b) => Ok(Value::Boolean(*b)),
        Expr::Nil => Ok(Value::Nil),
        Expr::Symbol(s) => Ok(Value::Symbol(s.clone())),

        // Array literal
        Expr::Array(exprs) => {
            let mut values = Vec::new();
            for e in exprs {
                values.push(eval_expr(e, context)?);
            }
            Ok(Value::Array(values))
        }

        // Dictionary literal
        Expr::Dictionary(pairs) => {
            let mut map = HashMap::new();
            for (key, value_expr) in pairs {
                let value = eval_expr(value_expr, context)?;
                map.insert(key.clone(), value);
            }
            Ok(Value::Dictionary(map))
        }

        // Variable access (with dot navigation)
        //
        // # Safe Navigation
        // Implements safe navigation: accessing undefined variables or invalid
        // paths returns Nil instead of an error, preventing null pointer exceptions.
        Expr::Variable(path) => {
            if path.is_empty() {
                return Ok(Value::Nil);
            }

            // If it's a simple variable (no dots), check if it exists
            if path.len() == 1 && !context.contains(&path[0]) {
                return Err(EvalError::VariableNotFound(path[0].clone()));
            }

            // Look up the root variable
            let mut current = context.lookup(&path[0]);

            // Navigate the path with safe navigation semantics
            for key in &path[1..] {
                current = match current {
                    Value::Dictionary(ref map) => map.get(key).cloned().unwrap_or(Value::Nil),
                    _ => Value::Nil, // Safe navigation: return nil if not a dictionary
                };
            }

            Ok(current)
        }

        // Function call
        Expr::FunctionCall { name, args } => {
            let arg_values: Result<Vec<_>, _> =
                args.iter().map(|a| eval_expr(a, context)).collect();
            let arg_values = arg_values?;
            call_function(name, &arg_values)
        }

        // Let binding
        Expr::Let { name, value, body } => {
            let val = eval_expr(value, context)?;
            let new_context = context.with_local(name.clone(), val);
            eval_expr(body, &new_context)
        }

        // If expression
        Expr::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let cond_value = eval_expr(condition, context)?;
            let is_truthy = match cond_value {
                Value::Boolean(b) => b,
                Value::Nil => false,
                _ => true, // Everything else is truthy
            };

            if is_truthy {
                eval_expr(then_branch, context)
            } else {
                eval_expr(else_branch, context)
            }
        }

        // Binary operations
        Expr::Binary { op, left, right } => {
            let left_val = eval_expr(left, context)?;
            let right_val = eval_expr(right, context)?;
            eval_binary_op(*op, &left_val, &right_val)
        }

        // Unary operations
        Expr::Unary { op, operand } => {
            let val = eval_expr(operand, context)?;
            eval_unary_op(*op, &val)
        }

        // Pipe expression (this should have been transformed by the parser,
        // but we handle it here for completeness)
        Expr::Pipe { left, right } => {
            let left_val = eval_expr(left, context)?;

            // The right side should be a function call
            match right.as_ref() {
                Expr::FunctionCall { name, args } => {
                    // Prepend the left value as the first argument
                    let mut new_args = vec![left_val];
                    for arg in args {
                        new_args.push(eval_expr(arg, context)?);
                    }
                    call_function(name, &new_args)
                }
                Expr::Variable(path) if path.len() == 1 => {
                    // Simple function name without args
                    call_function(&path[0], &[left_val])
                }
                _ => {
                    // Invalid pipe target
                    Err(EvalError::TypeError {
                        expected: "function call".to_string(),
                        got: "expression".to_string(),
                    })
                }
            }
        }
    }
}

/// Evaluate a binary operation
///
/// # Defensive Programming
/// All operations are validated by the stdlib operators module.
/// Division by zero and other invalid operations return appropriate errors.
fn eval_binary_op(op: BinaryOp, left: &Value, right: &Value) -> Result<Value, EvalError> {
    use amoskeag_stdlib_operators::*;

    match op {
        BinaryOp::Add => add(left, right).map_err(EvalError::from),
        BinaryOp::Subtract => subtract(left, right).map_err(EvalError::from),
        BinaryOp::Multiply => multiply(left, right).map_err(EvalError::from),
        BinaryOp::Divide => divide(left, right).map_err(EvalError::from),
        BinaryOp::Modulo => modulo(left, right).map_err(EvalError::from),
        BinaryOp::Power => power(left, right).map_err(EvalError::from),
        BinaryOp::Equal => Ok(equal(left, right)),
        BinaryOp::NotEqual => Ok(not_equal(left, right)),
        BinaryOp::Less => less_than(left, right).map_err(EvalError::from),
        BinaryOp::Greater => greater_than(left, right).map_err(EvalError::from),
        BinaryOp::LessEqual => less_than_or_equal(left, right).map_err(EvalError::from),
        BinaryOp::GreaterEqual => greater_than_or_equal(left, right).map_err(EvalError::from),
        BinaryOp::And => logical_and(left, right).map_err(EvalError::from),
        BinaryOp::Or => logical_or(left, right).map_err(EvalError::from),
    }
}

/// Evaluate a unary operation
fn eval_unary_op(op: UnaryOp, operand: &Value) -> Result<Value, EvalError> {
    use amoskeag_stdlib_operators::*;

    match op {
        UnaryOp::Not => Ok(logical_not(operand)),
        UnaryOp::Negate => match operand {
            Value::Number(n) => Ok(Value::Number(-n)),
            Value::Decimal(d) => Ok(Value::Decimal(-*d)),
            // checked_neg guards i64::MIN, which has no positive counterpart.
            Value::Integer(i) => {
                i.checked_neg()
                    .map(Value::Integer)
                    .ok_or_else(|| EvalError::TypeError {
                        expected: "Integer within 64-bit range".to_string(),
                        got: format!("negation of {}", i),
                    })
            }
            _ => Err(EvalError::TypeError {
                expected: "Number".to_string(),
                got: operand.type_name().to_string(),
            }),
        },
    }
}

/// Call a standard library function
fn call_function(name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use amoskeag_stdlib_functions::*;

    match name {
        // String functions
        "upcase" => upcase(&args[0]).map_err(EvalError::from),
        "downcase" => downcase(&args[0]).map_err(EvalError::from),
        "capitalize" => capitalize(&args[0]).map_err(EvalError::from),
        "strip" => strip(&args[0]).map_err(EvalError::from),
        "split" => split(&args[0], &args[1]).map_err(EvalError::from),
        "join" => join(&args[0], &args[1]).map_err(EvalError::from),
        "truncate" => truncate(&args[0], &args[1]).map_err(EvalError::from),
        "replace" => replace(&args[0], &args[1], &args[2]).map_err(EvalError::from),

        // Numeric functions
        "Decimal" => decimal(&args[0]).map_err(EvalError::from),
        "is_decimal" => Ok(is_decimal(&args[0])),
        "is_integer" => Ok(is_integer(&args[0])),
        "Number" => number(&args[0]).map_err(EvalError::from),
        "Integer" => integer(&args[0]).map_err(EvalError::from),
        "abs" => abs(&args[0]).map_err(EvalError::from),
        "ceil" => ceil(&args[0]).map_err(EvalError::from),
        "floor" => floor(&args[0]).map_err(EvalError::from),
        "round" => match args.len() {
            3 => round_with_mode(&args[0], &args[1], &args[2]).map_err(EvalError::from),
            2 => round(&args[0], &args[1]).map_err(EvalError::from),
            _ => round(&args[0], &Value::Number(0.0)).map_err(EvalError::from),
        },
        "quantize" => if args.len() == 3 {
            quantize_with_mode(&args[0], &args[1], &args[2])
        } else {
            quantize(&args[0], &args[1])
        }
        .map_err(EvalError::from),
        "numeric" => if args.len() == 4 {
            numeric_with_mode(&args[0], &args[1], &args[2], &args[3])
        } else {
            numeric(&args[0], &args[1], &args[2])
        }
        .map_err(EvalError::from),
        "scale" => scale(&args[0]).map_err(EvalError::from),
        "plus" => plus(&args[0], &args[1]).map_err(EvalError::from),
        "minus" => minus(&args[0], &args[1]).map_err(EvalError::from),
        "times" => times(&args[0], &args[1]).map_err(EvalError::from),
        "divided_by" => divided_by(&args[0], &args[1]).map_err(EvalError::from),
        "modulo" => modulo_fn(&args[0], &args[1]).map_err(EvalError::from),
        "max" => max(&args[0], &args[1]).map_err(EvalError::from),
        "min" => min(&args[0], &args[1]).map_err(EvalError::from),
        "array_min" => array_min(&args[0]).map_err(EvalError::from),
        "array_max" => array_max(&args[0]).map_err(EvalError::from),
        "power" => power(&args[0], &args[1]).map_err(EvalError::from),
        "sqrt" => sqrt(&args[0]).map_err(EvalError::from),
        "log" => log(&args[0]).map_err(EvalError::from),
        "log10" => log10(&args[0]).map_err(EvalError::from),
        "ln" => ln(&args[0]).map_err(EvalError::from),

        // Collection functions
        "size" => size(&args[0]).map_err(EvalError::from),
        "first" => first(&args[0]).map_err(EvalError::from),
        "last" => last(&args[0]).map_err(EvalError::from),
        "contains" => contains(&args[0], &args[1]).map_err(EvalError::from),
        "sum" => sum(&args[0]).map_err(EvalError::from),
        "avg" => avg(&args[0]).map_err(EvalError::from),
        "sort" => sort(&args[0]).map_err(EvalError::from),
        "keys" => keys(&args[0]).map_err(EvalError::from),
        "values" => values(&args[0]).map_err(EvalError::from),
        "reverse" => reverse(&args[0]).map_err(EvalError::from),
        "at" => at(&args[0], &args[1]).map_err(EvalError::from),
        "uniq" => uniq(&args[0]).map_err(EvalError::from),
        "group_by" => group_by(&args[0], &args[1]).map_err(EvalError::from),
        "map" => map(&args[0], &args[1]).map_err(EvalError::from),

        // Logic functions
        "choose" => choose(&args[0], &args[1]).map_err(EvalError::from),
        "if_then_else" => if_then_else(&args[0], &args[1], &args[2]).map_err(EvalError::from),
        "is_number" => Ok(is_number(&args[0])),
        "is_string" => Ok(is_string(&args[0])),
        "is_boolean" => Ok(is_boolean(&args[0])),
        "is_nil" => Ok(is_nil(&args[0])),
        "is_array" => Ok(is_array(&args[0])),
        "is_dictionary" => Ok(is_dictionary(&args[0])),
        "coalesce" => Ok(coalesce(&args[0], &args[1])),
        "default" => Ok(default(&args[0], &args[1])),

        // Financial functions - Time Value of Money
        "pmt" => pmt(&args[0], &args[1], &args[2], &args[3]).map_err(EvalError::from),
        "pv" => pv(&args[0], &args[1], &args[2]).map_err(EvalError::from),
        "fv" => fv(&args[0], &args[1], &args[2], &args[3]).map_err(EvalError::from),
        "nper" => nper(&args[0], &args[1], &args[2]).map_err(EvalError::from),
        "rate" => rate(&args[0], &args[1], &args[2]).map_err(EvalError::from),

        // Financial functions - Investment Analysis
        "npv" => npv(&args[0], &args[1]).map_err(EvalError::from),
        "irr" => irr(&args[0]).map_err(EvalError::from),
        "mirr" => mirr(&args[0], &args[1], &args[2]).map_err(EvalError::from),

        // Financial functions - Depreciation
        "sln" => sln(&args[0], &args[1], &args[2]).map_err(EvalError::from),
        "ddb" => ddb(&args[0], &args[1], &args[2], &args[3]).map_err(EvalError::from),
        "db" => db(&args[0], &args[1], &args[2], &args[3], &args[4]).map_err(EvalError::from),

        // Financial functions - Payment Components
        "ipmt" => ipmt(&args[0], &args[1], &args[2], &args[3], &args[4]).map_err(EvalError::from),
        "ppmt" => ppmt(&args[0], &args[1], &args[2], &args[3], &args[4]).map_err(EvalError::from),
        "cumipmt" => cumipmt(&args[0], &args[1], &args[2], &args[3], &args[4], &args[5])
            .map_err(EvalError::from),
        "cumprinc" => cumprinc(&args[0], &args[1], &args[2], &args[3], &args[4], &args[5])
            .map_err(EvalError::from),

        // Financial functions - Interest Rate Conversion
        "effect" => effect(&args[0], &args[1]).map_err(EvalError::from),
        "nominal" => nominal(&args[0], &args[1]).map_err(EvalError::from),

        // Date functions
        "date_now" => {
            if args.is_empty() {
                date_now().map_err(EvalError::from)
            } else {
                Err(EvalError::TypeError {
                    expected: "0 arguments".to_string(),
                    got: format!("{} arguments", args.len()),
                })
            }
        }
        "date_format" => date_format(&args[0], &args[1]).map_err(EvalError::from),
        "date_trunc" => date_trunc(&args[0]).map_err(EvalError::from),
        "date_parse" => date_parse(&args[0]).map_err(EvalError::from),

        _ => Err(EvalError::TypeError {
            expected: "known function".to_string(),
            got: name.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_and_evaluate_simple() {
        let source = "42";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(42));
    }

    #[test]
    fn test_compile_and_evaluate_arithmetic() {
        let source = "2 + 3 * 4";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(14));
    }

    #[test]
    fn test_compile_and_evaluate_variable() {
        let source = "driver.age";
        let program = compile(source, &[]).unwrap();

        let mut driver = HashMap::new();
        driver.insert("age".to_string(), Value::Integer(25));

        let mut data = HashMap::new();
        data.insert("driver".to_string(), Value::Dictionary(driver));

        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(25));
    }

    #[test]
    fn test_compile_and_evaluate_if() {
        let source = r#"
            if driver.age > 16
                :continue
            else
                :deny
            end
        "#;
        let program = compile(source, &["continue", "deny"]).unwrap();

        let mut driver = HashMap::new();
        driver.insert("age".to_string(), Value::Integer(25));

        let mut data = HashMap::new();
        data.insert("driver".to_string(), Value::Dictionary(driver));

        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Symbol("continue".to_string()));
    }

    #[test]
    fn test_compile_symbol_validation() {
        let source = ":approve";

        // Should succeed with valid symbol
        let program = compile(source, &["approve", "deny"]);
        assert!(program.is_ok());

        // Should fail with undefined symbol
        let program = compile(source, &["deny"]);
        assert!(program.is_err());
    }

    #[test]
    fn test_compile_function_validation() {
        let source = "upcase('hello')";

        // Should succeed with valid function
        let program = compile(source, &[]);
        assert!(program.is_ok());

        // Invalid function name
        let source = "unknown_function('hello')";
        let program = compile(source, &[]);
        assert!(program.is_err());

        // Invalid arity
        let source = "upcase('hello', 'world')";
        let program = compile(source, &[]);
        assert!(program.is_err());
    }

    #[test]
    fn test_evaluate_let() {
        let source = r#"
            let price = 100
            in price * 1.2
        "#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        // Integer * Number widens to Number.
        assert_eq!(result, Value::Number(120.0));
    }

    #[test]
    fn test_evaluate_function_call() {
        let source = "upcase('hello')";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("HELLO".to_string()));
    }

    #[test]
    fn test_evaluate_pipe() {
        let source = "'hello' | upcase";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("HELLO".to_string()));
    }

    #[test]
    fn test_evaluate_pipe_with_args() {
        let source = "'hello world' | truncate(5)";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_safe_navigation() {
        let source = "missing.key.nested";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Nil);
    }

    #[test]
    fn test_division_by_zero() {
        let source = "10 / 0";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data);
        assert!(result.is_err());
    }

    #[test]
    fn test_undefined_function() {
        let source = "undefined_func(1)";
        let result = compile(source, &[]);
        assert!(result.is_err());
        if let Err(CompileError::UndefinedFunction { function }) = result {
            assert_eq!(function, "undefined_func");
        } else {
            panic!("Expected UndefinedFunction error");
        }
    }

    #[test]
    fn test_function_arity_mismatch() {
        let source = "upcase('hello', 'world')";
        let result = compile(source, &[]);
        assert!(result.is_err());
        if let Err(CompileError::ArityMismatch {
            function,
            expected,
            actual,
        }) = result
        {
            assert_eq!(function, "upcase");
            assert_eq!(expected, "1");
            assert_eq!(actual, 2);
        } else {
            panic!("Expected ArityMismatch error");
        }
    }

    #[test]
    fn test_nested_let_bindings() {
        let source = r#"
            let x = 10
            in let y = 20
            in x + y
        "#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(30));
    }

    #[test]
    fn test_nested_if_expressions() {
        let source = r#"
            if true
                if false
                    1
                else
                    2
                end
            else
                3
            end
        "#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(2));
    }

    #[test]
    fn test_empty_array() {
        let source = "[]";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Array(vec![]));
    }

    #[test]
    fn test_empty_dictionary() {
        let source = "{}";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Dictionary(HashMap::new()));
    }

    #[test]
    fn test_nested_arrays() {
        let source = "[[1, 2], [3, 4]]";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Array(vec![Value::Integer(1), Value::Integer(2)]),
                Value::Array(vec![Value::Integer(3), Value::Integer(4)]),
            ])
        );
    }

    #[test]
    fn test_logical_operators() {
        let source = "true and false";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Boolean(false));

        let source = "true or false";
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Boolean(true));

        let source = "not true";
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Boolean(false));
    }

    #[test]
    fn test_comparison_operators() {
        let test_cases = vec![
            ("5 < 10", Value::Boolean(true)),
            ("10 > 5", Value::Boolean(true)),
            ("5 <= 5", Value::Boolean(true)),
            ("5 >= 5", Value::Boolean(true)),
            ("5 == 5", Value::Boolean(true)),
            ("5 != 10", Value::Boolean(true)),
        ];

        for (source, expected) in test_cases {
            let program = compile(source, &[]).unwrap();
            let data = HashMap::new();
            let result = evaluate(&program, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_string_concatenation() {
        let source = r#""hello" + " " + "world""#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("hello world".to_string()));
    }

    #[test]
    fn test_modulo_operation() {
        let source = "10 % 3";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(1));
    }

    #[test]
    fn test_unary_negation() {
        let source = "-5";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(-5));
    }

    #[test]
    fn test_complex_expression() {
        let source = "(10 + 5) * 2 - 3";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(27));
    }

    #[test]
    fn test_nil_in_conditionals() {
        let source = r#"
            if nil
                "truthy"
            else
                "falsy"
            end
        "#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("falsy".to_string()));
    }

    #[test]
    fn test_symbol_validation_nested() {
        let source = r#"
            if true
                :approved
            else
                :denied
            end
        "#;

        // Should succeed with both symbols defined
        let program = compile(source, &["approved", "denied"]);
        assert!(program.is_ok());

        // Should fail with only one symbol defined
        let program = compile(source, &["approved"]);
        assert!(program.is_err());
    }

    #[test]
    fn test_deep_nested_dictionary_access() {
        let source = "a.b.c.d.e";
        let program = compile(source, &[]).unwrap();

        let mut level5 = HashMap::new();
        level5.insert("e".to_string(), Value::Integer(42));

        let mut level4 = HashMap::new();
        level4.insert("d".to_string(), Value::Dictionary(level5));

        let mut level3 = HashMap::new();
        level3.insert("c".to_string(), Value::Dictionary(level4));

        let mut level2 = HashMap::new();
        level2.insert("b".to_string(), Value::Dictionary(level3));

        let mut data = HashMap::new();
        data.insert("a".to_string(), Value::Dictionary(level2));

        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(42));
    }

    #[test]
    fn test_pipe_chain_multiple() {
        let source = r#""HELLO" | downcase | capitalize"#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("Hello".to_string()));
    }

    #[test]
    fn test_let_shadowing() {
        let source = r#"
            let x = 10
            in let x = 20
            in x
        "#;
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::Integer(20));
    }

    #[test]
    fn test_array_of_mixed_types() {
        let source = r#"[1, "hello", true, nil, :symbol]"#;
        let program = compile(source, &["symbol"]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();

        if let Value::Array(arr) = result {
            assert_eq!(arr.len(), 5);
            assert_eq!(arr[0], Value::Integer(1));
            assert_eq!(arr[1], Value::String("hello".to_string()));
            assert_eq!(arr[2], Value::Boolean(true));
            assert_eq!(arr[3], Value::Nil);
            assert_eq!(arr[4], Value::Symbol("symbol".to_string()));
        } else {
            panic!("Expected array");
        }
    }

    #[test]
    fn test_string_functions() {
        let test_cases = vec![
            ("upcase('hello')", Value::String("HELLO".to_string())),
            ("downcase('HELLO')", Value::String("hello".to_string())),
            (
                "capitalize('hello world')",
                Value::String("Hello world".to_string()),
            ),
            ("strip('  hello  ')", Value::String("hello".to_string())),
            (
                "split('a,b,c', ',')",
                Value::Array(vec![
                    Value::String("a".to_string()),
                    Value::String("b".to_string()),
                    Value::String("c".to_string()),
                ]),
            ),
            (
                "join(['a', 'b', 'c'], ',')",
                Value::String("a,b,c".to_string()),
            ),
            (
                "truncate('hello world', 5)",
                Value::String("hello".to_string()),
            ),
            (
                "replace('hello world', 'world', 'rust')",
                Value::String("hello rust".to_string()),
            ),
        ];

        for (source, expected) in test_cases {
            let program = compile(source, &[]).unwrap();
            let data = HashMap::new();
            let result = evaluate(&program, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_numeric_functions() {
        let test_cases = vec![
            ("abs(-5)", Value::Integer(5)),
            ("abs(5)", Value::Integer(5)),
            // Number in, Number out: these preserve the argument's type.
            ("ceil(3.2)", Value::Number(4.0)),
            ("floor(3.8)", Value::Number(3.0)),
            ("round(3.5)", Value::Number(4.0)),
            ("round(2.71828, 2)", Value::Number(2.72)),
            ("plus(2, 3)", Value::Integer(5)),
            ("minus(5, 3)", Value::Integer(2)),
            ("times(4, 5)", Value::Integer(20)),
            // Division always promotes to Number.
            ("divided_by(10, 2)", Value::Number(5.0)),
            ("modulo(10, 3)", Value::Integer(1)),
            ("max(5, 10)", Value::Integer(10)),
            ("min(5, 10)", Value::Integer(5)),
        ];

        for (source, expected) in test_cases {
            let program = compile(source, &[]).unwrap();
            let data = HashMap::new();
            let result = evaluate(&program, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_collection_functions() {
        let test_cases = vec![
            ("size([1, 2, 3])", Value::Integer(3)),
            ("size({'a': 1, 'b': 2})", Value::Integer(2)),
            ("first([1, 2, 3])", Value::Integer(1)),
            ("last([1, 2, 3])", Value::Integer(3)),
            ("contains([1, 2, 3], 2)", Value::Boolean(true)),
            ("contains([1, 2, 3], 4)", Value::Boolean(false)),
            ("sum([1, 2, 3, 4])", Value::Integer(10)),
            ("avg([1, 2, 3, 4])", Value::Number(2.5)),
            ("at([10, 20, 30], 1)", Value::Integer(20)),
            (
                "keys({'a': 1, 'b': 2})",
                Value::Array(vec![
                    Value::String("a".to_string()),
                    Value::String("b".to_string()),
                ]),
            ),
            (
                "uniq([1, 2, 1, 3, 2])",
                Value::Array(vec![
                    Value::Integer(1),
                    Value::Integer(2),
                    Value::Integer(3),
                ]),
            ),
        ];

        for (source, expected) in test_cases {
            let program = compile(source, &[]).unwrap();
            let data = HashMap::new();
            let result = evaluate(&program, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_logic_functions() {
        let test_cases = vec![
            ("choose(1, ['yes', 'no'])", Value::String("yes".to_string())),
            ("choose(2, ['yes', 'no'])", Value::String("no".to_string())),
            ("if_then_else(true, 1, 2)", Value::Integer(1)),
            ("if_then_else(false, 1, 2)", Value::Integer(2)),
            ("is_number(42)", Value::Boolean(true)),
            ("is_number('42')", Value::Boolean(false)),
            ("is_string('hello')", Value::Boolean(true)),
            ("is_string(42)", Value::Boolean(false)),
            ("is_boolean(true)", Value::Boolean(true)),
            ("is_boolean(42)", Value::Boolean(false)),
            ("is_nil(nil)", Value::Boolean(true)),
            ("is_nil(42)", Value::Boolean(false)),
            ("is_array([1, 2])", Value::Boolean(true)),
            ("is_array(42)", Value::Boolean(false)),
            ("is_dictionary({'a': 1})", Value::Boolean(true)),
            ("is_dictionary(42)", Value::Boolean(false)),
            (
                "coalesce(nil, 'default')",
                Value::String("default".to_string()),
            ),
            (
                "coalesce('value', 'default')",
                Value::String("value".to_string()),
            ),
            (
                "default(nil, 'default')",
                Value::String("default".to_string()),
            ),
            (
                "default('value', 'default')",
                Value::String("value".to_string()),
            ),
        ];

        for (source, expected) in test_cases {
            let program = compile(source, &[]).unwrap();
            let data = HashMap::new();
            let result = evaluate(&program, &data).unwrap();
            assert_eq!(result, expected, "Failed for: {}", source);
        }
    }

    #[test]
    fn test_group_by_function() {
        let source = "group_by([{'type': 'a', 'val': 1}, {'type': 'b', 'val': 2}, {'type': 'a', 'val': 3}], 'type')";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();

        match result {
            Value::Dictionary(groups) => {
                assert_eq!(groups.len(), 2);
                assert!(groups.contains_key("a"));
                assert!(groups.contains_key("b"));

                if let Some(Value::Array(a_group)) = groups.get("a") {
                    assert_eq!(a_group.len(), 2);
                }
                if let Some(Value::Array(b_group)) = groups.get("b") {
                    assert_eq!(b_group.len(), 1);
                }
            }
            _ => panic!("Expected Dictionary result"),
        }
    }

    #[test]
    fn test_map_function() {
        let source = "map([{'name': 'alice', 'age': 30}, {'name': 'bob', 'age': 25}], 'name')";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();

        assert_eq!(
            result,
            Value::Array(vec![
                Value::String("alice".to_string()),
                Value::String("bob".to_string()),
            ])
        );
    }

    #[test]
    fn test_financial_functions() {
        // Test PMT function: payment for loan
        // PMT(rate, nper, pv) - rate=5%, nper=12, pv=1000 should be approximately -85.61
        let source = "pmt(0.05/12, 12, 1000, 0)";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        if let Value::Number(payment) = result {
            // Allow small floating point differences
            assert!((payment + 85.61).abs() < 0.01, "PMT result: {}", payment);
        } else {
            panic!("Expected number for PMT");
        }

        // Test PV function: present value
        let source = "pv(0.05/12, 12, -85.61)";
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        if let Value::Number(pv) = result {
            assert!((pv - 1000.0).abs() < 1.0, "PV result: {}", pv);
        } else {
            panic!("Expected number for PV");
        }
    }

    #[test]
    fn test_date_functions() {
        // Test date_now returns a string
        let source = "date_now()";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert!(matches!(result, Value::String(_)));

        // Test date_format
        let source = r#"date_format("2023-01-15", "formatted: %Y-%m-%d")"#;
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert!(matches!(result, Value::String(_)));
    }

    #[test]
    fn test_error_cases() {
        let data = HashMap::new();

        // Type errors in functions
        let error_cases = vec![
            "abs('not a number')",
            "upcase(123)",
            "first('not array')",
            "last('not array')",
            "at('not array', 0)",
            "contains('not array', 1)",
            "choose('not number', [1, 2])",
            "choose(1, 'not array')",
        ];

        for source in error_cases {
            let program = compile(source, &[]).unwrap();
            let result = evaluate(&program, &data);
            assert!(result.is_err(), "Expected error for: {}", source);
        }
    }

    #[test]
    fn test_edge_cases() {
        // Very large numbers
        let source = "999999999999999.999999999999";
        let program = compile(source, &[]).unwrap();
        let data = HashMap::new();
        let result = evaluate(&program, &data).unwrap();
        assert!(matches!(result, Value::Number(_)));

        // Empty strings
        let source = r#"upcase("")"#;
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("".to_string()));

        // Nested function calls
        let source = "upcase(capitalize('hello world'))";
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("HELLO WORLD".to_string()));

        // Complex pipe chains
        let source = r#""  hello world  " | strip | capitalize | truncate(5)"#;
        let program = compile(source, &[]).unwrap();
        let result = evaluate(&program, &data).unwrap();
        assert_eq!(result, Value::String("Hello".to_string()));
    }

    // ---- Helpers for the expanded suite ----

    fn run(source: &str) -> Result<Value, EvalError> {
        let program = compile(source, &[]).unwrap();
        evaluate(&program, &HashMap::new())
    }

    fn run_with(source: &str, data: &HashMap<String, Value>) -> Result<Value, EvalError> {
        let program = compile(source, &[]).unwrap();
        evaluate(&program, data)
    }

    fn eval_ast(expr: &Expr) -> Result<Value, EvalError> {
        eval_expr(expr, &Context::new(HashMap::new()))
    }

    fn string_expr(s: &str) -> Box<Expr> {
        Box::new(Expr::String(s.to_string()))
    }

    // ---- Compile errors ----

    #[test]
    fn test_compile_lexer_error() {
        match compile("1 @ 2", &[]) {
            Err(CompileError::LexerError(msg)) => {
                assert!(msg.contains("Unexpected character '@'"), "{}", msg)
            }
            Err(other) => panic!("unexpected error {:?}", other),
            Ok(_) => panic!("expected lexer error"),
        }
        assert!(matches!(
            compile("\"open", &[]),
            Err(CompileError::LexerError(_))
        ));
    }

    #[test]
    fn test_compile_parser_error() {
        assert!(matches!(
            compile("1 +", &[]),
            Err(CompileError::ParserError(_))
        ));
        assert!(matches!(
            compile("if true 1 end", &[]),
            Err(CompileError::ParserError(_))
        ));
        assert!(matches!(
            compile("(1", &[]),
            Err(CompileError::ParserError(_))
        ));
    }

    #[test]
    fn test_compile_error_display() {
        let err = compile(":nope", &[]).err().unwrap();
        assert_eq!(
            err.to_string(),
            "Symbol 'nope' is not defined in the execution contract"
        );

        let err = compile("frobnicate(1)", &[]).err().unwrap();
        assert_eq!(err.to_string(), "Function 'frobnicate' is not defined");

        let err = compile("split('a')", &[]).err().unwrap();
        assert_eq!(
            err.to_string(),
            "Function 'split' expects 2 arguments, but 1 were provided"
        );

        let err = compile("1 @", &[]).err().unwrap();
        assert!(err.to_string().starts_with("Lexer error: "));

        let err = compile("1 +", &[]).err().unwrap();
        assert!(err.to_string().starts_with("Parser error: "));
    }

    #[test]
    fn test_arity_mismatch_range_formatting() {
        match compile("round(1, 2, :up, 4)", &[]) {
            Err(CompileError::ArityMismatch {
                function,
                expected,
                actual,
            }) => {
                assert_eq!(function, "round");
                assert_eq!(expected, "1-3");
                assert_eq!(actual, 4);
            }
            Err(other) => panic!("unexpected error {:?}", other),
            Ok(_) => panic!("expected arity error"),
        }
        assert!(matches!(
            compile("round()", &[]),
            Err(CompileError::ArityMismatch { .. })
        ));
        assert!(matches!(
            compile("date_now(1)", &[]),
            Err(CompileError::ArityMismatch { ref expected, actual: 1, .. }) if expected == "0"
        ));
    }

    #[test]
    fn test_arity_counts_piped_argument() {
        // The pipe supplies the first argument, so split needs only one more.
        assert!(compile("'a,b' | split(',')", &[]).is_ok());
        assert!(matches!(
            compile("'a,b' | split", &[]),
            Err(CompileError::ArityMismatch { actual: 1, .. })
        ));
        assert!(matches!(
            compile("'a' | nonexistent", &[]),
            Err(CompileError::UndefinedFunction { .. })
        ));
    }

    #[test]
    fn test_symbol_validation_in_every_position() {
        let cases = [
            "[:x]",
            "{\"k\": :x}",
            "size([:x])",
            "let a = :x in a",
            "let a = 1 in :x",
            "if :x then 1 else 2 end",
            "if true then :x else 2 end",
            "if true then 1 else :x end",
            ":x == 1",
            "1 == :x",
            "not :x",
            "-:x",
            "[:x] | size",
        ];
        for source in cases {
            match compile(source, &[]) {
                Err(CompileError::UndefinedSymbol { symbol }) => assert_eq!(symbol, "x"),
                Err(other) => panic!("{}: unexpected error {:?}", source, other),
                Ok(_) => panic!("{}: expected undefined symbol", source),
            }
            assert!(compile(source, &["x"]).is_ok(), "{} should compile", source);
        }
    }

    #[test]
    fn test_compiled_program_ast() {
        let program = compile("1 + 2", &[]).unwrap();
        assert!(matches!(
            program.ast(),
            Expr::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
    }

    // ---- Evaluation: literals and variables ----

    #[test]
    fn test_evaluate_literals() {
        assert_eq!(run("1.5").unwrap(), Value::Number(1.5));
        assert_eq!(run("1.50d").unwrap().to_string(), "1.50");
        assert_eq!(run("'s'").unwrap(), Value::String("s".to_string()));
        assert_eq!(run("true").unwrap(), Value::Boolean(true));
        assert_eq!(run("false").unwrap(), Value::Boolean(false));
        assert_eq!(run("nil").unwrap(), Value::Nil);
    }

    #[test]
    fn test_variable_resolution_order() {
        let mut data = HashMap::new();
        data.insert("x".to_string(), Value::Integer(1));
        assert_eq!(run_with("x", &data).unwrap(), Value::Integer(1));
        assert_eq!(
            run_with("let x = 2 in x", &data).unwrap(),
            Value::Integer(2)
        );
        assert_eq!(
            run_with("let y = 3 in x + y", &data).unwrap(),
            Value::Integer(4)
        );
    }

    #[test]
    fn test_variable_explicit_nil_in_data_is_found() {
        let mut data = HashMap::new();
        data.insert("x".to_string(), Value::Nil);
        assert_eq!(run_with("x", &data).unwrap(), Value::Nil);
    }

    #[test]
    fn test_dotted_path_through_non_dictionary_is_nil() {
        let mut data = HashMap::new();
        data.insert("n".to_string(), Value::Integer(5));
        data.insert("arr".to_string(), Value::Array(vec![Value::Integer(1)]));
        assert_eq!(run_with("n.field", &data).unwrap(), Value::Nil);
        assert_eq!(run_with("arr.first", &data).unwrap(), Value::Nil);
        assert_eq!(run_with("missing.a", &data).unwrap(), Value::Nil);
    }

    #[test]
    fn test_dotted_path_on_local_dictionary() {
        assert_eq!(
            run("let d = {\"a\": {\"b\": 7}} in d.a.b").unwrap(),
            Value::Integer(7)
        );
        assert_eq!(run("let d = {\"a\": 1} in d.z").unwrap(), Value::Nil);
    }

    #[test]
    fn test_empty_variable_path_is_nil() {
        assert_eq!(eval_ast(&Expr::Variable(vec![])).unwrap(), Value::Nil);
    }

    #[test]
    fn test_variable_not_found_display() {
        let err = run("nope").unwrap_err();
        assert!(matches!(err, EvalError::VariableNotFound(ref n) if n == "nope"));
        assert_eq!(err.to_string(), "Variable 'nope' not found");
    }

    #[test]
    fn test_let_binding_used_in_array_and_dictionary() {
        let result = run("let x = 2 in [x, {\"v\": x * 3}]").unwrap();
        let mut dict = HashMap::new();
        dict.insert("v".to_string(), Value::Integer(6));
        assert_eq!(
            result,
            Value::Array(vec![Value::Integer(2), Value::Dictionary(dict)])
        );
    }

    #[test]
    fn test_many_let_bindings_do_not_overflow() {
        // Build a deeply nested let chain through the AST directly so the
        // parser depth limit is not in play; this exercises Context::drop.
        let mut expr = Expr::Variable(vec!["v0".to_string()]);
        for i in (0..5000).rev() {
            expr = Expr::Let {
                name: format!("v{}", i),
                value: Box::new(Expr::Integer(i)),
                body: Box::new(expr),
            };
        }
        // Evaluate on a thread with a generous stack: evaluation itself is
        // recursive, but teardown must not add to it.
        let result = std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(move || eval_ast(&expr).unwrap())
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(result, Value::Integer(0));
    }

    // ---- Evaluation: conditionals ----

    #[test]
    fn test_if_truthiness() {
        for (cond, expected) in [
            ("0", "t"),
            ("''", "t"),
            ("[]", "t"),
            ("{}", "t"),
            ("1.5d", "t"),
            ("false", "f"),
            ("nil", "f"),
        ] {
            let source = format!("if {} then 't' else 'f' end", cond);
            assert_eq!(
                run(&source).unwrap(),
                Value::String(expected.to_string()),
                "{}",
                source
            );
        }
    }

    #[test]
    fn test_if_condition_error_propagates() {
        assert!(matches!(
            run("if 1 / 0 then 1 else 2 end"),
            Err(EvalError::OperatorError(OperatorError::DivisionByZero))
        ));
    }

    // ---- Evaluation: operators ----

    #[test]
    fn test_every_binary_operator() {
        let cases = [
            ("7 + 2", Value::Integer(9)),
            ("7 - 2", Value::Integer(5)),
            ("7 * 2", Value::Integer(14)),
            ("7 / 2", Value::Number(3.5)),
            ("7 % 2", Value::Integer(1)),
            ("2 ^ 3", Value::Integer(8)),
            ("1 == 1.0", Value::Boolean(true)),
            ("1 != 2", Value::Boolean(true)),
            ("1 < 2", Value::Boolean(true)),
            ("1 > 2", Value::Boolean(false)),
            ("2 <= 2", Value::Boolean(true)),
            ("1 >= 2", Value::Boolean(false)),
            ("true && false", Value::Boolean(false)),
            ("false || true", Value::Boolean(true)),
            ("'a' < 'b'", Value::Boolean(true)),
        ];
        for (source, expected) in cases {
            assert_eq!(run(source).unwrap(), expected, "{}", source);
        }
    }

    #[test]
    fn test_binary_operator_errors_propagate() {
        let cases = [
            "1 - 'a'",
            "1 * nil",
            "1 / 'a'",
            "1 % 0",
            "'a' ^ 2",
            "1 < 'a'",
            "1 > nil",
            "[] <= []",
            "true >= false",
            "1.5d + 1.5",
            "9223372036854775807 + 1",
        ];
        for source in cases {
            assert!(
                matches!(run(source), Err(EvalError::OperatorError(_))),
                "expected operator error for {}",
                source
            );
        }
    }

    #[test]
    fn test_binary_left_error_short_circuits_right() {
        // The left error is reported even if the right would also fail.
        let err = run("(1 / 0) + nope").unwrap_err();
        assert!(matches!(
            err,
            EvalError::OperatorError(OperatorError::DivisionByZero)
        ));
        let err = run("1 + nope").unwrap_err();
        assert!(matches!(err, EvalError::VariableNotFound(_)));
    }

    #[test]
    fn test_unary_operators_on_every_numeric_kind() {
        assert_eq!(run("-1.5").unwrap(), Value::Number(-1.5));
        assert_eq!(run("-1.50d").unwrap().to_string(), "-1.50");
        assert_eq!(run("-(-3)").unwrap(), Value::Integer(3));
        assert_eq!(run("!true").unwrap(), Value::Boolean(false));
        assert_eq!(run("not nil").unwrap(), Value::Boolean(true));
        assert_eq!(run("not 0").unwrap(), Value::Boolean(false));
    }

    #[test]
    fn test_unary_negate_type_errors() {
        for (source, got) in [
            ("-'a'", "String"),
            ("-nil", "Nil"),
            ("-true", "Boolean"),
            ("-[1]", "Array"),
        ] {
            match run(source) {
                Err(EvalError::TypeError { expected, got: g }) => {
                    assert_eq!(expected, "Number");
                    assert_eq!(g, got);
                }
                other => panic!("{}: unexpected {:?}", source, other),
            }
        }
    }

    #[test]
    fn test_unary_negate_integer_min_overflows() {
        let expr = Expr::Unary {
            op: UnaryOp::Negate,
            operand: Box::new(Expr::Integer(i64::MIN)),
        };
        match eval_ast(&expr) {
            Err(EvalError::TypeError { expected, got }) => {
                assert_eq!(expected, "Integer within 64-bit range");
                assert!(got.contains("negation of"));
            }
            other => panic!("unexpected {:?}", other),
        }
    }

    #[test]
    fn test_unary_operand_error_propagates() {
        assert!(matches!(
            run("-(1 / 0)"),
            Err(EvalError::OperatorError(OperatorError::DivisionByZero))
        ));
    }

    // ---- Evaluation: functions ----

    #[test]
    fn test_round_with_and_without_precision() {
        assert_eq!(run("round(2.4)").unwrap(), run("round(2.4, 0)").unwrap());
        let two = run("round(2.71828, 2)").unwrap();
        assert_eq!(two.as_f64(), Some(2.72));
    }

    #[test]
    fn test_function_argument_error_propagates() {
        assert!(matches!(
            run("size([1 / 0])"),
            Err(EvalError::OperatorError(OperatorError::DivisionByZero))
        ));
        assert!(matches!(
            run("upcase(nope)"),
            Err(EvalError::VariableNotFound(_))
        ));
    }

    #[test]
    fn test_function_error_display() {
        let err = run("upcase(1)").unwrap_err();
        assert!(matches!(err, EvalError::FunctionError(_)));
        assert!(err.to_string().starts_with("Function error: "));
    }

    #[test]
    fn test_operator_error_display_through_eval() {
        let err = run("1 / 0").unwrap_err();
        assert_eq!(err.to_string(), "Operator error: Division by zero");
    }

    #[test]
    fn test_unknown_function_via_eval_expr() {
        let expr = Expr::FunctionCall {
            name: "nonexistent".to_string(),
            args: vec![],
        };
        match eval_ast(&expr) {
            Err(EvalError::TypeError { expected, got }) => {
                assert_eq!(expected, "known function");
                assert_eq!(got, "nonexistent");
            }
            other => panic!("unexpected {:?}", other),
        }
    }

    #[test]
    fn test_date_now_with_arguments_via_eval_expr() {
        let expr = Expr::FunctionCall {
            name: "date_now".to_string(),
            args: vec![Expr::Integer(1)],
        };
        match eval_ast(&expr) {
            Err(EvalError::TypeError { expected, got }) => {
                assert_eq!(expected, "0 arguments");
                assert_eq!(got, "1 arguments");
            }
            other => panic!("unexpected {:?}", other),
        }
    }

    #[test]
    fn test_type_predicates_and_conversions() {
        assert_eq!(run("is_decimal(1.5d)").unwrap(), Value::Boolean(true));
        assert_eq!(run("is_decimal(1.5)").unwrap(), Value::Boolean(false));
        assert_eq!(run("is_integer(3)").unwrap(), Value::Boolean(true));
        assert_eq!(run("is_integer(3.0)").unwrap(), Value::Boolean(false));
        assert_eq!(run("Integer(3)").unwrap(), Value::Integer(3));
        assert_eq!(run("Number(3)").unwrap(), Value::Number(3.0));
        assert_eq!(run("Decimal(3)").unwrap().to_string(), "3");
    }

    // ---- Evaluation: hand-built Pipe nodes ----

    #[test]
    fn test_pipe_node_into_function_call() {
        let expr = Expr::Pipe {
            left: string_expr("a,b"),
            right: Box::new(Expr::FunctionCall {
                name: "split".to_string(),
                args: vec![Expr::String(",".to_string())],
            }),
        };
        assert_eq!(
            eval_ast(&expr).unwrap(),
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
            ])
        );
    }

    #[test]
    fn test_pipe_node_into_bare_name() {
        let expr = Expr::Pipe {
            left: string_expr("abc"),
            right: Box::new(Expr::Variable(vec!["upcase".to_string()])),
        };
        assert_eq!(eval_ast(&expr).unwrap(), Value::String("ABC".to_string()));
    }

    #[test]
    fn test_pipe_node_invalid_target() {
        for right in [
            Expr::Integer(1),
            Expr::Variable(vec!["a".to_string(), "b".to_string()]),
        ] {
            let expr = Expr::Pipe {
                left: string_expr("abc"),
                right: Box::new(right),
            };
            match eval_ast(&expr) {
                Err(EvalError::TypeError { expected, got }) => {
                    assert_eq!(expected, "function call");
                    assert_eq!(got, "expression");
                }
                other => panic!("unexpected {:?}", other),
            }
        }
    }

    #[test]
    fn test_pipe_node_errors_propagate() {
        let left_err = Expr::Pipe {
            left: Box::new(Expr::Variable(vec!["missing".to_string()])),
            right: Box::new(Expr::Variable(vec!["upcase".to_string()])),
        };
        assert!(matches!(
            eval_ast(&left_err),
            Err(EvalError::VariableNotFound(_))
        ));

        let arg_err = Expr::Pipe {
            left: string_expr("a"),
            right: Box::new(Expr::FunctionCall {
                name: "split".to_string(),
                args: vec![Expr::Variable(vec!["missing".to_string()])],
            }),
        };
        assert!(matches!(
            eval_ast(&arg_err),
            Err(EvalError::VariableNotFound(_))
        ));
    }

    #[test]
    fn test_pipe_node_validation() {
        let expr = Expr::Pipe {
            left: Box::new(Expr::Symbol("x".to_string())),
            right: Box::new(Expr::Variable(vec!["upcase".to_string()])),
        };
        let empty = HashSet::new();
        assert!(matches!(
            validate_ast(&expr, &empty),
            Err(CompileError::UndefinedSymbol { .. })
        ));
        let mut symbols = HashSet::new();
        symbols.insert("x".to_string());
        assert!(validate_ast(&expr, &symbols).is_ok());
    }

    #[test]
    fn test_eval_error_variant_display() {
        assert_eq!(
            EvalError::TypeError {
                expected: "A".to_string(),
                got: "B".to_string()
            }
            .to_string(),
            "Type error: expected A, got B"
        );
        assert_eq!(
            EvalError::InvalidDictionaryKey("k".to_string()).to_string(),
            "Invalid dictionary key: k"
        );
    }

    #[test]
    fn test_fixed_point_functions_end_to_end() {
        let show = |source: &str| run(source).unwrap().to_string();
        assert_eq!(show("quantize(1.5d, 2)"), "1.50");
        assert_eq!(show("1.555d | quantize(2)"), "1.56");
        assert_eq!(show("quantize(19.99d * 3 * 0.0825d, 2)"), "4.95");
        assert_eq!(show("numeric(1234.567d, 6, 2)"), "1234.57");
        assert_eq!(show("scale(1.10d * 1.10d)"), "4");
        assert_eq!(show("round(2.5d)"), "3");
        assert!(run("numeric(12345.67d, 6, 2)").is_err());
    }

    #[test]
    fn test_rounding_mode_symbols_need_no_contract() {
        let show = |source: &str| run(source).unwrap().to_string();
        assert_eq!(show("round(2.5d, 0, :half_even)"), "2");
        assert_eq!(show("2.5d | round(0, :half_even)"), "2");
        assert_eq!(show("quantize(1.565d, 2, :half_even)"), "1.56");
        assert_eq!(show("numeric(9999.995d, 6, 2, :down)"), "9999.99");

        // A misspelled mode is caught at compile time.
        let err = compile("round(2.5d, 0, :half_evn)", &[]).err().unwrap();
        assert!(
            matches!(err, CompileError::UnknownRoundingMode { ref mode } if mode == "half_evn")
        );

        // Only the mode position is exempt from the contract.
        assert!(matches!(
            compile(":half_even", &[]),
            Err(CompileError::UndefinedSymbol { .. })
        ));
        assert!(matches!(
            compile("round(:half_even, 0)", &[]),
            Err(CompileError::UndefinedSymbol { .. })
        ));
        assert!(matches!(
            compile("[round(1.5d), :up]", &[]),
            Err(CompileError::UndefinedSymbol { .. })
        ));

        // A mode held in a variable is checked when it is used.
        let mut data = HashMap::new();
        data.insert("mode".to_string(), Value::String("half_even".to_string()));
        assert_eq!(
            run_with("round(2.5d, 0, mode)", &data).unwrap().to_string(),
            "2"
        );
        data.insert("mode".to_string(), Value::String("nope".to_string()));
        assert!(run_with("round(2.5d, 0, mode)", &data).is_err());
    }

    #[test]
    fn test_fixed_point_arity() {
        for source in [
            "quantize(1d)",
            "quantize(1d, 2, :up, 4)",
            "numeric(1d, 2)",
            "scale()",
        ] {
            assert!(
                matches!(
                    compile(source, &[]),
                    Err(CompileError::ArityMismatch { .. })
                ),
                "{}",
                source
            );
        }
    }
}
