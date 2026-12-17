//! Lo que la ventana necesita de cualquier tabla (CSV en memoria, CSV por partes, Excel, Parquet).

use std::borrow::Cow;
use std::io;
use std::sync::Arc;

pub trait Fuente: Send {
    fn columnas(&self) -> usize;
    /// `None` mientras se indexa (modo por partes).
    fn filas(&self) -> Option<u64>;
    fn encabezado(&self, col: usize) -> &str;
    /// Valor de una celda de datos (la fila 0 es la primera después del encabezado); "" si no existe.
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str>;
    /// Recorre todas las filas en orden; `f` devuelve `false` para cancelar.
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool);
    fn editable(&self) -> bool;
    /// Un lector independiente de los mismos datos, para el hilo de trabajo.
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>>;
}

/// Tabla ya leída entera (Excel, Parquet). Solo lectura.
#[derive(Clone, Default)]
pub struct TablaFija {
    pub encabezados: Arc<Vec<String>>,
    pub filas: Arc<Vec<Vec<String>>>,
}

impl TablaFija {
    pub fn nueva(encabezados: Vec<String>, filas: Vec<Vec<String>>) -> Self {
        let columnas = filas.iter().map(Vec::len).max().unwrap_or(0).max(encabezados.len());
        TablaFija { encabezados: Arc::new(encabezados_unicos(encabezados, columnas)), filas: Arc::new(filas) }
    }
}

impl Fuente for TablaFija {
    fn columnas(&self) -> usize {
        self.encabezados.len()
    }
    fn filas(&self) -> Option<u64> {
        Some(self.filas.len() as u64)
    }
    fn encabezado(&self, col: usize) -> &str {
        self.encabezados.get(col).map(String::as_str).unwrap_or("")
    }
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str> {
        Cow::Borrowed(self.filas.get(fila as usize).and_then(|f| f.get(col)).map(String::as_str).unwrap_or(""))
    }
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool) {
        let n = self.columnas();
        let mut v: Vec<Cow<str>> = Vec::with_capacity(n);
        for (i, fila) in self.filas.iter().enumerate() {
            v.clear();
            v.extend((0..n).map(|c| Cow::Borrowed(fila.get(c).map(String::as_str).unwrap_or(""))));
            if !f(i as u64, &v) {
                return;
            }
        }
    }
    fn editable(&self) -> bool {
        false
    }
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>> {
        Ok(Box::new(self.clone()))
    }
}

/// Encabezados sin repetir ni vacíos: `["monto","monto",""]` → `["monto","monto_2","columna_3"]`. Si hay más
/// columnas que encabezados, las que faltan son `columna_N`.
pub fn encabezados_unicos(crudos: Vec<String>, columnas: usize) -> Vec<String> {
    let mut usados = std::collections::HashSet::new();
    let mut v = Vec::with_capacity(columnas);
    for i in 0..columnas.max(crudos.len()) {
        let base = crudos.get(i).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("columna_{}", i + 1));
        let mut nombre = base.clone();
        let mut n = 2;
        while usados.contains(&nombre) {
            nombre = format!("{base}_{n}");
            n += 1;
        }
        usados.insert(nombre.clone());
        v.push(nombre);
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encabezados_unicos_sin_repetir() {
        let v = encabezados_unicos(vec!["monto".into(), "monto".into(), "".into()], 3);
        assert_eq!(v, vec!["monto", "monto_2", "columna_3"]);
        let v = encabezados_unicos(vec!["a".into(), "a_2".into(), "a".into()], 4);
        assert_eq!(v, vec!["a", "a_2", "a_3", "columna_4"]);
        let v = encabezados_unicos(vec![" x ".into()], 1);
        assert_eq!(v, vec!["x"]);
    }

    #[test]
    fn tabla_fija_rellena() {
        let mut t = TablaFija::nueva(vec!["a".into()], vec![vec!["1".into(), "2".into()], vec![]]);
        assert_eq!(t.columnas(), 2);
        assert_eq!(t.encabezado(1), "columna_2");
        assert_eq!(t.celda(1, 0), "");
        assert_eq!(t.celda(0, 1), "2");
        let mut n = 0;
        t.recorrer(&mut |_, f| {
            assert_eq!(f.len(), 2);
            n += 1;
            true
        });
        assert_eq!(n, 2);
        assert!(!t.editable());
    }
}
