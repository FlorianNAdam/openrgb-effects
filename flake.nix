{
  description = "Minimal OpenRGB SDK effect client";

  inputs = {
    flake-utils.url = "github:numtide/flake-utils";
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    naersk.url = "github:nix-community/naersk";
  };

  outputs =
    {
      self,
      flake-utils,
      nixpkgs,
      naersk,
    }:
    {
      nixosModules = rec {
        default = import ./nix/module.nix self;
        openrgb-effects = default;
      };
    }
    // flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = (import nixpkgs) {
          inherit system;
        };

        naersk-lib = pkgs.callPackage naersk { };

        openrgb-effects = naersk-lib.buildPackage {
          pname = "openrgb-effects";
          src = ./.;
          meta.mainProgram = "openrgb-effects";
        };
      in
      {
        packages = {
          inherit openrgb-effects;
          default = openrgb-effects;
        };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            clippy
            rust-analyzer
            rustc
            rustfmt
          ];
        };
      }
    );
}
