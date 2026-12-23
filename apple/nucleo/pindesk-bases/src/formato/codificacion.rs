//! **Como se escribe cada pieza del modelo en JSON** (§4.3,
//! `CodificacionJson.kt`). Reglas generales:
//! - los enumerados van en minusculas; los tamanos, `"p" | "m" | "g"`;
//! - **lo que vale lo de por defecto no se escribe** (listas vacias,
//!   `false`, `0`, decimales 0…);
//! - los numeros, como decimal canonico;
//! - los conjuntos van ordenados (por UTF-16).

use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::json::{Json, Objeto, comparar_utf16};
use crate::modelo::*;

/// Lo que no casa con lo esperado: el registro entero se conserva crudo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ilegible(pub &'static str);

pub type R<T> = Result<T, Ilegible>;

// ───────────── Ayudas para construir ─────────────

/// Un objeto con los pares que no son nulos.
pub fn obj(pares: Vec<(&str, Option<Json>)>) -> Objeto {
    pares
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
        .collect()
}

pub fn s(v: Option<&str>) -> Option<Json> {
    v.map(Json::texto)
}

pub fn st(v: &str) -> Option<Json> {
    Some(Json::texto(v))
}

/// Un logico que solo se escribe si no es el de por defecto.
pub fn b(v: bool, por_defecto: bool) -> Option<Json> {
    (v != por_defecto).then_some(Json::Logico(v))
}

pub fn n(v: Option<i32>, por_defecto: Option<i32>) -> Option<Json> {
    match v {
        Some(x) if Some(x) != por_defecto => Some(Json::entero(i64::from(x))),
        _ => None,
    }
}

pub fn nl(v: Option<i64>) -> Option<Json> {
    v.map(Json::entero)
}

pub fn num(v: &Decimal) -> Json {
    Json::Numero(v.canonico().texto_plano())
}

pub fn lista(l: Vec<Json>) -> Option<Json> {
    (!l.is_empty()).then_some(Json::Lista(l))
}

pub fn nombre<E: Enumerado>(e: E) -> Json {
    Json::texto(e.nombre_en_disco())
}

fn o(o: Objeto) -> Option<Json> {
    Some(Json::Objeto(o))
}

/// Cadenas ordenadas como `sorted()` de Kotlin.
pub fn ordenadas<'a>(it: impl IntoIterator<Item = &'a String>) -> Vec<Json> {
    let mut v: Vec<&String> = it.into_iter().collect();
    v.sort_by(|a, b| comparar_utf16(a, b));
    v.into_iter().map(|x| Json::texto(x.as_str())).collect()
}

// ───────────── Ayudas para leer ─────────────

pub fn enum_de<E: Enumerado>(e: Option<&Json>) -> R<E> {
    match e {
        Some(Json::Texto(t)) => E::de_nombre_en_disco(t).ok_or(Ilegible("enumerado")),
        _ => Err(Ilegible("enumerado")),
    }
}

pub fn texto(o: &Objeto, k: &'static str) -> R<String> {
    match o.get(k) {
        Some(Json::Texto(t)) => Ok(t.clone()),
        _ => Err(Ilegible(k)),
    }
}

pub fn texto_o_nulo(o: &Objeto, k: &'static str) -> R<Option<String>> {
    match o.get(k) {
        None | Some(Json::Nulo) => Ok(None),
        Some(Json::Texto(t)) => Ok(Some(t.clone())),
        _ => Err(Ilegible(k)),
    }
}

pub fn logico(o: &Objeto, k: &'static str, por_defecto: bool) -> R<bool> {
    match o.get(k) {
        None => Ok(por_defecto),
        Some(Json::Logico(v)) => Ok(*v),
        _ => Err(Ilegible(k)),
    }
}

pub fn entero(o: &Objeto, k: &'static str) -> R<Option<i32>> {
    match o.get(k) {
        None => Ok(None),
        Some(Json::Numero(t)) => t.parse::<i32>().map(Some).map_err(|_| Ilegible(k)),
        _ => Err(Ilegible(k)),
    }
}

pub fn largo(o: &Objeto, k: &'static str) -> R<Option<i64>> {
    match o.get(k) {
        None => Ok(None),
        Some(Json::Numero(t)) => t.parse::<i64>().map(Some).map_err(|_| Ilegible(k)),
        _ => Err(Ilegible(k)),
    }
}

pub fn objeto<'a>(o: &'a Objeto, k: &'static str) -> R<Option<&'a Objeto>> {
    match o.get(k) {
        None => Ok(None),
        Some(Json::Objeto(x)) => Ok(Some(x)),
        _ => Err(Ilegible(k)),
    }
}

pub fn arreglo<'a>(o: &'a Objeto, k: &'static str) -> R<Option<&'a Vec<Json>>> {
    match o.get(k) {
        None => Ok(None),
        Some(Json::Lista(x)) => Ok(Some(x)),
        _ => Err(Ilegible(k)),
    }
}

pub fn orden(o: &Objeto) -> R<Orden> {
    texto(o, "o").map(Orden)
}

pub fn cadena(e: &Json) -> R<String> {
    match e {
        Json::Texto(t) => Ok(t.clone()),
        _ => Err(Ilegible("cadena")),
    }
}

pub fn objeto_de(e: &Json) -> R<&Objeto> {
    match e {
        Json::Objeto(o) => Ok(o),
        _ => Err(Ilegible("objeto")),
    }
}

pub fn numero_de(e: Option<&Json>) -> R<Decimal> {
    match e {
        Some(Json::Numero(t)) => Decimal::leer(t).ok_or(Ilegible("numero")),
        _ => Err(Ilegible("numero")),
    }
}

fn lista_de<'a>(e: &'a Json, que: &'static str) -> R<&'a Vec<Json>> {
    match e {
        Json::Lista(l) => Ok(l),
        _ => Err(Ilegible(que)),
    }
}

// ───────────── Fechas ─────────────

pub fn fecha(i: &Instante) -> String {
    match i.hora {
        None => i.fecha.to_string(),
        Some(h) => {
            let mut s = format!("{}T{:02}:{:02}", i.fecha, h.hora, h.minuto);
            if h.segundo != 0 {
                s.push_str(&format!(":{:02}", h.segundo));
            }
            s
        }
    }
}

