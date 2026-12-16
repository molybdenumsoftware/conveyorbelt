{
  lib,
  callPackage,
  conveyorbeltCargoNix,
}:
# IFD
callPackage conveyorbeltCargoNix {
  buildRustCrateForPkgs = pkgs:
    pkgs.buildRustCrate.override {
      defaultCrateOverrides =
        pkgs.defaultCrateOverrides
        // {
          static-web-server = attrs: {
            # otherwise retries forever
            env.CARGO_NET_OFFLINE = true;
          };

          test-util = attrs: let
            env =
              {
                NU_EXE = lib.getExe pkgs.nushell;
                _BASH_EXE = lib.getExe pkgs.bash;
                CHROMIUM_EXE = lib.getExe pkgs.brave;
                _FONTCONFIG_FILE = pkgs.makeFontsConf {fontDirectories = [];};
              }
              // lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
                DBUS_DAEMON_EXE = lib.getExe' pkgs.dbus "dbus-daemon";
                DBUS_SESSION_CONFIG_FILE = "${pkgs.dbus}/share/dbus-1/session.conf";
                WESTON_EXE = lib.getExe pkgs.westonLite;
              };
          in {
            inherit env;
            passthru = {inherit env;};
          };

          conveyorbelt = attrs: let
            meta = import ../meta.nix lib;
            env = {
              CARGO_CRATE_NAME = attrs.crateName;
              # TODO a more recent version of crate2nix provides these
              _CARGO_PKG_DESCRIPTION = meta.description;
              LN_EXE = lib.getExe' pkgs.coreutils "ln";
              UNLINK_EXE = lib.getExe' pkgs.coreutils "unlink";
              CHROMIUMOXIDE_VERSION =
                ../../Cargo.lock
                |> lib.readFile
                |> lib.fromTOML
                |> lib.getAttr "package"
                |> lib.findSingle (p: p.name == "chromiumoxide") (throw "not found") (throw "found multiple")
                |> lib.getAttr "version";
            };
          in {
            dontStrip = true;
            extraRustcOpts = ["-Dwarnings" "-Wclippy::all"];
            inherit meta env;
            passthru = {inherit env;};
          };
        };
    };
}
