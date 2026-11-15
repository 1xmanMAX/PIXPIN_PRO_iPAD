//! **Un IFC al modelo 3D**, con `lector-ifc` (`librerias/lector-ifc`, ver su
//! `docs/integracion.md`).
//!
//! - La geometria llega elemento a elemento, planta por planta
//!   ([`lector_ifc::Modelo::geometria`]); cada elemento trae sus instancias:
//!   una malla (local, f32) y la matriz que la lleva al mundo en metros. Las
//!   formas compartidas (`IfcMappedItem`) se triangulan una sola vez, pero el
//!   [`Modelo3d`] no sabe de instancias: aqui se hornean al mundo (como se
//!   hacia con lo que daba ifc-lite).
//! - Los huecos ya vienen restados y los espacios no se piden; lo que no se
//!   dibuja se esconde por tipo ([`se_esconde`]).
//! - Las plantas salen del arbol espacial ([`crate::niveles`]).
//! - El tipo de cada elemento va como lo escribe el esquema (`IfcWall`), que
//!   es lo que guardan los marcadores para las categorias ocultas.
//! - **Las aristas las da la libreria** sobre el elemento entero y sin
//!   repetir (`GeometriaElemento::aristas`, como Android desde 94d8548):
//!   calculadas malla a malla, la arista donde se tocan el marco y el vidrio
//!   de una ventana salia dos veces y se veia a «cuadraditos». Se piden
//!   con las opciones ([`opciones`]) y salen ya hechas de los hilos que
//!   triangulan, como las mallas en el mundo.

use lector_ifc::{Instancia, MallaMundo, Opciones};

/// A partir de cuantos grados entre dos caras hay arista (lo usual).
pub const GRADOS_DE_ARISTA: f32 = 30.0;
use pindesk_cad::modelo3d::{Constructor3d, Modelo3d};

/// Lo que no se dibuja: volumenes de aire, huecos y anotaciones. Los tipos
/// llegan en mayusculas (`IFCSPACE`), pero se mira sin distinguir.
pub fn se_esconde(tipo: &str) -> bool {
    matches!(
        tipo.to_ascii_lowercase().as_str(),
        "ifcspace"
            | "ifcopeningelement"
            | "ifcopeningstandardcase"
            | "ifcvirtualelement"
            | "ifcannotation"
            | "ifczone"
            | "ifcspatialzone"
    )
}

/// El tipo como lo escribe el esquema (`IFCWALL` → `IfcWall`); uno que no
/// esta en la tabla, tal cual.
pub fn nombre_de_tipo(tipo: &str) -> String {
    lector_ifc::esquema::nombre_canonico(tipo)
        .map(str::to_string)
        .unwrap_or_else(|| tipo.to_string())
}

/// Como se triangula para el visor: sin espacios ni huecos sueltos.
pub fn opciones() -> Opciones {
    Opciones {
        incluir_espacios: false,
        incluir_huecos: false,
        // En el marco del sitio (sin su giro ni su desplazamiento), como
        // daba ifc-lite: medido con las 31 muestras de prueba de ifc-lite
        // (9-nov-2026), las cajas coinciden asi en 25 de 27 (las otras son
        // geometrias rotas a proposito); en el mundo, los georreferenciados y
        // los de sitio girado no. Asi los marcadores guardados no se mueven.
        relativo_al_sitio: true,
        // Las aristas y las mallas en el mundo, en los hilos que triangulan
        // (antes, aqui, en el hilo que arma el modelo y de a un elemento).
        aristas: Some(GRADOS_DE_ARISTA),
        en_el_mundo: true,
        ..Opciones::default()
    }
}

/// De los bytes de un IFC (o un `.ifczip`) al modelo.
pub fn de_ifc(ifc: &[u8]) -> Result<Modelo3d, String> {
    let t = std::time::Instant::now();
    let m = lector_ifc::Modelo::abrir_archivo(ifc)
        .map_err(|e| format!("no es un IFC que se pueda leer: {e}"))?;
    let est = m.estructura();
    let niveles = crate::niveles::de_estructura(&est);
    let mut c = Constructor3d::nuevo();
    let mut de: Vec<(u32, u32)> = Vec::new();
    let resumen = m.geometria(&opciones(), |mut g| {
        if se_esconde(&g.tipo) || g.instancias.iter().all(|i| i.malla.indices.len() < 3) {
            return;
        }
        let e = c.elemento(&nombre_de_tipo(&g.tipo), &g.nombre);
        // Su clave estable (la de los marcadores): el GlobalId.
        let global = g.global_id.trim();
        if !global.is_empty() {
            c.poner_clave(e, global);
        }
        let marca = c.marca();
        for i in &mut g.instancias {
            let w = i.tomar_mundo();
            poner(&mut c, e, &w, i.color);
        }
        c.aristas(e, marca, &g.tomar_aristas(GRADOS_DE_ARISTA));
        if let Some(k) = niveles.de_planta(g.planta) {
            de.push((e, k));
        }
    });
    if !resumen.sin_soporte.is_empty() || !resumen.avisos.is_empty() {
        tracing::info!(sin_soporte = ?resumen.sin_soporte, avisos = ?resumen.avisos, "ifc: lo que no se dibujo entero");
    }
    tracing::info!(
        ms = t.elapsed().as_millis() as u64,
        elementos = resumen.con_geometria,
        triangulos = resumen.triangulos,
        mallas_compartidas = resumen.mallas_compartidas,
        instancias = resumen.instancias,
        "ifc leido"
    );
    if !niveles.niveles.is_empty() {
        c.niveles(niveles.niveles, &de);
    }
    Ok(c.terminar())
}

/// Una instancia en el mundo (`Instancia::en_el_mundo`: sus puntos por la
/// matriz, sus normales por la inversa traspuesta de su parte 3x3 y, si la
/// matriz es un espejo, los triangulos dados la vuelta para que sigan
/// mirando afuera), **sin sus aristas**: las del elemento entero las pone
/// [`de_ifc`] con [`Constructor3d::aristas`].
pub fn hornear(c: &mut Constructor3d, elemento: u32, i: &Instancia) {
    poner(c, elemento, &i.en_el_mundo(), i.color);
}

/// Una malla ya en el mundo al modelo.
fn poner(c: &mut Constructor3d, elemento: u32, w: &MallaMundo, color: [f32; 4]) {
    let normales = (w.normales.len() == w.puntos.len()).then_some(w.normales.as_slice());
    c.malla_de_elemento(elemento, &w.puntos, normales, &w.indices, color);
}
