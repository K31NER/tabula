//! Ediciones de celdas y guardado. Solo se reescribe lo editado: el resto del archivo queda byte a byte igual
//! (delimitador, comillas, codificación, BOM y saltos de línea). Se escribe a un temporal al lado y se cambia
//! por el original (como Folio); si falla, lo editado queda en `%APPDATA%\Tabula\recuperadas`.

use crate::csv_memoria::CsvMemoria;
use crate::dialecto::Dialecto;
use crate::partes::CsvPartes;
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub struct Cambio {
    pub fila: u64,
    pub col: usize,
    pub antes: String,
    pub despues: String,
}

/// Celdas editadas que todavía no están en el archivo, con deshacer y rehacer.
#[derive(Default)]
pub struct Ediciones {
    /// (fila, columna) → (valor en el archivo, valor nuevo).
    mapa: BTreeMap<(u64, usize), (String, String)>,
    deshacer: Vec<Vec<Cambio>>,
    rehacer: Vec<Vec<Cambio>>,
}

impl Ediciones {
    fn aplicar(&mut self, c: &Cambio, valor: &str) {
        let clave = (c.fila, c.col);
        let original = self.mapa.remove(&clave).map(|(o, _)| o).unwrap_or_else(|| if valor == c.despues { c.antes.clone() } else { c.despues.clone() });
        if original != valor {
            self.mapa.insert(clave, (original, valor.to_string()));
        }
    }

    /// Un paso de deshacer con una o varias celdas (Supr sobre una selección es un solo paso).
    pub fn poner_varios(&mut self, cambios: Vec<Cambio>) {
        let cambios: Vec<Cambio> = cambios.into_iter().filter(|c| c.antes != c.despues).collect();
        if cambios.is_empty() {
            return;
        }
        for c in &cambios {
            self.aplicar(c, &c.despues.clone());
        }
        self.deshacer.push(cambios);
        self.rehacer.clear();
    }

    pub fn poner(&mut self, fila: u64, col: usize, antes: String, despues: String) {
        self.poner_varios(vec![Cambio { fila, col, antes, despues }]);
    }

    /// Deshace el último paso; devuelve la primera celda que cambió.
    pub fn deshacer(&mut self) -> Option<(u64, usize)> {
        let paso = self.deshacer.pop()?;
        for c in paso.iter().rev() {
            self.aplicar(c, &c.antes.clone());
        }
        let primera = (paso[0].fila, paso[0].col);
        self.rehacer.push(paso);
        Some(primera)
    }

    pub fn rehacer(&mut self) -> Option<(u64, usize)> {
        let paso = self.rehacer.pop()?;
        for c in &paso {
            self.aplicar(c, &c.despues.clone());
        }
        let primera = (paso[0].fila, paso[0].col);
        self.deshacer.push(paso);
        Some(primera)
    }

    /// Valor editado de una celda, si lo tiene.
    pub fn valor(&self, fila: u64, col: usize) -> Option<&str> {
        self.mapa.get(&(fila, col)).map(|(_, v)| v.as_str())
    }

    pub fn pendientes(&self) -> bool {
        !self.mapa.is_empty()
    }

    pub fn cuantas(&self) -> usize {
        self.mapa.len()
    }

    /// (fila, columna, valor nuevo), en orden.
    pub fn cambios(&self) -> impl Iterator<Item = (u64, usize, &str)> {
        self.mapa.iter().map(|(&(f, c), (_, v))| (f, c, v.as_str()))
    }

    /// Lo editado ya está en el archivo. Deshacer sigue funcionando (vuelve a marcar la celda como cambio).
    pub fn guardado(&mut self) {
        self.mapa.clear();
    }
}

/// Un valor listo para escribirse en el CSV: entre comillas si las necesita o si `con_comillas`.
pub fn citar(valor: &str, d: &Dialecto, con_comillas: bool) -> String {
    let q = d.comillas as char;
    let necesita = valor.contains(d.delimitador as char) || valor.contains(q) || valor.contains(['\r', '\n']);
    if necesita || con_comillas {
        let doble: String = [q, q].iter().collect();
        format!("{q}{}{q}", valor.replace(q, &doble))
    } else {
        valor.to_string()
    }
}

