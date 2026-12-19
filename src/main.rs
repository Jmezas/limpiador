#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;

/// Carpeta de datos de las apps, relativa al home: cambia según el sistema.
#[cfg(target_os = "macos")]
macro_rules! datos {
    ($r:literal) => {
        concat!("Library/Application Support/", $r)
    };
}
#[cfg(windows)]
macro_rules! datos {
    ($r:literal) => {
        concat!("AppData/Roaming/", $r)
    };
}
#[cfg(not(any(target_os = "macos", windows)))]
macro_rules! datos {
    ($r:literal) => {
        concat!(".config/", $r)
    };
}

/// Requisito de una app: en macOS el nombre del .app; en el resto, su carpeta de datos.
#[cfg(target_os = "macos")]
macro_rules! app {
    ($mac:literal, $dir:literal) => {
        Req::App($mac)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! app {
    ($mac:literal, $dir:literal) => {
        Req::Dir(datos!($dir))
    };
}

mod desinstalar;
mod plat;
mod proteccion;
mod ui;
use plat::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone)]
enum Tipo {
    Ruta { ruta: &'static str, solo_contenido: bool },
    Comando { programa: &'static str, args: &'static [&'static str] },
    /// Rutas absolutas halladas al analizar (cachés descubiertas en Application Support).
    Abs(Vec<PathBuf>),
}

#[derive(Clone, Copy)]
enum Req {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    App(&'static str),
    Bin(&'static str),
    /// Instalada si existe esta carpeta (relativa al home).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Dir(&'static str),
}

#[derive(Clone, Copy, PartialEq)]
enum Grupo {
    Sistema,
    Desarrollo,
    Apps,
    Usuario,
    Mantenimiento,
}

impl Grupo {
    const TODOS: [Grupo; 5] = [Grupo::Sistema, Grupo::Desarrollo, Grupo::Apps, Grupo::Usuario, Grupo::Mantenimiento];

    fn nombre(self) -> &'static str {
        match self {
            Grupo::Sistema => "Sistema",
            Grupo::Desarrollo => "Desarrollo",
            Grupo::Apps => "Navegadores y apps",
            Grupo::Usuario => "Archivos de usuario",
            Grupo::Mantenimiento => "Mantenimiento",
        }
    }

    fn descripcion(self) -> &'static str {
        match self {
            Grupo::Sistema => "Cachés y registros del sistema y de tus apps. Se regeneran solos.",
            Grupo::Desarrollo => "Cachés de npm, Gradle, Cargo, VS Code y más. Se descargan de nuevo al compilar.",
            Grupo::Apps => "Caché de navegadores y apps Electron instaladas.",
            Grupo::Usuario => "Papelera. Se vacía sin poder recuperarla.",
            Grupo::Mantenimiento => "Comandos de limpieza de Docker, Homebrew, pnpm y otros. Se miden al ejecutar.",
        }
    }
}

#[derive(Clone)]
struct Item {
    nombre: &'static str,
    grupo: Grupo,
    tipo: Tipo,
    activo: bool,
    tamano: Option<u64>,
    archivos: Option<u64>,
    liberado: Option<u64>,
    req: Option<Req>,
    instalado: bool,
}

impl Item {
    fn con(mut self, req: Req) -> Self {
        self.req = Some(req);
        self
    }

    fn en(mut self, grupo: Grupo) -> Self {
        self.grupo = grupo;
        self
    }

    /// Carpeta que contiene lo que se limpia (para mostrarla en Finder).
    fn carpeta(&self) -> Option<PathBuf> {
        match &self.tipo {
            Tipo::Ruta { ruta, .. } => Some(home().join(ruta)),
            Tipo::Comando { .. } | Tipo::Abs(_) => None,
        }
    }
}

fn r(nombre: &'static str, ruta: &'static str, solo_contenido: bool, activo: bool) -> Item {
    Item {
        nombre,
        grupo: Grupo::Sistema,
        tipo: Tipo::Ruta { ruta, solo_contenido },
        activo,
        tamano: None,
        archivos: None,
        liberado: None,
        req: None,
        instalado: true,
    }
}

fn c(nombre: &'static str, programa: &'static str, args: &'static [&'static str]) -> Item {
    Item {
        nombre,
        grupo: Grupo::Mantenimiento,
        tipo: Tipo::Comando { programa, args },
        activo: true,
        tamano: None,
        archivos: None,
        liberado: None,
        req: Some(Req::Bin(programa)),
        instalado: true,
    }
}

fn items_iniciales() -> Vec<Item> {
    let mut v = items_so();
    v.extend([
        r("Gradle caches", ".gradle/caches", false, true).en(Grupo::Desarrollo),
        r("Gradle wrapper dists", ".gradle/wrapper/dists", false, true).en(Grupo::Desarrollo),
        r("Gradle temporales", ".gradle/.tmp", true, true).en(Grupo::Desarrollo),
        r("Gradle daemon logs", ".gradle/daemon", true, true).en(Grupo::Desarrollo),
        r("NuGet paquetes (.NET)", ".nuget/packages", true, false).con(Req::Bin("dotnet")).en(Grupo::Desarrollo),
        r("Maven repositorio local", ".m2/repository", true, false).en(Grupo::Desarrollo),
        r("Android SDK cache", ".android/cache", true, true).en(Grupo::Desarrollo),
        r("Cargo registry cache", ".cargo/registry/cache", true, true).con(Req::Bin("cargo")).en(Grupo::Desarrollo),
        r("VS Code cache", datos!("Code/Cache"), true, true).con(app!("Visual Studio Code.app", "Code")).en(Grupo::Desarrollo),
        r("VS Code cached data", datos!("Code/CachedData"), true, true).con(app!("Visual Studio Code.app", "Code")).en(Grupo::Desarrollo),
        r("VS Code logs", datos!("Code/logs"), true, true).con(app!("Visual Studio Code.app", "Code")).en(Grupo::Desarrollo),
        r("VS Code VSIX cache", datos!("Code/CachedExtensionVSIXs"), true, true).con(app!("Visual Studio Code.app", "Code")).en(Grupo::Desarrollo),
        r("Slack cache", datos!("Slack/Cache"), true, true).con(app!("Slack.app", "Slack")).en(Grupo::Apps),
        r("Slack code cache", datos!("Slack/Code Cache"), true, true).con(app!("Slack.app", "Slack")).en(Grupo::Apps),
        r("Slack service worker cache", datos!("Slack/Service Worker/CacheStorage"), true, true).con(app!("Slack.app", "Slack")).en(Grupo::Apps),
        r("Discord cache", datos!("discord/Cache"), true, true).con(app!("Discord.app", "discord")).en(Grupo::Apps),
        r("Discord code cache", datos!("discord/Code Cache"), true, true).con(app!("Discord.app", "discord")).en(Grupo::Apps),
        r("Discord GPU cache", datos!("discord/GPUCache"), true, true).con(app!("Discord.app", "discord")).en(Grupo::Apps),
        r("Postman cache", datos!("Postman/Cache"), true, true).con(app!("Postman.app", "Postman")).en(Grupo::Apps),
        Item {
            nombre: "Otras cachés y fallos de apps",
            grupo: Grupo::Apps,
            tipo: Tipo::Abs(vec![]),
            activo: true,
            tamano: None,
            archivos: None,
            liberado: None,
            req: None,
            instalado: true,
        },
        c("Docker build cache", "docker", &["builder", "prune", "-af"]),
        c("Docker imágenes huérfanas", "docker", &["image", "prune", "-f"]),
        c("Homebrew cleanup", "brew", &["cleanup", "--prune=all"]),
        c("pnpm store prune", "pnpm", &["store", "prune"]),
    ]);
    v
}

#[derive(Default)]
struct Estado {
    items: Vec<Item>,
    ocupado: Option<String>,
    libre_antes: Option<u64>,
    libre_despues: Option<u64>,
    disco_total: Option<u64>,
    errores: Vec<String>,
    apps: usize,
    /// (hechos, total) de la tarea en curso.
    progreso: Option<(usize, usize)>,
    /// Lo pide la UI; las tareas lo revisan entre pasos.
    cancelar: bool,
    /// Mensaje breve al terminar una tarea; la UI lo consume.
    aviso: Option<String>,
    /// Carpeta que muestra la vista Espacio; la UI la fija antes de pedir el analisis.
    espacio_ruta: PathBuf,
    espacio_cache: HashMap<PathBuf, Vec<Entrada>>,
    tareas: Vec<Tarea>,
    /// Indice de la tarea de mantenimiento que se va a ejecutar.
    tarea_actual: usize,
    /// Último informe de la vista Protección.
    proteccion: Option<proteccion::Informe>,
    /// Apps instaladas y restos para la vista Desinstalar.
    des: desinstalar::Desinstalador,
}

#[derive(Clone)]
struct Entrada {
    ruta: PathBuf,
    bytes: u64,
    es_dir: bool,
}

#[derive(Clone)]
struct Tarea {
    nombre: &'static str,
    detalle: &'static str,
    admin: bool,
    comando: &'static str,
    resultado: Option<Result<(), String>>,
}


/// Mide cada elemento de `espacio_ruta` (en paralelo) y lo guarda en la cache.
fn escanear_espacio(estado: Arc<Mutex<Estado>>) {
    let ruta = estado.lock().unwrap().espacio_ruta.clone();
    estado.lock().unwrap().ocupado = Some(format!("Midiendo {}...", ruta.display()));
    let hijos: Vec<(PathBuf, bool)> = fs::read_dir(&ruta)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.path(), e.file_type().ok()?.is_dir())))
        .collect();
    let total = hijos.len();
    let siguiente = AtomicUsize::new(0);
    let hechos = AtomicUsize::new(0);
    let resultados: Mutex<Vec<Entrada>> = Mutex::new(vec![]);
    thread::scope(|sc| {
        for _ in 0..6 {
            sc.spawn(|| loop {
                if cancelado(&estado) {
                    break;
                }
                let i = siguiente.fetch_add(1, Ordering::SeqCst);
                if i >= total {
                    break;
                }
                let (p, d) = &hijos[i];
                let bytes = tamano(p).0;
                resultados.lock().unwrap().push(Entrada { ruta: p.clone(), bytes, es_dir: *d });
                let h = hechos.fetch_add(1, Ordering::SeqCst) + 1;
                estado.lock().unwrap().progreso = Some((h, total));
            });
        }
    });
    let mut v = resultados.into_inner().unwrap();
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let mut e = estado.lock().unwrap();
    e.espacio_cache.insert(ruta, v);
    e.ocupado = None;
    e.progreso = None;
    e.cancelar = false;
}

