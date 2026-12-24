{
  description = "Trunk, a fast, native desktop Git GUI";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;

      release = lib.importJSON ./nix/release.json;

      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
    in
    {
      packages = lib.genAttrs systems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          inherit (pkgs.stdenv.hostPlatform) isDarwin isLinux;

          meta = {
            description = "Fast, native desktop Git GUI";
            homepage = "https://github.com/joaofnds/trunk";
            license = lib.licenses.asl20;
            mainProgram = "trunk";
          };

          released = pkgs.stdenvNoCC.mkDerivation {
            pname = "trunk-bin";
            inherit (release) version;
            src = pkgs.fetchurl release.files.${system};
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

            meta = meta // {
              sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
            };
          };

          nodeModules = pkgs.stdenvNoCC.mkDerivation {
            name = "trunk-node-modules-${pkgs.bun.version}-${builtins.hashFile "sha256" ./bun.lock}";
            src = self;

            nativeBuildInputs = [
              pkgs.bun
              pkgs.writableTmpDirAsHomeHook
            ];

            buildPhase = ''
              bun install --frozen-lockfile --ignore-scripts --no-progress \
                --os=linux --os=darwin --cpu=x64 --cpu=arm64 --libc=glibc
            '';
            installPhase = ''cp -r node_modules "$out"'';
            dontFixup = true;

            impureEnvVars = lib.fetchers.proxyImpureEnvVars;
            outputHashMode = "recursive";
            outputHash = "sha256-YCXocyEXqKSG7rVaQyRMzOEimjPJ0zpCQn1qBZKzeeo=";
          };

          source = pkgs.rustPlatform.buildRustPackage (finalAttrs: {
            pname = "trunk";
            version = (lib.importTOML ./src-tauri/Cargo.toml).package.version;
            src = self;

            cargoRoot = "src-tauri";
            buildAndTestSubdir = finalAttrs.cargoRoot;
            cargoLock.lockFile = ./src-tauri/Cargo.lock;

            nativeBuildInputs = [
              pkgs.bun
              pkgs.cargo-tauri.hook
              pkgs.nodejs
              pkgs.pkg-config
            ]
            ++ lib.optional isLinux pkgs.wrapGAppsHook3
            ++ lib.optionals isDarwin [
              pkgs.makeWrapper
              pkgs.rcodesign
            ];

            buildInputs = [
              pkgs.openssl
            ]
            ++ lib.optionals isLinux [
              pkgs.glib-networking
              pkgs.webkitgtk_4_1
            ];

            dontCargoUseSystemLibs = true;
            env.OPENSSL_NO_VENDOR = "1";

            postPatch = ''
              cp -r ${nodeModules} node_modules
              chmod -R u+w node_modules
              patchShebangs --build node_modules
            '';

            tauriBuildFlags = [ "--no-sign" ];
            doCheck = false;

            postFixup = lib.optionalString isDarwin ''
              app="$out/Applications/Trunk.app"
              rcodesign sign --entitlements-xml-file "$cargoRoot/Entitlements.plist" "$app"
              makeWrapper "$app/Contents/MacOS/trunk" "$out/bin/trunk"
            '';

            inherit meta;
          });
        in
        {
          default = if release.files ? ${system} then released else source;
          inherit source;
        }
      );
    };
}
