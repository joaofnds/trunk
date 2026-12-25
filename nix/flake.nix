{
  description = "Trunk, a fast, native desktop Git GUI";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      inherit (nixpkgs) lib;

      release = lib.importJSON ./release.json;
    in
    {
      packages = lib.mapAttrs (
        system: file:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (pkgs.stdenv.hostPlatform) isDarwin isLinux;
        in
        {
          default = pkgs.stdenvNoCC.mkDerivation {
            pname = "trunk";
            inherit (release) version;
            src = pkgs.fetchurl file;
            sourceRoot = ".";

            nativeBuildInputs =
              lib.optional isDarwin pkgs.makeWrapper
              ++ lib.optionals isLinux [
                pkgs.autoPatchelfHook
                pkgs.dpkg
                pkgs.wrapGAppsHook3
              ];

            buildInputs = lib.optionals isLinux [
              pkgs.glib-networking
              pkgs.stdenv.cc.cc.lib
              pkgs.webkitgtk_4_1
            ];

            installPhase =
              if isDarwin then
                ''
                  mkdir -p "$out/Applications"
                  mv Trunk.app "$out/Applications"
                  makeWrapper "$out/Applications/Trunk.app/Contents/MacOS/trunk" "$out/bin/trunk"
                ''
              else
                ''mv root/usr "$out"'';
            dontStrip = true;

            meta = {
              description = "Fast, native desktop Git GUI";
              homepage = "https://github.com/joaofnds/trunk";
              license = lib.licenses.asl20;
              mainProgram = "trunk";
              sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
            };
          };
        }
      ) release.files;
    };
}
