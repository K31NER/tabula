//! Filtro escrito (barra de la vista Densa): `monto > 100000 y ciudad = "Cali"`,
//! `(estado = activo o estado = pendiente) y notas vacío`, `no producto contiene "café"`.
//!
//! Gramática: `o := y (("o"|"or"|"||") y)*`, `y := no (("y"|"and"|"&&") no)*`,
//! `no := ("no"|"not"|"!") no | "(" o ")" | comparación`,
//! `comparación := columna (op valor | "contiene" valor | "vacío")`, `op := = == != > >= < <=`.
//! La columna va tal cual o entre comillas dobles (si tiene espacios); no distingue mayúsculas.

use crate::tipos;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Igual,
    Distinto,
    Mayor,
    MayorIgual,
    Menor,
    MenorIgual,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    O(Vec<Expr>),
    Y(Vec<Expr>),
    No(Box<Expr>),
    Comparar { col: usize, op: Op, texto: String, num: Option<f64>, fecha: Option<f64> },
    Contiene { col: usize, texto: String },
    Vacio { col: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ErrorExpr {
    pub pos: usize,
    pub mensaje: String,
}

/// Minúsculas y sin tildes, para comparar texto como lo haría una persona.
pub fn normalizar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Palabra(String),
    Cadena(String),
    Op(Op),
    Abre,
    Cierra,
}

fn error<T>(pos: usize, mensaje: impl Into<String>) -> Result<T, ErrorExpr> {
    Err(ErrorExpr { pos, mensaje: mensaje.into() })
}

fn lexer(s: &str) -> Result<Vec<(Tok, usize)>, ErrorExpr> {
    let b = s.as_bytes();
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let dos = s.get(i..i + 2).unwrap_or("");
        match c {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'(' => {
                v.push((Tok::Abre, i));
                i += 1
            }
            b')' => {
                v.push((Tok::Cierra, i));
                i += 1
            }
            b'"' => {
                let ini = i;
                let mut t = String::new();
                i += 1;
                loop {
                    match b.get(i) {
                        None => return error(ini, "Falta cerrar las comillas"),
                        Some(b'"') if b.get(i + 1) == Some(&b'"') => {
                            t.push('"');
                            i += 2
                        }
                        Some(b'"') => {
                            i += 1;
                            break;
                        }
                        Some(_) => {
                            let ch = s[i..].chars().next().unwrap();
                            t.push(ch);
                            i += ch.len_utf8()
                        }
                    }
                }
                v.push((Tok::Cadena(t), ini));
            }
            _ if dos == "==" => {
                v.push((Tok::Op(Op::Igual), i));
                i += 2
            }
            _ if dos == "!=" || dos == "<>" => {
                v.push((Tok::Op(Op::Distinto), i));
                i += 2
            }
            _ if dos == ">=" => {
                v.push((Tok::Op(Op::MayorIgual), i));
                i += 2
            }
            _ if dos == "<=" => {
                v.push((Tok::Op(Op::MenorIgual), i));
                i += 2
            }
            _ if dos == "&&" || dos == "||" => {
                v.push((Tok::Palabra(dos.to_string()), i));
                i += 2
            }
            b'=' | b'>' | b'<' => {
                v.push((Tok::Op(match c { b'=' => Op::Igual, b'>' => Op::Mayor, _ => Op::Menor }), i));
                i += 1
            }
            b'!' => {
                v.push((Tok::Palabra("!".into()), i));
                i += 1
            }
            _ => {
                let ini = i;
                while i < b.len() && !b" \t\r\n()=!<>\"&|".contains(&b[i]) {
                    i += s[i..].chars().next().unwrap().len_utf8();
                }
                if i == ini {
                    return error(ini, format!("No se entiende «{}»", &s[ini..ini + 1]));
                }
                v.push((Tok::Palabra(s[ini..i].to_string()), ini));
            }
        }
    }
    Ok(v)
}

struct Parser<'a> {
    t: Vec<(Tok, usize)>,
    i: usize,
    fin: usize,
    columnas: &'a [String],
}

