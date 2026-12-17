# Tabula: plan de construcción

> **Para agentes:** SUB-SKILL REQUERIDA: usar superpowers:subagent-driven-development (recomendado) o
> superpowers:executing-plans para ejecutar este plan tarea por tarea. Los pasos usan casillas (`- [ ]`).

**Objetivo:** un visor (y editor con candado) de tablas CSV/TSV nativo para Windows, que también abre `.xlsx` y
`.parquet` en solo lectura, rápido y liviano, con tres vistas intercambiables.

**Arquitectura:** la misma base de Folio: ventana Win32 propia sin marco, dibujo por software con tiny-skia y
texto con cosmic-text. Debajo, una capa de datos sin interfaz (detección de dialecto, lectura en memoria o por
partes, tipos, consultas, estadísticas, copiar, guardar) con pruebas unitarias. Todo lo pesado corre en un hilo
aparte y avisa a la ventana con un mensaje propio, como el `taller` de Folio.

**Tecnología:** Rust edición 2024 (rustc 1.99), `windows-sys` 0.61, `tiny-skia` 0.11, `cosmic-text` 0.19,
`resvg` 0.45 (iconos SVG), `csv-core`, `encoding_rs`, `calamine`, `parquet`, `serde`/`serde_json`.

**Diseño:** `docs/2026-12-17-tabula-diseño.md`. Referencia visual: `C:\Users\zunig\Desktop\Tabula - propuestas de
diseño.html` (colores, tamaños, iconos SVG y los tres mockups). Base de código a reutilizar:
`C:\Users\zunig\Desktop\Otros\folio\src`.

## Restricciones globales

- Proyecto en `C:\Users\zunig\Desktop\Otros\tabula`, binario `tabula`, sin consola (`#![windows_subsystem = "windows"]`).
- Nombres de módulos, tipos y funciones en español, como en Folio. Textos de la interfaz en español con tildes.
- Nunca emojis en la interfaz: solo iconos SVG de trazo 1,5 copiados del HTML de propuestas.
- Ningún archivo se modifica si el usuario no editó. Lo no editado queda byte a byte igual (delimitador,
  comillas, codificación, BOM, saltos de línea).
- La ventana nunca se traba: leer, indexar, ordenar, filtrar y calcular estadísticas van en un hilo aparte, con
  progreso y cancelación.
- Metas: CSV de 10 MB abierto en < 0,3 s; < ~20 MB de memoria propia más los datos; CSV de 10 GB usable en modo
  por partes.
- Límite de memoria: recomendado = RAM / 80, tope = RAM / 12, mínimo 50 MiB. Bloque por partes 64 MiB
  (ajustable 50–100). Índice disperso: una de cada 64 filas.
- Ventana inicial 960 × 600; zoom justo hasta 85 % del área de trabajo, centrado.
- Ajustes en `%APPDATA%\Tabula\ajustes.json`; recuperadas en `%APPDATA%\Tabula\recuperadas`; temporales de
  ordenamiento en `%TEMP%\Tabula`.
- Perfil release igual al de Folio (`opt-level 3`, `lto`, `strip`, `codegen-units 1`).
- Commits al estilo de Folio (`Feat: …`, `Fix: …`) terminados con
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Puntos que ninguna prueba de tarea cubre sola (revisar con cuidado)

1. **Filas desparejas** (más o menos campos que el encabezado): las que faltan se ven vacías y las sobrantes
   agregan columnas `columna_N`. Prueba en la Tarea 4 (`filas_desparejas`).
2. **Archivo abierto en Excel** (bloqueado al guardar): no se pierde lo editado; se avisa y se guarda una copia en
   `recuperadas`. Prueba en la Tarea 12 (`guardar_falla_deja_recuperada`).
3. **Archivo vacío, solo encabezado o de una sola columna** (sin delimitador): abre sin errores, 0 filas o una
   columna. Pruebas en las Tareas 3 y 5.
4. **Encabezados repetidos o vacíos**: se vuelven únicos (`monto`, `monto_2`) y los vacíos `columna_N`, para que
   JSON, SQL y las expresiones funcionen. Prueba en la Tarea 5 (`encabezados_unicos`).
5. **El archivo cambia o se acorta mientras se indexa por partes o hay ediciones pendientes**: se detecta por
   tamaño y fecha, se vuelve a indexar y las ediciones pendientes se guardan como «nombre (cambio externo).csv».
   Pruebas en las Tareas 6 y 12.

---

## Mapa de archivos

| Archivo | Responsabilidad |
|---|---|
| `src/main.rs` | Argumentos (`ruta`, `--instalar`, `--desinstalar`), registro de pánicos |
| `src/letras.rs`, `src/pincel.rs`, `src/sistema.rs`, `src/taller.rs` | Copiados de Folio y adaptados |
| `src/tema.rs` | Colores claro/oscuro del HTML, acentos |
| `src/iconos.rs` | Iconos SVG del HTML como texto, rasterizados con resvg y guardados en caché |
| `src/ram.rs` | RAM del equipo, límite recomendado y tope |
| `src/ajustes.rs` | Ajustes globales y por vista, valores de fábrica, JSON |
| `src/dialecto.rs` | Detectar delimitador, comillas, encabezado, codificación, fin de línea |
| `src/texto.rs` | Bytes ↔ UTF-8 según la codificación |
| `src/filas.rs` | Encontrar filas y campos respetando comillas; quitar comillas |
| `src/tabla.rs` | Trait `Fuente`, `TablaFija`, encabezados únicos |
| `src/csv_memoria.rs` | CSV entero en memoria |
| `src/partes.rs` | CSV por partes: índice disperso, bloques, caché |
| `src/tipos.rs` | Tipos de columna, números, fechas, formato |
| `src/estadisticas.rs` | Estadísticas de columna y de selección |
| `src/expresion.rs` | Filtro por expresión |
| `src/consulta.rs` | Filtros, búsqueda y orden → filas visibles |
| `src/copiar.rs` | TSV, Markdown, JSON, SQL INSERT |
| `src/guardar.rs` | Ediciones, deshacer, guardado que respeta bytes |
| `src/excel.rs`, `src/parquet.rs` | Lectores a `TablaFija` |
| `src/ventana.rs` | Ventana, barra de título, teclado, ratón, temporizadores |
| `src/rejilla.rs` | Geometría (filas, columnas, scroll, páginas) y selección |
| `src/pintar.rs` | Dibujo de la tabla y barras según la vista |
| `src/paneles.rs` | Panel de estadísticas, ajustes, diálogos (filtro, ir a, copiar como) |
| `src/instalar.rs` | Instalar/desinstalar, asociación `.csv`/`.tsv`, PATH |
| `ejemplos/` | CSV de muestra para probar a mano |

---

### Tarea 0: Logo (con punto de control del usuario)

**Archivos:** crear `assets/logo.svg`, `assets/logo-16.svg` (versión simplificada para tamaños chicos),
`assets/icono.png` (256 px), `assets/icono.ico`, `assets/icono-64.rgba` (como Folio, para la ventana).

