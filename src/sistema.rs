//! Lo que se le pide a Windows: tema claro u oscuro, portapapeles, abrir enlaces y carpetas, diálogo para
//! abrir, avisos y soltar memoria.

use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::HWND;

pub fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn ancho_os(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// ¿Las apps van en modo claro? (Ajustes → Personalización → Colores.)
pub fn apps_en_claro() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let clave = ancho(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let valor = ancho("AppsUseLightTheme");
    let mut dato: u32 = 0;
    let mut tam = 4u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, clave.as_ptr(), valor.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut dato as *mut u32).cast(), &mut tam) };
    r == 0 && dato == 1
}

/// Menús nativos en oscuro cuando la app está en oscuro (función sin documentar de uxtheme, la que usan
/// Explorador y Notepad).
pub fn menus_oscuros(oscuro: bool) {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        let ux = LoadLibraryW(ancho("uxtheme.dll").as_ptr());
        if ux.is_null() {
            return;
        }
        // Ordinal 135: SetPreferredAppMode; 136: FlushMenuThemes.
        if let Some(f) = GetProcAddress(ux, 135usize as *const u8) {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            f(if oscuro { 2 } else { 3 });
        }
        if let Some(f) = GetProcAddress(ux, 136usize as *const u8) {
            let f: extern "system" fn() = std::mem::transmute(f);
            f();
        }
    }
}

pub fn abrir(objeto: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let o = ancho(objeto);
    unsafe { ShellExecuteW(std::ptr::null_mut(), ancho("open").as_ptr(), o.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

pub fn mostrar_en_carpeta(ruta: &Path) {
    use std::os::windows::process::CommandExt as _;
    let mut arg = std::ffi::OsString::from("/select,\"");
    arg.push(ruta.as_os_str());
    arg.push("\"");
    let explorador = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("explorer.exe");
    let _ = std::process::Command::new(explorador).raw_arg(arg).spawn();
}

pub fn aviso(hwnd: HWND, titulo: &str, texto: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
    unsafe { MessageBoxW(hwnd, ancho(texto).as_ptr(), ancho(titulo).as_ptr(), MB_OK | MB_ICONWARNING) };
}

/// Diálogo de Windows para elegir una tabla.
pub fn elegir_archivo(hwnd: HWND, carpeta: Option<&Path>) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let filtro: Vec<u16> = "Tablas (*.csv, *.tsv, *.xlsx, *.parquet, *.db)\0*.csv;*.tsv;*.txt;*.xlsx;*.xlsm;*.xls;*.parquet;*.db;*.sqlite;*.sqlite3;*.db3\0Todos los archivos\0*.*\0\0".encode_utf16().collect();
    let mut nombre = vec![0u16; 4096];
    let inicial = carpeta.map(|c| ancho_os(c.as_os_str()));
    let titulo = ancho("Abrir tabla");
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = hwnd;
    o.lpstrFilter = filtro.as_ptr();
    o.lpstrFile = nombre.as_mut_ptr();
    o.nMaxFile = nombre.len() as u32;
    o.lpstrInitialDir = inicial.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null());
    o.lpstrTitle = titulo.as_ptr();
    o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return None;
    }
    let n = nombre.iter().position(|&c| c == 0).unwrap_or(0);
    Some(PathBuf::from(String::from_utf16_lossy(&nombre[..n])))
}

/// Devuelve a Windows la memoria que no se está usando (al esconder la ventana).
pub fn recortar_memoria() {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

#[allow(dead_code)]
pub fn memoria_privada() -> usize {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
    c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), c.cb) };
    c.PrivateUsage
}

pub mod portapapeles {
    use super::ancho;
    use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

    const CF_UNICODETEXT: u32 = 13;
    
    struct Abierto;
    impl Abierto {
        fn abrir(hwnd: HWND) -> Option<Abierto> {
            for _ in 0..5 {
                if unsafe { OpenClipboard(hwnd) } != 0 {
                    return Some(Abierto);
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            None
        }
    }
    impl Drop for Abierto {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    fn bytes(h: HANDLE) -> Option<Vec<u8>> {
        if h.is_null() {
            return None;
        }
        unsafe {
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let n = GlobalSize(h);
            let v = std::slice::from_raw_parts(p, n).to_vec();
            GlobalUnlock(h);
            Some(v)
        }
    }

    pub fn poner_texto(hwnd: HWND, s: &str) -> bool {
        let texto = s.replace('\n', "\r\n");
        let w = ancho(&texto);
        let _a = match Abierto::abrir(hwnd) {
            Some(a) => a,
            None => return false,
        };
        unsafe {
            EmptyClipboard();
            let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
            if h.is_null() {
                return false;
            }
            let p = GlobalLock(h) as *mut u16;
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            GlobalUnlock(h);
            if SetClipboardData(CF_UNICODETEXT, h).is_null() {
                GlobalFree(h);
                return false;
            }
        }
        true
    }

    pub fn hay_texto() -> bool {
        unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 }
    }

    pub fn texto(hwnd: HWND) -> Option<String> {
        let _a = Abierto::abrir(hwnd)?;
        let b = bytes(unsafe { GetClipboardData(CF_UNICODETEXT) })?;
        let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        Some(String::from_utf16_lossy(&w).replace("\r\n", "\n").replace('\r', "\n"))
    }
}

#[allow(dead_code)]
/// Registro para depurar: solo si la variable TABULA_LOG apunta a un archivo.
pub fn registro(s: &str) {
    static RUTA: std::sync::OnceLock<Option<std::ffi::OsString>> = std::sync::OnceLock::new();
    if let Some(r) = RUTA.get_or_init(|| std::env::var_os("TABULA_LOG")) {
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(r) {
            let _ = writeln!(f, "{s}");
        }
    }
}