/// Reemplaza rangos del texto (sin solaparse) por sus nuevos valores.
pub fn aplicar(texto: &str, cambios: &[(Range<usize>, String)]) -> String {
    let mut c: Vec<&(Range<usize>, String)> = cambios.iter().collect();
    c.sort_by_key(|x| (x.0.start, x.0.end));
    let mut s = String::with_capacity(texto.len() + 64);
    let mut i = 0;
    for (r, v) in c {
        s.push_str(&texto[i..r.start]);
        s.push_str(v);
        i = r.end;
    }
    s.push_str(&texto[i..]);
    s
}

/// Agrupa por fila y arma, para cada celda editada, el rango a reemplazar y su texto nuevo. Las celdas que no
/// existen en una fila corta se agregan al final de la fila con los delimitadores que falten.
fn armar_cambios<R: Ord + Copy + std::ops::Add<Output = R> + From<u8>>(
    ed: &Ediciones,
    d: &Dialecto,
    mut celda: impl FnMut(u64, usize) -> Option<(Range<R>, bool)>,
    mut fin_fila: impl FnMut(u64) -> Option<R>,
) -> Vec<(Range<R>, String)> {
    let mut v = Vec::new();
    let mut por_fila: BTreeMap<u64, Vec<(usize, &str)>> = BTreeMap::new();
    for (f, c, val) in ed.cambios() {
        por_fila.entry(f).or_default().push((c, val));
    }
    let delim = (d.delimitador as char).to_string();
    for (fila, celdas) in por_fila {
        let mut extra: Vec<(usize, &str)> = Vec::new();
        for (col, val) in celdas {
            match celda(fila, col) {
                Some((r, comillas)) => v.push((r, citar(val, d, comillas))),
                None => extra.push((col, val)),
            }
        }
        if extra.is_empty() {
            continue;
        }
        let Some(fin) = fin_fila(fila) else { continue };
        // Cuántos campos tiene la fila: el primero que no existe.
        let mut n = 0;
        while celda(fila, n).is_some() {
            n += 1;
        }
        let max = extra.iter().map(|x| x.0).max().unwrap();
        let mut s = String::new();
        for c in n..=max {
            s.push_str(&delim);
            if let Some((_, val)) = extra.iter().find(|x| x.0 == c) {
                s.push_str(&citar(val, d, false));
            }
        }
        v.push((fin..fin, s));
    }
    v
}

/// Bytes del CSV en memoria con las ediciones aplicadas.
pub fn bytes_memoria(t: &CsvMemoria, ed: &Ediciones) -> Vec<u8> {
    let d = *t.dialecto();
    let texto = t.texto().clone();
    let cambios = armar_cambios(
        ed,
        &d,
        |f, c| t.rango_celda(f, c).map(|r| {
            let q = texto.as_bytes().get(r.start) == Some(&d.comillas) || t.columna_con_comillas(c);
            (r, q)
        }),
        |f| t.rango_fila(f).map(|r| r.end),
    );
    let nuevo = aplicar(&texto, &cambios);
    crate::texto::desde_utf8(&nuevo, d.codificacion)
}

/// Cambios en bytes del archivo para un CSV leído por partes.
pub fn cambios_partes(p: &mut CsvPartes, ed: &Ediciones) -> io::Result<Vec<(Range<u64>, Vec<u8>)>> {
    let d = *p.dialecto();
    let ruta = p.ruta().to_path_buf();
    let mut archivo = std::fs::File::open(&ruta)?;
    let p = std::cell::RefCell::new(p);
    let cambios = armar_cambios(
        ed,
        &d,
        |f, c| {
            let r = p.borrow_mut().rango_celda_archivo(f, c)?;
            let mut b = [0u8; 1];
            let q = archivo.seek(SeekFrom::Start(r.start)).is_ok() && archivo.read(&mut b).ok() == Some(1) && b[0] == d.comillas && r.end > r.start;
            Some((r, q))
        },
        |f| p.borrow_mut().rango_fila_archivo(f).map(|r| r.end),
    );
    Ok(cambios.into_iter().map(|(r, s)| (r, crate::texto::codificar(&s, d.codificacion))).collect())
}