- [ ] **Paso 1:** clonar `https://github.com/kaankiziltug/logo-design-skill` en
  `C:\Users\zunig\Desktop\Otros\logo-design-skill` (pedido por el usuario). **Leer** `skills/logo-design/SKILL.md`
  y cada script de Python que se vaya a correr antes de correrlo. Correr con `py`, nunca `python3`.
- [ ] **Paso 2:** seguir el flujo de la skill. Brief: «Tabula, visor de tablas CSV nativo para Windows, hermana
  de Folio (ver `folio\assets\icono.png`), para desarrolladores y analistas; moderno, sobrio; acento esmeralda
  #2EC98A / #0F9A66; tiene que leerse a 16 px en la barra de tareas». Conceptos y tres SVG construidos, con sus
  pruebas (16 px, un color, invertido).
- [ ] **Paso 3: PUNTO DE CONTROL.** Mostrar al usuario la hoja de conceptos con una recomendación y **esperar a
  que elija**. No seguir sin su respuesta.
- [ ] **Paso 4:** con el concepto elegido, exportar SVG, PNG 16/24/32/48/64/256 y `icono.ico` con los scripts de
  la skill (`render_png.py`, `export_variants.py`).
- [ ] **Paso 5:** se hace commit junto con la Tarea 1.

### Tarea 1: Proyecto base

**Archivos:**
- Crear: `Cargo.toml`, `build.rs`, `.gitignore`, `src/main.rs`, `assets/icono.svg`, `assets/icono.ico`,
  `examples/icono.rs`, `ejemplos/ventas.csv`, `ejemplos/puntoycoma_ansi.csv`, `ejemplos/comillas.csv`
- Copiar de Folio: `letras.rs`, `pincel.rs`, `sistema.rs`, `taller.rs` (quitar lo que sea de notas)

**Interfaces:**
- Produce: módulos `letras` (`Letras`, `Fam`, `Rgba`, `Recorte`), `pincel` (`rect`, `borde`, `trazo`, `circulo`,
  `sombra`, `imagen`), `sistema` (`ancho`, `aviso`, `poner_texto`, `texto`, `registro`, `memoria_privada`),
  `taller` (patrón de hilo + `WM_APP`).

- [ ] **Paso 1:** `git init` en `Desktop\Otros\tabula` (la carpeta ya tiene `docs/`).
- [ ] **Paso 2:** `Cargo.toml` con las dependencias de Folio que se usan (`tiny-skia`, `cosmic-text`, `resvg`,
  `serde`, `serde_json`, `windows-sys` con las mismas features) más `csv-core = "0.1"`, `encoding_rs = "0.8"`,
  `calamine = { version = "0.31", default-features = false }`,
  `parquet = { version = "57", default-features = false, features = ["snap", "flate2", "zstd"] }`; dev:
  `tempfile = "3"`, `rust_xlsxwriter = "0.90"`. `winresource` en build. Mismo `[profile.release]` que Folio.
  Si una versión no existe, usar la última publicada.
- [ ] **Paso 3:** `build.rs` pone `assets/icono.ico` (de la Tarea 0) en el `.exe`, como en Folio.
- [ ] **Paso 4:** `main.rs` con el manejo de pánicos de Folio (log en `%APPDATA%\Tabula\errores.log`) y los
  argumentos; por ahora la ventana es un `todo!()` detrás de `ventana::correr`.
- [ ] **Paso 5:** ejemplos: `ventas.csv` (≈200 filas, 8 columnas: fecha, ciudad, producto, monto COP con `.`,
  cantidad, activo `true/false`, notas con comas entre comillas y algunos vacíos), `puntoycoma_ansi.csv`
  (`;`, Windows-1252 con «ñ» y tildes, CRLF), `comillas.csv` (saltos de línea y `""` dentro de comillas).
- [ ] **Paso 6:** `cargo build` y `cargo test` → compilan sin errores.
- [ ] **Paso 7:** commit `Feat: Proyecto base de Tabula` (incluye `docs/` y el logo).
- [ ] **Paso 8:** crear el repositorio **privado** en GitHub y subir (pedido por el usuario; cuenta `K31NER`,
  como `K31NER/folio`): `gh repo create K31NER/tabula --private --source . --remote origin --push
  --description "Visor de tablas CSV nativo para Windows: ligero, al instante, con Excel y Parquet"`.
  Comprobar con `gh repo view K31NER/tabula --json visibility` → `"PRIVATE"`. Desde aquí, cada tarea termina
  con `git push`.

### Tarea 2: Memoria del equipo y ajustes

**Archivos:** crear `src/ram.rs`, `src/ajustes.rs` (pruebas dentro de cada archivo, como en Folio).

**Interfaces:**
- Produce `ram`: `pub const MIB: u64 = 1 << 20; pub const MINIMO: u64 = 50 * MIB; pub fn ram_total() -> u64`
  (`GlobalMemoryStatusEx`), `pub fn recomendado(ram: u64) -> u64` (= ram / 80), `pub fn tope(ram: u64) -> u64`
  (= ram / 12), `pub fn limite(elegido: Option<u64>, ram: u64) -> u64` (elegido o recomendado, acotado a
  `MINIMO..=tope`).
- Produce `ajustes`:
  - `enum Vista { Minimal, Densa, Analista }`, `enum ModoColor { Sistema, Claro, Oscuro }`,
    `enum Densidad { Compacta, Comoda, Amplia }` con `fn alto_fila(self) -> f32` = 24 / 32 / 40,
    `enum FuenteDatos { Mono, Proporcional }`, `enum Cuadricula { Ninguna, Horizontales, Todas }`,
    `enum FormatoNum { PuntoMiles, ComaMiles }` (1.234,56 / 1,234.56),
    `enum Navegacion { Scroll, Paginas(u32) }`.
  - `struct AjustesVista { tam_texto: f32, densidad, fuente, cebra: bool, cuadricula, numeros_fila: bool,
    resaltar_vacias: bool, panel_estadisticas: bool, histograma_encabezado: bool, barra_celda: bool,
    barra_expresion: bool }` con `fn de_fabrica(v: Vista) -> Self`.
  - `struct Ajustes { vista: Vista, modo_color, acento: usize, formato_num, navegacion, limite_memoria:
    Option<u64>, bloque_mib: u32, tam_inicial: (u32, u32), vistas: [AjustesVista; 3], ultimo_archivo:
    Option<PathBuf> }` con `Default`, `fn vista_actual(&self) -> &AjustesVista`, `fn cargar() -> Ajustes`,
    `fn guardar(&self) -> io::Result<()>`, `fn restablecer_vista(&mut self)`.
  - Todo con `#[serde(default)]`: un JSON viejo o incompleto se carga sin error.

- [ ] **Paso 1: pruebas que fallan**

