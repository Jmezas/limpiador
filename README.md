# Limpiador

Limpiador de escritorio para Windows, macOS y Linux. Mismas funciones en los tres sistemas: limpieza de cachés y registros, desinstalador con restos, análisis de espacio, mantenimiento, programas de inicio, protección y limpieza programada.

No borra proyectos, documentos ni archivos antiguos. Solo cachés, registros y datos regenerables. El desinstalador manda todo a la papelera.

## Instalar (sin Rust)

Descarga el archivo de tu sistema desde [Releases](https://github.com/Jmezas/limpiador/releases/latest).

### Windows

1. Descarga `Limpiador-Setup.exe` y ábrelo.
2. Sigue el asistente. Se instala solo para tu usuario, sin pedir administrador.
3. Abre **Limpiador** desde el menú Inicio.

Para desinstalar: Configuración > Aplicaciones > Limpiador.

Si Windows muestra "Windows protegió su PC" (SmartScreen), pulsa **Más información** y luego **Ejecutar de todas formas**. Aparece porque el instalador no tiene firma de pago.

También hay un `Limpiador-windows-x64.exe` portátil: no se instala, se ejecuta con doble clic.

### macOS

1. Descarga `Limpiador-macos-apple-silicon.zip` (Mac con chip M) o `Limpiador-macos-intel.zip`.
2. Descomprime y arrastra `Limpiador.app` a Aplicaciones.
3. La primera vez, clic derecho sobre la app > **Abrir** > **Abrir**. macOS avisa porque la app no está notarizada.

Opcional:
- Acceso total al disco, para limpiar `~/Library` completo: Ajustes del Sistema > Privacidad y seguridad > Acceso total al disco > añade Limpiador.
- Antivirus con reglas de XProtect: `brew install yara`.

### Linux

1. Descarga `Limpiador-linux-x64.tar.gz`.
2. Descomprime y ejecuta:
   ```sh
   tar xzf Limpiador-linux-x64.tar.gz
   ./limpiador
   ```

Necesita un controlador Vulkan u OpenGL y estas bibliotecas (la mayoría ya vienen en el escritorio):

- Debian / Ubuntu: `sudo apt install libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6 libxcursor1 libxrandr2 libxi6 libvulkan1 mesa-vulkan-drivers libgl1`
- Fedora: `sudo dnf install libxkbcommon libxkbcommon-x11 libwayland-client libX11 libXcursor libXrandr libXi vulkan-loader mesa-vulkan-drivers mesa-libGL`
- Arch: `sudo pacman -S libxkbcommon libxkbcommon-x11 wayland libx11 libxcursor libxrandr libxi vulkan-icd-loader mesa`

Opcional: ClamAV para el antivirus (`sudo apt install clamav && sudo freshclam`), `pkexec` (polkit) para tareas de administrador y `notify-send` para notificaciones.

## Línea de comandos

| Opción | Efecto |
|---|---|
| `limpiador` | Abre la interfaz |
| `limpiador --auto` | Limpia sin interfaz con la selección guardada |
| `limpiador --programar` | Activa la limpieza semanal (domingos 10:00) |
| `limpiador --desprogramar` | Desactiva la limpieza semanal |

La limpieza programada usa launchd en macOS, un temporizador de usuario de systemd en Linux y el Programador de tareas en Windows.

Selección, historial y registros se guardan en `~/.limpiador` (en Windows, `%USERPROFILE%\.limpiador`).

## Publicar una versión (para quien mantiene el proyecto)

GitHub Actions compila y publica los instaladores al subir una etiqueta:

```sh
git tag v0.1.0
git push origin v0.1.0
```

El flujo `.github/workflows/release.yml` genera el instalador de Windows (Inno Setup), los `.app` de macOS (Apple Silicon e Intel) y el paquete de Linux, y los adjunta a la versión. También se puede lanzar a mano desde la pestaña Actions para probarlo sin publicar.

## Compilar desde el código (desarrolladores)

Requiere Rust 1.95 o superior (<https://rustup.rs>). En Windows, además Visual Studio Build Tools con **Desarrollo de escritorio con C++**; en macOS, `xcode-select --install`; en Linux, un compilador de C.

```sh
cargo install --git https://github.com/Jmezas/limpiador --locked
```

## Estado de las pruebas

Probado en ejecución: macOS. Windows y Linux compilan (`cargo check`), pero la app y los instaladores no se han ejecutado en esos sistemas.
