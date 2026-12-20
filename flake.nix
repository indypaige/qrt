{
  inputs = {
    nixpkgs.url     = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    crane.url       = "github:ipetkov/crane";
  };

  outputs = { nixpkgs, flake-utils, crane, ... }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        clib = crane.mkLib pkgs;

        qrt  = clib.buildPackage {
          src = ./.;
          cargoBuildFlags = [ "--lib" ];
        };
      in {
        packages.default = clib.buildPackage {
          src = ./.;
        };
      });
}
