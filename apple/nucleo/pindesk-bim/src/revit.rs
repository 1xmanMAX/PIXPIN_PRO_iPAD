//! **Revit** (`.rvt` y familias `.rfa`) con `lector-rvt`
//! (`librerias/lector-rvt`, ver `docs/integracion.md` en la raiz).
//!
//! Dos cosas:
//!
//! - [`ficha`]: lo de nivel 1 (version, build, si es proyecto o familia, la
//!   categoria, el nombre del proyecto y la miniatura PNG). Solo lee flujos
//!   chicos: milisegundos y pocos megas aun con un proyecto de cientos. Es lo
//!   que ensenan las fichas del chat y la vista rapida antes de abrir nada.
//! - [`de_revit`]: el modelo entero al [`Modelo3d`]. **Directo, sin IFC**:
//!   la escena de `lector-rvt` ([`lector_rvt::Revit::dibujar`], 10-nov-2026,
//!   la misma que usa Android), con la clase IFC, el nombre, la planta y el
//!   GlobalId que tendria cada elemento en el IFC de `Revit::a_ifc` (lo
//!   comprueba una prueba), y su malla en metros partida por material. Pasar
//!   por el IFC escribiria y volveria a leer un texto STEP de decenas de
//!   megas y lo tendria entero en memoria a la vez que el modelo.
//!
//! Los colores son los de cada cara (su material, con su transparencia); sin
//! material, el del primer material del elemento o el de su clase.

use std::path::Path;

use lector_rvt::geometria::Detalle;
use lector_rvt::{Revit, TipoDocumento};
use pindesk_cad::modelo3d::{Constructor3d, Modelo3d, Nivel};

use crate::ifc::GRADOS_DE_ARISTA;

/// El detalle de la teselacion: tramos curvos de 15°.
const DETALLE: Detalle = Detalle::Medio;

/// Si la ruta es de un Revit que se abre aqui (proyecto o familia).
pub fn es_revit(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("rvt") || e.eq_ignore_ascii_case("rfa"))
}

/// Lo que se sabe de un Revit sin leer su modelo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ficha {
    /// El ano de la version de Revit (2024); 0 si no se supo.
    pub version: u32,
    /// El build (`20230308_1635(x64)`).
    pub build: Option<String>,
    /// Una familia (`.rfa`) y no un proyecto.
    pub familia: bool,
    /// La categoria de Revit de una familia (`Furniture`, `Doors`…).
    pub categoria: Option<String>,
    /// El nombre del proyecto (`Project Name` de `ProjectInformation`) o el
    /// titulo del documento.
    pub proyecto: Option<String>,
    /// Si es de trabajo compartido (central o local).
    pub compartido: bool,
    /// La miniatura que guardo Revit, en PNG (128 × 128 en las muestras).
    pub miniatura: Option<Vec<u8>>,
}

impl Ficha {
    /// Si lector-rvt sabe leer el modelo de esa version
    /// ([`lector_rvt::VERSIONES_SOPORTADAS`]).
    pub fn soportada(&self) -> bool {
        lector_rvt::version_soportada(self.version)
    }
}

/// Las versiones cuyo modelo se lee, para decirlo en los avisos: «2016» y
/// «2027».
pub fn versiones_soportadas() -> (u32, u32) {
    (
        *lector_rvt::VERSIONES_SOPORTADAS.start(),
        *lector_rvt::VERSIONES_SOPORTADAS.end(),
    )
}

/// Lee la ficha de un Revit: solo la cabecera y los flujos chicos.
pub fn ficha(ruta: &Path) -> Result<Ficha, String> {
    let r = Revit::abrir_archivo(ruta).map_err(|e| e.to_string())?;
    Ok(ficha_de(&r))
}

