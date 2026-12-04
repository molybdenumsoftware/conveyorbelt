{
  lib,
  callPackage,
  conveyorbeltCargoNix,
  conveyorbeltShared,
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

          test-util = attrs: {
            env = {
              inherit
                (conveyorbeltShared.check.env)
                _BASH_EXE
                CHROMIUM_EXE
                DBUS_DAEMON_EXE
                DBUS_SESSION_CONFIG_FILE
                NU_EXE
                WESTON_EXE
                ;
            };
          };

          conveyorbelt = attrs: let
            meta = import ../meta.nix lib;
          in {
            env = {
              CARGO_CRATE_NAME = attrs.crateName;
              # TODO a more recent version of crate2nix provides these
              _CARGO_PKG_DESCRIPTION = meta.description;
              inherit
                (conveyorbeltShared.check.env)
                LN_EXE
                UNLINK_EXE
                ;
            };
            dontStrip = true;
            extraRustcOpts = ["-Dwarnings" "-Wclippy::all"];
            inherit meta;
          };
        };
    };
}
