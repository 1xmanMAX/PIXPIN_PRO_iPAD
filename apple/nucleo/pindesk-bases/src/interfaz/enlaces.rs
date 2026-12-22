//! **Enlazar archivos de los chats a las filas de una base de datos** (Mesa
//! v3, decision 4): porte de la parte pura de `EnlacesDeMesa.kt`.
//!
//! Todo es una [`Operacion`] (o un lote) que se aplica con el repositorio:
//! entra en deshacer, se apunta en el historial y viaja con la
//! sincronizacion. Nada copia ni borra archivos.

use std::collections::{BTreeMap, HashSet};

use crate::modelo::*;
use crate::orden;
use crate::repositorio::RepositorioDeBases;
use crate::servicios::{CambioEsquema, Operacion};

pub const ETIQUETA_ENLAZAR: &str = "enlazar";
pub const ETIQUETA_FILAS_NUEVAS: &str = "enlazar:filas";
pub const ETIQUETA_QUITAR: &str = "enlazar:quitar";

/// Un archivo que se va a enlazar, con el nombre que se ve.
#[derive(Clone, Debug, PartialEq)]
pub struct AEnlazar {
    pub archivo: RefArchivo,
    pub nombre: String,
}

/// La propiedad que se crea si la base aun no tiene ninguna de archivos: su
/// nombre traducido y un codigo nuevo.
#[derive(Clone, Debug)]
pub struct PropiedadNueva {
    pub nombre: String,
    pub id: IdProp,
}

/// Donde esta enlazado un mensaje. `prop` nula si va en un bloque del cuerpo.
#[derive(Clone, Debug, PartialEq)]
pub struct Enlace {
    pub base: IdBase,
    pub nombre_base: String,
    pub icono: Option<String>,
    pub fila: IdFila,
    pub titulo_fila: String,
    pub prop: Option<IdProp>,
}

/// El titulo que se saca de un nombre: sin la extension (de 1 a 5 letras o
/// cifras); de una direccion, sin protocolo, `www.` ni barra final.
pub fn titulo_de(nombre: &str) -> String {
    let n = nombre.trim();
    let bajo = n.to_ascii_lowercase();
    let corte = if bajo.starts_with("https://") {
        8
    } else if bajo.starts_with("http://") {
        7
    } else {
        0
    };
    if corte > 0 {
        let s = n[corte..].trim_end_matches('/');
        let s = s.strip_prefix("www.").unwrap_or(s);
        return recortar(if s.is_empty() { n } else { s });
    }
    if let Some((antes, ext)) = n.rsplit_once('.')
        && !antes.trim().is_empty()
        && (1..=5).contains(&ext.chars().count())
        && ext.chars().all(char::is_alphanumeric)
        // «v1.2» o «12.50» no llevan extension
        && ext.chars().any(char::is_alphabetic)
    {
        return recortar(antes.trim_end());
    }
    recortar(n)
}

fn recortar(s: &str) -> String {
    s.chars().take(200).collect()
}

/// Sin repetir el mismo archivo: se queda el primero.
pub fn sin_repetir(l: &[AEnlazar]) -> Vec<AEnlazar> {
    let mut r: Vec<AEnlazar> = Vec::with_capacity(l.len());
    for x in l {
        if !r.iter().any(|y| y.archivo.mismo_archivo(&x.archivo)) {
            r.push(x.clone());
        }
    }
    r
}

/// La propiedad de archivos que toca y, si hay que crearla, como.
fn propiedad_de_archivos(
    base: &Base,
    prop: Option<&IdProp>,
    nueva: &PropiedadNueva,
) -> (IdProp, Option<Operacion>) {
    let vivas = base.vivas();
    let sirve = |p: &&&Propiedad| p.tipo == TipoProp::Archivos;
    if let Some(p) = prop.and_then(|id| vivas.iter().filter(sirve).find(|p| &p.id == id)) {
        return (p.id.clone(), None);
    }
    if let Some(p) = vivas.iter().find(sirve) {
        return (p.id.clone(), None);
    }
    let p = Propiedad::nueva(
        nueva.id.clone(),
        &nueva.nombre,
        TipoProp::Archivos,
        ConfigProp::archivos(),
        orden::despues(vivas.iter().map(|p| &p.orden).max()),
    );
    (
        p.id.clone(),
        Some(Operacion::EditarEsquema {
            base: base.id.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
        }),
    )
}

fn archivos_de(fila: &Fila, prop: &IdProp) -> Vec<RefArchivo> {
    match fila.valores.get(prop) {
        Some(Valor::Archivos(l)) => l.clone(),
        _ => Vec::new(),
    }
}

