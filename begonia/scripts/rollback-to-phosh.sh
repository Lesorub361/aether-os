#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
  echo "Run with sudo: sudo $0" >&2
  exit 1
fi

HWC_CONF="/etc/systemd/system/android-service@hwcomposer.service.d/20-phosh.conf"
HWC_BACKUP="/var/lib/aether-os/20-phosh.conf.bak"

systemctl disable aether-session.service || true
systemctl stop aether-session.service || true

if [ -f "${HWC_BACKUP}" ]; then
  cp "${HWC_BACKUP}" "${HWC_CONF}"
else
  cat > "${HWC_CONF}" <<'EOF'
[Unit]
BindsTo=phosh.service
Before=phosh.service
EOF
fi

systemctl daemon-reload
systemctl enable phosh.service
systemctl start phosh.service
echo "Откат выполнен: возвращён Phosh и привязка android-service@hwcomposer."
