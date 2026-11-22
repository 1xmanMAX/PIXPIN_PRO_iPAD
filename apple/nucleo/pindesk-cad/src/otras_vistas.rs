//! **Las otras vistas del mismo modelo, desde el visor de planos**
//! (21-nov-2026, el dueño: «los planos del modelo de Revit no aparecen… sus
//! láminas no se ven dentro de los planos»). Un plano que sale de una vista
//! o una lamina de un Revit trae la lista de las demas (las plantas por
//! nivel, las plantas, cortes, alzados, vistas de diseno, leyendas y
//! laminas): arriba del clic derecho, un submenu por clase, y con
//! Ctrl+RePag y Ctrl+AvPag la de antes o la de despues, como las
//! presentaciones de un DWG. Elegir otra cierra el visor y quien lo abrio
//! lo abre con ella, donde estaba la ventana.
//!
//! Aqui, lo que no es de Windows: la lista, los numeros del menu y la vecina.

/// **Las otras vistas del modelo** de lo que se ve, para el visor.
pub struct OtrasVistas {
    /// «Vistas del modelo» (el submenu), en el idioma.
    pub rotulo: String,
    /// Por clase: el nombre de la clase y el de cada vista, en el orden en
    /// que se cuentan (el indice de una vista es su sitio en todas, grupo
    /// tras grupo: ver [`plana`]).
    pub grupos: Vec<(String, Vec<String>)>,
    /// La que se ve, si es una de ellas.
    pub actual: Option<usize>,
    /// La elegida y donde estaba la ventana (`[x, y, ancho, alto]`).
    #[allow(clippy::type_complexity)]
    pub elegir: Box<dyn Fn(usize, [i32; 4])>,
}

/// El primer numero de las ordenes del submenu (los de las presentaciones
/// van del 300 y los de lo civil, del 100 y del 1000).
pub const PRIMERA_ORDEN: u32 = 20_000;

/// Cuantas vistas caben en el submenu (las ordenes son de 16 bits).
pub const EN_EL_MENU: usize = 40_000;

/// Cuantas vistas hay en todos los grupos.
pub fn cuantas(grupos: &[(String, Vec<String>)]) -> usize {
    grupos.iter().map(|(_, v)| v.len()).sum()
}

/// El indice de la vista `j` del grupo `g` contando todas, grupo tras grupo.
pub fn plana(grupos: &[(String, Vec<String>)], g: usize, j: usize) -> usize {
    grupos.iter().take(g).map(|(_, v)| v.len()).sum::<usize>() + j
}

/// El nombre de la vista de indice `k`.
pub fn nombre(grupos: &[(String, Vec<String>)], k: usize) -> Option<&str> {
    grupos
        .iter()
        .flat_map(|(_, v)| v.iter())
        .nth(k)
        .map(String::as_str)
}

/// La vista que pide la orden `id` del menu; `None` si no es de este submenu.
pub fn del_menu(id: u32, n: usize) -> Option<usize> {
    let k = id.checked_sub(PRIMERA_ORDEN)? as usize;
    (k < n.min(EN_EL_MENU)).then_some(k)
}

/// La orden del menu de la vista `k`, si cabe.
pub fn orden(k: usize) -> Option<u32> {
    (k < EN_EL_MENU).then(|| PRIMERA_ORDEN + k as u32)
}

/// **La de al lado** de `actual` (`paso` 1: la siguiente; -1: la anterior)
/// entre `n`; sin una actual, la primera o la ultima. `None` en los bordes.
pub fn de_al_lado(actual: Option<usize>, n: usize, paso: i32) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let k = match actual {
        Some(a) => a as i64 + paso as i64,
        None if paso >= 0 => 0,
        None => n as i64 - 1,
    };
    (0..n as i64).contains(&k).then_some(k as usize)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn grupos() -> Vec<(String, Vec<String>)> {
        vec![
            ("Plantas".into(), vec!["N1".into(), "N2".into()]),
            ("Secciones".into(), vec![]),
            ("Láminas".into(), vec!["A1 · Planta".into()]),
        ]
    }

    #[test]
    fn las_vistas_se_cuentan_grupo_tras_grupo() {
        let g = grupos();
        assert_eq!(cuantas(&g), 3);
        assert_eq!(plana(&g, 0, 1), 1);
        assert_eq!(plana(&g, 2, 0), 2);
        assert_eq!(nombre(&g, 2), Some("A1 · Planta"));
        // Caso negativo: fuera de la lista no hay nombre.
        assert_eq!(nombre(&g, 3), None);
    }

    #[test]
    fn el_menu_y_las_teclas_eligen_la_vista() {
        assert_eq!(orden(2), Some(PRIMERA_ORDEN + 2));
        assert_eq!(del_menu(PRIMERA_ORDEN + 2, 3), Some(2));
        // Caso negativo: lo de fuera del submenu no es de el.
        assert_eq!(del_menu(PRIMERA_ORDEN + 3, 3), None);
        assert_eq!(del_menu(300, 3), None);
        assert_eq!(orden(EN_EL_MENU), None);
        // Ctrl+AvPag y Ctrl+RePag: la siguiente y la anterior; de los
        // bordes no se sale.
        assert_eq!(de_al_lado(Some(0), 3, 1), Some(1));
        assert_eq!(de_al_lado(Some(0), 3, -1), None);
        assert_eq!(de_al_lado(Some(2), 3, 1), None);
        assert_eq!(de_al_lado(None, 3, 1), Some(0));
        assert_eq!(de_al_lado(None, 3, -1), Some(2));
        assert_eq!(de_al_lado(None, 0, 1), None);
    }
}
