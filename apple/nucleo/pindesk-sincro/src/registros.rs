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
use std::collections::{BTreeMap, HashMap, HashSet};

use pindesk_bases::formato::documento::{self, CABECERA, DocumentoDeRegistros};
use pindesk_bases::json::{self, Json, Objeto, comparar_utf16};
use pindesk_bases::modelo::RegistroCrudo;

use crate::fusion::{self, Cuenta};

/// Los `doc` que esta fusion entiende.
/// `plantilla`: una plantilla de coleccion propia (`plantillas::propias`), con
/// los mismos registros que una `basedatos`.
pub const DOCUMENTOS: [&str; 4] = ["basedatos", "fila", "pagina", "plantilla"];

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
/// son de tipo distinto. Ninguna referencia a un archivo sale sin los datos
/// que alguna de las tres versiones supiera de ella ([`con_datos`]).
pub fn juntar(
    base: Option<&str>,
    mio: &str,
    suyo: &str,
    gana_mio: bool,
    cuenta: &mut Cuenta,
) -> Option<String> {
    juntar_sin_mirar(base, mio, suyo, gana_mio, cuenta).map(|t| {
        let t = con_datos(&t, &[mio, suyo]);
        match base {
            Some(b) => con_datos(&t, &[b]),
            None => t,
        }
    })
}

/// El codigo del mensaje que cita un elemento de un valor ARCHIVOS.
fn citado(e: &Json) -> Option<&str> {
    match e.como_objeto()?.get("m") {
        Some(Json::Texto(m)) => Some(m),
        _ => None,
    }
}

/// ¿Hay en `texto` alguna referencia a secas (`{"m":"…"}`)? Por el texto,
/// que es lo que hace barato [`con_datos`] en lo que no toca.
fn hay_a_secas(texto: &str) -> bool {
    let mut resto = texto;
    while let Some(i) = resto.find('{') {
        resto = &resto[i + 1..];
        let Some(r) = resto.trim_start().strip_prefix("\"m\"") else {
            continue;
        };
        let Some(r) = r
            .trim_start()
            .strip_prefix(':')
            .and_then(|r| r.trim_start().strip_prefix('"'))
        else {
            continue;
        };
        if let Some(j) = r.find('"')
            && r[j + 1..].trim_start().starts_with('}')
        {
            return true;
        }
    }
    false
}

/// **Una referencia con datos nunca se cambia por la misma sin ellos**
/// (Mesa v3; revision de M2, B3). La 0.287.0, al tocar cualquier celda,
/// reescribe la fila entera y deja `{"m":uid}` a secas: a `texto` se le
/// devuelven los datos que sepa de ese mismo archivo, en la misma
/// propiedad, alguna de las `fuentes` (la que mas sabe; no depende de su
/// orden).
pub fn con_datos(texto: &str, fuentes: &[&str]) -> String {
    if !hay_a_secas(texto) {
        return texto.to_string();
    }
    let mut saben: HashMap<(String, String), Json> = HashMap::new();
    for f in fuentes {
        if *f == texto || !f.contains("\"m\"") || !es_documento(Some(f)) {
            continue;
        }
        let Some(d) = DocumentoDeRegistros::leer(f) else {
            continue;
        };
        for r in d.registros.iter().filter(|r| r.k == "x") {
            for e in lista_de(Some(&r.json), "v") {
                let Some(u) = citado(e) else { continue };
                if tamano(e) <= 1 {
                    continue;
                }
                let k = (r.id.clone(), u.to_string());
                let v = match saben.get(&k) {
                    Some(a) => el_mejor(None, a, e).clone(),
                    None => e.clone(),
                };
                saben.insert(k, v);
            }
        }
    }
    if saben.is_empty() {
        return texto.to_string();
    }
    con_referencias(texto, |prop, o| {
        if o.len() > 1 {
            return None;
        }
        let Some(Json::Texto(m)) = o.get("m") else {
            return None;
        };
        saben
            .get(&(prop.to_string(), m.clone()))
            .and_then(Json::como_objeto)
            .cloned()
    })
}

