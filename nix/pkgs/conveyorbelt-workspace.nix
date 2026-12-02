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
                _BASH_EXECUTABLE
                CHROMIUM_BIN_PATH
                DBUS_DAEMON_EXECUTABLE
                DBUS_SESSION_CONFIG_FILE
                GIT_BIN_PATH
                NU_EXECUTABLE
                WESTON_EXECUTABLE
                ;
            };
          };

          conveyorbelt = attrs: {
            env = {
              CARGO_CRATE_NAME = attrs.crateName;
              inherit
                (conveyorbeltShared.check.env)
                LN_EXECUTABLE
                UNLINK_EXECUTABLE
                ;
            };
            dontStrip = true;
            extraRustcOpts = ["-Dwarnings" "-Wclippy::all"];
            meta = import ../meta.nix lib;
          };
        };
    };
}
