#!/usr/bin/env bash
set -euo pipefail

# Builds a real bootable Android recovery image (`aether-recovery-begonia.img`)
# for Xiaomi Redmi Note 8 Pro (`begonia`) using:
#   - the real begonia kernel & boot header from Droidian's `data/boot.img`
#   - a minimal static ARM64 busybox initramfs
#   - our static musl `aether-recovery` Rust binary + embedded Cyrillic TTF fonts

BASE_BOOT_IMG="${1:?path to base begonia boot.img required}"
RECOVERY_BIN="${2:?path to static aether-recovery-arm64-musl binary required}"
OUT_IMG="${3:-dist/aether-recovery-begonia.img}"
UNPACK_PY="${4:-scripts/unpack_bootimg.py}"
MKBOOT_PY="${5:-scripts/mkbootimg.py}"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "=== 1. Unpack base begonia boot.img ==="
mkdir -p "$WORK/boot_unpacked"
python3 "$UNPACK_PY" --boot_img "$BASE_BOOT_IMG" --out "$WORK/boot_unpacked" > "$WORK/boot_info.txt"
cat "$WORK/boot_info.txt"

echo "=== 2. Build static ARM64 initramfs with Aether Recovery ==="
RD="$WORK/ramdisk"
mkdir -p "$RD"/{bin,sbin,dev,dev/pts,dev/block/by-name,proc,sys,tmp,etc,fonts,mnt,sdcard,vendor,system,data,cache}

cp "$(command -v busybox)" "$RD/bin/busybox"
chmod 0755 "$RD/bin/busybox"
file "$RD/bin/busybox"
for cmd in sh ash ls cat echo mount umount mkdir ln cp mv rm dd grep awk sed sleep mdev reboot poweroff chmod chown find ps kill mke2fs; do
  ln -sf busybox "$RD/bin/$cmd"
done

cp "$RECOVERY_BIN" "$RD/bin/aether-recovery"
chmod 0755 "$RD/bin/aether-recovery"

# Bundle Cyrillic + Latin TTF fonts directly in ramdisk (no /system mount needed!).
cp /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf "$RD/fonts/DejaVuSans.ttf"
cp /usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf "$RD/fonts/DejaVuSans-Bold.ttf"

cat > "$RD/init" <<'INITEOF'
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev 2>/dev/null || mount -t tmpfs tmpfs /dev
mkdir -p /dev/pts /dev/block/by-name /tmp
mount -t devpts devpts /dev/pts 2>/dev/null || true
mount -t tmpfs tmpfs /tmp 2>/dev/null || true

# Populate /dev nodes via busybox mdev.
echo /bin/mdev > /proc/sys/kernel/hotplug 2>/dev/null || true
mdev -s 2>/dev/null || true