pub fn instante(t: &str, zona: Option<&str>) -> R<Instante> {
    match t.split_once('T') {
        Some((d, h)) => Ok(Instante {
            fecha: Dia::leer(d).ok_or(Ilegible("fecha"))?,
            hora: Some(Hora::leer(h).ok_or(Ilegible("fecha"))?),
            zona: zona.map(str::to_string),
        }),
        None => Ok(Instante::dia(Dia::leer(t).ok_or(Ilegible("fecha"))?)),
    }
}

/// `{"i":"2026-12-08"}` · `{"i":"2026-12-08T10:00","z":"Europe/Madrid"}` · con rango, `"f"`.
pub fn valor_fecha(inicio: &Instante, fin: Option<&Instante>) -> Objeto {
    obj(vec![
        ("i", st(&fecha(inicio))),
        ("f", fin.map(|f| Json::texto(fecha(f)))),
        (
            "z",
            s(inicio
                .zona
                .as_deref()
                .or_else(|| fin.and_then(|f| f.zona.as_deref()))),
        ),
    ])
}

pub fn valor_fecha_de(o: &Objeto) -> R<Valor> {
    let z = texto_o_nulo(o, "z")?;
    let i = instante(&texto(o, "i")?, z.as_deref())?;
    let f = match texto_o_nulo(o, "f")? {
        Some(t) => Some(instante(&t, z.as_deref())?),
        None => None,
    };
    let sin_zona = |x: Instante| {
        if x.hora.is_none() {
            Instante { zona: None, ..x }
        } else {
            x
        }
    };
    Ok(Valor::Fecha {
        inicio: sin_zona(i),
        fin: f.map(sin_zona),
    })
}

// ───────────── Valores segun su propiedad (registro `x`, §3) ─────────────

fn personas(l: &[RefPersona]) -> Json {
    let mut v: Vec<&RefPersona> = l.iter().collect();
    v.sort_by(|a, b| comparar_utf16(&a.id, &b.id));
    Json::Lista(
        v.into_iter()
            .map(|p| Json::Objeto(obj(vec![("id", st(&p.id)), ("n", st(&p.nombre))])))
            .collect(),
    )
}

fn archivos(l: &[RefArchivo]) -> Json {
    Json::Lista(l.iter().map(|r| Json::Objeto(ref_archivo(r))).collect())
}

/// **Una referencia a un archivo** (Mesa v3, decision 4): `{"m":uid}` como en
/// la 0.287.0 y, si se enlazo con sus datos, ademas `n` nombre, `t` tipo, `b`
/// bytes, `h` SHA-256, `c` chat, `cn` nombre del chat, `th` miniatura, `r`
/// ruta y `w` ms del mensaje. Un lector de antes solo mira `m`.
pub fn ref_archivo(r: &RefArchivo) -> Objeto {
    match r {
        RefArchivo::Enlace(u) => obj(vec![("u", st(u))]),
        RefArchivo::Mensaje(m, None) => obj(vec![("m", st(m))]),
        RefArchivo::Mensaje(m, Some(d)) => obj(vec![
            ("b", nl(Some(d.bytes).filter(|b| *b > 0))),
            ("c", s(d.chat.as_deref())),
            ("cn", s(d.nombre_del_chat.as_deref())),
            ("h", s(d.sha.as_deref())),
            ("m", st(m)),
            ("n", st(&d.nombre)),
            ("r", s(d.ruta.as_deref())),
            ("t", s(d.tipo.as_deref())),
            ("th", s(d.miniatura.as_deref())),
            ("w", nl(d.cuando)),
        ]),
    }
}

/// Lee una referencia. Un campo de los datos mal escrito se pasa por alto.
pub fn ref_archivo_de(o: &Objeto) -> R<RefArchivo> {
    let Some(m) = texto_o_nulo(o, "m")? else {
        return Ok(RefArchivo::Enlace(texto(o, "u")?));
    };
    let txt = |k| texto_o_nulo(o, k).ok().flatten();
    let lar = |k| largo(o, k).ok().flatten();
    let Some(nombre) = txt("n") else {
        return Ok(RefArchivo::mensaje(m));
    };
    Ok(RefArchivo::con_datos(
        m,
        DatosDeArchivo {
            nombre,
            tipo: txt("t"),
            bytes: lar("b").unwrap_or(0),
            sha: txt("h"),
            chat: txt("c"),
            nombre_del_chat: txt("cn"),
            miniatura: txt("th"),
            ruta: txt("r"),
            cuando: lar("w"),
        },
    ))
}

/// El mismo archivo dos veces (dos aparatos que enlazaron a la vez y uno sin
/// sus datos): uno, el que mas sabe.
fn sin_repetir(l: Vec<RefArchivo>) -> Vec<RefArchivo> {
    let mut v: Vec<RefArchivo> = Vec::with_capacity(l.len());
    for r in l {
        match v.iter_mut().find(|x| x.mismo_archivo(&r)) {
            Some(x) if r.campos() > x.campos() => *x = r,
            Some(_) => {}
            None => v.push(r),
        }
    }
    v
}

/// Un valor como lo escribe un registro `x`.
pub fn valor(v: &Valor) -> Json {
    match v {
        Valor::Texto(t) => Json::texto(t.as_str()),
        Valor::Numero(n) => num(n),
        Valor::Opcion(id) => Json::texto(id.as_str()),
        Valor::Opciones(ids) => Json::Lista(ids.iter().map(|i| Json::texto(i.as_str())).collect()),
        Valor::Fecha { inicio, fin } => Json::Objeto(valor_fecha(inicio, fin.as_ref())),
        Valor::Personas(l) => personas(l),
        Valor::Casilla(b) => Json::Logico(*b),
        Valor::Archivos(l) => archivos(l),
        Valor::Relacion(f) => Json::Lista(f.iter().map(|i| Json::texto(i.as_str())).collect()),
        Valor::Ident(n) => Json::Objeto(obj(vec![("n", Some(Json::entero(*n)))])),
    }
}

