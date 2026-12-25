#!/usr/bin/env bash
set -euo pipefail

# Safe guided fastboot installer for Xiaomi Redmi Note 8 Pro (begonia, Halium 10 / api29).
# NOTE: The official begonia Droidian archive is a FASTBOOT package containing:
#   data/boot.img, data/dtbo.img, data/vbmeta.img, data/userdata.img, flash_all.sh
# It does NOT contain vendor.img or system.img — it REQUIRES an Android 10 (api29) vendor
# (MIUI 11 / MIUI 12.0 QGG*), NOT Android 11/16 vendor!

DROIDIAN_ZIP="droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip"
DROIDIAN_URL="https://github.com/Lesorub361/aether-os/releases/download/v0.1.1/${DROIDIAN_ZIP}"
DROIDIAN_FALLBACK_URL="https://github.com/begonia-linux/droidian-xiaomi-begonia/releases/download/nightly/${DROIDIAN_ZIP}"
DROIDIAN_SHA256="42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
AETHER_DEB="${1:-${SCRIPT_DIR}/../aether-os_0.1.1_arm64.deb}"
WORK_DIR="${PWD}/begonia_fastboot_image"

# Allow running from Termux via root (`su`) if USB fastboot requires root permissions.
FASTBOOT_CMD="fastboot"
if [ "$(fastboot devices 2>/dev/null | wc -l)" -eq 0 ] && command -v su >/dev/null 2>&1; then
  if [ "$(su -c "PATH=$PATH fastboot devices" 2>/dev/null | wc -l)" -gt 0 ]; then
    FASTBOOT_CMD="su -c PATH=$PATH fastboot"
  fi
fi

echo "================================================================"
echo "  AetherOS — FASTBOOT установка на Redmi Note 8 Pro (begonia)"
echo "================================================================"
echo "ВНИМАНИЕ:"
echo "  1. Прошивка data/userdata.img ПОЛНОСТЬЮ СТИРАЕТ раздел /data!"
echo "  2. Образ api29 НЕ содержит vendor.img — на телефоне должен быть"
echo "     Android 10 vendor (MIUI 11 / MIUI 12.0), НЕ Android 11/16!"
echo "  3. Заряд батареи должен быть > 60%."
echo ""
read -r -p "Введите YES, если бэкап сделан и установлен Android 10 (api29) vendor: " CONFIRM
if [ "${CONFIRM}" != "YES" ]; then
  echo "Отменено. Телефон не изменён."
  exit 0
fi

if [ ! -f "${DROIDIAN_ZIP}" ]; then
  echo "=== 1. Скачивание базового fastboot-образа (~1.61 GB) ==="
  curl -L --fail -o "${DROIDIAN_ZIP}" "${DROIDIAN_URL}" || \
    curl -L --fail -o "${DROIDIAN_ZIP}" "${DROIDIAN_FALLBACK_URL}"
fi

echo "=== 2. Проверка SHA256 ==="
echo "${DROIDIAN_SHA256}  ${DROIDIAN_ZIP}" | sha256sum -c -

echo "=== 3. Распаковка образа ==="
rm -rf "${WORK_DIR}"
mkdir -p "${WORK_DIR}"
unzip -o "${DROIDIAN_ZIP}" -d "${WORK_DIR}"

echo "=== 4. Проверка устройства в Fastboot ==="
${FASTBOOT_CMD} devices
PRODUCT="$(${FASTBOOT_CMD} getvar product 2>&1 | awk '/product:/ {print tolower($2)}' | tr -d '\r')"
if [ "${PRODUCT}" != "begonia" ]; then
  echo "ОШИБКА: ожидалось устройство 'begonia', получено '${PRODUCT:-none}'" >&2
  exit 1
fi

echo "=== 5. Прошивка boot, dtbo, vbmeta, userdata ==="
${FASTBOOT_CMD} flash boot "${WORK_DIR}/data/boot.img"
${FASTBOOT_CMD} flash dtbo "${WORK_DIR}/data/dtbo.img"
${FASTBOOT_CMD} --disable-verity --disable-verification flash vbmeta "${WORK_DIR}/data/vbmeta.img"
${FASTBOOT_CMD} flash userdata "${WORK_DIR}/data/userdata.img"
${FASTBOOT_CMD} reboot

echo ""
echo "Готово! После первой загрузки (пароль: 1234) подключите телефон по USB:"
echo "  scp ${AETHER_DEB} ${SCRIPT_DIR}/install-on-droidian.sh ${SCRIPT_DIR}/rollback-to-phosh.sh droidian@10.15.19.82:~/"
echo "  ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/$(basename "${AETHER_DEB}")'"
echo "  ssh droidian@10.15.19.82 'sudo reboot'"
