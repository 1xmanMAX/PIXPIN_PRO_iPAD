//! JSON minimo (escribir y leer) y el paso del modelo a JSON, con claves en espanol.
//!
//! Se hace a mano para que el nucleo no dependa de nada; el lector de JSON sirve a la herramienta
//! de comparacion y a las pruebas.

use std::fmt::Write;

use crate::modelo::*;
use crate::tiempo::{Fecha, FechaHora};

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Nulo,
    Logico(bool),
    Numero(f64),
    Entero(i64),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

impl Json {
    pub fn objeto() -> Json {
        Json::Objeto(Vec::new())
    }

    /// Agrega una clave a un objeto (no hace nada si no lo es).
    pub fn con(mut self, clave: &str, valor: impl Into<Json>) -> Json {
        if let Json::Objeto(v) = &mut self {
            v.push((clave.to_string(), valor.into()));
        }
        self
    }

    pub fn get(&self, clave: &str) -> Option<&Json> {
        match self {
            Json::Objeto(v) => v.iter().find(|(k, _)| k == clave).map(|(_, x)| x),
            _ => None,
        }
    }

    pub fn lista(&self) -> &[Json] {
        match self {
            Json::Lista(v) => v,
            _ => &[],
        }
    }

    pub fn texto(&self) -> Option<&str> {
        match self {
            Json::Texto(s) => Some(s),
            _ => None,
        }
    }

    pub fn numero(&self) -> Option<f64> {
        match self {
            Json::Numero(n) => Some(*n),
            Json::Entero(n) => Some(*n as f64),
            _ => None,
        }
    }

    pub fn logico(&self) -> Option<bool> {
        match self {
            Json::Logico(b) => Some(*b),
            _ => None,
        }
    }

    pub fn es_nulo(&self) -> bool {
        matches!(self, Json::Nulo)
    }

    pub fn escribir(&self) -> String {
        let mut s = String::new();
        self.a(&mut s);
        s
    }

    fn a(&self, s: &mut String) {
        match self {
            Json::Nulo => s.push_str("null"),
            Json::Logico(b) => s.push_str(if *b { "true" } else { "false" }),
            Json::Entero(n) => {
                let _ = write!(s, "{n}");
            }
            // Los no finitos no existen en JSON: van como nulos.
            Json::Numero(n) if !n.is_finite() => s.push_str("null"),
            Json::Numero(n) => {
                let ini = s.len();
                let _ = write!(s, "{n}");
                if !s[ini..].contains(['.', 'e', 'E']) {
                    s.push_str(".0");
                }
            }
            Json::Texto(t) => cadena(t, s),
            Json::Lista(v) => {
                s.push('[');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    x.a(s);
                }
                s.push(']');
            }
            Json::Objeto(v) => {
                s.push('{');
                for (i, (k, x)) in v.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    cadena(k, s);
                    s.push(':');
                    x.a(s);
                }
                s.push('}');
            }
        }
    }

    /// Lee un texto JSON. `None` si no es valido.
    pub fn leer(texto: &str) -> Option<Json> {
        let mut l = LectorJson {
            b: texto.as_bytes(),
            i: 0,
            nivel: 0,
        };
        let v = l.valor()?;
        l.blancos();
        (l.i == l.b.len()).then_some(v)
    }
}

fn cadena(t: &str, s: &mut String) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c => s.push(c),
        }
    }
    s.push('"');
}

struct LectorJson<'a> {
    b: &'a [u8],
    i: usize,
    nivel: usize,
}

