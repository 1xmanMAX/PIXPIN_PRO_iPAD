//! **El avance del replanteo de un archivo, guardado y de viaje** (Android
//! 0.238, `AvanceDelReplanteo.kt`): que puntos estan hechos (y cuando), la
//! estacion y el punto atras elegidos, como se unen los puntos, el orden de
//! las coordenadas y **el levantamiento**: los puntos tomados y las lineas.
//! Va al lado de lo demas anotado del mensaje del archivo,
//! `pins/draw/anot-<uid>.replanteo.json`, y viaja con su chat.
//!
//! ```json
//! {
//!   "version": 1,
//!   "puntos": [{"nombre": "P1", "hecho": true, "cuando": 1793582613265, "aparato": "tel"}],
//!   "ajustes": {"estacion": "EST-1", "atras": "BS", "union": "toques", "orden": ["P1", "P3"],
//!               "ejes": "NE", "sistema": "WGS84.UTM-19S",
//!               "por_codigo": [{"codigo": "BORDE", "cerrada": false}],
//!               "cuando": 1793582613265, "aparato": "tel"},
//!   "tomados": [{"id": "a1b2c3d4e5f6", "nombre": "L1", "n": "1002.013", "e": "1003.020",
//!                "z": "100.010", "codigo": "BORDE", "de": "P1", "cuando": 1, "aparato": "tel"}],
//!   "lineas": [{"id": "0f1e2d3c4b5a", "puntos": ["L1", "L2"], "cerrada": true, "cuando": 1}]
//! }
//! ```
//!
//! **Juntar**: cada punto marcado por su `nombre`, cada tomado y cada linea
//! por su `id`: gana el de `cuando` mayor y, a igualdad, el de `aparato`
//! mayor; los ajustes, enteros, con la misma regla. Lo quitado se guarda
//! (`"hecho": false`, `"borrado": true`, `"borrada": true`) para que tambien
//! viaje. Conmutativo e idempotente. Lo que no se conoce se conserva.
//!
//! Se escribe como kotlinx con `prettyPrint` (dos espacios) y `\n` al final,
//! byte a byte como el movil. Ver `docs/replanteo-que-viaja.md`.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::json::{Json, comparar_como_kotlin};
use crate::levantamiento::{Linea, Tomado, Trazada, cifra, gana_linea, gana_tomado};
use crate::perfil::{self, Guardado, Perfil};
use crate::puntos::{Ejes, Punto};
use crate::texto;

pub const VERSION: i64 = 1;

/// La terminacion del fichero (`AnotacionesDelAdjunto.replanteo`).
pub const TERMINACION: &str = ".replanteo.json";

/// Lo que se guarda para «ninguno a proposito» (el punto atras o el sistema).
pub const NINGUNO: &str = "-";

/// Hecho o pendiente, cuando y en que aparato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marca {
    pub hecho: bool,
    pub cuando: i64,
    pub aparato: String,
}

/// Como se unen los puntos del diseño en el plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Union {
    #[default]
    Ninguna,
    Archivo,
    Toques,
}

impl Union {
    pub fn id(self) -> &'static str {
        match self {
            Union::Ninguna => "no",
            Union::Archivo => "archivo",
            Union::Toques => "toques",
        }
    }

    pub fn de(id: Option<&str>) -> Union {
        match id {
            Some("archivo") => Union::Archivo,
            Some("toques") => Union::Toques,
            _ => Union::Ninguna,
        }
    }
}

/// Los ajustes del archivo, que viajan juntos.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ajustes {
    /// Nombres de punto elegidos a mano (`None`: sin elegir).
    pub estacion: Option<String>,
    pub atras: Option<String>,
    pub union: Union,
    pub orden: Vec<String>,
    pub ejes: Option<Ejes>,
    pub sistema: Option<String>,
    /// La union por codigo: cada codigo y si se cierra.
    pub por_codigo: BTreeMap<String, bool>,
    /// Como se mira el perfil de lo que no es una linea guardada (la union,
    /// los puntos elegidos, por codigo; Android 0.239).
    pub perfil: Option<Guardado>,
    pub cuando: i64,
    pub aparato: String,
}

/// **El avance de un archivo.**
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Avance {
    pub marcas: BTreeMap<String, Marca>,
    pub ajustes: Option<Ajustes>,
    /// Los tomados por su codigo (tambien los borrados).
    pub tomados: BTreeMap<String, Tomado>,
    /// Las lineas por su codigo (tambien las borradas).
    pub lineas: BTreeMap<String, Linea>,
}

impl Avance {
    pub fn hecho(&self, nombre: &str) -> bool {
        self.marcas.get(nombre).is_some_and(|m| m.hecho)
    }

    /// Con `nombre` marcado `hecho` ahora.
    pub fn marcar(mut self, nombre: &str, hecho: bool, cuando: i64, aparato: &str) -> Avance {
        self.marcas.insert(
            nombre.to_string(),
            Marca {
                hecho,
                cuando,
                aparato: aparato.to_string(),
            },
        );
        self
    }

    /// El ultimo marcado hecho (el de `cuando` mayor).
    pub fn ultimo_hecho(&self) -> Option<&str> {
        let mut mejor: Option<(&str, i64)> = None;
        for (n, m) in &self.marcas {
            if m.hecho && mejor.is_none_or(|(_, c)| m.cuando > c) {
                mejor = Some((n, m.cuando));
            }
        }
        mejor.map(|(n, _)| n)
    }

    pub fn con_tomado(mut self, t: Tomado) -> Avance {
        self.tomados.insert(t.id.clone(), t);
        self
    }

    pub fn con_linea(mut self, l: Linea) -> Avance {
        self.lineas.insert(l.id.clone(), l);
        self
    }

    /// Los tomados vivos, en el orden en que se tomaron.
    pub fn vivos(&self) -> Vec<&Tomado> {
        let mut v: Vec<&Tomado> = self.tomados.values().filter(|t| !t.borrado).collect();
        v.sort_by(|a, b| {
            a.cuando
                .cmp(&b.cuando)
                .then_with(|| comparar_como_kotlin(&a.id, &b.id))
        });
        v
    }

    /// Las lineas vivas, en el orden en que se trazaron.
    pub fn lineas_vivas(&self) -> Vec<&Linea> {
        let mut v: Vec<&Linea> = self.lineas.values().filter(|l| !l.borrada).collect();
        v.sort_by(|a, b| {
            a.cuando
                .cmp(&b.cuando)
                .then_with(|| comparar_como_kotlin(&a.id, &b.id))
        });
        v
    }
}

/// De dos marcas del mismo punto, la que se queda.
pub fn gana(a: &Marca, b: &Marca) -> Marca {
    let r = if a.cuando != b.cuando {
        a.cuando > b.cuando
    } else if a.aparato != b.aparato {
        comparar_como_kotlin(&a.aparato, &b.aparato) == Ordering::Greater
    } else {
        a.hecho
    };
    if r { a.clone() } else { b.clone() }
}

