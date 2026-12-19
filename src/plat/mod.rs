//! Parte específica de cada sistema operativo. Cada módulo ofrece la misma interfaz:
//! categorías de limpieza, tareas, programación semanal, programas de inicio, disco,
//! notificaciones y revisión de seguridad.

use crate::*;
use std::io::Read;
use std::process::Stdio;
use std::time::Duration;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(any(target_os = "macos", windows)))]
mod linux;
#[cfg(not(any(target_os = "macos", windows)))]
pub use linux::*;

/// Resultado de buscar malware en una ruta: (coincidencias (regla, ruta), error del motor).
pub type Malware = (Vec<(String, PathBuf)>, Option<String>);

/// Salida de un programa como texto (stdout + stderr). Vacío si no se pudo lanzar.
pub fn salida(programa: &str, args: &[&str]) -> String {
    cmd(programa)
        .args(args)
        .output()
        .map(|o| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
        .unwrap_or_default()
}

/// Ejecuta `c` hasta el final. None si se cancela (mata el proceso); si no, (código, stdout, stderr).
pub fn ejecutar_cancelable(estado: &Arc<Mutex<Estado>>, mut c: Command) -> Option<(Option<i32>, String, String)> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut hijo = match c.spawn() {
        Ok(h) => h,
        Err(e) => return Some((None, String::new(), e.to_string())),
    };
    let lo = leer(hijo.stdout.take()?);
    let le = leer(hijo.stderr.take()?);
    let codigo = loop {
        if cancelado(estado) {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return None;
        }
        if let Ok(Some(st)) = hijo.try_wait() {
            break st.code();
        }
        thread::sleep(Duration::from_millis(200));
    };
    Some((codigo, lo.join().unwrap_or_default(), le.join().unwrap_or_default()))
}

fn leer<R: Read + Send + 'static>(mut f: R) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut v = Vec::new();
        let _ = f.read_to_end(&mut v);
        String::from_utf8_lossy(&v).to_string()
    })
}

/// Apps abiertas entre las categorías activas que se detectan por carpeta de datos.
/// `procesos` son nombres de proceso; se compara el nombre de la carpeta de la app.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn abiertas_por_carpeta(items: &[Item], procesos: &[String]) -> Vec<String> {
    let procesos: Vec<String> = procesos
        .iter()
        .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_lowercase().trim_end_matches(".exe").to_string())
        .collect();
    let mut abiertas: Vec<String> = items
        .iter()
        .filter(|i| i.instalado && i.activo)
        .filter_map(|i| match i.req {
            Some(Req::Dir(d)) => {
                let nombre = Path::new(d).file_name()?.to_string_lossy().to_string();
                let clave = nombre.to_lowercase();
                (clave.len() >= 4 && procesos.iter().any(|p| p.contains(&clave))).then_some(nombre)
            }
            _ => None,
        })
        .collect();
    abiertas.dedup();
    abiertas
}

/// Texto en base64 (para pasar scripts a PowerShell sin problemas de comillas).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn base64(datos: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in datos.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18 & 63) as usize] as char);
        s.push(T[(n >> 12 & 63) as usize] as char);
        s.push(if c.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
        s.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    s
}
