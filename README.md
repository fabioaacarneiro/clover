# olwm

A Wayland compositor and desktop for Linux, written in Rust on top of Smithay, with two
layout modes:

- **Float**: windows that look and behave like Windows 10 with visual effects turned
  off — flat, square corners, black title bars, the familiar minimize/maximize/close
  buttons (close turns red on hover).
- **Tiling**: i3-style tiling with the i3 default key bindings.

Everything is configurable in Lua: `~/.config/olwm/config.lua`.

**Status: early development.** The float mode works (move, resize, maximize, minimize,
close); tiling, the panel, the Start menu, the session/login screen and the system apps
are on the way. See [CHANGELOG.md](CHANGELOG.md).

```sh
cargo build
cargo run -p olwm -- --write-default-config    # commented ~/.config/olwm/config.lua
cargo run -p olwm -- --winit -c olwm-testclient
```

Development guide (in Portuguese): [DEVELOPMENT.md](DEVELOPMENT.md).
