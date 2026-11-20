//! **Lo de Civil 3D y la georreferencia de un plano leido** (Android 0.236:
//! `civil_json` de `herramientas/pixpin-cad-android` y
//! `planos/civil/LoCivilDelPlano.kt`). Lo que la lectura deja al lado del
//! `.pxcad` en `<plano>.pxcad.civil.json`, con el mismo formato que Android:
//!
//! ```json
//! { "version": 1, "unidades": 6, "sistema": "UTM84-19S", "datum": "WGS84",
//!   "descripcion": "...", "imagenes": [ { "capa": "ORTO", "visible": true,
//!   "ruta": ".\\fotos\\orto.ecw", "esquina": [x, y], "u": [ux, uy],
//!   "v": [vx, vy], "px": [ancho, alto] } ], "puntos": [ [7, 500000.5, 1000.25, 12] ] }
//! ```
//!
//! las unidades, el sistema de coordenadas del GEODATA, las IMAGE del
//! espacio modelo (la ruta de su IMAGEDEF, la esquina de abajo a la
//! izquierda y lo que mide un pixel a lo ancho y a lo alto) y los puntos
//! COGO. Coordenadas, las del dibujo (sin restar el origen). Leerlo no
//! confia en nada: lo roto se salta.

use std::path::{Path, PathBuf};

use lector_cad::{Dibujo, Forma};
use pindesk_geom::civil::{PuntoCogo, Sistema};
use serde_json::{Value, json};

/// Una IMAGE del espacio modelo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ImagenCivil {
    pub capa: String,
    pub visible: bool,
    /// La ruta que dice su IMAGEDEF (la del ordenador donde se dibujo).
    pub ruta: String,
    /// La esquina de abajo a la izquierda, en el dibujo.
    pub esquina: [f64; 2],
    /// Lo que mide un pixel a lo ancho y a lo alto, en el dibujo.
    pub u: [f64; 2],
    pub v: [f64; 2],
    /// Sus pixeles.
    pub px: [f64; 2],
}

impl ImagenCivil {
    /// El area de su marco (para quedarse con la mas grande).
    pub fn area(&self) -> f64 {
        (self.u[0] * self.px[0] * self.v[1] * self.px[1]).abs()
    }
}

/// Lo de Civil 3D de un plano.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoCivil {
    /// `$INSUNITS`.
    pub unidades: i32,
    /// El codigo CS-MAP del GEODATA (`UTM84-19S`), si lo hay.
    pub sistema: Option<String>,
    pub datum: Option<String>,
    pub descripcion: Option<String>,
    pub imagenes: Vec<ImagenCivil>,
    pub puntos: Vec<PuntoCogo>,
}

impl LoCivil {
    pub fn vacio(&self) -> bool {
        self.sistema.is_none() && self.imagenes.is_empty() && self.puntos.is_empty()
    }

    /// El sistema del dibujo, si es uno de la lista.
    pub fn sistema_del_dibujo(&self) -> Option<Sistema> {
        Sistema::de_id(self.sistema.as_deref()?, self.datum.as_deref())
    }

    /// La IMAGE mas grande (la ortofoto, si hay varias).
    pub fn imagen_principal(&self) -> Option<&ImagenCivil> {
        self.imagenes
            .iter()
            .filter(|i| i.px[0] > 0.0 && i.px[1] > 0.0)
            .max_by(|a, b| a.area().total_cmp(&b.area()))
    }

    /// **Lo civil de un plano leido** (`civil_json` de Android): `None` si no
    /// hay nada de eso.
    pub fn de_dibujo(doc: &Dibujo) -> Option<LoCivil> {
        let imagenes: Vec<ImagenCivil> = doc
            .modelo()
            .iter()
            .filter_map(|e| match &e.forma {
                Forma::Imagen(im) => {
                    let capa = doc.capas.get(e.capa as usize);
                    Some(ImagenCivil {
                        capa: capa.map_or("0".into(), |c| c.nombre.clone()),
                        visible: capa.is_none_or(|c| c.visible()),
                        ruta: im.ruta.clone(),
                        esquina: [im.pos[0], im.pos[1]],
                        u: [im.u[0], im.u[1]],
                        v: [im.v[0], im.v[1]],
                        px: [im.tamano[0], im.tamano[1]],
                    })
                }
                _ => None,
            })
            .collect();
        let l = LoCivil {
            unidades: doc.cabecera.insunits as i32,
            sistema: doc.geo.as_ref().map(|g| g.sistema.clone()),
            datum: doc.geo.as_ref().map(|g| g.datum.clone()),
            descripcion: doc.geo.as_ref().map(|g| g.descripcion.clone()),
            imagenes,
            puntos: doc
                .puntos_cogo
                .iter()
                .map(|p| PuntoCogo {
                    numero: p.numero,
                    x: p.x,
                    y: p.y,
                    z: p.z,
                })
                .collect(),
        };
        (!l.vacio()).then_some(l)
    }

