//! Modo Agregar: el formulario del panel derecho para agregar filas a un CSV o TSV, con calendario en las fechas.

use crate::agregar::{self, Agregada};
use crate::calendario::{self, Calendario, VistaCal, DIAS, MESES, MESES_CORTOS};
use crate::formulario::{self, Campo};
use crate::letras::{Fam, Recorte};
use crate::pincel;
use crate::rejilla::Rect;
use crate::tema::con_alfa;
use crate::tipos::Tipo;
use crate::ventana::{App, Datos, Entrada, Foco, Zona};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ZonaAgregar {
    /// Botón «+» de la barra de título.
    Boton,
    Cerrar,
    Fondo,
    Campo(usize),
    SiNo(usize),
    AbrirCalendario(usize),
    Sug(usize),
    CalFondo,
    CalAnterior,
    CalSiguiente,
    /// Clic en el nombre del mes (`false`) o en el año (`true`).
    CalTitulo(bool),
    CalDia(u32),
    CalMes(u32),
    CalAnio(i32),
    CalHoy,
    Confirmar,
    Limpiar,
    Deshacer,
}

pub struct ModoAgregar {
    pub ruta: PathBuf,
    pub campos: Vec<Campo>,
    pub activo: usize,
    pub calendario: Option<Calendario>,
    /// Sugerencia marcada con ↑ ↓ (ninguna al empezar: Tab e Intro no cambian lo escrito sin elegir).
    pub sug_sel: Option<usize>,
    /// Esc ocultó las sugerencias (vuelven al escribir).
    pub sin_sug: bool,
    /// Error de la fila entera (al confirmar o deshacer).
    pub error: Option<String>,
    /// La última fila agregada y su número (para deshacer).
    pub ultima: Option<(Agregada, Option<u64>)>,
    pub scroll: f32,
    pub asegurar: bool,
    pub hoy: (i32, u32, u32),
    pub panel_antes: bool,
}

/// Nombre corto del tipo, junto al nombre del campo.
fn tipo_corto(t: Tipo) -> &'static str {
    match t {
        Tipo::Entero => "entero",
        Tipo::Decimal => "número",
        Tipo::Fecha => "fecha",
        Tipo::Booleano => "sí/no",
        Tipo::Texto | Tipo::Vacio => "texto",
    }
}

