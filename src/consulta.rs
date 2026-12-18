//! Filtros, búsqueda global y orden → qué filas se ven y en qué orden. Corre en el hilo de trabajo con un lector
//! propio (`Fuente::otro_lector`), se puede cancelar y avisa el progreso. Si las claves de orden no caben en el
//! límite de memoria, se ordena por tramos en archivos temporales y se mezclan.

use crate::expresion::{normalizar, Expr};
use crate::tabla::Fuente;
use crate::tipos::TiposColumna;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering as AtOrd};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sentido {
    Asc,
    Desc,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filtro {
    Contiene { col: usize, texto: String },
    /// Números o fechas (días desde 1970), extremos incluidos.
    Rango { col: usize, min: Option<f64>, max: Option<f64> },
    Valores { col: usize, valores: HashSet<String> },
    Expresion(Expr),
}

impl Filtro {
    pub fn columna(&self) -> Option<usize> {
        match self {
            Filtro::Contiene { col, .. } | Filtro::Rango { col, .. } | Filtro::Valores { col, .. } => Some(*col),
            Filtro::Expresion(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Consulta {
    pub filtros: Vec<Filtro>,
    pub busqueda: String,
    pub orden: Option<(usize, Sentido)>,
}

impl Consulta {
    pub fn vacia(&self) -> bool {
        self.filtros.is_empty() && self.busqueda.trim().is_empty() && self.orden.is_none()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Visibles {
    Todas,
    Lista(Vec<u64>),
}

impl Visibles {
    pub fn total(&self, filas: u64) -> u64 {
        match self {
            Visibles::Todas => filas,
            Visibles::Lista(v) => v.len() as u64,
        }
    }
    /// Fila de datos que se ve en la posición `i`.
    pub fn fila(&self, i: u64) -> Option<u64> {
        match self {
            Visibles::Todas => Some(i),
            Visibles::Lista(v) => v.get(i as usize).copied(),
        }
    }

    /// Como `fila`, pero `None` si la posición pasa las `filas` de la tabla (p. ej. un archivo con solo encabezado).
    pub fn fila_en(&self, i: u64, filas: u64) -> Option<u64> {
        if i >= self.total(filas) {
            return None;
        }
        self.fila(i)
    }
}

pub struct Contexto<'a> {
    pub tipos: &'a TiposColumna,
    pub limite: u64,
    pub temporal: &'a Path,
    pub cancelar: &'a AtomicBool,
    pub progreso: &'a dyn Fn(f32),
}

/// Compara texto como lo haría una persona: sin tildes ni mayúsculas, y los números por su valor
/// (`archivo2` < `archivo10`).
pub fn comparar_natural(a: &str, b: &str) -> Ordering {
    natural_normalizado(&normalizar(a), &normalizar(b)).then_with(|| a.cmp(b))
}

/// Como `comparar_natural`, con los dos textos ya normalizados.
fn natural_normalizado(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.as_bytes(), b.as_bytes());
    loop {
        match (x.first(), y.first()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let n1 = x.iter().take_while(|c| c.is_ascii_digit()).count();
                let n2 = y.iter().take_while(|c| c.is_ascii_digit()).count();
                let (d1, d2) = (trim_ceros(&x[..n1]), trim_ceros(&y[..n2]));
                let o = d1.len().cmp(&d2.len()).then_with(|| d1.cmp(d2));
                if o != Ordering::Equal {
                    return o;
                }
                x = &x[n1..];
                y = &y[n2..];
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(q);
                }
                x = &x[1..];
                y = &y[1..];
            }
        }
    }
}

fn trim_ceros(d: &[u8]) -> &[u8] {
    let i = d.iter().take_while(|&&c| c == b'0').count();
    &d[i.min(d.len().saturating_sub(1))..]
}

/// Clave de orden de una fila.
#[derive(Clone, Debug, PartialEq)]
enum Clave {
    Num(f64),
    Texto(String),
    Vacia,
}

impl Clave {
    fn de(v: &str, col: usize, tipos: &TiposColumna) -> Clave {
        let v = v.trim();
        if v.is_empty() {
            return Clave::Vacia;
        }
        if tipos.tipo(col).es_ordenable_como_numero() {
            if let Some(x) = tipos.valor_numerico(col, v) {
                return Clave::Num(x);
            }
        }
        Clave::Texto(normalizar(v))
    }
    fn bytes(&self) -> usize {
        match self {
            Clave::Texto(s) => 40 + s.len(),
            _ => 24,
        }
    }
}

/// Orden de dos entradas (clave, fila): vacías al final siempre; empates por número de fila (estable).
fn comparar_entradas(a: &(Clave, u64), b: &(Clave, u64), s: Sentido) -> Ordering {
    let o = match (&a.0, &b.0) {
        (Clave::Vacia, Clave::Vacia) => Ordering::Equal,
        (Clave::Vacia, _) => return Ordering::Greater,
        (_, Clave::Vacia) => return Ordering::Less,
        (Clave::Num(x), Clave::Num(y)) => x.total_cmp(y),
        (Clave::Num(_), Clave::Texto(_)) => Ordering::Less,
        (Clave::Texto(_), Clave::Num(_)) => Ordering::Greater,
        (Clave::Texto(x), Clave::Texto(y)) => natural_normalizado(x, y).then_with(|| x.cmp(y)),
    };
    let o = if s == Sentido::Desc { o.reverse() } else { o };
    o.then_with(|| a.1.cmp(&b.1))
}

/// Filtros ya preparados (textos normalizados).
enum Preparado<'a> {
    Contiene(usize, String),
    Rango(usize, Option<f64>, Option<f64>),
    Valores(usize, &'a HashSet<String>),
    Expresion(&'a Expr),
}

fn cumple(p: &[Preparado], busqueda: &str, fila: &[Cow<'_, str>], tipos: &TiposColumna) -> bool {
    let celda = |c: usize| fila.get(c).map(|x| x.as_ref()).unwrap_or("");
    for f in p {
        let ok = match f {
            Preparado::Contiene(c, t) => normalizar(celda(*c)).contains(t.as_str()),
            Preparado::Rango(c, min, max) => match tipos.valor_numerico(*c, celda(*c).trim()) {
                Some(x) => min.is_none_or(|m| x >= m) && max.is_none_or(|m| x <= m),
                None => false,
            },
            Preparado::Valores(c, v) => v.contains(celda(*c)),
            Preparado::Expresion(e) => e.cumple(fila, &tipos.seps),
        };
        if !ok {
            return false;
        }
    }
    busqueda.is_empty() || fila.iter().any(|v| normalizar(v).contains(busqueda))
}

pub fn ejecutar(f: &mut dyn Fuente, q: &Consulta, cx: &Contexto) -> Option<Visibles> {
    if q.vacia() {
        return Some(Visibles::Todas);
    }
    let preparados: Vec<Preparado> = q
        .filtros
        .iter()
        .map(|x| match x {
            Filtro::Contiene { col, texto } => Preparado::Contiene(*col, normalizar(texto)),
            Filtro::Rango { col, min, max } => Preparado::Rango(*col, *min, *max),
            Filtro::Valores { col, valores } => Preparado::Valores(*col, valores),
            Filtro::Expresion(e) => Preparado::Expresion(e),
        })
        .collect();
    let busqueda = normalizar(q.busqueda.trim());
    let total = f.filas().unwrap_or(0).max(1) as f32;
    let mut filas: Vec<u64> = Vec::new();
    let mut claves: Vec<(Clave, u64)> = Vec::new();
    let mut usado = 0usize;
    let mut tramos = Tramos::new(cx.temporal);
    let mut cancelada = false;
    let mut error = false;
    f.recorrer(&mut |i, fila| {
        if i % 4096 == 0 {
            if cx.cancelar.load(AtOrd::Relaxed) {
                cancelada = true;
                return false;
            }
            if i % 65536 == 0 {
                (cx.progreso)(i as f32 / total);
            }
        }
        if !cumple(&preparados, &busqueda, fila, cx.tipos) {
            return true;
        }
        match q.orden {
            None => filas.push(i),
            Some((col, sentido)) => {
                let k = Clave::de(fila.get(col).map(|x| x.as_ref()).unwrap_or(""), col, cx.tipos);
                usado += k.bytes();
                claves.push((k, i));
                if usado as u64 > cx.limite {
                    claves.sort_by(|a, b| comparar_entradas(a, b, sentido));
                    if tramos.escribir(&claves).is_err() {
                        error = true;
                        return false;
                    }
                    claves.clear();
                    usado = 0;
                }
            }
        }
        true
    });
    if cancelada || error {
        tramos.limpiar();
        return None;
    }
    if let Some((_, sentido)) = q.orden {
        claves.sort_by(|a, b| comparar_entradas(a, b, sentido));
        if tramos.vacio() {
            filas = claves.into_iter().map(|(_, i)| i).collect();
        } else {
            let r = tramos.escribir(&claves).and_then(|_| tramos.mezclar(sentido, cx.cancelar));
            tramos.limpiar();
            filas = r.ok()??;
        }
    }
    (cx.progreso)(1.0);
    Some(Visibles::Lista(filas))
}

/// Tramos ordenados en archivos temporales para el ordenamiento externo.
struct Tramos {
    carpeta: std::path::PathBuf,
    archivos: Vec<std::path::PathBuf>,
}

impl Tramos {
    fn new(base: &Path) -> Self {
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        Tramos { carpeta: base.join(format!("orden-{}-{id}", std::process::id())), archivos: Vec::new() }
    }
    fn vacio(&self) -> bool {
        self.archivos.is_empty()
    }
    fn escribir(&mut self, v: &[(Clave, u64)]) -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(&self.carpeta)?;
        let ruta = self.carpeta.join(format!("{}.tramo", self.archivos.len()));
        let mut w = std::io::BufWriter::new(std::fs::File::create(&ruta)?);
        for (k, i) in v {
            w.write_all(&i.to_le_bytes())?;
            match k {
                Clave::Vacia => w.write_all(&[0])?,
                Clave::Num(x) => {
                    w.write_all(&[1])?;
                    w.write_all(&x.to_le_bytes())?
                }
                Clave::Texto(s) => {
                    w.write_all(&[2])?;
                    w.write_all(&(s.len() as u32).to_le_bytes())?;
                    w.write_all(s.as_bytes())?
                }
            }
        }
        w.flush()?;
        self.archivos.push(ruta);
        Ok(())
    }
    fn mezclar(&self, s: Sentido, cancelar: &AtomicBool) -> std::io::Result<Option<Vec<u64>>> {
        use std::io::Read;
        fn leer(r: &mut impl Read) -> std::io::Result<Option<(Clave, u64)>> {
            let mut b8 = [0u8; 8];
            match r.read_exact(&mut b8) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e),
            }
            let i = u64::from_le_bytes(b8);
            let mut t = [0u8; 1];
            r.read_exact(&mut t)?;
            let k = match t[0] {
                0 => Clave::Vacia,
                1 => {
                    r.read_exact(&mut b8)?;
                    Clave::Num(f64::from_le_bytes(b8))
                }
                _ => {
                    let mut b4 = [0u8; 4];
                    r.read_exact(&mut b4)?;
                    let mut v = vec![0u8; u32::from_le_bytes(b4) as usize];
                    r.read_exact(&mut v)?;
                    Clave::Texto(String::from_utf8_lossy(&v).into_owned())
                }
            };
            Ok(Some((k, i)))
        }
        let mut lectores = self.archivos.iter().map(|a| std::fs::File::open(a).map(std::io::BufReader::new)).collect::<Result<Vec<_>, _>>()?;
        let mut cabezas: Vec<Option<(Clave, u64)>> = lectores.iter_mut().map(leer).collect::<Result<_, _>>()?;
        let mut salida = Vec::new();
        loop {
            if salida.len() % 65536 == 0 && cancelar.load(AtOrd::Relaxed) {
                return Ok(None);
            }
            let mejor = cabezas
                .iter()
                .enumerate()
                .filter_map(|(j, c)| c.as_ref().map(|c| (j, c)))
                .min_by(|a, b| comparar_entradas(a.1, b.1, s))
                .map(|(j, _)| j);
            let Some(j) = mejor else { break };
            salida.push(cabezas[j].as_ref().unwrap().1);
            cabezas[j] = leer(&mut lectores[j])?;
        }
        Ok(Some(salida))
    }
    fn limpiar(&self) {
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

/// Valores distintos de una columna con cuántas veces aparecen, ordenados; `None` si hay más de `tope`.
pub fn valores_distintos(f: &mut dyn Fuente, col: usize, tope: usize) -> Option<Vec<(String, u64)>> {
    let mut conteo: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    let mut paso = true;
    f.recorrer(&mut |_, fila| {
        let v = fila.get(col).map(|x| x.as_ref()).unwrap_or("");
        if let Some(c) = conteo.get_mut(v) {
            *c += 1;
        } else if conteo.len() < tope {
            conteo.insert(v.to_string(), 1);
        } else {
            paso = false;
            return false;
        }
        true
    });
    if !paso {
        return None;
    }
    let mut v: Vec<(String, u64)> = conteo.into_iter().collect();
    v.sort_by(|a, b| comparar_natural(&a.0, &b.0));
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fila_fuera_de_la_tabla_no_existe() {
        assert_eq!(Visibles::Todas.fila_en(0, 0), None);
        assert_eq!(Visibles::Todas.fila_en(2, 3), Some(2));
        assert_eq!(Visibles::Todas.fila_en(3, 3), None);
        assert_eq!(Visibles::Lista(vec![5, 9]).fila_en(1, 100), Some(9));
    }
    use crate::csv_memoria::CsvMemoria;
    use crate::dialecto::detectar;

    fn tabla(t: &str) -> CsvMemoria {
        CsvMemoria::desde_bytes(t.as_bytes().to_vec(), detectar(t.as_bytes()))
    }

    fn correr(t: &mut CsvMemoria, q: &Consulta, limite: u64, tmp: &Path) -> Option<Visibles> {
        let tipos = TiposColumna::calcular(t);
        let no = AtomicBool::new(false);
        ejecutar(t, q, &Contexto { tipos: &tipos, limite, temporal: tmp, cancelar: &no, progreso: &|_| {} })
    }

    fn lista(v: Option<Visibles>) -> Vec<u64> {
        match v.unwrap() {
            Visibles::Lista(v) => v,
            Visibles::Todas => panic!("se esperaba una lista"),
        }
    }

    const T: &str = "ciudad,monto,nota\nCali,10,a\nPasto,2,\nCali,30,crédito\nBogotá,,b\nCali,2,c\n";

    #[test]
    fn sin_consulta_todas() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(correr(&mut tabla(T), &Consulta::default(), 1 << 30, tmp.path()), Some(Visibles::Todas));
    }

    #[test]
    fn filtros_se_combinan_con_y() {
        let tmp = tempfile::tempdir().unwrap();
        let q = Consulta {
            filtros: vec![
                Filtro::Valores { col: 0, valores: ["Cali".to_string()].into() },
                Filtro::Rango { col: 1, min: Some(5.0), max: None },
            ],
            ..Default::default()
        };
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![0, 2]);
        let q = Consulta { filtros: vec![Filtro::Contiene { col: 2, texto: "CREDITO".into() }], ..Default::default() };
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![2]);
    }

    #[test]
    fn busqueda_global() {
        let tmp = tempfile::tempdir().unwrap();
        let q = Consulta { busqueda: "bogota".into(), ..Default::default() };
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![3]);
    }

    #[test]
    fn orden_numerico_no_alfabetico_y_estable() {
        let tmp = tempfile::tempdir().unwrap();
        let q = Consulta { orden: Some((1, Sentido::Asc)), ..Default::default() };
        // 2 (fila 1), 2 (fila 4), 10, 30, vacío al final
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![1, 4, 0, 2, 3]);
    }

    #[test]
    fn vacios_al_final_en_desc() {
        let tmp = tempfile::tempdir().unwrap();
        let q = Consulta { orden: Some((1, Sentido::Desc)), ..Default::default() };
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![2, 0, 1, 4, 3]);
    }

    #[test]
    fn orden_de_texto_natural() {
        assert_eq!(comparar_natural("archivo2", "archivo10"), Ordering::Less);
        assert_eq!(comparar_natural("Ábaco", "abeja"), Ordering::Less);
        assert_eq!(comparar_natural("b", "A"), Ordering::Greater);
        let tmp = tempfile::tempdir().unwrap();
        let q = Consulta { orden: Some((0, Sentido::Asc)), ..Default::default() };
        assert_eq!(lista(correr(&mut tabla(T), &q, 1 << 30, tmp.path())), vec![3, 0, 2, 4, 1]);
    }

    #[test]
    fn ordenamiento_externo_igual_que_en_memoria() {
        let mut t = String::from("n,txt\n");
        let mut x: u64 = 99;
        for _ in 0..50_000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            t.push_str(&format!("{},t{}\n", (x >> 40) % 1000, (x >> 20) % 777));
        }
        for col in [0, 1] {
            let tmp = tempfile::tempdir().unwrap();
            let q = Consulta { orden: Some((col, Sentido::Desc)), ..Default::default() };
            let grande = lista(correr(&mut tabla(&t), &q, 1 << 30, tmp.path()));
            let chico = lista(correr(&mut tabla(&t), &q, 64 << 10, tmp.path()));
            assert_eq!(grande, chico, "columna {col}");
            assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0, "quedaron temporales");
        }
    }

    #[test]
    fn cancelar_devuelve_none() {
        let tmp = tempfile::tempdir().unwrap();
        let mut t = tabla(T);
        let tipos = TiposColumna::calcular(&mut t);
        let si = AtomicBool::new(true);
        let q = Consulta { busqueda: "x".into(), ..Default::default() };
        assert_eq!(ejecutar(&mut t, &q, &Contexto { tipos: &tipos, limite: 1 << 30, temporal: tmp.path(), cancelar: &si, progreso: &|_| {} }), None);
    }

    #[test]
    fn valores_distintos_respeta_tope() {
        let mut t = tabla(T);
        let v = valores_distintos(&mut t, 0, 10).unwrap();
        assert_eq!(v, vec![("Bogotá".to_string(), 1), ("Cali".to_string(), 3), ("Pasto".to_string(), 1)]);
        assert_eq!(valores_distintos(&mut t, 0, 2), None);
    }

    #[test]
    fn expresion_como_filtro() {
        let tmp = tempfile::tempdir().unwrap();
        let mut t = tabla(T);
        let cols: Vec<String> = (0..3).map(|c| t.encabezado(c).to_string()).collect();
        let e = crate::expresion::parsear("monto >= 10 o nota vacío", &cols).unwrap();
        let q = Consulta { filtros: vec![Filtro::Expresion(e)], ..Default::default() };
        assert_eq!(lista(correr(&mut t, &q, 1 << 30, tmp.path())), vec![0, 1, 2]);
    }
}