/// Lee `v` segun el tipo de la propiedad.
pub fn valor_de(tipo: TipoProp, e: &Json) -> R<Valor> {
    Ok(match tipo {
        TipoProp::Titulo
        | TipoProp::Texto
        | TipoProp::Url
        | TipoProp::Correo
        | TipoProp::Telefono
        | TipoProp::Lugar => Valor::Texto(cadena(e)?),
        TipoProp::Numero => Valor::Numero(numero_de(Some(e))?),
        TipoProp::Seleccion | TipoProp::Estado => Valor::Opcion(IdOpcion(cadena(e)?)),
        TipoProp::Multi => Valor::Opciones(
            lista_de(e, "multi")?
                .iter()
                .map(|x| cadena(x).map(IdOpcion))
                .collect::<R<_>>()?,
        ),
        TipoProp::Fecha => valor_fecha_de(objeto_de(e)?)?,
        TipoProp::Persona => Valor::Personas(
            lista_de(e, "persona")?
                .iter()
                .map(|x| {
                    let o = objeto_de(x)?;
                    Ok(RefPersona {
                        id: texto(o, "id")?,
                        nombre: texto(o, "n")?,
                    })
                })
                .collect::<R<_>>()?,
        ),
        TipoProp::Casilla => match e {
            Json::Logico(b) => Valor::Casilla(*b),
            _ => return Err(Ilegible("casilla")),
        },
        TipoProp::Archivos => Valor::Archivos(sin_repetir(
            lista_de(e, "archivos")?
                .iter()
                .map(|x| ref_archivo_de(objeto_de(x)?))
                .collect::<R<_>>()?,
        )),
        TipoProp::Relacion => Valor::Relacion(
            lista_de(e, "relacion")?
                .iter()
                .map(|x| cadena(x).map(IdFila))
                .collect::<R<_>>()?,
        ),
        TipoProp::Id => Valor::Ident(largo(objeto_de(e)?, "n")?.ok_or(Ilegible("id"))?),
        _ => return Err(Ilegible("tipo calculado con valor guardado")),
    })
}

/// ¿El valor es de la clase que corresponde a la propiedad?
pub fn casa(tipo: TipoProp, v: &Valor) -> bool {
    match tipo {
        TipoProp::Titulo
        | TipoProp::Texto
        | TipoProp::Url
        | TipoProp::Correo
        | TipoProp::Telefono
        | TipoProp::Lugar => {
            matches!(v, Valor::Texto(_))
        }
        TipoProp::Numero => matches!(v, Valor::Numero(_)),
        TipoProp::Seleccion | TipoProp::Estado => matches!(v, Valor::Opcion(_)),
        TipoProp::Multi => matches!(v, Valor::Opciones(_)),
        TipoProp::Fecha => matches!(v, Valor::Fecha { .. }),
        TipoProp::Persona => matches!(v, Valor::Personas(_)),
        TipoProp::Casilla => matches!(v, Valor::Casilla(_)),
        TipoProp::Archivos => matches!(v, Valor::Archivos(_)),
        TipoProp::Relacion => matches!(v, Valor::Relacion(_)),
        TipoProp::Id => matches!(v, Valor::Ident(_)),
        _ => false,
    }
}

// ───────────── Valores sin esquema: `{"<clase>": …}` ─────────────

pub fn etiquetado(v: &Valor) -> Objeto {
    let (k, x) = match v {
        Valor::Texto(t) => ("texto", Json::texto(t.as_str())),
        Valor::Numero(n) => ("num", num(n)),
        Valor::Opcion(id) => ("op", Json::texto(id.as_str())),
        Valor::Opciones(_) => ("ops", valor(v)),
        Valor::Fecha { inicio, fin } => ("fecha", Json::Objeto(valor_fecha(inicio, fin.as_ref()))),
        Valor::Personas(_) => ("per", valor(v)),
        Valor::Casilla(b) => ("si", Json::Logico(*b)),
        Valor::Archivos(_) => ("arch", valor(v)),
        Valor::Relacion(_) => ("rel", valor(v)),
        Valor::Ident(n) => ("n", Json::entero(*n)),
    };
    obj(vec![(k, Some(x))])
}

pub fn etiquetado_de(e: &Json) -> R<Valor> {
    let o = objeto_de(e)?;
    if o.len() != 1 {
        return Err(Ilegible("valor etiquetado"));
    }
    let (k, v) = o.iter().next().ok_or(Ilegible("valor etiquetado"))?;
    Ok(match k.as_str() {
        "texto" => Valor::Texto(cadena(v)?),
        "num" => Valor::Numero(numero_de(Some(v))?),
        "op" => Valor::Opcion(IdOpcion(cadena(v)?)),
        "ops" => valor_de(TipoProp::Multi, v)?,
        "fecha" => valor_fecha_de(objeto_de(v)?)?,
        "per" => valor_de(TipoProp::Persona, v)?,
        "si" => valor_de(TipoProp::Casilla, v)?,
        "arch" => valor_de(TipoProp::Archivos, v)?,
        "rel" => valor_de(TipoProp::Relacion, v)?,
        "n" => Valor::Ident(
            v.contenido()
                .and_then(|c| c.parse::<i64>().ok())
                .ok_or(Ilegible("n"))?,
        ),
        _ => return Err(Ilegible("valor")),
    })
}

// ───────────── Filtros ─────────────

pub fn ruta(r: &RutaProp) -> Objeto {
    obj(vec![
        ("p", st(r.prop.as_str())),
        ("a", s(r.atraves.as_ref().map(|a| a.as_str()))),
    ])
}

pub fn ruta_de(e: &Json) -> R<RutaProp> {
    let o = objeto_de(e)?;
    Ok(RutaProp {
        prop: IdProp(texto(o, "p")?),
        atraves: texto_o_nulo(o, "a")?.map(IdProp),
    })
}

/// Grupo `{"g":"y"|"o","c":[…]}`; condicion `{"p","a"?,"op","v"?}`.
pub fn filtro(f: &Filtro) -> Objeto {
    match f {
        Filtro::Grupo { todas, hijos } => obj(vec![
            ("g", st(if *todas { "y" } else { "o" })),
            (
                "c",
                Some(Json::Lista(
                    hijos.iter().map(|h| Json::Objeto(filtro(h))).collect(),
                )),
            ),
        ]),
        Filtro::Condicion { ruta, op, valor } => obj(vec![
            ("p", st(ruta.prop.as_str())),
            ("a", s(ruta.atraves.as_ref().map(|a| a.as_str()))),
            ("op", Some(nombre(*op))),
            ("v", valor.as_ref().map(|v| Json::Objeto(operando(v)))),
        ]),
    }
}

pub fn filtro_de(e: &Json) -> R<Filtro> {
    let o = objeto_de(e)?;
    match texto_o_nulo(o, "g")? {
        Some(g) => {
            if g != "y" && g != "o" {
                return Err(Ilegible("grupo"));
            }
            let hijos = match arreglo(o, "c")? {
                Some(c) => c.iter().map(filtro_de).collect::<R<_>>()?,
                None => Vec::new(),
            };
            Ok(Filtro::Grupo {
                todas: g == "y",
                hijos,
            })
        }
        None => Ok(Filtro::Condicion {
            ruta: RutaProp {
                prop: IdProp(texto(o, "p")?),
                atraves: texto_o_nulo(o, "a")?.map(IdProp),
            },
            op: enum_de(o.get("op"))?,
            valor: match o.get("v") {
                Some(v) => Some(operando_de(v)?),
                None => None,
            },
        }),
    }
}

