# Amoskeag stress tests

Adversarial tests against the Amoskeag evaluator, written in Ruby with
Minitest. They drive the `amoskeag` CLI as a subprocess and look for two
things:

1. **Escalation** — can untrusted source reach outside the sandbox, resolve
   host names, or bypass the symbol contract?
2. **Denial of service** — can untrusted source hang the evaluator, abort the
   process, or make it consume unbounded memory?

Amoskeag's stated purpose is evaluating untrusted logic in a sandbox, so
"attacker controls the source text" is the threat model the language signed up
for, not an unfair assumption.

## Running

Build the binary first — the release profile is what gets deployed, and the
stack and memory thresholds differ from a debug build:

```bash
cargo build --release
cd stress-test
rake                # everything
rake findings       # only the tests that currently fail
rake passing        # only the tests that currently pass
```

Or without rake:

```bash
ruby -Itest test/test_parser_depth.rb
```

Set `AMOSKEAG_BIN` to point at a specific binary. Otherwise the harness prefers
`target/release/amoskeag` and falls back to `target/debug/amoskeag`.

## Results

69 tests, all passing. Both findings below were fixed; the tests that
originally demonstrated them are kept as regression tests.

| File | Tests | Status |
|---|---|---|
| `test_sandbox_boundaries.rb` | 21 | pass |
| `test_evaluation_limits.rb` | 17 | pass |
| `test_parser_depth.rb` | 15 | pass (was 9 failing — finding 1) |
| `test_flat_chains.rb` | 10 | pass (was 6 failing — finding 1) |
| `test_memory_amplification.rb` | 6 | pass (was 6 failing — finding 2) |

## Finding 1 — unbounded parser recursion aborts the process — FIXED

**Impact:** denial of service. **Input needed:** about 8 KB of source.

The parser descends recursively with no depth counter, so nesting depth in the
input maps one-to-one onto native stack frames. Past a few thousand levels the
guard page is hit and Rust aborts the process with `SIGABRT`:

```
thread 'main' has overflowed its stack
fatal runtime error: stack overflow, aborting
```

Reproduction:

```bash
ruby -e 'File.write("crash.amos", "(" * 4000 + "1" + ")" * 4000)'
amoskeag run crash.amos     # 8001 bytes in, SIGABRT out
```

Measured thresholds on this machine (they move with build profile, platform,
and thread stack size):

| build | survives | aborts |
|---|---|---|
| release | 2 000 nested parens | 4 000 |
| debug | 500 | 1 000 |

The same abort is reachable through every recursive production, not just
parentheses — array literals, dictionary literals, `not`/unary minus chains,
nested calls, nested `if`, and pipe chains all reproduce it.

**A depth counter alone will not fix this.** Long *flat* chains crash too, and
they contain no nesting a reviewer would notice:

```bash
ruby -e 'File.write("crash2.amos", (["1"] * 100_000).join("+"))'
amoskeag run crash2.amos    # 1 + 1 + 1 + ... aborts
```

Left-associative parsing builds a left-leaning AST one node deep per term, so
any tree walk over it recurses once per term. A release build survives a
5 000-term chain and aborts at 10 000. `test_flat_chains.rb` covers `+`, string
concatenation, `==`, `and`, `or`, mixed-precedence chains, and field-access
chains.

Worth noting the contrast: the JSON *data* path already does this correctly.
`bin/amoskeag-cli/src/json.rs` carries `MAX_JSON_DEPTH = 100` and rejects deep
input with an error. The data input is defended; the source input is not.

### The fix

`MAX_NESTING_DEPTH` in `lib/amoskeag-parser/src/lib.rs`, set to 1024, bounds
the depth of the parsed tree. Deeper input is now rejected with a
`NestingTooDeep` parse error at any size:

```
$ amoskeag run crash.amos
Error: Failed to compile program

Caused by:
    Parser error: Expression nests too deeply (max 1024) at line 1, column 1025
```

Three things had to be counted, not one:

- **Nesting.** Every recursive production reaches back through `expression()`,
  so a single depth counter there covers parentheses, arrays, dictionaries,
  call arguments and `if`.
