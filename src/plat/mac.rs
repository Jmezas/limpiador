//! macOS: launchd, osascript, XProtect + YARA.

use super::*;

pub const SO: &str = "macOS";
pub const CTRL: &str = "Cmd";
pub const DIALOGO_ADMIN: &str = "macOS";
pub const PROGRAMADOR: &str = "launchd";
pub const MOTOR_DESC: &str = "las firmas de malware de Apple (XProtect)";
pub const AYUDA_MOTOR: &str = "Instálalo con: brew install yara";
/// Carpetas de Application Support que no se exploran en busca de cachés.
pub const SALTAR: [&str; 6] = ["Steam", "MobileSync", "AddressBook", "CloudDocs", "Knowledge", "iCloud"];

const XPROTECT: &str = "/Library/Apple/System/Library/CoreServices/XProtect.bundle";

pub fn dirs_datos() -> Vec<PathBuf> {
    vec![home().join("Library/Application Support")]
}

pub fn items_so() -> Vec<Item> {
    vec![
        r("Caché de apps (Library/Caches)", "Library/Caches", true, true),
        r("Registros (Library/Logs)", "Library/Logs", true, true),
        r("Caché genérica (~/.cache)", ".cache", true, true),
        r("npm cache", ".npm/_cacache", false, true).en(Grupo::Desarrollo),
        r("npx cache", ".npm/_npx", false, true).en(Grupo::Desarrollo),
        r("npm logs", ".npm/_logs", true, true).en(Grupo::Desarrollo),
        r("Dart/Flutter pub cache", ".pub-cache", true, false).con(Req::Bin("dart")).en(Grupo::Desarrollo),
        r("Xcode DerivedData", "Library/Developer/Xcode/DerivedData", true, true).con(Req::App("Xcode.app")).en(Grupo::Desarrollo),
        r("Xcode iOS DeviceSupport", "Library/Developer/Xcode/iOS DeviceSupport", true, true).con(Req::App("Xcode.app")).en(Grupo::Desarrollo),
        r("Caché del simulador", "Library/Developer/CoreSimulator/Caches", true, true).con(Req::App("Xcode.app")).en(Grupo::Desarrollo),
        r("Chrome cache", "Library/Application Support/Google/Chrome/Default/Cache", true, true).con(Req::App("Google Chrome.app")).en(Grupo::Apps),
        r("Chrome code cache", "Library/Application Support/Google/Chrome/Default/Code Cache", true, true).con(Req::App("Google Chrome.app")).en(Grupo::Apps),
        r("Brave cache", "Library/Application Support/BraveSoftware/Brave-Browser/Default/Cache", true, true).con(Req::App("Brave Browser.app")).en(Grupo::Apps),
        r("Edge cache", "Library/Application Support/Microsoft Edge/Default/Cache", true, true).con(Req::App("Microsoft Edge.app")).en(Grupo::Apps),
        r("Spotify cache", "Library/Application Support/Spotify/PersistentCache", true, true).con(Req::App("Spotify.app")).en(Grupo::Apps),
        r("Papelera", ".Trash", true, false).en(Grupo::Usuario),
        c("Simuladores no disponibles", "xcrun", &["simctl", "delete", "unavailable"]).con(Req::App("Xcode.app")),
    ]
}

pub fn ejecutar_comando(t: &Tarea) -> std::io::Result<std::process::Output> {
    if t.admin {
        let script = format!("do shell script \"{}\" with administrator privileges", t.comando);
        cmd("osascript").args(["-e", &script]).output()
    } else {
        cmd("sh").args(["-c", t.comando]).output()
    }
}

// ---------- protección ----------

pub fn estado_sistema() -> Vec<(&'static str, bool, String)> {
    let sip = salida("csrutil", &["status"]).contains("enabled.");
    let gk = salida("spctl", &["--status"]).contains("assessments enabled");
    let fw = salida("/usr/libexec/ApplicationFirewall/socketfilterfw", &["--getglobalstate"]).contains("enabled");
    let fv = salida("fdesetup", &["status"]).contains("FileVault is On");
    let xp = plutil(&Path::new(XPROTECT).join("Contents/Info.plist"), "CFBundleShortVersionString");
    let si_no = |ok: bool, si: &str, no: &str| if ok { si.to_string() } else { no.to_string() };
    vec![
        ("XProtect", xp.is_some(), xp.map(|v| format!("Firmas de Apple, versión {v}")).unwrap_or("No encontrado".into())),
        ("Gatekeeper", gk, si_no(gk, "Solo abre apps firmadas o de la App Store", "Desactivado. Actívalo con: sudo spctl --master-enable")),
        ("Protección de integridad (SIP)", sip, si_no(sip, "Activa", "Desactivada. Se activa desde el modo de recuperación")),
        ("Firewall", fw, si_no(fw, "Activo", "Desactivado. Ajustes del Sistema > Red > Firewall")),
        ("FileVault", fv, si_no(fv, "Disco cifrado", "Desactivado. Ajustes del Sistema > Privacidad y seguridad")),
    ]
}

