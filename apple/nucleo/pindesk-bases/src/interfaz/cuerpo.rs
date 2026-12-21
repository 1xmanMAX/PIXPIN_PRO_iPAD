//! **El cuerpo de bloques de una fila** (PT7, §10.1): `CuerpoDeBloques.kt`,
//! `Cabecera` y `ArrastreDeBloques` de Android, puros. Cada gesto del
//! editor del documento (insertar, mover, sangrar, cambiar de estilo,
//! plegar, quitar, duplicar) da una lista de [`CambioBloque`] que viaja en
//! una `Operacion::EditarBloques` (un paso de deshacer). Cada bloque es su
//! propio registro `b`: dos aparatos que editan bloques distintos no chocan.
//!
//! - El cuerpo se ordena por `orden` y, si empatan, por id (§4.4).
//! - Los **hijos** de un bloque son los que van justo debajo con mas
//!   sangria: mover un bloque los mueve con el.
//! - El registro especial [`ID_CABECERA`] (icono y portada) no se ve.
//! - Si una clave de orden pasa de 32 caracteres se renumera el cuerpo.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{self, Json, Objeto};
use crate::modelo::*;
use crate::orden;
use crate::repositorio::Azar;
use crate::servicios::CambioBloque;

/// Id fijo del registro con el icono y la portada de la fila.
pub const ID_CABECERA: &str = "cabecera";
pub const T_CABECERA: &str = "cabecera";
/// Sangria maxima (como en las notas).
pub const SANGRIA_MAXIMA: i32 = 8;
/// La clave del destacado en el `resto` de una cita (`BloquesDeRegistro`).
pub const CLAVE_AVISO: &str = "ic";
pub const ICONO_AVISO: &str = "💡";

const ALFABETO: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Un id de bloque nuevo: 8 caracteres `[a-z0-9]`, distinto de los que hay.
pub fn nuevo_id<'a>(
    azar: &mut Azar,
    existentes: impl IntoIterator<Item = &'a IdBloque> + Clone,
) -> IdBloque {
    loop {
        let s: String = (0..8)
            .map(|_| ALFABETO[azar.siguiente(ALFABETO.len())] as char)
            .collect();
        if s != ID_CABECERA && !existentes.clone().into_iter().any(|x| x.0 == s) {
            return IdBloque(s);
        }
    }
}

pub fn ordenado(cuerpo: impl IntoIterator<Item = Bloque>) -> Vec<Bloque> {
    let mut v: Vec<Bloque> = cuerpo.into_iter().collect();
    ordenar_cuerpo(&mut v);
    v
}

pub fn es_cabecera(b: &Bloque) -> bool {
    match &b.clase {
        ClaseBloque::Desconocido { crudo } => {
            b.id.0 == ID_CABECERA || crudo.get("t").and_then(Json::como_texto) == Some(T_CABECERA)
        }
        _ => false,
    }
}

/// El cuerpo que se ve y se edita: sin el registro de cabecera.
pub fn visibles(cuerpo: &[Bloque]) -> Vec<Bloque> {
    cuerpo.iter().filter(|b| !es_cabecera(b)).cloned().collect()
}

fn es_desplegable(b: &Bloque) -> bool {
    matches!(
        b.clase,
        ClaseBloque::Texto {
            estilo: EstiloTexto::Desplegable,
            ..
        }
    )
}

fn estilo_de(b: &Bloque) -> Option<EstiloTexto> {
    match &b.clase {
        ClaseBloque::Texto { estilo, .. } => Some(*estilo),
        _ => None,
    }
}

/// Indice del ultimo hijo de `i` (los seguidos con mas sangria); `i` si no
/// tiene.
pub fn fin_de_hijos(cuerpo: &[Bloque], i: usize) -> usize {
    let s = cuerpo[i].sangria;
    let mut j = i;
    while j + 1 < cuerpo.len() && cuerpo[j + 1].sangria > s {
        j += 1;
    }
    j
}