pub fn grupo_de(e: &Json) -> R<Filtro> {
    match filtro_de(e)? {
        g @ Filtro::Grupo { .. } => Ok(g),
        _ => Err(Ilegible("el filtro de una vista es un grupo")),
    }
}

pub fn operando(op: &Operando) -> Objeto {
    match op {
        Operando::Lit(v) => obj(vec![("lit", o(etiquetado(v)))]),
        Operando::Lista(l) => obj(vec![(
            "lista",
            Some(Json::Lista(
                l.iter().map(|v| Json::Objeto(etiquetado(v))).collect(),
            )),
        )]),
        Operando::Rango(a, z) => obj(vec![
            ("desde", o(etiquetado(a))),
            ("hasta", o(etiquetado(z))),
        ]),
        Operando::FechaRel(r, k) => obj(vec![
            ("relativa", Some(nombre(*r))),
            ("n", n(Some(*k), Some(0))),
        ]),
        Operando::EstaFila => obj(vec![("estaFila", Some(Json::Logico(true)))]),
        Operando::Grupo(g) => obj(vec![("grupo", Some(nombre(*g)))]),
        Operando::Texto(t) => obj(vec![("txt", st(t))]),
    }
}

pub fn operando_de(e: &Json) -> R<Operando> {
    let o = objeto_de(e)?;
    if let Some(v) = o.get("lit") {
        return Ok(Operando::Lit(etiquetado_de(v)?));
    }
    if o.contains_key("lista") {
        let l = arreglo(o, "lista")?.ok_or(Ilegible("lista"))?;
        return Ok(Operando::Lista(
            l.iter().map(etiquetado_de).collect::<R<_>>()?,
        ));
    }
    if let Some(d) = o.get("desde") {
        let desde = etiquetado_de(d)?;
        let hasta = etiquetado_de(o.get("hasta").ok_or(Ilegible("hasta"))?)?;
        return Ok(Operando::Rango(desde, hasta));
    }
    if o.contains_key("relativa") {
        return Ok(Operando::FechaRel(
            enum_de(o.get("relativa"))?,
            entero(o, "n")?.unwrap_or(0),
        ));
    }
    if o.contains_key("estaFila") {
        return Ok(Operando::EstaFila);
    }
    if o.contains_key("grupo") {
        return Ok(Operando::Grupo(enum_de(o.get("grupo"))?));
    }
    if o.contains_key("txt") {
        return Ok(Operando::Texto(texto(o, "txt")?));
    }
    Err(Ilegible("operando"))
}

// ───────────── Vistas ─────────────

pub fn criterio(c: &CriterioOrden) -> Objeto {
    obj(vec![
        ("p", st(c.ruta.prop.as_str())),
        ("a", s(c.ruta.atraves.as_ref().map(|a| a.as_str()))),
        ("desc", b(!c.asc, false)),
    ])
}

pub fn criterio_de(e: &Json) -> R<CriterioOrden> {
    let o = objeto_de(e)?;
    Ok(CriterioOrden {
        ruta: ruta_de(e)?,
        asc: !logico(o, "desc", false)?,
    })
}

pub fn agrupacion(a: &Agrupacion) -> Objeto {
    obj(vec![
        ("p", st(a.ruta.prop.as_str())),
        ("a", s(a.ruta.atraves.as_ref().map(|x| x.as_str()))),
        ("por", (a.por != PorGrupo::Valor).then(|| nombre(a.por))),
        ("paso", a.paso.as_ref().map(num)),
        (
            "manual",
            lista(
                a.orden_manual
                    .iter()
                    .map(|x| Json::texto(x.as_str()))
                    .collect(),
            ),
        ),
        ("plegados", lista(ordenadas(&a.plegados))),
        ("ocultarVacios", b(a.ocultar_vacios, false)),
    ])
}

pub fn agrupacion_de(e: &Json) -> R<Agrupacion> {
    let o = objeto_de(e)?;
    Ok(Agrupacion {
        ruta: ruta_de(e)?,
        por: match o.get("por") {
            Some(p) => enum_de(Some(p))?,
            None => PorGrupo::Valor,
        },
        paso: match o.get("paso") {
            Some(p) => Some(numero_de(Some(p))?),
            None => None,
        },
        orden_manual: match arreglo(o, "manual")? {
            Some(l) => l.iter().map(cadena).collect::<R<_>>()?,
            None => Vec::new(),
        },
        plegados: match arreglo(o, "plegados")? {
            Some(l) => l.iter().map(cadena).collect::<R<_>>()?,
            None => Default::default(),
        },
        ocultar_vacios: logico(o, "ocultarVacios", false)?,
    })
}

pub fn columna(c: &ColumnaVisible) -> Objeto {
    obj(vec![
        ("p", st(c.prop.as_str())),
        ("ancho", n(c.ancho, None)),
        ("ajustar", b(c.ajustar, false)),
    ])
}

pub fn columna_de(e: &Json) -> R<ColumnaVisible> {
    let o = objeto_de(e)?;
    Ok(ColumnaVisible {
        prop: IdProp(texto(o, "p")?),
        ancho: entero(o, "ancho")?,
        ajustar: logico(o, "ajustar", false)?,
    })
}