pub fn gana_ajustes(a: &Ajustes, b: &Ajustes) -> Ajustes {
    let r = if a.cuando != b.cuando {
        a.cuando > b.cuando
    } else {
        comparar_como_kotlin(&a.aparato, &b.aparato) != Ordering::Less
    };
    if r { a.clone() } else { b.clone() }
}

fn juntar_mapas<V: Clone>(
    a: &BTreeMap<String, V>,
    b: &BTreeMap<String, V>,
    gana: impl Fn(&V, &V) -> V,
) -> BTreeMap<String, V> {
    let mut m = a.clone();
    for (k, x) in b {
        let v = match m.get(k) {
            Some(y) => gana(y, x),
            None => x.clone(),
        };
        m.insert(k.clone(), v);
    }
    m
}

/// **Los dos avances, juntos.**
pub fn juntar(a: &Avance, b: &Avance) -> Avance {
    let ajustes = match (&a.ajustes, &b.ajustes) {
        (None, x) | (x, None) => x.clone(),
        (Some(x), Some(y)) => Some(gana_ajustes(x, y)),
    };
    Avance {
        marcas: juntar_mapas(&a.marcas, &b.marcas, gana),
        ajustes,
        tomados: juntar_mapas(&a.tomados, &b.tomados, gana_tomado),
        lineas: juntar_mapas(&a.lineas, &b.lineas, gana_linea),
    }
}

// ------------------------------------------------------------- leer

fn texto_de(o: &Json, k: &str) -> Option<String> {
    o.obtener(k)?.como_cadena().map(str::to_string)
}

fn no_vacio(o: &Json, k: &str) -> Option<String> {
    texto_de(o, k).filter(|t| !t.is_empty())
}

fn largo_de(o: &Json, k: &str) -> i64 {
    o.obtener(k)
        .and_then(Json::contenido)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

fn booleano(o: &Json, k: &str) -> Option<bool> {
    match o.obtener(k)?.contenido()? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn si(o: &Json, k: &str) -> bool {
    booleano(o, k) == Some(true)
}

/// Una cifra guardada en texto (o, si otro la escribio como numero, su
/// texto).
fn cifra_de(o: &Json, k: &str) -> Option<String> {
    let t = o.obtener(k)?.contenido()?.trim().to_string();
    (!t.is_empty() && cifra(&t).is_some()).then_some(t)
}

fn cadenas(o: &Json, k: &str) -> Vec<String> {
    o.obtener(k)
        .and_then(Json::como_lista)
        .unwrap_or(&[])
        .iter()
        .filter_map(|e| e.como_cadena().map(str::to_string))
        .collect()
}

fn lista<'a>(o: &'a Json, k: &str) -> &'a [Json] {
    o.obtener(k).and_then(Json::como_lista).unwrap_or(&[])
}

