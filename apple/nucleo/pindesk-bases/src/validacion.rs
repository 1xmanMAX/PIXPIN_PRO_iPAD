//! **Validacion al escribir, por tipo** (§3, `Validacion.kt`). Pura:
//! devuelve el valor ya normalizado o el codigo de por que no vale.

use std::collections::{BTreeSet, HashSet};

use crate::decimal::Decimal;
use crate::fecha::{Instante, zona_valida};
use crate::modelo::*;
use crate::servicios::{CodigoDeAviso, CodigoDeValidacion};

#[derive(Clone, Debug, PartialEq)]
pub enum Validacion {
    /// Vale, normalizado (`valor` nulo = vacio). `copiar`: uids de mensajes de
    /// otro chat que hay que copiar al chat de la base (§5.5).
    Ok {
        valor: Option<Valor>,
        avisos: Vec<CodigoDeAviso>,
        copiar: Vec<String>,
    },
    Rechazo(CodigoDeValidacion),
}

impl Validacion {
    fn ok(valor: Option<Valor>) -> Validacion {
        Validacion::Ok {
            valor,
            avisos: Vec::new(),
            copiar: Vec::new(),
        }
    }

    /// El valor si vale.
    pub fn valor(&self) -> Option<Option<&Valor>> {
        match self {
            Validacion::Ok { valor, .. } => Some(valor.as_ref()),
            Validacion::Rechazo(_) => None,
        }
    }
}

type ChatDeMensaje<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;
type ExisteFila<'a> = Box<dyn Fn(&IdBase, &IdFila) -> Option<bool> + 'a>;
type PadreDe<'a> = Box<dyn Fn(&IdFila) -> Option<IdFila> + 'a>;

/// Lo que la validacion necesita saber de fuera (todo permisivo por defecto).
/// `zona`: la del aparato (IANA), para las fechas con hora sin zona.
pub struct ContextoDeValidacion<'a> {
    pub base: IdBase,
    pub fila: Option<IdFila>,
    pub chat_de_la_base: Option<String>,
    pub zona: String,
    /// Chat de un mensaje (nulo = no se sabe, no se comprueba).
    pub chat_de_mensaje: ChatDeMensaje<'a>,
    /// Si una fila existe (nulo = no se sabe: se acepta).
    pub existe_fila: ExisteFila<'a>,
    /// Padre de una fila en la relacion «Padre» (para no crear ciclos).
    pub padre_de: PadreDe<'a>,
    /// El ID automatico solo lo escriben la creacion de filas y «Renumerar».
    pub permitir_id: bool,
}

impl<'a> ContextoDeValidacion<'a> {
    pub fn nuevo(base: IdBase) -> Self {
        ContextoDeValidacion {
            base,
            fila: None,
            chat_de_la_base: None,
            zona: "UTC".into(),
            chat_de_mensaje: Box::new(|_| None),
            existe_fila: Box::new(|_, _| None),
            padre_de: Box::new(|_| None),
            permitir_id: false,
        }
    }
}

pub const TITULO_MAX: usize = 2_000;
pub const TEXTO_MAX_BYTES: usize = 64 * 1024;
pub const CIFRAS_MAX: u32 = 18;
pub const MULTI_MAX: usize = 100;
pub const ARCHIVOS_MAX: usize = 50;
pub const RELACIONES_MAX: usize = 1_000;

fn rechazo(c: CodigoDeValidacion) -> Validacion {
    Validacion::Rechazo(c)
}

fn mal() -> Validacion {
    rechazo(CodigoDeValidacion::TipoNoCoincide)
}

/// `\s` de Java: solo los espacios ASCII.
fn es_espacio_java(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

fn es_correo(t: &str) -> bool {
    // ^[^\s@]+@[^\s@]+\.[^\s@]+$
    if t.chars().any(es_espacio_java) {
        return false;
    }
    let mut partes = t.split('@');
    let (Some(local), Some(dominio), None) = (partes.next(), partes.next(), partes.next()) else {
        return false;
    };
    if local.is_empty() {
        return false;
    }
    dominio
        .char_indices()
        .any(|(i, c)| c == '.' && i > 0 && i + 1 < dominio.len())
}

fn es_telefono(t: &str) -> bool {
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || "+ ()-".contains(c))
}