/// Copia `origen` en `destino` reemplazando los rangos dados, sin cargar el archivo entero.
pub fn aplicar_por_partes(origen: &Path, destino: &Path, cambios: &[(Range<u64>, Vec<u8>)]) -> io::Result<()> {
    let mut c: Vec<&(Range<u64>, Vec<u8>)> = cambios.iter().collect();
    c.sort_by_key(|x| (x.0.start, x.0.end));
    let mut entrada = io::BufReader::with_capacity(1 << 20, std::fs::File::open(origen)?);
    let mut salida = io::BufWriter::with_capacity(1 << 20, std::fs::File::create(destino)?);
    let mut pos = 0u64;
    for (r, v) in c {
        io::copy(&mut (&mut entrada).take(r.start - pos), &mut salida)?;
        salida.write_all(v)?;
        io::copy(&mut (&mut entrada).take(r.end - r.start), &mut io::sink())?;
        pos = r.end;
    }
    io::copy(&mut entrada, &mut salida)?;
    let f = salida.into_inner().map_err(|e| e.into_error())?;
    f.sync_all()
}

/// Temporal al lado del archivo (mismo disco, así el cambio es atómico).
pub fn ruta_temporal(ruta: &Path) -> PathBuf {
    let mut t = ruta.as_os_str().to_owned();
    t.push(".tabula-tmp");
    PathBuf::from(t)
}

