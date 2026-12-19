# Limpiador

Limpiador de escritorio para macOS, Windows y Linux, escrito en Rust (`eframe`/`egui`). Mismas funciones en los tres sistemas: limpieza de cachés y registros, desinstalador con restos, análisis de espacio, mantenimiento, programas de inicio, protección y limpieza programada.

No borra proyectos, documentos ni archivos antiguos. Solo cachés, registros y datos regenerables. El desinstalador manda todo a la papelera.

## Requisitos comunes

- Rust estable (1.80 o superior) con `cargo`: <https://rustup.rs>
- Código fuente en esta carpeta (`Cargo.toml` en la raíz)

## macOS

1. Instala las herramientas de línea de comandos:
   ```sh
   xcode-select --install
   ```
2. Instala Rust:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
3. Compila y ejecuta:
   ```sh
   cargo run --release
   ```
   El binario queda en `target/release/limpiador`.

**Opcional**
- Antivirus con reglas de XProtect: `brew install yara`
- Acceso total al disco (para analizar y limpiar `~/Library` completo): Ajustes del Sistema > Privacidad y seguridad > Acceso total al disco > añade `limpiador` (o la terminal desde la que lo abres).
- El desinstalador pide permiso de Automatización para Finder la primera vez.

## Windows

1. Instala Visual Studio Build Tools con la carga **Desarrollo de escritorio con C++**: <https://visualstudio.microsoft.com/visual-cpp-build-tools/>
2. Instala Rust con `rustup-init.exe` (toolchain `stable-x86_64-pc-windows-msvc`).
3. En PowerShell, compila y ejecuta:
   ```powershell
   cargo run --release
   ```
   El binario queda en `target\release\limpiador.exe`. En release no abre ventana de consola.

**Notas**
- Las tareas de administrador piden confirmación de UAC.
- La protección usa Microsoft Defender (debe estar activo).
- La limpieza programada usa el Programador de tareas (`schtasks`).

## Linux

1. Instala las dependencias de compilación y de ejecución.

   Debian / Ubuntu:
   ```sh
   sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev libssl-dev
   ```
   Fedora:
   ```sh
   sudo dnf install gcc pkgconf-pkg-config libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXrandr-devel libXi-devel mesa-libGL-devel openssl-devel
   ```
   Arch:
   ```sh
   sudo pacman -S base-devel pkgconf libxkbcommon wayland libx11 libxcursor libxrandr libxi mesa openssl
   ```
2. Instala Rust:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
3. Compila y ejecuta:
   ```sh
   cargo run --release
   ```
   El binario queda en `target/release/limpiador`.

**Opcional**
- Antivirus: instala ClamAV (`sudo apt install clamav` / `sudo dnf install clamav` / `sudo pacman -S clamav`) y actualiza firmas con `sudo freshclam`.
- Tareas de administrador: necesitan `pkexec` (polkit).
- Notificaciones: `notify-send` (libnotify).
- Papelera del desinstalador: `gio` (viene con GLib).

## Instalar el binario

Copia el binario compilado a una carpeta del PATH.

- macOS / Linux:
  ```sh
  cargo build --release
  sudo cp target/release/limpiador /usr/local/bin/
  ```
- Windows (PowerShell):
  ```powershell
  cargo build --release
  Copy-Item target\release\limpiador.exe $env:USERPROFILE\.cargo\bin\
  ```

O instala con cargo desde esta carpeta:
```sh
cargo install --path .
```

## Línea de comandos

| Opción | Efecto |
|---|---|
| `limpiador` | Abre la interfaz |
| `limpiador --auto` | Limpia sin interfaz con la selección guardada |
| `limpiador --programar` | Activa la limpieza semanal (domingos 10:00) |
| `limpiador --desprogramar` | Desactiva la limpieza semanal |

El programador usado en cada sistema:

| Sistema | Programador |
|---|---|
| macOS | launchd |
| Linux | temporizador de usuario de systemd |
| Windows | Programador de tareas |

## Datos de la app

Selección, historial y registros se guardan en `~/.limpiador` (en Windows, `%USERPROFILE%\.limpiador`).

## Estado de las pruebas

Probado en ejecución: macOS. Linux y Windows compilan (`cargo check --target x86_64-unknown-linux-gnu` y `x86_64-pc-windows-msvc`), pero no se han ejecutado todavía.
