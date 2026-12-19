//! Windows: Programador de tareas, UAC, PowerShell, Microsoft Defender.

use super::*;
use std::os::windows::process::CommandExt;

pub const SO: &str = "Windows";
pub const CTRL: &str = "Ctrl";
pub const DIALOGO_ADMIN: &str = "Windows (UAC)";
pub const PROGRAMADOR: &str = "el Programador de tareas";
pub const MOTOR_DESC: &str = "Microsoft Defender";
pub const AYUDA_MOTOR: &str = "Activa Microsoft Defender en Seguridad de Windows";
/// Carpetas de datos que no se exploran en busca de cachés.
pub const SALTAR: [&str; 5] = ["Microsoft", "Packages", "Temp", "Programs", "Steam"];

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, libre_usuario: *mut u64, total: *mut u64, libre_total: *mut u64) -> i32;
}

pub fn dirs_datos() -> Vec<PathBuf> {
    vec![home().join("AppData/Roaming"), home().join("AppData/Local")]
}

pub fn items_so() -> Vec<Item> {
    let chrome = || Req::Dir("AppData/Local/Google/Chrome");
    vec![
        r("Temporales del usuario", "AppData/Local/Temp", true, true),
        r("Informes de fallos (CrashDumps)", "AppData/Local/CrashDumps", true, true),
        r("Informes de errores de Windows", "AppData/Local/Microsoft/Windows/WER", true, true),
        r("Caché de Internet (INetCache)", "AppData/Local/Microsoft/Windows/INetCache", true, true),
        r("npm cache", "AppData/Local/npm-cache/_cacache", false, true).en(Grupo::Desarrollo),
        r("npx cache", "AppData/Local/npm-cache/_npx", false, true).en(Grupo::Desarrollo),
        r("npm logs", "AppData/Local/npm-cache/_logs", true, true).en(Grupo::Desarrollo),
        r("NuGet caché HTTP", "AppData/Local/NuGet/v3-cache", true, true).con(Req::Bin("dotnet")).en(Grupo::Desarrollo),
        r("Dart/Flutter pub cache", "AppData/Local/Pub/Cache", true, false).con(Req::Bin("dart")).en(Grupo::Desarrollo),
        r("Chrome cache", "AppData/Local/Google/Chrome/User Data/Default/Cache", true, true).con(chrome()).en(Grupo::Apps),
        r("Chrome code cache", "AppData/Local/Google/Chrome/User Data/Default/Code Cache", true, true).con(chrome()).en(Grupo::Apps),
        r("Brave cache", "AppData/Local/BraveSoftware/Brave-Browser/User Data/Default/Cache", true, true)
            .con(Req::Dir("AppData/Local/BraveSoftware"))
            .en(Grupo::Apps),
        r("Edge cache", "AppData/Local/Microsoft/Edge/User Data/Default/Cache", true, true)
            .con(Req::Dir("AppData/Local/Microsoft/Edge"))
            .en(Grupo::Apps),
        r("Spotify cache", "AppData/Local/Spotify/Data", true, true).con(Req::Dir("AppData/Local/Spotify")).en(Grupo::Apps),
        Item {
            activo: false,
            ..c(
                "Papelera",
                "powershell",
                &["-NoProfile", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"],
            )
        }
        .en(Grupo::Usuario),
    ]
}

// ---------- PowerShell ----------

fn ps(script: &str) -> Command {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut c = cmd("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &base64(&utf16)]);
    c
}

/// stdout de un script de PowerShell (UTF-8, sin mostrar errores).
fn ps_texto(script: &str) -> String {
    let s = format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'; {script}");
    ps(&s).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

/// Escapa comillas simples para un literal de PowerShell.
fn q(s: &str) -> String {
    s.replace('\'', "''")
}

pub fn tareas_iniciales() -> Vec<Tarea> {
    let t = |nombre, detalle, admin, comando| Tarea { nombre, detalle, admin, comando, resultado: None };
    vec![
        t(
            "Vaciar caché DNS",
            "Soluciona sitios que no cargan o apuntan a una dirección vieja.",
            true,
            "ipconfig /flushdns",
        ),
        t(
            "Reconstruir caché de iconos",
            "Arregla iconos en blanco o que se ven mal en el Explorador.",
            false,
            "ie4uinit.exe -show",
        ),
        t(
            "Vaciar temporales de Windows",
            "Borra el contenido de C:\\Windows\\Temp. Lo que esté en uso se salta.",
            true,
            "Remove-Item -Path \"$env:windir\\Temp\\*\" -Recurse -Force -ErrorAction SilentlyContinue",
        ),
    ]
}

pub fn ejecutar_comando(t: &Tarea) -> std::io::Result<std::process::Output> {
    if t.admin {
        let interno: Vec<u8> = t.comando.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let externo = format!(
            "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-EncodedCommand','{}'; exit $p.ExitCode",
            base64(&interno)
        );
        ps(&externo).output()
    } else {
        ps(t.comando).output()
    }
}

pub fn notificar(texto: &str) {
    let s = format!(
        "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $n=New-Object System.Windows.Forms.NotifyIcon; $n.Icon=[System.Drawing.SystemIcons]::Information; $n.Visible=$true; $n.ShowBalloonTip(5000,'Limpiador','{}',[System.Windows.Forms.ToolTipIcon]::Info); Start-Sleep -Seconds 6; $n.Dispose()",
        q(texto)
    );
    let _ = ps(&s).spawn();
}

pub fn apps_instaladas() -> HashSet<String> {
    ps_texto(
        r"$p='HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'; Get-ItemProperty $p | Where-Object { $_.DisplayName } | ForEach-Object { $_.DisplayName }",
    )
    .lines()
    .map(|l| l.trim().to_string())
    .filter(|l| !l.is_empty())
    .collect()
}

pub fn apps_abiertas(items: &[Item]) -> Vec<String> {
    let procesos: Vec<String> = salida("tasklist", &["/FO", "CSV", "/NH"])
        .lines()
        .filter_map(|l| l.split(',').next().map(|n| n.trim_matches('"').to_string()))
        .collect();
    abiertas_por_carpeta(items, &procesos)
}

/// (total, libre) en bytes de la unidad del sistema.
pub fn disco() -> Option<(u64, u64)> {
    let raiz = format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()));
    let w: Vec<u16> = raiz.encode_utf16().chain(Some(0)).collect();
    let (mut libre, mut total, mut libre_total) = (0u64, 0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut libre, &mut total, &mut libre_total) };
    (ok != 0).then_some((total, libre))
}

