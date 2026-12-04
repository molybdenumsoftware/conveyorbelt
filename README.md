![logo](logo.svg)

# conveyorbelt

```
Static server & watch➜exec➜reloader for web dev; stack-agnostic; hand coded 🦀

- statically serves (Static Web Server¹) 🫴🏼
- launches browser 🌐
- watches (git) source 🔍
- invokes your arbitrary build command ⚡
- reloads page (via Chrome DevTools Protocol²) 🔃
- logs (configurable³) 📜

---

1. https://static-web-server.net/
2. https://chromedevtools.github.io/devtools-protocol/
3. See Rust item `tracing_subscriber::EnvFilter`


Usage: conveyorbelt <SERVE_PATH> -- <BUILD_COMMAND>...

Arguments:
  <SERVE_PATH>
          Path to serve
          
          Presumably, this is where your build command writes to.
          
          Resolved at request time, so it may be re-created. May be a symlink.

  <BUILD_COMMAND>...
          Build command to invoke on change
          
          On success, page reloads.

Options:
  -h, --help
          Print help (see a summary with '-h')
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

