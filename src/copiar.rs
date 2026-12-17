//! Copiar la selección como TSV (para pegar en Excel), Markdown, JSON o SQL `INSERT`.

use crate::tipos::{self, Tipo};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Tsv,
    Markdown,
    Json,
    Sql,
}

impl Formato {
    pub fn nombre(self) -> &'static str {
        match self {
            Formato::Tsv => "TSV",
            Formato::Markdown => "Markdown",
            Formato::Json => "JSON",
            Formato::Sql => "SQL INSERT",
        }
    }
}

/// Filas por cada `INSERT`.
pub const FILAS_POR_INSERT: usize = 500;

/// `tipos` y `seps` van alineados con `encabezados` (las columnas copiadas).
pub fn copiar(encabezados: &[&str], filas: &[Vec<String>], tipos: &[Tipo], seps: &[u8], f: Formato, tabla: &str) -> String {
    fn celda(fila: &[String], c: usize) -> &str {
        fila.get(c).map(String::as_str).unwrap_or("")
    }
    let tipo = |c: usize| tipos.get(c).copied().unwrap_or(Tipo::Texto);
    // Valor como literal: número normalizado, booleano o None si es texto.
    let literal = |v: &str, c: usize| -> Option<String> {
        let v = v.trim();
        match tipo(c) {
            Tipo::Entero | Tipo::Decimal => tipos::numero(v, seps.get(c).copied().unwrap_or(b'.')).map(numero_literal),
            Tipo::Booleano => tipos::booleano(v).map(|b| b.to_string()),
            _ => None,
        }
    };
    let mut s = String::new();
    match f {
        Formato::Tsv => {
            let limpio = |v: &str| v.replace(['\t', '\n', '\r'], " ");
            s.push_str(&encabezados.iter().map(|e| limpio(e)).collect::<Vec<_>>().join("\t"));
            s.push('\n');
            for fila in filas {
                s.push_str(&(0..encabezados.len()).map(|c| limpio(celda(fila, c))).collect::<Vec<_>>().join("\t"));
                s.push('\n');
            }
        }
        Formato::Markdown => {
            let md = |v: &str| v.replace('|', "\\|").replace(['\n', '\r'], " ");
            s.push_str(&format!("| {} |\n", encabezados.iter().map(|e| md(e)).collect::<Vec<_>>().join(" | ")));
            let rayas: Vec<&str> = (0..encabezados.len()).map(|c| if tipo(c).es_numerico() { "---:" } else { "---" }).collect();
            s.push_str(&format!("| {} |\n", rayas.join(" | ")));
            for fila in filas {
                s.push_str(&format!("| {} |\n", (0..encabezados.len()).map(|c| md(celda(fila, c))).collect::<Vec<_>>().join(" | ")));
            }
        }
        Formato::Json => {
            let txt = |v: &str| serde_json::to_string(v).unwrap_or_default();
            s.push_str("[\n");
            for (i, fila) in filas.iter().enumerate() {
                let campos: Vec<String> = (0..encabezados.len())
                    .map(|c| {
                        let v = celda(fila, c);
                        let val = if v.trim().is_empty() { "null".to_string() } else { literal(v, c).unwrap_or_else(|| txt(v)) };
                        format!("{}: {val}", txt(encabezados[c]))
                    })
                    .collect();
                s.push_str(&format!("  {{{}}}{}\n", campos.join(", "), if i + 1 < filas.len() { "," } else { "" }));
            }
            s.push_str("]\n");
        }
        Formato::Sql => {
            let cols = encabezados.iter().map(|e| identificador(e)).collect::<Vec<_>>().join(", ");
            for parte in filas.chunks(FILAS_POR_INSERT) {
                s.push_str(&format!("INSERT INTO {} ({cols}) VALUES\n", identificador(tabla)));
                for (i, fila) in parte.iter().enumerate() {
                    let vals: Vec<String> = (0..encabezados.len())
                        .map(|c| {
                            let v = celda(fila, c);
                            if v.trim().is_empty() {
                                "NULL".to_string()
                            } else {
                                literal(v, c).map(|l| l.to_uppercase()).unwrap_or_else(|| format!("'{}'", v.replace('\'', "''")))
                            }
                        })
                        .collect();
                    s.push_str(&format!("  ({}){}\n", vals.join(", "), if i + 1 < parte.len() { "," } else { ";" }));
                }
            }
        }
    }
    s
}

