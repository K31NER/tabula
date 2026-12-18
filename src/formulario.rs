//! Los campos del formulario para agregar una fila: uno por columna, según su tipo.

use crate::expresion::normalizar;
use crate::tipos::{self, Tipo, TiposColumna};

/// Cómo escribe las fechas la columna. (Mes/día/año no se admite: `tipos::fecha` lee `xx/xx/aaaa` como día/mes.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FormatoFecha {
    /// `2026-12-17` (o con `/`).
    Iso(char),
    /// `17/12/2026` (o con `-`).
    DiaMesAnio(char),
}

impl FormatoFecha {
    /// Por la primera fecha válida de la muestra; `2026-12-17` si no hay ninguna.
    pub fn detectar(muestra: &[&str]) -> FormatoFecha {
        for v in muestra.iter().map(|v| v.trim()).filter(|v| tipos::fecha(v).is_some()) {
            let dia = solo_dia(v);
            let sep = if dia.contains('/') { '/' } else { '-' };
            return if dia.split(sep).next().is_some_and(|p| p.len() == 4) { FormatoFecha::Iso(sep) } else { FormatoFecha::DiaMesAnio(sep) };
        }
        FormatoFecha::Iso('-')
    }
    pub fn escribir(self, a: i32, m: u32, d: u32) -> String {
        match self {
            FormatoFecha::Iso(s) => format!("{a:04}{s}{m:02}{s}{d:02}"),
            FormatoFecha::DiaMesAnio(s) => format!("{d:02}{s}{m:02}{s}{a:04}"),
        }
    }
    /// Año, mes y día de lo escrito (en cualquiera de los dos órdenes, con o sin hora).
    pub fn leer(self, s: &str) -> Option<(i32, u32, u32)> {
        tipos::fecha(s)?;
        let p: Vec<&str> = solo_dia(s.trim()).split(['-', '/']).collect();
        let n = |x: &str| x.parse::<u32>().ok();
        if p[0].len() == 4 {
            Some((n(p[0])? as i32, n(p[1])?, n(p[2])?))
        } else {
            Some((n(p[2])? as i32, n(p[1])?, n(p[0])?))
        }
    }
}

fn solo_dia(s: &str) -> &str {
    s.split(['T', ' ']).next().unwrap_or(s)
}

/// Fecha y hora de ahora (para los valores iniciales).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ahora {
    pub fecha: (i32, u32, u32),
    pub hora: (u32, u32, u32),
}

/// La hora que llevan las fechas de la columna: separada por espacio o `T`, con o sin segundos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormatoHora {
    pub sep: char,
    pub segundos: bool,
}

