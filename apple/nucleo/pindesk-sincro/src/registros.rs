//! **La fusion semantica de los documentos de registros** (`registrosJunta`,
//! especificacion de Colecciones §5.1; capacidad `bases1`). Porte de
//! `bases/sincro/FusionDeRegistros.kt` y `bases/sincro/Citas.kt` de PinDesk
//! Android (rama de integracion, commit 231537ab).
//!
//! Los tres documentos de Colecciones (`basedatos`, `fila`, `pagina`) son
//! «un registro JSON por linea» (§4.3, [`pindesk_bases::formato::documento`]).
//! Esta fusion los junta **registro a registro** por su clave `(k, id)` y,
//! dentro de un registro cambiado en los dos lados, **campo a campo**:
//!
//! 1. Las tres versiones se leen como mapas `(k, id) → registro` (la
//!    cabecera es `("cab", "cab")`).
//! 2. Por cada clave: si solo un lado cambio respecto a la base, ese; si
//!    cambiaron los dos, campo a campo con la regla de [`crate::fusion`]
//!    (gana `gana_mio`; cuenta en [`Cuenta::choques`]). Un `x` cuyo valor es
//!    una lista (MULTI, RELACION, PERSONA, ARCHIVOS) se junta **como
//!    conjunto**; el texto `x` de un bloque `b`, por parrafos.
//! 3. **Borrado contra cambio**: se conserva cambiado
//!    ([`Cuenta::rescatados`]). Borrado contra intacto: se borra.
//! 4. Se escribe en la forma canonica de §4.3.
//!
//! Las lineas que no se entienden se juntan como conjunto de lineas
//! literales y se escriben detras de su ancla. Nunca se pierden.
//!
//! **Determinista y byte a byte la de Android**: lo comprueban los casos
//! compartidos de `docs/casos-fusion-bases.json` (`tests/casos_fusion_bases.rs`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use pindesk_bases::formato::documento::{self, CABECERA, DocumentoDeRegistros};
use pindesk_bases::json::{self, Json, Objeto, comparar_utf16};
use pindesk_bases::modelo::RegistroCrudo;

use crate::fusion::{self, Cuenta};

/// Los `doc` que esta fusion entiende.
pub const DOCUMENTOS: [&str; 3] = ["basedatos", "fila", "pagina"];

/// Si `texto` empieza por una cabecera de registros de Colecciones.
pub fn es_documento(texto: Option<&str>) -> bool {
    DocumentoDeRegistros::tipo_de(texto).is_some_and(|t| DOCUMENTOS.contains(&t.as_str()))
}

fn tipo_entendido(d: &DocumentoDeRegistros) -> Option<&str> {
    d.tipo().filter(|t| DOCUMENTOS.contains(t))
}

/// El documento en forma canonica (lo que escribiria la fusion).
pub fn canonico(d: &DocumentoDeRegistros) -> String {
    let regs: Vec<Objeto> = d.registros.iter().map(|r| r.json.clone()).collect();
    documento::escribir(&d.cabecera, &regs, &d.sueltas)
}

fn comparar_clave(a: &(String, String), b: &(String, String)) -> Ordering {
    comparar_utf16(&a.0, &b.0).then_with(|| comparar_utf16(&a.1, &b.1))
}

fn mapa(d: &DocumentoDeRegistros) -> BTreeMap<(String, String), &Objeto> {
    d.registros
        .iter()
        .map(|r| ((r.k.clone(), r.id.clone()), &r.json))
        .collect()
}

fn es_lista(o: &Objeto, k: &str) -> bool {
    matches!(o.get(k), Some(Json::Lista(_)))
}

fn lista_de<'a>(o: Option<&'a Objeto>, k: &str) -> &'a [Json] {
    match o.and_then(|o| o.get(k)) {
        Some(Json::Lista(l)) => l,
        _ => &[],
    }
}

