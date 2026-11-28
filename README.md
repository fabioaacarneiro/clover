# Clover

A Wayland compositor and desktop for Linux, written in Rust on top of Smithay, with two
layout modes:

- **Float**: windows that look and behave like Windows 10 with visual effects turned
  off — flat, square corners, black title bars, the familiar minimize/maximize/close
  buttons (close turns red on hover).
- **Tiling**: i3-style tiling with the i3 default key bindings.

Everything is configurable in Lua: `~/.config/clover/config.lua`.

**Status: early development, not yet tested as a real session.** Float mode (with
Aero Snap and Alt+Tab), tiling, the taskbar with indicators and calendar, the Start
menu, wallpapers, Settings, a file manager laid out like Explorer++, App Center, the terminal (`clover-terminal`,
configured in `~/.config/clover/terminal.lua`), screen lock and the login screen (for
greetd) are in place. See [CHANGELOG.md](CHANGELOG.md).

## Install

```sh
tools/install.sh                   # all dependencies (apt, dnf or pacman), build, install
tools/install.sh --greetd          # also use the clover login screen (greetd)
tools/install.sh --no-deps --no-x11  # only build and install clover
tools/install.sh --uninstall
```

Then pick **clover** on the login screen, or run `clover-session` from a text console.

## Try it inside your current desktop

```sh
cargo run -p clover -- --write-default-config    # ~/.config/clover/config.lua
cargo run -p clover -- --winit -c clover-settings
```

Development guide (in Portuguese): [DEVELOPMENT.md](DEVELOPMENT.md).