/// `texto` con cada referencia a un archivo de sus valores pasada por
/// `cambio` (propiedad, referencia); nada = se queda como esta. Si no cambia
/// ninguna, el mismo texto byte a byte.
pub fn con_referencias(texto: &str, cambio: impl Fn(&str, &Objeto) -> Option<Objeto>) -> String {
    if !es_documento(Some(texto)) {
        return texto.to_string();
    }
    let Some(d) = DocumentoDeRegistros::leer(texto) else {
        return texto.to_string();
    };
    let mut tocado = false;
    let registros: Vec<Objeto> = d
        .registros
        .iter()
        .map(|r| {
            let mut j = r.json.clone();
            if r.k == "x"
                && let Some(Json::Lista(l)) = j.get_mut("v")
            {
                for e in l.iter_mut() {
                    if citado(e).is_none() {
                        continue;
                    }
                    if let Some(n) = e.como_objeto().and_then(|o| cambio(&r.id, o)) {
                        let n = Json::Objeto(n);
                        if n != *e {
                            *e = n;
                            tocado = true;
                        }
                    }
                }
            }
            j
        })
        .collect();
    if tocado {
        documento::escribir(&d.cabecera, &registros, &d.sueltas)
    } else {
        texto.to_string()
    }
}

fn tamano(e: &Json) -> usize {
    e.como_objeto().map_or(0, |o| o.len())
}

/// De dos versiones de la misma referencia: la que tiene datos; si las dos,
/// la que cambio desde `b`; si no se sabe o cambiaron las dos, la que mas
/// sabe y, a igualdad, la mayor por su JSON (simetrico).
fn el_mejor<'a>(b: Option<&Json>, x: &'a Json, y: &'a Json) -> &'a Json {
    if x == y {
        return x;
    }
    let (nx, ny) = (tamano(x), tamano(y));
    if nx > 1 && ny > 1 {
        if b == Some(x) {
            return y;
        }
        if b == Some(y) {
            return x;
        }
    }
    let mayor = || comparar_utf16(&json::escribir(x), &json::escribir(y)) == Ordering::Greater;
    if nx > ny || (nx == ny && mayor()) {
        x
    } else {
        y
    }
}