/// Junta `mio` y `suyo` desde `base` (`None` o que no sea un documento:
/// nunca se acordo nada, se juntan sin quitar nada). `None` si `mio` o
/// `suyo` no son documentos de registros (decide la fusion de siempre) o
/// son de tipo distinto.
pub fn juntar(
    base: Option<&str>,
    mio: &str,
    suyo: &str,
    gana_mio: bool,
    cuenta: &mut Cuenta,
) -> Option<String> {
    if !es_documento(Some(mio)) && !es_documento(Some(suyo)) {
        return None;
    }
    let m = DocumentoDeRegistros::leer(mio)?;
    let s = DocumentoDeRegistros::leer(suyo)?;
    if m.tipo() != s.tipo() || tipo_entendido(&m).is_none() {
        return None;
    }
    if mio == suyo {
        return Some(mio.to_string());
    }
    let b = base
        .and_then(DocumentoDeRegistros::leer)
        .filter(|d| d.tipo() == m.tipo());
    if b.is_some() && base == Some(mio) {
        return Some(canonico(&s));
    }
    if b.is_some() && base == Some(suyo) {
        return Some(canonico(&m));
    }

    let en_m = mapa(&m);
    let en_s = mapa(&s);
    let en_b = b.as_ref().map(mapa).unwrap_or_default();

    let mut claves: Vec<(String, String)> = en_m.keys().chain(en_s.keys()).cloned().collect();
    claves.sort_by(comparar_clave);
    claves.dedup();

    let mut salida: Vec<Objeto> = Vec::new();
    for clave in &claves {
        let rm = en_m.get(clave).copied();
        let rs = en_s.get(clave).copied();
        let rb = en_b.get(clave).copied();
        let junto: Option<Objeto> = match (rm, rs) {
            (Some(rm), Some(rs)) => Some(registro(&clave.0, rb, rm, rs, gana_mio, cuenta)),
            _ if b.is_none() => rm.or(rs).cloned(),
            // **Un conjunto vaciado** (I6): «vacio = no hay registro» (§3):
            // en un valor `x` que es una lista, el que falta en un lado es la
            // lista vacia.
            _ if clave.0 == "x"
                && rb.is_some_and(|rb| es_lista(rb, "v"))
                && rm.or(rs).is_some_and(|o| es_lista(o, "v")) =>
            {
                let otro = rm.or(rs).unwrap_or(rb.unwrap_or(&BTreeMap::new())).clone();
                let v = conjunto(
                    Some(lista_de(rb, "v")),
                    lista_de(rm, "v"),
                    lista_de(rs, "v"),
                );
                let mut o = otro;
                o.insert("v".into(), Json::Lista(v));
                Some(o)
            }
            _ if rb.is_none() => rm.or(rs).cloned(),
            (Some(rm), None) => {
                if Some(rm) != rb {
                    cuenta.rescatados += 1;
                    Some(rm.clone())
                } else {
                    None
                }
            }
            (None, Some(rs)) => {
                if Some(rs) != rb {
                    cuenta.rescatados += 1;
                    Some(rs.clone())
                } else {
                    None
                }
            }
            (None, None) => None,
        };
        if let Some(mut j) = junto {
            // Un conjunto que queda vacio no se escribe (§3).
            let vacio =
                clave.0 == "x" && matches!(j.get("v"), Some(Json::Lista(l)) if l.is_empty());
            if !vacio {
                // La clave manda aunque un lado hubiera tocado `k` o `id`.
                j.insert("k".into(), Json::texto(clave.0.clone()));
                j.insert("id".into(), Json::texto(clave.1.clone()));
                salida.push(j);
            }
        }
    }
    let cabecera = registro(
        CABECERA,
        b.as_ref().map(|d| &d.cabecera),
        &m.cabecera,
        &s.cabecera,
        gana_mio,
        cuenta,
    );
    Some(documento::escribir(
        &cabecera,
        &salida,
        &sueltas(b.as_ref(), &m, &s),
    ))
}

/// Un registro cambiado en los dos lados, campo a campo.
fn registro(
    k: &str,
    b: Option<&Objeto>,
    m: &Objeto,
    s: &Objeto,
    gana_mio: bool,
    cuenta: &mut Cuenta,
) -> Objeto {
    if m == s {
        return m.clone();
    }
    if b == Some(m) {
        return s.clone();
    }
    if b == Some(s) {
        return m.clone();
    }
    let mut campos: Vec<&String> = m.keys().chain(s.keys()).collect();
    campos.sort_by(|a, b| comparar_utf16(a, b));
    campos.dedup();
    let mut salida = Objeto::new();
    for c in campos {
        if let Some(v) = campo(
            k,
            c,
            b.and_then(|b| b.get(c)),
            m.get(c),
            s.get(c),
            b.is_some(),
            gana_mio,
            cuenta,
        ) {
            salida.insert(c.clone(), v);
        }
    }
    salida
}

