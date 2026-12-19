//! Revisión de seguridad bajo demanda. Solo lee y avisa: nunca borra ni mueve archivos.

use crate::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Nivel {
    Info,
    Medio,
    Alto,
}

#[derive(Clone)]
pub struct Hallazgo {
    pub nivel: Nivel,
    pub seccion: &'static str,
    pub titulo: String,
    pub detalle: String,
    pub ruta: Option<PathBuf>,
    /// Agente de usuario que se puede desactivar desde la vista.
    pub agente: Option<Agente>,
}

#[derive(Clone, Default)]
pub struct Informe {
    /// (nombre, correcto, detalle).
    pub sistema: Vec<(&'static str, bool, String)>,
    pub hallazgos: Vec<Hallazgo>,
    pub revisados: usize,
    /// Hay un motor de búsqueda de malware disponible.
    pub motor: bool,
    pub fecha: u64,
    pub completo: bool,
}

fn ruta_rara(ruta: &str) -> bool {
    const SEGURAS: [&str; 14] = [
        ".local", ".config", ".cargo", ".nvm", ".rbenv", ".pyenv", ".sdkman", ".volta", ".bun", ".deno", ".dotnet", ".npm", ".var", ".steam",
    ];
    let n = ruta.to_lowercase().replace('\\', "/");
    const PREFIJOS: [&str; 6] = ["/tmp/", "/private/tmp/", "/private/var/tmp/", "/var/tmp/", "/dev/shm/", "/users/shared/"];
    const CONTIENE: [&str; 4] = ["/temp/", "/users/public/", "/downloads/", "/appdata/local/temp"];
    let oculta = Path::new(ruta).components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s.starts_with('.') && s != "." && s != ".." && !SEGURAS.contains(&s.as_ref())
    });
    PREFIJOS.iter().any(|t| n.starts_with(t))
        || CONTIENE.iter().any(|t| n.contains(t))
        || (oculta && (n.contains("/library/") || cfg!(target_os = "linux")))
}

const INTERPRETES: [&str; 17] = [
    "sh", "bash", "zsh", "python", "python3", "perl", "ruby", "osascript", "node", "curl", "powershell", "pwsh", "cmd", "wscript", "cscript",
    "mshta", "rundll32",
];

/// Programas que arrancan solos: sin firma, scripts, rutas raras o restos.
fn persistencia(inf: &mut Informe) -> Vec<PathBuf> {
    let mut programas = vec![];
    for a in listar_agentes() {
        inf.revisados += 1;
        let prog = a.programa.clone();
        if prog.is_empty() {
            continue;
        }
        let nombre = Path::new(&prog.replace('\\', "/")).file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let nombre = nombre.trim_end_matches(".exe").to_string();
        let mut h = Hallazgo {
            nivel: Nivel::Info,
            seccion: "Arranque automático",
            titulo: String::new(),
            detalle: prog.clone(),
            ruta: (!a.ruta.as_os_str().is_empty()).then(|| a.ruta.clone()),
            agente: a.usuario.then(|| a.clone()),
        };
        if !Path::new(&prog).exists() {
            h.titulo = format!("{}: apunta a un programa que ya no existe", a.etiqueta);
            h.detalle = format!("{prog}. Suele quedar al desinstalar una app.");
        } else if INTERPRETES.contains(&nombre.as_str()) {
            let arg = a.argumento.clone();
            h.nivel = if ruta_rara(&arg) { Nivel::Alto } else { Nivel::Medio };
            h.titulo = format!("{}: ejecuta un script al iniciar", a.etiqueta);
            h.detalle = format!("{prog} {arg}");
        } else if firmado(&prog) == Some(false) {
            h.nivel = if ruta_rara(&prog) { Nivel::Alto } else { Nivel::Medio };
            h.titulo = format!("{}: programa sin firma válida", a.etiqueta);
            programas.push(PathBuf::from(&prog));
        } else if ruta_rara(&prog) {
            h.nivel = Nivel::Medio;
            h.titulo = format!("{}: programa en una ubicación poco habitual", a.etiqueta);
            programas.push(PathBuf::from(&prog));
        } else {
            programas.push(PathBuf::from(&prog));
            continue;
        }
        inf.hallazgos.push(h);
    }
    programas
}