pub fn mostrar_en_finder(ruta: &Path) {
    let r = ruta.display().to_string().replace('/', "\\");
    if ruta.is_dir() {
        let _ = cmd("explorer").arg(r).spawn();
    } else {
        let _ = cmd("explorer").arg(format!("/select,{r}")).spawn();
    }
}

// ---------- programación semanal (Programador de tareas) ----------

pub fn programada() -> bool {
    cmd("schtasks").args(["/Query", "/TN", "Limpiador"]).output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn programar() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::create_dir_all(dir_datos()).map_err(|e| e.to_string())?;
    let o = cmd("schtasks")
        .args(["/Create", "/SC", "WEEKLY", "/D", "SUN", "/ST", "10:00", "/TN", "Limpiador", "/F"])
        .raw_arg(format!("/TR \"\\\"{}\\\" --auto\"", exe.display()))
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

pub fn desprogramar() -> Result<(), String> {
    let o = cmd("schtasks").args(["/Delete", "/TN", "Limpiador", "/F"]).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

// ---------- programas de inicio (clave Run del registro) ----------

/// Separa una línea de comando en (programa, primer argumento).
fn partir_comando(c: &str) -> (String, String) {
    let c = c.trim();
    let primero = |t: &str| t.split_whitespace().next().unwrap_or_default().to_string();
    if let Some((p, resto)) = c.strip_prefix('"').and_then(|r| r.split_once('"')) {
        return (p.to_string(), primero(resto));
    }
    if let Some(i) = c.to_ascii_lowercase().find(".exe") {
        return (c[..i + 4].to_string(), primero(&c[i + 4..]));
    }
    let mut it = c.split_whitespace();
    (it.next().unwrap_or_default().to_string(), it.next().unwrap_or_default().to_string())
}

pub fn listar_agentes() -> Vec<Agente> {
    let texto = ps_texto(
        r#"foreach($h in @(@('HKCU',1),@('HKLM',0))){ $base = $h[0] + ':\Software\Microsoft\Windows\CurrentVersion'; $k = Get-Item ($base + '\Run'); if($k){ $ap = Get-ItemProperty ($base + '\Explorer\StartupApproved\Run'); foreach($n in $k.Property){ $v = $k.GetValue($n); $b = $ap.$n; $en = 1; if($b -and ($b[0] -band 1)){ $en = 0 }; "$n`t$v`t$en`t$($h[1])" } } }"#,
    );
    let mut out: Vec<Agente> = texto
        .lines()
        .filter_map(|l| {
            let mut p = l.trim_end().split('\t');
            let etiqueta = p.next()?.to_string();
            let (programa, argumento) = partir_comando(p.next()?);
            let activo = p.next()? == "1";
            let usuario = p.next()? == "1";
            Some(Agente { etiqueta, ruta: PathBuf::new(), programa, argumento, activo, usuario })
        })
        .collect();
    out.sort_by(|a, b| b.usuario.cmp(&a.usuario).then(a.etiqueta.to_lowercase().cmp(&b.etiqueta.to_lowercase())));
    out
}

/// Activa o desactiva un programa de inicio del usuario (como el Administrador de tareas).
/// Reversible: la entrada de la clave Run no se borra.
pub fn alternar_agente(a: &Agente, activar: bool) -> Result<(), String> {
    let primero = if activar { 2 } else { 3 };
    let s = format!(
        r"$p='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'; if(-not (Test-Path $p)){{ New-Item -Path $p -Force | Out-Null }}; Set-ItemProperty -Path $p -Name '{}' -Value ([byte[]]({primero},0,0,0,0,0,0,0,0,0,0,0)) -Type Binary -ErrorAction Stop",
        q(&a.etiqueta)
    );
    let o = ps(&s).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err("no se pudo cambiar la entrada de inicio".into())
    }
}

// ---------- protección ----------

pub fn estado_sistema() -> Vec<(&'static str, bool, String)> {
    let t = ps_texto(
        r"$m = Get-MpComputerStatus; 'av=' + $m.AntivirusEnabled; 'rt=' + $m.RealTimeProtectionEnabled; 'ver=' + $m.AntivirusSignatureVersion; 'fw=' + @(Get-NetFirewallProfile | Where-Object { $_.Enabled -eq $true }).Count; 'uac=' + (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA; 'bl=' + (New-Object -ComObject Shell.Application).NameSpace($env:SystemDrive).Self.ExtendedProperty('System.Volume.BitLockerProtection')",
    );
    let v = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(&format!("{k}=")).map(str::to_string)).unwrap_or_default();
    let defender = v("av") == "True" && v("rt") == "True";
    let fw = v("fw").parse::<u32>().unwrap_or(0) > 0;
    let uac = v("uac") == "1";
    let bl = v("bl") == "1";
    let si_no = |ok: bool, si: &str, no: &str| if ok { si.to_string() } else { no.to_string() };
    vec![
        (
            "Microsoft Defender",
            defender,
            si_no(defender, &format!("Antivirus y protección en tiempo real activos (firmas {})", v("ver")), "Desactivado. Actívalo en Seguridad de Windows"),
        ),
        ("Firewall", fw, si_no(fw, "Activo", "Desactivado. Actívalo en Seguridad de Windows > Firewall")),
        ("Control de cuentas (UAC)", uac, si_no(uac, "Activo", "Desactivado. Actívalo en el Panel de control > Cuentas de usuario")),
        ("BitLocker", bl, si_no(bl, "Disco cifrado", "Sin cifrar o no disponible en esta edición de Windows")),
    ]
}