impl LectorJson<'_> {
    fn blancos(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    fn valor(&mut self) -> Option<Json> {
        self.blancos();
        match *self.b.get(self.i)? {
            b'n' => self.palabra("null", Json::Nulo),
            b't' => self.palabra("true", Json::Logico(true)),
            b'f' => self.palabra("false", Json::Logico(false)),
            b'"' => self.cadena().map(Json::Texto),
            b'[' => {
                self.entrar()?;
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.blancos();
                    if self.b.get(self.i) == Some(&b']') {
                        self.i += 1;
                        break;
                    }
                    if !v.is_empty() {
                        self.come(b',')?;
                    }
                    v.push(self.valor()?);
                }
                self.nivel -= 1;
                Some(Json::Lista(v))
            }
            b'{' => {
                self.entrar()?;
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.blancos();
                    if self.b.get(self.i) == Some(&b'}') {
                        self.i += 1;
                        break;
                    }
                    if !v.is_empty() {
                        self.come(b',')?;
                        self.blancos();
                    }
                    let k = self.cadena()?;
                    self.blancos();
                    self.come(b':')?;
                    v.push((k, self.valor()?));
                }
                self.nivel -= 1;
                Some(Json::Objeto(v))
            }
            _ => {
                let ini = self.i;
                while self
                    .b
                    .get(self.i)
                    .is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'))
                {
                    self.i += 1;
                }
                let t = std::str::from_utf8(&self.b[ini..self.i]).ok()?;
                if let Ok(n) = t.parse::<i64>() {
                    return Some(Json::Entero(n));
                }
                t.parse::<f64>().ok().map(Json::Numero)
            }
        }
    }

    fn entrar(&mut self) -> Option<()> {
        self.nivel += 1;
        (self.nivel < 200).then_some(())
    }

    fn come(&mut self, c: u8) -> Option<()> {
        (self.b.get(self.i) == Some(&c)).then(|| self.i += 1)
    }

    fn palabra(&mut self, p: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(p.as_bytes()).then(|| {
            self.i += p.len();
            v
        })
    }

    fn cadena(&mut self) -> Option<String> {
        self.come(b'"')?;
        let mut s = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex4()?;
                            // Par sustituto.
                            if (0xD800..0xDC00).contains(&u) && self.b[self.i..].starts_with(b"\\u")
                            {
                                self.i += 2;
                                let bajo = self.hex4()?;
                                u = 0x10000
                                    + ((u - 0xD800) << 10)
                                    + (bajo.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            char::from_u32(u).unwrap_or('\u{FFFD}')
                        }
                        otro => otro as char,
                    };
                    let mut buf = [0u8; 4];
                    s.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                c => s.push(c),
            }
        }
        String::from_utf8(s).ok()
    }

    fn hex4(&mut self) -> Option<u32> {
        let t = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(t, 16).ok()
    }
}

impl From<bool> for Json {
    fn from(v: bool) -> Json {
        Json::Logico(v)
    }
}
impl From<i32> for Json {
    fn from(v: i32) -> Json {
        Json::Entero(v as i64)
    }
}
impl From<u32> for Json {
    fn from(v: u32) -> Json {
        Json::Entero(v as i64)
    }
}
impl From<f64> for Json {
    fn from(v: f64) -> Json {
        Json::Numero(v)
    }
}
impl From<&str> for Json {
    fn from(v: &str) -> Json {
        Json::Texto(v.to_string())
    }
}
impl From<String> for Json {
    fn from(v: String) -> Json {
        Json::Texto(v)
    }
}
impl From<&String> for Json {
    fn from(v: &String) -> Json {
        Json::Texto(v.clone())
    }
}
impl From<FechaHora> for Json {
    fn from(v: FechaHora) -> Json {
        Json::Texto(v.to_string())
    }
}
impl From<Fecha> for Json {
    fn from(v: Fecha) -> Json {
        Json::Texto(v.to_string())
    }
}
impl From<Duracion> for Json {
    fn from(d: Duracion) -> Json {
        let j = Json::objeto()
            .con("valor", d.valor)
            .con("unidad", d.unidad.sigla());
        if d.estimada {
            j.con("estimada", true)
        } else {
            j
        }
    }
}
impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(v: Option<T>) -> Json {
        v.map_or(Json::Nulo, Into::into)
    }
}
impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(v: Vec<T>) -> Json {
        Json::Lista(v.into_iter().map(Into::into).collect())
    }
}

fn tramos(t: &[Tramo]) -> Json {
    Json::Lista(
        t.iter()
            .map(|x| {
                Json::Lista(vec![
                    Json::Entero(x.desde as i64),
                    Json::Entero(x.hasta as i64),
                ])
            })
            .collect(),
    )
}

fn semana(s: &Semana) -> Json {
    Json::Lista(
        s.iter()
            .map(|d| match d {
                Dia::Laborable(t) => Json::objeto()
                    .con("tipo", "laborable")
                    .con("tramos", tramos(t)),
                Dia::NoLaborable => Json::objeto().con("tipo", "no_laborable"),
                Dia::Heredado => Json::objeto().con("tipo", "heredado"),
            })
            .collect(),
    )
}

fn campos(c: &[Campo]) -> Json {
    Json::Objeto(
        c.iter()
            .map(|c| {
                let v = match &c.valor {
                    Valor::Texto(s) => Json::from(s),
                    Valor::Numero(n) | Valor::Costo(n) => Json::from(*n),
                    Valor::Fecha(f) => Json::from(*f),
                    Valor::SiNo(b) => Json::from(*b),
                    Valor::Duracion(d) => Json::from(*d),
                };
                (c.nombre.clone(), v)
            })
            .collect(),
    )
}