pub fn firmado(ruta: &str) -> Option<bool> {
    Some(cmd("codesign").args(["-v", ruta]).output().map(|o| o.status.success()).unwrap_or(false))
}

pub fn bases_navegadores() -> Vec<(&'static str, PathBuf)> {
    let b = home().join("Library/Application Support");
    [
        ("Chrome", "Google/Chrome"),
        ("Brave", "BraveSoftware/Brave-Browser"),
        ("Edge", "Microsoft Edge"),
        ("Vivaldi", "Vivaldi"),
        ("Arc", "Arc/User Data"),
        ("Chromium", "Chromium"),
    ]
    .into_iter()
    .map(|(n, d)| (n, b.join(d)))
    .collect()
}

/// Nombres de los perfiles de configuración instalados.
pub fn perfiles_config() -> Vec<String> {
    let o = salida("profiles", &["list"]);
    if o.trim().is_empty() || o.contains("There are no configuration profiles") {
        return vec![];
    }
    let nombres: Vec<String> = o
        .lines()
        .filter_map(|l| l.split_once("attribute: name:").map(|(_, n)| n.trim().to_string()))
        .collect();
    if nombres.is_empty() {
        vec!["(sin nombre)".to_string()]
    } else {
        nombres
    }
}

fn yara_bin() -> Option<PathBuf> {
    ["/opt/homebrew/bin/yara", "/usr/local/bin/yara"].iter().map(PathBuf::from).find(|p| p.exists())
}

pub fn motor() -> bool {
    yara_bin().is_some()
}

pub fn carpetas_riesgo() -> Vec<PathBuf> {
    let h = home();
    vec![
        h.join("Downloads"),
        PathBuf::from("/Applications"),
        h.join("Applications"),
        PathBuf::from("/Users/Shared"),
        PathBuf::from("/private/tmp"),
        h.join("Library/Application Support"),
    ]
}

/// Pasa las reglas YARA de XProtect por `objetivo`. None si se canceló; si no, (coincidencias, error).
pub fn buscar_malware(estado: &Arc<Mutex<Estado>>, objetivo: &Path) -> Option<Malware> {
    let Some(bin) = yara_bin() else {
        return Some((vec![], Some("yara no está instalado".into())));
    };
    let reglas = Path::new(XPROTECT).join("Contents/Resources/XProtect.yara");
    let mut c = cmd(bin);
    c.args(["-r", "-w", "-p", "6", "-z", "50000000"]).arg(reglas).arg(objetivo);
    let (_, texto, _) = ejecutar_cancelable(estado, c)?;
    Some((
        texto
            .lines()
            .filter_map(|l| l.split_once(' ').map(|(r, p)| (r.to_string(), PathBuf::from(p))))
            .collect(),
        None,
    ))
}

pub fn tareas_iniciales() -> Vec<Tarea> {
    let t = |nombre, detalle, admin, comando| Tarea { nombre, detalle, admin, comando, resultado: None };
    vec![
        t(
            "Vaciar caché DNS",
            "Soluciona sitios que no cargan o apuntan a una dirección vieja.",
            true,
            "dscacheutil -flushcache; killall -HUP mDNSResponder",
        ),
        t(
            "Liberar RAM",
            "Libera la memoria inactiva. La caché de archivos se rellena sola al usar el Mac.",
            true,
            "purge",
        ),
        t(
            "Reindexar Spotlight",
            "Reconstruye el índice de búsqueda. Spotlight irá lento un rato mientras termina.",
            true,
            "mdutil -E /",
        ),
        t(
            "Reparar el menú Abrir con",
            "Reconstruye la base de Launch Services: apps duplicadas o que no abren el archivo correcto.",
            false,
            "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -kill -r -domain local -domain system -domain user",
        ),
    ]
}