impl App {
    /// Solo los CSV y TSV permiten agregar filas.
    pub fn puede_agregar(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| matches!(d.datos, Datos::Memoria(_) | Datos::Partes(_)))
    }

    pub fn alternar_agregar(&mut self) {
        if self.agregar.is_some() {
            self.cerrar_agregar();
            return;
        }
        if !self.puede_agregar() {
            self.avisar("Solo los CSV y TSV permiten agregar filas".into());
            return;
        }
        let ahora = calendario::ahora();
        let hoy = ahora.fecha;
        let Some(campos) = self.campos_de_la_tabla(ahora) else {
            self.avisar("La tabla no tiene columnas".into());
            return;
        };
        let Some(ruta) = self.doc.as_ref().map(|d| d.ruta.clone()) else { return };
        self.agregar = Some(ModoAgregar {
            ruta,
            campos,
            activo: 0,
            calendario: None,
            sug_sel: None,
            sin_sug: false,
            error: None,
            ultima: None,
            scroll: 0.0,
            asegurar: true,
            hoy,
            panel_antes: self.panel_abierto,
        });
        self.panel_abierto = true;
        self.enfocar_campo(0);
        self.repintar();
    }

    pub fn cerrar_agregar(&mut self) {
        if let Some(m) = self.agregar.take() {
            self.panel_abierto = m.panel_antes;
        }
        if self.foco == Foco::Agregar {
            self.foco = Foco::Tabla;
            self.entrada = Entrada::default();
        }
        self.repintar();
    }

    /// El modo se cierra si la tabla a la vista ya no es la del formulario (otra pestaña, otro archivo) o cambió
    /// de columnas.
    pub fn revisar_agregar(&mut self) {
        let Some(m) = self.agregar.as_ref() else { return };
        let sigue = self.puede_agregar() && self.doc.as_ref().is_some_and(|d| d.ruta == m.ruta && d.datos.r().columnas() == m.campos.len());
        if !sigue {
            self.cerrar_agregar();
            return;
        }
        // Se abrió antes de que el archivo (por partes) tuviera tipos: cuando llegan, el formulario se rearma si
        // todavía no se escribió nada.
        let sin_tipos = m.campos.iter().all(|c| c.tipo == Tipo::Vacio);
        let sin_escribir = m.campos.iter().all(|c| c.valor.is_empty()) && self.entrada.texto.is_empty();
        let ya_hay = self.doc.as_ref().is_some_and(|d| (0..m.campos.len()).any(|c| d.tipos.tipo(c) != Tipo::Vacio));
        if sin_tipos && sin_escribir && ya_hay {
            if let Some(campos) = self.campos_de_la_tabla(calendario::ahora()) {
                let activo = self.agregar.as_ref().map(|m| m.activo).unwrap_or(0);
                if let Some(m) = self.agregar.as_mut() {
                    m.campos = campos;
                    m.activo = usize::MAX;
                }
                self.enfocar_campo(activo);
            }
        }
    }

    /// Un campo por columna de la tabla a la vista (`None` si no tiene columnas).
    fn campos_de_la_tabla(&mut self, ahora: formulario::Ahora) -> Option<Vec<Campo>> {
        let d = self.doc.as_mut()?;
        let n = d.datos.r().columnas();
        if n == 0 {
            return None;
        }
        let encabezados: Vec<String> = (0..n).map(|c| d.datos.r().encabezado(c).to_string()).collect();
        let filas = d.datos.filas().min(crate::tipos::TiposColumna::MUESTRA);
        // Un archivo por partes recién abierto puede no tener los tipos: se detectan con lo ya indexado.
        let sin_tipos = (0..n).all(|c| d.tipos.tipo(c) == Tipo::Vacio);
        let tipos = if sin_tipos && filas > 0 { crate::tipos::TiposColumna::calcular(d.datos.f()) } else { d.tipos.clone() };
        let fuente = d.datos.f();
        Some(formulario::campos(&encabezados, &tipos, &mut |c| (0..filas).map(|i| fuente.celda(i, c).into_owned()).collect(), ahora))
    }

    /// Lo escrito en la entrada pasa al campo activo (los sí/no no se escriben).
    pub fn guardar_entrada_agregar(&mut self) {
        if self.foco != Foco::Agregar {
            return;
        }
        let texto = self.entrada.texto.clone();
        if let Some(m) = self.agregar.as_mut() {
            if let Some(c) = m.campos.get_mut(m.activo) {
                if c.tipo != Tipo::Booleano {
                    c.valor = texto;
                }
            }
            m.sug_sel = None;
            m.sin_sug = false;
            m.error = None;
        }
    }

    pub fn enfocar_campo(&mut self, i: usize) {
        self.guardar_entrada_agregar();
        let Some(m) = self.agregar.as_mut() else { return };
        let i = i.min(m.campos.len().saturating_sub(1));
        if m.activo != i {
            m.calendario = None;
        }
        m.activo = i;
        m.sug_sel = None;
        m.sin_sug = false;
        m.asegurar = true;
        let valor = m.campos[i].valor.clone();
        self.entrada = Entrada::con(&valor, true);
        self.foco = Foco::Agregar;
    }

    fn campo_activo(&self) -> Option<&Campo> {
        self.agregar.as_ref().and_then(|m| m.campos.get(m.activo))
    }

    /// Sugerencias del campo activo (vacías si el calendario está abierto o se ocultaron).
    pub fn sugerencias_agregar(&self) -> Vec<String> {
        let Some(m) = self.agregar.as_ref() else { return vec![] };
        if self.foco != Foco::Agregar || m.calendario.is_some() || m.sin_sug {
            return vec![];
        }
        let Some(c) = m.campos.get(m.activo) else { return vec![] };
        let mut c = c.clone();
        c.valor = self.entrada.texto.clone();
        formulario::sugerencias(&c).into_iter().map(String::from).collect()
    }

    fn aceptar_sug_agregar(&mut self, i: usize) {
        let s = self.sugerencias_agregar();
        if let Some(v) = s.get(i.min(s.len().saturating_sub(1))) {
            self.entrada = Entrada::con(v, false);
            self.guardar_entrada_agregar();
            if let Some(m) = self.agregar.as_mut() {
                m.sin_sug = true;
            }
        }
        self.repintar();
    }

    fn alternar_si_no(&mut self, i: usize) {
        if let Some(c) = self.agregar.as_mut().and_then(|m| m.campos.get_mut(i)) {
            c.valor = formulario::siguiente_si_no(c);
        }
        self.repintar();
    }

    fn abrir_calendario(&mut self, i: usize) {
        self.enfocar_campo(i);
        let Some(m) = self.agregar.as_mut() else { return };
        m.hoy = calendario::hoy();
        let c = &m.campos[i];
        let elegido = c.fecha.leer(&c.valor).unwrap_or(m.hoy);
        m.calendario = Some(Calendario::nuevo(elegido, m.hoy));
        self.repintar();
    }

    fn elegir_fecha(&mut self, f: (i32, u32, u32)) {
        let Some(m) = self.agregar.as_mut() else { return };
        let c = &mut m.campos[m.activo];
        c.valor = formulario::con_fecha(c, f);
        let v = c.valor.clone();
        m.calendario = None;
        self.entrada = Entrada::con(&v, true);
        self.repintar();
    }

    /// Teclas del formulario; `false` deja que la entrada de texto común las atienda.
    pub fn tecla_agregar(&mut self, vk: u16, ctrl: bool, mayus: bool) -> bool {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let Some(m) = self.agregar.as_ref() else { return false };
        let (activo, n) = (m.activo, m.campos.len());
        let calendario = m.calendario.is_some();
        if vk == VK_ESCAPE {
            if let Some(m) = self.agregar.as_mut() {
                if m.calendario.take().is_some() {
                    self.repintar();
                    return true;
                }
            }
            if !self.sugerencias_agregar().is_empty() {
                if let Some(m) = self.agregar.as_mut() {
                    m.sin_sug = true;
                }
                self.repintar();
                return true;
            }
            self.cerrar_agregar();
            return true;
        }
        if vk == VK_RETURN && ctrl {
            self.confirmar_agregar();
            return true;
        }
        if matches!(vk, VK_DELETE | VK_BACK) && self.campo_activo().is_some_and(|c| c.tipo == Tipo::Booleano) {
            if let Some(c) = self.agregar.as_mut().and_then(|m| m.campos.get_mut(m.activo)) {
                c.valor.clear();
            }
            self.repintar();
            return true;
        }
        if calendario {
            // Tab cierra el calendario y sigue al campo siguiente.
            if vk != VK_TAB {
                return false;
            }
            if let Some(m) = self.agregar.as_mut() {
                m.calendario = None;
            }
        }
        let sug = self.sugerencias_agregar();
        if !sug.is_empty() {
            let k = sug.len();
            let sel = self.agregar.as_ref().and_then(|m| m.sug_sel);
            match (vk, sel) {
                (VK_DOWN | VK_UP, _) => {
                    if let Some(m) = self.agregar.as_mut() {
                        m.sug_sel = Some(match (vk, sel) {
                            (VK_DOWN, None) => 0,
                            (_, None) => k - 1,
                            (VK_DOWN, Some(s)) => (s + 1) % k,
                            (_, Some(s)) => (s + k - 1) % k,
                        });
                    }
                    self.repintar();
                    return true;
                }
                (VK_TAB | VK_RETURN, Some(s)) if !mayus => {
                    self.aceptar_sug_agregar(s);
                    return true;
                }
                _ => {}
            }
        }
        match vk {
            VK_TAB | VK_UP | VK_DOWN => {
                let atras = (vk == VK_TAB && mayus) || vk == VK_UP;
                let i = if atras { activo.saturating_sub(1) } else { (activo + 1).min(n - 1) };
                self.enfocar_campo(i);
                self.repintar();
                true
            }
            VK_RETURN => {
                // Intro pasa al siguiente campo; en el último, confirma.
                if activo + 1 < n {
                    self.enfocar_campo(activo + 1);
                    self.repintar();
                } else {
                    self.confirmar_agregar();
                }
                true
            }
            _ => false,
        }
    }

    /// Un carácter escrito en el formulario: en los sí/no, Espacio cambia el valor y lo demás se ignora.
    pub fn caracter_agregar(&mut self, ch: char) -> bool {
        if self.foco != Foco::Agregar {
            return false;
        }
        match self.campo_activo().map(|c| c.tipo) {
            Some(Tipo::Booleano) => {
                if ch == ' ' {
                    let i = self.agregar.as_ref().map(|m| m.activo).unwrap_or(0);
                    self.alternar_si_no(i);
                }
                true
            }
            _ => false,
        }
    }

    pub fn confirmar_agregar(&mut self) {
        self.guardar_entrada_agregar();
        let Some(m) = self.agregar.as_ref() else { return };
        let valores = match formulario::valores_para_agregar(&m.campos) {
            Ok(v) => v,
            Err((i, _)) => {
                let nombre = m.campos[i].nombre.clone();
                self.enfocar_campo(i);
                if let Some(m) = self.agregar.as_mut() {
                    m.error = Some(format!("Corrige «{nombre}» para confirmar"));
                }
                self.repintar();
                return;
            }
        };
        // Lo editado en la tabla se guarda antes (si no, la fila nueva quedaría en un archivo que luego se reescribe).
        if self.doc.as_ref().is_some_and(|d| d.ediciones.pendientes()) {
            if let Some(msg) = self.guardar() {
                self.error_agregar(msg);
                return;
            }
        }
        let Some(d) = self.doc.as_ref() else { return };
        let Some(dialecto) = d.datos.dialecto() else { return };
        let ruta = d.ruta.clone();
        let numero = d.datos.r().filas().map(|n| n + 1);
        match agregar::agregar_fila(&ruta, &valores, &dialecto) {
            Err(e) => self.error_agregar(format!("No se pudo agregar la fila: {e}")),
            Ok(a) => {
                // Por partes: se indexa solo lo agregado (sin recorrer el archivo entero de nuevo).
                let extendido = match self.doc.as_mut().map(|d| &mut d.datos) {
                    Some(Datos::Partes(p)) => p.extender(),
                    _ => false,
                };
                if extendido {
                    if let Some(d) = self.doc.as_mut() {
                        d.fecha = crate::guardar::fecha(&d.ruta);
                        d.tam = std::fs::metadata(&d.ruta).map(|m| m.len()).unwrap_or(d.tam);
                        d.refrescar_trabajo();
                    }
                    self.ejecutar_consulta();
                } else {
                    self.releer_igual();
                }
                // Con orden, filtro o búsqueda la fila puede estar en otro lugar u oculta: solo se avisa.
                let a_la_vista = self.doc.as_ref().is_some_and(|d| d.consulta.vacia());
                if let Some(n) = numero {
                    self.resaltar = Some((n - 1, std::time::Instant::now()));
                }
                match numero {
                    Some(n) if a_la_vista => self.ir_a(&n.to_string()),
                    Some(n) => self.avisar(format!("Fila {n} agregada al final del archivo")),
                    None => self.avisar("Fila agregada al final del archivo".into()),
                }
                if let Some(m) = self.agregar.as_mut() {
                    let ahora = calendario::ahora();
                    m.hoy = ahora.fecha;
                    for c in m.campos.iter_mut() {
                        c.valor = formulario::inicial(c, ahora);
                    }
                    m.ultima = Some((a, numero));
                    m.error = None;
                    m.calendario = None;
                    m.activo = usize::MAX;
                }
                self.enfocar_campo(0);
                if let Some(m) = self.agregar.as_mut() {
                    m.scroll = 0.0;
                }
                self.repintar();
            }
        }
    }

    fn error_agregar(&mut self, msg: String) {
        if let Some(m) = self.agregar.as_mut() {
            m.error = Some(msg);
        }
        self.repintar();
    }

    pub fn deshacer_agregada(&mut self) {
        // Lo editado en la tabla se guarda antes; si eso reescribió el archivo, deshacer se rechaza (cambió).
        if self.doc.as_ref().is_some_and(|d| d.ediciones.pendientes()) {
            if let Some(msg) = self.guardar() {
                self.error_agregar(msg);
                return;
            }
        }
        let Some(m) = self.agregar.as_mut() else { return };
        let Some((a, n)) = m.ultima.take() else { return };
        let ruta = m.ruta.clone();
        match agregar::deshacer(&ruta, &a) {
            Ok(()) => {
                self.releer_igual();
                self.avisar(match n {
                    Some(n) => format!("Se quitó la fila {n}"),
                    None => "Se quitó la última fila agregada".into(),
                });
            }
            Err(e) => self.error_agregar(format!("No se pudo deshacer: {e}")),
        }
        self.repintar();
    }

    pub fn clic_agregar(&mut self, z: ZonaAgregar) {
        // Un clic fuera del calendario lo cierra.
        let en_calendario = matches!(
            z,
            ZonaAgregar::CalFondo | ZonaAgregar::CalAnterior | ZonaAgregar::CalSiguiente | ZonaAgregar::CalTitulo(_) | ZonaAgregar::CalDia(_) | ZonaAgregar::CalMes(_) | ZonaAgregar::CalAnio(_) | ZonaAgregar::CalHoy | ZonaAgregar::AbrirCalendario(_)
        );
        if !en_calendario {
            if let Some(m) = self.agregar.as_mut() {
                m.calendario = None;
            }
        }
        match z {
            ZonaAgregar::Boton | ZonaAgregar::Cerrar => self.alternar_agregar(),
            ZonaAgregar::Fondo | ZonaAgregar::CalFondo => {}
            ZonaAgregar::Campo(i) => self.enfocar_campo(i),
            ZonaAgregar::SiNo(i) => {
                self.enfocar_campo(i);
                self.alternar_si_no(i);
            }
            ZonaAgregar::AbrirCalendario(i) => {
                let abierto = self.agregar.as_ref().is_some_and(|m| m.calendario.is_some() && m.activo == i);
                if abierto {
                    if let Some(m) = self.agregar.as_mut() {
                        m.calendario = None;
                    }
                } else {
                    self.abrir_calendario(i);
                }
            }
            ZonaAgregar::Sug(i) => self.aceptar_sug_agregar(i),
            ZonaAgregar::Confirmar => self.confirmar_agregar(),
            ZonaAgregar::Limpiar => {
                if let Some(m) = self.agregar.as_mut() {
                    let ahora = calendario::ahora();
                    m.hoy = ahora.fecha;
                    for c in m.campos.iter_mut() {
                        c.valor = formulario::inicial(c, ahora);
                    }
                    m.error = None;
                    m.activo = usize::MAX;
                }
                self.enfocar_campo(0);
            }
            ZonaAgregar::Deshacer => self.deshacer_agregada(),
            ZonaAgregar::CalHoy => {
                let hoy = self.agregar.as_ref().map(|m| m.hoy);
                if let Some(h) = hoy {
                    self.elegir_fecha(h);
                }
            }
            ZonaAgregar::CalDia(d) => {
                let am = self.agregar.as_ref().and_then(|m| m.calendario.as_ref()).map(|c| (c.anio, c.mes));
                if let Some((a, mes)) = am {
                    self.elegir_fecha((a, mes, d));
                }
            }
            ZonaAgregar::CalAnterior | ZonaAgregar::CalSiguiente | ZonaAgregar::CalTitulo(_) | ZonaAgregar::CalMes(_) | ZonaAgregar::CalAnio(_) => {
                if let Some(c) = self.agregar.as_mut().and_then(|m| m.calendario.as_mut()) {
                    match z {
                        ZonaAgregar::CalAnterior => c.anterior(),
                        ZonaAgregar::CalSiguiente => c.siguiente(),
                        ZonaAgregar::CalTitulo(anio) => c.vista = if anio { VistaCal::Anios } else { VistaCal::Meses },
                        ZonaAgregar::CalMes(mes) => c.elegir_mes(mes),
                        ZonaAgregar::CalAnio(a) => c.elegir_anio(a),
                        _ => {}
                    }
                }
            }
        }
        self.repintar();
    }

    pub fn rueda_agregar(&mut self, d: f32) {
        let e = self.e;
        if let Some(m) = self.agregar.as_mut() {
            m.scroll = (m.scroll - d * 60.0 * e).max(0.0);
        }
        self.repintar();
    }

    /// El formulario en el panel derecho.
    pub fn pintar_agregar(&mut self, r: Rect) {
        let e = self.e;
        let t = self.tema.clone();
        let sobre = self.sobre;
        let foco = self.foco;
        let entrada = self.entrada.clone();
        let parpadeo = self.parpadeo;
        let sugerencias = self.sugerencias_agregar();
        let archivo = self.doc.as_ref().map(|d| d.nombre()).unwrap_or_default();
        let Some(m) = self.agregar.as_mut() else { return };
        let pad = 16.0 * e;
        let cab_h = 64.0 * e;
        let pie_h = 92.0 * e;
        let cuerpo = Rect { x: r.x, y: r.y + cab_h, w: r.w, h: (r.h - cab_h - pie_h).max(0.0) };
        let caja_h = (30.0 * e).round();
        let ancho = r.w - 2.0 * pad;
        // Alto de cada campo (con la línea del error si la tiene).
        let errores: Vec<Option<&'static str>> = m
            .campos
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut c = c.clone();
                if i == m.activo && foco == Foco::Agregar && c.tipo != Tipo::Booleano {
                    c.valor = entrada.texto.clone();
                }
                formulario::validar(&c).err()
            })
            .collect();
        let altos: Vec<f32> = errores.iter().map(|er| (if er.is_some() { 82.0 } else { 66.0 }) * e).collect();
        let total: f32 = altos.iter().sum::<f32>() + 12.0 * e;
        m.scroll = m.scroll.clamp(0.0, (total - cuerpo.h).max(0.0));
        if m.asegurar && m.activo < altos.len() {
            let arriba: f32 = altos[..m.activo].iter().sum::<f32>() + 12.0 * e;
            let abajo = arriba + altos[m.activo];
            if arriba < m.scroll {
                m.scroll = arriba - 8.0 * e;
            } else if abajo > m.scroll + cuerpo.h {
                m.scroll = abajo - cuerpo.h + 8.0 * e;
            }
            m.scroll = m.scroll.clamp(0.0, (total - cuerpo.h).max(0.0));
            m.asegurar = false;
        }
        let (campos, activo, scroll, calendario, error, ultima) = (m.campos.clone(), m.activo, m.scroll, m.calendario.clone(), m.error.clone(), m.ultima.as_ref().map(|u| u.1));
        let sug_sel = m.sug_sel;
        let mut pi = self.pincel();
        pi.rect(r.x, r.y, r.w, r.h, 0.0, t.panel);
        pi.rect(r.x, r.y, 1.0, r.h, 0.0, t.borde);
        pi.zona(r.x, r.y, r.w, r.h, Zona::Agregar(ZonaAgregar::Fondo));
        let rec = Recorte::de(cuerpo.x, cuerpo.y, cuerpo.w, cuerpo.h);
        let tam = (12.5 * e).round();
        let mut y = cuerpo.y + 12.0 * e - scroll;
        let mut caja_activa = None;
        for (i, c) in campos.iter().enumerate() {
            let x = r.x + pad;
            if y + altos[i] > cuerpo.y && y < cuerpo.y + cuerpo.h {
                let w_nombre = pi.texto(&c.nombre, x, y, 20.0 * e, tam, 600, Fam::Sans, t.texto, ancho * 0.7, rec);
                pi.texto(tipo_corto(c.tipo), x + w_nombre + 8.0 * e, y, 20.0 * e, (11.0 * e).round(), 400, Fam::Sans, t.tenue, 0.0, rec);
                let by = y + 22.0 * e;
                let es_activo = i == activo && foco == Foco::Agregar;
                if c.tipo == Tipo::Booleano {
                    // Interruptor.
                    let (sw, sh) = (38.0 * e, 20.0 * e);
                    let sy = by + (caja_h - sh) / 2.0;
                    let si = c.valor == c.si_no.0;
                    let vacio = c.valor.is_empty();
                    pi.rect(x, sy, sw, sh, sh / 2.0, if si { t.acento } else { t.sup3 });
                    if es_activo {
                        pi.borde(x - 2.0 * e, sy - 2.0 * e, sw + 4.0 * e, sh + 4.0 * e, sh / 2.0 + 2.0 * e, 1.5 * e, con_alfa(t.acento, 150));
                    }
                    // Vacío: la perilla al medio y apagada.
                    let cx = if vacio { x + sw / 2.0 } else if si { x + sw - sh / 2.0 } else { x + sh / 2.0 };
                    pincel::circulo(pi.p, cx, sy + sh / 2.0, sh / 2.0 - 3.0 * e, if vacio { t.tenue } else { [255, 255, 255, 255] });
                    let (txt, color) = if vacio { ("vacío", t.tenue) } else { (c.valor.as_str(), t.texto) };
                    let wt = pi.texto(txt, x + sw + 10.0 * e, by, caja_h, tam, 400, Fam::Sans, color, 0.0, rec);
                    if es_activo {
                        let ayuda = if vacio { "Espacio cambia" } else { "Espacio cambia · Supr vacía" };
                        pi.texto(ayuda, x + sw + 22.0 * e + wt, by, caja_h, (11.0 * e).round(), 400, Fam::Sans, t.tenue, 0.0, rec);
                    }
                    pi.zona(x, by, ancho, caja_h, Zona::Agregar(ZonaAgregar::SiNo(i)));
                } else {
                    let fecha = c.tipo == Tipo::Fecha;
                    let ancho_campo = if fecha { ancho - 36.0 * e } else { ancho };
                    let (txt, cur, todo) = if es_activo { (entrada.texto.clone(), Some(entrada.cursor), entrada.todo) } else { (c.valor.clone(), None, false) };
                    let vacio = if c.opciones.is_empty() { "" } else { "Escribe o elige" };
                    pi.campo(x, by, ancho_campo, caja_h, &txt, cur, todo, vacio, Zona::Agregar(ZonaAgregar::Campo(i)), parpadeo, errores[i].is_some());
                    if fecha {
                        let bx = x + ancho - 30.0 * e;
                        let abierto = calendario.is_some() && i == activo;
                        pi.boton("fecha", bx, by, 30.0 * e, caja_h, Zona::Agregar(ZonaAgregar::AbrirCalendario(i)), sobre == Some(Zona::Agregar(ZonaAgregar::AbrirCalendario(i))), abierto, if abierto { t.acento } else { t.suave });
                    }
                    if es_activo {
                        caja_activa = Some((x, by, by + caja_h, ancho_campo));
                    }
                }
                if let Some(er) = errores[i] {
                    pi.texto(er, x, by + caja_h + 2.0 * e, 16.0 * e, (11.0 * e).round(), 400, Fam::Sans, t.negativo, ancho, rec);
                }
            }
            y += altos[i];
        }
        // Encabezado (encima de lo que se desplaza).
        pi.rect(r.x + 1.0, r.y, r.w - 1.0, cab_h, 0.0, t.panel);
        let ty = r.y + 12.0 * e;
        let tam_ic = (16.0 * e).round();
        let todo_r = Recorte::de(r.x, r.y, r.w, r.h);
        pi.icono("mas", r.x + pad, ty + (24.0 * e - tam_ic) / 2.0, tam_ic, t.acento);
        pi.texto("Agregar fila", r.x + pad + 24.0 * e, ty, 24.0 * e, (13.0 * e).round(), 600, Fam::Sans, t.texto, 0.0, todo_r);
        let cb = 26.0 * e;
        pi.boton("cerrar", r.x + r.w - pad - cb + 6.0 * e, ty - e, cb, cb, Zona::Agregar(ZonaAgregar::Cerrar), sobre == Some(Zona::Agregar(ZonaAgregar::Cerrar)), false, t.tenue);
        pi.texto(&format!("{archivo} · se agrega al final"), r.x + pad, ty + 26.0 * e, 16.0 * e, (11.0 * e).round(), 400, Fam::Sans, t.tenue, ancho, todo_r);
        pi.rect(r.x + pad, r.y + cab_h - 1.0, ancho, 1.0, 0.0, t.linea);
        // Pie con los botones.
        let py = r.y + r.h - pie_h;
        pi.rect(r.x + 1.0, py, r.w - 1.0, pie_h, 0.0, t.panel);
        pi.rect(r.x + pad, py, ancho, 1.0, 0.0, t.linea);
        let bh = 34.0 * e;
        let by = py + 12.0 * e;
        let bw = (ancho * 0.62).round();
        let s_conf = sobre == Some(Zona::Agregar(ZonaAgregar::Confirmar));
        pi.rect(r.x + pad, by, bw, bh, 7.0 * e, if s_conf { t.acento } else { con_alfa(t.acento, 225) });
        let w_c = pi.texto("Confirmar", r.x + pad + 14.0 * e, by, bh, (13.0 * e).round(), 600, Fam::Sans, t.fondo, 0.0, todo_r);
        pi.texto("Ctrl + Intro", r.x + pad + 24.0 * e + w_c, by, bh, (10.5 * e).round(), 400, Fam::Sans, con_alfa(t.fondo, 190), bw - w_c - 30.0 * e, todo_r);
        pi.zona(r.x + pad, by, bw, bh, Zona::Agregar(ZonaAgregar::Confirmar));
        let lx = r.x + pad + bw + 8.0 * e;
        let lw = ancho - bw - 8.0 * e;
        let s_limp = sobre == Some(Zona::Agregar(ZonaAgregar::Limpiar));
        if s_limp {
            pi.rect(lx, by, lw, bh, 7.0 * e, t.hover);
        }
        pi.borde(lx, by, lw, bh, 7.0 * e, e, t.borde);
        let wl = pi.ancho("Limpiar", tam, 400, Fam::Sans);
        pi.texto("Limpiar", lx + (lw - wl) / 2.0, by, bh, tam, 400, Fam::Sans, t.suave, 0.0, todo_r);
        pi.zona(lx, by, lw, bh, Zona::Agregar(ZonaAgregar::Limpiar));
        let my = by + bh + 8.0 * e;
        let chico = (11.5 * e).round();
        if let Some(er) = &error {
            pi.texto(er, r.x + pad, my, 22.0 * e, chico, 400, Fam::Sans, t.negativo, ancho, todo_r);
        } else if let Some(n) = ultima {
            let msg = match n {
                Some(n) => format!("Agregada: fila {n} ·"),
                None => "Fila agregada ·".to_string(),
            };
            let w1 = pi.texto(&msg, r.x + pad, my, 22.0 * e, chico, 400, Fam::Sans, t.suave, 0.0, todo_r);
            let s_d = sobre == Some(Zona::Agregar(ZonaAgregar::Deshacer));
            let w2 = pi.texto("Deshacer", r.x + pad + w1 + 5.0 * e, my, 22.0 * e, chico, 600, Fam::Sans, if s_d { t.texto } else { t.acento }, 0.0, todo_r);
            pi.zona(r.x + pad + w1, my, w2 + 10.0 * e, 22.0 * e, Zona::Agregar(ZonaAgregar::Deshacer));
        } else {
            pi.texto("Tab pasa de campo · Esc sale", r.x + pad, my, 22.0 * e, chico, 400, Fam::Sans, t.tenue, ancho, todo_r);
        }
        // Sugerencias bajo el campo activo.
        if let (Some((x, _, yb, w)), false) = (caja_activa, sugerencias.is_empty()) {
            let fila = 26.0 * e;
            let h = fila * sugerencias.len() as f32 + 8.0 * e;
            let y0 = yb + 4.0 * e;
            pi.rect(x, y0, w, h, 7.0 * e, t.sup2);
            pi.borde(x, y0, w, h, 7.0 * e, e, t.borde);
            pi.zona(x, y0, w, h, Zona::Agregar(ZonaAgregar::Fondo));
            for (k, s) in sugerencias.iter().enumerate() {
                let fy = y0 + 4.0 * e + k as f32 * fila;
                let marcada = sug_sel == Some(k);
                if marcada || sobre == Some(Zona::Agregar(ZonaAgregar::Sug(k))) {
                    pi.rect(x + 4.0 * e, fy, w - 8.0 * e, fila, 5.0 * e, if marcada { t.acento_suave } else { t.hover });
                }
                pi.texto(s, x + 12.0 * e, fy, fila, tam, 400, Fam::Sans, t.texto, w - 60.0 * e, todo_r);
                if marcada {
                    pi.texto_der("Intro", x + w - 12.0 * e, fy, fila, (10.5 * e).round(), 400, Fam::Sans, t.tenue, 0.0, todo_r);
                }
                pi.zona(x, fy, w, fila, Zona::Agregar(ZonaAgregar::Sug(k)));
            }
        }
        // Calendario bajo el campo fecha activo.
        if let (Some(cal), Some((x, ya, yb, _))) = (calendario, caja_activa) {
            // Abajo del campo si cabe antes del pie; si no, arriba.
            let h = alto_calendario(&cal, e);
            let y = if yb + 4.0 * e + h <= py || ya - 4.0 * e - h < r.y { yb + 4.0 * e } else { ya - 4.0 * e - h };
            pintar_calendario(&mut pi, &cal, x, y, ancho, sobre, todo_r);
        }
    }
}