/// Cambia `temporal` por `ruta` y no vuelve hasta que está en el disco. Con `ReplaceFileW` el archivo conserva su
/// fecha de creación, sus atributos, flujos alternos y permisos; si `ruta` no existe, se mueve sin más.
pub fn reemplazar(temporal: &Path, ruta: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, ReplaceFileW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS};
    let w = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    if ruta.exists() {
        let ok = unsafe {
            ReplaceFileW(w(ruta).as_ptr(), w(temporal).as_ptr(), std::ptr::null(), REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS, std::ptr::null(), std::ptr::null())
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // Que el cambio de nombre llegue al disco (lo que hacía MOVEFILE_WRITE_THROUGH).
        if let Ok(f) = std::fs::File::options().read(true).open(ruta) {
            let _ = f.sync_all();
        }
        return Ok(());
    }
    if unsafe { MoveFileExW(w(temporal).as_ptr(), w(ruta).as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Escribe a un temporal y lo cambia por el original: si algo falla a la mitad, el archivo sigue entero.
pub fn escribir_seguro(ruta: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = ruta_temporal(ruta);
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        reemplazar(&tmp, ruta)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

pub fn carpeta_recuperadas() -> PathBuf {
    crate::carpeta_datos().join("recuperadas")
}

/// Guarda una copia de lo editado en `carpeta` cuando no se pudo guardar en su lugar.
pub fn recuperar(carpeta: &Path, ruta: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    std::fs::create_dir_all(carpeta)?;
    let base = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "tabla".into());
    let ext = ruta.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "csv".into());
    let seg = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut destino = carpeta.join(format!("{base} {seg}.{ext}"));
    let mut n = 2;
    while destino.exists() {
        destino = carpeta.join(format!("{base} {seg} {n}.{ext}"));
        n += 1;
    }
    std::fs::write(&destino, bytes)?;
    Ok(destino)
}

/// No se pudo guardar: el error y, si se pudo, dónde quedó la copia.
#[derive(Debug)]
pub struct ErrorGuardar {
    pub error: io::Error,
    pub copia: Option<PathBuf>,
}

/// Guarda; si falla, deja la copia en `recuperadas`.
pub fn guardar_o_recuperar(ruta: &Path, bytes: &[u8], recuperadas: &Path) -> Result<(), ErrorGuardar> {
    guardar_o_recuperar_en(ruta, bytes, recuperadas, None)
}

/// Como `guardar_o_recuperar`, pero si ya hay una copia de un fallo anterior (`previa`) se actualiza esa en vez de
/// crear otra: con el archivo bloqueado, cada guardado automático no deja un archivo más en `recuperadas`.
pub fn guardar_o_recuperar_en(ruta: &Path, bytes: &[u8], recuperadas: &Path, previa: Option<&Path>) -> Result<(), ErrorGuardar> {
    escribir_seguro(ruta, bytes).map_err(|error| {
        let copia = match previa {
            Some(p) if std::fs::write(p, bytes).is_ok() => Some(p.to_path_buf()),
            _ => recuperar(recuperadas, ruta, bytes).ok(),
        };
        ErrorGuardar { error, copia }
    })
}

/// Lo editado y no guardado como TSV (fila como se ve en Tabula, columna, valor antes y después), para no perderlo
/// cuando no se puede escribir el archivo ni armar una copia entera (archivos por partes).
pub fn texto_ediciones(ed: &Ediciones, encabezados: &[String]) -> String {
    let limpiar = |v: &str| v.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r");
    let mut s = String::from("fila\tcolumna\tantes\tdespués\n");
    for (&(fila, col), (antes, despues)) in &ed.mapa {
        let nombre = encabezados.get(col).cloned().unwrap_or_else(|| format!("columna_{}", col + 1));
        s.push_str(&format!("{}\t{}\t{}\t{}\n", fila + 1, limpiar(&nombre), limpiar(antes), limpiar(despues)));
    }
    s
}

/// Escribe `texto_ediciones` en `carpeta` como «nombre (ediciones) <segundos>.tsv».
pub fn recuperar_ediciones(carpeta: &Path, ruta: &Path, ed: &Ediciones, encabezados: &[String]) -> io::Result<PathBuf> {
    let base = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "tabla".into());
    recuperar(carpeta, &ruta.with_file_name(format!("{base} (ediciones).tsv")), texto_ediciones(ed, encabezados).as_bytes())
}

/// «nombre (cambio externo).csv» al lado del archivo, sin pisar otro.
pub fn ruta_conflicto(ruta: &Path) -> PathBuf {
    let carpeta = ruta.parent().unwrap_or(Path::new("."));
    let base = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = ruta.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    let mut p = carpeta.join(format!("{base} (cambio externo){ext}"));
    let mut n = 2;
    while p.exists() {
        p = carpeta.join(format!("{base} (cambio externo {n}){ext}"));
        n += 1;
    }
    p
}

/// Fecha de modificación (para saber si otro programa tocó el archivo).
pub fn fecha(ruta: &Path) -> Option<SystemTime> {
    std::fs::metadata(ruta).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ediciones_aparte_cuando_no_se_puede_guardar() {
        let mut ed = Ediciones::default();
        ed.poner(0, 1, "Cali".into(), "Bogotá".into());
        ed.poner(41, 0, "a\tb".into(), "línea\nnueva".into());
        let enc = vec!["id".to_string(), "ciudad".to_string()];
        assert_eq!(texto_ediciones(&ed, &enc), "fila\tcolumna\tantes\tdespués\n1\tciudad\tCali\tBogotá\n42\tid\ta\\tb\tlínea\\nnueva\n");
        let dir = tempfile::tempdir().unwrap();
        let copia = recuperar_ediciones(dir.path(), Path::new(r"C:\datos\ventas.csv"), &ed, &enc).unwrap();
        assert!(copia.file_name().unwrap().to_string_lossy().starts_with("ventas (ediciones)"));
        assert_eq!(std::fs::read_to_string(copia).unwrap(), texto_ediciones(&ed, &enc));
    }
    use crate::dialecto::detectar;
    use crate::tabla::Fuente;

    fn ejemplo(n: &str) -> Vec<u8> {
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos").join(n)).unwrap()
    }

    fn mem(b: &[u8]) -> CsvMemoria {
        CsvMemoria::desde_bytes(b.to_vec(), detectar(b))
    }

    #[test]
    fn sin_ediciones_bytes_identicos() {
        for n in ["puntoycoma_ansi.csv", "ventas.csv", "comillas.csv"] {
            let b = ejemplo(n);
            assert_eq!(bytes_memoria(&mem(&b), &Ediciones::default()), b, "{n}");
        }
        let mut b16 = vec![0xFF, 0xFE];
        for u in "a;b\r\nñ;2\r\n".encode_utf16() {
            b16.extend(u.to_le_bytes());
        }
        assert_eq!(bytes_memoria(&mem(&b16), &Ediciones::default()), b16);
    }

    #[test]
    fn editar_una_celda_solo_cambia_esa() {
        let b = ejemplo("puntoycoma_ansi.csv");
        let mut t = mem(&b);
        let antes = t.celda(0, 1).into_owned();
        let mut ed = Ediciones::default();
        ed.poner(0, 1, antes.clone(), "Año nuevo".into());
        let nuevo = bytes_memoria(&t, &ed);
        let crudo = encoding_rs::WINDOWS_1252.encode(&antes).0;
        let ini = b.windows(crudo.len()).position(|w| w == &crudo[..]).unwrap();
        assert_eq!(&nuevo[..ini], &b[..ini]);
        assert_eq!(&nuevo[ini..ini + 9], b"A\xF1o nuevo");
        assert_eq!(&nuevo[ini + 9..], &b[ini + crudo.len()..]);
        let mut t2 = mem(&nuevo);
        assert_eq!(t2.celda(0, 1), "Año nuevo");
        assert_eq!(t2.filas(), t.filas());
    }

    #[test]
    fn citar_si_hace_falta() {
        let d = Dialecto::default();
        assert_eq!(citar("simple", &d, false), "simple");
        assert_eq!(citar("a,b", &d, false), "\"a,b\"");
        assert_eq!(citar("di \"hola\"", &d, false), "\"di \"\"hola\"\"\"");
        assert_eq!(citar("x\ny", &d, false), "\"x\ny\"");
        assert_eq!(citar("x", &d, true), "\"x\"");
        let pc = Dialecto { delimitador: b';', ..d };
        assert_eq!(citar("1,5", &pc, false), "1,5");
    }

    #[test]
    fn celda_entre_comillas_sigue_entre_comillas() {
        let b = b"id,t\n1,\"uno\"\n2,dos\n";
        let mut ed = Ediciones::default();
        ed.poner(0, 1, "uno".into(), "UNO".into());
        assert_eq!(bytes_memoria(&mem(b), &ed), b"id,t\n1,\"UNO\"\n2,dos\n");
    }

    #[test]
    fn volver_al_original_no_es_cambio() {
        let mut ed = Ediciones::default();
        ed.poner(0, 0, "a".into(), "b".into());
        ed.poner(0, 0, "b".into(), "a".into());
        assert!(!ed.pendientes());
        ed.poner(0, 0, "a".into(), "a".into());
        assert!(!ed.pendientes());
    }

    #[test]
    fn deshacer_rehacer() {
        let mut ed = Ediciones::default();
        ed.poner(0, 0, "a".into(), "b".into());
        ed.poner_varios(vec![
            Cambio { fila: 1, col: 0, antes: "x".into(), despues: "".into() },
            Cambio { fila: 2, col: 0, antes: "y".into(), despues: "".into() },
        ]);
        assert_eq!(ed.cuantas(), 3);
        assert_eq!(ed.deshacer(), Some((1, 0)));
        assert_eq!(ed.cuantas(), 1);
        assert_eq!(ed.valor(0, 0), Some("b"));
        assert_eq!(ed.deshacer(), Some((0, 0)));
        assert!(!ed.pendientes());
        assert_eq!(ed.deshacer(), None);
        assert_eq!(ed.rehacer(), Some((0, 0)));
        assert_eq!(ed.valor(0, 0), Some("b"));
        assert_eq!(ed.rehacer(), Some((1, 0)));
        assert_eq!(ed.valor(2, 0), Some(""));
    }

    #[test]
    fn deshacer_despues_de_guardar() {
        let mut ed = Ediciones::default();
        ed.poner(0, 0, "a".into(), "b".into());
        ed.guardado();
        assert!(!ed.pendientes());
        ed.deshacer();
        assert_eq!(ed.valor(0, 0), Some("a"));
    }

    #[test]
    fn celda_nueva_en_fila_corta() {
        let b = b"a,b,c\n1\n2,3,4\n";
        let mut ed = Ediciones::default();
        ed.poner(0, 2, "".into(), "z".into());
        assert_eq!(bytes_memoria(&mem(b), &ed), b"a,b,c\n1,,z\n2,3,4\n");
    }

    #[test]
    fn aplicar_por_partes_igual_que_en_memoria() {
        let mut t = String::from("id,nombre,nota\r\n");
        for i in 0..5000 {
            t.push_str(&format!("{i},n{i},\"nota, {i}\"\r\n"));
        }
        t.push_str("5000\r\n");
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("x.csv");
        std::fs::write(&ruta, &t).unwrap();
        let mut ed = Ediciones::default();
        ed.poner(0, 1, "n0".into(), "cero".into());
        ed.poner(2500, 2, "nota, 2500".into(), "otra; \"cosa\"".into());
        ed.poner(4999, 0, "4999".into(), "x,y".into());
        ed.poner(5000, 2, "".into(), "nueva".into());
        let en_memoria = bytes_memoria(&mem(t.as_bytes()), &ed);
        let mut p = CsvPartes::abrir(&ruta, detectar(t.as_bytes()), 4096, Box::new(|_| {})).unwrap();
        p.esperar_indice().unwrap();
        let cambios = cambios_partes(&mut p, &ed).unwrap();
        let destino = dir.path().join("y.csv");
        aplicar_por_partes(&ruta, &destino, &cambios).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), en_memoria);
    }

    #[test]
    fn escribir_seguro_reemplaza() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("a.csv");
        std::fs::write(&ruta, "viejo").unwrap();
        escribir_seguro(&ruta, b"nuevo").unwrap();
        assert_eq!(std::fs::read(&ruta).unwrap(), b"nuevo");
        assert!(!ruta_temporal(&ruta).exists());
    }

    #[test]
    fn guardar_falla_deja_recuperada() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("bloqueado.csv");
        std::fs::write(&ruta, "a").unwrap();
        let mut permisos = std::fs::metadata(&ruta).unwrap().permissions();
        permisos.set_readonly(true);
        std::fs::set_permissions(&ruta, permisos.clone()).unwrap();
        let rec = dir.path().join("recuperadas");
        let e = guardar_o_recuperar(&ruta, b"editado", &rec).unwrap_err();
        let copia = e.copia.expect("debe quedar la copia");
        assert_eq!(std::fs::read(&copia).unwrap(), b"editado");
        assert_eq!(std::fs::read(&ruta).unwrap(), b"a");
        #[allow(clippy::permissions_set_readonly_false)]
        permisos.set_readonly(false);
        std::fs::set_permissions(&ruta, permisos).unwrap();
    }

    #[test]
    fn guardar_conserva_la_fecha_de_creacion() {
        use std::os::windows::fs::FileTimesExt;
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("viejo.csv");
        std::fs::write(&ruta, "a,b\n").unwrap();
        let antes = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        let f = std::fs::File::options().write(true).open(&ruta).unwrap();
        f.set_times(std::fs::FileTimes::new().set_created(antes)).unwrap();
        drop(f);
        escribir_seguro(&ruta, b"a,b\n1,2\n").unwrap();
        assert_eq!(std::fs::read(&ruta).unwrap(), b"a,b\n1,2\n");
        assert_eq!(std::fs::metadata(&ruta).unwrap().created().unwrap(), antes);
        // Y un archivo que no existía se crea igual.
        let nuevo = dir.path().join("nuevo.csv");
        escribir_seguro(&nuevo, b"x").unwrap();
        assert_eq!(std::fs::read(&nuevo).unwrap(), b"x");
    }

    #[test]
    fn varias_fallas_dejan_una_sola_copia() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("bloqueado.csv");
        std::fs::write(&ruta, "a").unwrap();
        let mut permisos = std::fs::metadata(&ruta).unwrap().permissions();
        permisos.set_readonly(true);
        std::fs::set_permissions(&ruta, permisos.clone()).unwrap();
        let rec = dir.path().join("recuperadas");
        let c1 = guardar_o_recuperar_en(&ruta, b"uno", &rec, None).unwrap_err().copia.unwrap();
        let c2 = guardar_o_recuperar_en(&ruta, b"dos", &rec, Some(&c1)).unwrap_err().copia.unwrap();
        assert_eq!(c1, c2);
        assert_eq!(std::fs::read(&c2).unwrap(), b"dos");
        assert_eq!(std::fs::read_dir(&rec).unwrap().count(), 1);
        #[allow(clippy::permissions_set_readonly_false)]
        permisos.set_readonly(false);
        std::fs::set_permissions(&ruta, permisos).unwrap();
    }

    #[test]
    fn ruta_conflicto_nombre() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("ventas.csv");
        assert_eq!(ruta_conflicto(&ruta), dir.path().join("ventas (cambio externo).csv"));
        std::fs::write(dir.path().join("ventas (cambio externo).csv"), "").unwrap();
        assert_eq!(ruta_conflicto(&ruta), dir.path().join("ventas (cambio externo 2).csv"));
    }
}
