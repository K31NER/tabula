//! Estadísticas de una columna (para el panel de la vista Analista y Ctrl + I) y resumen de la selección (barra
//! de estado). Se calculan en una pasada con un acumulador, así sirven también en el modo por partes.

use crate::tipos::{self, Tipo};
use std::collections::HashMap;

/// Distintos que se cuentan exactos; más allá se deja de contar.
pub const TOPE_UNICOS: usize = 100_000;
/// Valores que se guardan para la mediana.
pub const TOPE_MEDIANA: usize = 10_000_000;
pub const CUBETAS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Estadisticas {
    pub tipo: Tipo,
    pub total: u64,
    pub nulos: u64,
    pub unicos: u64,
    pub unicos_exacto: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub media: Option<f64>,
    pub mediana: Option<f64>,
    pub desviacion: Option<f64>,
    pub histograma: [u32; CUBETAS],
    /// Los 5 valores más frecuentes con cuántas veces aparecen.
    pub frecuentes: Vec<(String, u64)>,
}

pub struct Acumulador {
    tipo: Tipo,
    sep: u8,
    total: u64,
    nulos: u64,
    conteo: HashMap<String, u64>,
    desbordado: bool,
    valores: Vec<f64>,
    mediana_ok: bool,
    n: u64,
    media: f64,
    m2: f64,
    min: f64,
    max: f64,
}

