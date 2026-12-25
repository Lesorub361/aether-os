# Инструкция по прошивке AetherOS на Redmi Note 8 Pro (`begonia`)

> **Важно**: прошивка Droidian стирает раздел `/data` на телефоне. Перед началом сделайте полный бэкап!

## Что понадобится
1. Разблокированный загрузчик (на вашем Redmi Note 8 Pro уже разблокирован) и кастомное recovery (`TWRP` / `OrangeFox`).
2. Кабель USB и компьютер / планшет / второй телефон с `adb` (и `fastboot` на случай форматирования `userdata`).
3. Архив комплекта **`aether-os-begonia-flash-kit.tar.gz`** (или `.deb` из [релизов GitHub](https://github.com/Lesorub361/aether-os/releases)).
4. Базовый образ **Droidian Trixie (`api29`, Halium 10)**:
   * `droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip` (1.61 ГБ)
   * SHA256: `42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de`

## Вариант А — Автоматический скрипт
```bash
tar -xzf aether-os-begonia-flash-kit.tar.gz
cd aether-os-begonia-flash-kit
./scripts/flash-begonia.sh ./aether-os_0.1.0_arm64.deb
```
Скрипт попросит подтверждение `YES` (что бэкап сделан), скачает и сверит SHA256 базы Droidian, дождётся `ADB Sideload` в recovery и прошьёт базу.

## Вариант Б — Вручную через recovery
1. Перезагрузитесь в **TWRP / OrangeFox** (`Громкость+` + `Питание`).
2. Выберите **Wipe → Format Data** (если система не стартует из-за не-`ext4` раздела: `fastboot format:ext4 userdata`).
3. Откройте **Advanced → ADB Sideload** и выполните:
   ```bash
   adb sideload droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip
   ```
4. Перезагрузитесь в систему. Телефон может перезагрузиться один раз сам. Код разблокировки по умолчанию: **`1234`**.

## Установка вашей Rust-оболочки AetherOS и Waydroid
Подключите телефон по USB и зайдите по SSH (стандартный адрес Droidian USB-сети `10.15.19.82`, пароль `1234`):
```bash
scp aether-os_0.1.0_arm64.deb scripts/install-on-droidian.sh scripts/rollback-to-phosh.sh droidian@10.15.19.82:~/
ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/aether-os_0.1.0_arm64.deb'
ssh droidian@10.15.19.82 'sudo reboot'
```
После перезагрузки запустится **AetherOS** (лёгкий Rust-стек `aetherd` + `aether-shell` поверх `phoc / wlroots-hwcomposer`).

### Включение Android APK (Waydroid)
```bash
sudo waydroid init
sudo systemctl enable --now waydroid-container
waydroid session start
```
После установки любых APK (`waydroid app install app.apk`) они автоматически появятся на рабочем столе AetherOS с бейджем **`APK`**.

### Мгновенный откат обратно на стандартный Phosh
```bash
sudo ./rollback-to-phosh.sh
```
Скрипт восстановит оригинальную привязку `android-service@hwcomposer.service.d/20-phosh.conf` и включит `phosh.service`.
