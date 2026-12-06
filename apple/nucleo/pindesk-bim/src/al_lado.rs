//! **Leer lo que va al lado de un modelo leido** (13-nov-2026, Android
//! 0.209-0.216: `DatosDelModelo.kt`, `VistasDelModelo.kt`,
//! `TablasDelModelo` y `LaminasDelModelo.kt`): el JSON de [`crate::datos`]
//! (`<modelo>.px3d.datos.json`), el indice y los renglones de
//! [`crate::vistas`] (`<modelo>.px3d.vistas.jsonl`) y las tablas de
//! [`crate::tablas`] (`<modelo>.px3d.tablas.json`).
//!
//! Nada de esto se lee al abrir el modelo: solo cuando se pide (el menu del
//! visor, la ficha de un elemento, una vista). De las vistas se lee **solo el
//! indice** (el primer renglon) para la lista y **solo el renglon** de la
//! vista que se abre (el de arquitectura de muestra son 15 MB entre 600
//! vistas).
//!
//! Portable: sin Windows, para probarlo en cualquier sitio.

use std::io::BufRead;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// `<px3d>` + `sufijo`.
fn junto(px3d: &Path, sufijo: &str) -> PathBuf {
    let mut n = px3d.as_os_str().to_os_string();
    n.push(sufijo);
    PathBuf::from(n)
}

/// Donde van los datos de un modelo leido en `px3d`.
pub fn ruta_de_los_datos(px3d: &Path) -> PathBuf {
    junto(px3d, ".datos.json")
}

/// Donde va lo que dibuja cada vista.
pub fn ruta_de_las_vistas(px3d: &Path) -> PathBuf {
    junto(px3d, ".vistas.jsonl")
}

/// Donde van las tablas de planificacion.
pub fn ruta_de_las_tablas(px3d: &Path) -> PathBuf {
    junto(px3d, ".tablas.json")
}

/// Escribe lo de al lado (a `.tmp` y renombrado, cada uno) o, sin nada, lo
/// borra: un IFC leido donde antes hubo un Revit no hereda sus datos.
pub fn guardar(px3d: &Path, al_lado: Option<&crate::AlLado>) -> std::io::Result<()> {
    let rutas = [
        ruta_de_las_vistas(px3d),
        ruta_de_las_tablas(px3d),
        ruta_de_los_datos(px3d),
    ];
    match al_lado {
        Some(d) => {
            for (ruta, texto) in rutas.iter().zip([&d.vistas, &d.tablas, &d.datos]) {
                let t = junto(ruta, ".tmp");
                std::fs::write(&t, texto)?;
                std::fs::rename(&t, ruta)?;
            }
        }
        None => {
            for r in &rutas {
                let _ = std::fs::remove_file(r);
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------ JSON

fn t(o: &Value, k: &str) -> Option<String> {
    o.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn d(o: &Value, k: &str) -> Option<f64> {
    o.get(k).and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn i(o: &Value, k: &str) -> Option<i64> {
    o.get(k).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().filter(|x| x.fract() == 0.0).map(|x| x as i64))
    })
}

/// Un si o no: `true` (o `"true"`, como lo lee Android).
fn si(o: &Value, k: &str) -> bool {
    o.get(k)
        .is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"))
}

fn lista<'a>(o: &'a Value, k: &str) -> &'a [Value] {
    o.get(k)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn textos(o: &Value, k: &str) -> Vec<String> {
    lista(o, k)
        .iter()
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect()
}

fn pares(o: &Value, k: &str) -> Vec<(String, String)> {
    lista(o, k)
        .iter()
        .filter_map(|p| {
            let a = p.as_array()?;
            Some((
                a.first()?.as_str()?.to_string(),
                a.get(1)?.as_str()?.to_string(),
            ))
        })
        .collect()
}

fn numeros(o: &Value, k: &str) -> Vec<f64> {
    lista(o, k)
        .iter()
        .map(|x| x.as_f64().unwrap_or(0.0))
        .collect()
}

fn vector<const N: usize>(o: &Value, k: &str) -> Option<[f64; N]> {
    let v = numeros(o, k);
    (v.len() == N && v.iter().all(|x| x.is_finite())).then(|| {
        let mut a = [0.0; N];
        a.copy_from_slice(&v);
        a
    })
}

fn punto(v: Option<&Value>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

// ------------------------------------------------------------ datos.json

/// Lo del archivo: con que Revit se guardo y donde. `programa` y `unidades`:
/// los de un modelo de calculo de estructuras (SAP2000, ETABS…; Android
/// 0.240, ver [`crate::estructural`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Archivo {
    pub revit: Option<i64>,
    pub programa: Option<String>,
    pub unidades: Option<String>,
    pub build: Option<String>,
    pub guardado_en: Option<String>,
    pub idioma: Option<String>,
    pub trabajo_compartido: Option<String>,
    pub usuario: Option<String>,
    pub modelo_central: Option<String>,
    pub veces_guardado: Option<i64>,
}

/// Los datos del proyecto (`ProjectInformation`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Proyecto {
    pub nombre: Option<String>,
    pub numero: Option<String>,
    pub cliente: Option<String>,
    pub direccion: Option<String>,
    pub estado: Option<String>,
    pub fecha_emision: Option<String>,
    pub autor: Option<String>,
    pub organizacion: Option<String>,
    pub descripcion_organizacion: Option<String>,
    pub edificio: Option<String>,
    pub otros: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Revision {
    pub secuencia: Option<i64>,
    pub numero: Option<String>,
    pub fecha: Option<String>,
    pub descripcion: Option<String>,
    pub emitida_a: Option<String>,
    pub emitida_por: Option<String>,
}

/// Una lamina (una hoja de Revit) con su cajetin.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lamina {
    pub numero: Option<String>,
    pub nombre: String,
    pub dibujado_por: Option<String>,
    pub comprobado_por: Option<String>,
    pub disenado_por: Option<String>,
    pub aprobado_por: Option<String>,
    pub fecha_emision: Option<String>,
    pub fecha: Option<String>,
    /// Indices en [`Datos::revisiones`].
    pub revisiones: Vec<i64>,
    pub vistas: Vec<String>,
    /// El id de la vista que es la hoja (su renglon en las vistas).
    pub vista: Option<i64>,
}

impl Lamina {
    /// «A101 · Planta baja».
    pub fn titulo(&self) -> String {
        titulo(self.numero.as_deref(), &self.nombre)
    }
}

fn titulo(numero: Option<&str>, nombre: &str) -> String {
    let partes: Vec<&str> = [numero.unwrap_or(""), nombre.trim()]
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect();
    if partes.is_empty() {
        "(sin nombre)".into()
    } else {
        partes.join(" · ")
    }
}

/// Una vista del archivo (las de `datos.json`: todas, tambien las 3D).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VistaDatos {
    pub nombre: String,
    pub clase: String,
    pub escala: Option<i64>,
    pub nivel: Option<String>,
    pub cota_nivel: Option<f64>,
    /// El plano de corte de una planta (m, absoluto).
    pub corte: Option<f64>,
    pub lamina: Option<String>,
}

