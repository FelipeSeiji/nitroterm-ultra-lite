#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m755 nitroterm "$HOME/.local/bin/nitroterm"
cat > "$HOME/.local/share/applications/nitroterm.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=NitroTerm Ultra Lite
Comment=Terminal leve para Linux
Exec="$HOME/.local/bin/nitroterm"
Icon=utilities-terminal
Terminal=false
Categories=System;TerminalEmulator;
DESKTOP
if [ -x nitroterm-vte ]; then
  install -m755 nitroterm-vte nitroterm-tabs "$HOME/.local/bin/"
fi