fn plutil(ruta: &Path, clave: &str) -> Option<String> {
    let o = cmd("plutil").args(["-extract", clave, "raw", "-o", "-"]).arg(ruta).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn deshabilitados() -> HashSet<String> {
    let dominio = format!("gui/{}", uid());
    let texto = cmd("launchctl")
        .args(["print-disabled", &dominio])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    texto
        .lines()
        .filter(|l| l.contains("=> disabled") || l.contains("=> true"))
        .filter_map(|l| l.split('"').nth(1).map(String::from))
        .collect()
}

pub fn listar_agentes() -> Vec<Agente> {
    let off = deshabilitados();
    let dirs = [
        (home().join("Library/LaunchAgents"), true),
        (PathBuf::from("/Library/LaunchAgents"), false),
        (PathBuf::from("/Library/LaunchDaemons"), false),
    ];
    let mut out = vec![];
    for (dir, usuario) in dirs {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let ruta = e.path();
            if ruta.extension().and_then(|x| x.to_str()) != Some("plist") {
                continue;
            }
            let stem = ruta.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let etiqueta = plutil(&ruta, "Label").unwrap_or(stem);
            if etiqueta == "com.limpiador.auto" {
                continue;
            }
            let programa = plutil(&ruta, "Program").or_else(|| plutil(&ruta, "ProgramArguments.0")).unwrap_or_default();
            let activo = !off.contains(&etiqueta);
            let argumento = plutil(&ruta, "ProgramArguments.1").unwrap_or_default();
            out.push(Agente { etiqueta, ruta, programa, argumento, activo, usuario });
        }
    }
    out.sort_by(|a, b| b.usuario.cmp(&a.usuario).then(a.etiqueta.to_lowercase().cmp(&b.etiqueta.to_lowercase())));
    out
}

/// Activa o desactiva un agente de usuario. Reversible: no borra el plist.
pub fn alternar_agente(a: &Agente, activar: bool) -> Result<(), String> {
    let dominio = format!("gui/{}", uid());
    let servicio = format!("{dominio}/{}", a.etiqueta);
    let lc = |args: &[&str]| cmd("launchctl").args(args).output().map_err(|e| e.to_string());
    if activar {
        let o = lc(&["enable", &servicio])?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        // Puede fallar si ya estaba cargado; no es un error para el usuario.
        let _ = lc(&["bootstrap", &dominio, &a.ruta.to_string_lossy()]);
        Ok(())
    } else {
        let _ = lc(&["bootout", &servicio]);
        let o = lc(&["disable", &servicio])?;
        if o.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    }
}

pub fn notificar(texto: &str) {
    let script = format!("display notification \"{}\" with title \"Limpiador\"", texto.replace('"', "'"));
    let _ = cmd("osascript").args(["-e", &script]).spawn();
}

/// Apps (de las categorias seleccionadas) que estan abiertas ahora mismo.
pub fn apps_abiertas(items: &[Item]) -> Vec<String> {
    let procesos = cmd("ps")
        .args(["-axo", "comm="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let mut abiertas: Vec<String> = items
        .iter()
        .filter(|i| i.instalado && i.activo)
        .filter_map(|i| match i.req {
            Some(Req::App(app)) if procesos.contains(&format!("/{app}/")) => Some(app.trim_end_matches(".app").to_string()),
            _ => None,
        })
        .collect();
    abiertas.dedup();
    abiertas
}

pub fn apps_instaladas() -> HashSet<String> {
    let mut apps = HashSet::new();
    let mut pendientes = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        home().join("Applications"),
    ];
    while let Some(dir) = pendientes.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let nombre = e.file_name().to_string_lossy().to_string();
            if nombre.ends_with(".app") {
                apps.insert(nombre);
            } else if dir.parent().map(|p| p == Path::new("/") || p == home()).unwrap_or(false) && e.path().is_dir() {
                pendientes.push(e.path());
            }
        }
    }
    apps
}

/// (total, libre) en bytes del volumen de datos.
pub fn disco() -> Option<(u64, u64)> {
    let out = cmd("df").args(["-k", "/System/Volumes/Data"]).output().ok()?;
    let texto = String::from_utf8_lossy(&out.stdout);
    let campos: Vec<&str> = texto.lines().nth(1)?.split_whitespace().collect();
    let total = campos.get(1)?.parse::<u64>().ok()? * 1024;
    let libre = campos.get(3)?.parse::<u64>().ok()? * 1024;
    Some((total, libre))
}

