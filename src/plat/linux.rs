//! Linux: systemd (usuario), autostart XDG, polkit, ClamAV.

use super::*;

pub const SO: &str = "Linux";
pub const CTRL: &str = "Ctrl";
pub const DIALOGO_ADMIN: &str = "permisos del sistema (polkit)";
pub const PROGRAMADOR: &str = "systemd";
pub const MOTOR_DESC: &str = "ClamAV";
pub const AYUDA_MOTOR: &str = "Instala ClamAV (por ejemplo: sudo apt install clamav) y actualiza sus firmas con: sudo freshclam";
/// Carpetas de datos que no se exploran en busca de cachés.
pub const SALTAR: [&str; 1] = ["Steam"];

pub fn dirs_datos() -> Vec<PathBuf> {
    vec![home().join(".config")]
}

pub fn items_so() -> Vec<Item> {
    vec![
        r("Caché genérica (~/.cache)", ".cache", true, true),
        r("npm cache", ".npm/_cacache", false, true).en(Grupo::Desarrollo),
        r("npx cache", ".npm/_npx", false, true).en(Grupo::Desarrollo),
        r("npm logs", ".npm/_logs", true, true).en(Grupo::Desarrollo),
        r("Dart/Flutter pub cache", ".pub-cache", true, false).con(Req::Bin("dart")).en(Grupo::Desarrollo),
        r("Papelera", ".local/share/Trash/files", true, false).en(Grupo::Usuario),
        r("Papelera (información)", ".local/share/Trash/info", true, false).en(Grupo::Usuario),
    ]
}

pub fn tareas_iniciales() -> Vec<Tarea> {
    let t = |nombre, detalle, admin, comando| Tarea { nombre, detalle, admin, comando, resultado: None };
    vec![
        t(
            "Vaciar caché DNS",
            "Soluciona sitios que no cargan o apuntan a una dirección vieja.",
            true,
            "resolvectl flush-caches || systemd-resolve --flush-caches || nscd -i hosts",
        ),
        t(
            "Liberar RAM",
            "Libera la memoria inactiva. La caché de archivos se rellena sola al usar el equipo.",
            true,
            "sync; echo 3 > /proc/sys/vm/drop_caches",
        ),
        t(
            "Reducir registros del sistema",
            "Conserva solo los últimos 7 días del diario de systemd.",
            true,
            "journalctl --vacuum-time=7d",
        ),
        t(
            "Limpiar caché de paquetes",
            "Borra los paquetes descargados por apt, dnf, pacman o zypper. Se descargan de nuevo si hacen falta.",
            true,
            "if command -v apt-get >/dev/null; then apt-get clean; elif command -v dnf >/dev/null; then dnf clean all; elif command -v pacman >/dev/null; then pacman -Scc --noconfirm; elif command -v zypper >/dev/null; then zypper clean --all; else echo 'No se encontró un gestor de paquetes' >&2; exit 1; fi",
        ),
    ]
}

pub fn ejecutar_comando(t: &Tarea) -> std::io::Result<std::process::Output> {
    if t.admin {
        cmd("pkexec").args(["sh", "-c", t.comando]).output()
    } else {
        cmd("sh").args(["-c", t.comando]).output()
    }
}

pub fn notificar(texto: &str) {
    let _ = cmd("notify-send").args(["Limpiador", texto]).spawn();
}

pub fn apps_instaladas() -> HashSet<String> {
    let dirs = [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/snapd/desktop/applications"),
        home().join(".local/share/applications"),
        home().join(".local/share/flatpak/exports/share/applications"),
    ];
    dirs.iter()
        .flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".desktop"))
        .collect()
}

pub fn apps_abiertas(items: &[Item]) -> Vec<String> {
    let procesos: Vec<String> = salida("ps", &["-eo", "comm="]).lines().map(String::from).collect();
    abiertas_por_carpeta(items, &procesos)
}

