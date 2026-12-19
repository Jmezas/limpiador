//! Desinstalador: quita una app junto con sus archivos de soporte, y los restos de apps
//! que ya se desinstalaron. Los restos van a la papelera del sistema: se pueden recuperar.

use crate::*;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Resto {
    pub ruta: PathBuf,
    pub bytes: u64,
    pub marcado: bool,
}

#[derive(Clone, Default)]
pub struct AppInstalada {
    pub nombre: String,
    /// Bundle id (macOS), id de flatpak/snap o paquete (Linux), clave del registro (Windows).
    pub id: String,
    /// Cómo se instaló: "app", "flatpak", "snap", "apt", "rpm", "pacman", "local", "registro".
    pub gestor: &'static str,
    /// Carpeta o bundle de la app, si se conoce.
    pub ruta: Option<PathBuf>,
    /// Desinstalador propio (Windows) o archivo .desktop (Linux).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub comando: String,
    /// Fabricante (Windows, sus datos suelen ir en una carpeta con su nombre) o programa (Linux).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub editor: String,
    pub bytes: u64,
    pub restos: Vec<Resto>,
}

impl AppInstalada {
    pub fn total(&self) -> u64 {
        self.bytes + self.restos.iter().map(|r| r.bytes).sum::<u64>()
    }
}

#[derive(Default)]
pub struct Desinstalador {
    pub apps: Vec<AppInstalada>,
    pub huerfanos: Vec<Resto>,
    pub listo: bool,
    /// App que la UI pidió desinstalar, con los restos que marcó.
    pub pedido: Option<AppInstalada>,
}

fn nombre_de(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub fn escanear_apps(estado: Arc<Mutex<Estado>>) {
    estado.lock().unwrap().ocupado = Some("Buscando apps instaladas...".into());
    let apps = listar_apps();
    let total = apps.len();
    let ids: Vec<String> = apps.iter().map(|a| a.id.to_lowercase()).collect();
    let celdas: Vec<Mutex<AppInstalada>> = apps.into_iter().map(Mutex::new).collect();
    let siguiente = AtomicUsize::new(0);
    let hechos = AtomicUsize::new(0);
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
                let mut a = celdas[i].lock().unwrap();
                {
                    let mut e = estado.lock().unwrap();
                    e.ocupado = Some(format!("Midiendo {}...", a.nombre));
                }
                if a.bytes == 0 {
                    if let Some(r) = &a.ruta {
                        a.bytes = tamano(r).0;
                    }
                }
                let propio = a.id.to_lowercase();
                // Un resto que encaja mejor con otra app instalada (id más largo) es de esa otra.
                let de_otra = |p: &Path| {
                    let n = nombre_de(p);
                    ids.iter().any(|o| o.len() > propio.len() && o.starts_with(&propio) && n.starts_with(o.as_str()))
                };
                let mut vistos = HashSet::new();
                a.restos = restos_de(&a)
                    .into_iter()
                    .filter(|p| p.exists() && !de_otra(p) && vistos.insert(p.clone()))
                    .map(|p| Resto { bytes: tamano(&p).0, ruta: p, marcado: true })
                    .collect();
                a.restos.sort_by(|x, y| y.bytes.cmp(&x.bytes));
                let h = hechos.fetch_add(1, Ordering::SeqCst) + 1;
                estado.lock().unwrap().progreso = Some((h, total));
            });
        }
    });
    if cancelado(&estado) {
        fin_tarea(&estado, "Búsqueda de apps detenida".into());
        return;
    }
    let mut apps: Vec<AppInstalada> = celdas.into_iter().map(|m| m.into_inner().unwrap()).collect();
    apps.sort_by(|a, b| b.total().cmp(&a.total()));
    estado.lock().unwrap().ocupado = Some("Buscando restos de apps desinstaladas...".into());
    let mut huerfanos: Vec<Resto> = huerfanos(&apps)
        .into_iter()
        .map(|p| Resto { bytes: tamano(&p).0, ruta: p, marcado: false })
        .collect();
    huerfanos.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let aviso = format!("{} apps encontradas, {} restos de apps desinstaladas", apps.len(), huerfanos.len());
    {
        let mut e = estado.lock().unwrap();
        e.des.apps = apps;
        e.des.huerfanos = huerfanos;
        e.des.listo = true;
    }
    fin_tarea(&estado, aviso);
}

pub fn desinstalar(estado: Arc<Mutex<Estado>>) {
    let Some(app) = estado.lock().unwrap().des.pedido.take() else {
        fin_tarea(&estado, "Nada que desinstalar".into());
        return;
    };
    estado.lock().unwrap().ocupado = Some(format!("Desinstalando {}...", app.nombre));
    if let Err(m) = quitar_app(&app) {
        estado.lock().unwrap().errores.push(format!("{}: {m}", app.nombre));
        fin_tarea(&estado, format!("{} no se desinstaló", app.nombre));
        return;
    }
    // Algunos desinstaladores (Windows) siguen trabajando después de devolver el control.
    let inicio = Instant::now();
    while sigue_instalada(&app) && inicio.elapsed() < Duration::from_secs(600) {
        if cancelado(&estado) {
            fin_tarea(&estado, format!("{}: se dejó de esperar al desinstalador", app.nombre));
            return;
        }
        estado.lock().unwrap().ocupado = Some(format!("Esperando al desinstalador de {}...", app.nombre));
        thread::sleep(Duration::from_secs(2));
    }
    if sigue_instalada(&app) {
        fin_tarea(&estado, format!("{} sigue instalada: no se tocaron sus archivos", app.nombre));
        return;
    }
    estado.lock().unwrap().ocupado = Some(format!("Moviendo los restos de {} a la papelera...", app.nombre));
    let mut rutas: Vec<PathBuf> = app.restos.iter().filter(|r| r.marcado && r.ruta.exists()).map(|r| r.ruta.clone()).collect();
    // Windows: muchos desinstaladores dejan la carpeta de instalación.
    if app.gestor == "registro" {
        rutas.extend(app.ruta.clone().filter(|r| r.exists()));
    }
    if !rutas.is_empty() {
        if let Err(m) = a_papelera(&rutas) {
            estado.lock().unwrap().errores.push(format!("{}: {m}", app.nombre));
        }
    }
    let quitado = app.bytes + app.restos.iter().filter(|r| r.marcado && !r.ruta.exists()).map(|r| r.bytes).sum::<u64>();
    {
        let mut e = estado.lock().unwrap();
        e.des.apps.retain(|a| a.id != app.id || a.nombre != app.nombre);
    }
    fin_tarea(&estado, format!("{} desinstalada: {} quitados", app.nombre, formato(quitado)));
}

pub fn quitar_huerfanos(estado: Arc<Mutex<Estado>>) {
    let rutas: Vec<PathBuf> = estado.lock().unwrap().des.huerfanos.iter().filter(|r| r.marcado).map(|r| r.ruta.clone()).collect();
    estado.lock().unwrap().ocupado = Some(format!("Moviendo {} restos a la papelera...", rutas.len()));
    if let Err(m) = a_papelera(&rutas) {
        estado.lock().unwrap().errores.push(m);
    }
    let mut e = estado.lock().unwrap();
    let quitado: u64 = e.des.huerfanos.iter().filter(|r| r.marcado && !r.ruta.exists()).map(|r| r.bytes).sum();
    e.des.huerfanos.retain(|r| r.ruta.exists());
    drop(e);
    fin_tarea(&estado, format!("Restos movidos a la papelera: {}", formato(quitado)));
}
