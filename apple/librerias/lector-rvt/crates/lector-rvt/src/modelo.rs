//! El modelo entero: elementos, familias y tipos, niveles, fases,
//! parametros, vistas y hojas, materiales y subproyectos, sacados del grafo
//! de objetos en una pasada por las particiones.
//!
//! Las particiones se leen de a una (o varias a la vez con la feature
//! `paralelo`; nunca en Wasm) y se sueltan al terminar. Si un elemento esta
//! en varias particiones, vale la copia de la ultima (la de numero mas alto;
//! medido por rvt-rs en RE-145: donde las copias difieren, la de la ultima
//! particion es la actual en 1518 de 1522 casos).

use crate::Revit;
use crate::elementos::{self, ElementoModelo, categorias};
use crate::error::Resultado;
use crate::esquema::Esquema;
use crate::grafo::documento::{self, ElementoLeido, Que};
use crate::grafo::{self, Acceso};
use crate::materiales::{self, Material};
use crate::parametros::{self, Definicion};
use crate::vistas::{self, ClaseVista, Hoja, Ventana, Vista};
use std::collections::BTreeMap;

/// Un nivel del modelo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct NivelModelo {
    pub id: u32,
    pub nombre: String,
    /// Cota en pies (el origen de su plano).
    pub cota_pies: f64,
    pub cota_m: f64,
    /// Si es una planta del edificio (`m_isBuildingStory`).
    pub planta: Option<bool>,
    /// El tipo de nivel.
    pub tipo: Option<u32>,
}

/// Un estilo grafico (`GStyleElem`): el de una categoria o subcategoria,
/// con su material. Los solidos de la geometria nombran el suyo
/// ([`crate::geometria::TramoMaterial::estilo`]).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EstiloGrafico {
    pub id: u32,
    /// La categoria: negativa, integrada (`BuiltInCategory`: -2001121 es la
    /// fuente de luz de una luminaria); positiva, una subcategoria.
    pub categoria: Option<i64>,
    /// El material de la categoria, si tiene.
    pub material: Option<u32>,
}

/// Una fase.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Fase {
    pub id: u32,
    pub nombre: Option<String>,
}

/// **Un eje de la rejilla** (`Grid`) recto: su nombre («1», «A») y sus dos
/// extremos en planta, en pies. Sale del plano vertical del eje
/// (`m_pSurface`: origen, direccion horizontal y su envolvente). Un eje en
/// arco (`CylSurf` de eje vertical) da sus extremos y [`Eje::medio`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Eje {
    pub id: u32,
    pub nombre: String,
    /// Un extremo (x, y, z), en pies.
    pub a: [f64; 3],
    /// El otro.
    pub b: [f64; 3],
    /// En un eje en arco, el punto de en medio del arco (el arco pasa por
    /// `a`, `medio` y `b`); `None` en uno recto.
    pub medio: Option<[f64; 3]>,
}

/// Un eje en arco: su `CylSurf` (`m_center + r·(cos u·m_xVec + sin u·m_yVec)
/// + v·m_zVec`) de eje vertical, y el tramo de `u` de su envolvente.
fn eje_en_arco(a: &Acceso<'_>, id: u32, nombre: String, sup: u32) -> Option<Eje> {
    let c = vistas::tres(a.reales(sup, "m_center"))?;
    let x = vistas::tres(a.reales(sup, "m_xVec"))?;
    let y = vistas::tres(a.reales(sup, "m_yVec"))?;
    let z = vistas::tres(a.reales(sup, "m_zVec"))?;
    let r = a.real(sup, "m_radius")?;
    if z[2].abs() < 0.99 || !(r.is_finite() && r > 1e-6) {
        return None;
    }
    let env = a.sub(sup, "m_Envelope")?;
    let esquinas = a.lista(env, "m_corners");
    if esquinas.len() != 2 {
        return None;
    }
    let u = |i: usize| esquinas[i].como_lista().first().and_then(|v| v.como_real());
    let (u0, u1) = (u(0)?, u(1)?);
    if ![u0, u1]
        .iter()
        .chain(&c)
        .chain(&x)
        .chain(&y)
        .all(|v| v.is_finite())
        || (u1 - u0).abs() < 1e-9
    {
        return None;
    }
    let en = |t: f64| {
        let (co, si) = (t.cos(), t.sin());
        [
            c[0] + r * (co * x[0] + si * y[0]),
            c[1] + r * (co * x[1] + si * y[1]),
            c[2],
        ]
    };
    Some(Eje {
        id,
        nombre,
        a: en(u0),
        b: en(u1),
        medio: Some(en((u0 + u1) / 2.0)),
    })
}

fn eje_de(a: &Acceso<'_>, id: u32) -> Option<Eje> {
    let nombre = a.cadena(0, "m_text")?.to_string();
    let plano = a.sub(0, "m_pSurface")?;
    if a.clase(plano) == Some("CylSurf") {
        return eje_en_arco(a, id, nombre, plano);
    }
    if a.clase(plano) != Some("Plane") {
        return None;
    }
    let o = vistas::tres(a.reales(plano, "m_origin"))?;
    let xv = vistas::tres(a.reales(plano, "m_xVec"))?;
    let yv = vistas::tres(a.reales(plano, "m_yVec"))?;
    // El plano del eje es vertical: de sus dos direcciones una es la del
    // eje en planta y la otra sube (segun el archivo, la primera o la
    // segunda). Vale la horizontal, con su lado de la envolvente.
    let (x, k) = if xv[2].abs() <= yv[2].abs() {
        (xv, 0)
    } else {
        (yv, 1)
    };
    if x[2].abs() > 0.5 {
        return None;
    }
    let env = a.sub(plano, "m_Envelope")?;
    let esquinas = a.lista(env, "m_corners");
    if esquinas.len() != 2 {
        return None;
    }
    let u = |i: usize| esquinas[i].como_lista().get(k).and_then(|v| v.como_real());
    let (u0, u1) = (u(0)?, u(1)?);
    if ![u0, u1].iter().chain(&o).chain(&x).all(|v| v.is_finite()) || (u1 - u0).abs() < 1e-9 {
        return None;
    }
    let en = |t: f64| [o[0] + x[0] * t, o[1] + x[1] * t, o[2] + x[2] * t];
    Some(Eje {
        id,
        nombre,
        a: en(u0),
        b: en(u1),
        medio: None,
    })
}