/// Ejecuta la tarea `tarea_actual`. Las de administrador usan el dialogo de permisos del sistema.
fn ejecutar_tarea(estado: Arc<Mutex<Estado>>) {
    let (i, tarea) = {
        let e = estado.lock().unwrap();
        (e.tarea_actual, e.tareas[e.tarea_actual].clone())
    };
    estado.lock().unwrap().ocupado = Some(format!("Ejecutando {}...", tarea.nombre));
    let salida = ejecutar_comando(&tarea);
    let r = match salida {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(err) => Err(err.to_string()),
    };
    let aviso = match &r {
        Ok(()) => format!("{}: listo", tarea.nombre),
        Err(_) => format!("{}: no se completó", tarea.nombre),
    };
    estado.lock().unwrap().tareas[i].resultado = Some(r);
    fin_tarea(&estado, aviso);
}

#[derive(Clone)]
struct Agente {
    etiqueta: String,
    ruta: PathBuf,
    programa: String,
    /// Primer argumento del programa (para detectar scripts).
    argumento: String,
    activo: bool,
    /// true si es del usuario (se puede activar o desactivar).
    usuario: bool,
}





fn cancelado(estado: &Arc<Mutex<Estado>>) -> bool {
    estado.lock().unwrap().cancelar
}

fn fin_tarea(estado: &Arc<Mutex<Estado>>, aviso: String) {
    let mut e = estado.lock().unwrap();
    e.ocupado = None;
    e.progreso = None;
    e.cancelar = false;
    e.aviso = Some(aviso);
}