/// Un eje de la rejilla: sus extremos (m) y, si es en arco, su punto de en
/// medio (el arco pasa por los tres).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Eje {
    pub nombre: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub m: Option<[f64; 2]>,
}

/// Una habitacion con su caja (m): x, y, z minimos y maximos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Habitacion {
    pub nombre: Option<String>,
    pub numero: Option<String>,
    pub nivel: Option<String>,
    pub cota_nivel: Option<f64>,
    pub caja: [f64; 6],
}

impl Habitacion {
    pub fn centro(&self) -> [f64; 2] {
        [
            (self.caja[0] + self.caja[3]) / 2.0,
            (self.caja[1] + self.caja[4]) / 2.0,
        ]
    }
}

/// Lo de un elemento del modelo 3D (uno por cada uno, en su orden).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElementoDatos {
    pub id: i64,
    pub categoria: Option<String>,
    pub familia: Option<String>,
    pub tipo: Option<String>,
    pub nivel: Option<String>,
    pub fase_creada: Option<String>,
    pub fase_demolida: Option<String>,
    pub materiales: Vec<String>,
    pub propiedades: Vec<(String, String)>,
    pub propiedades_del_tipo: Vec<(String, String)>,
}

/// **Lo que un Revit dice ademas de sus formas** (`datos.json`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Datos {
    pub archivo: Archivo,
    pub proyecto: Option<Proyecto>,
    pub revisiones: Vec<Revision>,
    pub laminas: Vec<Lamina>,
    pub vistas: Vec<VistaDatos>,
    pub ejes: Vec<Eje>,
    pub habitaciones: Vec<Habitacion>,
    /// Uno por elemento del modelo 3D, en su orden.
    pub elementos: Vec<ElementoDatos>,
}

impl Datos {
    /// Los datos de un modelo leido, o `None` si no los tiene (un IFC) o no
    /// se entienden.
    pub fn de(px3d: &Path) -> Option<Datos> {
        Datos::de_texto(&std::fs::read_to_string(ruta_de_los_datos(px3d)).ok()?)
    }

    pub fn de_texto(texto: &str) -> Option<Datos> {
        let o: Value = serde_json::from_str(texto).ok()?;
        if !o.is_object() {
            return None;
        }
        let a = o.get("archivo").cloned().unwrap_or(Value::Null);
        Some(Datos {
            archivo: Archivo {
                revit: i(&a, "revit"),
                programa: t(&a, "programa"),
                unidades: t(&a, "unidades"),
                build: t(&a, "build"),
                guardado_en: t(&a, "guardado_en"),
                idioma: t(&a, "idioma"),
                trabajo_compartido: t(&a, "trabajo_compartido"),
                usuario: t(&a, "usuario"),
                modelo_central: t(&a, "modelo_central"),
                veces_guardado: i(&a, "veces_guardado"),
            },
            proyecto: o
                .get("proyecto")
                .filter(|p| p.is_object())
                .map(|p| Proyecto {
                    nombre: t(p, "nombre"),
                    numero: t(p, "numero"),
                    cliente: t(p, "cliente"),
                    direccion: t(p, "direccion"),
                    estado: t(p, "estado"),
                    fecha_emision: t(p, "fecha_emision"),
                    autor: t(p, "autor"),
                    organizacion: t(p, "organizacion"),
                    descripcion_organizacion: t(p, "descripcion_organizacion"),
                    edificio: t(p, "edificio"),
                    otros: pares(p, "otros"),
                }),
            revisiones: lista(&o, "revisiones")
                .iter()
                .map(|r| Revision {
                    secuencia: i(r, "secuencia"),
                    numero: t(r, "numero"),
                    fecha: t(r, "fecha"),
                    descripcion: t(r, "descripcion"),
                    emitida_a: t(r, "emitida_a"),
                    emitida_por: t(r, "emitida_por"),
                })
                .collect(),
            laminas: lista(&o, "hojas")
                .iter()
                .map(|h| Lamina {
                    numero: t(h, "numero"),
                    nombre: t(h, "nombre").unwrap_or_default(),
                    dibujado_por: t(h, "dibujado_por"),
                    comprobado_por: t(h, "comprobado_por"),
                    disenado_por: t(h, "disenado_por"),
                    aprobado_por: t(h, "aprobado_por"),
                    fecha_emision: t(h, "fecha_emision"),
                    fecha: t(h, "fecha"),
                    revisiones: lista(h, "revisiones")
                        .iter()
                        .filter_map(Value::as_i64)
                        .collect(),
                    vistas: textos(h, "vistas"),
                    vista: i(h, "vista"),
                })
                .collect(),
            vistas: lista(&o, "vistas")
                .iter()
                .filter_map(|v| {
                    Some(VistaDatos {
                        nombre: t(v, "nombre")?,
                        clase: t(v, "clase").unwrap_or_else(|| "otra".into()),
                        escala: i(v, "escala"),
                        nivel: t(v, "nivel"),
                        cota_nivel: d(v, "cota_nivel"),
                        corte: d(v, "corte"),
                        lamina: t(v, "hoja"),
                    })
                })
                .collect(),
            ejes: lista(&o, "ejes")
                .iter()
                .filter_map(|g| {
                    Some(Eje {
                        nombre: t(g, "nombre").unwrap_or_default(),
                        a: punto(g.get("a"))?,
                        b: punto(g.get("b"))?,
                        m: punto(g.get("m")),
                    })
                })
                .collect(),
            habitaciones: lista(&o, "habitaciones")
                .iter()
                .filter_map(|h| {
                    Some(Habitacion {
                        nombre: t(h, "nombre"),
                        numero: t(h, "numero"),
                        nivel: t(h, "nivel"),
                        cota_nivel: d(h, "cota_nivel"),
                        caja: vector::<6>(h, "caja")?,
                    })
                })
                .collect(),
            elementos: lista(&o, "elementos")
                .iter()
                .map(|e| ElementoDatos {
                    id: e
                        .get("id")
                        .and_then(|v| {
                            v.as_i64()
                                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                        })
                        .unwrap_or(0),
                    categoria: t(e, "categoria"),
                    familia: t(e, "familia"),
                    tipo: t(e, "tipo"),
                    nivel: t(e, "nivel"),
                    fase_creada: t(e, "fase_creada"),
                    fase_demolida: t(e, "fase_demolida"),
                    materiales: textos(e, "materiales"),
                    propiedades: pares(e, "props"),
                    propiedades_del_tipo: pares(e, "props_tipo"),
                })
                .collect(),
        })
    }

