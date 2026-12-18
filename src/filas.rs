//! Dónde empieza cada fila y dónde está cada campo, respetando las comillas (un salto de línea entre comillas
//! no corta la fila). Trabaja sobre bytes de texto compatible con ASCII (UTF-8 o Windows-1252).
//! Las líneas en blanco no son filas.

use crate::dialecto::Dialecto;
use std::borrow::Cow;
use std::ops::Range;

/// Lo que hay que recordar para seguir indexando en el bloque siguiente.
#[derive(Clone, Copy, Debug)]
pub struct EstadoComillas {
    pub dentro: bool,
    /// Filas vistas hasta ahora (para anotar una de cada `cada`).
    pub filas: u64,
    /// El próximo byte que no sea salto de línea empieza una fila.
    pub en_inicio: bool,
    /// Campos de la fila actual y el máximo visto (para saber cuántas columnas hay).
    pub campos_fila: u32,
    pub max_campos: u32,
    /// Estado fino de las comillas (una comilla solo abre al principio del campo).
    pub q: Comillas,
}

/// Comillas al estilo de Excel: una comilla abre un campo entre comillas solo si es su primer byte; dentro, `""`
/// es una comilla literal. Una comilla en medio de un campo sin comillas (`24" monitor`) es un carácter más.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comillas {
    pub dentro: bool,
    inicio_campo: bool,
    tras_cierre: bool,
}

impl Default for Comillas {
    fn default() -> Self {
        Comillas { dentro: false, inicio_campo: true, tras_cierre: false }
    }
}

impl Comillas {
    /// Avanza un byte. Devuelve `true` si el byte está fuera de comillas (un delimitador o salto ahí cuenta).
    #[inline]
    pub fn paso(&mut self, b: u8, q: u8, delim: u8) -> bool {
        if self.dentro {
            if b == q {
                self.dentro = false;
                self.tras_cierre = true;
            }
            return false;
        }
        if b == q {
            if self.inicio_campo || self.tras_cierre {
                // Abre el campo, o es la segunda de un `""` dentro de uno.
                self.dentro = true;
            }
            self.inicio_campo = false;
            self.tras_cierre = false;
            return false;
        }
        self.tras_cierre = false;
        self.inicio_campo = b == delim || b == b'\n' || b == b'\r';
        true
    }
}

impl Default for EstadoComillas {
    fn default() -> Self {
        EstadoComillas { dentro: false, filas: 0, en_inicio: true, campos_fila: 0, max_campos: 0, q: Comillas::default() }
    }
}

/// Anota en `en` el byte de inicio (absoluto: `desde` + posición) de una de cada `cada` filas. Devuelve cuántas
/// filas empezaron en este pedazo.
pub fn indexar(texto: &[u8], d: &Dialecto, cada: usize, desde: u64, en: &mut Vec<u64>, estado: &mut EstadoComillas) -> u64 {
    let q = d.comillas;
    let cada = cada.max(1) as u64;
    let mut nuevas = 0;
    for (i, &b) in texto.iter().enumerate() {
        if estado.en_inicio {
            if b == b'\n' || b == b'\r' {
                continue;
            }
            estado.en_inicio = false;
            if estado.filas % cada == 0 {
                en.push(desde + i as u64);
            }
            estado.filas += 1;
            nuevas += 1;
            estado.campos_fila = 1;
            estado.max_campos = estado.max_campos.max(1);
            estado.q = Comillas::default();
        }
        let fuera = estado.q.paso(b, q, d.delimitador);
        estado.dentro = estado.q.dentro;
        if fuera && b == d.delimitador {
            estado.campos_fila += 1;
            estado.max_campos = estado.max_campos.max(estado.campos_fila);
        } else if fuera && (b == b'\n' || b == b'\r') {
            estado.en_inicio = true;
        }
    }
    nuevas
}

/// Final de la fila que empieza en `desde`: la posición del salto de línea (fuera de comillas) o el largo.
pub fn fin_de_fila(texto: &[u8], desde: usize, d: &Dialecto) -> usize {
    let mut c = Comillas::default();
    for (i, &b) in texto[desde..].iter().enumerate() {
        if c.paso(b, d.comillas, d.delimitador) && (b == b'\n' || b == b'\r') {
            return desde + i;
        }
    }
    texto.len()
}

/// Inicio de la fila siguiente a la que termina en `fin` (salta el salto de línea y las líneas en blanco).
pub fn siguiente_fila(texto: &[u8], fin: usize) -> usize {
    let mut i = fin;
    while i < texto.len() && (texto[i] == b'\n' || texto[i] == b'\r') {
        i += 1;
    }
    i
}

/// Rangos crudos (con comillas) de los campos de una fila sin su salto de línea.
pub fn campos(fila: &[u8], d: &Dialecto) -> Vec<Range<usize>> {
    let mut v = Vec::new();
    let (mut c, mut ini) = (Comillas::default(), 0);
    for (i, &b) in fila.iter().enumerate() {
        if c.paso(b, d.comillas, d.delimitador) && b == d.delimitador {
            v.push(ini..i);
            ini = i + 1;
        }
    }
    v.push(ini..fila.len());
    v
}

