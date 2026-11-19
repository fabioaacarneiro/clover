#!/usr/bin/env bash
# Confere a instalação numa pasta temporária (sem sudo, sem tocar no sistema).
set -euo pipefail
cd "$(dirname "$0")/.."
DEST=$(mktemp -d)
trap 'rm -rf "$DEST"' EXIT
tools/install.sh --destdir "$DEST" --prefix /usr/local --profile debug --no-build --greetd >/dev/null
for f in usr/local/bin/olwm usr/local/bin/olwm-session usr/local/bin/olwm-settings usr/local/bin/olwm-files \
         usr/local/bin/olwm-appcenter usr/local/bin/olwm-greeter usr/share/wayland-sessions/olwm.desktop \
         usr/local/bin/olwm-terminal usr/local/share/applications/olwm-terminal.desktop \
         usr/local/bin/olwm-polkit-agent usr/local/bin/olwm-polkit-dialog \
         usr/local/share/applications/olwm-settings.desktop etc/greetd/config.toml etc/pam.d/olwm; do
    [ -e "$DEST/$f" ] || { echo "missing after install: $f" >&2; exit 1; }
done
[ -x "$DEST/usr/local/bin/olwm" ] || { echo "olwm is not executable" >&2; exit 1; }
grep -q "olwm --greeter" "$DEST/etc/greetd/config.toml"
tools/install.sh --destdir "$DEST" --prefix /usr/local --uninstall >/dev/null
[ ! -e "$DEST/usr/local/bin/olwm" ] || { echo "olwm still there after uninstall" >&2; exit 1; }
echo "install: OK"
