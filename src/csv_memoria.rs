//! CSV leído entero en memoria (si pesa menos que el límite). Se guarda el texto en UTF-8 y dónde empieza
//! cada fila; los campos se cortan al pedirlos.

use crate::dialecto::Dialecto;
use crate::filas::{self, EstadoComillas};
use crate::tabla::{encabezados_unicos, Fuente};
use std::borrow::Cow;
use std::io;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
pub struct CsvMemoria {
    texto: Arc<str>,
    /// Inicio de cada fila del texto, encabezado incluido.
    inicios: Arc<Vec<u64>>,
    d: Dialecto,
    encabezados: Arc<Vec<String>>,
    /// 1 si la primera fila es el encabezado.
    primera: usize,
}

impl CsvMemoria {
    pub fn abrir(ruta: &Path, d: Dialecto) -> io::Result<Self> {
        Ok(Self::desde_bytes(std::fs::read(ruta)?, d))
    }

    pub fn desde_bytes(bytes: Vec<u8>, mut d: Dialecto) -> Self {
        use crate::dialecto::Codificacion;
        let texto: String = match d.codificacion {
            Codificacion::Utf8 | Codificacion::Utf8Bom => {
                let mut b = bytes;
                if b.starts_with(b"\xEF\xBB\xBF") {
                    b.drain(..3);
                }
                match String::from_utf8(b) {
                    Ok(t) => t,
                    // La muestra parecía UTF-8 pero el archivo entero no lo es: es ANSI. Leerlo «con pérdida» y
                    // guardarlo después cambiaría cada tilde por «�» en todo el archivo.
                    Err(e) if d.codificacion == Codificacion::Utf8 => {
                        d.codificacion = Codificacion::Windows1252;
                        encoding_rs::WINDOWS_1252.decode_without_bom_handling(e.as_bytes()).0.into_owned()
                    }
                    Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
                }
            }
            c => crate::texto::a_utf8(&bytes, c).into_owned(),
        };
        let mut inicios = Vec::new();
        filas::indexar(texto.as_bytes(), &d, 1, 0, &mut inicios, &mut EstadoComillas::default());
        let b = texto.as_bytes();
        let columnas = inicios.iter().map(|&i| filas::campos(&b[i as usize..filas::fin_de_fila(b, i as usize, &d)], &d).len()).max().unwrap_or(0);
        let primera = usize::from(d.encabezado && !inicios.is_empty());
        let crudos = if primera == 1 {
            let i = inicios[0] as usize;
            let f = &texto[i..filas::fin_de_fila(b, i, &d)];
            filas::campos(f.as_bytes(), &d).into_iter().map(|r| filas::valor(&f[r], d.comillas).into_owned()).collect()
        } else {
            Vec::new()
        };
        CsvMemoria { encabezados: Arc::new(encabezados_unicos(crudos, columnas)), texto: Arc::from(texto), inicios: Arc::new(inicios), d, primera }
    }

    pub fn texto(&self) -> &Arc<str> {
        &self.texto
    }

    pub fn dialecto(&self) -> &Dialecto {
        &self.d
    }

    /// Rango de una fila de datos en el texto, sin su salto de línea.
    pub fn rango_fila(&self, fila: u64) -> Option<Range<usize>> {
        let i = *self.inicios.get(fila as usize + self.primera)? as usize;
        Some(i..filas::fin_de_fila(self.texto.as_bytes(), i, &self.d))
    }

    /// Rango crudo (con comillas) de una celda de datos en el texto.
    pub fn rango_celda(&self, fila: u64, col: usize) -> Option<Range<usize>> {
        let f = self.rango_fila(fila)?;
        let r = filas::campos(&self.texto.as_bytes()[f.clone()], &self.d).into_iter().nth(col)?;
        Some(f.start + r.start..f.start + r.end)
    }

    /// ¿Esta columna usa comillas en alguna de las primeras filas? (para escribir igual una celda editada).
    pub fn columna_con_comillas(&self, col: usize) -> bool {
        (0..self.inicios.len().saturating_sub(self.primera).min(200) as u64)
            .filter_map(|f| self.rango_celda(f, col))
            .any(|r| self.texto.as_bytes().get(r.start) == Some(&self.d.comillas))
    }
}

