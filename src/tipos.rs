//! Tipo de cada columna (texto, entero, decimal, fecha, booleano) y cómo leer números y fechas escritos de
//! distintas formas (1.234,56 · 1,234.56 · $ 45.000 · 2026-12-17 · 17/12/2026).

use crate::ajustes::FormatoNum;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tipo {
    Texto,
    Entero,
    Decimal,
    Fecha,
    Booleano,
    Vacio,
}

impl Tipo {
    pub fn es_numerico(self) -> bool {
        matches!(self, Tipo::Entero | Tipo::Decimal)
    }
    /// Se ordena y filtra por rango como número (números y fechas).
    pub fn es_ordenable_como_numero(self) -> bool {
        matches!(self, Tipo::Entero | Tipo::Decimal | Tipo::Fecha)
    }
    pub fn corto(self) -> &'static str {
        match self {
            Tipo::Texto => "str",
            Tipo::Entero => "i64",
            Tipo::Decimal => "f64",
            Tipo::Fecha => "date",
            Tipo::Booleano => "bool",
            Tipo::Vacio => "—",
        }
    }
}

/// Separador decimal de una columna: `b','` si los números usan coma decimal (o punto de miles), si no `b'.'`.
pub fn separador_decimal<'a>(muestra: impl Iterator<Item = &'a str>) -> u8 {
    let (mut coma, mut punto, mut amb_punto, mut amb_coma) = (0, 0, 0, 0);
    for v in muestra.take(1000) {
        let v = v.trim();
        let (np, nc) = (v.matches('.').count(), v.matches(',').count());
        let tras = |c: char| v.rsplit(c).next().map(|t| t.chars().take_while(char::is_ascii_digit).count()).unwrap_or(0);
        match (np, nc) {
            (0, 0) => {}
            (_, _) if np > 0 && nc > 0 => {
                if v.rfind(',') > v.rfind('.') { coma += 1 } else { punto += 1 }
            }
            (1, 0) => if tras('.') == 3 { amb_punto += 1 } else { punto += 1 },
            (_, 0) => coma += 1,
            (0, 1) => if tras(',') == 3 { amb_coma += 1 } else { coma += 1 },
            _ => punto += 1,
        }
    }
    if coma > punto {
        b','
    } else if punto > coma {
        b'.'
    } else if amb_punto > amb_coma {
        b','
    } else {
        b'.'
    }
}

/// Tipo de una columna con sus primeros 1000 valores no vacíos; el 95 % tiene que cumplir.
pub fn detectar<'a>(muestra: impl Iterator<Item = &'a str>, sep: u8) -> Tipo {
    let (mut total, mut bools, mut fechas, mut nums, mut decimales) = (0, 0, 0, 0, 0);
    let sep_c = sep as char;
    for v in muestra.map(str::trim).filter(|v| !v.is_empty()).take(1000) {
        total += 1;
        if booleano(v).is_some() {
            bools += 1;
        } else if let Some(n) = numero(v, sep) {
            nums += 1;
            if n.fract() != 0.0 || v.contains(sep_c) {
                decimales += 1;
            }
        } else if fecha(v).is_some() {
            fechas += 1;
        }
    }
    if total == 0 {
        return Tipo::Vacio;
    }
    let basta = |n: usize| n * 100 >= total * 95;
    if basta(bools) {
        Tipo::Booleano
    } else if basta(fechas) {
        Tipo::Fecha
    } else if basta(nums) {
        if decimales > 0 { Tipo::Decimal } else { Tipo::Entero }
    } else {
        Tipo::Texto
    }
}

/// Número escrito con `sep` como separador decimal. Acepta signo, `$`, `%`, espacios y separador de miles.
pub fn numero(s: &str, sep: u8) -> Option<f64> {
    let mut t = s.trim();
    let neg = t.starts_with('-');
    if neg || t.starts_with('+') {
        t = t[1..].trim_start();
    }
    t = t.trim_start_matches('$').trim_end_matches('%').trim();
    let miles = if sep == b',' { '.' } else { ',' };
    let mut limpio = String::with_capacity(t.len());
    let mut digitos = false;
    for (i, c) in t.char_indices() {
        match c {
            '0'..='9' => {
                digitos = true;
                limpio.push(c)
            }
            ' ' | '\u{a0}' | '\u{202f}' => {}
            c if c == miles => {}
            c if c == sep as char => limpio.push('.'),
            'e' | 'E' if digitos && i + 1 < t.len() => limpio.push('e'),
            '-' | '+' if limpio.ends_with('e') => limpio.push(c),
            _ => return None,
        }
    }
    if !digitos {
        return None;
    }
    let n: f64 = limpio.parse().ok()?;
    Some(if neg { -n } else { n })
}

