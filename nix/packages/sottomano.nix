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

      selectedFeatureCargoArgs =
        { compositors, withLibvirt }:
        if lib.naturalSort compositors == lib.naturalSort supportedCompositors && !withLibvirt then
          shellArgs.cargoExtraArgs
        else
          "${shellArgs.cargoExtraArgs} --no-default-features --features ${
            lib.concatStringsSep "," (
              compositors ++ nonCompositorDefaultFeatures ++ lib.optional withLibvirt "libvirt-domains"
            )
          }";

      buildSottomanoWithFeatures =
        {
          compositors ? supportedCompositors,
          withLibvirt ? false,
        }:
        craneLib.buildPackage (
          shellArgs
          // {
            cargoArtifacts = cargoBuild.shellArtifacts;
            doCheck = false;
            cargoExtraArgs = selectedFeatureCargoArgs { inherit compositors withLibvirt; };
            nativeBuildInputs = cargoBuild.commonArgs.nativeBuildInputs ++ [ pkgs.makeBinaryWrapper ];
            postInstall = ''
              mkdir -p $out/libexec
              mv $out/bin/sottomano $out/libexec/sottomano
              install -Dm644 ${../../logo.svg} $out/share/icons/hicolor/scalable/apps/sottomano.svg
              makeWrapper $out/libexec/sottomano $out/bin/sottomano \
                ${allocatorWrapperFlags} \
                --prefix PATH : ${gsettingsRuntime.binPath} \
                --suffix PATH : ${lib.makeBinPath desktopRuntime.runtimeDeps} \
                --prefix XDG_DATA_DIRS : ${gsettingsRuntime.schemaDir} \
                --prefix XDG_DATA_DIRS : ${desktopRuntime.soundThemeShare} \
                --prefix GIO_EXTRA_MODULES : ${gsettingsRuntime.gioModules}
            '';
            postFixup = ''
              patchelf --add-rpath ${lib.makeLibraryPath desktopRuntime.runtimeDlopenLibraries} $out/libexec/sottomano
              mkdir -p $out/share/sottomano/include $out/lib/systemd/user
              for compositor in ${lib.escapeShellArgs compositors}; do
                $out/libexec/sottomano include-snippet "$compositor" > "$out/share/sottomano/include/$compositor.include"
              done
              $out/libexec/sottomano user-unit --executable $out/bin/sottomano > $out/lib/systemd/user/sottomano.service
            '';
            passthru = { inherit compositors withLibvirt; };
            meta = {
              mainProgram = "sottomano";
              platforms = lib.platforms.linux;
              license = lib.licenses.gpl3Plus;
            };
          }
        );

      sottomano = lib.makeOverridable buildSottomanoWithFeatures { };
    in
    {
      packages = {
        default = sottomano;
        inherit sottomano;
      };

      checks = { inherit sottomano; };
    };
}