    /// Una revision en un renglon: «n.º 2 · 2026-11-01 · Emision · para X».
    pub fn en_un_renglon(&self, r: &Revision, e: &Etiquetas) -> String {
        let numero = r
            .numero
            .clone()
            .or_else(|| r.secuencia.map(|s| s.to_string()));
        let partes: Vec<String> = [
            numero.map(|n| format!("{} {n}", e.numero_corto)),
            r.fecha.clone(),
            r.descripcion.clone(),
            r.emitida_a.as_ref().map(|x| format!("{} {x}", e.para)),
            r.emitida_por.as_ref().map(|x| format!("{} {x}", e.por)),
        ]
        .into_iter()
        .flatten()
        .collect();
        if partes.is_empty() {
            e.sin_datos.clone()
        } else {
            partes.join(" · ")
        }
    }

    /// **Los datos del proyecto**: cada renglon, su nombre y su valor (solo
    /// lo que el archivo trae).
    pub fn ficha_del_proyecto(&self, e: &Etiquetas) -> Vec<(String, String)> {
        let mut v = Vec::new();
        if let Some(p) = &self.proyecto {
            let mut pon = |n: &str, x: &Option<String>| {
                if let Some(x) = x {
                    v.push((n.to_string(), x.clone()));
                }
            };
            pon(&e.proyecto, &p.nombre);
            pon(&e.numero, &p.numero);
            pon(&e.edificio, &p.edificio);
            pon(&e.cliente, &p.cliente);
            let dir = p.direccion.as_ref().map(|d| {
                d.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            pon(&e.direccion, &dir);
            pon(&e.estado, &p.estado);
            pon(&e.fecha_emision, &p.fecha_emision);
            pon(&e.autor, &p.autor);
            pon(&e.organizacion, &p.organizacion);
            pon(&e.descripcion_organizacion, &p.descripcion_organizacion);
            v.extend(p.otros.iter().map(|(n, x)| (e.nombre(n), x.clone())));
        }
        v
    }

    /// Lo del archivo: la version de Revit con que se guardo y donde.
    pub fn ficha_del_archivo(&self, e: &Etiquetas) -> Vec<(String, String)> {
        let a = &self.archivo;
        let mut v = Vec::new();
        if let Some(r) = a.revit {
            let b = a
                .build
                .as_ref()
                .map(|b| format!(" ({b})"))
                .unwrap_or_default();
            v.push((e.guardado_con.clone(), format!("Revit {r}{b}")));
        }
        let mut pon = |n: &str, x: Option<String>| {
            if let Some(x) = x {
                v.push((n.to_string(), x));
            }
        };
        pon(&e.guardado_con, a.programa.clone());
        pon(&e.unidades, a.unidades.clone());
        pon(&e.guardado_en, a.guardado_en.clone());
        pon(&e.veces_guardado, a.veces_guardado.map(|x| x.to_string()));
        pon(&e.trabajo_compartido, a.trabajo_compartido.clone());
        pon(&e.modelo_central, a.modelo_central.clone());
        pon(&e.usuario, a.usuario.clone());
        pon(&e.idioma, a.idioma.clone());
        v
    }

    /// El cajetin de una lamina, renglon a renglon (con sus revisiones).
    pub fn ficha_de_la_lamina(&self, l: &Lamina, e: &Etiquetas) -> Vec<(String, String)> {
        let mut v = Vec::new();
        let mut pon = |n: &str, x: Option<String>| {
            if let Some(x) = x {
                v.push((n.to_string(), x));
            }
        };
        pon(&e.fecha_emision, l.fecha_emision.clone());
        pon(
            &e.fecha,
            l.fecha
                .clone()
                .filter(|f| Some(f) != l.fecha_emision.as_ref()),
        );
        pon(&e.dibujo, l.dibujado_por.clone());
        pon(&e.comprobo, l.comprobado_por.clone());
        pon(&e.diseno, l.disenado_por.clone());
        pon(&e.aprobo, l.aprobado_por.clone());
        pon(
            &e.vistas,
            (!l.vistas.is_empty()).then(|| l.vistas.join(", ")),
        );
        for k in &l.revisiones {
            if let Some(r) = usize::try_from(*k)
                .ok()
                .and_then(|k| self.revisiones.get(k))
            {
                v.push((e.revision.clone(), self.en_un_renglon(r, e)));
            }
        }
        v
    }

    /// **Las propiedades de un elemento** (por su indice en el modelo 3D):
    /// categoria, familia, tipo, nivel, fases y materiales, sus parametros y,
    /// aparte, los de su tipo. `None` si no hay nada que decir.
    pub fn ficha_del_elemento(
        &self,
        indice: usize,
        e: &Etiquetas,
    ) -> Option<Vec<(String, String)>> {
        let x = self.elementos.get(indice)?;
        let mut v = Vec::new();
        let mut pon = |n: &str, y: &Option<String>| {
            if let Some(y) = y {
                v.push((n.to_string(), y.clone()));
            }
        };
        pon(&e.categoria, &x.categoria);
        pon(&e.familia, &x.familia);
        pon(&e.tipo, &x.tipo);
        pon(&e.nivel, &x.nivel);
        pon(&e.fase_creada, &x.fase_creada);
        pon(&e.fase_demolida, &x.fase_demolida);
        if !x.materiales.is_empty() {
            let n = if x.materiales.len() == 1 {
                &e.material
            } else {
                &e.materiales
            };
            v.push((n.clone(), x.materiales.join(", ")));
        }
        v.extend(x.propiedades.iter().map(|(n, y)| (e.nombre(n), y.clone())));
        for (n, y) in &x.propiedades_del_tipo {
            v.push((format!("{n} ({})", e.del_tipo), y.clone()));
        }
        // Los de un modelo de calculo no tienen id (van con 0): su etiqueta
        // ya esta en sus propiedades.
        if x.id != 0 {
            v.push((e.id_revit.clone(), x.id.to_string()));
        }
        (v.len() > 1).then_some(v)
    }
}

/// Las etiquetas de las fichas, en el idioma de la app (las pone quien
/// las ensena; [`Etiquetas::default`] es el espanol de Android).
#[derive(Debug, Clone)]
pub struct Etiquetas {
    pub proyecto: String,
    pub numero: String,
    pub edificio: String,
    pub cliente: String,
    pub direccion: String,
    pub estado: String,
    pub fecha_emision: String,
    pub autor: String,
    pub organizacion: String,
    pub descripcion_organizacion: String,
    pub guardado_con: String,
    pub guardado_en: String,
    pub veces_guardado: String,
    pub trabajo_compartido: String,
    pub modelo_central: String,
    pub usuario: String,
    pub idioma: String,
    pub fecha: String,
    pub dibujo: String,
    pub comprobo: String,
    pub diseno: String,
    pub aprobo: String,
    pub vistas: String,
    pub revision: String,
    pub numero_corto: String,
    pub para: String,
    pub por: String,
    pub sin_datos: String,
    pub categoria: String,
    pub familia: String,
    pub tipo: String,
    pub nivel: String,
    pub fase_creada: String,
    pub fase_demolida: String,
    pub material: String,
    pub materiales: String,
    pub del_tipo: String,
    pub id_revit: String,
    /// Las unidades de un modelo de calculo.
    pub unidades: String,
    /// Los nombres de lo que dice un modelo de calculo
    /// (`lector_estructural::ficha`: «Longitud», «Nudo I», «Pisos»…), en el
    /// idioma de la app; lo que no esta, como viene.
    pub nombres: std::collections::HashMap<String, String>,
    /// «Carga { $patron }»: la carga de un patron sobre la pieza
    /// (`Carga MUERTA`); `{}` es el patron. Vacio: como viene.
    pub carga: String,
}

impl Etiquetas {
    /// El nombre de una propiedad en el idioma de la app ([`Etiquetas::nombres`]).
    pub fn nombre(&self, n: &str) -> String {
        if let Some(t) = self.nombres.get(n) {
            return t.clone();
        }
        match n.strip_prefix("Carga ") {
            Some(patron) if self.carga.contains("{}") => self.carga.replace("{}", patron),
            _ => n.to_string(),
        }
    }
}

impl Default for Etiquetas {
    fn default() -> Self {
        let s = |x: &str| x.to_string();
        Etiquetas {
            proyecto: s("Proyecto"),
            numero: s("Número"),
            edificio: s("Edificio"),
            cliente: s("Cliente"),
            direccion: s("Dirección"),
            estado: s("Estado"),
            fecha_emision: s("Fecha de emisión"),
            autor: s("Autor"),
            organizacion: s("Organización"),
            descripcion_organizacion: s("Descripción de la organización"),
            guardado_con: s("Guardado con"),
            guardado_en: s("Guardado en"),
            veces_guardado: s("Veces guardado"),
            trabajo_compartido: s("Trabajo compartido"),
            modelo_central: s("Modelo central"),
            usuario: s("Usuario"),
            idioma: s("Idioma"),
            fecha: s("Fecha"),
            dibujo: s("Dibujó"),
            comprobo: s("Comprobó"),
            diseno: s("Diseñó"),
            aprobo: s("Aprobó"),
            vistas: s("Vistas"),
            revision: s("Revisión"),
            numero_corto: s("n.º"),
            para: s("para"),
            por: s("por"),
            sin_datos: s("(sin datos)"),
            categoria: s("Categoría"),
            familia: s("Familia"),
            tipo: s("Tipo"),
            nivel: s("Nivel"),
            fase_creada: s("Fase de creación"),
            fase_demolida: s("Fase de derribo"),
            material: s("Material"),
            materiales: s("Materiales"),
            del_tipo: s("tipo"),
            id_revit: s("Id de Revit"),
            unidades: s("Unidades"),
            nombres: Default::default(),
            carga: String::new(),
        }
    }
}

// ------------------------------------------------------------ vistas.jsonl

/// Una vista de la lista. `clase`: `planta`, `techo`, `seccion`, `alzado`,
/// `dibujo`, `leyenda` o `lamina`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resumen {
    pub id: i64,
    pub clase: String,
    pub nombre: String,
    pub escala: Option<i64>,
    pub lamina: Option<String>,
    pub detalle: Option<String>,
    /// Laminas: su numero.
    pub numero: Option<String>,
    pub nivel: Option<String>,
    pub cota_nivel: Option<f64>,
    /// Cuantas rayas, arcos y textos trae de suyo.
    pub anotaciones: i64,
    /// Si trae todo dibujado y no corta el modelo (las de un modelo de
    /// calculo: ver [`Vista::solo_anotado`]).
    pub solo_anotado: bool,
}

impl Resumen {
    pub fn es_lamina(&self) -> bool {
        self.clase == "lamina"
    }