/// Enlaza `l` a `fila` en `prop` (o en la primera propiedad de archivos; si
/// no hay, la crea). Nada si ya estaban todos.
pub fn enlazar(
    base: &Base,
    fila: &Fila,
    l: &[AEnlazar],
    prop: Option<&IdProp>,
    nueva: &PropiedadNueva,
) -> Option<Operacion> {
    if l.is_empty() {
        return None;
    }
    let (p, alta) = propiedad_de_archivos(base, prop, nueva);
    let mut todos = archivos_de(fila, &p);
    let antes = todos.len();
    for x in sin_repetir(l) {
        if !todos.iter().any(|r| r.mismo_archivo(&x.archivo)) {
            todos.push(x.archivo);
        }
    }
    if todos.len() == antes {
        return None;
    }
    let poner = Operacion::PonerValor {
        base: base.id.clone(),
        fila: fila.id.clone(),
        prop: p,
        v: Some(Valor::Archivos(todos)),
    };
    Some(match alta {
        None => poner,
        Some(a) => Operacion::Lote {
            base: base.id.clone(),
            ops: vec![a, poner],
            etiqueta: ETIQUETA_ENLAZAR.into(),
        },
    })
}

/// Una fila nueva por cada archivo, con su nombre sin extension como titulo.
pub fn filas_nuevas(base: &Base, l: &[AEnlazar], nueva: &PropiedadNueva) -> Option<Operacion> {
    let lista = sin_repetir(l);
    if lista.is_empty() {
        return None;
    }
    let (p, alta) = propiedad_de_archivos(base, None, nueva);
    let mut ops: Vec<Operacion> = alta.into_iter().collect();
    for x in lista {
        let mut valores = BTreeMap::new();
        if let Some(t) = base.titulo() {
            valores.insert(t.id.clone(), Valor::Texto(titulo_de(&x.nombre)));
        }
        valores.insert(p.clone(), Valor::Archivos(vec![x.archivo]));
        ops.push(Operacion::crear_fila(base.id.clone(), valores, Vec::new()));
    }
    Some(Operacion::Lote {
        base: base.id.clone(),
        ops,
        etiqueta: ETIQUETA_FILAS_NUEVAS.into(),
    })
}

/// «Quitar de Pepito»: quita `archivo` de `prop` (o de todas las de
/// archivos). Nada si no estaba. Nunca borra el archivo.
pub fn quitar(
    base: &Base,
    fila: &Fila,
    archivo: &RefArchivo,
    prop: Option<&IdProp>,
) -> Option<Operacion> {
    let mut ops: Vec<Operacion> = base
        .vivas()
        .into_iter()
        .filter(|p| p.tipo == TipoProp::Archivos && prop.is_none_or(|x| x == &p.id))
        .filter_map(|p| {
            let mut l = archivos_de(fila, &p.id);
            let antes = l.len();
            l.retain(|r| !r.mismo_archivo(archivo));
            (l.len() != antes).then(|| Operacion::PonerValor {
                base: base.id.clone(),
                fila: fila.id.clone(),
                prop: p.id.clone(),
                v: (!l.is_empty()).then_some(Valor::Archivos(l)),
            })
        })
        .collect();
    match ops.len() {
        0 => None,
        1 => ops.pop(),
        _ => Some(Operacion::Lote {
            base: base.id.clone(),
            ops,
            etiqueta: ETIQUETA_QUITAR.into(),
        }),
    }
}

/// El titulo de una fila (vacio si no tiene).
pub fn titulo_de_fila(base: &Base, fila: &Fila) -> String {
    match base.titulo().and_then(|t| fila.valores.get(&t.id)) {
        Some(Valor::Texto(t)) => t.clone(),
        _ => String::new(),
    }
}

/// En que filas de las bases de la persona esta enlazado el mensaje `uid`.
pub fn donde_esta(repo: &dyn RepositorioDeBases, uid: &str) -> Vec<Enlace> {
    let mut r = Vec::new();
    for b in repo.bases() {
        if b.id.es_del_sistema() {
            continue;
        }
        let Some(base) = repo.base(&b.id) else {
            continue;
        };
        let props: Vec<IdProp> = base
            .vivas()
            .into_iter()
            .filter(|p| p.tipo == TipoProp::Archivos)
            .map(|p| p.id.clone())
            .collect();
        for f in repo.filas(&b.id).filas() {
            let prop = props.iter().find(|p| {
                matches!(f.valores.get(p), Some(Valor::Archivos(l))
                    if l.iter().any(|x| x.uid() == Some(uid)))
            });
            let en_cuerpo = || {
                f.cuerpo
                    .iter()
                    .any(|x| matches!(&x.clase, ClaseBloque::Medio { msg, .. } if msg == uid))
            };
            if prop.is_some() || en_cuerpo() {
                r.push(Enlace {
                    base: b.id.clone(),
                    nombre_base: base.nombre.clone(),
                    icono: base.icono.clone(),
                    fila: f.id.clone(),
                    titulo_fila: titulo_de_fila(&base, f),
                    prop: prop.cloned(),
                });
            }
        }
    }
    r
}

