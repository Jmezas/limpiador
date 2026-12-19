# Limpiador

Sustituye `USUARIO` por la cuenta de GitHub donde esté publicado el repositorio.

Limpiador de escritorio para macOS, Windows y Linux, escrito en Rust (`eframe`/`egui`). Mismas funciones en los tres sistemas: limpieza de cachés y registros, desinstalador con restos, análisis de espacio, mantenimiento, programas de inicio, protección y limpieza programada.

No borra proyectos, documentos ni archivos antiguos. Solo cachés, registros y datos regenerables. El desinstalador manda todo a la papelera.

## Requisitos comunes

- Rust 1.95 o superior (`egui` 0.38 lo exige) con `cargo`: <https://rustup.rs>. Asegura que `~/.cargo/bin` esté en el PATH.

## macOS

1. Instala las herramientas de línea de comandos:
   ```sh
   xcode-select --install
   ```
2. Instala Rust:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
3. Instala (sin clonar):
   ```sh
   cargo install --git https://github.com/USUARIO/limpiador --locked
   ```
   El binario queda en `~/.cargo/bin/limpiador`.

**Opcional**
- Antivirus con reglas de XProtect: `brew install yara`
- Acceso total al disco (para analizar y limpiar `~/Library` completo): Ajustes del Sistema > Privacidad y seguridad > Acceso total al disco > añade `limpiador` (o la terminal desde la que lo abres).
- El desinstalador pide permiso de Automatización para Finder la primera vez.

## Windows

1. Instala Visual Studio Build Tools con la carga **Desarrollo de escritorio con C++**: <https://visualstudio.microsoft.com/visual-cpp-build-tools/>
2. Instala Rust con `rustup-init.exe` (toolchain `stable-x86_64-pc-windows-msvc`).
3. En PowerShell, instala (sin clonar):
   ```powershell
   cargo install --git https://github.com/USUARIO/limpiador --locked
   ```
   El binario queda en `%USERPROFILE%\.cargo\bin\limpiador.exe`. No abre ventana de consola.

**Notas**
- Las tareas de administrador piden confirmación de UAC.
- La protección usa Microsoft Defender (debe estar activo).
- La limpieza programada usa el Programador de tareas (`schtasks`).

## Linux

1. Instala un compilador de C y las bibliotecas de ejecución. La app carga X11, Wayland y xkbcommon en tiempo de ejecución, así que no hacen falta los paquetes `-dev`. Dibuja con `wgpu`: necesita un controlador Vulkan u OpenGL.

   Debian / Ubuntu:
   ```sh
   sudo apt install build-essential libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6 libxcursor1 libxrandr2 libxi6 libvulkan1 mesa-vulkan-drivers libgl1
   ```
   Fedora:
   ```sh
   sudo dnf install gcc libxkbcommon libxkbcommon-x11 libwayland-client libX11 libXcursor libXrandr libXi vulkan-loader mesa-vulkan-drivers mesa-libGL
   ```
   Arch:
   ```sh
   sudo pacman -S base-devel libxkbcommon libxkbcommon-x11 wayland libx11 libxcursor libxrandr libxi vulkan-icd-loader mesa
   ```
2. Instala Rust:
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
3. Instala (sin clonar):
   ```sh
   cargo install --git https://github.com/USUARIO/limpiador --locked
   ```
   El binario queda en `~/.cargo/bin/limpiador`.

**Opcional**
- Antivirus: instala ClamAV (`sudo apt install clamav` / `sudo dnf install clamav` / `sudo pacman -S clamav`) y actualiza firmas con `sudo freshclam`.
- Tareas de administrador: necesitan `pkexec` (polkit).
- Notificaciones: `notify-send` (libnotify).
- Papelera del desinstalador: `gio` (viene con GLib).

## Actualizar

Repite el mismo comando con `--force`:
```sh
cargo install --git https://github.com/USUARIO/limpiador --locked --force
```

## Desinstalar

```sh
cargo uninstall limpiador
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
