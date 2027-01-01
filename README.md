# VolgaOS 1.0 Beta «Lada»

Лёгкий дистрибутив Linux на базе Debian 13 (trixie). Кодовое имя сборки — **Lada**.

## Что внутри

- **Volga UI 1.0 Beta** — своя рабочая среда (оболочка), как GNOME или KDE, на GTK 3 + GJS (без Python): верхняя панель с меню «Volga UI», часами и кнопкой питания, нижний док, лаунчер приложений с поиском, окно «О VolgaOS».
- **Firefox** — браузер по умолчанию (`firefox-esr`).
- **Plymouth** — свой экран загрузки: чёрный фон, логотип производителя из BGRT (UEFI), анимированный кружок-индикатор и внизу по центру логотип VolgaOS с надписью «VolgaOS» справа.
- **Calamares** — установщик с брендингом VolgaOS: своя боковая панель, логотип, приветственный баннер и слайдшоу.
- **Openbox + Picom** — менеджер окон и композитор (тени, скруглённые углы), тема окон Volga.
- **LightDM** с автологином в сессию Volga UI (живой пользователь `volga`).

Сессия Volga UI 1.0 Beta написана на shell и GJS/GTK. Python в коде проекта не используется.

## Сборка

Нужны: Debian/Ubuntu-хост, root, интернет, пакеты `live-build`, `debootstrap`, `debian-archive-keyring`, `squashfs-tools`, `xorriso`, `isolinux`, `syslinux-common`, `syslinux-efi`, `grub-efi-amd64-bin`, `grub-pc-bin`, `mtools`, `dosfstools`.

```sh
./auto/clean      # очистить результаты прошлой сборки
./auto/build      # конфиг + сборка ISO (нужен root)
```

Готовый образ: `volga-os-1.0-beta-lada-amd64.hybrid.iso` (гибридный ISO: BIOS + UEFI).

## Структура

- `auto/` — скрипты live-build (`config`, `build`, `clean`).
- `config/package-lists/volga.list.chroot` — список пакетов живого образа.
- `config/includes.chroot/` — файлы, которые попадают в образ:
  - `usr/lib/volga/volga-shell.js` — Volga UI 1.0 Beta (панель, док, лаунчер, диалоги);
  - `usr/bin/volga-session`, `usr/bin/volga-logout` — запуск и остановка сессии Volga UI;
  - `etc/xdg/volga/` — настройки Openbox и Picom;
  - `usr/share/plymouth/themes/volga/` — тема Plymouth;
  - `etc/calamares/` — настройки и брендинг установщика;
  - `etc/gtk-3.0/`, `etc/skel/` — тёмная тема и синие акценты Volga.
- `config/hooks/live/0100-volga.hook.chroot` — права, браузер по умолчанию, Plymouth-тема, правило sudo для установщика.
- `assets/` — логотип и исходники обоев/баннера.

## Проверка

```sh
qemu-system-x86_64 -enable-kvm -m 4096 -smp 2 \
  -cdrom volga-os-1.0-beta-lada-amd64.hybrid.iso
```

Для UEFI добавьте `-bios /usr/share/ovmf/OVMF.fd` (или OVMF_CODE + OVMF_VARS).

## SHA256

- `volga-os-1.0-beta-lada-amd64.hybrid.iso`: `a79fb5e3fae70ea7265584205a0e497b44670d918f17b7dcceaefd0501213b8b`