/// (total, libre) en bytes del volumen que contiene el home.
pub fn disco() -> Option<(u64, u64)> {
    let out = cmd("df").args(["-kP"]).arg(home()).output().ok()?;
    parsear_df(&String::from_utf8_lossy(&out.stdout))
}

fn parsear_df(texto: &str) -> Option<(u64, u64)> {
    let campos: Vec<&str> = texto.lines().nth(1)?.split_whitespace().collect();
    let total = campos.get(1)?.parse::<u64>().ok()? * 1024;
    let libre = campos.get(3)?.parse::<u64>().ok()? * 1024;
    Some((total, libre))
}

pub fn mostrar_en_finder(ruta: &Path) {
    let dir = if ruta.is_dir() { ruta } else { ruta.parent().unwrap_or(ruta) };
    let _ = cmd("xdg-open").arg(dir).spawn();
}

// ---------- programación semanal (systemd de usuario) ----------

fn dir_systemd() -> PathBuf {
    home().join(".config/systemd/user")
}

pub fn programada() -> bool {
    dir_systemd().join("limpiador.timer").exists()
}

pub fn programar() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let log = dir_datos().join("auto.log");
    fs::create_dir_all(dir_datos()).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir_systemd()).map_err(|e| e.to_string())?;
    let servicio = format!(
        "[Unit]\nDescription=Limpiador (limpieza semanal)\n\n[Service]\nType=oneshot\nEnvironment=PATH=%h/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/home/linuxbrew/.linuxbrew/bin\nExecStart=\"{}\" --auto\nStandardOutput=append:{}\nStandardError=append:{}\n",
        exe.display(),
        log.display(),
        log.display()
    );
    let timer = "[Unit]\nDescription=Limpiador semanal\n\n[Timer]\nOnCalendar=Sun *-*-* 10:00:00\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n";
    fs::write(dir_systemd().join("limpiador.service"), servicio).map_err(|e| e.to_string())?;
    fs::write(dir_systemd().join("limpiador.timer"), timer).map_err(|e| e.to_string())?;
    let _ = cmd("systemctl").args(["--user", "daemon-reload"]).output();
    let o = cmd("systemctl")
        .args(["--user", "enable", "--now", "limpiador.timer"])
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

pub fn desprogramar() -> Result<(), String> {
    let _ = cmd("systemctl").args(["--user", "disable", "--now", "limpiador.timer"]).output();
    let _ = fs::remove_file(dir_systemd().join("limpiador.service"));
    fs::remove_file(dir_systemd().join("limpiador.timer")).map_err(|e| e.to_string())?;
    let _ = cmd("systemctl").args(["--user", "daemon-reload"]).output();
    Ok(())
}

// ---------- programas de inicio (autostart XDG) ----------

fn leer_desktop(ruta: &Path, usuario: bool) -> Option<Agente> {
    let t = fs::read_to_string(ruta).ok()?;
    let (mut nombre, mut exec, mut oculto, mut dentro) = (None, String::new(), false, false);
    for l in t.lines().map(str::trim) {
        if l.starts_with('[') {
            dentro = l == "[Desktop Entry]";
        } else if !dentro {
        } else if let Some(v) = l.strip_prefix("Name=") {
            nombre.get_or_insert(v.to_string());
        } else if let Some(v) = l.strip_prefix("Exec=") {
            exec = v.to_string();
        } else if l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false" {
            oculto = true;
        }
    }
    let mut partes = exec.split_whitespace().map(|p| p.trim_matches('"'));
    let primero = partes.next().unwrap_or_default();
    let programa = if primero.contains('/') {
        primero.to_string()
    } else {
        buscar_bin(primero).map(|p| p.display().to_string()).unwrap_or(primero.to_string())
    };
    let etiqueta = nombre.unwrap_or_else(|| ruta.file_stem().unwrap_or_default().to_string_lossy().to_string());
    Some(Agente { etiqueta, ruta: ruta.to_path_buf(), programa, argumento: partes.next().unwrap_or_default().to_string(), activo: !oculto, usuario })
}