/// Los mensajes enlazados en alguna fila de alguna base de la persona (lo que
/// no sale en «Sin clasificar»).
pub fn enlazados(repo: &dyn RepositorioDeBases) -> HashSet<String> {
    let mut r = HashSet::new();
    for b in repo.bases() {
        if b.id.es_del_sistema() {
            continue;
        }
        for f in repo.filas(&b.id).filas() {
            for v in f.valores.values() {
                if let Valor::Archivos(l) = v {
                    r.extend(l.iter().filter_map(|x| x.uid().map(str::to_string)));
                }
            }
            for x in &f.cuerpo {
                if let ClaseBloque::Medio { msg, .. } = &x.clase {
                    r.insert(msg.clone());
                }
            }
        }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repositorio::RepositorioDeBasesFalso;

    fn a(uid: &str, nombre: &str) -> AEnlazar {
        AEnlazar {
            archivo: RefArchivo::mensaje(uid),
            nombre: nombre.into(),
        }
    }
    fn nueva() -> PropiedadNueva {
        PropiedadNueva {
            nombre: "Archivos".into(),
            id: IdProp::new("arch01"),
        }
    }
    fn repo() -> (RepositorioDeBasesFalso, IdBase) {
        let mut r = RepositorioDeBasesFalso::new(Default::default(), "ap", Box::new(|| 1), 7);
        let id = r.crear_base("Clientes", None, None);
        r.aplicar(&Operacion::crear_fila(
            id.clone(),
            BTreeMap::new(),
            Vec::new(),
        ))
        .expect("fila");
        (r, id)
    }

    #[test]
    fn el_titulo_es_el_nombre_sin_extension() {
        for (n, t) in [
            ("Contrato Pepito.pdf", "Contrato Pepito"),
            ("Acta visita 12-dic.docx", "Acta visita 12-dic"),
            ("v1.2", "v1.2"),
            (".gitignore", ".gitignore"),
            ("https://www.catalogo.es/gris/", "catalogo.es/gris"),
            (
                "Informe final. Segunda parte",
                "Informe final. Segunda parte",
            ),
        ] {
            assert_eq!(titulo_de(n), t);
        }
    }

    #[test]
    fn enlazar_crea_la_propiedad_no_repite_y_se_quita_sin_borrar() {
        let (mut r, id) = repo();
        let base = r.base(&id).expect("base").clone();
        let fila = r.filas(&id).filas().next().expect("fila").clone();
        let op = enlazar(
            &base,
            &fila,
            &[a("m1", "a.pdf"), a("m1", "a.pdf")],
            None,
            &nueva(),
        )
        .expect("op");
        r.aplicar(&op).expect("enlazar");
        assert_eq!(enlazados(&r), HashSet::from(["m1".to_string()]));
        let base = r.base(&id).expect("base").clone();
        let fila = r.filas(&id).filas().next().expect("fila").clone();
        assert!(enlazar(&base, &fila, &[a("m1", "a.pdf")], None, &nueva()).is_none());
        // Ya tiene su propiedad: no se crea otra.
        let op = enlazar(&base, &fila, &[a("m2", "b.pdf")], None, &nueva()).expect("op");
        assert!(matches!(op, Operacion::PonerValor { .. }));
        r.aplicar(&op).expect("enlazar");
        let d = donde_esta(&r, "m2");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].nombre_base, "Clientes");
        let fila = r.filas(&id).filas().next().expect("fila").clone();
        let op = quitar(&base, &fila, &RefArchivo::mensaje("m1"), None).expect("quitar");
        r.aplicar(&op).expect("quitar");
        assert_eq!(enlazados(&r), HashSet::from(["m2".to_string()]));
        assert!(quitar(&base, &fila, &RefArchivo::mensaje("zz"), None).is_none());
    }

    #[test]
    fn una_fila_por_archivo_en_un_solo_paso() {
        let (mut r, id) = repo();
        let base = r.base(&id).expect("base").clone();
        let op = filas_nuevas(
            &base,
            &[a("m1", "Plano.pdf"), a("m2", "Foto.jpg")],
            &nueva(),
        )
        .expect("op");
        let hecho = r.aplicar(&op).expect("filas");
        assert_eq!(hecho.creadas.len(), 2);
        let base = r.base(&id).expect("base").clone();
        let fila = r.filas(&id).fila(&hecho.creadas[0]).expect("fila").clone();
        assert_eq!(titulo_de_fila(&base, &fila), "Plano");
        // Deshacer lo quita todo, tambien la propiedad.
        r.aplicar(&hecho.inversa).expect("deshacer");
        assert!(enlazados(&r).is_empty());
        assert_eq!(r.filas(&id).filas().len(), 1);
    }
}