fn juntar_sin_mirar(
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
    // Una referencia a un archivo (`{"m":uid,…}`) es la misma aunque una
    // lleve sus datos y otra no, o datos distintos (Mesa v3, decision 4):
    // cuenta por el mensaje citado y se queda la que mas sabe. Lo demas, por
    // su JSON canonico.
    let clave = |e: &Json| match citado(e) {
        Some(m) => format!("\u{0}m:{m}"),
        None => json::escribir(e),
    };
    let mut de_base: HashMap<String, &Json> = HashMap::new();
    for e in b.unwrap_or_default() {
        de_base.entry(clave(e)).or_insert(e);
    }
    let mut orden: Vec<String> = Vec::new();
    let mut por_clave: BTreeMap<String, &Json> = BTreeMap::new();
    for e in m.iter().chain(s) {
        let c = clave(e);
        match por_clave.get(&c) {
            Some(x) => {
                let x = el_mejor(de_base.get(&c).copied(), x, e);
                por_clave.insert(c, x);
            }
            None => {
                orden.push(c.clone());
                por_clave.insert(c, e);
            }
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

/// **Las rutas de los archivos enlazados** por un documento (Mesa v3,
/// decision 4), como viajan: la `r` de cada referencia que la lleve. Con
/// ella el archivo viaja y se encuentra aunque su mensaje ya no este.
pub fn rutas_de(texto: Option<&str>) -> Vec<String> {
    let mut salida: Vec<String> = Vec::new();
    if !es_documento(texto) {
        return salida;
    }
    let Some(d) = texto.and_then(DocumentoDeRegistros::leer) else {
        return salida;
    };
    for r in d.registros.iter().filter(|r| r.k == "x") {
        for o in lista_de(Some(&r.json), "v")
            .iter()
            .filter_map(Json::como_objeto)
            .filter(|o| o.contains_key("m"))
        {
            if let Some(Json::Texto(rel)) = o.get("r")
                && ruta_valida(rel)
                && !salida.contains(rel)
            {
                salida.push(rel.clone());
            }
        }
    }
    salida
}

/// Solo rutas de adjuntos de la app, sin escaparse de la carpeta (llegan de
/// otros aparatos).
pub fn ruta_valida(rel: &str) -> bool {
    rel.starts_with("guardados/") && !rel.contains("..") && !rel.contains('\\')
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CON: &str = r#"{"b":19,"m":"U1","n":"a.pdf","r":"guardados/1_a.pdf","t":"pdf"}"#;
    const A_SECAS: &str = r#"{"m":"U1"}"#;

    fn fila(v: &[&str]) -> String {
        format!(
            "{}\n{}",
            r#"{"base":"BASE000000","doc":"fila","formato":1,"k":"cab"}"#,
            format_args!(r#"{{"id":"arch","k":"x","v":[{}]}}"#, v.join(","))
        )
    }

    fn junta(b: Option<&str>, m: &str, s: &str) -> String {
        let a = juntar(b, m, s, true, &mut Cuenta::default()).unwrap();
        let al_reves = juntar(b, s, m, false, &mut Cuenta::default()).unwrap();
        assert_eq!(a, al_reves, "simetrica");
        a
    }

    #[test]
    fn se_junta_por_el_mensaje_citado_sin_duplicar_y_con_los_datos() {
        let foto = r#"{"m":"U2","n":"f.jpg","r":"guardados/2_f.jpg"}"#;
        let t = junta(
            Some(&fila(&[A_SECAS])),
            &fila(&[CON]),
            &fila(&[A_SECAS, foto]),
        );
        assert_eq!(citas(Some(&t)), ["U1", "U2"]);
        assert!(t.contains(CON), "{t}");
        assert_eq!(
            rutas_de(Some(&t)),
            ["guardados/1_a.pdf", "guardados/2_f.jpg"]
        );
    }

    #[test]
    fn la_0287_que_reescribe_a_secas_no_pierde_los_datos_y_quitar_quita() {
        let base = fila(&[CON]);
        // Alli se toco la fila y se dejo a secas; aqui nada.
        let t = junta(Some(&base), &base, &fila(&[A_SECAS]));
        assert!(t.contains(CON), "{t}");
        // Los dos a secas: lo sabe la base.
        let t = junta(Some(&base), &fila(&[A_SECAS]), &fila(&[A_SECAS]));
        assert!(t.contains(CON), "{t}");
        let t = junta(
            Some(&base),
            &fila(&[r#"{"m":"U2"}"#]),
            &fila(&[CON, r#"{"m":"U2"}"#]),
        );
        assert_eq!(citas(Some(&t)), ["U2"]);
    }

    #[test]
    fn con_datos_no_toca_lo_que_no_hace_falta() {
        let a = fila(&[A_SECAS]);
        assert!(con_datos(&a, &[&fila(&[CON])]).contains(CON));
        assert_eq!(con_datos(&a, &[&fila(&[r#"{"m":"U9","n":"z"}"#])]), a);
        assert_eq!(con_datos("una nota", &[&fila(&[CON])]), "una nota");
        let c = fila(&[CON]);
        assert_eq!(con_datos(&c, &[&a]), c);
    }

    #[test]
    fn una_ruta_que_se_escapa_no_cuenta() {
        for r in [
            "../sincro/identidad.json",
            "guardados/../x",
            "/data/x",
            "pins/a",
        ] {
            assert!(!ruta_valida(r), "{r}");
            let f = fila(&[&format!(r#"{{"m":"M","n":"x","r":"{r}"}}"#)]);
            assert!(rutas_de(Some(&f)).is_empty());
        }
    }

    /// Cada referencia de `t` con su propiedad, ordenadas: el orden de
    /// ARCHIVOS puede depender de quien es «mio»; lo que lleva cada una, no.
    fn referencias(t: &str) -> Vec<(String, Objeto)> {
        let l = std::cell::RefCell::new(Vec::new());
        con_referencias(t, |p, o| {
            l.borrow_mut().push((p.to_string(), o.clone()));
            None
        });
        let mut l = l.into_inner();
        l.sort_by_key(|(p, o)| format!("{p}{o:?}"));
        l
    }

    /// `la referencia con datos no se cambia por la pelada, al azar y en
    /// cualquier orden` (NadaEnlazadoSeDestruyeTest).
    #[test]
    fn la_referencia_con_datos_no_se_cambia_por_la_pelada_al_azar() {
        let mut azar = pindesk_bases::repositorio::Azar::new(20_261_222);
        let mut doc = || {
            let mut t = r#"{"base":"BASE000000","doc":"fila","formato":1,"k":"cab"}"#.to_string();
            for p in ["p1", "p2"] {
                let mut uids = vec!["AAAAAAAAAA", "BBBBBBBBBB", "CCCCCCCCCC", "DDDDDDDDDD"];
                let mut l = Vec::new();
                for _ in 0..azar.siguiente(5) {
                    let u = uids.remove(azar.siguiente(uids.len()));
                    let c = azar.siguiente(4);
                    let (r, b) = (azar.siguiente(3), 1 + azar.siguiente(3));
                    l.push(match c {
                        0 | 1 => format!(r#"{{"m":"{u}"}}"#),
                        2 => format!(r#"{{"m":"{u}","n":"{u}.pdf","r":"guardados/{r}_{u}.pdf"}}"#),
                        _ => format!(
                            r#"{{"b":{b},"m":"{u}","n":"{u}.pdf","r":"guardados/{r}_{u}.pdf"}}"#
                        ),
                    });
                }
                if !l.is_empty() {
                    t += &format!("\n{{\"id\":\"{p}\",\"k\":\"x\",\"v\":[{}]}}", l.join(","));
                }
            }
            (t, azar.siguiente(20))
        };
        for n in 0..4000 {
            let (b, x) = doc();
            let b = (x % 5 != 0).then_some(b);
            let mut lado = || match (doc(), &b) {
                ((_, x), Some(b)) if x % 4 == 0 => b.clone(),
                ((t, _), _) => t,
            };
            let (m, s) = (lado(), lado());
            let b = b.as_deref();
            let j = |b: Option<&str>, m: &str, s: &str, mio| {
                juntar(b, m, s, mio, &mut Cuenta::default()).unwrap()
            };
            let x = j(b, &m, &s, true);
            let y = j(b, &s, &m, false);
            assert_eq!(referencias(&x), referencias(&y), "conmutativa, caso {n}");
            assert_eq!(x, j(b, &x, &x, true), "idempotente, caso {n}");
            let otra = j(Some(&x), &x, &y, true);
            assert_eq!(referencias(&x), referencias(&otra), "estable, caso {n}");
            let saben: HashSet<(String, String)> = [b.unwrap_or_default(), &m, &s]
                .into_iter()
                .flat_map(referencias)
                .filter(|(_, o)| o.len() > 1)
                .map(|(p, o)| (p, format!("{:?}", o.get("m"))))
                .collect();
            for (p, o) in referencias(&x) {
                let k = (p, format!("{:?}", o.get("m")));
                assert_eq!(saben.contains(&k), o.len() > 1, "caso {n}: {k:?}\n{x}");
            }
        }
    }
}
