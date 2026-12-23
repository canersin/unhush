{
  description = "Unhush: opens blocked sites with one button";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      forAllSystems = f: nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = forAllSystems (pkgs: rec {
        unhush = pkgs.callPackage ./packaging/nix/package.nix { };
        default = unhush;
      });
      nixosModules.default = import ./packaging/nix/module.nix self;
    };
}