pub fn opciones(op: &OpcionesVista) -> Option<Objeto> {
    let r = match op {
        OpcionesVista::Tabla {
            fijas,
            ajustar_texto,
            altura_fila,
        } => obj(vec![
            ("fijas", n(Some(*fijas), Some(1))),
            ("ajustar", b(*ajustar_texto, false)),
            ("alto", n(Some(*altura_fila), Some(52))),
        ]),
        OpcionesVista::Tablero {
            columnas_por,
            carriles,
            portada,
            tamano,
        } => obj(vec![
            ("columnas", o(ruta(columnas_por))),
            ("carriles", carriles.as_ref().map(|r| Json::Objeto(ruta(r)))),
            ("portada", portada.as_ref().map(|r| Json::Objeto(ruta(r)))),
            ("tamano", Some(nombre(*tamano))),
        ]),
        OpcionesVista::Lista { mostrar } => obj(vec![("mostrar", n(Some(*mostrar), Some(3)))]),
        OpcionesVista::Galeria {
            portada,
            tamano,
            ajuste,
        } => obj(vec![
            (
                "portada",
                Some(match portada {
                    Portada::Ninguna => Json::texto("ninguna"),
                    Portada::PrimeraImagen => Json::texto("imagen"),
                    Portada::Prop(p) => Json::Objeto(obj(vec![("p", st(p.as_str()))])),
                }),
            ),
            ("tamano", Some(nombre(*tamano))),
            ("ajuste", Some(nombre(*ajuste))),
        ]),
        OpcionesVista::Calendario { fecha, modo } => obj(vec![
            ("fecha", st(fecha.as_str())),
            ("modo", (*modo != ModoCal::Mes).then(|| nombre(*modo))),
        ]),
        OpcionesVista::Cronograma {
            inicio,
            fin,
            escala,
            dependencias,
        } => obj(vec![
            ("inicio", st(inicio.as_str())),
            ("fin", s(fin.as_ref().map(|x| x.as_str()))),
            ("escala", Some(nombre(*escala))),
            ("dep", s(dependencias.as_ref().map(|x| x.as_str()))),
        ]),
        OpcionesVista::Grafico {
            forma,
            eje,
            valor,
            de,
        } => obj(vec![
            ("forma", Some(nombre(*forma))),
            ("eje", o(ruta(eje))),
            ("valor", Some(nombre(*valor))),
            ("de", s(de.as_ref().map(|x| x.as_str()))),
        ]),
    };
    (!r.is_empty()).then_some(r)
}

pub fn opciones_de(tipo: TipoVista, e: Option<&Objeto>) -> R<OpcionesVista> {
    let vacio = Objeto::new();
    let o = e.unwrap_or(&vacio);
    let tam = || -> R<Tamano> {
        match o.get("tamano") {
            Some(t) => enum_de(Some(t)),
            None => Ok(Tamano::M),
        }
    };
    let ruta_o_nula = |k: &'static str| -> R<Option<RutaProp>> {
        match o.get(k) {
            Some(r) => Ok(Some(ruta_de(r)?)),
            None => Ok(None),
        }
    };
    Ok(match tipo {
        TipoVista::Tabla => OpcionesVista::Tabla {
            fijas: entero(o, "fijas")?.unwrap_or(1),
            ajustar_texto: logico(o, "ajustar", false)?,
            altura_fila: entero(o, "alto")?.unwrap_or(52),
        },
        TipoVista::Tablero => OpcionesVista::Tablero {
            columnas_por: ruta_de(o.get("columnas").ok_or(Ilegible("columnas"))?)?,
            carriles: ruta_o_nula("carriles")?,
            portada: ruta_o_nula("portada")?,
            tamano: tam()?,
        },
        TipoVista::Lista => OpcionesVista::Lista {
            mostrar: entero(o, "mostrar")?.unwrap_or(3),
        },
        TipoVista::Galeria => OpcionesVista::Galeria {
            portada: match o.get("portada") {
                None => Portada::Ninguna,
                Some(Json::Objeto(p)) => Portada::Prop(IdProp(texto(p, "p")?)),
                Some(p) => match cadena(p)?.as_str() {
                    "ninguna" => Portada::Ninguna,
                    "imagen" => Portada::PrimeraImagen,
                    _ => return Err(Ilegible("portada")),
                },
            },
            tamano: tam()?,
            ajuste: match o.get("ajuste") {
                Some(a) => enum_de(Some(a))?,
                None => Ajuste::Recortar,
            },
        },
        TipoVista::Calendario => OpcionesVista::Calendario {
            fecha: IdProp(texto(o, "fecha")?),
            modo: match o.get("modo") {
                Some(m) => enum_de(Some(m))?,
                None => ModoCal::Mes,
            },
        },
        TipoVista::Cronograma => OpcionesVista::Cronograma {
            inicio: IdProp(texto(o, "inicio")?),
            fin: texto_o_nulo(o, "fin")?.map(IdProp),
            escala: match o.get("escala") {
                Some(x) => enum_de(Some(x))?,
                None => Escala::Mes,
            },
            dependencias: texto_o_nulo(o, "dep")?.map(IdProp),
        },
        TipoVista::Grafico => OpcionesVista::Grafico {
            forma: match o.get("forma") {
                Some(x) => enum_de(Some(x))?,
                None => FormaGrafico::Barras,
            },
            eje: ruta_de(o.get("eje").ok_or(Ilegible("eje"))?)?,
            valor: match o.get("valor") {
                Some(x) => enum_de(Some(x))?,
                None => FuncionCalculo::Contar,
            },
            de: texto_o_nulo(o, "de")?.map(IdProp),
        },
    })
}

/// Una vista sin `k` (el registro `v` la completa). El orden manual va
/// aparte, en registros `vm`.
pub fn vista(v: &Vista) -> Objeto {
    let calc: Objeto = v
        .calculos
        .iter()
        .filter(|(_, f)| **f != FuncionCalculo::Ninguno)
        .map(|(k, f)| (k.0.clone(), nombre(*f)))
        .collect();
    obj(vec![
        ("id", st(v.id.as_str())),
        ("nombre", st(&v.nombre)),
        ("tipo", Some(nombre(v.tipo))),
        ("o", st(v.orden.as_str())),
        ("filtro", v.filtro.as_ref().map(|f| Json::Objeto(filtro(f)))),
        (
            "ordenes",
            lista(
                v.ordenes
                    .iter()
                    .map(|c| Json::Objeto(criterio(c)))
                    .collect(),
            ),
        ),
        (
            "agrupar",
            v.agrupar.as_ref().map(|a| Json::Objeto(agrupacion(a))),
        ),
        (
            "sub",
            v.subagrupar.as_ref().map(|a| Json::Objeto(agrupacion(a))),
        ),
        (
            "visibles",
            lista(
                v.visibles
                    .iter()
                    .map(|c| Json::Objeto(columna(c)))
                    .collect(),
            ),
        ),
        ("calc", (!calc.is_empty()).then_some(Json::Objeto(calc))),
        ("opc", opciones(&v.opciones).map(Json::Objeto)),
        ("plantilla", s(v.plantilla_por_defecto.as_deref())),
        ("borrada", nl(v.borrada)),
    ])
}

