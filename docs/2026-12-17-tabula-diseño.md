# Tabula: diseño

Fecha: 2026-12-17 · Estado: completo, pendiente de aprobación

## Para qué

Casi siempre que abro un CSV es solo para mirarlo, y Excel es lento y pesado para eso. Tabula es un visor de
tablas nativo para Windows: abre al instante, gasta muy poca memoria y está pensado para desarrolladores y
analistas de datos. Es hermana de Folio (`Desktop\Otros\folio`): misma familia visual, misma base técnica y
los mismos gestos (candado, Ajustes con Ctrl + ,, guardado seguro).

## Objetivos

- Abrir un `.csv` o `.tsv` con **doble clic** en el Explorador, o desde la terminal con `tabula <ruta>` (ruta
  relativa o absoluta). Es una sola app: el comando abre la misma ventana.
- **Ventana pequeña al abrir.** Doble clic en la barra de título hace un **zoom «justo»**, como el de macOS: la
  ventana crece hasta el ancho natural de las columnas y el alto de las filas, sin pasar de ~85 % de la pantalla
  y centrada. Otro doble clic la devuelve a su tamaño anterior. Se puede maximizar del todo con el botón.
- Estética moderna «como Mac pero mejor»: ventana sin marco, esquinas redondeadas, sombra de Windows 11, iconos
  de trazo propios (nunca emojis), claro/oscuro.
- Funciones de la primera versión:
  - **Ordenar** (clic en el encabezado: asc → desc → original) y **filtrar** (por columna y búsqueda global).
    Filtro de columna (decisión de quien diseña): texto que contiene; rango mín–máx en columnas de número o
    fecha; y lista de valores con casillas, como Excel, cuando la columna tiene hasta 1000 valores distintos.
    Los filtros de varias columnas y la búsqueda global se combinan con Y. Un icono en el encabezado marca las
    columnas filtradas.
  - **Estadísticas por columna**: tipo detectado, mín, máx, media, nulos, únicos, histograma pequeño; en la
    barra de estado, suma / promedio / conteo de la selección.
  - **Copiar como…**: Markdown, JSON, SQL `INSERT`, TSV (para pegar en Excel).
  - **Editar celdas** de CSV/TSV, detrás de un candado (ver «Edición»).
  - **Abrir `.xlsx` y `.parquet`** desde dentro de la app (Ctrl + O o arrastrando), solo lectura.
- **Archivos grandes** con carga por partes (ver «Memoria»).

## No objetivos

- No es una hoja de cálculo: no hay fórmulas, gráficos, formato de celdas ni varias hojas editables.
- No escribe `.xlsx` ni `.parquet`.
- No se registra para `.xlsx` ni `.parquet` (Excel sigue siendo la app de esos archivos).
- No agrega, borra ni reordena filas o columnas en la primera versión: solo se cambia el valor de celdas.

## Lo que la haría un fracaso aunque funcione

- Que tarde en abrir o gaste como un navegador. Meta: abrir un CSV de 10 MB en menos de 0,3 s y quedar por
  debajo de ~20 MB propios más los datos.
- Que modifique un archivo sin que yo lo haya editado, o que cambie lo que no toqué (delimitador, comillas,
  codificación, saltos de línea, BOM).
- Que se trabe la ventana mientras lee, ordena o calcula: todo lo pesado va en un hilo aparte con progreso.

## Cómo se construye (enfoque elegido)

Se consideraron tres formas:

| Enfoque | A favor | En contra |
|---|---|---|
| **A. Base de Folio** (Win32 propia + tiny-skia + cosmic-text) | ~0,1 s al abrir, 5–15 MB, mismo aspecto que Folio, se reutiliza código probado | La tabla (scroll, selección, columnas fijas) se dibuja a mano |
| B. egui | Tablas y controles listos | 60–120 MB, usa GPU, estilo propio difícil de afinar |
| C. Tauri (webview) | El diseño HTML tal cual | 80 MB+, abre lento |

**Elegido: A**, por ser lo más nativo y liviano.

Bibliotecas: `csv` (lectura rápida), `calamine` (xlsx), `parquet` de arrow-rs sin funciones extra (suma unos
4–6 MB al `.exe`; se acepta), `windows-sys`, `tiny-skia`, `cosmic-text`, `serde`/`serde_json` (ajustes).

Se copian de Folio y se adaptan: ventana sin marco y su manejo de mensajes (`ventana.rs`), tema claro/oscuro
(`tema.rs`), utilidades de sistema (`sistema.rs`), texto (`letras.rs`, `pincel.rs`), instalación (`instalar.rs`)
y el guardado a archivo temporal + reemplazo.

El código vive en `Desktop\Otros\tabula`.

## Abrir archivos

- `tabula <ruta>`: el `.exe` se instala en `%LOCALAPPDATA%\Programs\Tabula` y el instalador agrega esa carpeta
  al PATH del usuario, para que el comando funcione en cualquier terminal. El programa no tiene consola: el
  comando vuelve al instante y se abre la ventana.
