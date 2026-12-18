//! Iconos SVG de trazo 1,5 (los del HTML de propuestas), dibujados con resvg y guardados por tamaño y color.
//! Nunca emojis.

use crate::letras::Rgba;
use std::collections::HashMap;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

/// (nombre, descripción, contenido del SVG en una caja de 24 × 24).
pub const ICONOS: [(&str, &str, &str); 60] = [
    ("candado", "Solo lectura", r#"<rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3M12 14.5v2"/>"#),
    ("candado-abierto", "Edición", r#"<rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8 10.5V7.5a4 4 0 0 1 7.7-1.5M12 14.5v2"/>"#),
    ("borrar", "Quitar", r#"<circle cx="12" cy="12" r="8.5"/><path d="m9 9 6 6M15 9l-6 6"/>"#),
    ("tabla", "Aplicación", r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M3.5 9.5h17M9.5 9.5v10M3.5 14.5h17"/>"#),
    ("archivo-csv", "Archivo CSV", r#"<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5M8.5 12.5h7M8.5 16h7M12 11v7.5"/>"#),
    ("archivos", "Varios archivos", r#"<path d="M15 2.5H9.5a2 2 0 0 0-2 2V16a2 2 0 0 0 2 2H18a2 2 0 0 0 2-2V7.5z"/><path d="M15 2.5v5h5M4 7v12.5a2 2 0 0 0 2 2h9"/>"#),
    ("carpeta", "Carpeta", r#"<path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#),
    ("terminal", "Terminal", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="m7 9.5 3 2.5-3 2.5M12.5 15h4.5"/>"#),
    ("texto", "Tipo texto", r#"<path d="M5 7.5V5h14v2.5M12 5v14M9 19h6"/>"#),
    ("numero", "Tipo número", r#"<path d="M5 9h14M5 15h14M10.5 4 8.5 20M15.5 4l-2 16"/>"#),
    ("decimal", "Tipo decimal", r#"<path d="M4 17.5h.01"/><rect x="8" y="6" width="5" height="12" rx="2.5"/><rect x="15.5" y="6" width="5" height="12" rx="2.5"/>"#),
    ("fecha", "Tipo fecha", r#"<rect x="4" y="5" width="16" height="15" rx="2.5"/><path d="M4 10h16M8.5 3v4M15.5 3v4M8 14h.01M12 14h.01M16 14h.01"/>"#),
    ("booleano", "Tipo booleano", r#"<rect x="3" y="7" width="18" height="10" rx="5"/><circle cx="16" cy="12" r="2.5"/>"#),
    ("vacio", "Celda vacía", r#"<circle cx="12" cy="12" r="8"/><path d="M6.5 17.5 17.5 6.5"/>"#),
    ("buscar", "Buscar", r#"<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>"#),
    ("filtro", "Filtrar", r#"<path d="M4 5h16l-6.2 7.4V18l-3.6 1.8v-7.4z"/>"#),
    ("orden-asc", "Orden ascendente", r#"<path d="M7 19V5M3.5 8.5 7 5l3.5 3.5M14 6h3M14 12h5M14 18h7"/>"#),
    ("orden-desc", "Orden descendente", r#"<path d="M7 5v14M3.5 15.5 7 19l3.5-3.5M14 6h7M14 12h5M14 18h3"/>"#),
    ("copiar", "Copiar", r#"<rect x="8.5" y="8.5" width="12" height="12" rx="2.5"/><path d="M15.5 8.5V6a2.5 2.5 0 0 0-2.5-2.5H6A2.5 2.5 0 0 0 3.5 6v7A2.5 2.5 0 0 0 6 15.5h2.5"/>"#),
    ("markdown", "Markdown", r#"<rect x="2.5" y="5.5" width="19" height="13" rx="2.5"/><path d="M6 15V9l2.5 3L11 9v6M16 9v6M13.5 12.5 16 15l2.5-2.5"/>"#),
    ("codigo", "JSON / código", r#"<path d="M8.5 4H8a2.5 2.5 0 0 0-2.5 2.5v3L4 12l1.5 2.5v3A2.5 2.5 0 0 0 8 20h.5M15.5 4h.5a2.5 2.5 0 0 1 2.5 2.5v3L20 12l-1.5 2.5v3A2.5 2.5 0 0 1 16 20h-.5"/>"#),
    ("base-datos", "SQL", r#"<ellipse cx="12" cy="6" rx="7" ry="2.8"/><path d="M5 6v12c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8V6M5 12c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8"/>"#),
    ("ir-a", "Ir a", r#"<path d="M4 12h13M12 6.5l5.5 5.5-5.5 5.5M20.5 5v14"/>"#),
    ("flecha", "Flecha", r#"<path d="M5 12h14M13 6l6 6-6 6"/>"#),
    ("chevron", "Desplegar", r#"<path d="m6.5 9.5 5.5 5.5 5.5-5.5"/>"#),
    ("chevron-izq", "Anterior", r#"<path d="m14.5 6.5-5.5 5.5 5.5 5.5"/>"#),
    ("chevron-der", "Siguiente", r#"<path d="m9.5 6.5 5.5 5.5-5.5 5.5"/>"#),
    ("congelar", "Congelar columnas", r#"<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><path d="M9.5 4.5v15M5.8 12.5l1.4-1.4M5.8 16.5l1.4-1.4M5.8 9.5l1.4-1.4"/>"#),
    ("estadisticas", "Estadísticas", r#"<path d="M4 20h16M7 16.5V12M12 16.5V6.5M17 16.5v-7"/>"#),
    ("sigma", "Suma", r#"<path d="M17.5 5h-11l6 7-6 7h11"/>"#),
    ("detectar", "Detección automática", r#"<path d="M4 8.5V6.5A2.5 2.5 0 0 1 6.5 4h2M15.5 4h2A2.5 2.5 0 0 1 20 6.5v2M20 15.5v2a2.5 2.5 0 0 1-2.5 2.5h-2M8.5 20h-2A2.5 2.5 0 0 1 4 17.5v-2M8 12h8M12 8v8"/>"#),
    ("capas", "Archivos grandes", r#"<path d="m12 3.5 8.5 4.5-8.5 4.5L3.5 8z"/><path d="m3.5 12 8.5 4.5 8.5-4.5M3.5 16l8.5 4.5 8.5-4.5"/>"#),
    ("recargar", "Recargar", r#"<path d="M19.5 11A7.5 7.5 0 0 0 6.2 6.6L4.5 8.5"/><path d="M4.5 4.5v4h4"/><path d="M4.5 13a7.5 7.5 0 0 0 13.3 4.4l1.7-1.9"/><path d="M19.5 19.5v-4h-4"/>"#),
    ("rayo", "Rendimiento", r#"<path d="M13 3 5 13.5h6.5L11 21l8-10.5h-6.5z"/>"#),
    ("chip", "Memoria", r#"<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3"/>"#),
    ("ajustes", "Ajustes", r#"<path d="M4 6.5h9M17 6.5h3M4 12h3M11 12h9M4 17.5h11M19 17.5h1"/><circle cx="15" cy="6.5" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="17" cy="17.5" r="2"/>"#),
    ("sol", "Modo claro", r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2.5 12h2M19.5 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#),
    ("luna", "Modo oscuro", r#"<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>"#),
    ("monitor", "Según el sistema", r#"<rect x="3" y="4" width="18" height="12.5" rx="2.5"/><path d="M8.5 20.5h7M12 16.5v4"/>"#),
    ("gota", "Color de acento", r#"<path d="M12 3.5s6 6.3 6 10.8a6 6 0 0 1-12 0C6 9.8 12 3.5 12 3.5z"/>"#),
    ("minimizar", "Minimizar", r#"<path d="M5.5 12h13"/>"#),
    ("maximizar", "Maximizar", r#"<rect x="5.5" y="5.5" width="13" height="13" rx="2"/>"#),
    ("restaurar", "Restaurar", r#"<rect x="5" y="8.5" width="10.5" height="10.5" rx="2"/><path d="M8.5 5H17a2 2 0 0 1 2 2v8.5"/>"#),
    ("cerrar", "Cerrar", r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#),
    ("ajustar", "Ajuste cómodo", r#"<path d="M4 9V4.5h4.5M20 9V4.5h-4.5M4 15v4.5h4.5M20 15v4.5h-4.5"/><rect x="8.5" y="8.5" width="7" height="7" rx="1.5"/>"#),
    ("ventana", "Ventana", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M3 9h18M6.5 6.8h.01M9 6.8h.01"/>"#),
    ("panel-izq", "Panel izquierdo", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M9 4.5v15"/>"#),
    ("panel-der", "Panel derecho", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M15 4.5v15"/>"#),
    ("columnas", "Columnas", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M9 4.5v15M15 4.5v15"/>"#),
    ("filas", "Filas", r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M3 9.5h18M3 14.5h18"/>"#),
    ("cuadricula", "Cuadrícula", r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>"#),
    ("cursor", "Clic / selección", r#"<path d="M5.5 4 18 10.5l-5.5 1.8-2.3 5.7z"/><path d="m12.5 12.3 5 5"/>"#),
    ("teclado", "Teclado", r#"<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M8 14h8"/>"#),
    ("casa", "Portada", r#"<path d="M4 10.5 12 4l8 6.5V19a1.5 1.5 0 0 1-1.5 1.5H15v-6H9v6H5.5A1.5 1.5 0 0 1 4 19z"/>"#),
    ("mas", "Agregar", r#"<path d="M12 5.5v13M5.5 12h13"/>"#),
    ("check", "Confirmado", r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#),
    ("info", "Información", r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5M12 7.8h.01"/>"#),
    ("rama", "Archivo activo", r#"<circle cx="7" cy="6" r="2"/><circle cx="7" cy="18" r="2"/><circle cx="17" cy="9" r="2"/><path d="M7 8v8M17 11c0 3-4 3-8.5 5.3"/>"#),
    ("ojo", "Vigilar cambios", r#"<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>"#),
    ("zoom", "Zoom", r#"<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2M8.5 11h5M11 8.5v5"/>"#),
];

fn svg(nombre: &str, color: Rgba) -> Option<String> {
    let (_, _, cuerpo) = ICONOS.iter().find(|i| i.0 == nombre)?;
    Some(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#{:02x}{:02x}{:02x}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{cuerpo}</svg>"##,
        color[0], color[1], color[2]
    ))
}

/// Iconos ya dibujados.
#[derive(Default)]
pub struct Iconos {
    cache: HashMap<(&'static str, u32, Rgba), Pixmap>,
}

impl Iconos {
    fn dibujado(&mut self, nombre: &'static str, tam: u32, color: Rgba) -> Option<&Pixmap> {
        let clave = (nombre, tam, color);
        if !self.cache.contains_key(&clave) {
            if self.cache.len() > 400 {
                self.cache.clear();
            }
            let arbol = resvg::usvg::Tree::from_str(&svg(nombre, color)?, &resvg::usvg::Options::default()).ok()?;
            let mut p = Pixmap::new(tam.max(1), tam.max(1))?;
            let k = tam as f32 / 24.0;
            resvg::render(&arbol, Transform::from_scale(k, k), &mut p.as_mut());
            if color[3] < 255 {
                for px in p.data_mut().chunks_exact_mut(4) {
                    for v in px.iter_mut() {
                        *v = (*v as u32 * color[3] as u32 / 255) as u8;
                    }
                }
            }
            self.cache.insert(clave, p);
        }
        self.cache.get(&clave)
    }

    /// Dibuja el icono `nombre` de `tam` píxeles con su esquina en (x, y).
    pub fn dibujar(&mut self, lienzo: &mut Pixmap, nombre: &'static str, x: f32, y: f32, tam: f32, color: Rgba) {
        let tam = tam.round().max(1.0) as u32;
        if let Some(p) = self.dibujado(nombre, tam, color) {
            lienzo.draw_pixmap(x.round() as i32, y.round() as i32, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }

    pub fn vaciar(&mut self) {
        self.cache.clear();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_iconos_se_dibujan() {
        let mut ic = Iconos::default();
        for (n, _, _) in ICONOS {
            let p = ic.dibujado(n, 24, [255, 255, 255, 255]).unwrap_or_else(|| panic!("no se dibujó {n}"));
            assert!(p.data().chunks_exact(4).any(|px| px[3] > 0), "{n} vacío");
        }
        assert!(ic.dibujado("no-existe", 16, [0, 0, 0, 255]).is_none());
    }
}