/// Lo que se pinta con los plegables cerrados: los hijos de un plegable de
/// `plegados` no salen (una lista con sangria siempre se ve).
pub fn a_la_vista(cuerpo: &[Bloque], plegados: &BTreeSet<IdBloque>) -> Vec<Bloque> {
    let mut r = Vec::with_capacity(cuerpo.len());
    let mut i = 0;
    while i < cuerpo.len() {
        let b = &cuerpo[i];
        r.push(b.clone());
        i = if plegados.contains(&b.id) && es_desplegable(b) {
            fin_de_hijos(cuerpo, i) + 1
        } else {
            i + 1
        };
    }
    r
}

/// El numero de un elemento de lista numerada: los anteriores seguidos con
/// la misma sangria.
pub fn numero_de_lista(cuerpo: &[Bloque], i: usize) -> usize {
    let b = &cuerpo[i];
    let mut n = 1;
    let mut j = i;
    while j > 0 {
        let a = &cuerpo[j - 1];
        if a.sangria > b.sangria {
            j -= 1;
            continue;
        }
        if a.sangria < b.sangria {
            break;
        }
        if estilo_de(a) == Some(EstiloTexto::Numerada) {
            n += 1;
            j -= 1;
        } else {
            break;
        }
    }
    n
}

/// Un orden para un bloque nuevo justo detras de `tras` (y sus hijos), o al
/// principio si no hay.
pub fn orden_tras(cuerpo: &[Bloque], tras: Option<&IdBloque>) -> Orden {
    let vis = visibles(cuerpo);
    let Some(tras) = tras else {
        return orden::antes(vis.first().map(|b| &b.orden));
    };
    let Some(i) = vis.iter().position(|b| b.id == *tras) else {
        return orden::despues(vis.last().map(|b| &b.orden));
    };
    let fin = fin_de_hijos(&vis, i);
    let siguiente = vis.get(fin + 1).map(|b| &b.orden);
    orden::entre_o_nula(Some(&vis[fin].orden), siguiente)
        .unwrap_or_else(|| orden::despues(Some(&vis[fin].orden)))
}

/// El `resto` de un destacado con ese icono.
pub fn resto_de_aviso(icono: &str) -> Option<Objeto> {
    let mut m = Objeto::new();
    m.insert(CLAVE_AVISO.into(), Json::texto(icono));
    json::resto_hecho(m)
}