/// Valida `v` para la propiedad `p`.
pub fn validar(p: &Propiedad, v: Option<&Valor>, ctx: &ContextoDeValidacion) -> Validacion {
    if p.tipo.es_calculado() {
        return rechazo(CodigoDeValidacion::PropiedadCalculada);
    }
    if p.borrada.is_some() {
        return rechazo(CodigoDeValidacion::PropiedadBorrada);
    }
    let Some(v) = v else {
        return Validacion::ok(None);
    };
    match p.tipo {
        TipoProp::Titulo => texto(v, |s| {
            let t = s.replace("\r\n", " ").replace(['\n', '\r'], " ");
            let t = t.trim();
            if t.is_empty() {
                Validacion::ok(None)
            } else if t.encode_utf16().count() > TITULO_MAX {
                rechazo(CodigoDeValidacion::TituloDemasiadoLargo)
            } else {
                Validacion::ok(Some(Valor::Texto(t.to_string())))
            }
        }),
        TipoProp::Texto => texto(v, |s| {
            let t = s.replace("\r\n", "\n").replace('\r', "\n");
            if t.trim().is_empty() {
                Validacion::ok(None)
            } else if t.len() > TEXTO_MAX_BYTES {
                rechazo(CodigoDeValidacion::DemasiadoTexto)
            } else {
                Validacion::ok(Some(Valor::Texto(t)))
            }
        }),
        TipoProp::Numero => match v {
            Valor::Numero(n) => numero(n),
            _ => mal(),
        },
        TipoProp::Seleccion | TipoProp::Estado => match v {
            Valor::Opcion(id) => match opcion(p, id) {
                Some(c) => rechazo(c),
                None => Validacion::ok(Some(v.clone())),
            },
            _ => mal(),
        },
        TipoProp::Multi => match v {
            Valor::Opciones(ids) if ids.is_empty() => Validacion::ok(None),
            Valor::Opciones(ids) if ids.len() > MULTI_MAX => {
                rechazo(CodigoDeValidacion::DemasiadasOpciones)
            }
            Valor::Opciones(ids) => match ids.iter().find_map(|id| opcion(p, id)) {
                Some(c) => rechazo(c),
                None => Validacion::ok(Some(Valor::Opciones(ids.clone()))),
            },
            _ => mal(),
        },
        TipoProp::Fecha => match v {
            Valor::Fecha { inicio, fin } => {
                let (con_hora, rango) = match &p.config {
                    ConfigProp::Fecha {
                        con_hora, rango, ..
                    } => (*con_hora, *rango),
                    _ => (true, true),
                };
                fecha(con_hora, rango, inicio, fin.as_ref(), ctx)
            }
            _ => mal(),
        },
        TipoProp::Persona => match v {
            Valor::Personas(l) if l.is_empty() => Validacion::ok(None),
            Valor::Personas(l) => {
                let mala = l.iter().any(|r| {
                    !RefPersona::PREFIJOS
                        .iter()
                        .any(|pf| r.id.starts_with(pf) && r.id.len() > pf.len())
                        || r.nombre.trim().is_empty()
                });
                if mala {
                    return rechazo(CodigoDeValidacion::PersonaNoValida);
                }
                let mut vistos = HashSet::new();
                let mut unicas: Vec<RefPersona> = l
                    .iter()
                    .filter(|r| vistos.insert(r.id.clone()))
                    .cloned()
                    .collect();
                unicas.sort_by(|a, b| crate::json::comparar_utf16(&a.id, &b.id));
                let una = matches!(p.config, ConfigProp::Persona { varias: false });
                if una && unicas.len() > 1 {
                    rechazo(CodigoDeValidacion::VariasNoPermitidas)
                } else {
                    Validacion::ok(Some(Valor::Personas(unicas)))
                }
            }
            _ => mal(),
        },
        TipoProp::Casilla => match v {
            Valor::Casilla(b) => Validacion::ok(b.then(|| v.clone())),
            _ => mal(),
        },
        TipoProp::Url => texto(v, |s| match url(s.trim()) {
            Some(u) => Validacion::ok(Some(Valor::Texto(u))),
            None if s.trim().is_empty() => Validacion::ok(None),
            None => rechazo(CodigoDeValidacion::UrlNoValida),
        }),
        TipoProp::Correo => texto(v, |s| {
            let t = s.trim();
            if t.is_empty() {
                Validacion::ok(None)
            } else if es_correo(t) {
                Validacion::ok(Some(Valor::Texto(t.to_string())))
            } else {
                rechazo(CodigoDeValidacion::CorreoNoValido)
            }
        }),
        TipoProp::Telefono => texto(v, |s| {
            let t = s.trim();
            let digitos = t.chars().filter(char::is_ascii_digit).count();
            if t.is_empty() {
                Validacion::ok(None)
            } else if !es_telefono(t) || !(3..=20).contains(&digitos) {
                rechazo(CodigoDeValidacion::TelefonoNoValido)
            } else {
                Validacion::ok(Some(Valor::Texto(t.to_string())))
            }
        }),
        TipoProp::Lugar => texto(v, |s| {
            let t = crate::lugar::normalizado(s);
            if t.is_empty() {
                Validacion::ok(None)
            } else if t.encode_utf16().count() > TITULO_MAX {
                rechazo(CodigoDeValidacion::DemasiadoTexto)
            } else {
                Validacion::ok(Some(Valor::Texto(t)))
            }
        }),
        TipoProp::Archivos => {
            let varios = match &p.config {
                ConfigProp::Archivos { varios, .. } => *varios,
                _ => true,
            };
            archivos(varios, v, ctx)
        }
        TipoProp::Relacion => relacion(p, v, ctx),
        TipoProp::Id => {
            if !ctx.permitir_id {
                rechazo(CodigoDeValidacion::NoEditable)
            } else {
                match v {
                    Valor::Ident(n) if *n < 0 => rechazo(CodigoDeValidacion::IdNoValido),
                    Valor::Ident(_) => Validacion::ok(Some(v.clone())),
                    _ => mal(),
                }
            }
        }
        _ => rechazo(CodigoDeValidacion::PropiedadCalculada),
    }
}