    /// Como se nombra: una lamina, «numero · nombre».
    pub fn titulo(&self) -> String {
        if self.es_lamina() {
            titulo(self.numero.as_deref(), &self.nombre)
        } else {
            self.nombre.clone()
        }
    }

    fn de(o: &Value) -> Option<Resumen> {
        Some(Resumen {
            id: i(o, "id")?,
            clase: t(o, "clase")?,
            nombre: t(o, "nombre").unwrap_or_default(),
            escala: i(o, "escala"),
            lamina: t(o, "hoja"),
            detalle: t(o, "detalle"),
            numero: t(o, "numero"),
            nivel: t(o, "nivel"),
            cota_nivel: d(o, "cota_nivel"),
            anotaciones: i(o, "anotaciones").unwrap_or(0),
            solo_anotado: si(o, "solo_anotado"),
        })
    }
}

/// Un texto ya colocado: `h` 0 izquierda, 1 derecha, 2 centro; `v` 0
/// arriba, 1 medio, 2 abajo; `giro` en grados.
#[derive(Debug, Clone, PartialEq)]
pub struct Letrero {
    pub capa: usize,
    pub x: f64,
    pub y: f64,
    pub alto: f64,
    pub giro: f64,
    pub h: u8,
    pub v: u8,
    pub texto: String,
}

/// Una vista puesta en una lamina: donde cae su origen (m de papel), su
/// escala (0,01 = 1:100) y su rotulo.
#[derive(Debug, Clone, PartialEq)]
pub struct Ventana {
    pub vista: i64,
    pub nombre: String,
    pub clase: String,
    pub escala: f64,
    pub o: [f64; 2],
    pub giro: i64,
    pub detalle: Option<String>,
    pub rotulo: Option<[f64; 2]>,
}

/// **Lo que dibuja una vista** (su renglon de `vistas.jsonl`).
#[derive(Debug, Clone, PartialEq)]
pub struct Vista {
    pub resumen: Resumen,
    /// El plano: origen (m) y ejes (a la derecha, arriba, hacia quien mira).
    pub o: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
    /// El recorte en el plano (x0, y0, x1, y1), si lo tiene.
    pub recorte: Option<[f64; 4]>,
    /// Secciones y alzados: hasta donde se ve hacia el fondo (m).
    pub fondo: Option<f64>,
    /// Plantas: la cota del corte, la del fondo y la del techo (m).
    pub corte: Option<f64>,
    pub suelo: Option<f64>,
    pub techo: Option<f64>,
    /// Los elementos escondidos a mano en la vista (ids de Revit).
    pub ocultos: Vec<i64>,
    /// Rayas: capa, x0, y0, x1, y1…
    pub rayas: Vec<f64>,
    /// Arcos: capa, cx, cy, radio, a0, a1 (grados, antihorario)…
    pub arcos: Vec<f64>,
    /// Triangulos rellenos: capa, x0, y0, x1, y1, x2, y2…
    pub rellenos: Vec<f64>,
    pub letreros: Vec<Letrero>,
    /// Laminas: la caja del papel y sus ventanas.
    pub papel: Option<[f64; 4]>,
    pub ventanas: Vec<Ventana>,
    /// **Si ya trae todo lo que se ve** y no hay que cortar el modelo 3D
    /// para ella (29-nov-2026, Android `fd27b67e`): las plantas y los
    /// alzados de un modelo de calculo (ETABS, SAP2000…), dibujados al
    /// leerlo con sus secciones, ejes y cotas.
    pub solo_anotado: bool,
}

impl Vista {
    /// Una vista vacia de la clase dicha, en el plano del modelo.
    pub fn vacia(resumen: Resumen) -> Vista {
        Vista {
            resumen,
            o: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
            recorte: None,
            fondo: None,
            corte: None,
            suelo: None,
            techo: None,
            ocultos: Vec::new(),
            rayas: Vec::new(),
            arcos: Vec::new(),
            rellenos: Vec::new(),
            letreros: Vec::new(),
            papel: None,
            ventanas: Vec::new(),
            solo_anotado: false,
        }
    }

