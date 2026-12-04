# conveyorbelt

```
Static server & watch➜exec➜reloader for web dev; stack-agnostic; hand coded 🦀

- statically serves 🫴🏼
- launches browser 🌐
- watches (git) source 🔍
- invokes your build command ⚡
- reloads page 🔃
- logs everything 📜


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

Both suffer the same design problem; they watch the same directory that they serve.
That results in the browser being instructed to reload on each file change,
without regard to whether a build process had completed or merely made its first change.
That design also lacks the convenience of automatic build command invocation.

Another difference is that conveyorbelt controls the browser
using [Chrome DevTools Protocol](https://chromedevtools.github.io/devtools-protocol/)
while the projects mentioned above use a WebSocket and JavaScript that is injected into the served page.
