#!/usr/bin/env bash
# Instala o clover (etapa 13).
#
#   tools/install.sh                 instala TODAS as dependências (apt, dnf ou pacman), compila
#                                    (release), compila o xwayland-satellite (apps X11) e instala
#                                    em /usr/local (pede sudo)
#   tools/install.sh --greetd        também configura o greetd para usar a tela de login do clover
#   tools/install.sh --no-deps       não instala dependências
#   tools/install.sh --no-x11        não compila o xwayland-satellite
#   tools/install.sh --no-nerd-font  não instala a JetBrainsMono Nerd Font (ícones no terminal)
#   tools/install.sh --no-icons      não instala o tema de ícones Win11 (o padrão do clover)
#   tools/install.sh --uninstall     remove o que foi instalado
#
# Para empacotar ou testar sem mexer no sistema:
#   tools/install.sh --destdir /tmp/pacote --profile debug --no-build
set -euo pipefail
cd "$(dirname "$0")/.."

PREFIX=/usr/local
DESTDIR=""
PROFILE=release
BUILD=1
DEPS=1
GREETD=0
X11=1
NERD_FONT=1
ICONS=1
UNINSTALL=0

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix) PREFIX="$2"; shift ;;
        --destdir) DESTDIR="$2"; shift ;;
        --profile) PROFILE="$2"; shift ;;
        --no-build) BUILD=0 ;;
        --deps) DEPS=1 ;;
        --no-deps) DEPS=0 ;;
        --greetd) GREETD=1 ;;
        --x11) X11=1 ;;
        --no-x11) X11=0 ;;
        --uninstall) UNINSTALL=1 ;;
        --no-nerd-font) NERD_FONT=0 ;;
        --no-icons) ICONS=0 ;;
        -h|--help) sed -n '2,/^set /{/^set /!p}' "$0"; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 1 ;;
    esac
    shift
done

BINARIES=(clover clover-settings clover-files clover-desktop clover-appcenter clover-greeter clover-terminal clover-polkit-agent clover-polkit-dialog)
ROOT="$DESTDIR$PREFIX"
# Instalar fora da pasta do usuário precisa de sudo (no DESTDIR de teste, não).
SUDO=""
if [ -z "$DESTDIR" ] && [ "$(id -u)" -ne 0 ]; then
    SUDO="sudo"
fi

