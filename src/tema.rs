//! Colores de Tabula (los del HTML de propuestas): neutros de la familia de Folio y un acento a elegir.

use crate::ajustes::{Ajustes, ModoColor};
use crate::letras::Rgba;

#[derive(Clone, Debug, PartialEq)]
pub struct Tema {
    pub oscuro: bool,
    pub fondo: Rgba,
    pub panel: Rgba,
    /// Superficie de la tabla.
    pub sup: Rgba,
    pub sup2: Rgba,
    pub sup3: Rgba,
    /// Encabezado de la tabla.
    pub cab: Rgba,
    pub borde: Rgba,
    pub linea: Rgba,
    pub texto: Rgba,
    pub suave: Rgba,
    pub tenue: Rgba,
    pub acento: Rgba,
    pub hover: Rgba,
    pub raya: Rgba,
    pub negativo: Rgba,
    pub aviso: Rgba,
    pub sel: Rgba,
    pub acento_suave: Rgba,
    pub acento_borde: Rgba,
    pub cebra: Rgba,
    pub cerrar: Rgba,
}

pub const fn c(hex: u32) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

const fn ca(hex: u32, a: u8) -> Rgba {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, a]
}

/// (nombre, color en claro, color en oscuro). El primero es el de fábrica.
pub const ACENTOS: [(&str, Rgba, Rgba); 8] = [
    ("Esmeralda", c(0x0f9a66), c(0x2ec98a)),
    ("Azul", c(0x2563eb), c(0x3b82f6)),
    ("Índigo", c(0x4f46e5), c(0x6366f1)),
    ("Violeta", c(0x9333ea), c(0xa855f7)),
    ("Rosa", c(0xdb2777), c(0xe5487a)),
    ("Naranja Folio", c(0xe8571c), c(0xff6a2c)),
    ("Ámbar", c(0xb7791f), c(0xd99a06)),
    ("Grafito", c(0x5b616c), c(0x7b818c)),
];

/// Mezcla `a` sobre `b` en proporción `k` (0 = b, 1 = a).
pub fn mezclar(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let m = |x: u8, y: u8| (x as f32 * k + y as f32 * (1.0 - k)).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), 255]
}

pub fn con_alfa(c: Rgba, a: u8) -> Rgba {
    [c[0], c[1], c[2], (c[3] as u32 * a as u32 / 255) as u8]
}

impl Tema {
    fn base(oscuro: bool, acento: Rgba) -> Tema {
        let mut t = if oscuro {
            Tema {
                oscuro,
                fondo: c(0x0f0f10),
                panel: c(0x161618),
                sup: c(0x1c1c1f),
                sup2: c(0x26262a),
                sup3: c(0x2e2e33),
                cab: c(0x202023),
                borde: c(0x34343a),
                linea: c(0x2a2a2f),
                texto: c(0xf2f2f2),
                suave: c(0xb4b4ba),
                tenue: c(0x7c7c84),
                acento,
                hover: ca(0xffffff, 15),
                raya: ca(0xffffff, 14),
                negativo: c(0xff6b6b),
                aviso: c(0xe8b339),
                sel: acento,
                acento_suave: acento,
                acento_borde: acento,
                cebra: acento,
                cerrar: c(0xc42b1c),
            }
        } else {
            Tema {
                oscuro,
                fondo: c(0xe9e9e6),
                panel: c(0xf1f1ee),
                sup: c(0xffffff),
                sup2: c(0xf4f4f2),
                sup3: c(0xebebe8),
                cab: c(0xf7f7f5),
                borde: c(0xdcdcd8),
                linea: c(0xececE8),
                texto: c(0x1b1b1d),
                suave: c(0x55555c),
                tenue: c(0x8a8a92),
                acento,
                hover: ca(0x000000, 13),
                raya: ca(0x000000, 13),
                negativo: c(0xd64545),
                aviso: c(0xb7791f),
                sel: acento,
                acento_suave: acento,
                acento_borde: acento,
                cebra: acento,
                cerrar: c(0xc42b1c),
            }
        };
        t.sel = mezclar(acento, t.sup, 0.15);
        t.acento_suave = con_alfa(acento, 36);
        t.acento_borde = con_alfa(acento, 115);
        t.cebra = mezclar(t.texto, t.sup, 0.032);
        t
    }

    /// El tema según los ajustes (modo de color y acento). `TABULA_TEMA=claro|oscuro` lo fuerza para probar.
    pub fn para(a: &Ajustes) -> Tema {
        let oscuro = match std::env::var("TABULA_TEMA").as_deref() {
            Ok("claro") => false,
            Ok("oscuro") => true,
            _ => match a.modo_color {
                ModoColor::Claro => false,
                ModoColor::Oscuro => true,
                ModoColor::Sistema => !crate::sistema::apps_en_claro(),
            },
        };
        let (_, claro, osc) = ACENTOS[a.acento.min(ACENTOS.len() - 1)];
        Tema::base(oscuro, if oscuro { osc } else { claro })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn acento_y_modo() {
        let mut a = Ajustes::default();
        a.modo_color = ModoColor::Oscuro;
        let t = Tema::para(&a);
        assert!(t.oscuro);
        assert_eq!(t.acento, c(0x2ec98a));
        a.modo_color = ModoColor::Claro;
        a.acento = 5;
        let t = Tema::para(&a);
        assert!(!t.oscuro);
        assert_eq!(t.acento, c(0xe8571c));
        assert_eq!(mezclar(c(0xffffff), c(0x000000), 0.5), c(0x808080));
    }
}