impl Parser<'_> {
    fn ver(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|x| &x.0)
    }
    fn pos(&self) -> usize {
        self.t.get(self.i).map(|x| x.1).unwrap_or(self.fin)
    }
    fn es_palabra(&self, opciones: &[&str]) -> bool {
        matches!(self.ver(), Some(Tok::Palabra(p)) if opciones.iter().any(|o| p.eq_ignore_ascii_case(o)))
    }
    fn o(&mut self) -> Result<Expr, ErrorExpr> {
        let mut v = vec![self.y()?];
        while self.es_palabra(&["o", "or", "||"]) {
            self.i += 1;
            v.push(self.y()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Expr::O(v) })
    }
    fn y(&mut self) -> Result<Expr, ErrorExpr> {
        let mut v = vec![self.no()?];
        while self.es_palabra(&["y", "and", "&&"]) {
            self.i += 1;
            v.push(self.no()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Expr::Y(v) })
    }
    fn no(&mut self) -> Result<Expr, ErrorExpr> {
        if self.es_palabra(&["no", "not", "!"]) {
            self.i += 1;
            return Ok(Expr::No(Box::new(self.no()?)));
        }
        if self.ver() == Some(&Tok::Abre) {
            self.i += 1;
            let e = self.o()?;
            if self.ver() != Some(&Tok::Cierra) {
                return error(self.pos(), "Falta cerrar el paréntesis");
            }
            self.i += 1;
            return Ok(e);
        }
        self.comparacion()
    }
    fn comparacion(&mut self) -> Result<Expr, ErrorExpr> {
        let pos = self.pos();
        let nombre = match self.ver() {
            Some(Tok::Palabra(p)) | Some(Tok::Cadena(p)) => p.clone(),
            _ => return error(pos, "Falta el nombre de una columna"),
        };
        let Some(col) = self.columnas.iter().position(|c| c.eq_ignore_ascii_case(&nombre) || normalizar(c) == normalizar(&nombre)) else {
            return error(pos, format!("No hay una columna «{nombre}»"));
        };
        self.i += 1;
        if self.es_palabra(&["vacío", "vacio", "vacía", "vacia", "empty"]) {
            self.i += 1;
            return Ok(Expr::Vacio { col });
        }
        let contiene = self.es_palabra(&["contiene", "contains"]);
        let op = match self.ver() {
            Some(Tok::Op(op)) => Some(*op),
            _ if contiene => None,
            _ => return error(self.pos(), format!("Falta un operador después de «{nombre}» (=, >, <, contiene, vacío)")),
        };
        self.i += 1;
        let valor = match self.ver() {
            Some(Tok::Palabra(p)) | Some(Tok::Cadena(p)) => p.clone(),
            _ => return error(self.pos(), "Falta el valor"),
        };
        self.i += 1;
        let texto = normalizar(&valor);
        Ok(match op {
            None => Expr::Contiene { col, texto },
            Some(op) => {
                let sep = if valor.contains(',') && !valor.contains('.') { b',' } else { b'.' };
                Expr::Comparar { col, op, num: tipos::numero(&valor, sep), fecha: tipos::fecha(&valor), texto }
            }
        })
    }
}

pub fn parsear(s: &str, columnas: &[String]) -> Result<Expr, ErrorExpr> {
    let t = lexer(s)?;
    if t.is_empty() {
        return error(0, "Escribe una condición, por ejemplo: monto > 100000");
    }
    let mut p = Parser { t, i: 0, fin: s.len(), columnas };
    let e = p.o()?;
    if p.i < p.t.len() {
        return error(p.pos(), "Sobra algo aquí: une las condiciones con «y» u «o»");
    }
    Ok(e)
}

fn comparar<T: PartialOrd>(a: T, b: T, op: Op) -> bool {
    match op {
        Op::Igual => a == b,
        Op::Distinto => a != b,
        Op::Mayor => a > b,
        Op::MayorIgual => a >= b,
        Op::Menor => a < b,
        Op::MenorIgual => a <= b,
    }
}

