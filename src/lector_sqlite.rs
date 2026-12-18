//! Bases SQLite (.db, .sqlite…), solo lectura. Cada tabla o vista es una «hoja». No se carga la tabla entera:
//! se guarda el rowid de cada fila (8 bytes por fila) y las filas se traen por tramos al verlas. Las vistas y las
//! tablas WITHOUT ROWID se leen por posición (LIMIT/OFFSET).

use crate::tabla::{encabezados_unicos, Fuente};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Filas por tramo leído.
const TRAMO: u64 = 256;
/// Tramos guardados (unas 16 000 filas).
const TRAMOS: usize = 64;

/// ¿Es una base SQLite? (por los primeros bytes: «SQLite format 3\0»).
pub fn es_sqlite(ruta: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 16];
    std::fs::File::open(ruta).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"SQLite format 3\0"
}

fn abrir_conexion(ruta: &Path) -> io::Result<Connection> {
    // Solo lectura: Tabula nunca escribe en la base (ni crea el diario).
    Connection::open_with_flags(ruta, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI).map_err(io::Error::other)
}

fn citar(nombre: &str) -> String {
    format!("\"{}\"", nombre.replace('"', "\"\""))
}

/// Tablas y vistas de la base (sin las internas de SQLite), en orden alfabético; `true` si es una vista.
pub fn tablas(ruta: &Path) -> io::Result<Vec<(String, bool)>> {
    let c = abrir_conexion(ruta)?;
    let mut st = c
        .prepare("SELECT name, type = 'view' FROM sqlite_master WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' ORDER BY name COLLATE NOCASE")
        .map_err(io::Error::other)?;
    let v = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))).map_err(io::Error::other)?.collect::<Result<Vec<_>, _>>().map_err(io::Error::other)?;
    Ok(v)
}

/// Un valor como texto: NULL vacío, reales sin «.0» de más, blobs como «‹blob N bytes›».
fn texto(v: ValueRef<'_>) -> String {
    match v {
        ValueRef::Null => String::new(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{f:.0}")
            } else {
                f.to_string()
            }
        }
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
        ValueRef::Blob(b) => format!("‹blob {} bytes›", b.len()),
    }
}

pub struct TablaSqlite {
    ruta: PathBuf,
    tabla: String,
    con: Connection,
    encabezados: Vec<String>,
    /// rowid de cada fila, en orden (`None`: vista o tabla sin rowid, se lee por posición).
    ids: Option<Arc<Vec<i64>>>,
    filas: u64,
    cache: VecDeque<(u64, Vec<Vec<String>>)>,
}

impl TablaSqlite {
    pub fn abrir(ruta: &Path, tabla: &str) -> io::Result<Self> {
        let con = abrir_conexion(ruta)?;
        let q = citar(tabla);
        let encabezados = {
            let st = con.prepare(&format!("SELECT * FROM {q} LIMIT 0")).map_err(io::Error::other)?;
            let crudos: Vec<String> = st.column_names().map(|s| s.to_string()).collect();
            let n = crudos.len();
            encabezados_unicos(crudos, n)
        };
        // Con rowid: la lista de rowids. Sin rowid (vista, WITHOUT ROWID): solo la cuenta.
        let ids = match con.prepare(&format!("SELECT rowid FROM {q} ORDER BY rowid")) {
            Ok(mut st) => {
                let v: Result<Vec<i64>, _> = st.query_map([], |r| r.get(0)).map_err(io::Error::other)?.collect();
                Some(Arc::new(v.map_err(io::Error::other)?))
            }
            Err(_) => None,
        };
        let filas = match &ids {
            Some(v) => v.len() as u64,
            None => con.query_row(&format!("SELECT COUNT(*) FROM {q}"), [], |r| r.get::<_, i64>(0)).map_err(io::Error::other)? as u64,
        };
        Ok(TablaSqlite { ruta: ruta.to_path_buf(), tabla: tabla.to_string(), con, encabezados, ids, filas, cache: VecDeque::new() })
    }

    pub fn tabla(&self) -> &str {
        &self.tabla
    }

