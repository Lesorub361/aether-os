# Инструкция по прошивке AetherOS на Redmi Note 8 Pro (`begonia`)

> **Важно**: прошивка `data/userdata.img` **полностью стирает раздел `/data`**!
> **База (`api29`)**: скрипт автоматически потоково вытягивает официальный **`vendor.img`** от **MIUI V12.0.6.0.QGGMIXM (Android 10 / `api29`)** с CDN Xiaomi (`cdnorg.d.miui.com`) и затем прошивает базовый fastboot-образ Droidian Trixie (`boot.img`, `dtbo.img`, `vbmeta.img`, `userdata.img`).

## Все файлы в нашем открытом репозитории (`Lesorub361/aether-os`)
* **Исходный код всей ОС и Recovery (Rust)**: `crates/aether-proto`, `crates/aether-daemon`, `crates/aether-shell`, `crates/aether-recovery`.
* **Готовые пакеты (Releases `v0.3.0` / `v0.2.2` / `v0.2.0`)**:
  * **`aether-os_0.3.0_arm64.deb`** (`616 KB`) — наша Rust-оболочка, демон `aetherd`, юниты systemd и фиксы `begonia`.
  * **`aether-recovery-arm64-musl`** (`965 KB`) — статическая `Aether Recovery v0.3.0` (2027 Liquid Glass Bento).
  * **`aether-recovery-begonia.img`** (`14 MB`, релиз `v0.2.2`) — загрузочный образ рекавери на базе ядра Droidian `begonia`.
  * **`aether-os-begonia-flash-kit.tar.gz`** (`1.1 MB`) — `.deb` + `aether-recovery` + все скрипты + эта инструкция.
  * **`droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip`** (`1.61 GB`, зеркало в релизе `v0.2.0`, SHA256: `42df741408b232ea6d13e4cc9d8086c7159cc7a5baf0f041ec1d53f5b90553de`).
  * **Проприетарный `vendor.img` от Xiaomi** не публикуется напрямую из-за лицензии — скрипт [flash-begonia.sh](begonia/scripts/flash-begonia.sh) автоматически скачивает его напрямую с официального сервера `cdnorg.d.miui.com` (только `vendor.img`, ~905 MB, без сохранения 4.3 GB архива).

## Быстрая установка в 2 команды
1. Переведите Redmi Note 8 Pro (`begonia`, разблокированный загрузчик) в **Fastboot** и подключите по Type-C:
   ```bash
   tar -xzf aether-os-begonia-flash-kit.tar.gz
   cd aether-os-begonia-flash-kit
   ./scripts/flash-begonia.sh ./aether-os_0.3.0_arm64.deb
   ```
2. После первой загрузки (пароль: **`1234`**) установите нашу Rust-оболочку поверх по USB SSH (`10.15.19.82`):
   ```bash
   scp aether-os_0.3.0_arm64.deb scripts/install-on-droidian.sh scripts/rollback-to-phosh.sh droidian@10.15.19.82:~/
   ssh droidian@10.15.19.82 'sudo ./install-on-droidian.sh ~/aether-os_0.3.0_arm64.deb && sudo reboot'
   ```

## Включение Android APK (Waydroid)
```bash
sudo waydroid init
sudo systemctl enable --now waydroid-container
waydroid session start
```
После установки APK (`waydroid app install app.apk`) иконки автоматически появятся на рабочем столе AetherOS с бейджем **`APK`**.

## Откат на стандартный Phosh
```bash
sudo ./rollback-to-phosh.sh
```
