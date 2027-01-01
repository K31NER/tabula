//! La ventana: nativa de Windows, sin barra del sistema (la de arriba es propia), pintada por software.
//! Conserva lo de Windows 11: esquinas redondeadas, sombra y acoplar a los bordes. Doble clic en la barra hace
//! un zoom «justo» (lo necesario para ver los datos), no maximiza.

use crate::ajustes::{Ajustes, Navegacion, Vista};
use crate::consulta::{Consulta, Filtro, Sentido, Visibles};
use crate::copiar::{self, Formato};
use crate::csv_memoria::CsvMemoria;
use crate::dialecto::{self, Dialecto};
use crate::estadisticas::{self, Estadisticas};
use crate::guardar::{self, Ediciones};
use crate::iconos::Iconos;
use crate::letras::{Fam, Letras};
use crate::partes::{CsvPartes, Progreso};
use crate::rejilla::{self, Geometria, Rect, Seleccion};
use crate::sistema::{self, ancho, portapapeles};
use crate::tabla::{Fuente, TablaFija};
use crate::tema::Tema;
use crate::tipos::TiposColumna;
use crate::trabajo::{Pedido, Resultado, Trabajo, WM_TRABAJO};
use crate::lector_sqlite::{self, TablaSqlite};
use crate::{excel, expresion, lector_parquet, ram};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const BARRA: f32 = 44.0;
pub const ESTADO: f32 = 28.0;
pub const BARRA_EXTRA: f32 = 34.0;
pub const PANEL: f32 = 284.0;
const T_GUARDAR: usize = 1;
const T_PARPADEO: usize = 2;
const T_AVISO: usize = 3;
/// Para pruebas automáticas: una tecla con Ctrl/Mayús sin tocar el teclado (wp = tecla, lp bit 0 = Ctrl,
/// bit 1 = Mayús).
pub const WM_PRUEBA_TECLA: u32 = WM_APP + 9;
const WM_INDICE: u32 = WM_APP + 2;
/// Seleccionar más de esto para copiar pide confirmación.
const TOPE_COPIAR: u64 = 100_000;
/// Cuánto dura el resaltado de una fila recién agregada.
pub const RESALTE: std::time::Duration = std::time::Duration::from_millis(1500);
/// Vaciar más celdas que esto de una vez se rechaza (armaría millones de cambios en la ventana).
const TOPE_VACIAR: u64 = 1_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zona {
    Titulo,
    Min,
    Max,
    Cerrar,
    Vista(Vista),
    Candado,
    Ajustes,
    BuscarIcono,
    Buscar,
    BuscarLimpiar,
    Panel,
    PanelCerrar,
    Celdas,
    Encabezado(usize),
    FiltroCol(usize),
    BordeCol(usize),
    NumFila,
    Esquina,
    BarraV,
    BarraH,
    Expresion,
    Chip(usize),
    QuitarFiltros,
    PagAnt,
    PagSig,
    EstadoDelim,
    EstadoCodif,
    Hoja(usize),
    // Panel de filtro de una columna.
    FiltroFondo,
    FiltroContiene,
    FiltroMin,
    FiltroMax,
    FiltroValor(usize),
    FiltroTodos,
    FiltroAplicar,
    FiltroQuitar,
    // Ajustes y atajos.
    Ajuste(crate::paneles::Accion),
    AjustesFondo,
    AjustesCerrar,
    AyudaFondo,
    /// Abre el explorador para buscar una tabla (pantalla de inicio y barra de título).
    AbrirArchivo,
    Reciente(usize),
    /// Una sugerencia de la barra de filtro.
    Sugerencia(usize),
    Pestana(usize),
    CerrarPestana(usize),
    /// El modo Agregar (botón de la barra y formulario).
    Agregar(crate::modo_agregar::ZonaAgregar),
    Vacio,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Foco {
    Tabla,
    Buscar,
    IrA,
    Expresion,
    Celda { fila: u64, col: usize },
    FiltroContiene,
    FiltroMin,
    FiltroMax,
    /// Un campo del formulario de agregar fila.
    Agregar,
}

/// Texto editable de una línea con su cursor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrada {
    pub texto: String,
    pub cursor: usize,
    /// Todo seleccionado (lo próximo que se escriba lo reemplaza).
    pub todo: bool,
}

impl Entrada {
    pub fn con(texto: &str, todo: bool) -> Self {
        Entrada { texto: texto.to_string(), cursor: texto.len(), todo }
    }
    pub fn insertar(&mut self, s: &str) {
        if self.todo {
            self.texto.clear();
            self.cursor = 0;
            self.todo = false;
        }
        self.texto.insert_str(self.cursor, s);
        self.cursor += s.len();
    }
    pub fn borrar_atras(&mut self) {
        if self.todo {
            *self = Entrada::default();
            return;
        }
        if let Some(c) = self.texto[..self.cursor].chars().next_back() {
            self.cursor -= c.len_utf8();
            self.texto.remove(self.cursor);
        }
    }
    pub fn borrar_adelante(&mut self) {
        if self.todo {
            *self = Entrada::default();
            return;
        }
        if self.cursor < self.texto.len() {
            self.texto.remove(self.cursor);
        }
    }
    pub fn mover(&mut self, d: i32) {
        self.todo = false;
        if d < 0 {
            if let Some(c) = self.texto[..self.cursor].chars().next_back() {
                self.cursor -= c.len_utf8();
            }
        } else if let Some(c) = self.texto[self.cursor..].chars().next() {
            self.cursor += c.len_utf8();
        }
    }
}

/// Datos abiertos.
pub enum Datos {
    Memoria(CsvMemoria),
    Partes(CsvPartes),
    Fija(TablaFija),
    /// Una tabla o vista de una base SQLite (solo lectura).
    Sqlite(TablaSqlite),
}

impl Datos {
    pub fn f(&mut self) -> &mut dyn Fuente {
        match self {
            Datos::Memoria(m) => m,
            Datos::Partes(p) => p,
            Datos::Fija(t) => t,
            Datos::Sqlite(t) => t,
        }
    }
    pub fn r(&self) -> &dyn Fuente {
        match self {
            Datos::Memoria(m) => m,
            Datos::Partes(p) => p,
            Datos::Fija(t) => t,
            Datos::Sqlite(t) => t,
        }
    }
    pub fn dialecto(&self) -> Option<Dialecto> {
        match self {
            Datos::Memoria(m) => Some(*m.dialecto()),
            Datos::Partes(p) => Some(*p.dialecto()),
            Datos::Fija(_) | Datos::Sqlite(_) => None,
        }
    }
    /// Filas que se pueden mostrar ya (en modo por partes, las indexadas).
    pub fn filas(&self) -> u64 {
        match self {
            Datos::Partes(p) => p.filas().unwrap_or_else(|| p.filas_indexadas()),
            d => d.r().filas().unwrap_or(0),
        }
    }
}

pub struct Doc {
    /// Identifica la tabla (los avisos del índice dicen de cuál son).
    pub id: u64,
    pub ruta: PathBuf,
    pub datos: Datos,
    pub tipos: TiposColumna,
    pub geo: Geometria,
    pub consulta: Consulta,
    pub visibles: Visibles,
    pub id_consulta: u64,
    pub id_perfil: u64,
    pub sel: Seleccion,
    pub ediciones: Ediciones,
    pub bloqueado: bool,
    pub fecha: Option<SystemTime>,
    pub tam: u64,
    pub perfil: Option<Vec<Estadisticas>>,
    pub trabajo: Trabajo,
    pub pagina: u64,
    pub hojas: Vec<String>,
    pub hoja: usize,
    pub error_guardar: Option<String>,
    pub indexando: Option<f32>,
    pub expresion: Entrada,
    pub error_expr: Option<expresion::ErrorExpr>,
    pub filtro: Option<crate::paneles::FiltroUi>,
    /// Copia en `recuperadas` del último guardado que falló (se actualiza esa misma mientras siga fallando).
    pub copia_fallida: Option<PathBuf>,
}

impl Doc {
    /// Le da al hilo de trabajo un lector al día (columnas y tipos actuales).
    pub fn refrescar_trabajo(&mut self) {
        if let Ok(l) = self.datos.r().otro_lector() {
            self.trabajo.pedir(Pedido::Lector(l, self.tipos.clone()));
        }
    }

