//! `--instalar`: se copia a %LOCALAPPDATA%\Programs\Tabula (sin pedir administrador), se registra para abrir
//! .csv y .tsv con doble clic, se agrega al PATH del usuario (para escribir `tabula archivo.csv` en la terminal),
//! pone un acceso en el menú Inicio y abre la página de Windows para elegirlo como app predeterminada (Windows no
//! deja que un programa se ponga solo como predeterminado). Excel y Parquet no se registran: se abren desde Tabula.

use crate::sistema::ancho;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::System::Registry::*;

const CLASES: &str = r"HKCU\Software\Classes";
const PROGID: &str = "Tabula.tabla";
const CAPACIDADES: &str = r"Software\Tabula\Capabilities";
const EXTENSIONES: [&str; 2] = [".csv", ".tsv"];

fn sistema32(programa: &str) -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32").join(programa)
}

fn oculto(programa: &str, args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;
    Command::new(sistema32(programa)).args(args).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn reg(clave: &str, valor: Option<&str>, dato: &str) -> bool {
    let mut a = vec!["add", clave];
    match valor {
        Some(v) => a.extend(["/v", v]),
        None => a.push("/ve"),
    }
    a.extend(["/t", "REG_SZ", "/d", dato, "/f"]);
    oculto("reg.exe", &a)
}

pub fn carpeta() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Programs").join("Tabula")
}

fn menu_inicio() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join(r"Microsoft\Windows\Start Menu\Programs\Tabula.lnk")
}

/// `path` con `dir` agregado al final (si no estaba ya; sin distinguir mayúsculas ni la barra final).
pub fn path_con(path: &str, dir: &str) -> String {
    let igual = |a: &str| a.trim().trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\'));
    if path.split(';').any(igual) {
        return path.to_string();
    }
    let base = path.trim_end_matches(';');
    if base.is_empty() { dir.to_string() } else { format!("{base};{dir}") }
}

/// `path` sin `dir`.
pub fn path_sin(path: &str, dir: &str) -> String {
    let igual = |a: &str| a.trim().trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\'));
    path.split(';').filter(|p| !p.is_empty() && !igual(p)).collect::<Vec<_>>().join(";")
}

/// PATH del usuario (HKCU\Environment), con su tipo (REG_SZ o REG_EXPAND_SZ).
fn leer_path() -> (String, u32) {
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, ancho("Environment").as_ptr(), 0, KEY_READ, &mut k) != 0 {
            return (String::new(), REG_EXPAND_SZ);
        }
        let nombre = ancho("Path");
        let (mut tipo, mut tam) = (0u32, 0u32);
        let r = RegQueryValueExW(k, nombre.as_ptr(), std::ptr::null(), &mut tipo, std::ptr::null_mut(), &mut tam);
        let mut texto = String::new();
        if r == 0 && tam > 0 {
            let mut b = vec![0u16; tam as usize / 2 + 1];
            if RegQueryValueExW(k, nombre.as_ptr(), std::ptr::null(), &mut tipo, b.as_mut_ptr().cast(), &mut tam) == 0 {
                let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
                texto = String::from_utf16_lossy(&b[..n]);
            }
        } else {
            tipo = REG_EXPAND_SZ;
        }
        RegCloseKey(k);
        (texto, if tipo == REG_SZ { REG_SZ } else { REG_EXPAND_SZ })
    }
}

fn escribir_path(valor: &str, tipo: u32) -> bool {
    unsafe {
        let mut k: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, ancho("Environment").as_ptr(), 0, KEY_SET_VALUE, &mut k) != 0 {
            return false;
        }
        let datos = ancho(valor);
        let ok = RegSetValueExW(k, ancho("Path").as_ptr(), 0, tipo, datos.as_ptr().cast(), (datos.len() * 2) as u32) == 0;
        RegCloseKey(k);
        // Las terminales que se abran después ven el PATH nuevo.
        use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
        let mut r = 0usize;
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, ancho("Environment").as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, &mut r);
        ok
    }
}