/// **Una revision del proyecto** (`ProjectRevision`): lo que sale en la
/// tabla de revisiones de las hojas.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Revision {
    pub id: u32,
    /// `m_sequenceNumber`: su orden en el proyecto (desde 1).
    pub secuencia: Option<i64>,
    /// `m_date`, tal como esta escrita.
    pub fecha: Option<String>,
    /// `m_description`.
    pub descripcion: Option<String>,
    /// `m_issuedBy`.
    pub emitida_por: Option<String>,
    /// `m_issuedTo`.
    pub emitida_a: Option<String>,
    /// `m_numberStr`: su numero, si lo lleva escrito.
    pub numero: Option<String>,
}

/// **Los datos del proyecto** (`ProjectInfo`, «Informacion de proyecto» de
/// Revit): los parametros integrados de ese elemento. Lo vacio queda en
/// `None`.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct DatosDelProyecto {
    /// `PROJECT_NAME`.
    pub nombre: Option<String>,
    /// `PROJECT_NUMBER`.
    pub numero: Option<String>,
    /// `CLIENT_NAME`.
    pub cliente: Option<String>,
    /// `PROJECT_ADDRESS`.
    pub direccion: Option<String>,
    /// `PROJECT_STATUS`.
    pub estado: Option<String>,
    /// `PROJECT_ISSUE_DATE`, tal como esta escrita.
    pub fecha_emision: Option<String>,
    /// `PROJECT_AUTHOR`.
    pub autor: Option<String>,
    /// `PROJECT_ORGANIZATION_NAME`.
    pub organizacion: Option<String>,
    /// `PROJECT_ORGANIZATION_DESCRIPTION`.
    pub descripcion_organizacion: Option<String>,
    /// `PROJECT_BUILDING_NAME`.
    pub edificio: Option<String>,
    /// Los demas parametros del elemento (los de proyecto que anade cada
    /// oficina), con su nombre.
    pub otros: Vec<(String, String)>,
}

impl DatosDelProyecto {
    /// De los parametros del elemento `ProjectInfo` (ya con sus nombres).
    pub fn de_elemento(e: &ElementoModelo) -> Self {
        let mut d = DatosDelProyecto::default();
        for p in &e.parametros {
            let parametros::ValorParametro::Texto(t) = &p.valor else {
                continue;
            };
            let t = t.trim();
            if t.is_empty() {
                continue;
            }
            let hueco = match p.id {
                -1006317 => &mut d.nombre,
                -1006316 => &mut d.numero,
                -1006319 => &mut d.cliente,
                -1006318 => &mut d.direccion,
                -1006320 => &mut d.estado,
                -1006321 => &mut d.fecha_emision,
                -1019005 => &mut d.autor,
                -1019008 => &mut d.organizacion,
                -1019007 => &mut d.descripcion_organizacion,
                -1019006 => &mut d.edificio,
                _ => {
                    // Los de proyecto que anade cada oficina; no los que son
                    // datos de un programa (un XML de ajustes de impresion
                    // de 9 KB en la muestra alemana).
                    if let Some(n) = p.nombre.as_ref().filter(|_| p.id > 0)
                        && t.chars().count() <= 200
                        && !t.starts_with('<')
                    {
                        d.otros.push((n.clone(), t.to_string()));
                    }
                    continue;
                }
            };
            *hueco = Some(t.to_string());
        }
        d
    }
}

/// Un subproyecto (workset), de `Global/PartitionTable`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Subproyecto {
    pub id: u32,
    pub nombre: String,
    pub guid: Option<String>,
    /// `m_type`: 1 los del usuario en las muestras; los demas, de vistas,
    /// familias y estandares.
    pub tipo: Option<i64>,
    pub borrado: bool,
}

/// Una familia.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Familia {
    pub id: u32,
    pub nombre: String,
    pub categoria: Option<i64>,
    pub tipos: Vec<u32>,
    pub en_sitio: bool,
}

/// Cuanto se leyo.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Estadistica {
    pub particiones: usize,
    pub registros_leidos: usize,
    pub registros_fallidos: usize,
    /// Elementos con copias en mas de una particion.
    pub copias: usize,
}

/// El modelo.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Modelo {
    /// Por id.
    pub elementos: Vec<ElementoModelo>,
    pub familias: Vec<Familia>,
    pub niveles: Vec<NivelModelo>,
    pub fases: Vec<Fase>,
    pub definiciones: Vec<Definicion>,
    pub materiales: Vec<Material>,
    /// Los estilos graficos, por id.
    pub estilos: Vec<EstiloGrafico>,
    pub vistas: Vec<Vista>,
    pub hojas: Vec<Hoja>,
    /// Las revisiones del proyecto, por su secuencia.
    pub revisiones: Vec<Revision>,
    /// Los ejes rectos de la rejilla, por id.
    pub ejes: Vec<Eje>,
    /// Los datos del proyecto (`ProjectInfo`), si el documento los trae.
    pub proyecto: Option<DatosDelProyecto>,
    /// Las anotaciones de las vistas (textos, cotas, etiquetas…).
    pub anotaciones: crate::anotaciones::Anotaciones,
    /// Las tablas de planificacion, por id.
    pub tablas: Vec<crate::tablas::Tabla>,
    pub subproyectos: Vec<Subproyecto>,
    pub estadistica: Estadistica,
}

