# Amoskeag

A purely functional, statically-validated evaluation language designed for high-security, sandboxed evaluation.

## Overview

Amoskeag is a Domain-Specific Language (DSL) engineered from first principles for high-security, sandboxed evaluation. Its core purpose is to evaluate domain-specific logic in a provably safe, deterministic, and efficient manner.

### Key Features

- **Purely Functional**: No side effects, no mutation, no I/O
- **Statically Validated**: Symbols are validated at compile-time
- **Expression-Based**: Everything is an expression that yields a value
- **Secure by Design**: Immune to SSTI and RCE vulnerabilities
- **Developer-Friendly**: Ruby-inspired syntax with functional composition

### Use Cases

1. **Business Rules Engine**: Evaluate complex business logic with compile-time guarantees
2. **Template Engine**: Secure alternative to ERB with more power than Liquid
3. **Spreadsheet Formula Engine**: Formal execution model for cell formulas

## Project Structure

```
amoskeag/
├── lib/
│   ├── amoskeag/                      # Main library (compiler & interpreter)
│   ├── amoskeag-lexer/                # Lexical analysis (tokenization)
│   ├── amoskeag-parser/               # Syntactic analysis using nom
│   ├── amoskeag-stdlib-operators/     # Standard library operators
│   ├── amoskeag-stdlib-functions/     # Standard library functions
│   ├── amoskeag-sast/                 # Static analysis (range, data flow, constraints)
│   ├── amoskeag-transpiler/           # Rust code generation (alpha)
│   ├── amoskeag-transpiler-python/    # Python code generation (alpha)
│   ├── amoskeag-transpiler-ruby/      # Ruby code generation (alpha)
│   └── amoskeag-transpiler-javascript/# JavaScript code generation (alpha)
├── bin/
│   ├── amoskeag-cli/                  # Command-line interface
│   └── transpiler-example/            # Transpiler usage example
├── Cargo.toml                         # Workspace configuration
└── README.md                          # This file
```

## Building

This project uses [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) for cross-platform builds.

### Prerequisites

Install zigbuild:
```bash
cargo install cargo-zigbuild
```

### Build Commands

```bash
# Standard build
cargo build

# Build with zigbuild
cargo zigbuild --release

# Run tests
cargo test

# Build for specific target
cargo zigbuild --target x86_64-unknown-linux-gnu
```

The workspace builds with no external toolchain beyond Rust. There is no LLVM
dependency in the open-source distribution.

### Execution Backends

The open-source distribution ships one execution backend: the tree-walking
interpreter, which supports the full language. It is the default and requires no
configuration.

```bash
amoskeag eval "2 + 3 * 4"
amoskeag eval "2 + 3 * 4" --backend interpreter   # same thing, explicit
```

An LLVM-based JIT backend exists as an enterprise feature and is not part of this
repository. The CLI recognizes `--backend jit` and reports that it is unavailable
unless the crate is built with the `jit` cargo feature against the enterprise
`amoskeag-jit` crate. See [BACKENDS.md](./BACKENDS.md).

### Transpilers (Alpha)

The Rust, Python, Ruby, and JavaScript transpilers are library crates. They
generate source code rather than executing it, and are used through the Rust API
— the CLI has no `transpile` command.

> **Alpha. Do not use in critical environments.** APIs and generated output may
> change without notice, and the transpilers are not supported for production
> use. Use the interpreter for anything load-bearing.

See [BACKENDS.md](./BACKENDS.md) and
[bin/transpiler-example](bin/transpiler-example).

## Language Syntax

### Example: Business Rule

```ruby
let app = applicant
let limits = env.underwriting_limits

let state_is_restricted = limits.restricted_states | contains(app.state)

if state_is_restricted
  :deny
else if app.vehicle.value > limits.max_vehicle_value
  :deny
else if app.vehicle.type == 'SPORT' and app.age < 25
  :deny
else
  :approve
end
```

### Example: Template

```ruby
# String manipulation with pipe operator
post.title | upcase | truncate(50)

# Conditional rendering
if user.is_admin
  "Welcome, Admin!"
else
  "Welcome, " + user.name
end
```

### Example: Spreadsheet Formula

```ruby
# Excel-like functions
let growth_rate = choose(B1, B2)
let revenue = B3 * (1 + growth_rate)
revenue | round(2)
```

## Core Language Features

### Data Types

- **Number**: 64-bit floating-point
- **String**: UTF-8 immutable strings
- **Boolean**: `true` or `false`
- **Nil**: The `nil` value
- **Array**: Ordered, immutable list
- **Dictionary**: Immutable key-value map
- **Symbol**: Statically-validated enumeration (e.g., `:approve`, `:deny`)

### Operators

- **Arithmetic**: `+`, `-`, `*`, `/`, `%`
- **Comparison**: `==`, `!=`, `<`, `>`, `<=`, `>=`
- **Logical**: `and`, `or`, `not`
- **Pipe**: `|` (function chaining)
- **Access**: `.` (dictionary navigation)

### Keywords

`if`, `else`, `end`, `let`, `in`, `true`, `false`, `nil`, `and`, `or`, `not`

## Documentation

- [BACKENDS.md](./BACKENDS.md) — execution backends and transpilers
- [examples/](./examples) — 25 worked examples, from hello-world to loan calculators
- [lib/amoskeag-sast/README.md](./lib/amoskeag-sast/README.md) — static analysis

There is no formal language specification yet. The interpreter in
[lib/amoskeag/src/backend/interpreter.rs](./lib/amoskeag/src/backend/interpreter.rs)
is the reference for language semantics.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](./LICENSE-APACHE) or
  http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](./LICENSE-MIT) or
  http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