fn texto(v: &Valor, f: impl FnOnce(&str) -> Validacion) -> Validacion {
    match v {
        Valor::Texto(s) => f(s),
        _ => mal(),
    }
}

/// Numero canonico (§3): hasta 18 cifras significativas.
pub fn numero(n: &Decimal) -> Validacion {
    let c = n.canonico();
    if c.cifras() > CIFRAS_MAX {
        rechazo(CodigoDeValidacion::DemasiadasCifras)
    } else {
        Validacion::ok(Some(Valor::Numero(c)))
    }
}

fn opcion(p: &Propiedad, id: &IdOpcion) -> Option<CodigoDeValidacion> {
    match p.opciones().and_then(|o| o.opcion(id)) {
        None => Some(CodigoDeValidacion::OpcionNoExiste),
        Some(o) if o.borrada.is_some() => Some(CodigoDeValidacion::OpcionBorrada),
        Some(_) => None,
    }
}

fn fecha(
    con_hora: bool,
    rango: bool,
    inicio: &Instante,
    fin: Option<&Instante>,
    ctx: &ContextoDeValidacion,
) -> Validacion {
    let mut avisos = Vec::new();
    let mut ajustar = |i: &Instante| -> Option<Instante> {
        if !con_hora {
            if i.hora.is_some() {
                avisos.push(CodigoDeAviso::Redondeado);
            }
            return Some(Instante::dia(i.fecha));
        }
        match i.hora {
            None => Some(Instante::dia(i.fecha)),
            Some(h) => {
                let z = i.zona.clone().unwrap_or_else(|| ctx.zona.clone());
                zona_valida(&z).then(|| Instante {
                    fecha: i.fecha,
                    hora: Some(h.sin_nanos()),
                    zona: Some(z),
                })
            }
        }
    };
    let Some(mut ini) = ajustar(inicio) else {
        return rechazo(CodigoDeValidacion::ZonaNoValida);
    };
    let mut fin = match fin {
        None => None,
        Some(f) => match ajustar(f) {
            Some(x) => Some(x),
            None => return rechazo(CodigoDeValidacion::ZonaNoValida),
        },
    };
    if fin.is_some() && !rango {
        return rechazo(CodigoDeValidacion::RangoNoPermitido);
    }
    if let Some(f) = fin.as_mut()
        && *f < ini
    {
        std::mem::swap(f, &mut ini);
        avisos.push(CodigoDeAviso::FechasIntercambiadas);
    }
    let mut distintos = Vec::new();
    for a in avisos {
        if !distintos.contains(&a) {
            distintos.push(a);
        }
    }
    Validacion::Ok {
        valor: Some(Valor::Fecha { inicio: ini, fin }),
        avisos: distintos,
        copiar: Vec::new(),
    }
}