pub fn vista_de(o: &Objeto) -> R<Vista> {
    let tipo: TipoVista = enum_de(o.get("tipo"))?;
    Ok(Vista {
        id: IdVista(texto(o, "id")?),
        nombre: texto(o, "nombre")?,
        tipo,
        orden: orden(o)?,
        filtro: match o.get("filtro") {
            Some(f) => Some(grupo_de(f)?),
            None => None,
        },
        ordenes: match arreglo(o, "ordenes")? {
            Some(l) => l.iter().map(criterio_de).collect::<R<_>>()?,
            None => Vec::new(),
        },
        agrupar: match o.get("agrupar") {
            Some(a) => Some(agrupacion_de(a)?),
            None => None,
        },
        subagrupar: match o.get("sub") {
            Some(a) => Some(agrupacion_de(a)?),
            None => None,
        },
        visibles: match arreglo(o, "visibles")? {
            Some(l) => l.iter().map(columna_de).collect::<R<_>>()?,
            None => Vec::new(),
        },
        calculos: match objeto(o, "calc")? {
            Some(c) => c
                .iter()
                .map(|(k, v)| Ok((IdProp(k.clone()), enum_de(Some(v))?)))
                .collect::<R<_>>()?,
            None => Default::default(),
        },
        opciones: opciones_de(tipo, objeto(o, "opc")?)?,
        plantilla_por_defecto: texto_o_nulo(o, "plantilla")?,
        manual: Default::default(),
        borrada: largo(o, "borrada")?,
        resto: None,
    })
}

// ───────────── Configuracion de propiedades (`cfg`, sin opciones) ─────────────

pub fn config(tipo: TipoProp, c: &ConfigProp) -> Option<Objeto> {
    let r = match c {
        // Un aparato que no conoce LUGAR lo ve como TEXTO (ver
        // [`tipo_en_disco`]): de una sola linea.
        ConfigProp::Ninguna if tipo == TipoProp::Lugar => {
            obj(vec![("multilinea", Some(Json::Logico(false)))])
        }
        ConfigProp::Ninguna => return None,
        ConfigProp::Texto { multilinea } => obj(vec![("multilinea", b(*multilinea, true))]),
        ConfigProp::Numero {
            formato,
            decimales,
            miles,
            unidad,
            moneda,
        } => obj(vec![
            ("formato", Some(nombre(*formato))),
            ("decimales", n(Some(*decimales), Some(0))),
            ("miles", b(*miles, true)),
            ("unidad", s(unidad.as_deref())),
            ("moneda", s(moneda.as_deref())),
        ]),
        ConfigProp::Opciones(op) => obj(vec![("ordenGrupos", b(op.orden_grupos, false))]),
        ConfigProp::Fecha {
            con_hora,
            rango,
            formato,
        } => obj(vec![
            ("hora", b(*con_hora, false)),
            ("rango", b(*rango, false)),
            (
                "formato",
                (*formato != FormatoFecha::Corta).then(|| nombre(*formato)),
            ),
        ]),
        ConfigProp::Persona { varias } => obj(vec![("varias", b(*varias, false))]),
        ConfigProp::Archivos { tipos, varios } => obj(vec![
            ("tipos", lista(ordenadas(tipos))),
            ("varios", b(*varios, true)),
        ]),
        ConfigProp::Relacion {
            destino,
            varias,
            duenia,
            inversa,
            limite_misma_base,
        } => obj(vec![
            ("destino", st(destino.as_str())),
            ("varias", b(*varias, false)),
            ("duenia", b(*duenia, false)),
            ("inversa", s(inversa.as_ref().map(|x| x.as_str()))),
            ("limiteMismaBase", b(*limite_misma_base, false)),
        ]),
        ConfigProp::Resumen {
            relacion,
            propiedad,
            funcion,
            filtro: f,
        } => obj(vec![
            ("relacion", st(relacion.as_str())),
            ("propiedad", s(propiedad.as_ref().map(|x| x.as_str()))),
            ("funcion", Some(nombre(*funcion))),
            ("filtro", f.as_ref().map(|x| Json::Objeto(filtro(x)))),
        ]),
        ConfigProp::Formula { fuente } => obj(vec![("fuente", st(fuente))]),
        ConfigProp::Id { prefijo, digitos } => obj(vec![
            (
                "prefijo",
                (!prefijo.is_empty()).then(|| Json::texto(prefijo.as_str())),
            ),
            ("digitos", n(Some(*digitos), Some(3))),
        ]),
        ConfigProp::Boton {
            texto,
            acciones,
            confirmar,
        } => obj(vec![
            ("multilinea", Some(Json::Logico(false))),
            (
                "boton",
                o(obj(vec![
                    (
                        "texto",
                        (!texto.is_empty()).then(|| Json::texto(texto.as_str())),
                    ),
                    ("confirmar", b(*confirmar, false)),
                    (
                        "hacer",
                        lista(
                            acciones
                                .iter()
                                .map(|a| Json::Objeto(accion_de_boton(a)))
                                .collect(),
                        ),
                    ),
                ])),
            ),
        ]),
    };
    (!r.is_empty()).then_some(r)
}

/// La configuracion de un tipo; las opciones llegan despues (registros `op`).
pub fn config_de(tipo: TipoProp, e: Option<&Objeto>) -> R<ConfigProp> {
    let vacio = Objeto::new();
    let o = e.unwrap_or(&vacio);
    Ok(match tipo {
        TipoProp::Texto => ConfigProp::Texto {
            multilinea: logico(o, "multilinea", true)?,
        },
        TipoProp::Numero => ConfigProp::Numero {
            formato: match o.get("formato") {
                Some(f) => enum_de(Some(f))?,
                None => FormatoNumero::Decimal,
            },
            decimales: entero(o, "decimales")?.unwrap_or(0),
            miles: logico(o, "miles", true)?,
            unidad: texto_o_nulo(o, "unidad")?,
            moneda: texto_o_nulo(o, "moneda")?,
        },
        TipoProp::Seleccion | TipoProp::Multi | TipoProp::Estado => {
            ConfigProp::Opciones(Opciones {
                opciones: Vec::new(),
                orden_grupos: logico(o, "ordenGrupos", false)?,
            })
        }
        TipoProp::Fecha => ConfigProp::Fecha {
            con_hora: logico(o, "hora", false)?,
            rango: logico(o, "rango", false)?,
            formato: match o.get("formato") {
                Some(f) => enum_de(Some(f))?,
                None => FormatoFecha::Corta,
            },
        },
        TipoProp::Persona => ConfigProp::Persona {
            varias: logico(o, "varias", false)?,
        },
        TipoProp::Archivos => ConfigProp::Archivos {
            tipos: match arreglo(o, "tipos")? {
                Some(l) => l.iter().map(cadena).collect::<R<_>>()?,
                None => Default::default(),
            },
            varios: logico(o, "varios", true)?,
        },
        TipoProp::Relacion => ConfigProp::Relacion {
            destino: IdBase(texto(o, "destino")?),
            varias: logico(o, "varias", false)?,
            duenia: logico(o, "duenia", false)?,
            inversa: texto_o_nulo(o, "inversa")?.map(IdProp),
            limite_misma_base: logico(o, "limiteMismaBase", false)?,
        },
        TipoProp::Resumen => ConfigProp::Resumen {
            relacion: IdProp(texto(o, "relacion")?),
            propiedad: texto_o_nulo(o, "propiedad")?.map(IdProp),
            funcion: enum_de(o.get("funcion"))?,
            filtro: match o.get("filtro") {
                Some(f) => Some(filtro_de(f)?),
                None => None,
            },
        },
        TipoProp::Formula => ConfigProp::Formula {
            fuente: texto_o_nulo(o, "fuente")?.unwrap_or_default(),
        },
        TipoProp::Id => ConfigProp::Id {
            prefijo: texto_o_nulo(o, "prefijo")?.unwrap_or_default(),
            digitos: entero(o, "digitos")?.unwrap_or(3),
        },
        TipoProp::Boton => match objeto(o, "boton") {
            Ok(Some(x)) => boton_de(x),
            _ => boton_de(&vacio),
        },
        _ => ConfigProp::Ninguna,
    })
}