    /// Una vista de su renglon de JSON; `None` si no se entiende.
    pub fn de_renglon(renglon: &str) -> Option<Vista> {
        let o: Value = serde_json::from_str(renglon).ok()?;
        let resumen = Resumen::de(&o)?;
        let letreros = lista(&o, "t")
            .iter()
            .filter_map(|e| {
                let a = e.as_array()?;
                if a.len() < 8 {
                    return None;
                }
                let n = |k: usize| a[k].as_f64().unwrap_or(0.0);
                Some(Letrero {
                    capa: n(0).max(0.0) as usize,
                    x: n(1),
                    y: n(2),
                    alto: n(3),
                    giro: n(4),
                    h: n(5).clamp(0.0, 2.0) as u8,
                    v: n(6).clamp(0.0, 2.0) as u8,
                    texto: a[7].as_str()?.to_string(),
                })
            })
            .collect();
        let ventanas = lista(&o, "ventanas")
            .iter()
            .filter_map(|w| {
                Some(Ventana {
                    vista: i(w, "vista")?,
                    nombre: t(w, "nombre").unwrap_or_default(),
                    clase: t(w, "clase").unwrap_or_else(|| "otra".into()),
                    escala: d(w, "escala").filter(|x| *x > 0.0).unwrap_or(0.01),
                    o: vector::<2>(w, "o")?,
                    giro: i(w, "giro").unwrap_or(0),
                    detalle: t(w, "detalle"),
                    rotulo: vector::<2>(w, "rotulo"),
                })
            })
            .collect();
        let corto = |mut v: Vec<f64>, k: usize| {
            let n = v.len() - v.len() % k;
            v.truncate(n);
            v
        };
        Some(Vista {
            resumen,
            o: vector::<3>(&o, "o").unwrap_or([0.0; 3]),
            x: vector::<3>(&o, "x").unwrap_or([1.0, 0.0, 0.0]),
            y: vector::<3>(&o, "y").unwrap_or([0.0, 1.0, 0.0]),
            z: vector::<3>(&o, "z").unwrap_or([0.0, 0.0, 1.0]),
            recorte: vector::<4>(&o, "recorte").filter(|r| r[2] > r[0] && r[3] > r[1]),
            fondo: d(&o, "fondo").filter(|x| *x > 0.0),
            corte: d(&o, "corte"),
            suelo: d(&o, "suelo"),
            techo: d(&o, "techo"),
            ocultos: lista(&o, "ocultos")
                .iter()
                .filter_map(Value::as_i64)
                .collect(),
            rayas: corto(numeros(&o, "l"), 5),
            arcos: corto(numeros(&o, "a"), 6),
            rellenos: corto(numeros(&o, "r"), 7),
            letreros,
            papel: vector::<4>(&o, "papel"),
            ventanas,
            solo_anotado: si(&o, "solo_anotado"),
        })
    }
}

/// Por que no hay indice: falta el archivo de las vistas o no se entiende.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallo {
    SinArchivo,
    Ilegible,
}

/// **El indice de las vistas**: los nombres de las capas de lo anotado (por
/// su numero) y las vistas y laminas que se pueden dibujar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Indice {
    pub capas: Vec<String>,
    pub vistas: Vec<Resumen>,
    /// **El color y el grosor de cada capa** (indice de AutoCAD y
    /// centesimas de milimetro), si el archivo los dice
    /// (`"estilos":[[color,grosor],…]`: los dibujos de un modelo de calculo,
    /// 29-nov-2026); vacio si no (los de un Revit llevan los de siempre, por
    /// su numero).
    pub estilos: Vec<[i32; 2]>,
}

