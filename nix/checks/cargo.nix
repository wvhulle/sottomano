{ config, ... }:
let
  supportedCompositors = config.sottomano.compositors;
in
{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (config.sottomano) cargoBuild desktopRuntime;
      inherit (cargoBuild) craneLib workspaceArgs workspaceArtifacts;

      clippyForCompositor = compositor: {
        name = "cargo-clippy-${compositor}";
        value = craneLib.cargoClippy (
          workspaceArgs
          // {
            pname = "sottomano-only-${compositor}";
            cargoArtifacts = workspaceArtifacts;
            cargoExtraArgs = "--locked -p sottomano --no-default-features --features ${compositor}";
            cargoClippyExtraArgs = "--all-targets";
          }
        );
      };
    in
    {
      packages.cargo-dependencies = workspaceArtifacts;

      checks = {
        cargo-test = craneLib.cargoTest (
          workspaceArgs
          // cargoBuild.showcaseFonts
          // {
            cargoArtifacts = workspaceArtifacts;
            doInstallCargoArtifacts = false;
            RUST_BACKTRACE = "1";
            RUST_TEST_THREADS = "1";
            XDG_DATA_DIRS = desktopRuntime.soundThemeShare;
          }
        );
        cargo-deny = craneLib.cargoDeny (
          workspaceArgs
          // {
            cargoExtraArgs = "--locked";
            cargoDenyChecks = "bans licenses sources";
          }
        );
        cargo-clippy = craneLib.cargoClippy (
          workspaceArgs
          // {
            cargoArtifacts = workspaceArtifacts;
            cargoClippyExtraArgs = "--all-targets";
          }
        );
        config-docs-current = craneLib.mkCargoDerivation (
          workspaceArgs
          // {
            pname = "sottomano-config-docs-current";
            cargoArtifacts = workspaceArtifacts;
            doInstallCargoArtifacts = false;
            preBuild = ''
              cp ${../../docs/configuration.md} docs/configuration.md
            '';
            buildPhaseCargoCommand = "cargoWithProfile run --locked --package xtask -- update-config-docs --check";
            installPhaseCommand = "mkdir -p $out";
          }
        );
      }
      // pkgs.lib.listToAttrs (map clippyForCompositor supportedCompositors);
    };
}
