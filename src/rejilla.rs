//! Geometría de la tabla (qué fila y columna hay en cada punto, qué se ve con el scroll, páginas) y la
//! selección. Sin dibujo: se puede probar.

use std::ops::Range;

/// Rectángulo en píxeles de la ventana.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn tiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometria {
    /// Zona de la tabla (encabezado incluido).
    pub area: Rect,
    pub alto_fila: f32,
    pub alto_enc: f32,
    pub anchos: Vec<f32>,
    /// Columnas de datos fijas a la izquierda (además de los números de fila).
    pub fijas: usize,
    pub ancho_numeros: f32,
    /// Desplazamiento horizontal (de las columnas no fijas) y vertical.
    pub scroll: (f32, f32),
}

impl Geometria {
    fn x_datos(&self) -> f32 {
        self.area.x + self.ancho_numeros
    }

    fn ancho_fijas(&self) -> f32 {
        self.anchos.iter().take(self.fijas).sum()
    }

    pub fn ancho_total(&self) -> f32 {
        self.ancho_numeros + self.anchos.iter().sum::<f32>()
    }

    pub fn alto_total(&self, total: u64) -> f32 {
        self.alto_enc + total as f32 * self.alto_fila
    }

    /// Alto de la zona de filas.
    pub fn alto_cuerpo(&self) -> f32 {
        (self.area.h - self.alto_enc).max(0.0)
    }

    pub fn max_scroll(&self, total: u64) -> (f32, f32) {
        ((self.ancho_total() - self.area.w).max(0.0), (total as f32 * self.alto_fila - self.alto_cuerpo()).max(0.0))
    }

    pub fn acotar(&mut self, total: u64) {
        let (mx, my) = self.max_scroll(total);
        self.scroll = (self.scroll.0.clamp(0.0, mx), self.scroll.1.clamp(0.0, my));
    }

    /// Filas (posiciones) que se ven, aunque sea en parte.
    pub fn filas_visibles(&self, total: u64) -> Range<u64> {
        if self.alto_fila <= 0.0 || total == 0 {
            return 0..0;
        }
        let ini = (self.scroll.1 / self.alto_fila).floor().max(0.0) as u64;
        let fin = ((self.scroll.1 + self.alto_cuerpo()) / self.alto_fila).ceil() as u64;
        ini.min(total)..fin.min(total)
    }

    /// Posición vertical (ventana) de la parte de arriba de la fila `f`.
    pub fn y_fila(&self, f: u64) -> f32 {
        self.area.y + self.alto_enc + f as f32 * self.alto_fila - self.scroll.1
    }

    /// Posición horizontal (ventana) del borde izquierdo de la columna `c`.
    pub fn x_col(&self, c: usize) -> f32 {
        let antes: f32 = self.anchos.iter().take(c).sum();
        if c < self.fijas { self.x_datos() + antes } else { self.x_datos() + antes - self.scroll.0 }
    }

    /// Fila en el punto `y` (`None` en el encabezado o fuera de las filas).
    pub fn fila_en(&self, y: f32, total: u64) -> Option<u64> {
        let dy = y - self.area.y - self.alto_enc;
        if dy < 0.0 || y >= self.area.y + self.area.h {
            return None;
        }
        let f = ((dy + self.scroll.1) / self.alto_fila).floor() as u64;
        (f < total).then_some(f)
    }

    /// Columna en el punto `x` (`None` sobre los números de fila o fuera).
    pub fn col_en(&self, x: f32) -> Option<usize> {
        if x < self.x_datos() || x >= self.area.x + self.area.w {
            return None;
        }
        let borde_fijas = self.x_datos() + self.ancho_fijas();
        let rango = if x < borde_fijas { 0..self.fijas.min(self.anchos.len()) } else { self.fijas.min(self.anchos.len())..self.anchos.len() };
        rango.into_iter().find(|&c| x >= self.x_col(c) && x < self.x_col(c) + self.anchos[c])
    }

