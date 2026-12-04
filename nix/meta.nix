lib: let
  manifest = lib.readFile ../crates/bin/Cargo.toml |> fromTOML;
in {
  inherit (manifest.package) description;
  license = lib.licenses.mit;
  platforms = lib.concatLists [
    lib.platforms.linux
    # lib.platforms.darwin # pull request welcome!
  ];
  mainProgram = manifest.package.name;
}
