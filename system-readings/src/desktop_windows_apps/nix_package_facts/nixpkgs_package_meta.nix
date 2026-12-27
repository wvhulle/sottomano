package: {
  storePath = package.outPath;
  inherit (package) version;
  position = package.meta.position or null;
  homepage =
    let
      listedHomepage = package.meta.homepage or null;
    in
    if builtins.isList listedHomepage then builtins.head listedHomepage else listedHomepage;
  license = package.meta.license.spdxId or null;
}
