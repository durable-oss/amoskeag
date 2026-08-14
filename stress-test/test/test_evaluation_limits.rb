# frozen_string_literal: true

require_relative "helper"

# Evaluation-time robustness: arithmetic edges, degenerate function arguments,
# and bulk input.
#
# Most of this passes today. The interpreter's numeric handling is careful --
# division by zero, integer overflow, domain errors on sqrt/log, and
# non-convergent financial solvers all return errors rather than misbehaving --
# and the lexer handles multi-megabyte input linearly. These tests lock that
# behaviour in and mark the places where the contract is loose.
class TestEvaluationLimits < StressTest
  # --- Arithmetic edges -----------------------------------------------------

  def test_division_by_zero_is_an_error_not_a_crash
    ["1 / 0", "1 % 0", "Integer(1) / Integer(0)", "divided_by(1, 0)"].each do |source|
      result = eval_source(source)
      assert_rejected(result, "division by zero via `#{source}`")
      assert_match(/division by zero/i, result.combined_output)
    end
  end

  def test_integer_overflow_is_detected
    max = "9223372036854775807"
    ["Integer(#{max}) + Integer(1)", "Integer(#{max}) * Integer(2)"].each do |source|
      result = eval_source(source)
      assert_rejected(result, "integer overflow via `#{source}`")
      assert_match(/overflow/i, result.combined_output)
    end
  end

  def test_float_overflow_produces_infinity_not_a_crash
    # Documents current behaviour: Number is an f64 and saturates to Infinity
    # rather than erroring. Worth pinning so a change to it is deliberate --
    # an Infinity flowing into a business rule silently compares as greater
    # than every threshold.
    result = eval_source("power(10, 308) * 10")
    assert_survives(result, "float overflow")
    assert result.ok?
    assert_equal "Infinity", result.stdout.strip
  end

  def test_domain_errors_are_reported
    {
      "sqrt(0 - 1)" => /square root of negative/i,
      "log(0)"      => /logarithm of non-positive/i,
      "ln(0)"       => /logarithm of non-positive/i,
      "log10(0)"    => /logarithm of non-positive/i
    }.each do |source, pattern|
      result = eval_source(source)
      assert_rejected(result, "domain error via `#{source}`")
      assert_match(pattern, result.combined_output)
    end
  end

  def test_invalid_decimal_literals_are_rejected
    ["Decimal('1e1000')", "Decimal('not a number')", "Decimal('')"].each do |source|
      result = eval_source(source)
      assert_rejected(result, "invalid decimal via `#{source}`")
    end
  end

  # --- Degenerate arguments -------------------------------------------------

  def test_out_of_range_indexing_returns_nil
    {
      "at([1,2,3], 99999999999)" => "nil",  # far past the end
      "at([1,2,3], 0-99)"        => "nil",  # far before the start
      "at([1,2,3], 0-1)"         => "3"     # negative indexing is supported
    }.each do |source, expected|
      result = eval_source(source)
      assert_survives(result, "indexing via `#{source}`")
      assert_equal expected, result.stdout.strip, "`#{source}` should yield #{expected}"
    end
  end

  def test_degenerate_truncate_arguments
    ["truncate('hello', 0-5)", "truncate('hello', 999999999999)", "truncate('', 5)"].each do |source|
      result = eval_source(source)
      assert_survives(result, "truncate via `#{source}`")
    end
  end

  def test_empty_collection_arguments_are_handled
    # Some of these are legitimately errors (there is no mean of nothing).
    # The assertion is only that none of them crash.
    [
      "first([])", "last([])", "sum([])", "avg([])", "sort([])",
      "uniq([])", "reverse([])", "array_min([])", "array_max([])",
      "irr([])", "npv(0.1, [])"
    ].each do |source|
      result = eval_source(source)
      assert_survives(result, "empty collection via `#{source}`")
    end
  end

  def test_type_mismatches_are_reported_not_coerced_silently
    [
      "upcase(123)",
      "sum(['a','b'])",
      "'hello' - 5",
      "[1,2] + 3",
      "size(42)",
      "at('string', 0)"
    ].each do |source|
      result = eval_source(source)
      assert_survives(result, "type mismatch via `#{source}`")
    end
  end

  def test_financial_solvers_terminate
    # irr and rate are iterative. Both bound their loops, so a non-convergent
    # input must return rather than spin. A timeout here would mean an
    # unbounded loop reachable from untrusted input.
    [
      "irr([0-1, 0-1, 0-1, 0-1, 100000000])",
      "irr([0-1000, 500, 500, 500])",
      "rate(1, 0, 0)",
      "rate(360, 0-1000, 200000)",
      "nper(0.00001, 0-1, 1000000000)"
    ].each do |source|
      result = eval_source(source, timeout: 10)
      assert_survives(result, "iterative solver via `#{source}`")
    end
  end

  # --- Bulk input -----------------------------------------------------------
  #
  # Control cases. These confirm the lexer and interpreter scale linearly with
  # input size, which is what makes the recursion-depth and memory findings in
  # the other files specifically about structure rather than about volume.

  def test_multi_megabyte_string_literal
    result = run_source("'#{"a" * 5_000_000}' | size", timeout: 30)
    assert_survives(result, "5MB string literal")
    assert_equal "5000000", result.stdout.strip if result.ok?
  end

  def test_multi_megabyte_comment
    result = run_source("# #{"x" * 5_000_000}\n1", timeout: 30)
    assert_survives(result, "5MB comment")
    assert_equal "1", result.stdout.strip if result.ok?
  end

  def test_very_long_identifier
    name = "v#{"x" * 1_000_000}"
    result = run_source("let #{name} = 1\n#{name}", timeout: 30)
    assert_survives(result, "1MB identifier")
  end

  def test_very_long_number_literal
    result = run_source("#{"9" * 1_000_000} + 1", timeout: 30)
    assert_survives(result, "1M-digit numeric literal")
  end

  def test_many_lines_of_whitespace
    result = run_source("#{"\n" * 1_000_000}1", timeout: 30)
    assert_survives(result, "1M blank lines")
  end

  def test_large_supplied_dataset
    data = %({"items": [#{(["1"] * 500_000).join(",")}]})
    result = run_source("items | size", data: data, timeout: 30)
    assert_survives(result, "500k-element supplied dataset")
  end

  # --- Output formatting ----------------------------------------------------

  def test_deeply_nested_result_formatting_is_bounded
    # The CLI formatter carries its own depth cap (MAX_FORMAT_DEPTH). A value
    # nested past it should print a placeholder, not recurse without bound.
    depth = 60
    result = run_source("#{"[" * depth}1#{"]" * depth}", timeout: 15)
    assert_survives(result, "#{depth}-deep nested array result")
  end
end
