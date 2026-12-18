//! Ajustes de Tabula: globales y por vista (Minimal, Densa, Analista), guardados en
//! `%APPDATA%\Tabula\ajustes.json`. Un JSON viejo o incompleto se carga sin error.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Vista {
    #[default]
    Minimal,
    Densa,
    Analista,
}

impl Vista {
    pub const TODAS: [Vista; 3] = [Vista::Minimal, Vista::Densa, Vista::Analista];
    pub fn indice(self) -> usize {
        self as usize
    }
    pub fn nombre(self) -> &'static str {
        match self {
            Vista::Minimal => "Minimal",
            Vista::Densa => "Densa",
            Vista::Analista => "Analista",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ModoColor {
    #[default]
    Sistema,
    Claro,
    Oscuro,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Densidad {
    Compacta,
    #[default]
    Comoda,
    Amplia,
}

impl Densidad {
    pub fn alto_fila(self) -> f32 {
        match self {
            Densidad::Compacta => 24.0,
            Densidad::Comoda => 32.0,
            Densidad::Amplia => 40.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum FuenteDatos {
    Mono,
    #[default]
    Proporcional,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Cuadricula {
    Ninguna,
    #[default]
    Horizontales,
    Todas,
}

/// 1.234,56 (`PuntoMiles`) o 1,234.56 (`ComaMiles`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum FormatoNum {
    #[default]
    PuntoMiles,
    ComaMiles,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Navegacion {
    #[default]
    Scroll,
    Paginas(u32),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AjustesVista {
    pub tam_texto: f32,
    pub densidad: Densidad,
    pub fuente: FuenteDatos,
    pub cebra: bool,
    pub cuadricula: Cuadricula,
    pub numeros_fila: bool,
    pub resaltar_vacias: bool,
    pub panel_estadisticas: bool,
    pub histograma_encabezado: bool,
    pub barra_celda: bool,
    pub barra_expresion: bool,
}

impl Default for AjustesVista {
    fn default() -> Self {
        AjustesVista::de_fabrica(Vista::Minimal)
    }
}

impl AjustesVista {
    pub fn de_fabrica(v: Vista) -> Self {
        let base = AjustesVista {
            tam_texto: 13.0,
            densidad: Densidad::Comoda,
            fuente: FuenteDatos::Proporcional,
            cebra: false,
            cuadricula: Cuadricula::Horizontales,
            numeros_fila: true,
            resaltar_vacias: true,
            panel_estadisticas: false,
            histograma_encabezado: false,
            barra_celda: false,
            barra_expresion: false,
        };
        match v {
            Vista::Minimal => base,
            Vista::Densa => AjustesVista {
                tam_texto: 12.0,
                densidad: Densidad::Compacta,
                fuente: FuenteDatos::Mono,
                cebra: true,
                cuadricula: Cuadricula::Todas,
                barra_celda: true,
                barra_expresion: true,
                ..base
            },
            Vista::Analista => AjustesVista { panel_estadisticas: true, histograma_encabezado: true, ..base },
        }
    }
}

/// Dónde se abre otra tabla (Ctrl + O, arrastrar, doble clic en un .csv, `tabula archivo.csv`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum AbrirEn {
    #[default]
    Ventana,
    Pestana,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub vista: Vista,
    pub modo_color: ModoColor,
    pub acento: usize,
    pub formato_num: FormatoNum,
    pub navegacion: Navegacion,
    /// Bytes; `None` = el recomendado para este equipo.
    pub limite_memoria: Option<u64>,
    pub bloque_mib: u32,
    pub tam_inicial: (u32, u32),
    pub vistas: [AjustesVista; 3],
    pub ultimo_archivo: Option<PathBuf>,
    /// Últimas tablas abiertas, la más reciente primero (pantalla de inicio).
    pub recientes: Vec<PathBuf>,
    pub abrir_en: AbrirEn,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            vista: Vista::Minimal,
            modo_color: ModoColor::Sistema,
            acento: 0,
            formato_num: FormatoNum::PuntoMiles,
            navegacion: Navegacion::Scroll,
            limite_memoria: None,
            bloque_mib: 64,
            tam_inicial: (960, 600),
            vistas: Vista::TODAS.map(AjustesVista::de_fabrica),
            ultimo_archivo: None,
            recientes: Vec::new(),
            abrir_en: AbrirEn::Ventana,
        }
    }
}

impl Ajustes {
    pub const MAX_RECIENTES: usize = 8;

    /// Pone `ruta` primera en los recientes (sin repetirla; Windows no distingue mayúsculas en las rutas).
    pub fn agregar_reciente(&mut self, ruta: PathBuf) {
        let clave = ruta.to_string_lossy().to_lowercase();
        self.recientes.retain(|r| r.to_string_lossy().to_lowercase() != clave);
        self.recientes.insert(0, ruta);
        self.recientes.truncate(Self::MAX_RECIENTES);
    }

    pub fn vista_actual(&self) -> &AjustesVista {
        &self.vistas[self.vista.indice()]
    }

    pub fn vista_actual_mut(&mut self) -> &mut AjustesVista {
        &mut self.vistas[self.vista.indice()]
    }

    pub fn restablecer_vista(&mut self) {
        *self.vista_actual_mut() = AjustesVista::de_fabrica(self.vista);
    }

    fn ruta() -> PathBuf {
        crate::carpeta_datos().join("ajustes.json")
    }

    pub fn cargar() -> Ajustes {
        std::fs::read_to_string(Self::ruta()).ok().map(|s| Self::desde_json(&s)).unwrap_or_default()
    }

    /// Lee los ajustes y corrige valores fuera de rango (por si `ajustes.json` se editó a mano).
    pub fn desde_json(s: &str) -> Ajustes {
        let mut a: Ajustes = serde_json::from_str(s).unwrap_or_default();
        if let Navegacion::Paginas(n) = a.navegacion {
            a.navegacion = Navegacion::Paginas(n.max(1));
        }
        a.bloque_mib = a.bloque_mib.clamp(50, 100);
        a.acento = a.acento.min(crate::tema::ACENTOS.len() - 1);
        for v in &mut a.vistas {
            v.tam_texto = v.tam_texto.clamp(9.0, 24.0);
        }
        a
    }

    pub fn guardar(&self) -> std::io::Result<()> {
        let s = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let ruta = Self::ruta();
        let tmp = ruta.with_extension("json.tmp");
        std::fs::write(&tmp, s)?;
        std::fs::rename(tmp, ruta)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn abrir_en_ventana_por_defecto_y_se_guarda() {
        // Un ajustes.json de antes no tiene el campo: sigue abriendo en otra ventana.
        assert_eq!(Ajustes::desde_json(r#"{"vista":"Densa"}"#).abrir_en, AbrirEn::Ventana);
        let mut a = Ajustes::default();
        a.abrir_en = AbrirEn::Pestana;
        let s = serde_json::to_string(&a).unwrap();
        assert_eq!(Ajustes::desde_json(&s).abrir_en, AbrirEn::Pestana);
    }

    #[test]
    fn recientes_sin_repetir_y_con_tope() {
        let mut a = Ajustes::default();
        for i in 0..12 {
            a.agregar_reciente(PathBuf::from(format!(r"C:\d\t{i}.csv")));
        }
        a.agregar_reciente(PathBuf::from(r"C:\D\T5.CSV"));
        assert_eq!(a.recientes.len(), Ajustes::MAX_RECIENTES);
        assert_eq!(a.recientes[0], PathBuf::from(r"C:\D\T5.CSV"));
        assert_eq!(a.recientes.iter().filter(|r| r.to_string_lossy().eq_ignore_ascii_case(r"C:\d\t5.csv")).count(), 1);
        assert_eq!(a.recientes[1], PathBuf::from(r"C:\d\t11.csv"));
    }

    #[test]
    fn paginas_cero_se_corrige_al_cargar() {
        let a: Ajustes = Ajustes::desde_json(r#"{"navegacion":{"Paginas":0},"bloque_mib":7}"#);
        assert_eq!(a.navegacion, Navegacion::Paginas(1));
        assert_eq!(a.bloque_mib, 50);
    }

    #[test]
    fn fabrica_por_vista() {
        let m = AjustesVista::de_fabrica(Vista::Minimal);
        assert_eq!((m.densidad, m.fuente, m.cuadricula), (Densidad::Comoda, FuenteDatos::Proporcional, Cuadricula::Horizontales));
        let d = AjustesVista::de_fabrica(Vista::Densa);
        assert_eq!((d.densidad, d.fuente, d.cuadricula, d.barra_celda, d.barra_expresion), (Densidad::Compacta, FuenteDatos::Mono, Cuadricula::Todas, true, true));
        let a = AjustesVista::de_fabrica(Vista::Analista);
        assert!(a.panel_estadisticas && a.histograma_encabezado);
        assert!(!m.panel_estadisticas && !m.barra_celda);
    }

    #[test]
    fn alto_de_fila() {
        assert_eq!(Densidad::Compacta.alto_fila(), 24.0);
        assert_eq!(Densidad::Comoda.alto_fila(), 32.0);
        assert_eq!(Densidad::Amplia.alto_fila(), 40.0);
    }

    #[test]
    fn json_incompleto_usa_valores_por_defecto() {
        let a: Ajustes = serde_json::from_str(r#"{"vista":"Densa"}"#).unwrap();
        assert_eq!(a.vista, Vista::Densa);
        assert_eq!(a.tam_inicial, (960, 600));
        assert_eq!(a.bloque_mib, 64);
        assert_eq!(a.navegacion, Navegacion::Scroll);
        assert_eq!(a.vista_actual().fuente, FuenteDatos::Mono);
    }

    #[test]
    fn ida_y_vuelta_json() {
        let mut a = Ajustes::default();
        a.navegacion = Navegacion::Paginas(500);
        a.limite_memoria = Some(123 << 20);
        let b: Ajustes = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn restablecer_solo_la_vista_actual() {
        let mut a = Ajustes::default();
        a.vista = Vista::Minimal;
        a.vista_actual_mut().tam_texto = 20.0;
        a.vista = Vista::Densa;
        a.vista_actual_mut().tam_texto = 22.0;
        a.restablecer_vista();
        assert_eq!(a.vista_actual().tam_texto, AjustesVista::de_fabrica(Vista::Densa).tam_texto);
        a.vista = Vista::Minimal;
        assert_eq!(a.vista_actual().tam_texto, 20.0);
    }
}
