//! Formas sencillas sobre el lienzo: rectángulos redondeados, líneas, círculos e imágenes.

use crate::letras::Rgba;
use tiny_skia::{FillRule, FilterQuality, LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

fn pintura(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

fn redondeado(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 0.5 {
        return Some(PathBuilder::from_rect(tiny_skia::Rect::from_xywh(x, y, w, h)?));
    }
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn rect(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba) {
    if c[3] == 0 {
        return;
    }
    if r < 0.5 {
        if let Some(rc) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            let mut pt = pintura(c);
            pt.anti_alias = false;
            p.fill_rect(rc, &pt, Transform::identity(), None);
        }
        return;
    }
    if let Some(path) = redondeado(x, y, w, h, r) {
        p.fill_path(&path, &pintura(c), FillRule::Winding, Transform::identity(), None);
    }
}

/// Sombra difusa de una forma redondeada: capas cada vez más grandes y transparentes (sin desenfoque real,
/// que en un dibujo tan chico no se nota). `desp_y` la baja; `difusion` es cuánto se abre.
pub fn sombra(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, desp_y: f32, difusion: f32, c: Rgba) {
    let capas = (difusion / 1.5).ceil().clamp(4.0, 16.0) as usize;
    let alfa = (c[3] as f32 / capas as f32).max(1.0);
    for i in (0..capas).rev() {
        let k = difusion * (i as f32 + 1.0) / capas as f32;
        rect(p, x - k * 0.6, y + desp_y - k * 0.6, w + k * 1.2, h + k * 1.2, r + k * 0.6, [c[0], c[1], c[2], alfa.round() as u8]);
    }
}

/// Forma redondeada con un degradado de arriba a abajo.
pub fn degradado(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, arriba: Rgba, abajo: Rgba) {
    degradado_con(p, x, y, w, h, r, &[(0.0, arriba), (1.0, abajo)], false, (y, y + h));
}

/// Forma redondeada con un degradado de varias paradas; `horizontal` lo hace ir de izquierda a derecha
/// entre `tramo.0` y `tramo.1` (si no, de arriba a abajo).
pub fn degradado_con(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, paradas: &[(f32, Rgba)], horizontal: bool, tramo: (f32, f32)) {
    let color = |c: Rgba| tiny_skia::Color::from_rgba8(c[0], c[1], c[2], c[3]);
    let (a, b) = if horizontal {
        (tiny_skia::Point::from_xy(tramo.0, 0.0), tiny_skia::Point::from_xy(tramo.1, 0.0))
    } else {
        (tiny_skia::Point::from_xy(0.0, tramo.0), tiny_skia::Point::from_xy(0.0, tramo.1))
    };
    let stops = paradas.iter().map(|&(k, c)| tiny_skia::GradientStop::new(k, color(c))).collect();
    let Some(sh) = tiny_skia::LinearGradient::new(a, b, stops, tiny_skia::SpreadMode::Pad, Transform::identity()) else {
        return rect(p, x, y, w, h, r, paradas.last().map(|c| c.1).unwrap_or([0, 0, 0, 0]));
    };
    if let Some(path) = redondeado(x, y, w, h, r) {
        let mut pt = Paint::default();
        pt.shader = sh;
        pt.anti_alias = true;
        p.fill_path(&path, &pt, FillRule::Winding, Transform::identity(), None);
    }
}

pub fn borde(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, grosor: f32, c: Rgba) {
    let m = grosor / 2.0;
    if let Some(path) = redondeado(x + m, y + m, w - grosor, h - grosor, r) {
        let s = Stroke { width: grosor, ..Default::default() };
        p.stroke_path(&path, &pintura(c), &s, Transform::identity(), None);
    }
}

/// Varios tramos seguidos (la marca de la casilla).
pub fn trazo(p: &mut Pixmap, puntos: &[(f32, f32)], grosor: f32, c: Rgba) {
    let mut pb = PathBuilder::new();
    for (i, &(x, y)) in puntos.iter().enumerate() {
        if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
    }
    if let Some(path) = pb.finish() {
        let s = Stroke { width: grosor, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        p.stroke_path(&path, &pintura(c), &s, Transform::identity(), None);
    }
}

pub fn circulo(p: &mut Pixmap, x: f32, y: f32, r: f32, c: Rgba) {
    if let Some(path) = PathBuilder::from_circle(x, y, r) {
        p.fill_path(&path, &pintura(c), FillRule::Winding, Transform::identity(), None);
    }
}

/// Una imagen escalada a (w, h) con esquinas redondeadas.
pub fn imagen(p: &mut Pixmap, img: &Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let (sx, sy) = (w / img.width() as f32, h / img.height() as f32);
    let calidad = if (sx - 1.0).abs() < 0.01 && (sy - 1.0).abs() < 0.01 { FilterQuality::Nearest } else { FilterQuality::Bicubic };
    let patron = tiny_skia::Pattern::new(
        img.as_ref(),
        tiny_skia::SpreadMode::Pad,
        calidad,
        1.0,
        Transform::from_row(sx, 0.0, 0.0, sy, x, y),
    );
    let pt = Paint { shader: patron, anti_alias: true, ..Default::default() };
    if let Some(path) = redondeado(x, y, w, h, r) {
        p.fill_path(&path, &pt, FillRule::Winding, Transform::identity(), None);
    }
    let _ = PixmapPaint::default();
}