/// Un numero (no una cadena) finito.
fn numero_de(o: &Json, k: &str) -> Option<f64> {
    match o.obtener(k)? {
        Json::Literal(t) => t.parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

/// `"perfil": {"exageracion": 5, "invertido": true, "suave": 5, "fuerte":
/// 10}` (todo opcional; 0, automatica). Lo que no tiene sentido (negativo,
/// el suave por encima del fuerte) vuelve a lo de serie.
fn perfil_de(e: Option<&Json>) -> Option<Guardado> {
    let o = e.filter(|o| matches!(o, Json::Objeto(_)))?;
    let d = Guardado::default();
    let suave = numero_de(o, "suave")
        .filter(|x| *x >= 0.0)
        .unwrap_or(d.suave);
    let fuerte = numero_de(o, "fuerte")
        .filter(|x| *x > suave)
        .unwrap_or(d.fuerte.max(suave + 1.0));
    Some(Guardado {
        exageracion: numero_de(o, "exageracion")
            .filter(|x| *x >= 0.0)
            .unwrap_or(d.exageracion),
        invertido: si(o, "invertido"),
        suave,
        fuerte,
    })
}

/// Un `Double` como lo escribe kotlinx: `5.0`, `0.0`, `2.5`.
fn doble(v: f64) -> Json {
    Json::Literal(if v.is_finite() && v == v.trunc() && v.abs() < 1e7 {
        format!("{v:.1}")
    } else {
        format!("{v}")
    })
}

fn perfil_a(g: &Guardado) -> Json {
    let mut o = vec![("exageracion".to_string(), doble(g.exageracion))];
    if g.invertido {
        o.push(("invertido".into(), Json::booleano(true)));
    }
    o.push(("suave".into(), doble(g.suave)));
    o.push(("fuerte".into(), doble(g.fuerte)));
    Json::Objeto(o)
}

/// **Lo de `t`**; `None` si no es un JSON de avance (roto).
pub fn de_texto(t: &str) -> Option<Avance> {
    let raiz = Json::analizar(t)?;
    if !matches!(raiz, Json::Objeto(_)) {
        return None;
    }
    let mut a = Avance::default();
    for o in lista(&raiz, "puntos") {
        if !matches!(o, Json::Objeto(_)) {
            continue;
        }
        let Some(n) = no_vacio(o, "nombre") else {
            continue;
        };
        let Some(hecho) = booleano(o, "hecho") else {
            continue;
        };
        let m = Marca {
            hecho,
            cuando: largo_de(o, "cuando"),
            aparato: texto_de(o, "aparato").unwrap_or_default(),
        };
        let m = match a.marcas.get(&n) {
            Some(x) => gana(x, &m),
            None => m,
        };
        a.marcas.insert(n, m);
    }
    for o in lista(&raiz, "tomados") {
        if !matches!(o, Json::Objeto(_)) {
            continue;
        }
        let (Some(id), Some(nombre), Some(norte), Some(este)) = (
            no_vacio(o, "id"),
            no_vacio(o, "nombre"),
            cifra_de(o, "n"),
            cifra_de(o, "e"),
        ) else {
            continue;
        };
        let x = Tomado {
            id: id.clone(),
            nombre,
            norte,
            este,
            cota: cifra_de(o, "z"),
            codigo: texto_de(o, "codigo").unwrap_or_default(),
            de: no_vacio(o, "de"),
            cuando: largo_de(o, "cuando"),
            aparato: texto_de(o, "aparato").unwrap_or_default(),
            borrado: si(o, "borrado"),
        };
        let x = match a.tomados.get(&id) {
            Some(y) => gana_tomado(y, &x),
            None => x,
        };
        a.tomados.insert(id, x);
    }
    for o in lista(&raiz, "lineas") {
        if !matches!(o, Json::Objeto(_)) {
            continue;
        }
        let Some(id) = no_vacio(o, "id") else {
            continue;
        };
        let x = Linea {
            id: id.clone(),
            puntos: cadenas(o, "puntos"),
            cerrada: si(o, "cerrada"),
            cuando: largo_de(o, "cuando"),
            aparato: texto_de(o, "aparato").unwrap_or_default(),
            borrada: si(o, "borrada"),
            perfil: perfil_de(o.obtener("perfil")),
        };
        let x = match a.lineas.get(&id) {
            Some(y) => gana_linea(y, &x),
            None => x,
        };
        a.lineas.insert(id, x);
    }
    if let Some(o) = raiz
        .obtener("ajustes")
        .filter(|o| matches!(o, Json::Objeto(_)))
    {
        let mut por_codigo = BTreeMap::new();
        for c in lista(o, "por_codigo") {
            if !matches!(c, Json::Objeto(_)) {
                continue;
            }
            if let Some(codigo) = texto_de(c, "codigo").filter(|t| !t.trim().is_empty()) {
                por_codigo.insert(codigo, si(c, "cerrada"));
            }
        }
        a.ajustes = Some(Ajustes {
            estacion: no_vacio(o, "estacion"),
            atras: no_vacio(o, "atras"),
            union: Union::de(texto_de(o, "union").as_deref()),
            orden: cadenas(o, "orden"),
            ejes: texto_de(o, "ejes").and_then(|e| Ejes::de_id(&e)),
            sistema: no_vacio(o, "sistema"),
            por_codigo,
            perfil: perfil_de(o.obtener("perfil")),
            cuando: largo_de(o, "cuando"),
            aparato: texto_de(o, "aparato").unwrap_or_default(),
        });
    }
    Some(a)
}

const CONOCIDAS: [&str; 5] = ["version", "puntos", "ajustes", "tomados", "lineas"];

fn ordenados<V>(m: &BTreeMap<String, V>) -> Vec<(&String, &V)> {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| comparar_como_kotlin(a.0, b.0));
    v
}

/// **El texto del fichero**: todo ordenado (por nombre o por codigo), y lo
/// que no se conoce de `antes` tal cual, al final.
pub fn a_texto(a: &Avance, antes: Option<&Json>) -> String {
    let s = |t: &str| Json::cadena(t);
    let mut raiz: Vec<(String, Json)> = vec![("version".into(), Json::numero(VERSION))];
    let puntos = ordenados(&a.marcas)
        .into_iter()
        .map(|(n, m)| {
            let mut o = vec![
                ("nombre".to_string(), s(n)),
                ("hecho".to_string(), Json::booleano(m.hecho)),
                ("cuando".to_string(), Json::numero(m.cuando)),
            ];
            if !m.aparato.is_empty() {
                o.push(("aparato".into(), s(&m.aparato)));
            }
            Json::Objeto(o)
        })
        .collect();
    raiz.push(("puntos".into(), Json::Lista(puntos)));
    if let Some(j) = &a.ajustes {
        let mut o: Vec<(String, Json)> = Vec::new();
        if let Some(e) = &j.estacion {
            o.push(("estacion".into(), s(e)));
        }
        if let Some(e) = &j.atras {
            o.push(("atras".into(), s(e)));
        }
        o.push(("union".into(), s(j.union.id())));
        if !j.orden.is_empty() {
            o.push((
                "orden".into(),
                Json::Lista(j.orden.iter().map(|x| s(x)).collect()),
            ));
        }
        if let Some(e) = j.ejes {
            o.push(("ejes".into(), s(e.id())));
        }
        if let Some(e) = &j.sistema {
            o.push(("sistema".into(), s(e)));
        }
        if !j.por_codigo.is_empty() {
            let l = ordenados(&j.por_codigo)
                .into_iter()
                .map(|(c, &cerrada)| {
                    Json::Objeto(vec![
                        ("codigo".into(), s(c)),
                        ("cerrada".into(), Json::booleano(cerrada)),
                    ])
                })
                .collect();
            o.push(("por_codigo".into(), Json::Lista(l)));
        }
        if let Some(g) = &j.perfil {
            o.push(("perfil".into(), perfil_a(g)));
        }
        o.push(("cuando".into(), Json::numero(j.cuando)));
        if !j.aparato.is_empty() {
            o.push(("aparato".into(), s(&j.aparato)));
        }
        raiz.push(("ajustes".into(), Json::Objeto(o)));
    }
    if !a.tomados.is_empty() {
        let l = ordenados(&a.tomados)
            .into_iter()
            .map(|(_, t)| {
                let mut o = vec![
                    ("id".to_string(), s(&t.id)),
                    ("nombre".to_string(), s(&t.nombre)),
                    ("n".to_string(), s(&t.norte)),
                    ("e".to_string(), s(&t.este)),
                ];
                if let Some(z) = &t.cota {
                    o.push(("z".into(), s(z)));
                }
                if !t.codigo.is_empty() {
                    o.push(("codigo".into(), s(&t.codigo)));
                }
                if let Some(d) = &t.de {
                    o.push(("de".into(), s(d)));
                }
                o.push(("cuando".into(), Json::numero(t.cuando)));
                if !t.aparato.is_empty() {
                    o.push(("aparato".into(), s(&t.aparato)));
                }
                if t.borrado {
                    o.push(("borrado".into(), Json::booleano(true)));
                }
                Json::Objeto(o)
            })
            .collect();
        raiz.push(("tomados".into(), Json::Lista(l)));
    }
    if !a.lineas.is_empty() {
        let l = ordenados(&a.lineas)
            .into_iter()
            .map(|(_, x)| {
                let mut o = vec![
                    ("id".to_string(), s(&x.id)),
                    (
                        "puntos".to_string(),
                        Json::Lista(x.puntos.iter().map(|p| s(p)).collect()),
                    ),
                ];
                if x.cerrada {
                    o.push(("cerrada".into(), Json::booleano(true)));
                }
                o.push(("cuando".into(), Json::numero(x.cuando)));
                if !x.aparato.is_empty() {
                    o.push(("aparato".into(), s(&x.aparato)));
                }
                if x.borrada {
                    o.push(("borrada".into(), Json::booleano(true)));
                }
                if let Some(g) = &x.perfil {
                    o.push(("perfil".into(), perfil_a(g)));
                }
                Json::Objeto(o)
            })
            .collect();
        raiz.push(("lineas".into(), Json::Lista(l)));
    }
    if let Some(Json::Objeto(o)) = antes {
        for (k, v) in o {
            if !CONOCIDAS.contains(&k.as_str()) {
                raiz.push((k.clone(), v.clone()));
            }
        }
    }
    Json::Objeto(raiz).a_texto_con_sangria("  ") + "\n"
}

/// Lo guardado en `f`; vacio si no esta o esta roto.
pub fn leer(f: &Path) -> Avance {
    std::fs::read_to_string(f)
        .ok()
        .and_then(|t| de_texto(&t))
        .unwrap_or_default()
}

/// **Guarda `a` en `f`, juntado con lo que ya hay** (puede haber llegado
/// algo de otro aparato). No escribe si nada cambia ni encima de un JSON
/// roto. Devuelve lo que queda en el disco.
pub fn guardar(f: &Path, a: &Avance) -> std::io::Result<Avance> {
    let crudo = if f.is_file() {
        match std::fs::read_to_string(f) {
            Ok(t) => Some(t),
            Err(_) => return Ok(a.clone()),
        }
    } else {
        None
    };
    let antes = match &crudo {
        Some(t) => match Json::analizar(t).filter(|j| matches!(j, Json::Objeto(_))) {
            Some(j) => Some(j),
            None => return Ok(a.clone()),
        },
        None => None,
    };
    let previo = crudo.as_deref().and_then(de_texto).unwrap_or_default();
    let junto = juntar(&previo, a);
    if crudo.is_some() && junto == previo {
        return Ok(previo);
    }
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut nombre = f.file_name().unwrap_or_default().to_os_string();
    nombre.push(".tmp");
    let tmp = f.with_file_name(nombre);
    std::fs::write(&tmp, a_texto(&junto, antes.as_ref()))?;
    if let Err(e) = std::fs::rename(&tmp, f) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(junto)
}

/// **Al llegar un `.replanteo.json` que tambien cambio aqui**: lo que llega
/// juntado con lo de aqui. `None` si alguno esta roto.
pub fn al_llegar(aqui: &str, llega: &str) -> Option<String> {
    let a = de_texto(aqui)?;
    let b = de_texto(llega)?;
    let antes = Json::analizar(llega);
    Some(a_texto(&juntar(&b, &a), antes.as_ref()))
}

/// **El avance de un archivo que no es del chat** (sacado de un ZIP,
/// abierto desde el Explorador): en `<dir>/replanteo/`, por su ruta, y no
/// viaja. Como `AvanceDelReplanteo.archivo` del movil sin mensaje.
pub fn archivo_suelto(dir: &Path, ruta: &str) -> PathBuf {
    let nombre: String = Path::new(ruta)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_alphanumeric() || "._-".contains(*c))
        .take(40)
        .collect();
    dir.join("replanteo").join(format!(
        "{:x}-{nombre}{TERMINACION}",
        texto::hash_java(ruta) as u32
    ))
}