fn tiene_esquema(s: &str) -> bool {
    // ^[A-Za-z][A-Za-z0-9+.-]*://
    let b = s.as_bytes();
    if b.is_empty() || !b[0].is_ascii_alphabetic() {
        return false;
    }
    let mut i = 1;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b"+.-".contains(&b[i])) {
        i += 1;
    }
    s[i..].starts_with("://")
}

/// Un nombre de servidor como lo acepta `java.net.URI` (o IPv4, o `[IPv6]`).
pub(crate) fn servidor_valido(h: &str) -> bool {
    if h.starts_with('[') {
        return h.ends_with(']')
            && h.len() > 2
            && h[1..h.len() - 1]
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.');
    }
    let h = h.strip_suffix('.').unwrap_or(h);
    if h.is_empty() {
        return false;
    }
    let etiquetas: Vec<&str> = h.split('.').collect();
    let buena = |e: &str| {
        !e.is_empty()
            && e.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            && !e.starts_with('-')
            && !e.ends_with('-')
    };
    if !etiquetas.iter().all(|e| buena(e)) {
        return false;
    }
    let ultima = etiquetas[etiquetas.len() - 1];
    let ipv4 = etiquetas.len() == 4
        && etiquetas.iter().all(|e| {
            e.bytes().all(|c| c.is_ascii_digit()) && e.parse::<u32>().is_ok_and(|n| n < 256)
        });
    ipv4 || ultima.as_bytes()[0].is_ascii_alphabetic()
}

/// Con esquema `http(s)://` (si falta, se pone `https://`) y servidor. `None`
/// si no vale (como `java.net.URI` con `host` no nulo).
pub fn url(s: &str) -> Option<String> {
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return None;
    }
    let con_esquema = if tiene_esquema(s) {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    if con_esquema
        .chars()
        .any(|c| "<>\"{}|\\^`".contains(c) || c.is_control())
    {
        return None;
    }
    // Los «%» llevan dos cifras hexadecimales.
    let b = con_esquema.as_bytes();
    for (i, c) in b.iter().enumerate() {
        if *c == b'%'
            && !(i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit())
        {
            return None;
        }
    }
    let (esquema, resto) = con_esquema.split_once("://")?;
    let esquema = esquema.to_ascii_lowercase();
    if esquema != "http" && esquema != "https" {
        return None;
    }
    let autoridad = resto.split(['/', '?', '#']).next().unwrap_or("");
    let autoridad = autoridad.rsplit_once('@').map_or(autoridad, |(_, h)| h);
    let host = match autoridad.rsplit_once(':') {
        Some((h, p)) if !h.ends_with(']') || autoridad.starts_with('[') => {
            if p.bytes().all(|c| c.is_ascii_digit()) {
                h
            } else {
                autoridad
            }
        }
        _ => autoridad,
    };
    servidor_valido(host).then_some(con_esquema)
}

