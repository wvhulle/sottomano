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
              pkgs.mdbook
              pkgs.mdbook-mermaid
              pkgs.lychee
              fontSubsetter
            ];
            SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
          }
          ''
            xtask documentation-site --book-sources $src \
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