impl Expr {
    /// ¿La fila cumple? `seps` es el separador decimal de cada columna.
    pub fn cumple(&self, fila: &[Cow<'_, str>], seps: &[u8]) -> bool {
        let celda = |c: usize| fila.get(c).map(|x| x.as_ref()).unwrap_or("");
        match self {
            Expr::O(v) => v.iter().any(|e| e.cumple(fila, seps)),
            Expr::Y(v) => v.iter().all(|e| e.cumple(fila, seps)),
            Expr::No(e) => !e.cumple(fila, seps),
            Expr::Vacio { col } => celda(*col).trim().is_empty(),
            Expr::Contiene { col, texto } => normalizar(celda(*col)).contains(texto.as_str()),
            Expr::Comparar { col, op, texto, num, fecha } => {
                let v = celda(*col);
                if let (Some(f), Some(x)) = (fecha, tipos::fecha(v)) {
                    return comparar(x, *f, *op);
                }
                let sep = seps.get(*col).copied().unwrap_or(b'.');
                if let (Some(n), Some(x)) = (num, tipos::numero(v, sep)) {
                    return comparar(x, *n, *op);
                }
                comparar(normalizar(v.trim()).as_str(), texto.as_str(), *op)
            }
        }
    }
}

/// Sugerencias para la barra de filtro: qué parte del texto se reemplaza y las opciones (lo que se muestra, lo
/// que se escribe).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sugerencias {
    pub reemplaza: std::ops::Range<usize>,
    pub opciones: Vec<(String, String)>,
}

const CORTE: &[u8] = b" \t\r\n()=!<>&|";
const CONECTORES: [&str; 9] = ["y", "o", "no", "and", "or", "not", "&&", "||", "!"];
const OPERADORES: [&str; 8] = ["=", "!=", ">", ">=", "<", "<=", "contiene", "vacío"];

/// Lo que conviene escribir en la posición `cursor`: columnas donde va una columna, operadores después de una
/// columna, y «y»/«o» después de un valor. Mientras se escribe un valor no sugiere nada.
pub fn sugerir(texto: &str, cursor: usize, columnas: &[String]) -> Sugerencias {
    let cursor = cursor.min(texto.len());
    let antes = &texto[..cursor];
    // La palabra a medio escribir (o una cadena entre comillas sin cerrar).
    let comillas_abiertas = antes.matches('"').count() % 2 == 1;
    let ini = if comillas_abiertas {
        antes.rfind('"').unwrap_or(0)
    } else {
        antes.bytes().rposition(|b| CORTE.contains(&b) || b == b'"').map(|i| i + 1).unwrap_or(0)
    };
    let palabra = normalizar(antes[ini..].trim_start_matches('"'));
    // El token anterior a esa palabra.
    let previo = antes[..ini].trim_end();
    #[derive(PartialEq)]
    enum Lugar {
        Columna,
        Operador,
        Conector,
        Valor,
    }
    let lugar = if previo.is_empty() || previo.ends_with('(') {
        Lugar::Columna
    } else if previo.ends_with(['=', '<', '>']) {
        Lugar::Valor
    } else {
        let ultimo = if previo.ends_with('"') {
            let sin = &previo[..previo.len() - 1];
            let a = sin.rfind('"').map(|i| i + 1).unwrap_or(0);
            (sin[a..].to_string(), true)
        } else {
            let a = previo.bytes().rposition(|b| b == b' ' || b == b'(').map(|i| i + 1).unwrap_or(0);
            (previo[a..].to_string(), false)
        };
        let n = normalizar(&ultimo.0);
        let es_columna = columnas.iter().any(|c| normalizar(c) == n);
        if !ultimo.1 && CONECTORES.contains(&n.as_str()) {
            Lugar::Columna
        } else if !ultimo.1 && (n == "contiene" || n == "contains") {
            Lugar::Valor
        } else if es_columna && !antes_hay_operador(previo, &ultimo.0) {
            Lugar::Operador
        } else {
            Lugar::Conector
        }
    };
    let filtrar = |o: &str| palabra.is_empty() || normalizar(o).starts_with(&palabra) || normalizar(o).contains(&palabra);
    let opciones: Vec<(String, String)> = match lugar {
        Lugar::Columna => columnas
            .iter()
            .filter(|c| filtrar(c))
            .map(|c| {
                let simple = !c.is_empty() && !c.bytes().any(|b| CORTE.contains(&b) || b == b'"');
                (c.clone(), if simple { c.clone() } else { format!("\"{c}\"") })
            })
            .collect(),
        Lugar::Operador => OPERADORES.iter().filter(|o| palabra.is_empty() || normalizar(o).starts_with(&palabra)).map(|o| (o.to_string(), o.to_string())).collect(),
        Lugar::Conector => ["y", "o"].iter().filter(|o| palabra.is_empty() || o.starts_with(&palabra)).map(|o| (o.to_string(), o.to_string())).collect(),
        Lugar::Valor => vec![],
    };
    Sugerencias { reemplaza: ini..cursor, opciones }
}