    /// En JSON, como lo escribe Android.
    pub fn a_json(&self) -> String {
        let n = |v: f64| if v.is_finite() { json!(v) } else { json!(0) };
        let mut o = serde_json::Map::new();
        o.insert("version".into(), json!(1));
        o.insert("unidades".into(), json!(self.unidades));
        if let Some(s) = &self.sistema {
            o.insert("sistema".into(), json!(s));
            o.insert(
                "datum".into(),
                json!(self.datum.clone().unwrap_or_default()),
            );
            o.insert(
                "descripcion".into(),
                json!(self.descripcion.clone().unwrap_or_default()),
            );
        }
        let imagenes: Vec<Value> = self
            .imagenes
            .iter()
            .map(|i| {
                json!({
                    "capa": i.capa, "visible": i.visible, "ruta": i.ruta,
                    "esquina": [n(i.esquina[0]), n(i.esquina[1])],
                    "u": [n(i.u[0]), n(i.u[1])], "v": [n(i.v[0]), n(i.v[1])],
                    "px": [n(i.px[0]), n(i.px[1])],
                })
            })
            .collect();
        o.insert("imagenes".into(), Value::Array(imagenes));
        let puntos: Vec<Value> = self
            .puntos
            .iter()
            .map(|p| json!([p.numero, n(p.x), n(p.y), n(p.z)]))
            .collect();
        o.insert("puntos".into(), Value::Array(puntos));
        Value::Object(o).to_string()
    }

    /// De su JSON; lo que no se entiende, fuera (sin tumbar lo demas).
    pub fn de_json(t: &str) -> LoCivil {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(t) else {
            return LoCivil::default();
        };
        let s = |k: &str| {
            o.get(k)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let par = |v: Option<&Value>| -> Option<[f64; 2]> {
            let a = v?.as_array()?;
            Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
        };
        let imagenes = o
            .get("imagenes")
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(|i| {
                        Some(ImagenCivil {
                            capa: i.get("capa").and_then(Value::as_str).unwrap_or("0").into(),
                            visible: i.get("visible").and_then(Value::as_bool).unwrap_or(true),
                            ruta: i.get("ruta").and_then(Value::as_str).unwrap_or("").into(),
                            esquina: par(i.get("esquina"))?,
                            u: par(i.get("u"))?,
                            v: par(i.get("v"))?,
                            px: par(i.get("px"))?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let puntos = o
            .get("puntos")
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(|p| {
                        let a = p.as_array()?;
                        Some(PuntoCogo {
                            numero: a.first()?.as_i64()?,
                            x: a.get(1)?.as_f64()?,
                            y: a.get(2)?.as_f64()?,
                            z: a.get(3)?.as_f64()?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        LoCivil {
            unidades: o.get("unidades").and_then(Value::as_i64).unwrap_or(0) as i32,
            sistema: s("sistema"),
            datum: s("datum"),
            descripcion: s("descripcion"),
            imagenes,
            puntos,
        }
    }
}

/// Donde va al lado de un plano leido: `<plano>.pxcad.civil.json`.
pub fn ruta_al_lado(pxcad: &Path) -> PathBuf {
    let mut n = pxcad.as_os_str().to_os_string();
    n.push(".civil.json");
    PathBuf::from(n)
}

/// Lo de al lado de un plano leido (vacio si no hay).
pub fn leer(pxcad: &Path) -> LoCivil {
    std::fs::read_to_string(ruta_al_lado(pxcad))
        .map(|t| LoCivil::de_json(&t))
        .unwrap_or_default()
}

/// Lo deja al lado (o quita el de antes si no hay nada): antes que el plano,
/// asi quien ve el plano ya lo tiene.
pub fn escribir(pxcad: &Path, civil: Option<&LoCivil>) -> std::io::Result<()> {
    let al_lado = ruta_al_lado(pxcad);
    match civil {
        Some(c) => {
            let tmp = al_lado.with_extension("tmp");
            std::fs::write(&tmp, c.a_json())?;
            std::fs::rename(&tmp, &al_lado)
        }
        None => match std::fs::remove_file(&al_lado) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_deja_la_lectura_de_android_se_lee_aqui() {
        let t = r#"{"version":1,"unidades":6,"sistema":"UTM84-19S","datum":"WGS84","descripcion":"x","imagenes":[{"capa":"ORTO","visible":true,"ruta":".\\02. Fotos aereas\\orto.ecw","esquina":[100.5,200],"u":[0.02,0],"v":[0,0.02],"px":[3000,2000]}],"puntos":[[7,500000.5,1000.25,12],[8,1,2,3]]}"#;
        let c = LoCivil::de_json(t);
        assert_eq!(c.unidades, 6);
        assert_eq!(c.sistema_del_dibujo(), Sistema::de_id("UTM84-19S", None));
        assert_eq!(c.imagenes[0].ruta, ".\\02. Fotos aereas\\orto.ecw");
        assert_eq!(
            c.puntos.iter().map(|p| p.numero).collect::<Vec<_>>(),
            [7, 8]
        );
        // Y vuelve igual.
        assert_eq!(LoCivil::de_json(&c.a_json()), c);
        assert!(c.a_json().contains("[7,500000.5,1000.25,12.0]"));
        assert!(LoCivil::de_json("no es json").vacio());
        let roto = r#"{"puntos":[[1,2],[3,"a",1,1],[4,1,2,3]],"imagenes":[{"px":[1]}]}"#;
        let r = LoCivil::de_json(roto);
        assert_eq!((r.puntos.len(), r.imagenes.len()), (1, 0));
    }
}
