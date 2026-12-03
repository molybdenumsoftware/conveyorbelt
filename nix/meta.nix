lib: {
  inherit (lib.readFile ../crates/bin/Cargo.toml |> fromTOML |> lib.getAttr "package") description;
  license = lib.licenses.mit;
  platforms = lib.concatLists [
    lib.platforms.linux
    # lib.platforms.darwin # pull request welcome!
  ];
}
