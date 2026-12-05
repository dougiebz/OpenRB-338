#!/usr/bin/env bash
# The Audio Unit (AUv2) of OpenRB-338: builds the plugin's CLAP and VST3 bundles with the
# repository's own bundler, then wraps the CLAP with free-audio's clap-wrapper
# (crates/orb-plugin/au/CMakeLists.txt). The .clap is copied inside the .component, so the
# component is all a host needs. Result: dist/<target>/plugins/OpenRB-338.{component,clap,vst3}
#
#   scripts/package-plugin-au-macos.sh aarch64-apple-darwin|x86_64-apple-darwin|universal
#
# `universal` builds both architectures on one Mac (Rust cross-compiles; Xcode's toolchain links
# both) and joins each bundle's binary with lipo, so one download runs on Intel and Apple silicon
# Macs and the build does not wait for GitHub's scarce arm64 runners.
#
# The component holds five units: the instrument (aumu Rb38 Orb3) and ReBirth's four effects as
# effect plugins (task-351, this fork's addition): aufx RbPc, RbDl, RbDs and RbCm, manufacturer
# Orb3. Their subtypes are set in the component's Info.plist after the build (see
# crates/orb-plugin/au/CMakeLists.txt for why).
#
# Needs a Mac with Xcode's command line tools and cmake 3.21 or newer. Ad-hoc signed only, as the
# other bundles are (docs/building.md). To try it: copy OpenRB-338.component to
# ~/Library/Audio/Plug-Ins/Components/ and run `auval -v aumu Rb38 Orb3` (and
# `auval -v aufx RbPc Orb3` and so on for the effects).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
target=${1:?usage: scripts/package-plugin-au-macos.sh aarch64-apple-darwin|x86_64-apple-darwin|universal}
case $target in
    aarch64-apple-darwin) cmake_arch=arm64; rust_targets=(aarch64-apple-darwin) ;;
    x86_64-apple-darwin) cmake_arch=x86_64; rust_targets=(x86_64-apple-darwin) ;;
    universal) cmake_arch="arm64;x86_64"; rust_targets=(aarch64-apple-darwin x86_64-apple-darwin) ;;
    *) echo "not a macOS target: $target" >&2; exit 2 ;;
esac
[ "$(uname -s)" = Darwin ] || { echo "the Audio Unit is made on macOS" >&2; exit 2; }

name=OpenRB-338
dist=${DIST:-$root/dist}
out=$dist/$target/plugins
target_dir=${CARGO_TARGET_DIR:-$root/target}
stage=$target_dir/au-stage/$target
export MACOSX_DEPLOYMENT_TARGET=11.0

rm -rf "$stage"
mkdir -p "$stage"
for t in "${rust_targets[@]}"; do
    rustup target add "$t" >/dev/null
    # target/bundled is shared by all targets: start empty
    rm -rf "$target_dir/bundled"
    (cd "$root" && cargo xtask bundle orb-plugin --release --target "$t")
    mkdir -p "$stage/$t"
    for b in "$name.clap" "$name.vst3"; do
        [ -e "$target_dir/bundled/$b" ] || { echo "the bundler made no $b for $t" >&2; exit 1; }
        cp -R "$target_dir/bundled/$b" "$stage/$t/"
    done
done

# one set of bundles: the only target's, or the first target's with the binaries joined
first=${rust_targets[0]}
mkdir -p "$stage/joined"
for b in "$name.clap" "$name.vst3"; do
    cp -R "$stage/$first/$b" "$stage/joined/"
    if [ "${#rust_targets[@]}" -gt 1 ]; then
        bin=Contents/MacOS/$name
        parts=()
        for t in "${rust_targets[@]}"; do parts+=("$stage/$t/$b/$bin"); done
        lipo -create "${parts[@]}" -output "$stage/joined/$b/$bin"
        echo "$b: $(lipo -archs "$stage/joined/$b/$bin")"
    fi
done
clap=$stage/joined/$name.clap

build=$target_dir/au-build/$target
cmake -S "$root/crates/orb-plugin/au" -B "$build" \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$cmake_arch" \
    -DOPENRB_CLAP="$clap"
cmake --build "$build" --config Release
component=$(find "$build" -maxdepth 3 -name "$name.component" -type d | head -n 1)
[ -n "$component" ] || { echo "cmake built no $name.component" >&2; exit 1; }

# The permanent codes of the five units, by the entry names clap-wrapper writes
# ("<manufacturer>: <plugin>"): the instrument's subtype as it always was, the effects' own.
plist=$component/Contents/Info.plist
pb=/usr/libexec/PlistBuddy
i=0
while entry=$("$pb" -c "Print :AudioComponents:$i:name" "$plist" 2>/dev/null); do
    case $entry in
        # this fork's names (Reboot Groovebox, 2026-12-05); the codes never change
        "Reboot: Reboot Groovebox") type=aumu; subtype=Rb38 ;;
        "Reboot: Reboot PCF") type=aufx; subtype=RbPc ;;
        "Reboot: Reboot Delay") type=aufx; subtype=RbDl ;;
        "Reboot: Reboot Distortion") type=aufx; subtype=RbDs ;;
        "Reboot: Reboot Compressor") type=aufx; subtype=RbCm ;;
        *) echo "an Audio Unit entry this script does not know: $entry" >&2; exit 1 ;;
    esac
    have=$("$pb" -c "Print :AudioComponents:$i:type" "$plist")
    [ "$have" = "$type" ] || { echo "$entry: type $have, expected $type" >&2; exit 1; }
    "$pb" -c "Set :AudioComponents:$i:subtype $subtype" "$plist"
    "$pb" -c "Set :AudioComponents:$i:manufacturer Orb3" "$plist"
    echo "$entry: $type $subtype Orb3"
    i=$((i + 1))
done
[ "$i" -eq 5 ] || { echo "the component has $i Audio Unit entries, expected 5" >&2; exit 1; }

mkdir -p "$out"
# the Audio Unit, and the CLAP and VST3 it was made with, side by side
for b in "$component" "$clap" "$stage/joined/$name.vst3"; do
    [ -e "$b" ] || { echo "missing $b" >&2; exit 1; }
    base=$(basename "$b")
    rm -rf "${out:?}/$base"
    cp -R "$b" "$out/$base"
    codesign --force --deep -s - "$out/$base"
    codesign --verify --deep --strict "$out/$base"
    echo "built $out/$base: $(lipo -archs "$out/$base/Contents/MacOS/$name")"
done
