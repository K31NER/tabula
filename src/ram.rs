//! Cuánta memoria tiene el equipo y cuánto se carga entero antes de leer por partes.

pub const MIB: u64 = 1 << 20;
/// Lo menos que se puede elegir como límite.
pub const MINIMO: u64 = 50 * MIB;

/// RAM física total del equipo, en bytes.
pub fn ram_total() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return 8 * 1024 * MIB;
    }
    m.ullTotalPhys
}

/// Límite recomendado: RAM / 80 (24 GiB → ~307 MiB).
pub fn recomendado(ram: u64) -> u64 {
    ram / 80
}

/// Tope: RAM / 12 (24 GiB → 2 GiB).
pub fn tope(ram: u64) -> u64 {
    ram / 12
}

/// El límite que se usa: el elegido o el recomendado, siempre entre `MINIMO` y el tope.
pub fn limite(elegido: Option<u64>, ram: u64) -> u64 {
    elegido.unwrap_or_else(|| recomendado(ram)).clamp(MINIMO, tope(ram).max(MINIMO))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn recomendado_y_tope_24_gib() {
        let ram = 24 * 1024 * MIB;
        assert_eq!(recomendado(ram) / MIB, 307);
        assert_eq!(tope(ram) / MIB, 2048);
    }

    #[test]
    fn limite_acotado() {
        let ram = 24 * 1024 * MIB;
        assert_eq!(limite(None, ram), recomendado(ram));
        assert_eq!(limite(Some(10 * MIB), ram), MINIMO);
        assert_eq!(limite(Some(9_000 * MIB), ram), tope(ram));
        assert_eq!(limite(Some(500 * MIB), ram), 500 * MIB);
    }

    #[test]
    fn equipo_chico_no_baja_del_minimo() {
        let ram = 2 * 1024 * MIB;
        assert_eq!(limite(None, ram), MINIMO);
    }

    #[test]
    fn ram_total_razonable() {
        assert!(ram_total() > 512 * MIB);
    }
}
