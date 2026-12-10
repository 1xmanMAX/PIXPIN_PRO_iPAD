//! **La tarea elegida como «padre» y la sangria de las subtareas** en la
//! ventana de Tareas (Android `6e5fa0ff`/`9605801d`, 8-dic-2026), las cuentas
//! sin pintar nada.
//!
//! El usuario: «tocar una tarea la selecciona como padre; lo que escriba
//! arriba se añade como subtarea suya». En el escritorio, un clic en la
//! tarjeta (o en el renglon de una subtarea) la elige ([`alternar`]); otro
//! clic en la misma la suelta. Mientras esta elegida, lo que se escribe en la
//! caja de apuntar va dentro de ella, una detras de otra: anadir subtareas no
//! cambia su linea del documento (van detras), asi que no hay que volver a
//! elegirla. Si su tarea se tacha, se quita o cambia en otro aparato, deja de
//! ser padre ([`sigue`]): no se escribe en el aire.
//!
//! Las subtareas van sangradas con **guias** ([`guias`]): en cada escalon
//! una raya vertical fina que dice de quien cuelga, como en un indice.

/// La linea elegida como padre: su lista (`Lista::clave`), su numero en el
/// documento y lo que decia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Padre {
    pub lista: String,
    pub indice: usize,
    pub crudo: String,
}

impl Padre {
    /// Si es la linea `indice` (que dice `crudo`) de `lista`.
    pub fn es(&self, lista: &str, indice: usize, crudo: &str) -> bool {
        self.lista == lista && self.indice == indice && self.crudo == crudo
    }
}

/// **Un clic en una tarea**: la elige; en la elegida, la suelta.
pub fn alternar(actual: Option<&Padre>, tocada: Padre) -> Option<Padre> {
    match actual {
        Some(a) if a.es(&tocada.lista, tocada.indice, &tocada.crudo) => None,
        _ => Some(tocada),
    }
}

/// **Si el padre sigue ahi**: entre `pendientes` (las lineas sin hacer de
/// todas las listas, como `(clave, indice, crudo)`) esta la suya tal cual.
pub fn sigue<'a>(
    padre: &Padre,
    pendientes: impl IntoIterator<Item = (&'a str, usize, &'a str)>,
) -> bool {
    pendientes.into_iter().any(|(l, i, c)| padre.es(l, i, c))
}

/// **Donde van las guias de una subtarea** de nivel `nivel` (1 la de dentro
/// de la cabecera) que empieza en `x`, con `paso` de sangria por nivel: una
/// raya en medio de cada escalon de los de fuera. La cabecera no lleva
/// ninguna y la primera subtarea, ninguna (va sin sangria, como en Android).
pub fn guias(nivel: u8, x: f32, paso: f32) -> Vec<f32> {
    (0..nivel.saturating_sub(1))
        .map(|n| x + paso * f32::from(n) + paso / 2.0)
        .collect()
}

/// Lo que se sangra una subtarea de nivel `nivel`, con `paso` por nivel.
pub fn sangria(nivel: u8, paso: f32) -> f32 {
    f32::from(nivel.saturating_sub(1)) * paso
}

/// **Si se marca la columna adonde va lo apuntado**: con una sola columna no
/// hace falta señalarla (Android, «la tarjeta limpia»).
pub fn marcar_destino(columnas: usize) -> bool {
    columnas > 1
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn padre(lista: &str, indice: usize, crudo: &str) -> Padre {
        Padre {
            lista: lista.into(),
            indice,
            crudo: crudo.into(),
        }
    }

    #[test]
    fn un_clic_elige_al_padre_y_otro_lo_suelta() {
        let a = padre("uni/l1", 2, "Práctica 4");
        let b = padre("uni/l1", 5, "Otra");
        assert_eq!(alternar(None, a.clone()), Some(a.clone()));
        assert_eq!(alternar(Some(&a), a.clone()), None);
        assert_eq!(alternar(Some(&a), b.clone()), Some(b));
        // Caso negativo: la misma linea de otra lista es otra tarea.
        let c = padre("casa/l2", 2, "Práctica 4");
        assert_eq!(alternar(Some(&a), c.clone()), Some(c));
    }

    #[test]
    fn el_padre_deja_de_serlo_si_su_linea_cambia() {
        let a = padre("uni/l1", 2, "Práctica 4");
        assert!(sigue(&a, [("uni/l1", 0, "X"), ("uni/l1", 2, "Práctica 4")]));
        // Tachada (ya no esta entre las pendientes), corregida o movida.
        assert!(!sigue(&a, [("uni/l1", 0, "X")]));
        assert!(!sigue(&a, [("uni/l1", 2, "Práctica 4 bis")]));
        assert!(!sigue(&a, [("uni/l1", 3, "Práctica 4")]));
    }

    #[test]
    fn las_guias_van_en_medio_de_cada_escalon() {
        assert!(guias(0, 10.0, 18.0).is_empty());
        assert!(guias(1, 10.0, 18.0).is_empty(), "la primera, sin guia");
        assert_eq!(guias(2, 10.0, 18.0), [19.0]);
        assert_eq!(guias(3, 10.0, 18.0), [19.0, 37.0]);
        assert_eq!(sangria(1, 18.0), 0.0);
        assert_eq!(sangria(3, 18.0), 36.0);
    }

    #[test]
    fn con_una_sola_columna_el_destino_no_se_marca() {
        assert!(!marcar_destino(0));
        assert!(!marcar_destino(1));
        assert!(marcar_destino(2));
    }
}