fn vinculo(v: &Vinculo) -> Json {
    Json::objeto()
        .con("predecesora", v.predecesora)
        .con("tipo", v.tipo.sigla())
        .con("posposicion", v.posposicion)
}

fn tarea(t: &Tarea) -> Json {
    if t.nula {
        return Json::objeto()
            .con("uid", t.uid)
            .con("id", t.id)
            .con("nula", true);
    }
    Json::objeto()
        .con("uid", t.uid)
        .con("id", t.id)
        .con("nombre", &t.nombre)
        .con("edt", t.edt.clone())
        .con("numero_esquema", t.numero_esquema.clone())
        .con("nivel", t.nivel)
        .con("madre", t.madre)
        .con("inicio", t.inicio)
        .con("fin", t.fin)
        .con("duracion", t.duracion)
        .con("trabajo", t.trabajo)
        .con("inicio_real", t.inicio_real)
        .con("fin_real", t.fin_real)
        .con("inicio_temprano", t.inicio_temprano)
        .con("fin_temprano", t.fin_temprano)
        .con("inicio_tardio", t.inicio_tardio)
        .con("fin_tardio", t.fin_tardio)
        .con("porcentaje", t.porcentaje)
        .con("porcentaje_trabajo", t.porcentaje_trabajo)
        .con("hito", t.hito)
        .con("resumen", t.resumen)
        .con("critica", t.critica)
        .con("activa", t.activa)
        .con("manual", t.manual)
        .con("nula", false)
        .con("subproyecto", t.subproyecto)
        .con("externa", t.externa)
        .con("holgura_total", t.holgura_total)
        .con("holgura_libre", t.holgura_libre)
        .con("costo", t.costo)
        .con("costo_real", t.costo_real)
        .con("costo_fijo", t.costo_fijo)
        .con("restriccion", t.restriccion.clave())
        .con("fecha_restriccion", t.fecha_restriccion)
        .con("fecha_limite", t.fecha_limite)
        .con("prioridad", t.prioridad)
        .con("calendario", t.calendario)
        .con("notas", t.notas.clone())
        .con("hipervinculo", t.hipervinculo.clone())
        .con(
            "lineas_base",
            Json::Lista(
                t.lineas_base
                    .iter()
                    .map(|l| {
                        Json::objeto()
                            .con("numero", l.numero as i32)
                            .con("inicio", l.inicio)
                            .con("fin", l.fin)
                            .con("duracion", l.duracion)
                            .con("trabajo", l.trabajo)
                            .con("costo", l.costo)
                    })
                    .collect(),
            ),
        )
        .con("campos", campos(&t.campos))
        .con(
            "predecesoras",
            Json::Lista(t.predecesoras.iter().map(vinculo).collect()),
        )
}

fn recurso(r: &Recurso) -> Json {
    Json::objeto()
        .con("uid", r.uid)
        .con("id", r.id)
        .con("nombre", &r.nombre)
        .con("tipo", r.tipo.clave())
        .con("iniciales", r.iniciales.clone())
        .con("grupo", r.grupo.clone())
        .con("correo", r.correo.clone())
        .con("etiqueta_material", r.etiqueta_material.clone())
        .con("codigo", r.codigo.clone())
        .con("capacidad", r.capacidad)
        .con("tasa", r.tasa)
        .con("tasa_extra", r.tasa_extra)
        .con("costo_por_uso", r.costo_por_uso)
        .con("costo", r.costo)
        .con("trabajo", r.trabajo)
        .con("calendario", r.calendario)
        .con("notas", r.notas.clone())
        .con("campos", campos(&r.campos))
}

fn asignacion(a: &Asignacion) -> Json {
    Json::objeto()
        .con("uid", a.uid)
        .con("tarea", a.tarea)
        .con("recurso", a.recurso)
        .con("unidades", a.unidades)
        .con("trabajo", a.trabajo)
        .con("trabajo_real", a.trabajo_real)
        .con("trabajo_restante", a.trabajo_restante)
        .con("costo", a.costo)
        .con("costo_real", a.costo_real)
        .con("inicio", a.inicio)
        .con("fin", a.fin)
        .con("notas", a.notas.clone())
        .con("campos", campos(&a.campos))
}

