# Amoskeag Backend Architecture

This document describes the backend architecture that allows Amoskeag to support
multiple execution and code generation backends through a common interface.

## Overview

| Backend | Type | Availability | Dependencies | Status |
|---------|------|--------------|--------------|--------|
| **Interpreter** | Tree-walking evaluator | Open source | None | Stable, full language support |
| **Rust Transpiler** | Code generation | Open source | Amoskeag stdlib crates | **Alpha** |
| **Python Transpiler** | Code generation | Open source | Python runtime to execute output | **Alpha** |
| **Ruby Transpiler** | Code generation | Open source | Ruby runtime to execute output | **Alpha** |
| **JavaScript Transpiler** | Code generation | Open source | JS runtime to execute output | **Alpha** |
| **JIT Compiler** | LLVM-based compilation | Enterprise | LLVM 18 | Not included in this repository |

Only the interpreter *executes* Amoskeag programs in this distribution. The
transpilers emit source code in a target language; running that code is the host
application's job.

> **The transpilers are alpha. Do not use them in critical environments.**
>
> Their APIs and generated output may change without notice, and they are not
> supported for production use. The interpreter is the only backend intended for
> workloads where correctness matters. If you are evaluating rules that make real
> decisions — underwriting, pricing, access control — use the interpreter.

## Unified Backend Trait

Backends implement the `Backend` trait in
[lib/amoskeag/src/backend.rs](lib/amoskeag/src/backend.rs):

```rust
pub trait Backend {
    type CompiledOutput;
    type ExecutionResult;

    fn name(&self) -> &str;
    fn compile(&self, expr: &Expr, symbols: &[&str]) -> BackendResult<Self::CompiledOutput>;
    fn execute(&self, compiled: &Self::CompiledOutput, data: &HashMap<String, Value>) -> BackendResult<Self::ExecutionResult>;
    fn compile_and_execute(&self, expr: &Expr, symbols: &[&str], data: &HashMap<String, Value>) -> BackendResult<Self::ExecutionResult>;
    fn supports(&self, expr: &Expr) -> bool;
    fn description(&self) -> &str;
}
```

`DirectInterpreterBackend` in
[lib/amoskeag/src/backend/interpreter.rs](lib/amoskeag/src/backend/interpreter.rs)
is the only in-tree implementation. The transpiler crates do not implement this
trait; they expose their own entry points instead.

## Selecting a Backend

### CLI

The CLI runs programs; it does not transpile them. There is no `transpile`
subcommand.

```bash
# Interpreter (default)
amoskeag eval "2 + 3 * 4"
amoskeag run program.amos

# Explicit backend selection
amoskeag eval "2 + 3 * 4" --backend interpreter
amoskeag repl --backend interpreter
```

Passing `--backend jit` without the `jit` cargo feature reports that the backend
is an enterprise feature and exits with an error.

### Transpilers (Rust API)

```rust
use amoskeag_transpiler_python::transpile_source;

let source = "if driver.age > 16 :continue else :deny end";
let python_code = transpile_source(source, None)?;
println!("{}", python_code);
```

The Ruby and JavaScript transpilers follow the same shape in
`amoskeag_transpiler_ruby` and `amoskeag_transpiler_javascript`. The
`amoskeag_transpiler` crate generates Rust source that calls into
`amoskeag-stdlib-operators` and `amoskeag-stdlib-functions`. A worked example
lives in [bin/transpiler-example](bin/transpiler-example); run it with
`cargo run -p transpiler-example`.

All four are alpha.

## Backend Capabilities

### Interpreter

**Strengths:**
- Full language support
- No external dependencies
- Easy to debug
- Safe navigation

**Limitations:**
- Slower for compute-heavy workloads
- No native code generation

**Use cases:** development and debugging, embedded use, sandboxed execution.

### Rust / Python / Ruby / JavaScript Transpilers — Alpha

**Status:** alpha. Not supported for production or otherwise critical use. Treat
generated code as a starting point to review, not as a trusted artifact.

**Strengths:**
- Readable, idiomatic output
- No Amoskeag runtime needed at execution time
- Host-ecosystem integration

**Limitations:**
- Alpha: APIs and generated output may change without notice
- Agreement with interpreter semantics is not verified by an automated test suite
- Require the target language toolchain or runtime to execute output
- For Python, Ruby, and JavaScript, numeric semantics follow the target
  language's number type, which is IEEE-754 double in all three — matching the
  interpreter's `Value::Number(f64)`

**Use cases:** experimentation, prototyping, inspecting generated logic during
review. For anything load-bearing, run the interpreter.

The Python transpiler ships a runtime helper module at
[lib/amoskeag-transpiler-python/runtime.py](lib/amoskeag-transpiler-python/runtime.py).

### JIT Compiler (LLVM) — Enterprise

Not included in this repository. The `amoskeag-jit` dependency is commented out
in [bin/amoskeag-cli/Cargo.toml](bin/amoskeag-cli/Cargo.toml), and the `jit`
cargo feature is a no-op placeholder in the open-source build. Contact support
for access.

## Cross-Backend Validation

Because the transpilers generate code rather than executing it, validating that a
transpiled program agrees with the interpreter requires running the generated
output under its own runtime and comparing results. This is not automated in the
repository today.

## Roadmap

### Short Term

- [ ] Implement the `Backend` trait for the transpiler crates so they share one interface
- [ ] Create a unified test suite comparing interpreter output against each transpiler's generated code
- [ ] Add a `transpile` subcommand to the CLI

### Medium Term

- [ ] Implement a WASM backend
- [ ] Create a bytecode interpreter
- [ ] Optimize the interpreter with inline caching
- [ ] Evaluate fixed-point decimal arithmetic for the financial function set

### Long Term

- [ ] Distributed execution backend
- [ ] Query optimization for database integration

## Example: Backend Registry

```rust
use amoskeag::backend::{Backend, BackendRegistry};
use amoskeag::backend::interpreter::DirectInterpreterBackend;
use std::collections::HashMap;

fn main() {
    let expr = parse_expr("let x = 10 in x * x");
    let data = HashMap::new();

    let mut registry = BackendRegistry::new();

    let interpreter = DirectInterpreterBackend::new();
    registry.register(DirectInterpreterBackend::capabilities());
    let result = interpreter.compile_and_execute(&expr, &[], &data).unwrap();
    println!("Interpreter: {:?}", result);

    for caps in registry.list() {
        println!("{}: {}", caps.name, caps.description);
    }
}
```

A runnable version is in
[examples/backend-comparison.rs](examples/backend-comparison.rs).

## Contributing

When adding a new backend:

1. Implement the `Backend` trait
2. Provide `BackendCapabilities` metadata
3. Add comprehensive tests
4. Update this documentation
5. Add example usage

## See Also

- [lib/amoskeag/src/backend.rs](lib/amoskeag/src/backend.rs) - Backend trait definition
- [lib/amoskeag-transpiler-python/README.md](lib/amoskeag-transpiler-python/README.md) - Python transpiler docs (alpha)
- [lib/amoskeag-transpiler/README.md](lib/amoskeag-transpiler/README.md) - Rust transpiler docs (alpha)
- [examples/backend-comparison.rs](examples/backend-comparison.rs) - Backend comparison example