pub fn firmado(ruta: &str) -> Option<bool> {
    let t = ps_texto(&format!("(Get-AuthenticodeSignature -LiteralPath '{}').Status", q(ruta)));
    let t = t.trim();
    (!t.is_empty()).then(|| t == "Valid")
}

pub fn bases_navegadores() -> Vec<(&'static str, PathBuf)> {
    let b = home().join("AppData/Local");
    [
        ("Chrome", "Google/Chrome/User Data"),
        ("Brave", "BraveSoftware/Brave-Browser/User Data"),
        ("Edge", "Microsoft/Edge/User Data"),
        ("Vivaldi", "Vivaldi/User Data"),
        ("Chromium", "Chromium/User Data"),
    ]
    .into_iter()
    .map(|(n, d)| (n, b.join(d)))
    .collect()
}

/// Windows no tiene perfiles de configuración equivalentes.
pub fn perfiles_config() -> Vec<String> {
    vec![]
}

pub fn motor() -> bool {
    bin_existe("powershell")
}

pub fn carpetas_riesgo() -> Vec<PathBuf> {
    let h = home();
    vec![
        h.join("Downloads"),
        h.join("Desktop"),
        h.join("AppData/Roaming"),
        h.join("AppData/Local/Temp"),
        PathBuf::from("C:\\Users\\Public"),
    ]
}