#[allow(clippy::too_many_arguments)]
fn campo(
    k: &str,
    nombre: &str,
    b: Option<&Json>,
    m: Option<&Json>,
    s: Option<&Json>,
    hay_base: bool,
    gana_mio: bool,
    cuenta: &mut Cuenta,
) -> Option<Json> {
    if m == s {
        return m.cloned();
    }
    if hay_base && m == b {
        return s.cloned();
    }
    if hay_base && s == b {
        return m.cloned();
    }
    // Los editores de la cabecera son un conjunto (M2); que falten es la
    // lista vacia.
    if k == CABECERA && nombre == "editores" {
        if let (Some(lm), Some(ls)) = (como_lista(m), como_lista(s)) {
            let lb = if hay_base {
                Some(match b {
                    Some(Json::Lista(l)) => l.as_slice(),
                    _ => &[][..],
                })
            } else {
                None
            };
            let r = conjunto(lb, lm, ls);
            return (!r.is_empty()).then_some(Json::Lista(r));
        }
    }
    // Quitado en un lado y cambiado en el otro: lo cambiado.
    let (Some(m), Some(s)) = (m, s) else {
        return m.or(s).cloned();
    };
    // Un valor que es un conjunto: altas y bajas de cada lado.
    if k == "x"
        && nombre == "v"
        && let (Json::Lista(lm), Json::Lista(ls)) = (m, s)
    {
        let lb = if hay_base {
            Some(match b {
                Some(Json::Lista(l)) => l.as_slice(),
                _ => &[][..],
            })
        } else {
            None
        };
        return Some(Json::Lista(conjunto(lb, lm, ls)));
    }
    // El texto de un bloque, por parrafos.
    if k == "b"
        && nombre == "x"
        && let (Json::Texto(tm), Json::Texto(ts)) = (m, s)
    {
        let bt = match b {
            Some(Json::Texto(t)) => t.as_str(),
            _ => "",
        };
        return Some(Json::Texto(fusion::parrafos(bt, tm, ts, gana_mio, cuenta)));
    }
    // Un objeto dentro del registro (cfg, opc, vp…): clave a clave.
    if let (Json::Objeto(om), Json::Objeto(os)) = (m, s) {
        let bo = b.and_then(Json::como_objeto);
        let mut claves: Vec<&String> = om.keys().chain(os.keys()).collect();
        claves.sort_by(|a, b| comparar_utf16(a, b));
        claves.dedup();
        let mut salida = Objeto::new();
        for c in claves {
            if let Some(v) = campo(
                "",
                c,
                bo.and_then(|o| o.get(c)),
                om.get(c),
                os.get(c),
                hay_base && bo.is_some(),
                gana_mio,
                cuenta,
            ) {
                salida.insert(c.clone(), v);
            }
        }
        return Some(Json::Objeto(salida));
    }
    cuenta.choques += 1;
    Some(if gana_mio { m.clone() } else { s.clone() })
}

fn como_lista(e: Option<&Json>) -> Option<&[Json]> {
    match e {
        None => Some(&[]),
        Some(Json::Lista(l)) => Some(l.as_slice()),
        _ => None,
    }
}

fn id_de(e: &Json) -> Option<&str> {
    e.como_objeto()?.get("id")?.como_texto()
}