pub fn listar_agentes() -> Vec<Agente> {
    let dirs = [(home().join(".config/autostart"), true), (PathBuf::from("/etc/xdg/autostart"), false)];
    let mut out = vec![];
    for (dir, usuario) in dirs {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let ruta = e.path();
            if ruta.extension().and_then(|x| x.to_str()) == Some("desktop") {
                out.extend(leer_desktop(&ruta, usuario));
            }
        }
    }
    out.sort_by(|a, b| b.usuario.cmp(&a.usuario).then(a.etiqueta.to_lowercase().cmp(&b.etiqueta.to_lowercase())));
    out
}

/// Activa o desactiva un programa de inicio de usuario. Reversible: el archivo no se borra.
pub fn alternar_agente(a: &Agente, activar: bool) -> Result<(), String> {
    let t = fs::read_to_string(&a.ruta).map_err(|e| e.to_string())?;
    let mut out: Vec<String> = vec![];
    for l in t.lines() {
        let s = l.trim();
        if s.starts_with("Hidden=") || s.starts_with("X-GNOME-Autostart-enabled=") {
            continue;
        }
        out.push(l.to_string());
        if !activar && s == "[Desktop Entry]" {
            out.push("Hidden=true".into());
            out.push("X-GNOME-Autostart-enabled=false".into());
        }
    }
    fs::write(&a.ruta, out.join("\n") + "\n").map_err(|e| e.to_string())
}

// ---------- protección ----------

fn activo(servicio: &str) -> bool {
    salida("systemctl", &["is-active", servicio]).trim() == "active"
}

pub fn estado_sistema() -> Vec<(&'static str, bool, String)> {
    let fw = ["ufw", "firewalld", "nftables"].iter().any(|s| activo(s));
    let apparmor = fs::read_to_string("/sys/module/apparmor/parameters/enabled").map(|t| t.trim() == "Y").unwrap_or(false);
    let selinux = salida("getenforce", &[]).trim() == "Enforcing";
    let cifrado = salida("lsblk", &["-no", "TYPE"]).lines().any(|l| l.trim() == "crypt");
    let clam = salida("clamscan", &["--version"]);
    let clam = clam.lines().next().unwrap_or_default().to_string();
    let si_no = |ok: bool, si: &str, no: &str| if ok { si.to_string() } else { no.to_string() };
    vec![
        ("Firewall", fw, si_no(fw, "Activo (ufw, firewalld o nftables)", "No se detecta ninguno activo. Por ejemplo: sudo ufw enable")),
        (
            "Control de acceso",
            apparmor || selinux,
            si_no(apparmor || selinux, if selinux { "SELinux activo" } else { "AppArmor activo" }, "Ni AppArmor ni SELinux activos"),
        ),
        ("Cifrado de disco", cifrado, si_no(cifrado, "Hay volúmenes cifrados (LUKS)", "Sin volúmenes cifrados. Se elige al instalar el sistema")),
        ("Antivirus", clam.starts_with("ClamAV"), if clam.starts_with("ClamAV") { clam } else { "ClamAV no instalado".into() }),
    ]
}

/// Linux no firma los programas: no hay comprobación posible.
pub fn firmado(_ruta: &str) -> Option<bool> {
    None
}

pub fn bases_navegadores() -> Vec<(&'static str, PathBuf)> {
    let b = home().join(".config");
    [
        ("Chrome", "google-chrome"),
        ("Brave", "BraveSoftware/Brave-Browser"),
        ("Edge", "microsoft-edge"),
        ("Vivaldi", "vivaldi"),
        ("Chromium", "chromium"),
    ]
    .into_iter()
    .map(|(n, d)| (n, b.join(d)))
    .collect()
}

