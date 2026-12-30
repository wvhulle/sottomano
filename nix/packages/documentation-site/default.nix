{
  perSystem =
    { config, pkgs, ... }:
    let
      inherit (pkgs) lib;
      inherit (config.sottomano) cargoBuild;

      xtask = cargoBuild.craneLib.buildPackage (
        cargoBuild.workspaceArgs
        // {
          pname = "sottomano-xtask";
          cargoArtifacts = cargoBuild.workspaceArtifacts;
          cargoExtraArgs = "--locked -p xtask";
          doCheck = false;
          meta.mainProgram = "xtask";
        }
      );

      guideDocs = cargoBuild.craneLib.buildPackage (
        cargoBuild.workspaceArgs
        // {
          pname = "sottomano-guide-docs";
          cargoArtifacts = cargoBuild.workspaceArtifacts;
          cargoExtraArgs = "--locked -p sottomano-guide-docs";
          doCheck = false;
          meta.mainProgram = "sottomano-guide-docs";
        }
      );

      fontSubsetter = pkgs.python3.withPackages (pythonPackages: [
        pythonPackages.fonttools
        pythonPackages.brotli
      ]);

      documentationSite =
        pkgs.runCommand "sottomano-documentation-site"
          {
            src = lib.fileset.toSource {
              root = ../../..;
              fileset = lib.fileset.unions [
                ../../../book.toml
                ../../../docs
                ../../../README.md
                ../../../logo.svg
              ];
            };
            nativeBuildInputs = [
              xtask
              guideDocs
              pkgs.mdbook
              pkgs.mdbook-mermaid
              pkgs.lychee
              pkgs.fontconfig
              fontSubsetter
            ];
            inherit (cargoBuild.showcaseFonts) FONTCONFIG_FILE;
            XDG_DATA_DIRS = config.sottomano.desktopRuntime.soundThemeShare;
            SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
          }
          ''
            sottomano-guide-docs --guide-sources $src/docs/guide --output guide
            xtask documentation-site --book-sources $src \
              --filled-guide guide \
              --recordings ${config.packages.showcase-recordings}/recordings \
              --lilex-fonts ${pkgs.lilex}/share/fonts/truetype \
              --plex-sans-fonts ${pkgs.ibm-plex}/share/fonts/truetype \
              --output $out
          '';
    in
    {
      packages.documentation-site = documentationSite;
      checks.documentation-site = documentationSite;
    };
}