impl FormatoHora {
    pub fn detectar(muestra: &[&str]) -> Option<FormatoHora> {
        let v = muestra.iter().map(|v| v.trim()).find(|v| tipos::fecha(v).is_some())?;
        let i = v.find(['T', ' '])?;
        let hora = v[i + 1..].trim();
        (!hora.is_empty()).then(|| FormatoHora { sep: v[i..].chars().next().unwrap_or(' '), segundos: hora.matches(':').count() >= 2 })
    }
    pub fn escribir(self, h: u32, m: u32, s: u32) -> String {
        if self.segundos { format!("{}{h:02}:{m:02}:{s:02}", self.sep) } else { format!("{}{h:02}:{m:02}", self.sep) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Campo {
    pub nombre: String,
    pub tipo: Tipo,
    pub sep: u8,
    pub valor: String,
    pub fecha: FormatoFecha,
    pub hora: Option<FormatoHora>,
    /// Textos de verdadero y falso que usa la columna.
    pub si_no: (String, String),
    /// Valores distintos de la columna (hasta 50), del más usado al menos usado.
    pub opciones: Vec<String>,
}

/// Valores distintos que ofrecen sugerencias (más, y es texto libre).
pub const MAX_OPCIONES: usize = 50;

/// Un campo por columna. `muestra(c)` da hasta 1000 valores de la columna `c`.
pub fn campos(encabezados: &[String], tipos: &TiposColumna, muestra: &mut dyn FnMut(usize) -> Vec<String>, ahora: Ahora) -> Vec<Campo> {
    encabezados
        .iter()
        .enumerate()
        .map(|(i, nombre)| {
            let vals = muestra(i);
            let vs: Vec<&str> = vals.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
            let tipo = tipos.tipo(i);
            let mut c = Campo {
                nombre: nombre.clone(),
                tipo,
                sep: tipos.sep(i),
                valor: String::new(),
                fecha: FormatoFecha::detectar(&vs),
                hora: FormatoHora::detectar(&vs),
                si_no: si_no(&vs),
                opciones: if tipo == Tipo::Texto { opciones(&vs) } else { vec![] },
            };
            c.valor = inicial(&c, ahora);
            c
        })
        .collect()
}

/// Los textos de verdadero y falso tal como los escribe la columna.
fn si_no(vs: &[&str]) -> (String, String) {
    let si = vs.iter().find(|v| tipos::booleano(v) == Some(true)).map(|v| v.to_string());
    let no = vs.iter().find(|v| tipos::booleano(v) == Some(false)).map(|v| v.to_string());
    match (si, no) {
        (Some(s), Some(n)) => (s, n),
        // Solo uno visto: su pareja con las mismas mayúsculas.
        (Some(s), None) => {
            let n = pareja(&s);
            (s, n)
        }
        (None, Some(n)) => (pareja(&n), n),
        (None, None) => ("true".into(), "false".into()),
    }
}

fn pareja(v: &str) -> String {
    let p = match normalizar(v).as_str() {
        "true" => "false",
        "false" => "true",
        "si" => "no",
        "no" => "sí",
        "yes" => "no",
        "verdadero" => "falso",
        "falso" => "verdadero",
        _ => "",
    };
    if v.chars().next().is_some_and(char::is_uppercase) {
        let mut c = p.chars();
        c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
    } else {
        p.to_string()
    }
}

/// Valores distintos por frecuencia (empates en el orden en que aparecen); vacío si son más de `MAX_OPCIONES`.
fn opciones(vs: &[&str]) -> Vec<String> {
    let mut cuenta: Vec<(&str, usize)> = Vec::new();
    for v in vs {
        match cuenta.iter_mut().find(|c| c.0 == *v) {
            Some(c) => c.1 += 1,
            None => {
                if cuenta.len() == MAX_OPCIONES {
                    return vec![];
                }
                cuenta.push((v, 1));
            }
        }
    }
    cuenta.sort_by(|a, b| b.1.cmp(&a.1));
    cuenta.into_iter().map(|c| c.0.to_string()).collect()
}

/// El valor inicial de un campo (al abrir y después de confirmar).
pub fn inicial(c: &Campo, ahora: Ahora) -> String {
    match c.tipo {
        Tipo::Fecha => {
            let (a, m, d) = ahora.fecha;
            let (h, mi, s) = ahora.hora;
            c.fecha.escribir(a, m, d) + &c.hora.map(|f| f.escribir(h, mi, s)).unwrap_or_default()
        }
        Tipo::Booleano => c.si_no.1.clone(),
        _ => String::new(),
    }
}

/// La fecha elegida en el calendario, con la hora que ya tenía el valor (o 00:00 si la columna lleva hora).
pub fn con_fecha(c: &Campo, f: (i32, u32, u32)) -> String {
    let fecha = c.fecha.escribir(f.0, f.1, f.2);
    let v = c.valor.trim();
    match v.find(['T', ' ']) {
        Some(i) if tipos::fecha(v).is_some() => fecha + &v[i..],
        _ => fecha + &c.hora.map(|h| h.escribir(0, 0, 0)).unwrap_or_default(),
    }
}

/// El valor siguiente de un sí/no al tocarlo: vacío o no → sí, sí → no. (Supr lo deja vacío.)
pub fn siguiente_si_no(c: &Campo) -> String {
    if c.valor == c.si_no.0 { c.si_no.1.clone() } else { c.si_no.0.clone() }
}

impl FormatoFecha {
    /// ¿La fecha está escrita en este formato? (Lo que se agrega queda igual que el resto de la columna.)
    fn coincide(self, v: &str) -> bool {
        let dia = solo_dia(v.trim());
        let (sep, anio_primero) = match self {
            FormatoFecha::Iso(s) => (s, true),
            FormatoFecha::DiaMesAnio(s) => (s, false),
        };
        let p: Vec<&str> = dia.split(sep).collect();
        p.len() == 3 && if anio_primero { p[0].len() == 4 } else { p[2].len() == 4 }
    }
    fn plantilla(self) -> &'static str {
        match self {
            FormatoFecha::Iso('/') => "Usa el formato de la columna: aaaa/mm/dd",
            FormatoFecha::Iso(_) => "Usa el formato de la columna: aaaa-mm-dd",
            FormatoFecha::DiaMesAnio('-') => "Usa el formato de la columna: dd-mm-aaaa",
            FormatoFecha::DiaMesAnio(_) => "Usa el formato de la columna: dd/mm/aaaa",
        }
    }
}

pub fn validar(c: &Campo) -> Result<(), &'static str> {
    let v = c.valor.trim();
    if v.is_empty() {
        return Ok(());
    }
    match c.tipo {
        Tipo::Entero => if numero_escrito(v, c.sep, true) { Ok(()) } else { Err("Debe ser un número entero") },
        Tipo::Decimal => if numero_escrito(v, c.sep, false) { Ok(()) } else { Err("Debe ser un número") },
        Tipo::Fecha => match tipos::fecha(v) {
            None => Err("Fecha no válida"),
            Some(_) if !c.fecha.coincide(v) => Err(c.fecha.plantilla()),
            Some(_) => Ok(()),
        },
        _ => Ok(()),
    }
}

/// Un número como Tabula lo va a leer en esa columna: signo y `$`/`%` opcionales, `sep` como separador decimal y el
/// otro carácter (`.` o `,`) solo separando miles en grupos de a tres. Así `1.500` en una columna con decimal `.`
/// no pasa (se leería como 1,5).
fn numero_escrito(v: &str, sep: u8, entero: bool) -> bool {
    let decimal = sep as char;
    let miles = if sep == b',' { '.' } else { ',' };
    let t = v.trim();
    let t = t.strip_prefix(['-', '+']).unwrap_or(t).trim();
    let t = t.strip_prefix('$').unwrap_or(t).trim();
    let t = t.strip_suffix('%').unwrap_or(t).trim();
    let digitos = |g: &str| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit());
    let (parte_entera, fraccion) = match t.split_once(decimal) {
        Some((a, b)) => (a, Some(b)),
        None => (t, None),
    };
    if let Some(f) = fraccion {
        if entero || !digitos(f) {
            return false;
        }
    }
    let grupos: Vec<&str> = parte_entera.split(miles).collect();
    grupos.iter().all(|g| digitos(g)) && (grupos.len() == 1 || (grupos[0].len() <= 3 && grupos[1..].iter().all(|g| g.len() == 3)))
}