fn numero_literal(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") }
}

/// Identificador SQL: tal cual si es simple, si no entre comillas dobles.
fn identificador(s: &str) -> String {
    let simple = s.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_') && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if simple { s.to_string() } else { format!("\"{}\"", s.replace('"', "\"\"")) }
}

/// Nombre de tabla SQL a partir del archivo: minúsculas, sin tildes, solo `[a-z0-9_]`.
pub fn nombre_tabla(ruta: &Path) -> String {
    let base = ruta.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut n = String::new();
    for c in crate::expresion::normalizar(&base).chars() {
        if c.is_ascii_alphanumeric() {
            n.push(c);
        } else if !n.ends_with('_') {
            n.push('_');
        }
    }
    let n = n.trim_matches('_').to_string();
    if n.is_empty() {
        "tabla".into()
    } else if n.starts_with(|c: char| c.is_ascii_digit()) {
        format!("t_{n}")
    } else {
        n
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn datos() -> (Vec<&'static str>, Vec<Vec<String>>, Vec<Tipo>, Vec<u8>) {
        (
            vec!["ciudad", "monto", "nota"],
            vec![
                vec!["Cali".into(), "1.234,5".into(), "it's".into()],
                vec!["Pasto".into(), "".into(), "a|b".into()],
            ],
            vec![Tipo::Texto, Tipo::Decimal, Tipo::Texto],
            vec![b'.', b',', b'.'],
        )
    }

    fn con(f: Formato) -> String {
        let (e, v, t, s) = datos();
        copiar(&e, &v, &t, &s, f, "ventas")
    }

    #[test]
    fn tsv() {
        assert_eq!(con(Formato::Tsv), "ciudad\tmonto\tnota\nCali\t1.234,5\tit's\nPasto\t\ta|b\n");
    }

    #[test]
    fn tsv_sin_tabs_ni_saltos_dentro() {
        let s = copiar(&["a"], &[vec!["x\ty\nz".into()]], &[Tipo::Texto], &[b'.'], Formato::Tsv, "t");
        assert_eq!(s, "a\nx y z\n");
    }

    #[test]
    fn markdown() {
        assert_eq!(con(Formato::Markdown), "| ciudad | monto | nota |\n| --- | ---: | --- |\n| Cali | 1.234,5 | it's |\n| Pasto |  | a\\|b |\n");
    }

    #[test]
    fn json() {
        assert_eq!(
            con(Formato::Json),
            "[\n  {\"ciudad\": \"Cali\", \"monto\": 1234.5, \"nota\": \"it's\"},\n  {\"ciudad\": \"Pasto\", \"monto\": null, \"nota\": \"a|b\"}\n]\n"
        );
        let s = copiar(&["ok", "n"], &[vec!["true".into(), "3".into()]], &[Tipo::Booleano, Tipo::Entero], &[b'.', b'.'], Formato::Json, "t");
        assert_eq!(s, "[\n  {\"ok\": true, \"n\": 3}\n]\n");
        assert!(serde_json::from_str::<serde_json::Value>(&con(Formato::Json)).is_ok());
    }

    #[test]
    fn sql() {
        assert_eq!(con(Formato::Sql), "INSERT INTO ventas (ciudad, monto, nota) VALUES\n  ('Cali', 1234.5, 'it''s'),\n  ('Pasto', NULL, 'a|b');\n");
        let s = copiar(&["fecha de pago"], &[vec!["x".into()]], &[Tipo::Texto], &[b'.'], Formato::Sql, "t");
        assert!(s.starts_with("INSERT INTO t (\"fecha de pago\") VALUES"));
    }

    #[test]
    fn sql_parte_cada_500() {
        let filas: Vec<Vec<String>> = (0..1001).map(|i| vec![i.to_string()]).collect();
        let s = copiar(&["n"], &filas, &[Tipo::Entero], &[b'.'], Formato::Sql, "t");
        assert_eq!(s.matches("INSERT INTO").count(), 3);
        assert_eq!(s.matches(';').count(), 3);
    }

    #[test]
    fn nombre_de_tabla() {
        assert_eq!(nombre_tabla(Path::new(r"C:\x\Ventas 2026 (copia).csv")), "ventas_2026_copia");
        assert_eq!(nombre_tabla(Path::new("2026.csv")), "t_2026");
        assert_eq!(nombre_tabla(Path::new("Año_fiscal.tsv")), "ano_fiscal");
    }
}