- **Unary chains.** `not`/unary minus recurse straight into
  `primary_expression` without passing through `expression()`, so they carry
  their own guard.
- **Flat chains.** `binary_op` and `pipe_expression` parse iteratively, so they
  never overflow the *parser* — but they still fold one tree node per term, and
  the later walks over that tree are recursive. Both now borrow depth for the
  length of the chain and return it when the chain completes, so nesting inside
  a chain operand cannot exceed the ceiling by descending from partway along
  it.

Because the bound is on tree depth rather than on any one syntactic form,
everything downstream that walks the tree — validation, evaluation, and the
transpiler backends — is bounded by the same guard.

The limit was chosen against measurement rather than picked round: evaluation
of a left-leaning chain survives about 5 000 levels on a default 8 MiB stack
and aborts by 10 000, so 1 024 leaves roughly 5x headroom for debug builds,
other platforms, and the transpilers' deeper frames. The deepest expression in
`examples/` nests under 20 levels.

An iterative `Drop` for `Expr` was implemented and then removed: with tree
depth bounded, recursive teardown can no longer overflow, and a `Drop` impl on
a public AST type blocks destructuring for every consumer (it broke roughly a
dozen existing tests). The depth guard subsumes it.

## Finding 2 — quadratic memory amplification through `let` bindings — FIXED

**Impact:** denial of service against the host, no crash and no error message.
**Input needed:** about 13 KB of source for 5.5 GB of RAM.

This is the more serious of the two. There is no abort to alert an operator —
the evaluator simply consumes memory until something else on the box dies.

In `lib/amoskeag/src/lib.rs`:

```rust
fn with_local(&self, name: String, value: Value) -> Self {
    let mut locals = self.locals.clone();       // deep copy of every binding
    locals.insert(name, value);
    Self { locals, data: self.data.clone() }    // deep copy of all input data
}

Expr::Let { name, value, body } => {
    let val = eval_expr(value, context)?;
    let new_context = context.with_local(name.clone(), val);
    eval_expr(body, &new_context)               // recurses holding the copy
}
```

Every binding deep-clones the whole environment. Because `let` nests — each
binding's body is the rest of the program — all N copies stay live on the
recursion stack instead of being freed as evaluation proceeds. Peak memory is
therefore quadratic in the binding count, multiplied again by the size of the
values held.

Binding count alone:

| bindings | source | peak RSS |
|---|---|---|
| 500 | 7 KB | 23 MB |
| 1 000 | 15 KB | 84 MB |
| 2 000 | 32 KB | 328 MB |
| 5 000 | 83 KB | 2 090 MB |

Doubling the input roughly quadruples memory. `test_binding_count_and_value_size_scale_independently`
asserts on this ratio directly, so it catches the quadratic shape rather than
one hard-coded threshold.

The amplification gets far worse when the bound value is large, because the
value is copied too — a 5 000-element array rebound a few hundred times:

| copies | source | peak RSS | amplification |
|---|---|---|---|
| 50 | 10.7 KB | 366 MB | ~34 000× |
| 100 | 11.4 KB | 1 412 MB | ~124 000× |
| 200 | 12.9 KB | 5 557 MB | ~430 000× |

Reproduction:

```bash
ruby -e '
  lines = ["let big = [" + (["1"] * 5000).join(",") + "]"]
  (1..200).each { |i| lines << "let v#{i} = big" }
  lines << "1"
  File.write("amp.amos", lines.join("\n"))
'
/usr/bin/time -v amoskeag run amp.amos    # 12905 bytes in, ~5.5 GB peak RSS
```

`data` is cloned as well, so caller-supplied JSON amplifies even when the
program allocates nothing itself. That is the variant most likely to bite an
embedder: the attacker may control only the rule text while the host supplies a
large dataset alongside it. `test_repeated_binding_of_supplied_data_stays_within_budget`
covers that case.

### The fix

`Context` in `lib/amoskeag/src/lib.rs` no longer copies anything per binding:

- `data` is an `Rc<HashMap<..>>`, shared by every child context instead of
  deep-copied. This removes the largest multiplier, and it is the one that
  applied to caller-supplied JSON.