/// Linux no tiene perfiles de configuración.
pub fn perfiles_config() -> Vec<String> {
    vec![]
}

pub fn motor() -> bool {
    bin_existe("clamscan")
}

pub fn carpetas_riesgo() -> Vec<PathBuf> {
    let h = home();
    vec![
        h.join("Downloads"),
        h.join("Desktop"),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/tmp"),
        h.join(".local/bin"),
        h.join(".config/autostart"),
    ]
}

/// Busca malware con ClamAV en `objetivo`. None si se canceló; si no, (coincidencias, error).
pub fn buscar_malware(estado: &Arc<Mutex<Estado>>, objetivo: &Path) -> Option<Malware> {
    let mut c = cmd("clamscan");
    c.args(["-r", "-i", "--no-summary", "--max-filesize=50M"]).arg(objetivo);
    let (codigo, texto, err) = ejecutar_cancelable(estado, c)?;
    let hallazgos = parsear_clamscan(&texto);
    // Código 1 = amenazas encontradas; 2 = error (por ejemplo, sin base de firmas).
    let error = (codigo != Some(0) && codigo != Some(1)).then(|| {
        let e = if err.trim().is_empty() { texto.trim() } else { err.trim() };
        format!("ClamAV: {}", e.lines().next().unwrap_or("no se pudo ejecutar"))
    });
    Some((hallazgos, error))
}

fn parsear_clamscan(texto: &str) -> Vec<(String, PathBuf)> {
    texto
        .lines()
        .filter_map(|l| {
            let l = l.strip_suffix(" FOUND")?;
            let (ruta, firma) = l.rsplit_once(": ")?;
            Some((firma.to_string(), PathBuf::from(ruta)))
        })
        .collect()
}

// ---------- desinstalador ----------

use crate::desinstalar::AppInstalada;

/// (Name, Exec, NoDisplay) de un archivo .desktop de tipo aplicación.
fn datos_desktop(ruta: &Path) -> Option<(String, String)> {
    let t = fs::read_to_string(ruta).ok()?;
    let (mut nombre, mut exec, mut dentro, mut ocultar, mut app) = (None, String::new(), false, false, true);
    for l in t.lines().map(str::trim) {
        if l.starts_with('[') {
            dentro = l == "[Desktop Entry]";
        } else if !dentro {
        } else if let Some(v) = l.strip_prefix("Name=") {
            nombre.get_or_insert(v.to_string());
        } else if let Some(v) = l.strip_prefix("Exec=") {
            exec = v.to_string();
        } else if l == "NoDisplay=true" || l == "Hidden=true" {
            ocultar = true;
        } else if let Some(v) = l.strip_prefix("Type=") {
            app = v == "Application";
        }
    }
    (!ocultar && app).then_some(())?;
    Some((nombre?, exec))
}

fn exec_bin(exec: &str) -> String {
    let primero = exec.split_whitespace().find(|p| !p.contains('=') && *p != "env").unwrap_or_default().trim_matches('"');
    Path::new(primero).file_name().unwrap_or_default().to_string_lossy().to_string()
}

/// Paquete dueño de cada archivo: (gestor, paquete).
fn duenos(archivos: &[PathBuf]) -> HashMap<PathBuf, (&'static str, String)> {
    let mut m = HashMap::new();
    if archivos.is_empty() {
        return m;
    }
    if bin_existe("dpkg") {
        let o = cmd("dpkg").arg("-S").args(archivos).output();
        for l in o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default().lines() {
            if let Some((pkgs, ruta)) = l.split_once(": ") {
                let pkg = pkgs.split(',').next().unwrap_or_default().trim().split(':').next().unwrap_or_default();
                m.insert(PathBuf::from(ruta.trim()), ("apt", pkg.to_string()));
            }
        }
    } else if bin_existe("rpm") {
        for f in archivos {
            let o = salida("rpm", &["-qf", "--qf", "%{NAME}", &f.display().to_string()]);
            if !o.contains("not owned") && !o.trim().is_empty() {
                m.insert(f.clone(), ("rpm", o.trim().to_string()));
            }
        }
    } else if bin_existe("pacman") {
        let o = cmd("pacman").arg("-Qo").args(archivos).output();
        for l in o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default().lines() {
            if let Some((ruta, resto)) = l.split_once(" is owned by ") {
                m.insert(PathBuf::from(ruta.trim()), ("pacman", resto.split_whitespace().next().unwrap_or_default().to_string()));
            }
        }
    }
    m
}