/// El valor de un campo: sin las comillas que lo rodean y con `""` convertido en `"`.
pub fn valor(crudo: &str, comillas: u8) -> Cow<'_, str> {
    let q = comillas as char;
    if crudo.len() >= 2 && crudo.starts_with(q) && crudo.ends_with(q) {
        let dentro = &crudo[1..crudo.len() - 1];
        let doble: String = [q, q].iter().collect();
        if dentro.contains(&doble) { Cow::Owned(dentro.replace(&doble, &q.to_string())) } else { Cow::Borrowed(dentro) }
    } else {
        Cow::Borrowed(crudo)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d() -> Dialecto {
        Dialecto::default()
    }

    fn todas(t: &[u8]) -> Vec<u64> {
        let mut v = Vec::new();
        indexar(t, &d(), 1, 0, &mut v, &mut EstadoComillas::default());
        v
    }

    fn filas_de(t: &str) -> Vec<Vec<String>> {
        let b = t.as_bytes();
        todas(b)
            .into_iter()
            .map(|i| {
                let i = i as usize;
                let f = &b[i..fin_de_fila(b, i, &d())];
                campos(f, &d()).into_iter().map(|r| valor(std::str::from_utf8(&f[r]).unwrap(), b'"').into_owned()).collect()
            })
            .collect()
    }

    #[test]
    fn comilla_suelta_no_se_traga_el_archivo() {
        let t = "a,b\n1,24\" monitor\n2,x\n3,\"di\"\"jo\"\n";
        assert_eq!(filas_de(t), vec![vec!["a", "b"], vec!["1", "24\" monitor"], vec!["2", "x"], vec!["3", "di\"jo"]]);
    }

    #[test]
    fn filas_simples() {
        assert_eq!(todas(b"a,b\n1,2\n3,4\n"), vec![0, 4, 8]);
        assert_eq!(filas_de("a,b\n1,2\n"), vec![vec!["a", "b"], vec!["1", "2"]]);
    }

    #[test]
    fn salto_dentro_de_comillas() {
        let f = filas_de("id,t\n1,\"uno\ndos\"\n2,x\n");
        assert_eq!(f.len(), 3);
        assert_eq!(f[1], vec!["1", "uno\ndos"]);
    }

    #[test]
    fn comillas_dobles_escapadas() {
        assert_eq!(valor("\"a \"\"b\"\"\"", b'"'), "a \"b\"");
        assert!(matches!(valor("simple", b'"'), Cow::Borrowed("simple")));
        assert_eq!(filas_de("\"x, y\",\"\"\n")[0], vec!["x, y", ""]);
    }

    #[test]
    fn crlf_no_deja_cr_en_el_valor() {
        let f = filas_de("a,b\r\n1,2\r\n");
        assert_eq!(f, vec![vec!["a", "b"], vec!["1", "2"]]);
    }

    #[test]
    fn ultima_fila_sin_salto() {
        assert_eq!(filas_de("a,b\n1,2"), vec![vec!["a", "b"], vec!["1", "2"]]);
    }

    #[test]
    fn lineas_en_blanco_no_son_filas() {
        assert_eq!(todas(b"a\n\n\nb\n\n").len(), 2);
    }

    #[test]
    fn filas_desparejas() {
        let f = filas_de("a,b,c\n1,2\n1,2,3,4,5\n");
        assert_eq!(f[1].len(), 2);
        assert_eq!(f[2].len(), 5);
    }

    #[test]
    fn campo_vacio_al_final() {
        assert_eq!(filas_de("a,b,\n")[0], vec!["a", "b", ""]);
    }

    #[test]
    fn cuenta_el_maximo_de_campos() {
        let mut e = EstadoComillas::default();
        indexar(b"a,b\n1,\"x,y\",3,4\n5\n", &d(), 1, 0, &mut Vec::new(), &mut e);
        assert_eq!(e.max_campos, 4);
    }

    #[test]
    fn indexar_cada_64() {
        let t: String = (0..1000).map(|i| format!("{i},x\n")).collect();
        let mut v = Vec::new();
        let n = indexar(t.as_bytes(), &d(), 64, 0, &mut v, &mut EstadoComillas::default());
        assert_eq!(n, 1000);
        assert_eq!(v.len(), 16);
        assert_eq!(v[0], 0);
        assert_eq!(&t[v[1] as usize..v[1] as usize + 3], "64,");
    }

    #[test]
    fn indexar_por_bloques_igual_que_entero() {
        let t = b"a,b\n1,\"largo\ncon salto, y \"\"comillas\"\"\"\n2,y\r\n3,z\n";
        let entero = todas(t);
        for corte in 1..t.len() {
            let (mut v, mut e) = (Vec::new(), EstadoComillas::default());
            let n1 = indexar(&t[..corte], &d(), 1, 0, &mut v, &mut e);
            let n2 = indexar(&t[corte..], &d(), 1, corte as u64, &mut v, &mut e);
            assert_eq!(v, entero, "corte en {corte}");
            assert_eq!(n1 + n2, 4);
        }
    }
}
