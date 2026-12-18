//! El calendario del campo fecha: días de un mes (lunes primero), meses de un año y años de 12 en 12.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VistaCal {
    Dias,
    Meses,
    Anios,
}

pub const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
pub const MESES_CORTOS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];
pub const DIAS: [&str; 7] = ["lu", "ma", "mi", "ju", "vi", "sá", "do"];

#[derive(Clone, Debug, PartialEq)]
pub struct Calendario {
    /// Año y mes a la vista.
    pub anio: i32,
    pub mes: u32,
    pub vista: VistaCal,
    pub elegido: (i32, u32, u32),
    pub hoy: (i32, u32, u32),
}

impl Calendario {
    /// Abre en el mes de la fecha elegida.
    pub fn nuevo(elegido: (i32, u32, u32), hoy: (i32, u32, u32)) -> Self {
        Calendario { anio: elegido.0, mes: elegido.1, vista: VistaCal::Dias, elegido, hoy }
    }
    /// ‹: un mes atrás (días), un año (meses) o 12 años (años).
    pub fn anterior(&mut self) {
        self.mover(-1)
    }
    pub fn siguiente(&mut self) {
        self.mover(1)
    }
    fn mover(&mut self, paso: i32) {
        match self.vista {
            VistaCal::Dias => {
                // Entre enero del año 1 y diciembre de 9999.
                let m = (self.anio * 12 + self.mes as i32 - 1 + paso).clamp(12, 9999 * 12 + 11);
                self.anio = m.div_euclid(12);
                self.mes = m.rem_euclid(12) as u32 + 1;
            }
            VistaCal::Meses => self.anio = (self.anio + paso).clamp(1, 9999),
            VistaCal::Anios => self.anio = (self.anio + 12 * paso).clamp(1, 9999),
        }
    }
    pub fn elegir_mes(&mut self, m: u32) {
        self.mes = m.clamp(1, 12);
        self.vista = VistaCal::Dias;
    }
    pub fn elegir_anio(&mut self, a: i32) {
        self.anio = a.clamp(1, 9999);
        self.vista = VistaCal::Meses;
    }
    /// Primer año de la cuadrícula de 12 años.
    pub fn primer_anio_de_rejilla(&self) -> i32 {
        self.anio - self.anio.rem_euclid(12)
    }
}

pub fn dias_del_mes(anio: i32, mes: u32) -> u32 {
    crate::tipos::dias_del_mes(anio as i64, mes as i64) as u32
}

/// Las semanas del mes, de lunes a domingo; `None` en los días de otros meses.
pub fn semanas(anio: i32, mes: u32) -> Vec<[Option<u32>; 7]> {
    // 1970-01-01 fue jueves (3 con lunes = 0).
    let primero = (crate::tipos::dias_civiles(anio as i64, mes as i64, 1) + 3).rem_euclid(7) as usize;
    let mut v = vec![[None; 7]];
    let mut col = primero;
    for d in 1..=dias_del_mes(anio, mes) {
        if col == 7 {
            v.push([None; 7]);
            col = 0;
        }
        v.last_mut().unwrap()[col] = Some(d);
        col += 1;
    }
    v
}

/// Fecha y hora de ahora según el reloj de Windows.
pub fn ahora() -> crate::formulario::Ahora {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: SYSTEMTIME es solo enteros (todo ceros es válido) y GetLocalTime solo escribe en ella.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    crate::formulario::Ahora { fecha: (t.wYear as i32, t.wMonth as u32, t.wDay as u32), hora: (t.wHour as u32, t.wMinute as u32, t.wSecond as u32) }
}

/// La fecha de hoy según el reloj de Windows.
pub fn hoy() -> (i32, u32, u32) {
    // SAFETY: SYSTEMTIME es solo enteros (todo ceros es válido) y GetLocalTime solo escribe en ella.
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (t.wYear as i32, t.wMonth as u32, t.wDay as u32)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn diciembre_2026_empieza_martes() {
        let s = semanas(2026, 12);
        assert_eq!(s.len(), 5);
        assert_eq!(s[0], [None, Some(1), Some(2), Some(3), Some(4), Some(5), Some(6)]);
        assert_eq!(s[4], [Some(28), Some(29), Some(30), Some(31), None, None, None]);
        // Febrero 2021 empieza lunes y cabe en 4 semanas.
        assert_eq!(semanas(2021, 2).len(), 4);
        assert_eq!(semanas(2021, 2)[0][0], Some(1));
    }

    #[test]
    fn bisiestos() {
        assert_eq!(dias_del_mes(2028, 2), 29);
        assert_eq!(dias_del_mes(2100, 2), 28);
        assert_eq!(dias_del_mes(2000, 2), 29);
        assert_eq!(dias_del_mes(2026, 4), 30);
    }

    #[test]
    fn navega_meses_y_anios() {
        let mut c = Calendario::nuevo((2026, 12, 17), (2026, 12, 17));
        assert_eq!((c.anio, c.mes, c.vista), (2026, 12, VistaCal::Dias));
        c.siguiente();
        assert_eq!((c.anio, c.mes), (2027, 1));
        c.anterior();
        c.anterior();
        assert_eq!((c.anio, c.mes), (2026, 11));
        c.vista = VistaCal::Meses;
        c.siguiente();
        assert_eq!((c.anio, c.mes), (2027, 11));
        c.elegir_mes(3);
        assert_eq!((c.anio, c.mes, c.vista), (2027, 3, VistaCal::Dias));
        c.anio = 2026;
        c.vista = VistaCal::Anios;
        assert_eq!(c.primer_anio_de_rejilla(), 2016);
        c.siguiente();
        assert_eq!(c.primer_anio_de_rejilla(), 2028);
        c.elegir_anio(2030);
        assert_eq!((c.anio, c.vista), (2030, VistaCal::Meses));
        // Los años quedan entre 1 y 9999 (fechas que se pueden escribir).
        let mut f = Calendario::nuevo((9999, 12, 1), (2026, 12, 17));
        f.siguiente();
        assert_eq!((f.anio, f.mes), (9999, 12));
        f.vista = VistaCal::Anios;
        f.siguiente();
        assert_eq!(f.anio, 9999);
        let mut g = Calendario::nuevo((1, 1, 1), (2026, 12, 17));
        g.anterior();
        assert_eq!((g.anio, g.mes), (1, 1));
    }

    #[test]
    fn hoy_es_una_fecha_valida() {
        let (a, m, d) = hoy();
        assert!(a >= 2024 && (1..=12).contains(&m) && d >= 1 && d <= dias_del_mes(a, m));
    }
}