```rust
#[test] fn recomendado_y_tope_24_gib() {
    let ram = 24 * 1024 * MIB;
    assert_eq!(recomendado(ram) / MIB, 307);
    assert_eq!(tope(ram) / MIB, 2048);
}
#[test] fn limite_acotado() {
    let ram = 24 * 1024 * MIB;
    assert_eq!(limite(None, ram), recomendado(ram));
    assert_eq!(limite(Some(10 * MIB), ram), MINIMO);
    assert_eq!(limite(Some(9_000 * MIB), ram), tope(ram));
}
#[test] fn fabrica_por_vista() {
    let m = AjustesVista::de_fabrica(Vista::Minimal);
    assert_eq!((m.densidad, m.fuente, m.cuadricula), (Densidad::Comoda, FuenteDatos::Proporcional, Cuadricula::Horizontales));
    let d = AjustesVista::de_fabrica(Vista::Densa);
    assert_eq!((d.densidad, d.fuente, d.cuadricula, d.barra_celda, d.barra_expresion), (Densidad::Compacta, FuenteDatos::Mono, Cuadricula::Todas, true, true));
    let a = AjustesVista::de_fabrica(Vista::Analista);
    assert!(a.panel_estadisticas && a.histograma_encabezado);
}
#[test] fn json_incompleto_usa_valores_por_defecto() {
    let a: Ajustes = serde_json::from_str(r#"{"vista":"Densa"}"#).unwrap();
    assert_eq!(a.vista, Vista::Densa);
    assert_eq!(a.tam_inicial, (960, 600));
    assert_eq!(a.bloque_mib, 64);
    assert_eq!(a.navegacion, Navegacion::Scroll);
}
#[test] fn restablecer_solo_la_vista_actual() { /* cambia tam_texto en Densa y Minimal; restablece en Densa; Minimal conserva su cambio */ }
```

- [ ] **Paso 2:** `cargo test ram ajustes` → fallan (no existen).
- [ ] **Paso 3:** implementar. Vista por defecto Minimal, modo Sistema, acento 0 (esmeralda), `PuntoMiles`.
- [ ] **Paso 4:** `cargo test ram ajustes` → pasan.
- [ ] **Paso 5:** commit `Feat: Límite de memoria según la RAM y ajustes por vista`.

### Tarea 3: Dialecto y codificación

**Archivos:** crear `src/dialecto.rs`, `src/texto.rs`.

**Interfaces:**
- Produce `dialecto`: `enum Codificacion { Utf8, Utf8Bom, Utf16Le, Utf16Be, Windows1252 }`,
  `enum FinLinea { Lf, CrLf, Cr }`, `struct Dialecto { delimitador: u8, comillas: u8, encabezado: bool,
  codificacion: Codificacion, fin_linea: FinLinea }`, `pub fn detectar(muestra: &[u8]) -> Dialecto` (muestra =
  primeros 64 KiB), `pub fn por_extension(ruta: &Path, d: &mut Dialecto)` (`.tsv` fuerza tab).
- Produce `texto`: `pub fn a_utf8(bytes: &[u8], c: Codificacion) -> Cow<'_, str>` (quita BOM),
  `pub fn desde_utf8(s: &str, c: Codificacion, con_bom: bool) -> Vec<u8>`.
- Detección: codificación por BOM, si no UTF-8 válido, si no Windows-1252; delimitador entre `,` `;` `\t` `|`
  el que da la misma cantidad de campos (> 1) en más líneas de la muestra (fuera de comillas); encabezado si la
  primera fila no tiene números y alguna columna de las siguientes sí, o si todas sus celdas son únicas y no
  vacías.

- [ ] **Paso 1: pruebas que fallan** — `detecta_coma`, `detecta_punto_y_coma` (con decimales `1,5`),
  `detecta_tab`, `detecta_barra`, `coma_dentro_de_comillas_no_cuenta`, `detecta_bom_utf8`, `detecta_utf16le`,
  `detecta_windows1252` (bytes `0xF1` = «ñ»), `detecta_crlf`, `una_sola_columna` (sin delimitador → `,`,
  1 campo), `vacio_no_falla` (`detectar(b"")`), `encabezado_si`/`encabezado_no` (todo numérico),
  `ida_y_vuelta_1252` y `ida_y_vuelta_utf16` (`desde_utf8(a_utf8(b)) == b` para bytes 0x80–0xFF y texto con BOM).
- [ ] **Paso 2:** `cargo test dialecto texto` → fallan.
- [ ] **Paso 3:** implementar con `encoding_rs`.
- [ ] **Paso 4:** `cargo test dialecto texto` → pasan.
- [ ] **Paso 5:** commit `Feat: Detección de delimitador, encabezado y codificación`.

### Tarea 4: Filas y campos

**Archivos:** crear `src/filas.rs`.

**Interfaces:**
- Produce: `pub fn indexar(texto: &[u8], d: &Dialecto, cada: usize, desde: u64, en: &mut Vec<u64>,
  estado: &mut EstadoComillas) -> u64` (anota el byte de inicio de una de cada `cada` filas; devuelve cuántas
  filas vio; `estado` permite seguir en el bloque siguiente si una comilla quedó abierta);
  `pub struct EstadoComillas`; `pub fn campos(fila: &[u8], d: &Dialecto) -> Vec<Range<usize>>` (rangos crudos,
  con comillas); `pub fn valor(crudo: &str, comillas: u8) -> Cow<'_, str>` (quita comillas y `""` → `"`);
  `pub fn fin_de_fila(texto: &[u8], desde: usize, d: &Dialecto) -> usize`.

- [ ] **Paso 1: pruebas que fallan** — `filas_simples`, `salto_dentro_de_comillas` (una fila, no dos),
  `comillas_dobles_escapadas` (`"a ""b"""` → `a "b"`), `crlf_no_deja_cr_en_el_valor`,
  `ultima_fila_sin_salto`, `filas_desparejas` (fila de 2 campos y fila de 5 con encabezado de 3: `campos`
  devuelve 2 y 5), `indexar_cada_64` (1000 filas → 16 marcas, la primera 0), `indexar_por_bloques_igual_que_entero`
  (cortar el texto en dos en medio de un campo entre comillas da las mismas marcas que de una vez).
- [ ] **Paso 2:** `cargo test filas` → fallan.
- [ ] **Paso 3:** implementar sobre `csv-core` o a mano (bucle de bytes con estado de comillas); el resultado
  debe ser idéntico al de la prueba `indexar_por_bloques_igual_que_entero`.
- [ ] **Paso 4:** `cargo test filas` → pasan.
- [ ] **Paso 5:** commit `Feat: Lectura de filas y campos con comillas`.

### Tarea 5: Fuente de datos y CSV en memoria

**Archivos:** crear `src/tabla.rs`, `src/csv_memoria.rs`.

**Interfaces:**
- Produce `tabla`:

