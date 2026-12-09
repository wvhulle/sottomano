{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (pkgs) lib;
      inherit (config.sottomano.cargoBuild) craneLib commonArgs;

      controlArgs = commonArgs // {
        pname = "sottomanoctl";
        cargoExtraArgs = "--locked -p sottomano-ctl";
      };

      sottomanoctl = craneLib.buildPackage (
        controlArgs
        // {
          cargoArtifacts = craneLib.buildDepsOnly controlArgs;
          doCheck = false;
          postInstall = ''
            mkdir -p $out/share/sottomanoctl/hooks
            for hook in ${../../ctl/hooks}/sottomano.*; do
              substitute "$hook" "$out/share/sottomanoctl/hooks/$(basename "$hook")" \
                --replace-fail "sottomanoctl shell" "$out/bin/sottomanoctl shell"
            done
          '';
          meta = {
            mainProgram = "sottomanoctl";
            description = "Control client for the sottomano desktop shell";
            platforms = lib.platforms.linux;
            license = lib.licenses.gpl3Plus;
          };
        }
      );
    in
    {
      packages = { inherit sottomanoctl; };
      checks = { inherit sottomanoctl; };
    };
}
