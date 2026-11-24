{
  pkgs,
  lib,
  config,
  inputs,
  ...
}:

{
  # https://devenv.sh/basics/
  # env.GREET = "devenv";

  # https://devenv.sh/packages/
  # packages = [ pkgs.git ];

  # https://devenv.sh/languages/
  languages.rust.enable = true;

  # https://devenv.sh/processes/
  # processes.dev.exec = "${lib.getExe pkgs.watchexec} -n -- ls -la";

  # https://devenv.sh/services/
  # services.postgres.enable = true;

  # https://devenv.sh/scripts/
  # scripts.hello.exec = ''
  #   echo hello from $GREET
  # '';

  # https://devenv.sh/basics/
  # enterShell = ''
  # '';

  # https://devenv.sh/tasks/
  # tasks = {
  #   "myproj:setup".exec = "mytool build";
  #   "devenv:enterShell".after = [ "myproj:setup" ];
  # };

  # https://devenv.sh/tests/
  enterTest = ''
    cargo test
  '';

  # https://devenv.sh/git-hooks/
  # git-hooks.hooks.shellcheck.enable = true;

  git-hooks.hooks.clippy = {
    enable = true;
    settings = {
      denyWarnings = true;
      extraArgs = "--all-targets";
      # Lints that currently fire on the existing code base. They are not
      # enforced until they are fixed; remove entries from this list as the
      # warnings get resolved.
      allowedLints = [
        "clippy::from_over_into"
        "clippy::into_iter_on_ref"
        "clippy::items_after_test_module"
        "clippy::iter_without_into_iter"
        "clippy::must_use_candidate"
        "clippy::redundant_else"
        "clippy::struct_field_names"
        "clippy::uninlined_format_args"
      ];
    };
  };

  # See full reference at https://devenv.sh/reference/options/
}
