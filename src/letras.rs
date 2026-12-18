//! Letras: solo las fuentes del sistema que hacen falta (mapeadas desde disco, no copiadas a memoria), forma
//! y saltos con cosmic-text, y los glifos pintados a mano sobre el lienzo de tiny-skia.

use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight, Wrap};
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia::Pixmap;

pub type Rgba = [u8; 4];
pub const SANS: &str = "Segoe UI";

/// Rectángulo de recorte en píxeles del lienzo.
#[derive(Clone, Copy, Debug)]
pub struct Recorte {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Recorte {
    pub fn de(x: f32, y: f32, w: f32, h: f32) -> Self {
        Recorte { x0: x.floor() as i32, y0: y.floor() as i32, x1: (x + w).ceil() as i32, y1: (y + h).ceil() as i32 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fam {
    Sans,
    Mono,
    Iconos,
}

pub struct Letras {
    pub fs: FontSystem,
    pub swash: SwashCache,
    pub mono: &'static str,
    pub iconos: &'static str,
    etiquetas: HashMap<(String, u32, u16, Fam, u32), Rc<Buffer>>,
}

fn carpeta_fuentes() -> std::path::PathBuf {
    std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("Fonts")
}

impl Letras {
    pub fn cargar() -> Self {
        let dir = carpeta_fuentes();
        let mut db = fontdb::Database::new();
        let archivos = [
            "segoeui.ttf", "segoeuib.ttf", "segoeuii.ttf", "segoeuiz.ttf", "seguisb.ttf", "seguisbi.ttf",
            "CascadiaMono.ttf", "consola.ttf", "consolab.ttf", "consolai.ttf",
            "seguiemj.ttf", "seguisym.ttf", "SegoeIcons.ttf", "segmdl2.ttf",
        ];
        for a in archivos {
            let _ = db.load_font_file(dir.join(a));
        }
        let hay = |db: &fontdb::Database, n: &str| db.faces().any(|f| f.families.iter().any(|(x, _)| x == n));
        let mono = if hay(&db, "Cascadia Mono") { "Cascadia Mono" } else { "Consolas" };
        let iconos = if hay(&db, "Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
        db.set_sans_serif_family(SANS);
        db.set_monospace_family(mono);
        let fs = FontSystem::new_with_locale_and_db("es-ES".into(), db);
        Letras { fs, swash: SwashCache::new(), mono, iconos, etiquetas: HashMap::new() }
    }

    pub fn familia(&self, f: Fam) -> Family<'static> {
        match f {
            Fam::Sans => Family::Name(SANS),
            Fam::Mono => Family::Name(self.mono),
            Fam::Iconos => Family::Name(self.iconos),
        }
    }

    /// Suelta lo que se puede rehacer (glifos rasterizados, etiquetas): al esconder la ventana.
    pub fn aligerar(&mut self) {
        self.swash = SwashCache::new();
        self.etiquetas.clear();
        self.etiquetas.shrink_to_fit();
    }

    /// Texto de una línea (botones, títulos, lista lateral), guardado para no darle forma cada vez.
    /// Si no cabe en `max` (0 = sin límite) se corta con «…».
    pub fn etiqueta(&mut self, texto: &str, tam: f32, peso: u16, fam: Fam, max: f32) -> Rc<Buffer> {
        let clave = (texto.to_string(), tam.to_bits(), peso, fam, max.round() as u32);
        if let Some(b) = self.etiquetas.get(&clave) {
            return b.clone();
        }
        if self.etiquetas.len() > 6000 {
            self.etiquetas.clear();
        }
        let mut b = self.linea(texto, tam, peso, fam);
        if max > 0.0 && ancho(&b) > max {
            let puntos = ancho(&self.linea("…", tam, peso, fam));
            let mut corte = 0;
            if let Some(run) = b.layout_runs().next() {
                for g in run.glyphs {
                    if g.x + g.w > max - puntos {
                        break;
                    }
                    corte = g.end;
                }
            }
            let recortado = format!("{}…", texto[..corte].trim_end());
            b = self.linea(&recortado, tam, peso, fam);
        }
        let b = Rc::new(b);
        self.etiquetas.insert(clave, b.clone());
        b
    }

    fn linea(&mut self, texto: &str, tam: f32, peso: u16, fam: Fam) -> Buffer {
        let mut b = Buffer::new(&mut self.fs, Metrics::new(tam, (tam * 1.3).ceil()));
        b.set_wrap(Wrap::None);
        b.set_size(None, None);
        let a = Attrs::new().family(self.familia(fam)).weight(Weight(peso));
        b.set_text(texto, &a, Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fs, false);
        b
    }

    /// Pinta un texto ya distribuido con su esquina en (x, y). Los glifos sin color propio van en `color`.
    pub fn pintar(&mut self, lienzo: &mut Pixmap, buf: &Buffer, x: f32, y: f32, color: Rgba, rec: Recorte) {
        for run in buf.layout_runs() {
            if y + run.line_top > rec.y1 as f32 || y + run.line_top + run.line_height < rec.y0 as f32 {
                continue;
            }
            for g in run.glyphs.iter() {
                let pg = g.physical((x, y + run.line_y), 1.0);
                let c = g.color_opt.map(|c| [c.r(), c.g(), c.b(), c.a()]).unwrap_or(color);
                if let Some(img) = self.swash.get_image(&mut self.fs, pg.cache_key) {
                    pegar(lienzo, img, pg.x + img.placement.left, pg.y - img.placement.top, c, rec);
                }
            }
        }
    }
}

pub fn ancho(b: &Buffer) -> f32 {
    b.layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
}

pub fn alto(b: &Buffer) -> f32 {
    b.layout_runs().last().map(|r| r.line_top + r.line_height).unwrap_or(b.metrics().line_height)
}

/// Mezcla un glifo sobre el lienzo (RGBA premultiplicado).
fn pegar(p: &mut Pixmap, img: &cosmic_text::SwashImage, x0: i32, y0: i32, c: Rgba, rec: Recorte) {
    let (w, h) = (img.placement.width as i32, img.placement.height as i32);
    let (pw, ph) = (p.width() as i32, p.height() as i32);
    let xa = x0.max(rec.x0).max(0);
    let xb = (x0 + w).min(rec.x1).min(pw);
    let ya = y0.max(rec.y0).max(0);
    let yb = (y0 + h).min(rec.y1).min(ph);
    if xa >= xb || ya >= yb {
        return;
    }
    let datos = p.data_mut();
    for yy in ya..yb {
        for xx in xa..xb {
            let i = ((yy - y0) * w + (xx - x0)) as usize;
            let (r, g, b, a) = match img.content {
                SwashContent::Mask => (c[0] as u32, c[1] as u32, c[2] as u32, img.data[i] as u32 * c[3] as u32 / 255),
                SwashContent::SubpixelMask => (c[0] as u32, c[1] as u32, c[2] as u32, img.data[i * 4 + 1] as u32 * c[3] as u32 / 255),
                SwashContent::Color => {
                    let s = &img.data[i * 4..i * 4 + 4];
                    (s[0] as u32, s[1] as u32, s[2] as u32, s[3] as u32 * c[3] as u32 / 255)
                }
            };
            if a == 0 {
                continue;
            }
            let o = ((yy * pw + xx) * 4) as usize;
            let d = &mut datos[o..o + 4];
            let inv = 255 - a;
            d[0] = ((r * a + d[0] as u32 * inv) / 255) as u8;
            d[1] = ((g * a + d[1] as u32 * inv) / 255) as u8;
            d[2] = ((b * a + d[2] as u32 * inv) / 255) as u8;
            d[3] = (a + d[3] as u32 * inv / 255) as u8;
        }
    }
}