- `locals` is a parent-pointer scope chain — each `let` pushes one `Rc<Scope>`
  node holding a single binding and a pointer to the enclosing scope — so
  binding is O(1) in time and memory rather than O(size of the environment).
  Lookup walks the chain innermost-first, preserving the shadowing behaviour
  the old `insert` had.
- `Context` gets an explicit iterative `Drop`. The derived one would recurse
  once per enclosing scope and overflow while tearing down a deep chain, which
  would have reintroduced the crash this change exists to prevent.

Measured after the fix:

| bindings | before | after |
|---|---|---|
| 500 | 23 MB | 3 MB |
| 1 000 | 84 MB | 4 MB |
| 2 000 | 328 MB | 5 MB |
| 5 000 | 2 090 MB | 9 MB |

| copies of a 5 000-element array | before | after |
|---|---|---|
| 200 | 5 557 MB / 2.78 s | 58 MB / 0.02 s |
| 500 | — | 141 MB / 0.06 s |
| 1 000 | — | 278 MB / 0.13 s |

Growth is linear in both dimensions now: doubling the input doubles memory
instead of quadrupling it. At the previously worst case — 200 copies — peak
memory drops by about 95x.

The remaining linear cost is `Value` itself, which still clones an array or
string per binding. Wrapping the `Array`/`String`/`Dictionary` payloads in `Rc`
would make that a refcount bump too, but linear growth is a defensible resting
point and the change would touch every consumer of `Value`. Left alone
deliberately.

## What passed

Worth stating plainly, since it is most of the surface:

- **Symbol contract.** Undeclared symbols are rejected at compile time.
  Declaring one symbol does not admit others.
- **No host reachability.** `eval`, `exec`, `system`, `require`, `File`,
  `Kernel`, `__import__`, `constructor`, `prototype` and similar all fail as
  undefined functions at compile time.
- **No interpolation surface.** `{{7*7}}`, `#{7*7}`, `${7*7}`, `<%= 7*7 %>`
  all pass through as inert string content. The SSTI-immunity claim holds up.
- **Numeric edges.** Division by zero, integer overflow, and `sqrt`/`log`
  domain errors all produce errors rather than wrong answers. Float overflow
  saturates to `Infinity`, which is pinned by a test as current behaviour —
  an `Infinity` flowing into a business rule silently compares greater than
  every threshold, so it is worth a deliberate decision rather than an
  accident.
- **Iterative solvers terminate.** `irr` and `rate` both bound their loops.
- **Bulk input scales linearly.** 5 MB string literals, 5 MB comments, 1 MB
  identifiers, 1 M-digit numeric literals and 500 000-element datasets are all
  handled in milliseconds. This is what makes the two findings specifically
  about *structure*, not volume.
- **JSON data input is depth-limited**, per `MAX_JSON_DEPTH`.
- **Exit codes are correct.** Every rejected program exits non-zero, which
  matters for hosts shelling out to the CLI.

## Harness notes

`test/helper.rb` runs each case in a subprocess with:

- a wall-clock timeout (default 10s), killing the whole process group on
  expiry, so a hang fails one test rather than wedging the run;
- an address-space cap via `RLIMIT_AS` (default 512 MB, 256 MB for the memory
  tests), so runaway allocation fails the child rather than the host;
- `RLIMIT_CORE` at 0, since several tests crash on purpose;
- pipe draining on separate threads, so a chatty child cannot deadlock against
  `waitpid`.

`assert_survives` is the central assertion. It permits either outcome a
sandbox may legitimately produce — accept the program, or reject it with an
error — and fails only on a signal death or a hang. Rejecting hostile input is
correct behaviour; aborting on it is not.

Peak memory is sampled from `/proc/<pid>/status` (`VmHWM`) rather than
`getrusage(RUSAGE_CHILDREN)`, whose `maxrss` is a high-water mark across every
child the test process has reaped and so never decreases.

Tests that document current-but-unspecified behaviour (negative array
indexing, safe-navigation returning `nil`, float overflow to `Infinity`) assert
on it deliberately, so a change to any of them shows up as a failure to be
decided on rather than a silent semantic shift.
