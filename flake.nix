{
  description = "Android-style Material 3 shell for Linux phones and tablets";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }:
    let
      each = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" "armv7l-linux" ];
    in {
      packages = each (system: {
        default = nixpkgs.legacyPackages.${system}.callPackage ./packaging/nix/package.nix { };
      });
      nixosModules.default = { pkgs, ... }: {
        services.displayManager.sessionPackages = [ self.packages.${pkgs.system}.default ];
        environment.systemPackages = [ self.packages.${pkgs.system}.default ];
        security.pam.services.pshellmaterial = { };
      };
    };
}