    /// Mueve el scroll lo justo para que la celda se vea entera.
    pub fn asegurar_visible(&mut self, fila: u64, col: usize, total: u64) {
        let arriba = fila as f32 * self.alto_fila;
        if arriba < self.scroll.1 {
            self.scroll.1 = arriba;
        } else if arriba + self.alto_fila > self.scroll.1 + self.alto_cuerpo() {
            self.scroll.1 = arriba + self.alto_fila - self.alto_cuerpo();
        }
        if col >= self.fijas && col < self.anchos.len() {
            let izq: f32 = self.anchos[self.fijas..col].iter().sum();
            let visible = self.area.w - self.ancho_numeros - self.ancho_fijas();
            if izq < self.scroll.0 {
                self.scroll.0 = izq;
            } else if izq + self.anchos[col] > self.scroll.0 + visible {
                self.scroll.0 = izq + self.anchos[col] - visible;
            }
        }
        self.acotar(total);
    }
}

/// Ancho natural de una columna: el más ancho de los textos medidos (con margen), entre `minimo` y `maximo`.
pub fn ancho_natural(muestras: &[f32], margen: f32, minimo: f32, maximo: f32) -> f32 {
    (muestras.iter().copied().fold(0.0, f32::max) + margen).clamp(minimo, maximo).round()
}

/// Filas de la página `n` (desde 0).
pub fn pagina(n: u64, por_pagina: u32, total: u64) -> Range<u64> {
    let p = por_pagina.max(1) as u64;
    (n * p).min(total)..((n + 1) * p).min(total)
}

pub fn paginas(por_pagina: u32, total: u64) -> u64 {
    total.div_ceil(por_pagina.max(1) as u64).max(1)
}

/// Selección rectangular: desde el ancla hasta el cursor (filas como posiciones visibles).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seleccion {
    pub ancla: (u64, usize),
    pub cursor: (u64, usize),
}

impl Seleccion {
    pub fn una(fila: u64, col: usize) -> Self {
        Seleccion { ancla: (fila, col), cursor: (fila, col) }
    }

    pub fn rango(&self) -> (Range<u64>, Range<usize>) {
        let (f0, f1) = (self.ancla.0.min(self.cursor.0), self.ancla.0.max(self.cursor.0));
        let (c0, c1) = (self.ancla.1.min(self.cursor.1), self.ancla.1.max(self.cursor.1));
        (f0..f1 + 1, c0..c1 + 1)
    }

    pub fn contiene(&self, fila: u64, col: usize) -> bool {
        let (f, c) = self.rango();
        f.contains(&fila) && c.contains(&col)
    }

    pub fn celdas(&self) -> u64 {
        let (f, c) = self.rango();
        (f.end - f.start) * (c.end - c.start) as u64
    }

    /// La primera fila, en la misma columna: al ordenar, filtrar o buscar cambian las filas pero no la columna que
    /// se está mirando (es la del panel de estadísticas).
    pub fn al_principio(&self, cols: usize) -> Self {
        Seleccion::una(0, self.cursor.1.min(cols.saturating_sub(1)))
    }

    /// Mueve el cursor; sin `extender`, el ancla lo sigue.
    pub fn mover(&mut self, df: i64, dc: i64, extender: bool, total: u64, cols: usize) {
        let f = (self.cursor.0 as i64 + df).clamp(0, total.saturating_sub(1) as i64) as u64;
        let c = (self.cursor.1 as i64 + dc).clamp(0, cols.saturating_sub(1) as i64) as usize;
        self.ir(f, c, extender);
    }