/// **Los tipos que no conocen los aparatos de antes (Android 0.288.0, PC
/// 0.25.29) se escriben como `"tipo":"texto"`** con su nombre de verdad en
/// `clase`. Con un `tipo` desconocido, un aparato viejo conserva los
/// registros, pero no ensena la columna. Asi la ensena como Texto y guarda
/// `clase` y `cfg.boton` en el `resto` del registro. [`clase_de`] solo vale
/// si el `tipo` sigue siendo texto: si alli se convirtio en Numero, es un
/// Numero.
pub fn tipo_en_disco(t: TipoProp) -> TipoProp {
    match t {
        TipoProp::Lugar | TipoProp::Boton => TipoProp::Texto,
        t => t,
    }
}

pub fn clase(t: TipoProp) -> Option<Json> {
    (tipo_en_disco(t) != t).then(|| nombre(t))
}

pub fn clase_de(e: Option<&Json>) -> Option<TipoProp> {
    match e {
        Some(Json::Texto(t)) => TipoProp::de_nombre(t).filter(|t| tipo_en_disco(*t) != *t),
        _ => None,
    }
}

pub fn accion_de_boton(a: &AccionDeBoton) -> Objeto {
    match a {
        AccionDeBoton::Poner { prop, v: None } => obj(vec![("vaciar", st(prop.as_str()))]),
        AccionDeBoton::Poner { prop, v: Some(v) } => obj(vec![
            ("poner", st(prop.as_str())),
            ("v", Some(valor_plantilla(v))),
        ]),
        AccionDeBoton::CrearFila { base, valores } => {
            let valores: Objeto = valores
                .iter()
                .map(|(k, v)| (k.as_str().to_string(), valor_plantilla(v)))
                .collect();
            obj(vec![(
                "fila",
                o(obj(vec![
                    ("base", s(base.as_ref().map(|b| b.as_str()))),
                    (
                        "valores",
                        (!valores.is_empty()).then_some(Json::Objeto(valores)),
                    ),
                ])),
            )])
        }
        AccionDeBoton::Abrir(prop) => obj(vec![("abrir", st(prop.as_str()))]),
        AccionDeBoton::Desconocida(crudo) => crudo.clone(),
    }
}

/// Lo que no se entiende entero (una accion o un valor de otra version) es
/// [`AccionDeBoton::Desconocida`]: no se pierde.
pub fn accion_de_boton_de(o: &Objeto) -> AccionDeBoton {
    let leer = || -> R<AccionDeBoton> {
        if o.contains_key("poner") {
            return Ok(AccionDeBoton::Poner {
                prop: IdProp(texto(o, "poner")?),
                v: Some(valor_plantilla_de(o.get("v").ok_or(Ilegible("v"))?)?),
            });
        }
        if o.contains_key("vaciar") {
            return Ok(AccionDeBoton::Poner {
                prop: IdProp(texto(o, "vaciar")?),
                v: None,
            });
        }
        if o.contains_key("abrir") {
            return Ok(AccionDeBoton::Abrir(IdProp(texto(o, "abrir")?)));
        }
        let f = objeto(o, "fila")?.ok_or(Ilegible("accion de boton"))?;
        Ok(AccionDeBoton::CrearFila {
            base: texto_o_nulo(f, "base")?.map(IdBase),
            valores: match objeto(f, "valores")? {
                Some(m) => m
                    .iter()
                    .map(|(k, v)| Ok((IdProp(k.clone()), valor_plantilla_de(v)?)))
                    .collect::<R<_>>()?,
                None => Default::default(),
            },
        })
    };
    leer()
        .ok()
        .filter(|a| accion_de_boton(a) == *o)
        .unwrap_or_else(|| AccionDeBoton::Desconocida(o.clone()))
}

fn boton_de(o: &Objeto) -> ConfigProp {
    ConfigProp::Boton {
        texto: texto_o_nulo(o, "texto").ok().flatten().unwrap_or_default(),
        acciones: match o.get("hacer") {
            Some(Json::Lista(l)) => l
                .iter()
                .map(|x| match x {
                    Json::Objeto(a) => accion_de_boton_de(a),
                    x => AccionDeBoton::Desconocida([("?".to_string(), x.clone())].into()),
                })
                .collect(),
            _ => Vec::new(),
        },
        // Mal escrito, mejor preguntar.
        confirmar: logico(o, "confirmar", false).unwrap_or(true),
    }
}

// ───────────── Bloques (registro `b` sin `k`) ─────────────

