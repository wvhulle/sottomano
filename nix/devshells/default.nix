{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (pkgs) lib;
      inherit (config.sottomano) cargoBuild desktopRuntime;
      inherit (desktopRuntime) gsettingsRuntime soundThemeShare;
    in
    {
      devShells.default = cargoBuild.craneLib.devShell {
        inputsFrom = [ cargoBuild.workspaceArtifacts ];
        packages = [
          cargoBuild.cargoDylint
          pkgs.cargo-deny
          pkgs.diesel-cli
          pkgs.glib.bin
          pkgs.mdbook
          pkgs.mdbook-mermaid
          pkgs.static-web-server
          config.treefmt.build.wrapper
        ]
        ++ config.pre-commit.settings.enabledPackages
        ++ desktopRuntime.runtimeDeps;
        env =
          desktopRuntime.allocatorEnv
          // config.sottomano.iconSets
          // cargoBuild.wildLinkerEnv
          // {
            LD_LIBRARY_PATH = "${lib.makeLibraryPath desktopRuntime.runtimeDlopenLibraries}:${pkgs.addDriverRunpath.driverLink}/lib";
          };
        shellHook = ''
          export XDG_DATA_DIRS="${gsettingsRuntime.schemaDir}:${soundThemeShare}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
          export GIO_EXTRA_MODULES="${gsettingsRuntime.gioModules}''${GIO_EXTRA_MODULES:+:$GIO_EXTRA_MODULES}"
          ${config.pre-commit.installationScript}
        '';
      };
    };
}