    /// Las filas del tramo `t` (desde la fila `t * TRAMO`).
    fn tramo(&mut self, t: u64) -> Option<usize> {
        if let Some(i) = self.cache.iter().position(|(k, _)| *k == t) {
            return Some(i);
        }
        let desde = t * TRAMO;
        if desde >= self.filas {
            return None;
        }
        let hasta = (desde + TRAMO).min(self.filas);
        let q = citar(&self.tabla);
        let n = self.encabezados.len();
        let leer = |st: &mut rusqlite::Statement<'_>, p: &[&dyn rusqlite::ToSql]| -> Option<Vec<Vec<String>>> {
            let mut filas = Vec::new();
            let mut rs = st.query(p).ok()?;
            while let Ok(Some(r)) = rs.next() {
                filas.push((0..n).map(|c| r.get_ref(c).map(texto).unwrap_or_default()).collect());
            }
            Some(filas)
        };
        let filas = match &self.ids {
            Some(ids) => {
                let (a, b) = (ids[desde as usize], ids[hasta as usize - 1]);
                let mut st = self.con.prepare_cached(&format!("SELECT * FROM {q} WHERE rowid BETWEEN ?1 AND ?2 ORDER BY rowid")).ok()?;
                leer(&mut st, &[&a, &b])?
            }
            None => {
                let mut st = self.con.prepare_cached(&format!("SELECT * FROM {q} LIMIT ?1 OFFSET ?2")).ok()?;
                leer(&mut st, &[&(TRAMO as i64), &(desde as i64)])?
            }
        };
        if self.cache.len() == TRAMOS {
            self.cache.pop_back();
        }
        self.cache.push_front((t, filas));
        Some(0)
    }
}

