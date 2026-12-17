//! Bytes del archivo ↔ texto UTF-8, según la codificación detectada. La ida y vuelta es exacta: lo que no se
//! editó vuelve a quedar con los mismos bytes.

use crate::dialecto::Codificacion;
use std::borrow::Cow;

/// Texto del archivo en UTF-8, sin BOM.
pub fn a_utf8(bytes: &[u8], c: Codificacion) -> Cow<'_, str> {
    let b = bytes.get(largo_bom(c).min(bytes.len())..).unwrap_or_default();
    let b = if bytes.starts_with(bom(c)) { b } else { bytes };
    match c {
        Codificacion::Utf8 | Codificacion::Utf8Bom => String::from_utf8_lossy(b),
        Codificacion::Utf16Le => encoding_rs::UTF_16LE.decode_without_bom_handling(b).0,
        Codificacion::Utf16Be => encoding_rs::UTF_16BE.decode_without_bom_handling(b).0,
        Codificacion::Windows1252 => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0,
    }
}

fn bom(c: Codificacion) -> &'static [u8] {
    match c {
        Codificacion::Utf8Bom => b"\xEF\xBB\xBF",
        Codificacion::Utf16Le => b"\xFF\xFE",
        Codificacion::Utf16Be => b"\xFE\xFF",
        _ => b"",
    }
}

/// Bytes de un pedazo de texto, sin BOM (para reemplazar una parte del archivo).
pub fn codificar(s: &str, c: Codificacion) -> Vec<u8> {
    match c {
        Codificacion::Utf8 | Codificacion::Utf8Bom => s.as_bytes().to_vec(),
        Codificacion::Utf16Le => s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        Codificacion::Utf16Be => s.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        Codificacion::Windows1252 => encoding_rs::WINDOWS_1252.encode(s).0.into_owned(),
    }
}

/// ¿El texto se puede escribir en esa codificación sin perder caracteres? (ANSI no tiene emojis ni otros
/// alfabetos.)
pub fn cabe(s: &str, c: Codificacion) -> bool {
    match c {
        Codificacion::Windows1252 => !encoding_rs::WINDOWS_1252.encode(s).2,
        _ => true,
    }
}

/// Bytes del archivo entero para guardar, con el BOM de la codificación si lo lleva.
pub fn desde_utf8(s: &str, c: Codificacion) -> Vec<u8> {
    let mut v = bom(c).to_vec();
    v.extend(codificar(s, c));
    v
}

/// Cuántos bytes de BOM tiene el archivo al principio.
pub fn largo_bom(c: Codificacion) -> usize {
    match c {
        Codificacion::Utf8Bom => 3,
        Codificacion::Utf16Le | Codificacion::Utf16Be => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_1252() {
        let b: Vec<u8> = (0x20u8..=0xFF).collect();
        let t = a_utf8(&b, Codificacion::Windows1252);
        assert!(t.contains('ñ'));
        assert_eq!(desde_utf8(&t, Codificacion::Windows1252), b);
    }

    #[test]
    fn ida_y_vuelta_utf16() {
        let mut le = vec![0xFF, 0xFE];
        for u in "año;€\r\n".encode_utf16() {
            le.extend(u.to_le_bytes());
        }
        let t = a_utf8(&le, Codificacion::Utf16Le);
        assert_eq!(t, "año;€\r\n");
        assert_eq!(desde_utf8(&t, Codificacion::Utf16Le), le);
        let mut be = vec![0xFE, 0xFF];
        for u in "x,y".encode_utf16() {
            be.extend(u.to_be_bytes());
        }
        assert_eq!(desde_utf8(&a_utf8(&be, Codificacion::Utf16Be), Codificacion::Utf16Be), be);
    }

    #[test]
    fn que_cabe_en_ansi() {
        assert!(cabe("Peña €", Codificacion::Windows1252));
        assert!(!cabe("hola 😀", Codificacion::Windows1252));
        assert!(!cabe("日本", Codificacion::Windows1252));
        assert!(cabe("😀", Codificacion::Utf8));
    }

    #[test]
    fn utf8_con_bom() {
        let b = b"\xEF\xBB\xBFa,b\n";
        let t = a_utf8(b, Codificacion::Utf8Bom);
        assert_eq!(t, "a,b\n");
        assert_eq!(desde_utf8(&t, Codificacion::Utf8Bom), b);
        assert!(matches!(a_utf8(b"a,b", Codificacion::Utf8), Cow::Borrowed(_)));
    }
}
