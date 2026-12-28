#!/usr/bin/env bash
# Fills copilot-edit/bundle/ with what the editor's card maker embeds: the
# Raspberry Pi boot files, and for each board a kernel, its board file and a
# config.txt.
#
#     ./scripts/bundle-kernels.sh --cluster ~/cogware-cockpit/nodes/cluster \
#         --boot ~/pi-firmware/boot --config ~/cogware-bcm2837/firmware/config.txt
#
# --boot is a directory holding bootcode.bin, start.elf and fixup.dat from the
# Raspberry Pi firmware. Rebuild the editor afterwards; it embeds the bundle
# as it finds it.

set -euo pipefail

here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
bundle="$(dirname -- "$here")/bundle"
cluster=""
boot=""
config=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --cluster) cluster="${2:?--cluster needs the cluster firmware directory}"; shift 2 ;;
        --boot)    boot="${2:?--boot needs a directory}"; shift 2 ;;
        --config)  config="${2:?--config needs a config.txt}"; shift 2 ;;
        *) echo "bundle-kernels: unknown option '$1'" >&2; exit 2 ;;
    esac
done
[[ -d "$cluster" && -d "$boot" && -f "$config" ]] || {
    echo "bundle-kernels: --cluster, --boot and --config are all needed" >&2
    exit 2
}

objcopy=""
for tool in rust-objcopy llvm-objcopy aarch64-linux-gnu-objcopy aarch64-none-elf-objcopy; do
    if command -v "$tool" >/dev/null 2>&1; then objcopy="$tool"; break; fi
done
[[ -n "$objcopy" ]] || { echo "bundle-kernels: no objcopy found" >&2; exit 1; }

mkdir -p "$bundle/boot"
for file in bootcode.bin start.elf fixup.dat; do
    [[ -f "$boot/$file" ]] || { echo "bundle-kernels: $boot/$file is missing" >&2; exit 1; }
    cp -- "$boot/$file" "$bundle/boot/$file"
done

# Folder name, the firmware's cargo features, and the board file beside the
# rig. A board is added here when the firmware has a pin table for it.
boards=(
    "zero-2w||zero-2w.json"
    "cm3-v1|cm3-daughter|cm3-daughter.json"
)

for entry in "${boards[@]}"; do
    IFS='|' read -r name features board_file <<<"$entry"
    echo "==> $name" >&2
    args=(--release)
    [[ -n "$features" ]] && args+=(--features "$features")
    (cd "$cluster" && cargo build "${args[@]}" >&2)
    mkdir -p "$bundle/boards/$name"
    "$objcopy" -O binary "$cluster/target/aarch64-unknown-none/release/digidash" \
        "$bundle/boards/$name/kernel8.img"
    cp -- "$cluster/../../rig/boards/$board_file" "$bundle/boards/$name/board.json"
    cp -- "$config" "$bundle/boards/$name/config.txt"
done
echo "bundle-kernels: wrote $bundle" >&2