fn seleccion_bytes(e: &Estado) -> u64 {
    e.items.iter().filter(|i| i.instalado && i.activo).filter_map(|i| i.tamano).sum()
}

fn ruta_seleccion() -> PathBuf {
    dir_datos().join("seleccion.txt")
}

/// Guarda que categorias estan marcadas: una linea "1|0<TAB>nombre" por item.
fn guardar_seleccion(items: &[Item]) {
    let _ = fs::create_dir_all(dir_datos());
    let texto: String = items.iter().map(|i| format!("{}\t{}\n", i.activo as u8, i.nombre)).collect();
    let _ = fs::write(ruta_seleccion(), texto);
}

fn cargar_seleccion(items: &mut [Item]) {
    let Ok(texto) = fs::read_to_string(ruta_seleccion()) else { return };
    for linea in texto.lines() {
        if let Some((v, nombre)) = linea.split_once('\t') {
            if let Some(it) = items.iter_mut().find(|i| i.nombre == nombre) {
                it.activo = v == "1";
            }
        }
    }
}



fn home() -> PathBuf {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    PathBuf::from(std::env::var(var).unwrap_or_default())
}

/// Lanza un programa sin abrir ventana de consola en Windows.
fn cmd(programa: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(programa);
        c.creation_flags(0x0800_0000);
        c
    }
    #[cfg(not(windows))]
    Command::new(programa)
}