fn archivos(varios: bool, v: &Valor, ctx: &ContextoDeValidacion) -> Validacion {
    let Valor::Archivos(l) = v else {
        return mal();
    };
    if l.is_empty() {
        return Validacion::ok(None);
    }
    let mut unicos: Vec<RefArchivo> = Vec::new();
    for r in l {
        // El mismo archivo una vez, con o sin sus datos: queda el primero.
        if !unicos.iter().any(|x| x.mismo_archivo(r)) {
            unicos.push(r.clone());
        }
    }
    if unicos.len() > ARCHIVOS_MAX {
        return rechazo(CodigoDeValidacion::DemasiadosArchivos);
    }
    if !varios && unicos.len() > 1 {
        return rechazo(CodigoDeValidacion::VariasNoPermitidas);
    }
    let mut copiar = Vec::new();
    for r in &unicos {
        match r {
            RefArchivo::Mensaje(uid, datos) => {
                if uid.trim().is_empty() {
                    return rechazo(CodigoDeValidacion::ArchivoNoValido);
                }
                let chat = (ctx.chat_de_mensaje)(uid);
                // Con sus datos se enlaza sin copiar: no hay aviso de copia.
                if datos.is_none()
                    && let (Some(c), Some(b)) = (chat, &ctx.chat_de_la_base)
                    && &c != b
                {
                    copiar.push(uid.clone());
                }
            }
            RefArchivo::Enlace(u) => {
                if u.trim().is_empty() {
                    return rechazo(CodigoDeValidacion::ArchivoNoValido);
                }
            }
        }
    }
    Validacion::Ok {
        valor: Some(Valor::Archivos(unicos)),
        avisos: if copiar.is_empty() {
            Vec::new()
        } else {
            vec![CodigoDeAviso::ArchivoCopiado]
        },
        copiar,
    }
}

fn relacion(p: &Propiedad, v: &Valor, ctx: &ContextoDeValidacion) -> Validacion {
    let Valor::Relacion(filas) = v else {
        return mal();
    };
    if filas.is_empty() {
        return Validacion::ok(None);
    }
    let ConfigProp::Relacion {
        destino, varias, ..
    } = &p.config
    else {
        return mal();
    };
    if filas.len() > RELACIONES_MAX {
        return rechazo(CodigoDeValidacion::DemasiadasRelaciones);
    }
    if !varias && filas.len() > 1 {
        return rechazo(CodigoDeValidacion::VariasNoPermitidas);
    }
    let misma_base = destino == &ctx.base;
    if let Some(f) = &ctx.fila
        && filas.contains(f)
    {
        if !misma_base {
            return rechazo(CodigoDeValidacion::RelacionASiMisma);
        }
        if !varias {
            return rechazo(CodigoDeValidacion::CicloEnPadre);
        }
    }
    for f in filas {
        if (ctx.existe_fila)(destino, f) == Some(false) {
            return rechazo(CodigoDeValidacion::RelacionDestinoNoExiste);
        }
    }
    // «Padre»: subir por los padres del destino no puede llegar a esta fila (§8.1).
    if misma_base
        && !varias
        && let Some(yo) = &ctx.fila
    {
        let mut actual = filas.iter().next().cloned();
        let mut vistos = HashSet::new();
        while let Some(a) = actual {
            if !vistos.insert(a.clone()) {
                break;
            }
            if &a == yo {
                return rechazo(CodigoDeValidacion::CicloEnPadre);
            }
            actual = (ctx.padre_de)(&a);
        }
    }
    Validacion::ok(Some(Valor::Relacion(
        filas.iter().cloned().collect::<BTreeSet<_>>(),
    )))
}