    pub fn ir(&mut self, fila: u64, col: usize, extender: bool) {
        self.cursor = (fila, col);
        if !extender {
            self.ancla = self.cursor;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn al_principio_conserva_la_columna() {
        assert_eq!(Seleccion::una(40, 3).al_principio(8), Seleccion::una(0, 3));
        // Una selección de varias columnas queda en la del cursor.
        let s = Seleccion { ancla: (2, 1), cursor: (9, 4) };
        assert_eq!(s.al_principio(8), Seleccion::una(0, 4));
        // Si la tabla ahora tiene menos columnas (se volvió a leer), en la última.
        assert_eq!(Seleccion::una(5, 7).al_principio(3), Seleccion::una(0, 2));
        assert_eq!(Seleccion::una(5, 7).al_principio(0), Seleccion::una(0, 0));
    }

    fn g() -> Geometria {
        Geometria {
            area: Rect { x: 0.0, y: 40.0, w: 300.0, h: 230.0 },
            alto_fila: 20.0,
            alto_enc: 30.0,
            anchos: vec![50.0, 100.0, 100.0, 100.0],
            fijas: 1,
            ancho_numeros: 40.0,
            scroll: (0.0, 0.0),
        }
    }

    #[test]
    fn filas_visibles_al_inicio_y_al_final() {
        let mut g = g();
        assert_eq!(g.filas_visibles(1000), 0..10);
        g.scroll.1 = 15.0;
        assert_eq!(g.filas_visibles(1000), 0..11);
        g.scroll.1 = 1e9;
        g.acotar(1000);
        assert_eq!(g.scroll.1, 1000.0 * 20.0 - 200.0);
        assert_eq!(g.filas_visibles(1000), 990..1000);
        assert_eq!(g.filas_visibles(0), 0..0);
    }

    #[test]
    fn fila_en_respeta_encabezado() {
        let mut g = g();
        assert_eq!(g.fila_en(50.0, 100), None);
        assert_eq!(g.fila_en(70.0, 100), Some(0));
        assert_eq!(g.fila_en(91.0, 100), Some(1));
        g.scroll.1 = 30.0;
        assert_eq!(g.fila_en(70.0, 100), Some(1));
        assert_eq!(g.fila_en(70.0, 1), None);
        assert_eq!(g.fila_en(300.0, 100), None);
    }

    #[test]
    fn col_en_con_columnas_fijas() {
        let mut g = g();
        assert_eq!(g.col_en(20.0), None);
        assert_eq!(g.col_en(45.0), Some(0));
        assert_eq!(g.col_en(95.0), Some(1));
        g.scroll.0 = 60.0;
        // La fija no se mueve; la 1 empieza en 90 - 60 = 30 pero queda tapada por la fija.
        assert_eq!(g.col_en(45.0), Some(0));
        assert_eq!(g.col_en(95.0), Some(1));
        assert_eq!(g.col_en(135.0), Some(2));
        assert_eq!(g.x_col(2), 40.0 + 150.0 - 60.0);
    }

    #[test]
    fn asegurar_visible_mueve_lo_justo() {
        let mut g = g();
        g.asegurar_visible(20, 3, 1000);
        assert_eq!(g.scroll.1, 21.0 * 20.0 - 200.0);
        assert_eq!(g.scroll.0, 300.0 - (300.0 - 40.0 - 50.0));
        g.asegurar_visible(0, 0, 1000);
        assert_eq!(g.scroll.1, 0.0);
    }

    #[test]
    fn pagina_ultima_incompleta() {
        assert_eq!(pagina(2, 100, 250), 200..250);
        assert_eq!(pagina(5, 100, 250), 250..250);
        assert_eq!(paginas(100, 250), 3);
        assert_eq!(paginas(100, 0), 1);
    }

    #[test]
    fn seleccion_con_mayus_extiende() {
        let mut s = Seleccion::una(5, 1);
        s.mover(2, 1, true, 100, 4);
        assert_eq!(s.rango(), (5..8, 1..3));
        assert_eq!(s.celdas(), 6);
        s.mover(1, 0, false, 100, 4);
        assert_eq!(s.rango(), (8..9, 2..3));
    }

    #[test]
    fn seleccion_no_sale_de_la_tabla() {
        let mut s = Seleccion::una(0, 0);
        s.mover(-5, -5, false, 10, 3);
        assert_eq!(s.cursor, (0, 0));
        s.mover(50, 50, false, 10, 3);
        assert_eq!(s.cursor, (9, 2));
    }

    #[test]
    fn ancho_natural_acotado() {
        assert_eq!(ancho_natural(&[10.0, 80.0], 24.0, 60.0, 360.0), 104.0);
        assert_eq!(ancho_natural(&[], 24.0, 60.0, 360.0), 60.0);
        assert_eq!(ancho_natural(&[900.0], 24.0, 60.0, 360.0), 360.0);
    }
}
