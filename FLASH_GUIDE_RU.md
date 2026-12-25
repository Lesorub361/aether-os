# Инструкция по прошивке AetherOS на Redmi Note 8 Pro (`begonia`)

> **Важно**: прошивка `data/userdata.img` **полностью стирает раздел `/data`**!
> **Критично по базе (`api29`)**: образ **`droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip`** является **FASTBOOT-архивом** и содержит только `data/boot.img`, `data/dtbo.img`, `data/vbmeta.img`, `data/userdata.img` и `flash_all.sh` — **в нём НЕТ `vendor.img` и `system.img`**.
> Поэтому перед прошивкой на телефоне должен стоять **`vendor` от Android 10 (`MIUI 11` / `MIUI 12.0 QGG*`, api29)**, а **не** `MIUI 12.5` (Android 11) и **не** `crDroid 16` (Android 16).

## Что лежит в релизе GitHub (`Lesorub361/aether-os`)
* **`aether-os_0.1.1_arm64.deb`** (~600 KB) — наша Rust-оболочка (`aether-shell`), демон (`aetherd`), systemd-юниты, фиксы `begonia`.
* **`aether-os-begonia-flash-kit.tar.gz`** (~600 KB) — `.deb` + скрипты прошивки/установки/отката + эта инструкция.
* **`droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip`** (`1.61 GB`) — зеркало базового fastboot-образа Droidian Trixie (`SHA256: 42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de`).
* Превью `1080×2340`: `lock.png`, `home.png`, `control_center.png`, `settings.png`.

## Шаг 1 — Подготовка базы Android 10 (`api29` vendor)
Если сейчас на телефоне стоит `crDroid 16` (Android 16) или `MIUI 12.5` (Android 11), сначала прошейте **MIUI 12.0 (Android 10, `QGGMIXM` / `QGGEUXM` / `QGGRUXM`)** fastboot-прошивку (или `vendor.img` + `system.img` от неё), сохраняя разблокированный загрузчик (`clean all`, **НЕ** `clean all and lock`!).

## Шаг 2 — Прошивка базы через Fastboot
Подключите Redmi Note 8 Pro в режиме **Fastboot** по Type-C и запустите:
```bash
tar -xzf aether-os-begonia-flash-kit.tar.gz
cd aether-os-begonia-flash-kit
./scripts/flash-begonia.sh ./aether-os_0.1.1_arm64.deb
```
Либо вручную (после распаковки `droidian-...zip`):
```bash
fastboot flash boot data/boot.img
fastboot flash dtbo data/dtbo.img
fastboot --disable-verity --disable-verification flash vbmeta data/vbmeta.img
fastboot flash userdata data/userdata.img
fastboot reboot
```
*(Либо через штатный `./flash_all.sh` внутри архива.)*

Код разблокировки по умолчанию: **`1234`**.

## Шаг 3 — Установка вашей Rust-оболочки AetherOS и Waydroid
Подключите загрузившийся телефон по USB и зайдите по SSH (`10.15.19.82`, пароль `1234`):
```bash
scp aether-os_0.1.1_arm64.deb scripts/install-on-droidian.sh scripts/rollback-to-phosh.sh droidian@10.15.19.82:~/
ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/aether-os_0.1.1_arm64.deb'
ssh droidian@10.15.19.82 'sudo reboot'
```

### Включение Android APK (Waydroid)
```bash
sudo waydroid init
sudo systemctl enable --now waydroid-container
waydroid session start
```
После установки APK (`waydroid app install app.apk`) иконки появятся прямо на рабочем столе AetherOS с бейджем **`APK`**.

### Мгновенный откат на стандартный Phosh
```bash
sudo ./rollback-to-phosh.sh
```
