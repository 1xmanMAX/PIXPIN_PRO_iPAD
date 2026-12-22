//! **La pagina de una fila** (Mesa v3, decision 9): que propiedades se ven y
//! en que orden (`PropiedadesDeLaFicha` de Android), y vincularla con una
//! fila de cualquier base (`EstadoDeFila.vincular`).

use std::collections::BTreeSet;

use crate::modelo::*;
use crate::orden;
use crate::servicios::{CambioEsquema, Operacion};

pub const ETIQUETA_VINCULAR: &str = "vincular";

/// **Todas a la vista**, tambien las vacias: las fijadas primero; despues,
/// el orden de la vista y las demas del esquema. Sin el titulo ni las ocultas.
pub fn propiedades<'a>(base: &'a Base, vista: Option<&Vista>) -> Vec<&'a Propiedad> {
    let vivas: Vec<&Propiedad> = base
        .vivas()
        .into_iter()
        .filter(|p| !p.oculta && p.tipo != TipoProp::Titulo)
        .collect();
    let en_vista: Vec<&IdProp> = vista
        .map(|v| v.visibles.iter().map(|c| &c.prop).collect())
        .unwrap_or_default();
    let mut l: Vec<&Propiedad> = en_vista
        .iter()
        .filter_map(|id| vivas.iter().find(|p| &&p.id == id).copied())
        .collect();
    l.extend(vivas.iter().filter(|p| !en_vista.contains(&&p.id)));
    // Estable: dentro de cada mitad, el orden de antes.
    l.sort_by_key(|p| !p.ver_en_ficha);
    l
}

/// Si la base ya tiene alguna relacion (la siguiente dice con que base).
pub fn tiene_relacion(base: &Base) -> bool {
    base.vivas().iter().any(|p| p.tipo == TipoProp::Relacion)
}

/// **Vincula `fila` con `otra`, de la base `destino`**: la anade a la
/// relacion que ya apunte a esa base o, si no hay ninguna, crea la propiedad
/// `nueva` hacia ella, visible en `vista`. Nada si ya lo estaba o es ella.
pub fn vincular(
    base: &Base,
    fila: &Fila,
    destino: &IdBase,
    otra: &IdFila,
    vista: Option<&Vista>,
    nueva: (IdProp, &str),
) -> Option<Operacion> {
    if *destino == base.id && *otra == fila.id {
        return None;
    }
    let vivas = base.vivas();
    let ya = vivas.iter().find(|p| {
        matches!(&p.config, ConfigProp::Relacion { destino: d, varias: true, .. } if d == destino)
    });
    let poner = |prop: IdProp, filas: BTreeSet<IdFila>| Operacion::PonerValor {
        base: base.id.clone(),
        fila: fila.id.clone(),
        prop,
        v: Some(Valor::Relacion(filas)),
    };
    if let Some(p) = ya {
        let mut filas = match fila.valores.get(&p.id) {
            Some(Valor::Relacion(s)) => s.clone(),
            _ => BTreeSet::new(),
        };
        return filas
            .insert(otra.clone())
            .then(|| poner(p.id.clone(), filas));
    }
    let (id, nombre) = nueva;
    let p = Propiedad::nueva(
        id.clone(),
        nombre,
        TipoProp::Relacion,
        ConfigProp::relacion(destino.clone(), true, true, None),
        orden::despues(vivas.iter().map(|p| &p.orden).max()),
    );
    let mut ops = vec![Operacion::EditarEsquema {
        base: base.id.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
    }];
    if let Some(v) = vista {
        let mut v = v.clone();
        v.visibles.push(ColumnaVisible::de(id.clone()));
        ops.push(Operacion::EditarVista {
            base: base.id.clone(),
            id: v.id.clone(),
            vista: Some(Box::new(v)),
        });
    }
    ops.push(poner(id, BTreeSet::from([otra.clone()])));
    Some(Operacion::Lote {
        base: base.id.clone(),
        ops,
        etiqueta: ETIQUETA_VINCULAR.into(),
    })
}

#[cfg(test)]
mod pruebas {
    use std::collections::BTreeMap;

    use super::*;
    use crate::repositorio::RepositorioDeBasesFalso;

    fn con_fila(r: &mut RepositorioDeBasesFalso, nombre: &str) -> (IdBase, IdFila) {
        let id = r.crear_base(nombre, None, None);
        let f = r
            .aplicar(&Operacion::crear_fila(
                id.clone(),
                BTreeMap::new(),
                Vec::new(),
            ))
            .expect("fila")
            .creadas[0]
            .clone();
        (id, f)
    }

    #[test]
    fn vincular_crea_la_relacion_una_vez_y_luego_la_usa() {
        let mut r = RepositorioDeBasesFalso::new(Default::default(), "ap", Box::new(|| 1), 7);
        let (clientes, pepito) = con_fila(&mut r, "Clientes");
        let (obras, norte) = con_fila(&mut r, "Obras");
        let base = r.base(&clientes).expect("base").clone();
        assert!(!tiene_relacion(&base));
        let fila = r.filas(&clientes).fila(&pepito).expect("fila").clone();
        let vista = base.vistas_vivas().first().map(|v| (*v).clone());
        let nueva = || (IdProp::new("vincul"), "Vinculado con");
        let op = vincular(&base, &fila, &obras, &norte, vista.as_ref(), nueva()).expect("op");
        r.aplicar(&op).expect("vincular");
        let base = r.base(&clientes).expect("base").clone();
        assert!(tiene_relacion(&base));
        assert_eq!(propiedades(&base, None).len(), 1);
        let fila = r.filas(&clientes).fila(&pepito).expect("fila").clone();
        assert!(
            vincular(&base, &fila, &obras, &norte, None, nueva()).is_none(),
            "ya lo estaba"
        );
        assert!(
            vincular(&base, &fila, &clientes, &pepito, None, nueva()).is_none(),
            "consigo misma"
        );
        let otra = r
            .aplicar(&Operacion::crear_fila(
                obras.clone(),
                BTreeMap::new(),
                Vec::new(),
            ))
            .expect("fila")
            .creadas[0]
            .clone();
        let op = vincular(&base, &fila, &obras, &otra, None, nueva()).expect("op");
        assert!(
            matches!(op, Operacion::PonerValor { .. }),
            "sin otra propiedad"
        );
    }

    #[test]
    fn las_fijadas_van_primero_y_las_ocultas_no_salen() {
        let mut r = RepositorioDeBasesFalso::new(Default::default(), "ap", Box::new(|| 1), 7);
        let (id, _) = con_fila(&mut r, "Clientes");
        let mut base = r.base(&id).expect("base").clone();
        let o = orden::renumerar(5);
        for (i, n) in ["a", "b", "c"].into_iter().enumerate() {
            let mut p = Propiedad::nueva(
                IdProp::new(n),
                n,
                TipoProp::Casilla,
                ConfigProp::Ninguna,
                o[i + 1].clone(),
            );
            p.oculta = n == "b";
            p.ver_en_ficha = n == "c";
            base.propiedades.push(p);
        }
        let l: Vec<&str> = propiedades(&base, None)
            .iter()
            .map(|p| p.nombre.as_str())
            .collect();
        assert_eq!(l, ["c", "a"]);
    }
}