impl Acumulador {
    pub fn nuevo(tipo: Tipo, sep: u8) -> Self {
        Acumulador {
            tipo,
            sep,
            total: 0,
            nulos: 0,
            conteo: HashMap::new(),
            desbordado: false,
            valores: Vec::new(),
            mediana_ok: true,
            n: 0,
            media: 0.0,
            m2: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }

    fn como_numero(&self, v: &str) -> Option<f64> {
        match self.tipo {
            Tipo::Entero | Tipo::Decimal => tipos::numero(v, self.sep),
            Tipo::Fecha => tipos::fecha(v),
            _ => None,
        }
    }

    pub fn sumar(&mut self, v: &str) {
        self.total += 1;
        let v = v.trim();
        if v.is_empty() {
            self.nulos += 1;
            return;
        }
        if let Some(c) = self.conteo.get_mut(v) {
            *c += 1;
        } else if self.conteo.len() < TOPE_UNICOS {
            self.conteo.insert(v.to_string(), 1);
        } else {
            self.desbordado = true;
        }
        if let Some(x) = self.como_numero(v) {
            self.n += 1;
            let d = x - self.media;
            self.media += d / self.n as f64;
            self.m2 += d * (x - self.media);
            self.min = self.min.min(x);
            self.max = self.max.max(x);
            if self.mediana_ok {
                if self.valores.len() < TOPE_MEDIANA {
                    self.valores.push(x);
                } else {
                    self.mediana_ok = false;
                    self.valores = Vec::new();
                }
            }
        }
    }

    pub fn terminar(mut self) -> Estadisticas {
        let hay = self.n > 0;
        let mut histograma = [0u32; CUBETAS];
        let mut mediana = None;
        if hay && self.mediana_ok {
            let ancho = (self.max - self.min) / CUBETAS as f64;
            for &x in &self.valores {
                let i = if ancho > 0.0 { (((x - self.min) / ancho) as usize).min(CUBETAS - 1) } else { 0 };
                histograma[i] += 1;
            }
            self.valores.sort_by(f64::total_cmp);
            let k = self.valores.len();
            mediana = Some(if k % 2 == 1 { self.valores[k / 2] } else { (self.valores[k / 2 - 1] + self.valores[k / 2]) / 2.0 });
        }
        let mut frecuentes: Vec<(String, u64)> = self.conteo.iter().map(|(k, &v)| (k.clone(), v)).collect();
        frecuentes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        frecuentes.truncate(5);
        Estadisticas {
            tipo: self.tipo,
            total: self.total,
            nulos: self.nulos,
            unicos: self.conteo.len() as u64,
            unicos_exacto: !self.desbordado,
            min: hay.then_some(self.min),
            max: hay.then_some(self.max),
            media: hay.then_some(self.media),
            mediana,
            desviacion: (self.n > 1).then(|| (self.m2 / (self.n - 1) as f64).sqrt()),
            histograma,
            frecuentes,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Resumen {
    pub suma: Option<f64>,
    pub promedio: Option<f64>,
    /// Celdas no vacías.
    pub conteo: u64,
    pub numericos: u64,
}

/// Suma, promedio y conteo de las celdas seleccionadas (las que no son número no suman).
pub fn resumen<'a>(vals: impl Iterator<Item = &'a str>, sep: u8) -> Resumen {
    let mut r = Resumen::default();
    let mut suma = 0.0;
    for v in vals {
        if v.trim().is_empty() {
            continue;
        }
        r.conteo += 1;
        if let Some(x) = tipos::numero(v, sep) {
            r.numericos += 1;
            suma += x;
        }
    }
    if r.numericos > 0 {
        r.suma = Some(suma);
        r.promedio = Some(suma / r.numericos as f64);
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn est(v: &[&str], tipo: Tipo) -> Estadisticas {
        let mut a = Acumulador::nuevo(tipo, b'.');
        for x in v {
            a.sumar(x);
        }
        a.terminar()
    }

    #[test]
    fn numeros_basicos() {
        let e = est(&["1", "2", "3", "4", ""], Tipo::Entero);
        assert_eq!((e.total, e.nulos), (5, 1));
        assert_eq!((e.min, e.max, e.media, e.mediana), (Some(1.0), Some(4.0), Some(2.5), Some(2.5)));
        assert!((e.desviacion.unwrap() - 1.29099).abs() < 1e-4);
        assert_eq!(e.unicos, 4);
        assert!(e.unicos_exacto);
    }

    #[test]
    fn histograma_suma_total() {
        let v: Vec<String> = (0..100).map(|i| i.to_string()).collect();
        let e = est(&v.iter().map(String::as_str).collect::<Vec<_>>(), Tipo::Entero);
        assert_eq!(e.histograma.iter().sum::<u32>(), 100);
        assert!(e.histograma[CUBETAS - 1] > 0);
    }

    #[test]
    fn frecuentes_ordenados() {
        let e = est(&["b", "a", "b", "c", "b", "a"], Tipo::Texto);
        assert_eq!(e.frecuentes[0], ("b".to_string(), 3));
        assert_eq!(e.frecuentes[1], ("a".to_string(), 2));
        assert_eq!(e.min, None);
        assert_eq!(e.histograma, [0; CUBETAS]);
    }

    #[test]
    fn unicos_tope() {
        let mut a = Acumulador::nuevo(Tipo::Texto, b'.');
        for i in 0..=TOPE_UNICOS {
            a.sumar(&format!("v{i}"));
        }
        let e = a.terminar();
        assert!(!e.unicos_exacto);
        assert_eq!(e.unicos, TOPE_UNICOS as u64);
    }

    #[test]
    fn fechas_min_max() {
        let e = est(&["2026-03-01", "2026-01-15", "2026-12-31"], Tipo::Fecha);
        assert_eq!(e.min, tipos::fecha("2026-01-15"));
        assert_eq!(e.max, tipos::fecha("2026-12-31"));
    }

    #[test]
    fn un_solo_valor() {
        let e = est(&["7"], Tipo::Entero);
        assert_eq!(e.desviacion, None);
        assert_eq!(e.histograma[0], 1);
    }

    #[test]
    fn resumen_ignora_texto() {
        let r = resumen(["10", "x", "20", ""].into_iter(), b'.');
        assert_eq!(r, Resumen { suma: Some(30.0), promedio: Some(15.0), conteo: 3, numericos: 2 });
        assert_eq!(resumen(["a"].into_iter(), b'.').suma, None);
    }
}
