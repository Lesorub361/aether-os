#!/usr/bin/env bash
set -euo pipefail

# Complete reproducible fastboot installer for AetherOS on Xiaomi Redmi Note 8 Pro (begonia).
#   1. Stream-extracts official MIUI V12.0.6.0.QGGMIXM (Android 10 / api29) vendor.img
#      directly from Xiaomi's CDN (no 4.3 GB archive saved to disk!)
#   2. Downloads & SHA256-verifies the Droidian Trixie base image mirrored in our repo Releases
#   3. Flashes vendor, boot, dtbo, vbmeta (--disable-verity --disable-verification), and userdata
#   4. After first boot (PIN 1234), install AetherOS shell + daemon with install-on-droidian.sh

DROIDIAN_ZIP="droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip"
DROIDIAN_URL="https://github.com/Lesorub361/aether-os/releases/download/v0.2.0/${DROIDIAN_ZIP}"
DROIDIAN_FALLBACK_URL="https://github.com/begonia-linux/droidian-xiaomi-begonia/releases/download/nightly/${DROIDIAN_ZIP}"
DROIDIAN_SHA256="42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de"

MIUI12_URL="https://cdnorg.d.miui.com/V12.0.6.0.QGGMIXM/begonia_global_images_V12.0.6.0.QGGMIXM_20210118.0000.00_10.0_global_34e25c02e6.tgz"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
AETHER_DEB="${1:-${SCRIPT_DIR}/../aether-os_0.3.0_arm64.deb}"
WORK_DIR="${PWD}/begonia_flash_work"

# Allow running from Termux via root (`su`) if USB fastboot requires root permissions.
FASTBOOT_CMD="fastboot"
if [ "$(fastboot devices 2>/dev/null | wc -l)" -eq 0 ] && command -v su >/dev/null 2>&1; then
  if [ "$(su -c "PATH=$PATH fastboot devices" 2>/dev/null | wc -l)" -gt 0 ]; then
    FASTBOOT_CMD="su -c PATH=$PATH fastboot"
  fi
fi

echo "================================================================"
echo "  AetherOS — полная FASTBOOT-прошивка Redmi Note 8 Pro (begonia)"
echo "================================================================"
echo "ВНИМАНИЕ:"
echo "  1. Прошивка vendor.img (MIUI 12.0 / Android 10 api29) и"
echo "     data/userdata.img ПОЛНОСТЬЮ СТИРАЕТ раздел /data!"
echo "  2. Заряд батареи должен быть > 50% (или телефон на зарядке)."
echo ""
read -r -p "Введите YES, если бэкап сделан и вы готовы продолжить: " CONFIRM
if [ "${CONFIRM}" != "YES" ]; then
  echo "Отменено. Телефон не изменён."
  exit 0
fi

mkdir -p "${WORK_DIR}/miui12" "${WORK_DIR}/droidian"

echo "=== 1. Проверка устройства в Fastboot ==="
${FASTBOOT_CMD} devices
PRODUCT="$(${FASTBOOT_CMD} getvar product 2>&1 | awk '/product:/ {print tolower($2)}' | tr -d '\r')"
if [ "${PRODUCT}" != "begonia" ]; then
  echo "ОШИБКА: ожидалось устройство 'begonia', получено '${PRODUCT:-none}'" >&2
  exit 1
fi

echo "=== 2. Потоковое извлечение vendor.img (MIUI V12.0.6.0.QGGMIXM / api29) ==="
if [ ! -f "${WORK_DIR}/miui12/vendor.img" ]; then
  curl -sL -A "Mozilla/5.0" "${MIUI12_URL}" | \
    tar -xzf - -C "${WORK_DIR}/miui12" --wildcards --occurrence=1 --strip-components=2 '*/images/vendor.img'
fi
ls -lh "${WORK_DIR}/miui12/vendor.img"
${FASTBOOT_CMD} flash vendor "${WORK_DIR}/miui12/vendor.img"
rm -f "${WORK_DIR}/miui12/vendor.img"

echo "=== 3. Скачивание и проверка базового образа Droidian api29 (1.61 GB) ==="
if [ ! -f "${DROIDIAN_ZIP}" ]; then
  curl -L --fail -o "${DROIDIAN_ZIP}" "${DROIDIAN_URL}" || \
    curl -L --fail -o "${DROIDIAN_ZIP}" "${DROIDIAN_FALLBACK_URL}"
fi
echo "${DROIDIAN_SHA256}  ${DROIDIAN_ZIP}" | sha256sum -c -

echo "=== 4. Распаковка boot, dtbo, vbmeta, userdata ==="
unzip -j -o "${DROIDIAN_ZIP}" data/boot.img data/dtbo.img data/vbmeta.img data/userdata.img -d "${WORK_DIR}/droidian"

echo "=== 5. Прошивка boot, dtbo, vbmeta, userdata ==="
${FASTBOOT_CMD} flash boot "${WORK_DIR}/droidian/boot.img"
${FASTBOOT_CMD} flash dtbo "${WORK_DIR}/droidian/dtbo.img"
${FASTBOOT_CMD} --disable-verity --disable-verification flash vbmeta "${WORK_DIR}/droidian/vbmeta.img"
${FASTBOOT_CMD} flash userdata "${WORK_DIR}/droidian/userdata.img"
${FASTBOOT_CMD} reboot

echo ""
echo "Готово! После первой загрузки (пароль: 1234) подключите телефон по USB:"
echo "  scp ${AETHER_DEB} ${SCRIPT_DIR}/install-on-droidian.sh ${SCRIPT_DIR}/rollback-to-phosh.sh droidian@10.15.19.82:~/"
echo "  ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/$(basename "${AETHER_DEB}")'"
echo "  ssh droidian@10.15.19.82 'sudo reboot'"