impl Modelo {
    /// Un elemento por id (busqueda binaria).
    pub fn elemento(&self, id: u32) -> Option<&ElementoModelo> {
        self.elementos
            .binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &self.elementos[i])
    }
    /// Un estilo grafico por id (busqueda binaria).
    pub fn estilo(&self, id: u32) -> Option<&EstiloGrafico> {
        self.estilos
            .binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &self.estilos[i])
    }
    /// El nombre de un elemento (si tiene).
    pub fn nombre(&self, id: u32) -> Option<&str> {
        self.elemento(id)?.nombre.as_deref()
    }

    /// **La planta de un elemento**: el id del nivel que es planta del
    /// edificio (`m_isBuildingStory`) en el que cae. Un visor y el IFC
    /// agrupan por plantas, y un Revit de estructuras tiene casi todo en
    /// niveles que no lo son («L2 TOS», el tope del acero) o sin nivel:
    ///
    /// - si su nivel es una planta, esa;
    /// - si su nivel no es planta, la planta mas cercana en altura;
    /// - sin nivel, por su caja: lo horizontal (vigas, losas, techos,
    ///   cimientos) va con la planta mas cercana a su cara de arriba, que
    ///   es la que sostiene; lo demas, con la planta sobre la que se apoya
    ///   (la mas alta que no pasa de su base).
    ///
    /// `caja` da la caja de lo que se dibuja del elemento (en pies), si
    /// quien llama la tiene; solo se pide cuando hace falta. Sin ella vale
    /// la de la cabecera del elemento, que a veces abarca de mas (la de una
    /// luminaria incluye el cono de su luz, que baja metros).
    ///
    /// `None` si el modelo no tiene plantas o el elemento no tiene ni nivel
    /// ni caja.
    pub fn planta_de(
        &self,
        e: &ElementoModelo,
        caja: impl FnOnce() -> Option<[f64; 6]>,
    ) -> Option<u32> {
        let plantas = || self.niveles.iter().filter(|n| n.planta != Some(false));
        let cercana = |z: f64| {
            plantas()
                .min_by(|a, b| {
                    (a.cota_pies - z)
                        .abs()
                        .total_cmp(&(b.cota_pies - z).abs())
                        .then(a.cota_pies.total_cmp(&b.cota_pies))
                })
                .map(|n| n.id)
        };
        if let Some(n) = e
            .nivel
            .and_then(|n| self.niveles.iter().find(|x| x.id == n))
        {
            return if n.planta != Some(false) {
                Some(n.id)
            } else {
                cercana(n.cota_pies)
            };
        }
        let c = caja()
            .or(e.caja)
            .filter(|c| c.iter().all(|x| x.is_finite()) && c[2] <= c[5])?;
        const HORIZONTALES: &[&str] = &[
            "OST_StructuralFraming",
            "OST_Floors",
            "OST_Roofs",
            "OST_Ceilings",
            "OST_StructuralFoundation",
        ];
        if e.categoria_nombre
            .as_deref()
            .is_some_and(|n| HORIZONTALES.contains(&n))
        {
            return cercana(c[5]);
        }
        // Un pie de holgura: una columna que arranca algo por debajo de su
        // planta (hasta la zapata) sigue siendo de esa planta.
        const HOLGURA: f64 = 1.0;
        plantas()
            .filter(|n| n.cota_pies <= c[2] + HOLGURA)
            .max_by(|a, b| a.cota_pies.total_cmp(&b.cota_pies))
            .or_else(|| plantas().min_by(|a, b| a.cota_pies.total_cmp(&b.cota_pies)))
            .map(|n| n.id)
    }
}

/// Un enlace a un elemento: el elemento del que sale, y su id, categoria y
/// si es de un ejemplar.
type Enlace = (u32, (i64, i64, Option<bool>));

/// Lo que se saca de una particion.
#[derive(Default)]
struct Parcial {
    elementos: Vec<ElementoModelo>,
    definiciones: Vec<Definicion>,
    /// Con el elemento del que sale cada uno (para ordenarlos).
    enlaces: Vec<Enlace>,
    materiales: Vec<Material>,
    estilos: Vec<EstiloGrafico>,
    vistas: Vec<Vista>,
    ventanas: Vec<Ventana>,
    dibujos: Vec<(u32, Vec<u32>)>,
    recortes: Vec<(u32, vistas::Recorte)>,
    niveles: Vec<NivelModelo>,
    fases: Vec<Fase>,
    revisiones: Vec<Revision>,
    ejes: Vec<Eje>,
    anotaciones: crate::anotaciones::Anotaciones,
    tablas: Vec<crate::tablas::Tabla>,
    /// Los planos de trabajo (`SketchPlane`) con la referencia sobre la que
    /// estan (un nivel, un plano de referencia, una rejilla) y la altura de
    /// su origen, en pies.
    planos: Vec<(u32, (u32, f64))>,
    /// Los elementos sin nivel propio que estan sobre un plano de trabajo.
    en_plano: Vec<(u32, u32)>,
    leidos: usize,
    fallidos: usize,
}

