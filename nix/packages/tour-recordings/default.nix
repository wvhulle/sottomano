{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (pkgs) lib;
      inherit (config.sottomano) cargoBuild;

      showcaseRecorder = cargoBuild.craneLib.buildPackage (
        cargoBuild.showcaseArgs
        // cargoBuild.showcaseFonts
        // {
          cargoArtifacts = cargoBuild.showcaseArtifacts;
          doCheck = false;
        }
      );

      demoScriptDirectory = ../../../tooling/tour-recordings/src/demo_script;
      demoNames =
        lib.concatMap
          (
            scriptFile:
            lib.concatMap (scriptPiece: if lib.isList scriptPiece then scriptPiece else [ ]) (
              builtins.split ''name: "([a-z0-9_]+)"'' (builtins.readFile (demoScriptDirectory + "/${scriptFile}"))
            )
          )
          (
            lib.attrNames (
              lib.filterAttrs (_: fileKind: fileKind == "regular") (builtins.readDir demoScriptDirectory)
            )
          );

      recordingRenderEnvironment = {
        inherit (cargoBuild.showcaseFonts) FONTCONFIG_FILE;
        XDG_DATA_DIRS = config.sottomano.desktopRuntime.soundThemeShare;
        nativeBuildInputs = [ pkgs.fontconfig ];
        LANG = "en_US.UTF-8";
        VK_ICD_FILENAMES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
        LD_LIBRARY_PATH = lib.makeLibraryPath [ pkgs.vulkan-loader ];
        LP_NUM_THREADS = "4";
      };

      singleDemoRecordings = lib.listToAttrs (
        map (demoName: {
          name = "recording-${demoName}";
          value = pkgs.runCommand "sottomano-recording-${demoName}" recordingRenderEnvironment ''
            HOME=$TMPDIR XDG_CACHE_HOME=$TMPDIR/cache \
              ${lib.getExe' showcaseRecorder "record"} render --output $out --jobs 1 ${demoName}
          '';
        }) demoNames
      );
    in
    {
      packages = singleDemoRecordings // {
        showcase-recordings = pkgs.symlinkJoin {
          name = "sottomano-tour-recordings";
          paths = lib.attrValues singleDemoRecordings;
        };
      };
    };
}
