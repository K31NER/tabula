//! CSV que pesa más que el límite de memoria: se lee por partes. Un hilo arma un índice disperso (el byte donde
//! empieza una de cada 64 filas) y la tabla ya se puede ver mientras tanto. Las celdas se leen de bloques de
//! ~64 MiB alrededor de lo que se pide; se guardan los últimos 3.
//!
//! Solo UTF-8 y Windows-1252 (compatibles con ASCII): un UTF-16 grande se abre en memoria.

use crate::dialecto::{Codificacion, Dialecto};
use crate::filas::{self, EstadoComillas};
use crate::tabla::{encabezados_unicos, Fuente};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

/// Una de cada cuántas filas se anota en el índice.
pub const CADA: usize = 64;
/// Lo que lee el hilo del índice de una vez.
const TROZO_INDICE: usize = 8 << 20;
/// Bloques que se guardan.
const CACHE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progreso {
    Indexando { bytes: u64, total: u64 },
    Listo { filas: u64 },
}

#[derive(Default)]
struct Indice {
    /// Byte de inicio (absoluto) de las filas 0, 64, 128… del archivo (encabezado incluido).
    marcas: Vec<u64>,
    filas: u64,
    max_campos: u32,
    listo: bool,
    tam: u64,
    fecha: Option<SystemTime>,
    /// El índice no pudo terminar (error de lectura).
    error: Option<String>,
    /// Dónde y en qué estado terminó (para seguir con lo que se agregue al final sin empezar de cero).
    fin: u64,
    estado: Option<EstadoComillas>,
}

struct Bloque {
    /// Fila del archivo (encabezado incluido) de la primera fila del bloque.
    primera: u64,
    /// Byte absoluto donde empieza `datos`.
    inicio: u64,
    datos: Vec<u8>,
    /// Inicio de cada fila dentro de `datos`.
    filas: Vec<u32>,
}

impl Bloque {
    fn tiene(&self, fila: u64) -> bool {
        fila >= self.primera && fila < self.primera + self.filas.len() as u64
    }
    fn fila(&self, fila: u64, d: &Dialecto) -> Range<usize> {
        let i = self.filas[(fila - self.primera) as usize] as usize;
        i..filas::fin_de_fila(&self.datos, i, d)
    }
}

pub struct CsvPartes {
    ruta: PathBuf,
    d: Dialecto,
    bloque: u64,
    indice: Arc<RwLock<Indice>>,
    cancelar: Arc<AtomicBool>,
    encabezados: Vec<String>,
    columnas: usize,
    primera: u64,
    cache: VecDeque<Bloque>,
}

fn fecha_y_tam(ruta: &Path) -> (u64, Option<SystemTime>) {
    match std::fs::metadata(ruta) {
        Ok(m) => (m.len(), m.modified().ok()),
        Err(_) => (0, None),
    }
}

fn decodificar(b: &[u8], c: Codificacion) -> Cow<'_, str> {
    match c {
        Codificacion::Windows1252 => encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0,
        _ => String::from_utf8_lossy(b),
    }
}

fn valor_de<'a>(b: &'a [u8], d: &Dialecto) -> Cow<'a, str> {
    match decodificar(b, d.codificacion) {
        Cow::Borrowed(s) => filas::valor(s, d.comillas),
        Cow::Owned(s) => Cow::Owned(filas::valor(&s, d.comillas).into_owned()),
    }
}

