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
      env =
        pkgs.conveyorbeltWorkspace.workspaceMembers
        |> lib.concatMapAttrs (_: member: member.build.passthru.env or {})
        |> lib.filterAttrs (n: _: !(lib.hasPrefix "CARGO_" n))
        |> lib.mergeAttrs pkgs.conveyorbelt.passthru.testEnv
        |> lib.mergeAttrs {
          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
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
