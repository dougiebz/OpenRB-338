#!/usr/bin/env bash
# The Audio Unit (AUv2) of OpenRB-338 for one macOS target: builds the plugin's CLAP bundle with
# the repository's own bundler, then wraps it with free-audio's clap-wrapper
# (crates/orb-plugin/au/CMakeLists.txt). The .clap is copied inside the .component, so the
# component is all a host needs. Result: dist/<target>/plugins/OpenRB-338.component
#
#   scripts/package-plugin-au-macos.sh aarch64-apple-darwin|x86_64-apple-darwin
#
# Needs a Mac with Xcode's command line tools and cmake 3.21 or newer. Ad-hoc signed only, as the
# other bundles are (docs/building.md). To try it: copy OpenRB-338.component to
# ~/Library/Audio/Plug-Ins/Components/ and run `auval -v aumu Rb38 Orb3`.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
target=${1:?usage: scripts/package-plugin-au-macos.sh aarch64-apple-darwin|x86_64-apple-darwin}
case $target in
    aarch64-apple-darwin) cmake_arch=arm64 ;;
    x86_64-apple-darwin) cmake_arch=x86_64 ;;
    *) echo "not a macOS target: $target" >&2; exit 2 ;;
esac
[ "$(uname -s)" = Darwin ] || { echo "the Audio Unit is made on macOS" >&2; exit 2; }

name=OpenRB-338
dist=${DIST:-$root/dist}
out=$dist/$target/plugins
target_dir=${CARGO_TARGET_DIR:-$root/target}
export MACOSX_DEPLOYMENT_TARGET=11.0

rustup target add "$target" >/dev/null
# target/bundled is shared by all targets: start empty
rm -rf "$target_dir/bundled"
(cd "$root" && cargo xtask bundle orb-plugin --release --target "$target")
clap=$target_dir/bundled/$name.clap
[ -e "$clap" ] || { echo "the bundler made no $name.clap" >&2; exit 1; }

build=$target_dir/$target/au
cmake -S "$root/crates/orb-plugin/au" -B "$build" \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$cmake_arch" \
    -DOPENRB_CLAP="$clap"
cmake --build "$build" --config Release
component=$(find "$build" -maxdepth 3 -name "$name.component" -type d | head -n 1)
[ -n "$component" ] || { echo "cmake built no $name.component" >&2; exit 1; }

mkdir -p "$out"
# the Audio Unit, and the CLAP and VST3 it was made with, side by side
for b in "$component" "$clap" "$target_dir/bundled/$name.vst3"; do
    [ -e "$b" ] || { echo "missing $b" >&2; exit 1; }
    base=$(basename "$b")
    rm -rf "${out:?}/$base"
    cp -R "$b" "$out/$base"
    codesign --force --deep -s - "$out/$base"
    codesign --verify --deep --strict "$out/$base"
    echo "built $out/$base"
done
