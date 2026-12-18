//! Orden de las pestañas. La pestaña activa vive aparte (es la que usa toda la ventana) y las demás en `otras`;
//! `pos` es el lugar de la activa en la fila: la fila completa es `otras[..pos]`, la activa, `otras[pos..]`.

/// Cantidad total de pestañas.
pub fn total<T>(activa: &Option<T>, otras: &[T]) -> usize {
    otras.len() + usize::from(activa.is_some())
}

/// Activa la pestaña `k` (posición en la fila completa).
pub fn activar<T>(activa: &mut Option<T>, otras: &mut Vec<T>, pos: &mut usize, k: usize) {
    if k == *pos || k >= total(activa, otras) {
        return;
    }
    if let Some(a) = activa.take() {
        otras.insert((*pos).min(otras.len()), a);
    }
    *activa = Some(otras.remove(k));
    *pos = k;
}

/// Agrega `nueva` justo después de la activa y la activa.
pub fn agregar<T>(activa: &mut Option<T>, otras: &mut Vec<T>, pos: &mut usize, nueva: T) {
    if let Some(a) = activa.take() {
        otras.insert((*pos).min(otras.len()), a);
        *pos += 1;
    } else {
        *pos = (*pos).min(otras.len());
    }
    *activa = Some(nueva);
}

/// Quita la activa y activa la vecina (la de la derecha, o la de la izquierda si era la última). Devuelve la
/// que se quitó.
pub fn cerrar_activa<T>(activa: &mut Option<T>, otras: &mut Vec<T>, pos: &mut usize) -> Option<T> {
    let cerrada = activa.take();
    if otras.is_empty() {
        *pos = 0;
    } else {
        let k = (*pos).min(otras.len() - 1);
        *activa = Some(otras.remove(k));
        *pos = k;
    }
    cerrada
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fila(activa: &Option<&'static str>, otras: &[&'static str], pos: usize) -> Vec<&'static str> {
        let mut v = otras.to_vec();
        if let Some(a) = activa {
            v.insert(pos, a);
        }
        v
    }

    #[test]
    fn abrir_cambiar_y_cerrar_como_un_navegador() {
        let (mut a, mut o, mut p) = (Some("a"), Vec::new(), 0);
        agregar(&mut a, &mut o, &mut p, "b");
        agregar(&mut a, &mut o, &mut p, "c");
        assert_eq!(fila(&a, &o, p), ["a", "b", "c"]);
        assert_eq!((a, p), (Some("c"), 2));
        activar(&mut a, &mut o, &mut p, 0);
        assert_eq!(fila(&a, &o, p), ["a", "b", "c"]);
        assert_eq!(a, Some("a"));
        // Una nueva va al lado de la activa.
        agregar(&mut a, &mut o, &mut p, "d");
        assert_eq!(fila(&a, &o, p), ["a", "d", "b", "c"]);
        // Cerrar activa la de la derecha.
        assert_eq!(cerrar_activa(&mut a, &mut o, &mut p), Some("d"));
        assert_eq!((fila(&a, &o, p), a), (vec!["a", "b", "c"], Some("b")));
        activar(&mut a, &mut o, &mut p, 2);
        // La última cerrada activa la de la izquierda.
        assert_eq!(cerrar_activa(&mut a, &mut o, &mut p), Some("c"));
        assert_eq!((fila(&a, &o, p), a), (vec!["a", "b"], Some("b")));
        cerrar_activa(&mut a, &mut o, &mut p);
        cerrar_activa(&mut a, &mut o, &mut p);
        assert_eq!((a, o.len(), p), (None, 0, 0));
        // Fuera de rango no hace nada.
        agregar(&mut a, &mut o, &mut p, "x");
        activar(&mut a, &mut o, &mut p, 5);
        assert_eq!(a, Some("x"));
    }
}