fn plist_ruta() -> PathBuf {
    home().join("Library/LaunchAgents/com.limpiador.auto.plist")
}

fn uid() -> String {
    cmd("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn programada() -> bool {
    plist_ruta().exists()
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn programar() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let log = dir_datos().join("auto.log");
    fs::create_dir_all(dir_datos()).map_err(|e| e.to_string())?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.limpiador.auto</string>
<key>ProgramArguments</key><array><string>{}</string><string>--auto</string></array>
<key>EnvironmentVariables</key><dict><key>PATH</key><string>/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin</string></dict>
<key>StartCalendarInterval</key><dict><key>Weekday</key><integer>0</integer><key>Hour</key><integer>10</integer><key>Minute</key><integer>0</integer></dict>
<key>StandardOutPath</key><string>{}</string>
<key>StandardErrorPath</key><string>{}</string>
</dict></plist>
"#,
        xml(&exe.display().to_string()),
        xml(&log.display().to_string()),
        xml(&log.display().to_string())
    );
    fs::write(plist_ruta(), plist).map_err(|e| e.to_string())?;
    let dominio = format!("gui/{}", uid());
    let _ = cmd("launchctl").args(["bootout", &dominio, &plist_ruta().to_string_lossy()]).output();
    let out = cmd("launchctl")
        .args(["bootstrap", &dominio, &plist_ruta().to_string_lossy()])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

pub fn desprogramar() -> Result<(), String> {
    let dominio = format!("gui/{}", uid());
    let _ = cmd("launchctl").args(["bootout", &dominio, &plist_ruta().to_string_lossy()]).output();
    fs::remove_file(plist_ruta()).map_err(|e| e.to_string())
}

pub fn mostrar_en_finder(ruta: &Path) {
    let mut cmd = cmd("open");
    if !ruta.is_dir() {
        cmd.arg("-R");
    }
    let _ = cmd.arg(ruta).spawn();
}

// ---------- desinstalador ----------

use crate::desinstalar::AppInstalada;
use crate::proteccion::json_str;

pub fn listar_apps() -> Vec<AppInstalada> {
    let mut bundles = vec![];
    let mut pendientes = vec![PathBuf::from("/Applications"), home().join("Applications")];
    while let Some(dir) = pendientes.pop() {
        let raiz = dir == Path::new("/Applications") || dir == home().join("Applications");
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("app") {
                bundles.push(p);
            } else if raiz && e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                pendientes.push(p);
            }
        }
    }
    bundles
        .into_iter()
        .filter_map(|b| {
            let o = cmd("plutil").args(["-convert", "json", "-o", "-"]).arg(b.join("Contents/Info.plist")).output().ok()?;
            let id = json_str(&String::from_utf8_lossy(&o.stdout), "CFBundleIdentifier")?;
            // Safari está protegida por el sistema.
            if id == "com.apple.Safari" {
                return None;
            }
            Some(AppInstalada {
                nombre: b.file_stem()?.to_string_lossy().to_string(),
                id,
                gestor: "app",
                ruta: Some(b),
                ..Default::default()
            })
        })
        .collect()
}

/// Carpetas de ~/Library donde las apps guardan datos con su bundle id.
const DIRS_ID: [&str; 11] = [
    "Application Support",
    "Caches",
    "Containers",
    "Application Scripts",
    "HTTPStorages",
    "WebKit",
    "Saved Application State",
    "Preferences",
    "Preferences/ByHost",
    "Cookies",
    "LaunchAgents",
];

pub fn restos_de(a: &AppInstalada) -> Vec<PathBuf> {
    let lib = home().join("Library");
    let id = a.id.to_lowercase();
    let nombre = a.nombre.to_lowercase();
    if id.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    for dir in DIRS_ID.iter().chain(["Logs", "Group Containers"].iter()) {
        for e in fs::read_dir(lib.join(dir)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let por_id = n == id || n.starts_with(&format!("{id}."));
            let por_nombre = nombre.len() >= 3 && n == nombre && ["Application Support", "Caches", "Logs"].contains(dir);
            let grupo = *dir == "Group Containers" && n.ends_with(&format!(".{id}"));
            if por_id || por_nombre || grupo {
                v.push(e.path());
            }
        }
    }
    v
}

