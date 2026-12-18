//! Todo lo que se dibuja: barra de título, barras de cada vista, la tabla, el panel de estadísticas, la barra de
//! estado y los avisos. Los paneles de filtro, ajustes y atajos están en `paneles.rs`.

use crate::ajustes::{Cuadricula, Navegacion, Vista};
use crate::consulta::{Filtro, Sentido, Visibles};
use crate::expresion::normalizar;
use crate::iconos::Iconos;
use crate::letras::{self, Fam, Letras, Recorte, Rgba};
use crate::pincel;
use crate::rejilla::Rect;
use crate::tema::{con_alfa, Tema};
use crate::tipos::{self, Tipo};
use crate::ventana::{tam_legible, App, Datos, Foco, Zona, BARRA, BARRA_EXTRA, ESTADO, PANEL};
use tiny_skia::Pixmap;

/// Lo necesario para dibujar, sin tomar prestada la `App` entera.
pub struct Pincel<'a> {
    pub p: &'a mut Pixmap,
    pub le: &'a mut Letras,
    pub ic: &'a mut Iconos,
    pub zonas: &'a mut Vec<(Rect, Zona)>,
    pub t: Tema,
    pub e: f32,
}

impl Pincel<'_> {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
        if w > 0.0 && h > 0.0 {
            pincel::rect(self.p, x, y, w, h, r, c);
        }
    }

    /// Rectángulo recortado a `rec`.
    pub fn rect_en(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba, rec: Recorte) {
        let x0 = x.max(rec.x0 as f32);
        let y0 = y.max(rec.y0 as f32);
        let x1 = (x + w).min(rec.x1 as f32);
        let y1 = (y + h).min(rec.y1 as f32);
        if x1 > x0 && y1 > y0 {
            pincel::rect(self.p, x0, y0, x1 - x0, y1 - y0, 0.0, c);
        }
    }

    pub fn borde(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, g: f32, c: Rgba) {
        if w > 0.0 && h > 0.0 {
            pincel::borde(self.p, x, y, w, h, r, g, c);
        }
    }

    pub fn zona(&mut self, x: f32, y: f32, w: f32, h: f32, z: Zona) {
        self.zonas.push((Rect { x, y, w, h }, z));
    }

    pub fn ancho(&mut self, s: &str, tam: f32, peso: u16, fam: Fam) -> f32 {
        letras::ancho(&self.le.etiqueta(s, tam, peso, fam, 0.0))
    }

    /// Texto de una línea centrado verticalmente en `y .. y + h`; devuelve el ancho dibujado.
    #[allow(clippy::too_many_arguments)]
    pub fn texto(&mut self, s: &str, x: f32, y: f32, h: f32, tam: f32, peso: u16, fam: Fam, c: Rgba, max: f32, rec: Recorte) -> f32 {
        let b = self.le.etiqueta(s, tam, peso, fam, max);
        let lh = b.metrics().line_height;
        let ty = (y + (h - lh) / 2.0).round();
        self.le.pintar(self.p, &b, x.round(), ty, c, rec);
        letras::ancho(&b)
    }

    /// Igual que `texto` pero alineado a la derecha en `x_der`.
    #[allow(clippy::too_many_arguments)]
    pub fn texto_der(&mut self, s: &str, x_der: f32, y: f32, h: f32, tam: f32, peso: u16, fam: Fam, c: Rgba, max: f32, rec: Recorte) -> f32 {
        let b = self.le.etiqueta(s, tam, peso, fam, max);
        let w = letras::ancho(&b);
        let lh = b.metrics().line_height;
        self.le.pintar(self.p, &b, (x_der - w).round(), (y + (h - lh) / 2.0).round(), c, rec);
        w
    }

    pub fn icono(&mut self, n: &'static str, x: f32, y: f32, tam: f32, c: Rgba) {
        self.ic.dibujar(self.p, n, x, y, tam, c);
    }

    /// Rayado tenue para celdas vacías.
    pub fn rayado(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        let paso = 6.0 * self.e;
        let mut o = 0.0;
        while o < w + h {
            let (mut x1, mut y1) = (x + o, y);
            let (mut x2, mut y2) = (x + o - h, y + h);
            if x1 > x + w {
                y1 += x1 - (x + w);
                x1 = x + w;
            }
            if x2 < x {
                y2 -= x - x2;
                x2 = x;
            }
            if y2 > y1 {
                pincel::trazo(self.p, &[(x1, y1), (x2, y2)], (0.8 * self.e).max(1.0), c);
            }
            o += paso;
        }
    }

    /// Botón de icono de la barra (con fondo al pasar el ratón).
    #[allow(clippy::too_many_arguments)]
    pub fn boton(&mut self, n: &'static str, x: f32, y: f32, w: f32, h: f32, z: Zona, sobre: bool, activo: bool, color: Rgba) {
        let e = self.e;
        if activo {
            let c = self.t.acento_suave;
            self.rect(x, y, w, h, 7.0 * e, c);
        } else if sobre {
            let c = self.t.hover;
            self.rect(x, y, w, h, 7.0 * e, c);
        }
        let tam = (18.0 * e).round();
        self.icono(n, x + (w - tam) / 2.0, y + (h - tam) / 2.0, tam, color);
        self.zona(x, y, w, h, z);
    }

    /// Campo de texto de una línea (con el cursor si tiene el foco).
    #[allow(clippy::too_many_arguments)]
    pub fn campo(&mut self, x: f32, y: f32, w: f32, h: f32, texto: &str, cursor: Option<usize>, todo: bool, vacio: &str, z: Zona, parpadeo: bool, error: bool) {
        let e = self.e;
        let t = self.t.clone();
        self.rect(x, y, w, h, 7.0 * e, t.sup);
        let borde = if error { t.negativo } else if cursor.is_some() { t.acento } else { t.borde };
        self.borde(x, y, w, h, 7.0 * e, if cursor.is_some() { 1.5 * e } else { e }, borde);
        self.zona(x, y, w, h, z);
        let tam = (12.5 * e).round();
        let pad = 9.0 * e;
        let rec = Recorte::de(x + pad - 2.0, y, w - 2.0 * pad + 4.0, h);
        if texto.is_empty() {
            self.texto(vacio, x + pad, y, h, tam, 400, Fam::Sans, t.tenue, w - 2.0 * pad, rec);
        }
        let antes = cursor.map(|c| &texto[..c.min(texto.len())]).unwrap_or("");
        let w_antes = if texto.is_empty() { 0.0 } else { self.ancho(antes, tam, 400, Fam::Sans) };
        let w_todo = if texto.is_empty() { 0.0 } else { self.ancho(texto, tam, 400, Fam::Sans) };
        let desplaz = (w_antes - (w - 2.0 * pad) + 4.0 * e).max(0.0);
        if todo && !texto.is_empty() {
            self.rect(x + pad - desplaz, y + 6.0 * e, w_todo, h - 12.0 * e, 3.0 * e, con_alfa(t.acento, 70));
        }
        if !texto.is_empty() {
            self.texto(texto, x + pad - desplaz, y, h, tam, 400, Fam::Sans, t.texto, 0.0, rec);
        }
        if cursor.is_some() && parpadeo {
            self.rect(x + pad - desplaz + w_antes, y + 7.0 * e, (1.5 * e).round().max(1.0), h - 14.0 * e, 0.0, t.acento);
        }
    }
}

pub fn icono_tipo(t: Tipo) -> &'static str {
    match t {
        Tipo::Texto => "texto",
        Tipo::Entero => "numero",
        Tipo::Decimal => "decimal",
        Tipo::Fecha => "fecha",
        Tipo::Booleano => "booleano",
        Tipo::Vacio => "vacio",
    }
}

