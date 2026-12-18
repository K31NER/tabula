<p align="center">
  <img src="assets/icono.png" width="112" alt="Logo de Tabula">
</p>

<h1 align="center">Tabula</h1>

<p align="center">Visor de tablas nativo para Windows: abre un CSV al instante, sin Excel.</p>

Visor de **CSV** para Windows pensado para quien abre tablas solo para mirarlas. Doble clic en un `.csv`, o
`tabula ventas.csv` en la terminal, y la tabla está en pantalla en una fracción de segundo. Es 100 % nativo, escrito
en Rust y dibujado sin navegador: una ventana pequeña que gasta unos pocos MB y crece con doble clic en la barra lo
justo para ver los datos.

![Tabula, vista Minimal](capturas/minimal-oscuro.png)

## Qué hace

- **Tres vistas**, se cambian al vuelo con **Ctrl + 1 / 2 / 3** o con el selector de la barra:
  - **Minimal**: para mirar rápido.
  - **Densa**: para desarrollo, con letra monoespaciada, cuadrícula completa, letra de columna, tipo de dato,
    barra de celda y filtro por expresión.
  - **Analista**: histograma y datos en cada encabezado, filtros en chips y panel lateral de estadísticas.

  Cada vista guarda sus propios ajustes.
- **Abre lo que sea, rápido**: detecta solo el delimitador (`,` `;` tabulación `|`), la codificación (UTF-8,
  UTF-16, ANSI) y si hay encabezado. Si se equivoca, se corrige con un clic en la barra de estado.
- **Archivos enormes**: lo que cabe en tu límite de memoria se carga entero. Lo que no, se lee **por partes**,
  y la tabla se ve mientras se indexa. El límite viene recomendado según tu RAM (RAM ÷ 80, con un tope de RAM ÷ 12)
  y lo ajustas en Ajustes. Puedes navegar con **scroll continuo** o con **paginación**.
- **Ordenar, filtrar y buscar**:
  - Clic en el encabezado para ordenar (orden natural, los vacíos al final).
  - Filtro por columna: contiene, rango para números y fechas, o lista de valores con casillas.
  - Búsqueda en toda la tabla.
  - Filtro escrito: `monto > 100000 y ciudad = "Cali"`. Mientras escribes, sugiere las columnas del archivo, los
    operadores y los conectores (Tab o Intro para aceptar).
- **Estadísticas**: tipo detectado, vacías, únicos, mínimo, máximo, media, mediana, desviación, distribución y
  valores más frecuentes. La suma y el promedio de la selección aparecen en la barra de estado.
- **Copiar como**: TSV (se pega directo en Excel), Markdown, JSON o `INSERT` de SQL.
- **Edición con candado**: todo abre en solo lectura. Con el candado (o **Ctrl + E**) editas celdas y se guarda
  solo a los 0,7 s, como Folio. Se guarda en un archivo temporal que luego reemplaza al original, así nunca queda a
  medias. **Solo cambian las celdas que tocaste**: el delimitador, las comillas, la codificación y los saltos de
  línea quedan como estaban.
- **Agregar filas** a un CSV o TSV con **Ctrl + N** o el botón **+**: el panel derecho muestra un formulario con un
  campo por columna según su tipo. Los números se revisan al escribir, las fechas traen la de hoy (y la hora, si
  la columna la lleva), en el formato de la columna y con calendario de meses y años; los sí/no son un interruptor
  (Supr los deja vacíos) y los textos con pocos valores los sugieren. Al confirmar, la fila se escribe **al final
  del archivo** con su mismo formato, sin reescribirlo (en archivos de GB también: solo se lee lo agregado), queda
  resaltada un momento y se puede deshacer la última agregada.
- **Bases SQLite** (`.db`, `.sqlite`, `.sqlite3`), solo para ver: cada tabla y vista es una pestaña al pie, con los
  mismos filtros, orden, búsqueda, estadísticas y «copiar como» que un CSV. Las tablas enormes no se cargan enteras
  (2 millones de filas abren en 0,2 s).
- **Excel y Parquet**, solo para ver: se abren desde Tabula (Ctrl + O o arrastrando el archivo). Si un Excel tiene
  varias hojas, aparecen pestañas.
- **Ventanas o pestañas**: en Ajustes eliges si otra tabla se abre en una ventana nueva o en una pestaña, como en
  un navegador. En modo pestañas, el doble clic en un `.csv` o `tabula archivo.csv` la abre en la ventana que ya
  está abierta.