/// El icono si el bloque es un destacado (una cita con [`CLAVE_AVISO`]).
pub fn aviso_de(b: &Bloque) -> Option<String> {
    if estilo_de(b) != Some(EstiloTexto::Cita) {
        return None;
    }
    b.resto
        .as_ref()?
        .get(CLAVE_AVISO)
        .and_then(Json::como_texto)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Un bloque de texto vacio con `estilo`, detras de `tras` (con su sangria).
pub fn nuevo_texto(
    cuerpo: &[Bloque],
    tras: Option<&IdBloque>,
    estilo: EstiloTexto,
    azar: &mut Azar,
    md: &str,
    aviso: bool,
) -> Bloque {
    let previo = tras.and_then(|id| cuerpo.iter().find(|b| b.id == *id));
    Bloque {
        id: nuevo_id(azar, cuerpo.iter().map(|b| &b.id)),
        orden: orden_tras(cuerpo, tras),
        sangria: previo.map_or(0, |b| b.sangria),
        clase: ClaseBloque::Texto {
            estilo,
            md: md.to_string(),
            hecha: (estilo == EstiloTexto::Casilla).then_some(false),
        },
        resto: if aviso {
            resto_de_aviso(ICONO_AVISO)
        } else {
            None
        },
    }
}

/// Cambia el estilo de un bloque de texto conservando lo escrito. Una
/// casilla nueva empieza sin marcar; `aviso` hace de una cita un destacado.
pub fn con_estilo(b: &Bloque, estilo: EstiloTexto, aviso: bool) -> Bloque {
    let ClaseBloque::Texto { md, hecha, .. } = &b.clase else {
        return b.clone();
    };
    let sin_aviso = b.resto.as_ref().and_then(|r| {
        let mut m = r.clone();
        m.remove(CLAVE_AVISO);
        m.keys().any(|k| !k.starts_with('\u{0}')).then_some(m)
    });
    let resto = if estilo == EstiloTexto::Cita && aviso {
        let icono = aviso_de(b).unwrap_or_else(|| ICONO_AVISO.to_string());
        let mut m = sin_aviso.unwrap_or_default();
        m.extend(resto_de_aviso(&icono).unwrap_or_default());
        Some(m)
    } else {
        sin_aviso
    };
    Bloque {
        clase: ClaseBloque::Texto {
            estilo,
            md: if estilo == EstiloTexto::Separador {
                String::new()
            } else {
                md.clone()
            },
            hecha: if estilo == EstiloTexto::Casilla {
                Some(hecha.unwrap_or(false))
            } else {
                None
            },
        },
        resto,
        ..b.clone()
    }
}

fn con_sangria(b: &Bloque, s: i32) -> Bloque {
    Bloque {
        sangria: s,
        ..b.clone()
    }
}

fn con_orden(b: &Bloque, o: Orden) -> Bloque {
    Bloque {
        orden: o,
        ..b.clone()
    }
}

fn con_id(b: &Bloque, id: IdBloque) -> Bloque {
    let clase = match &b.clase {
        ClaseBloque::Desconocido { crudo } => {
            let mut c = crudo.clone();
            c.insert("id".into(), Json::texto(id.0.clone()));
            ClaseBloque::Desconocido { crudo: c }
        }
        c => c.clone(),
    };
    Bloque {
        id,
        clase,
        ..b.clone()
    }
}

/// Sube o baja un nivel la sangria de un bloque y de sus hijos (no mas que
/// el anterior + 1, ni mas de [`SANGRIA_MAXIMA`]).
pub fn sangrar(cuerpo: &[Bloque], id: &IdBloque, delta: i32) -> Vec<CambioBloque> {
    let vis = visibles(cuerpo);
    let Some(i) = vis.iter().position(|b| b.id == *id) else {
        return Vec::new();
    };
    let tope = if delta > 0 {
        if i == 0 { 0 } else { vis[i - 1].sangria + 1 }
    } else {
        SANGRIA_MAXIMA
    };
    let nueva = (vis[i].sangria + delta).clamp(0, tope.min(SANGRIA_MAXIMA));
    let d = nueva - vis[i].sangria;
    if d == 0 {
        return Vec::new();
    }
    (i..=fin_de_hijos(&vis, i))
        .map(|k| {
            CambioBloque::Poner(con_sangria(
                &vis[k],
                (vis[k].sangria + d).clamp(0, SANGRIA_MAXIMA),
            ))
        })
        .collect()
}

/// **Subir o bajar un bloque (con sus hijos) un puesto**, saltando al
/// vecino entero. Solo cambia el orden de los movidos. Vacio en un extremo.
pub fn mover(cuerpo: &[Bloque], id: &IdBloque, arriba: bool) -> Vec<CambioBloque> {
    let vis = visibles(cuerpo);
    let Some(i) = vis.iter().position(|b| b.id == *id) else {
        return Vec::new();
    };
    let fin = fin_de_hijos(&vis, i);
    let grupo = vis[i..=fin].to_vec();
    let (a, b) = if arriba {
        if i == 0 {
            return Vec::new();
        }
        let mut k = i - 1;
        while k > 0 && vis[k].sangria > vis[i].sangria {
            k -= 1;
        }
        (
            k.checked_sub(1).map(|j| vis[j].orden.clone()),
            Some(vis[k].orden.clone()),
        )
    } else {
        if fin + 1 >= vis.len() {
            return Vec::new();
        }
        let fin_vecino = fin_de_hijos(&vis, fin + 1);
        (
            Some(vis[fin_vecino].orden.clone()),
            vis.get(fin_vecino + 1).map(|b| b.orden.clone()),
        )
    };
    reordenar(cuerpo, &grupo, a.as_ref(), b.as_ref())
}

/// `n` claves crecientes entre `a` y `b`, o nada si no hay hueco.
fn varias_o_nula(a: Option<&Orden>, b: Option<&Orden>, n: usize) -> Option<Vec<Orden>> {
    if n == 0 {
        return Some(Vec::new());
    }
    let m = orden::entre_o_nula(a, b)?;
    let izq = (n - 1) / 2;
    let mut v = varias_o_nula(a, Some(&m), izq)?;
    v.push(m.clone());
    v.extend(varias_o_nula(Some(&m), b, n - 1 - izq)?);
    Some(v)
}

/// Coloca `grupo` (en su orden) entre `a` y `b`; si no caben claves cortas,
/// renumera el cuerpo entero.
pub fn reordenar(
    cuerpo: &[Bloque],
    grupo: &[Bloque],
    a: Option<&Orden>,
    b: Option<&Orden>,
) -> Vec<CambioBloque> {
    if let Some(claves) = varias_o_nula(a, b, grupo.len())
        && !claves.iter().any(orden::necesita_renumerar)
    {
        return grupo
            .iter()
            .zip(claves)
            .map(|(x, o)| CambioBloque::Poner(con_orden(x, o)))
            .collect();
    }
    let mut vis = visibles(cuerpo);
    vis.retain(|x| !grupo.iter().any(|g| g.id == x.id));
    let pos = match a {
        None => 0,
        Some(a) => vis.iter().rposition(|x| x.orden <= *a).map_or(0, |p| p + 1),
    };
    for (k, g) in grupo.iter().enumerate() {
        vis.insert(pos + k, g.clone());
    }
    let nuevas = orden::renumerar(vis.len());
    vis.iter()
        .zip(nuevas)
        .filter(|(x, o)| x.orden != *o)
        .map(|(x, o)| CambioBloque::Poner(con_orden(x, o)))
        .collect()
}

/// Deja el bloque `id` (con sus hijos) justo delante de `antes_de` (nada =
/// al final). Lo usa el arrastre.
pub fn mover_antes_de(
    cuerpo: &[Bloque],
    id: &IdBloque,
    antes_de: Option<&IdBloque>,
) -> Vec<CambioBloque> {
    let vis = visibles(cuerpo);
    let Some(i) = vis.iter().position(|b| b.id == *id) else {
        return Vec::new();
    };
    let fin = fin_de_hijos(&vis, i);
    let grupo = vis[i..=fin].to_vec();
    if antes_de.is_some_and(|a| grupo.iter().any(|g| g.id == *a)) {
        return Vec::new();
    }
    let resto: Vec<&Bloque> = vis
        .iter()
        .filter(|x| !grupo.iter().any(|g| g.id == x.id))
        .collect();
    let j = match antes_de {
        None => resto.len(),
        Some(a) => match resto.iter().position(|x| x.id == *a) {
            Some(j) => j,
            None => return Vec::new(),
        },
    };
    let a = j.checked_sub(1).map(|k| resto[k].orden.clone());
    let b = resto.get(j).map(|x| x.orden.clone());
    let antes = i.checked_sub(1).map(|k| vis[k].orden.clone());
    let despues = vis.get(fin + 1).map(|x| x.orden.clone());
    if antes == a && despues == b {
        return Vec::new();
    }
    reordenar(cuerpo, &grupo, a.as_ref(), b.as_ref())
}

/// Borrar un plegable borra sus hijos; en los demas, los hijos suben.
pub fn quitar(cuerpo: &[Bloque], id: &IdBloque) -> Vec<CambioBloque> {
    let vis = visibles(cuerpo);
    let Some(i) = vis.iter().position(|b| b.id == *id) else {
        return Vec::new();
    };
    let fin = fin_de_hijos(&vis, i);
    if es_desplegable(&vis[i]) {
        (i..=fin)
            .map(|k| CambioBloque::Quitar(vis[k].id.clone()))
            .collect()
    } else {
        let mut r = vec![CambioBloque::Quitar(vis[i].id.clone())];
        r.extend(
            (i + 1..=fin).map(|k| CambioBloque::Poner(con_sangria(&vis[k], vis[k].sangria - 1))),
        );
        r
    }
}

/// Aplica `cambios` a `cuerpo` en memoria (como el aplicador): para pintar
/// sin esperar.
pub fn aplicar(cuerpo: &[Bloque], cambios: &[CambioBloque]) -> Vec<Bloque> {
    let mut m: BTreeMap<IdBloque, Bloque> =
        cuerpo.iter().map(|b| (b.id.clone(), b.clone())).collect();
    for c in cambios {
        match c {
            CambioBloque::Poner(b) => {
                m.insert(b.id.clone(), b.clone());
            }
            CambioBloque::Quitar(id) => {
                m.remove(id);
            }
        }
    }
    ordenado(m.into_values())
}

/// Duplica un bloque (y sus hijos) justo debajo, con ids nuevos.
pub fn duplicar(cuerpo: &[Bloque], id: &IdBloque, azar: &mut Azar) -> Vec<CambioBloque> {
    let vis = visibles(cuerpo);
    let Some(i) = vis.iter().position(|b| b.id == *id) else {
        return Vec::new();
    };
    let fin = fin_de_hijos(&vis, i);
    let Some(claves) = varias_o_nula(
        Some(&vis[fin].orden),
        vis.get(fin + 1).map(|b| &b.orden),
        fin - i + 1,
    ) else {
        return Vec::new();
    };
    let mut usados: Vec<IdBloque> = cuerpo.iter().map(|b| b.id.clone()).collect();
    (i..=fin)
        .zip(claves)
        .map(|(j, o)| {
            let nid = nuevo_id(azar, usados.iter());
            usados.push(nid.clone());
            CambioBloque::Poner(con_orden(&con_id(&vis[j], nid), o))
        })
        .collect()
}

/// El texto plano de un bloque (el ancla de un comentario, la busqueda).
pub fn texto_de(b: &Bloque) -> String {
    match &b.clase {
        ClaseBloque::Texto { md, .. } => md.clone(),
        ClaseBloque::Medio { pie, .. } => pie.clone().unwrap_or_default(),
        ClaseBloque::Enlace { url } => url.clone(),
        _ => String::new(),
    }
}

/// El bloque con otro texto (conserva todo lo demas).
pub fn con_texto(b: &Bloque, texto: &str) -> Bloque {
    let mut n = b.clone();
    match &mut n.clase {
        ClaseBloque::Texto { md, .. } => *md = texto.to_string(),
        ClaseBloque::Medio { pie, .. } => *pie = (!texto.is_empty()).then(|| texto.to_string()),
        ClaseBloque::Enlace { url } => *url = texto.to_string(),
        _ => {}
    }
    n
}

/// Marca o desmarca una casilla.
pub fn con_hecha(b: &Bloque, valor: bool) -> Bloque {
    let mut n = b.clone();
    if let ClaseBloque::Texto {
        estilo: EstiloTexto::Casilla,
        hecha,
        ..
    } = &mut n.clase
    {
        *hecha = Some(valor);
    }
    n
}

// ─────────────────────────────── Cabecera: icono y portada ───────────────────────────────

/// **Icono y portada de una fila**: un registro `b` de id fijo
/// [`ID_CABECERA`] y tipo `cabecera`, que el codec conserva como bloque
/// desconocido y se fusiona por registro como cualquier bloque.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cabecera {
    pub icono: Option<String>,
    pub portada: Option<String>,
}