```rust
pub trait Fuente: Send {
    fn columnas(&self) -> usize;
    fn filas(&self) -> Option<u64>;            // None mientras se indexa
    fn encabezado(&self, col: usize) -> &str;
    fn celda(&mut self, fila: u64, col: usize) -> Cow<'_, str>;   // "" si no existe
    fn recorrer(&mut self, f: &mut dyn FnMut(u64, &[Cow<'_, str>]) -> bool); // false = cancelar
    fn editable(&self) -> bool;
    fn otro_lector(&self) -> io::Result<Box<dyn Fuente>>;  // lector independiente para el hilo de trabajo
}
pub struct TablaFija { pub encabezados: Vec<String>, pub filas: Vec<Vec<String>> }   // impl Fuente, no editable
pub fn encabezados_unicos(crudos: Vec<String>, columnas: usize) -> Vec<String>;
```

- Produce `csv_memoria`: `pub struct CsvMemoria` con `pub fn abrir(ruta: &Path, d: Dialecto) -> io::Result<Self>`,
  `pub fn desde_bytes(bytes: Vec<u8>, d: Dialecto) -> Self`, `pub fn rango_celda(&self, fila: u64, col: usize) ->
  Option<Range<usize>>` (rango crudo en el texto UTF-8), `pub fn texto(&self) -> &Arc<str>`, `pub fn dialecto(&self)
  -> &Dialecto`. Guarda el texto en UTF-8 (`Arc<str>`, compartido con `otro_lector`) y el inicio de **cada** fila
  (`indexar` con `cada = 1`). Abre con `FILE_SHARE_READ | FILE_SHARE_WRITE` para poder leer lo que Excel tiene abierto.
- Columnas = máximo de campos de cualquier fila.

- [ ] **Paso 1: pruebas que fallan** — `lee_ventas` (filas, columnas y una celda de `ejemplos/ventas.csv`),
  `sin_encabezado_nombra_columnas` (`columna_1`…), `encabezados_unicos` (`["monto","monto",""]` →
  `["monto","monto_2","columna_3"]`), `filas_desparejas_rellenan`, `vacio_cero_filas`, `solo_encabezado`,
  `una_columna`, `rango_celda_apunta_al_crudo` (incluye las comillas), `otro_lector_ve_lo_mismo`.
- [ ] **Paso 2:** `cargo test tabla csv_memoria` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test tabla csv_memoria` → pasan.
- [ ] **Paso 5:** commit `Feat: Tabla en memoria`.

### Tarea 6: CSV por partes

**Archivos:** crear `src/partes.rs`.

**Interfaces:**
- Consume: `filas::indexar`, `filas::campos`, `filas::valor`, `texto::a_utf8`, `Fuente`.
- Produce: `pub struct CsvPartes` con `pub fn abrir(ruta: &Path, d: Dialecto, bloque: u64, avisar: Box<dyn Fn(Progreso) + Send>) -> io::Result<Self>`,
  `pub enum Progreso { Indexando { bytes: u64, total: u64 }, Listo { filas: u64 } }`,
  `pub fn cambio_externo(&self) -> bool` (tamaño o fecha distintos a los del índice), `pub fn reindexar(&mut self)`;
  `impl Fuente` (editable si la codificación no es UTF-16). `pub const CADA: usize = 64`.
- El índice se arma en un hilo y se comparte (`Arc<RwLock<Vec<u64>>>`); `filas()` es `None` hasta terminar pero
  `celda` ya responde para las filas indexadas. Caché de los últimos 3 bloques. En UTF-16, los bloques se
  alinean a byte par.

- [ ] **Paso 1: pruebas que fallan** (con `bloque` de 4 KiB y archivos generados en `tempfile`):
  `celdas_iguales_que_en_memoria` (mismo archivo de 20 000 filas, 100 celdas al azar con semilla fija coinciden
  con `CsvMemoria`), `fila_que_cruza_bloques`, `comillas_que_cruzan_bloques`, `visible_mientras_indexa`
  (antes de `Listo`, la fila 0 ya se lee), `detecta_archivo_acortado` (truncar el archivo → `cambio_externo()`
  es true y tras `reindexar` las filas cuadran), `recorrer_ve_todas_las_filas`.
- [ ] **Paso 2:** `cargo test partes` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test partes` → pasan.
- [ ] **Paso 5:** commit `Feat: Lectura por partes con índice disperso`.

### Tarea 7: Tipos de columna

**Archivos:** crear `src/tipos.rs`.

**Interfaces:**
- Produce: `enum Tipo { Texto, Entero, Decimal, Fecha, Booleano, Vacio }`,
  `pub fn separador_decimal<'a>(muestra: impl Iterator<Item = &'a str>) -> u8` (`b'.'` o `b','`),
  `pub fn detectar<'a>(muestra: impl Iterator<Item = &'a str>, sep: u8) -> Tipo` (primeros 1000 no vacíos;
  ≥ 95 % deben cumplir), `pub fn numero(s: &str, sep: u8) -> Option<f64>` (acepta signo, `$`, espacios,
  separador de miles), `pub fn fecha(s: &str) -> Option<f64>` (días desde 1970 con fracción; `AAAA-MM-DD`,
  `DD/MM/AAAA`, con hora opcional `HH:MM[:SS]` y `T`), `pub fn booleano(s: &str) -> Option<bool>`
  (`true/false`, `sí/no`, `si/no`, `yes/no`, `1/0` solo si la columna entera es 0/1),
  `pub fn formatear(n: f64, f: FormatoNum, decimales: usize) -> String`.

- [ ] **Paso 1: pruebas que fallan** — `numero("1.234.567,89", b',') == Some(1234567.89)`,
  `numero("1,234,567.89", b'.') == Some(1234567.89)`, `numero("$ 45.000", b',') == Some(45000.0)`,
  `numero("-3,5", b',') == Some(-3.5)`, `numero("abc", b'.') == None`,
  `separador_decimal(["1,5","2,25"]) == b','`, `separador_decimal(["1.234.000","2.000"]) == b','` (puntos de miles),
  `fecha("2026-12-17") == fecha("17/12/2026")`, `fecha("2026-12-17T08:30") > fecha("2026-12-17")`,
  `detectar` para cada tipo, `detectar` con 3 % de valores raros sigue siendo `Decimal`,
  `formatear(1234.5, PuntoMiles, 2) == "1.234,50"`, `formatear(1234.5, ComaMiles, 2) == "1,234.50"`.
