# AetherOS (begonia) — своя лёгкая мобильная ОС на Rust для Redmi Note 8 Pro

Вариант 2: **база Droidian Trixie (`Halium 10 / api29`) + собственная лёгкая оболочка и системный демон на Rust + Waydroid для APK**.

Железо и закрытые драйверы `MediaTek Helio G90T (MT6785)` (связь, 4G, Wi-Fi, Bluetooth, камера, GPU Mali-G76, звук, датчики) переиспользуются через `libhybris` + `hwcomposer`, тяжёлый Phosh/GNOME заменяется на наш собственный стек на Rust, нативные Linux-приложения работают напрямую, а Android APK — через `Waydroid`.

## Структура проекта

* `crates/aether-proto/` — общий JSON-протокол IPC (`aetherd.sock`) и модели состояния системы.
* `crates/aether-daemon/` (`aetherd`) — лёгкий системный демон на Rust (без Tokio):
  * реальные метрики `/proc/stat`, `/proc/meminfo`, `zRAM`, `/sys/class/power_supply`, `/sys/class/thermal`, `/sys/class/backlight`;
  * поддержка **`MT6785 PPM`** (`/proc/ppm/policy/userlimit_min_cpu_freq`) с профилями `Эконом / Баланс / Турбо`;
  * единый сканер приложений: нативные Linux `.desktop` + Android APK из `Waydroid` (`waydroid.*.desktop`);
  * управление яркостью, громкостью, Wi-Fi, Bluetooth, фонариком, Waydroid и питанием.
* `crates/aether-shell/` (`aether-shell`) — мобильная оболочка на Rust (`tiny-skia` + `ab_glyph` + `wlr-layer-shell`):
  * работает через чистый `wl_shm` поверх `phoc / wlroots-hwcomposer` (максимальная совместимость с Mali-G76 libhybris);
  * экраны: **Блокировка**, **Рабочий стол (Linux + APK + Dock)**, **Центр управления**, **Настройки и монитор ресурсов**;
  * режим `--preview <dir>` рендерит скриншоты `1080×2340` прямо в PNG (без дисплея).
* `begonia/` — systemd-юниты, фиксы `begonia` (`60-chvt-before-start.conf`, `71-begonia-fpc-not-joystick.rules`), сборка `.deb` и установка/откат.
* `.github/workflows/build.yml` — нативная сборка под `ARM64` (`ubuntu-24.04-arm`), тесты, рендер превью-скриншотов и упаковка `aether-os_0.1.0_arm64.deb`.

## Проверка базы Droidian для Redmi Note 8 Pro (`begonia`)

* Репозиторий с ночными сборками Debian Trixie: `begonia-linux/droidian-xiaomi-begonia` (`api29`, сборка `droidian-UNOFFICIAL-phosh-phone-xiaomi_begonia-api29-arm64-next_20261115.zip`).
* Репозиторий адаптации: `begonia-linux/adaptation-xiaomi-begonia` (работают звонки, Dual SIM, SMS/MMS, 4G, Wi-Fi, Bluetooth, NFC, камера, звук, отпечаток, яркость, поворот, SD-карта, **Waydroid**).
* Полезные фиксы сообщества: `alex-kish/begonia-droidian` (фикс гонки VT7 `60-chvt-before-start.conf`, BLE event mask, PPM rotation boost).

> **Важно**: прошивка Droidian на Redmi Note 8 Pro стирает раздел `/data`. Перед любыми экспериментами с прошивкой сделайте полный бэкап данных с телефона.

## Сборка

```bash
# Тесты
cargo test --workspace

# Превью интерфейсов 1080x2340 (без Wayland)
cargo run --release -p aether-shell -- --preview previews

# Нативная сборка под Droidian (Wayland wlr-layer-shell)
cargo build --release -p aether-daemon
cargo build --release -p aether-shell --features wayland

# Сборка пакета Debian ARM64
./begonia/scripts/build-deb.sh 0.1.0 target/release dist
```

## Установка на телефон с Droidian (с возможностью отката)

```bash
sudo ./begonia/scripts/install-on-droidian.sh dist/aether-os_0.1.0_arm64.deb
# Если понадобится вернуть Phosh:
sudo ./begonia/scripts/rollback-to-phosh.sh
```