/// Bundle ids de todas las apps que Spotlight conoce (también fuera de /Applications).
fn ids_spotlight() -> HashSet<String> {
    salida("mdfind", &["-attr", "kMDItemCFBundleIdentifier", "kMDItemContentType == 'com.apple.application-bundle'"])
        .lines()
        .filter_map(|l| l.split_once("kMDItemCFBundleIdentifier = ").map(|(_, id)| id.trim().to_lowercase()))
        .filter(|id| id != "(null)")
        .collect()
}

fn parece_id(n: &str) -> bool {
    n.matches('.').count() >= 2 && n.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
}

/// Datos con forma de bundle id cuya app (ni otra del mismo fabricante) ya no está en el Mac.
/// Solo carpetas donde eso es fiable.
pub fn huerfanos(apps: &[AppInstalada]) -> Vec<PathBuf> {
    let mut ids: HashSet<String> = ids_spotlight();
    ids.extend(apps.iter().map(|a| a.id.to_lowercase()));
    let lib = home().join("Library");
    let mut v = vec![];
    for dir in ["Containers", "Application Scripts", "Caches", "HTTPStorages", "WebKit", "Saved Application State"] {
        for e in fs::read_dir(lib.join(dir)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            let mut clave = n.trim_end_matches(".savedstate").trim_end_matches(".binarycookies").to_string();
            // Prefijo de equipo de desarrollador (UBF8T346G9.com.microsoft...).
            if let Some((equipo, resto)) = clave.split_once('.') {
                if equipo.len() == 10 && equipo.chars().all(|c| c.is_ascii_alphanumeric()) && parece_id(resto) {
                    clave = resto.to_string();
                }
            }
            if !parece_id(&clave)
                || clave.contains("com.apple.")
                || clave.starts_with("group.")
                || clave.starts_with("groups.")
                || clave.starts_with("com.limpiador")
            {
                continue;
            }
            // Si hay una app instalada del mismo fabricante, puede ser un ayudante suyo: no se toca.
            let fabricante = |x: &str| x.split('.').take(2).collect::<Vec<_>>().join(".");
            let conocida = ids.iter().any(|id| clave == *id || fabricante(id) == fabricante(&clave));
            if !conocida {
                v.push(e.path());
            }
        }
    }
    v
}

pub fn quitar_app(a: &AppInstalada) -> Result<(), String> {
    match &a.ruta {
        Some(r) => a_papelera(std::slice::from_ref(r)),
        None => Err("no se encontró la app".into()),
    }
}

pub fn sigue_instalada(a: &AppInstalada) -> bool {
    a.ruta.as_ref().is_some_and(|r| r.exists())
}

pub fn app_abierta(a: &AppInstalada) -> bool {
    let Some(r) = &a.ruta else { return false };
    salida("ps", &["-axo", "comm="]).contains(&format!("{}/Contents/MacOS/", r.display()))
}

/// Mueve rutas a la Papelera. Primero sin permisos especiales; lo que falle (apps de
/// administrador) se pide a Finder, que muestra el diálogo de contraseña si hace falta.
pub fn a_papelera(rutas: &[PathBuf]) -> Result<(), String> {
    let agentes = home().join("Library/LaunchAgents");
    for r in rutas.iter().filter(|r| r.starts_with(&agentes)) {
        let _ = cmd("launchctl").args(["bootout", &format!("gui/{}", uid())]).arg(r).output();
    }
    let jxa = "function run(argv){ObjC.import('Foundation');var fm=$.NSFileManager.defaultManager;var malos=[];argv.forEach(function(p){if(!fm.trashItemAtURLResultingItemURLError($.NSURL.fileURLWithPath(p),null,null))malos.push(p);});return malos.join('\\n');}";
    let o = cmd("osascript").args(["-l", "JavaScript", "-e", jxa]).args(rutas).output().map_err(|e| e.to_string())?;
    let pendientes: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(String::from).collect();
    if pendientes.is_empty() {
        return Ok(());
    }
    let finder = [
        "on run argv",
        "set l to {}",
        "repeat with p in argv",
        "set end of l to (POSIX file (p as text)) as alias",
        "end repeat",
        "tell application \"Finder\" to delete l",
        "end run",
    ];
    let mut c = cmd("osascript");
    for linea in finder {
        c.args(["-e", linea]);
    }
    let o = c.args(&pendientes).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(format!("no se pudo mover a la Papelera: {}", String::from_utf8_lossy(&o.stderr).trim()))
    }
}