if [ "$UNINSTALL" = 1 ]; then
    for b in "${BINARIES[@]}" clover-session; do $SUDO rm -f "$ROOT/bin/$b"; done
    $SUDO rm -f "$ROOT/share/wayland-sessions/clover.desktop" "$DESTDIR/usr/share/wayland-sessions/clover.desktop"
    $SUDO rm -f "$DESTDIR/etc/pam.d/clover"
    $SUDO rm -f "$DESTDIR/etc/xdg/xdg-desktop-portal/clover-portals.conf" "$DESTDIR/etc/xdg/xdg-desktop-portal-wlr/clover"
    for f in data/applications/*.desktop; do $SUDO rm -f "$ROOT/share/applications/$(basename "$f")"; done
    $SUDO rm -rf "$ROOT/share/fonts/clover-nerd-font"
    $SUDO rm -rf "$ROOT/share/icons/Win11" "$ROOT/share/icons/Win11-dark"
    echo "clover removed. (Your ~/.config/clover was kept.)"
    exit 0
fi

if [ "$DEPS" = 1 ] && [ -z "$DESTDIR" ]; then
    echo "==> Dependencies"
    # Rust: só o da distro quando não há nenhum. Quem usa o rustup não pode receber os
    # pacotes cargo/rustc (no Debian eles conflitam com o pacote rustup e o apt o
    # removeria, trocando um Rust novo por um velho demais para o clover).
    if command -v cargo >/dev/null; then
        RUST_APT="" RUST_DNF="" RUST_PACMAN=""
    else
        RUST_APT="cargo rustc" RUST_DNF="cargo rust" RUST_PACMAN="rust"
    fi
    # Compilar (Rust, Wayland, DRM, entrada), rodar (login, rede, Bluetooth, som, brilho e
    # teclas de mídia, fontes, apps X11, compartilhar a tela) e compilar o xwayland-satellite.
    if command -v apt-get >/dev/null; then
        sudo apt-get update
        sudo apt-get install -y $RUST_APT pkg-config clang libseat-dev libinput-dev libudev-dev \
            libgbm-dev libxkbcommon-dev libegl-dev libgles-dev libdrm-dev libwayland-dev \
            libxcb1-dev libxcb-cursor-dev libpam0g seatd greetd dbus-user-session xdg-utils \
            xdg-user-dirs network-manager bluez pipewire wireplumber xwayland brightnessctl playerctl \
            xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk \
            fonts-noto-core fonts-noto-color-emoji fontconfig curl xz-utils appstream
    elif command -v dnf >/dev/null; then
        sudo dnf install -y $RUST_DNF pkgconf-pkg-config clang libseat-devel libinput-devel \
            systemd-devel mesa-libgbm-devel libxkbcommon-devel mesa-libEGL-devel libdrm-devel \
            wayland-devel libxcb-devel xcb-util-cursor-devel pam seatd greetd dbus-tools \
            xdg-utils xdg-user-dirs NetworkManager bluez pipewire wireplumber brightnessctl playerctl \
            xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk \
            xorg-x11-server-Xwayland google-noto-sans-fonts google-noto-emoji-color-fonts \
            fontconfig curl xz appstream
    elif command -v pacman >/dev/null; then
        sudo pacman -S --needed --noconfirm $RUST_PACMAN pkgconf clang seatd libinput systemd-libs mesa \
            libxkbcommon libdrm wayland libxcb xcb-util-cursor pam greetd dbus xdg-utils \
            xdg-user-dirs networkmanager bluez pipewire wireplumber xorg-xwayland brightnessctl playerctl \
            xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk \
            noto-fonts noto-fonts-emoji fontconfig curl xz ttf-jetbrains-mono-nerd appstream
    else
        echo "Unknown distribution: install the dependencies listed in DEVELOPMENT.md." >&2
    fi
fi

if [ "$BUILD" = 1 ]; then
    # O clover precisa do Rust 1.88 ou mais novo (o de algumas distros é mais velho).
    RUST_MINOR=$(rustc --version 2>/dev/null | sed -n 's/^rustc 1\.\([0-9]*\).*/\1/p')
    if [ -z "$RUST_MINOR" ] || [ "$RUST_MINOR" -lt 88 ]; then
        echo "Rust 1.88 or newer is needed ($(rustc --version 2>/dev/null || echo 'no rustc')). Install it with rustup: https://rustup.rs" >&2
        exit 1
    fi
    echo "==> Building ($PROFILE)"
    if [ "$PROFILE" = release ]; then cargo build --release --workspace; else cargo build --workspace; fi
fi

echo "==> Installing into $ROOT"
$SUDO install -d "$ROOT/bin" "$ROOT/share/applications" "$ROOT/share/wayland-sessions" "$ROOT/share/clover"
for b in "${BINARIES[@]}"; do
    $SUDO install -m755 "target/$PROFILE/$b" "$ROOT/bin/$b"