/// Analiza `objetivo` con Microsoft Defender. None si se canceló; si no, (amenazas, error).
pub fn buscar_malware(estado: &Arc<Mutex<Estado>>, objetivo: &Path) -> Option<Malware> {
    let s = format!(
        r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; $t=Get-Date; Start-MpScan -ScanType CustomScan -ScanPath '{}' -ErrorAction Stop; Get-MpThreatDetection | Where-Object {{ $_.InitialDetectionTime -ge $t }} | ForEach-Object {{ $n=(Get-MpThreat -ThreatID $_.ThreatID).ThreatName; foreach($r in $_.Resources){{ "$n`t$r" }} }}"#,
        q(&objetivo.display().to_string())
    );
    let (codigo, texto, err) = ejecutar_cancelable(estado, ps(&s))?;
    let hallazgos = texto
        .lines()
        .filter_map(|l| {
            let (nombre, recurso) = l.split_once('\t')?;
            let ruta = recurso.split_once(":_").map(|(_, r)| r).unwrap_or(recurso);
            Some((nombre.trim().to_string(), PathBuf::from(ruta.trim())))
        })
        .collect();
    let error = (codigo != Some(0)).then(|| {
        let e = if err.trim().is_empty() { "no se pudo analizar" } else { err.trim().lines().next().unwrap_or_default() };
        format!("Microsoft Defender: {e}")
    });
    Some((hallazgos, error))
}

// ---------- desinstalador ----------

use crate::desinstalar::AppInstalada;

pub fn listar_apps() -> Vec<AppInstalada> {
    let t = ps_texto(
        r#"$p='HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'; Get-ItemProperty $p | Where-Object { $_.DisplayName -and $_.UninstallString -and $_.SystemComponent -ne 1 -and -not $_.ParentKeyName } | ForEach-Object { "$($_.DisplayName)`t$($_.UninstallString)`t$($_.InstallLocation)`t$($_.EstimatedSize)`t$($_.Publisher)`t$($_.PSPath)" }"#,
    );
    let mut vistos = HashSet::new();
    t.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.trim_end().split('\t').collect();
            if c.len() < 6 || !vistos.insert(c[0].to_string()) {
                return None;
            }
            let ubicacion = c[2].trim().trim_matches('"');
            Some(AppInstalada {
                nombre: c[0].trim().to_string(),
                comando: c[1].trim().to_string(),
                ruta: (!ubicacion.is_empty()).then(|| PathBuf::from(ubicacion)).filter(|p| p.is_dir()),
                bytes: c[3].trim().parse::<u64>().unwrap_or(0) * 1024,
                editor: c[4].trim().to_string(),
                id: c[5].trim().to_string(),
                gestor: "registro",
                ..Default::default()
            })
        })
        .collect()
}