    pub fn total_visibles(&self) -> u64 {
        self.visibles.total(self.datos.filas())
    }
    /// Rango de posiciones de la página actual (todo, en modo scroll).
    pub fn rango_pagina(&self, nav: Navegacion) -> std::ops::Range<u64> {
        let total = self.total_visibles();
        match nav {
            Navegacion::Scroll => 0..total,
            Navegacion::Paginas(n) => rejilla::pagina(self.pagina.min(rejilla::paginas(n, total) - 1), n, total),
        }
    }
    /// Fila de datos en la posición `p` (absoluta, dentro de las visibles).
    pub fn fila_de(&self, p: u64) -> Option<u64> {
        self.visibles.fila_en(p, self.datos.filas())
    }
    /// Valor que se muestra: el editado o el del archivo.
    pub fn valor(&mut self, fila: u64, col: usize) -> String {
        match self.ediciones.valor(fila, col) {
            Some(v) => v.to_string(),
            None => self.datos.f().celda(fila, col).into_owned(),
        }
    }
    pub fn nombre(&self) -> String {
        self.ruta.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub enum TipoMenu {
    CopiarComo,
    Encabezado(usize),
    Delimitador,
    Codificacion,
}

pub enum Orden {
    Minimizar,
    MaxRestaurar,
    Cerrar,
    Zoom,
    Menu { tipo: TipoMenu, opciones: Vec<(u32, String, bool)>, x: i32, y: i32 },
    Aviso(String),
    Dialogo,
    NuevaVentana(PathBuf),
    Titulo(String),
    Copiar { texto: String, filas: u64 },
    /// Pregunta antes de abrir un Excel o Parquet más grande que el límite (fuera del préstamo de la `App`).
    ConfirmarAbrir { ruta: PathBuf, pregunta: String, pestana: bool },
    /// Una ruta que mandó otro proceso de Tabula (modo pestañas): se abre aquí y la ventana pasa al frente.
    AbrirAqui(PathBuf),
}

pub struct App {
    pub hwnd: HWND,
    pub e: f32,
    pub w: i32,
    pub h: i32,
    pub lienzo: Pixmap,
    pub le: Letras,
    pub ic: Iconos,
    pub tema: Tema,
    pub aj: Ajustes,
    pub doc: Option<Doc>,
    pub zonas: Vec<(Rect, Zona)>,
    pub sobre: Option<Zona>,
    pub foco: Foco,
    pub entrada: Entrada,
    pub buscar_visible: bool,
    pub ajustes_abiertos: bool,
    pub atajos_abiertos: bool,
    pub panel_abierto: bool,
    pub progreso: Option<f32>,
    pub zoom_previo: Option<RECT>,
    pub aviso: Option<String>,
    pub activa: bool,
    pub parpadeo: bool,
    pub arrastre: Option<Arrastre>,
    pub pendientes: Vec<Orden>,
    pub mods: Option<(bool, bool)>,
    pub ultimo_clic: (Instant, f32, f32),
    pub scroll_ajustes: f32,
    /// Modo captura: no toca `ajustes.json`.
    pub sin_guardar: bool,
    /// Sugerencia marcada en la barra de filtro, y dónde está el campo (para dibujar la lista debajo).
    pub sug_sel: usize,
    pub caja_expresion: Option<Rect>,
    /// Pestañas que no están a la vista y el lugar de la activa en la fila (ver `pestanas.rs`).
    pub otras: Vec<Doc>,
    pub pos_pestana: usize,
    pub sig_id: u64,
    /// Mientras se abre un archivo en una pestaña nueva (para que la confirmación de archivos grandes lo sepa).
    pub abriendo_pestana: bool,
    /// El formulario para agregar filas (ver `modo_agregar.rs`).
    pub agregar: Option<crate::modo_agregar::ModoAgregar>,
    /// Fila de datos recién agregada, que se resalta un momento.
    pub resaltar: Option<(u64, Instant)>,
}

#[derive(Clone, Copy, Debug)]
pub enum Arrastre {
    Seleccion,
    Columna { col: usize, x0: f32, ancho0: f32 },
    BarraV { y0: f32, s0: f32 },
    BarraH { x0: f32, s0: f32 },
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn con_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

/// Tamaño de la ventana para ver el contenido cómodo: lo que pide el contenido, nunca menos que el tamaño
/// actual y nunca más del 85 % del área de trabajo; centrada.
pub fn zoom_justo(contenido: (f32, f32), actual: Rect, trabajo: Rect) -> Rect {
    let w = contenido.0.max(actual.w).min(trabajo.w * 0.85).round();
    let h = contenido.1.max(actual.h).min(trabajo.h * 0.85).round();
    Rect { x: (trabajo.x + (trabajo.w - w) / 2.0).round(), y: (trabajo.y + (trabajo.h - h) / 2.0).round(), w, h }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modo {
    Memoria,
    Partes,
}

/// En memoria si cabe en el límite (o si es UTF-16, que no se lee por partes).
pub fn decidir_modo(tam: u64, limite: u64, utf16: bool) -> Modo {
    if tam < limite || utf16 { Modo::Memoria } else { Modo::Partes }
}

pub fn es_excel(r: &Path) -> bool {
    r.extension().is_some_and(|e| ["xlsx", "xlsm", "xls", "xlsb", "ods"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Bases SQLite: por la extensión y confirmado por los primeros bytes (un «.db» puede ser otra cosa).
pub fn es_sqlite(r: &Path) -> bool {
    r.extension().is_some_and(|e| ["db", "sqlite", "sqlite3", "db3"].iter().any(|x| e.eq_ignore_ascii_case(x))) && lector_sqlite::es_sqlite(r)
}

/// Las hojas (Excel) o tablas y vistas (SQLite) del archivo; vacío para los demás formatos.
pub fn hojas_de(r: &Path) -> Vec<String> {
    if es_excel(r) {
        excel::hojas(r).unwrap_or_default()
    } else if es_sqlite(r) {
        lector_sqlite::tablas(r).map(|v| v.into_iter().map(|t| t.0).collect()).unwrap_or_default()
    } else {
        vec![]
    }
}

/// La hoja `i` de un Excel o la tabla `i` de una base SQLite.
fn abrir_hoja(ruta: &Path, hojas: &[String], i: usize) -> Result<Datos, String> {
    if es_sqlite(ruta) {
        let nombre = hojas.get(i).ok_or("La tabla ya no existe")?;
        TablaSqlite::abrir(ruta, nombre).map(Datos::Sqlite).map_err(|e| e.to_string())
    } else {
        excel::abrir_hoja(ruta, i).map(Datos::Fija)
    }
}

pub fn es_parquet(r: &Path) -> bool {
    r.extension().is_some_and(|e| e.eq_ignore_ascii_case("parquet") || e.eq_ignore_ascii_case("pq"))
}

/// Abre la tabla de `ruta`: CSV/TSV en memoria o por partes según el límite; Excel y Parquet enteros.
pub fn elegir_fuente(ruta: &Path, aj: &Ajustes, avisar: Box<dyn Fn(Progreso) + Send>) -> Result<Datos, String> {
    if es_excel(ruta) {
        return excel::abrir_hoja(ruta, 0).map(Datos::Fija);
    }
    if es_parquet(ruta) {
        return lector_parquet::abrir_parquet(ruta).map(Datos::Fija);
    }
    if es_sqlite(ruta) {
        // La primera tabla (las vistas, después).
        let tablas = lector_sqlite::tablas(ruta).map_err(|e| e.to_string())?;
        let Some((nombre, _)) = tablas.iter().find(|t| !t.1).or(tablas.first()) else {
            return Err("La base no tiene tablas".into());
        };
        return TablaSqlite::abrir(ruta, nombre).map(Datos::Sqlite).map_err(|e| e.to_string());
    }
    let tam = std::fs::metadata(ruta).map_err(|e| e.to_string())?.len();
    let mut muestra = vec![0u8; 65536];
    let n = {
        use std::io::Read;
        let mut f = std::fs::File::open(ruta).map_err(|e| e.to_string())?;
        let mut n = 0;
        while n < muestra.len() {
            match f.read(&mut muestra[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) => return Err(e.to_string()),
            }
        }
        n
    };
    let mut d = dialecto::detectar(&muestra[..n]);
    dialecto::por_extension(ruta, &mut d);
    let limite = ram::limite(aj.limite_memoria, ram::ram_total());
    match decidir_modo(tam, limite, d.codificacion.es_utf16()) {
        Modo::Memoria => CsvMemoria::abrir(ruta, d).map(Datos::Memoria).map_err(|e| e.to_string()),
        Modo::Partes => CsvPartes::abrir(ruta, d, aj.bloque_mib as u64 * ram::MIB, avisar).map(Datos::Partes).map_err(|e| e.to_string()),
    }
}

pub fn correr(ruta: Option<PathBuf>) {
    iniciar(ruta, None);
}

/// Abre `tabla` sin mostrar la ventana, la dibuja a 1180 × 694 en la `vista` pedida y la guarda en `salida`.
pub fn capturar(tabla: Option<PathBuf>, vista: Vista, salida: PathBuf) {
    iniciar(tabla, Some((salida, vista, (1180, 694))));
}

/// Nombre de la clase de ventana. `TABULA_CLASE` lo cambia para probar sin tocar las ventanas abiertas.
fn clase_ventana() -> String {
    std::env::var("TABULA_CLASE").unwrap_or_else(|_| "TabulaVentana".into())
}

/// Marca de los mensajes WM_COPYDATA entre ventanas de Tabula («TABL»).
const COPIA_RUTA: usize = 0x5441_424C;

/// En modo pestañas, si ya hay una ventana de Tabula, le manda la ruta para que la abra en una pestaña nueva.
/// Devuelve `true` si la mandó (y entonces este proceso no abre ventana).
fn enviar_a_ventana_abierta(ruta: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    unsafe {
        let otra = FindWindowW(ancho(&clase_ventana()).as_ptr(), std::ptr::null());
        if otra.is_null() {
            return false;
        }
        // Que la otra ventana pueda pasar al frente (este proceso lo abrió el usuario y tiene ese permiso).
        AllowSetForegroundWindow(ASFW_ANY);
        let texto: Vec<u16> = ruta.as_os_str().encode_wide().collect();
        let datos = COPYDATASTRUCT { dwData: COPIA_RUTA, cbData: (texto.len() * 2) as u32, lpData: texto.as_ptr() as *mut _ };
        let mut r = 0usize;
        // Solo cuenta si la otra ventana respondió que la abre (una versión vieja de Tabula no responde 1).
        SendMessageTimeoutW(otra, WM_COPYDATA, 0, &datos as *const _ as isize, SMTO_ABORTIFHUNG, 5000, &mut r) != 0 && r == 1
    }
}

fn iniciar(ruta: Option<PathBuf>, captura: Option<(PathBuf, Vista, (i32, i32))>) {
    if captura.is_none() {
        if let Some(r) = &ruta {
            if Ajustes::cargar().abrir_en == crate::ajustes::AbrirEn::Pestana && enviar_a_ventana_abierta(r) {
                return;
            }
        }
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instancia = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let clase = ancho(&clase_ventana());
        let mut icono = LoadIconW(instancia, 1 as _);
        if icono.is_null() {
            icono = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia,
            hIcon: icono,
            hIconSm: icono,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: clase.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            clase.as_ptr(),
            ancho("Tabula").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            960,
            600,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instancia,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        let e = GetDpiForWindow(hwnd) as f32 / 96.0;
        let aj = Ajustes::cargar();
        let tema = Tema::para(&aj);
        aplicar_tema_ventana(hwnd, &tema);
        let margenes = MARGINS { cxLeftWidth: 1, cxRightWidth: 1, cyTopHeight: 1, cyBottomHeight: 1 };
        DwmExtendFrameIntoClientArea(hwnd, &margenes);
        let redondo: u32 = 2;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&redondo as *const u32).cast(), 4);
        DragAcceptFiles(hwnd, 1);

        // Tamaño inicial (960 × 600 por defecto), centrada en el monitor del ratón.
        let wa = area_trabajo(hwnd);
        let w = (aj.tam_inicial.0 as f32 * e).min(wa.w);
        let h = (aj.tam_inicial.1 as f32 * e).min(wa.h);
        let x = wa.x + (wa.w - w) / 2.0;
        let y = wa.y + (wa.h - h) / 2.0;
        SetWindowPos(hwnd, std::ptr::null_mut(), x as i32, y as i32, w as i32, h as i32, SWP_NOZORDER | SWP_FRAMECHANGED);
        sistema::menus_oscuros(tema.oscuro);

        let mut app = App {
            hwnd,
            e,
            w: 1,
            h: 1,
            lienzo: Pixmap::new(1, 1).unwrap(),
            le: Letras::cargar(),
            ic: Iconos::default(),
            tema,
            aj,
            doc: None,
            zonas: vec![],
            sobre: None,
            foco: Foco::Tabla,
            entrada: Entrada::default(),
            buscar_visible: false,
            ajustes_abiertos: false,
            atajos_abiertos: false,
            panel_abierto: false,
            progreso: None,
            zoom_previo: None,
            aviso: None,
            activa: true,
            parpadeo: true,
            arrastre: None,
            pendientes: vec![],
            mods: None,
            ultimo_clic: (Instant::now(), -100.0, -100.0),
            scroll_ajustes: 0.0,
            sin_guardar: captura.is_some(),
            sug_sel: 0,
            caja_expresion: None,
            otras: Vec::new(),
            pos_pestana: 0,
            sig_id: 1,
            agregar: None,
            resaltar: None,
            abriendo_pestana: false,
        };
        if let Some((_, v, _)) = &captura {
            app.aj.vista = *v;
        }
        let inicial = if captura.is_some() { ruta } else { ruta.or_else(|| app.aj.ultimo_archivo.clone().filter(|r| r.exists())) };
        if let Some(r) = inicial {
            app.abrir(&r);
        }
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        app.redimensionar(rc.right - rc.left, rc.bottom - rc.top);
        if let Some((salida, _, (cw, ch))) = captura {
            let (cw, ch) = ((cw as f32 * e) as i32, (ch as f32 * e) as i32);
            app.redimensionar(cw, ch);
            app.pendientes.clear();
            // Primera columna numérica, para que el panel de la vista Analista muestre algo.
            if let Some(d) = app.doc.as_mut() {
                let n = d.datos.r().columnas();
                if let Some(c) = (0..n).find(|&c| d.tipos.tipo(c).es_numerico()) {
                    d.sel = Seleccion::una(0, c);
                }
            }
            // Para capturar también los paneles: TABULA_CAPTURA_PANEL=ajustes|atajos.
            match std::env::var("TABULA_CAPTURA_PANEL").as_deref() {
                Ok("ajustes") => app.ajustes_abiertos = true,
                Ok("atajos") => app.atajos_abiertos = true,
                _ => {}
            }
            // TABULA_CAPTURA_PESTANAS="a.csv;b.csv": más tablas abiertas como pestañas (la activa es la primera).
            if let Ok(v) = std::env::var("TABULA_CAPTURA_PESTANAS") {
                for r in v.split(';').filter(|r| !r.is_empty()) {
                    app.abrir_en_pestana(Path::new(r), true);
                }
                app.cambiar_pestana(0);
                app.pendientes.clear();
            }
            // TABULA_CAPTURA_HOJA=n: otra hoja de un Excel o tabla de una base SQLite.
            if let Some(n) = std::env::var("TABULA_CAPTURA_HOJA").ok().and_then(|v| v.parse::<usize>().ok()) {
                app.cambiar_hoja(n);
                app.pendientes.clear();
            }
            // TABULA_CAPTURA_AGREGAR="1" o "columna=valor;columna=valor": abre el modo Agregar (con esos valores;
            // el último nombrado queda con el foco). TABULA_CAPTURA_CALENDARIO=1 abre el calendario del primer
            // campo fecha.
            if let Ok(v) = std::env::var("TABULA_CAPTURA_AGREGAR") {
                app.alternar_agregar();
                for par in v.split(';').filter(|p| p.contains('=')) {
                    let (col, val) = par.split_once('=').unwrap_or_default();
                    let i = app.agregar.as_ref().and_then(|m| m.campos.iter().position(|c| c.nombre == col));
                    if let Some(i) = i {
                        app.enfocar_campo(i);
                        app.entrada = Entrada::con(val, false);
                        app.guardar_entrada_agregar();
                        // Los sí/no no se escriben: el valor va directo (vacío incluido).
                        if let Some(c) = app.agregar.as_mut().and_then(|m| m.campos.get_mut(i)) {
                            if c.tipo == crate::tipos::Tipo::Booleano {
                                c.valor = val.to_string();
                            }
                        }
                    }
                }
                // TABULA_CAPTURA_CONFIRMAR=1 confirma la fila (y =2 además la deshace): solo para probar con copias.
                if let Ok(c) = std::env::var("TABULA_CAPTURA_CONFIRMAR") {
                    // Por partes: espera el índice, como cuando el usuario confirma un rato después de abrir.
                    if let Some(Datos::Partes(p)) = app.doc.as_mut().map(|d| &mut d.datos) {
                        let _ = p.esperar_indice();
                        p.actualizar();
                    }
                    app.confirmar_agregar();
                    if c == "2" {
                        app.deshacer_agregada();
                    }
                }
                if std::env::var("TABULA_CAPTURA_CALENDARIO").is_ok() {
                    let i = app.agregar.as_ref().and_then(|m| m.campos.iter().position(|c| c.tipo == crate::tipos::Tipo::Fecha));
                    if let Some(i) = i {
                        app.clic_agregar(crate::modo_agregar::ZonaAgregar::AbrirCalendario(i));
                    }
                }
                app.pendientes.clear();
            }
            // TABULA_CAPTURA_FILTRO="texto": la barra de filtro con el foco y ese texto (para ver las sugerencias).
            if let Ok(t) = std::env::var("TABULA_CAPTURA_FILTRO") {
                app.foco = Foco::Expresion;
                app.entrada = Entrada::con(&t, false);
            }
            APP.with(|a| *a.borrow_mut() = Some(app));
            // Espera los resultados del hilo de trabajo (estadísticas) hasta 3 s.
            let fin = Instant::now() + std::time::Duration::from_secs(3);
            let mut msg: MSG = std::mem::zeroed();
            while Instant::now() < fin {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if con_app(|a| a.doc.as_ref().is_none_or(|d| d.perfil.is_some() && d.indexando.is_none())).unwrap_or(true) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            con_app(|a| {
                a.redimensionar(cw, ch);
                a.pintar();
                let _ = a.lienzo.save_png(&salida);
            });
            APP.with(|a| a.borrow_mut().take());
            DestroyWindow(hwnd);
            return;
        }
        APP.with(|a| *a.borrow_mut() = Some(app));
        ejecutar_pendientes(hwnd);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
        SetTimer(hwnd, T_PARPADEO, 530, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|a| a.borrow_mut().take());
    }
}

fn area_trabajo(hwnd: HWND) -> Rect {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let mon = if hwnd.is_null() { MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY) } else { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let wa = mi.rcWork;
        Rect { x: wa.left as f32, y: wa.top as f32, w: (wa.right - wa.left) as f32, h: (wa.bottom - wa.top) as f32 }
    }
}

fn aplicar_tema_ventana(hwnd: HWND, t: &Tema) {
    let oscuro: u32 = t.oscuro as u32;
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&oscuro as *const u32).cast(), 4) };
}

fn ejecutar_pendientes(hwnd: HWND) {
    loop {
        let ordenes = con_app(|a| std::mem::take(&mut a.pendientes)).unwrap_or_default();
        if ordenes.is_empty() {
            return;
        }
        for o in ordenes {
            ejecutar(hwnd, o);
        }
    }
}

fn preguntar(hwnd: HWND, texto: &str) -> bool {
    unsafe { MessageBoxW(hwnd, ancho(texto).as_ptr(), ancho("Tabula").as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

fn ejecutar(hwnd: HWND, o: Orden) {
    unsafe {
        match o {
            Orden::Minimizar => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            Orden::MaxRestaurar => {
                ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
            }
            Orden::Cerrar => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            Orden::Zoom => zoom(hwnd),
            Orden::Menu { tipo, opciones, x, y } => {
                let m = CreatePopupMenu();
                for (id, texto, activo) in &opciones {
                    if *id == 0 {
                        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
                    } else {
                        AppendMenuW(m, MF_STRING | if *activo { MF_ENABLED } else { MF_GRAYED }, *id as usize, ancho(texto).as_ptr());
                    }
                }
                SetForegroundWindow(hwnd);
                let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_TOPALIGN, x, y, 0, hwnd, std::ptr::null());
                DestroyMenu(m);
                if id > 0 {
                    con_app(|a| a.elegido(tipo, id as u32));
                }
            }
            Orden::Aviso(t) => sistema::aviso(hwnd, "Tabula", &t),
            Orden::Dialogo => {
                let carpeta = con_app(|a| a.doc.as_ref().and_then(|d| d.ruta.parent().map(Path::to_path_buf))).flatten();
                if let Some(p) = sistema::elegir_archivo(hwnd, carpeta.as_deref()) {
                    con_app(|a| a.abrir_o_nueva(&p));
                }
            }
            Orden::NuevaVentana(r) => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg(r).spawn();
                }
            }
            Orden::Titulo(t) => {
                SetWindowTextW(hwnd, ancho(&t).as_ptr());
            }
            Orden::AbrirAqui(ruta) => {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
                con_app(|a| a.abrir_o_nueva(&ruta));
            }
            Orden::ConfirmarAbrir { ruta, pregunta, pestana } => {
                if preguntar(hwnd, &pregunta) {
                    con_app(|a| if pestana { a.abrir_en_pestana(&ruta, true) } else { a.abrir_con(&ruta, true) });
                }
            }
            Orden::Copiar { texto, filas } => {
                if filas <= TOPE_COPIAR || preguntar(hwnd, &format!("Vas a copiar {filas} filas. Puede tardar y ocupar bastante memoria. ¿Copiar igual?")) {
                    let ok = portapapeles::poner_texto(hwnd, &texto);
                    con_app(|a| a.avisar(if ok { format!("Copiado: {filas} filas") } else { "No se pudo usar el portapapeles".into() }));
                }
            }
        }
    }
}

/// Doble clic en la barra: zoom justo y, otra vez, el tamaño de antes.
fn zoom(hwnd: HWND) {
    unsafe {
        if IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
            return;
        }
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        let previo = con_app(|a| a.zoom_previo.take()).flatten();
        if let Some(p) = previo {
            SetWindowPos(hwnd, std::ptr::null_mut(), p.left, p.top, p.right - p.left, p.bottom - p.top, SWP_NOZORDER);
            return;
        }
        let contenido = con_app(|a| a.tamano_contenido()).unwrap_or((960.0, 600.0));
        let actual = Rect { x: rc.left as f32, y: rc.top as f32, w: (rc.right - rc.left) as f32, h: (rc.bottom - rc.top) as f32 };
        let r = zoom_justo(contenido, actual, area_trabajo(hwnd));
        con_app(|a| a.zoom_previo = Some(rc));
        SetWindowPos(hwnd, std::ptr::null_mut(), r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER);
    }
}

/// Avisa a la ventana del avance del índice de la tabla `id` (la pestaña puede no ser la activa).
fn avisador(hwnd: isize, id: u64) -> Box<dyn Fn(Progreso) + Send> {
    Box::new(move |p| {
        let (tipo, lp) = match p {
            Progreso::Indexando { bytes, total } => (0usize, ((bytes as f64 / total.max(1) as f64) * 1000.0) as isize),
            Progreso::Listo { filas } => (1usize, filas as isize),
        };
        unsafe { PostMessageW(hwnd as _, WM_INDICE, tipo | ((id as usize) << 1), lp) };
    })
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32)
}

pub fn tecla_apretada(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

unsafe extern "system" fn procedimiento(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let r: Option<LRESULT> = match msg {
        WM_NCCALCSIZE if wp != 0 => {
            if unsafe { IsZoomed(hwnd) } != 0 {
                let dpi = unsafe { GetDpiForWindow(hwnd) };
                let f = unsafe { GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi) };
                let p = unsafe { &mut *(lp as *mut NCCALCSIZE_PARAMS) };
                p.rgrc[0].left += f;
                p.rgrc[0].top += f;
                p.rgrc[0].right -= f;
                p.rgrc[0].bottom -= f;
            }
            Some(0)
        }
        WM_NCHITTEST => {
            let mut pt = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut pt) };
            con_app(|a| a.golpe_ventana(pt.x as f32, pt.y as f32) as LRESULT)
        }
        WM_NCLBUTTONDBLCLK if wp == HTCAPTION as usize => {
            con_app(|a| a.pendientes.push(Orden::Zoom));
            Some(0)
        }
        WM_ERASEBKGND => Some(1),
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            con_app(|a| {
                a.pintar();
                a.presentar(hdc);
            });
            unsafe { EndPaint(hwnd, &ps) };
            Some(0)
        }
        WM_SIZE => {
            let (w, h) = ((lp & 0xffff) as i32, ((lp >> 16) & 0xffff) as i32);
            con_app(|a| a.redimensionar(w, h));
            Some(0)
        }
        WM_GETMINMAXINFO => {
            let e = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
            let mm = unsafe { &mut *(lp as *mut MINMAXINFO) };
            mm.ptMinTrackSize.x = (520.0 * e) as i32;
            mm.ptMinTrackSize.y = (300.0 * e) as i32;
            Some(0)
        }
        WM_DPICHANGED => {
            let e = ((wp >> 16) & 0xffff) as f32 / 96.0;
            let rc = unsafe { &*(lp as *const RECT) };
            let (x, y, w, h) = (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top);
            con_app(|a| a.cambiar_escala(e));
            unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
            Some(0)
        }
        WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
            let c = con_app(|a| a.cursor()).unwrap_or(IDC_ARROW);
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), c)) };
            Some(1)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            con_app(|a| a.mover_raton(x, y));
            Some(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            con_app(|a| {
                a.sobre = None;
                a.repintar();
            });
            Some(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = xy(lp);
            unsafe { SetCapture(hwnd) };
            con_app(|a| a.presionar(x, y, msg == WM_LBUTTONDBLCLK));
            Some(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            unsafe { ReleaseCapture() };
            con_app(|a| a.soltar(x, y));
            Some(0)
        }
        WM_RBUTTONUP => {
            let (x, y) = xy(lp);
            con_app(|a| a.clic_derecho(x, y));
            Some(0)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let d = ((wp >> 16) & 0xffff) as i16 as f32 / 120.0;
            let mut pt = POINT { x: (lp & 0xffff) as i16 as i32, y: ((lp >> 16) & 0xffff) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut pt) };
            con_app(|a| a.rueda(d, msg == WM_MOUSEHWHEEL, pt.x as f32, pt.y as f32));
            Some(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // En modo captura el teclado no cuenta (lo que se escriba en otra ventana no debe colarse).
            let hecho = con_app(|a| !a.sin_guardar && a.tecla(wp as u16)).unwrap_or(false);
            if hecho || msg == WM_KEYDOWN { Some(0) } else { None }
        }
        WM_PRUEBA_TECLA => {
            con_app(|a| {
                a.mods = Some((lp & 1 != 0, lp & 2 != 0));
                a.tecla(wp as u16);
                a.mods = None;
            });
            Some(0)
        }
        WM_CHAR => {
            con_app(|a| {
                if !a.sin_guardar {
                    a.caracter(wp as u16)
                }
            });
            Some(0)
        }
        WM_TIMER => {
            con_app(|a| a.temporizador(wp));
            Some(0)
        }
        WM_TRABAJO => {
            con_app(|a| a.recoger_trabajo());
            Some(0)
        }
        WM_INDICE => {
            let (tipo, id) = ((wp & 1) as u32, (wp >> 1) as u64);
            con_app(|a| {
                // Si es de una pestaña que no está a la vista, se pone al día cuando se activa.
                if a.doc.as_ref().is_some_and(|d| d.id == id) {
                    a.progreso_indice(tipo, lp as u64);
                }
            });
            Some(0)
        }
        WM_ACTIVATE => {
            let activa = (wp & 0xffff) != 0;
            con_app(|a| a.activar(activa));
            None
        }
        WM_SETTINGCHANGE => {
            con_app(|a| a.revisar_tema());
            None
        }
        WM_COPYDATA => {
            use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
            let datos = unsafe { &*(lp as *const COPYDATASTRUCT) };
            if datos.dwData != COPIA_RUTA || datos.lpData.is_null() {
                return 0;
            }
            let texto = unsafe { std::slice::from_raw_parts(datos.lpData as *const u16, datos.cbData as usize / 2) };
            let ruta = PathBuf::from(String::from_utf16_lossy(texto));
            // Se abre después de responder (el otro proceso espera la respuesta).
            con_app(|a| a.pendientes.push(Orden::AbrirAqui(ruta)));
            unsafe { PostMessageW(hwnd, WM_NULL, 0, 0) };
            return 1;
        }
        WM_DROPFILES => {
            let hd = wp as HDROP;
            let n = unsafe { DragQueryFileW(hd, u32::MAX, std::ptr::null_mut(), 0) };
            let mut rutas = vec![];
            for i in 0..n {
                let mut b = vec![0u16; 1024];
                let l = unsafe { DragQueryFileW(hd, i, b.as_mut_ptr(), b.len() as u32) } as usize;
                rutas.push(PathBuf::from(String::from_utf16_lossy(&b[..l])));
            }
            unsafe { DragFinish(hd) };
            con_app(|a| {
                for r in rutas {
                    a.abrir_o_nueva(&r);
                }
            });
            Some(0)
        }
        WM_CLOSE => {
            // Si la App está ocupada (no debería: los diálogos se muestran fuera de ella), se ignora el pedido en
            // vez de reenviarlo en bucle; se puede cerrar otra vez.
            if APP.with(|a| a.try_borrow_mut().is_err()) {
                return 0;
            }
            // Los avisos de lo que pasó al guardar se muestran antes de cerrar (después ya no hay ventana).
            let avisos = con_app(|a| {
                let m = a.al_cerrar();
                let mut v: Vec<String> = a.pendientes.drain(..).filter_map(|o| if let Orden::Aviso(t) = o { Some(t) } else { None }).collect();
                v.extend(m);
                v
            })
            .unwrap_or_default();
            for m in avisos {
                sistema::aviso(hwnd, "Tabula", &m);
            }
            unsafe { DestroyWindow(hwnd) };
            Some(0)
        }
        WM_ENDSESSION => {
            if wp != 0 {
                con_app(|a| {
                    let _ = a.al_cerrar();
                });
            }
            Some(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            Some(0)
        }
        _ => None,
    };
    if !matches!(msg, WM_NCHITTEST | WM_SETCURSOR | WM_NCCALCSIZE | WM_GETMINMAXINFO) {
        ejecutar_pendientes(hwnd);
    }
    match r {
        Some(v) => v,
        None => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

impl App {
    pub fn repintar(&self) {
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    pub fn avisar(&mut self, s: String) {
        self.aviso = Some(s);
        unsafe { SetTimer(self.hwnd, T_AVISO, 2600, None) };
        self.repintar();
    }

    fn ctrl(&self) -> bool {
        self.mods.map(|m| m.0).unwrap_or_else(|| tecla_apretada(VK_CONTROL))
    }

    fn mayus(&self) -> bool {
        self.mods.map(|m| m.1).unwrap_or_else(|| tecla_apretada(VK_SHIFT))
    }

    fn redimensionar(&mut self, w: i32, h: i32) {
        if w <= 0 || h <= 0 || (w == self.w && h == self.h) {
            return;
        }
        self.w = w;
        self.h = h;
        self.lienzo = Pixmap::new(w as u32, h as u32).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
        self.repintar();
    }

    fn cambiar_escala(&mut self, e: f32) {
        self.e = e;
        self.le.aligerar();
        self.ic.vaciar();
        self.medir_columnas();
    }

    pub fn aplicar_tema(&mut self) {
        self.tema = Tema::para(&self.aj);
        aplicar_tema_ventana(self.hwnd, &self.tema);
        sistema::menus_oscuros(self.tema.oscuro);
        self.ic.vaciar();
        self.repintar();
    }

    fn revisar_tema(&mut self) {
        let t = Tema::para(&self.aj);
        if t != self.tema {
            self.aplicar_tema();
        }
    }

    pub fn guardar_ajustes(&mut self) {
        if self.sin_guardar {
            return;
        }
        let _ = self.aj.guardar();
    }

    // ───────────── Archivos ─────────────

    /// Abre aquí si la ventana está vacía; si no, en otra ventana o en una pestaña nueva (según Ajustes).
    pub fn abrir_o_nueva(&mut self, r: &Path) {
        if self.doc.is_none() {
            self.abrir(r);
        } else if self.aj.abrir_en == crate::ajustes::AbrirEn::Pestana {
            // Si ya está abierto en una pestaña, se va a esa.
            let ruta = std::path::absolute(r).unwrap_or_else(|_| r.to_path_buf());
            if let Some(k) = self.rutas_pestanas().iter().position(|x| x.eq(&ruta)) {
                self.cambiar_pestana(k);
            } else {
                self.abrir_en_pestana(r, false);
            }
        } else {
            self.pendientes.push(Orden::NuevaVentana(r.to_path_buf()));
        }
    }

    /// Abre `r` en una pestaña nueva al lado de la activa (si falla, todo queda como estaba).
    pub fn abrir_en_pestana(&mut self, r: &Path, confirmado: bool) {
        if let Foco::Celda { .. } = self.foco {
            self.confirmar_celda(0, 0);
        }
        let previo = self.doc.take();
        self.abriendo_pestana = true;
        self.abrir_con(r, confirmado);
        self.abriendo_pestana = false;
        match (previo, self.doc.take()) {
            (Some(p), Some(n)) => {
                self.doc = Some(p);
                crate::pestanas::agregar(&mut self.doc, &mut self.otras, &mut self.pos_pestana, n);
                self.tras_cambiar_pestana();
            }
            (Some(p), None) => self.doc = Some(p),
            (None, n) => self.doc = n,
        }
        self.repintar();
    }

    /// Rutas de las pestañas en orden.
    pub fn rutas_pestanas(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.otras.iter().map(|d| d.ruta.clone()).collect();
        if let Some(d) = &self.doc {
            v.insert(self.pos_pestana.min(v.len()), d.ruta.clone());
        }
        v
    }

    /// (nombre, con cambios sin guardar) de cada pestaña, en orden.
    pub fn pestanas(&self) -> Vec<(String, bool)> {
        let mut v: Vec<(String, bool)> = self.otras.iter().map(|d| (d.nombre(), d.ediciones.pendientes())).collect();
        if let Some(d) = &self.doc {
            v.insert(self.pos_pestana.min(v.len()), (d.nombre(), d.ediciones.pendientes()));
        }
        v
    }

    pub fn cambiar_pestana(&mut self, k: usize) {
        if k == self.pos_pestana || k >= crate::pestanas::total(&self.doc, &self.otras) {
            return;
        }
        if let Foco::Celda { .. } = self.foco {
            self.confirmar_celda(0, 0);
        }
        crate::pestanas::activar(&mut self.doc, &mut self.otras, &mut self.pos_pestana, k);
        self.tras_cambiar_pestana();
    }

    /// Lo que depende de la pestaña activa y no vive en `Doc`.
    fn tras_cambiar_pestana(&mut self) {
        self.foco = Foco::Tabla;
        self.entrada = Entrada::default();
        self.buscar_visible = false;
        self.progreso = None;
        self.sug_sel = 0;
        let Some(d) = self.doc.as_mut() else { return };
        let nombre = d.nombre();
        self.pendientes.push(Orden::Titulo(format!("{nombre} — Tabula")));
        // Lo que llegó mientras no estaba a la vista.
        self.recoger_trabajo();
        if let Some(d) = self.doc.as_mut() {
            if let Datos::Partes(p) = &d.datos {
                if p.listo() && d.indexando.is_some() {
                    let filas = p.filas().unwrap_or(0);
                    self.progreso_indice(1, filas);
                }
            }
        }
        self.revisar_cambio_externo();
        self.repintar();
    }

    /// Cierra la pestaña `k` (guardando antes). Si era la última, la ventana vuelve a la pantalla de inicio; sin
    /// pestañas, cierra la ventana.
    pub fn cerrar_pestana(&mut self, k: usize) {
        // En modo ventanas, Ctrl + W con una sola tabla cierra la ventana (como antes).
        let modo_ventana = self.aj.abrir_en == crate::ajustes::AbrirEn::Ventana && self.otras.is_empty();
        if self.doc.is_none() || modo_ventana {
            self.pendientes.push(Orden::Cerrar);
            return;
        }
        self.cambiar_pestana(k);
        if let Foco::Celda { .. } = self.foco {
            self.confirmar_celda(0, 0);
        }
        if let Some(m) = self.guardar() {
            self.pendientes.push(Orden::Aviso(m));
        }
        crate::pestanas::cerrar_activa(&mut self.doc, &mut self.otras, &mut self.pos_pestana);
        if self.doc.is_none() {
            // Era la última: la pantalla de inicio (buscar archivo, recientes).
            self.foco = Foco::Tabla;
            self.entrada = Entrada::default();
            self.buscar_visible = false;
            self.progreso = None;
            self.pendientes.push(Orden::Titulo("Tabula".into()));
            self.repintar();
            return;
        }
        self.tras_cambiar_pestana();
    }

    pub fn abrir(&mut self, ruta: &Path) {
        self.abrir_con(ruta, false);
    }

    /// `confirmado`: el usuario ya aceptó abrir un Excel o Parquet más grande que el límite.
    pub fn abrir_con(&mut self, ruta: &Path, confirmado: bool) {
        let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
        let limite = ram::limite(self.aj.limite_memoria, ram::ram_total());
        if es_excel(&ruta) || es_parquet(&ruta) {
            let peso = if es_excel(&ruta) { excel::peso_estimado(&ruta) } else { lector_parquet::peso_estimado(&ruta) };
            if peso > limite && !confirmado {
                let pregunta = format!(
                    "Este archivo ocupará cerca de {} en memoria, más que tu límite ({}). Excel y Parquet se abren enteros.\n\n¿Abrir igual?",
                    tam_legible(peso),
                    tam_legible(limite)
                );
                let pestana = self.abriendo_pestana;
                self.pendientes.push(Orden::ConfirmarAbrir { ruta, pregunta, pestana });
                return;
            }
        }
        let hwnd = self.hwnd as isize;
        let avisar = avisador(hwnd, self.sig_id);
        unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_WAIT)) };
        let datos = match elegir_fuente(&ruta, &self.aj, avisar) {
            Ok(d) => d,
            Err(e) => {
                self.pendientes.push(Orden::Aviso(format!("No se pudo abrir «{}»:\n{e}", ruta.display())));
                return;
            }
        };
        let hojas = hojas_de(&ruta);
        // En SQLite se abre la primera tabla, que puede no ser la primera de la lista (vistas antes).
        let hoja = match &datos {
            Datos::Sqlite(t) => hojas.iter().position(|h| h == t.tabla()).unwrap_or(0),
            _ => 0,
        };
        self.poner_doc(ruta, datos, hojas, hoja);
    }

    fn poner_doc(&mut self, ruta: PathBuf, mut datos: Datos, hojas: Vec<String>, hoja: usize) {
        let tipos = TiposColumna::calcular(datos.f());
        let lector = match datos.r().otro_lector() {
            Ok(l) => l,
            Err(e) => {
                self.pendientes.push(Orden::Aviso(format!("No se pudo abrir: {e}")));
                return;
            }
        };
        let limite = ram::limite(self.aj.limite_memoria, ram::ram_total());
        let trabajo = Trabajo::nuevo(self.hwnd as isize, lector, tipos.clone(), limite);
        let meta = std::fs::metadata(&ruta).ok();
        let indexando = matches!(datos, Datos::Partes(_)).then_some(0.0);
        let id = self.sig_id;
        self.sig_id += 1;
        self.doc = Some(Doc {
            id,
            fecha: meta.as_ref().and_then(|m| m.modified().ok()),
            tam: meta.map(|m| m.len()).unwrap_or(0),
            ruta: ruta.clone(),
            datos,
            tipos,
            geo: Geometria::default(),
            consulta: Consulta::default(),
            visibles: Visibles::Todas,
            id_consulta: 0,
            id_perfil: 0,
            sel: Seleccion::default(),
            ediciones: Ediciones::default(),
            bloqueado: true,
            perfil: None,
            trabajo,
            pagina: 0,
            hojas,
            hoja,
            error_guardar: None,
            indexando,
            expresion: Entrada::default(),
            error_expr: None,
            filtro: None,
            copia_fallida: None,
        });
        self.foco = Foco::Tabla;
        self.medir_columnas();
        self.pedir_perfil(false);
        self.aj.ultimo_archivo = Some(ruta.clone());
        self.aj.agregar_reciente(ruta.clone());
        self.guardar_ajustes();
        let nombre = ruta.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.pendientes.push(Orden::Titulo(format!("{nombre} — Tabula")));
        self.repintar();
    }

    /// Estadísticas de todas las columnas (histogramas del encabezado y panel). En modo por partes solo si se
    /// piden (`forzar`).
    pub fn pedir_perfil(&mut self, forzar: bool) {
        let Some(d) = self.doc.as_mut() else { return };
        let grande = matches!(d.datos, Datos::Partes(_)) || (matches!(d.datos, Datos::Sqlite(_)) && d.datos.filas() > 500_000);
        if grande && !forzar {
            return;
        }
        d.id_perfil += 1;
        d.trabajo.pedir(Pedido::Perfil { id: d.id_perfil });
    }

    fn cambiar_hoja(&mut self, i: usize) {
        let Some(d) = self.doc.as_ref() else { return };
        if i == d.hoja || i >= d.hojas.len() {
            return;
        }
        let (ruta, hojas) = (d.ruta.clone(), d.hojas.clone());
        match abrir_hoja(&ruta, &hojas, i) {
            Ok(t) => self.poner_doc(ruta, t, hojas, i),
            Err(e) => self.pendientes.push(Orden::Aviso(format!("No se pudo leer «{}»: {e}", hojas.get(i).cloned().unwrap_or_default()))),
        }
    }

    /// Vuelve a leer el archivo (F5 o cambio externo), conservando la consulta.
    pub fn recargar(&mut self) {
        // Lo editado se guarda antes de volver a leer; si no se puede, no se recarga (se perdería).
        if self.doc.as_ref().is_some_and(|d| d.ediciones.pendientes()) {
            if let Some(m) = self.guardar() {
                self.pendientes.push(Orden::Aviso(m));
                return;
            }
        }
        let Some(d) = self.doc.as_ref() else { return };
        let (ruta, consulta, hoja, hojas) = (d.ruta.clone(), d.consulta.clone(), d.hoja, d.hojas.clone());
        if es_excel(&ruta) || es_sqlite(&ruta) {
            // Las tablas pueden haber cambiado: se busca la misma por nombre.
            let nuevas = hojas_de(&ruta);
            let i = hojas.get(hoja).and_then(|n| nuevas.iter().position(|x| x == n)).unwrap_or(0);
            if let Ok(t) = abrir_hoja(&ruta, &nuevas, i) {
                self.poner_doc(ruta, t, nuevas, i);
            }
        } else {
            self.abrir(&ruta);
        }
        if let Some(d) = self.doc.as_mut() {
            d.consulta = consulta;
        }
        self.ejecutar_consulta();
    }

    /// Vuelve a leer el CSV con el mismo formato (delimitador, encabezado y codificación elegidos), conservando la
    /// consulta, el candado y los anchos de columna (después de agregar o quitar una fila).
    pub fn releer_igual(&mut self) {
        let Some(d) = self.doc.as_ref() else { return };
        let (consulta, bloqueado, anchos, scroll_x) = (d.consulta.clone(), d.bloqueado, d.geo.anchos.clone(), d.geo.scroll.0);
        self.releer_con(|_| {});
        if let Some(d) = self.doc.as_mut() {
            d.consulta = consulta;
            d.bloqueado = bloqueado;
            if d.geo.anchos.len() == anchos.len() {
                d.geo.anchos = anchos;
                d.geo.scroll.0 = scroll_x;
            }
        }
        self.ejecutar_consulta();
    }

    /// Cambia el delimitador o la codificación y vuelve a leer con eso.
    fn releer_con(&mut self, cambiar: impl FnOnce(&mut Dialecto)) {
        if self.doc.as_ref().is_some_and(|d| d.ediciones.pendientes()) {
            if let Some(m) = self.guardar() {
                self.pendientes.push(Orden::Aviso(m));
                return;
            }
        }
        let Some(d) = self.doc.as_ref() else { return };
        let Some(mut dia) = d.datos.dialecto() else { return };
        cambiar(&mut dia);
        let ruta = d.ruta.clone();
        let hwnd = self.hwnd as isize;
        let datos = match &d.datos {
            Datos::Partes(_) if !dia.codificacion.es_utf16() => CsvPartes::abrir(
                &ruta,
                dia,
                self.aj.bloque_mib as u64 * ram::MIB,
                avisador(hwnd, self.sig_id),
            )
            .map(Datos::Partes),
            _ => CsvMemoria::abrir(&ruta, dia).map(Datos::Memoria),
        };
        match datos {
            Ok(x) => self.poner_doc(ruta, x, vec![], 0),
            Err(e) => self.pendientes.push(Orden::Aviso(e.to_string())),
        }
    }

    fn progreso_indice(&mut self, tipo: u32, valor: u64) {
        let Some(d) = self.doc.as_mut() else { return };
        // Por partes los tipos se detectan cuando ya hay filas indexadas (o al terminar, si son pocas).
        if let Datos::Partes(p) = &mut d.datos {
            let sin_tipos = (0..p.columnas()).all(|c| d.tipos.tipo(c) == crate::tipos::Tipo::Vacio);
            if sin_tipos && (tipo == 1 || p.filas_indexadas() >= 1000) {
                if tipo == 1 {
                    p.actualizar();
                }
                d.tipos = TiposColumna::calcular(p);
                d.refrescar_trabajo();
                self.medir_columnas();
                let Some(d) = self.doc.as_mut() else { return };
                let _ = d;
            }
        }
        let Some(d) = self.doc.as_mut() else { return };
        if tipo == 0 {
            d.indexando = Some(valor as f32 / 1000.0);
        } else {
            d.indexando = None;
            if let Datos::Partes(p) = &mut d.datos {
                p.actualizar();
            }
            d.refrescar_trabajo();
            if !d.consulta.vacia() {
                self.ejecutar_consulta();
            }
            self.medir_columnas();
        }
        self.repintar();
    }

    fn activar(&mut self, activa: bool) {
        self.activa = activa;
        if activa {
            self.revisar_cambio_externo();
        }
        self.repintar();
    }

    /// Guarda aparte lo editado y no guardado: una copia entera junto al archivo (`nombre (cambio externo).csv`)
    /// si está en memoria, o la lista de ediciones en `recuperadas` (por partes, o si la copia no se pudo escribir).
    /// Devuelve dónde quedó.
    fn salvar_aparte(&mut self, junto_al_archivo: bool) -> Option<PathBuf> {
        let d = self.doc.as_mut()?;
        if !d.ediciones.pendientes() {
            return None;
        }
        let recuperadas = guardar::carpeta_recuperadas();
        if let Datos::Memoria(m) = &d.datos {
            let bytes = guardar::bytes_memoria(m, &d.ediciones);
            if junto_al_archivo {
                let copia = guardar::ruta_conflicto(&d.ruta);
                if std::fs::write(&copia, &bytes).is_ok() {
                    return Some(copia);
                }
            }
            if let Ok(c) = guardar::recuperar(&recuperadas, &d.ruta, &bytes) {
                return Some(c);
            }
        }
        let enc: Vec<String> = (0..d.datos.r().columnas()).map(|c| d.datos.r().encabezado(c).to_string()).collect();
        guardar::recuperar_ediciones(&recuperadas, &d.ruta, &d.ediciones, &enc).ok()
    }

    /// Si otro programa cambió el archivo: lo editado se guarda aparte y se vuelve a leer. Si el archivo ya no
    /// está (se borró o se movió), lo editado se guarda aparte y la tabla se queda como está.
    fn revisar_cambio_externo(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        let ahora = guardar::fecha(&d.ruta);
        if ahora == d.fecha {
            return;
        }
        let pendientes = d.ediciones.pendientes();
        if ahora.is_none() {
            if pendientes {
                let msg = match self.salvar_aparte(false) {
                    Some(c) => format!("El archivo ya no está (se movió o se borró). Lo editado quedó en:\n{}", c.display()),
                    None => "El archivo ya no está y no se pudo guardar lo editado en otro lugar.".to_string(),
                };
                if let Some(d) = self.doc.as_mut() {
                    d.ediciones.guardado();
                    d.error_guardar = Some("el archivo ya no está".into());
                }
                self.pendientes.push(Orden::Aviso(msg));
            }
            return;
        }
        if pendientes {
            let msg = match self.salvar_aparte(true) {
                Some(c) => format!("Otro programa cambió el archivo. Tus cambios quedaron en:\n{}", c.display()),
                None => "Otro programa cambió el archivo y no se pudieron guardar tus cambios en otro lugar.".to_string(),
            };
            self.pendientes.push(Orden::Aviso(msg));
        }
        if let Some(d) = self.doc.as_mut() {
            d.ediciones = Ediciones::default();
        }
        self.recargar();
    }

    /// Guarda lo editado. Devuelve un mensaje si algo salió mal.
    pub fn guardar(&mut self) -> Option<String> {
        let d = self.doc.as_mut()?;
        if !d.ediciones.pendientes() {
            return None;
        }
        unsafe { KillTimer(self.hwnd, T_GUARDAR) };
        let ruta = d.ruta.clone();
        // Si otro programa lo cambió (o lo movió) mientras se editaba, no se pisa: lo editado va aparte.
        if guardar::fecha(&ruta) != d.fecha {
            self.revisar_cambio_externo();
            return None;
        }
        let r = match &mut d.datos {
            Datos::Memoria(m) => {
                let bytes = guardar::bytes_memoria(m, &d.ediciones);
                match guardar::guardar_o_recuperar_en(&ruta, &bytes, &guardar::carpeta_recuperadas(), d.copia_fallida.as_deref()) {
                    Ok(()) => {
                        *m = CsvMemoria::desde_bytes(bytes, *m.dialecto());
                        if let Ok(l) = m.otro_lector() {
                            d.trabajo.pedir(Pedido::Lector(l, d.tipos.clone()));
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            Datos::Partes(p) => {
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_WAIT)) };
                let tmp = guardar::ruta_temporal(&ruta);
                let hecho = p
                    .esperar_indice()
                    .and_then(|_| guardar::cambios_partes(p, &d.ediciones))
                    .and_then(|c| guardar::aplicar_por_partes(&ruta, &tmp, &c))
                    .and_then(|_| guardar::reemplazar(&tmp, &ruta));
                match hecho {
                    Ok(()) => {
                        let hwnd = self.hwnd as isize;
                        p.reindexar(avisador(hwnd, d.id));
                        d.indexando = Some(0.0);
                        Ok(())
                    }
                    Err(error) => {
                        let _ = std::fs::remove_file(&tmp);
                        let enc: Vec<String> = (0..p.columnas()).map(|c| p.encabezado(c).to_string()).collect();
                        let copia = guardar::recuperar_ediciones(&guardar::carpeta_recuperadas(), &ruta, &d.ediciones, &enc).ok();
                        Err(guardar::ErrorGuardar { error, copia })
                    }
                }
            }
            Datos::Fija(_) | Datos::Sqlite(_) => Ok(()),
        };
        match r {
            Ok(()) => {
                d.ediciones.guardado();
                d.fecha = guardar::fecha(&ruta);
                d.tam = std::fs::metadata(&ruta).map(|m| m.len()).unwrap_or(d.tam);
                d.error_guardar = None;
                d.copia_fallida = None;
                self.repintar();
                None
            }
            Err(e) => {
                // Mientras siga fallando (p. ej. Excel lo tiene abierto), se avisa una sola vez; la barra de título
                // sigue mostrando el error y la copia se mantiene al día.
                let ya_avisado = d.copia_fallida.is_some() && e.copia == d.copia_fallida;
                d.copia_fallida = e.copia.clone();
                let msg = match &e.copia {
                    Some(c) => format!("No se pudo guardar ({}). Lo editado quedó en:\n{}", e.error, c.display()),
                    None => format!("No se pudo guardar: {}", e.error),
                };
                d.error_guardar = Some(e.error.to_string());
                self.repintar();
                if ya_avisado { None } else { Some(msg) }
            }
        }
    }

    fn al_cerrar(&mut self) -> Option<String> {
        if let Foco::Celda { .. } = self.foco {
            self.confirmar_celda(0, 0);
        }
        let mut avisos: Vec<String> = self.guardar().into_iter().collect();
        // Las demás pestañas también se guardan.
        for d in std::mem::take(&mut self.otras) {
            self.doc = Some(d);
            avisos.extend(self.guardar());
        }
        self.guardar_ajustes();
        (!avisos.is_empty()).then(|| avisos.join("\n\n"))
    }

    // ───────────── Consultas ─────────────

    pub fn ejecutar_consulta(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        d.trabajo.cancelar();
        d.id_consulta += 1;
        d.pagina = 0;
        if d.consulta.vacia() {
            d.visibles = Visibles::Todas;
            self.progreso = None;
        } else {
            d.trabajo.pedir(Pedido::Consulta { id: d.id_consulta, consulta: d.consulta.clone() });
            self.progreso = Some(0.0);
        }
        d.sel = d.sel.al_principio(d.datos.r().columnas());
        d.geo.scroll.1 = 0.0;
        self.repintar();
    }

    fn recoger_trabajo(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        for r in d.trabajo.recoger() {
            match r {
                Resultado::Progreso(x) => self.progreso = Some(x),
                Resultado::Consulta { id, visibles } => {
                    if id == d.id_consulta {
                        self.progreso = None;
                        if let Some(v) = visibles {
                            d.visibles = v;
                            let total = d.total_visibles();
                            d.geo.acotar(total);
                        }
                    }
                }
                Resultado::Perfil { id, columnas } => {
                    if id == d.id_perfil {
                        self.progreso = None;
                        if columnas.is_some() {
                            d.perfil = columnas;
                        }
                    }
                }
                Resultado::Distintos { id, col, valores } => {
                    if let Some(f) = d.filtro.as_mut() {
                        if f.col == col && f.id == id {
                            f.recibir_valores(valores);
                        }
                    }
                }
            }
        }
        self.repintar();
    }

    /// Clic en el encabezado: ascendente → descendente → sin orden.
    fn ordenar(&mut self, col: usize) {
        let Some(d) = self.doc.as_mut() else { return };
        d.consulta.orden = match d.consulta.orden {
            Some((c, Sentido::Asc)) if c == col => Some((col, Sentido::Desc)),
            Some((c, Sentido::Desc)) if c == col => None,
            _ => Some((col, Sentido::Asc)),
        };
        self.ejecutar_consulta();
    }

    pub fn quitar_filtros(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        d.consulta.filtros.clear();
        d.consulta.busqueda.clear();
        d.expresion = Entrada::default();
        d.error_expr = None;
        self.ejecutar_consulta();
    }

    pub fn quitar_filtro_col(&mut self, col: usize) {
        let Some(d) = self.doc.as_mut() else { return };
        d.consulta.filtros.retain(|f| f.columna() != Some(col));
        self.ejecutar_consulta();
    }

    fn aplicar_expresion(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        let texto = d.expresion.texto.trim().to_string();
        d.consulta.filtros.retain(|f| !matches!(f, Filtro::Expresion(_)));
        d.error_expr = None;
        if !texto.is_empty() {
            let cols: Vec<String> = (0..d.datos.r().columnas()).map(|c| d.datos.r().encabezado(c).to_string()).collect();
            match expresion::parsear(&texto, &cols) {
                Ok(e) => d.consulta.filtros.push(Filtro::Expresion(e)),
                Err(e) => {
                    d.error_expr = Some(e);
                    self.repintar();
                    return;
                }
            }
        }
        self.ejecutar_consulta();
    }

    fn aplicar_busqueda(&mut self) {
        let texto = self.entrada.texto.clone();
        let Some(d) = self.doc.as_mut() else { return };
        if d.consulta.busqueda != texto {
            d.consulta.busqueda = texto;
            self.ejecutar_consulta();
        }
    }

    // ───────────── Medidas ─────────────

    /// Tamaño del texto de datos en píxeles.
    pub fn tam_datos(&self) -> f32 {
        (self.aj.vista_actual().tam_texto * self.e).round()
    }

    pub fn fam_datos(&self) -> Fam {
        match self.aj.vista_actual().fuente {
            crate::ajustes::FuenteDatos::Mono => Fam::Mono,
            crate::ajustes::FuenteDatos::Proporcional => Fam::Sans,
        }
    }

    pub fn alto_fila(&self) -> f32 {
        let v = self.aj.vista_actual();
        (v.densidad.alto_fila() * self.e * (v.tam_texto / 13.0).max(0.75)).round()
    }

    pub fn alto_encabezado(&self) -> f32 {
        let base = if self.aj.vista_actual().histograma_encabezado { 62.0 } else { 34.0 };
        (base * self.e * (self.aj.vista_actual().tam_texto / 13.0).max(0.85)).round()
    }

    /// Anchos naturales de las columnas: encabezado y las primeras 100 filas.
    pub fn medir_columnas(&mut self) {
        let (tam, fam, e) = (self.tam_datos(), self.fam_datos(), self.e);
        let alto = self.alto_fila();
        let alto_enc = self.alto_encabezado();
        // Lo que el encabezado agrega según la vista: letra y tipo (Densa), datos de la columna (Analista).
        let extra_enc = match self.aj.vista {
            Vista::Densa => 62.0 * e,
            Vista::Analista => 46.0 * e,
            Vista::Minimal => 0.0,
        };
        let Some(d) = self.doc.as_mut() else { return };
        let n = d.datos.r().columnas();
        let filas = d.datos.filas().min(100);
        let mut anchos = Vec::with_capacity(n);
        for c in 0..n {
            let enc = d.datos.r().encabezado(c).to_string();
            let mut muestras = vec![crate::letras::ancho(&self.le.etiqueta(&enc, tam, 600, Fam::Sans, 0.0)) + 40.0 * e + extra_enc];
            for f in 0..filas {
                let v = d.datos.f().celda(f, c);
                let v: String = v.chars().take(60).collect();
                muestras.push(crate::letras::ancho(&self.le.etiqueta(&v, tam, 400, fam, 0.0)));
            }
            anchos.push(rejilla::ancho_natural(&muestras, 24.0 * e, 60.0 * e, 360.0 * e));
        }
        let ultima = d.datos.filas().max(1);
        let num = crate::letras::ancho(&self.le.etiqueta(&ultima.to_string(), tam, 400, Fam::Mono, 0.0));
        d.geo.anchos = anchos;
        d.geo.alto_fila = alto;
        d.geo.alto_enc = alto_enc;
        d.geo.fijas = 1.min(n);
        d.geo.ancho_numeros = if self.aj.vista_actual().numeros_fila { (num + 22.0 * e).max(40.0 * e).round() } else { 0.0 };
        self.repintar();
    }

    /// Lo que pide el contenido para verse cómodo (ventana entera, en píxeles).
    fn tamano_contenido(&self) -> (f32, f32) {
        let e = self.e;
        let Some(d) = self.doc.as_ref() else { return (960.0 * e, 600.0 * e) };
        let panel = if self.panel_visible() { PANEL * e } else { 0.0 };
        let w = d.geo.ancho_total() + panel + 24.0 * e;
        let filas = d.total_visibles().min(40) as f32;
        let h = BARRA * e + self.alto_barras_extra() + d.geo.alto_enc + filas * d.geo.alto_fila + ESTADO * e + 16.0 * e;
        (w, h)
    }

    /// Sugerencias para lo que se escribe en la barra de filtro (`None` si no hay nada que sugerir).
    pub fn sugerencias_expr(&self) -> Option<expresion::Sugerencias> {
        if self.foco != Foco::Expresion {
            return None;
        }
        let d = self.doc.as_ref()?;
        let cols: Vec<String> = (0..d.datos.r().columnas()).map(|c| d.datos.r().encabezado(c).to_string()).collect();
        let s = expresion::sugerir(&self.entrada.texto, self.entrada.cursor, &cols);
        let escrito = &self.entrada.texto[s.reemplaza.clone()];
        // Si lo escrito ya es exactamente la única opción, no hace falta la lista.
        if s.opciones.is_empty() || (s.opciones.len() == 1 && s.opciones[0].1 == escrito) {
            return None;
        }
        Some(s)
    }

    /// Escribe la sugerencia `i` en lugar de la palabra a medio escribir.
    pub fn aceptar_sugerencia(&mut self, i: usize) {
        let Some(s) = self.sugerencias_expr() else { return };
        let Some((_, ins)) = s.opciones.get(i.min(s.opciones.len() - 1)) else { return };
        let mut t = self.entrada.texto.clone();
        let fin = s.reemplaza.end;
        let sigue_espacio = t[fin..].starts_with(' ');
        t.replace_range(s.reemplaza.clone(), &if sigue_espacio { ins.clone() } else { format!("{ins} ") });
        let cursor = s.reemplaza.start + ins.len() + 1;
        self.entrada = Entrada { cursor: cursor.min(t.len()), texto: t, todo: false };
        self.sug_sel = 0;
        self.entrada_cambio();
        self.repintar();
    }

    /// Recientes que todavía existen (los que se borraron o movieron no se muestran).
    pub fn recientes_existentes(&self) -> Vec<PathBuf> {
        self.aj.recientes.iter().filter(|r| r.exists()).take(6).cloned().collect()
    }

    pub fn panel_visible(&self) -> bool {
        self.doc.is_some() && (self.aj.vista_actual().panel_estadisticas || self.panel_abierto || self.agregar.is_some())
    }

    /// Alto de las barras entre la barra de título y la tabla (según la vista).
    pub fn alto_barras_extra(&self) -> f32 {
        let v = self.aj.vista_actual();
        let mut n = 0.0;
        if self.doc.is_some() {
            if v.barra_celda {
                n += 1.0;
            }
            if v.barra_expresion {
                n += 1.0;
            }
            if self.aj.vista == Vista::Analista {
                n += 1.0;
            }
            if self.doc.as_ref().is_some_and(|d| d.hojas.len() > 1) {
                n += 1.0;
            }
        }
        (n * BARRA_EXTRA * self.e).round()
    }

    pub fn cambiar_vista(&mut self, v: Vista) {
        if self.aj.vista == v {
            return;
        }
        self.aj.vista = v;
        self.guardar_ajustes();
        self.medir_columnas();
    }

    pub fn cambiar_tam_texto(&mut self, d: f32) {
        let fabrica = crate::ajustes::AjustesVista::de_fabrica(self.aj.vista).tam_texto;
        let v = self.aj.vista_actual_mut();
        v.tam_texto = if d == 0.0 { fabrica } else { (v.tam_texto + d).clamp(9.0, 24.0) };
        self.guardar_ajustes();
        self.le.aligerar();
        self.medir_columnas();
    }

    // ───────────── Selección y navegación ─────────────

    /// Total de posiciones en la página actual y su inicio.
    pub fn pagina_actual(&self) -> (u64, u64) {
        match self.doc.as_ref() {
            Some(d) => {
                let r = d.rango_pagina(self.aj.navegacion);
                (r.start, r.end - r.start)
            }
            None => (0, 0),
        }
    }

    fn mover_sel(&mut self, df: i64, dc: i64, extender: bool) {
        let (ini, n) = self.pagina_actual();
        let Some(d) = self.doc.as_mut() else { return };
        let cols = d.datos.r().columnas();
        if n == 0 || cols == 0 {
            return;
        }
        // La selección va en posiciones absolutas; dentro de la página se acota.
        let mut s = d.sel;
        s.cursor.0 = s.cursor.0.clamp(ini, ini + n - 1);
        let f = (s.cursor.0 as i64 + df).clamp(ini as i64, (ini + n - 1) as i64) as u64;
        let c = (s.cursor.1 as i64 + dc).clamp(0, cols as i64 - 1) as usize;
        s.ir(f, c, extender);
        d.sel = s;
        d.geo.asegurar_visible(f - ini, c, n);
        self.repintar();
    }

    pub fn ir_a(&mut self, texto: &str) {
        let Some(d) = self.doc.as_mut() else { return };
        let mut partes = texto.split([',', ';', ' ']).filter(|s| !s.is_empty());
        let Some(Ok(fila)) = partes.next().map(|s| s.trim().parse::<u64>()) else {
            self.avisar("Escribe un número de fila, o fila,columna".into());
            return;
        };
        let col = partes.next().map(|s| {
            let s = s.trim();
            s.parse::<usize>().map(|c| c.saturating_sub(1)).unwrap_or_else(|_| {
                (0..d.datos.r().columnas()).find(|&c| d.datos.r().encabezado(c).eq_ignore_ascii_case(s)).unwrap_or(d.sel.cursor.1)
            })
        });
        let fila_datos = fila.saturating_sub(1);
        // Posición visible de esa fila de datos.
        let pos = match &d.visibles {
            Visibles::Todas => Some(fila_datos),
            Visibles::Lista(v) => v.iter().position(|&x| x == fila_datos).map(|p| p as u64),
        };
        let Some(pos) = pos.filter(|&p| p < d.total_visibles()) else {
            self.avisar(format!("La fila {fila} no está entre las visibles"));
            return;
        };
        let col = col.unwrap_or(d.sel.cursor.1).min(d.datos.r().columnas().saturating_sub(1));
        if let Navegacion::Paginas(n) = self.aj.navegacion {
            d.pagina = pos / n.max(1) as u64;
        }
        d.sel = Seleccion::una(pos, col);
        let r = d.rango_pagina(self.aj.navegacion);
        d.geo.asegurar_visible(pos - r.start, col, r.end - r.start);
        self.repintar();
    }

    /// Celdas seleccionadas como filas de texto (para copiar).
    fn filas_seleccion(&mut self) -> (Vec<String>, Vec<Vec<String>>, Vec<crate::tipos::Tipo>, Vec<u8>) {
        let Some(d) = self.doc.as_mut() else { return Default::default() };
        let (fr, cr) = d.sel.rango();
        let enc: Vec<String> = cr.clone().map(|c| d.datos.r().encabezado(c).to_string()).collect();
        let tipos = cr.clone().map(|c| d.tipos.tipo(c)).collect();
        let seps = cr.clone().map(|c| d.tipos.sep(c)).collect();
        let mut filas = Vec::new();
        for p in fr {
            let Some(r) = d.fila_de(p) else { continue };
            filas.push(cr.clone().map(|c| d.valor(r, c)).collect());
        }
        (enc, filas, tipos, seps)
    }

    pub fn copiar(&mut self, f: Formato) {
        let nombre = self.doc.as_ref().map(|d| copiar::nombre_tabla(&d.ruta)).unwrap_or_default();
        let (enc, filas, tipos, seps) = self.filas_seleccion();
        if filas.is_empty() {
            return;
        }
        let enc_ref: Vec<&str> = enc.iter().map(String::as_str).collect();
        // Copiar una sola celda en TSV: solo el valor, sin encabezado.
        let texto = if f == Formato::Tsv && filas.len() == 1 && enc.len() == 1 { filas[0][0].clone() } else { copiar::copiar(&enc_ref, &filas, &tipos, &seps, f, &nombre) };
        self.pendientes.push(Orden::Copiar { texto, filas: filas.len() as u64 });
    }

    /// Resumen de la selección (barra de estado).
    pub fn resumen_seleccion(&mut self) -> Option<estadisticas::Resumen> {
        let d = self.doc.as_mut()?;
        if d.sel.celdas() > 200_000 || d.sel.celdas() < 2 {
            return None;
        }
        let (fr, cr) = d.sel.rango();
        let mut vals = Vec::new();
        let sep = d.tipos.sep(cr.start);
        for p in fr {
            let Some(r) = d.fila_de(p) else { continue };
            for c in cr.clone() {
                vals.push(d.valor(r, c));
            }
        }
        Some(estadisticas::resumen(vals.iter().map(String::as_str), sep))
    }

    // ───────────── Edición ─────────────

    pub fn editable(&self) -> bool {
        self.doc.as_ref().is_some_and(|d| d.datos.r().editable())
    }

    pub fn alternar_candado(&mut self) {
        if !self.editable() {
            self.avisar("Solo lectura: Excel, Parquet y SQLite se abren solo para ver".into());
            return;
        }
        if let Foco::Celda { .. } = self.foco {
            self.confirmar_celda(0, 0);
        }
        let Some(d) = self.doc.as_mut() else { return };
        d.bloqueado = !d.bloqueado;
        let ahora_bloqueado = d.bloqueado;
        if ahora_bloqueado {
            if let Some(m) = self.guardar() {
                self.pendientes.push(Orden::Aviso(m));
            }
        }
        self.repintar();
    }

    /// Empieza a editar la celda del cursor (con `inicial` reemplaza el valor).
    pub fn editar_celda(&mut self, inicial: Option<&str>) {
        let Some(d) = self.doc.as_mut() else { return };
        if d.bloqueado || !d.datos.r().editable() {
            return;
        }
        let (p, col) = d.sel.cursor;
        let Some(fila) = d.fila_de(p) else { return };
        let valor = d.valor(fila, col);
        self.entrada = match inicial {
            Some(s) => Entrada::con(s, false),
            None => Entrada::con(&valor, false),
        };
        self.foco = Foco::Celda { fila, col };
        self.repintar();
    }

    /// Confirma la celda que se edita y mueve el cursor (`df`, `dc`).
    /// La celda, búsqueda o filtro que se estaba escribiendo se confirma (al ir a otra parte).
    pub fn soltar_entrada(&mut self) {
        match self.foco {
            Foco::Celda { .. } => self.confirmar_celda(0, 0),
            Foco::Buscar => {
                self.aplicar_busqueda();
                self.foco = Foco::Tabla;
            }
            Foco::IrA => self.foco = Foco::Tabla,
            Foco::Expresion => {
                self.aplicar_expresion();
                self.foco = Foco::Tabla;
            }
            _ => {}
        }
    }

    pub fn confirmar_celda(&mut self, df: i64, dc: i64) {
        let Foco::Celda { fila, col } = self.foco else { return };
        self.foco = Foco::Tabla;
        let nuevo = std::mem::take(&mut self.entrada).texto;
        let Some(d) = self.doc.as_mut() else { return };
        if let Some(dia) = d.datos.dialecto() {
            if !crate::texto::cabe(&nuevo, dia.codificacion) {
                self.pendientes.push(Orden::Aviso("Ese texto tiene caracteres que no caben en un archivo ANSI (Windows-1252), como emojis u otros alfabetos. No se cambió la celda.".into()));
                self.repintar();
                return;
            }
        }
        let antes = d.valor(fila, col);
        d.ediciones.poner(fila, col, antes, nuevo);
        self.tras_editar();
        self.mover_sel(df, dc, false);
    }

    fn tras_editar(&mut self) {
        let Some(d) = self.doc.as_ref() else { return };
        // En memoria se guarda solo a los 0,7 s; por partes, al cerrar el candado, al salir o con Ctrl + S.
        if matches!(d.datos, Datos::Memoria(_)) {
            unsafe { SetTimer(self.hwnd, T_GUARDAR, 700, None) };
        }
        self.repintar();
    }

    fn vaciar_seleccion(&mut self) {
        let Some(d) = self.doc.as_mut() else { return };
        if d.bloqueado || !d.datos.r().editable() {
            return;
        }
        if d.sel.celdas() > TOPE_VACIAR {
            self.avisar("Son demasiadas celdas para vaciar de una vez (máximo 1.000.000)".into());
            return;
        }
        let (fr, cr) = d.sel.rango();
        let mut cambios = Vec::new();
        for p in fr {
            let Some(r) = d.fila_de(p) else { continue };
            for c in cr.clone() {
                let antes = d.valor(r, c);
                cambios.push(guardar::Cambio { fila: r, col: c, antes, despues: String::new() });
            }
        }
        d.ediciones.poner_varios(cambios);
        self.tras_editar();
    }

    fn deshacer(&mut self, rehacer: bool) {
        let Some(d) = self.doc.as_mut() else { return };
        if d.bloqueado {
            return;
        }
        let r = if rehacer { d.ediciones.rehacer() } else { d.ediciones.deshacer() };
        if let Some((fila, col)) = r {
            let pos = match &d.visibles {
                Visibles::Todas => Some(fila),
                Visibles::Lista(v) => v.iter().position(|&x| x == fila).map(|p| p as u64),
            };
            if let Some(p) = pos {
                d.sel = Seleccion::una(p, col);
            }
            self.tras_editar();
        }
    }

    // ───────────── Teclado ─────────────

    fn tecla(&mut self, vk: u16) -> bool {
        let (ctrl, mayus) = (self.ctrl(), self.mayus());
        let alt = tecla_apretada(VK_MENU);
        self.parpadeo = true;
        // Paneles por encima de todo.
        if vk == VK_ESCAPE && (self.ajustes_abiertos || self.atajos_abiertos) {
            self.ajustes_abiertos = false;
            self.atajos_abiertos = false;
            self.repintar();
            return true;
        }
        if vk == VK_F1 {
            self.atajos_abiertos = !self.atajos_abiertos;
            self.repintar();
            return true;
        }
        if ctrl && vk == VK_OEM_COMMA {
            self.ajustes_abiertos = !self.ajustes_abiertos;
            self.scroll_ajustes = 0.0;
            self.repintar();
            return true;
        }
        if ctrl && vk == 0x4E /* N */ {
            self.soltar_entrada();
            self.alternar_agregar();
            return true;
        }
        // Esc en la tabla cierra primero el filtro de columna y la búsqueda; después, el formulario.
        let sin_otro = self.doc.as_ref().is_none_or(|d| d.filtro.is_none()) && !self.buscar_visible;
        if vk == VK_ESCAPE && self.foco == Foco::Tabla && self.agregar.is_some() && sin_otro {
            self.cerrar_agregar();
            return true;
        }
        // Entradas de texto.
        if self.foco != Foco::Tabla {
            return self.tecla_entrada(vk, ctrl, mayus);
        }
        if ctrl {
            let hecho = match vk {
                0x4F /* O */ => {
                    self.pendientes.push(Orden::Dialogo);
                    true
                }
                0x57 /* W */ => {
                    let k = self.pos_pestana;
                    self.cerrar_pestana(k);
                    true
                }
                VK_TAB | VK_NEXT | VK_PRIOR => {
                    let n = crate::pestanas::total(&self.doc, &self.otras);
                    if n > 1 {
                        let atras = (vk == VK_TAB && mayus) || vk == VK_PRIOR;
                        let k = if atras { (self.pos_pestana + n - 1) % n } else { (self.pos_pestana + 1) % n };
                        self.cambiar_pestana(k);
                    }
                    true
                }
                0x53 /* S */ => {
                    if let Some(m) = self.guardar() {
                        self.pendientes.push(Orden::Aviso(m));
                    } else {
                        self.avisar("Guardado".into());
                    }
                    true
                }
                0x46 /* F */ if mayus => {
                    if let Some(d) = self.doc.as_ref() {
                        let c = d.sel.cursor.1;
                        self.abrir_filtro(c);
                    }
                    true
                }
                0x46 /* F */ => {
                    self.buscar_visible = true;
                    let actual = self.doc.as_ref().map(|d| d.consulta.busqueda.clone()).unwrap_or_default();
                    self.entrada = Entrada::con(&actual, true);
                    self.foco = Foco::Buscar;
                    true
                }
                0x47 /* G */ => {
                    self.entrada = Entrada::default();
                    self.foco = Foco::IrA;
                    true
                }
                0x4C /* L */ if mayus => {
                    self.quitar_filtros();
                    true
                }
                0x49 /* I */ => {
                    self.panel_abierto = !self.panel_abierto;
                    if self.panel_abierto && self.doc.as_ref().is_some_and(|d| d.perfil.is_none()) {
                        self.pedir_perfil(true);
                    }
                    true
                }
                0x43 /* C */ => {
                    if mayus {
                        let (x, y) = self.punto_menu();
                        self.pendientes.push(Orden::Menu {
                            tipo: TipoMenu::CopiarComo,
                            opciones: vec![(1, "Copiar como Markdown".into(), true), (2, "Copiar como JSON".into(), true), (3, "Copiar como SQL INSERT".into(), true), (4, "Copiar como TSV (con encabezado)".into(), true)],
                            x,
                            y,
                        });
                    } else {
                        self.copiar(Formato::Tsv);
                    }
                    true
                }
                0x45 /* E */ => {
                    self.alternar_candado();
                    true
                }
                0x5A /* Z */ => {
                    self.deshacer(false);
                    true
                }
                0x59 /* Y */ => {
                    self.deshacer(true);
                    true
                }
                0x41 /* A */ => {
                    let (ini, n) = self.pagina_actual();
                    if let Some(d) = self.doc.as_mut() {
                        let cols = d.datos.r().columnas();
                        if n > 0 && cols > 0 {
                            d.sel = Seleccion { ancla: (ini, 0), cursor: (ini + n - 1, cols - 1) };
                        }
                    }
                    true
                }
                0x31..=0x33 /* 1 2 3 */ => {
                    self.cambiar_vista(Vista::TODAS[(vk - 0x31) as usize]);
                    true
                }
                VK_OEM_PLUS | VK_ADD => {
                    self.cambiar_tam_texto(1.0);
                    true
                }
                VK_OEM_MINUS | VK_SUBTRACT => {
                    self.cambiar_tam_texto(-1.0);
                    true
                }
                0x30 | VK_NUMPAD0 => {
                    self.cambiar_tam_texto(0.0);
                    true
                }
                VK_SPACE => {
                    let (ini, n) = self.pagina_actual();
                    if let Some(d) = self.doc.as_mut() {
                        let c = d.sel.cursor.1;
                        if n > 0 {
                            d.sel = Seleccion { ancla: (ini, c), cursor: (ini + n - 1, c) };
                        }
                    }
                    true
                }
                VK_HOME => {
                    self.mover_sel(i64::MIN / 2, i64::MIN / 2, mayus);
                    true
                }
                VK_END => {
                    self.mover_sel(i64::MAX / 2, i64::MAX / 2, mayus);
                    true
                }
                VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT => {
                    let g = i64::MAX / 2;
                    match vk {
                        VK_UP => self.mover_sel(-g, 0, mayus),
                        VK_DOWN => self.mover_sel(g, 0, mayus),
                        VK_LEFT => self.mover_sel(0, -g, mayus),
                        _ => self.mover_sel(0, g, mayus),
                    }
                    true
                }
                _ => false,
            };
            self.repintar();
            return hecho;
        }
        if alt && (vk == VK_LEFT || vk == VK_RIGHT) {
            self.cambiar_pagina(if vk == VK_LEFT { -1 } else { 1 });
            return true;
        }
        let pagina_filas = self.doc.as_ref().map(|d| (d.geo.alto_cuerpo() / d.geo.alto_fila.max(1.0)).floor().max(1.0) as i64).unwrap_or(10);
        match vk {
            VK_UP => self.mover_sel(-1, 0, mayus),
            VK_DOWN => self.mover_sel(1, 0, mayus),
            VK_LEFT => self.mover_sel(0, -1, mayus),
            VK_RIGHT => self.mover_sel(0, 1, mayus),
            VK_TAB => self.mover_sel(0, if mayus { -1 } else { 1 }, false),
            VK_PRIOR => self.mover_sel(-pagina_filas, 0, mayus),
            VK_NEXT => self.mover_sel(pagina_filas, 0, mayus),
            VK_HOME => self.mover_sel(0, i64::MIN / 2, mayus),
            VK_END => self.mover_sel(0, i64::MAX / 2, mayus),
            VK_SPACE if mayus => {
                if let Some(d) = self.doc.as_mut() {
                    let cols = d.datos.r().columnas();
                    let f = d.sel.cursor.0;
                    if cols > 0 {
                        d.sel = Seleccion { ancla: (f, 0), cursor: (f, cols - 1) };
                    }
                }
                self.repintar();
            }
            VK_F2 | VK_RETURN => {
                if self.doc.as_ref().is_some_and(|d| !d.bloqueado) {
                    self.editar_celda(None);
                } else if vk == VK_RETURN {
                    self.mover_sel(1, 0, false);
                } else {
                    self.avisar("Abre el candado (Ctrl + E) para editar".into());
                }
            }
            VK_DELETE => self.vaciar_seleccion(),
            VK_F3 => self.siguiente_coincidencia(!mayus),
            VK_F5 => self.recargar(),
            VK_ESCAPE => {
                if self.doc.as_ref().is_some_and(|d| d.filtro.is_some()) {
                    if let Some(d) = self.doc.as_mut() {
                        d.filtro = None;
                    }
                } else if self.buscar_visible {
                    self.buscar_visible = false;
                }
                self.repintar();
            }
            _ => return false,
        }
        true
    }

    fn tecla_entrada(&mut self, vk: u16, ctrl: bool, mayus: bool) -> bool {
        if self.foco == Foco::Agregar && self.tecla_agregar(vk, ctrl, mayus) {
            return true;
        }
        if let Some(s) = self.sugerencias_expr() {
            let n = s.opciones.len();
            let escrito = !self.entrada.texto[s.reemplaza.clone()].trim_matches('"').is_empty();
            match vk {
                VK_DOWN => {
                    self.sug_sel = (self.sug_sel + 1) % n;
                    self.repintar();
                    return true;
                }
                VK_UP => {
                    self.sug_sel = (self.sug_sel + n - 1) % n;
                    self.repintar();
                    return true;
                }
                VK_TAB => {
                    self.aceptar_sugerencia(self.sug_sel);
                    return true;
                }
                VK_RETURN if escrito => {
                    self.aceptar_sugerencia(self.sug_sel);
                    return true;
                }
                _ => {}
            }
        }
        match vk {
            VK_LEFT => self.entrada.mover(-1),
            VK_RIGHT => self.entrada.mover(1),
            VK_HOME => {
                self.entrada.cursor = 0;
                self.entrada.todo = false;
            }
            VK_END => {
                self.entrada.cursor = self.entrada.texto.len();
                self.entrada.todo = false;
            }
            VK_BACK => {
                self.entrada.borrar_atras();
                self.entrada_cambio();
            }
            VK_DELETE => {
                self.entrada.borrar_adelante();
                self.entrada_cambio();
            }
            VK_ESCAPE => {
                match self.foco {
                    Foco::Buscar => {
                        self.entrada = Entrada::default();
                        self.aplicar_busqueda();
                        self.buscar_visible = false;
                    }
                    Foco::FiltroContiene | Foco::FiltroMin | Foco::FiltroMax => {
                        if let Some(d) = self.doc.as_mut() {
                            d.filtro = None;
                        }
                    }
                    _ => {}
                }
                self.foco = Foco::Tabla;
                self.entrada = Entrada::default();
            }
            VK_RETURN | VK_TAB => match self.foco {
                Foco::Celda { .. } => {
                    if vk == VK_TAB {
                        self.confirmar_celda(0, if mayus { -1 } else { 1 });
                    } else {
                        self.confirmar_celda(1, 0);
                    }
                }
                Foco::Buscar => {
                    self.aplicar_busqueda();
                    self.foco = Foco::Tabla;
                }
                Foco::IrA => {
                    let t = std::mem::take(&mut self.entrada).texto;
                    self.foco = Foco::Tabla;
                    self.ir_a(&t);
                }
                Foco::Expresion => {
                    self.aplicar_expresion();
                    self.foco = Foco::Tabla;
                }
                Foco::FiltroContiene | Foco::FiltroMin | Foco::FiltroMax => {
                    if vk == VK_TAB {
                        self.siguiente_campo_filtro();
                    } else {
                        self.aplicar_filtro_ui();
                    }
                }
                Foco::Tabla | Foco::Agregar => {}
            },
            0x41 /* A */ if ctrl => self.entrada.todo = true,
            0x56 /* V */ if ctrl => {
                if let Some(t) = portapapeles::texto(self.hwnd) {
                    let t = if matches!(self.foco, Foco::Celda { .. }) { t.trim_end_matches(['\n', '\r']).to_string() } else { t.replace(['\n', '\r'], " ") };
                    self.entrada.insertar(&t);
                    self.entrada_cambio();
                }
            }
            0x43 /* C */ if ctrl => {
                let _ = portapapeles::poner_texto(self.hwnd, &self.entrada.texto);
            }
            _ => return false,
        }
        self.repintar();
        true
    }

    /// La entrada cambió: la búsqueda se aplica al escribir.
    fn entrada_cambio(&mut self) {
        match self.foco {
            Foco::Buscar => self.aplicar_busqueda(),
            Foco::FiltroContiene | Foco::FiltroMin | Foco::FiltroMax => self.copiar_entrada_a_filtro(),
            Foco::Expresion => {
                self.sug_sel = 0;
                if let Some(d) = self.doc.as_mut() {
                    d.expresion = self.entrada.clone();
                    d.error_expr = None;
                }
            }
            Foco::Agregar => self.guardar_entrada_agregar(),
            _ => {}
        }
    }

    fn caracter(&mut self, c: u16) {
        let Some(ch) = char::from_u32(c as u32) else { return };
        if ch.is_control() {
            return;
        }
        if self.caracter_agregar(ch) {
            self.repintar();
            return;
        }
        if self.foco == Foco::Tabla {
            // Escribir con el candado abierto empieza a editar la celda.
            if self.doc.as_ref().is_some_and(|d| !d.bloqueado) && !self.ctrl() {
                self.editar_celda(Some(""));
            } else {
                return;
            }
        }
        self.entrada.insertar(&ch.to_string());
        self.entrada_cambio();
        self.repintar();
    }

    fn siguiente_coincidencia(&mut self, adelante: bool) {
        let Some(d) = self.doc.as_mut() else { return };
        if d.consulta.busqueda.is_empty() {
            return;
        }
        let total = d.total_visibles();
        if total == 0 {
            return;
        }
        let f = d.sel.cursor.0;
        let nf = if adelante { (f + 1) % total } else { (f + total - 1) % total };
        let busq = expresion::normalizar(&d.consulta.busqueda);
        let cols = d.datos.r().columnas();
        let r = d.fila_de(nf).unwrap_or(0);
        let col = (0..cols).find(|&c| expresion::normalizar(&d.valor(r, c)).contains(&busq)).unwrap_or(0);
        d.sel = Seleccion::una(nf, col);
        let rp = d.rango_pagina(self.aj.navegacion);
        if let Navegacion::Paginas(n) = self.aj.navegacion {
            d.pagina = nf / n.max(1) as u64;
        }
        let rp2 = d.rango_pagina(self.aj.navegacion);
        let _ = rp;
        d.geo.asegurar_visible(nf - rp2.start, col, rp2.end - rp2.start);
        self.repintar();
    }

    pub fn cambiar_pagina(&mut self, delta: i64) {
        let Navegacion::Paginas(n) = self.aj.navegacion else { return };
        let Some(d) = self.doc.as_mut() else { return };
        let total = rejilla::paginas(n, d.total_visibles()) as i64;
        d.pagina = (d.pagina as i64 + delta).clamp(0, total - 1) as u64;
        d.geo.scroll.1 = 0.0;
        let ini = d.rango_pagina(self.aj.navegacion).start;
        d.sel = Seleccion::una(ini, d.sel.cursor.1);
        self.repintar();
    }

    fn temporizador(&mut self, id: usize) {
        match id {
            T_GUARDAR => {
                unsafe { KillTimer(self.hwnd, T_GUARDAR) };
                if let Some(m) = self.guardar() {
                    self.pendientes.push(Orden::Aviso(m));
                }
            }
            T_PARPADEO => {
                if self.foco != Foco::Tabla {
                    self.parpadeo = !self.parpadeo;
                    self.repintar();
                }
                if self.resaltar.is_some_and(|(_, t)| t.elapsed() >= RESALTE) {
                    self.resaltar = None;
                    self.repintar();
                }
            }
            T_AVISO => {
                unsafe { KillTimer(self.hwnd, T_AVISO) };
                self.aviso = None;
                self.repintar();
            }
            _ => {}
        }
    }

    // ───────────── Ratón ─────────────

    pub fn zona_en(&self, x: f32, y: f32) -> Option<Zona> {
        self.zonas.iter().rev().find(|(r, _)| r.tiene(x, y)).map(|(_, z)| *z)
    }

    fn golpe_ventana(&self, x: f32, y: f32) -> u32 {
        let e = self.e;
        let b = (6.0 * e).round();
        let (w, h) = (self.w as f32, self.h as f32);
        if unsafe { IsZoomed(self.hwnd) } == 0 {
            let (iz, de, ar, ab) = (x < b, x >= w - b, y < b, y >= h - b);
            match (iz, de, ar, ab) {
                (true, _, true, _) => return HTTOPLEFT,
                (_, true, true, _) => return HTTOPRIGHT,
                (true, _, _, true) => return HTBOTTOMLEFT,
                (_, true, _, true) => return HTBOTTOMRIGHT,
                (true, ..) => return HTLEFT,
                (_, true, ..) => return HTRIGHT,
                (_, _, true, _) => return HTTOP,
                (.., true) => return HTBOTTOM,
                _ => {}
            }
        }
        match self.zona_en(x, y) {
            Some(Zona::Titulo) | None if y < (BARRA * e).round() && !self.ajustes_abiertos && !self.atajos_abiertos => HTCAPTION,
            _ => HTCLIENT,
        }
    }

    fn cursor(&self) -> windows_sys::core::PCWSTR {
        match (self.arrastre, self.sobre) {
            (Some(Arrastre::Columna { .. }), _) | (_, Some(Zona::BordeCol(_))) => IDC_SIZEWE,
            (_, Some(Zona::Buscar | Zona::Expresion | Zona::FiltroContiene | Zona::FiltroMin | Zona::FiltroMax)) => IDC_IBEAM,
            _ => IDC_ARROW,
        }
    }

    fn punto_menu(&self) -> (i32, i32) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut pt) };
        (pt.x, pt.y)
    }

    fn mover_raton(&mut self, x: f32, y: f32) {
        let z = self.zona_en(x, y);
        if z != self.sobre {
            self.sobre = z;
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut tme) };
            self.repintar();
        }
        let Some(a) = self.arrastre else { return };
        let (ini, n) = self.pagina_actual();
        let Some(d) = self.doc.as_mut() else { return };
        match a {
            Arrastre::Seleccion => {
                let f = d.geo.fila_en(y.clamp(d.geo.area.y + d.geo.alto_enc, d.geo.area.y + d.geo.area.h - 1.0), n);
                let c = d.geo.col_en(x.clamp(d.geo.area.x + d.geo.ancho_numeros, d.geo.area.x + d.geo.area.w - 1.0));
                if let (Some(f), Some(c)) = (f, c) {
                    d.sel.ir(ini + f, c, true);
                }
                // Arrastrar fuera desplaza.
                if y > d.geo.area.y + d.geo.area.h {
                    d.geo.scroll.1 += d.geo.alto_fila;
                } else if y < d.geo.area.y + d.geo.alto_enc {
                    d.geo.scroll.1 -= d.geo.alto_fila;
                }
                d.geo.acotar(n);
            }
            Arrastre::Columna { col, x0, ancho0 } => {
                if let Some(w) = d.geo.anchos.get_mut(col) {
                    *w = (ancho0 + x - x0).max(36.0 * self.e).round();
                }
            }
            Arrastre::BarraV { y0, s0 } => {
                let alto = d.geo.alto_cuerpo();
                let total_h = n as f32 * d.geo.alto_fila;
                if total_h > alto {
                    d.geo.scroll.1 = s0 + (y - y0) * total_h / alto;
                    d.geo.acotar(n);
                }
            }
            Arrastre::BarraH { x0, s0 } => {
                let ancho = d.geo.area.w;
                let total_w = d.geo.ancho_total();
                if total_w > ancho {
                    d.geo.scroll.0 = s0 + (x - x0) * total_w / ancho;
                    d.geo.acotar(n);
                }
            }
        }
        self.repintar();
    }

    fn presionar(&mut self, x: f32, y: f32, doble: bool) {
        let z = self.zona_en(x, y);
        // Clic fuera de una entrada la cierra.
        if let Some(Zona::Sugerencia(i)) = z {
            self.aceptar_sugerencia(i);
            return;
        }
        if !matches!(z, Some(Zona::Buscar | Zona::Expresion | Zona::FiltroContiene | Zona::FiltroMin | Zona::FiltroMax)) {
            let en_formulario = matches!(z, Some(Zona::Agregar(_)));
            if !en_formulario {
                if self.foco == Foco::Agregar {
                    self.guardar_entrada_agregar();
                    self.foco = Foco::Tabla;
                    self.entrada = Entrada::default();
                }
                if let Some(m) = self.agregar.as_mut() {
                    m.calendario = None;
                }
            }
            self.soltar_entrada();
        }
        let (ini, n) = self.pagina_actual();
        let mayus = self.mayus();
        match z {
            Some(Zona::Min) => self.pendientes.push(Orden::Minimizar),
            Some(Zona::Max) => self.pendientes.push(Orden::MaxRestaurar),
            Some(Zona::Cerrar) => self.pendientes.push(Orden::Cerrar),
            Some(Zona::Vista(v)) => self.cambiar_vista(v),
            Some(Zona::Candado) => self.alternar_candado(),
            Some(Zona::Agregar(za)) => self.clic_agregar(za),
            Some(Zona::AbrirArchivo) => self.pendientes.push(Orden::Dialogo),
            Some(Zona::Pestana(k)) => self.cambiar_pestana(k),
            Some(Zona::CerrarPestana(k)) => self.cerrar_pestana(k),
            Some(Zona::Reciente(i)) => {
                if let Some(r) = self.recientes_existentes().get(i).cloned() {
                    self.abrir(&r);
                }
            }
            Some(Zona::Ajustes) => {
                self.ajustes_abiertos = !self.ajustes_abiertos;
                self.scroll_ajustes = 0.0;
            }
            Some(Zona::BuscarIcono) => {
                self.buscar_visible = true;
                let actual = self.doc.as_ref().map(|d| d.consulta.busqueda.clone()).unwrap_or_default();
                self.entrada = Entrada::con(&actual, true);
                self.foco = Foco::Buscar;
            }
            Some(Zona::BuscarLimpiar) => {
                self.entrada = Entrada::default();
                self.foco = Foco::Tabla;
                self.buscar_visible = false;
                if let Some(d) = self.doc.as_mut() {
                    d.consulta.busqueda.clear();
                }
                self.ejecutar_consulta();
            }
            Some(Zona::Buscar) => {
                if self.foco != Foco::Buscar {
                    let actual = self.doc.as_ref().map(|d| d.consulta.busqueda.clone()).unwrap_or_default();
                    self.entrada = Entrada::con(&actual, false);
                    self.foco = Foco::Buscar;
                }
            }
            Some(Zona::Expresion) => {
                if self.foco != Foco::Expresion {
                    self.entrada = self.doc.as_ref().map(|d| d.expresion.clone()).unwrap_or_default();
                    self.foco = Foco::Expresion;
                }
            }
            Some(Zona::PanelCerrar) => {
                if self.aj.vista_actual().panel_estadisticas {
                    self.aj.vista_actual_mut().panel_estadisticas = false;
                    self.guardar_ajustes();
                }
                self.panel_abierto = false;
            }
            Some(Zona::Chip(i)) => {
                if let Some(d) = self.doc.as_mut() {
                    if i < d.consulta.filtros.len() {
                        if matches!(d.consulta.filtros[i], Filtro::Expresion(_)) {
                            d.expresion = Entrada::default();
                        }
                        d.consulta.filtros.remove(i);
                    } else {
                        d.consulta.busqueda.clear();
                        self.buscar_visible = false;
                    }
                }
                self.ejecutar_consulta();
            }
            Some(Zona::QuitarFiltros) => self.quitar_filtros(),
            Some(Zona::PagAnt) => self.cambiar_pagina(-1),
            Some(Zona::PagSig) => self.cambiar_pagina(1),
            Some(Zona::Hoja(i)) => self.cambiar_hoja(i),
            Some(Zona::EstadoDelim) => {
                let (x, y) = self.punto_menu();
                let actual = self.doc.as_ref().and_then(|d| d.datos.dialecto()).map(|d| d.delimitador).unwrap_or(b',');
                let op = |id: u32, n: &str, b: u8| (id, format!("{}{n}", if b == actual { "• " } else { "" }), true);
                let opciones = vec![op(1, "Coma ( , )", b','), op(2, "Punto y coma ( ; )", b';'), op(3, "Tabulación", b'\t'), op(4, "Barra ( | )", b'|'), (0, String::new(), true), (5, "Primera fila es encabezado".into(), true)];
                self.pendientes.push(Orden::Menu { tipo: TipoMenu::Delimitador, opciones, x, y });
            }
            Some(Zona::EstadoCodif) => {
                let (x, y) = self.punto_menu();
                let opciones = vec![(1, "UTF-8".into(), true), (2, "UTF-8 con BOM".into(), true), (3, "ANSI (Windows-1252)".into(), true), (4, "UTF-16 LE".into(), true), (5, "UTF-16 BE".into(), true)];
                self.pendientes.push(Orden::Menu { tipo: TipoMenu::Codificacion, opciones, x, y });
            }
            Some(Zona::Encabezado(c)) => {
                if let Some(d) = self.doc.as_mut() {
                    d.sel.cursor.1 = c;
                }
                self.ordenar(c);
            }
            Some(Zona::FiltroCol(c)) => self.abrir_filtro(c),
            Some(Zona::BordeCol(c)) => {
                if doble {
                    self.medir_columnas();
                } else if let Some(d) = self.doc.as_ref() {
                    self.arrastre = Some(Arrastre::Columna { col: c, x0: x, ancho0: d.geo.anchos.get(c).copied().unwrap_or(100.0) });
                }
            }
            Some(Zona::Esquina) => {
                if let Some(d) = self.doc.as_mut() {
                    let cols = d.datos.r().columnas();
                    if n > 0 && cols > 0 {
                        d.sel = Seleccion { ancla: (ini, 0), cursor: (ini + n - 1, cols - 1) };
                    }
                }
            }
            Some(Zona::NumFila) => {
                if let Some(d) = self.doc.as_mut() {
                    if let Some(f) = d.geo.fila_en(y, n) {
                        let cols = d.datos.r().columnas();
                        if mayus {
                            d.sel.ancla.1 = 0;
                            d.sel.ir(ini + f, cols.saturating_sub(1), true);
                        } else {
                            d.sel = Seleccion { ancla: (ini + f, 0), cursor: (ini + f, cols.saturating_sub(1)) };
                        }
                    }
                }
            }
            Some(Zona::Celdas) => {
                if let Some(d) = self.doc.as_mut() {
                    if let (Some(f), Some(c)) = (d.geo.fila_en(y, n), d.geo.col_en(x)) {
                        if doble && d.sel.cursor == (ini + f, c) {
                            if d.bloqueado {
                                self.avisar("Abre el candado (Ctrl + E) para editar".into());
                            } else {
                                self.editar_celda(None);
                            }
                        } else {
                            d.sel.ir(ini + f, c, mayus);
                            self.arrastre = Some(Arrastre::Seleccion);
                        }
                    }
                }
            }
            Some(Zona::BarraV) => {
                if let Some(d) = self.doc.as_ref() {
                    self.arrastre = Some(Arrastre::BarraV { y0: y, s0: d.geo.scroll.1 });
                }
            }
            Some(Zona::BarraH) => {
                if let Some(d) = self.doc.as_ref() {
                    self.arrastre = Some(Arrastre::BarraH { x0: x, s0: d.geo.scroll.0 });
                }
            }
            Some(z @ (Zona::FiltroContiene | Zona::FiltroMin | Zona::FiltroMax | Zona::FiltroValor(_) | Zona::FiltroTodos | Zona::FiltroAplicar | Zona::FiltroQuitar | Zona::FiltroFondo)) => {
                self.clic_filtro(z);
            }
            Some(Zona::Ajuste(a)) => crate::paneles::ejecutar_ajuste(self, a, x),
            Some(Zona::AjustesCerrar) => self.ajustes_abiertos = false,
            Some(Zona::AjustesFondo) => {}
            Some(Zona::AyudaFondo) => self.atajos_abiertos = false,
            _ => {
                // Clic fuera del panel de filtro lo cierra.
                if let Some(d) = self.doc.as_mut() {
                    d.filtro = None;
                }
                if self.ajustes_abiertos && !matches!(z, Some(Zona::Ajuste(_))) {
                    self.ajustes_abiertos = false;
                }
            }
        }
        let en_filtro = matches!(
            z,
            Some(Zona::FiltroCol(_) | Zona::FiltroContiene | Zona::FiltroMin | Zona::FiltroMax | Zona::FiltroValor(_) | Zona::FiltroTodos | Zona::FiltroAplicar | Zona::FiltroQuitar | Zona::FiltroFondo)
        );
        if !en_filtro {
            if let Some(d) = self.doc.as_mut() {
                d.filtro = None;
            }
        }
        self.ultimo_clic = (Instant::now(), x, y);
        self.repintar();
    }

    fn soltar(&mut self, _x: f32, _y: f32) {
        self.arrastre = None;
        self.repintar();
    }

    fn clic_derecho(&mut self, x: f32, y: f32) {
        let z = self.zona_en(x, y);
        let (px, py) = self.punto_menu();
        match z {
            Some(Zona::Encabezado(c)) | Some(Zona::FiltroCol(c)) => {
                let filtrada = self.doc.as_ref().is_some_and(|d| d.consulta.filtros.iter().any(|f| f.columna() == Some(c)));
                let opciones = vec![
                    (1, "Ordenar de menor a mayor".into(), true),
                    (2, "Ordenar de mayor a menor".into(), true),
                    (3, "Quitar el orden".into(), true),
                    (0, String::new(), true),
                    (4, "Filtrar…".into(), true),
                    (5, "Quitar el filtro de esta columna".into(), filtrada),
                    (0, String::new(), true),
                    (6, "Estadísticas de la columna".into(), true),
                    (7, "Ancho automático".into(), true),
                ];
                self.pendientes.push(Orden::Menu { tipo: TipoMenu::Encabezado(c), opciones, x: px, y: py });
            }
            Some(Zona::Celdas) | Some(Zona::NumFila) => {
                let opciones = vec![(4, "Copiar como TSV (con encabezado)".into(), true), (1, "Copiar como Markdown".into(), true), (2, "Copiar como JSON".into(), true), (3, "Copiar como SQL INSERT".into(), true)];
                self.pendientes.push(Orden::Menu { tipo: TipoMenu::CopiarComo, opciones, x: px, y: py });
            }
            _ => {}
        }
    }

    fn elegido(&mut self, tipo: TipoMenu, id: u32) {
        match tipo {
            TipoMenu::CopiarComo => self.copiar(match id {
                1 => Formato::Markdown,
                2 => Formato::Json,
                3 => Formato::Sql,
                _ => Formato::Tsv,
            }),
            TipoMenu::Encabezado(c) => match id {
                1 | 2 => {
                    if let Some(d) = self.doc.as_mut() {
                        d.consulta.orden = Some((c, if id == 1 { Sentido::Asc } else { Sentido::Desc }));
                    }
                    self.ejecutar_consulta();
                }
                3 => {
                    if let Some(d) = self.doc.as_mut() {
                        d.consulta.orden = None;
                    }
                    self.ejecutar_consulta();
                }
                4 => self.abrir_filtro(c),
                5 => self.quitar_filtro_col(c),
                6 => {
                    if let Some(d) = self.doc.as_mut() {
                        d.sel.cursor.1 = c;
                    }
                    self.panel_abierto = true;
                    if self.doc.as_ref().is_some_and(|d| d.perfil.is_none()) {
                        self.pedir_perfil(true);
                    }
                }
                7 => self.medir_columnas(),
                _ => {}
            },
            TipoMenu::Delimitador => match id {
                1..=4 => {
                    let b = [b',', b';', b'\t', b'|'][id as usize - 1];
                    self.releer_con(|d| d.delimitador = b);
                }
                5 => self.releer_con(|d| d.encabezado = !d.encabezado),
                _ => {}
            },
            TipoMenu::Codificacion => {
                use crate::dialecto::Codificacion as C;
                let c = [C::Utf8, C::Utf8Bom, C::Windows1252, C::Utf16Le, C::Utf16Be][(id as usize).clamp(1, 5) - 1];
                self.releer_con(|d| d.codificacion = c);
            }
        }
        self.repintar();
    }

    fn rueda(&mut self, d: f32, horizontal: bool, x: f32, y: f32) {
        if self.ctrl() && !horizontal {
            self.cambiar_tam_texto(d.signum());
            return;
        }
        if self.ajustes_abiertos {
            self.scroll_ajustes = (self.scroll_ajustes - d * 60.0 * self.e).max(0.0);
            self.repintar();
            return;
        }
        if let Some(z) = self.zona_en(x, y) {
            if matches!(z, Zona::Agregar(_)) && self.agregar.is_some() {
                self.rueda_agregar(d);
                return;
            }
            if matches!(z, Zona::FiltroValor(_) | Zona::FiltroFondo | Zona::FiltroTodos) {
                if let Some(f) = self.doc.as_mut().and_then(|d| d.filtro.as_mut()) {
                    f.scroll = (f.scroll - d * 3.0).max(0.0);
                }
                self.repintar();
                return;
            }
        }
        let (_, n) = self.pagina_actual();
        let (e, mayus) = (self.e, self.mayus());
        let Some(doc) = self.doc.as_mut() else { return };
        if horizontal {
            doc.geo.scroll.0 += d * 80.0 * e;
        } else if mayus {
            doc.geo.scroll.0 -= d * 80.0 * e;
        } else {
            doc.geo.scroll.1 -= d * doc.geo.alto_fila * 3.0;
        }
        doc.geo.acotar(n);
        self.repintar();
    }

    pub fn presentar(&mut self, hdc: HDC) {
        let (w, h) = (self.lienzo.width() as i32, self.lienzo.height() as i32);
        let datos = self.lienzo.data_mut();
        for px in datos.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..unsafe { std::mem::zeroed() }
            },
            bmiColors: [unsafe { std::mem::zeroed() }],
        };
        unsafe { SetDIBitsToDevice(hdc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, datos.as_ptr().cast(), &bmi, DIB_RGB_COLORS) };
    }
}