# Build /dev/block/by-name symlinks from uevent PARTNAME so backup/wipe finds partitions.
for uev in /sys/class/block/*/uevent; do
  [ -r "$uev" ] || continue
  DEVNAME=""
  PARTNAME=""
  while IFS='=' read -r k v; do
    case "$k" in
      DEVNAME) DEVNAME="$v" ;;
      PARTNAME) PARTNAME="$v" ;;
    esac
  done < "$uev"
  if [ -n "$DEVNAME" ] && [ -n "$PARTNAME" ] && [ -b "/dev/$DEVNAME" ]; then
    ln -sf "/dev/$DEVNAME" "/dev/block/by-name/$PARTNAME"
  fi
done

# Give MediaTek display/touch drivers up to 3s to appear.
i=0
while [ $i -lt 30 ]; do
  [ -e /dev/graphics/fb0 ] || [ -e /dev/fb0 ] && break
  mdev -s 2>/dev/null || true
  sleep 0.1
  i=$((i + 1))
done

# Turn on begonia LCD backlight (~65%).
if [ -r /sys/class/leds/lcd-backlight/max_brightness ]; then
  MAX=$(cat /sys/class/leds/lcd-backlight/max_brightness 2>/dev/null || echo 255)
  echo $(( MAX * 65 / 100 )) > /sys/class/leds/lcd-backlight/brightness 2>/dev/null || true
fi

# Launch Aether Recovery in a safe loop.
while true; do
  /bin/aether-recovery >> /tmp/aether-recovery.log 2>&1
  sleep 1
done
INITEOF
chmod 0755 "$RD/init"

(cd "$RD" && find . -print0 | cpio --null -o -H newc | gzip -9 > "$WORK/ramdisk.cpio.gz")
ls -lh "$WORK/ramdisk.cpio.gz"

echo "=== 3. Repack bootable recovery image ==="
mkdir -p "$(dirname "$OUT_IMG")"

# Parse header fields from unpack_bootimg output safely using Python.
python3 - "$WORK/boot_info.txt" "$WORK/boot_unpacked" "$WORK/ramdisk.cpio.gz" "$MKBOOT_PY" "$OUT_IMG" <<'PYEOF'
import os, re, subprocess, sys

info_path, unpacked_dir, ramdisk_path, mkboot_py, out_img = sys.argv[1:6]
txt = open(info_path, "r", encoding="utf-8", errors="ignore").read()

def find_val(pattern, default=None):
    m = re.search(pattern, txt)
    if not m:
        return default
    val = m.group(1).strip()
    return val if val else default

header_ver = find_val(r"header version:[ \t]*(\d+)", "2")
pagesize = find_val(r"page size:[ \t]*(\d+)", "2048")
base = find_val(r"base address:[ \t]*(0x[0-9a-fA-F]+)", "0x40078000")
kernel_offset = find_val(r"kernel load address:[ \t]*(0x[0-9a-fA-F]+)", None)
ramdisk_offset = find_val(r"ramdisk load address:[ \t]*(0x[0-9a-fA-F]+)", None)
second_offset = find_val(r"second bootloader load address:[ \t]*(0x[0-9a-fA-F]+)", None)
tags_offset = find_val(r"kernel tags load address:[ \t]*(0x[0-9a-fA-F]+)", None)
dtb_offset = find_val(r"dtb address:[ \t]*(0x[0-9a-fA-F]+)", None)
os_version = find_val(r"os version:[ \t]*([0-9.]+)", None)
os_patch = find_val(r"os patch level:[ \t]*([0-9-]+)", None)
cmdline = find_val(r"command line args:[ \t]*([^\r\n]*)", "")
board = find_val(r"product name:[ \t]*([^\r\n]*)", "")

base_int = int(base, 16)
def rel(abs_hex, fallback_hex):
    if abs_hex:
        return hex(int(abs_hex, 16) - base_int)
    return fallback_hex

args = [
    sys.executable, mkboot_py,
    "--header_version", header_ver,
    "--pagesize", pagesize,
    "--base", base,
    "--kernel", os.path.join(unpacked_dir, "kernel"),
    "--ramdisk", ramdisk_path,
    "--output", out_img,
]

# Handle absolute load addresses directly by passing base=0x0 when exact addresses are known.
if kernel_offset and ramdisk_offset and tags_offset:
    args = [
        sys.executable, mkboot_py,
        "--header_version", header_ver,
        "--pagesize", pagesize,
        "--base", "0x0",
        "--kernel_offset", kernel_offset,
        "--ramdisk_offset", ramdisk_offset,
        "--tags_offset", tags_offset,
        "--kernel", os.path.join(unpacked_dir, "kernel"),
        "--ramdisk", ramdisk_path,
        "--output", out_img,
    ]
    if second_offset:
        args += ["--second_offset", second_offset]
    if dtb_offset and int(header_ver) >= 2:
        args += ["--dtb_offset", dtb_offset]

dtb_file = os.path.join(unpacked_dir, "dtb")
if os.path.exists(dtb_file) and os.path.getsize(dtb_file) > 0 and int(header_ver) >= 2:
    args += ["--dtb", dtb_file]

rec_dtbo = os.path.join(unpacked_dir, "recovery_dtbo")
if os.path.exists(rec_dtbo) and os.path.getsize(rec_dtbo) > 0 and int(header_ver) >= 1:
    args += ["--recovery_dtbo", rec_dtbo]

if os_version:
    args += ["--os_version", os_version]
if os_patch:
    args += ["--os_patch_level", os_patch]
if board and len(board.encode("utf-8")) <= 15:
    args += ["--board", board]
# Ensure clean console/printk, rdinit=/init and selinux permissive for recovery ramdisk.
clean_cmd = cmdline.strip()
if "rdinit=" not in clean_cmd:
    clean_cmd = (clean_cmd + " rdinit=/init").strip()
if "androidboot.selinux=" not in clean_cmd:
    clean_cmd = (clean_cmd + " androidboot.selinux=permissive").strip()
args += ["--cmdline", clean_cmd]

print("Running:", " ".join(args))
subprocess.check_call(args)
PYEOF

SIZE=$(stat -c%s "$OUT_IMG")
MAX_SIZE=$((64 * 1024 * 1024))
echo "Built $OUT_IMG ($SIZE bytes / max $MAX_SIZE bytes)"
if [ "$SIZE" -gt "$MAX_SIZE" ]; then
  echo "ERROR: recovery image exceeds begonia 64 MB partition size!" >&2
  exit 1
fi
ls -lh "$OUT_IMG"