/// La ficha de un Revit ya abierto.
pub fn ficha_de(r: &Revit) -> Ficha {
    let info = r.info();
    let familia = r.tipo() == TipoDocumento::Familia;
    let limpio = |s: &str| {
        let s = s.trim();
        (!s.is_empty()).then(|| s.to_string())
    };
    let proyecto = r.proyecto().and_then(|p| {
        ["Project Name", "Project_Name"]
            .iter()
            .find_map(|k| p.parametro(k).and_then(|x| limpio(&x.valor)))
            .or_else(|| p.titulo.as_deref().and_then(limpio))
    });
    let proyecto = proyecto.or_else(|| {
        r.familia()
            .filter(|_| familia)
            .and_then(|f| f.titulo.as_deref().and_then(limpio))
    });
    let categoria = r
        .familia()
        .and_then(|f| f.categoria_revit.as_deref().and_then(limpio));
    let compartido = info.compartido.unwrap_or(false)
        || info
            .trabajo_compartido
            .as_deref()
            .is_some_and(|t| !t.trim().is_empty() && !t.eq_ignore_ascii_case("not enabled"));
    let miniatura = match r.miniatura() {
        Ok(m) => m.map(|m| m.png).filter(|p| !p.is_empty()),
        Err(e) => {
            tracing::debug!(%e, "revit: sin miniatura");
            None
        }
    };
    Ficha {
        version: info.version,
        build: info.build.clone(),
        familia,
        categoria,
        proyecto,
        compartido,
        miniatura,
    }
}

/// Lee un Revit del disco y lo deja en el modelo 3D.
pub fn de_revit(ruta: &Path) -> Result<Modelo3d, String> {
    de_revit_con_datos(ruta).map(|(m, _)| m)
}

/// Como [`de_revit`], y con **lo que el archivo dice ademas de sus formas**
/// ([`crate::AlLado`]: datos del proyecto y de cada elemento, lo que dibuja
/// cada vista y lamina, y las tablas). Cada particion se lee en corriente
/// (`Limites::en_corriente`, Android 9e35aa9f): la mitad de memoria.
pub fn de_revit_con_datos(ruta: &Path) -> Result<(Modelo3d, crate::AlLado), String> {
    let limites = lector_rvt::Limites {
        en_corriente: true,
        ..Default::default()
    };
    let r = Revit::abrir_archivo_con(ruta, limites)
        .map_err(|e| format!("no es un Revit que se pueda leer: {e}"))?;
    let v = r.info().version;
    if !lector_rvt::version_soportada(v) {
        tracing::info!(
            version = v,
            "revit: version fuera de las probadas; se intenta igual"
        );
    }
    a_modelo3d_con_datos(&r).map_err(|e| {
        if lector_rvt::version_soportada(v) {
            e
        } else {
            let (de, a) = versiones_soportadas();
            format!("Revit {v}: {e} (se leen de {de} a {a})")
        }
    })
}

/// El modelo 3D de un Revit abierto (ver [`a_modelo3d_con_datos`]).
pub fn a_modelo3d(r: &Revit) -> Result<Modelo3d, String> {
    a_modelo3d_con_datos(r).map(|(m, _)| m)
}

