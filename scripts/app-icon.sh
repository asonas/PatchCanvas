#!/bin/zsh
# Install an icon in an existing bundle and renew its ad-hoc signature.
set -eu
if (( $# != 2 )); then
  print -u2 'usage: app-icon.sh APP PATCH_TOOL'
  exit 1
fi
app=$1
tool=$2
[[ -d "$app/Contents" && -f "$app/Contents/Info.plist" ]]
tmp=$(mktemp -d)
trap 'command rm -rf "$tmp"' EXIT
icons=$tmp/AppIcon.iconset
mkdir -p "$icons" "$app/Contents/Resources"
"$tool" icon "$icons/icon_16x16.png" 16
"$tool" icon "$icons/icon_16x16@2x.png" 32
"$tool" icon "$icons/icon_32x32.png" 32
"$tool" icon "$icons/icon_32x32@2x.png" 64
"$tool" icon "$icons/icon_128x128.png" 128
"$tool" icon "$icons/icon_128x128@2x.png" 256
"$tool" icon "$icons/icon_256x256.png" 256
"$tool" icon "$icons/icon_256x256@2x.png" 512
"$tool" icon "$icons/icon_512x512.png" 512
"$tool" icon "$icons/icon_512x512@2x.png" 1024
iconutil -c icns "$icons" -o "$app/Contents/Resources/AppIcon.icns"
plutil -replace CFBundleIconFile -string AppIcon "$app/Contents/Info.plist"
codesign --force --sign - --preserve-metadata=identifier,entitlements,flags,runtime "$app"
codesign --verify --deep --strict "$app"
touch "$app"