pub fn bloque(bl: &Bloque) -> Objeto {
    let comun = |t: Json| -> Vec<(&'static str, Option<Json>)> {
        vec![
            ("id", st(bl.id.as_str())),
            ("o", st(bl.orden.as_str())),
            ("s", n(Some(bl.sangria), Some(0))),
            ("t", Some(t)),
        ]
    };
    match &bl.clase {
        ClaseBloque::Texto { estilo, md, hecha } => {
            let mut v = comun(nombre(*estilo));
            v.push(("x", (!md.is_empty()).then(|| Json::texto(md.as_str()))));
            v.push(("h", hecha.map(Json::Logico)));
            obj(v)
        }
        ClaseBloque::Medio {
            msg,
            modo,
            pagina,
            pie,
        } => {
            let mut v = comun(Json::texto("medio"));
            v.push(("m", st(msg)));
            v.push(("mo", Some(nombre(*modo))));
            v.push(("pg", n(*pagina, None)));
            v.push(("pie", s(pie.as_deref())));
            obj(v)
        }
        ClaseBloque::Enlace { url } => {
            let mut v = comun(Json::texto("enlace"));
            v.push(("u", st(url)));
            obj(v)
        }
        ClaseBloque::Subpagina { fila } => {
            let mut v = comun(Json::texto("subpagina"));
            v.push(("f", st(fila.as_str())));
            obj(v)
        }
        ClaseBloque::VistaEnlazada {
            base,
            vista: vv,
            propia,
            filtro_extra,
            alto,
        } => {
            let mut v = comun(Json::texto("vista"));
            v.push(("vb", st(base.as_str())));
            v.push(("vv", s(vv.as_ref().map(|x| x.as_str()))));
            v.push(("vp", propia.as_ref().map(|p| Json::Objeto(vista(p)))));
            v.push(("vf", filtro_extra.as_ref().map(|f| Json::Objeto(filtro(f)))));
            v.push(("al", n(Some(*alto), Some(5))));
            obj(v)
        }
        ClaseBloque::Desconocido { crudo } => {
            let mut c = crudo.clone();
            c.remove("k");
            c
        }
    }
}

pub fn bloque_de(o: &Objeto) -> R<Bloque> {
    let id = IdBloque(texto(o, "id")?);
    let orden = orden(o)?;
    let sangria = entero(o, "s")?.unwrap_or(0);
    let t = texto(o, "t")?;
    let clase = match t.as_str() {
        "medio" => ClaseBloque::Medio {
            msg: texto(o, "m")?,
            modo: enum_de(o.get("mo"))?,
            pagina: entero(o, "pg")?,
            pie: texto_o_nulo(o, "pie")?,
        },
        "enlace" => ClaseBloque::Enlace {
            url: texto(o, "u")?,
        },
        "subpagina" => ClaseBloque::Subpagina {
            fila: IdFila(texto(o, "f")?),
        },
        "vista" => ClaseBloque::VistaEnlazada {
            base: IdBase(texto(o, "vb")?),
            vista: texto_o_nulo(o, "vv")?.map(IdVista),
            propia: match objeto(o, "vp")? {
                Some(p) => Some(Box::new(vista_de(p)?)),
                None => None,
            },
            filtro_extra: match o.get("vf") {
                Some(f) => Some(filtro_de(f)?),
                None => None,
            },
            alto: entero(o, "al")?.unwrap_or(5),
        },
        _ => {
            // Exacto: `TIPOS_DE_BLOQUE` va por el nombre en minusculas.
            match EstiloTexto::TODOS.iter().find(|e| e.nombre() == t) {
                None => {
                    let mut crudo = o.clone();
                    crudo.remove("k");
                    ClaseBloque::Desconocido { crudo }
                }
                Some(estilo) => ClaseBloque::Texto {
                    estilo: *estilo,
                    md: texto_o_nulo(o, "x")?.unwrap_or_default(),
                    hecha: match o.get("h") {
                        None => None,
                        Some(Json::Logico(h)) => Some(*h),
                        Some(_) => return Err(Ilegible("h")),
                    },
                },
            }
        }
    };
    Ok(Bloque {
        id,
        orden,
        sangria,
        clase,
        resto: None,
    })
}

// ───────────── Plantillas y reglas ─────────────

pub fn valor_plantilla(v: &ValorPlantilla) -> Json {
    match v {
        ValorPlantilla::Fijo(x) => Json::Objeto(obj(vec![("fijo", o(etiquetado(x)))])),
        ValorPlantilla::Hoy => Json::texto("hoy"),
        ValorPlantilla::Ahora => Json::texto("ahora"),
        ValorPlantilla::Yo => Json::texto("yo"),
        ValorPlantilla::EstaPagina => Json::texto("estaPagina"),
    }
}

pub fn valor_plantilla_de(e: &Json) -> R<ValorPlantilla> {
    match e {
        Json::Objeto(o) => Ok(ValorPlantilla::Fijo(etiquetado_de(
            o.get("fijo").ok_or(Ilegible("fijo"))?,
        )?)),
        _ => match cadena(e)?.as_str() {
            "hoy" => Ok(ValorPlantilla::Hoy),
            "ahora" => Ok(ValorPlantilla::Ahora),
            "yo" => Ok(ValorPlantilla::Yo),
            "estaPagina" => Ok(ValorPlantilla::EstaPagina),
            _ => Err(Ilegible("valor de plantilla")),
        },
    }
}

pub fn disparador(d: &Disparador) -> Objeto {
    match d {
        Disparador::Crear => obj(vec![("crear", Some(Json::Logico(true)))]),
        Disparador::Cambia { prop, a } => obj(vec![
            ("cambia", st(prop.as_str())),
            ("a", a.as_ref().map(|x| Json::Objeto(operando(x)))),
        ]),
    }
}

pub fn disparador_de(e: &Json) -> R<Disparador> {
    let o = objeto_de(e)?;
    if logico(o, "crear", false)? {
        return Ok(Disparador::Crear);
    }
    Ok(Disparador::Cambia {
        prop: IdProp(texto(o, "cambia")?),
        a: match o.get("a") {
            Some(a) => Some(operando_de(a)?),
            None => None,
        },
    })
}

pub fn accion(a: &Accion) -> Objeto {
    match a {
        Accion::Poner { prop, v } => obj(vec![
            ("poner", st(prop.as_str())),
            ("v", Some(valor_plantilla(v))),
        ]),
        Accion::Vaciar { prop } => obj(vec![("vaciar", st(prop.as_str()))]),
    }
}

pub fn accion_de(e: &Json) -> R<Accion> {
    let o = objeto_de(e)?;
    if let Some(v) = texto_o_nulo(o, "vaciar")? {
        return Ok(Accion::Vaciar { prop: IdProp(v) });
    }
    Ok(Accion::Poner {
        prop: IdProp(texto(o, "poner")?),
        v: valor_plantilla_de(o.get("v").ok_or(Ilegible("v"))?)?,
    })
}
