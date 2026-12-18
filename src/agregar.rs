//! Agregar una fila al final de un CSV sin reescribirlo, y deshacer la última agregada.

use crate::dialecto::{Codificacion, Dialecto};
use crate::guardar::citar;
use crate::texto;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::SystemTime;

/// Lo que hace falta para deshacer una fila agregada.
#[derive(Clone, Debug, PartialEq)]
pub struct Agregada {
    pub largo_antes: u64,
    pub largo_despues: u64,
    pub fecha: Option<SystemTime>,
}

/// La fila como texto: valores citados solo si hace falta, unidos por el delimitador y con el fin de línea del archivo.
pub fn linea(valores: &[String], d: &Dialecto) -> String {
    let sep = (d.delimitador as char).to_string();
    let mut l = valores.iter().map(|v| citar(v, d, false)).collect::<Vec<_>>().join(&sep);
    if l.is_empty() {
        // Una línea en blanco no cuenta como fila: el valor vacío va entre comillas.
        let q = d.comillas as char;
        l = format!("{q}{q}");
    }
    l.push_str(d.fin_linea.texto());
    l
}

/// ¿Termina el archivo en salto de línea? (`false` si está vacío o solo tiene el BOM.)
fn termina_en_salto(f: &mut std::fs::File, largo: u64, c: Codificacion) -> io::Result<bool> {
    let ancho = if c.es_utf16() { 2 } else { 1 };
    if largo < (texto::largo_bom(c) + ancho) as u64 {
        return Ok(false);
    }
    let mut b = [0u8; 2];
    f.seek(SeekFrom::Start(largo - ancho as u64))?;
    f.read_exact(&mut b[..ancho])?;
    let u = match c {
        Codificacion::Utf16Le => u16::from_le_bytes(b),
        Codificacion::Utf16Be => u16::from_be_bytes(b),
        _ => b[0] as u16,
    };
    Ok(u == b'\n' as u16 || u == b'\r' as u16)
}

/// Agrega la fila al final del archivo. Si el archivo no termina en salto de línea, pone uno antes.
pub fn agregar_fila(ruta: &Path, valores: &[String], d: &Dialecto) -> io::Result<Agregada> {
    let c = d.codificacion;
    let mut texto_fila = linea(valores, d);
    if !texto::cabe(&texto_fila, c) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Hay caracteres que {} no admite", c.nombre())));
    }
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(ruta)?;
    let largo_antes = f.metadata()?.len();
    let bytes = if largo_antes == 0 {
        // Archivo vacío: con el BOM de su codificación, si lleva.
        texto::desde_utf8(&texto_fila, c)
    } else {
        let hay_algo = largo_antes > texto::largo_bom(c) as u64;
        if hay_algo && !termina_en_salto(&mut f, largo_antes, c)? {
            texto_fila.insert_str(0, d.fin_linea.texto());
        }
        texto::codificar(&texto_fila, c)
    };
    // Si algo falla a la mitad (disco lleno), se recorta al largo de antes: nunca queda media fila ni, al
    // reintentar, una fila repetida.
    let escrito = f.seek(SeekFrom::End(0)).and_then(|_| f.write_all(&bytes)).and_then(|_| f.sync_all());
    if let Err(e) = escrito {
        let _ = f.set_len(largo_antes);
        return Err(e);
    }
    let m = f.metadata()?;
    Ok(Agregada { largo_antes, largo_despues: m.len(), fecha: m.modified().ok() })
}