- [ ] **Paso 2:** `cargo test tipos` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test tipos` → pasan.
- [ ] **Paso 5:** commit `Feat: Tipos de columna, números y fechas`.

### Tarea 8: Estadísticas

**Archivos:** crear `src/estadisticas.rs`.

**Interfaces:**
- Consume: `tipos::{Tipo, numero, fecha}`.
- Produce: `pub struct Estadisticas { tipo: Tipo, total: u64, nulos: u64, unicos: u64, unicos_exacto: bool,
  min: Option<f64>, max: Option<f64>, media: Option<f64>, mediana: Option<f64>, desviacion: Option<f64>,
  histograma: [u32; 8], frecuentes: Vec<(String, u64)> }` (top 5),
  `pub struct Acumulador` con `pub fn nuevo(tipo: Tipo, sep: u8) -> Self`, `pub fn sumar(&mut self, v: &str)`,
  `pub fn terminar(self) -> Estadisticas`;
  `pub struct Resumen { suma: Option<f64>, promedio: Option<f64>, conteo: u64, numericos: u64 }`,
  `pub fn resumen<'a>(vals: impl Iterator<Item = &'a str>, sep: u8) -> Resumen`.
- Únicos exactos hasta 100 000 distintos; más allá `unicos_exacto = false`. Mediana exacta hasta 10 millones de
  valores numéricos; más allá `None`. Media y desviación con Welford. Histograma: 8 cubetas entre mín y máx;
  para texto, vacío.

- [ ] **Paso 1: pruebas que fallan** — `numeros_basicos` (`["1","2","3","4",""]` → total 5, nulos 1, min 1,
  max 4, media 2,5, mediana 2,5, desviación muestral 1,29099 ± 1e-4), `histograma_suma_total`,
  `frecuentes_ordenados`, `unicos_tope` (100 001 distintos → `unicos_exacto == false`), `fechas_min_max`,
  `resumen_ignora_texto` (`["10","x","20"]` → suma 30, promedio 15, conteo 3, numericos 2).
- [ ] **Paso 2:** `cargo test estadisticas` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test estadisticas` → pasan.
- [ ] **Paso 5:** commit `Feat: Estadísticas por columna y de la selección`.

### Tarea 9: Filtro por expresión

**Archivos:** crear `src/expresion.rs`.

**Interfaces:**
- Consume: `tipos::{numero, fecha}`.
- Produce: `pub enum Expr`, `pub struct ErrorExpr { pub pos: usize, pub mensaje: String }`,
  `pub fn parsear(s: &str, columnas: &[String]) -> Result<Expr, ErrorExpr>`,
  `impl Expr { pub fn cumple(&self, fila: &[Cow<'_, str>], seps: &[u8]) -> bool }`.
- Gramática: `o := y ("o" y)*`, `y := no ("y" no)*`, `no := "no" no | "(" o ")" | comparación`,
  `comparación := columna (op valor | "contiene" valor | "vacío" | "vacio")`, `op := = != > >= < <=`.
  Columna: nombre tal cual (sin espacios) o entre comillas dobles; sin distinguir mayúsculas. Valor: número,
  texto entre comillas o palabra. Si los dos lados son números o fechas se compara como número; si no, como texto
  sin distinguir mayúsculas. `contiene` sin distinguir mayúsculas ni tildes.

- [ ] **Paso 1: pruebas que fallan** — `mayor_que_numero` (`monto > 100000`), `texto_igual`
  (`ciudad = "Cali"` cumple con `cali`), `y_o_parentesis` (`(a = 1 o a = 2) y b vacío`), `no_niega`,
  `contiene_sin_tildes` (`notas contiene "credito"` cumple con «Crédito»), `columna_con_espacios`
  (`"fecha de pago" >= 2026-01-01`), `columna_inexistente_da_error_con_posicion`,
  `expresion_incompleta_da_error` (`monto >`).
- [ ] **Paso 2:** `cargo test expresion` → fallan.
- [ ] **Paso 3:** implementar (descenso recursivo).
- [ ] **Paso 4:** `cargo test expresion` → pasan.
- [ ] **Paso 5:** commit `Feat: Filtro por expresión`.

### Tarea 10: Consultas: filtrar, buscar y ordenar

**Archivos:** crear `src/consulta.rs`.

**Interfaces:**
- Consume: `Fuente`, `Expr`, `tipos`.
- Produce:

```rust
pub enum Sentido { Asc, Desc }
pub enum Filtro {
    Contiene { col: usize, texto: String },
    Rango { col: usize, min: Option<f64>, max: Option<f64> },     // números o fechas
    Valores { col: usize, valores: HashSet<String> },
    Expresion(Expr),
}
#[derive(Default)] pub struct Consulta { pub filtros: Vec<Filtro>, pub busqueda: String, pub orden: Option<(usize, Sentido)> }
pub enum Visibles { Todas, Lista(Vec<u64>) }
pub struct Contexto<'a> { pub tipos: &'a [Tipo], pub seps: &'a [u8], pub limite: u64, pub temporal: &'a Path,
                          pub cancelar: &'a AtomicBool, pub progreso: &'a dyn Fn(f32) }
pub fn ejecutar(f: &mut dyn Fuente, q: &Consulta, cx: &Contexto) -> Option<Visibles>;   // None = cancelada
pub fn valores_distintos(f: &mut dyn Fuente, col: usize, tope: usize) -> Option<Vec<(String, u64)>>; // None si > tope (1000)
```

- Todo se combina con Y. Búsqueda global: cualquier celda contiene el texto, sin distinguir mayúsculas ni tildes.
- Orden estable; vacíos al final en los dos sentidos; por número/fecha si la columna lo es, si no texto con
  comparación natural. Si clave + número de fila pasan `limite`, ordenamiento externo: tramos ordenados en
  `temporal` y mezcla.
- `Visibles::Todas` cuando no hay filtros, búsqueda ni orden.

- [ ] **Paso 1: pruebas que fallan** — `sin_consulta_todas`, `filtros_se_combinan_con_y`, `busqueda_global`,
  `orden_numerico_no_alfabetico` (`2 < 10`), `orden_estable`, `vacios_al_final_en_desc`,
  `ordenamiento_externo_igual_que_en_memoria` (50 000 filas con `limite` de 64 KiB da el mismo orden que con
  `limite` grande, y deja `temporal` vacío al terminar), `cancelar_devuelve_none`,
  `valores_distintos_respeta_tope`.
- [ ] **Paso 2:** `cargo test consulta` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test consulta` → pasan.
- [ ] **Paso 5:** commit `Feat: Filtros, búsqueda y orden`.

### Tarea 11: Copiar como…

**Archivos:** crear `src/copiar.rs`.

**Interfaces:**
- Produce: `pub enum Formato { Tsv, Markdown, Json, Sql }`,
  `pub fn copiar(encabezados: &[&str], filas: &[Vec<String>], tipos: &[Tipo], seps: &[u8], f: Formato, tabla: &str) -> String`,
  `pub fn nombre_tabla(ruta: &Path) -> String` (nombre del archivo en minúsculas, sin tildes, `[a-z0-9_]`).
- TSV con encabezados; tabs y saltos dentro de un valor se reemplazan por espacio. Markdown escapa `|`.
  JSON: arreglo de objetos con claves = encabezados; números y booleanos sin comillas según el tipo, vacío → `null`.
  SQL: un `INSERT INTO tabla (cols) VALUES (...), (...);` por cada 500 filas; columnas entre comillas dobles si
  hace falta; texto con `'` → `''`; vacío → `NULL`.

