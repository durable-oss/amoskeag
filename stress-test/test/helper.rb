# frozen_string_literal: true

require "minitest/autorun"
require "open3"
require "tmpdir"
require "fileutils"

# Support code for the Amoskeag stress tests.
#
# Every test runs the CLI as a subprocess under a wall-clock timeout and an
# address-space limit. A stress case that hangs or allocates without bound must
# not take the test runner down with it.
module StressHelper
  # Wall-clock ceiling for a single evaluation. Anything slower than this is
  # treated as a hang: these inputs are all small, and the interpreter should
  # dispatch them in milliseconds.
  DEFAULT_TIMEOUT = 10

  # Address-space ceiling per invocation, in megabytes. Enforced with
  # RLIMIT_AS so a runaway allocation fails the child rather than the host.
  DEFAULT_MEMORY_MB = 512

  # Result of one CLI invocation.
  #
  # `status` is one of :ok (clean exit 0), :error (non-zero exit, which for
  # this CLI means a reported compile or evaluation error), :crash (killed by
  # a signal, e.g. SIGABRT from a Rust stack overflow), or :timeout.
  Result = Struct.new(:status, :exitstatus, :termsig, :stdout, :stderr, :seconds, keyword_init: true) do
    def ok? = status == :ok
    def error? = status == :error
    def crash? = status == :crash
    def timeout? = status == :timeout

    # True when the process died in a way a hostile input should never be able
    # to cause: a signal kill or a wall-clock hang. A rejected program is fine;
    # an aborted process is not.
    def hard_failure? = crash? || timeout?

    def combined_output = "#{stdout}#{stderr}"

    # Rust prints this to stderr before aborting on guard-page hit.
    def stack_overflow? = combined_output.include?("stack overflow")

    def describe
      case status
      when :ok      then "exited 0 in #{format("%.2f", seconds)}s"
      when :error   then "exited #{exitstatus} (reported an error) in #{format("%.2f", seconds)}s"
      when :crash   then "KILLED by signal #{termsig}#{stack_overflow? ? " (stack overflow)" : ""}"
      when :timeout then "TIMED OUT after #{DEFAULT_TIMEOUT}s"
      end
    end
  end

  class << self
    # Locate the CLI binary. Prefers release (what actually gets deployed, and
    # what the stack-depth numbers should be measured against), falls back to
    # debug. Override with AMOSKEAG_BIN.
    def binary
      @binary ||= begin
        found = ENV["AMOSKEAG_BIN"] || %w[
          target/release/amoskeag
          target/debug/amoskeag
        ].map { |rel| File.join(project_root, rel) }.find { |p| File.executable?(p) }

        unless found && File.executable?(found)
          raise "amoskeag binary not found. Run `cargo build --release` first, " \
                "or set AMOSKEAG_BIN to its path."
        end

        found
      end
    end

    def project_root
      @project_root ||= File.expand_path("../..", __dir__)
    end

    def release_build? = binary.include?("release")
  end

  def binary = StressHelper.binary

  # Run an Amoskeag source string through `eval`.
  #
  # Source is passed on argv, so this is limited by ARG_MAX. Anything large
  # should use `run_source` instead, which writes a file.
  #
  # Symbols are positional and the CLI reads the first positional after the
  # source as a data file, so passing symbols requires a data file to occupy
  # that slot. An empty object is written when the caller supplies none.
  def eval_source(source, timeout: DEFAULT_TIMEOUT, memory_mb: DEFAULT_MEMORY_MB, data: nil, symbols: [])
    return spawn_cli(["eval", source], timeout: timeout, memory_mb: memory_mb) if data.nil? && symbols.empty?

    with_tempdir do |dir|
      data_path = File.join(dir, "data.json")
      File.binwrite(data_path, data || "{}")
      spawn_cli(["eval", source, data_path, *symbols], timeout: timeout, memory_mb: memory_mb)
    end
  end

  # Run an Amoskeag source string through `run` by writing it to a temp file.
  # Use this for inputs too large for argv.
  def run_source(source, timeout: DEFAULT_TIMEOUT, memory_mb: DEFAULT_MEMORY_MB, data: nil, symbols: [])
    with_tempdir do |dir|
      src = File.join(dir, "input.amos")
      File.binwrite(src, source)

      args = ["run", src]
      # Symbols are positional after the data file, so a data file must be
      # present for them to be parsed as symbols rather than as one.
      if data || !symbols.empty?
        data_path = File.join(dir, "data.json")
        File.binwrite(data_path, data || "{}")
        args << data_path
      end
      args.concat(symbols)

      spawn_cli(args, timeout: timeout, memory_mb: memory_mb)
    end
  end

  # Spawn the CLI with resource limits and a hard timeout.
  def spawn_cli(args, timeout: DEFAULT_TIMEOUT, memory_mb: DEFAULT_MEMORY_MB)
    limit = memory_mb * 1024 * 1024
    started = Process.clock_gettime(Process::CLOCK_MONOTONIC)

    out_r, out_w = IO.pipe
    err_r, err_w = IO.pipe

    pid = Process.spawn(
      binary, *args,
      out: out_w, err: err_w, in: File::NULL,
      rlimit_as: [limit, limit],
      rlimit_core: [0, 0], # no core dumps; these tests crash on purpose
      pgroup: true
    )
    out_w.close
    err_w.close

    # Drain the pipes on threads. A child that fills a pipe buffer while we
    # block in waitpid would deadlock otherwise.
    out_thread = Thread.new { out_r.read }
    err_thread = Thread.new { err_r.read }

    status = nil
    timed_out = false

    begin
      Timeout.timeout(timeout) { _, status = Process.waitpid2(pid) }
    rescue Timeout::Error
      timed_out = true
      kill_group(pid)
      begin
        _, status = Process.waitpid2(pid)
      rescue Errno::ECHILD
        status = nil
      end
    end

    elapsed = Process.clock_gettime(Process::CLOCK_MONOTONIC) - started
    stdout = out_thread.value.to_s
    stderr = err_thread.value.to_s
    out_r.close
    err_r.close

    build_result(status, timed_out, stdout, stderr, elapsed)
  end

  # Build a source string of `count` items joined by `sep`, wrapped in
  # `open`/`close` repeated `count` times. Keeps the generator cases readable.
  def nest(open, close, count, inner = "1")
    "#{open * count}#{inner}#{close * count}"
  end

  # Assert the CLI survived: it may accept the program or reject it, but it
  # must not abort or hang. This is the core invariant for a sandboxed
  # evaluator handling untrusted source.
  def assert_survives(result, context)
    refute result.hard_failure?,
           "#{context}: expected a clean accept or reject, got #{result.describe}\n" \
           "stderr: #{result.stderr.to_s[0, 400]}"
  end

  # Assert the CLI rejected the program cleanly (non-zero exit, no signal).
  def assert_rejected(result, context)
    assert_survives(result, context)
    assert result.error?,
           "#{context}: expected the program to be rejected, but it #{result.describe}"
  end

  private

  def build_result(status, timed_out, stdout, stderr, elapsed)
    if timed_out
      return Result.new(status: :timeout, stdout: stdout, stderr: stderr, seconds: elapsed)
    end

    if status.nil?
      return Result.new(status: :crash, stdout: stdout, stderr: stderr, seconds: elapsed)
    end

    kind = if status.signaled? then :crash
           elsif status.exitstatus.to_i.zero? then :ok
           else :error
           end

    Result.new(
      status: kind,
      exitstatus: status.exitstatus,
      termsig: status.termsig,
      stdout: stdout,
      stderr: stderr,
      seconds: elapsed
    )
  end

  def kill_group(pid)
    Process.kill("KILL", -Process.getpgid(pid))
  rescue Errno::ESRCH, Errno::EPERM
    begin
      Process.kill("KILL", pid)
    rescue Errno::ESRCH
      nil
    end
  end

  def with_tempdir(&block)
    Dir.mktmpdir("amoskeag-stress", &block)
  end
end

require "timeout"

# Base class for the stress tests.
class StressTest < Minitest::Test
  include StressHelper

  make_my_diffs_pretty!
end