impl Cabecera {
    pub const ORDEN: &'static str = "01";

    pub fn como_bloque(&self) -> Bloque {
        let mut m = Objeto::new();
        m.insert("id".into(), Json::texto(ID_CABECERA));
        m.insert("o".into(), Json::texto(Self::ORDEN));
        m.insert("t".into(), Json::texto(T_CABECERA));
        if let Some(i) = &self.icono {
            m.insert("ico".into(), Json::texto(i.clone()));
        }
        if let Some(p) = &self.portada {
            m.insert("por".into(), Json::texto(p.clone()));
        }
        Bloque {
            id: IdBloque(ID_CABECERA.into()),
            orden: Orden::new(Self::ORDEN),
            sangria: 0,
            clase: ClaseBloque::Desconocido { crudo: m },
            resto: None,
        }
    }

    pub fn vacia(&self) -> bool {
        self.icono.is_none() && self.portada.is_none()
    }

    pub fn de(cuerpo: &[Bloque]) -> Cabecera {
        let Some(ClaseBloque::Desconocido { crudo }) =
            cuerpo.iter().find(|b| es_cabecera(b)).map(|b| &b.clase)
        else {
            return Cabecera::default();
        };
        let txt = |k: &str| {
            crudo
                .get(k)
                .and_then(Json::como_texto)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        Cabecera {
            icono: txt("ico"),
            portada: txt("por"),
        }
    }

    /// El cambio que deja la cabecera en `nueva` (la quita si queda vacia).
    pub fn cambio(cuerpo: &[Bloque], nueva: &Cabecera) -> Option<CambioBloque> {
        let hay = cuerpo.iter().any(es_cabecera);
        if nueva.vacia() {
            hay.then(|| CambioBloque::Quitar(IdBloque(ID_CABECERA.into())))
        } else {
            Some(CambioBloque::Poner(nueva.como_bloque()))
        }
    }
}

// ─────────────────────────────── Arrastrar un bloque ───────────────────────────────

/// Un bloque en pantalla: su id y donde empieza y acaba.
#[derive(Clone, Debug, PartialEq)]
pub struct Hueco {
    pub id: IdBloque,
    pub arriba: f32,
    pub abajo: f32,
}

impl Hueco {
    pub fn medio(&self) -> f32 {
        (self.arriba + self.abajo) / 2.0
    }
}

/// **Donde cae un bloque arrastrado**: delante de que bloque (`Some(None)` =
/// al final); `None` si no se moveria. `orden`: todos los visibles, en
/// orden; `huecos`: los de pantalla.
pub fn soltar_bloque(
    orden: &[Bloque],
    huecos: &[Hueco],
    movido: &IdBloque,
    centro: f32,
) -> Option<Option<IdBloque>> {
    let i = orden.iter().position(|b| b.id == *movido)?;
    let grupo: BTreeSet<&IdBloque> = orden[i..=fin_de_hijos(orden, i)]
        .iter()
        .map(|b| &b.id)
        .collect();
    let validos: Vec<&Hueco> = huecos.iter().filter(|h| !grupo.contains(&h.id)).collect();
    if validos.is_empty() {
        return None;
    }
    let antes = validos
        .iter()
        .find(|h| h.medio() > centro)
        .map(|h| h.id.clone())
        .or_else(|| {
            let ultimo = validos.last()?;
            let j = orden.iter().position(|b| b.id == ultimo.id)?;
            orden[j + 1..]
                .iter()
                .find(|b| !grupo.contains(&b.id))
                .map(|b| b.id.clone())
        });
    let siguiente = orden.get(i + grupo.len()).map(|b| b.id.clone());
    if antes == siguiente {
        return None;
    }
    Some(antes)
}
