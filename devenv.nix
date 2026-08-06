{ pkgs, lib, config, inputs, ... }:

{
  # https://devenv.sh/packages/
  packages = with pkgs; [ git libyaml openssl lld llvm_18 zig ];

  # Toolchain version, components, and targets all come from
  # ./rust-toolchain.toml so the dev shell and CI resolve identically.
  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };

  env.CARGO_HOME = "${config.devenv.root}/.devenv/cargo";
  env.LLVM_SYS_180_PREFIX = "${pkgs.llvm_18.dev}";

  enterShell = ''

  '';

  git-hooks.hooks = {
    rustfmt.enable = true;
  };

}