impl CsvPartes {
    /// Abre el archivo, lee el encabezado y arranca el hilo del índice. `avisar` se llama desde ese hilo.
    pub fn abrir(ruta: &Path, d: Dialecto, bloque: u64, avisar: Box<dyn Fn(Progreso) + Send>) -> io::Result<Self> {
        if d.codificacion.es_utf16() {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "UTF-16 no se lee por partes"));
        }
        let mut f = File::open(ruta)?;
        let mut cabeza = vec![0u8; 1 << 20];
        let n = leer_todo(&mut f, &mut cabeza)?;
        cabeza.truncate(n);
        let bom = crate::texto::largo_bom(d.codificacion).min(n);
        let cabeza = &cabeza[bom..];
        // Columnas según las primeras filas (se corrige al terminar el índice).
        let mut est = EstadoComillas::default();
        let mut inicios = Vec::new();
        filas::indexar(cabeza, &d, 1, 0, &mut inicios, &mut est);
        let primera = u64::from(d.encabezado && !inicios.is_empty());
        let crudos = if primera == 1 {
            let fin = filas::fin_de_fila(cabeza, 0, &d);
            filas::campos(&cabeza[..fin], &d).into_iter().map(|r| valor_de(&cabeza[r], &d).trim().to_string()).collect()
        } else {
            Vec::new()
        };
        let columnas = est.max_campos as usize;
        let mut p = CsvPartes {
            ruta: ruta.to_path_buf(),
            d,
            bloque: bloque.max(4096),
            indice: Arc::new(RwLock::new(Indice::default())),
            cancelar: Arc::new(AtomicBool::new(false)),
            encabezados: encabezados_unicos(crudos, columnas),
            columnas,
            primera,
            cache: VecDeque::new(),
        };
        p.arrancar_indice(avisar);
        Ok(p)
    }

    fn arrancar_indice(&mut self, avisar: Box<dyn Fn(Progreso) + Send>) {
        self.cancelar.store(true, Ordering::Relaxed);
        self.cancelar = Arc::new(AtomicBool::new(false));
        let (tam, fecha) = fecha_y_tam(&self.ruta);
        self.indice = Arc::new(RwLock::new(Indice { tam, fecha, ..Default::default() }));
        self.cache.clear();
        let (ruta, d, indice, cancelar) = (self.ruta.clone(), self.d, self.indice.clone(), self.cancelar.clone());
        std::thread::spawn(move || {
            let r = indexar_archivo(&ruta, &d, &indice, &cancelar, tam, &avisar);
            if let Err(e) = &r {
                indice.write().unwrap().error = Some(e.to_string());
            }
            if r.is_ok() && !cancelar.load(Ordering::Relaxed) {
                let filas = {
                    let mut i = indice.write().unwrap();
                    i.listo = true;
                    i.filas
                };
                avisar(Progreso::Listo { filas });
            }
        });
    }

    /// Filas del archivo ya indexadas (sin el encabezado).
    pub fn filas_indexadas(&self) -> u64 {
        self.indice.read().unwrap().filas.saturating_sub(self.primera)
    }

    pub fn listo(&self) -> bool {
        self.indice.read().unwrap().listo
    }

    /// Después de `Listo`: toma las columnas que encontró el índice.
    pub fn actualizar(&mut self) {
        let max = self.indice.read().unwrap().max_campos as usize;
        if max > self.columnas {
            self.columnas = max;
            let crudos = std::mem::take(&mut self.encabezados);
            self.encabezados = encabezados_unicos(crudos, max);
        }
    }

    /// ¿El archivo cambió (tamaño o fecha) desde que se armó el índice?
    pub fn cambio_externo(&self) -> bool {
        let i = self.indice.read().unwrap();
        (i.tam, i.fecha) != fecha_y_tam(&self.ruta)
    }

    /// El archivo creció al final (una fila agregada): indexa solo lo nuevo, siguiendo desde donde terminó el
    /// índice. `false` si no se puede (índice sin terminar, archivo más chico) y hay que reindexar.
    pub fn extender(&mut self) -> bool {
        let (tam, fecha) = fecha_y_tam(&self.ruta);
        let (fin, mut est) = {
            let i = self.indice.read().unwrap();
            match (i.listo, i.error.is_none(), i.estado) {
                (true, true, Some(e)) if tam >= i.fin => (i.fin, e),
                _ => return false,
            }
        };
        let mut nuevo = Vec::new();
        let leido = File::open(&self.ruta).and_then(|mut f| {
            f.seek(SeekFrom::Start(fin))?;
            f.take(tam - fin).read_to_end(&mut nuevo)
        });
        if leido.is_err() {
            return false;
        }
        let mut marcas = Vec::new();
        filas::indexar(&nuevo, &self.d, CADA, fin, &mut marcas, &mut est);
        {
            let mut i = self.indice.write().unwrap();
            i.marcas.extend_from_slice(&marcas);
            i.filas = est.filas;
            i.max_campos = est.max_campos;
            i.fin = fin + nuevo.len() as u64;
            i.estado = Some(est);
            (i.tam, i.fecha) = (tam, fecha);
        }
        // El último bloque leído puede haber quedado corto.
        self.cache.clear();
        self.actualizar();
        true
    }

    pub fn reindexar(&mut self, avisar: Box<dyn Fn(Progreso) + Send>) {
        self.arrancar_indice(avisar);
    }

    pub fn dialecto(&self) -> &Dialecto {
        &self.d
    }

    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// Para las pruebas y para guardar: espera a que el índice termine.
    pub fn esperar_indice(&self) -> io::Result<()> {
        loop {
            {
                let i = self.indice.read().unwrap();
                if i.listo {
                    return Ok(());
                }
                if let Some(e) = &i.error {
                    return Err(io::Error::other(e.clone()));
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// El bloque que tiene la fila `fila` del archivo (encabezado incluido), leyéndolo si hace falta.
    fn bloque_de(&mut self, fila: u64) -> Option<usize> {
        if let Some(i) = self.cache.iter().position(|b| b.tiene(fila)) {
            return Some(i);
        }
        let m = (fila / CADA as u64) as usize;
        let (inicio, fin, exacto) = {
            let ind = self.indice.read().unwrap();
            let inicio = *ind.marcas.get(m)?;
            let objetivo = inicio + self.bloque;
            let siguiente = ind.marcas[m + 1..].iter().find(|&&x| x >= objetivo).copied();
            let (fin, exacto) = fin_bloque(inicio, self.bloque, siguiente, ind.listo, ind.tam.max(fecha_y_tam(&self.ruta).0));
            (inicio, fin, exacto)
        };
        let mut f = File::open(&self.ruta).ok()?;
        f.seek(SeekFrom::Start(inicio)).ok()?;
        let mut datos = vec![0u8; (fin - inicio) as usize];
        let n = leer_todo(&mut f, &mut datos).ok()?;
        datos.truncate(n);
        let mut locales = Vec::new();
        filas::indexar(&datos, &self.d, 1, 0, &mut locales, &mut EstadoComillas::default());
        if !exacto && (inicio + n as u64) < fecha_y_tam(&self.ruta).0 {
            locales.pop(); // la última puede estar cortada
        }
        let b = Bloque { primera: m as u64 * CADA as u64, inicio, datos, filas: locales.into_iter().map(|x| x as u32).collect() };
        if !b.tiene(fila) {
            return None;
        }
        if self.cache.len() == CACHE {
            self.cache.pop_back();
        }
        self.cache.push_front(b);
        Some(0)
    }

    /// Rango en bytes del archivo de una celda de datos (con comillas), para guardar.
    pub fn rango_celda_archivo(&mut self, fila: u64, col: usize) -> Option<Range<u64>> {
        let f = fila + self.primera;
        let i = self.bloque_de(f)?;
        let d = self.d;
        let b = &self.cache[i];
        let r = b.fila(f, &d);
        let c = filas::campos(&b.datos[r.clone()], &d).into_iter().nth(col)?;
        let base = b.inicio + r.start as u64;
        Some(base + c.start as u64..base + c.end as u64)
    }

    /// Rango en bytes del archivo de una fila de datos entera (sin el salto de línea).
    pub fn rango_fila_archivo(&mut self, fila: u64) -> Option<Range<u64>> {
        let f = fila + self.primera;
        let i = self.bloque_de(f)?;
        let d = self.d;
        let b = &self.cache[i];
        let r = b.fila(f, &d);
        Some(b.inicio + r.start as u64..b.inicio + r.end as u64)
    }
}

fn leer_todo(f: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

fn indexar_archivo(ruta: &Path, d: &Dialecto, indice: &RwLock<Indice>, cancelar: &AtomicBool, total: u64, avisar: &dyn Fn(Progreso)) -> io::Result<()> {
    let mut f = File::open(ruta)?;
    let bom = crate::texto::largo_bom(d.codificacion) as u64;
    f.seek(SeekFrom::Start(bom.min(total)))?;
    let mut desde = bom.min(total);
    let mut buf = vec![0u8; TROZO_INDICE];
    let mut est = EstadoComillas::default();
    let mut nuevas = Vec::new();
    loop {
        if cancelar.load(Ordering::Relaxed) {
            return Ok(());
        }
        let n = leer_todo(&mut f, &mut buf)?;
        if n == 0 {
            break;
        }
        nuevas.clear();
        filas::indexar(&buf[..n], d, CADA, desde, &mut nuevas, &mut est);
        desde += n as u64;
        {
            let mut i = indice.write().unwrap();
            i.marcas.extend_from_slice(&nuevas);
            // Una fila se da por vista cuando empezó la siguiente (o terminó el archivo).
            i.filas = if est.en_inicio { est.filas } else { est.filas.saturating_sub(1) };
            i.max_campos = est.max_campos;
        }
        avisar(Progreso::Indexando { bytes: desde, total });
    }
    let mut i = indice.write().unwrap();
    i.filas = est.filas;
    i.max_campos = est.max_campos;
    i.fin = desde;
    i.estado = Some(est);
    Ok(())
}

impl Fuente for CsvPartes {
    fn columnas(&self) -> usize {
        self.columnas
    }
    fn filas(&self) -> Option<u64> {
        let i = self.indice.read().unwrap();
        i.listo.then(|| i.filas.saturating_sub(self.primera))
    }
    fn encabezado(&self, col: usize) -> &str {
        self.encabezados.get(col).map(String::as_str).unwrap_or("")
    }
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str> {
        let f = fila + self.primera;
        let Some(i) = self.bloque_de(f) else { return Cow::Borrowed("") };
        let d = self.d;
        let b = &self.cache[i];
        let r = b.fila(f, &d);
        match filas::campos(&b.datos[r.clone()], &d).into_iter().nth(col) {
            Some(c) => valor_de(&b.datos[r.start + c.start..r.start + c.end], &d),
            None => Cow::Borrowed(""),
        }
    }
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool) {
        let Ok(mut archivo) = File::open(&self.ruta) else { return };
        let bom = crate::texto::largo_bom(self.d.codificacion) as u64;
        if archivo.seek(SeekFrom::Start(bom)).is_err() {
            return;
        }
        let d = self.d;
        let n = self.columnas;
        let mut pendiente: Vec<u8> = Vec::new();
        let mut trozo = vec![0u8; self.bloque.min(16 << 20) as usize];
        let mut fila_archivo = 0u64;
        let mut fin_archivo = false;
        while !fin_archivo {
            let Ok(k) = leer_todo(&mut archivo, &mut trozo) else { return };
            fin_archivo = k < trozo.len();
            pendiente.extend_from_slice(&trozo[..k]);
            let mut pos = filas::siguiente_fila(&pendiente, 0);
            loop {
                if pos >= pendiente.len() {
                    break;
                }
                let fin = filas::fin_de_fila(&pendiente, pos, &d);
                // Sin salto al final y sin terminar el archivo: la fila puede seguir en el próximo trozo.
                if fin == pendiente.len() && !fin_archivo {
                    break;
                }
                if fila_archivo >= self.primera {
                    let fila = &pendiente[pos..fin];
                    let mut v: Vec<Cow<str>> = Vec::with_capacity(n);
                    for c in filas::campos(fila, &d) {
                        v.push(valor_de(&fila[c], &d));
                    }
                    v.resize(n.max(v.len()), Cow::Borrowed(""));
                    if !f(fila_archivo - self.primera, &v[..n.max(1).min(v.len())]) {
                        return;
                    }
                }
                fila_archivo += 1;
                pos = filas::siguiente_fila(&pendiente, fin);
                if fin == pendiente.len() {
                    break;
                }
            }
            pendiente.drain(..pos.min(pendiente.len()));
        }
    }
    fn editable(&self) -> bool {
        true
    }
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>> {
        Ok(Box::new(CsvPartes {
            ruta: self.ruta.clone(),
            d: self.d,
            bloque: self.bloque,
            indice: self.indice.clone(),
            cancelar: self.cancelar.clone(),
            encabezados: self.encabezados.clone(),
            columnas: self.columnas,
            primera: self.primera,
            cache: VecDeque::new(),
        }))
    }
}

impl Drop for CsvPartes {
    fn drop(&mut self) {
        // Solo el dueño del índice lo cancela: los lectores de otro hilo comparten el mismo `cancelar`, así que
        // se cancela únicamente si nadie más lo tiene.
        if Arc::strong_count(&self.cancelar) == 1 {
            self.cancelar.store(true, Ordering::Relaxed);
        }
    }
}

/// Fin del bloque que empieza en `inicio` (y si termina justo en un inicio de fila). Nunca antes de `inicio`:
/// si el archivo creció mientras se indexaba, las marcas pueden pasar el tamaño que se anotó al empezar.
fn fin_bloque(inicio: u64, bloque: u64, siguiente: Option<u64>, listo: bool, tam: u64) -> (u64, bool) {
    let (fin, exacto) = match siguiente {
        Some(x) => (x, true),
        None if listo => (tam, true),
        None => ((inicio + bloque).min(tam), false),
    };
    (fin.max(inicio), exacto)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn bloque_nunca_termina_antes_de_empezar() {
        // Marcas más allá del tamaño anotado (el archivo creció): antes `fin - inicio` daba la vuelta.
        assert_eq!(fin_bloque(1000, 64, None, true, 500), (1000, true));
        assert_eq!(fin_bloque(1000, 64, None, false, 500).0, 1000);
        assert_eq!(fin_bloque(1000, 64, None, false, 5000), (1064, false));
        assert_eq!(fin_bloque(1000, 64, Some(1200), false, 5000), (1200, true));
    }
    use crate::csv_memoria::CsvMemoria;
    use crate::dialecto::detectar;
    use std::io::Write;

    #[test]
    fn esperar_no_se_cuelga_si_el_indice_falla() {
        let f = archivo(&grande());
        let p = abrir(&f, 1 << 20);
        p.esperar_indice().unwrap();
        // Simula un índice que falló a mitad (p. ej. error de lectura en una unidad de red).
        {
            let mut i = p.indice.write().unwrap();
            i.listo = false;
            i.error = Some("disco desconectado".into());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(p.esperar_indice().is_err());
        });
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(3)), Ok(true));
    }

    fn archivo(texto: &str) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(texto.as_bytes()).unwrap();
        f.flush().unwrap();
        f
    }

    fn grande() -> String {
        let mut t = String::from("id,nombre,nota,valor\n");
        for i in 0..20_000 {
            if i % 97 == 0 {
                t.push_str(&format!("{i},\"Nombre {i}\",\"con salto\ny coma, {i}\",{}\n", i * 3));
            } else {
                t.push_str(&format!("{i},Nombre {i},normal,{}\n", i * 3));
            }
        }
        t
    }

    #[test]
    fn extender_toma_lo_agregado_sin_reindexar() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        let antes = p.filas().unwrap();
        let d = *p.dialecto();
        crate::agregar::agregar_fila(f.path(), &["9001".into(), "Nueva, con coma".into(), "x".into(), "7".into()], &d).unwrap();
        assert!(p.cambio_externo());
        assert!(p.extender());
        assert!(!p.cambio_externo());
        assert_eq!(p.filas(), Some(antes + 1));
        assert_eq!(p.celda(antes, 1), "Nueva, con coma");
        // Igual que indexar el archivo de nuevo.
        let mut q = abrir(&f, 4096);
        q.esperar_indice().unwrap();
        assert_eq!(p.indice.read().unwrap().marcas, q.indice.read().unwrap().marcas);
        assert_eq!(q.celda(antes, 1), "Nueva, con coma");
        // Si el archivo se achicó o cambió por dentro, no se extiende.
        std::fs::write(f.path(), "a,b\n1,2\n").unwrap();
        assert!(!p.extender());
    }

    fn abrir(f: &tempfile::NamedTempFile, bloque: u64) -> CsvPartes {
        let b = std::fs::read(f.path()).unwrap();
        CsvPartes::abrir(f.path(), detectar(&b[..b.len().min(65536)]), bloque, Box::new(|_| {})).unwrap()
    }

    #[test]
    fn celdas_iguales_que_en_memoria() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        let mut m = CsvMemoria::desde_bytes(t.clone().into_bytes(), detectar(t.as_bytes()));
        assert_eq!(p.filas(), m.filas());
        assert_eq!(p.columnas(), 4);
        let mut x: u64 = 12345;
        for _ in 0..300 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let fila = (x >> 33) % 20_000;
            let col = ((x >> 20) % 4) as usize;
            assert_eq!(p.celda(fila, col).into_owned(), m.celda(fila, col).into_owned(), "fila {fila} col {col}");
        }
    }

    #[test]
    fn fila_y_comillas_que_cruzan_bloques() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        // Todas las filas con salto entre comillas (cada 97) se leen completas.
        for i in (0..20_000).step_by(97) {
            assert_eq!(p.celda(i, 2), format!("con salto\ny coma, {i}"));
            assert_eq!(p.celda(i, 3), (i * 3).to_string());
        }
    }

    #[test]
    fn visible_mientras_indexa() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        // La fila 0 está en el primer trozo: en cuanto haya una marca se puede leer.
        while p.indice.read().unwrap().marcas.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(p.celda(0, 1), "Nombre 0");
        assert_eq!(p.encabezado(3), "valor");
    }

    #[test]
    fn detecta_archivo_acortado() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        assert!(!p.cambio_externo());
        std::fs::write(f.path(), "id,nombre,nota,valor\n1,a,b,2\n").unwrap();
        assert!(p.cambio_externo());
        p.reindexar(Box::new(|_| {}));
        p.esperar_indice().unwrap();
        assert_eq!(p.filas(), Some(1));
        assert_eq!(p.celda(0, 1), "a");
    }

    #[test]
    fn recorrer_ve_todas_las_filas() {
        let t = grande();
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        let mut n = 0u64;
        let mut ok = true;
        p.recorrer(&mut |i, v| {
            ok &= v.len() == 4 && v[0] == i.to_string();
            n += 1;
            true
        });
        assert!(ok);
        assert_eq!(n, 20_000);
    }

    #[test]
    fn columnas_extra_despues_del_principio() {
        let mut t = String::from("a,b\n");
        for i in 0..50_000 {
            t.push_str(&format!("{i},x\n"));
        }
        t.push_str("1,2,3,4\n");
        let f = archivo(&t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        p.actualizar();
        assert_eq!(p.columnas(), 4);
        assert_eq!(p.encabezado(3), "columna_4");
        assert_eq!(p.celda(50_000, 3), "4");
    }

    #[test]
    fn rango_en_bytes_del_archivo() {
        let t = "a,b\n1,\"x, y\"\n";
        let f = archivo(t);
        let mut p = abrir(&f, 4096);
        p.esperar_indice().unwrap();
        let r = p.rango_celda_archivo(0, 1).unwrap();
        assert_eq!(&t[r.start as usize..r.end as usize], "\"x, y\"");
    }

    #[test]
    fn windows1252() {
        let b = b"nombre;ciudad\r\nPe\xF1a;Bogot\xE1\r\n";
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(b).unwrap();
        let mut p = CsvPartes::abrir(f.path(), detectar(b), 4096, Box::new(|_| {})).unwrap();
        p.esperar_indice().unwrap();
        assert_eq!(p.celda(0, 0), "Peña");
        assert_eq!(p.celda(0, 1), "Bogotá");
    }
}