fn calendario(c: &Calendario) -> Json {
    Json::objeto()
        .con("uid", c.uid)
        .con("nombre", &c.nombre)
        .con("base", c.base)
        .con("recurso", c.recurso)
        .con("semana", semana(&c.semana))
        .con(
            "excepciones",
            Json::Lista(
                c.excepciones
                    .iter()
                    .map(|e| {
                        Json::objeto()
                            .con("nombre", e.nombre.clone())
                            .con("desde", e.desde)
                            .con("hasta", e.hasta)
                            .con("laborable", e.laborable())
                            .con("tramos", tramos(&e.tramos))
                            .con("periodica", e.periodica)
                    })
                    .collect(),
            ),
        )
        .con(
            "semanas",
            Json::Lista(
                c.semanas
                    .iter()
                    .map(|s| {
                        Json::objeto()
                            .con("nombre", s.nombre.clone())
                            .con("desde", s.desde)
                            .con("hasta", s.hasta)
                            .con("dias", semana(&s.dias))
                    })
                    .collect(),
            ),
        )
}

/// El proyecto entero como arbol JSON.
pub fn proyecto(p: &Proyecto) -> Json {
    let pr = &p.propiedades;
    let propiedades = Json::objeto()
        .con("titulo", pr.titulo.clone())
        .con("asunto", pr.asunto.clone())
        .con("autor", pr.autor.clone())
        .con("empresa", pr.empresa.clone())
        .con("responsable", pr.responsable.clone())
        .con("comentarios", pr.comentarios.clone())
        .con("categoria", pr.categoria.clone())
        .con("palabras_clave", pr.palabras_clave.clone())
        .con("inicio", pr.inicio)
        .con("fin", pr.fin)
        .con("fecha_estado", pr.fecha_estado)
        .con("creado", pr.creado)
        .con("guardado", pr.guardado)
        .con("minutos_por_dia", pr.conversion.minutos_dia)
        .con("minutos_por_semana", pr.conversion.minutos_semana)
        .con("dias_por_mes", pr.conversion.dias_mes)
        .con("moneda", pr.moneda.clone())
        .con("codigo_moneda", pr.codigo_moneda.clone())
        .con("calendario", pr.calendario)
        .con("origen", pr.origen.texto())
        .con("version_aplicacion", pr.version_aplicacion)
        .con("limite_critica", pr.limite_critica)
        .con("unidad_duracion", pr.unidad_duracion.sigla())
        .con("desde_el_comienzo", pr.desde_el_comienzo);
    Json::objeto()
        .con("propiedades", propiedades)
        .con("tareas", Json::Lista(p.tareas.iter().map(tarea).collect()))
        .con(
            "recursos",
            Json::Lista(p.recursos.iter().map(recurso).collect()),
        )
        .con(
            "asignaciones",
            Json::Lista(p.asignaciones.iter().map(asignacion).collect()),
        )
        .con(
            "calendarios",
            Json::Lista(p.calendarios.iter().map(calendario).collect()),
        )
        .con(
            "alias",
            Json::Lista(
                p.alias
                    .iter()
                    .map(|a| {
                        Json::objeto()
                            .con("entidad", a.entidad.clave())
                            .con("campo", &a.campo)
                            .con("alias", &a.alias)
                    })
                    .collect(),
            ),
        )
        .con(
            "avisos",
            Json::Lista(p.avisos.iter().map(Json::from).collect()),
        )
}

/// El proyecto entero como texto JSON.
pub fn a_json(p: &Proyecto) -> String {
    proyecto(p).escribir()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let j = Json::objeto()
            .con("a", 1)
            .con("b", 2.5)
            .con("c", "x\"\n\u{1}ñ")
            .con("d", Json::Lista(vec![Json::Nulo, true.into()]))
            .con("e", f64::NAN)
            .con("f", 8.0);
        let s = j.escribir();
        assert_eq!(
            s,
            "{\"a\":1,\"b\":2.5,\"c\":\"x\\\"\\n\\u0001ñ\",\"d\":[null,true],\"e\":null,\"f\":8.0}"
        );
        let v = Json::leer(&s).unwrap();
        assert_eq!(v.get("c").unwrap().texto(), Some("x\"\n\u{1}ñ"));
        assert_eq!(v.get("f").unwrap().numero(), Some(8.0));
        assert!(Json::leer("{\"a\":}").is_none());
        assert!(Json::leer(&"[".repeat(10_000)).is_none());
        assert_eq!(
            Json::leer("\"\\ud83d\\ude00\"").unwrap().texto(),
            Some("😀")
        );
    }
}
