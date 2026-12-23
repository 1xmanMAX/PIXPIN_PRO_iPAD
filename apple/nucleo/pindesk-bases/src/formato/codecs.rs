//! **Los tres codecs** (`Codecs.kt`): `basedatos`, `fila` y `pagina`. Lo que
//! no entienden lo conservan (`resto`, `resto_cabecera` y el `resto` de cada
//! registro) y lo vuelven a escribir en su sitio.

use std::collections::BTreeMap;

use super::codificacion::{self as cj, Ilegible, obj, s, st};
use super::documento::{self, DocumentoDeRegistros, Registro};
use crate::json::{self, Json, Objeto};
use crate::modelo::*;

/// Resultado de leer un documento. `crudas`: lineas conservadas sin entender.
#[derive(Clone, Debug, PartialEq)]
pub enum Lectura<T> {
    Ok { v: T, crudas: usize },
    NoEs(MotivoDeLectura),
}

impl<T> Lectura<T> {
    pub fn ok(self) -> Option<T> {
        match self {
            Lectura::Ok { v, .. } => Some(v),
            Lectura::NoEs(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivoDeLectura {
    SinCabecera,
    OtroDocumento,
}

// ───────────── Ayudas comunes ─────────────

fn con_k(k: &str, mut o: Objeto) -> Objeto {
    o.insert("k".into(), Json::texto(k));
    o
}

fn resto(original: &Objeto, reescrito: &Objeto) -> Option<Objeto> {
    json::resto_de(original, reescrito)
}

fn crudo(r: &Registro) -> RegistroCrudo {
    RegistroCrudo {
        linea: r.linea.clone(),
        k: Some(r.k.clone()),
        id: Some(r.id.clone()),
        ancla: None,
    }
}

fn con_resto(mut b: Bloque, resto: Option<Objeto>) -> Bloque {
    if !matches!(b.clase, ClaseBloque::Desconocido { .. }) {
        b.resto = resto;
    }
    b
}

fn registro_bloque(b: &Bloque) -> Objeto {
    json::mezclar_objeto(con_k("b", cj::bloque(b)), b.resto.as_ref())
}

/// Lee un registro `b`; `None` si no se puede (queda crudo).
fn bloque(r: &Registro) -> Option<Bloque> {
    let b = cj::bloque_de(&r.json).ok()?;
    if matches!(b.clase, ClaseBloque::Desconocido { .. }) {
        return Some(b);
    }
    let rs = resto(&r.json, &con_k("b", cj::bloque(&b)));
    Some(con_resto(b, rs))
}

fn cuerpo(mut bloques: Vec<Bloque>) -> Vec<Bloque> {
    ordenar_cuerpo(&mut bloques);
    bloques
}

fn mezclado(base: Objeto, resto: Option<&Objeto>) -> Objeto {
    json::mezclar_objeto(base, resto)
}

// ───────────── basedatos ─────────────

/// **Codec del documento `basedatos`** (§4.3): cabecera, propiedades `p`,
/// opciones `op`, vistas `v`, orden manual `vm`, plantillas `t` y reglas `r`.
pub mod basedatos {
    use super::*;

    pub const DOC: &str = "basedatos";

    pub fn leer(texto: &str, id: &IdBase, chat: &str) -> Lectura<Base> {
        let Some(d) = DocumentoDeRegistros::leer(texto) else {
            return Lectura::NoEs(MotivoDeLectura::SinCabecera);
        };
        if d.tipo() != Some(DOC) {
            return Lectura::NoEs(MotivoDeLectura::OtroDocumento);
        }
        let cab = &d.cabecera;
        let mut crudos: Vec<RegistroCrudo> = d.sueltas.clone();
        // Las propiedades en el orden de llegada (como el LinkedHashMap).
        let mut props: Vec<Propiedad> = Vec::new();
        let mut opciones: Vec<(&Registro, IdProp, Opcion)> = Vec::new();
        let mut vistas: Vec<Vista> = Vec::new();
        let mut manual: Vec<&Registro> = Vec::new();
        let mut plantillas = Vec::new();
        let mut reglas = Vec::new();
        for r in &d.registros {
            let leido = match r.k.as_str() {
                "p" => propiedad(&r.json).map(|p| match props.iter_mut().find(|x| x.id == p.id) {
                    Some(x) => *x = p,
                    None => props.push(p),
                }),
                "op" => opcion(&r.json).map(|(p, o)| opciones.push((r, p, o))),
                "v" => cj::vista_de(&r.json).map(|v| {
                    let rs = resto(&r.json, &registro_vista(&v));
                    let v = Vista { resto: rs, ..v };
                    match vistas.iter_mut().find(|x| x.id == v.id) {
                        Some(x) => *x = v,
                        None => vistas.push(v),
                    }
                }),
                "vm" => {
                    manual.push(r);
                    Ok(())
                }
                "t" => plantilla(&r.json).map(|t| plantillas.push(t)),
                "r" => regla(&r.json).map(|x| reglas.push(x)),
                _ => Err(Ilegible("k")),
            };
            if leido.is_err() {
                crudos.push(crudo(r));
            }
        }
        // Las opciones van con su propiedad (que tiene que existir y usar opciones).
        for (r, pid, o) in opciones {
            match props.iter_mut().find(|p| p.id == pid) {
                Some(Propiedad {
                    config: ConfigProp::Opciones(cfg),
                    ..
                }) => cfg.opciones.push(o),
                _ => crudos.push(crudo(r)),
            }
        }
        // El orden manual va con su vista: `id` = «<vista>:<fila>».
        for r in manual {
            let (vid, fila) = match r.id.split_once(':') {
                Some((v, f)) => (v, f),
                None => (r.id.as_str(), ""),
            };
            let o = r.json.get("o").and_then(Json::como_texto);
            let claves: Vec<&str> = r.json.keys().map(String::as_str).collect();
            let solo_esas =
                claves.len() == 3 && ["k", "id", "o"].iter().all(|c| r.json.contains_key(*c));
            let v = vistas.iter_mut().find(|v| v.id.0 == vid);
            match (v, o) {
                (Some(v), Some(o)) if !fila.is_empty() && solo_esas => {
                    v.manual.insert(IdFila::new(fila), Orden::new(o));
                }
                _ => crudos.push(crudo(r)),
            }
        }
        // Campo a campo: un campo con otra forma queda en el resto de la cabecera.
        let editores = cj::arreglo(cab, "editores")
            .ok()
            .flatten()
            .map(|l| l.iter().map(cj::cadena).collect::<Result<_, _>>())
            .and_then(Result::ok)
            .unwrap_or_default();
        let n_crudas = crudos.len();
        let mut base = Base {
            id: id.clone(),
            nombre: cj::texto_o_nulo(cab, "nombre")
                .ok()
                .flatten()
                .unwrap_or_default(),
            icono: cj::texto_o_nulo(cab, "icono").ok().flatten(),
            chat: chat.into(),
            propiedades: props,
            vistas,
            plantillas,
            reglas,
            dentro_de: cj::texto_o_nulo(cab, "dentroDe").ok().flatten().map(IdFila),
            permisos: Permisos {
                solo_lectura: cj::logico(cab, "soloLectura", false).unwrap_or(false),
                editores,
                propietario: cj::texto_o_nulo(cab, "propietario").ok().flatten(),
            },
            fuente: cj::texto_o_nulo(cab, "fuente").ok().flatten(),
            resto: crudos,
            resto_cabecera: None,
            formato: d.formato(),
            descripcion: cj::texto_o_nulo(cab, "desc").ok().flatten(),
            en_papelera: cj::largo(cab, "papelera").ok().flatten(),
        };
        base.resto_cabecera = resto(cab, &cabecera(&base));
        Lectura::Ok {
            v: base,
            crudas: n_crudas,
        }
    }

    pub fn escribir(b: &Base) -> String {
        let mut registros = Vec::new();
        for p in &b.propiedades {
            registros.push(mezclado(registro_propiedad(p), p.resto.as_ref()));
            if let Some(cfg) = p.opciones() {
                for o in &cfg.opciones {
                    registros.push(mezclado(registro_opcion(&p.id, o), o.resto.as_ref()));
                }
            }
        }
        for v in &b.vistas {
            registros.push(mezclado(registro_vista(v), v.resto.as_ref()));
            for (f, o) in &v.manual {
                registros.push(obj(vec![
                    ("id", st(&format!("{}:{}", v.id.0, f.0))),
                    ("k", st("vm")),
                    ("o", st(o.as_str())),
                ]));
            }
        }
        for t in &b.plantillas {
            registros.push(mezclado(registro_plantilla(t), t.resto.as_ref()));
        }
        for r in &b.reglas {
            registros.push(mezclado(registro_regla(r), r.resto.as_ref()));
        }
        let cab = mezclado(cabecera(b), b.resto_cabecera.as_ref());
        documento::escribir(&cab, &registros, &b.resto)
    }

    fn cabecera(b: &Base) -> Objeto {
        obj(vec![
            ("k", st("cab")),
            ("doc", st(DOC)),
            ("formato", Some(Json::entero(i64::from(b.formato)))),
            ("nombre", st(&b.nombre)),
            ("icono", s(b.icono.as_deref())),
            ("dentroDe", s(b.dentro_de.as_ref().map(|x| x.as_str()))),
            ("fuente", s(b.fuente.as_deref())),
            ("soloLectura", cj::b(b.permisos.solo_lectura, false)),
            ("editores", cj::lista(cj::ordenadas(&b.permisos.editores))),
            ("propietario", s(b.permisos.propietario.as_deref())),
            ("desc", s(b.descripcion.as_deref())),
            ("papelera", cj::nl(b.en_papelera)),
        ])
    }

    fn registro_propiedad(p: &Propiedad) -> Objeto {
        obj(vec![
            ("id", st(p.id.as_str())),
            ("k", st("p")),
            ("nombre", st(&p.nombre)),
            ("tipo", Some(cj::nombre(cj::tipo_en_disco(p.tipo)))),
            ("clase", cj::clase(p.tipo)),
            ("o", st(p.orden.as_str())),
            ("cfg", cj::config(p.tipo, &p.config).map(Json::Objeto)),
            ("desc", s(p.descripcion.as_deref())),
            ("borrada", cj::nl(p.borrada)),
            ("oculta", cj::b(p.oculta, false)),
            ("ficha", cj::b(p.ver_en_ficha, false)),
        ])
    }

    fn propiedad(o: &Objeto) -> cj::R<Propiedad> {
        let en_disco: TipoProp = cj::enum_de(o.get("tipo"))?;
        let clase = cj::clase_de(o.get("clase"));
        let tipo = clase
            .filter(|_| en_disco == TipoProp::Texto)
            .unwrap_or(en_disco);
        let mut p = Propiedad {
            id: IdProp(cj::texto(o, "id")?),
            nombre: cj::texto(o, "nombre")?,
            tipo,
            config: cj::config_de(tipo, cj::objeto(o, "cfg")?)?,
            orden: cj::orden(o)?,
            descripcion: cj::texto_o_nulo(o, "desc")?,
            borrada: cj::largo(o, "borrada")?,
            oculta: cj::logico(o, "oculta", false)?,
            ver_en_ficha: cj::logico(o, "ficha", false)?,
            resto: None,
        };
        p.resto = if clase.is_some_and(|c| c != tipo) {
            // Un aparato que no conoce el tipo cambio la columna a otro: su
            // `clase` ya no vale (si no, volveria al pasarla a Texto).
            let mut sin = o.clone();
            sin.remove("clase");
            resto(&sin, &registro_propiedad(&p))
        } else {
            resto(o, &registro_propiedad(&p))
        };
        Ok(p)
    }

    fn registro_opcion(p: &IdProp, o: &Opcion) -> Objeto {
        obj(vec![
            ("id", st(o.id.as_str())),
            ("k", st("op")),
            ("p", st(p.as_str())),
            ("nombre", st(&o.nombre)),
            ("color", Some(cj::nombre(o.color))),
            ("o", st(o.orden.as_str())),
            ("grupo", o.grupo.map(cj::nombre)),
            ("borrada", cj::nl(o.borrada)),
        ])
    }

    fn opcion(j: &Objeto) -> cj::R<(IdProp, Opcion)> {
        let p = IdProp(cj::texto(j, "p")?);
        let mut o = Opcion {
            id: IdOpcion(cj::texto(j, "id")?),
            nombre: cj::texto(j, "nombre")?,
            color: cj::enum_de(j.get("color"))?,
            orden: cj::orden(j)?,
            grupo: match j.get("grupo") {
                Some(g) => Some(cj::enum_de(Some(g))?),
                None => None,
            },
            borrada: cj::largo(j, "borrada")?,
            resto: None,
        };
        o.resto = resto(j, &registro_opcion(&p, &o));
        Ok((p, o))
    }

    fn registro_vista(v: &Vista) -> Objeto {
        con_k("v", cj::vista(v))
    }

    fn registro_plantilla(t: &Plantilla) -> Objeto {
        let valores: Objeto = t
            .valores
            .iter()
            .map(|(k, v)| (k.0.clone(), cj::valor_plantilla(v)))
            .collect();
        obj(vec![
            ("id", st(&t.id)),
            ("k", st("t")),
            ("nombre", st(&t.nombre)),
            ("o", st(t.orden.as_str())),
            (
                "valores",
                (!valores.is_empty()).then_some(Json::Objeto(valores)),
            ),
            (
                "cuerpo",
                cj::lista(
                    cuerpo(t.cuerpo.clone())
                        .iter()
                        .map(|b| Json::Objeto(mezclado(cj::bloque(b), b.resto.as_ref())))
                        .collect(),
                ),
            ),
            ("borrada", cj::nl(t.borrada)),
        ])
    }

    fn plantilla(o: &Objeto) -> cj::R<Plantilla> {
        let cuerpo = match cj::arreglo(o, "cuerpo")? {
            Some(l) => l
                .iter()
                .map(|e| {
                    let j = cj::objeto_de(e)?;
                    let b = cj::bloque_de(j)?;
                    if matches!(b.clase, ClaseBloque::Desconocido { .. }) {
                        Ok(b)
                    } else {
                        let rs = resto(j, &cj::bloque(&b));
                        Ok(con_resto(b, rs))
                    }
                })
                .collect::<cj::R<Vec<_>>>()?,
            None => Vec::new(),
        };
        let mut t = Plantilla {
            id: cj::texto(o, "id")?,
            nombre: cj::texto(o, "nombre")?,
            valores: match cj::objeto(o, "valores")? {
                Some(v) => v
                    .iter()
                    .map(|(k, x)| Ok((IdProp(k.clone()), cj::valor_plantilla_de(x)?)))
                    .collect::<cj::R<BTreeMap<_, _>>>()?,
                None => BTreeMap::new(),
            },
            cuerpo,
            orden: cj::orden(o)?,
            borrada: cj::largo(o, "borrada")?,
            resto: None,
        };
        t.resto = resto(o, &registro_plantilla(&t));
        Ok(t)
    }

    fn registro_regla(r: &Regla) -> Objeto {
        obj(vec![
            ("id", st(&r.id)),
            ("k", st("r")),
            ("activa", Some(Json::Logico(r.activa))),
            ("cuando", Some(Json::Objeto(cj::disparador(&r.cuando)))),
            (
                "hacer",
                Some(Json::Lista(
                    r.hacer
                        .iter()
                        .map(|a| Json::Objeto(cj::accion(a)))
                        .collect(),
                )),
            ),
            ("borrada", cj::nl(r.borrada)),
        ])
    }

    fn regla(o: &Objeto) -> cj::R<Regla> {
        let mut r = Regla {
            id: cj::texto(o, "id")?,
            activa: cj::logico(o, "activa", false)?,
            cuando: cj::disparador_de(o.get("cuando").ok_or(Ilegible("cuando"))?)?,
            hacer: match cj::arreglo(o, "hacer")? {
                Some(l) => l.iter().map(cj::accion_de).collect::<cj::R<_>>()?,
                None => Vec::new(),
            },
            borrada: cj::largo(o, "borrada")?,
            resto: None,
        };
        r.resto = resto(o, &registro_regla(&r));
        Ok(r)
    }
}

// ───────────── fila ─────────────

/// **Codec del documento `fila`** (§4.3): cabecera (con la marca de
/// creacion, decision 4), un registro `x` por valor y un `b` por bloque. Un
/// `x` de una propiedad que aun no se conoce, o que no casa con su tipo, se
/// conserva crudo (§12.2).
pub mod fila {
    use super::*;

    pub const DOC: &str = "fila";

    /// `id` y `meta` salen del mensaje; la cabecera manda en `base`, `padre`,
    /// `creado` y `aparato`.
    pub fn leer(
        texto: &str,
        id: &IdFila,
        meta: &MetaFila,
        esquema: &dyn Fn(&IdProp) -> Option<Propiedad>,
    ) -> Lectura<Fila> {
        let Some(d) = DocumentoDeRegistros::leer(texto) else {
            return Lectura::NoEs(MotivoDeLectura::SinCabecera);
        };
        if d.tipo() != Some(DOC) {
            return Lectura::NoEs(MotivoDeLectura::OtroDocumento);
        }
        let cab = &d.cabecera;
        let mut crudos = d.sueltas.clone();
        let mut valores = BTreeMap::new();
        let mut bloques = Vec::new();
        for r in &d.registros {
            let ok = match r.k.as_str() {
                "x" => match valor(r, esquema) {
                    Some(v) => {
                        valores.insert(IdProp(r.id.clone()), v);
                        true
                    }
                    None => false,
                },
                "b" => match bloque(r) {
                    Some(b) => {
                        bloques.push(b);
                        true
                    }
                    None => false,
                },
                _ => false,
            };
            if !ok {
                crudos.push(crudo(r));
            }
        }
        let base = cj::texto_o_nulo(cab, "base")
            .ok()
            .flatten()
            .unwrap_or_default();
        let padre = cj::texto_o_nulo(cab, "padre").ok().flatten();
        let creado = cj::largo(cab, "creado").ok().flatten();
        let aparato = cj::texto_o_nulo(cab, "aparato").ok().flatten();
        let m = MetaFila {
            padre: padre.map(IdFila).or_else(|| meta.padre.clone()),
            creado: creado.unwrap_or(meta.creado),
            aparato_creador: aparato.unwrap_or_else(|| meta.aparato_creador.clone()),
            ..meta.clone()
        };
        let n_crudas = crudos.len();
        let mut f = Fila {
            id: id.clone(),
            base: IdBase(base),
            valores,
            cuerpo: cuerpo(bloques),
            meta: m,
            resto: crudos,
            resto_cabecera: None,
            formato: d.formato(),
        };
        f.resto_cabecera = resto(cab, &cabecera(&f));
        Lectura::Ok {
            v: f,
            crudas: n_crudas,
        }
    }

    fn valor(r: &Registro, esquema: &dyn Fn(&IdProp) -> Option<Propiedad>) -> Option<Valor> {
        let p = esquema(&IdProp(r.id.clone()))?;
        if p.tipo.es_calculado() {
            return None;
        }
        // Claves de mas: la linea se conserva entera.
        if r.json.len() != 3 || !["id", "k", "v"].iter().all(|c| r.json.contains_key(*c)) {
            return None;
        }
        cj::valor_de(p.tipo, &r.json["v"]).ok()
    }

    pub fn escribir(f: &Fila) -> String {
        let mut registros = Vec::new();
        for (p, v) in &f.valores {
            registros.push(obj(vec![
                ("id", st(p.as_str())),
                ("k", st("x")),
                ("v", Some(cj::valor(v))),
            ]));
        }
        for b in &f.cuerpo {
            registros.push(registro_bloque(b));
        }
        documento::escribir(
            &mezclado(cabecera(f), f.resto_cabecera.as_ref()),
            &registros,
            &f.resto,
        )
    }

    fn cabecera(f: &Fila) -> Objeto {
        obj(vec![
            ("k", st("cab")),
            ("doc", st(DOC)),
            ("formato", Some(Json::entero(i64::from(f.formato)))),
            ("base", st(f.base.as_str())),
            ("padre", s(f.meta.padre.as_ref().map(|x| x.as_str()))),
            (
                "creado",
                (f.meta.creado > 0).then(|| Json::entero(f.meta.creado)),
            ),
            (
                "aparato",
                (!f.meta.aparato_creador.is_empty())
                    .then(|| Json::texto(f.meta.aparato_creador.as_str())),
            ),
        ])
    }
}

// ───────────── pagina ─────────────

/// **Codec del documento `pagina`** (§4.3): `cab{doc:"pagina", formato,
/// modo, portada?}` y registros `b`.
pub mod pagina {
    use super::*;

    pub const DOC: &str = "pagina";

    pub fn leer(texto: &str) -> Lectura<Pagina> {
        let Some(d) = DocumentoDeRegistros::leer(texto) else {
            return Lectura::NoEs(MotivoDeLectura::SinCabecera);
        };
        if d.tipo() != Some(DOC) {
            return Lectura::NoEs(MotivoDeLectura::OtroDocumento);
        }
        let mut crudos = d.sueltas.clone();
        let mut bloques = Vec::new();
        for r in &d.registros {
            match (r.k == "b").then(|| bloque(r)).flatten() {
                Some(b) => bloques.push(b),
                None => crudos.push(crudo(r)),
            }
        }
        let modo = cj::texto_o_nulo(&d.cabecera, "modo")
            .ok()
            .flatten()
            .unwrap_or_else(|| "manual".into());
        let portada = cj::texto_o_nulo(&d.cabecera, "portada").ok().flatten();
        let n_crudas = crudos.len();
        let mut p = Pagina {
            modo,
            portada,
            cuerpo: cuerpo(bloques),
            resto: crudos,
            resto_cabecera: None,
            formato: d.formato(),
        };
        p.resto_cabecera = resto(&d.cabecera, &cabecera(&p));
        Lectura::Ok {
            v: p,
            crudas: n_crudas,
        }
    }

    pub fn escribir(p: &Pagina) -> String {
        let registros: Vec<Objeto> = p.cuerpo.iter().map(registro_bloque).collect();
        documento::escribir(
            &mezclado(cabecera(p), p.resto_cabecera.as_ref()),
            &registros,
            &p.resto,
        )
    }

    fn cabecera(p: &Pagina) -> Objeto {
        obj(vec![
            ("k", st("cab")),
            ("doc", st(DOC)),
            ("formato", Some(Json::entero(i64::from(p.formato)))),
            ("modo", st(&p.modo)),
            ("portada", s(p.portada.as_deref())),
        ])
    }
}

/// Un valor como lo escribe un registro `x` (para la fusion de PT2).
pub mod valores_en_disco {
    use super::*;

    pub fn escribir(v: &Valor) -> Json {
        cj::valor(v)
    }

    pub fn leer(tipo: TipoProp, e: &Json) -> Option<Valor> {
        cj::valor_de(tipo, e).ok()
    }

    pub fn etiquetado(v: &Valor) -> Objeto {
        cj::etiquetado(v)
    }

    /// Un bloque desde su registro `b` (el historial, §11.2).
    pub fn bloque(o: &Objeto) -> Option<Bloque> {
        super::bloque(&Registro {
            k: "b".into(),
            id: o
                .get("id")
                .and_then(Json::como_texto)
                .unwrap_or_default()
                .into(),
            json: o.clone(),
            linea: String::new(),
        })
    }
}