/// El modelo 3D de un Revit abierto: **su escena directa**
/// (`lector_rvt::escena::recorrer`, como Android), elemento a elemento sin
/// tenerla entera en memoria. Cada elemento trae su clase IFC, su nombre, su
/// clave (el GlobalId que le daria `Revit::a_ifc`), su planta y su malla en
/// metros **partida por material** (el vidrio aparte del marco, cada cara
/// con su color). Las piezas llegan sin normales: [`Constructor3d::malla_lisa`]
/// comparte los puntos y parte solo los cantos, y las aristas son las del
/// elemento entero, sin repetir ([`lector_rvt::escena::ElementoEscena::aristas`]).
///
/// Ademas (Android 0.209-0.216): un suplente para la vegetacion y el entorno
/// sin forma ([`crate::suplentes`]), y lo que va al lado del modelo
/// ([`crate::datos`], [`crate::vistas`], [`crate::tablas`]), hecho antes de
/// soltar la geometria (los simbolos de las etiquetas y los cajetines salen
/// de ella).
pub fn a_modelo3d_con_datos(r: &Revit) -> Result<(Modelo3d, crate::AlLado), String> {
    use crate::{datos, suplentes, tablas, vistas};
    let t = std::time::Instant::now();
    let (modelo, geometria) = r.modelo_y_geometria(DETALLE).map_err(|e| e.to_string())?;
    let semilla = r.info().guid.clone().unwrap_or_default();
    let categoria = (r.tipo() == TipoDocumento::Familia).then(|| {
        r.familia()
            .and_then(|f| f.categoria_revit.clone())
            .unwrap_or_default()
    });
    let mut c = Constructor3d::nuevo();
    let mut de: Vec<(u32, u32)> = Vec::new();
    let mut hechos: Vec<datos::Dibujado> = Vec::new();
    let (mut triangulos, mut dibujados) = (0usize, 0usize);
    let niveles =
        lector_rvt::escena::recorrer(&modelo, &geometria, &semilla, categoria.as_deref(), |x| {
            if x.piezas.is_empty() || crate::ifc::se_esconde(x.clase_ifc) {
                return;
            }
            let el = c.elemento(x.clase_ifc, &x.nombre);
            c.poner_clave(el, &x.global_id);
            hechos.push(datos::Dibujado::de(&x));
            let marca = c.marca();
            for p in &x.piezas {
                let puntos: Vec<[f64; 3]> = p.posiciones.iter().map(|q| q.map(f64::from)).collect();
                c.malla_lisa(el, &puntos, &p.indices, p.color, GRADOS_DE_ARISTA);
            }
            let aristas: Vec<[[f64; 3]; 2]> = x
                .aristas(GRADOS_DE_ARISTA)
                .iter()
                .map(|par| par.map(|q| q.map(f64::from)))
                .collect();
            c.aristas(el, marca, &aristas);
            triangulos += x.triangulos();
            dibujados += 1;
            if let Some(k) = x.nivel {
                de.push((el, k as u32));
            }
        });
    // Un suplente para la vegetacion y el entorno sin forma (los RPC).
    {
        let con_forma: std::collections::HashSet<u32> = hechos.iter().map(|d| d.id).collect();
        for e in modelo.elementos.iter().filter(|e| {
            !e.es_tipo && e.vista.is_none() && e.contenedor.is_none() && e.clase == "FamilyInstance"
        }) {
            let (Some(clase), Some(caja)) =
                (suplentes::clase_de(e.categoria_nombre.as_deref()), e.caja)
            else {
                continue;
            };
            if con_forma.contains(&e.id) {
                continue;
            }
            let n = lector_rvt::ifc::nombres(e, &|id| modelo.elemento(id));
            let k = c.elemento(clase, &n.nombre);
            if !suplentes::poner(
                &mut c,
                k,
                e.categoria_nombre.as_deref().unwrap_or_default(),
                caja,
            ) {
                continue;
            }
            hechos.push(datos::Dibujado {
                id: e.id,
                familia: n.familia,
                tipo: n.tipo,
            });
            if let Some(i) = modelo
                .planta_de(e, || Some(caja))
                .and_then(|id| niveles.iter().position(|x| x.id == id))
            {
                de.push((k, i as u32));
            }
        }
    }
    let (de_vistas, de_tablas) = {
        let fuente = vistas::Fuente::nueva(&modelo, &geometria);
        let hechas = tablas::hacer_todas(&fuente);
        drop(fuente);
        (
            vistas::jsonl(&modelo, &geometria, &hechas),
            tablas::json(&hechas),
        )
    };
    drop(geometria);
    let de_datos = datos::json(r, &modelo, &hechos);
    drop(modelo);
    if !niveles.is_empty() {
        c.niveles(
            niveles
                .into_iter()
                .map(|n| Nivel {
                    nombre: n.nombre,
                    cota: n.cota,
                    clave: n.global_id,
                })
                .collect(),
            &de,
        );
    }
    tracing::info!(
        ms = t.elapsed().as_millis() as u64,
        version = r.info().version,
        dibujados,
        triangulos,
        "revit leido"
    );
    Ok((
        c.terminar(),
        crate::AlLado {
            datos: de_datos,
            vistas: de_vistas,
            tablas: de_tablas,
        },
    ))
}