impl Indice {
    /// Del primer renglon de `vistas.jsonl`.
    pub fn de_texto(primer_renglon: &str) -> Option<Indice> {
        let o: Value = serde_json::from_str(primer_renglon).ok()?;
        o.as_object()?;
        Some(Indice {
            capas: textos(&o, "capas"),
            vistas: lista(&o, "indice").iter().filter_map(Resumen::de).collect(),
            estilos: lista(&o, "estilos")
                .iter()
                .map(|e| {
                    let n = |k: usize, si_no: i32| {
                        e.get(k).and_then(Value::as_i64).map_or(si_no, |x| x as i32)
                    };
                    [n(0, 7), n(1, 18)]
                })
                .collect(),
        })
    }

    /// El indice de un modelo leido, o por que no lo hay.
    pub fn leer(px3d: &Path) -> Result<Indice, Fallo> {
        let f = std::fs::File::open(ruta_de_las_vistas(px3d)).map_err(|_| Fallo::SinArchivo)?;
        let mut r = std::io::BufReader::new(f);
        let mut primero = String::new();
        match r.read_line(&mut primero) {
            Ok(0) => Err(Fallo::SinArchivo),
            Ok(_) => Indice::de_texto(primero.trim_end()).ok_or(Fallo::Ilegible),
            Err(_) => Err(Fallo::Ilegible),
        }
    }

    pub fn resumen(&self, id: i64) -> Option<&Resumen> {
        self.vistas.iter().find(|r| r.id == id)
    }

    /// **La planta ya dibujada del nivel `nivel`** (su indice en
    /// [`Indice::vistas`]), si el modelo la trae (29-nov-2026, Android
    /// `AbrirDelModelo.plantaDibujada`: un modelo de calculo dibuja al
    /// leerlo la planta de cada piso con las columnas con su seccion, las
    /// vigas con su ancho, las losas, los ejes y las cotas; mejor que cortar
    /// su 3D, que daba «una rejilla de lineas finas y un cuadrado»).
    pub fn planta_dibujada(&self, nivel: &str) -> Option<usize> {
        self.vistas.iter().position(|r| {
            r.solo_anotado && r.clase == "planta" && r.nivel.as_deref() == Some(nivel)
        })
    }
}

/// **Lo que dibuja la vista `id`**: se busca su renglon (empieza por
/// `{"id":N,`) y solo ese se entiende.
pub fn leer_vista(px3d: &Path, id: i64) -> Option<Vista> {
    let f = std::fs::File::open(ruta_de_las_vistas(px3d)).ok()?;
    let principio = format!("{{\"id\":{id},");
    std::io::BufReader::with_capacity(1 << 16, f)
        .lines()
        .map_while(Result::ok)
        .find(|r| r.starts_with(&principio))
        .and_then(|r| Vista::de_renglon(&r))
}

/// Como se dice la clase de una vista (para agrupar en el menu): la clave
/// de la traduccion.
pub fn clave_de_clase(clase: &str) -> &'static str {
    match clase {
        "planta" => "revit-clase-plantas",
        "techo" => "revit-clase-techos",
        "seccion" => "revit-clase-secciones",
        "alzado" => "revit-clase-alzados",
        "dibujo" => "revit-clase-dibujos",
        "leyenda" => "revit-clase-leyendas",
        "lamina" => "revit-clase-laminas",
        _ => "revit-clase-otras",
    }
}

/// El orden de las clases en la lista.
pub const ORDEN_DE_CLASES: [&str; 7] = [
    "planta", "techo", "seccion", "alzado", "dibujo", "leyenda", "lamina",
];

/// **El orden de dos vistas de una misma clase en la lista** (Android
/// `FichaDelModelo`, `Plantas` y `Cortes`): las plantas y los techos **de
/// arriba abajo, como se lee un edificio** (por la cota de su nivel, la mas
/// alta primero; las que no la dicen, al final) y, en cada nivel, por
/// nombre; las demas, por nombre. Asi las de un ETABS salen «Story12,
/// Story11… Story1, Base» y no «Base, Story1, Story10, Story11, Story12,
/// Story2…».
pub fn orden_en_su_clase(a: &Resumen, b: &Resumen) -> std::cmp::Ordering {
    let nombre = |r: &Resumen| r.nombre.to_lowercase();
    if matches!(a.clase.as_str(), "planta" | "techo") {
        let cota = |r: &Resumen| r.cota_nivel.unwrap_or(-1e9);
        cota(b)
            .total_cmp(&cota(a))
            .then_with(|| nombre(a).cmp(&nombre(b)))
    } else {
        nombre(a).cmp(&nombre(b))
    }
}

// ------------------------------------------------------------ laminas

