//! Excel (.xlsx, .xlsm, .xls, .ods) en solo lectura, una hoja a la vez.

use crate::tabla::TablaFija;
use calamine::{open_workbook_auto, Data, Reader};
use std::path::Path;

pub fn hojas(ruta: &Path) -> Result<Vec<String>, String> {
    let libro = open_workbook_auto(ruta).map_err(|e| e.to_string())?;
    Ok(libro.sheet_names().to_vec())
}

/// Lee la hoja `hoja` (índice): la primera fila es el encabezado.
pub fn abrir_hoja(ruta: &Path, hoja: usize) -> Result<TablaFija, String> {
    let mut libro = open_workbook_auto(ruta).map_err(|e| e.to_string())?;
    let nombre = libro.sheet_names().get(hoja).cloned().ok_or_else(|| "El libro no tiene esa hoja".to_string())?;
    let rango = libro.worksheet_range(&nombre).map_err(|e| e.to_string())?;
    let mut filas = rango.rows().map(|f| f.iter().map(texto).collect::<Vec<String>>());
    let encabezados = filas.next().unwrap_or_default();
    let mut datos: Vec<Vec<String>> = filas.collect();
    // Filas vacías al final (Excel suele dejar formato en filas sin datos).
    while datos.last().is_some_and(|f| f.iter().all(String::is_empty)) {
        datos.pop();
    }
    Ok(TablaFija::nueva(encabezados, datos))
}

fn texto(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => numero(*f),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => {
            // Número de serie de Excel: días desde 1899-12-30.
            let serie = dt.as_f64();
            if dt.is_duration() { numero(serie * 24.0) + " h" } else { crate::tipos::fecha_texto(serie - 25569.0) }
        }
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

fn numero(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
}

/// Memoria aproximada que ocupará abierto (el xlsx viene comprimido).
pub fn peso_estimado(ruta: &Path) -> u64 {
    std::fs::metadata(ruta).map(|m| m.len() * 6).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tabla::Fuente;
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    fn libro(dir: &Path) -> std::path::PathBuf {
        let ruta = dir.join("libro.xlsx");
        let mut wb = Workbook::new();
        let h1 = wb.add_worksheet();
        h1.set_name("Resumen").unwrap();
        h1.write_string(0, 0, "nada").unwrap();
        let h2 = wb.add_worksheet();
        h2.set_name("Ventas").unwrap();
        h2.write_string(0, 0, "fecha").unwrap();
        h2.write_string(0, 1, "monto").unwrap();
        h2.write_string(0, 2, "nota").unwrap();
        let fmt = Format::new().set_num_format("yyyy-mm-dd");
        h2.write_datetime_with_format(1, 0, ExcelDateTime::from_ymd(2026, 12, 17).unwrap(), &fmt).unwrap();
        h2.write_number(1, 1, 45000.0).unwrap();
        h2.write_number(2, 1, 12.5).unwrap();
        h2.write_string(2, 2, "señal").unwrap();
        wb.save(&ruta).unwrap();
        ruta
    }

    #[test]
    fn xlsx_dos_hojas() {
        let dir = tempfile::tempdir().unwrap();
        let r = libro(dir.path());
        assert_eq!(hojas(&r).unwrap(), vec!["Resumen", "Ventas"]);
        let mut t = abrir_hoja(&r, 1).unwrap();
        assert_eq!(t.columnas(), 3);
        assert_eq!(t.encabezado(1), "monto");
        assert_eq!(t.filas(), Some(2));
        assert_eq!(t.celda(1, 2), "señal");
        assert!(abrir_hoja(&r, 5).is_err());
    }

    #[test]
    fn xlsx_fecha_y_entero() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = abrir_hoja(&libro(dir.path()), 1).unwrap();
        assert_eq!(t.celda(0, 0), "2026-12-17");
        assert_eq!(t.celda(0, 1), "45000");
        assert_eq!(t.celda(1, 1), "12.5");
        assert_eq!(t.celda(0, 2), "");
    }
}
