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
            mkdir -p $out/lib/mozilla/native-messaging-hosts
            substitute ${../../ctl/native-messaging}/work.sottomano.browser_pages.json \
              $out/lib/mozilla/native-messaging-hosts/work.sottomano.browser_pages.json \
              --replace-fail '"sottomano-browser-host"' "\"$out/bin/sottomano-browser-host\""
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
      checks = {
        inherit sottomanoctl;
        browser-extension-lint =
          pkgs.runCommand "browser-extension-lint" { nativeBuildInputs = [ pkgs.web-ext ]; }
            ''
              HOME=$TMPDIR web-ext lint --no-config-discovery --source-dir ${../../browser-extension}
              touch $out
            '';
      };
    };
}
