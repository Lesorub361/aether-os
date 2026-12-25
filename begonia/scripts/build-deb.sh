#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
BIN_DIR="${2:-target/release}"
OUT_DIR="${3:-dist}"
PKG_DIR="${OUT_DIR}/aether-os_${VERSION}_arm64"

rm -rf "${PKG_DIR}"
mkdir -p "${PKG_DIR}/DEBIAN" \
         "${PKG_DIR}/usr/local/bin" \
         "${PKG_DIR}/etc/systemd/system" \
         "${PKG_DIR}/etc/systemd/system/phosh.service.d" \
         "${PKG_DIR}/etc/udev/rules.d" \
         "${PKG_DIR}/usr/share/aether-os/systemd"

cp "${BIN_DIR}/aetherd" "${PKG_DIR}/usr/local/bin/aetherd"
cp "${BIN_DIR}/aether-shell" "${PKG_DIR}/usr/local/bin/aether-shell"
chmod 0755 "${PKG_DIR}/usr/local/bin/aetherd" "${PKG_DIR}/usr/local/bin/aether-shell"

cp begonia/systemd/aetherd.service "${PKG_DIR}/etc/systemd/system/"
cp begonia/systemd/aether-session.service "${PKG_DIR}/etc/systemd/system/"
cp begonia/systemd/60-chvt-before-start.conf "${PKG_DIR}/etc/systemd/system/phosh.service.d/"
cp begonia/systemd/20-aether-hwc.conf "${PKG_DIR}/usr/share/aether-os/systemd/"
cp begonia/udev/71-begonia-fpc-not-joystick.rules "${PKG_DIR}/etc/udev/rules.d/"

cat > "${PKG_DIR}/DEBIAN/control" <<EOF
Package: aether-os
Version: ${VERSION}
Section: x11
Priority: optional
Architecture: arm64
Maintainer: AetherOS Contributors
Depends: fonts-dejavu-core, phoc, libwayland-client0
Recommends: waydroid, network-manager, bluez
Description: Lightweight Rust mobile OS shell & system daemon for Droidian (xiaomi-begonia)
 Replaces heavy Phosh shell with AetherOS (aetherd + aether-shell) using wlr-layer-shell
 and tiny-skia, uniting native Linux .desktop apps and Waydroid Android APKs.
EOF

cat > "${PKG_DIR}/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
udevadm control --reload-rules >/dev/null 2>&1 || true
systemctl daemon-reload >/dev/null 2>&1 || true
systemctl enable aetherd.service >/dev/null 2>&1 || true
echo "AetherOS installed. Activate session with install-on-droidian.sh."
EOF
chmod 0755 "${PKG_DIR}/DEBIAN/postinst"

mkdir -p "${OUT_DIR}"
dpkg-deb --build --root-owner-group "${PKG_DIR}" "${OUT_DIR}/aether-os_${VERSION}_arm64.deb"
echo "Built ${OUT_DIR}/aether-os_${VERSION}_arm64.deb"