impl Fuente for TablaSqlite {
    fn columnas(&self) -> usize {
        self.encabezados.len()
    }
    fn filas(&self) -> Option<u64> {
        Some(self.filas)
    }
    fn encabezado(&self, col: usize) -> &str {
        self.encabezados.get(col).map(String::as_str).unwrap_or("")
    }
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str> {
        let Some(i) = self.tramo(fila / TRAMO) else { return Cow::Borrowed("") };
        let f = (fila % TRAMO) as usize;
        match self.cache[i].1.get(f).and_then(|r| r.get(col)) {
            Some(v) => Cow::Borrowed(v.as_str()),
            None => Cow::Borrowed(""),
        }
    }
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool) {
        let q = citar(&self.tabla);
        let orden = if self.ids.is_some() { " ORDER BY rowid" } else { "" };
        let Ok(mut st) = self.con.prepare(&format!("SELECT * FROM {q}{orden}")) else { return };
        let n = self.encabezados.len();
        let Ok(mut rs) = st.query([]) else { return };
        let mut i = 0u64;
        while let Ok(Some(r)) = rs.next() {
            let fila: Vec<Cow<'_, str>> = (0..n).map(|c| Cow::Owned(r.get_ref(c).map(texto).unwrap_or_default())).collect();
            if !f(i, &fila) {
                return;
            }
            i += 1;
        }
    }
    fn editable(&self) -> bool {
        false
    }
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>> {
        Ok(Box::new(TablaSqlite {
            ruta: self.ruta.clone(),
            tabla: self.tabla.clone(),
            con: abrir_conexion(&self.ruta)?,
            encabezados: self.encabezados.clone(),
            ids: self.ids.clone(),
            filas: self.filas,
            cache: VecDeque::new(),
        }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn base() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("prueba.db");
        let c = Connection::open(&ruta).unwrap();
        c.execute_batch(
            "CREATE TABLE ventas (id INTEGER PRIMARY KEY AUTOINCREMENT, ciudad TEXT, monto REAL, foto BLOB, nota TEXT);
             CREATE TABLE \"mis datos\" (\"código\" TEXT PRIMARY KEY, n INTEGER) WITHOUT ROWID;
             CREATE VIEW caras AS SELECT ciudad, monto FROM ventas WHERE monto > 100;",
        )
        .unwrap();
        let tx = c.unchecked_transaction().unwrap();
        for i in 0..1000 {
            let ciudad = ["Bogotá", "Cali", "Medellín"][i % 3];
            tx.execute("INSERT INTO ventas (ciudad, monto, foto, nota) VALUES (?1, ?2, ?3, ?4)", rusqlite::params![ciudad, i as f64 * 0.5, vec![1u8, 2, 3], if i % 10 == 0 { None } else { Some(format!("n{i}")) }]).unwrap();
        }
        tx.execute("DELETE FROM ventas WHERE id IN (5, 6, 7)", []).unwrap();
        for k in ["b", "a", "c"] {
            tx.execute("INSERT INTO \"mis datos\" VALUES (?1, 1)", [k]).unwrap();
        }
        tx.commit().unwrap();
        (dir, ruta)
    }

    #[test]
    fn reconoce_sqlite_y_lista_tablas() {
        let (dir, ruta) = base();
        assert!(es_sqlite(&ruta));
        let csv = dir.path().join("x.db");
        std::fs::write(&csv, "a,b\n1,2\n").unwrap();
        assert!(!es_sqlite(&csv));
        // Sin sqlite_sequence (interna de AUTOINCREMENT); las vistas marcadas.
        assert_eq!(tablas(&ruta).unwrap(), vec![("caras".to_string(), true), ("mis datos".to_string(), false), ("ventas".to_string(), false)]);
    }

    #[test]
    fn lee_valores_por_tramos_con_huecos_de_rowid() {
        let (_d, ruta) = base();
        let mut t = TablaSqlite::abrir(&ruta, "ventas").unwrap();
        assert_eq!(t.columnas(), 5);
        assert_eq!(t.filas(), Some(997));
        assert_eq!(t.encabezado(1), "ciudad");
        assert_eq!(t.celda(0, 0), "1");
        assert_eq!(t.celda(0, 4), ""); // NULL
        assert_eq!(t.celda(3, 2), "1.5");
        assert_eq!(t.celda(4, 0), "8"); // después del hueco 5–7
        assert_eq!(t.celda(4, 2), "3.5");
        assert_eq!(t.celda(2, 3), "‹blob 3 bytes›");
        assert_eq!(t.celda(996, 0), "1000");
        assert_eq!(t.celda(997, 0), "");
        // Saltando de un tramo a otro.
        let mut otro = t.otro_lector().unwrap();
        assert_eq!(t.celda(600, 1).into_owned(), otro.celda(600, 1).into_owned());
    }

    #[test]
    fn vistas_y_tablas_sin_rowid() {
        let (_d, ruta) = base();
        let v = TablaSqlite::abrir(&ruta, "caras").unwrap();
        assert_eq!(v.columnas(), 2);
        // monto = i × 0,5 > 100 → i de 201 a 999 (las borradas, i = 4–6, no entran).
        assert_eq!(v.filas(), Some(799));
        let mut m = TablaSqlite::abrir(&ruta, "mis datos").unwrap();
        assert_eq!(m.encabezado(0), "código");
        assert_eq!((m.celda(0, 0).into_owned(), m.celda(2, 0).into_owned()), ("a".to_string(), "c".to_string()));
    }

    #[test]
    fn recorrer_y_filtrar_como_un_csv() {
        let (_d, ruta) = base();
        let mut t = TablaSqlite::abrir(&ruta, "ventas").unwrap();
        let mut n = 0;
        let mut ultimo = String::new();
        t.recorrer(&mut |i, f| {
            assert_eq!(i, n);
            n += 1;
            ultimo = f[0].to_string();
            true
        });
        assert_eq!((n, ultimo.as_str()), (997, "1000"));
        // Las consultas de siempre funcionan sobre la tabla.
        let tipos = crate::tipos::TiposColumna::calcular(&mut t);
        let dir = tempfile::tempdir().unwrap();
        let q = crate::consulta::Consulta { filtros: vec![crate::consulta::Filtro::Contiene { col: 1, texto: "cali".into() }], ..Default::default() };
        let cancelar = std::sync::atomic::AtomicBool::new(false);
        let cx = crate::consulta::Contexto { tipos: &tipos, limite: 1 << 30, temporal: dir.path(), cancelar: &cancelar, progreso: &|_| {} };
        let v = crate::consulta::ejecutar(&mut t, &q, &cx).unwrap();
        // Cali es i % 3 == 1 (333 filas), menos la borrada con i = 4 (id 5).
        assert_eq!(v.total(997), 332);
    }

    #[test]
    fn nunca_modifica_la_base() {
        let (_d, ruta) = base();
        let antes = std::fs::read(&ruta).unwrap();
        let fecha = std::fs::metadata(&ruta).unwrap().modified().unwrap();
        let mut t = TablaSqlite::abrir(&ruta, "ventas").unwrap();
        let _ = t.celda(500, 1);
        t.recorrer(&mut |_, _| true);
        drop(t);
        assert_eq!(std::fs::read(&ruta).unwrap(), antes);
        assert_eq!(std::fs::metadata(&ruta).unwrap().modified().unwrap(), fecha);
        // Y no se puede escribir con esa conexión.
        assert!(abrir_conexion(&ruta).unwrap().execute("DELETE FROM ventas", []).is_err());
    }
}
