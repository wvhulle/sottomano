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

      cratesXtaskCompiles = pkgs.lib.fileset.toSource {
        root = ../../.;
        fileset = pkgs.lib.fileset.unions [
          ../../Cargo.toml
          ../../tooling/xtask
          ../../toml-config
          ../../bus-contract
          ../../system-ids
        ];
      };

      xtaskSourceAmongStubCrates =
        pkgs.runCommand "sottomano-xtask-source"
          {
            stubWorkspace = craneLib.mkDummySrc { inherit (workspaceArgs) src; };
          }
          ''
            cp -r $stubWorkspace $out
            chmod -R u+w $out
            cp -r --no-preserve=mode ${cratesXtaskCompiles}/. $out/
          '';

      xtask = craneLib.buildPackage (
        workspaceArgs
        // {
          pname = "xtask";
          src = xtaskSourceAmongStubCrates;
          cargoArtifacts = workspaceArtifacts;
          cargoExtraArgs = "--locked --package xtask";
          doCheck = false;
          nativeBuildInputs = workspaceArgs.nativeBuildInputs ++ [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/xtask --prefix PATH : ${
              pkgs.lib.makeBinPath [
                pkgs.cachix
                pkgs.convco
              ]
            }
          '';
          meta.mainProgram = "xtask";
        }
      );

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
      packages = {
        inherit xtask;
        cargo-dependencies = workspaceArtifacts;
      };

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