impl Fuente for CsvMemoria {
    fn columnas(&self) -> usize {
        self.encabezados.len()
    }
    fn filas(&self) -> Option<u64> {
        Some((self.inicios.len() - self.primera) as u64)
    }
    fn encabezado(&self, col: usize) -> &str {
        self.encabezados.get(col).map(String::as_str).unwrap_or("")
    }
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str> {
        match self.rango_celda(fila, col) {
            Some(r) => filas::valor(&self.texto[r], self.d.comillas),
            None => Cow::Borrowed(""),
        }
    }
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool) {
        let n = self.columnas();
        let b = self.texto.as_bytes();
        let mut v: Vec<Cow<str>> = Vec::with_capacity(n);
        for (k, &i) in self.inicios[self.primera..].iter().enumerate() {
            let i = i as usize;
            let fila = &b[i..filas::fin_de_fila(b, i, &self.d)];
            v.clear();
            for r in filas::campos(fila, &self.d) {
                v.push(filas::valor(&self.texto[i + r.start..i + r.end], self.d.comillas));
            }
            v.resize(n, Cow::Borrowed(""));
            if !f(k as u64, &v) {
                return;
            }
        }
    }
    fn editable(&self) -> bool {
        true
    }
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>> {
        Ok(Box::new(self.clone()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ansi_detectado_como_utf8_no_se_corrompe() {
        // 70 KB de ASCII y después «José» en Windows-1252: la muestra de 64 KB parece UTF-8.
        let mut bytes = b"a,b\n".to_vec();
        while bytes.len() < 70_000 {
            bytes.extend_from_slice(b"x,y\n");
        }
        bytes.extend_from_slice(b"Jos\xe9,1\n");
        let d = crate::dialecto::detectar(&bytes[..65_536]);
        assert_eq!(d.codificacion, crate::dialecto::Codificacion::Utf8);
        let m = CsvMemoria::desde_bytes(bytes.clone(), d);
        assert_eq!(m.dialecto().codificacion, crate::dialecto::Codificacion::Windows1252);
        assert!(m.texto().contains("José"));
        assert_eq!(crate::guardar::bytes_memoria(&m, &crate::guardar::Ediciones::default()), bytes);
    }
    use crate::dialecto::detectar;

    fn de(t: &str) -> CsvMemoria {
        CsvMemoria::desde_bytes(t.as_bytes().to_vec(), detectar(t.as_bytes()))
    }

    fn ejemplo(n: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos").join(n)
    }

    #[test]
    fn lee_ventas() {
        let b = std::fs::read(ejemplo("ventas.csv")).unwrap();
        let mut t = CsvMemoria::abrir(&ejemplo("ventas.csv"), detectar(&b)).unwrap();
        assert_eq!(t.filas(), Some(200));
        assert_eq!(t.columnas(), 8);
        assert_eq!(t.encabezado(3), "monto_cop");
        assert!(t.celda(0, 0).starts_with("2026-01"));
    }

    #[test]
    fn lee_ansi_punto_y_coma() {
        let b = std::fs::read(ejemplo("puntoycoma_ansi.csv")).unwrap();
        let mut t = CsvMemoria::abrir(&ejemplo("puntoycoma_ansi.csv"), detectar(&b)).unwrap();
        assert_eq!(t.columnas(), 5);
        assert_eq!(t.encabezado(1), "Descripción");
        assert_eq!(t.filas(), Some(60));
        assert!(!t.celda(59, 4).is_empty());
    }

    #[test]
    fn sin_encabezado_nombra_columnas() {
        let t = de("1,2,3\n4,5,6\n");
        assert_eq!(t.encabezado(0), "columna_1");
        assert_eq!(t.encabezado(2), "columna_3");
        assert_eq!(t.filas(), Some(2));
    }

    #[test]
    fn encabezados_unicos() {
        let t = de("monto,monto,\n1,2,3\n");
        assert_eq!((t.encabezado(0), t.encabezado(1), t.encabezado(2)), ("monto", "monto_2", "columna_3"));
    }

    #[test]
    fn filas_desparejas_rellenan() {
        let mut t = de("a,b,c\n1,2\n1,2,3,4,5\n");
        assert_eq!(t.columnas(), 5);
        assert_eq!(t.encabezado(4), "columna_5");
        assert_eq!(t.celda(0, 3), "");
        assert_eq!(t.celda(1, 4), "5");
        t.recorrer(&mut |_, f| {
            assert_eq!(f.len(), 5);
            true
        });
    }

    #[test]
    fn vacio_cero_filas() {
        let t = de("");
        assert_eq!(t.filas(), Some(0));
        assert_eq!(t.columnas(), 0);
    }

    #[test]
    fn solo_encabezado() {
        let t = de("a,b\n");
        assert_eq!(t.filas(), Some(0));
        assert_eq!(t.columnas(), 2);
    }

    #[test]
    fn una_columna() {
        let mut t = de("nombre\nAna\nLuis\n");
        assert_eq!(t.columnas(), 1);
        assert_eq!(t.celda(1, 0), "Luis");
    }

    #[test]
    fn rango_celda_apunta_al_crudo() {
        let t = de("a,b\n1,\"x, y\"\n");
        let r = t.rango_celda(0, 1).unwrap();
        assert_eq!(&t.texto()[r], "\"x, y\"");
        assert!(t.columna_con_comillas(1));
        assert!(!t.columna_con_comillas(0));
    }

    #[test]
    fn otro_lector_ve_lo_mismo() {
        let mut t = de("a,b\n1,2\n3,4\n");
        let mut o = t.otro_lector().unwrap();
        assert_eq!(o.celda(1, 1), t.celda(1, 1));
        assert_eq!(o.filas(), t.filas());
    }

    #[test]
    fn utf16_se_lee() {
        let mut b = vec![0xFF, 0xFE];
        for u in "a;b\r\nñ;2\r\n".encode_utf16() {
            b.extend(u.to_le_bytes());
        }
        let mut t = CsvMemoria::desde_bytes(b.clone(), detectar(&b));
        assert_eq!(t.celda(0, 0), "ñ");
    }
}