/// Los valores listos para escribir, o el primer campo con error y su mensaje.
pub fn valores_para_agregar(cs: &[Campo]) -> Result<Vec<String>, (usize, &'static str)> {
    cs.iter().enumerate().map(|(i, c)| validar(c).map(|_| c.valor.clone()).map_err(|m| (i, m))).collect()
}

/// Opciones que empiezan por lo escrito (sin distinguir mayúsculas ni tildes), sin la idéntica; máximo 6.
pub fn sugerencias(c: &Campo) -> Vec<&str> {
    let escrito = normalizar(c.valor.trim());
    if escrito.is_empty() {
        return vec![];
    }
    c.opciones.iter().filter(|o| *o != c.valor.trim() && normalizar(o).starts_with(&escrito)).map(String::as_str).take(6).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AHORA: Ahora = Ahora { fecha: (2026, 12, 17), hora: (8, 5, 9) };

    #[test]
    fn si_no_puede_quedar_vacio() {
        let mut b = uno(Tipo::Booleano, b'.', &["true", "false"]);
        b.valor = String::new();
        assert_eq!(siguiente_si_no(&b), "true");
        b.valor = "true".into();
        assert_eq!(siguiente_si_no(&b), "false");
        b.valor = "false".into();
        assert_eq!(siguiente_si_no(&b), "true");
        b.valor = String::new();
        assert_eq!(validar(&b), Ok(()));
    }

    #[test]
    fn fechas_con_hora_y_en_el_formato_de_la_columna() {
        // La columna lleva hora: la fila nueva también (la de ahora), con o sin segundos según la columna.
        assert_eq!(uno(Tipo::Fecha, b'.', &["2026-01-03 10:15"]).valor, "2026-12-17 08:05");
        assert_eq!(uno(Tipo::Fecha, b'.', &["03/01/2026T10:15:30"]).valor, "17/12/2026T08:05:09");
        // Elegir un día en el calendario conserva la hora escrita (o pone 00:00).
        let mut c = uno(Tipo::Fecha, b'.', &["2026-01-03 10:15"]);
        c.valor = "2026-01-01 23:40".into();
        assert_eq!(con_fecha(&c, (2026, 2, 3)), "2026-02-03 23:40");
        c.valor = String::new();
        assert_eq!(con_fecha(&c, (2026, 2, 3)), "2026-02-03 00:00");
        let sin_hora = uno(Tipo::Fecha, b'.', &["2026-01-03"]);
        assert_eq!(con_fecha(&sin_hora, (2026, 2, 3)), "2026-02-03");
        // Una fecha válida pero en otro formato que el de la columna no pasa.
        let mut iso = uno(Tipo::Fecha, b'.', &["2026-01-03"]);
        iso.valor = "17/12/2026".into();
        assert_eq!(validar(&iso), Err("Usa el formato de la columna: aaaa-mm-dd"));
        let mut dma = uno(Tipo::Fecha, b'.', &["03/01/2026"]);
        dma.valor = "2026-12-17".into();
        assert_eq!(validar(&dma), Err("Usa el formato de la columna: dd/mm/aaaa"));
        dma.valor = "17/12/2026".into();
        assert_eq!(validar(&dma), Ok(()));
    }

    fn tipos_de(cols: &[(Tipo, u8)]) -> TiposColumna {
        TiposColumna { tipos: cols.iter().map(|c| c.0).collect(), seps: cols.iter().map(|c| c.1).collect() }
    }

    fn uno(tipo: Tipo, sep: u8, vals: &[&str]) -> Campo {
        let vals: Vec<String> = vals.iter().map(|s| s.to_string()).collect();
        campos(&["c".to_string()], &tipos_de(&[(tipo, sep)]), &mut |_| vals.clone(), AHORA).remove(0)
    }

    #[test]
    fn detecta_formatos_de_fecha() {
        assert_eq!(FormatoFecha::detectar(&["2026-01-03", "2026-02-10"]), FormatoFecha::Iso('-'));
        assert_eq!(FormatoFecha::detectar(&["2026/01/03"]), FormatoFecha::Iso('/'));
        assert_eq!(FormatoFecha::detectar(&["", "17/12/2026"]), FormatoFecha::DiaMesAnio('/'));
        assert_eq!(FormatoFecha::detectar(&["3-1-2026"]), FormatoFecha::DiaMesAnio('-'));
        assert_eq!(FormatoFecha::detectar(&[]), FormatoFecha::Iso('-'));
        assert_eq!(FormatoFecha::DiaMesAnio('/').escribir(2026, 1, 3), "03/01/2026");
        assert_eq!(FormatoFecha::Iso('-').escribir(2026, 12, 17), "2026-12-17");
        assert_eq!(FormatoFecha::DiaMesAnio('/').leer("03/01/2026"), Some((2026, 1, 3)));
        assert_eq!(FormatoFecha::Iso('-').leer("2026-02-30"), None);
        // Con hora: se lee la fecha.
        assert_eq!(FormatoFecha::Iso('-').leer("2026-02-03 10:00"), Some((2026, 2, 3)));
        // La fecha arranca en hoy con el formato de la columna.
        assert_eq!(uno(Tipo::Fecha, b'.', &["17/12/2025"]).valor, "17/12/2026");
    }

    #[test]
    fn valida_por_tipo() {
        let mut e = uno(Tipo::Entero, b',', &["10", "1.184"]);
        e.valor = "3,5".into();
        assert_eq!(validar(&e), Err("Debe ser un número entero"));
        e.valor = "1.184.000".into();
        assert_eq!(validar(&e), Ok(()));
        e.valor = "".into();
        assert_eq!(validar(&e), Ok(()));
        // Solo se acepta lo que Tabula después lee como ese mismo número: el separador de miles es el contrario al
        // decimal de la columna y va en grupos de a tres.
        let casos: &[(Tipo, u8, &str, bool)] = &[
            (Tipo::Entero, b'.', "3,5", false),
            (Tipo::Entero, b'.', "1.500", false),
            (Tipo::Entero, b'.', "1.184.000", false),
            (Tipo::Entero, b'.', "1,500", true),
            (Tipo::Entero, b'.', "1,184,000", true),
            (Tipo::Entero, b'.', "1,2345", false),
            (Tipo::Entero, b'.', "-4", true),
            (Tipo::Entero, b',', "1.184.000", true),
            (Tipo::Entero, b',', "1,500", false),
            (Tipo::Decimal, b'.', "1,5", false),
            (Tipo::Decimal, b'.', "1,500.25", true),
            (Tipo::Decimal, b'.', "$1,500", true),
            (Tipo::Decimal, b',', "1.184,5", true),
            (Tipo::Decimal, b',', "1,5", true),
            (Tipo::Decimal, b',', "1.5", false),
        ];
        for &(tipo, sep, v, ok) in casos {
            let mut c = uno(tipo, sep, &["1"]);
            c.sep = sep;
            c.valor = v.into();
            assert_eq!(validar(&c).is_ok(), ok, "{tipo:?} sep {} «{v}»", sep as char);
            // Y lo aceptado se lee como número con ese separador.
            if ok {
                assert!(tipos::numero(v, sep).is_some(), "{v}");
            }
        }
        let mut d = uno(Tipo::Decimal, b'.', &["1.5"]);
        d.valor = "abc".into();
        assert_eq!(validar(&d), Err("Debe ser un número"));
        d.valor = "-2.75".into();
        assert_eq!(validar(&d), Ok(()));
        let mut f = uno(Tipo::Fecha, b'.', &["2026-01-03"]);
        f.valor = "2026-13-01".into();
        assert_eq!(validar(&f), Err("Fecha no válida"));
        let mut t = uno(Tipo::Texto, b'.', &["x"]);
        t.valor = "lo que sea".into();
        assert_eq!(validar(&t), Ok(()));
    }

    #[test]
    fn si_no_y_opciones_de_la_columna() {
        let b = uno(Tipo::Booleano, b'.', &["Sí", "No", "Sí"]);
        assert_eq!(b.si_no, ("Sí".to_string(), "No".to_string()));
        assert_eq!(b.valor, "No");
        assert_eq!(uno(Tipo::Booleano, b'.', &["false"]).si_no, ("true".to_string(), "false".to_string()));
        let ciudades = uno(Tipo::Texto, b'.', &["Cali", "Bogotá", "Cali", "", "Pereira", "Cali", "Bogotá"]);
        assert_eq!(ciudades.opciones, vec!["Cali", "Bogotá", "Pereira"]);
        let muchos: Vec<String> = (0..60).map(|i| format!("v{i}")).collect();
        let m: Vec<&str> = muchos.iter().map(String::as_str).collect();
        assert!(uno(Tipo::Texto, b'.', &m).opciones.is_empty());
        // Números no ofrecen sugerencias.
        assert!(uno(Tipo::Entero, b'.', &["1", "2"]).opciones.is_empty());
    }

    #[test]
    fn valores_o_primer_error() {
        let t = tipos_de(&[(Tipo::Texto, b'.'), (Tipo::Entero, b'.'), (Tipo::Fecha, b'.')]);
        let mut cs = campos(&["a".into(), "n".into(), "f".into()], &t, &mut |_| vec![], AHORA);
        cs[0].valor = " Cali ".into();
        cs[1].valor = "x".into();
        assert_eq!(valores_para_agregar(&cs), Err((1, "Debe ser un número entero")));
        cs[1].valor = "7".into();
        // Se guarda tal cual se escribió (sin recortar espacios).
        assert_eq!(valores_para_agregar(&cs), Ok(vec![" Cali ".to_string(), "7".into(), "2026-12-17".into()]));
    }

    #[test]
    fn sugiere_sin_tildes() {
        let mut c = uno(Tipo::Texto, b'.', &["Bogotá", "Bucaramanga", "Barranquilla", "Cali"]);
        c.valor = "bog".into();
        assert_eq!(sugerencias(&c), vec!["Bogotá"]);
        c.valor = "B".into();
        assert_eq!(sugerencias(&c).len(), 3);
        c.valor = "Cali".into();
        assert!(sugerencias(&c).is_empty());
        c.valor = "".into();
        assert!(sugerencias(&c).is_empty());
    }
}
