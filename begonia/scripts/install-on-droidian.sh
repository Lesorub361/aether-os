#!/usr/bin/env bash
set -euo pipefail

# Installs AetherOS (Rust shell + daemon + hwcomposer binding + Waydroid) on a flashed
# Droidian Trixie (api29) Redmi Note 8 Pro. Safe rollback: ./rollback-to-phosh.sh

if [ "$(id -u)" -ne 0 ]; then
  echo "Run with sudo: sudo $0 [path/to/aether-os_0.1.0_arm64.deb]" >&2
  exit 1
fi

DEB_PATH="${1:-./aether-os_0.1.0_arm64.deb}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HWC_DIR="/etc/systemd/system/android-service@hwcomposer.service.d"
HWC_CONF="${HWC_DIR}/20-phosh.conf"
HWC_BACKUP="/var/lib/aether-os/20-phosh.conf.bak"

echo "=== 1. Проверка зависимостей и шрифтов ==="
apt-get update
apt-get install -y fonts-dejavu-core fonts-noto-core curl ca-certificates || true

if [ -f "${DEB_PATH}" ]; then
  echo "=== 2. Установка AetherOS (${DEB_PATH}) ==="
  dpkg -i "${DEB_PATH}" || apt-get install -f -y
else
  echo "Ошибка: не найден ${DEB_PATH}" >&2
  exit 1
fi

echo "=== 3. Переключение android-service@hwcomposer на aether-session.service ==="
mkdir -p "${HWC_DIR}" /var/lib/aether-os
if [ -f "${HWC_CONF}" ] && [ ! -f "${HWC_BACKUP}" ]; then
  cp "${HWC_CONF}" "${HWC_BACKUP}"
fi
cp /usr/share/aether-os/systemd/20-aether-hwc.conf "${HWC_CONF}"

echo "=== 4. Настройка Waydroid для запуска APK ==="
if ! command -v waydroid >/dev/null 2>&1; then
  apt-get install -y waydroid || echo "Примечание: установите waydroid через https://docs.waydro.id"
fi

echo "=== 5. Активация сессии AetherOS вместо Phosh ==="
systemctl daemon-reload
systemctl enable aetherd.service
systemctl disable phosh.service || true
systemctl enable aether-session.service

echo ""
echo "Готово! Перезагрузите телефон: sudo reboot"
echo "После загрузки Waydroid можно инициализировать командой: sudo waydroid init"
echo "Откат обратно на Phosh: sudo ${SCRIPT_DIR}/rollback-to-phosh.sh"
