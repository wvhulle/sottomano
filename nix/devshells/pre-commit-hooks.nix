{ inputs, ... }:
{
  imports = [ inputs.git-hooks.flakeModule ];

  perSystem =
    { config, pkgs, ... }:
    {
      pre-commit.settings = {
        package = pkgs.prek;
        default_stages = [
          "pre-commit"
          "pre-push"
        ];
        hooks = {
          treefmt = {
            enable = true;
            packageOverrides.treefmt = config.treefmt.build.wrapper;
          };
          ast-grep-rule-tests = {
            enable = true;
            name = "ast-grep rule tests";
            entry = "${pkgs.lib.getExe pkgs.ast-grep} test --skip-snapshot-tests";
            pass_filenames = false;
          };
          ast-grep-rules = {
            enable = true;
            name = "ast-grep design rules";
            entry = "${pkgs.lib.getExe pkgs.ast-grep} scan --error";
            pass_filenames = false;
          };
        };
      };
    };
}
