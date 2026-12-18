// Sin consola: es una ventana.
#![windows_subsystem = "windows"]

//! Tabula: abre un CSV (o un Excel o Parquet) en una ventana pequeña y lo muestra como tabla, al instante.
//! Todo nativo (ventana de Windows, dibujo por software) para que gaste poca memoria.

#![allow(dead_code)]

mod agregar;
mod ajustes;
mod consulta;
mod calendario;
mod copiar;
mod csv_memoria;
mod dialecto;
mod estadisticas;
mod excel;
mod expresion;
mod filas;
mod formulario;
mod guardar;
mod instalar;
mod lector_parquet;
mod lector_sqlite;
mod modo_agregar;
mod iconos;
mod letras;
mod paneles;
mod partes;
mod pincel;
mod pestanas;
mod pintar;
mod ram;
mod rejilla;
mod sistema;
mod tabla;
mod tema;
mod texto;
mod tipos;
mod trabajo;
mod ventana;

/// Carpeta de datos de Tabula: `%APPDATA%\Tabula`.
pub fn carpeta_datos() -> std::path::PathBuf {
    let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let c = base.join("Tabula");
    let _ = std::fs::create_dir_all(&c);
    c
}

fn main() {
    // Si algo falla, que quede escrito (no hay consola donde verlo).
    std::panic::set_hook(Box::new(|info| {
        use std::io::Write as _;
        let ruta = carpeta_datos().join("errores.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(ruta) {
            let _ = writeln!(f, "{info}");
        }
        sistema::registro(&format!("pánico: {info}"));
    }));
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(a) if a == "--instalar" => instalar::instalar(),
        Some(a) if a == "--desinstalar" => instalar::desinstalar(),
        // Oculto: dibuja la ventana a un PNG (capturas del README y pruebas). tabula --captura <tabla> <vista> <salida.png> [claro|oscuro]
        Some(a) if a == "--captura" => {
            let resto: Vec<String> = args.map(|x| x.to_string_lossy().into_owned()).collect();
            if resto.len() < 3 {
                return;
            }
            if let Some(m) = resto.get(3) {
                // SAFETY: todavía no hay otros hilos.
                unsafe { std::env::set_var("TABULA_TEMA", m) };
            }
            let vista = match resto[1].as_str() {
                "densa" => ajustes::Vista::Densa,
                "analista" => ajustes::Vista::Analista,
                _ => ajustes::Vista::Minimal,
            };
            // «-» en lugar de la tabla: la pantalla de inicio.
            let tabla = (resto[0] != "-").then(|| resto[0].clone().into());
            ventana::capturar(tabla, vista, resto[2].clone().into());
        }
        primera => ventana::correr(primera.map(std::path::PathBuf::from)),
    }
}