/// Una lista de valores como conjunto a tres bandas (por su JSON
/// canonico). Orden de salida canonico (§4.3): cadenas ordenadas, objetos
/// con `id` por su `id`; lo demas (ARCHIVOS) con [`fusion::orden_junto`].
fn conjunto(b: Option<&[Json]>, m: &[Json], s: &[Json]) -> Vec<Json> {
    let clave = |e: &Json| json::escribir(e);
    let mut orden: Vec<String> = Vec::new();
    let mut por_clave: BTreeMap<String, &Json> = BTreeMap::new();
    for e in m.iter().chain(s) {
        let c = clave(e);
        if let std::collections::btree_map::Entry::Vacant(v) = por_clave.entry(c) {
            orden.push(v.key().clone());
            v.insert(e);
        }
    }
    let km: Vec<String> = m.iter().map(clave).collect();
    let ks: Vec<String> = s.iter().map(clave).collect();
    let kb: Option<Vec<String>> = b.map(|b| b.iter().map(clave).collect());
    let en_m: HashSet<&str> = km.iter().map(String::as_str).collect();
    let en_s: HashSet<&str> = ks.iter().map(String::as_str).collect();
    let en_b: Option<HashSet<&str>> = kb
        .as_ref()
        .map(|kb| kb.iter().map(String::as_str).collect());
    let queda = |c: &str| {
        (en_m.contains(c) && en_s.contains(c)) || en_b.as_ref().is_none_or(|eb| !eb.contains(c))
    };
    let todos: Vec<&Json> = orden.iter().map(|c| por_clave[c]).collect();
    if todos.iter().all(|e| matches!(e, Json::Texto(_))) {
        let mut l: Vec<&Json> = orden
            .iter()
            .filter(|c| queda(c))
            .map(|c| por_clave[c])
            .collect();
        l.sort_by(|a, b| {
            comparar_utf16(a.como_texto().unwrap_or(""), b.como_texto().unwrap_or(""))
        });
        return l.into_iter().cloned().collect();
    }
    if todos.iter().all(|e| id_de(e).is_some()) {
        let mut l: Vec<(&str, String, &Json)> = orden
            .iter()
            .filter(|c| queda(c))
            .map(|c| (id_de(por_clave[c]).unwrap_or(""), c.clone(), por_clave[c]))
            .collect();
        l.sort_by(|a, b| comparar_utf16(a.0, b.0).then_with(|| comparar_utf16(&a.1, &b.1)));
        return l.into_iter().map(|(_, _, e)| e.clone()).collect();
    }
    fusion::orden_junto(&km, &ks, kb.as_deref(), |c| queda(c))
        .into_iter()
        .map(|c| por_clave[&c].clone())
        .collect()
}

/// Las lineas literales como conjunto a tres bandas; el ancla de quien la
/// tenga. Deterministas y simetricas (M1): por su texto.
fn sueltas(
    b: Option<&DocumentoDeRegistros>,
    m: &DocumentoDeRegistros,
    s: &DocumentoDeRegistros,
) -> Vec<RegistroCrudo> {
    let en_b: Option<HashSet<&str>> =
        b.map(|b| b.sueltas.iter().map(|c| c.linea.as_str()).collect());
    let en_m: HashSet<&str> = m.sueltas.iter().map(|c| c.linea.as_str()).collect();
    let en_s: HashSet<&str> = s.sueltas.iter().map(|c| c.linea.as_str()).collect();
    let mut salida: Vec<RegistroCrudo> = Vec::new();
    let mut puestas: HashSet<&str> = HashSet::new();
    for c in m.sueltas.iter().chain(&s.sueltas) {
        if puestas.contains(c.linea.as_str()) {
            continue;
        }
        let l = c.linea.as_str();
        let queda = (en_m.contains(l) && en_s.contains(l))
            || en_b.as_ref().is_none_or(|eb| !eb.contains(l));
        if queda {
            salida.push(c.clone());
            puestas.insert(l);
        }
    }
    salida.sort_by(|a, b| comparar_utf16(&a.linea, &b.linea));
    salida
}

/// **Los mensajes que cita un documento de Colecciones** (§5.5,
/// `Citas.kt`): los valores ARCHIVOS (`{"m":uid}`) y los bloques con `m`.
/// Sus archivos viajan con el chat de la coleccion.
pub fn citas(texto: Option<&str>) -> Vec<String> {
    let mut salida: Vec<String> = Vec::new();
    if !es_documento(texto) {
        return salida;
    }
    let Some(d) = texto.and_then(DocumentoDeRegistros::leer) else {
        return salida;
    };
    fn poner(s: &mut Vec<String>, v: &str) {
        if !s.iter().any(|x| x == v) {
            s.push(v.to_string());
        }
    }
    fn recoger(e: Option<&Json>, s: &mut Vec<String>) {
        match e {
            Some(Json::Lista(l)) => l.iter().for_each(|x| recoger(Some(x), s)),
            Some(Json::Objeto(o)) => {
                if let Some(Json::Texto(m)) = o.get("m") {
                    poner(s, m);
                }
            }
            _ => {}
        }
    }
    for r in &d.registros {
        match r.k.as_str() {
            "x" => recoger(r.json.get("v"), &mut salida),
            "b" => {
                if let Some(Json::Texto(m)) = r.json.get("m") {
                    poner(&mut salida, m);
                }
            }
            _ => {}
        }
    }
    salida
}
