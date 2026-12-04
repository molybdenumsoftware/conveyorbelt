{
  inputs,
  lib,
  ...
}: {
  flake-file.inputs.make-shell = {
    url = "github:nicknovitski/make-shell";
    flake = false;
  };

  imports = ["${inputs.make-shell}/flake-module.nix"];

  perSystem = {pkgs, ...}: {
    make-shells.default = {
      shellHook = ''
        export SHELL="${pkgs.bashInteractive}/bin/bash"
      '';

      env =
        pkgs.conveyorbeltShared.check.env
        // {
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
          # TODO remove this, more recent crate2nix allowing
          _CARGO_PKG_DESCRIPTION = (import ../meta.nix lib).description;
        };

      packages = with pkgs; [
        cargo
        clippy
        rust-analyzer
        rustc
        rustfmt
      ];
    };
  };
}
