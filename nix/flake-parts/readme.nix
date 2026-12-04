{
  perSystem = {pkgs, ...}: let
    template = ''
      ![logo](logo.svg)

      # ${pkgs.conveyorbelt.crateName}

      ```
      @cli_help@
      ```

      ## Prior art

      - [tapio/live-server](https://github.com/tapio/live-server)
      - [lomirus/live-server](https://github.com/lomirus/live-server)

      They watch the same directory that they serve,
      disregarding whether a build process had completed or merely made its first change.
      This project watches source files, as determined by git.

      They don't invoke your build command. This project does.

      They inject served pages with JavaScript and use a WebSocket to trigger reload.
      This project uses [Chrome DevTools Protocol](https://chromedevtools.github.io/devtools-protocol/).

    '';
  in {
    files.file."README.md".source =
      pkgs.runCommand "README.md" {
        src = pkgs.writers.writeText "README.template.md" template;
        nativeBuildInputs = [pkgs.conveyorbelt];
      } ''
        set -euo pipefail
        cli_help=$(conveyorbelt --help)
        substitute "$src" "$out" --replace-fail "@cli_help@" "$cli_help"
      '';
  };
}