pub fn instalar() {
    let dir = carpeta();
    let destino = dir.join("Tabula.exe");
    let actual = std::env::current_exe().unwrap_or_default();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if actual != destino {
        // Si hay una ventana abierta con la versión vieja, Windows no deja sobrescribirla pero sí renombrarla.
        if destino.exists() {
            let viejo = dir.join("Tabula.old");
            let _ = std::fs::remove_file(&viejo);
            let _ = std::fs::rename(&destino, &viejo);
        }
        if std::fs::copy(&actual, &destino).is_err() {
            return;
        }
    }
    registrar(&destino);
    acceso(&destino);
    let (path, tipo) = leer_path();
    let nuevo = path_con(&path, &dir.to_string_lossy());
    if nuevo != path {
        escribir_path(&nuevo, tipo);
    }
    let _ = Command::new(sistema32("cmd.exe")).args(["/c", "start", "", "ms-settings:defaultapps?registeredAppUser=Tabula"]).status();
}

fn registrar(exe: &Path) {
    let exe = exe.to_string_lossy();
    let abrir = format!("\"{exe}\" \"%1\"");
    let icono = format!("\"{exe}\",0");
    reg(&format!(r"{CLASES}\{PROGID}"), None, "Tabla CSV");
    reg(&format!(r"{CLASES}\{PROGID}"), Some("FriendlyTypeName"), "Tabla CSV");
    reg(&format!(r"{CLASES}\{PROGID}\DefaultIcon"), None, &icono);
    reg(&format!(r"{CLASES}\{PROGID}\shell\open\command"), None, &abrir);
    reg(&format!(r"{CLASES}\Applications\Tabula.exe"), Some("FriendlyAppName"), "Tabula");
    reg(&format!(r"{CLASES}\Applications\Tabula.exe\shell\open\command"), None, &abrir);
    for ext in EXTENSIONES {
        reg(&format!(r"{CLASES}\{ext}\OpenWithProgids"), Some(PROGID), "");
        reg(&format!(r"{CLASES}\Applications\Tabula.exe\SupportedTypes"), Some(ext), "");
        reg(&format!(r"HKCU\{CAPACIDADES}\FileAssociations"), Some(ext), PROGID);
    }
    reg(&format!(r"HKCU\{CAPACIDADES}"), Some("ApplicationName"), "Tabula");
    reg(&format!(r"HKCU\{CAPACIDADES}"), Some("ApplicationDescription"), "Visor de tablas CSV rápido y liviano");
    reg(r"HKCU\Software\RegisteredApplications", Some("Tabula"), CAPACIDADES);
    avisar_explorador();
}

fn acceso(exe: &Path) {
    let lnk = menu_inicio().to_string_lossy().replace('\'', "''");
    let exe = exe.to_string_lossy().replace('\'', "''");
    let script = format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{lnk}');$s.TargetPath='{exe}';$s.Description='Visor de tablas CSV';$s.Save()");
    oculto(r"WindowsPowerShell\v1.0\powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", &script]);
}

pub fn desinstalar() {
    for clave in [format!(r"{CLASES}\{PROGID}"), format!(r"{CLASES}\Applications\Tabula.exe"), r"HKCU\Software\Tabula".to_string()] {
        oculto("reg.exe", &["delete", &clave, "/f"]);
    }
    for ext in EXTENSIONES {
        oculto("reg.exe", &["delete", &format!(r"{CLASES}\{ext}\OpenWithProgids"), "/v", PROGID, "/f"]);
    }
    oculto("reg.exe", &["delete", r"HKCU\Software\RegisteredApplications", "/v", "Tabula", "/f"]);
    let _ = std::fs::remove_file(menu_inicio());
    let (path, tipo) = leer_path();
    let nuevo = path_sin(&path, &carpeta().to_string_lossy());
    if nuevo != path {
        escribir_path(&nuevo, tipo);
    }
    avisar_explorador();
}

fn avisar_explorador() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn agrega_al_path_una_sola_vez() {
        let d = r"C:\Users\x\AppData\Local\Programs\Tabula";
        assert_eq!(path_con("", d), d);
        assert_eq!(path_con(r"C:\a;C:\b", d), format!(r"C:\a;C:\b;{d}"));
        assert_eq!(path_con(r"C:\a;", d), format!(r"C:\a;{d}"));
        let ya = format!(r"C:\a;{}\", d.to_uppercase());
        assert_eq!(path_con(&ya, d), ya);
    }

    #[test]
    fn quita_del_path() {
        let d = r"C:\P\Tabula";
        assert_eq!(path_sin(r"C:\a;C:\P\Tabula;C:\b", d), r"C:\a;C:\b");
        assert_eq!(path_sin(r"c:\p\tabula\;C:\a", d), r"C:\a");
        assert_eq!(path_sin(r"C:\a", d), r"C:\a");
    }
}