/// Fecha como días desde 1970-01-01 (con fracción por la hora). `AAAA-MM-DD`, `AAAA/MM/DD`, `DD/MM/AAAA`,
/// `DD-MM-AAAA`, con hora opcional `HH:MM[:SS]` separada por espacio o `T`.
pub fn fecha(s: &str) -> Option<f64> {
    let s = s.trim();
    let (dia, hora) = match s.find(['T', ' ']) {
        Some(i) => (&s[..i], Some(s[i + 1..].trim())),
        None => (s, None),
    };
    let partes: Vec<&str> = dia.split(['-', '/']).collect();
    if partes.len() != 3 || partes.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let n = |p: &str| p.parse::<i64>().ok();
    let (y, m, d) = if partes[0].len() == 4 {
        (n(partes[0])?, n(partes[1])?, n(partes[2])?)
    } else if partes[2].len() == 4 {
        (n(partes[2])?, n(partes[1])?, n(partes[0])?)
    } else {
        return None;
    };
    if !(1..=12).contains(&m) || d < 1 || d > dias_del_mes(y, m) {
        return None;
    }
    let mut x = dias_civiles(y, m, d) as f64;
    if let Some(h) = hora.filter(|h| !h.is_empty()) {
        let h = h.trim_end_matches('Z');
        let hp: Vec<&str> = h.split(':').collect();
        if hp.len() < 2 || hp.len() > 3 {
            return None;
        }
        let hh: f64 = hp[0].parse().ok()?;
        let mm: f64 = hp[1].parse().ok()?;
        let ss: f64 = hp.get(2).map(|x| x.parse()).transpose().ok()?.unwrap_or(0.0);
        if !(0.0..24.0).contains(&hh) || !(0.0..60.0).contains(&mm) || !(0.0..61.0).contains(&ss) {
            return None;
        }
        x += (hh * 3600.0 + mm * 60.0 + ss) / 86400.0;
    }
    Some(x)
}

/// `true/false`, `sí/no`, `si/no`, `yes/no`, `verdadero/falso` (sin distinguir mayúsculas).
pub fn booleano(s: &str) -> Option<bool> {
    match s.trim().to_lowercase().as_str() {
        "true" | "sí" | "si" | "yes" | "verdadero" => Some(true),
        "false" | "no" | "falso" => Some(false),
        _ => None,
    }
}

/// Número con separador de miles y `decimales` decimales.
pub fn formatear(n: f64, f: FormatoNum, decimales: usize) -> String {
    let txt = format!("{:.*}", decimales, n.abs());
    let (ent, frac) = match txt.split_once('.') {
        Some((e, f)) => (e, Some(f)),
        None => (txt.as_str(), None),
    };
    let (mil, dec) = match f {
        FormatoNum::PuntoMiles => ('.', ','),
        FormatoNum::ComaMiles => (',', '.'),
    };
    let mut out = String::new();
    if n < 0.0 && txt.bytes().any(|b| b.is_ascii_digit() && b != b'0') {
        out.push('-');
    }
    for (i, c) in ent.chars().enumerate() {
        if i > 0 && (ent.len() - i) % 3 == 0 {
            out.push(mil);
        }
        out.push(c);
    }
    if let Some(fr) = frac {
        out.push(dec);
        out.push_str(fr);
    }
    out
}

/// Fecha (días desde 1970) como `AAAA-MM-DD` y, si tiene hora, `HH:MM`.
pub fn fecha_texto(dias: f64) -> String {
    let d = dias.floor();
    let (y, m, dd) = civil_de_dias(d as i64);
    let seg = ((dias - d) * 86400.0).round() as i64;
    if seg > 0 {
        format!("{y:04}-{m:02}-{dd:02} {:02}:{:02}", seg / 3600, seg % 3600 / 60)
    } else {
        format!("{y:04}-{m:02}-{dd:02}")
    }
}

/// Tipo y separador decimal de cada columna de una tabla, con una muestra de las primeras 1000 filas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TiposColumna {
    pub tipos: Vec<Tipo>,
    pub seps: Vec<u8>,
}

impl TiposColumna {
    pub const MUESTRA: u64 = 1000;

    pub fn calcular(f: &mut dyn crate::tabla::Fuente) -> Self {
        let filas = f.filas().unwrap_or(Self::MUESTRA).min(Self::MUESTRA);
        let mut t = TiposColumna::default();
        for c in 0..f.columnas() {
            let vals: Vec<String> = (0..filas).map(|i| f.celda(i, c).into_owned()).collect();
            let sep = separador_decimal(vals.iter().map(String::as_str));
            t.tipos.push(detectar(vals.iter().map(String::as_str), sep));
            t.seps.push(sep);
        }
        t
    }

    pub fn tipo(&self, col: usize) -> Tipo {
        self.tipos.get(col).copied().unwrap_or(Tipo::Texto)
    }