/// Quita la última fila agregada, solo si el archivo sigue como lo dejó `agregar_fila`.
pub fn deshacer(ruta: &Path, a: &Agregada) -> io::Result<()> {
    let f = std::fs::OpenOptions::new().write(true).open(ruta)?;
    let m = f.metadata()?;
    if m.len() != a.largo_despues || m.modified().ok() != a.fecha {
        return Err(io::Error::other("El archivo cambió después de agregar la fila"));
    }
    f.set_len(a.largo_antes)?;
    f.sync_all()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::dialecto::FinLinea;

    fn v(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }

    fn archivo(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path().join("a.csv");
        std::fs::write(&r, bytes).unwrap();
        (dir, r)
    }

    #[test]
    fn linea_cita_solo_lo_necesario() {
        let d = Dialecto::default();
        assert_eq!(linea(&v(&["Cali", "a,b", "dijo \"hola\"", "dos\nlíneas"]), &d), "Cali,\"a,b\",\"dijo \"\"hola\"\"\",\"dos\nlíneas\"\n");
        let pc = Dialecto { delimitador: b';', ..Dialecto::default() };
        assert_eq!(linea(&v(&["a,b", "x;y"]), &pc), "a,b;\"x;y\"\n");
        // Una sola columna vacía sería una línea en blanco (que no cuenta como fila): va entre comillas.
        assert_eq!(linea(&v(&[""]), &d), "\"\"\n");
    }

    #[test]
    fn agrega_al_final_con_su_fin_de_linea() {
        let (_d, r) = archivo(b"a,b\r\n1,2\r\n");
        let d = Dialecto { fin_linea: FinLinea::CrLf, ..Dialecto::default() };
        let a = agregar_fila(&r, &v(&["3", "4"]), &d).unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\r\n1,2\r\n3,4\r\n");
        assert_eq!((a.largo_antes, a.largo_despues), (10, 15));
    }

    #[test]
    fn agrega_salto_si_falta() {
        let (_d, r) = archivo(b"a,b\n1,2");
        agregar_fila(&r, &v(&["3", "4"]), &Dialecto::default()).unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\n1,2\n3,4\n");
    }

    #[test]
    fn respeta_ansi_y_utf16() {
        let (_d, r) = archivo(b"a,b\n1,2\n");
        let ansi = Dialecto { codificacion: Codificacion::Windows1252, ..Dialecto::default() };
        agregar_fila(&r, &v(&["café", "4"]), &ansi).unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\n1,2\ncaf\xE9,4\n");
        // Un carácter que ANSI no tiene no se escribe a medias.
        assert!(agregar_fila(&r, &v(&["日本", "4"]), &ansi).is_err());
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\n1,2\ncaf\xE9,4\n");

        let u16 = Dialecto { codificacion: Codificacion::Utf16Le, fin_linea: FinLinea::CrLf, ..Dialecto::default() };
        let (_d2, r2) = archivo(&texto::desde_utf8("a,b\r\n1,2", Codificacion::Utf16Le));
        agregar_fila(&r2, &v(&["3", "4"]), &u16).unwrap();
        assert_eq!(std::fs::read(&r2).unwrap(), texto::desde_utf8("a,b\r\n1,2\r\n3,4\r\n", Codificacion::Utf16Le));
        let t = crate::csv_memoria::CsvMemoria::abrir(&r2, u16).unwrap();
        assert_eq!(crate::tabla::Fuente::filas(&t), Some(2));
    }

    #[test]
    fn deshacer_recorta_y_rechaza_si_cambio() {
        let (_d, r) = archivo(b"a,b\n1,2\n");
        let a = agregar_fila(&r, &v(&["3", "4"]), &Dialecto::default()).unwrap();
        deshacer(&r, &a).unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\n1,2\n");

        let a = agregar_fila(&r, &v(&["3", "4"]), &Dialecto::default()).unwrap();
        std::fs::OpenOptions::new().append(true).open(&r).unwrap().write_all(b"5,6\n").unwrap();
        assert!(deshacer(&r, &a).is_err());
        assert_eq!(std::fs::read(&r).unwrap(), b"a,b\n1,2\n3,4\n5,6\n");
    }

    #[test]
    fn archivo_vacio_y_solo_encabezado() {
        let (_d, r) = archivo(b"");
        agregar_fila(&r, &v(&["3", "4"]), &Dialecto::default()).unwrap();
        assert_eq!(std::fs::read(&r).unwrap(), b"3,4\n");
        let (_d2, r2) = archivo(b"a,b");
        agregar_fila(&r2, &v(&["3", "4"]), &Dialecto::default()).unwrap();
        assert_eq!(std::fs::read(&r2).unwrap(), b"a,b\n3,4\n");
    }
}
