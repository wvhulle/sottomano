{ lib, ... }:
{
  perSystem =
    { pkgs, ... }:
    let
      pinnedIconSets = lib.importTOML ../icon-sets.toml;

      unpackedIconSet =
        setName: pinnedSet:
        pkgs.srcOnly {
          name = "icon-set-${setName}";
          src = pkgs.fetchurl {
            inherit (pinnedSet) url sha256;
          };
          postPatch = lib.concatMapStrings (aliasDirectory: ''
            cp --archive ${aliasDirectory}/. ${pinnedSet.svg_directory}/
          '') (pinnedSet.alias_directories or [ ]);
        };
    in
    {
      options.sottomano.iconSets = lib.mkOption {
        type = lib.types.attrsOf lib.types.str;
        readOnly = true;
        description = "SVG directory of each pinned icon set in icon-sets.toml, keyed by the environment variable the build reads it from.";
      };

      config.sottomano.iconSets = lib.mapAttrs' (
        setName: pinnedSet:
        lib.nameValuePair pinnedSet.variable "${unpackedIconSet setName pinnedSet}/${pinnedSet.svg_directory}"
      ) pinnedIconSets;
    };
}
