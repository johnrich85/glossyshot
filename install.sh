#!/bin/sh
# Installs the `glossyshot` command for macOS or Linux. No root needed.
#   curl -fsSL https://john-richardson.net/tools/screenshot-beautifier/install.sh | sh
# Set GLOSSYSHOT_INSTALL_DIR to install somewhere other than ~/.local/bin.
set -eu

base="${GLOSSYSHOT_DOWNLOAD_URL:-https://github.com/johnrich85/glossyshot/releases/latest/download}"
dir="${GLOSSYSHOT_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
    echo "glossyshot: $1" >&2
    exit 1
}

case "$(uname -s)" in
    Darwin) os=macos ;;
    Linux) os=linux ;;
    *) fail "no build for $(uname -s). On Windows, download the .exe from https://github.com/johnrich85/glossyshot/releases" ;;
esac
case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=arm64 ;;
    *) fail "no build for $(uname -m)" ;;
esac
file="glossyshot-$os-$arch"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$base/$file" -o "$tmp/$file" || fail "could not download $base/$file"
curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" || fail "could not download the checksums"

expected="$(awk -v file="$file" '$2 == file { print $1 }' "$tmp/SHA256SUMS")"
if command -v sha256sum >/dev/null; then
    actual="$(sha256sum "$tmp/$file" | cut -d ' ' -f 1)"
else
    actual="$(shasum -a 256 "$tmp/$file" | cut -d ' ' -f 1)"
fi
[ -n "$expected" ] || fail "no checksum published for $file"
[ "$expected" = "$actual" ] || fail "checksum mismatch, so nothing was installed"

mkdir -p "$dir"
chmod +x "$tmp/$file"
mv "$tmp/$file" "$dir/glossyshot"
echo "Installed $("$dir/glossyshot" --version) to $dir/glossyshot"
case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "Add $dir to your PATH to run it as: glossyshot" ;;
esac