- `tabula --instalar` / `--desinstalar`, como Folio: registra `.csv` y `.tsv`, crea el acceso en Inicio y abre la
  página de Windows para elegirla como predeterminada.
- Sin argumento: abre el último archivo. Un archivo por ventana; abrir otro desde dentro abre otra ventana.
- **Detección automática** de delimitador (`,` `;` tab `|`), encabezado, codificación (UTF-8, UTF-8 con BOM,
  UTF-16, ANSI/Windows-1252) y saltos de línea. Se muestran en la barra de estado y se pueden corregir a mano.
  Corregir uno vuelve a leer el archivo con lo corregido, y desde ahí eso es lo que se usa también para
  guardar: la corrección describe cómo es el archivo de verdad. No convierte el archivo a otro formato.
- Si otro programa cambia el archivo, se recarga al volver a la ventana (como Folio).

## Edición (candado)

- Todo archivo abre **bloqueado**: solo se ve. El candado de la barra de título (o Ctrl + E) desbloquea.
- En `.xlsx` y `.parquet` el candado aparece deshabilitado, con un aviso de que son solo lectura.
- Desbloqueado: doble clic, F2 o empezar a escribir edita la celda; Intro confirma, Esc cancela; Ctrl + Z / Y.
- **Guardado como Folio**: automático 0,7 s después de dejar de editar, al bloquear y al cerrar. Se escribe a un
  temporal y luego se reemplaza el original.
- Se reescribe **solo lo editado**: el resto del archivo se copia byte a byte, con el mismo delimitador, comillas,
  codificación, BOM y saltos de línea. Una celda editada lleva comillas solo si las necesita (o si su columna ya
  las usaba).
- En archivos grandes (modo por partes) el guardado no es cada 0,7 s, porque reescribir GB tarda: se guarda al
  bloquear, al cerrar o con Ctrl + S, y la barra de estado muestra «cambios sin guardar».

## Memoria: todo en memoria o por partes

- **Límite de carga en memoria** (en Ajustes): si el archivo pesa menos que el límite, se carga entero; si pesa
  más, se lee por partes.
- El valor **recomendado** y el **tope** se calculan con la RAM del equipo (`GlobalMemoryStatusEx`):
  - recomendado ≈ RAM / 80 (24 GB → ~300 MB)
  - tope ≈ RAM / 12 (24 GB → 2 GB)
  - El usuario puede elegir cualquier valor entre 50 MB y el tope; Ajustes muestra el recomendado.
- **Modo por partes**: una primera pasada en segundo plano arma un índice con el byte donde empieza cada fila
  (8 bytes por fila; la tabla ya se ve mientras se indexa). Se leen bloques de **64 MB** (ajustable entre 50 y
  100 MB) alrededor de lo que está en pantalla y se guardan los últimos pocos en una caché.
- Ordenar, filtrar, buscar y las estadísticas en modo por partes se hacen recorriendo el archivo en segundo
  plano, con progreso y cancelación. Para ordenar, solo se guarda en memoria la columna de orden más el índice.
- **Índice disperso** (decisión de quien diseña): en modo por partes el índice guarda el byte de inicio de una de
  cada 64 filas, no de todas; así un archivo de decenas de GB cabe en pocos MB de índice. Llegar a una fila exacta
  lee como mucho 63 filas desde el punto anotado.
- **Ordenar en modo por partes**: se guarda en memoria la clave de la columna más el número de fila. Si eso pasa
  el límite de memoria, se ordena por tramos en temporales de `%TEMP%\Tabula` y se mezclan (ordenamiento externo).
- No hay tamaño máximo de archivo fijado; la meta probada es un CSV de 10 GB.
- **Excel y Parquet** se cargan enteros (calamine no lee por partes; Parquet se lee por grupos de filas). Si
  pasan el límite se avisa antes de abrir.
- **Excel con varias hojas**: pestañas de hojas al pie de la ventana; se carga solo la hoja que se está viendo.

## Navegación: paginación o scroll continuo

En Ajustes, el usuario elige:

- **Scroll continuo** (por defecto): una sola tabla larga; solo se dibujan las filas visibles.
- **Paginación**: páginas de N filas (100 / 500 / 1000 / 5000), con controles anterior/siguiente e ir a página.

Los dos modos funcionan igual con el archivo entero en memoria o leído por partes.

## Ajustes (Ctrl + ,)

Vista (Minimal / Densa / Analista), modo de color (Sistema / Claro / Oscuro), color de acento, tamaño de texto, densidad de filas (Compacta /
Cómoda / Amplia), fuente de datos (Mono / Proporcional), filas cebra, líneas de cuadrícula (ninguna /
horizontales / todas), formato numérico (1.234,56 o 1,234.56), números de fila, resaltar vacías, tamaño
inicial de la ventana, navegación (scroll / paginación y filas por página), límite de memoria y tamaño de bloque.
Se guardan en `%APPDATA%\Tabula\ajustes.json`.

