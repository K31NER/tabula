//! Cómo está escrito el archivo: delimitador, comillas, si la primera fila es encabezado, codificación y fin de
//! línea. Se adivina con una muestra del principio (64 KiB) y el usuario lo puede corregir.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Codificacion {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

impl Codificacion {
    pub fn nombre(self) -> &'static str {
        match self {
            Codificacion::Utf8 => "UTF-8",
            Codificacion::Utf8Bom => "UTF-8 con BOM",
            Codificacion::Utf16Le => "UTF-16 LE",
            Codificacion::Utf16Be => "UTF-16 BE",
            Codificacion::Windows1252 => "ANSI (Windows-1252)",
        }
    }
    pub fn es_utf16(self) -> bool {
        matches!(self, Codificacion::Utf16Le | Codificacion::Utf16Be)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FinLinea {
    Lf,
    CrLf,
    Cr,
}

impl FinLinea {
    pub fn texto(self) -> &'static str {
        match self {
            FinLinea::Lf => "\n",
            FinLinea::CrLf => "\r\n",
            FinLinea::Cr => "\r",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Dialecto {
    pub delimitador: u8,
    pub comillas: u8,
    pub encabezado: bool,
    pub codificacion: Codificacion,
    pub fin_linea: FinLinea,
}

impl Default for Dialecto {
    fn default() -> Self {
        Dialecto { delimitador: b',', comillas: b'"', encabezado: true, codificacion: Codificacion::Utf8, fin_linea: FinLinea::Lf }
    }
}

/// Nombre del delimitador para la barra de estado.
pub fn nombre_delimitador(d: u8) -> &'static str {
    match d {
        b',' => "Coma",
        b';' => "Punto y coma",
        b'\t' => "Tabulación",
        b'|' => "Barra",
        _ => "Otro",
    }
}

/// Adivina el dialecto con los primeros bytes del archivo.
pub fn detectar(muestra: &[u8]) -> Dialecto {
    let codificacion = detectar_codificacion(muestra);
    let texto = crate::texto::a_utf8(muestra, codificacion);
    let fin_linea = match texto.find(['\r', '\n']) {
        Some(i) if texto[i..].starts_with("\r\n") => FinLinea::CrLf,
        Some(i) if texto.as_bytes()[i] == b'\r' => FinLinea::Cr,
        _ => FinLinea::Lf,
    };
    // Los registros completos de la muestra (el último puede estar cortado si la muestra no es todo el archivo).
    let mut registros = registros(&texto, 60);
    if registros.len() > 2 && !texto.ends_with(['\n', '\r']) {
        registros.pop();
    }
    let mut mejor = (b',', 0usize, 0usize); // delimitador, filas que coinciden, campos
    for &d in &[b',', b';', b'\t', b'|'] {
        let cuentas: Vec<usize> = registros.iter().map(|r| campos(r, d as char).len()).collect();
        let Some(moda) = moda(&cuentas) else { continue };
        if moda < 2 {
            continue;
        }
        let coinciden = cuentas.iter().filter(|&&c| c == moda).count();
        if (coinciden, moda) > (mejor.1, mejor.2) {
            mejor = (d, coinciden, moda);
        }
    }
    let delimitador = mejor.0;
    let encabezado = match registros.first() {
        Some(r) => {
            let celdas = campos(r, delimitador as char);
            !celdas.iter().any(|c| parece_numero(c)) && celdas.iter().any(|c| !c.trim().is_empty())
        }
        None => true,
    };
    Dialecto { delimitador, comillas: b'"', encabezado, codificacion, fin_linea }
}

fn detectar_codificacion(m: &[u8]) -> Codificacion {
    if m.starts_with(b"\xEF\xBB\xBF") {
        return Codificacion::Utf8Bom;
    }
    if m.starts_with(b"\xFF\xFE") {
        return Codificacion::Utf16Le;
    }
    if m.starts_with(b"\xFE\xFF") {
        return Codificacion::Utf16Be;
    }
    match std::str::from_utf8(m) {
        Ok(_) => Codificacion::Utf8,
        // Un carácter cortado al final de la muestra no cuenta como error.
        Err(e) if e.error_len().is_none() => Codificacion::Utf8,
        Err(_) => Codificacion::Windows1252,
    }
}

/// Registros (filas) del texto, respetando saltos dentro de comillas.
fn registros(t: &str, max: usize) -> Vec<&str> {
    let mut v = Vec::new();
    let (mut dentro, mut ini) = (false, 0);
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() && v.len() < max {
        match b[i] {
            b'"' => dentro = !dentro,
            b'\n' | b'\r' if !dentro => {
                if i > ini {
                    v.push(&t[ini..i]);
                }
                if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                ini = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if v.len() < max && ini < t.len() {
        v.push(&t[ini..]);
    }
    v
}

/// Campos de un registro (sin quitar comillas), cortando solo fuera de comillas.
fn campos(r: &str, d: char) -> Vec<&str> {
    let mut v = Vec::new();
    let (mut dentro, mut ini) = (false, 0);
    for (i, c) in r.char_indices() {
        if c == '"' {
            dentro = !dentro;
        } else if c == d && !dentro {
            v.push(&r[ini..i]);
            ini = i + c.len_utf8();
        }
    }
    v.push(&r[ini..]);
    v
}

fn moda(v: &[usize]) -> Option<usize> {
    let mut cuentas = std::collections::HashMap::new();
    for &x in v {
        *cuentas.entry(x).or_insert(0usize) += 1;
    }
    cuentas.into_iter().max_by_key(|&(x, n)| (n, x)).map(|(x, _)| x)
}

fn parece_numero(c: &str) -> bool {
    let c = c.trim().trim_matches('"');
    c.chars().any(|x| x.is_ascii_digit()) && c.chars().all(|x| x.is_ascii_digit() || ".,-+$%:/ ".contains(x))
}

/// `.tsv` siempre es con tabulación.
pub fn por_extension(ruta: &Path, d: &mut Dialecto) {
    if ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv")) {
        d.delimitador = b'\t';
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn detecta_coma() {
        let d = detectar(b"a,b,c\n1,2,3\n4,5,6\n");
        assert_eq!(d.delimitador, b',');
        assert_eq!(d.fin_linea, FinLinea::Lf);
        assert_eq!(d.codificacion, Codificacion::Utf8);
    }

    #[test]
    fn detecta_punto_y_coma() {
        let d = detectar(b"nombre;precio;stock\nPan;1,5;10\nLeche;2,25;3\nHuevos;0,3;120\n");
        assert_eq!(d.delimitador, b';');
    }

    #[test]
    fn detecta_tab_y_barra() {
        assert_eq!(detectar(b"a\tb\tc\n1\t2\t3\n").delimitador, b'\t');
        assert_eq!(detectar(b"a|b|c\n1|2|3\n4|5|6\n").delimitador, b'|');
    }

    #[test]
    fn coma_dentro_de_comillas_no_cuenta() {
        let d = detectar(b"nombre;nota\n\"Ana\";\"bien, muy bien, excelente\"\n\"Luis\";\"regular, ok\"\n");
        assert_eq!(d.delimitador, b';');
    }

    #[test]
    fn detecta_bom_utf8() {
        assert_eq!(detectar(b"\xEF\xBB\xBFa,b\n1,2\n").codificacion, Codificacion::Utf8Bom);
    }

    #[test]
    fn detecta_utf16le() {
        let mut b = vec![0xFF, 0xFE];
        for u in "a;b\r\n1;2\r\n3;4\r\n".encode_utf16() {
            b.extend(u.to_le_bytes());
        }
        let d = detectar(&b);
        assert_eq!(d.codificacion, Codificacion::Utf16Le);
        assert_eq!(d.delimitador, b';');
        assert_eq!(d.fin_linea, FinLinea::CrLf);
    }

    #[test]
    fn detecta_windows1252() {
        let d = detectar(b"nombre,ciudad\nPe\xF1a,Bogot\xE1\nRu\xEDz,Cali\n");
        assert_eq!(d.codificacion, Codificacion::Windows1252);
    }

    #[test]
    fn detecta_crlf() {
        assert_eq!(detectar(b"a,b\r\n1,2\r\n").fin_linea, FinLinea::CrLf);
    }

    #[test]
    fn una_sola_columna() {
        let d = detectar(b"nombre\nAna\nLuis\n");
        assert_eq!(d.delimitador, b',');
    }

    #[test]
    fn vacio_no_falla() {
        let d = detectar(b"");
        assert_eq!(d.delimitador, b',');
        assert_eq!(d.codificacion, Codificacion::Utf8);
    }

    #[test]
    fn encabezado_si() {
        assert!(detectar(b"fecha,monto\n2026-01-01,100\n2026-01-02,250\n").encabezado);
        assert!(detectar(b"nombre,ciudad\nAna,Cali\nLuis,Pasto\n").encabezado);
    }

    #[test]
    fn encabezado_no() {
        assert!(!detectar(b"1,2,3\n4,5,6\n7,8,9\n").encabezado);
    }

    #[test]
    fn tsv_por_extension() {
        let mut d = Dialecto::default();
        por_extension(Path::new("datos.TSV"), &mut d);
        assert_eq!(d.delimitador, b'\t');
    }
}
