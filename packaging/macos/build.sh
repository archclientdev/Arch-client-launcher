#!/usr/bin/env bash
# Builds ArchClient.app (universal: Intel + Apple Silicon), a .zip and a .dmg. Run on a Mac with the Xcode Command Line Tools and rustup.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
export MACOSX_DEPLOYMENT_TARGET=10.13
rustup toolchain install 1.77.2 --profile minimal
for t in x86_64-apple-darwin aarch64-apple-darwin; do
  rustup target add "$t" --toolchain 1.77.2
  cargo +1.77.2 build --release --locked --target "$t" -p arch-client -p arch-browser
done
app="dist/ArchClient.app"; rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
for b in arch-client arch-browser; do
  lipo -create -output "$app/Contents/MacOS/$b" "target/x86_64-apple-darwin/release/$b" "target/aarch64-apple-darwin/release/$b"
done
sed "s/__VERSION__/$VERSION/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
cp assets/img/icon.icns "$app/Contents/Resources/icon.icns"
# Ad-hoc signature so Apple Silicon agrees to run it. For wide distribution sign with a Developer ID and notarize.
codesign --force --deep -s - "$app"
"$app/Contents/MacOS/arch-client" --selftest
ditto -c -k --sequesterRsrc --keepParent "$app" "dist/ArchClient-$VERSION-macos-universal.zip"
stage="$(mktemp -d)"; cp -R "$app" "$stage/"; ln -s /Applications "$stage/Applications"
hdiutil create -volname "Arch Client" -srcfolder "$stage" -ov -format UDZO "dist/ArchClient-$VERSION-macos-universal.dmg"
echo "Done: dist/ArchClient.app, dist/ArchClient-$VERSION-macos-universal.zip and .dmg"
echo "If macOS says the developer cannot be verified: right-click the app -> Open, or run: xattr -dr com.apple.quarantine dist/ArchClient.app"
