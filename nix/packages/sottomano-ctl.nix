{ self, ... }:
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
            substitute ${../../app-integration/src/browser/firefox/firefox-extension/work.sottomano.browser_pages.json} \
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

      flakeRevisionMinute = toString (self.lastModified / 60);

      versionedExtensionSource =
        extensionVersion:
        pkgs.runCommand "sottomano-browser-pages-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
          mkdir $out
          cp --recursive ${../../app-integration/src/browser/firefox/firefox-extension/icons} $out/icons
          cp ${../../app-integration/src/browser/firefox/firefox-extension}/*.{js,html,css} $out/
          jq --arg version ${extensionVersion} '.version = $version' \
            ${../../app-integration/src/browser/firefox/firefox-extension/manifest.json} > $out/manifest.json
        '';

      firefox-extension-source = versionedExtensionSource workspaceVersion;

      firefoxWithBrowserHost = pkgs.firefox.override { nativeMessagingHosts = [ sottomanoctl ]; };

      firefox-extension-run =
        pkgs.runCommand "sottomano-firefox-extension-run"
          {
            nativeBuildInputs = [ pkgs.makeWrapper ];
            meta.mainProgram = "sottomano-firefox-extension-run";
          }
          ''
            makeWrapper ${lib.getExe pkgs.web-ext} $out/bin/sottomano-firefox-extension-run \
              --add-flags "run --no-config-discovery" \
              --add-flags "--source-dir ${firefox-extension-source}" \
              --add-flags "--firefox ${lib.getExe firefoxWithBrowserHost}"
          '';
    in
    {
      packages = {
        inherit sottomanoctl;
        inherit firefox-extension-source;
        inherit firefox-extension-run;
        firefox-extension =
          pkgs.runCommand "sottomano-browser-pages.xpi" { nativeBuildInputs = [ pkgs.web-ext ]; }
            ''
              HOME=$TMPDIR web-ext build --no-config-discovery \
                --source-dir ${versionedExtensionSource "${workspaceVersion}.${flakeRevisionMinute}"} \
                --artifacts-dir $TMPDIR/artifacts \
                --filename sottomano-browser-pages.xpi
              cp $TMPDIR/artifacts/sottomano-browser-pages.xpi $out
            '';
      };
      checks = {
        inherit sottomanoctl;
        firefox-extension-lint =
          pkgs.runCommand "firefox-extension-lint" { nativeBuildInputs = [ pkgs.web-ext ]; }
            ''
              HOME=$TMPDIR web-ext lint --no-config-discovery --source-dir ${firefox-extension-source}
              touch $out
            '';
      };
    };
}