/// Nombre sin versión ni arquitectura: "App 1.2.3 (x64)" -> "app".
fn nombre_base(n: &str) -> String {
    n.split_whitespace()
        .filter(|p| !p.chars().any(|c| c.is_ascii_digit()) && !p.starts_with('('))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn restos_de(a: &AppInstalada) -> Vec<PathBuf> {
    let h = home();
    let mut candidatos = vec![a.nombre.to_lowercase(), nombre_base(&a.nombre)];
    if let Some(r) = &a.ruta {
        candidatos.extend(r.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    }
    candidatos.retain(|c| c.len() >= 3);
    let editor = a.editor.to_lowercase();
    let mut v = vec![];
    for base in ["AppData/Roaming", "AppData/Local", "AppData/LocalLow"] {
        for e in fs::read_dir(h.join(base)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if candidatos.contains(&n) {
                v.push(e.path());
            } else if !editor.is_empty() && n == editor {
                // Carpeta del fabricante: solo la subcarpeta de esta app.
                for s in fs::read_dir(e.path()).into_iter().flatten().flatten() {
                    if candidatos.contains(&s.file_name().to_string_lossy().to_lowercase()) {
                        v.push(s.path());
                    }
                }
            }
        }
    }
    v
}

pub fn huerfanos(apps: &[AppInstalada]) -> Vec<PathBuf> {
    let rutas: Vec<PathBuf> = apps.iter().filter_map(|a| a.ruta.clone()).collect();
    let nombres: HashSet<String> = apps.iter().flat_map(|a| [a.nombre.to_lowercase(), nombre_base(&a.nombre)]).collect();
    fs::read_dir(home().join("AppData/Local/Programs"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_lowercase();
            !nombres.contains(&n) && !rutas.iter().any(|r| r.starts_with(&p) || p.starts_with(r))
        })
        .map(|e| e.path())
        .collect()
}

/// Lanza el desinstalador oficial de la app y espera a que termine.
pub fn quitar_app(a: &AppInstalada) -> Result<(), String> {
    let mut linea = a.comando.clone();
    // MsiExec /I abre "modificar"; /X desinstala.
    if linea.to_ascii_lowercase().contains("msiexec") {
        linea = linea.replace("/I{", "/X{").replace("/i{", "/X{");
    }
    let o = cmd("cmd.exe").raw_arg(format!("/C \"{linea}\"")).output().map_err(|e| e.to_string())?;
    match o.status.code() {
        Some(0) | Some(3010) => Ok(()),
        Some(1602) => Err("desinstalación cancelada".into()),
        c => Err(format!("el desinstalador terminó con código {}", c.unwrap_or(-1))),
    }
}

pub fn sigue_instalada(a: &AppInstalada) -> bool {
    ps_texto(&format!("Test-Path -LiteralPath '{}'", q(&a.id))).trim() == "True"
}

/// Los desinstaladores de Windows avisan ellos mismos si la app está abierta.
pub fn app_abierta(_a: &AppInstalada) -> bool {
    false
}

pub fn a_papelera(rutas: &[PathBuf]) -> Result<(), String> {
    let lista = rutas.iter().map(|r| format!("'{}'", q(&r.display().to_string().replace('/', "\\")))).collect::<Vec<_>>().join(",");
    let s = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; foreach($p in @({lista})){{ if(Test-Path -LiteralPath $p -PathType Container){{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($p,'OnlyErrorDialogs','SendToRecycleBin') }} elseif(Test-Path -LiteralPath $p){{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($p,'OnlyErrorDialogs','SendToRecycleBin') }} }}"
    );
    let o = ps(&s).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err("no se pudo mover a la papelera de reciclaje".into())
    }
}
