// Sin consola: es una ventana.
#![windows_subsystem = "windows"]

//! Tabula: abre un CSV (o un Excel o Parquet) en una ventana pequeña y lo muestra como tabla, al instante.
//! Todo nativo (ventana de Windows, dibujo por software) para que gaste poca memoria.

#![allow(dead_code)]

mod ajustes;
mod consulta;
mod copiar;
mod csv_memoria;
mod dialecto;
mod estadisticas;
mod excel;
mod expresion;
mod filas;
mod guardar;
mod lector_parquet;
mod letras;
mod partes;
mod pincel;
mod ram;
mod sistema;
mod tabla;
mod texto;
mod tipos;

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
        Some(a) if a == "--instalar" => todo!("instalar"),
        Some(a) if a == "--desinstalar" => todo!("desinstalar"),
        _ => todo!("ventana"),
    }
}