/// Una forma de comparar textos: compuesta, sin espacios de mas (tampoco los
/// duros) y en minusculas.
pub fn normal(s: Option<&str>) -> String {
    s.unwrap_or("")
        .replace('\u{a0}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// **Cada lamina del cajetin con la que se puede dibujar**
/// (`LaminasDelModelo.kt`): por el id de la hoja; si no, por numero y
/// nombre normalizados; solo por numero; y solo por nombre si no hay duda.
/// Las del cajetin en su orden, cada una con su indice en `dibujables` si
/// lo hay, y detras las dibujables sin cajetin.
pub fn emparejar(
    laminas: &[Lamina],
    dibujables: &[Resumen],
) -> Vec<(Option<usize>, Option<usize>)> {
    let mut pareja: Vec<Option<usize>> = vec![None; laminas.len()];
    let mut usadas = vec![false; dibujables.len()];
    type Clave<'a, T> = &'a dyn Fn(&T) -> Option<String>;
    let mut paso = |clave: Clave<'_, Lamina>, suya: Clave<'_, Resumen>, sin_dudas: bool| {
        let mut por_clave: std::collections::HashMap<String, Vec<usize>> = Default::default();
        for (k, r) in dibujables.iter().enumerate() {
            if !usadas[k]
                && let Some(c) = suya(r).filter(|c| !c.is_empty())
            {
                por_clave.entry(c).or_default().push(k);
            }
        }
        let mut pedidas: std::collections::BTreeMap<String, Vec<usize>> = Default::default();
        for (k, l) in laminas.iter().enumerate() {
            if pareja[k].is_none()
                && let Some(c) = clave(l).filter(|c| !c.is_empty())
            {
                pedidas.entry(c).or_default().push(k);
            }
        }
        for (c, cuales) in pedidas {
            let candidatas: Vec<usize> = por_clave
                .get(&c)
                .map(|v| v.iter().copied().filter(|k| !usadas[*k]).collect())
                .unwrap_or_default();
            if candidatas.is_empty() || (sin_dudas && (candidatas.len() > 1 || cuales.len() > 1)) {
                continue;
            }
            for (l, r) in cuales.into_iter().zip(candidatas) {
                pareja[l] = Some(r);
                usadas[r] = true;
            }
        }
    };
    paso(
        &|l: &Lamina| l.vista.map(|v| v.to_string()),
        &|r: &Resumen| Some(r.id.to_string()),
        false,
    );
    let ambos = |numero: Option<&str>, nombre: &str| {
        let n = normal(numero);
        (!n.is_empty()).then(|| format!("{n}\u{0}{}", normal(Some(nombre))))
    };
    paso(
        &|l: &Lamina| ambos(l.numero.as_deref(), &l.nombre),
        &|r: &Resumen| ambos(r.numero.as_deref(), &r.nombre),
        false,
    );
    paso(
        &|l: &Lamina| Some(normal(l.numero.as_deref())),
        &|r: &Resumen| Some(normal(r.numero.as_deref())),
        false,
    );
    paso(
        &|l: &Lamina| Some(normal(Some(&l.nombre))),
        &|r: &Resumen| Some(normal(Some(&r.nombre))),
        true,
    );
    let mut v: Vec<(Option<usize>, Option<usize>)> =
        (0..laminas.len()).map(|k| (Some(k), pareja[k])).collect();
    // Detras, las dibujables que no tienen cajetin.
    let usadas: std::collections::HashSet<usize> = pareja.iter().flatten().copied().collect();
    v.extend(
        (0..dibujables.len())
            .filter(|k| !usadas.contains(k))
            .map(|k| (None, Some(k))),
    );
    v
}

// ------------------------------------------------------------ tablas.json

/// Una tabla de planificacion ya rellena. `aproximada`: con filtros que no
/// se saben aplicar (puede traer filas de mas).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabla {
    pub id: i64,
    pub nombre: String,
    pub categoria: Option<String>,
    pub columnas: Vec<String>,
    pub filas: Vec<Vec<String>>,
    pub aproximada: bool,
}

impl Tabla {
    pub fn de(px3d: &Path) -> Vec<Tabla> {
        std::fs::read_to_string(ruta_de_las_tablas(px3d))
            .map(|t| Tabla::de_texto(&t))
            .unwrap_or_default()
    }

    pub fn de_texto(texto: &str) -> Vec<Tabla> {
        let Ok(o) = serde_json::from_str::<Value>(texto) else {
            return Vec::new();
        };
        let cadenas = |e: Option<&Value>| -> Vec<String> {
            e.and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| x.as_str().unwrap_or("").to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        lista(&o, "tablas")
            .iter()
            .filter_map(|x| {
                let columnas = cadenas(x.get("columnas"));
                if columnas.is_empty() {
                    return None;
                }
                Some(Tabla {
                    id: i(x, "id").unwrap_or(0),
                    nombre: t(x, "nombre").unwrap_or_else(|| "Tabla".into()),
                    categoria: t(x, "categoria"),
                    columnas,
                    filas: lista(x, "filas").iter().map(|f| cadenas(Some(f))).collect(),
                    aproximada: x
                        .get("aproximada")
                        .is_some_and(|a| a.as_bool() == Some(true) || a.as_str() == Some("true")),
                })
            })
            .collect()
    }

    /// **La tabla como CSV** (con la marca de UTF-8, para que Excel lea los
    /// acentos).
    pub fn csv(&self) -> String {
        fn campo(s: &str) -> String {
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        }
        let mut s = String::from("\u{feff}");
        s.push_str(
            &self
                .columnas
                .iter()
                .map(|c| campo(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        s.push_str("\r\n");
        for f in &self.filas {
            let v: Vec<String> = (0..self.columnas.len())
                .map(|k| campo(f.get(k).map(String::as_str).unwrap_or("")))
                .collect();
            s.push_str(&v.join(","));
            s.push_str("\r\n");
        }
        s
    }
}

/// El nombre de un archivo hecho de un modelo: «modelo - lo que es.ext»,
/// sin lo que un sistema de archivos no deja.
pub fn nombre_de_archivo(modelo: &str, que: &str, extension: &str) -> String {
    let base = modelo.rsplit_once('.').map_or(modelo, |(b, _)| b);
    let s: String = format!("{base} - {que}")
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || (c as u32) < 0x20
            {
                '_'
            } else {
                c
            }
        })
        .take(110)
        .collect();
    format!("{s}.{extension}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Las plantas de un ETABS, de arriba abajo por su cota (y por nombre en
    /// el mismo nivel); los alzados, por nombre.
    #[test]
    fn las_plantas_van_de_arriba_abajo_y_lo_demas_por_nombre() {
        let r = |clase: &str, nombre: &str, cota: Option<f64>| Resumen {
            clase: clase.into(),
            nombre: nombre.into(),
            cota_nivel: cota,
            ..Default::default()
        };
        let mut v = [
            r("planta", "Base", Some(0.0)),
            r("planta", "Story10", Some(30.0)),
            r("planta", "Story2", Some(6.0)),
            r("planta", "sin cota", None),
            r("planta", "Story1", Some(3.0)),
            r("planta", "Story1 - B", Some(3.0)),
        ];
        v.sort_by(orden_en_su_clase);
        let n: Vec<&str> = v.iter().map(|r| r.nombre.as_str()).collect();
        assert_eq!(
            n,
            [
                "Story10",
                "Story2",
                "Story1",
                "Story1 - B",
                "Base",
                "sin cota"
            ]
        );
        // Caso negativo: un alzado no mira la cota, solo el nombre.
        let mut a = [r("alzado", "B", Some(9.0)), r("alzado", "a", Some(1.0))];
        a.sort_by(orden_en_su_clase);
        assert_eq!(a[0].nombre, "a");
    }

    #[test]
    fn los_datos_se_leen_y_se_dicen() {
        let texto = r#"{"version":1,"archivo":{"revit":2024,"build":"x"},
            "proyecto":{"nombre":"Casa","direccion":"Calle 1\n  Lima","otros":[["Clave","Valor"]]},
            "revisiones":[{"secuencia":1,"fecha":"2026-11-01","descripcion":"Emision"}],
            "hojas":[{"numero":"A101","nombre":"Planta","revisiones":[0],"vistas":["Nivel 1"],"vista":42}],
            "vistas":[{"nombre":"Nivel 1","clase":"planta","escala":100,"corte":1.2}],
            "ejes":[{"nombre":"A","a":[0,0],"b":[10,0]},{"nombre":"B","a":[0,0],"b":[10,10],"m":[3,7]}],
            "habitaciones":[{"nombre":"Sala","numero":"1","caja":[0,0,0,4,4,3]}],
            "elementos":[{"id":7,"categoria":"Muros","materiales":["Ladrillo"],"props":[["Mark","12"]]},{"id":8}]}"#;
        let d = Datos::de_texto(texto).unwrap();
        let e = Etiquetas::default();
        assert_eq!(d.archivo.revit, Some(2024));
        let p = d.ficha_del_proyecto(&e);
        assert!(p.contains(&("Proyecto".into(), "Casa".into())));
        assert!(p.contains(&("Dirección".into(), "Calle 1, Lima".into())));
        assert!(p.contains(&("Clave".into(), "Valor".into())));
        assert_eq!(d.laminas[0].titulo(), "A101 · Planta");
        assert_eq!(d.laminas[0].vista, Some(42));
        let l = d.ficha_de_la_lamina(&d.laminas[0], &e);
        assert!(
            l.iter()
                .any(|(n, v)| n == "Revisión" && v == "n.º 1 · 2026-11-01 · Emision")
        );
        assert_eq!(d.ejes[1].m, Some([3.0, 7.0]));
        assert_eq!(d.habitaciones[0].centro(), [2.0, 2.0]);
        let f = d.ficha_del_elemento(0, &e).unwrap();
        assert!(f.contains(&("Material".into(), "Ladrillo".into())));
        assert!(f.contains(&("Mark".into(), "12".into())));
        // Caso negativo: de un elemento sin nada solo su id: no hay ficha; ni de uno que no esta.
        assert!(d.ficha_del_elemento(1, &e).is_none());
        assert!(d.ficha_del_elemento(9, &e).is_none());
        assert!(Datos::de_texto("no es json").is_none());
        assert!(Datos::de_texto("[1,2]").is_none());
    }

    #[test]
    fn el_indice_y_un_renglon_de_vista() {
        let i = Indice::de_texto(r#"{"version":1,"capas":["A","B"],"indice":[{"id":5,"clase":"planta","nombre":"N1","escala":50},{"id":6,"clase":"lamina","nombre":"Planta","numero":"A1"},{"clase":"x"}]}"#).unwrap();
        assert_eq!(i.capas, ["A", "B"]);
        assert_eq!(i.vistas.len(), 2);
        assert_eq!(i.vistas[1].titulo(), "A1 · Planta");
        let v = Vista::de_renglon(r#"{"id":5,"clase":"planta","nombre":"N1","o":[1,2,3],"recorte":[0,0,4,3],"l":[0,0,0,1,1,9],"a":[1,0,0,1,0,360],"t":[[0,1,1,0.2,0,2,1,"Hola"]],"ventanas":[{"vista":9,"o":[0.1,0.2],"escala":0.02}]}"#).unwrap();
        assert_eq!(v.o, [1.0, 2.0, 3.0]);
        assert_eq!(v.rayas.len(), 5);
        assert_eq!(v.arcos.len(), 6);
        assert_eq!(v.letreros[0].texto, "Hola");
        assert_eq!(v.ventanas[0].escala, 0.02);
        // Caso negativo: un recorte vacio no vale; un renglon sin id, tampoco.
        let w = Vista::de_renglon(r#"{"id":1,"clase":"seccion","recorte":[0,0,0,3]}"#).unwrap();
        assert!(w.recorte.is_none());
        assert!(Vista::de_renglon(r#"{"clase":"planta"}"#).is_none());
    }

    #[test]
    fn las_laminas_se_emparejan_por_id_numero_y_nombre() {
        let l = |numero: &str, nombre: &str, vista: Option<i64>| Lamina {
            numero: (!numero.is_empty()).then(|| numero.to_string()),
            nombre: nombre.into(),
            vista,
            ..Default::default()
        };
        let r = |id: i64, numero: &str, nombre: &str| Resumen {
            id,
            clase: "lamina".into(),
            numero: (!numero.is_empty()).then(|| numero.to_string()),
            nombre: nombre.into(),
            ..Default::default()
        };
        let laminas = [
            l("A1", "x", Some(30)),
            l("A2 ", "Planta  Baja", None),
            l("A3", "otro", None),
            l("", "Sola", None),
            l("", "Doble", None),
        ];
        let dibujables = [
            r(10, "A2", "planta baja"),
            r(30, "Z", "z"),
            r(40, "a3", "distinto"),
            r(50, "", "sola"),
            r(60, "", "Doble"),
            r(61, "", "doble"),
            r(70, "Q", "suelta"),
        ];
        let v = emparejar(&laminas, &dibujables);
        assert_eq!(v[0], (Some(0), Some(1)));
        assert_eq!(v[1], (Some(1), Some(0)));
        assert_eq!(v[2], (Some(2), Some(2)));
        assert_eq!(v[3], (Some(3), Some(3)));
        // Caso negativo: dos candidatas por nombre: sin pareja.
        assert_eq!(v[4], (Some(4), None));
        assert!(v.contains(&(None, Some(6))));
    }

    #[test]
    fn las_tablas_y_su_csv() {
        let t = Tabla::de_texto(
            r#"{"version":1,"tablas":[{"id":3,"nombre":"Puertas","columnas":["Marca","Nota"],"filas":[["1","a, b"],["2"]],"aproximada":true},{"id":4,"columnas":[]}]}"#,
        );
        assert_eq!(t.len(), 1);
        assert!(t[0].aproximada);
        assert_eq!(t[0].csv(), "\u{feff}Marca,Nota\r\n1,\"a, b\"\r\n2,\r\n");
        assert!(Tabla::de_texto("x").is_empty());
        assert_eq!(
            nombre_de_archivo("obra.rvt", "A1: planta", "dxf"),
            "obra - A1_ planta.dxf"
        );
    }
}