/// (bytes, archivos) bajo `ruta`.
fn tamano(ruta: &Path) -> (u64, u64) {
    let meta = match fs::symlink_metadata(ruta) {
        Ok(m) => m,
        Err(_) => return (0, 0),
    };
    if meta.is_dir() {
        fs::read_dir(ruta)
            .map(|it| {
                it.flatten()
                    .map(|e| tamano(&e.path()))
                    .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
            })
            .unwrap_or((0, 0))
    } else {
        // Espacio que ocupa de verdad: los archivos dispersos (discos virtuales) dicen ser mucho más grandes.
        #[cfg(unix)]
        let bytes = std::os::unix::fs::MetadataExt::blocks(&meta) * 512;
        #[cfg(not(unix))]
        let bytes = meta.len();
        (bytes, 1)
    }
}


/// Ruta completa de un programa del PATH (o de carpetas habituales).
fn buscar_bin(nombre: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for d in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/home/linuxbrew/.linuxbrew/bin"] {
        dirs.push(PathBuf::from(d));
    }
    dirs.push(home().join(".cargo/bin"));
    dirs.push(home().join(".docker/bin"));
    let nombres: Vec<String> = if cfg!(windows) {
        ["", ".exe", ".cmd", ".bat"].iter().map(|e| format!("{nombre}{e}")).collect()
    } else {
        vec![nombre.to_string()]
    };
    dirs.iter().flat_map(|d| nombres.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

fn bin_existe(nombre: &str) -> bool {
    buscar_bin(nombre).is_some()
}

fn cumple(req: Req, apps: &HashSet<String>) -> bool {
    match req {
        Req::App(a) => apps.contains(a),
        Req::Bin(b) => bin_existe(b),
        Req::Dir(d) => home().join(d).exists(),
    }
}

fn hijos(ruta: &Path, solo_contenido: bool) -> Vec<PathBuf> {
    if !ruta.exists() {
        return vec![];
    }
    if solo_contenido {
        fs::read_dir(ruta)
            .map(|it| it.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    } else {
        vec![ruta.to_path_buf()]
    }
}

fn rutas_de(tipo: &Tipo) -> Option<Vec<PathBuf>> {
    match tipo {
        Tipo::Ruta { ruta, solo_contenido } => Some(hijos(&home().join(ruta), *solo_contenido)),
        Tipo::Abs(rutas) => Some(rutas.clone()),
        Tipo::Comando { .. } => None,
    }
}

/// Borra un archivo (o enlace). En Windows quita el atributo de solo lectura y salta los
/// archivos que otra app tiene abiertos, porque no se pueden borrar hasta que los suelte.
fn quitar_archivo(ruta: &Path) -> std::io::Result<()> {
    let r = fs::remove_file(ruta).or_else(|e| fs::remove_dir(ruta).map_err(|_| e));
    #[cfg(windows)]
    {
        if let Err(e) = &r {
            if e.raw_os_error() == Some(32) {
                return Ok(());
            }
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                if let Ok(m) = fs::metadata(ruta) {
                    let mut p = m.permissions();
                    p.set_readonly(false);
                    let _ = fs::set_permissions(ruta, p);
                    return fs::remove_file(ruta);
                }
            }
        }
    }
    r
}

/// Borrado tolerante a apps abiertas: lo que desaparece solo o lo que la app vuelve a crear
/// mientras se borra no cuenta como error. Solo se informa el primer fallo real.
fn borrar(ruta: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{DirectoryNotEmpty, NotFound};
    let meta = match fs::symlink_metadata(ruta) {
        Err(e) if e.kind() == NotFound => return Ok(()),
        r => r?,
    };
    if !meta.is_dir() {
        return match quitar_archivo(ruta) {
            Err(e) if e.kind() != NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let mut error = None;
    for _ in 0..3 {
        error = None;
        for e in fs::read_dir(ruta).into_iter().flatten().flatten() {
            if let Err(err) = borrar(&e.path()) {
                error.get_or_insert(err);
            }
        }
        match fs::remove_dir(ruta) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == NotFound => return Ok(()),
            Err(e) if e.kind() == DirectoryNotEmpty && error.is_none() => continue,
            Err(e) => {
                error.get_or_insert(e);
                break;
            }
        }
    }
    // Si solo queda lo que la app recrea al vuelo, el contenido viejo ya se borró.
    error.map_or(Ok(()), Err)
}


fn dir_datos() -> PathBuf {
    home().join(".limpiador")
}

fn registrar(bytes: u64) {
    use std::io::Write;
    let _ = fs::create_dir_all(dir_datos());
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir_datos().join("historial.csv")) {
        let _ = writeln!(f, "{ahora},{bytes}");
    }
}

fn leer_historial() -> Vec<(u64, u64)> {
    fs::read_to_string(dir_datos().join("historial.csv"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (a, b) = l.split_once(',')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .collect()
}

fn fecha(secs: u64) -> String {
    let z = (secs / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y}-{m:02}-{d:02} {:02}:{:02}", (secs % 86400) / 3600, (secs % 3600) / 60)
}







fn formato(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / 1_048_576.0)
    }
}

/// Detecta apps instaladas, marca que categorias aplican y mide cada una.
fn analizar(estado: &Arc<Mutex<Estado>>) {
    estado.lock().unwrap().ocupado = Some("Detectando aplicaciones instaladas...".into());
    let apps = apps_instaladas();
    {
        let mut e = estado.lock().unwrap();
        e.apps = apps.len();
        for it in e.items.iter_mut() {
            it.instalado = it.req.map(|r| cumple(r, &apps)).unwrap_or(true);
        }
    }
    estado.lock().unwrap().ocupado = Some("Buscando cachés de apps...".into());
    let fijas: Vec<PathBuf> = estado.lock().unwrap().items.iter().filter_map(|i| i.carpeta()).collect();
    let caches = buscar_caches(&fijas);
    for it in estado.lock().unwrap().items.iter_mut() {
        if let Tipo::Abs(v) = &mut it.tipo {
            *v = caches.clone();
        }
    }
    let items = estado.lock().unwrap().items.clone();
    let total = items.iter().filter(|i| i.instalado && !matches!(i.tipo, Tipo::Comando { .. })).count();
    let mut hechos = 0;
    for (i, item) in items.iter().enumerate() {
        if cancelado(estado) {
            return;
        }
        if !item.instalado {
            continue;
        }
        if let Some(ps) = rutas_de(&item.tipo) {
            {
                let mut e = estado.lock().unwrap();
                e.ocupado = Some(format!("Escaneando {}...", item.nombre));
                e.progreso = Some((hechos, total));
            }
            hechos += 1;
            let (bytes, archivos) = ps
                .iter()
                .map(|p| tamano(p))
                .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let mut e = estado.lock().unwrap();
            e.items[i].tamano = Some(bytes);
            e.items[i].archivos = Some(archivos);
        }
    }
    for (i, item) in items.iter().enumerate() {
        if cancelado(estado) {
            return;
        }
        if let (true, Tipo::Comando { programa, args }) = (item.instalado, &item.tipo) {
            estado.lock().unwrap().ocupado = Some(format!("Calculando {}...", item.nombre));
            let bytes = estimar(programa, args);
            estado.lock().unwrap().items[i].tamano = bytes;
        }
    }
    let mut e = estado.lock().unwrap();
    if let Some((total, libre)) = disco() {
        e.disco_total = Some(total);
        e.libre_antes = Some(libre);
    }
}

/// Lo que liberaría un comando de limpieza, preguntándole a la herramienta sin borrar nada.
/// None si la herramienta no sabe decirlo: la UI muestra entonces "al limpiar".
fn estimar(programa: &str, args: &[&str]) -> Option<u64> {
    let bin = buscar_bin(programa)?;
    let correr = |a: &[&str]| {
        let o = cmd(&bin).args(a).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
    };
    match (programa, args.first().copied()) {
        ("docker", Some("builder")) => correr(&["system", "df", "--format", "{{.Type}}\t{{.Reclaimable}}"])?
            .lines()
            .find_map(|l| l.strip_prefix("Build Cache\t"))
            .and_then(|v| leer_tamano(v, 1000.0)),
        ("docker", Some("image")) => Some(
            correr(&["images", "-f", "dangling=true", "--format", "{{.Size}}"])?
                .lines()
                .filter_map(|v| leer_tamano(v, 1000.0))
                .sum(),
        ),
        ("brew", _) => {
            let texto = correr(&["cleanup", "-n", "--prune=all"])?;
            match texto.split("free approximately ").nth(1) {
                Some(resto) => leer_tamano(resto.split_whitespace().next()?, 1024.0),
                None => Some(0),
            }
        }
        ("xcrun", _) => {
            // Una línea por simulador: "    iPhone 8 (UDID) (Shutdown) (unavailable, ...)".
            let texto = correr(&["simctl", "list", "devices", "unavailable"])?;
            let dir = home().join("Library/Developer/CoreSimulator/Devices");
            Some(
                texto
                    .split(['(', ')'])
                    .filter(|p| p.len() == 36 && p.matches('-').count() == 4)
                    .map(|udid| tamano(&dir.join(udid)).0)
                    .sum(),
            )
        }
        _ => None,
    }
}

/// "1.031GB", "36.86kB", "456MB", "0B" a bytes.
fn leer_tamano(texto: &str, base: f64) -> Option<u64> {
    let t = texto.split_whitespace().next()?.trim();
    let corte = t.find(|c: char| c.is_ascii_alphabetic())?;
    let (num, unidad) = t.split_at(corte);
    let exp = match unidad.to_ascii_uppercase().as_str() {
        "B" => 0,
        "KB" | "K" => 1,
        "MB" | "M" => 2,
        "GB" | "G" => 3,
        "TB" | "T" => 4,
        _ => return None,
    };
    Some((num.replace(',', ".").parse::<f64>().ok()? * base.powi(exp)).round() as u64)
}

/// Descubre cachés e informes de fallos en las carpetas de datos de las apps (Electron, Chromium, Gecko...) que no tienen
/// categoría propia. Devuelve el contenido de cada carpeta de caché, no la carpeta.
fn buscar_caches(fijas: &[PathBuf]) -> Vec<PathBuf> {
    fn rec(dir: &Path, prof: u32, fijas: &[PathBuf], out: &mut Vec<PathBuf>) {
        if prof > 3 {
            return;
        }
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            // file_type no sigue enlaces simbolicos.
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let nombre = e.file_name().to_string_lossy().to_string();
            let n = nombre.to_lowercase();
            let p = e.path();
            if prof == 1 && (SALTAR.contains(&nombre.as_str()) || n.starts_with("com.apple.")) {
                continue;
            }
            if n.ends_with("cache")
                || n.ends_with("caches")
                || n.ends_with("cache.noindex")
                || n.ends_with("cachestorage")
                || n == "crashpad"
                || n == "crash reports"
            {
                if !fijas.iter().any(|f| p.starts_with(f) || f.starts_with(&p)) {
                    out.extend(fs::read_dir(&p).into_iter().flatten().flatten().map(|c| c.path()));
                }
            } else {
                rec(&p, prof + 1, fijas, out);
            }
        }
    }
    let mut out = vec![];
    for base in dirs_datos() {
        rec(&base, 1, fijas, &mut out);
    }
    out
}

