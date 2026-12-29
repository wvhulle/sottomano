{ inputs, lib, ... }:
{
  options.sottomano.compositors = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    readOnly = true;
    default = (lib.importTOML ../sottomano/Cargo.toml).features.compositors;
    description = "Compositors sottomano supports: the members of its `compositors` cargo feature.";
  };

  options.sottomano.nonCompositorDefaultFeatures = lib.mkOption {
    type = lib.types.listOf lib.types.str;
    readOnly = true;
    default = lib.remove "compositors" (lib.importTOML ../sottomano/Cargo.toml).features.default;
    description = "The default cargo features of sottomano other than the compositors.";
  };

  config.perSystem =
    { config, pkgs, ... }:
    let
      inherit (config.sottomano.desktopRuntime) runtimeDlopenLibraries;

      rustToolchain =
        (inputs.rust-overlay.lib.mkRustBin { } pkgs).fromRustupToolchainFile
          ../rust-toolchain.toml;

      craneLib = (inputs.crane.mkLib pkgs).overrideToolchain (
        toolchainPkgs:
        (inputs.rust-overlay.lib.mkRustBin { } toolchainPkgs).fromRustupToolchainFile ../rust-toolchain.toml
      );

      dylintToolkit = inputs.dylint-nix.lib.mkDylintToolkit pkgs;

      cargoDylint = dylintToolkit.cargoDylint {
        libraries = [
          {
            src = inputs.kanna;
            pattern = "lints";
          }
        ];
      };

      workspaceMemberDirectories =
        map (member: ../. + "/${member}")
          (lib.importTOML ../Cargo.toml).workspace.members;

      cargoWorkspaceFileset = lib.fileset.unions (
        [
          ../Cargo.toml
          ../Cargo.lock
          ../.cargo
        ]
        ++ map (
          memberDirectory:
          lib.fileset.difference memberDirectory (
            lib.fileset.unions [
              ../app-integration/src/browser/firefox/firefox-extension
              ../app-integration/src/browser/firefox/hide-tab-bar.css
            ]
          )
        ) workspaceMemberDirectories
      );

      src = lib.fileset.toSource {
        root = ../.;
        fileset = lib.fileset.unions [
          cargoWorkspaceFileset
          ../zones/clippy.toml
          ../.clippy.toml
          ../deny.toml
          ../docs/guide
        ];
      };

      vendoredCargoDeps = craneLib.vendorCargoDeps {
        inherit src;
        overrideVendorGitCheckout =
          checkoutPackages: checkoutDrv:
          if builtins.any (checkoutPackage: checkoutPackage.name == "niri-ipc") checkoutPackages then
            checkoutDrv.overrideAttrs (previousAttrs: {
              postPatch = (previousAttrs.postPatch or "") + ''
                rm -rf docs/wiki
              '';
            })
          else
            checkoutDrv;
      };

      wildLinkerEnv = {
        CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=wild";
      };

      dependencyBuildArgs = wildLinkerEnv // {
        inherit src;
        cargoVendorDir = vendoredCargoDeps;
        version = (lib.importTOML ../Cargo.toml).workspace.package.version;
        strictDeps = true;
        NIX_OUTPATH_USED_AS_RANDOM_SEED = "sottomanos";
        nativeBuildInputs = [
          pkgs.pkg-config
          pkgs.autoAddDriverRunpath
          pkgs.rustPlatform.bindgenHook
          pkgs.wild
        ];
        buildInputs = runtimeDlopenLibraries ++ [
          pkgs.systemd
          pkgs.pipewire
          pkgs.openssl
          pkgs.libvirt
          pkgs.sqlite
        ];
      };

      commonArgs = config.sottomano.iconSets // dependencyBuildArgs;

      shellDependencyArtifacts = craneLib.buildDepsOnly (
        dependencyBuildArgs
        // {
          inherit (shellArgs) pname cargoExtraArgs;
          cargoCheckCommand = "true";
          doCheck = false;
        }
      );

      showcaseDependencyArtifacts = craneLib.mkCargoDerivation (
        dependencyBuildArgs
        // {
          pname = "${showcaseArgs.pname}-deps";
          src = craneLib.mkDummySrc { inherit src; };
          cargoArtifacts = shellDependencyArtifacts;
          buildPhaseCargoCommand = "cargoWithProfile build ${showcaseArgs.cargoExtraArgs}";
          doInstallCargoArtifacts = true;
        }
      );

      devDependencyArtifacts = craneLib.buildDepsOnly (
        dependencyBuildArgs
        // {
          pname = workspaceArgs.pname;
          inherit (workspaceArgs) cargoExtraArgs CARGO_PROFILE CARGO_PROFILE_DEV_DEBUG;
        }
      );

      shellArgs = commonArgs // {
        pname = "sottomano";
        cargoExtraArgs = "--locked -p sottomano";
      };

      sourcesAffectingRecordings =
        let
          showcaseCrateSources = lib.fileset.toSource {
            root = ../.;
            fileset = lib.fileset.unions [
              (lib.fileset.difference cargoWorkspaceFileset (
                lib.fileset.unions [
                  ../sottomano
                  ../tooling/xtask
                  ../tooling/guide-docs
                  ../tooling/widget-scenes/tests
                ]
              ))
              ../sottomano/Cargo.toml
              ../tooling/xtask/Cargo.toml
              ../tooling/guide-docs/Cargo.toml
            ];
          };
        in
        pkgs.runCommand "sottomano-showcase-source" { } ''
          cp -r ${showcaseCrateSources} $out
          chmod -R u+w $out
          mkdir -p $out/sottomano/src $out/tooling/xtask/src $out/tooling/guide-docs/src
          touch $out/sottomano/src/main.rs \
            $out/sottomano/src/secret_memory_holders_main.rs \
            $out/tooling/xtask/src/main.rs \
            $out/tooling/guide-docs/src/main.rs
        '';

      showcaseArgs = commonArgs // {
        src = sourcesAffectingRecordings;
        pname = "sottomano-tour-recordings";
        cargoExtraArgs = "--locked -p sottomano-tour-recordings";
      };

      workspaceArgs = commonArgs // {
        pname = "sottomano-workspace";
        cargoExtraArgs = "--locked --workspace --features sottomano/libvirt-domains";
        CARGO_PROFILE = "dev";
        CARGO_PROFILE_DEV_DEBUG = "0";
      };

      showcaseFonts = {
        nativeBuildInputs = commonArgs.nativeBuildInputs ++ [ pkgs.fontconfig ];
        FONTCONFIG_FILE = pkgs.makeFontsConf {
          fontDirectories = [
            pkgs.ibm-plex
            pkgs.nerd-fonts.lilex
            pkgs.dejavu_fonts
          ];
          includes = [ ./packages/tour-recordings/fonts.conf.d ];
        };
      };
    in
    {
      options.sottomano = {
        cargoBuild = lib.mkOption {
          type = lib.types.lazyAttrsOf lib.types.raw;
          readOnly = true;
          description = "The Rust toolchain, crane library, cargo build arguments and dependency artifacts shared by every cargo derivation.";
        };
      };

      config.sottomano = {
        cargoBuild = {
          inherit
            rustToolchain
            craneLib
            dylintToolkit
            cargoDylint
            commonArgs
            shellArgs
            showcaseArgs
            workspaceArgs
            showcaseFonts
            wildLinkerEnv
            ;
          shellArtifacts = shellDependencyArtifacts;
          workspaceArtifacts = devDependencyArtifacts;
          showcaseArtifacts = showcaseDependencyArtifacts;
        };
      };
    };
}
