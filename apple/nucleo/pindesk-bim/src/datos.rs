//! **Lo que un Revit dice además de sus formas** (12-nov-2026, el usuario: «esos modelos también tienen planos, sus
//! fechas y más datos»): los datos del proyecto, las hojas con su cajetín, las revisiones, las vistas, los ejes de
//! la rejilla, las habitaciones y, de cada elemento que se dibuja, su categoría, su familia, su tipo, su nivel, sus
//! fases, sus materiales y sus parámetros con nombre.
//!
//! Va **al lado del modelo leído**, en un JSON (`<modelo>.px3d.datos.json`): el PX3D es el formato del visor del PC y
//! no se toca, y esto solo se lee cuando se pide (la ficha del proyecto, tocar un elemento, el asistente), sin gastar
//! memoria al abrir. Las medidas van en metros.
//!
//! El JSON se escribe a mano (aquí no hay más que textos, números y listas).

use lector_rvt::modelo::Modelo;
use lector_rvt::parametros::ValorParametro;
use lector_rvt::{ElementoEscena, Revit};
use std::collections::HashMap;
use std::fmt::Write;

/// La versión de este JSON (sube si cambia lo que significa un campo).
pub const VERSION: u32 = 1;

const PIE: f64 = 0.3048;

/// Un texto de JSON, con sus comillas.
pub fn texto(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Un número de JSON (lo que no es finito, 0), sin decimales de más.
pub fn numero(x: f64) -> String {
    if !x.is_finite() {
        return "0".into();
    }
    let r = (x * 1000.0).round() / 1000.0;
    if r == r.trunc() && r.abs() < 1e15 {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

/// Un objeto de JSON con los campos que tienen valor.
pub struct Objeto(pub String);

impl Objeto {
    pub fn nuevo() -> Self {
        Objeto(String::from("{"))
    }
    pub fn crudo(&mut self, clave: &str, valor: &str) -> &mut Self {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        let _ = write!(self.0, "{}:{}", texto(clave), valor);
        self
    }
    pub fn texto(&mut self, clave: &str, valor: Option<&str>) -> &mut Self {
        if let Some(v) = valor.map(str::trim).filter(|v| !v.is_empty()) {
            self.crudo(clave, &texto(v));
        }
        self
    }
    pub fn fin(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

pub fn lista(partes: impl IntoIterator<Item = String>) -> String {
    let v: Vec<String> = partes.into_iter().collect();
    format!("[{}]", v.join(","))
}

fn pares(v: &[(String, String)]) -> String {
    lista(
        v.iter()
            .map(|(n, x)| format!("[{},{}]", texto(n), texto(x))),
    )
}

/// En qué se mide un parámetro real, por su especie de Forge (`autodesk.spec.aec:length-2.0.0`…): Revit lo guarda
/// en pies (y sus potencias) y en radianes.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Medida {
    Longitud,
    Area,
    Volumen,
    Angulo,
    Otra,
}

fn medida_de(especie: &str) -> Medida {
    let e = especie.rsplit(':').next().unwrap_or(especie);
    let e = e.split('-').next().unwrap_or(e);
    match e {
        "length" | "distance" | "sheetLength" | "sectionDimension" | "barDiameter" | "pipeSize"
        | "ductSize" | "displacement" => Medida::Longitud,
        "area" => Medida::Area,
        "volume" => Medida::Volumen,
        "angle" | "rotationAngle" | "siteAngle" => Medida::Angulo,
        _ => Medida::Otra,
    }
}

fn con_medida(x: f64, medida: Medida) -> String {
    match medida {
        Medida::Longitud => format!("{} m", numero(x * PIE)),
        Medida::Area => format!("{} m²", numero(x * PIE * PIE)),
        Medida::Volumen => format!("{} m³", numero(x * PIE * PIE * PIE)),
        Medida::Angulo => format!("{}°", numero(x.to_degrees())),
        Medida::Otra => numero(x),
    }
}

/// El valor de un parámetro como se le enseña a una persona: las medidas en metros y grados (`medidas`: la de cada
/// definición de parámetro, por su id), los números sin ceros de más, y un id por el nombre de su elemento (un
/// material, un nivel); `None` si no dice nada.
fn valor(
    m: &Modelo,
    medidas: &HashMap<i64, Medida>,
    id: i64,
    v: &ValorParametro,
) -> Option<String> {
    match v {
        ValorParametro::Texto(t) => {
            let t = t.trim();
            (!t.is_empty() && t.chars().count() <= 200 && !t.starts_with('<'))
                .then(|| t.to_string())
        }
        ValorParametro::Real(x) if !x.is_finite() => None,
        ValorParametro::Real(x) if lector_rvt::parametros::es_longitud(id) => {
            Some(con_medida(*x, Medida::Longitud))
        }
        ValorParametro::Real(x) => Some(con_medida(
            *x,
            medidas.get(&id).copied().unwrap_or(Medida::Otra),
        )),
        ValorParametro::Entero(x) => Some(x.to_string()),
        ValorParametro::Id(x) => u32::try_from(*x)
            .ok()
            .filter(|x| *x > 0)
            .and_then(|x| m.nombre(x))
            .map(str::to_string),
    }
}

/// Los parámetros con nombre de un elemento, sin repetir y con tope.
fn parametros(
    m: &Modelo,
    medidas: &HashMap<i64, Medida>,
    e: &lector_rvt::elementos::ElementoModelo,
) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    for p in &e.parametros {
        let Some(n) = p.nombre.as_deref().filter(|n| !n.is_empty()) else {
            continue;
        };
        let Some(x) = valor(m, medidas, p.id, &p.valor) else {
            continue;
        };
        if v.len() < 32 && !v.iter().any(|(k, _)| k == n) {
            v.push((n.to_string(), x));
        }
    }
    v
}

/// El nombre de una categoría como lo dice Revit en inglés («Walls»), o el de la subcategoría.
fn categoria(e: &lector_rvt::elementos::ElementoModelo) -> Option<String> {
    let c = e.categoria?;
    match lector_rvt::elementos::categorias::integrada(c) {
        Some(k) => Some(k.2.to_string()),
        None => e
            .categoria_nombre
            .as_ref()
            .map(|n| n.trim_start_matches("OST_").to_string()),
    }
}

/// El JSON de un Revit ya leído. `dibujados`: los elementos del modelo 3D, en su orden (el índice de cada uno en el
/// PX3D), con lo que dio la escena de cada uno.
pub fn json(rvt: &Revit, m: &Modelo, dibujados: &[Dibujado]) -> String {
    let nivel = |id: Option<u32>| id.and_then(|i| m.niveles.iter().find(|n| n.id == i));
    let fase: HashMap<u32, &str> = m
        .fases
        .iter()
        .filter_map(|f| Some((f.id, f.nombre.as_deref()?)))
        .collect();
    let material: HashMap<u32, &str> = m
        .materiales
        .iter()
        .map(|x| (x.id, x.nombre.as_str()))
        .collect();
    let medidas: HashMap<i64, Medida> = m
        .definiciones
        .iter()
        .filter_map(|d| Some((i64::from(d.id), medida_de(d.especie.as_deref()?))))
        .filter(|(_, x)| *x != Medida::Otra)
        .collect();
    let mut o = Objeto::nuevo();
    o.crudo("version", &VERSION.to_string());
    // --- El archivo ---
    let info = rvt.info();
    let mut a = Objeto::nuevo();
    if info.version > 0 {
        a.crudo("revit", &info.version.to_string());
    }
    a.texto("build", info.build.as_deref())
        .texto("guardado_en", info.ruta_guardado.as_deref())
        .texto("idioma", info.idioma.as_deref());
    a.texto("trabajo_compartido", info.trabajo_compartido.as_deref())
        .texto("usuario", info.usuario.as_deref());
    a.texto("modelo_central", info.ruta_central.as_deref());
    if let Some(n) = info.incrementos {
        a.crudo("veces_guardado", &n.to_string());
    }
    o.crudo("archivo", &a.fin());
    // --- El proyecto ---
    if let Some(p) = &m.proyecto {
        let mut x = Objeto::nuevo();
        x.texto("nombre", p.nombre.as_deref())
            .texto("numero", p.numero.as_deref())
            .texto("cliente", p.cliente.as_deref());
        x.texto("direccion", p.direccion.as_deref())
            .texto("estado", p.estado.as_deref())
            .texto("fecha_emision", p.fecha_emision.as_deref());
        x.texto("autor", p.autor.as_deref())
            .texto("organizacion", p.organizacion.as_deref());
        x.texto(
            "descripcion_organizacion",
            p.descripcion_organizacion.as_deref(),
        )
        .texto("edificio", p.edificio.as_deref());
        if !p.otros.is_empty() {
            x.crudo("otros", &pares(&p.otros));
        }
        o.crudo("proyecto", &x.fin());
    }
    // --- Las revisiones ---
    o.crudo(
        "revisiones",
        &lista(m.revisiones.iter().map(|r| {
            let mut x = Objeto::nuevo();
            if let Some(s) = r.secuencia {
                x.crudo("secuencia", &s.to_string());
            }
            x.texto("numero", r.numero.as_deref())
                .texto("fecha", r.fecha.as_deref())
                .texto("descripcion", r.descripcion.as_deref());
            x.texto("emitida_a", r.emitida_a.as_deref())
                .texto("emitida_por", r.emitida_por.as_deref());
            x.fin()
        })),
    );
    // --- Las hojas (las que tienen número o nombre) ---
    let vista: HashMap<u32, &lector_rvt::vistas::Vista> =
        m.vistas.iter().map(|v| (v.id, v)).collect();
    let mut hoja_de_vista: HashMap<u32, &str> = HashMap::new();
    o.crudo(
        "hojas",
        &lista(
            m.hojas
                .iter()
                .filter(|h| h.numero.is_some() || !h.nombre.trim().is_empty())
                .map(|h| {
                    let c = &h.cajetin;
                    let mut x = Objeto::nuevo();
                    x.texto("numero", h.numero.as_deref())
                        .texto("nombre", Some(&h.nombre));
                    x.texto("dibujado_por", c.dibujado_por.as_deref())
                        .texto("comprobado_por", c.comprobado_por.as_deref());
                    x.texto("disenado_por", c.disenado_por.as_deref())
                        .texto("aprobado_por", c.aprobado_por.as_deref());
                    x.texto("fecha_emision", c.fecha_emision.as_deref())
                        .texto("fecha", c.fecha.as_deref());
                    let revs: Vec<String> = c
                        .revisiones
                        .iter()
                        .filter_map(|id| m.revisiones.iter().position(|r| r.id == *id))
                        .map(|k| k.to_string())
                        .collect();
                    if !revs.is_empty() {
                        x.crudo("revisiones", &lista(revs));
                    }
                    let vistas: Vec<String> = h
                        .ventanas
                        .iter()
                        .filter_map(|w| vista.get(&w.vista?).copied())
                        .inspect(|v| {
                            if let Some(n) = h.numero.as_deref() {
                                hoja_de_vista.entry(v.id).or_insert(n);
                            }
                        })
                        .map(|v| texto(&v.nombre))
                        .collect();
                    if !vistas.is_empty() {
                        x.crudo("vistas", &lista(vistas));
                    }
                    // El id de la vista que es la hoja (al final: `{"id":` es lo que cuenta los elementos): con él la app la empareja
                    // con su renglón de `vistas.jsonl` sin depender de cómo vengan escritos su número y su nombre.
                    x.crudo("vista", &h.id.to_string());
                    x.fin()
                }),
        ),
    );
    // --- Las vistas (sin plantillas ni las hojas, que van arriba) ---
    o.crudo(
        "vistas",
        &lista(
            m.vistas
                .iter()
                .filter(|v| {
                    !v.es_plantilla
                        && v.clase != lector_rvt::vistas::ClaseVista::Hoja
                        && !v.nombre.trim().is_empty()
                })
                .map(|v| {
                    use lector_rvt::vistas::ClaseVista as C;
                    let mut x = Objeto::nuevo();
                    x.texto("nombre", Some(&v.nombre));
                    let clase = match v.clase {
                        C::Planta if v.cota_corte.is_some_and(|c| c < -1e8) => "techo",
                        C::Planta => "planta",
                        C::Seccion => "seccion",
                        C::Vista3d => "3d",
                        C::Tabla => "tabla",
                        C::Dibujo => "dibujo",
                        C::Leyenda => "leyenda",
                        C::Render => "render",
                        C::Hoja | C::Otra => "otra",
                    };
                    x.crudo("clase", &texto(clase));
                    if let Some(e) = v.escala.filter(|e| *e > 0.0 && *e <= 1.0) {
                        x.crudo("escala", &numero((1.0 / e).round()));
                    }
                    if let Some(n) = nivel(v.nivel) {
                        x.texto("nivel", Some(&n.nombre));
                        x.crudo("cota_nivel", &numero(n.cota_m));
                    }
                    // El plano de corte de una planta, en metros (absoluto); los centinelas (techos, emplazamientos) no.
                    if let Some(c) = v
                        .cota_corte
                        .filter(|c| c.abs() < 1e6 && v.clase == C::Planta)
                    {
                        x.crudo("corte", &numero(c * PIE));
                    }
                    x.texto("hoja", hoja_de_vista.get(&v.id).copied());
                    x.fin()
                }),
        ),
    );
    // --- Los ejes de la rejilla ---
    o.crudo(
        "ejes",
        &lista(m.ejes.iter().map(|g| {
            let mut x = Objeto::nuevo();
            x.texto("nombre", Some(&g.nombre));
            x.crudo("a", &lista([numero(g.a[0] * PIE), numero(g.a[1] * PIE)]));
            x.crudo("b", &lista([numero(g.b[0] * PIE), numero(g.b[1] * PIE)]));
            // Un eje en arco: el punto de en medio (el arco pasa por a, m y b).
            if let Some(m) = g.medio {
                x.crudo("m", &lista([numero(m[0] * PIE), numero(m[1] * PIE)]));
            }
            x.fin()
        })),
    );
    // --- Las habitaciones (las colocadas: con caja) ---
    o.crudo(
        "habitaciones",
        &lista(
            m.elementos
                .iter()
                .filter(|e| e.clase == "RoomElem" && e.contenedor.is_none())
                .filter_map(|e| {
                    let c = e.caja.filter(|c| {
                        c.iter().all(|v| v.is_finite()) && c[0] < c[3] && c[1] < c[4]
                    })?;
                    let mut x = Objeto::nuevo();
                    x.texto("nombre", e.nombre.as_deref());
                    let num = e
                        .parametros
                        .iter()
                        .find(|p| p.id == -1006901)
                        .and_then(|p| valor(m, &medidas, p.id, &p.valor));
                    x.texto("numero", num.as_deref());
                    if let Some(n) = nivel(e.nivel) {
                        x.texto("nivel", Some(&n.nombre));
                        x.crudo("cota_nivel", &numero(n.cota_m));
                    }
                    x.crudo("caja", &lista(c.iter().map(|v| numero(v * PIE))));
                    Some(x.fin())
                }),
        ),
    );
    // --- Cada elemento del modelo 3D, por su índice ---
    o.crudo(
        "elementos",
        &lista(dibujados.iter().map(|d| {
            let mut x = Objeto::nuevo();
            x.crudo("id", &d.id.to_string());
            let Some(e) = m.elemento(d.id) else {
                return x.fin();
            };
            x.texto("categoria", categoria(e).as_deref())
                .texto("familia", Some(&d.familia))
                .texto("tipo", Some(&d.tipo));
            if let Some(n) = nivel(e.nivel) {
                x.texto("nivel", Some(&n.nombre));
            }
            x.texto(
                "fase_creada",
                e.fase_creada.and_then(|f| fase.get(&f).copied()),
            );
            x.texto(
                "fase_demolida",
                e.fase_demolida.and_then(|f| fase.get(&f).copied()),
            );
            let mats: Vec<String> = e
                .materiales
                .iter()
                .filter_map(|k| material.get(k))
                .map(|n| texto(n))
                .collect();
            if !mats.is_empty() {
                x.crudo("materiales", &lista(mats));
            }
            let suyos = parametros(m, &medidas, e);
            if !suyos.is_empty() {
                x.crudo("props", &pares(&suyos));
            }
            // Los del tipo que no pisa el ejemplar.
            let del_tipo: Vec<(String, String)> = e
                .tipo
                .and_then(|t| m.elemento(t))
                .map(|t| parametros(m, &medidas, t))
                .unwrap_or_default()
                .into_iter()
                .filter(|(n, _)| !suyos.iter().any(|(k, _)| k == n))
                .collect();
            if !del_tipo.is_empty() {
                x.crudo("props_tipo", &pares(&del_tipo));
            }
            x.fin()
        })),
    );
    o.fin()
}

/// Lo que se apunta de cada elemento mientras se arma el modelo 3D.
pub struct Dibujado {
    pub id: u32,
    pub familia: String,
    pub tipo: String,
}

impl Dibujado {
    pub fn de(x: &ElementoEscena) -> Self {
        Dibujado {
            id: x.id,
            familia: x.familia.clone(),
            tipo: x.tipo.clone(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_textos_y_los_numeros_son_json() {
        assert_eq!(
            texto("a\"b\\c\nd\r\te\u{1}"),
            "\"a\\\"b\\\\c\\nd\\te\\u0001\""
        );
        assert_eq!(texto("Planta «1» – señal"), "\"Planta «1» – señal\"");
        assert_eq!(numero(1.0), "1");
        assert_eq!(numero(1.23456), "1.235");
        assert_eq!(numero(-0.3048), "-0.305");
        assert_eq!(numero(f64::NAN), "0");
        assert_eq!(lista(["1".to_string(), "2".to_string()]), "[1,2]");
        let mut o = Objeto::nuevo();
        o.texto("a", Some(" x "))
            .texto("vacio", Some("  "))
            .texto("nada", None)
            .crudo("n", "3");
        assert_eq!(o.fin(), "{\"a\":\"x\",\"n\":3}");
        assert_eq!(
            pares(&[("Mark".into(), "12".into())]),
            "[[\"Mark\",\"12\"]]"
        );
        // Las medidas: de pies (y radianes) a metros (y grados), por la especie del parámetro.
        assert_eq!(
            medida_de("autodesk.spec.aec:length-2.0.0"),
            Medida::Longitud
        );
        assert_eq!(medida_de("autodesk.spec.aec:area-2.0.0"), Medida::Area);
        assert_eq!(medida_de("autodesk.spec.aec:angle-2.0.0"), Medida::Angulo);
        assert_eq!(medida_de("autodesk.spec:spec.bool-1.0.0"), Medida::Otra);
        assert_eq!(con_medida(10.0, Medida::Longitud), "3.048 m");
        assert_eq!(con_medida(100.0, Medida::Area), "9.29 m²");
        assert_eq!(
            con_medida(std::f64::consts::FRAC_PI_2, Medida::Angulo),
            "90°"
        );
        assert_eq!(con_medida(2.5, Medida::Otra), "2.5");
    }
}