impl Parcial {
    /// Lo de `o` detras de lo de este (lo leido despues).
    fn juntar(&mut self, o: Parcial) {
        self.elementos.extend(o.elementos);
        self.definiciones.extend(o.definiciones);
        self.enlaces.extend(o.enlaces);
        self.materiales.extend(o.materiales);
        self.estilos.extend(o.estilos);
        self.vistas.extend(o.vistas);
        self.ventanas.extend(o.ventanas);
        self.dibujos.extend(o.dibujos);
        self.recortes.extend(o.recortes);
        self.niveles.extend(o.niveles);
        self.fases.extend(o.fases);
        self.revisiones.extend(o.revisiones);
        self.ejes.extend(o.ejes);
        self.anotaciones.juntar(o.anotaciones);
        self.tablas.extend(o.tablas);
        self.planos.extend(o.planos);
        self.en_plano.extend(o.en_plano);
        self.leidos += o.leidos;
        self.fallidos += o.fallidos;
    }
}

impl Parcial {
    /// Lo leido en corriente llega en el orden del flujo: se deja por id,
    /// como lo da la lectura de la particion entera.
    fn ordenar(&mut self) {
        self.elementos.sort_by_key(|x| x.id);
        self.enlaces.sort_by_key(|x| x.0);
    }
}

/// Cuantos hilos leen dentro de cada particion: con menos particiones que
/// hilos, los que sobran (una obra suele tener una particion grande).
pub(crate) fn hilos_dentro(r: &Revit) -> usize {
    (hilos_de(r) / r.particiones().len().max(1)).max(1)
}

/// Cuantos hilos se usan para leer (1 sin la feature `paralelo`).
fn hilos_de(r: &Revit) -> usize {
    #[cfg(all(feature = "paralelo", not(target_family = "wasm")))]
    {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, r.limites().hilos.max(1))
    }
    #[cfg(not(all(feature = "paralelo", not(target_family = "wasm"))))]
    {
        let _ = r;
        1
    }
}

fn nivel_de(a: &Acceso<'_>, id: u32) -> Option<NivelModelo> {
    let nombre = a.cadena(0, "m_text")?.to_string();
    let plano = a.sub(0, "m_pSurface")?;
    let o = a.reales(plano, "m_origin");
    let z = *o.get(2)?;
    Some(NivelModelo {
        id,
        nombre,
        cota_pies: z,
        cota_m: z * 0.3048,
        planta: a.entero(0, "m_isBuildingStory").map(|x| x != 0),
        tipo: a
            .id(0, "m_attrId")
            .filter(|x| *x > 0)
            .and_then(|x| u32::try_from(x).ok()),
    })
}

fn procesar(e: &Esquema, particion: u32, x: &ElementoLeido, p: &mut Parcial) {
    p.leidos += 1;
    if x.fallo.is_some() {
        p.fallidos += 1;
    }
    let cab = x.cabecera.as_ref().map(|l| Acceso::nuevo(l, e));
    let cue = x.cuerpo.as_ref().map(|l| Acceso::nuevo(l, e));
    let el = elementos::extraer(x.id, particion, cab.as_ref(), cue.as_ref());
    if let Some(a) = cue.as_ref() {
        let clase = el.clase.as_str();
        let raiz = a.l.raiz().map(|o| o.clase).unwrap_or(0);
        if let Some(d) = parametros::definicion(a, x.id, clase) {
            p.definiciones.push(d);
        }
        if clase == "ParamBinding"
            && let Some(b) = parametros::enlace(a)
        {
            p.enlaces.push((x.id, b));
        }
        if let Some(m) = materiales::de_elemento(a, x.id) {
            p.materiales.push(m);
        }
        if clase == "GStyleElem" {
            let positivo =
                |v: Option<i64>| v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok());
            p.estilos.push(EstiloGrafico {
                id: x.id,
                categoria: a.id(0, "m_categoryId").filter(|c| *c != -1),
                material: a
                    .sub(0, "m_pGStyle")
                    .and_then(|g| positivo(a.id(g, "m_materialElemId"))),
            });
        }
        if grafo::es_de(e, raiz, "DBView")
            && let Some(v) = vistas::de_elemento(a, x.id, clase)
        {
            p.vistas.push(v);
        }
        if grafo::es_de(e, raiz, "Viewer")
            && let Some(rc) = vistas::recorte(a)
        {
            p.recortes.push((x.id, rc));
        }
        if clase == "Viewport" {
            p.ventanas.push(vistas::ventana(a, x.id));
        }
        if clase == "DBDrawing" {
            let v: Vec<u32> = a
                .lista(0, "m_viewports")
                .iter()
                .filter_map(|v| v.como_id())
                .filter_map(|i| u32::try_from(i).ok())
                .collect();
            p.dibujos.push((x.id, v));
        }
        if clase == "Level"
            && let Some(n) = nivel_de(a, x.id)
        {
            p.niveles.push(n);
        }
        // El plano de trabajo: una viga no guarda su nivel, guarda el plano
        // sobre el que se dibujo, y ese plano dice sobre que nivel esta.
        let positivo = |v: Option<i64>| v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok());
        if clase == "SketchPlane" {
            let referencia = a
                .sub(0, "m_oPlaneRef")
                .and_then(|r| positivo(a.id(r, "m_datumPlaneId")));
            let altura = a
                .sub(0, "m_oTrf")
                .and_then(|t| a.reales(t, "m_or").get(2).copied());
            if let (Some(d), Some(z)) = (referencia, altura) {
                p.planos.push((x.id, (d, z)));
            }
        } else if el.nivel.is_none()
            && !el.es_tipo
            && let Some(s) = positivo(a.id(0, "m_assocSketchPlaneId"))
        {
            p.en_plano.push((x.id, s));
        }
        if clase == "Grid"
            && let Some(g) = eje_de(a, x.id)
        {
            p.ejes.push(g);
        }
        if clase == "ProjectRevision" {
            let texto = |campo: &str| {
                a.cadena(0, campo)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            };
            p.revisiones.push(Revision {
                id: x.id,
                secuencia: a.entero(0, "m_sequenceNumber"),
                fecha: texto("m_date"),
                descripcion: texto("m_description"),
                emitida_por: texto("m_issuedBy"),
                emitida_a: texto("m_issuedTo"),
                numero: texto("m_numberStr"),
            });
        }
        crate::anotaciones::de_elemento(a, x.id, clase, el.vista, &mut p.anotaciones);
        if clase == "DBViewSchedule"
            && let Some(t) = crate::tablas::de_elemento(a, x.id)
        {
            p.tablas.push(t);
        }
        if clase == "ProjectPhase" {
            p.fases.push(Fase {
                id: x.id,
                nombre: el.nombre.clone(),
            });
        }
    }
    p.elementos.push(el);
}