/// ¿La palabra `ultimo` (al final de `previo`) es un valor de una comparación ya escrita (`a = ciudad`)?
fn antes_hay_operador(previo: &str, ultimo: &str) -> bool {
    let resto = previo[..previo.len().saturating_sub(ultimo.len())].trim_end().trim_end_matches('"').trim_end();
    resto.ends_with(['=', '<', '>']) || normalizar(resto).ends_with("contiene")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ins(t: &str) -> Vec<String> {
        sugerir(t, t.len(), &cols()).opciones.into_iter().map(|o| o.1).collect()
    }

    #[test]
    fn sugiere_columnas_operadores_y_conectores() {
        // Al empezar: todas las columnas; los nombres con espacios van entre comillas.
        assert_eq!(ins(""), vec!["monto", "ciudad", "notas", "\"fecha de pago\"", "a", "b"]);
        // Escribiendo una columna (sin tildes ni mayúsculas importan).
        assert_eq!(ins("CIU"), vec!["ciudad"]);
        assert_eq!(ins("monto > 5 y fe"), vec!["\"fecha de pago\""]);
        assert_eq!(ins("(no ciu"), vec!["ciudad"]);
        // Después de una columna: operadores.
        assert!(ins("ciudad ").contains(&"contiene".to_string()));
        assert_eq!(ins("ciudad con"), vec!["contiene"]);
        // Después de un valor: y / o.
        assert_eq!(ins("ciudad = \"Cali\" "), vec!["y", "o"]);
        // Escribiendo el valor: nada.
        assert!(ins("ciudad = Ca").is_empty());
        // Lo que se reemplaza es la palabra a medio escribir.
        let s = sugerir("monto > 5 y fe", 14, &cols());
        assert_eq!(s.reemplaza, 12..14);
    }

    fn cols() -> Vec<String> {
        ["monto", "ciudad", "notas", "fecha de pago", "a", "b"].map(String::from).to_vec()
    }

    fn fila(v: &[&'static str]) -> Vec<Cow<'static, str>> {
        v.iter().map(|s| Cow::Borrowed(*s)).collect()
    }

    fn cumple(e: &str, v: &[&'static str]) -> bool {
        parsear(e, &cols()).unwrap().cumple(&fila(v), &[b',', b'.', b'.', b'.', b'.', b'.'])
    }

    const F: [&str; 6] = ["150.000", "Cali", "Pago a crédito", "2026-03-01", "2", ""];

    #[test]
    fn mayor_que_numero() {
        assert!(cumple("monto > 100000", &F));
        assert!(!cumple("monto < 100000", &F));
        assert!(cumple("monto >= 150000", &F));
        assert!(cumple("monto != 1", &F));
    }

    #[test]
    fn texto_igual() {
        assert!(cumple("ciudad = \"cali\"", &F));
        assert!(cumple("ciudad == Cali", &F));
        assert!(!cumple("ciudad = Pasto", &F));
    }

    #[test]
    fn y_o_parentesis() {
        assert!(cumple("(a = 1 o a = 2) y b vacío", &F));
        assert!(!cumple("(a = 1 o a = 3) y b vacio", &F));
        assert!(cumple("a = 1 || a = 2 && ciudad = cali", &F));
    }

    #[test]
    fn no_niega() {
        assert!(cumple("no ciudad = Pasto", &F));
        assert!(!cumple("!(ciudad = Cali)", &F));
    }

    #[test]
    fn contiene_sin_tildes() {
        assert!(cumple("notas contiene \"CREDITO\"", &F));
        assert!(!cumple("notas contiene efectivo", &F));
    }

    #[test]
    fn columna_con_espacios() {
        assert!(cumple("\"fecha de pago\" >= 2026-01-01", &F));
        assert!(!cumple("\"Fecha de Pago\" > 2026-06-30", &F));
    }

    #[test]
    fn columna_inexistente_da_error_con_posicion() {
        let e = parsear("monto > 1 y precio < 3", &cols()).unwrap_err();
        assert_eq!(e.pos, 12);
        assert!(e.mensaje.contains("precio"));
    }

    #[test]
    fn expresion_incompleta_da_error() {
        assert!(parsear("monto >", &cols()).is_err());
        assert!(parsear("(monto > 1", &cols()).is_err());
        assert!(parsear("monto > 1 ciudad", &cols()).is_err());
        assert!(parsear("", &cols()).is_err());
    }

    #[test]
    fn normaliza() {
        assert_eq!(normalizar("Árbol ÑANDÚ"), "arbol nandu");
    }
}