- [ ] **Paso 1: pruebas que fallan** — una prueba por formato con la misma tabla de 2 × 3 (con un vacío, un
  número `1.234,5`, un texto con `'` y otro con `|`) comparando contra el texto esperado exacto;
  `nombre_tabla("Ventas 2026 (copia).csv") == "ventas_2026_copia"`; `sql_parte_cada_500`.
- [ ] **Paso 2:** `cargo test copiar` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test copiar` → pasan.
- [ ] **Paso 5:** commit `Feat: Copiar como TSV, Markdown, JSON y SQL`.

### Tarea 12: Ediciones y guardado

**Archivos:** crear `src/guardar.rs`.

**Interfaces:**
- Consume: `CsvMemoria::{rango_celda, texto, dialecto}`, `texto::desde_utf8`.
- Produce:

```rust
pub struct Ediciones { /* celda (fila, col) → valor nuevo; pilas de deshacer/rehacer */ }
impl Ediciones {
    pub fn poner(&mut self, fila: u64, col: usize, antes: String, despues: String);
    pub fn deshacer(&mut self) -> Option<(u64, usize)>;
    pub fn rehacer(&mut self) -> Option<(u64, usize)>;
    pub fn valor(&self, fila: u64, col: usize) -> Option<&str>;
    pub fn pendientes(&self) -> bool;
}
pub fn citar(valor: &str, d: &Dialecto, columna_con_comillas: bool) -> String;
pub fn aplicar(texto: &str, cambios: &[(Range<usize>, String)]) -> String;        // CSV en memoria
pub fn aplicar_por_partes(origen: &Path, destino: &Path, cambios: &[(Range<u64>, Vec<u8>)]) -> io::Result<()>;
pub fn escribir_seguro(ruta: &Path, bytes: &[u8]) -> io::Result<()>;              // temporal + reemplazo
pub fn recuperar(ruta: &Path, bytes: &[u8]) -> io::Result<PathBuf>;               // %APPDATA%\Tabula\recuperadas
pub fn ruta_conflicto(ruta: &Path) -> PathBuf;                                    // «nombre (cambio externo).csv»
```

- Una celda que se edita para volver a su valor original deja de contar como cambio.
- `citar` pone comillas si el valor tiene delimitador, comillas, `\r` o `\n`, o si la columna ya las usaba.
- Copiar el patrón de `escribir` y del conflicto de `folio\src\nota.rs`.
- Para celdas que no existían en una fila despareja, se agregan los delimitadores que falten al final de esa fila.

- [ ] **Paso 1: pruebas que fallan** — `sin_ediciones_bytes_identicos` (abrir y guardar `puntoycoma_ansi.csv`
  sin cambios da exactamente los mismos bytes), `editar_una_celda_solo_cambia_esa` (diferencia de bytes solo en
  ese rango, CRLF y BOM intactos), `citar_si_hace_falta`, `volver_al_original_no_es_cambio`,
  `deshacer_rehacer`, `aplicar_por_partes_igual_que_en_memoria`, `celda_nueva_en_fila_corta`,
  `guardar_falla_deja_recuperada` (destino de solo lectura → error y la copia existe en `recuperadas`),
  `ruta_conflicto_nombre`.
- [ ] **Paso 2:** `cargo test guardar` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test guardar` → pasan.
- [ ] **Paso 5:** commit `Feat: Edición de celdas y guardado que respeta el archivo`.

### Tarea 13: Excel y Parquet

**Archivos:** crear `src/excel.rs`, `src/parquet.rs`.

**Interfaces:**
- Produce: `pub fn hojas(ruta: &Path) -> Result<Vec<String>, String>`,
  `pub fn abrir_hoja(ruta: &Path, hoja: usize) -> Result<TablaFija, String>` (fechas de Excel como
  `AAAA-MM-DD [HH:MM]`, números enteros sin `.0`); `pub fn abrir_parquet(ruta: &Path) -> Result<TablaFija, String>`
  (cada tipo Arrow a texto; nulos → vacío); `pub fn peso_estimado(ruta: &Path) -> u64` (para avisar si pasa el
  límite antes de abrir).

- [ ] **Paso 1: pruebas que fallan** (archivos generados en `tempfile` con `rust_xlsxwriter` y el escritor de
  `parquet`): `xlsx_dos_hojas` (nombres y contenido de la segunda), `xlsx_fecha_y_entero`,
  `parquet_tipos_basicos` (int, double, string, bool, date, nulo), `parquet_con_zstd`.