## Atajos

Lista completa. Va en el README y en la hoja de atajos de la app (F1).

| Grupo | Atajo | Qué hace |
|---|---|---|
| Archivo | Ctrl + O | Abrir otro archivo (en otra ventana) |
| | Ctrl + S | Guardar ya |
| | F5 | Volver a leer el archivo |
| | Ctrl + W | Cerrar la ventana |
| Navegar | Flechas, Re Pág / Av Pág | Moverse por celdas y pantallas |
| | Ctrl + Inicio / Ctrl + Fin | Primera / última celda |
| | Alt + ← / Alt + → | Página anterior / siguiente (paginación) |
| | Ctrl + G | Ir a fila o a fila,columna |
| | Ctrl + F | Buscar en toda la tabla |
| | F3 / Mayús + F3 | Siguiente / anterior coincidencia |
| Seleccionar | Mayús + flechas, Mayús + clic | Extender la selección |
| | Ctrl + Espacio / Mayús + Espacio | Seleccionar columna / fila |
| | Ctrl + A | Seleccionar todo |
| Datos | Clic en el encabezado | Ordenar: asc → desc → original |
| | Ctrl + Mayús + F | Filtro de la columna activa |
| | Ctrl + Mayús + L | Quitar todos los filtros |
| | Ctrl + I | Estadísticas de la columna |
| | Ctrl + C | Copiar (TSV, para pegar en Excel) |
| | Ctrl + Mayús + C | Copiar como Markdown, JSON o SQL |
| Edición | Ctrl + E | Candado: bloquear / editar |
| | F2, Intro o escribir | Editar la celda |
| | Intro / Tab / Esc | Confirmar y bajar / confirmar y a la derecha / cancelar |
| | Supr | Vaciar las celdas seleccionadas |
| | Ctrl + Z / Ctrl + Y | Deshacer / rehacer |
| Ventana | Doble clic en la barra | Zoom justo / tamaño anterior |
| | Ctrl + 1 / 2 / 3 | Vista Minimal / Densa / Analista |
| | Ctrl + rueda, Ctrl + + / − / 0 | Tamaño del texto |
| | Ctrl + , | Ajustes |
| | F1 | Hoja de atajos |

## Logo, repositorio y README

- Logo diseñado con la skill `logo-design-skill` (github.com/kaankiziltug/logo-design-skill), de la misma familia
  que el de Folio; el usuario elige entre los conceptos antes de exportarlo.
- Repositorio **privado** en GitHub (`K31NER/tabula`, como `K31NER/folio`), licencia MIT.
- README como el de Folio: logo, resumen breve, capturas (las tres vistas y Ajustes), qué hace, lista de atajos,
  instalación y cómo está hecho.

## Aspecto

Referencia visual: `Desktop\Tabula - propuestas de diseño.html`. **Las tres direcciones son vistas de la app**,
intercambiables en cualquier momento, porque sirven para casos distintos:

| Vista | Para qué | Qué muestra |
|---|---|---|
| **Minimal** (por defecto) | Mirar rápido | Fuente proporcional con cifras tabulares, solo líneas horizontales, mucho aire |
| **Densa** | Desarrollador | Todo en Cascadia Mono, filas compactas, barra de celda (valor completo de la celda activa), barra de filtro por expresión, barra de estado de color |
| **Analista** | Explorar datos | Mini histograma en cada encabezado, filtros como chips, panel lateral con estadísticas de la columna |

- Se cambia desde Ajustes («Vista»), desde un selector en la barra de título y con Ctrl + 1 / 2 / 3.
- Las tres usan los mismos datos, la misma selección, filtros y orden: cambiar de vista es instantáneo y no
  vuelve a leer el archivo.
- Cada vista es un punto de partida (densidad, fuente, cuadrícula, paneles visibles). Lo que el usuario ajusta en
  Ajustes se guarda **por vista**; «Restablecer vista» vuelve a sus valores de fábrica.
- El color, el acento y el modo claro/oscuro son globales, comunes a las tres.
- Se recuerda la última vista usada.
- **Filtro por expresión** (barra de la vista Densa; decisión de quien diseña): comparaciones `= != > >= < <=`,
  `contiene`, `vacío`, combinadas con `y` / `o` y paréntesis, con nombres de columna tal cual o entre comillas.
  Por dentro es el mismo motor de filtros que el de las otras vistas.
- Las pestañas que se ven en el mockup de la vista Densa no entran en la primera versión: sigue siendo un
  archivo por ventana (decisión de quien diseña).

## Lo que queda a criterio de quien la construya

Estructura interna de módulos, la heurística exacta de detección de tipos y delimitador, el tamaño de la caché
de bloques, el diseño del histograma y la forma de los diálogos (copiar como…, ir a).
