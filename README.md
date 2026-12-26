![logo](logo.svg)

# conveyorbelt

```ansi
                  conveyorbelt 

Static server & watch➜exec➜reloader for web dev; 
stack-agnostic; hand coded 🦀

• statically serves (Static Web Server¹) 🫴🏼
• launches chromium-based browser (²) 🌐
• watches (git) source 🔍
• invokes your arbitrary build command ⚡
• reloads page (via Chrome DevTools Protocol³) 🔃
• logs (configurable⁴) 📜

Browsers other than the one automatically launched
can be used, but only that one will automatically 
reload the page.

――――――――――――――――――――――――――――――――――――――――――――――――――

1. https://static-web-server.net/
2. https://docs.rs/chromiumoxide/0.9.1/chromiumoxi
   de/detection/fn.default_executable.html
3. https://chromedevtools.github.io/devtools-proto
   col/
4. See Rust item tracing_subscriber::EnvFilter

Usage:  conveyorbelt [options]
 SERVE_PATH -- BUILD_COMMAND

• SERVE_PATH : Path to serve
• BUILD_COMMAND : Build command to invoke on 
  change

Options:
┌─────┬──────┬─────┬─────────────────────────────┐
│short│ long │value│description                  │
├─────┼──────┼─────┼─────────────────────────────┤
│ -h  │--help│     │Print help (see more with    │
│     │      │     │'--help')                    │
└─────┴──────┴─────┴─────────────────────────────┘
```

## Prior art

- [tapio/live-server](https://github.com/tapio/live-server)
- [lomirus/live-server](https://github.com/lomirus/live-server)

They don't invoke your build command. This project does.

They watch the same directory that they serve,
disregarding whether a build process had completed or merely made its first change.
This project reloads page on build success.

They inject served pages with JavaScript and use a WebSocket to trigger reload.
This project uses [Chrome DevTools Protocol](https://chromedevtools.github.io/devtools-protocol/).