- [ ] **Paso 2:** `cargo test excel parquet` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test excel parquet` → pasan.
- [ ] **Paso 5:** commit `Feat: Abrir Excel y Parquet en solo lectura`.

### Tarea 14: Ventana, tema, iconos y apertura de archivos

**Archivos:** crear `src/tema.rs`, `src/iconos.rs`, `src/ventana.rs`; modificar `src/main.rs`.

**Interfaces:**
- Consume: todo lo anterior, `ajustes`, `ram`.
- Produce: `pub fn correr(ruta: Option<PathBuf>)`; `pub fn zoom_justo(contenido: (f32, f32), actual: Rect,
  trabajo: Rect) -> Rect` (`struct Rect { x, y, w, h: f32 }`); `pub fn elegir_fuente(ruta: &Path, ajustes:
  &Ajustes) -> io::Result<Box<dyn Fuente>>` (CSV/TSV: en memoria si el tamaño < `ram::limite`, si no por partes;
  xlsx/parquet: `TablaFija`); `iconos::dibujar(lienzo, nombre: &str, x, y, tam, color)`;
  `tema::Tema::para(ajustes)` con los colores del HTML y `ACENTOS: [(&str, Rgba, Rgba); 8]` (claro, oscuro),
  esmeralda primero.
- Partir de `folio\src\ventana.rs`: ventana sin marco, sombra, esquinas, DPI, arrastrar archivos, tema del
  sistema. Barra de título: icono, nombre del archivo, `filas × columnas`, selector de vista (tres iconos), candado,
  ajustes, botones de ventana. Doble clic en la barra → `zoom_justo`; otro doble clic → tamaño anterior.
  Ctrl + 1/2/3 cambian de vista. Ctrl + O abre otro archivo en otra ventana (mismo proceso, otro hilo de ventana
  como Folio). F5 vuelve a leer, Ctrl + W cierra, Ctrl + rueda / + / − / 0 cambian el tamaño del texto.
  Al volver a la ventana, si cambió el archivo, se recarga. Sin argumento: `ultimo_archivo`.
  Por ahora la zona de la tabla muestra solo el progreso de lectura.

- [ ] **Paso 1: pruebas que fallan** — `zoom_justo_no_pasa_85` (contenido enorme → 85 % del trabajo, centrado),
  `zoom_justo_ajusta_al_contenido` (contenido 700 × 400 dentro de pantalla grande → ese tamaño más barras, nunca
  menor que el actual), `elegir_fuente_por_tamano` (archivo de 2 MiB con límite de 50 MiB → memoria; con
  `bloque` de prueba y límite forzado a 1 MiB → partes).
- [ ] **Paso 2:** `cargo test ventana` → fallan.
- [ ] **Paso 3:** implementar.
- [ ] **Paso 4:** `cargo test` → pasan todas.
- [ ] **Paso 5:** `cargo run --release -- ejemplos\ventas.csv`: se abre 960 × 600 con el título y el contador
  correctos; doble clic en la barra agranda y vuelve; Ctrl + 1/2/3 cambia el icono activo; modo oscuro de
  Windows se respeta. Captura de pantalla para revisar.
- [ ] **Paso 6:** commit `Feat: Ventana de Tabula con zoom justo y selector de vista`.

### Tarea 15: La tabla: geometría, dibujo y selección

**Archivos:** crear `src/rejilla.rs`, `src/pintar.rs`; modificar `src/ventana.rs`.

**Interfaces:**
- Produce `rejilla`: `pub struct Geometria { alto_fila: f32, anchos: Vec<f32>, fijas: usize, ancho_numeros: f32,
  scroll: (f32, f32) }` con `fn filas_visibles(&self, alto: f32, total: u64) -> Range<u64>`,
  `fn fila_en(&self, y: f32) -> Option<u64>`, `fn col_en(&self, x: f32) -> Option<usize>`,
  `fn ancho_natural(muestras: &[f32], minimo: f32, maximo: f32) -> f32`;
  `pub fn pagina(n: u64, por_pagina: u32, total: u64) -> Range<u64>`;
  `pub struct Seleccion { ancla: (u64, usize), cursor: (u64, usize) }` con `fn rango(&self) -> (Range<u64>,
  Range<usize>)`, `fn mover(&mut self, df: i64, dc: i64, extender: bool, total: u64, cols: usize)`.
- Produce `pintar`: `pub fn tabla(lz, letras, t: &Tema, v: &AjustesVista, g: &Geometria, datos: &mut dyn Fuente,
  visibles: &Visibles, tipos: &[Tipo], sel: &Seleccion, area: Recorte)`.
- Scroll en scroll continuo: solo se dibujan las filas visibles, con desplazamiento con rueda, barras y teclas
  (todos los atajos de los grupos Navegar —salvo buscar e ir a— y Seleccionar de la tabla del diseño). Paginación: controles al pie (anterior, siguiente,
  ir a página, filas por página).
- Encabezado fijo arriba, números de fila y primera columna fijos a la izquierda. Encabezado con icono de tipo y
  nombre; números a la derecha con cifras tabulares; vacías tenues (rayadas si `resaltar_vacias`). Cebra,
  cuadrícula y densidad según la vista. Celdas con valor editado se marcan con un punto de acento.
- Barra de estado: filas, columnas, delimitador, codificación, tamaño del archivo, modo (memoria / por partes) y
  `Resumen` de la selección. En la vista Densa, barra de estado de color y barra de celda con el valor crudo.
- Ancho natural de cada columna medido con las primeras 200 filas (entre 60 y 360 px).

- [ ] **Paso 1: pruebas que fallan** — `filas_visibles_al_inicio_y_al_final`, `fila_en_respeta_encabezado`,
  `col_en_con_columnas_fijas`, `pagina_ultima_incompleta` (`pagina(3, 100, 250) == 200..250`),
  `seleccion_con_mayus_extiende`, `seleccion_no_sale_de_la_tabla`.
- [ ] **Paso 2:** `cargo test rejilla` → fallan.
- [ ] **Paso 3:** implementar geometría y selección; luego `pintar` y la conexión con `ventana.rs`
  (clic, arrastre, Mayús + clic, clic en número de fila / encabezado selecciona fila / columna).
- [ ] **Paso 4:** `cargo test` → pasan todas.
- [ ] **Paso 5:** a mano con `ventas.csv` y un CSV generado de 1 GB con límite bajado a 50 MiB: el scroll va
  fluido, la paginación funciona, las tres vistas se ven como en el HTML (comparar capturas con las tres
  direcciones), la suma de la selección cuadra. Medir memoria con el Administrador de tareas.
- [ ] **Paso 6:** commit `Feat: Tabla con scroll, paginación, selección y tres vistas`.

### Tarea 16: Ordenar, filtrar, buscar, ir a, copiar y estadísticas en la interfaz

**Archivos:** crear `src/paneles.rs`; modificar `src/ventana.rs`, `src/pintar.rs`.

**Interfaces:**
- Consume: `consulta::{ejecutar, valores_distintos}`, `expresion::parsear`, `estadisticas`, `copiar`.
- Clic en encabezado: asc → desc → original (flecha en el encabezado). Icono de filtro en el encabezado abre un
  panel: «contiene», rango mín–máx (números/fechas) y casillas de valores (si `valores_distintos` ≤ 1000).
  Ctrl + Mayús + F abre ese panel en la columna activa; Ctrl + Mayús + L quita todos los filtros.
  Columnas filtradas con el icono en acento. Vista Analista: filtros como chips quitables y «Mostrando X de Y».
  Vista Densa: barra de expresión; errores subrayados en la posición de `ErrorExpr`.
- Ctrl + F: búsqueda global con resaltado de coincidencias en las celdas visibles; F3 / Mayús + F3 siguiente /
  anterior. Ctrl + G: ir a fila o a `fila,columna`.
- Ctrl + C: TSV. Ctrl + Mayús + C: menú «Copiar como» (Markdown, JSON, SQL). Si la selección pasa 100 000 filas,
  se avisa antes de copiar.
- Ctrl + I o vista Analista: panel lateral con `Estadisticas` de la columna activa; vista Analista: mini
  histograma en cada encabezado (calculado en segundo plano al abrir, en modo memoria; en modo por partes solo
  bajo pedido).
- Cada consulta corre en el hilo de trabajo con `otro_lector()`; una nueva cancela la anterior; barra de
  progreso fina bajo la barra de título con botón para cancelar.

- [ ] **Paso 1:** implementar y conectar cada función.
- [ ] **Paso 2:** `cargo test` → pasan todas.
- [ ] **Paso 3:** a mano con `ventas.csv`: ordenar por monto da orden numérico; filtrar por ciudad y por
  expresión `monto > 100000 y activo = true` da las mismas filas que calcular a mano; copiar como JSON y pegar en
  un editor da JSON válido; el panel de estadísticas muestra lo mismo que la prueba de la Tarea 8 con esos
  datos. En el CSV de 1 GB: ordenar muestra progreso, se puede cancelar y la ventana sigue respondiendo.
- [ ] **Paso 4:** commit `Feat: Ordenar, filtrar, buscar, copiar y estadísticas en la interfaz`.

### Tarea 17: Edición con candado

**Archivos:** modificar `src/ventana.rs`, `src/pintar.rs`; copiar `folio\src\editor.rs` para el texto dentro de
la celda.

**Interfaces:**
- Consume: `guardar::*`, `Fuente::editable`.
- Candado cerrado al abrir. Ctrl + E o clic lo alterna; en `TablaFija` y en UTF-16 por partes queda deshabilitado
  con la ayuda «Solo lectura: Excel/Parquet no se editan».
- Con candado abierto: doble clic, F2 o escribir abre el editor sobre la celda; Intro confirma y baja,
  Tab confirma y va a la derecha, Esc cancela; Supr vacía las celdas seleccionadas (un solo paso de deshacer);
  Ctrl + Z / Ctrl + Y.
- Guardado: en memoria, 0,7 s después del último cambio, al cerrar el candado y al cerrar la ventana
  (`escribir_seguro`). Por partes: al cerrar el candado, al cerrar la ventana o con Ctrl + S
  (`aplicar_por_partes` a un temporal y reemplazo, con progreso), y «Cambios sin guardar» en la barra de estado.
  Si guardar falla: aviso y `recuperar`. Si el archivo cambió afuera con ediciones pendientes: lo editado va a
  `ruta_conflicto` y se recarga el original.

- [ ] **Paso 1:** implementar.
- [ ] **Paso 2:** `cargo test` → pasan todas.
- [ ] **Paso 3:** a mano: abrir `puntoycoma_ansi.csv`, intentar escribir con candado cerrado (no pasa nada),
  abrirlo, editar una celda con «ñ», esperar 1 s, cerrar; `fc /b` contra una copia previa muestra solo esa celda
  cambiada. Abrirlo en Excel, editar en Tabula: aparece el aviso y la copia en `recuperadas`.
- [ ] **Paso 4:** commit `Feat: Edición de celdas con candado y guardado automático`.

### Tarea 18: Panel de Ajustes

**Archivos:** modificar `src/paneles.rs`, `src/ventana.rs`.

**Interfaces:**
- Consume: `Ajustes`, `ram::{ram_total, recomendado, tope, MINIMO}`.
- F1 (y un botón «Atajos» al pie del panel de Ajustes) muestra la hoja de atajos: la misma tabla de la sección
  «Atajos» del diseño, agrupada en Archivo, Navegar, Datos, Edición y Ventana.
- Ctrl + , o el engranaje abre el panel (como en Folio). Secciones: **Vista** (Minimal / Densa / Analista y
  «Restablecer vista»), **Apariencia** (modo de color, 8 acentos, tamaño de texto, densidad, fuente de datos,
  cebra, cuadrícula, números de fila, resaltar vacías), **Datos** (formato numérico, navegación scroll/paginación
  con filas por página 100/500/1000/5000), **Memoria** (deslizador del límite entre 50 MiB y el tope, con marca y
  texto «Recomendado para tu equipo: 307 MB · Tope: 2 GB»; tamaño de bloque 50–100 MB), **Ventana** (tamaño
  inicial). Cada cambio se ve al instante y se guarda en `ajustes.json`. Los de apariencia se guardan en la vista
  actual.

- [ ] **Paso 1:** implementar.
- [ ] **Paso 2:** a mano: cada control cambia la tabla en vivo; cerrar y abrir conserva todo; los cambios en la
  vista Densa no afectan a Minimal; el texto de memoria muestra los valores de este equipo (24 GB → 307 MB / 2 GB).
- [ ] **Paso 3:** commit `Feat: Panel de ajustes`.

### Tarea 19: Hojas de Excel, instalación y README

**Archivos:** crear `src/instalar.rs` (desde el de Folio), `README.md`, `LICENSE` (MIT, como Folio); modificar
`src/ventana.rs`, `src/pintar.rs`.

**Interfaces:**
- Pestañas de hojas al pie para `.xlsx` con varias hojas; se carga solo la hoja visible (`excel::abrir_hoja` en el
  hilo de trabajo). Antes de abrir un xlsx/parquet con `peso_estimado` > límite: aviso con «Abrir igual» / «Cancelar».
- `--instalar`: copia a `%LOCALAPPDATA%\Programs\Tabula`, registra `.csv` y `.tsv` (no `.xlsx` ni `.parquet`),
  acceso en Inicio, agrega la carpeta al PATH del usuario (`HKCU\Environment\Path`, sin duplicar, y avisa con
  `WM_SETTINGCHANGE`), y abre la página de apps predeterminadas. `--desinstalar` revierte todo, incluido el PATH.
- README con la estructura del de Folio (`folio\README.md`): logo centrado, nombre, una línea de resumen;
  captura principal; «Qué hace» breve en viñetas; **capturas de las tres vistas** (`docs/vista-minimal.png`,
  `docs/vista-densa.png`, `docs/vista-analista.png`) y una del panel de Ajustes (`docs/ajustes.png`); tabla
  completa de **atajos de teclado** (copiada de la sección «Atajos» del diseño); instalación (`cargo build --release`, `--instalar`, uso de `tabula <ruta>`);
  «Cómo está hecho» y memoria medida; licencia MIT.
- Capturas reproducibles: opción oculta `tabula --captura <archivo> <vista> <salida.png> [claro|oscuro]`, que
  dibuja la ventana de 1180 × 694 en un `Pixmap` sin mostrarla y la guarda como PNG.

- [ ] **Paso 1:** prueba que falla en `instalar.rs`: `agregar_a_path_sin_duplicar` y `quitar_de_path` sobre
  cadenas (`fn path_con(actual: &str, carpeta: &str) -> String`, `fn path_sin(actual: &str, carpeta: &str) -> String`).
- [ ] **Paso 2:** `cargo test instalar` → falla; implementar; → pasa.
- [ ] **Paso 3:** implementar hojas, aviso, `--captura`, las capturas con `ejemplos\ventas.csv` y el README.
- [ ] **Paso 4:** a mano: `cargo build --release`, `.\target\release\tabula.exe --instalar`, abrir una terminal
  nueva y correr `tabula ejemplos\ventas.csv`; doble clic en un `.csv` en el Explorador abre Tabula (después de
  elegirla como predeterminada); un xlsx de dos hojas muestra las pestañas.
- [ ] **Paso 5:** commit `Feat: Hojas de Excel, instalación con comando en la terminal y README`.

### Tarea 20: Verificación final

- [ ] **Paso 1:** `cargo test` → todo pasa; `cargo build --release` sin advertencias nuevas.
- [ ] **Paso 2:** medir y anotar en el README: tiempo hasta ver la tabla con un CSV de 10 MB (meta < 0,3 s),
  memoria propia con 10 MB (meta < ~20 MB más los datos), con 1 GB por partes y con un CSV de 10 GB generado
  (abre, scroll fluido, ordenar con progreso y cancelable).
- [ ] **Paso 3:** recorrer los cinco puntos de «Puntos que ninguna prueba de tarea cubre sola» a mano con
  archivos reales.
- [ ] **Paso 4:** commit `Docs: Medidas de rendimiento` y `git push`; comprobar en
  `gh repo view K31NER/tabula --web` que el README muestra logo y capturas y que el repo sigue privado.