/// Tamaño instalado de paquetes deb (en bytes).
fn tamanos_deb() -> HashMap<String, u64> {
    salida("dpkg-query", &["-W", "-f", "${Package} ${Installed-Size}\\n"])
        .lines()
        .filter_map(|l| {
            let (p, k) = l.split_once(' ')?;
            Some((p.to_string(), k.trim().parse::<u64>().ok()? * 1024))
        })
        .collect()
}

pub fn listar_apps() -> Vec<AppInstalada> {
    let h = home();
    let flatpak_user = h.join(".local/share/flatpak");
    let origenes: Vec<(PathBuf, &'static str)> = vec![
        (PathBuf::from("/var/lib/flatpak/exports/share/applications"), "flatpak"),
        (flatpak_user.join("exports/share/applications"), "flatpak"),
        (PathBuf::from("/var/lib/snapd/desktop/applications"), "snap"),
        (h.join(".local/share/applications"), "local"),
        (PathBuf::from("/usr/share/applications"), "sistema"),
        (PathBuf::from("/usr/local/share/applications"), "sistema"),
    ];
    let mut apps = vec![];
    let mut del_sistema = vec![];
    for (dir, origen) in origenes {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let f = e.path();
            if f.extension().and_then(|x| x.to_str()) != Some("desktop") {
                continue;
            }
            let Some((nombre, exec)) = datos_desktop(&f) else { continue };
            let stem = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let mut a = AppInstalada { nombre, gestor: origen, comando: f.display().to_string(), editor: exec_bin(&exec), ..Default::default() };
            match origen {
                "flatpak" => {
                    a.ruta = [PathBuf::from("/var/lib/flatpak/app").join(&stem), flatpak_user.join("app").join(&stem)].into_iter().find(|p| p.exists());
                    a.id = stem;
                }
                "snap" => {
                    a.id = stem.split('_').next().unwrap_or_default().to_string();
                    a.ruta = Some(PathBuf::from("/snap").join(&a.id)).filter(|p| p.exists());
                }
                "local" => {
                    a.id = stem;
                    let destino = exec.split_whitespace().next().unwrap_or_default().trim_matches('"');
                    a.ruta = Some(PathBuf::from(destino)).filter(|p| p.starts_with(&h) && p.is_file());
                }
                _ => del_sistema.push(f.clone()),
            }
            apps.push(a);
        }
    }
    let duenos = duenos(&del_sistema);
    let tam = tamanos_deb();
    for a in apps.iter_mut().filter(|a| a.gestor == "sistema") {
        if let Some((g, pkg)) = duenos.get(Path::new(&a.comando)) {
            a.gestor = g;
            a.id = pkg.clone();
            a.bytes = tam.get(pkg).copied().unwrap_or(0);
        }
    }
    apps.retain(|a| a.gestor != "sistema" && !a.id.is_empty());
    let mut vistos = HashSet::new();
    apps.retain(|a| vistos.insert((a.gestor, a.id.clone())));
    apps
}

