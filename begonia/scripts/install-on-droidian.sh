#!/usr/bin/env bash
set -euo pipefail

# Installs AetherOS (Rust shell + daemon + Waydroid + begonia MT6785 fixes) on a flashed
# Droidian Trixie (api29) Redmi Note 8 Pro. Safe rollback: ./rollback-to-phosh.sh

if [ "$(id -u)" -ne 0 ]; then
  echo "Run with sudo: sudo $0 [path/to/aether-os_0.1.0_arm64.deb]" >&2
  exit 1
fi

DEB_PATH="${1:-./aether-os_0.1.0_arm64.deb}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

echo "=== 1. Проверка пакета и шрифтов ==="
apt-get update
apt-get install -y fonts-dejavu-core fonts-noto-core curl ca-certificates || true

if [ -f "${DEB_PATH}" ]; then
  echo "=== 2. Установка AetherOS (${DEB_PATH}) ==="
  dpkg -i "${DEB_PATH}" || apt-get install -f -y
else
  echo "Ошибка: не найден ${DEB_PATH}" >&2
  exit 1
fi

echo "=== 3. Настройка Waydroid для запуска APK ==="
if ! command -v waydroid >/dev/null 2>&1; then
  apt-get install -y waydroid || echo "Waydroid устанавливается отдельно (repo.waydro.id)"
fi

echo "=== 4. Переключение сессии с Phosh на AetherOS ==="
systemctl daemon-reload
systemctl enable aetherd.service
systemctl disable phosh.service || true
systemctl enable aether-session.service

echo ""
echo "Готово! Перезагрузите телефон: sudo reboot"
echo "Откат обратно на Phosh: sudo ${SCRIPT_DIR}/rollback-to-phosh.sh"
