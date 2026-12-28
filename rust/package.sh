#!/bin/sh
# Build the .exe to share. Compilers write the source folder into the program,
# so the build runs from a neutral folder instead of the user's own.
set -e
cd "$(dirname "$0")"
build="C:/Users/Public/defilade-build"
mkdir -p "$build/src" dist
cp -r Cargo.toml Cargo.lock crates "$build/src/"
(cd "$build/src" && CARGO_HOME="$build/cargo" CARGO_TARGET_DIR="$build/target" cargo build --release --locked)
exe="$build/target/release/dm-app.exe"
if grep -aqi "$USERNAME" "$exe"; then
    echo "STOP: the program contains your Windows user name." >&2
    exit 1
fi
cp "$exe" "dist/Defilade Mod Manager.exe"
# The font licence must travel with the program.
cp crates/dm-app/assets/fonts/OFL.txt "dist/Barlow font licence.txt"
cd dist
"$SYSTEMROOT/System32/tar.exe" -a -cf "Defilade Mod Manager.zip" "Defilade Mod Manager.exe" "Barlow font licence.txt"
echo "Ready to share: dist/Defilade Mod Manager.zip"