fn escanear(estado: Arc<Mutex<Estado>>) {
    analizar(&estado);
    let aviso = if cancelado(&estado) {
        "Análisis cancelado".to_string()
    } else {
        format!("Análisis completo: {} recuperables", formato(seleccion_bytes(&estado.lock().unwrap())))
    };
    fin_tarea(&estado, aviso);
}

fn limpiar(estado: Arc<Mutex<Estado>>) {
    analizar(&estado);
    if cancelado(&estado) {
        fin_tarea(&estado, "Limpieza cancelada: no se borró nada".into());
        return;
    }
    let items = estado.lock().unwrap().items.clone();
    let inicial = disco().map(|d| d.1);
    if let Some(libre) = inicial {
        estado.lock().unwrap().libre_antes = Some(libre);
    }
    let mut ultimo = inicial.unwrap_or(0);
    let total = items.iter().filter(|i| i.activo && i.instalado).count();
    let mut hechos = 0;
    for (i, item) in items.iter().enumerate() {
        if !item.activo || !item.instalado {
            continue;
        }
        if cancelado(&estado) {
            break;
        }
        {
            let mut e = estado.lock().unwrap();
            e.ocupado = Some(format!("Limpiando {}...", item.nombre));
            e.progreso = Some((hechos, total));
        }
        hechos += 1;
        let antes = ultimo;
        let mut errores = vec![];
        match &item.tipo {
            Tipo::Ruta { .. } | Tipo::Abs(_) => {
                for p in rutas_de(&item.tipo).unwrap_or_default() {
                    if let Err(err) = borrar(&p) {
                        errores.push(format!("{}: {err}", p.display()));
                    }
                }
            }
            Tipo::Comando { programa, args } => {
                let ruta = buscar_bin(programa).unwrap_or_else(|| PathBuf::from(programa));
                match cmd(ruta).args(*args).output() {
                    Ok(o) if !o.status.success() => {
                        errores.push(format!("{programa}: {}", String::from_utf8_lossy(&o.stderr).trim()));
                    }
                    Err(err) => errores.push(format!("{programa}: {err}")),
                    Ok(_) => {}
                }
            }
        }
        let fallo = !errores.is_empty();
        let despues = disco().map(|d| d.1).unwrap_or(0);
        ultimo = despues;
        let liberado = match item.tipo {
            Tipo::Ruta { .. } | Tipo::Abs(_) => item.tamano.unwrap_or(0).max(despues.saturating_sub(antes)),
            // Docker libera dentro de su disco virtual: el disco del sistema no lo nota enseguida.
            Tipo::Comando { .. } if fallo => despues.saturating_sub(antes),
            Tipo::Comando { .. } => item.tamano.unwrap_or(0).max(despues.saturating_sub(antes)),
        };
        let mut e = estado.lock().unwrap();
        e.items[i].liberado = Some(liberado);
        e.items[i].tamano = match item.tipo {
            Tipo::Comando { .. } if fallo => e.items[i].tamano,
            Tipo::Comando { .. } => e.items[i].tamano.map(|_| 0),
            _ => Some(0),
        };
        if !matches!(item.tipo, Tipo::Comando { .. }) {
            e.items[i].archivos = Some(0);
        }
        e.errores.extend(errores);
    }
    let mut e = estado.lock().unwrap();
    e.libre_despues = disco().map(|d| d.1);
    let total: u64 = e.items.iter().filter_map(|i| i.liberado).sum();
    registrar(total);
    let mensaje = if e.cancelar {
        format!("Limpieza detenida: {} liberados", formato(total))
    } else {
        format!("Limpieza completa: {} liberados", formato(total))
    };
    drop(e);
    notificar(&mensaje);
    fin_tarea(&estado, mensaje);
}


