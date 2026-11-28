#!/usr/bin/env bash
# Naming-rule check (spec 2): every workspace crate starts with `tpt-nova-games-`,
# except the root facade which must be exactly `tpt-nova-games`.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
fail=0

crate_name() {
    sed -n 's/^name = "\(.*\)"/\1/p' "$1" | head -n 1
}

facade="$(crate_name "$root/Cargo.toml")"
if [[ "$facade" != "tpt-nova-games" ]]; then
    echo "error: root facade must be named tpt-nova-games, found '$facade'" >&2
    fail=1
fi

for manifest in "$root"/crates/*/Cargo.toml; do
    name="$(crate_name "$manifest")"
    case "$name" in
        tpt-nova-games-?*) ;;
        *)
            echo "error: '$name' ($manifest) must start with tpt-nova-games-" >&2
            fail=1
            ;;
    esac
done

if [[ $fail -eq 0 ]]; then
    echo "naming OK"
fi
exit "$fail"
