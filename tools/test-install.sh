#!/usr/bin/env bash
# Confere a instalação numa pasta temporária (sem sudo, sem tocar no sistema).
set -euo pipefail
cd "$(dirname "$0")/.."
DEST=$(mktemp -d)
trap 'rm -rf "$DEST"' EXIT
tools/install.sh --destdir "$DEST" --prefix /usr/local --profile debug --no-build --greetd >/dev/null
for f in usr/local/bin/clover usr/local/bin/clover-session usr/local/bin/clover-settings usr/local/bin/clover-files usr/local/bin/clover-desktop \
         usr/local/bin/clover-appcenter usr/local/bin/clover-greeter usr/share/wayland-sessions/clover.desktop \
         usr/local/bin/clover-terminal usr/local/share/applications/clover-terminal.desktop \
         usr/local/bin/clover-polkit-agent usr/local/bin/clover-polkit-dialog \
         usr/local/share/applications/clover-settings.desktop etc/greetd/config.toml etc/pam.d/clover \
         etc/xdg/xdg-desktop-portal/clover-portals.conf etc/xdg/xdg-desktop-portal-wlr/clover; do
    [ -e "$DEST/$f" ] || { echo "missing after install: $f" >&2; exit 1; }
done
[ -x "$DEST/usr/local/bin/clover" ] || { echo "clover is not executable" >&2; exit 1; }
grep -q "clover --greeter" "$DEST/etc/greetd/config.toml"
tools/install.sh --destdir "$DEST" --prefix /usr/local --uninstall >/dev/null
[ ! -e "$DEST/usr/local/bin/clover" ] || { echo "clover still there after uninstall" >&2; exit 1; }
[ ! -e "$DEST/etc/xdg/xdg-desktop-portal/clover-portals.conf" ] || { echo "portals.conf still there after uninstall" >&2; exit 1; }
echo "install: OK"