fn leer_una(r: &Revit, e: &Esquema, ruta: &str, numero: u32) -> Resultado<Parcial> {
    let reglas = grafo::reglas_de(r, e)?;
    if r.limites().en_corriente {
        let mut p = Parcial::default();
        r.documento_en_corriente(ruta, &reglas, e, Que::default(), |t| {
            if let documento::Trozo::Elemento(x) = t {
                procesar(e, numero, &x, &mut p);
            }
        })?;
        p.ordenar();
        return Ok(p);
    }
    let d = r.inflar_documento(ruta, &reglas)?;
    let trozos = documento::leer_particion_en_hilos(
        &d.datos,
        &reglas,
        e,
        Que::default(),
        r.limites().max_elementos,
        hilos_dentro(r),
        Parcial::default,
        |p, x| procesar(e, numero, &x, p),
    );
    let mut p = Parcial::default();
    for t in trozos {
        p.juntar(t);
    }
    Ok(p)
}

/// Corre `f` sobre cada particion, en orden de numero. Con la feature
/// `paralelo` (y fuera de Wasm), en hasta `Limites::hilos` hilos: cada uno
/// descomprime una particion a la vez, asi que la memoria es la de
/// `hilos` particiones como mucho.
pub(crate) fn por_particiones<T, F>(r: &Revit, f: F) -> Resultado<Vec<T>>
where
    T: Send,
    F: Fn(&crate::Particion) -> Resultado<T> + Sync,
{
    let parts = r.particiones();
    #[cfg(all(feature = "paralelo", not(target_family = "wasm")))]
    {
        let hilos = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .clamp(1, r.limites().hilos.max(1));
        let siguiente = std::sync::atomic::AtomicUsize::new(0);
        let resultados: std::sync::Mutex<Vec<(usize, Resultado<T>)>> =
            std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..hilos.min(parts.len().max(1)) {
                s.spawn(|| {
                    loop {
                        let i = siguiente.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(p) = parts.get(i) else { break };
                        let res = f(p);
                        resultados
                            .lock()
                            .unwrap_or_else(|x| x.into_inner())
                            .push((i, res));
                    }
                });
            }
        });
        let mut v = resultados.into_inner().unwrap_or_else(|x| x.into_inner());
        v.sort_by_key(|(i, _)| *i);
        v.into_iter().map(|(_, r)| r).collect()
    }
    #[cfg(not(all(feature = "paralelo", not(target_family = "wasm"))))]
    {
        parts.iter().map(f).collect()
    }
}

fn leer_todas(r: &Revit, e: &Esquema) -> Resultado<Vec<Parcial>> {
    por_particiones(r, |p| leer_una(r, e, &p.ruta, p.numero))
}

/// Los subproyectos de `Global/PartitionTable`: un objeto `PartitionTable`
/// con su etiqueta al principio (`m_set`, un mapa de `Partition` con
/// `m_PGuidValue`, `m_id`, `m_type`, `m_deleted` y `m_name`).
pub fn subproyectos(r: &Revit, e: &Esquema) -> Vec<Subproyecto> {
    let Ok(d) = r.inflar_flujo("Global/PartitionTable") else {
        return Vec::new();
    };
    let Some(tag) = d.datos.get(..2).map(|b| u16::from_le_bytes([b[0], b[1]])) else {
        return Vec::new();
    };
    if e.por_etiqueta(tag).map(|c| c.nombre.as_str()) != Some("PartitionTable") {
        return Vec::new();
    }
    let mut planos = grafo::objeto::Planos::para(e);
    let (l, _) = grafo::objeto::Lector::nuevo(&d.datos, 2, e, &mut planos).leer_parcial(tag);
    let a = Acceso::nuevo(&l, e);
    let mut out = Vec::new();
    for v in a.lista(0, "m_set") {
        let grafo::objeto::Valor::Objeto(p) = v else {
            continue;
        };
        let Some(id) = a.sub(*p, "m_id").and_then(|x| a.entero(x, "m_id")) else {
            continue;
        };
        let guid = a
            .sub(*p, "m_PGuidValue")
            .and_then(|g| a.sub(g, "m_guid"))
            .and_then(|g| match a.campo(g, "m_guid") {
                Some(grafo::objeto::Valor::Guid(b)) => Some(parametros::guid_texto(b)),
                _ => None,
            });
        out.push(Subproyecto {
            id: id as u32,
            nombre: a.cadena(*p, "m_name").unwrap_or_default().to_string(),
            guid,
            tipo: a.entero(*p, "m_type"),
            borrado: a.entero(*p, "m_deleted").unwrap_or(0) != 0,
        });
    }
    out
}

