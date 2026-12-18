{
  conveyorbeltWorkspace,
  writableTmpDirAsHomeHook,
  lib,
  brave,
}: let
  testEnv.CHROMIUM_EXE = lib.getExe brave;
in
  (conveyorbeltWorkspace.workspaceMembers.conveyorbelt.build.override {
    runTests = true;
    testInputs = [writableTmpDirAsHomeHook];
    testPreRun = ''
      set -a
      ${lib.toShellVars testEnv}
      set +a
    '';
  }).overrideAttrs {
    passthru = {inherit testEnv;};
  }