/// Tamaño de archivo legible: 12,4 KB, 3,1 MB…
pub fn tam_legible(b: u64) -> String {
    let (v, u) = if b >= 1 << 30 {
        (b as f64 / (1u64 << 30) as f64, "GB")
    } else if b >= 1 << 20 {
        (b as f64 / (1u64 << 20) as f64, "MB")
    } else if b >= 1 << 10 {
        (b as f64 / 1024.0, "KB")
    } else {
        return format!("{b} B");
    };
    format!("{} {u}", format!("{v:.1}").replace('.', ","))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn zoom_justo_no_pasa_85() {
        let trabajo = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1040.0 };
        let r = zoom_justo((5000.0, 5000.0), Rect { x: 10.0, y: 10.0, w: 960.0, h: 600.0 }, trabajo);
        assert_eq!((r.w, r.h), (1632.0, 884.0));
        assert_eq!((r.x, r.y), (144.0, 78.0));
    }

    #[test]
    fn zoom_justo_ajusta_al_contenido() {
        let trabajo = Rect { x: 0.0, y: 0.0, w: 2560.0, h: 1400.0 };
        let r = zoom_justo((1180.0, 694.0), Rect { x: 0.0, y: 0.0, w: 960.0, h: 600.0 }, trabajo);
        assert_eq!((r.w, r.h), (1180.0, 694.0));
        // Nunca menor que el tamaño actual.
        let r = zoom_justo((700.0, 400.0), Rect { x: 0.0, y: 0.0, w: 960.0, h: 600.0 }, trabajo);
        assert_eq!((r.w, r.h), (960.0, 600.0));
    }

    #[test]
    fn modo_por_tamano() {
        assert_eq!(decidir_modo(2 << 20, 50 << 20, false), Modo::Memoria);
        assert_eq!(decidir_modo(60 << 20, 50 << 20, false), Modo::Partes);
        assert_eq!(decidir_modo(60 << 20, 50 << 20, true), Modo::Memoria);
    }

    #[test]
    fn elegir_fuente_por_tamano() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("a.csv");
        let mut t = String::from("a,b\n");
        while t.len() < (51 << 20) {
            t.push_str("12345678,abcdefgh\n");
        }
        std::fs::write(&ruta, &t).unwrap();
        let mut aj = Ajustes::default();
        aj.limite_memoria = Some(1 << 40); // se acota al tope del equipo
        let tope = ram::tope(ram::ram_total());
        let esperado = if (t.len() as u64) < tope { "memoria" } else { "partes" };
        let d = elegir_fuente(&ruta, &aj, Box::new(|_| {})).unwrap();
        assert_eq!(matches!(d, Datos::Memoria(_)), esperado == "memoria");
        aj.limite_memoria = Some(ram::MINIMO);
        let d = elegir_fuente(&ruta, &aj, Box::new(|_| {})).unwrap();
        assert!(matches!(d, Datos::Partes(_)));
    }

    #[test]
    fn entrada_de_texto() {
        let mut e = Entrada::con("año", true);
        e.insertar("x");
        assert_eq!(e.texto, "x");
        e = Entrada::con("año", false);
        e.mover(-1);
        e.borrar_atras();
        assert_eq!(e.texto, "ao");
        e.insertar("ñ");
        assert_eq!(e.texto, "año");
    }

    #[test]
    fn tamanos_legibles() {
        assert_eq!(tam_legible(500), "500 B");
        assert_eq!(tam_legible(12_700), "12,4 KB");
        assert_eq!(tam_legible(3 << 30), "3,0 GB");
    }
}