/// Construye el modelo de un archivo.
pub fn construir(r: &Revit) -> Resultado<Modelo> {
    let e = r.esquema_compartido()?;
    let parciales = leer_todas(r, &e)?;
    juntar(r, &e, parciales)
}

/// El modelo y la geometria con una sola pasada por cada particion: se
/// descomprime una vez, se recorren sus registros una vez y cada elemento
/// se lee una vez (cabecera, cuerpo y grafico). Antes, `dibujar` y `a_ifc`
/// hacian todo dos veces (una para el modelo y otra para la geometria).
/// Da lo mismo que [`construir`] y [`crate::geometria::modelo::construir`].
pub(crate) fn construir_con_geometria(
    r: &Revit,
    detalle: crate::geometria::Detalle,
) -> Resultado<(Modelo, crate::geometria::GeometriaModelo)> {
    let e = r.esquema_compartido()?;
    let reglas = grafo::reglas_de(r, &e)?;
    let dentro = hilos_dentro(r);
    let partes = por_particiones(r, |p| {
        let que = Que {
            grafico: true,
            ..Que::default()
        };
        if r.limites().en_corriente {
            let mut todo = (Parcial::default(), Vec::new());
            r.documento_en_corriente(&p.ruta, &reglas, &e, que, |t| match t {
                documento::Trozo::Elemento(x) => procesar(&e, p.numero, &x, &mut todo.0),
                documento::Trozo::Grafico { id, lectura } => {
                    crate::geometria::modelo::agregar_grafico(
                        &e,
                        id,
                        &lectura,
                        detalle,
                        &mut todo.1,
                    )
                }
            })?;
            todo.0.ordenar();
            return Ok(todo);
        }
        let d = r.inflar_documento(&p.ruta, &reglas)?;
        let trozos = documento::leer_particion_en_hilos(
            &d.datos,
            &reglas,
            &e,
            que,
            r.limites().max_elementos,
            dentro,
            || (Parcial::default(), Vec::new()),
            |(parcial, geo), mut x| {
                crate::geometria::modelo::agregar(&e, &x, detalle, geo);
                // El modelo ve lo mismo que si no se hubiera pedido el grafico.
                x.grafico = None;
                x.fallo = x.fallo_sin_grafico.take();
                procesar(&e, p.numero, &x, parcial);
            },
        );
        let mut todo = (Parcial::default(), Vec::new());
        for (parcial, geo) in trozos {
            todo.0.juntar(parcial);
            todo.1.extend(geo);
        }
        Ok(todo)
    })?;
    let (parciales, geos): (Vec<Parcial>, Vec<_>) = partes.into_iter().unzip();
    let m = juntar(r, &e, parciales)?;
    Ok((m, crate::geometria::modelo::juntar(geos, detalle)))
}

