# Number Rounding and Math

Mathematical operations with rounding and precision control.

## Demonstrates
- Arithmetic operations
- `round`, `ceil`, `floor`, `abs`
- Financial calculations
- Precision control

## Expected Output
```json
{
  "subtotal": 139.93,
  "tax": 11.54,
  "total": 151.47,
  "discount": 22.72,
  "final_total": 128.75,
  "final_total_ceil": 129,
  "final_total_floor": 128,
  "absolute_discount": 22.72
}
```

## Math Functions

### Rounding
- `round(num, digits)` - Round to N decimal places; ties round away from zero
  - `round(3.14159, 2)` → `3.14`
  - `round(2.5d, 0)` → `3`
- `round(num, digits, mode)` - Round with an explicit rounding mode
  - `round(2.5d, 0, :half_even)` → `2`
- `ceil(num)` - Round up to nearest integer
  - `ceil(3.1)` → `4`
- `floor(num)` - Round down to nearest integer
  - `floor(3.9)` → `3`
- `abs(num)` - Absolute value
  - `abs(-5)` → `5`

### Arithmetic (operators)
- `+` - Addition
- `-` - Subtraction
- `*` - Multiplication
- `/` - Division
- `%` - Modulo (remainder)

### Arithmetic (functions, for pipe)
- `plus(a, b)` - For piping: `x | plus(5)`
- `minus(a, b)` - For piping: `x | minus(3)`
- `times(a, b)` - For piping: `x | times(2)`
- `divided_by(a, b)` - For piping: `x | divided_by(4)`
- `modulo(a, b)` - For piping: `x | modulo(10)`

## Rounding Modes
`round`, `quantize` and `numeric` take an optional last argument naming the
rounding rule. The names follow Python's `decimal` module:

| Mode | 2.5 | -2.5 | 2.1 | -2.1 |
|------|-----|------|-----|------|
| `:half_up` (default) | 3 | -3 | 2 | -2 |
| `:half_even` | 2 | -2 | 2 | -2 |
| `:half_down` | 2 | -2 | 2 | -2 |
| `:up` | 3 | -3 | 3 | -3 |
| `:down` | 2 | -2 | 2 | -2 |
| `:ceiling` | 3 | -2 | 3 | -2 |
| `:floor` | 2 | -3 | 2 | -3 |

Rounding-mode symbols are part of the language, so they do not need to be
declared in the execution contract. A misspelled mode is a compile error.

## Fixed-Point Decimals
For money, use Decimal literals (`19.99d`) rather than Numbers. Decimal
arithmetic is exact, but each value carries its own scale, and multiplication
changes it: `1.10d * 1.10d` is `1.2100`. These functions pin a value to a
fixed number of places:

- `quantize(x, places)` - Round or pad to exactly `places` digits after the point
  - `quantize(1.5d, 2)` → `1.50`
  - `quantize(1.555d, 2)` → `1.56`
- `numeric(x, precision, scale)` - Fit `x` to SQL `NUMERIC(precision, scale)`;
  an error if it has too many digits before the point
  - `numeric(1234.567d, 6, 2)` → `1234.57`
  - `numeric(12345.67d, 6, 2)` → error: numeric field overflow
- `scale(x)` - Digits after the point, trailing zeros included
  - `scale(1.50d)` → `2`

```
let price = 19.99d
in let tax = quantize(price * 3 * 0.0825d, 2)   # 4.95, exactly
in numeric(price * 3 + tax, 10, 2)              # 64.92
```

All three accept Decimal and Integer values. They refuse Numbers: convert with
`Decimal(x)` first. Rounding a Number with `round(num, 2)` only hides
floating-point error and does not remove it.

The transpilers do not support `quantize`, `numeric`, `scale`, or `round` with
a mode yet; they report an error rather than generate wrong code.