// ------------------------------------------------------------- exportar

fn campo(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// **El avance en CSV** para mandarlo: el nombre, las coordenadas como
/// venian, la descripcion, el estado y la hora local en que se marco
/// (`desfase_ms`: lo que hay que sumar a UTC).
pub fn exportar_csv(
    puntos: &[Punto],
    avance: &Avance,
    desfase_ms: i64,
    texto_hecho: &str,
    texto_falta: &str,
) -> String {
    let mut s = String::from("Punto,Norte,Este,Cota,Descripcion,Estado,Marcado\n");
    for p in puntos {
        let m = avance.marcas.get(&p.nombre);
        let hecho = m.is_some_and(|m| m.hecho);
        let hora = match m {
            Some(m) if hecho && m.cuando > 0 => texto::fecha_y_hora(m.cuando + desfase_ms),
            _ => String::new(),
        };
        let fila = [
            campo(&p.nombre),
            p.texto_norte.clone(),
            p.texto_este.clone(),
            p.texto_cota.clone().unwrap_or_default(),
            campo(&p.descripcion),
            if hecho { texto_hecho } else { texto_falta }.to_string(),
            hora,
        ];
        s.push_str(&fila.join(","));
        s.push('\n');
    }
    s
}

/// **Todos los puntos en PNEZD** (diseño y tomados), sin cabecera y con
/// comas: lo que importa Civil 3D como «PNEZD (comma delimited)». Sin cota,
/// vacia; una coma del nombre pasa a `_` y la de la descripcion a espacio.
pub fn exportar_pnezd(puntos: &[Punto]) -> String {
    let mut s = String::new();
    for p in puntos {
        s.push_str(&p.nombre.replace(',', "_"));
        s.push(',');
        s.push_str(&p.texto_norte);
        s.push(',');
        s.push_str(&p.texto_este);
        s.push(',');
        s.push_str(p.texto_cota.as_deref().unwrap_or(""));
        s.push(',');
        s.push_str(&p.descripcion.replace([',', '\n'], " "));
        s.push('\n');
    }
    s
}

/// Un perfil para el DXF: su `titulo` (la linea o los puntos), el perfil y
/// su exageracion vertical.
#[derive(Debug, Clone, PartialEq)]
pub struct PerfilEnDxf {
    pub titulo: String,
    pub perfil: Perfil,
    pub exageracion: f64,
}

/// **Un DXF R12** que abre cualquier programa: cada punto como POINT en 3D
/// con su rotulo (nombre, cota y codigo) en TEXT al lado, y las lineas como
/// POLYLINE 3D; por capas `PD_DISENO`, `PD_LEVANTAMIENTO`, `PD_TEXTOS` y
/// `PD_LINEAS`. X es el este, Y el norte y Z la cota. `alto`: la letra, en
/// metros. Lo de fuera del ASCII va como `\U+XXXX`.
///
/// Con `perfiles` (Android 0.239), cada uno **dibujado fuera del plano** (a
/// la derecha de los puntos, uno debajo de otro) en la capa `PD_PERFIL`:
/// X = el este de su origen + la progresiva; Y = su base + (cota − la cota
/// de la base) × exageracion; en 2D (Z = 0). La linea de base con la cota
/// redonda de abajo, la vertical de cada punto, la polilinea del terreno
/// (cortada en los tramos sin Z), y los rotulos: el titulo con la
/// exageracion, cada punto con su nombre y cota, su progresiva (girada) y
/// la pendiente de cada tramo.
pub fn exportar_dxf(
    puntos: &[Punto],
    lineas: &[Trazada],
    alto: f64,
    perfiles: &[PerfilEnDxf],
) -> String {
    let mut s = String::new();
    let mut g = |c: i32, v: &str| {
        s.push_str(&c.to_string());
        s.push('\n');
        s.push_str(v);
        s.push('\n');
    };
    let f = |v: f64| texto::con_decimales(v, 4);
    let ascii = |t: &str| {
        let mut o = String::new();
        for u in t.encode_utf16() {
            if (32..=126).contains(&u) {
                o.push(char::from(u as u8));
            } else {
                o.push_str(&format!("\\U+{u:04X}"));
            }
        }
        o
    };
    let mut capas = vec![
        ("PD_DISENO", 5),
        ("PD_LEVANTAMIENTO", 3),
        ("PD_TEXTOS", 7),
        ("PD_LINEAS", 1),
    ];
    if !perfiles.is_empty() {
        capas.push(("PD_PERFIL", 6));
    }
    for (c, v) in [
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1009"),
        (9, "$INSUNITS"),
        (70, "6"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "TABLES"),
        (0, "TABLE"),
        (2, "LTYPE"),
        (70, "1"),
        (0, "LTYPE"),
        (2, "CONTINUOUS"),
        (70, "0"),
        (3, "Solid line"),
        (72, "65"),
        (73, "0"),
        (40, "0.0"),
        (0, "ENDTAB"),
        (0, "TABLE"),
        (2, "LAYER"),
    ] {
        g(c, v);
    }
    g(70, &capas.len().to_string());
    for (n, c) in capas {
        g(0, "LAYER");
        g(2, n);
        g(70, "0");
        g(62, &c.to_string());
        g(6, "CONTINUOUS");
    }
    g(0, "ENDTAB");
    g(0, "ENDSEC");
    g(0, "SECTION");
    g(2, "ENTITIES");
    for p in puntos {
        let z = p.cota.unwrap_or(0.0);
        g(0, "POINT");
        g(
            8,
            if p.tomado {
                "PD_LEVANTAMIENTO"
            } else {
                "PD_DISENO"
            },
        );
        g(10, &f(p.este));
        g(20, &f(p.norte));
        g(30, &f(z));
        let mut rotulo = p.nombre.clone();
        if let Some(c) = &p.texto_cota {
            rotulo.push_str(&format!(" ({c})"));
        }
        if !p.descripcion.is_empty() {
            rotulo.push(' ');
            rotulo.push_str(&p.descripcion);
        }
        g(0, "TEXT");
        g(8, "PD_TEXTOS");
        g(10, &f(p.este + alto * 0.6));
        g(20, &f(p.norte + alto * 0.6));
        g(30, &f(z));
        g(40, &f(alto));
        g(1, &ascii(&rotulo));
    }
    for l in lineas {
        if l.puntos.len() < 2 {
            continue;
        }
        // 8: polilinea 3D; 9: cerrada.
        g(0, "POLYLINE");
        g(8, "PD_LINEAS");
        g(66, "1");
        g(10, "0.0");
        g(20, "0.0");
        g(30, "0.0");
        g(70, if l.cerrada { "9" } else { "8" });
        for p in &l.puntos {
            g(0, "VERTEX");
            g(8, "PD_LINEAS");
            g(10, &f(p.este));
            g(20, &f(p.norte));
            g(30, &f(p.cota.unwrap_or(0.0)));
            g(70, "32");
        }
        g(0, "SEQEND");
        g(8, "PD_LINEAS");
    }
    if !perfiles.is_empty() {
        perfiles_en_dxf(&mut g, puntos, perfiles, alto, &f, &ascii);
    }
    g(0, "ENDSEC");
    g(0, "EOF");
    s
}

/// Lo de `PD_PERFIL` de [`exportar_dxf`].
fn perfiles_en_dxf(
    g: &mut impl FnMut(i32, &str),
    puntos: &[Punto],
    perfiles: &[PerfilEnDxf],
    alto: f64,
    f: &impl Fn(f64) -> String,
    ascii: &impl Fn(&str) -> String,
) {
    const CAPA: &str = "PD_PERFIL";
    let texto = |g: &mut dyn FnMut(i32, &str), x: f64, y: f64, t: &str, giro: f64| {
        g(0, "TEXT");
        g(8, CAPA);
        g(10, &f(x));
        g(20, &f(y));
        g(30, "0.0");
        g(40, &f(alto));
        g(1, &ascii(t));
        if giro != 0.0 {
            g(50, &f(giro));
        }
    };
    let linea = |g: &mut dyn FnMut(i32, &str), x0: f64, y0: f64, x1: f64, y1: f64| {
        g(0, "LINE");
        g(8, CAPA);
        g(10, &f(x0));
        g(20, &f(y0));
        g(30, "0.0");
        g(11, &f(x1));
        g(21, &f(y1));
        g(31, "0.0");
    };
    let e1 = puntos
        .iter()
        .map(|p| p.este)
        .fold(f64::NEG_INFINITY, f64::max);
    let e0 = puntos.iter().map(|p| p.este).fold(f64::INFINITY, f64::min);
    let (e0, e1) = if puntos.is_empty() {
        (0.0, 0.0)
    } else {
        (e0, e1)
    };
    let x0 = e1 + ((e1 - e0) * 0.1).max(10.0);
    let mut cursor = if puntos.is_empty() {
        0.0
    } else {
        puntos
            .iter()
            .map(|p| p.norte)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    for pe in perfiles {
        let p = &pe.perfil;
        let cotas: Vec<f64> = p.vertices.iter().filter_map(|v| v.cota()).collect();
        if cotas.is_empty() {
            continue;
        }
        let base = cotas.iter().copied().fold(f64::INFINITY, f64::min).floor();
        let maxima = cotas.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let alto3 = (maxima - base) * pe.exageracion;
        let y0 = cursor - alto3 - 3.0 * alto;
        let xy = |v: &perfil::Vertice| {
            (
                x0 + v.progresiva,
                y0 + (v.cota().unwrap_or(base) - base) * pe.exageracion,
            )
        };
        let titulo = format!(
            "{} - V {}",
            pe.titulo,
            perfil::texto_de_exageracion(pe.exageracion).replace('×', "x")
        );
        texto(g, x0, y0 + alto3 + 2.0 * alto, &titulo, 0.0);
        linea(g, x0, y0, x0 + p.planta(), y0);
        texto(g, x0 - 6.0 * alto, y0, &cuentas_metros(base, 2), 0.0);
        // El terreno: una polilinea por cada trozo seguido con Z.
        for t in p.trozos_con_z() {
            if t.len() < 2 {
                continue;
            }
            for (c, v) in [
                (0, "POLYLINE"),
                (8, CAPA),
                (66, "1"),
                (10, "0.0"),
                (20, "0.0"),
                (30, "0.0"),
                (70, "0"),
            ] {
                g(c, v);
            }
            for v in t {
                let (x, y) = xy(v);
                g(0, "VERTEX");
                g(8, CAPA);
                g(10, &f(x));
                g(20, &f(y));
                g(30, "0.0");
            }
            g(0, "SEQEND");
            g(8, CAPA);
        }
        for v in &p.vertices {
            let x = x0 + v.progresiva;
            texto(
                g,
                x + alto * 0.4,
                y0 - alto * 0.5,
                &perfil::progresiva(v.progresiva, 2),
                270.0,
            );
            let Some(cota) = v.cota() else {
                texto(
                    g,
                    x + alto * 0.3,
                    y0 + alto * 0.5,
                    &format!("{} (sin Z)", v.punto.nombre),
                    90.0,
                );
                continue;
            };
            let (_, y) = xy(v);
            linea(g, x, y0, x, y);
            let rotulo = v
                .punto
                .texto_cota
                .clone()
                .unwrap_or_else(|| cuentas_metros(cota, 3));
            texto(
                g,
                x + alto * 0.3,
                y + alto * 0.5,
                &format!("{} {rotulo}", v.punto.nombre),
                0.0,
            );
        }
        for t in &p.tramos {
            let Some(pt) = perfil::texto_del_tramo(t, 2) else {
                continue;
            };
            if t.estado != perfil::Estado::Normal {
                continue;
            }
            let ((xa, ya), (xb, yb)) = (xy(&t.desde), xy(&t.hasta));
            texto(
                g,
                (xa + xb) / 2.0,
                (ya + yb) / 2.0 - 1.5 * alto,
                &pt.replace(' ', ""),
                0.0,
            );
        }
        cursor = y0 - 12.0 * alto;
    }
}

fn cuentas_metros(v: f64, decimales: usize) -> String {
    texto::con_decimales(v, decimales)
}

#[cfg(test)]
mod pruebas {
    //! `AvanceDelReplanteoTest.kt` y la parte de `LevantamientoTest.kt` que
    //! viaja y se exporta.
    use super::*;
    use crate::puntos;

    fn tmp(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-replanteo-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn juntar_es_conmutativo_e_idempotente_y_lo_quitado_tambien_viaja() {
        let tel = Avance::default()
            .marcar("A1", true, 10, "tel")
            .marcar("A2", true, 20, "tel");
        let tab = Avance::default()
            .marcar("A2", false, 30, "tab")
            .marcar("A3", true, 15, "tab");
        let ab = juntar(&tel, &tab);
        let ba = juntar(&tab, &tel);
        assert_eq!(ab, ba);
        assert_eq!(ab, juntar(&ab, &tab));
        assert!(ab.hecho("A1"));
        assert!(!ab.hecho("A2"), "la tableta lo quito despues");
        assert!(ab.hecho("A3"));
        assert_eq!(ab.ultimo_hecho(), Some("A3"));
        // A igualdad de hora, el aparato mayor.
        let m = |h, a: &str| Marca {
            hecho: h,
            cuando: 5,
            aparato: a.into(),
        };
        assert_eq!(gana(&m(true, "tab"), &m(false, "tel")), m(false, "tel"));
    }

    #[test]
    fn los_ajustes_van_enteros_el_mas_reciente() {
        let a = Avance {
            ajustes: Some(Ajustes {
                estacion: Some("ST1".into()),
                union: Union::Archivo,
                cuando: 5,
                aparato: "tel".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let b = Avance {
            ajustes: Some(Ajustes {
                estacion: Some("ST2".into()),
                union: Union::Toques,
                orden: vec!["A1".into(), "A3".into()],
                ejes: Some(Ejes::EN),
                cuando: 9,
                aparato: "tab".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let j = juntar(&a, &b);
        assert_eq!(j.ajustes.as_ref().unwrap().estacion.as_deref(), Some("ST2"));
        assert_eq!(j.ajustes.as_ref().unwrap().orden, ["A1", "A3"]);
        assert_eq!(j, juntar(&b, &a));
        assert_eq!(a.ajustes, juntar(&a, &Avance::default()).ajustes);
    }

    #[test]
    fn ida_y_vuelta_por_el_texto_y_lo_que_no_se_conoce_se_conserva() {
        let a = Avance {
            marcas: BTreeMap::from([
                (
                    "B".to_string(),
                    Marca {
                        hecho: true,
                        cuando: 2,
                        aparato: "tel".into(),
                    },
                ),
                (
                    "A".to_string(),
                    Marca {
                        hecho: false,
                        cuando: 3,
                        aparato: String::new(),
                    },
                ),
            ]),
            ajustes: Some(Ajustes {
                estacion: Some("ST1".into()),
                atras: Some("-".into()),
                union: Union::Toques,
                orden: vec!["A".into(), "B".into()],
                ejes: Some(Ejes::NE),
                sistema: Some("WGS84.UTM-19S".into()),
                cuando: 7,
                aparato: "tel".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let t = a_texto(&a, None);
        assert_eq!(de_texto(&t).as_ref(), Some(&a));
        assert!(t.find("\"A\"") < t.find("\"B\""), "ordenados por nombre");
        assert!(t.ends_with("}\n"));
        let con_otra = format!(
            "{},\n  \"del_pc\": {{\"x\": 1}}\n}}\n",
            t.trim_end().strip_suffix('}').unwrap().trim_end()
        );
        let otra = de_texto(&con_otra).unwrap();
        let vuelta = a_texto(
            &otra.marcar("C", true, 9, "tel"),
            Json::analizar(&con_otra).as_ref(),
        );
        assert!(vuelta.contains("del_pc"), "{vuelta}");
        assert!(de_texto("{no es json").is_none(), "roto");
    }

    /// El texto, byte a byte como lo escribe kotlinx en el movil (el
    /// ejemplo de `docs/replanteo-que-viaja.md`).
    #[test]
    fn se_escribe_como_el_movil() {
        let a = Avance::default()
            .marcar("A1", true, 1_793_582_613_265, "tel")
            .con_tomado(Tomado {
                id: "a1b2c3d4e5f6".into(),
                nombre: "L1".into(),
                norte: "1002.013".into(),
                este: "1003.020".into(),
                cota: Some("100.010".into()),
                codigo: "BORDE".into(),
                de: Some("A1".into()),
                cuando: 1_793_582_613_265,
                aparato: "tel".into(),
                borrado: false,
            })
            .con_linea(Linea {
                id: "0f1e2d3c4b5a".into(),
                puntos: vec!["L1".into(), "L2".into()],
                cerrada: true,
                cuando: 1,
                aparato: String::new(),
                borrada: false,
                perfil: None,
            });
        let mut a = a;
        a.ajustes = Some(Ajustes {
            por_codigo: BTreeMap::from([("BORDE".to_string(), false)]),
            cuando: 3,
            ..Default::default()
        });
        let esperado = "{\n  \"version\": 1,\n  \"puntos\": [\n    {\n      \"nombre\": \"A1\",\n      \"hecho\": true,\n      \"cuando\": 1793582613265,\n      \"aparato\": \"tel\"\n    }\n  ],\n  \"ajustes\": {\n    \"union\": \"no\",\n    \"por_codigo\": [\n      {\n        \"codigo\": \"BORDE\",\n        \"cerrada\": false\n      }\n    ],\n    \"cuando\": 3\n  },\n  \"tomados\": [\n    {\n      \"id\": \"a1b2c3d4e5f6\",\n      \"nombre\": \"L1\",\n      \"n\": \"1002.013\",\n      \"e\": \"1003.020\",\n      \"z\": \"100.010\",\n      \"codigo\": \"BORDE\",\n      \"de\": \"A1\",\n      \"cuando\": 1793582613265,\n      \"aparato\": \"tel\"\n    }\n  ],\n  \"lineas\": [\n    {\n      \"id\": \"0f1e2d3c4b5a\",\n      \"puntos\": [\n        \"L1\",\n        \"L2\"\n      ],\n      \"cerrada\": true,\n      \"cuando\": 1\n    }\n  ]\n}\n";
        assert_eq!(a_texto(&a, None), esperado);
        // Sin nada, la lista de puntos vacia.
        assert_eq!(
            a_texto(&Avance::default(), None),
            "{\n  \"version\": 1,\n  \"puntos\": []\n}\n"
        );
    }

    #[test]
    fn guardar_junta_con_lo_que_hay_y_no_pisa_un_json_roto() {
        let dir = tmp("guardar");
        let f = dir.join("pins/draw/anot-x.replanteo.json");
        guardar(&f, &Avance::default().marcar("A1", true, 10, "tel")).unwrap();
        // Mientras tanto llego lo del otro aparato.
        guardar(&f, &Avance::default().marcar("A2", true, 11, "tab")).unwrap();
        let r = guardar(&f, &Avance::default().marcar("A1", false, 12, "tel")).unwrap();
        assert!(!r.hecho("A1"));
        assert!(r.hecho("A2"));
        assert_eq!(r, leer(&f));
        let viejo = std::time::SystemTime::now() - std::time::Duration::from_secs(10);
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(viejo)
            .unwrap();
        guardar(&f, &Avance::default().marcar("A2", true, 11, "tab")).unwrap();
        assert_eq!(
            std::fs::metadata(&f).unwrap().modified().unwrap(),
            viejo,
            "sin cambios no se reescribe"
        );
        std::fs::write(&f, "{roto").unwrap();
        guardar(&f, &Avance::default().marcar("A3", true, 13, "tel")).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "{roto");
        // Al llegar de otro aparato, se junta.
        let aqui = a_texto(&Avance::default().marcar("A1", true, 20, "tel"), None);
        let llega = a_texto(&Avance::default().marcar("A2", true, 21, "tab"), None);
        let junto = de_texto(&al_llegar(&aqui, &llega).unwrap()).unwrap();
        assert!(junto.hecho("A1") && junto.hecho("A2"));
        assert!(al_llegar("{roto", &llega).is_none());
        // Sin mensaje, fuera de pins/draw (no viaja).
        let suelto = archivo_suelto(&dir, "/cache/zip/abc/puntos obra.csv");
        assert!(suelto.to_string_lossy().contains("replanteo"));
        assert!(
            suelto
                .to_string_lossy()
                .ends_with("-puntosobra.csv.replanteo.json")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exportar_el_avance_en_csv_con_el_estado_y_la_hora() {
        let l = puntos::leer(
            "ST1,5000.000,3000.000,250.000,EST\nA1,5010.000,3010.000,251.250,\"Eje, norte\"\nA2,4990.000,3010.000,,Replanteo\n",
            None,
        );
        let a = Avance::default().marcar("A1", true, 1_800_000_000_000, "tel");
        let csv = exportar_csv(&l.puntos, &a, 0, "hecho", "falta");
        let lineas: Vec<&str> = csv.trim_end().lines().collect();
        assert_eq!(
            lineas[0],
            "Punto,Norte,Este,Cota,Descripcion,Estado,Marcado"
        );
        assert_eq!(lineas[1], "ST1,5000.000,3000.000,250.000,EST,falta,");
        assert_eq!(
            lineas[2],
            "A1,5010.000,3010.000,251.250,\"Eje, norte\",hecho,2027-01-15 08:00:00"
        );
        assert_eq!(lineas[3], "A2,4990.000,3010.000,,Replanteo,falta,");
    }

    #[test]
    fn lo_tomado_y_las_lineas_viajan_y_se_juntan_lo_borrado_tambien() {
        let t1 = Tomado {
            id: "aaaaaaaaaaaa".into(),
            nombre: "L1".into(),
            norte: "1002.013".into(),
            este: "1003.020".into(),
            cota: Some("100.010".into()),
            codigo: "BORDE".into(),
            de: Some("P1".into()),
            cuando: 10,
            aparato: "tel".into(),
            borrado: false,
        };
        let t2 = Tomado {
            id: "bbbbbbbbbbbb".into(),
            nombre: "L2".into(),
            norte: "1004.000".into(),
            este: "1003.000".into(),
            cota: None,
            codigo: "BORDE".into(),
            de: None,
            cuando: 11,
            aparato: "tab".into(),
            borrado: false,
        };
        let l = Linea {
            id: "cccccccccccc".into(),
            puntos: vec!["L1".into(), "L2".into()],
            cerrada: false,
            cuando: 12,
            aparato: "tel".into(),
            borrada: false,
            perfil: None,
        };
        let tel = Avance::default().con_tomado(t1.clone()).con_linea(l);
        let tab = Avance::default().con_tomado(t2).con_tomado(Tomado {
            borrado: true,
            cuando: 20,
            aparato: "tab".into(),
            ..t1
        });
        let j = juntar(&tel, &tab);
        assert_eq!(j, juntar(&tab, &tel));
        assert_eq!(
            j.vivos()
                .iter()
                .map(|t| t.nombre.as_str())
                .collect::<Vec<_>>(),
            ["L2"]
        );
        assert_eq!(j.lineas_vivas().len(), 1);
        // Ida y vuelta, con las cifras como se escribieron.
        assert_eq!(de_texto(&a_texto(&j, None)).as_ref(), Some(&j));
        let t = a_texto(&tel, None);
        assert!(
            t.contains("\"n\": \"1002.013\"") && t.contains("\"de\": \"P1\""),
            "{t}"
        );
        // Una cifra escrita como numero por otro programa tambien se lee.
        let del_pc = de_texto(r#"{"version":1,"tomados":[{"id":"x1","nombre":"L9","n":1000.5,"e":2000.25,"cuando":3}]}"#).unwrap();
        let v = del_pc.vivos();
        assert_eq!(v[0].norte, "1000.5");
        let p = v[0].como_punto(0).unwrap();
        assert_eq!(p.norte, 1000.5);
        assert!(p.tomado);
        // Los ajustes con la union por codigo.
        let aj = Avance {
            ajustes: Some(Ajustes {
                por_codigo: BTreeMap::from([("BORDE".to_string(), true)]),
                cuando: 1,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(de_texto(&a_texto(&aj, None)), Some(aj));
    }

    #[test]
    fn exportar_pnezd_y_dxf() {
        let mk = |n: &str, norte: f64, este: f64, cota: Option<f64>, d: &str| Punto {
            nombre: n.into(),
            norte,
            este,
            cota,
            descripcion: d.into(),
            texto_norte: format!("{norte:?}"),
            texto_este: format!("{este:?}"),
            texto_cota: cota.map(|c| format!("{c:?}")),
            linea: 0,
            tomado: false,
        };
        let ps = vec![
            mk("P1", 1002.0, 1003.0, Some(100.0), "Replanteo"),
            Punto {
                tomado: true,
                texto_norte: "1002.010".into(),
                texto_este: "1003.020".into(),
                ..mk("L1", 1002.01, 1003.02, None, "Borde, losa")
            },
        ];
        let csv = exportar_pnezd(&ps);
        assert_eq!(
            csv,
            "P1,1002.0,1003.0,100.0,Replanteo\nL1,1002.010,1003.020,,Borde  losa\n"
        );
        // Y se lee de vuelta como PNEZD.
        let nombres: Vec<String> = puntos::leer(&csv, None)
            .puntos
            .into_iter()
            .map(|p| p.nombre)
            .collect();
        assert_eq!(nombres, ["P1", "L1"]);
        let dxf = exportar_dxf(
            &ps,
            &[Trazada {
                id: "x".into(),
                puntos: ps.clone(),
                cerrada: false,
                codigo: None,
            }],
            0.25,
            &[],
        );
        let lineas: Vec<&str> = dxf.lines().collect();
        assert!(dxf.starts_with("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n"));
        assert!(dxf.trim_end().ends_with("0\nEOF"));
        assert_eq!(lineas.iter().filter(|l| **l == "POINT").count(), 2);
        assert_eq!(lineas.iter().filter(|l| **l == "POLYLINE").count(), 1);
        assert_eq!(lineas.iter().filter(|l| **l == "VERTEX").count(), 2);
        for c in ["PD_DISENO", "PD_LEVANTAMIENTO", "PD_TEXTOS", "PD_LINEAS"] {
            assert!(lineas.contains(&c), "la capa {c}");
        }
        // El punto tomado, en su capa, con X = este e Y = norte.
        let i = (0..lineas.len())
            .find(|&i| lineas[i] == "POINT" && lineas[i + 2] == "PD_LEVANTAMIENTO")
            .unwrap();
        assert_eq!(lineas[i + 4], "1003.0200");
        assert_eq!(lineas[i + 6], "1002.0100");
        assert!(
            dxf.chars().all(|c| (c as u32) <= 126),
            "sin nada fuera del ASCII"
        );
        // Lo de fuera del ASCII, como lo escribe AutoCAD.
        let con_acento = exportar_dxf(&[mk("Ñ1", 0.0, 0.0, None, "")], &[], 0.25, &[]);
        assert!(con_acento.contains("\\U+00D11"), "{con_acento}");
    }

    /// `PerfilDelReplanteoTest.kt`: lo del perfil viaja en el
    /// `.replanteo.json` sin romper lo de antes.
    #[test]
    fn lo_del_perfil_viaja_en_el_replanteo_json_sin_romper_lo_de_antes() {
        let g = Guardado {
            exageracion: 5.0,
            invertido: true,
            suave: 3.0,
            fuerte: 8.0,
        };
        let avance = Avance {
            ajustes: Some(Ajustes {
                perfil: Some(Guardado {
                    exageracion: perfil::AUTO,
                    ..Default::default()
                }),
                cuando: 3,
                ..Default::default()
            }),
            ..Default::default()
        }
        .con_linea(Linea {
            id: "l1".into(),
            puntos: vec!["A".into(), "B".into()],
            cuando: 5,
            perfil: Some(g),
            ..Default::default()
        });
        let t = a_texto(&avance, None);
        assert!(t.contains("\"perfil\""), "{t}");
        assert!(t.contains("\"invertido\": true"), "{t}");
        assert!(t.contains("\"exageracion\": 5.0"), "como kotlinx: {t}");
        assert_eq!(de_texto(&t).as_ref(), Some(&avance));
        // Uno de antes (sin perfil) se lee igual, y uno sin perfil no lo
        // escribe.
        let viejo = r#"{"version":1,"lineas":[{"id":"l1","puntos":["A","B"],"cuando":5}],"ajustes":{"union":"no","cuando":1}}"#;
        let leido = de_texto(viejo).unwrap();
        assert!(leido.lineas["l1"].perfil.is_none());
        assert!(leido.ajustes.as_ref().unwrap().perfil.is_none());
        assert!(!a_texto(&leido, None).contains("perfil"));
        // Umbrales sin sentido se arreglan al leer; lo que falta, por
        // defecto.
        let raro = de_texto(r#"{"lineas":[{"id":"x","puntos":[],"perfil":{"suave":9,"fuerte":2,"exageracion":-1}}]}"#)
            .unwrap()
            .lineas["x"]
            .perfil
            .unwrap();
        assert_eq!(raro.exageracion, perfil::AUTO);
        assert!(raro.fuerte > raro.suave);
        // Y se junta como la linea: gana la mas reciente.
        let mut otro = avance.clone();
        let l = otro.lineas.get_mut("l1").unwrap();
        l.perfil = Some(Guardado {
            exageracion: 10.0,
            ..g
        });
        l.cuando = 9;
        assert_eq!(
            juntar(&avance, &otro).lineas["l1"]
                .perfil
                .unwrap()
                .exageracion,
            10.0
        );
    }

    /// `PerfilDelReplanteoTest.kt`: el DXF con el perfil en su capa, fuera
    /// del plano.
    #[test]
    fn el_dxf_con_el_perfil_en_su_capa_fuera_del_plano() {
        use crate::perfil::pruebas::{a, b, c, e};
        let ps = vec![a(), b(), c()];
        let pe = PerfilEnDxf {
            titulo: "A – C".into(),
            perfil: perfil::de(&[a(), b(), e(), c()], false),
            exageracion: 5.0,
        };
        let dxf = exportar_dxf(&ps, &[], 0.25, std::slice::from_ref(&pe));
        let l: Vec<&str> = dxf.lines().collect();
        assert!(l.contains(&"PD_PERFIL"));
        assert_eq!(l.iter().filter(|x| **x == "LAYER").count() - 1, 5);
        // El terreno se corta en E (sin Z): dos trozos, y solo el de A–B
        // tiene dos puntos.
        let polilineas = (0..l.len())
            .filter(|&i| l[i] == "POLYLINE" && l[i + 2] == "PD_PERFIL")
            .count();
        assert_eq!(polilineas, 1);
        assert!(l.contains(&"+5.00%"), "{dxf}");
        assert!(l.iter().any(|x| x.starts_with("E (sin Z)")));
        assert!(
            l.iter().any(|x| x.starts_with("A \\U+2013 C - V x5")),
            "{dxf}"
        );
        // A la derecha de todo el plano (el este mayor es 2030).
        let i = (0..l.len())
            .find(|&i| l[i] == "LINE" && l[i + 2] == "PD_PERFIL")
            .unwrap();
        assert!(l[i + 4].parse::<f64>().unwrap() > 2030.0);
        assert!(
            dxf.chars().all(|c| (c as u32) <= 126),
            "sin caracteres fuera del ASCII"
        );
        // Sin perfiles, como antes.
        assert!(
            !exportar_dxf(&ps, &[], 0.25, &[])
                .lines()
                .any(|x| x == "PD_PERFIL")
        );
    }
}
