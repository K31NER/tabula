//! Paneles que se abren encima de la tabla: el filtro de una columna, los Ajustes (Ctrl + ,) y la hoja de
//! atajos (F1).

use crate::ajustes::{AjustesVista, Cuadricula, Densidad, FormatoNum, FuenteDatos, ModoColor, Navegacion, Vista};
use crate::consulta::Filtro;
use crate::letras::{Fam, Recorte};
use crate::pincel;
use crate::ram;
use crate::tema::{con_alfa, ACENTOS};
use crate::tipos::{self, Tipo};
use crate::trabajo::Pedido;
use crate::ventana::{tam_legible, App, Entrada, Foco, Zona, BARRA};
use std::collections::HashSet;

/// Estado del panel de filtro de una columna.
#[derive(Clone, Debug, PartialEq)]
pub struct FiltroUi {
    pub col: usize,
    pub id: u64,
    pub contiene: String,
    pub min: String,
    pub max: String,
    /// Valores distintos con su cantidad (`None` mientras se cuentan o si hay demasiados).
    pub valores: Option<Vec<(String, u64)>>,
    pub cargando: bool,
    pub marcados: HashSet<String>,
    pub scroll: f32,
    pub numerico: bool,
}

impl FiltroUi {
    pub fn recibir_valores(&mut self, v: Option<Vec<(String, u64)>>) {
        self.cargando = false;
        if let Some(v) = &v {
            if self.marcados.is_empty() {
                self.marcados = v.iter().map(|x| x.0.clone()).collect();
            }
        }
        self.valores = v;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accion {
    Modo(ModoColor),
    Acento(usize),
    Formato(FormatoNum),
    EditarVista(Vista),
    TamTexto(f32),
    Densidad(Densidad),
    Fuente(FuenteDatos),
    Cuadricula(Cuadricula),
    Cebra,
    NumerosFila,
    Vacias,
    Panel,
    Histograma,
    BarraCelda,
    BarraExpresion,
    Restablecer,
    Navegacion(Navegacion),
    Memoria { x0: f32, w: f32 },
    MemoriaRecomendada,
    Bloque(u32),
    AbrirEn(crate::ajustes::AbrirEn),
}

/// Valor del deslizador de memoria (escala logarítmica entre el mínimo y el tope), redondeado a 10 MiB.
pub fn memoria_en(k: f32, tope: u64) -> u64 {
    let (a, b) = (ram::MINIMO as f64, tope.max(ram::MINIMO) as f64);
    let v = a * (b / a).powf(k.clamp(0.0, 1.0) as f64);
    let paso = 10 * ram::MIB;
    (((v / paso as f64).round() as u64) * paso).clamp(ram::MINIMO, tope.max(ram::MINIMO))
}

/// Posición (0..1) de un valor en el deslizador de memoria.
pub fn posicion_memoria(v: u64, tope: u64) -> f32 {
    let (a, b) = (ram::MINIMO as f64, tope.max(ram::MINIMO) as f64);
    if b <= a {
        return 1.0;
    }
    ((v.max(ram::MINIMO) as f64 / a).ln() / (b / a).ln()).clamp(0.0, 1.0) as f32
}

pub fn ejecutar_ajuste(app: &mut App, a: Accion, x: f32) {
    let mut medir = false;
    match a {
        Accion::Modo(m) => app.aj.modo_color = m,
        Accion::Acento(i) => app.aj.acento = i,
        Accion::Formato(f) => app.aj.formato_num = f,
        Accion::EditarVista(v) => {
            app.cambiar_vista(v);
        }
        Accion::TamTexto(d) => {
            app.cambiar_tam_texto(d);
        }
        Accion::Densidad(d) => {
            app.aj.vista_actual_mut().densidad = d;
            medir = true;
        }
        Accion::Fuente(f) => {
            app.aj.vista_actual_mut().fuente = f;
            medir = true;
        }
        Accion::Cuadricula(c) => app.aj.vista_actual_mut().cuadricula = c,
        Accion::Cebra => alternar(&mut app.aj.vista_actual_mut().cebra),
        Accion::NumerosFila => {
            alternar(&mut app.aj.vista_actual_mut().numeros_fila);
            medir = true;
        }
        Accion::Vacias => alternar(&mut app.aj.vista_actual_mut().resaltar_vacias),
        Accion::Panel => {
            alternar(&mut app.aj.vista_actual_mut().panel_estadisticas);
            if app.aj.vista_actual().panel_estadisticas && app.doc.as_ref().is_some_and(|d| d.perfil.is_none()) {
                app.pedir_perfil(true);
            }
        }
        Accion::Histograma => {
            alternar(&mut app.aj.vista_actual_mut().histograma_encabezado);
            medir = true;
        }
        Accion::BarraCelda => alternar(&mut app.aj.vista_actual_mut().barra_celda),
        Accion::BarraExpresion => alternar(&mut app.aj.vista_actual_mut().barra_expresion),
        Accion::Restablecer => {
            app.aj.restablecer_vista();
            medir = true;
        }
        Accion::Navegacion(n) => {
            app.aj.navegacion = n;
            if let Some(d) = app.doc.as_mut() {
                d.pagina = 0;
                d.geo.scroll.1 = 0.0;
            }
        }
        Accion::Memoria { x0, w } => {
            let tope = ram::tope(ram::ram_total());
            app.aj.limite_memoria = Some(memoria_en((x - x0) / w.max(1.0), tope));
        }
        Accion::MemoriaRecomendada => app.aj.limite_memoria = None,
        Accion::Bloque(b) => app.aj.bloque_mib = b,
        Accion::AbrirEn(a) => app.aj.abrir_en = a,
    }
    app.guardar_ajustes();
    app.aplicar_tema();
    if medir {
        app.le.aligerar();
        app.medir_columnas();
    }
}

fn alternar(b: &mut bool) {
    *b = !*b;
}

impl App {
    /// Abre el panel de filtro de la columna `col` (y pide sus valores distintos).
    pub fn abrir_filtro(&mut self, col: usize) {
        let Some(d) = self.doc.as_mut() else { return };
        if col >= d.datos.r().columnas() {
            return;
        }
        if d.filtro.as_ref().is_some_and(|f| f.col == col) {
            d.filtro = None;
            return;
        }
        let tipo = d.tipos.tipo(col);
        let numerico = tipo.es_numerico() || tipo == Tipo::Fecha;
        let mut f = FiltroUi { col, id: d.id_consulta * 1000 + col as u64 + 1, contiene: String::new(), min: String::new(), max: String::new(), valores: None, cargando: true, marcados: HashSet::new(), scroll: 0.0, numerico };
        // Lo que ya esté filtrado en esta columna.
        for fl in &d.consulta.filtros {
            match fl {
                Filtro::Contiene { col: c, texto } if *c == col => f.contiene = texto.clone(),
                Filtro::Rango { col: c, min, max } if *c == col => {
                    let fmt = |x: f64| if tipo == Tipo::Fecha { tipos::fecha_texto(x) } else { x.to_string() };
                    f.min = min.map(fmt).unwrap_or_default();
                    f.max = max.map(fmt).unwrap_or_default();
                }
                Filtro::Valores { col: c, valores } if *c == col => f.marcados = valores.clone(),
                _ => {}
            }
        }
        d.trabajo.pedir(Pedido::Distintos { id: f.id, col });
        d.filtro = Some(f);
        self.foco = Foco::Tabla;
        self.repintar();
    }

    fn campo_filtro(&mut self) -> Option<&mut String> {
        let f = self.doc.as_mut()?.filtro.as_mut()?;
        match self.foco {
            Foco::FiltroContiene => Some(&mut f.contiene),
            Foco::FiltroMin => Some(&mut f.min),
            Foco::FiltroMax => Some(&mut f.max),
            _ => None,
        }
    }

    pub fn copiar_entrada_a_filtro(&mut self) {
        let t = self.entrada.texto.clone();
        if let Some(c) = self.campo_filtro() {
            *c = t;
        }
    }

    fn enfocar_filtro(&mut self, foco: Foco) {
        self.copiar_entrada_a_filtro();
        self.foco = foco;
        let actual = self.campo_filtro().map(|s| s.clone()).unwrap_or_default();
        self.entrada = Entrada::con(&actual, false);
    }

    pub fn siguiente_campo_filtro(&mut self) {
        let numerico = self.doc.as_ref().and_then(|d| d.filtro.as_ref()).is_some_and(|f| f.numerico);
        let sig = match self.foco {
            Foco::FiltroContiene if numerico => Foco::FiltroMin,
            Foco::FiltroMin => Foco::FiltroMax,
            _ => Foco::FiltroContiene,
        };
        self.enfocar_filtro(sig);
    }

    pub fn clic_filtro(&mut self, z: Zona) {
        match z {
            Zona::FiltroContiene => self.enfocar_filtro(Foco::FiltroContiene),
            Zona::FiltroMin => self.enfocar_filtro(Foco::FiltroMin),
            Zona::FiltroMax => self.enfocar_filtro(Foco::FiltroMax),
            Zona::FiltroValor(i) => {
                if let Some(f) = self.doc.as_mut().and_then(|d| d.filtro.as_mut()) {
                    if let Some((v, _)) = f.valores.as_ref().and_then(|vs| vs.get(i)) {
                        if !f.marcados.remove(v) {
                            f.marcados.insert(v.clone());
                        }
                    }
                }
            }
            Zona::FiltroTodos => {
                if let Some(f) = self.doc.as_mut().and_then(|d| d.filtro.as_mut()) {
                    if let Some(vs) = &f.valores {
                        if f.marcados.len() == vs.len() {
                            f.marcados.clear();
                        } else {
                            f.marcados = vs.iter().map(|x| x.0.clone()).collect();
                        }
                    }
                }
            }
            Zona::FiltroAplicar => self.aplicar_filtro_ui(),
            Zona::FiltroQuitar => {
                let col = self.doc.as_ref().and_then(|d| d.filtro.as_ref()).map(|f| f.col);
                if let Some(d) = self.doc.as_mut() {
                    d.filtro = None;
                }
                self.foco = Foco::Tabla;
                if let Some(c) = col {
                    self.quitar_filtro_col(c);
                }
            }
            _ => {}
        }
        self.repintar();
    }

    /// Convierte lo escrito en el panel en filtros de la columna y ejecuta la consulta.
    pub fn aplicar_filtro_ui(&mut self) {
        self.copiar_entrada_a_filtro();
        self.foco = Foco::Tabla;
        let Some(d) = self.doc.as_mut() else { return };
        let Some(f) = d.filtro.take() else { return };
        let col = f.col;
        let tipo = d.tipos.tipo(col);
        let sep = d.tipos.sep(col);
        d.consulta.filtros.retain(|x| x.columna() != Some(col));
        if !f.contiene.trim().is_empty() {
            d.consulta.filtros.push(Filtro::Contiene { col, texto: f.contiene.trim().to_string() });
        }
        let leer = |s: &str| -> Option<f64> {
            let s = s.trim();
            if s.is_empty() {
                return None;
            }
            if tipo == Tipo::Fecha { tipos::fecha(s) } else { tipos::numero(s, sep).or_else(|| tipos::numero(s, b'.')) }
        };
        let (min, max) = (leer(&f.min), leer(&f.max));
        if f.numerico && (min.is_some() || max.is_some()) {
            d.consulta.filtros.push(Filtro::Rango { col, min, max });
        }
        if let Some(vs) = &f.valores {
            if f.marcados.len() < vs.len() {
                d.consulta.filtros.push(Filtro::Valores { col, valores: f.marcados.clone() });
            }
        }
        self.ejecutar_consulta();
    }
}

/// Rectángulo del panel de filtro (bajo el encabezado de su columna).
fn caja_filtro(app: &App, col: usize) -> (f32, f32, f32, f32) {
    let e = app.e;
    let d = app.doc.as_ref().unwrap();
    let w = 290.0 * e;
    let x = d.geo.x_col(col).clamp(8.0 * e, (app.w as f32 - w - 8.0 * e).max(8.0 * e));
    let y = d.geo.area.y + d.geo.alto_enc + 4.0 * e;
    let h = (440.0 * e).min(app.h as f32 - y - 40.0 * e).max(160.0 * e);
    (x, y, w, h)
}

pub fn pintar_filtro(app: &mut App) {
    let e = app.e;
    let t = app.tema.clone();
    let foco = app.foco;
    let entrada = app.entrada.clone();
    let parpadeo = app.parpadeo;
    let sobre = app.sobre;
    let fmt = app.aj.formato_num;
    let Some(f) = app.doc.as_ref().and_then(|d| d.filtro.clone()) else { return };
    let nombre = app.doc.as_ref().map(|d| d.datos.r().encabezado(f.col).to_string()).unwrap_or_default();
    let tipo = app.doc.as_ref().map(|d| d.tipos.tipo(f.col)).unwrap_or(Tipo::Texto);
    let (x, y, w, h) = caja_filtro(app, f.col);
    let mut pi = app.pincel();
    pincel::sombra(pi.p, x, y, w, h, 12.0 * e, 6.0 * e, 22.0 * e, [0, 0, 0, if t.oscuro { 150 } else { 50 }]);
    pi.rect(x, y, w, h, 12.0 * e, t.sup2);
    pi.borde(x, y, w, h, 12.0 * e, e, t.borde);
    pi.zona(x, y, w, h, Zona::FiltroFondo);
    let rec = Recorte::de(x, y, w, h);
    let pad = 14.0 * e;
    let mut cy = y + 10.0 * e;
    let tam_ic = (15.0 * e).round();
    pi.icono("filtro", x + pad, cy + (24.0 * e - tam_ic) / 2.0, tam_ic, t.acento);
    pi.texto(&format!("Filtrar «{nombre}»"), x + pad + 22.0 * e, cy, 24.0 * e, (13.0 * e).round(), 600, Fam::Sans, t.texto, w - 2.0 * pad - 22.0 * e, rec);
    cy += 32.0 * e;
    let ch = 32.0 * e;
    let campo = |pi: &mut crate::pintar::Pincel, foco_c: Foco, z: Zona, valor: &str, vacio: &str, cx: f32, cy: f32, cw: f32| {
        let activo = foco == foco_c;
        let (txt, cur, all) = if activo { (entrada.texto.clone(), Some(entrada.cursor), entrada.todo) } else { (valor.to_string(), None, false) };
        pi.campo(cx, cy, cw, ch, &txt, cur, all, vacio, z, parpadeo, false);
    };
    campo(&mut pi, Foco::FiltroContiene, Zona::FiltroContiene, &f.contiene, "Contiene…", x + pad, cy, w - 2.0 * pad);
    cy += ch + 8.0 * e;
    if f.numerico {
        let mw = (w - 2.0 * pad - 8.0 * e) / 2.0;
        let (a, b) = if tipo == Tipo::Fecha { ("Desde (aaaa-mm-dd)", "Hasta") } else { ("Mínimo", "Máximo") };
        campo(&mut pi, Foco::FiltroMin, Zona::FiltroMin, &f.min, a, x + pad, cy, mw);
        campo(&mut pi, Foco::FiltroMax, Zona::FiltroMax, &f.max, b, x + pad + mw + 8.0 * e, cy, mw);
        cy += ch + 8.0 * e;
    }
    // Lista de valores.
    let pie = 46.0 * e;
    let lista_h = (y + h - pie - cy).max(0.0);
    let tam = (12.5 * e).round();
    match &f.valores {
        None if f.cargando => {
            pi.texto("Contando valores…", x + pad, cy, 28.0 * e, tam, 400, Fam::Sans, t.tenue, 0.0, rec);
        }
        None => {
            pi.texto("Más de 1000 valores distintos: usa Contiene o el rango", x + pad, cy, 28.0 * e, (11.5 * e).round(), 400, Fam::Sans, t.tenue, w - 2.0 * pad, rec);
        }
        Some(vs) => {
            let fila = 26.0 * e;
            let todos = f.marcados.len() == vs.len();
            let caja = |pi: &mut crate::pintar::Pincel, bx: f32, by: f32, marcado: bool, parcial: bool| {
                let s = (14.0 * e).round();
                let yy = by + (fila - s) / 2.0;
                if marcado || parcial {
                    pi.rect(bx, yy, s, s, 4.0 * e, t.acento);
                    if marcado {
                        pi.icono("check", bx + e, yy + e, s - 2.0 * e, [255, 255, 255, 255]);
                    } else {
                        pi.rect(bx + 3.0 * e, yy + s / 2.0 - e, s - 6.0 * e, 2.0 * e, 0.0, [255, 255, 255, 255]);
                    }
                } else {
                    pi.borde(bx, yy, s, s, 4.0 * e, 1.5 * e, t.tenue);
                }
            };
            caja(&mut pi, x + pad, cy, todos, !todos && !f.marcados.is_empty());
            pi.texto("(Seleccionar todo)", x + pad + 24.0 * e, cy, fila, tam, 500, Fam::Sans, t.texto, 0.0, rec);
            pi.zona(x, cy, w, fila, Zona::FiltroTodos);
            cy += fila;
            pi.rect(x + pad, cy, w - 2.0 * pad, 1.0, 0.0, t.linea);
            let area_h = (lista_h - fila - 2.0).max(0.0);
            let rec_l = Recorte::de(x, cy + 1.0, w, area_h);
            let visibles = (area_h / fila).ceil() as usize + 1;
            let max_scroll = (vs.len() as f32 - (area_h / fila).floor()).max(0.0);
            let desde = f.scroll.min(max_scroll).floor() as usize;
            for (k, (v, n)) in vs.iter().enumerate().skip(desde).take(visibles) {
                let fy = cy + 1.0 + (k - desde) as f32 * fila;
                if sobre == Some(Zona::FiltroValor(k)) {
                    pi.rect_en(x + 4.0 * e, fy, w - 8.0 * e, fila, t.hover, rec_l);
                }
                let marcado = f.marcados.contains(v);
                if fy + fila <= cy + 1.0 + area_h + 0.5 {
                    caja(&mut pi, x + pad, fy, marcado, false);
                }
                let txt = if v.is_empty() { "(vacías)" } else { v.as_str() };
                pi.texto(txt, x + pad + 24.0 * e, fy, fila, tam, 400, Fam::Sans, if v.is_empty() { t.tenue } else { t.texto }, w - 2.0 * pad - 80.0 * e, rec_l);
                pi.texto_der(&tipos::formatear(*n as f64, fmt, 0), x + w - pad, fy, fila, (11.5 * e).round(), 400, Fam::Mono, t.tenue, 0.0, rec_l);
                pi.zona(x, fy.max(cy), w, fila, Zona::FiltroValor(k));
            }
        }
    }
    // Pie: Quitar / Aplicar.
    let by = y + h - pie + 8.0 * e;
    let bh = pie - 18.0 * e;
    pi.rect(x, y + h - pie, w, 1.0, 0.0, t.linea);
    let aw = 92.0 * e;
    let ax = x + w - pad - aw;
    pi.rect(ax, by, aw, bh, 7.0 * e, if sobre == Some(Zona::FiltroAplicar) { crate::tema::mezclar(t.acento, [0, 0, 0, 255], 0.88) } else { t.acento });
    let lw = pi.ancho("Aplicar", tam, 600, Fam::Sans);
    pi.texto("Aplicar", ax + (aw - lw) / 2.0, by, bh, tam, 600, Fam::Sans, [255, 255, 255, 255], 0.0, rec);
    pi.zona(ax, by, aw, bh, Zona::FiltroAplicar);
    let qw = 120.0 * e;
    let qx = ax - qw - 8.0 * e;
    if sobre == Some(Zona::FiltroQuitar) {
        pi.rect(qx, by, qw, bh, 7.0 * e, t.hover);
    }
    let lw = pi.ancho("Quitar filtro", tam, 500, Fam::Sans);
    pi.texto("Quitar filtro", qx + (qw - lw) / 2.0, by, bh, tam, 500, Fam::Sans, t.suave, 0.0, rec);
    pi.zona(qx, by, qw, bh, Zona::FiltroQuitar);
}

// ───────────── Ajustes ─────────────

/// Fondo oscurecido y tarjeta centrada; devuelve (x, y, w, h) de la tarjeta.
fn tarjeta(app: &mut App, ancho: f32, fondo: Zona) -> (f32, f32, f32, f32) {
    let e = app.e;
    let t = app.tema.clone();
    let (w, h) = (app.w as f32, app.h as f32);
    let arriba = (BARRA * e).round();
    let cw = (ancho * e).min(w - 32.0 * e);
    let ch = (h - arriba - 32.0 * e).max(200.0 * e);
    let cx = ((w - cw) / 2.0).round();
    let cy = arriba + 12.0 * e;
    let mut pi = app.pincel();
    pi.rect(0.0, arriba, w, h - arriba, 0.0, [0, 0, 0, if t.oscuro { 120 } else { 60 }]);
    pi.zona(0.0, arriba, w, h - arriba, fondo);
    pincel::sombra(pi.p, cx, cy, cw, ch, 14.0 * e, 8.0 * e, 28.0 * e, [0, 0, 0, if t.oscuro { 160 } else { 60 }]);
    pi.rect(cx, cy, cw, ch, 14.0 * e, t.panel);
    pi.borde(cx, cy, cw, ch, 14.0 * e, e, t.borde);
    (cx, cy, cw, ch)
}

pub fn pintar_ajustes(app: &mut App) {
    let e = app.e;
    let t = app.tema.clone();
    let aj = app.aj.clone();
    let sobre = app.sobre;
    let (cx, cy, cw, ch) = tarjeta(app, 600.0, Zona::AjustesFondo);
    let ram_total = ram::ram_total();
    let (recom, tope) = (ram::recomendado(ram_total), ram::tope(ram_total));
    let limite = ram::limite(aj.limite_memoria, ram_total);
    let scroll = app.scroll_ajustes;
    let v: AjustesVista = aj.vista_actual().clone();
    let desde_zona = app.zonas.len();
    let mut pi = app.pincel();
    pi.zona(cx, cy, cw, ch, Zona::AjustesFondo);
    let rec = Recorte::de(cx, cy, cw, ch);
    let pad = 22.0 * e;
    // Cabecera fija.
    let tam_ic = (18.0 * e).round();
    pi.icono("ajustes", cx + pad, cy + 16.0 * e, tam_ic, t.acento);
    pi.texto("Ajustes", cx + pad + 28.0 * e, cy + 12.0 * e, 26.0 * e, (16.0 * e).round(), 600, Fam::Sans, t.texto, 0.0, rec);
    let b = 30.0 * e;
    pi.boton("cerrar", cx + cw - pad - b + 8.0 * e, cy + 10.0 * e, b, b, Zona::AjustesCerrar, sobre == Some(Zona::AjustesCerrar), false, t.suave);
    let cab = 52.0 * e;
    pi.rect(cx, cy + cab, cw, 1.0, 0.0, t.linea);
    let cuerpo = Recorte::de(cx, cy + cab + 1.0, cw, ch - cab - 2.0);
    let mut y = cy + cab + 14.0 * e - scroll;
    let fila = 40.0 * e;
    let tam = (13.0 * e).round();
    let lab_w = 190.0 * e;
    let ctrl_x = cx + pad + lab_w;
    let ctrl_w = cw - 2.0 * pad - lab_w;
    // Lo que no se recorta solo (interruptores, círculos, deslizador) se dibuja únicamente si cabe entero en la
    // parte visible; si no, se saldría del recuadro al desplazar.
    let (vis0, vis1) = (cuerpo.y0 as f32, cuerpo.y1 as f32);
    let cabe = move |y0: f32, y1: f32| y0 >= vis0 && y1 <= vis1;

    let titulo = |pi: &mut crate::pintar::Pincel, y: &mut f32, s: &str| {
        *y += 6.0 * e;
        pi.texto(s, cx + pad, *y, 24.0 * e, (11.5 * e).round(), 700, Fam::Sans, t.acento, 0.0, cuerpo);
        *y += 28.0 * e;
    };
    let etiqueta = |pi: &mut crate::pintar::Pincel, y: f32, s: &str, ayuda: Option<&str>| {
        if let Some(a) = ayuda {
            pi.texto(s, cx + pad, y + 2.0 * e, fila / 2.0, tam, 500, Fam::Sans, t.texto, lab_w - 10.0 * e, cuerpo);
            pi.texto(a, cx + pad, y + fila / 2.0 - 2.0 * e, fila / 2.0, (11.0 * e).round(), 400, Fam::Sans, t.tenue, lab_w - 10.0 * e, cuerpo);
        } else {
            pi.texto(s, cx + pad, y, fila, tam, 500, Fam::Sans, t.texto, lab_w - 10.0 * e, cuerpo);
        }
    };
    // Control segmentado.
    let segmentos = |pi: &mut crate::pintar::Pincel, y: f32, ops: &[(&str, Accion, bool)]| {
        let h = 30.0 * e;
        let yy = y + (fila - h) / 2.0;
        let sw = ctrl_w / ops.len() as f32;
        pi.rect_en(ctrl_x, yy, ctrl_w, h, t.sup2, cuerpo);
        for (i, (s, a, activo)) in ops.iter().enumerate() {
            let sx = ctrl_x + i as f32 * sw;
            if *activo {
                pi.rect_en(sx + 3.0 * e, yy + 3.0 * e, sw - 6.0 * e, h - 6.0 * e, t.sup, cuerpo);
            } else if sobre == Some(Zona::Ajuste(*a)) {
                pi.rect_en(sx + 3.0 * e, yy + 3.0 * e, sw - 6.0 * e, h - 6.0 * e, t.hover, cuerpo);
            }
            let lw = pi.ancho(s, (12.0 * e).round(), 500, Fam::Sans).min(sw - 8.0 * e);
            pi.texto(s, sx + (sw - lw) / 2.0, yy, h, (12.0 * e).round(), if *activo { 600 } else { 400 }, Fam::Sans, if *activo { t.texto } else { t.suave }, sw - 8.0 * e, cuerpo);
            if yy + h > cuerpo.y0 as f32 && yy < cuerpo.y1 as f32 {
                pi.zona(sx, yy.max(cuerpo.y0 as f32), sw, h, Zona::Ajuste(*a));
            }
        }
    };
    let interruptor = |pi: &mut crate::pintar::Pincel, y: f32, s: &str, a: Accion, on: bool| {
        etiqueta(pi, y, s, None);
        let (sw, sh) = (38.0 * e, 22.0 * e);
        let sx = cx + cw - pad - sw;
        let sy = y + (fila - sh) / 2.0;
        if cabe(sy, sy + sh) {
            pi.rect(sx, sy, sw, sh, sh / 2.0, if on { t.acento } else { t.sup3 });
            let r = sh / 2.0 - 3.0 * e;
            pincel::circulo(pi.p, if on { sx + sw - sh / 2.0 } else { sx + sh / 2.0 }, sy + sh / 2.0, r, [255, 255, 255, 255]);
            pi.zona(cx, y.max(cuerpo.y0 as f32), cw, fila, Zona::Ajuste(a));
        }
    };
    let linea = |pi: &mut crate::pintar::Pincel, y: f32| pi.rect_en(cx + pad, y + fila, cw - 2.0 * pad, 1.0, t.linea, cuerpo);

    // Apariencia.
    titulo(&mut pi, &mut y, "APARIENCIA");
    etiqueta(&mut pi, y, "Modo de color", None);
    segmentos(&mut pi, y, &[("Sistema", Accion::Modo(ModoColor::Sistema), aj.modo_color == ModoColor::Sistema), ("Claro", Accion::Modo(ModoColor::Claro), aj.modo_color == ModoColor::Claro), ("Oscuro", Accion::Modo(ModoColor::Oscuro), aj.modo_color == ModoColor::Oscuro)]);
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Color de acento", Some(ACENTOS[aj.acento.min(7)].0));
    let r = 10.0 * e;
    for (i, (_, claro, oscuro)) in ACENTOS.iter().enumerate() {
        let px = ctrl_x + r + i as f32 * (ctrl_w - 2.0 * r) / 7.0;
        let py = y + fila / 2.0;
        if cabe(py - r - 4.0 * e, py + r + 4.0 * e) {
            if i == aj.acento {
                pincel::circulo(pi.p, px, py, r + 3.5 * e, t.texto);
                pincel::circulo(pi.p, px, py, r + 1.5 * e, t.panel);
            }
            pincel::circulo(pi.p, px, py, r, if t.oscuro { *oscuro } else { *claro });
            pi.zona(px - r - 3.0 * e, py - r - 3.0 * e, 2.0 * r + 6.0 * e, 2.0 * r + 6.0 * e, Zona::Ajuste(Accion::Acento(i)));
        }
    }
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Números", None);
    segmentos(&mut pi, y, &[("1.234,56", Accion::Formato(FormatoNum::PuntoMiles), aj.formato_num == FormatoNum::PuntoMiles), ("1,234.56", Accion::Formato(FormatoNum::ComaMiles), aj.formato_num == FormatoNum::ComaMiles)]);
    y += fila + 10.0 * e;

    // Vista.
    titulo(&mut pi, &mut y, "VISTA  ·  cada vista guarda sus propios ajustes");
    etiqueta(&mut pi, y, "Vista que editas", Some("Ctrl + 1 / 2 / 3"));
    segmentos(&mut pi, y, &[("Minimal", Accion::EditarVista(Vista::Minimal), aj.vista == Vista::Minimal), ("Densa", Accion::EditarVista(Vista::Densa), aj.vista == Vista::Densa), ("Analista", Accion::EditarVista(Vista::Analista), aj.vista == Vista::Analista)]);
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Tamaño del texto", Some("Ctrl + rueda, Ctrl + + / −"));
    {
        let h = 30.0 * e;
        let yy = y + (fila - h) / 2.0;
        let bw = 36.0 * e;
        let x0 = cx + cw - pad - bw * 3.0;
        for (i, (s, a)) in [("−", Accion::TamTexto(-1.0)), ("", Accion::TamTexto(0.0)), ("+", Accion::TamTexto(1.0))].iter().enumerate() {
            let bx = x0 + i as f32 * bw;
            if i != 1 {
                pi.rect_en(bx + 2.0 * e, yy, bw - 4.0 * e, h, if sobre == Some(Zona::Ajuste(*a)) { t.hover } else { t.sup2 }, cuerpo);
                let lw = pi.ancho(s, (15.0 * e).round(), 500, Fam::Sans);
                pi.texto(s, bx + (bw - lw) / 2.0, yy, h, (15.0 * e).round(), 500, Fam::Sans, t.texto, 0.0, cuerpo);
                if yy > cuerpo.y0 as f32 && yy < cuerpo.y1 as f32 {
                    pi.zona(bx, yy, bw, h, Zona::Ajuste(*a));
                }
            } else {
                let s = format!("{:.0}", v.tam_texto);
                let lw = pi.ancho(&s, tam, 600, Fam::Mono);
                pi.texto(&s, bx + (bw - lw) / 2.0, yy, h, tam, 600, Fam::Mono, t.texto, 0.0, cuerpo);
            }
        }
    }
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Densidad", None);
    segmentos(&mut pi, y, &[("Compacta", Accion::Densidad(Densidad::Compacta), v.densidad == Densidad::Compacta), ("Cómoda", Accion::Densidad(Densidad::Comoda), v.densidad == Densidad::Comoda), ("Amplia", Accion::Densidad(Densidad::Amplia), v.densidad == Densidad::Amplia)]);
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Letra de los datos", None);
    segmentos(&mut pi, y, &[("Proporcional", Accion::Fuente(FuenteDatos::Proporcional), v.fuente == FuenteDatos::Proporcional), ("Monoespaciada", Accion::Fuente(FuenteDatos::Mono), v.fuente == FuenteDatos::Mono)]);
    linea(&mut pi, y);
    y += fila;
    etiqueta(&mut pi, y, "Cuadrícula", None);
    segmentos(&mut pi, y, &[("Ninguna", Accion::Cuadricula(Cuadricula::Ninguna), v.cuadricula == Cuadricula::Ninguna), ("Filas", Accion::Cuadricula(Cuadricula::Horizontales), v.cuadricula == Cuadricula::Horizontales), ("Completa", Accion::Cuadricula(Cuadricula::Todas), v.cuadricula == Cuadricula::Todas)]);
    linea(&mut pi, y);
    y += fila;
    for (s, a, on) in [
        ("Filas cebra", Accion::Cebra, v.cebra),
        ("Números de fila", Accion::NumerosFila, v.numeros_fila),
        ("Resaltar celdas vacías", Accion::Vacias, v.resaltar_vacias),
        ("Panel de estadísticas", Accion::Panel, v.panel_estadisticas),
        ("Histogramas en el encabezado", Accion::Histograma, v.histograma_encabezado),
        ("Barra de celda", Accion::BarraCelda, v.barra_celda),
        ("Barra de filtro por expresión", Accion::BarraExpresion, v.barra_expresion),
    ] {
        interruptor(&mut pi, y, s, a, on);
        linea(&mut pi, y);
        y += fila;
    }
    {
        let s = format!("Restablecer la vista {}", aj.vista.nombre());
        let lw = pi.ancho(&s, (12.5 * e).round(), 500, Fam::Sans) + 24.0 * e;
        let h = 30.0 * e;
        let yy = y + (fila - h) / 2.0;
        pi.rect_en(cx + pad, yy, lw, h, if sobre == Some(Zona::Ajuste(Accion::Restablecer)) { t.hover } else { t.sup2 }, cuerpo);
        pi.texto(&s, cx + pad + 12.0 * e, yy, h, (12.5 * e).round(), 500, Fam::Sans, t.texto, 0.0, cuerpo);
        if yy > cuerpo.y0 as f32 && yy < cuerpo.y1 as f32 {
            pi.zona(cx + pad, yy, lw, h, Zona::Ajuste(Accion::Restablecer));
        }
    }
    y += fila + 10.0 * e;

    // Datos.
    titulo(&mut pi, &mut y, "DATOS");
    {
        use crate::ajustes::AbrirEn;
        etiqueta(&mut pi, y, "Abrir archivos en", Some("Ctrl + O, arrastrar, doble clic"));
        segmentos(&mut pi, y, &[("Ventana nueva", Accion::AbrirEn(AbrirEn::Ventana), aj.abrir_en == AbrirEn::Ventana), ("Pestañas", Accion::AbrirEn(AbrirEn::Pestana), aj.abrir_en == AbrirEn::Pestana)]);
        linea(&mut pi, y);
        y += fila;
    }
    etiqueta(&mut pi, y, "Navegación", None);
    let pag = matches!(aj.navegacion, Navegacion::Paginas(_));
    segmentos(&mut pi, y, &[("Scroll continuo", Accion::Navegacion(Navegacion::Scroll), !pag), ("Paginación", Accion::Navegacion(Navegacion::Paginas(match aj.navegacion {
        Navegacion::Paginas(n) => n,
        _ => 500,
    })), pag)]);
    linea(&mut pi, y);
    y += fila;
    if let Navegacion::Paginas(n) = aj.navegacion {
        etiqueta(&mut pi, y, "Filas por página", None);
        let ops: Vec<(String, Accion, bool)> = [100u32, 500, 1000, 5000].iter().map(|&k| (k.to_string(), Accion::Navegacion(Navegacion::Paginas(k)), n == k)).collect();
        let ops_ref: Vec<(&str, Accion, bool)> = ops.iter().map(|(s, a, b)| (s.as_str(), *a, *b)).collect();
        segmentos(&mut pi, y, &ops_ref);
        linea(&mut pi, y);
        y += fila;
    }
    // Límite de memoria.
    etiqueta(&mut pi, y, "Límite de memoria", Some("Más grande que esto se lee por partes"));
    {
        let valor = format!("{}{}", tam_legible(limite), if aj.limite_memoria.is_none() { " (recomendado)" } else { "" });
        pi.texto_der(&valor, cx + cw - pad, y, fila / 2.0 + 4.0 * e, tam, 600, Fam::Sans, t.texto, 0.0, cuerpo);
        let sx = ctrl_x;
        let sw = ctrl_w;
        let sy = y + fila - 6.0 * e;
        let k = posicion_memoria(limite, tope);
        let kr = posicion_memoria(recom, tope);
        if cabe(sy - 9.0 * e, sy + 9.0 * e) {
            pi.rect(sx, sy - 2.0 * e, sw, 4.0 * e, 2.0 * e, t.sup3);
            pi.rect(sx, sy - 2.0 * e, sw * k, 4.0 * e, 2.0 * e, t.acento);
            pi.rect(sx + sw * kr - e, sy - 7.0 * e, 2.0 * e, 14.0 * e, 0.0, con_alfa(t.texto, 120));
            pincel::circulo(pi.p, sx + sw * k, sy, 8.0 * e, [255, 255, 255, 255]);
            pi.borde(sx + sw * k - 8.0 * e, sy - 8.0 * e, 16.0 * e, 16.0 * e, 8.0 * e, 1.5 * e, t.acento);
            pi.zona(sx - 10.0 * e, sy - 12.0 * e, sw + 20.0 * e, 24.0 * e, Zona::Ajuste(Accion::Memoria { x0: sx, w: sw }));
        }
    }
    y += fila + 10.0 * e;
    {
        let s = format!("Recomendado para tu equipo: {} · Tope: {} ({} de RAM)", tam_legible(recom), tam_legible(tope), tam_legible(ram_total));
        pi.texto(&s, ctrl_x, y, 22.0 * e, (11.5 * e).round(), 400, Fam::Sans, t.suave, ctrl_w, cuerpo);
        y += 24.0 * e;
        if aj.limite_memoria.is_some() {
            let s = "Usar el recomendado";
            let lw = pi.ancho(s, (12.0 * e).round(), 600, Fam::Sans);
            pi.texto(s, ctrl_x, y, 22.0 * e, (12.0 * e).round(), 600, Fam::Sans, t.acento, 0.0, cuerpo);
            if y > cuerpo.y0 as f32 && y < cuerpo.y1 as f32 {
                pi.zona(ctrl_x, y, lw, 22.0 * e, Zona::Ajuste(Accion::MemoriaRecomendada));
            }
            y += 24.0 * e;
        }
        pi.texto("Se aplica al abrir el próximo archivo.", ctrl_x, y, 20.0 * e, (11.0 * e).round(), 400, Fam::Sans, t.tenue, ctrl_w, cuerpo);
        y += 26.0 * e;
    }
    linea(&mut pi, y - fila);
    etiqueta(&mut pi, y, "Bloque de lectura", Some("Para archivos por partes"));
    segmentos(&mut pi, y, &[("50 MB", Accion::Bloque(50), aj.bloque_mib == 50), ("64 MB", Accion::Bloque(64), aj.bloque_mib == 64), ("80 MB", Accion::Bloque(80), aj.bloque_mib == 80), ("100 MB", Accion::Bloque(100), aj.bloque_mib == 100)]);
    y += fila + 20.0 * e;
    // Las zonas de clic de los controles se recortan a la parte visible del recuadro.
    let (v0, v1) = (cuerpo.y0 as f32, cuerpo.y1 as f32);
    drop(pi);
    app.zonas = std::mem::take(&mut app.zonas)
        .into_iter()
        .enumerate()
        .filter_map(|(i, (mut r, z))| {
            if i >= desde_zona && matches!(z, Zona::Ajuste(_)) {
                let (a, b) = (r.y.max(v0), (r.y + r.h).min(v1));
                if b <= a {
                    return None;
                }
                r.y = a;
                r.h = b - a;
            }
            Some((r, z))
        })
        .collect();
    let total = y + scroll - (cy + cab);
    let visible = ch - cab;
    // Acota el scroll al contenido.
    let max_scroll = (total - visible).max(0.0);
    if scroll > max_scroll {
        app.scroll_ajustes = max_scroll;
    }
}

// ───────────── Atajos (F1) ─────────────

pub const ATAJOS: &[(&str, &[(&str, &str)])] = &[
    ("Archivo", &[("Ctrl + O", "Abrir una tabla"), ("Ctrl + W", "Cerrar la pestaña o la ventana"), ("Ctrl + Tab", "Pestaña siguiente (Mayús: anterior)"), ("F5", "Volver a leer el archivo"), ("Ctrl + S", "Guardar ahora")]),
    ("Navegar", &[("Flechas", "Moverse por las celdas"), ("Re Pág / Av Pág", "Una pantalla arriba o abajo"), ("Inicio / Fin", "Primera o última columna"), ("Ctrl + Inicio / Fin", "Primera o última celda"), ("Ctrl + G", "Ir a una fila"), ("Alt + ← / →", "Página anterior o siguiente")]),
    ("Seleccionar", &[("Mayús + flechas", "Ampliar la selección"), ("Ctrl + A", "Seleccionar todo"), ("Ctrl + Espacio", "Toda la columna"), ("Mayús + Espacio", "Toda la fila"), ("Ctrl + C", "Copiar (TSV, para Excel)"), ("Ctrl + Mayús + C", "Copiar como Markdown, JSON o SQL")]),
    ("Datos", &[("Clic en encabezado", "Ordenar"), ("Ctrl + F", "Buscar en la tabla"), ("F3 / Mayús + F3", "Siguiente o anterior coincidencia"), ("Ctrl + Mayús + F", "Filtrar la columna actual"), ("Ctrl + Mayús + L", "Quitar todos los filtros"), ("Ctrl + I", "Panel de estadísticas")]),
    ("Edición", &[("Ctrl + E", "Abrir o cerrar el candado"), ("Intro / F2", "Editar la celda"), ("Supr", "Vaciar las celdas"), ("Ctrl + Z / Ctrl + Y", "Deshacer y rehacer"), ("Esc", "Cancelar la edición"), ("Ctrl + N", "Agregar filas (CSV)"), ("Ctrl + Intro", "Confirmar la fila nueva")]),
    ("Ventana", &[("Doble clic en la barra", "Zoom justo"), ("Ctrl + 1 / 2 / 3", "Vista Minimal, Densa, Analista"), ("Ctrl + + / − / 0", "Tamaño del texto"), ("Ctrl + ,", "Ajustes"), ("F1", "Esta lista")]),
];

pub fn pintar_atajos(app: &mut App) {
    let e = app.e;
    let t = app.tema.clone();
    let (cx, cy, cw, ch) = tarjeta(app, 780.0, Zona::AyudaFondo);
    let mut pi = app.pincel();
    let rec = Recorte::de(cx, cy, cw, ch);
    let pad = 22.0 * e;
    let tam_ic = (18.0 * e).round();
    pi.icono("teclado", cx + pad, cy + 16.0 * e, tam_ic, t.acento);
    pi.texto("Atajos de teclado", cx + pad + 28.0 * e, cy + 12.0 * e, 26.0 * e, (16.0 * e).round(), 600, Fam::Sans, t.texto, 0.0, rec);
    pi.texto_der("Esc o F1 para cerrar", cx + cw - pad, cy + 12.0 * e, 26.0 * e, (11.5 * e).round(), 400, Fam::Sans, t.tenue, 0.0, rec);
    let cols = if cw > 640.0 * e { 2 } else { 1 };
    let col_w = (cw - 2.0 * pad - (cols - 1) as f32 * 24.0 * e) / cols as f32;
    let fila = 24.0 * e;
    let mut ys = vec![cy + 56.0 * e; cols];
    for (g, (grupo, lista)) in ATAJOS.iter().enumerate() {
        let c = if cols == 2 { (0..cols).min_by(|&a, &b| ys[a].total_cmp(&ys[b])).unwrap_or(g % 2) } else { 0 };
        let x = cx + pad + c as f32 * (col_w + 24.0 * e);
        let mut y = ys[c];
        pi.texto(grupo, x, y, 22.0 * e, (11.5 * e).round(), 700, Fam::Sans, t.acento, 0.0, rec);
        y += 24.0 * e;
        for (tecla, accion) in lista.iter() {
            let tam = (11.5 * e).round();
            let kw = pi.ancho(tecla, tam, 500, Fam::Mono) + 14.0 * e;
            pi.rect(x, y + 2.0 * e, kw, fila - 4.0 * e, 5.0 * e, t.sup2);
            pi.texto(tecla, x + 7.0 * e, y, fila, tam, 500, Fam::Mono, t.texto, 0.0, rec);
            pi.texto(accion, x + kw.max(150.0 * e) + 10.0 * e, y, fila, (12.0 * e).round(), 400, Fam::Sans, t.suave, col_w - kw.max(150.0 * e) - 10.0 * e, rec);
            y += fila;
        }
        ys[c] = y + 14.0 * e;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn deslizador_de_memoria() {
        let tope = 2048 * ram::MIB;
        assert_eq!(memoria_en(0.0, tope), ram::MINIMO);
        assert_eq!(memoria_en(1.0, tope), tope);
        let v = 300 * ram::MIB;
        let k = posicion_memoria(v, tope);
        assert!((memoria_en(k, tope) as i64 - v as i64).abs() <= 10 * ram::MIB as i64);
    }

    #[test]
    fn atajos_completos() {
        let todos: Vec<&str> = ATAJOS.iter().flat_map(|g| g.1.iter().map(|a| a.0)).collect();
        for k in ["Ctrl + O", "Ctrl + E", "Ctrl + F", "Ctrl + G", "F1", "Ctrl + ,", "Ctrl + 1 / 2 / 3"] {
            assert!(todos.contains(&k), "falta {k}");
        }
    }
}