/// El modelo a partir de lo leido de cada particion.
fn juntar(r: &Revit, e: &Esquema, parciales: Vec<Parcial>) -> Resultado<Modelo> {
    let mut est = Estadistica {
        particiones: parciales.len(),
        ..Default::default()
    };
    let mut el: BTreeMap<u32, ElementoModelo> = BTreeMap::new();
    let mut defs: BTreeMap<u32, Definicion> = BTreeMap::new();
    let mut mats: BTreeMap<u32, Material> = BTreeMap::new();
    let mut vis: BTreeMap<u32, Vista> = BTreeMap::new();
    let mut ven: BTreeMap<u32, Ventana> = BTreeMap::new();
    let mut dib: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut rec: BTreeMap<u32, vistas::Recorte> = BTreeMap::new();
    let mut niv: BTreeMap<u32, NivelModelo> = BTreeMap::new();
    let mut fas: BTreeMap<u32, Fase> = BTreeMap::new();
    let mut revs: BTreeMap<u32, Revision> = BTreeMap::new();
    let mut ejes: BTreeMap<u32, Eje> = BTreeMap::new();
    let mut enlaces = Vec::new();
    let mut planos: BTreeMap<u32, (u32, f64)> = BTreeMap::new();
    let mut en_plano: Vec<(u32, u32)> = Vec::new();
    let mut estilos: BTreeMap<u32, EstiloGrafico> = BTreeMap::new();
    let mut anotaciones = crate::anotaciones::Anotaciones::default();
    let mut tablas: BTreeMap<u32, crate::tablas::Tabla> = BTreeMap::new();
    // En orden de particion: la ultima copia gana.
    for p in parciales {
        est.registros_leidos += p.leidos;
        est.registros_fallidos += p.fallidos;
        for x in p.elementos {
            if el.insert(x.id, x).is_some() {
                est.copias += 1;
            }
        }
        defs.extend(p.definiciones.into_iter().map(|d| (d.id, d)));
        mats.extend(p.materiales.into_iter().map(|d| (d.id, d)));
        estilos.extend(p.estilos.into_iter().map(|d| (d.id, d)));
        vis.extend(p.vistas.into_iter().map(|d| (d.id, d)));
        ven.extend(p.ventanas.into_iter().map(|d| (d.id, d)));
        dib.extend(p.dibujos);
        rec.extend(p.recortes);
        niv.extend(p.niveles.into_iter().map(|d| (d.id, d)));
        fas.extend(p.fases.into_iter().map(|d| (d.id, d)));
        revs.extend(p.revisiones.into_iter().map(|d| (d.id, d)));
        ejes.extend(p.ejes.into_iter().map(|d| (d.id, d)));
        anotaciones.juntar(p.anotaciones);
        tablas.extend(p.tablas.into_iter().map(|d| (d.id, d)));
        enlaces.extend(p.enlaces);
        planos.extend(p.planos);
        en_plano.extend(p.en_plano);
    }
    // El nivel de lo que no lo guarda (vigas, losas de cimentacion, lo
    // modelado en sitio): el de su plano de trabajo, si ese plano esta
    // sobre un nivel y a su altura (el «nivel de referencia» que ensena
    // Revit). Un plano que nombra un nivel pero esta a otra altura (el de
    // una luminaria colgada de un techo) no dice de que nivel es.
    const MISMA_ALTURA: f64 = 0.01;
    for (id, plano) in en_plano {
        let Some(n) = planos.get(&plano).and_then(|(n, z)| {
            niv.get(n)
                .filter(|nivel| (nivel.cota_pies - z).abs() <= MISMA_ALTURA)
        }) else {
            continue;
        };
        if let Some(x) = el.get_mut(&id).filter(|x| x.nivel.is_none()) {
            x.nivel = Some(n.id);
        }
    }
    // Enlaces de los parametros de proyecto.
    for (_, (pid, cat, inst)) in enlaces {
        if let Some(d) = u32::try_from(pid).ok().and_then(|i| defs.get_mut(&i)) {
            if !d.categorias.contains(&cat) {
                d.categorias.push(cat);
            }
            d.de_instancia = d.de_instancia.or(inst);
        }
    }
    // Los materiales de las capas de cada tipo, para sus ejemplares.
    let capas_de_tipo: BTreeMap<u32, Vec<u32>> = el
        .values()
        .filter(|x| !x.capas.is_empty())
        .map(|x| (x.id, x.capas.iter().filter_map(|c| c.material).collect()))
        .collect();
    // Familias de los ejemplares (por su tipo) y nombres de categoria y parametro.
    let familia_de_tipo: BTreeMap<u32, u32> = el
        .values()
        .filter(|x| x.es_tipo)
        .filter_map(|x| Some((x.id, x.familia?)))
        .collect();
    let subcategorias: BTreeMap<i64, String> = el
        .values()
        .filter(|x| x.clase == "CategoryElem")
        .filter_map(|x| Some((i64::from(x.id), x.nombre.clone()?)))
        .collect();
    for x in el.values_mut() {
        if x.familia.is_none()
            && let Some(f) = x.tipo.and_then(|t| familia_de_tipo.get(&t))
        {
            x.familia = Some(*f);
        }
        if x.categoria_nombre.is_none()
            && let Some(c) = x.categoria
        {
            x.categoria_nombre = if categorias::es_integrada(c) {
                categorias::integrada(c).map(|k| k.1.to_string())
            } else {
                subcategorias.get(&c).cloned()
            };
        }
        for p in &mut x.parametros {
            p.nombre = if p.id < 0 {
                parametros::integrado(p.id).map(str::to_string)
            } else {
                u32::try_from(p.id)
                    .ok()
                    .and_then(|i| defs.get(&i))
                    .map(|d| d.nombre.clone())
            };
            if p.id == -1006900
                && x.nombre.is_none()
                && let parametros::ValorParametro::Texto(t) = &p.valor
            {
                x.nombre = Some(t.clone());
            }
            if let parametros::ValorParametro::Id(m) = p.valor
                && m > 0
                && let Some(m) = u32::try_from(m).ok().filter(|m| mats.contains_key(m))
                && !x.materiales.contains(&m)
            {
                x.materiales.push(m);
            }
        }
    }
    for x in el.values_mut() {
        if x.materiales.is_empty()
            && let Some(ms) = x.tipo.and_then(|t| capas_de_tipo.get(&t))
        {
            for m in ms {
                if mats.contains_key(m) && !x.materiales.contains(m) {
                    x.materiales.push(*m);
                }
            }
        }
    }
    // Familias.
    let mut familias: BTreeMap<u32, Familia> = el
        .values()
        .filter(|x| x.clase == "Family")
        .map(|x| {
            (
                x.id,
                Familia {
                    id: x.id,
                    nombre: x.nombre.clone().unwrap_or_default(),
                    categoria: None,
                    tipos: Vec::new(),
                    en_sitio: false,
                },
            )
        })
        .collect();
    for x in el.values().filter(|x| x.es_tipo) {
        if let Some(f) = x.familia.and_then(|f| familias.get_mut(&f)) {
            f.tipos.push(x.id);
            if f.categoria.is_none() {
                f.categoria = x.categoria;
            }
        }
    }
    // El recorte de cada vista, del `Viewer` que la mira.
    for v in vis.values_mut() {
        v.recorte = v.visor.and_then(|i| rec.get(&i)).cloned();
    }
    // Hojas: las vistas de categoria OST_Sheets (o con numero de hoja), con
    // las ventanas de su dibujo.
    for v in vis.values_mut() {
        let cat = el.get(&v.id).and_then(|x| x.categoria);
        if cat == Some(-2003100) || v.numero_hoja.is_some() {
            v.clase = ClaseVista::Hoja;
        }
    }
    let mut hojas = Vec::new();
    let vista_de_dibujo: BTreeMap<u32, u32> = vis
        .values()
        .filter_map(|v| Some((v.dibujo?, v.id)))
        .collect();
    for (d, vps) in &dib {
        let Some(vid) = vista_de_dibujo.get(d) else {
            continue;
        };
        let Some(v) = vis.get(vid).filter(|v| v.clase == ClaseVista::Hoja) else {
            continue;
        };
        let ventanas: Vec<Ventana> = vps
            .iter()
            .filter_map(|i| ven.get(i).cloned())
            .filter(|w| w.vista != Some(*vid))
            .collect();
        hojas.push(Hoja {
            id: *vid,
            nombre: v.nombre.clone(),
            numero: v.numero_hoja.clone(),
            ventanas,
            cajetin: v.cajetin.clone().unwrap_or_default(),
        });
    }
    for v in vis.values().filter(|v| v.clase == ClaseVista::Hoja) {
        if !hojas.iter().any(|h| h.id == v.id) {
            hojas.push(Hoja {
                id: v.id,
                nombre: v.nombre.clone(),
                numero: v.numero_hoja.clone(),
                ventanas: Vec::new(),
                cajetin: v.cajetin.clone().unwrap_or_default(),
            });
        }
    }
    hojas.sort_by(|a, b| a.numero.cmp(&b.numero).then(a.id.cmp(&b.id)));
    // Los niveles de dentro de un grupo son copias: no son niveles del proyecto.
    let mut niveles: Vec<NivelModelo> = niv
        .into_values()
        .filter(|n| el.get(&n.id).is_none_or(|x| x.contenedor.is_none()))
        .collect();
    niveles.sort_by(|a, b| a.cota_pies.total_cmp(&b.cota_pies).then(a.id.cmp(&b.id)));
    let mut revisiones: Vec<Revision> = revs.into_values().collect();
    revisiones.sort_by(|a, b| a.secuencia.cmp(&b.secuencia).then(a.id.cmp(&b.id)));
    let proyecto = el
        .values()
        .find(|x| x.clase == "ProjectInfo")
        .map(DatosDelProyecto::de_elemento);
    // Los ejes de dentro de un grupo son copias, como los niveles.
    let ejes: Vec<Eje> = ejes
        .into_values()
        .filter(|g| el.get(&g.id).is_none_or(|x| x.contenedor.is_none()))
        .collect();
    anotaciones.ordenar();
    Ok(Modelo {
        anotaciones,
        tablas: tablas.into_values().collect(),
        elementos: el.into_values().collect(),
        familias: familias.into_values().collect(),
        niveles,
        fases: fas.into_values().collect(),
        definiciones: defs.into_values().collect(),
        materiales: mats.into_values().collect(),
        estilos: estilos.into_values().collect(),
        vistas: vis.into_values().collect(),
        hojas,
        revisiones,
        ejes,
        proyecto,
        subproyectos: subproyectos(r, e),
        estadistica: est,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un edificio de estructuras: plantas y, entre ellas, niveles que no
    /// lo son (el tope del acero).
    fn edificio() -> Modelo {
        let nivel = |id: u32, nombre: &str, cota: f64, planta: bool| NivelModelo {
            id,
            nombre: nombre.to_string(),
            cota_pies: cota,
            cota_m: cota * 0.3048,
            planta: Some(planta),
            tipo: None,
        };
        Modelo {
            niveles: vec![
                nivel(1, "Sotano", -10.0, true),
                nivel(2, "L1", 0.0, true),
                nivel(3, "L2 TOS", 11.5, false),
                nivel(4, "L2", 12.0, true),
                nivel(5, "L3", 24.0, true),
            ],
            ..Default::default()
        }
    }

    fn elemento(categoria: &str, nivel: Option<u32>, z: Option<[f64; 2]>) -> ElementoModelo {
        let mut e = elementos::extraer(900, 1, None, None);
        e.categoria_nombre = Some(categoria.to_string());
        e.nivel = nivel;
        e.caja = z.map(|z| [0.0, 0.0, z[0], 1.0, 1.0, z[1]]);
        e
    }

    #[test]
    fn la_planta_de_cada_elemento() {
        let m = edificio();
        // Su nivel es una planta: esa, este donde este.
        assert_eq!(
            m.planta_de(&elemento("OST_Walls", Some(2), Some([50.0, 60.0])), || None),
            Some(2)
        );
        // Su nivel no es planta (el tope del acero): la planta mas cercana.
        assert_eq!(
            m.planta_de(&elemento("OST_StructuralFraming", Some(3), None), || None),
            Some(4)
        );
        // Una viga sin nivel: la planta que sostiene (su cara de arriba).
        assert_eq!(
            m.planta_de(
                &elemento("OST_StructuralFraming", None, Some([9.5, 11.5])),
                || None
            ),
            Some(4)
        );
        // Una columna sin nivel: la planta sobre la que se apoya, aunque
        // arranque algo por debajo o suba varias plantas.
        assert_eq!(
            m.planta_de(
                &elemento("OST_StructuralColumns", None, Some([-0.5, 24.0])),
                || None
            ),
            Some(2)
        );
        // Por debajo de todo: la mas baja.
        assert_eq!(
            m.planta_de(
                &elemento("OST_GenericModel", None, Some([-40.0, -30.0])),
                || None
            ),
            Some(1)
        );
        // Sin nivel ni caja, o con un nivel que no es del proyecto: nada.
        assert_eq!(
            m.planta_de(&elemento("OST_Walls", None, None), || None),
            None
        );
        assert_eq!(
            m.planta_de(&elemento("OST_Walls", Some(77), None), || None),
            None
        );
        let rota = elemento("OST_Walls", None, Some([f64::NAN, 1.0]));
        assert_eq!(m.planta_de(&rota, || None), None);
        // La caja de lo que se dibuja manda sobre la de la cabecera (una
        // luminaria colgada en L2 cuyo cono de luz baja hasta el sotano).
        let luz = elemento("OST_LightingFixtures", None, Some([-9.0, 23.0]));
        assert_eq!(m.planta_de(&luz, || None), Some(1));
        assert_eq!(
            m.planta_de(&luz, || Some([0.0, 0.0, 22.0, 1.0, 1.0, 23.0])),
            Some(4)
        );
        // Un modelo sin plantas no inventa ninguna.
        let vacio = Modelo::default();
        assert_eq!(
            vacio.planta_de(&elemento("OST_Walls", None, Some([0.0, 1.0])), || None),
            None
        );
    }
}