/// Letra de columna como en las hojas de cálculo: A … Z, AA …
pub fn letra_columna(mut c: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push((b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.iter().rev().collect()
}

impl App {
    pub fn pincel(&mut self) -> Pincel<'_> {
        Pincel { p: &mut self.lienzo, le: &mut self.le, ic: &mut self.ic, zonas: &mut self.zonas, t: self.tema.clone(), e: self.e }
    }

    pub fn formatear(&self, x: f64, t: Tipo) -> String {
        match t {
            Tipo::Fecha => tipos::fecha_texto(x),
            Tipo::Entero => tipos::formatear(x, self.aj.formato_num, 0),
            _ => {
                let dec = if x.abs() >= 1000.0 { 1 } else { 2 };
                tipos::formatear(x, self.aj.formato_num, if x.fract() == 0.0 { 0 } else { dec })
            }
        }
    }

    pub fn pintar(&mut self) {
        self.revisar_agregar();
        self.zonas.clear();
        self.caja_expresion = None;
        let (w, h, e) = (self.w as f32, self.h as f32, self.e);
        let t = self.tema.clone();
        self.lienzo.fill(tiny_skia::Color::from_rgba8(t.panel[0], t.panel[1], t.panel[2], 255));
        let arriba = (BARRA * e).round();
        let abajo = h - (ESTADO * e).round();
        self.pintar_titulo(w, arriba);
        let mut y = arriba;
        if self.doc.is_some() {
            y = self.pintar_barras_extra(y, w);
            let panel = if self.panel_visible() { (PANEL * e).round() } else { 0.0 };
            let area = Rect { x: 0.0, y, w: w - panel, h: (abajo - y).max(0.0) };
            self.pintar_tabla(area);
            if panel > 0.0 {
                let r = Rect { x: w - panel, y, w: panel, h: abajo - y };
                if self.agregar.is_some() {
                    self.pintar_agregar(r);
                } else {
                    self.pintar_panel(r);
                }
            }
            self.pintar_estado(abajo, w, h - abajo);
        } else {
            self.pintar_vacio(Rect { x: 0.0, y, w, h: h - y });
        }
        // Progreso fino bajo la barra de título.
        let prog = self.progreso.or_else(|| self.doc.as_ref().and_then(|d| d.indexando));
        if let Some(p) = prog {
            let mut pi = self.pincel();
            pi.rect(0.0, arriba - 2.0 * e, w, 2.0 * e, 0.0, t.acento_suave);
            pi.rect(0.0, arriba - 2.0 * e, (w * p.clamp(0.02, 1.0)).round(), 2.0 * e, 0.0, t.acento);
        }
        if self.foco == Foco::IrA {
            self.pintar_ir_a(w, arriba);
        }
        if self.doc.as_ref().is_some_and(|d| d.filtro.is_some()) {
            crate::paneles::pintar_filtro(self);
        }
        self.pintar_sugerencias();
        if let Some(a) = self.aviso.clone() {
            let tam = (12.5 * e).round();
            let mut pi = self.pincel();
            let tw = pi.ancho(&a, tam, 500, Fam::Sans);
            let (bw, bh) = (tw + 32.0 * e, 34.0 * e);
            let (bx, by) = ((w - bw) / 2.0, abajo - bh - 14.0 * e);
            pincel::sombra(pi.p, bx, by, bw, bh, 10.0 * e, 4.0 * e, 14.0 * e, [0, 0, 0, if t.oscuro { 120 } else { 40 }]);
            pi.rect(bx, by, bw, bh, 10.0 * e, t.sup3);
            pi.texto(&a, bx + 16.0 * e, by, bh, tam, 500, Fam::Sans, t.texto, 0.0, Recorte::de(0.0, 0.0, w, h));
        }
        if self.ajustes_abiertos {
            crate::paneles::pintar_ajustes(self);
        }
        if self.atajos_abiertos {
            crate::paneles::pintar_atajos(self);
        }
    }

    fn pintar_titulo(&mut self, w: f32, bh: f32) {
        let e = self.e;
        let t = self.tema.clone();
        let sobre = self.sobre;
        let activa = self.activa;
        let vista = self.aj.vista;
        let buscar_visible = self.buscar_visible || self.doc.as_ref().is_some_and(|d| !d.consulta.busqueda.is_empty());
        let busqueda = self.doc.as_ref().map(|d| d.consulta.busqueda.clone()).unwrap_or_default();
        // En modo pestañas (o si hay más de una) la barra muestra las pestañas en vez del nombre.
        let pestanas = if !self.otras.is_empty() || (self.aj.abrir_en == crate::ajustes::AbrirEn::Pestana && self.doc.is_some()) { self.pestanas() } else { Vec::new() };
        let pos_pestana = self.pos_pestana;
        let foco = self.foco;
        let entrada = self.entrada.clone();
        let parpadeo = self.parpadeo;
        let todo = Recorte::de(0.0, 0.0, w, bh);
        // Botón «+» del modo Agregar: `None` si la tabla no admite agregar filas.
        let agregar = self.doc.as_ref().map(|_| (self.puede_agregar(), self.agregar.is_some()));
        let (nombre, contador, estado, bloqueado, editable) = match self.doc.as_ref() {
            Some(d) => {
                let filas = d.datos.filas();
                let cont = format!("{} × {}", tipos::formatear(filas as f64, self.aj.formato_num, 0), d.datos.r().columnas());
                let estado = if let Some(err) = &d.error_guardar {
                    Some((format!("No se pudo guardar: {err}"), t.negativo))
                } else if d.ediciones.pendientes() {
                    Some(("• Sin guardar".to_string(), t.aviso))
                } else if !d.bloqueado {
                    Some(("Editando".to_string(), t.acento))
                } else {
                    None
                };
                (d.nombre(), cont, estado, d.bloqueado, d.datos.r().editable())
            }
            None => ("Tabula".to_string(), String::new(), None, true, false),
        };
        let mut pi = self.pincel();
        pi.zona(0.0, 0.0, w, bh, Zona::Titulo);
        // Botones de ventana a la derecha.
        let bw = (46.0 * e).round();
        let mut x = w - bw;
        for (n, z) in [("cerrar", Zona::Cerrar), ("maximizar", Zona::Max), ("minimizar", Zona::Min)] {
            let s = sobre == Some(z);
            if s {
                pi.rect(x, 0.0, bw, bh, 0.0, if z == Zona::Cerrar { t.cerrar } else { t.hover });
            }
            let c = if s && z == Zona::Cerrar { [255, 255, 255, 255] } else if activa { t.suave } else { t.tenue };
            let tam = (16.0 * e).round();
            pi.icono(n, x + (bw - tam) / 2.0, (bh - tam) / 2.0, tam, c);
            pi.zona(x, 0.0, bw, bh, z);
            x -= bw;
        }
        x += bw - 10.0 * e;
        let b = (32.0 * e).round();
        let by = ((bh - b) / 2.0).round();
        // Ajustes, candado, vistas y búsqueda.
        x -= b;
        pi.boton("ajustes", x, by, b, b, Zona::Ajustes, sobre == Some(Zona::Ajustes), false, t.suave);
        x -= b + 4.0 * e;
        pi.boton("carpeta", x, by, b, b, Zona::AbrirArchivo, sobre == Some(Zona::AbrirArchivo), false, t.suave);
        if !nombre.is_empty() && !contador.is_empty() {
            x -= b + 4.0 * e;
            let (ic, c) = if !editable { ("candado", t.tenue) } else if bloqueado { ("candado", t.suave) } else { ("candado-abierto", t.acento) };
            pi.boton(ic, x, by, b, b, Zona::Candado, sobre == Some(Zona::Candado), !bloqueado, c);
            if let Some((puede, activo)) = agregar {
                // En Excel, Parquet y SQLite se ve apagado (al tocarlo explica por qué).
                x -= b + 4.0 * e;
                let z = Zona::Agregar(crate::modo_agregar::ZonaAgregar::Boton);
                let color = if !puede { t.tenue } else if activo { t.acento } else { t.suave };
                pi.boton("mas", x, by, b, b, z, puede && sobre == Some(z), activo, color);
            }
            // Selector de vista (segmentado).
            let seg = (30.0 * e).round();
            let sw = seg * 3.0 + 6.0 * e;
            x -= sw + 10.0 * e;
            pi.rect(x, by, sw, b, 8.0 * e, t.sup2);
            for (i, (v, ic)) in [(Vista::Minimal, "ventana"), (Vista::Densa, "terminal"), (Vista::Analista, "estadisticas")].into_iter().enumerate() {
                let sx = x + 3.0 * e + i as f32 * seg;
                let activo = v == vista;
                if activo {
                    pi.rect(sx, by + 3.0 * e, seg, b - 6.0 * e, 6.0 * e, t.sup);
                    pi.borde(sx, by + 3.0 * e, seg, b - 6.0 * e, 6.0 * e, e, t.borde);
                } else if sobre == Some(Zona::Vista(v)) {
                    pi.rect(sx, by + 3.0 * e, seg, b - 6.0 * e, 6.0 * e, t.hover);
                }
                let tam = (16.0 * e).round();
                pi.icono(ic, sx + (seg - tam) / 2.0, by + (b - tam) / 2.0, tam, if activo { t.acento } else { t.tenue });
                pi.zona(sx, by, seg, b, Zona::Vista(v));
            }
            // Búsqueda.
            if buscar_visible || foco == Foco::Buscar {
                let bw2 = (230.0 * e).round().min(x - 260.0 * e).max(120.0 * e);
                x -= bw2 + 10.0 * e;
                // Sin el foco se sigue viendo lo que se está buscando (la búsqueda sigue aplicada).
                let (txt, cur, all) = if foco == Foco::Buscar { (entrada.texto.clone(), Some(entrada.cursor), entrada.todo) } else { (busqueda.clone(), None, false) };
                pi.campo(x, by, bw2 - 26.0 * e, b, &txt, cur, all, "Buscar en la tabla", Zona::Buscar, parpadeo, false);
                pi.rect(x + bw2 - 34.0 * e, by, 34.0 * e, b, 7.0 * e, t.sup);
                pi.borde(x, by, bw2, b, 7.0 * e, if foco == Foco::Buscar { 1.5 * e } else { e }, if foco == Foco::Buscar { t.acento } else { t.borde });
                let tam = (15.0 * e).round();
                let bx = x + bw2 - tam - 9.0 * e;
                if txt.is_empty() {
                    pi.icono("buscar", bx, by + (b - tam) / 2.0, tam, t.tenue);
                } else {
                    // × para borrar la búsqueda.
                    let s = sobre == Some(Zona::BuscarLimpiar);
                    if s {
                        pi.rect(bx - 5.0 * e, by + 4.0 * e, tam + 10.0 * e, b - 8.0 * e, 5.0 * e, t.hover);
                    }
                    pi.icono("cerrar", bx, by + (b - tam) / 2.0, tam, if s { t.texto } else { t.tenue });
                    pi.zona(bx - 5.0 * e, by, tam + 10.0 * e, b, Zona::BuscarLimpiar);
                }
            } else {
                x -= b + 6.0 * e;
                pi.boton("buscar", x, by, b, b, Zona::BuscarIcono, sobre == Some(Zona::BuscarIcono), false, t.suave);
            }
        }
        // Izquierda: logo, nombre y contador.
        let mut lx = 14.0 * e;
        let tam_ic = (18.0 * e).round();
        pi.icono("tabla", lx, (bh - tam_ic) / 2.0, tam_ic, t.acento);
        lx += tam_ic + 10.0 * e;
        if !pestanas.is_empty() {
            let n = pestanas.len() as f32;
            let disponible = (x - lx - 16.0 * e).max(60.0 * e);
            let pw = (disponible / n).clamp(70.0 * e, 210.0 * e).floor();
            let ph = (bh - 12.0 * e).round();
            let py = ((bh - ph) / 2.0).round();
            let tam = (12.5 * e).round();
            for (i, (nom, cambios)) in pestanas.iter().enumerate() {
                let px = lx + i as f32 * (pw + 4.0 * e);
                if px + 40.0 * e > x {
                    break;
                }
                let ancho = pw.min(x - 12.0 * e - px);
                let activa_p = i == pos_pestana;
                let s = matches!(sobre, Some(Zona::Pestana(k)) | Some(Zona::CerrarPestana(k)) if k == i);
                if activa_p {
                    pi.rect(px, py, ancho, ph, 8.0 * e, t.sup2);
                    pi.rect(px + 10.0 * e, py + ph - 2.0 * e, ancho - 20.0 * e, 2.0 * e, e, t.acento);
                } else if s {
                    pi.rect(px, py, ancho, ph, 8.0 * e, t.hover);
                }
                let rec = Recorte::de(px, py, ancho - 26.0 * e, ph);
                let color = if activa_p { t.texto } else { t.suave };
                let tic = (14.0 * e).round();
                pi.icono("archivo-csv", px + 10.0 * e, py + (ph - tic) / 2.0, tic, if activa_p { t.acento } else { t.tenue });
                pi.texto(nom, px + 30.0 * e, py, ph, tam, if activa_p { 600 } else { 500 }, Fam::Sans, color, ancho - 60.0 * e, rec);
                pi.zona(px, py, ancho, ph, Zona::Pestana(i));
                // × al pasar el ratón o en la activa; un punto si tiene cambios sin guardar.
                let cx = px + ancho - 24.0 * e;
                let cb = 18.0 * e;
                if activa_p || s {
                    let sc = sobre == Some(Zona::CerrarPestana(i));
                    if sc {
                        pi.rect(cx, py + (ph - cb) / 2.0, cb, cb, 5.0 * e, t.hover);
                    }
                    let ti = (12.0 * e).round();
                    pi.icono("cerrar", cx + (cb - ti) / 2.0, py + (ph - ti) / 2.0, ti, if sc { t.texto } else { t.tenue });
                    pi.zona(cx, py, cb, ph, Zona::CerrarPestana(i));
                } else if *cambios {
                    pincel::circulo(pi.p, cx + cb / 2.0, py + ph / 2.0, 3.5 * e, t.aviso);
                }
            }
            return;
        }
        let maxw = (x - lx - 16.0 * e).max(40.0 * e);
        let nw = pi.texto(&nombre, lx, 0.0, bh, (13.5 * e).round(), 600, Fam::Sans, if activa { t.texto } else { t.suave }, maxw * 0.7, todo);
        lx += nw + 10.0 * e;
        if !contador.is_empty() && lx + 60.0 * e < x {
            let cw = pi.texto(&contador, lx, e, bh, (12.0 * e).round(), 400, Fam::Sans, t.tenue, 0.0, todo);
            lx += cw + 10.0 * e;
        }
        if let Some((s, c)) = estado {
            if lx + 40.0 * e < x {
                pi.texto(&s, lx, e, bh, (12.0 * e).round(), 500, Fam::Sans, c, x - lx - 12.0 * e, todo);
            }
        }
    }

    fn pintar_barras_extra(&mut self, mut y: f32, w: f32) -> f32 {
        let e = self.e;
        let t = self.tema.clone();
        let alto = (BARRA_EXTRA * e).round();
        let v = self.aj.vista_actual().clone();
        let vista = self.aj.vista;
        let foco = self.foco;
        let entrada = self.entrada.clone();
        let parpadeo = self.parpadeo;
        let sobre = self.sobre;
        let fmt = self.aj.formato_num;
        let (hojas, hoja) = self.doc.as_ref().map(|d| (d.hojas.clone(), d.hoja)).unwrap_or_default();
        // Pestañas de hojas (Excel con varias hojas).
        if hojas.len() > 1 {
            let mut pi = self.pincel();
            pi.rect(0.0, y, w, alto, 0.0, t.panel);
            let mut x = 10.0 * e;
            for (i, n) in hojas.iter().enumerate() {
                let tam = (12.0 * e).round();
                let tw = pi.ancho(n, tam, 500, Fam::Sans).min(180.0 * e);
                let bw = tw + 24.0 * e;
                let activa = i == hoja;
                if activa {
                    pi.rect(x, y + 5.0 * e, bw, alto - 10.0 * e, 7.0 * e, t.sup);
                    pi.borde(x, y + 5.0 * e, bw, alto - 10.0 * e, 7.0 * e, e, t.borde);
                } else if sobre == Some(Zona::Hoja(i)) {
                    pi.rect(x, y + 5.0 * e, bw, alto - 10.0 * e, 7.0 * e, t.hover);
                }
                pi.texto(n, x + 12.0 * e, y, alto, tam, if activa { 600 } else { 400 }, Fam::Sans, if activa { t.texto } else { t.suave }, 180.0 * e, Recorte::de(0.0, y, w, alto));
                pi.zona(x, y, bw, alto, Zona::Hoja(i));
                x += bw + 4.0 * e;
            }
            pi.rect(0.0, y + alto - e, w, e, 0.0, t.linea);
            y += alto;
        }
        if v.barra_expresion {
            let (texto, error) = self.doc.as_ref().map(|d| (d.expresion.clone(), d.error_expr.clone())).unwrap_or_default();
            let ejemplo = self.ejemplo_expresion();
            self.caja_expresion = Some(Rect { x: 38.0 * self.e, y: y + 4.0 * self.e, w: (w - 52.0 * self.e).max(80.0 * self.e), h: alto - 8.0 * self.e });
            let mut pi = self.pincel();
            pi.rect(0.0, y, w, alto, 0.0, t.panel);
            let tam = (16.0 * e).round();
            pi.icono("filtro", 14.0 * e, y + (alto - tam) / 2.0, tam, if texto.texto.is_empty() { t.tenue } else { t.acento });
            let cx = 38.0 * e;
            let cw = (w - cx - 14.0 * e).max(80.0 * e);
            let (txt, cur, all) = if foco == Foco::Expresion { (entrada.texto.clone(), Some(entrada.cursor), entrada.todo) } else { (texto.texto.clone(), None, false) };
            pi.campo(cx, y + 4.0 * e, cw, alto - 8.0 * e, &txt, cur, all, &ejemplo, Zona::Expresion, parpadeo, error.is_some());
            if let Some(err) = error {
                let msg = format!("{}  (posición {})", err.mensaje, err.pos + 1);
                let tam = (11.5 * e).round();
                let mw = pi.ancho(&msg, tam, 500, Fam::Sans) + 20.0 * e;
                let mx = (cx + cw - mw - 6.0 * e).max(cx);
                pi.rect(mx, y + 8.0 * e, mw, alto - 16.0 * e, 5.0 * e, con_alfa(t.negativo, 40));
                pi.texto(&msg, mx + 10.0 * e, y + 8.0 * e, alto - 16.0 * e, tam, 500, Fam::Sans, t.negativo, 0.0, Recorte::de(0.0, y, w, alto));
            }
            pi.rect(0.0, y + alto - e, w, e, 0.0, t.linea);
            y += alto;
        }
        if v.barra_celda {
            let (refe, valor) = match self.doc.as_mut() {
                Some(d) => {
                    let (p, c) = d.sel.cursor;
                    match d.fila_de(p) {
                        Some(r) if c < d.datos.r().columnas() => (format!("{}{}", letra_columna(c), r + 1), d.valor(r, c)),
                        _ => (String::new(), String::new()),
                    }
                }
                None => Default::default(),
            };
            let mut pi = self.pincel();
            pi.rect(0.0, y, w, alto, 0.0, t.panel);
            let rw = 86.0 * e;
            let rec = Recorte::de(0.0, y, w, alto);
            pi.rect(10.0 * e, y + 5.0 * e, rw, alto - 10.0 * e, 6.0 * e, t.sup2);
            pi.texto(&refe, 20.0 * e, y, alto, (12.0 * e).round(), 600, Fam::Mono, t.suave, rw - 20.0 * e, rec);
            pi.rect(rw + 18.0 * e, y + 9.0 * e, e, alto - 18.0 * e, 0.0, t.borde);
            let tam = (12.5 * e).round();
            let vis = valor.replace('\n', "⏎").replace('\r', "");
            pi.texto(&vis, rw + 30.0 * e, y, alto, tam, 400, Fam::Mono, t.texto, w - rw - 44.0 * e, rec);
            pi.rect(0.0, y + alto - e, w, e, 0.0, t.linea);
            y += alto;
        }
        if vista == crate::ajustes::Vista::Analista {
            let chips: Vec<String> = match self.doc.as_ref() {
                Some(d) => {
                    let r = d.datos.r();
                    let mut v: Vec<String> = d
                        .consulta
                        .filtros
                        .iter()
                        .map(|f| match f {
                            Filtro::Contiene { col, texto } => format!("{} contiene «{texto}»", r.encabezado(*col)),
                            Filtro::Rango { col, min, max } => {
                                let tp = d.tipos.tipo(*col);
                                let f = |x: f64| if tp == Tipo::Fecha { tipos::fecha_texto(x) } else { tipos::formatear(x, fmt, if x.fract() == 0.0 { 0 } else { 2 }) };
                                match (min, max) {
                                    (Some(a), Some(b)) => format!("{} entre {} y {}", r.encabezado(*col), f(*a), f(*b)),
                                    (Some(a), None) => format!("{} ≥ {}", r.encabezado(*col), f(*a)),
                                    (None, Some(b)) => format!("{} ≤ {}", r.encabezado(*col), f(*b)),
                                    _ => r.encabezado(*col).to_string(),
                                }
                            }
                            Filtro::Valores { col, valores } => {
                                if valores.len() == 1 {
                                    format!("{} = {}", r.encabezado(*col), valores.iter().next().unwrap())
                                } else {
                                    format!("{}: {} valores", r.encabezado(*col), valores.len())
                                }
                            }
                            Filtro::Expresion(_) => format!("Expresión: {}", d.expresion.texto),
                        })
                        .collect();
                    if !d.consulta.busqueda.is_empty() {
                        v.push(format!("Busca «{}»", d.consulta.busqueda));
                    }
                    v
                }
                None => vec![],
            };
            let (mostrando, total) = self.doc.as_ref().map(|d| (d.total_visibles(), d.datos.filas())).unwrap_or((0, 0));
            let mut pi = self.pincel();
            pi.rect(0.0, y, w, alto, 0.0, t.panel);
            let rec = Recorte::de(0.0, y, w, alto);
            let tam = (12.0 * e).round();
            let info = format!("Mostrando {} de {}", tipos::formatear(mostrando as f64, fmt, 0), tipos::formatear(total as f64, fmt, 0));
            let iw = pi.texto_der(&info, w - 14.0 * e, y, alto, tam, 500, Fam::Sans, t.suave, 0.0, rec);
            let tope = w - iw - 30.0 * e;
            let mut x = 14.0 * e;
            if chips.is_empty() {
                let tam_ic = (15.0 * e).round();
                pi.icono("filtro", x, y + (alto - tam_ic) / 2.0, tam_ic, t.tenue);
                pi.texto("Sin filtros · usa el embudo de cada columna", x + 22.0 * e, y, alto, tam, 400, Fam::Sans, t.tenue, tope - x, rec);
            }
            for (i, c) in chips.iter().enumerate() {
                let cw = pi.ancho(c, tam, 500, Fam::Sans).min(260.0 * e) + 40.0 * e;
                if x + cw > tope {
                    break;
                }
                let s = sobre == Some(Zona::Chip(i));
                pi.rect(x, y + 6.0 * e, cw, alto - 12.0 * e, (alto - 12.0 * e) / 2.0, if s { con_alfa(t.acento, 60) } else { t.acento_suave });
                pi.texto(c, x + 12.0 * e, y, alto, tam, 500, Fam::Sans, t.acento, 260.0 * e, rec);
                let tic = (13.0 * e).round();
                pi.icono("cerrar", x + cw - tic - 9.0 * e, y + (alto - tic) / 2.0, tic, t.acento);
                pi.zona(x, y + 6.0 * e, cw, alto - 12.0 * e, Zona::Chip(i));
                x += cw + 6.0 * e;
            }
            if chips.len() > 1 && x + 90.0 * e < tope {
                let s = sobre == Some(Zona::QuitarFiltros);
                let qw = pi.texto("Quitar todos", x + 6.0 * e, y, alto, tam, 500, Fam::Sans, if s { t.texto } else { t.suave }, 0.0, rec);
                pi.zona(x, y + 6.0 * e, qw + 12.0 * e, alto - 12.0 * e, Zona::QuitarFiltros);
            }
            pi.rect(0.0, y + alto - e, w, e, 0.0, t.linea);
            y += alto;
        }
        y
    }

    /// Texto de ejemplo de la barra de filtro con columnas de este archivo.
    fn ejemplo_expresion(&mut self) -> String {
        let Some(d) = self.doc.as_mut() else { return String::new() };
        let n = d.datos.r().columnas();
        let nombre = |d: &crate::ventana::Doc, c: usize| {
            let s = d.datos.r().encabezado(c).to_string();
            if s.contains([' ', '(', ')', '=', '<', '>', '!', '&', '|', '"']) { format!("\"{s}\"") } else { s }
        };
        let num = (0..n).find(|&c| d.tipos.tipo(c).es_numerico());
        let txt = (0..n).find(|&c| d.tipos.tipo(c) == Tipo::Texto);
        let mut partes = Vec::new();
        if let Some(c) = num {
            partes.push(format!("{} > 100", nombre(d, c)));
        }
        if let Some(c) = txt {
            // Un valor de muestra de una línea y sin comillas (un salto de línea cortaba el texto de ejemplo).
            let v: String = d.datos.f().celda(0, c).chars().map(|ch| if ch.is_control() { ' ' } else { ch }).filter(|&ch| ch != '"').take(16).collect();
            let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
            let v = if v.is_empty() { "…".to_string() } else { v };
            partes.push(format!("{} = \"{v}\"", nombre(d, c)));
        }
        if partes.is_empty() {
            return "Filtro por expresión (Intro para aplicar)".into();
        }
        format!("Filtro: {}   (Tab sugiere columnas, Intro aplica)", partes.join(" y "))
    }

    /// Lista de sugerencias bajo la barra de filtro.
    fn pintar_sugerencias(&mut self) {
        let Some(s) = self.sugerencias_expr() else { return };
        let Some(caja) = self.caja_expresion else { return };
        let e = self.e;
        let t = self.tema.clone();
        let sel = self.sug_sel.min(s.opciones.len() - 1);
        let sobre = self.sobre;
        let antes = self.entrada.texto[..s.reemplaza.start].to_string();
        let mut pi = self.pincel();
        let tam = (12.5 * e).round();
        let fila = 28.0 * e;
        let n = s.opciones.len().min(8);
        let w = s.opciones.iter().take(8).map(|o| pi.ancho(&o.0, tam, 500, Fam::Sans)).fold(160.0 * e, f32::max) + 60.0 * e;
        let x_texto = caja.x + 9.0 * e + if antes.is_empty() { 0.0 } else { pi.ancho(&antes, tam, 400, Fam::Sans) };
        let x = x_texto.min(caja.x + caja.w - w).max(caja.x);
        let y = caja.y + caja.h + 4.0 * e;
        let h = n as f32 * fila + 8.0 * e;
        pincel::sombra(pi.p, x, y, w, h, 9.0 * e, 4.0 * e, 16.0 * e, [0, 0, 0, if t.oscuro { 140 } else { 45 }]);
        pi.rect(x, y, w, h, 9.0 * e, t.sup2);
        pi.borde(x, y, w, h, 9.0 * e, e, t.borde);
        let rec = Recorte::de(x, y, w, h);
        for (i, (mostrar, _)) in s.opciones.iter().take(8).enumerate() {
            let fy = y + 4.0 * e + i as f32 * fila;
            if i == sel {
                pi.rect(x + 4.0 * e, fy, w - 8.0 * e, fila, 6.0 * e, t.acento_suave);
            } else if sobre == Some(Zona::Sugerencia(i)) {
                pi.rect(x + 4.0 * e, fy, w - 8.0 * e, fila, 6.0 * e, t.hover);
            }
            let ic = (14.0 * e).round();
            let es_col = self_es_columna(mostrar);
            if es_col {
                pi.icono("columnas", x + 12.0 * e, fy + (fila - ic) / 2.0, ic, if i == sel { t.acento } else { t.tenue });
            }
            pi.texto(mostrar, x + 34.0 * e, fy, fila, tam, 500, Fam::Sans, t.texto, w - 80.0 * e, rec);
            if i == sel {
                pi.texto_der("Tab", x + w - 12.0 * e, fy, fila, (10.5 * e).round(), 500, Fam::Mono, t.tenue, 0.0, rec);
            }
            pi.zona(x, fy, w, fila, Zona::Sugerencia(i));
        }
    }

    fn pintar_vacio(&mut self, area: Rect) {
        let e = self.e;
        let t = self.tema.clone();
        let sobre = self.sobre;
        let recientes = self.recientes_existentes();
        let mut pi = self.pincel();
        let rec = Recorte::de(area.x, area.y, area.w, area.h);
        let cx = area.x + area.w / 2.0;
        let fila = 40.0 * e;
        let alto_lista = if recientes.is_empty() { 0.0 } else { 40.0 * e + recientes.len() as f32 * fila };
        let alto = 190.0 * e + alto_lista;
        let mut y = (area.y + (area.h - alto) / 2.0).max(area.y + 16.0 * e);
        let tam = (40.0 * e).round();
        pi.icono("archivo-csv", cx - tam / 2.0, y, tam, t.tenue);
        y += tam + 14.0 * e;
        let t1 = "Abre una tabla";
        let w1 = pi.ancho(t1, (17.0 * e).round(), 600, Fam::Sans);
        pi.texto(t1, cx - w1 / 2.0, y, 26.0 * e, (17.0 * e).round(), 600, Fam::Sans, t.texto, 0.0, rec);
        y += 36.0 * e;
        // Botón para buscar el archivo.
        let tb = (13.0 * e).round();
        let etiqueta = "Buscar archivo…";
        let bw = pi.ancho(etiqueta, tb, 600, Fam::Sans) + 58.0 * e;
        let bh = 38.0 * e;
        let bx = (cx - bw / 2.0).round();
        let s_btn = sobre == Some(Zona::AbrirArchivo);
        pi.rect(bx, y, bw, bh, 9.0 * e, if s_btn { crate::tema::mezclar(t.acento, [0, 0, 0, 255], 0.88) } else { t.acento });
        let ti = (17.0 * e).round();
        pi.icono("carpeta", bx + 16.0 * e, y + (bh - ti) / 2.0, ti, [255, 255, 255, 255]);
        pi.texto(etiqueta, bx + 16.0 * e + ti + 9.0 * e, y, bh, tb, 600, Fam::Sans, [255, 255, 255, 255], 0.0, rec);
        pi.zona(bx, y, bw, bh, Zona::AbrirArchivo);
        y += bh + 16.0 * e;
        let ayuda = "o arrastra un CSV, Excel o Parquet aquí  ·  Ctrl + O";
        let tam_a = (12.0 * e).round();
        let wa = pi.ancho(ayuda, tam_a, 400, Fam::Sans);
        pi.texto(ayuda, cx - wa / 2.0, y, 20.0 * e, tam_a, 400, Fam::Sans, t.suave, 0.0, rec);
        y += 22.0 * e;
        let term = "En la terminal: tabula archivo.csv";
        let wt = pi.ancho(term, tam_a, 400, Fam::Mono);
        pi.texto(term, cx - wt / 2.0, y, 20.0 * e, tam_a, 400, Fam::Mono, t.tenue, 0.0, rec);
        y += 40.0 * e;
        // Recientes.
        if !recientes.is_empty() {
            let lw = (460.0 * e).min(area.w - 40.0 * e);
            let lx = (cx - lw / 2.0).round();
            pi.texto("RECIENTES", lx + 4.0 * e, y, 20.0 * e, (11.0 * e).round(), 700, Fam::Sans, t.tenue, 0.0, rec);
            y += 26.0 * e;
            for (i, r) in recientes.iter().enumerate() {
                let s = sobre == Some(Zona::Reciente(i));
                if s {
                    pi.rect(lx, y, lw, fila - 4.0 * e, 8.0 * e, t.hover);
                }
                let ic = (16.0 * e).round();
                pi.icono("archivo-csv", lx + 12.0 * e, y + (fila - 4.0 * e - ic) / 2.0, ic, if s { t.acento } else { t.suave });
                let nombre = r.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                let carpeta = r.parent().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
                let nx = lx + 38.0 * e;
                let nw = pi.texto(&nombre, nx, y, fila - 4.0 * e, (13.0 * e).round(), 500, Fam::Sans, t.texto, lw * 0.5, rec);
                pi.texto(&carpeta, nx + nw + 10.0 * e, y + e, fila - 4.0 * e, (11.5 * e).round(), 400, Fam::Sans, t.tenue, lw - (nx - lx) - nw - 22.0 * e, rec);
                pi.zona(lx, y, lw, fila - 4.0 * e, Zona::Reciente(i));
                y += fila;
            }
        }
    }

    fn pintar_tabla(&mut self, area: Rect) {
        let e = self.e;
        let t = self.tema.clone();
        let v = self.aj.vista_actual().clone();
        let vista = self.aj.vista;
        let (ini, n) = self.pagina_actual();
        let tam = self.tam_datos();
        let fam = self.fam_datos();
        let foco = self.foco;
        let entrada = self.entrada.clone();
        let parpadeo = self.parpadeo;
        let sobre = self.sobre;
        let resaltada = self.resaltar.filter(|(_, t)| t.elapsed() < crate::ventana::RESALTE).map(|(f, _)| f);
        let fmt = self.aj.formato_num;
        let alto_fila = self.alto_fila();
        let alto_enc = self.alto_encabezado();
        let mut doc = self.doc.take().unwrap();
        doc.geo.area = area;
        doc.geo.alto_fila = alto_fila;
        doc.geo.alto_enc = alto_enc;
        doc.geo.acotar(n);
        let g = doc.geo.clone();
        let cols = doc.datos.r().columnas();
        let busq = normalizar(doc.consulta.busqueda.trim());
        let perfil = doc.perfil.clone();
        let mut pi = Pincel { p: &mut self.lienzo, le: &mut self.le, ic: &mut self.ic, zonas: &mut self.zonas, t: t.clone(), e };
        pi.rect(area.x, area.y, area.w, area.h, 0.0, t.sup);
        let x_num = area.x;
        let x_datos = area.x + g.ancho_numeros;
        let x_fijas = x_datos + g.anchos.iter().take(g.fijas).sum::<f32>();
        let derecha = area.x + area.w;
        let y_cuerpo = area.y + g.alto_enc;
        let abajo = area.y + area.h;
        // Zonas de fondo (las más específicas se agregan después).
        pi.zona(x_datos, y_cuerpo, (derecha - x_datos).max(0.0), (abajo - y_cuerpo).max(0.0), Zona::Celdas);
        pi.zona(x_num, y_cuerpo, g.ancho_numeros, (abajo - y_cuerpo).max(0.0), Zona::NumFila);
        let filas = g.filas_visibles(n);
        let pad = (10.0 * e).round();
        let (sel_f, sel_c) = doc.sel.rango();
        let cursor = doc.sel.cursor;
        let editando = if let Foco::Celda { fila, col } = foco { Some((fila, col)) } else { None };
        // Dos pasadas: columnas que se desplazan y, encima, las fijas.
        for fijas in [false, true] {
            let (clip_x0, clip_x1) = if fijas { (x_datos, x_fijas.min(derecha)) } else { (x_fijas, derecha) };
            if clip_x1 <= clip_x0 {
                continue;
            }
            let rec_cuerpo = Recorte::de(clip_x0, y_cuerpo, clip_x1 - clip_x0, (abajo - y_cuerpo).max(0.0));
            if fijas {
                pi.rect_en(clip_x0, y_cuerpo, clip_x1 - clip_x0, abajo - y_cuerpo, t.sup, rec_cuerpo);
            }
            let rango_cols: Vec<usize> = if fijas { (0..g.fijas.min(cols)).collect() } else { (g.fijas.min(cols)..cols).collect() };
            for p in filas.clone() {
                let y = g.y_fila(p);
                let pos = ini + p;
                if v.cebra && pos % 2 == 1 {
                    pi.rect_en(clip_x0, y, clip_x1 - clip_x0, g.alto_fila, t.cebra, rec_cuerpo);
                }
                let Some(r) = doc.fila_de(pos) else { continue };
                if resaltada == Some(r) {
                    pi.rect_en(clip_x0, y, clip_x1 - clip_x0, g.alto_fila, con_alfa(t.acento, 60), rec_cuerpo);
                }
                for &c in &rango_cols {
                    let x = g.x_col(c);
                    let w = g.anchos[c];
                    if x + w < clip_x0 || x > clip_x1 {
                        continue;
                    }
                    let rec = Recorte::de(x.max(clip_x0), y.max(y_cuerpo), (x + w).min(clip_x1) - x.max(clip_x0), g.alto_fila);
                    if sel_f.contains(&pos) && sel_c.contains(&c) && doc.sel.celdas() > 1 {
                        pi.rect_en(x, y, w, g.alto_fila, t.sel, rec_cuerpo);
                    }
                    if editando == Some((r, c)) {
                        continue;
                    }
                    let editada = doc.ediciones.valor(r, c).is_some();
                    let valor = doc.valor(r, c);
                    let vis: String = valor.chars().take(300).map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch }).collect();
                    if vis.trim().is_empty() {
                        if v.resaltar_vacias {
                            pi.rayado(x.max(clip_x0), y + 1.0, (x + w).min(clip_x1) - x.max(clip_x0), g.alto_fila - 2.0, t.raya);
                        }
                    } else {
                        if !busq.is_empty() && normalizar(&vis).contains(&busq) {
                            pi.rect_en(x + 2.0, y + 2.0, w - 4.0, g.alto_fila - 4.0, t.acento_suave, rec_cuerpo);
                        }
                        let tipo = doc.tipos.tipo(c);
                        let mut color = t.texto;
                        if tipo.es_numerico() && vis.trim_start().starts_with('-') {
                            color = t.negativo;
                        } else if tipo == Tipo::Booleano {
                            color = if tipos::booleano(&vis) == Some(true) { t.acento } else { t.tenue };
                        }
                        let max = w - 2.0 * pad;
                        if tipo.es_numerico() {
                            pi.texto_der(&vis, x + w - pad, y, g.alto_fila, tam, 400, fam, color, max, rec);
                        } else {
                            pi.texto(&vis, x + pad, y, g.alto_fila, tam, 400, fam, color, max, rec);
                        }
                    }
                    if editada {
                        pincel::circulo(pi.p, x + w - 5.0 * e, y + 5.0 * e, 2.5 * e, t.acento);
                    }
                    if v.cuadricula == Cuadricula::Todas {
                        pi.rect_en(x + w - 1.0, y, 1.0, g.alto_fila, t.linea, rec_cuerpo);
                    }
                }
                if v.cuadricula != Cuadricula::Ninguna {
                    pi.rect_en(clip_x0, y + g.alto_fila - 1.0, clip_x1 - clip_x0, 1.0, t.linea, rec_cuerpo);
                }
            }
            // Cursor y celda en edición.
            let (cp, cc) = cursor;
            if cp >= ini && rango_cols.contains(&cc) && cc < cols && filas.contains(&(cp - ini)) {
                let x = g.x_col(cc);
                let y = g.y_fila(cp - ini);
                let w = g.anchos[cc];
                if let Some((_, _)) = editando.filter(|&(r, c)| doc.fila_de(cp) == Some(r) && c == cc) {
                    pi.rect_en(x, y, w, g.alto_fila, t.sup, rec_cuerpo);
                    let rec = Recorte::de(x.max(clip_x0), y, (x + w).min(clip_x1) - x.max(clip_x0), g.alto_fila);
                    let antes = &entrada.texto[..entrada.cursor.min(entrada.texto.len())];
                    let wa = if antes.is_empty() { 0.0 } else { pi.ancho(antes, tam, 400, fam) };
                    let desplaz = (wa - (w - 2.0 * pad) + 4.0 * e).max(0.0);
                    if entrada.todo && !entrada.texto.is_empty() {
                        let wt = pi.ancho(&entrada.texto, tam, 400, fam);
                        pi.rect_en(x + pad - desplaz, y + 4.0 * e, wt, g.alto_fila - 8.0 * e, con_alfa(t.acento, 70), rec);
                    }
                    pi.texto(&entrada.texto, x + pad - desplaz, y, g.alto_fila, tam, 400, fam, t.texto, 0.0, rec);
                    if parpadeo {
                        pi.rect_en(x + pad - desplaz + wa, y + 5.0 * e, (1.5 * e).round().max(1.0), g.alto_fila - 10.0 * e, t.acento, rec);
                    }
                    let g2 = (2.0 * e).round();
                    pi.rect_en(x, y, w, g2, t.acento, rec_cuerpo);
                    pi.rect_en(x, y + g.alto_fila - g2, w, g2, t.acento, rec_cuerpo);
                    pi.rect_en(x, y, g2, g.alto_fila, t.acento, rec_cuerpo);
                    pi.rect_en(x + w - g2, y, g2, g.alto_fila, t.acento, rec_cuerpo);
                } else {
                    let g2 = (1.5 * e).round().max(1.0);
                    let c = if doc.bloqueado { t.acento } else { t.acento };
                    pi.rect_en(x, y, w, g2, c, rec_cuerpo);
                    pi.rect_en(x, y + g.alto_fila - g2, w, g2, c, rec_cuerpo);
                    pi.rect_en(x, y, g2, g.alto_fila, c, rec_cuerpo);
                    pi.rect_en(x + w - g2, y, g2, g.alto_fila, c, rec_cuerpo);
                }
            }
            // Encabezado.
            let rec_enc = Recorte::de(clip_x0, area.y, clip_x1 - clip_x0, g.alto_enc);
            pi.rect_en(clip_x0, area.y, clip_x1 - clip_x0, g.alto_enc, t.cab, rec_enc);
            for &c in &rango_cols {
                let x = g.x_col(c);
                let w = g.anchos[c];
                if x + w < clip_x0 || x > clip_x1 {
                    continue;
                }
                let rec = Recorte::de(x.max(clip_x0), area.y, (x + w).min(clip_x1) - x.max(clip_x0), g.alto_enc);
                let nombre = doc.datos.r().encabezado(c).to_string();
                let tipo = doc.tipos.tipo(c);
                let filtrada = doc.consulta.filtros.iter().any(|f| f.columna() == Some(c));
                let orden = doc.consulta.orden.filter(|o| o.0 == c).map(|o| o.1);
                let sobre_col = matches!(sobre, Some(Zona::Encabezado(k)) | Some(Zona::FiltroCol(k)) | Some(Zona::BordeCol(k)) if k == c);
                if sobre_col {
                    pi.rect_en(x, area.y, w, g.alto_enc, t.hover, rec);
                }
                if sel_c.contains(&c) && doc.sel.celdas() > 1 || cursor.1 == c {
                    pi.rect_en(x, area.y + g.alto_enc - 2.0 * e, w, 2.0 * e, con_alfa(t.acento, if cursor.1 == c { 255 } else { 120 }), rec);
                }
                let linea_h = (if vista == Vista::Analista { 26.0 } else { g.alto_enc / e }) * e;
                let mut nx = x + pad;
                let tam_ic = (15.0 * e).round();
                // A la derecha: orden y filtro.
                let mut der = x + w - 6.0 * e;
                let fsz = (22.0 * e).round();
                if filtrada || sobre_col {
                    der -= fsz;
                    let fy = area.y + (linea_h - fsz) / 2.0;
                    if sobre == Some(Zona::FiltroCol(c)) {
                        pi.rect_en(der, fy, fsz, fsz, t.hover, rec);
                    }
                    pi.icono("filtro", der + (fsz - tam_ic) / 2.0, fy + (fsz - tam_ic) / 2.0, tam_ic, if filtrada { t.acento } else { t.tenue });
                }
                pi.zona(x, area.y, w, g.alto_enc, Zona::Encabezado(c));
                pi.zona(der.min(x + w - 6.0 * e - fsz), area.y, fsz, linea_h, Zona::FiltroCol(c));
                if let Some(s) = orden {
                    der -= tam_ic + 2.0 * e;
                    pi.icono(if s == Sentido::Asc { "orden-asc" } else { "orden-desc" }, der, area.y + (linea_h - tam_ic) / 2.0, tam_ic, t.acento);
                }
                if vista == Vista::Densa {
                    let l = letra_columna(c);
                    let lw = pi.texto(&l, nx, area.y, linea_h, (10.5 * e).round(), 600, Fam::Mono, t.tenue, 0.0, rec);
                    nx += lw + 7.0 * e;
                } else {
                    pi.icono(icono_tipo(tipo), nx, area.y + (linea_h - tam_ic) / 2.0, tam_ic, t.tenue);
                    nx += tam_ic + 7.0 * e;
                }
                let tipo_w = if vista == Vista::Densa { pi.ancho(tipo.corto(), (10.5 * e).round(), 400, Fam::Mono) + 8.0 * e } else { 0.0 };
                let max = (der - nx - 4.0 * e - tipo_w).max(10.0 * e);
                let nw = pi.texto(&nombre, nx, area.y, linea_h, (tam * 0.97).round(), 600, Fam::Sans, if cursor.1 == c { t.texto } else { t.suave }, max, rec);
                if vista == Vista::Densa {
                    pi.texto(tipo.corto(), nx + nw + 8.0 * e, area.y + e, linea_h, (10.5 * e).round(), 400, Fam::Mono, t.tenue, 0.0, rec);
                }
                // Analista: histograma y datos de la columna.
                if vista == Vista::Analista {
                    if let Some(est) = perfil.as_ref().and_then(|p| p.get(c)) {
                        let hy = area.y + linea_h;
                        let hh = 16.0 * e;
                        let hw = (w - 2.0 * pad).max(10.0);
                        let maxb = *est.histograma.iter().max().unwrap_or(&0);
                        if maxb > 0 {
                            let bw = hw / est.histograma.len() as f32;
                            for (i, &b) in est.histograma.iter().enumerate() {
                                let bh = (b as f32 / maxb as f32 * hh).max(if b > 0 { 1.5 * e } else { 0.0 });
                                pi.rect_en(x + pad + i as f32 * bw + 0.5, hy + hh - bh, (bw - 2.0).max(1.0), bh, con_alfa(t.acento, 170), rec);
                            }
                        } else {
                            let lleno = if est.total > 0 { 1.0 - est.nulos as f32 / est.total as f32 } else { 0.0 };
                            pi.rect_en(x + pad, hy + hh - 5.0 * e, hw, 4.0 * e, t.sup3, rec);
                            pi.rect_en(x + pad, hy + hh - 5.0 * e, hw * lleno, 4.0 * e, con_alfa(t.acento, 170), rec);
                        }
                        let lleno = if est.total > 0 { 100.0 * (1.0 - est.nulos as f64 / est.total as f64) } else { 0.0 };
                        let info = format!("{}{} únicos · {:.0} % lleno", tipos::formatear(est.unicos as f64, fmt, 0), if est.unicos_exacto { "" } else { "+" }, lleno);
                        pi.texto(&info, x + pad, hy + hh + 2.0 * e, 14.0 * e, (10.5 * e).round(), 400, Fam::Sans, t.tenue, w - 2.0 * pad, rec);
                    }
                }
                if v.cuadricula == Cuadricula::Todas || vista != Vista::Minimal {
                    pi.rect_en(x + w - 1.0, area.y + 7.0 * e, 1.0, g.alto_enc - 14.0 * e, t.linea, rec);
                }
                pi.zona(x + w - 4.0 * e, area.y, 8.0 * e, g.alto_enc, Zona::BordeCol(c));
            }
            pi.rect_en(clip_x0, area.y + g.alto_enc - 1.0, clip_x1 - clip_x0, 1.0, t.borde, rec_enc);
        }
        // Sombra de las columnas fijas cuando hay desplazamiento.
        if g.scroll.0 > 0.0 && g.fijas > 0 && x_fijas < derecha {
            for i in 0..6 {
                let a = (40.0 * (1.0 - i as f32 / 6.0)) as u8;
                pi.rect(x_fijas + i as f32, area.y, 1.0, area.h, 0.0, [0, 0, 0, if t.oscuro { a + 20 } else { a / 2 }]);
            }
            pi.rect(x_fijas - 1.0, area.y, 1.0, area.h, 0.0, t.borde);
        }
        // Números de fila.
        if g.ancho_numeros > 0.0 {
            let rec = Recorte::de(x_num, y_cuerpo, g.ancho_numeros, (abajo - y_cuerpo).max(0.0));
            pi.rect(x_num, area.y, g.ancho_numeros, area.h, 0.0, t.cab);
            let tam_n = (tam * 0.88).round();
            for p in filas.clone() {
                let y = g.y_fila(p);
                let pos = ini + p;
                let Some(r) = doc.fila_de(pos) else { continue };
                let en_sel = sel_f.contains(&pos) || cursor.0 == pos;
                if en_sel {
                    pi.rect_en(x_num, y, g.ancho_numeros, g.alto_fila, t.acento_suave, rec);
                }
                pi.texto_der(&(r + 1).to_string(), x_num + g.ancho_numeros - 10.0 * e, y, g.alto_fila, tam_n, 400, Fam::Mono, if en_sel { t.acento } else { t.tenue }, 0.0, rec);
            }
            pi.rect(x_num + g.ancho_numeros - 1.0, area.y, 1.0, area.h, 0.0, t.linea);
            pi.rect(x_num, area.y + g.alto_enc - 1.0, g.ancho_numeros, 1.0, 0.0, t.borde);
            pi.zona(x_num, area.y, g.ancho_numeros, g.alto_enc, Zona::Esquina);
            let tam_ic = (14.0 * e).round();
            pi.icono("cuadricula", x_num + (g.ancho_numeros - tam_ic) / 2.0, area.y + (g.alto_enc.min(34.0 * e) - tam_ic) / 2.0, tam_ic, t.tenue);
        }
        // Sin filas.
        if n == 0 {
            let msg = if doc.consulta.vacia() { "La tabla no tiene filas" } else if self.progreso.is_some() { "Buscando…" } else { "Ninguna fila cumple los filtros" };
            let rec = Recorte::de(area.x, area.y, area.w, area.h);
            let tam2 = (13.0 * e).round();
            let mw = pi.ancho(msg, tam2, 500, Fam::Sans);
            pi.texto(msg, area.x + (area.w - mw) / 2.0, y_cuerpo + 30.0 * e, 24.0 * e, tam2, 500, Fam::Sans, t.tenue, 0.0, rec);
        }
        // Barras de desplazamiento.
        let total_h = n as f32 * g.alto_fila;
        let cuerpo = g.alto_cuerpo();
        if total_h > cuerpo && cuerpo > 0.0 {
            let th = (cuerpo * cuerpo / total_h).max(28.0 * e);
            let ty = y_cuerpo + (g.scroll.1 / (total_h - cuerpo)) * (cuerpo - th);
            let ancho = if matches!(sobre, Some(Zona::BarraV)) { 8.0 } else { 5.0 } * e;
            pi.rect(derecha - ancho - 3.0 * e, ty, ancho, th, ancho / 2.0, con_alfa(t.tenue, 150));
            pi.zona(derecha - 14.0 * e, ty, 14.0 * e, th, Zona::BarraV);
        }
        let total_w = g.ancho_total();
        if total_w > area.w && area.w > 0.0 {
            let tw = (area.w * area.w / total_w).max(28.0 * e);
            let tx = area.x + (g.scroll.0 / (total_w - area.w)) * (area.w - tw);
            let alto = if matches!(sobre, Some(Zona::BarraH)) { 8.0 } else { 5.0 } * e;
            pi.rect(tx, abajo - alto - 3.0 * e, tw, alto, alto / 2.0, con_alfa(t.tenue, 150));
            pi.zona(tx, abajo - 14.0 * e, tw, 14.0 * e, Zona::BarraH);
        }
        self.doc = Some(doc);
    }

    fn pintar_panel(&mut self, r: Rect) {
        let e = self.e;
        let t = self.tema.clone();
        let fmt_n = |app: &App, x: f64, tp: Tipo| app.formatear(x, tp);
        let (col, nombre, est, partes, calculando) = match self.doc.as_ref() {
            Some(d) => {
                let c = d.sel.cursor.1.min(d.datos.r().columnas().saturating_sub(1));
                (c, d.datos.r().encabezado(c).to_string(), d.perfil.as_ref().and_then(|p| p.get(c).cloned()), matches!(d.datos, Datos::Partes(_)), self.progreso.is_some())
            }
            None => return,
        };
        let filas_texto: Vec<(String, String)> = match &est {
            Some(s) => {
                let tp = s.tipo;
                let pct = |n: u64| if s.total > 0 { format!("{:.1} %", 100.0 * n as f64 / s.total as f64).replace('.', ",") } else { "—".into() };
                let mut v = vec![
                    ("Tipo".to_string(), match tp {
                        Tipo::Texto => "Texto",
                        Tipo::Entero => "Entero",
                        Tipo::Decimal => "Decimal",
                        Tipo::Fecha => "Fecha",
                        Tipo::Booleano => "Booleano",
                        Tipo::Vacio => "Vacía",
                    }
                    .to_string()),
                    ("Filas".into(), tipos::formatear(s.total as f64, self.aj.formato_num, 0)),
                    ("Vacías".into(), format!("{} · {}", tipos::formatear(s.nulos as f64, self.aj.formato_num, 0), pct(s.nulos))),
                    ("Únicos".into(), format!("{}{}", tipos::formatear(s.unicos as f64, self.aj.formato_num, 0), if s.unicos_exacto { "" } else { "+" })),
                ];
                if let (Some(mi), Some(ma)) = (s.min, s.max) {
                    v.push(("Mínimo".into(), fmt_n(self, mi, tp)));
                    v.push(("Máximo".into(), fmt_n(self, ma, tp)));
                }
                if tp.es_numerico() {
                    if let Some(m) = s.media {
                        v.push(("Media".into(), fmt_n(self, m, Tipo::Decimal)));
                    }
                    if let Some(m) = s.mediana {
                        v.push(("Mediana".into(), fmt_n(self, m, Tipo::Decimal)));
                    }
                    if let Some(m) = s.desviacion {
                        v.push(("Desv. estándar".into(), fmt_n(self, m, Tipo::Decimal)));
                    }
                }
                v
            }
            None => vec![],
        };
        let resumen = self.resumen_seleccion();
        let resumen_txt = resumen.map(|r| {
            let mut s = format!("{} celdas", r.conteo);
            if let Some(su) = r.suma {
                s = format!("Σ {} · x̄ {} · {s}", fmt_n(self, su, Tipo::Decimal), fmt_n(self, r.promedio.unwrap_or(0.0), Tipo::Decimal));
            }
            s
        });
        let sobre = self.sobre;
        let mut pi = self.pincel();
        pi.rect(r.x, r.y, r.w, r.h, 0.0, t.panel);
        pi.rect(r.x, r.y, 1.0, r.h, 0.0, t.borde);
        pi.zona(r.x, r.y, r.w, r.h, Zona::Panel);
        let rec = Recorte::de(r.x, r.y, r.w, r.h);
        let pad = 16.0 * e;
        let mut y = r.y + 12.0 * e;
        let tam_ic = (16.0 * e).round();
        pi.icono("estadisticas", r.x + pad, y + (24.0 * e - tam_ic) / 2.0, tam_ic, t.acento);
        pi.texto("Estadísticas", r.x + pad + 24.0 * e, y, 24.0 * e, (13.0 * e).round(), 600, Fam::Sans, t.texto, 0.0, rec);
        let cb = 26.0 * e;
        pi.boton("cerrar", r.x + r.w - pad - cb + 6.0 * e, y - e, cb, cb, Zona::PanelCerrar, sobre == Some(Zona::PanelCerrar), false, t.tenue);
        y += 30.0 * e;
        pi.texto(&nombre, r.x + pad, y, 26.0 * e, (16.0 * e).round(), 600, Fam::Sans, t.texto, r.w - 2.0 * pad, rec);
        y += 34.0 * e;
        match &est {
            None => {
                let msg = if calculando { "Calculando…" } else if partes { "Archivo grande: presiona Ctrl + I para calcular" } else { "Calculando…" };
                pi.texto(msg, r.x + pad, y, 22.0 * e, (12.5 * e).round(), 400, Fam::Sans, t.tenue, r.w - 2.0 * pad, rec);
            }
            Some(s) => {
                let tam = (12.5 * e).round();
                for (k, v) in &filas_texto {
                    pi.texto(k, r.x + pad, y, 24.0 * e, tam, 400, Fam::Sans, t.suave, 0.0, rec);
                    pi.texto_der(v, r.x + r.w - pad, y, 24.0 * e, tam, 500, Fam::Mono, t.texto, r.w * 0.6, rec);
                    pi.rect(r.x + pad, y + 24.0 * e, r.w - 2.0 * pad, 1.0, 0.0, t.linea);
                    y += 25.0 * e;
                }
                // Histograma.
                let maxb = *s.histograma.iter().max().unwrap_or(&0);
                if maxb > 0 {
                    y += 12.0 * e;
                    pi.texto("Distribución", r.x + pad, y, 20.0 * e, (11.5 * e).round(), 600, Fam::Sans, t.suave, 0.0, rec);
                    y += 24.0 * e;
                    let hh = 72.0 * e;
                    let hw = r.w - 2.0 * pad;
                    let bw = hw / s.histograma.len() as f32;
                    for (i, &b) in s.histograma.iter().enumerate() {
                        let bh = (b as f32 / maxb as f32 * hh).max(if b > 0 { 2.0 } else { 0.0 });
                        pi.rect(r.x + pad + i as f32 * bw + 1.0, y + hh - bh, bw - 3.0, bh, 2.0 * e, con_alfa(t.acento, 190));
                    }
                    pi.rect(r.x + pad, y + hh, hw, 1.0, 0.0, t.borde);
                    y += hh + 4.0 * e;
                    if let (Some(mi), Some(ma)) = (s.min, s.max) {
                        let a = filas_texto.iter().find(|x| x.0 == "Mínimo").map(|x| x.1.clone()).unwrap_or_else(|| mi.to_string());
                        let b = filas_texto.iter().find(|x| x.0 == "Máximo").map(|x| x.1.clone()).unwrap_or_else(|| ma.to_string());
                        pi.texto(&a, r.x + pad, y, 16.0 * e, (10.5 * e).round(), 400, Fam::Mono, t.tenue, 0.0, rec);
                        pi.texto_der(&b, r.x + r.w - pad, y, 16.0 * e, (10.5 * e).round(), 400, Fam::Mono, t.tenue, 0.0, rec);
                    }
                    y += 20.0 * e;
                }
                // Más frecuentes.
                if !s.frecuentes.is_empty() {
                    y += 10.0 * e;
                    pi.texto("Más frecuentes", r.x + pad, y, 20.0 * e, (11.5 * e).round(), 600, Fam::Sans, t.suave, 0.0, rec);
                    y += 24.0 * e;
                    let maxf = s.frecuentes[0].1.max(1);
                    for (v, n) in &s.frecuentes {
                        let bw = (r.w - 2.0 * pad) * (*n as f32 / maxf as f32);
                        pi.rect(r.x + pad, y + 2.0 * e, bw, 20.0 * e, 4.0 * e, t.acento_suave);
                        pi.texto(v, r.x + pad + 8.0 * e, y + 2.0 * e, 20.0 * e, (12.0 * e).round(), 400, Fam::Sans, t.texto, r.w - 2.0 * pad - 70.0 * e, rec);
                        pi.texto_der(&n.to_string(), r.x + r.w - pad - 6.0 * e, y + 2.0 * e, 20.0 * e, (11.5 * e).round(), 500, Fam::Mono, t.suave, 0.0, rec);
                        y += 24.0 * e;
                    }
                }
            }
        }
        if let Some(s) = resumen_txt {
            let yb = r.y + r.h - 44.0 * e;
            pi.rect(r.x + pad, yb - 6.0 * e, r.w - 2.0 * pad, 1.0, 0.0, t.borde);
            pi.texto("Selección", r.x + pad, yb, 16.0 * e, (11.0 * e).round(), 600, Fam::Sans, t.tenue, 0.0, rec);
            pi.texto(&s, r.x + pad, yb + 16.0 * e, 20.0 * e, (12.0 * e).round(), 500, Fam::Mono, t.texto, r.w - 2.0 * pad, rec);
        }
        let _ = col;
    }

    fn pintar_estado(&mut self, y: f32, w: f32, h: f32) {
        let e = self.e;
        let t = self.tema.clone();
        let densa = self.aj.vista == Vista::Densa;
        let fmt = self.aj.formato_num;
        let nav = self.aj.navegacion;
        let resumen = self.resumen_seleccion();
        let sobre = self.sobre;
        let resumen_txt = resumen.map(|r| match r.suma {
            Some(s) => format!("Σ {}   x̄ {}   {} celdas", self.formatear(s, Tipo::Decimal), self.formatear(r.promedio.unwrap_or(0.0), Tipo::Decimal), r.conteo),
            None => format!("{} celdas", r.conteo),
        });
        let Some(d) = self.doc.as_ref() else { return };
        let filas = d.datos.filas();
        let vis = d.total_visibles();
        let mut items: Vec<(String, Option<Zona>)> = Vec::new();
        items.push((
            if matches!(d.visibles, Visibles::Lista(_)) {
                format!("{} de {} filas", tipos::formatear(vis as f64, fmt, 0), tipos::formatear(filas as f64, fmt, 0))
            } else {
                format!("{} filas", tipos::formatear(filas as f64, fmt, 0))
            },
            None,
        ));
        items.push((format!("{} columnas", d.datos.r().columnas()), None));
        if let Some(dia) = d.datos.dialecto() {
            items.push((crate::dialecto::nombre_delimitador(dia.delimitador).to_string(), Some(Zona::EstadoDelim)));
            items.push((dia.codificacion.nombre().to_string(), Some(Zona::EstadoCodif)));
        }
        items.push((tam_legible(d.tam), None));
        items.push((
            match &d.datos {
                Datos::Memoria(_) => "En memoria".to_string(),
                Datos::Partes(_) => match d.indexando {
                    Some(p) => format!("Por partes · indexando {:.0} %", p * 100.0),
                    None => "Por partes".to_string(),
                },
                Datos::Fija(_) => if crate::ventana::es_excel(&d.ruta) { "Excel · solo lectura" } else { "Parquet · solo lectura" }.to_string(),
                Datos::Sqlite(t) => format!("SQLite · {} · solo lectura", t.tabla()),
            },
            None,
        ));
        let pagina = match nav {
            Navegacion::Paginas(n) => {
                let total = crate::rejilla::paginas(n, vis);
                Some(format!("Página {} de {}", (d.pagina.min(total - 1)) + 1, tipos::formatear(total as f64, fmt, 0)))
            }
            Navegacion::Scroll => None,
        };
        let pendiente = if d.ediciones.pendientes() && matches!(d.datos, Datos::Partes(_)) { Some("Cambios sin guardar (Ctrl + S)".to_string()) } else { None };
        let (fondo, texto, tenue) = if densa { (t.acento, [255, 255, 255, 255], [255, 255, 255, 200]) } else { (t.panel, t.suave, t.tenue) };
        let mut pi = self.pincel();
        pi.rect(0.0, y, w, h, 0.0, fondo);
        if !densa {
            pi.rect(0.0, y, w, 1.0, 0.0, t.borde);
        }
        let rec = Recorte::de(0.0, y, w, h);
        let tam = (11.5 * e).round();
        // Derecha: resumen, página, pendientes.
        let mut xd = w - 14.0 * e;
        if let Some(s) = resumen_txt {
            let sw = pi.texto_der(&s, xd, y, h, tam, 500, Fam::Mono, texto, w * 0.4, rec);
            xd -= sw + 18.0 * e;
        }
        if let Some(p) = pagina {
            let tic = (14.0 * e).round();
            let bwn = 24.0 * e;
            xd -= bwn;
            if sobre == Some(Zona::PagSig) {
                pi.rect(xd, y + 3.0 * e, bwn, h - 6.0 * e, 5.0 * e, t.hover);
            }
            pi.icono("chevron", xd + (bwn - tic) / 2.0, y + (h - tic) / 2.0, tic, texto);
            pi.zona(xd, y, bwn, h, Zona::PagSig);
            let pw = pi.texto_der(&p, xd - 4.0 * e, y, h, tam, 500, Fam::Sans, texto, 0.0, rec);
            xd -= pw + 8.0 * e + bwn;
            if sobre == Some(Zona::PagAnt) {
                pi.rect(xd, y + 3.0 * e, bwn, h - 6.0 * e, 5.0 * e, t.hover);
            }
            pi.icono("flecha", xd + (bwn - tic) / 2.0, y + (h - tic) / 2.0, tic, tenue);
            pi.zona(xd, y, bwn, h, Zona::PagAnt);
            xd -= 18.0 * e;
        }
        if let Some(p) = pendiente {
            let pw = pi.texto_der(&p, xd, y, h, tam, 600, Fam::Sans, if densa { texto } else { t.aviso }, 0.0, rec);
            xd -= pw + 18.0 * e;
        }
        let mut x = 14.0 * e;
        for (i, (s, z)) in items.iter().enumerate() {
            let sw = pi.ancho(s, tam, 400, Fam::Sans);
            if x + sw > xd {
                break;
            }
            if let Some(z) = z {
                if sobre == Some(*z) {
                    pi.rect(x - 5.0 * e, y + 4.0 * e, sw + 10.0 * e, h - 8.0 * e, 5.0 * e, if densa { [255, 255, 255, 40] } else { t.hover });
                }
                pi.zona(x - 5.0 * e, y, sw + 10.0 * e, h, *z);
            }
            pi.texto(s, x, y, h, tam, 400, Fam::Sans, if i == 0 { texto } else { tenue }, 0.0, rec);
            x += sw + 16.0 * e;
        }
    }

    fn pintar_ir_a(&mut self, w: f32, arriba: f32) {
        let e = self.e;
        let t = self.tema.clone();
        let entrada = self.entrada.clone();
        let parpadeo = self.parpadeo;
        let mut pi = self.pincel();
        let (bw, bh) = (320.0 * e, 52.0 * e);
        let (bx, by) = ((w - bw) / 2.0, arriba + 10.0 * e);
        pincel::sombra(pi.p, bx, by, bw, bh, 10.0 * e, 6.0 * e, 18.0 * e, [0, 0, 0, if t.oscuro { 140 } else { 50 }]);
        pi.rect(bx, by, bw, bh, 10.0 * e, t.sup2);
        pi.borde(bx, by, bw, bh, 10.0 * e, e, t.borde);
        let tam = (16.0 * e).round();
        pi.icono("ir-a", bx + 14.0 * e, by + (bh - tam) / 2.0, tam, t.acento);
        pi.campo(bx + 40.0 * e, by + 9.0 * e, bw - 52.0 * e, bh - 18.0 * e, &entrada.texto, Some(entrada.cursor), entrada.todo, "Ir a fila (o fila, columna)", Zona::Vacio, parpadeo, false);
    }
}

/// Las opciones que no son operadores ni conectores son columnas (para el icono de la lista).
fn self_es_columna(s: &str) -> bool {
    !["=", "!=", ">", ">=", "<", "<=", "contiene", "vacío", "y", "o"].contains(&s)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn letras_de_columna() {
        assert_eq!(letra_columna(0), "A");
        assert_eq!(letra_columna(25), "Z");
        assert_eq!(letra_columna(26), "AA");
        assert_eq!(letra_columna(27), "AB");
        assert_eq!(letra_columna(701), "ZZ");
        assert_eq!(letra_columna(702), "AAA");
    }
}