/// Valor de texto de `"clave": "..."` en un JSON, sin dependencias. Clave sin distinguir mayúsculas.
pub fn json_str(texto: &str, clave: &str) -> Option<String> {
    let k = format!("\"{}\"", clave.to_ascii_lowercase());
    let i = texto.to_ascii_lowercase().find(&k)? + k.len();
    let resto = texto[i..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut escape = false;
    for c in resto.chars() {
        match (escape, c) {
            (true, c) => {
                out.push(c);
                escape = false;
            }
            (false, '\\') => escape = true,
            (false, '"') => return Some(out),
            (false, c) => out.push(c),
        }
    }
    None
}

fn nombre_extension(dir: &Path, manifiesto: &str) -> Option<String> {
    let n = json_str(manifiesto, "name")?;
    let Some(clave) = n.strip_prefix("__MSG_").and_then(|x| x.strip_suffix("__")) else {
        return Some(n);
    };
    for loc in ["es", "es_419", "en", "en_US"] {
        let Ok(m) = fs::read_to_string(dir.join("_locales").join(loc).join("messages.json")) else {
            continue;
        };
        let k = format!("\"{}\"", clave.to_ascii_lowercase());
        if let Some(i) = m.to_ascii_lowercase().find(&k) {
            if let Some(v) = json_str(&m[i..], "message") {
                return Some(v);
            }
        }
    }
    None
}

/// Extensiones de navegadores Chromium con permisos amplios.
fn navegadores(inf: &mut Informe) {
    // Componentes que el propio Chrome instala.
    const PROPIAS: [&str; 2] = ["nmmhkkegccagdldgiimedpiccmgmieda", "ghbmnnjooekpmoecnnnilnnbdlolhkhi"];
    const FUERTES: [(&str, &str); 5] = [
        ("proxy", "cambiar el proxy"),
        ("debugger", "depurar páginas"),
        ("management", "gestionar otras extensiones"),
        ("nativeMessaging", "hablar con programas del Mac"),
        ("webRequestBlocking", "bloquear o alterar peticiones"),
    ];
    for (navegador, base) in bases_navegadores() {
        for perfil in fs::read_dir(&base).into_iter().flatten().flatten() {
            let np = perfil.file_name().to_string_lossy().to_string();
            if np != "Default" && !np.starts_with("Profile ") {
                continue;
            }
            for ext in fs::read_dir(perfil.path().join("Extensions")).into_iter().flatten().flatten() {
                let id = ext.file_name().to_string_lossy().to_string();
                if PROPIAS.contains(&id.as_str()) {
                    continue;
                }
                let Some(ver) = fs::read_dir(ext.path()).into_iter().flatten().flatten().map(|v| v.path()).find(|v| v.is_dir()) else {
                    continue;
                };
                let Ok(m) = fs::read_to_string(ver.join("manifest.json")) else {
                    continue;
                };
                inf.revisados += 1;
                let todas = ["<all_urls>", "\"*://*/*\"", "\"http://*/*\"", "\"https://*/*\""].iter().any(|p| m.contains(p));
                let fuertes: Vec<&str> = FUERTES.iter().filter(|(p, _)| m.contains(&format!("\"{p}\""))).map(|(_, d)| *d).collect();
                if !todas && fuertes.is_empty() {
                    continue;
                }
                let nombre = nombre_extension(&ver, &m).unwrap_or(id.clone());
                let mut puede = vec![];
                if todas {
                    puede.push("leer y cambiar todas las webs");
                }
                puede.extend(&fuertes);
                inf.hallazgos.push(Hallazgo {
                    nivel: if todas && !fuertes.is_empty() { Nivel::Medio } else { Nivel::Info },
                    seccion: "Extensiones del navegador",
                    titulo: format!("{navegador}: {nombre}"),
                    detalle: format!("Puede {}. Si no la reconoces, quítala desde las extensiones del navegador.", puede.join(", ")),
                    ruta: Some(ext.path()),
                    agente: None,
                });
            }
        }
    }
}

/// Perfiles de configuración del usuario: el adware los usa para fijar buscador o proxy.
fn perfiles(inf: &mut Informe) {
    inf.revisados += 1;
    for n in perfiles_config() {
        inf.hallazgos.push(Hallazgo {
            nivel: Nivel::Medio,
            seccion: "Perfiles de configuración",
            titulo: format!("Perfil instalado: {n}"),
            detalle: "Puede cambiar buscador, proxy o ajustes. Revísalo en Ajustes del Sistema > General > Gestión de dispositivos.".into(),
            ruta: None,
            agente: None,
        });
    }
}

pub fn escanear_proteccion(estado: Arc<Mutex<Estado>>) {
    let paso = |texto: &str, hechos: usize, total: usize| {
        let mut e = estado.lock().unwrap();
        e.ocupado = Some(texto.into());
        e.progreso = Some((hechos, total));
    };
    let publicar = |inf: &Informe| estado.lock().unwrap().proteccion = Some(inf.clone());
    let hay_motor = motor();
    let mut inf = Informe {
        fecha: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        motor: hay_motor,
        ..Default::default()
    };
    let carpetas: Vec<PathBuf> = carpetas_riesgo().into_iter().filter(|p| p.exists()).collect();
    let total = 4 + if hay_motor { carpetas.len() + 1 } else { 0 };

    paso(&format!("Revisando la protección de {SO}..."), 0, total);
    inf.sistema = estado_sistema();
    publicar(&inf);

    paso("Revisando lo que arranca solo...", 1, total);
    let programas = persistencia(&mut inf);
    publicar(&inf);

    paso("Revisando extensiones del navegador...", 2, total);
    navegadores(&mut inf);
    publicar(&inf);

    paso("Revisando perfiles de configuración...", 3, total);
    perfiles(&mut inf);
    publicar(&inf);

    if hay_motor {
        let mut objetivos: Vec<(String, Vec<PathBuf>)> =
            carpetas.iter().map(|c| (c.display().to_string(), vec![c.clone()])).collect();
        objetivos.push(("programas de arranque".into(), programas));
        let mut vistos = HashSet::new();
        for (k, (nombre, rutas)) in objetivos.iter().enumerate() {
            paso(&format!("Buscando malware en {nombre}..."), 4 + k, total);
            for r in rutas {
                let Some((coincidencias, error)) = buscar_malware(&estado, r) else {
                    publicar(&inf);
                    fin_tarea(&estado, "Revisión detenida".into());
                    return;
                };
                inf.revisados += 1;
                if let Some(error) = error {
                    inf.hallazgos.push(Hallazgo {
                        nivel: Nivel::Info,
                        seccion: "Malware",
                        titulo: format!("No se pudo analizar {}", r.display()),
                        detalle: error,
                        ruta: None,
                        agente: None,
                    });
                }
                for (regla, ruta) in coincidencias {
                    if !vistos.insert(ruta.clone()) {
                        continue;
                    }
                    inf.hallazgos.push(Hallazgo {
                        nivel: Nivel::Alto,
                        seccion: "Malware",
                        titulo: format!("Amenaza detectada: {regla}"),
                        detalle: format!("{}. La app no lo borra: revísalo y llévalo a la papelera si no lo reconoces.", ruta.display()),
                        ruta: Some(ruta),
                        agente: None,
                    });
                }
            }
            publicar(&inf);
        }
    }

    inf.hallazgos.sort_by(|a, b| b.nivel.partial_cmp(&a.nivel).unwrap());
    inf.completo = true;
    let altos = inf.hallazgos.iter().filter(|x| x.nivel == Nivel::Alto).count();
    publicar(&inf);
    let aviso = match altos {
        0 => "Revisión terminada: sin amenazas".to_string(),
        n => format!("Revisión terminada: {n} avisos importantes"),
    };
    if altos > 0 {
        notificar(&aviso);
    }
    fin_tarea(&estado, aviso);
}
