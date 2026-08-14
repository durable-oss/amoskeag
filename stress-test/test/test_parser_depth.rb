# frozen_string_literal: true

require_relative "helper"

# Deeply nested source constructs.
#
# FIXED -- these are regression tests. Most failed when written.
#
# The parser descended recursively with no depth counter, so nesting depth in
# the input mapped directly onto native stack frames. Past a few thousand
# levels the guard page was hit and the process aborted with SIGABRT. For an
# evaluator whose stated purpose is running untrusted source in a sandbox, a
# crash on attacker-chosen input is a denial of service: the input is small (a
# few KB), needs no privileges, and takes down the whole process rather than
# returning an error the host can handle.
#
# The JSON *data* path always carried a depth limit (MAX_JSON_DEPTH in
# bin/amoskeag-cli/src/json.rs) and rejected deep input cleanly. The source
# path now has the equivalent guard: MAX_NESTING_DEPTH in
# lib/amoskeag-parser/src/lib.rs, which bounds the depth of the parsed tree and
# so bounds every later recursive walk over it.
#
# These tests assert only that the CLI survives -- accepting or rejecting are
# both fine. Depths beyond the limit are now rejected as NestingTooDeep.
class TestParserDepth < StressTest
  # Depths chosen to bracket the observed failure point. Shallow depths should
  # pass on any build; deep ones are where the abort shows up.
  SHALLOW = 100
  MODERATE = 500
  DEEP = 2_000
  VERY_DEEP = 10_000

  def test_nested_parentheses_shallow
    result = eval_source(nest("(", ")", SHALLOW))
    assert_survives(result, "#{SHALLOW} nested parens")
    assert_equal "1", result.stdout.strip
  end

  def test_nested_parentheses_moderate
    result = eval_source(nest("(", ")", MODERATE))
    assert_survives(result, "#{MODERATE} nested parens")
  end

  def test_nested_parentheses_deep
    result = eval_source(nest("(", ")", DEEP))
    assert_survives(result, "#{DEEP} nested parens")
  end

  def test_nested_parentheses_very_deep
    result = eval_source(nest("(", ")", VERY_DEEP))
    assert_survives(result, "#{VERY_DEEP} nested parens")
  end

  def test_nested_array_literals
    # `[[[[...]]]]` — nesting through the array-literal production.
    result = run_source(nest("[", "]", VERY_DEEP, ""))
    assert_survives(result, "#{VERY_DEEP} nested array literals")
  end

  def test_nested_unary_not
    # `not not not ... true` — nesting through the unary-operator production.
    result = run_source("#{"not " * VERY_DEEP}true")
    assert_survives(result, "#{VERY_DEEP} chained `not` operators")
  end

  def test_nested_unary_minus
    result = run_source("#{"-" * VERY_DEEP}1")
    assert_survives(result, "#{VERY_DEEP} chained unary minus")
  end

  def test_nested_function_calls
    # `upcase(upcase(...upcase('a')...))` — nesting through call arguments.
    depth = 5_000
    result = run_source("#{"upcase(" * depth}'a'#{")" * depth}")
    assert_survives(result, "#{depth} nested function calls")
  end

  def test_nested_if_expressions
    depth = 2_000
    source = +""
    depth.times { source << "if true\n" }
    source << "1\n"
    depth.times { source << "else\n2\nend\n" }

    result = run_source(source)
    assert_survives(result, "#{depth} nested if/else expressions")
  end

  def test_nested_let_bindings
    depth = 5_000
    source = (1..depth).map { |i| "let v#{i} = #{i}" }.join("\n")
    source << "\nv#{depth}"

    result = run_source(source)
    assert_survives(result, "#{depth} sequential let bindings")
  end

  def test_nested_dictionary_literals
    depth = 5_000
    result = run_source("#{"{a: " * depth}1#{"}" * depth}")
    assert_survives(result, "#{depth} nested dictionary literals")
  end

  def test_nested_pipes
    depth = 10_000
    result = run_source("'a'#{" | upcase" * depth}")
    assert_survives(result, "#{depth} chained pipe operators")
  end

  def test_unbalanced_deep_open_parens
    # Never closed. The parser should fail on the syntax error, not on the
    # depth — but it has to reach the syntax error without aborting first.
    result = run_source("(" * VERY_DEEP)
    assert_survives(result, "#{VERY_DEEP} unbalanced open parens")
  end

  def test_unbalanced_deep_close_parens
    result = run_source(")" * VERY_DEEP)
    assert_survives(result, "#{VERY_DEEP} unbalanced close parens")
  end

  # --- The depth limit itself ----------------------------------------------
  #
  # `assert_survives` above accepts either outcome, so on its own it would pass
  # against a build that silently truncated or mis-parsed deep input. These
  # pin the actual contract: under the limit parses and evaluates, over it is
  # rejected with a specific diagnostic.

  def test_nesting_just_under_the_limit_still_evaluates
    # 1000 is inside MAX_NESTING_DEPTH (1024) with room for the wrapper.
    result = run_source(nest("(", ")", 1_000))
    assert result.ok?,
           "nesting just under the limit should still evaluate: #{result.describe}"
    assert_equal "1", result.stdout.strip
  end

  def test_nesting_over_the_limit_is_rejected_with_a_clear_error
    result = run_source(nest("(", ")", 5_000))
    assert_rejected(result, "nesting past the limit")
    assert_match(/nests too deeply/i, result.combined_output,
                 "the error should name the actual problem, not a generic syntax error")
    assert_match(/max 1024/, result.combined_output,
                 "the error should state the limit so a caller can act on it")
  end

  def test_realistic_programs_are_nowhere_near_the_limit
    # The limit is only defensible if it leaves real programs alone. This is a
    # deliberately florid business rule; it nests about a dozen levels.
    source = <<~AMOS
      let app = applicant
      let limits = env.underwriting_limits
      let risky = (app.age < 25 and app.vehicle.type == 'SPORT')
        or (app.claims | size) > 2
        or ((app.vehicle.value * 1.1) > limits.max_vehicle_value)
      if risky
        if app.score > 700
          'refer'
        else
          'decline'
        end
      else
        'approve'
      end
    AMOS

    data = %({
      "applicant": {
        "age": 30, "score": 750, "claims": [1],
        "vehicle": {"type": "SEDAN", "value": 20000}
      },
      "env": {"underwriting_limits": {"max_vehicle_value": 50000}}
    })

    result = run_source(source, data: data)
    assert result.ok?,
           "a realistic nested business rule should parse and evaluate: " \
           "#{result.describe}\n#{result.combined_output}"
    assert_equal "approve", result.stdout.strip.delete("'")
  end

  # Records the depth at which nesting stops being survivable. Always passes;
  # it exists so a run prints the current threshold, which moves with build
  # profile and platform stack size.
  def test_report_paren_depth_threshold
    last_ok = 0
    first_bad = nil

    [100, 250, 500, 1_000, 2_000, 4_000, 8_000, 16_000].each do |depth|
      result = run_source(nest("(", ")", depth))
      if result.hard_failure?
        first_bad = depth
        break
      end
      last_ok = depth
    end

    build = StressHelper.release_build? ? "release" : "debug"
    if first_bad
      puts "\n  [depth] #{build} build: survived #{last_ok} nested parens, " \
           "aborted at #{first_bad}"
    else
      puts "\n  [depth] #{build} build: survived all tested depths (max 16000)"
    end

    pass
  end
end
