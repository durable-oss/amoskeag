# frozen_string_literal: true

require_relative "helper"

# Long *flat* operator chains.
#
# FIXED -- these are regression tests. Most failed when written.
#
# This was a separate failure mode from the nested-source cases, and it
# mattered because a fix that only counted bracket nesting would have missed
# it. `1+1+1+...` contains no nesting a human would recognize, but
# left-associative parsing folds it into a left-leaning AST one node deep per
# term. Parsing itself loops rather than recursing, so the parser was never the
# problem -- the recursive walks over the resulting tree were.
#
# The practical consequence: a source file that looked like a flat list of
# additions, with no suspicious structure to eyeball, aborted the process.
#
# The fix counts chain length against the same MAX_NESTING_DEPTH ceiling as
# nesting, in both `binary_op` and `pipe_expression`, since both fold one tree
# level per stage.
class TestFlatChains < StressTest
  def test_short_addition_chain
    terms = 1_000
    result = run_source((["1"] * terms).join("+"))
    assert_survives(result, "#{terms}-term addition chain")
    assert_equal terms.to_s, result.stdout.strip if result.ok?
  end

  def test_long_addition_chain
    terms = 100_000
    result = run_source((["1"] * terms).join("+"))
    assert_survives(result, "#{terms}-term addition chain")
  end

  def test_long_string_concatenation_chain
    terms = 100_000
    result = run_source("'a'#{" + 'b'" * terms}")
    assert_survives(result, "#{terms}-term string concatenation chain")
  end

  def test_long_comparison_chain
    terms = 50_000
    result = run_source((["1"] * terms).join(" == "))
    assert_survives(result, "#{terms}-term comparison chain")
  end

  def test_long_logical_and_chain
    terms = 50_000
    result = run_source((["true"] * terms).join(" and "))
    assert_survives(result, "#{terms}-term `and` chain")
  end

  def test_long_logical_or_chain
    terms = 50_000
    result = run_source((["false"] * terms).join(" or "))
    assert_survives(result, "#{terms}-term `or` chain")
  end

  def test_long_mixed_arithmetic_chain
    # Mixed precedence forces the parser through every level of its
    # precedence-climbing ladder rather than staying in one production.
    ops = %w[+ - * / %]
    terms = 50_000
    source = (0...terms).map { |i| "#{(i % 9) + 1}#{ops[i % ops.size]}" }.join
    result = run_source("#{source}1")
    assert_survives(result, "#{terms}-term mixed-precedence chain")
  end

  def test_long_field_access_chain
    # `a.b.c.d...` — postfix chain rather than an infix one.
    depth = 50_000
    result = run_source("a#{".b" * depth}")
    assert_survives(result, "#{depth}-deep field access chain")
  end

  def test_wide_array_literal
    # Wide but not deep. This one should be fine — it is the control case that
    # shows bulk input alone is handled linearly, and that the failures above
    # are about recursion depth, not size.
    elements = 200_000
    result = run_source("[#{(["1"] * elements).join(",")}] | sum")
    assert_survives(result, "#{elements}-element array literal")
    assert_equal elements.to_s, result.stdout.strip if result.ok?
  end

  # --- The chain limit itself ----------------------------------------------

  def test_chain_just_under_the_limit_still_evaluates
    terms = 1_000
    result = run_source((["1"] * terms).join("+"))
    assert result.ok?,
           "a chain just under the limit should still evaluate: #{result.describe}"
    assert_equal terms.to_s, result.stdout.strip
  end

  def test_chain_over_the_limit_is_rejected_with_a_clear_error
    result = run_source((["1"] * 5_000).join("+"))
    assert_rejected(result, "chain past the limit")
    assert_match(/nests too deeply/i, result.combined_output)
  end

  def test_nesting_inside_a_chain_operand_cannot_escape_the_limit
    # Half the budget spent on chain length, then a nested operand partway
    # along it. If the two were counted separately rather than against one
    # ceiling, this would slip past and reach the recursive walks.
    chain = (["1"] * 600).join("+")
    result = run_source("#{chain}+#{nest("(", ")", 600)}")
    assert_survives(result, "nesting inside a long chain operand")
  end

  def test_chain_of_pipes_over_the_limit_is_rejected
    # pipe_expression folds one level per stage the same way binary_op does,
    # so it carries the same bound.
    result = run_source("'a'#{" | upcase" * 5_000}")
    assert_rejected(result, "pipe chain past the limit")
    assert_match(/nests too deeply/i, result.combined_output)
  end

  # Reports where flat chains stop being survivable, for the same reason as
  # the depth probe in TestParserDepth.
  def test_report_chain_length_threshold
    last_ok = 0
    first_bad = nil

    [1_000, 5_000, 10_000, 25_000, 50_000, 100_000, 200_000].each do |terms|
      result = run_source((["1"] * terms).join("+"))
      if result.hard_failure?
        first_bad = terms
        break
      end
      last_ok = terms
    end

    build = StressHelper.release_build? ? "release" : "debug"
    if first_bad
      puts "\n  [chain] #{build} build: survived #{last_ok}-term chain, " \
           "aborted at #{first_bad}"
    else
      puts "\n  [chain] #{build} build: survived all tested lengths (max 200000)"
    end

    pass
  end
end
