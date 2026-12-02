{
  coreutils,
  lib,
  nushell,
  bash,
  westonLite,
  dbus,
  gitMinimal,
  ungoogled-chromium,
}: {
  check.env = {
    LN_EXE = lib.getExe' coreutils "ln";
    UNLINK_EXE = lib.getExe' coreutils "unlink";
    NU_EXE = lib.getExe nushell;
    _BASH_EXE = lib.getExe bash;
    WESTON_EXE = lib.getExe westonLite;
    DBUS_DAEMON_EXE = lib.getExe' dbus "dbus-daemon";
    DBUS_SESSION_CONFIG_FILE = "${dbus}/share/dbus-1/session.conf";
    GIT_BIN_PATH = "${gitMinimal}/bin";
    CHROMIUM_BIN_PATH = "${ungoogled-chromium}/bin";
  };
}
