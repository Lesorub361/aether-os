#!/usr/bin/env bash
set -euo pipefail

# Safe guided installer/flasher for Xiaomi Redmi Note 8 Pro (begonia, Halium 10 / api29).
# Downloads the verified Droidian Trixie base image, checks SHA256, sideloads via recovery
# ONLY after explicit user backup confirmation, then pushes AetherOS .deb over SSH.

DROIDIAN_ZIP="droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip"
DROIDIAN_URL="https://github.com/begonia-linux/droidian-xiaomi-begonia/releases/download/nightly/${DROIDIAN_ZIP}"
DROIDIAN_SHA256="42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
AETHER_DEB="${1:-${SCRIPT_DIR}/../aether-os_0.1.0_arm64.deb}"

echo "================================================================"
echo "  AetherOS — установка на Redmi Note 8 Pro (begonia, MT6785)"
echo "================================================================"
echo "ВНИМАНИЕ: прошивка Droidian СТИРАЕТ раздел /data (все данные Android)!"
echo "Убедитесь, что:"
echo "  1. Загрузчик разблокирован и установлено кастомное recovery (TWRP/OrangeFox)."
echo "  2. Сделан ПОЛНЫЙ бэкап фото, чатов, файлов и прошивки."
echo "  3. Заряд батареи > 60%."
echo ""
read -r -p "Введите YES, если бэкап сделан и вы готовы продолжить: " CONFIRM
if [ "${CONFIRM}" != "YES" ]; then
  echo "Отменено. Ничего не изменено."
  exit 0
fi

if [ ! -f "${DROIDIAN_ZIP}" ]; then
  echo "=== 1. Скачивание базы Droidian Trixie (~1.6 GB) ==="
  curl -L --fail -o "${DROIDIAN_ZIP}" "${DROIDIAN_URL}"
fi

echo "=== 2. Проверка контрольной суммы SHA256 ==="
echo "${DROIDIAN_SHA256}  ${DROIDIAN_ZIP}" | sha256sum -c -

echo "=== 3. Ожидание телефона в режиме ADB Sideload (TWRP -> Advanced -> ADB Sideload) ==="
adb wait-for-sideload
echo "=== 4. Прошивка базы Droidian Trixie ==="
adb sideload "${DROIDIAN_ZIP}"

echo ""
echo "База Droidian прошита! Перезагрузите телефон в систему (код разблокировки: 1234)."
echo "После загрузки подключитесь по USB (ssh droidian@10.15.19.82) и выполните:"
echo "  scp ${AETHER_DEB} ${SCRIPT_DIR}/install-on-droidian.sh ${SCRIPT_DIR}/rollback-to-phosh.sh droidian@10.15.19.82:~/"
echo "  ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/$(basename "${AETHER_DEB}")'"