fn alto_calendario(cal: &Calendario, e: f32) -> f32 {
    let cuerpo = match cal.vista {
        VistaCal::Dias => calendario::semanas(cal.anio, cal.mes).len() as f32 * 32.0 * e + 24.0 * e,
        VistaCal::Meses | VistaCal::Anios => 4.0 * 40.0 * e,
    };
    40.0 * e + cuerpo + 44.0 * e
}

#[allow(clippy::too_many_arguments)]
fn pintar_calendario(pi: &mut crate::pintar::Pincel<'_>, cal: &Calendario, x: f32, y: f32, w: f32, sobre: Option<Zona>, rec: Recorte) {
    let e = pi.e;
    let t = pi.t.clone();
    let tam = (12.5 * e).round();
    let chico = (11.0 * e).round();
    let cab = 40.0 * e;
    let pad = 8.0 * e;
    let h = alto_calendario(cal, e);
    pi.rect(x - 1.0, y + 2.0 * e, w + 2.0, h, 9.0 * e, con_alfa([0, 0, 0, 255], if t.oscuro { 110 } else { 40 }));
    pi.rect(x, y, w, h, 8.0 * e, t.sup2);
    pi.borde(x, y, w, h, 8.0 * e, e, t.borde);
    pi.zona(x, y, w, h, Zona::Agregar(ZonaAgregar::CalFondo));
    let za = |z: ZonaAgregar| Zona::Agregar(z);
    // Cabecera: ‹ mes año ›
    let bb = 28.0 * e;
    pi.boton("chevron-izq", x + pad, y + 6.0 * e, bb, bb, za(ZonaAgregar::CalAnterior), sobre == Some(za(ZonaAgregar::CalAnterior)), false, t.suave);
    pi.boton("chevron-der", x + w - pad - bb, y + 6.0 * e, bb, bb, za(ZonaAgregar::CalSiguiente), sobre == Some(za(ZonaAgregar::CalSiguiente)), false, t.suave);
    let titulo_mes = MESES[(cal.mes - 1) as usize];
    let titulo_anio = match cal.vista {
        VistaCal::Anios => {
            let a0 = cal.primer_anio_de_rejilla();
            format!("{a0} – {}", a0 + 11)
        }
        _ => cal.anio.to_string(),
    };
    let wm = if cal.vista == VistaCal::Dias { pi.ancho(titulo_mes, tam, 600, Fam::Sans) } else { 0.0 };
    let wa = pi.ancho(&titulo_anio, tam, 600, Fam::Sans);
    let sep = if cal.vista == VistaCal::Dias { 14.0 * e } else { 0.0 };
    let mut tx = x + (w - wm - wa - sep) / 2.0;
    let th = 26.0 * e;
    let tyy = y + 7.0 * e;
    if cal.vista == VistaCal::Dias {
        let z = za(ZonaAgregar::CalTitulo(false));
        if sobre == Some(z) {
            pi.rect(tx - 6.0 * e, tyy, wm + 12.0 * e, th, 5.0 * e, t.hover);
        }
        pi.texto(titulo_mes, tx, tyy, th, tam, 600, Fam::Sans, t.texto, 0.0, rec);
        pi.zona(tx - 6.0 * e, tyy, wm + 12.0 * e, th, z);
        tx += wm + sep;
    }
    let z = za(ZonaAgregar::CalTitulo(true));
    if cal.vista != VistaCal::Anios && sobre == Some(z) {
        pi.rect(tx - 6.0 * e, tyy, wa + 12.0 * e, th, 5.0 * e, t.hover);
    }
    pi.texto(&titulo_anio, tx, tyy, th, tam, 600, Fam::Sans, t.texto, 0.0, rec);
    if cal.vista != VistaCal::Anios {
        pi.zona(tx - 6.0 * e, tyy, wa + 12.0 * e, th, z);
    }
    let cy = y + cab;
    let iw = w - 2.0 * pad;
    match cal.vista {
        VistaCal::Dias => {
            let cw = iw / 7.0;
            for (i, d) in DIAS.iter().enumerate() {
                let dw = pi.ancho(d, chico, 400, Fam::Sans);
                pi.texto(d, x + pad + i as f32 * cw + (cw - dw) / 2.0, cy, 20.0 * e, chico, 400, Fam::Sans, t.tenue, 0.0, rec);
            }
            for (s, semana) in calendario::semanas(cal.anio, cal.mes).iter().enumerate() {
                for (i, dia) in semana.iter().enumerate() {
                    let Some(d) = *dia else { continue };
                    let fx = x + pad + i as f32 * cw;
                    let fy = cy + 24.0 * e + s as f32 * 32.0 * e;
                    let cxm = fx + cw / 2.0;
                    let cym = fy + 15.0 * e;
                    let radio = 13.0 * e;
                    let elegido = (cal.anio, cal.mes, d) == cal.elegido;
                    let es_hoy = (cal.anio, cal.mes, d) == cal.hoy;
                    let z = za(ZonaAgregar::CalDia(d));
                    if elegido {
                        pincel::circulo(pi.p, cxm, cym, radio, t.acento);
                    } else if sobre == Some(z) {
                        pincel::circulo(pi.p, cxm, cym, radio, t.hover);
                    }
                    if es_hoy && !elegido {
                        pi.borde(cxm - radio, cym - radio, 2.0 * radio, 2.0 * radio, radio, 1.5 * e, t.acento);
                    }
                    let txt = d.to_string();
                    let dw = pi.ancho(&txt, tam, if elegido { 600 } else { 400 }, Fam::Sans);
                    let color = if elegido { t.fondo } else if i >= 5 { t.suave } else { t.texto };
                    pi.texto(&txt, cxm - dw / 2.0, cym - 12.0 * e, 24.0 * e, tam, if elegido { 600 } else { 400 }, Fam::Sans, color, 0.0, rec);
                    pi.zona(fx, fy, cw, 30.0 * e, z);
                }
            }
        }
        VistaCal::Meses | VistaCal::Anios => {
            let cw = iw / 3.0;
            let a0 = cal.primer_anio_de_rejilla();
            for k in 0..12 {
                let fx = x + pad + (k % 3) as f32 * cw;
                let fy = cy + (k / 3) as f32 * 40.0 * e;
                let (txt, z, marcado, actual) = if cal.vista == VistaCal::Meses {
                    let m = k as u32 + 1;
                    (MESES_CORTOS[k].to_string(), za(ZonaAgregar::CalMes(m)), (cal.anio, m) == (cal.elegido.0, cal.elegido.1), (cal.anio, m) == (cal.hoy.0, cal.hoy.1))
                } else {
                    let a = a0 + k as i32;
                    (a.to_string(), za(ZonaAgregar::CalAnio(a)), a == cal.elegido.0, a == cal.hoy.0)
                };
                let (bx, by, bw, bh) = (fx + 4.0 * e, fy + 4.0 * e, cw - 8.0 * e, 32.0 * e);
                if marcado {
                    pi.rect(bx, by, bw, bh, 6.0 * e, t.acento);
                } else if sobre == Some(z) {
                    pi.rect(bx, by, bw, bh, 6.0 * e, t.hover);
                }
                if actual && !marcado {
                    pi.borde(bx, by, bw, bh, 6.0 * e, 1.5 * e, t.acento);
                }
                let tw = pi.ancho(&txt, tam, 400, Fam::Sans);
                pi.texto(&txt, bx + (bw - tw) / 2.0, by, bh, tam, if marcado { 600 } else { 400 }, Fam::Sans, if marcado { t.fondo } else { t.texto }, 0.0, rec);
                pi.zona(bx, by, bw, bh, z);
            }
        }
    }
    // Pie: Hoy · Esc cierra
    let fy = y + h - 40.0 * e;
    pi.rect(x + pad, fy, iw, 1.0, 0.0, t.linea);
    let z = za(ZonaAgregar::CalHoy);
    let wh = pi.ancho("Hoy", tam, 600, Fam::Sans);
    if sobre == Some(z) {
        pi.rect(x + pad, fy + 6.0 * e, wh + 20.0 * e, 28.0 * e, 6.0 * e, t.hover);
    }
    pi.texto("Hoy", x + pad + 10.0 * e, fy + 6.0 * e, 28.0 * e, tam, 600, Fam::Sans, t.acento, 0.0, rec);
    pi.zona(x + pad, fy + 6.0 * e, wh + 20.0 * e, 28.0 * e, z);
    pi.texto_der("Esc cierra", x + w - pad - 6.0 * e, fy + 6.0 * e, 28.0 * e, chico, 400, Fam::Sans, t.tenue, 0.0, rec);
}