done
$SUDO install -m755 data/clover-session "$ROOT/bin/clover-session"
$SUDO install -m644 data/applications/*.desktop "$ROOT/share/applications/"
$SUDO install -m644 data/greetd/config.toml "$ROOT/share/clover/greetd-config.toml"
# PAM do bloqueio de tela (confere a senha como o login).
$SUDO install -d "$DESTDIR/etc/pam.d"
$SUDO install -m644 data/pam.d/clover "$DESTDIR/etc/pam.d/clover"
# Portais (compartilhar a tela pelo navegador, D28): o xdg-desktop-portal os procura
# pelo nome do desktop, em /etc/xdg.
$SUDO install -d "$DESTDIR/etc/xdg/xdg-desktop-portal" "$DESTDIR/etc/xdg/xdg-desktop-portal-wlr"
$SUDO install -m644 data/xdg-desktop-portal/clover-portals.conf "$DESTDIR/etc/xdg/xdg-desktop-portal/clover-portals.conf"
$SUDO install -m644 data/xdg-desktop-portal-wlr/clover "$DESTDIR/etc/xdg/xdg-desktop-portal-wlr/clover"
# A tela de login procura as sessões em /usr/share/wayland-sessions.
SESSIONS="$DESTDIR/usr/share/wayland-sessions"
$SUDO install -d "$SESSIONS"
$SUDO install -m644 data/clover.desktop "$SESSIONS/clover.desktop"

if [ "$GREETD" = 1 ]; then
    echo "==> greetd"
    CONF="$DESTDIR/etc/greetd/config.toml"
    $SUDO install -d "$(dirname "$CONF")"
    if [ -f "$CONF" ]; then
        $SUDO cp "$CONF" "$CONF.before-clover"
        echo "    old configuration saved as $CONF.before-clover"
    fi
    $SUDO install -m644 data/greetd/config.toml "$CONF"
    echo "    enable it with: sudo systemctl enable greetd  (and disable the current login manager)"
fi

if [ "$X11" = 1 ] && [ -z "$DESTDIR" ]; then
    echo "==> xwayland-satellite (X11 apps)"
    cargo install --locked --git https://github.com/Supreeeme/xwayland-satellite --root target/satellite
    $SUDO install -m755 target/satellite/bin/xwayland-satellite "$ROOT/bin/xwayland-satellite"
fi

# Tema de ícones Win11 (GPL-3.0, de yeyushengfan258/win11-icon-theme, inspirado no
# Windows 11; nada da Microsoft): pastas, tipos de arquivo e apps. Versão fixa, para a
# instalação ser sempre igual; o script do próprio tema copia os arquivos.
WIN11_ICONS_COMMIT=a5b460a407da143b32f19a503d7fcebb3edf2371
if [ "$ICONS" = 1 ] && [ -z "$DESTDIR" ] && [ ! -d "$ROOT/share/icons/Win11-dark" ]; then
    echo "==> Win11 icon theme"
    ICONS_TMP=target/win11-icons
    rm -rf "$ICONS_TMP"
    mkdir -p "$ICONS_TMP"
    curl -fL -o "$ICONS_TMP/theme.tar.gz" \
        "https://github.com/yeyushengfan258/win11-icon-theme/archive/$WIN11_ICONS_COMMIT.tar.gz"
    tar -xzf "$ICONS_TMP/theme.tar.gz" -C "$ICONS_TMP" --strip-components=1
    $SUDO install -d "$ROOT/share/icons"
    $SUDO bash "$ICONS_TMP/install.sh" -d "$ROOT/share/icons"
fi

# Nerd Font: os ícones do nvim e dos prompts no terminal. O Arch tem pacote (acima);
# nas outras, baixa a fonte do lançamento oficial do projeto Nerd Fonts.
if [ "$NERD_FONT" = 1 ] && [ -z "$DESTDIR" ] && ! fc-list 2>/dev/null | grep -qi "Nerd Font"; then
    echo "==> JetBrainsMono Nerd Font (terminal icons)"
    FONT_TMP=target/nerd-font
    mkdir -p "$FONT_TMP"
    curl -fL -o "$FONT_TMP/JetBrainsMono.tar.xz" \
        https://github.com/ryanoasis/nerd-fonts/releases/latest/download/JetBrainsMono.tar.xz
    tar -xJf "$FONT_TMP/JetBrainsMono.tar.xz" -C "$FONT_TMP"
    $SUDO install -d "$ROOT/share/fonts/clover-nerd-font"
    $SUDO install -m644 "$FONT_TMP"/*.ttf "$ROOT/share/fonts/clover-nerd-font/"
    $SUDO fc-cache -f "$ROOT/share/fonts/clover-nerd-font" >/dev/null
    echo "    to use it: return { font = \"JetBrainsMono Nerd Font Mono\" } in ~/.config/clover/terminal.lua"
fi

echo "==> Done. Choose \"clover\" on the login screen, or run clover-session from a text console."
