{ config, ... }:
let
  supportedCompositors = config.sottomano.compositors;
  inherit (config.sottomano) nonCompositorDefaultFeatures;
in
{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (pkgs) lib;
      inherit (config.sottomano) cargoBuild desktopRuntime;
      inherit (cargoBuild) craneLib shellArgs;
      inherit (desktopRuntime) gsettingsRuntime;

      allocatorWrapperFlags = lib.concatStringsSep " " (
        lib.mapAttrsToList (
          variableName: variableValue: "--set-default ${variableName} ${lib.escapeShellArg variableValue}"
        ) desktopRuntime.allocatorEnv
      );

      compositorCargoArgs =
        compositors:
        if lib.naturalSort compositors == lib.naturalSort supportedCompositors then
          shellArgs.cargoExtraArgs
        else
          "${shellArgs.cargoExtraArgs} --no-default-features --features ${
            lib.concatStringsSep "," (compositors ++ nonCompositorDefaultFeatures)
          }";

      buildSottomanoForCompositors =
        {
          compositors ? supportedCompositors,
        }:
        craneLib.buildPackage (
          shellArgs
          // {
            cargoArtifacts = cargoBuild.shellArtifacts;
            doCheck = false;
            cargoExtraArgs = compositorCargoArgs compositors;
            nativeBuildInputs = cargoBuild.commonArgs.nativeBuildInputs ++ [ pkgs.makeBinaryWrapper ];
            postInstall = ''
              mkdir -p $out/libexec
              mv $out/bin/sottomano $out/libexec/sottomano
              makeWrapper $out/libexec/sottomano $out/bin/sottomano \
                ${allocatorWrapperFlags} \
                --prefix PATH : ${gsettingsRuntime.binPath} \
                --prefix PATH : ${lib.makeBinPath desktopRuntime.runtimeDeps} \
                --prefix XDG_DATA_DIRS : ${gsettingsRuntime.schemaDir} \
                --prefix XDG_DATA_DIRS : ${desktopRuntime.soundThemeShare} \
                --prefix GIO_EXTRA_MODULES : ${gsettingsRuntime.gioModules}
            '';
            postFixup = ''
              patchelf --add-rpath ${lib.makeLibraryPath desktopRuntime.runtimeDlopenLibraries} $out/libexec/sottomano
              mkdir -p $out/share/sottomano/include $out/share/systemd/user
              for compositor in ${lib.escapeShellArgs compositors}; do
                $out/libexec/sottomano include-snippet "$compositor" > "$out/share/sottomano/include/$compositor.include"
              done
              $out/libexec/sottomano user-unit --executable $out/bin/sottomano > $out/share/systemd/user/sottomano.service
              mkdir -p $out/share/dbus-1/services
              for bus_name in work.sottomano org.freedesktop.Notifications; do
                $out/libexec/sottomano dbus-service --bus-name "$bus_name" > "$out/share/dbus-1/services/$bus_name.service"
              done
            '';
            passthru = { inherit compositors; };
            meta = {
              mainProgram = "sottomano";
              platforms = lib.platforms.linux;
              license = lib.licenses.gpl3Plus;
            };
          }
        );

      sottomano = lib.makeOverridable buildSottomanoForCompositors { };
    in
    {
      packages = {
        default = sottomano;
        inherit sottomano;
      };

      checks = { inherit sottomano; };
    };
}
