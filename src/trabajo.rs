//! Hilo de trabajo: consultas (filtrar, buscar, ordenar), estadísticas y valores distintos, con un lector propio
//! de la tabla. Avisa a la ventana con `WM_TRABAJO`; una consulta nueva cancela la anterior.

use crate::consulta::{self, Consulta, Contexto, Visibles};
use crate::estadisticas::{Acumulador, Estadisticas};
use crate::tabla::Fuente;
use crate::tipos::TiposColumna;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const WM_TRABAJO: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 1;

pub enum Pedido {
    Consulta { id: u64, consulta: Consulta },
    /// Estadísticas de todas las columnas en una pasada (panel, histogramas del encabezado).
    Perfil { id: u64 },
    Distintos { id: u64, col: usize },
    /// Un lector al día y sus tipos: después de guardar (la tabla cambió) o cuando el índice por partes termina
    /// (aparecen columnas y se detectan los tipos).
    Lector(Box<dyn Fuente>, TiposColumna),
}

pub enum Resultado {
    Consulta { id: u64, visibles: Option<Visibles> },
    Perfil { id: u64, columnas: Option<Vec<Estadisticas>> },
    Distintos { id: u64, col: usize, valores: Option<Vec<(String, u64)>> },
    Progreso(f32),
}

pub struct Trabajo {
    tx: Sender<Pedido>,
    rx: Receiver<Resultado>,
    /// Bandera de cancelación del pedido que se está haciendo.
    actual: Arc<Mutex<Arc<AtomicBool>>>,
}

fn avisar(hwnd: isize) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd as _, WM_TRABAJO, 0, 0) };
}

impl Trabajo {
    pub fn nuevo(hwnd: isize, mut lector: Box<dyn Fuente>, tipos: TiposColumna, limite: u64) -> Self {
        let (tx, rx_hilo) = channel::<Pedido>();
        let (tx_hilo, rx) = channel::<Resultado>();
        let actual = Arc::new(Mutex::new(Arc::new(AtomicBool::new(false))));
        let act = actual.clone();
        let mut tipos = tipos;
        std::thread::spawn(move || {
            let temporal: PathBuf = std::env::temp_dir().join("Tabula");
            let _ = std::fs::create_dir_all(&temporal);
            while let Ok(p) = rx_hilo.recv() {
                let cancelar = Arc::new(AtomicBool::new(false));
                *act.lock().unwrap() = cancelar.clone();
                let tx_p = tx_hilo.clone();
                let progreso = move |x: f32| {
                    let _ = tx_p.send(Resultado::Progreso(x));
                    avisar(hwnd);
                };
                let r = match p {
                    Pedido::Lector(l, t) => {
                        lector = l;
                        tipos = t;
                        continue;
                    }
                    Pedido::Consulta { id, consulta } => {
                        let cx = Contexto { tipos: &tipos, limite, temporal: &temporal, cancelar: &cancelar, progreso: &progreso };
                        Resultado::Consulta { id, visibles: consulta::ejecutar(lector.as_mut(), &consulta, &cx) }
                    }
                    Pedido::Perfil { id } => {
                        let n = lector.columnas();
                        let mut acs: Vec<Acumulador> = (0..n).map(|c| Acumulador::nuevo(tipos.tipo(c), tipos.sep(c))).collect();
                        let total = lector.filas().unwrap_or(0).max(1) as f32;
                        let mut ok = true;
                        lector.recorrer(&mut |i, fila| {
                            if i % 4096 == 0 && cancelar.load(Ordering::Relaxed) {
                                ok = false;
                                return false;
                            }
                            if i % 65536 == 0 {
                                progreso(i as f32 / total);
                            }
                            for (a, v) in acs.iter_mut().zip(fila) {
                                a.sumar(v);
                            }
                            true
                        });
                        Resultado::Perfil { id, columnas: ok.then(|| acs.into_iter().map(Acumulador::terminar).collect()) }
                    }
                    Pedido::Distintos { id, col } => Resultado::Distintos { id, col, valores: consulta::valores_distintos(lector.as_mut(), col, 1000) },
                };
                if tx_hilo.send(r).is_err() {
                    return;
                }
                avisar(hwnd);
            }
        });
        Trabajo { tx, rx, actual }
    }

    /// Cancela lo que se esté haciendo (antes de pedir algo que lo reemplaza).
    pub fn cancelar(&self) {
        self.actual.lock().unwrap().store(true, Ordering::Relaxed);
    }

    pub fn pedir(&self, p: Pedido) {
        let _ = self.tx.send(p);
    }

    pub fn recoger(&self) -> Vec<Resultado> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Trabajo {
    fn drop(&mut self) {
        self.cancelar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tabla::TablaFija;

    fn tabla(v: &[&str]) -> Box<dyn Fuente> {
        Box::new(TablaFija::nueva(vec!["ciudad".into()], v.iter().map(|x| vec![x.to_string()]).collect()))
    }

    fn consulta(t: &Trabajo, id: u64, busca: &str) -> Visibles {
        t.pedir(Pedido::Consulta { id, consulta: Consulta { busqueda: busca.into(), ..Default::default() } });
        let fin = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < fin {
            for r in t.recoger() {
                if let Resultado::Consulta { id: i, visibles: Some(v) } = r {
                    if i == id {
                        return v;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("sin respuesta");
    }

    #[test]
    fn usa_el_lector_nuevo_despues_de_guardar() {
        let mut t0 = tabla(&["Cali", "Bogotá"]);
        let tipos = TiposColumna::calcular(t0.as_mut());
        let t = Trabajo::nuevo(0, tabla(&["Cali", "Bogotá"]), tipos.clone(), 1 << 30);
        assert_eq!(consulta(&t, 1, "medellín"), Visibles::Lista(vec![]));
        // Se guardó «Bogotá» → «Medellín»: el hilo recibe el lector nuevo.
        t.pedir(Pedido::Lector(tabla(&["Cali", "Medellín"]), tipos));
        assert_eq!(consulta(&t, 2, "medellín"), Visibles::Lista(vec![1]));
    }
}
