//! Parquet en solo lectura, con la API de registros de la crate `parquet` (sin Arrow, para que el .exe pese
//! menos). Cada valor se pasa a texto; los nulos quedan vacíos.

use crate::tabla::TablaFija;
use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::Field;
use std::path::Path;

pub fn abrir_parquet(ruta: &Path) -> Result<TablaFija, String> {
    let f = std::fs::File::open(ruta).map_err(|e| e.to_string())?;
    let lector = SerializedFileReader::new(f).map_err(|e| e.to_string())?;
    let encabezados: Vec<String> = lector.metadata().file_metadata().schema_descr().root_schema().get_fields().iter().map(|c| c.name().to_string()).collect();
    let mut filas = Vec::new();
    for fila in lector.get_row_iter(None).map_err(|e| e.to_string())? {
        let fila = fila.map_err(|e| e.to_string())?;
        filas.push(fila.get_column_iter().map(|(_, v)| texto(v)).collect());
    }
    Ok(TablaFija::nueva(encabezados, filas))
}

fn texto(v: &Field) -> String {
    match v {
        Field::Null => String::new(),
        Field::Str(s) => s.clone(),
        Field::Bool(b) => b.to_string(),
        Field::Float(x) => numero(f64::from(*x)),
        Field::Double(x) => numero(*x),
        Field::Bytes(b) => String::from_utf8_lossy(b.data()).into_owned(),
        otro => otro.to_string(),
    }
}

fn numero(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
}

/// Memoria aproximada que ocupará abierto (Parquet viene comprimido).
pub fn peso_estimado(ruta: &Path) -> u64 {
    std::fs::metadata(ruta).map(|m| m.len() * 5).unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tabla::Fuente;
    use parquet::basic::Compression;
    use parquet::data_type::{BoolType, ByteArray, ByteArrayType, DoubleType, Int32Type, Int64Type};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;
    use std::sync::Arc;

    fn escribir(ruta: &Path, compresion: Compression) {
        let esquema = Arc::new(
            parse_message_type(
                "message m { required int64 id; optional double precio; optional binary nombre (UTF8); required boolean activo; optional int32 dia (DATE); }",
            )
            .unwrap(),
        );
        let props = Arc::new(WriterProperties::builder().set_compression(compresion).build());
        let mut w = SerializedFileWriter::new(std::fs::File::create(ruta).unwrap(), esquema, props).unwrap();
        let mut g = w.next_row_group().unwrap();
        let mut col = g.next_column().unwrap().unwrap();
        col.typed::<Int64Type>().write_batch(&[1, 2], None, None).unwrap();
        col.close().unwrap();
        let mut col = g.next_column().unwrap().unwrap();
        col.typed::<DoubleType>().write_batch(&[9.5], Some(&[1, 0]), None).unwrap();
        col.close().unwrap();
        let mut col = g.next_column().unwrap().unwrap();
        col.typed::<ByteArrayType>().write_batch(&[ByteArray::from("Peña"), ByteArray::from("Ríos")], Some(&[1, 1]), None).unwrap();
        col.close().unwrap();
        let mut col = g.next_column().unwrap().unwrap();
        col.typed::<BoolType>().write_batch(&[true, false], None, None).unwrap();
        col.close().unwrap();
        let mut col = g.next_column().unwrap().unwrap();
        col.typed::<Int32Type>().write_batch(&[20_439], Some(&[1, 0]), None).unwrap();
        col.close().unwrap();
        g.close().unwrap();
        w.close().unwrap();
    }

    #[test]
    fn parquet_tipos_basicos() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path().join("a.parquet");
        escribir(&r, Compression::SNAPPY);
        let mut t = abrir_parquet(&r).unwrap();
        assert_eq!(t.columnas(), 5);
        assert_eq!(t.encabezado(2), "nombre");
        assert_eq!(t.filas(), Some(2));
        assert_eq!(t.celda(0, 0), "1");
        assert_eq!(t.celda(0, 1), "9.5");
        assert_eq!(t.celda(1, 1), "");
        assert_eq!(t.celda(0, 2), "Peña");
        assert_eq!(t.celda(1, 3), "false");
        assert_eq!(t.celda(0, 4), "2025-12-17");
        assert_eq!(t.celda(1, 4), "");
    }

    #[test]
    fn parquet_con_zstd() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path().join("z.parquet");
        escribir(&r, Compression::ZSTD(Default::default()));
        let mut t = abrir_parquet(&r).unwrap();
        assert_eq!(t.celda(1, 2), "Ríos");
    }
}