    pub fn sep(&self, col: usize) -> u8 {
        self.seps.get(col).copied().unwrap_or(b'.')
    }

    /// Valor numérico de una celda según el tipo de su columna (fechas en días), si lo tiene.
    pub fn valor_numerico(&self, col: usize, v: &str) -> Option<f64> {
        match self.tipo(col) {
            Tipo::Fecha => fecha(v),
            _ => numero(v, self.sep(col)),
        }
    }
}

fn bisiesto(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn dias_del_mes(y: i64, m: i64) -> i64 {
    match m {
        2 if bisiesto(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Días desde 1970-01-01 (algoritmo de Howard Hinnant).
pub fn dias_civiles(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_de_dias(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn numeros() {
        assert_eq!(numero("1.234.567,89", b','), Some(1234567.89));
        assert_eq!(numero("1,234,567.89", b'.'), Some(1234567.89));
        assert_eq!(numero("$ 45.000", b','), Some(45000.0));
        assert_eq!(numero("-3,5", b','), Some(-3.5));
        assert_eq!(numero("+7", b'.'), Some(7.0));
        assert_eq!(numero("12%", b'.'), Some(12.0));
        assert_eq!(numero("abc", b'.'), None);
        assert_eq!(numero("", b'.'), None);
        assert_eq!(numero("1-2", b'.'), None);
        assert_eq!(numero("2026-01-01", b'.'), None);
        assert_eq!(numero("1e3", b'.'), Some(1000.0));
    }

    #[test]
    fn separador() {
        assert_eq!(separador_decimal(["1,5", "2,25"].into_iter()), b',');
        assert_eq!(separador_decimal(["1.234.000", "2.000"].into_iter()), b',');
        assert_eq!(separador_decimal(["1.5", "2.25"].into_iter()), b'.');
        assert_eq!(separador_decimal(["1,234,000", "12"].into_iter()), b'.');
        assert_eq!(separador_decimal(["1.234,5"].into_iter()), b',');
        assert_eq!(separador_decimal(["10", "20"].into_iter()), b'.');
    }

    #[test]
    fn fechas() {
        assert_eq!(fecha("1970-01-02"), Some(1.0));
        assert_eq!(fecha("2026-12-17"), fecha("17/12/2026"));
        assert!(fecha("2026-12-17T08:30").unwrap() > fecha("2026-12-17").unwrap());
        assert_eq!(fecha("2026-12-17 12:00:00").unwrap() - fecha("2026-12-17").unwrap(), 0.5);
        assert_eq!(fecha("2026-13-01"), None);
        assert_eq!(fecha("hola"), None);
        assert_eq!(fecha_texto(fecha("2026-02-28").unwrap()), "2026-02-28");
        assert_eq!(fecha_texto(fecha("2026-02-28 08:05").unwrap()), "2026-02-28 08:05");
    }

    #[test]
    fn booleanos() {
        assert_eq!(booleano("TRUE"), Some(true));
        assert_eq!(booleano("Sí"), Some(true));
        assert_eq!(booleano("no"), Some(false));
        assert_eq!(booleano("1"), None);
    }

    #[test]
    fn detectar_tipos() {
        assert_eq!(detectar(["1", "2", "30"].into_iter(), b'.'), Tipo::Entero);
        assert_eq!(detectar(["1.5", "2", "30"].into_iter(), b'.'), Tipo::Decimal);
        assert_eq!(detectar(["45.000", "1.200"].into_iter(), b','), Tipo::Entero);
        assert_eq!(detectar(["2026-01-01", "2026-02-03"].into_iter(), b'.'), Tipo::Fecha);
        assert_eq!(detectar(["true", "false"].into_iter(), b'.'), Tipo::Booleano);
        assert_eq!(detectar(["0", "1", "1", "0"].into_iter(), b'.'), Tipo::Entero);
        assert_eq!(detectar(["Ana", "2"].into_iter(), b'.'), Tipo::Texto);
        assert_eq!(detectar(["", " "].into_iter(), b'.'), Tipo::Vacio);
    }

    #[test]
    fn detectar_tolera_tres_por_ciento_raro() {
        let mut v: Vec<String> = (0..97).map(|i| format!("{i}.5")).collect();
        v.extend(["n/a", "?", "-"].map(String::from));
        assert_eq!(detectar(v.iter().map(String::as_str), b'.'), Tipo::Decimal);
    }

    #[test]
    fn formato() {
        assert_eq!(formatear(1234.5, FormatoNum::PuntoMiles, 2), "1.234,50");
        assert_eq!(formatear(1234.5, FormatoNum::ComaMiles, 2), "1,234.50");
        assert_eq!(formatear(-1234567.0, FormatoNum::PuntoMiles, 0), "-1.234.567");
        assert_eq!(formatear(12.0, FormatoNum::ComaMiles, 1), "12.0");
    }
}
