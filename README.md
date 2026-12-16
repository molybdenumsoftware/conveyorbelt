![logo](logo.svg)

# conveyorbelt

```ansi
                  [1m[4mconveyorbelt[0m[1m[4m [0m[1m[4m[0m

Static server & watch➜exec➜reloader for web dev; 
stack-agnostic; hand coded 🦀

[38;5;240m•[39m statically serves (Static Web Server¹) 🫴🏼
[38;5;240m•[39m launches chromium-based browser (²) 🌐
[38;5;240m•[39m watches (git) source 🔍
[38;5;240m•[39m invokes your arbitrary build command ⚡
[38;5;240m•[39m reloads page (via Chrome DevTools Protocol³) 🔃
[38;5;240m•[39m logs (configurable⁴) 📜

Browsers other than the one automatically launched
can be used, but only that one will automatically 
reload the page.

[38;5;238m――――――――――――――――――――――――――――――――――――――――――――――――――[39m

1[38;5;244m.[39m https://static-web-server.net/
2[38;5;244m.[39m https://docs.rs/chromiumoxide/0.9.1/chromiumoxi
   de/detection/fn.default_executable.html
3[38;5;244m.[39m https://chromedevtools.github.io/devtools-proto
   col/
4[38;5;244m.[39m See Rust item [48;5;235m[38;5;249mtracing_subscriber::EnvFilter[49m[39m

[1mUsage:[0m[1m [0m [48;5;235m[38;5;249mconveyorbelt[49m[39m[48;5;235m[38;5;249m [options][49m[39m
[48;5;235m[38;5;249m SERVE_PATH -- BUILD_COMMAND[49m[39m

[38;5;240m•[39m [48;5;235m[38;5;249mSERVE_PATH[49m[39m : Path to serve
[38;5;240m•[39m [48;5;235m[38;5;249mBUILD_COMMAND[49m[39m : Build command to invoke on 
  change

[1mOptions:[0m
[38;5;239m┌[39m[38;5;239m─────[39m[38;5;239m┬[39m[38;5;239m──────[39m[38;5;239m┬[39m[38;5;239m─────[39m[38;5;239m┬[39m[38;5;239m─────────────────────────────[39m[38;5;239m┐[39m
[38;5;239m│[39mshort[38;5;239m│[39m long [38;5;239m│[39mvalue[38;5;239m│[39mdescription                  [38;5;239m│[39m
[38;5;239m├[39m[38;5;239m─────[39m[38;5;239m┼[39m[38;5;239m──────[39m[38;5;239m┼[39m[38;5;239m─────[39m[38;5;239m┼[39m[38;5;239m─────────────────────────────[39m[38;5;239m┤[39m
[38;5;239m│[39m -h  [38;5;239m│[39m--help[38;5;239m│[39m     [38;5;239m│[39mPrint help (see more with    [38;5;239m│[39m
[38;5;239m│[39m     [38;5;239m│[39m      [38;5;239m│[39m     [38;5;239m│[39m'--help')                    [38;5;239m│[39m
[38;5;239m└[39m[38;5;239m─────[39m[38;5;239m┴[39m[38;5;239m──────[39m[38;5;239m┴[39m[38;5;239m─────[39m[38;5;239m┴[39m[38;5;239m─────────────────────────────[39m[38;5;239m┘[39m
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