- **Pantalla de inicio** con un botón para buscar el archivo y la lista de tablas recientes.
- Sigue el tema claro u oscuro de Windows y ofrece 8 colores de acento. Si otro programa cambia el archivo, la tabla
  se actualiza al volver a la ventana.

| Densa | Analista |
|---|---|
| ![Vista Densa](capturas/densa-claro.png) | ![Vista Analista](capturas/analista-oscuro.png) |

| Ajustes (Ctrl + ,) | Atajos (F1) |
|---|---|
| ![Ajustes](capturas/ajustes.png) | ![Atajos](capturas/atajos.png) |

## Atajos

| Atajo | Qué hace |
|---|---|
| **Archivo** | |
| Ctrl + O | Abrir una tabla |
| Ctrl + W | Cerrar la pestaña (con la última vuelve al inicio) |
| Ctrl + Tab / Ctrl + Mayús + Tab | Pestaña siguiente / anterior |
| F5 | Volver a leer el archivo |
| Ctrl + S | Guardar ahora (en archivos grandes se guarda así, al cerrar el candado o al salir) |
| **Navegar** | |
| Flechas | Moverse por las celdas |
| Re Pág / Av Pág | Una pantalla arriba o abajo |
| Inicio / Fin | Primera o última columna |
| Ctrl + Inicio / Fin | Primera o última celda |
| Ctrl + G | Ir a una fila (o `fila, columna`) |
| Alt + ← / → | Página anterior o siguiente (en paginación) |
| **Seleccionar** | |
| Mayús + flechas, Mayús + clic | Ampliar la selección |
| Ctrl + A | Seleccionar todo |
| Ctrl + Espacio / Mayús + Espacio | Toda la columna / toda la fila |
| Ctrl + C | Copiar (TSV, para pegar en Excel) |
| Ctrl + Mayús + C, clic derecho | Copiar como Markdown, JSON o SQL |
| **Datos** | |
| Clic en el encabezado | Ordenar: ascendente, descendente, sin orden |
| Ctrl + F | Buscar en la tabla |
| F3 / Mayús + F3 | Siguiente o anterior coincidencia |
| Ctrl + Mayús + F | Filtrar la columna actual |
| Ctrl + Mayús + L | Quitar todos los filtros |
| Tab / ↑ ↓ (en el filtro escrito) | Aceptar o elegir una sugerencia |
| Ctrl + I | Panel de estadísticas |
| **Edición** | |
| Ctrl + E | Abrir o cerrar el candado |
| Intro, F2, doble clic | Editar la celda |
| Supr | Vaciar las celdas seleccionadas |
| Ctrl + Z / Ctrl + Y | Deshacer / rehacer |
| Esc | Cancelar la edición |
| Ctrl + N | Agregar filas (formulario en el panel derecho) |
| Tab / Intro | Siguiente campo del formulario (Intro en el último confirma) |
| Ctrl + Intro | Confirmar la fila nueva |
| **Ventana** | |
| Doble clic en la barra | Zoom justo (y otra vez, el tamaño de antes) |
| Ctrl + 1 / 2 / 3 | Vista Minimal, Densa, Analista |
| Ctrl + rueda, Ctrl + + / − / 0 | Tamaño del texto |
| Ctrl + , | Ajustes |
| F1 | Lista de atajos |

## Instalación

```powershell
cargo build --release
.\target\release\tabula.exe --instalar
```

El instalador hace esto:

- Copia Tabula a `%LOCALAPPDATA%\Programs\Tabula`. No pide permisos de administrador.
- Registra Tabula para abrir `.csv` y `.tsv`.
- Agrega Tabula al `PATH` de tu usuario, para que `tabula archivo.csv` funcione en cualquier terminal nueva.
- Pone un acceso en el menú Inicio.
- Abre la página de Windows para elegir Tabula como **app predeterminada**. Windows no deja que un programa se ponga
  solo como predeterminado, así que ahí eliges Tabula para `.csv`.

`tabula.exe --desinstalar` deshace todo lo anterior.

```powershell
tabula ventas.csv          # ruta relativa o absoluta
tabula                     # abre la última tabla
```

Los ajustes se guardan en `%APPDATA%\Tabula\ajustes.json`. Si un guardado falla, una copia de lo editado queda en
`%APPDATA%\Tabula\recuperadas`.

## Licencia

[MIT](LICENSE)
