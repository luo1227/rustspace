#!/bin/sh
# Run from the repository root with the two authorized sibling checkouts.
set -eu
cd "$(dirname "$0")/.."
framework="$(cd ../cpui-projects/cpui && pwd)"
material="../cpui-projects/cpui-material/Cargo.toml"
cmd="$1"
shift
# The component library may pin CPUI by Git revision. Resolve it to the same
# checkout that supplies the application's types, without embedding private URLs.
repo=$(sed -n 's/^cpui *= *{ *git *= *"\([^"]*\)".*/\1/p' "$material" | head -1)
set -- --manifest-path desktop/Cargo.toml "$@"
if [ -n "$repo" ]; then
    set -- --config "patch.\"$repo\".cpui.path='$framework/crates/cpui'" "$@"
fi
exec cargo "$cmd" --config "build.rustflags=['--remap-path-prefix=$HOME=home','--remap-path-prefix=$(cd .. && pwd)=workspace']" "$@"
