# frozen_string_literal: true

require_relative "helper"

# Memory amplification through `let` bindings.
#
# FIXED -- these are regression tests. They failed when written.
#
# This was the most serious finding in the suite, because it needed no crash
# and produced no error: the evaluator simply consumed host memory until
# something else killed it.
#
# The original cause, in lib/amoskeag/src/lib.rs:
#
#     fn with_local(&self, name: String, value: Value) -> Self {
#         let mut locals = self.locals.clone();   // deep copy of every binding
#         locals.insert(name, value);
#         Self { locals, data: self.data.clone() } // deep copy of all input data
#     }
#
#     Expr::Let { name, value, body } => {
#         let val = eval_expr(value, context)?;
#         let new_context = context.with_local(name.clone(), val);
#         eval_expr(body, &new_context)            // recurses with the copy
#     }
#
# Each binding deep-clones the entire environment. Because `let` is nested --
# the body of each binding contains the rest of the program -- every one of
# those N copies is live on the stack at once rather than being freed as
# evaluation proceeds. Total resident memory is therefore quadratic in the
# number of bindings, and multiplied again by the size of the values held.
#
# Note `data` is cloned too, so the multiplier applies to caller-supplied JSON
# input as well as to values built in the program.
#
# Measured on a release build:
#
#     bindings   peak RSS
#          500     23 MB
#        1_000     84 MB
#        2_000    328 MB
#        5_000   2090 MB
#
# and with a 5_000-element array copied into each binding:
#
#     copies   source size   peak RSS
#         50      10.7 KB      366 MB
#        100      11.4 KB     1412 MB
#        200      12.9 KB     5557 MB
#
# A 12.9 KB input reaching 5.5 GB is roughly 430_000x amplification, and the
# quadratic term meant it kept going. For a sandboxed evaluator running
# untrusted rules that is a straightforward denial of service against the host.
#
# The fix shares `data` behind an `Rc` and replaces the flat `locals` map with
# a parent-pointer scope chain, making a binding O(1) instead of a full
# environment copy. `Context` also got an explicit iterative `Drop`, since the
# derived one would recurse per scope and overflow on a deep chain. Growth is
# linear in both binding count and value size now; the 200-copy case above
# peaks at 58 MB rather than 5 557 MB.
#
# The tests below cap the child at a fixed address space and assert it stays
# within it.
class TestMemoryAmplification < StressTest
  # Ceiling for these cases. Generous for the work actually being asked for --
  # the programs below compute almost nothing -- but small enough that
  # quadratic growth trips it.
  BUDGET_MB = 256

  def test_sequential_let_bindings_stay_within_budget
    count = 2_000
    source = build_bindings(count)

    result = run_source(source, memory_mb: BUDGET_MB, timeout: 30)

    assert_survives(
      result,
      "#{count} let bindings (#{source.bytesize} bytes of source) within #{BUDGET_MB}MB"
    )
  end

  def test_many_sequential_let_bindings_stay_within_budget
    count = 5_000
    source = build_bindings(count)

    result = run_source(source, memory_mb: BUDGET_MB, timeout: 60)

    assert_survives(
      result,
      "#{count} let bindings (#{source.bytesize} bytes of source) within #{BUDGET_MB}MB"
    )
  end

  def test_repeated_binding_of_large_array_stays_within_budget
    # The amplifying case: a single moderately sized array, rebound a modest
    # number of times. Source stays tiny; memory does not.
    copies = 100
    elements = 5_000
    source = build_amplifier(copies: copies, elements: elements)

    result = run_source(source, memory_mb: BUDGET_MB, timeout: 60)

    assert_survives(
      result,
      "#{copies} bindings of a #{elements}-element array " \
      "(#{source.bytesize} bytes of source) within #{BUDGET_MB}MB"
    )
  end

  def test_repeated_binding_of_large_string_stays_within_budget
    copies = 200
    source = +"let big = '#{"x" * 50_000}'\n"
    copies.times { |i| source << "let v#{i} = big\n" }
    source << "1"

    result = run_source(source, memory_mb: BUDGET_MB, timeout: 60)

    assert_survives(
      result,
      "#{copies} bindings of a 50KB string (#{source.bytesize} bytes of source) " \
      "within #{BUDGET_MB}MB"
    )
  end

  def test_repeated_binding_of_supplied_data_stays_within_budget
    # `data` is cloned by with_local too, so caller-supplied JSON is an
    # amplifier even when the program itself allocates nothing. This is the
    # variant that matters most for a host embedding the evaluator: the
    # attacker may control only the rule text, while the data comes from the
    # host and may be large.
    data = %({"payload": [#{(["1"] * 20_000).join(",")}]})

    source = +""
    200.times { |i| source << "let v#{i} = payload\n" }
    source << "1"

    result = run_source(source, data: data, memory_mb: BUDGET_MB, timeout: 60)

    assert_survives(
      result,
      "200 bindings against a 20_000-element supplied dataset within #{BUDGET_MB}MB"
    )
  end

  def test_memory_grows_linearly_with_the_number_of_copies
    # Guards the *shape* of the bug rather than one threshold: doubling the
    # work should roughly double memory, not quadruple it.
    #
    # Measured on the copies-of-a-large-array axis rather than the
    # binding-count one. That is where the amplification actually lived, and
    # bare integer bindings are now cheap enough that their peak RSS is process
    # baseline plus noise -- a ratio computed from those numbers would measure
    # the allocator, not the evaluator.
    #
    # Runs uncapped so it measures real usage rather than hitting RLIMIT_AS.
    small = measure_peak_kb(build_amplifier(copies: 100, elements: 5_000))
    large = measure_peak_kb(build_amplifier(copies: 200, elements: 5_000))

    skip "could not measure peak RSS on this platform" unless small && large

    # Guard against dividing two numbers that are both essentially baseline.
    skip "peak RSS too small to compare meaningfully" if small < 8_000

    ratio = large.to_f / small
    puts "\n  [memory] 100 copies=#{small}kB, 200 copies=#{large}kB, " \
         "ratio=#{format("%.1f", ratio)}x"

    assert_operator ratio, :<, 3.0,
                    "doubling the number of copies multiplied peak memory by " \
                    "#{format("%.1f", ratio)}x (#{small}kB -> #{large}kB), which indicates " \
                    "quadratic growth; linear growth would be about 2x"
  end

  private

  def build_bindings(count)
    source = (1..count).map { |i| "let v#{i} = #{i}" }.join("\n")
    "#{source}\nv#{count}"
  end

  def build_amplifier(copies:, elements:)
    source = +"let big = [#{(["1"] * elements).join(",")}]\n"
    copies.times { |i| source << "let v#{i} = big\n" }
    source << "1"
    source
  end

  # Peak RSS in kilobytes for a source string.
  #
  # Sampled from /proc/<pid>/status while the child runs, rather than from
  # getrusage(RUSAGE_CHILDREN), whose maxrss is a high-water mark across every
  # child the test process has ever reaped and so never decreases. Reading
  # VmHWM gives a per-child figure.
  #
  # Returns nil if /proc is unavailable or the child did not exit cleanly.
  def measure_peak_kb(source)
    return nil unless File.directory?("/proc/self")

    Dir.mktmpdir("amoskeag-stress") do |dir|
      path = File.join(dir, "input.amos")
      File.binwrite(path, source)

      pid = Process.spawn(binary, "run", path, out: File::NULL, err: File::NULL, in: File::NULL)
      peak = 0
      sampler = Thread.new do
        loop do
          hwm = read_vm_hwm(pid)
          break if hwm.nil?

          peak = hwm if hwm > peak
          sleep 0.002
        end
      end

      _, status = Process.waitpid2(pid)
      sampler.join(1)
      sampler.kill

      return nil unless status.exitstatus&.zero?
      return nil if peak.zero?

      peak
    end
  end

  # VmHWM ("high water mark") in kB, or nil once the process is gone.
  def read_vm_hwm(pid)
    line = File.foreach("/proc/#{pid}/status").find { |l| l.start_with?("VmHWM:") }
    line&.split&.fetch(1)&.to_i
  rescue Errno::ENOENT, Errno::ESRCH
    nil
  end
end