pub fn restos_de(a: &AppInstalada) -> Vec<PathBuf> {
    const GENERICOS: [&str; 10] = ["applications", "autostart", "systemd", "fonts", "icons", "trash", "keyrings", "flatpak", "pulse", "gnome-shell"];
    let h = home();
    let candidatos: Vec<String> = [a.nombre.clone(), a.id.clone(), a.editor.clone(), a.nombre.replace(' ', "-")]
        .into_iter()
        .map(|c| c.to_lowercase())
        .filter(|c| c.len() >= 3 && !GENERICOS.contains(&c.as_str()))
        .collect();
    let mut v = vec![];
    for dir in [".config", ".cache", ".local/share", ".local/state"] {
        for e in fs::read_dir(h.join(dir)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if candidatos.contains(&n) {
                v.push(e.path());
            }
        }
    }
    match a.gestor {
        "flatpak" => v.push(h.join(".var/app").join(&a.id)),
        "snap" => v.push(h.join("snap").join(&a.id)),
        _ => {}
    }
    v
}

pub fn huerfanos(apps: &[AppInstalada]) -> Vec<PathBuf> {
    let h = home();
    let mut flatpaks: HashSet<String> = salida("flatpak", &["list", "--columns=application"]).lines().map(|l| l.trim().to_string()).collect();
    flatpaks.extend(apps.iter().filter(|a| a.gestor == "flatpak").map(|a| a.id.clone()));
    let mut v: Vec<PathBuf> = fs::read_dir(h.join(".var/app"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !flatpaks.contains(&e.file_name().to_string_lossy().to_string()))
        .map(|e| e.path())
        .collect();
    v.extend(
        fs::read_dir(h.join("snap"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| !Path::new("/snap").join(e.file_name()).exists())
            .map(|e| e.path()),
    );
    v
}

fn correr(args: &[&str]) -> Result<(), String> {
    let o = cmd(args[0]).args(&args[1..]).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("no se completó").to_string())
    }
}

pub fn quitar_app(a: &AppInstalada) -> Result<(), String> {
    let id = a.id.as_str();
    match a.gestor {
        "flatpak" => correr(&["flatpak", "uninstall", "-y", "--noninteractive", id]),
        "snap" => correr(&["pkexec", "snap", "remove", id]),
        "apt" => correr(&["pkexec", "apt-get", "remove", "-y", id]),
        "rpm" if bin_existe("dnf") => correr(&["pkexec", "dnf", "remove", "-y", id]),
        "rpm" => correr(&["pkexec", "zypper", "--non-interactive", "remove", id]),
        "pacman" => correr(&["pkexec", "pacman", "-R", "--noconfirm", id]),
        "local" => {
            let mut rutas = vec![PathBuf::from(&a.comando)];
            rutas.extend(a.ruta.clone());
            a_papelera(&rutas)
        }
        _ => Err("no se sabe cómo desinstalar esta app".into()),
    }
}

pub fn sigue_instalada(a: &AppInstalada) -> bool {
    let id = a.id.as_str();
    let ok = |p: &str, args: &[&str]| cmd(p).args(args).output().map(|o| o.status.success()).unwrap_or(false);
    match a.gestor {
        "flatpak" => ok("flatpak", &["info", id]),
        "snap" => Path::new("/snap").join(id).exists(),
        "apt" => salida("dpkg-query", &["-W", "-f", "${Status}", id]).contains("install ok installed"),
        "rpm" => ok("rpm", &["-q", id]),
        "pacman" => ok("pacman", &["-Q", id]),
        _ => Path::new(&a.comando).exists(),
    }
}

pub fn app_abierta(a: &AppInstalada) -> bool {
    !a.editor.is_empty() && salida("ps", &["-eo", "comm="]).lines().any(|l| l.trim() == a.editor)
}

pub fn a_papelera(rutas: &[PathBuf]) -> Result<(), String> {
    let o = cmd("gio").arg("trash").arg("--").args(rutas).output().map_err(|e| format!("gio: {e}"))?;
    if o.status.success() {
        Ok(())
    } else {
        Err(format!("no se pudo mover a la papelera: {}", String::from_utf8_lossy(&o.stderr).trim()))
    }
}