fn leer_log() -> Vec<String> {
    let texto = fs::read_to_string(dir_datos().join("auto.log")).unwrap_or_default();
    let lineas: Vec<String> = texto.lines().map(String::from).collect();
    lineas[lineas.len().saturating_sub(12)..].to_vec()
}

/// Línea del registro de la limpieza automática. En Windows la app no tiene consola
/// y el Programador de tareas no guarda la salida, así que se escribe a `auto.log`.
fn log_auto(texto: &str) {
    if cfg!(windows) {
        use std::io::Write;
        let _ = fs::create_dir_all(dir_datos());
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(dir_datos().join("auto.log")) {
            let _ = writeln!(f, "{texto}");
        }
    } else {
        println!("{texto}");
    }
}

fn main() -> eframe::Result {
    match std::env::args().nth(1).as_deref() {
        Some("--auto") => {
            let mut items = items_iniciales();
            cargar_seleccion(&mut items);
            let estado = Arc::new(Mutex::new(Estado { items, ..Default::default() }));
            limpiar(estado.clone());
            let e = estado.lock().unwrap();
            let total: u64 = e.items.iter().filter_map(|i| i.liberado).sum();
            log_auto(&format!("{} liberado: {}", fecha(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)), formato(total)));
            for err in &e.errores {
                log_auto(&format!("error: {err}"));
            }
            if !e.errores.is_empty() {
                std::process::exit(1);
            }
            return Ok(());
        }
        Some("--programar") => {
            match programar() {
                Ok(()) => println!("Limpieza semanal activada (domingos 10:00)"),
                Err(e) => eprintln!("error: {e}"),
            }
            return Ok(());
        }
        Some("--desprogramar") => {
            match desprogramar() {
                Ok(()) => println!("Limpieza semanal desactivada"),
                Err(e) => eprintln!("error: {e}"),
            }
            return Ok(());
        }
        _ => {}
    }
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 760.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Limpiador",
        opciones,
        Box::new(|cc| {
            ui::tema(&cc.egui_ctx);
            Ok(Box::new(ui::App::nuevo()))
        }),
    )
}
