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

      workspaceVersion = (lib.importTOML ../../Cargo.toml).workspace.package.version;

      browser-extension-source =
        pkgs.runCommand "sottomano-browser-pages-source" { nativeBuildInputs = [ pkgs.jq ]; }
          ''
            cp --recursive ${../../browser-extension} $out
            chmod --recursive u+w $out
            jq --arg version ${workspaceVersion} '.version = $version' \
              ${../../browser-extension}/manifest.json > $out/manifest.json
          '';

      firefoxWithBrowserHost = pkgs.firefox.override { nativeMessagingHosts = [ sottomanoctl ]; };

      browser-extension-firefox =
        pkgs.runCommand "sottomano-browser-extension-firefox"
          {
            nativeBuildInputs = [ pkgs.makeWrapper ];
            meta.mainProgram = "sottomano-browser-extension-firefox";
          }
          ''
            makeWrapper ${lib.getExe pkgs.web-ext} $out/bin/sottomano-browser-extension-firefox \
              --add-flags "run --no-config-discovery" \
              --add-flags "--source-dir ${browser-extension-source}" \
              --add-flags "--firefox ${lib.getExe firefoxWithBrowserHost}"
          '';
    in
    {
      packages = {
        inherit sottomanoctl;
        inherit browser-extension-source;
        inherit browser-extension-firefox;
        browser-extension =
          pkgs.runCommand "sottomano-browser-pages.xpi" { nativeBuildInputs = [ pkgs.web-ext ]; }
            ''
              HOME=$TMPDIR web-ext build --no-config-discovery \
                --source-dir ${browser-extension-source} --artifacts-dir $TMPDIR/artifacts \
                --filename sottomano-browser-pages.xpi
              cp $TMPDIR/artifacts/sottomano-browser-pages.xpi $out
            '';
      };
      checks = {
        inherit sottomanoctl;
        browser-extension-lint =
          pkgs.runCommand "browser-extension-lint" { nativeBuildInputs = [ pkgs.web-ext ]; }
            ''
              HOME=$TMPDIR web-ext lint --no-config-discovery --source-dir ${browser-extension-source}
              touch $out
            '';
      };
    };
}
