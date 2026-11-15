//! Exportacion a IFC4 (STEP, ISO 10303-21), propia: la estructura espacial
//! (proyecto, sitio, edificio y plantas de los niveles), los elementos con
//! su geometria y sus propiedades, y los materiales con su color.
//!
//! - Cada elemento con geometria y categoria de modelo sale con la clase IFC
//!   de su categoria ([`crate::elementos::categorias::CATEGORIAS`]; si no
//!   tiene, `IfcBuildingElementProxy`). `Name` es `Familia:Tipo:Id`,
//!   `ObjectType` `Familia:Tipo` y `Tag` el ElementId, como en las
//!   exportaciones de Revit.
//! - La geometria de un tipo de familia va una vez, como
//!   `IfcRepresentationMap` (`IfcTriangulatedFaceSet` en coordenadas de
//!   familia), y cada ejemplar es un `IfcMappedItem` con su matriz; la de
//!   los demas elementos, un `IfcTriangulatedFaceSet` en coordenadas del
//!   modelo.
//! - Las propiedades van en un `IfcPropertySet` «Revit» por elemento: los
//!   parametros con nombre conocido, la categoria, la familia, el tipo y el
//!   nivel.
//! - Unidades: metros (las coordenadas de Revit, en pies, se convierten).

mod paso;

use crate::elementos::{ElementoModelo, categorias};
use crate::geometria::{GeometriaModelo, Malla};
use crate::materiales::Color;
use crate::modelo::Modelo;
use crate::parametros::ValorParametro;
use paso::{Escritor, texto};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const PIE: f64 = 0.3048;

/// Opciones de la exportacion.
#[derive(Debug, Clone)]
pub struct Opciones {
    /// El nombre del proyecto.
    pub proyecto: String,
    /// El nombre del archivo que va en la cabecera.
    pub archivo: String,
    /// Escribir las propiedades.
    pub propiedades: bool,
    /// Semilla de los GlobalId (por ejemplo, el GUID del documento).
    pub semilla: String,
    /// El documento es una familia (`.rfa`): salen sus formas, con la clase
    /// de su categoria (la de `PartAtom`; vacia si no se sabe).
    pub familia: Option<String>,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            proyecto: "Proyecto".into(),
            archivo: "modelo.ifc".into(),
            propiedades: true,
            semilla: String::new(),
            familia: None,
        }
    }
}

/// Lo que se escribio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Resumen {
    pub productos: usize,
    pub por_clase: BTreeMap<String, usize>,
    pub plantas: usize,
    pub mapas: usize,
    pub triangulos: usize,
}

/// La clase IFC (en mayusculas, `IFCWALL`) con la que sale un elemento: la
/// de su categoria, `IFCSPACE` para las habitaciones y, si no se sabe,
/// `IFCBUILDINGELEMENTPROXY`. La misma que usa [`exportar`]: quien dibuje el
/// modelo sin pasar por el IFC (PinDesk) clasifica igual.
pub fn clase_ifc(e: &ElementoModelo) -> &'static str {
    if e.clase == "RoomElem" {
        return "IFCSPACE";
    }
    match e.categoria.and_then(categorias::integrada).map(|c| c.3) {
        Some("IfcWall") => "IFCWALL",
        Some("IfcWindow") => "IFCWINDOW",
        Some("IfcDoor") => "IFCDOOR",
        Some("IfcSlab") => "IFCSLAB",
        Some("IfcRoof") => "IFCROOF",
        Some("IfcCovering") => "IFCCOVERING",
        Some("IfcFurniture") => "IFCFURNITURE",
        Some("IfcColumn") => "IFCCOLUMN",
        Some("IfcStair") => "IFCSTAIR",
        Some("IfcStairFlight") => "IFCSTAIRFLIGHT",
        Some("IfcMember") => "IFCMEMBER",
        Some("IfcRailing") => "IFCRAILING",
        Some("IfcSpace") => "IFCSPACE",
        Some("IfcPlate") => "IFCPLATE",
        Some("IfcRamp") => "IFCRAMP",
        Some("IfcBeam") => "IFCBEAM",
        Some("IfcFooting") => "IFCFOOTING",
        Some("IfcDuctSegment") => "IFCDUCTSEGMENT",
        Some("IfcDuctFitting") => "IFCDUCTFITTING",
        Some("IfcAirTerminal") => "IFCAIRTERMINAL",
        Some("IfcPipeSegment") => "IFCPIPESEGMENT",
        Some("IfcPipeFitting") => "IFCPIPEFITTING",
        Some("IfcSanitaryTerminal") => "IFCSANITARYTERMINAL",
        Some("IfcLightFixture") => "IFCLIGHTFIXTURE",
        Some("IfcOutlet") => "IFCOUTLET",
        Some("IfcSwitchingDevice") => "IFCSWITCHINGDEVICE",
        Some("IfcAlarm") => "IFCALARM",
        Some("IfcCommunicationsAppliance") => "IFCCOMMUNICATIONSAPPLIANCE",
        Some("IfcElectricDistributionBoard") => "IFCELECTRICDISTRIBUTIONBOARD",
        Some("IfcTransportElement") => "IFCTRANSPORTELEMENT",
        Some("IfcGeographicElement") => "IFCGEOGRAPHICELEMENT",
        _ => "IFCBUILDINGELEMENTPROXY",
    }
}

/// La clase IFC de un elemento como la escribe el esquema (`IfcWall`): la
/// misma de [`clase_ifc`], sin pasar a mayusculas.
pub fn clase_ifc_canonica(e: &ElementoModelo) -> &'static str {
    if e.clase == "RoomElem" {
        return "IfcSpace";
    }
    match e.categoria.and_then(categorias::integrada).map(|c| c.3) {
        Some(c) if !c.is_empty() && clase_ifc(e) != "IFCBUILDINGELEMENTPROXY" => c,
        _ => "IfcBuildingElementProxy",
    }
}

/// Las clases con las que se escribe un producto (las de [`clase_ifc`]).
const CLASES: &[&str] = &[
    "IFCWALL",
    "IFCWINDOW",
    "IFCDOOR",
    "IFCSLAB",
    "IFCROOF",
    "IFCCOVERING",
    "IFCFURNITURE",
    "IFCCOLUMN",
    "IFCSTAIR",
    "IFCSTAIRFLIGHT",
    "IFCMEMBER",
    "IFCRAILING",
    "IFCPLATE",
    "IFCRAMP",
    "IFCBEAM",
    "IFCFOOTING",
    "IFCDUCTSEGMENT",
    "IFCDUCTFITTING",
    "IFCAIRTERMINAL",
    "IFCPIPESEGMENT",
    "IFCPIPEFITTING",
    "IFCSANITARYTERMINAL",
    "IFCLIGHTFIXTURE",
    "IFCOUTLET",
    "IFCSWITCHINGDEVICE",
    "IFCALARM",
    "IFCCOMMUNICATIONSAPPLIANCE",
    "IFCELECTRICDISTRIBUTIONBOARD",
    "IFCTRANSPORTELEMENT",
    "IFCGEOGRAPHICELEMENT",
    "IFCBUILDINGELEMENTPROXY",
];

/// Si un elemento va al IFC: un ejemplar (no un tipo) de una categoria de
/// modelo, sin vista duena, que no este dentro de un grupo de modelo.
pub fn exportable(e: &ElementoModelo) -> bool {
    if e.es_tipo || e.vista.is_some() || e.clase == "ElementGroup" || no_es_obra(&e.clase) {
        return false;
    }
    if e.categoria.is_some_and(es_de_masa) {
        return false;
    }
    match e.categoria.and_then(categorias::integrada) {
        Some(c) => {
            !c.3.is_empty() && c.3 != "IfcBuildingStorey" && c.3 != "IfcGroup" && c.3 != "IfcGrid"
        }
        None => e.categoria.is_some_and(categorias::es_integrada),
    }
}

/// Si una categoria integrada es de las **masas conceptuales** (`OST_Mass`
/// y las suyas: la forma, sus suelos, sus muros, sus zonas…, de -2003400 a
/// -2003423). Las formas de una masa modelada en sitio (`ExtrusionElem` de
/// `OST_MassForm`) son el volumen del edificio entero: Revit no las ensena
/// («Mostrar masa» va apagado) y dibujadas envuelven la obra en una caja
/// translucida (o, en los modelos de instalaciones, dejan lejos las de los
/// edificios vecinos).
pub fn es_de_masa(categoria: i64) -> bool {
    (-2_003_423..=-2_003_400).contains(&categoria)
}

/// La clase IFC (como la escribe el esquema) de una categoria de Revit por
/// su nombre (`Furniture` o `OST_Furniture` → `IfcFurniture`): la de las
/// formas de una familia, cuya categoria va en `PartAtom`.
pub fn clase_de_categoria(categoria: &str) -> Option<&'static str> {
    categorias::CATEGORIAS
        .iter()
        .find(|x| x.2.eq_ignore_ascii_case(categoria) || x.1.eq_ignore_ascii_case(categoria))
        .map(|x| x.3)
        .filter(|x| !x.is_empty())
}

/// Lo que se dibuja de un documento: en un proyecto, lo que va al IFC
/// ([`exportable`]) y tiene geometria; en una familia (`.rfa`), que no tiene
/// ejemplares colocados, sus formas (lo que no es un tipo ni de una vista)
/// o, si no tiene, la geometria de su primer tipo.
pub fn dibujables<'m>(
    m: &'m Modelo,
    g: &GeometriaModelo,
    familia: bool,
) -> Vec<&'m ElementoModelo> {
    let con_geometria = |e: &&ElementoModelo| g.elementos.contains_key(&e.id);
    let v: Vec<&ElementoModelo> = m
        .elementos
        .iter()
        .filter(|e| exportable(e))
        .filter(con_geometria)
        .collect();
    if !v.is_empty() || !familia {
        return v;
    }
    let formas: Vec<&ElementoModelo> = m
        .elementos
        .iter()
        .filter(|e| !e.es_tipo && e.vista.is_none() && e.clase != "ElementGroup")
        .filter(|e| !no_es_obra(&e.clase))
        .filter(|e| {
            !matches!(e.categoria, Some(c) if categorias::integrada(c).is_some_and(|x| x.3.is_empty()))
        })
        .filter(con_geometria)
        .collect();
    if !formas.is_empty() {
        return formas;
    }
    m.elementos
        .iter()
        .filter(|e| e.es_tipo)
        .find(con_geometria)
        .into_iter()
        .collect()
}

/// Las categorias de estilo grafico cuyos solidos no se dibujan: la fuente
/// de luz de una luminaria (`OST_LightingFixtureSource`: la forma de su haz,
/// una esfera o un cono de metros que Revit esconde).
const ESTILOS_OCULTOS: &[i64] = &[-2001121];

/// El material con el que se dibuja un tramo de una malla: el de la cara;
/// si no trae, el del estilo grafico de su solido (el de su subcategoria);
/// si tampoco, 0 (el del elemento). `None` si el tramo no se dibuja (su
/// estilo es de una categoria oculta, ver [`ESTILOS_OCULTOS`]).
pub fn material_de_tramo(m: &Modelo, t: &crate::geometria::TramoMaterial) -> Option<u32> {
    let estilo = (t.estilo != 0).then(|| m.estilo(t.estilo)).flatten();
    if estilo.is_some_and(|e| e.categoria.is_some_and(|c| ESTILOS_OCULTOS.contains(&c))) {
        return None;
    }
    if t.material != 0 {
        return Some(t.material);
    }
    Some(estilo.and_then(|e| e.material).unwrap_or(0))
}

/// La caja (en pies) de lo que se dibuja de una malla: sin los tramos
/// ocultos ([`material_de_tramo`]), que pueden abarcar metros de mas.
pub(crate) fn caja_dibujada(m: &Modelo, malla: &crate::geometria::Malla) -> Option<[f64; 6]> {
    let mut c = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    let mut hay = false;
    for (_, indices) in malla.agrupar(|t| material_de_tramo(m, t)) {
        for p in indices
            .iter()
            .filter_map(|i| malla.posiciones.get(*i as usize))
        {
            hay = true;
            for k in 0..3 {
                c[k] = c[k].min(f64::from(p[k]));
                c[k + 3] = c[k + 3].max(f64::from(p[k]));
            }
        }
    }
    hay.then_some(c)
}

/// Las clases cuya forma es la suma de la de sus partes, que son otros
/// elementos: una escalera por componentes (`StairsElement`) trae la de sus
/// tramos, descansos y zancas; una barandilla (`BaseRailing`), la de sus
/// pasamanos. Dibujar las dos pinta cada cara dos veces en el mismo sitio y,
/// con materiales distintos, salen rayas (los peldanos de una escalera).
pub fn es_conjunto(clase: &str) -> bool {
    matches!(clase, "StairsElement" | "BaseRailing")
}

/// Las partes de un [`es_conjunto`].
pub fn es_parte(clase: &str) -> bool {
    matches!(
        clase,
        "StairsRun" | "StairsLanding" | "StairsSupport" | "TopRail" | "HandRail"
    )
}

/// Un triangulo para compararlo con otro: sus tres puntos al tercio de
/// milimetro, ordenados (da igual por cual empiece o hacia donde gire).
pub fn clave_de_triangulo(t: [[f32; 3]; 3]) -> [[i32; 3]; 3] {
    let mut k = t.map(|p| p.map(|x| (f64::from(x) * 1000.0).round() as i32));
    k.sort_unstable();
    k
}

/// La huella de un triangulo **sin su sentido**: la de su
/// [`clave_de_triangulo`] (ocho bytes en vez de treinta y seis: las partes
/// de las escaleras y barandillas de una obra grande son cientos de miles
/// de triangulos).
pub fn huella_sin_sentido(t: [[f32; 3]; 3]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in clave_de_triangulo(t) {
        for c in p {
            h = (h ^ u64::from(c as u32)).wrapping_mul(0x0000_0100_0000_01b3);
            h ^= h >> 29;
        }
    }
    h
}

/// Los triangulos de las partes ([`es_parte`]) de lo que se dibuja (su
/// [`huella_sin_sentido`]), para quitarselos a sus conjuntos.
pub fn triangulos_de_las_partes(
    dibujables: &[&ElementoModelo],
    g: &GeometriaModelo,
) -> std::collections::HashSet<u64> {
    let mut partes = std::collections::HashSet::new();
    for e in dibujables.iter().filter(|e| es_parte(&e.clase)) {
        let m = g.mundo(e.id);
        for t in m.indices.chunks_exact(3) {
            let p = |i: u32| m.posiciones.get(i as usize).copied().unwrap_or([0.0; 3]);
            partes.insert(huella_sin_sentido([p(t[0]), p(t[1]), p(t[2])]));
        }
    }
    partes.shrink_to_fit();
    partes
}

/// La huella de un triangulo **con su sentido** (hacia donde mira): sus
/// tres puntos al tercio de milimetro, empezando por el menor y girando
/// igual. Dos caras iguales que miran al mismo lado dan la misma; las dos
/// caras de contacto entre un suelo y el de encima, no.
pub fn huella_con_sentido(t: [[f32; 3]; 3]) -> u64 {
    let k = t.map(|p| p.map(|x| (f64::from(x) * 1000.0).round() as i32));
    let ini = (0..3).min_by_key(|i| k[*i]).unwrap_or(0);
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for j in 0..3 {
        for c in k[(ini + j) % 3] {
            h = (h ^ u64::from(c as u32)).wrapping_mul(0x0000_0100_0000_01b3);
            h ^= h >> 29;
        }
    }
    h
}

/// De quien es cada cara: por cada triangulo de lo que se dibuja (con su
/// sentido), el primer elemento que lo trae (su posicion en `dibujables`).
/// Una cara que ya trae otro elemento, en el mismo sitio y mirando al mismo
/// lado, no se dibuja otra vez: dos suelos de distinto tipo con la cara de
/// arriba a la misma cota (o calcados uno sobre otro) se pintarian a rayas,
/// uno sobre otro. Las caras de contacto (el suelo y el de encima, que miran
/// una contra otra) no son la misma y se quedan las dos.
///
/// `partes` son los triangulos de [`triangulos_de_las_partes`]: los que un
/// conjunto repite de sus partes no son suyos (se le quitan), asi que no
/// hacen gemela a la parte.
pub fn dueños_de_las_caras(
    dibujables: &[&ElementoModelo],
    g: &GeometriaModelo,
    partes: &std::collections::HashSet<u64>,
) -> std::collections::HashMap<u64, u32> {
    // Primero lo que es del proyecto sin mas; despues, lo de la definicion
    // de un tipo de grupo (lo que lleva `contenedor`, `m_unplacedOwnerId`):
    // cada tipo de grupo guarda una copia de sus elementos, con su propio
    // nivel, y a menudo cae calcada sobre lo colocado (suelos y muros dos,
    // tres y cuatro veces en el mismo sitio; en la casa de muestra de
    // Autodesk, otro terreno sobre el terreno). De dos caras iguales se
    // queda la del proyecto.
    let orden = || {
        (0..dibujables.len())
            .filter(|k| dibujables[*k].contenedor.is_none())
            .chain((0..dibujables.len()).filter(|k| dibujables[*k].contenedor.is_some()))
    };
    // Las huellas de los triangulos de un elemento (sin lo que un conjunto
    // repite de sus partes).
    let huellas = |k: usize, cada: &mut dyn FnMut(u64)| {
        let e = dibujables[k];
        let m = g.mundo(e.id);
        let conjunto = !partes.is_empty() && es_conjunto(&e.clase);
        for t in m.indices.chunks_exact(3) {
            let p = |i: u32| m.posiciones.get(i as usize).copied().unwrap_or([0.0; 3]);
            let t = [p(t[0]), p(t[1]), p(t[2])];
            if conjunto && partes.contains(&huella_sin_sentido(t)) {
                continue;
            }
            cada(huella_con_sentido(t));
        }
    };
    // Solo importan las caras que estan mas de una vez, que son pocas: el
    // mapa con la de todos los triangulos de una obra grande (millones)
    // eran 70 MB tenidos mientras se arma la escena. Primero se buscan las
    // repetidas (todas las huellas en una lista ordenada, que se suelta) y
    // despues se apunta el dueño de esas.
    let mut todas: Vec<u64> = Vec::new();
    for k in 0..dibujables.len() {
        huellas(k, &mut |h| todas.push(h));
    }
    todas.sort_unstable();
    let mut repetidas: std::collections::HashSet<u64> = std::collections::HashSet::new();
    for par in todas.windows(2) {
        if par[0] == par[1] {
            repetidas.insert(par[0]);
        }
    }
    drop(todas);
    let mut dueños = std::collections::HashMap::with_capacity(repetidas.len());
    if repetidas.is_empty() {
        return dueños;
    }
    for k in orden() {
        huellas(k, &mut |h| {
            if repetidas.contains(&h) {
                dueños.entry(h).or_insert(k as u32);
            }
        });
    }
    dueños
}

/// Las clases del esquema que tienen forma pero no son obra: el modelo
/// analitico, las masas conceptuales y sus plantas, las cajas de seccion,
/// las piezas (repiten la forma de su elemento), las rejillas de croquis y
/// los huecos (un hueco dibujado taparia lo que abre).
fn no_es_obra(clase: &str) -> bool {
    matches!(
        clase,
        "AnalyticalPanel"
            | "AnalyticalMember"
            | "BoundaryConditions"
            | "SketchGrid"
            | "GuideGrid"
            | "MassLevelData"
            | "FormElem"
            | "ModelClipBox"
            | "DPart"
    ) || clase.ends_with("Opening")
}

fn real(x: f64) -> String {
    paso::real(x)
}

/// Escribe el IFC4 del modelo y su geometria.
pub fn exportar(m: &Modelo, g: &GeometriaModelo, o: &Opciones) -> (String, Resumen) {
    let mut w = Escritor::nuevo(&o.semilla, &o.archivo);
    let mut res = Resumen::default();
    // --- Contexto, unidades, proyecto ---
    let origen = w.ent("IFCCARTESIANPOINT((0.,0.,0.))");
    let dz = w.ent("IFCDIRECTION((0.,0.,1.))");
    let dx = w.ent("IFCDIRECTION((1.,0.,0.))");
    let eje0 = w.ent(&format!("IFCAXIS2PLACEMENT3D(#{origen},#{dz},#{dx})"));
    let ctx = w.ent(&format!(
        "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{eje0},$)"
    ));
    let cuerpo = w.ent(&format!(
        "IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{ctx},$,.MODEL_VIEW.,$)"
    ));
    let u_l = w.ent("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)");
    let u_a = w.ent("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)");
    let u_v = w.ent("IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)");
    let u_g = w.ent("IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)");
    let unidades = w.ent(&format!("IFCUNITASSIGNMENT((#{u_l},#{u_a},#{u_v},#{u_g}))"));
    let persona = w.ent("IFCPERSON($,$,'',$,$,$,$,$)");
    let org = w.ent("IFCORGANIZATION($,'PinDesk',$,$,$)");
    let po = w.ent(&format!("IFCPERSONANDORGANIZATION(#{persona},#{org},$)"));
    let app = w.ent(&format!(
        "IFCAPPLICATION(#{org},'{}','lector-rvt','lector-rvt')",
        crate::VERSION
    ));
    let hist = w.ent(&format!(
        "IFCOWNERHISTORY(#{po},#{app},$,.NOCHANGE.,$,$,$,0)"
    ));
    let proyecto = w.ent_g(
        "IFCPROJECT",
        "proyecto",
        &format!(
            "#{hist},{},$,$,$,$,(#{ctx}),#{unidades}",
            texto(&o.proyecto)
        ),
    );
    let lp_sitio = w.ent(&format!("IFCLOCALPLACEMENT($,#{eje0})"));
    let sitio = w.ent_g(
        "IFCSITE",
        "sitio",
        &format!("#{hist},'Default',$,$,#{lp_sitio},$,$,.ELEMENT.,$,$,$,$,$"),
    );
    let lp_edif = w.ent(&format!("IFCLOCALPLACEMENT(#{lp_sitio},#{eje0})"));
    let edificio = w.ent_g(
        "IFCBUILDING",
        "edificio",
        &format!(
            "#{hist},{},$,$,#{lp_edif},$,$,.ELEMENT.,$,$,$",
            texto(&o.proyecto)
        ),
    );
    w.ent_g(
        "IFCRELAGGREGATES",
        "agr-proyecto",
        &format!("#{hist},$,$,#{proyecto},(#{sitio})"),
    );
    w.ent_g(
        "IFCRELAGGREGATES",
        "agr-sitio",
        &format!("#{hist},$,$,#{sitio},(#{edificio})"),
    );
    // --- Plantas ---
    let mut plantas: BTreeMap<u32, usize> = BTreeMap::new();
    let mut lista_plantas = Vec::new();
    for n in m.niveles.iter().filter(|n| n.planta != Some(false)) {
        let p = w.ent(&format!(
            "IFCCARTESIANPOINT((0.,0.,{}))",
            real(n.cota_pies * PIE)
        ));
        let ax = w.ent(&format!("IFCAXIS2PLACEMENT3D(#{p},#{dz},#{dx})"));
        let lp = w.ent(&format!("IFCLOCALPLACEMENT(#{lp_edif},#{ax})"));
        let s = w.ent_g(
            "IFCBUILDINGSTOREY",
            &format!("nivel-{}", n.id),
            &format!(
                "#{hist},{},$,$,#{lp},$,{},.ELEMENT.,{}",
                texto(&n.nombre),
                texto(&n.nombre),
                real(n.cota_pies * PIE)
            ),
        );
        plantas.insert(n.id, s);
        lista_plantas.push(s);
    }
    res.plantas = lista_plantas.len();
    if !lista_plantas.is_empty() {
        let l: Vec<String> = lista_plantas.iter().map(|x| format!("#{x}")).collect();
        w.ent_g(
            "IFCRELAGGREGATES",
            "agr-edificio",
            &format!("#{hist},$,$,#{edificio},({})", l.join(",")),
        );
    }
    // --- Materiales y estilos ---
    let mut mat_ifc: BTreeMap<u32, (usize, Option<usize>)> = BTreeMap::new();
    for mt in &m.materiales {
        let im = w.ent(&format!("IFCMATERIAL({},$,$)", texto(&mt.nombre)));
        let estilo = mt
            .color
            .map(|c| estilo_superficie(&mut w, &mt.nombre, c, mt.transparencia));
        mat_ifc.insert(mt.id, (im, estilo));
    }
    // --- Mapas de los tipos ---
    let el: BTreeMap<u32, &ElementoModelo> = m.elementos.iter().map(|e| (e.id, e)).collect();
    let mut mapas: BTreeMap<u32, usize> = BTreeMap::new();
    let lp_mundo = w.ent(&format!("IFCLOCALPLACEMENT($,#{eje0})"));
    // --- Productos ---
    let mut por_planta: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut espacios: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut sueltos = Vec::new();
    let mut con_material: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let clase_familia: Option<String> = o
        .familia
        .as_deref()
        .and_then(clase_de_categoria)
        .map(str::to_ascii_uppercase);
    for e in dibujables(m, g, o.familia.is_some()) {
        let Some(geo) = g.elementos.get(&e.id) else {
            continue;
        };
        let estilo = e
            .materiales
            .first()
            .and_then(|i| mat_ifc.get(i))
            .and_then(|x| x.1);
        // Geometria: mapas para los ejemplares simples; malla del mundo si no.
        let simple = es_ejemplar_simple(g, e.id);
        let mut items: Vec<usize> = Vec::new();
        if simple {
            for x in &geo.ejemplares {
                let mapa = match mapas.get(&x.simbolo) {
                    Some(k) => *k,
                    None => {
                        let malla = &g.elementos[&x.simbolo].malla;
                        let fs = caras_malla(&mut w, m, malla, &mat_ifc, None);
                        if fs.is_empty() {
                            continue;
                        }
                        res.triangulos += malla.triangulos();
                        let lista: Vec<String> = fs.iter().map(|x| format!("#{x}")).collect();
                        let rep = w.ent(&format!(
                            "IFCSHAPEREPRESENTATION(#{cuerpo},'Body','Tessellation',({}))",
                            lista.join(",")
                        ));
                        let k = w.ent(&format!("IFCREPRESENTATIONMAP(#{eje0},#{rep})"));
                        mapas.insert(x.simbolo, k);
                        res.mapas += 1;
                        k
                    }
                };
                let t = &x.transformacion;
                let a1 = w.ent(&format!(
                    "IFCDIRECTION(({},{},{}))",
                    real(t[0]),
                    real(t[3]),
                    real(t[6])
                ));
                let a2 = w.ent(&format!(
                    "IFCDIRECTION(({},{},{}))",
                    real(t[1]),
                    real(t[4]),
                    real(t[7])
                ));
                let a3 = w.ent(&format!(
                    "IFCDIRECTION(({},{},{}))",
                    real(t[2]),
                    real(t[5]),
                    real(t[8])
                ));
                let p = w.ent(&format!(
                    "IFCCARTESIANPOINT(({},{},{}))",
                    real(t[9] * PIE),
                    real(t[10] * PIE),
                    real(t[11] * PIE)
                ));
                let op = w.ent(&format!(
                    "IFCCARTESIANTRANSFORMATIONOPERATOR3D(#{a1},#{a2},#{p},1.,#{a3})"
                ));
                items.push(w.ent(&format!("IFCMAPPEDITEM(#{mapa},#{op})")));
            }
        } else {
            let malla = g.mundo(e.id);
            let fs = caras_malla(&mut w, m, &malla, &mat_ifc, estilo);
            if !fs.is_empty() {
                res.triangulos += malla.triangulos();
                items.extend(fs);
            }
        }
        if items.is_empty() {
            continue;
        }
        let lista: Vec<String> = items.iter().map(|x| format!("#{x}")).collect();
        let tipo_rep = if simple {
            "MappedRepresentation"
        } else {
            "Tessellation"
        };
        let rep = w.ent(&format!(
            "IFCSHAPEREPRESENTATION(#{cuerpo},'Body','{tipo_rep}',({}))",
            lista.join(",")
        ));
        let pds = w.ent(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let Nombres {
            familia,
            tipo,
            objeto,
            nombre,
        } = nombres(e, &|id| el.get(&id).copied());
        let clase = if exportable(e) {
            clase_ifc(e)
        } else {
            // Una forma de una familia: la clase de la categoria de la
            // familia, si es de las que se escriben aqui.
            clase_familia
                .as_deref()
                .and_then(|c| CLASES.iter().find(|x| **x == c).copied())
                .unwrap_or("IFCBUILDINGELEMENTPROXY")
        };
        let resto = match clase {
            "IFCSPACE" => ",.ELEMENT.,.INTERNAL.,$".to_string(),
            "IFCDOOR" | "IFCWINDOW" => ",$,$,$,$,$".to_string(),
            "IFCBUILDINGELEMENTPROXY"
            | "IFCWALL"
            | "IFCSLAB"
            | "IFCROOF"
            | "IFCCOVERING"
            | "IFCCOLUMN"
            | "IFCBEAM"
            | "IFCMEMBER"
            | "IFCPLATE"
            | "IFCRAILING"
            | "IFCSTAIR"
            | "IFCSTAIRFLIGHT"
            | "IFCRAMP"
            | "IFCFOOTING"
            | "IFCFURNITURE"
            | "IFCDUCTSEGMENT"
            | "IFCDUCTFITTING"
            | "IFCAIRTERMINAL"
            | "IFCPIPESEGMENT"
            | "IFCPIPEFITTING"
            | "IFCSANITARYTERMINAL"
            | "IFCLIGHTFIXTURE"
            | "IFCOUTLET"
            | "IFCSWITCHINGDEVICE"
            | "IFCALARM"
            | "IFCCOMMUNICATIONSAPPLIANCE"
            | "IFCELECTRICDISTRIBUTIONBOARD"
            | "IFCTRANSPORTELEMENT"
            | "IFCGEOGRAPHICELEMENT" => ",$".to_string(),
            _ => String::new(),
        };
        let atributos = if clase == "IFCSPACE" {
            format!(
                "#{hist},{},$,{},#{lp_mundo},#{pds},{}{resto}",
                texto(&nombre),
                texto(&objeto),
                texto(&numero_local(e).unwrap_or_default())
            )
        } else {
            format!(
                "#{hist},{},$,{},#{lp_mundo},#{pds},'{}'{resto}",
                texto(&nombre),
                texto(&objeto),
                e.id
            )
        };
        let p = w.ent_g(clase, &format!("elemento-{}", e.id), &atributos);
        res.productos += 1;
        *res.por_clase.entry(clase.to_string()).or_default() += 1;
        // Por la caja de lo que se dibuja, como en la escena.
        let planta = m
            .planta_de(e, || caja_dibujada(m, &g.mundo(e.id)))
            .and_then(|n| plantas.get(&n))
            .copied();
        match (clase, planta) {
            ("IFCSPACE", Some(s)) => espacios.entry(s).or_default().push(p),
            ("IFCSPACE", None) => {}
            (_, Some(s)) => por_planta.entry(s).or_default().push(p),
            (_, None) => sueltos.push(p),
        }
        for mi in &e.materiales {
            con_material.entry(*mi).or_default().push(p);
        }
        if o.propiedades {
            propiedades(&mut w, hist, p, e, &familia, &tipo, m);
        }
    }
    // --- Relaciones ---
    for (s, l) in &por_planta {
        for (k, trozo) in l.chunks(5000).enumerate() {
            let v: Vec<String> = trozo.iter().map(|x| format!("#{x}")).collect();
            w.ent_g(
                "IFCRELCONTAINEDINSPATIALSTRUCTURE",
                &format!("contiene-{s}-{k}"),
                &format!("#{hist},$,$,({}),#{s}", v.join(",")),
            );
        }
    }
    if !sueltos.is_empty() {
        let v: Vec<String> = sueltos.iter().map(|x| format!("#{x}")).collect();
        w.ent_g(
            "IFCRELCONTAINEDINSPATIALSTRUCTURE",
            "contiene-edificio",
            &format!("#{hist},$,$,({}),#{edificio}", v.join(",")),
        );
    }
    for (s, l) in &espacios {
        let v: Vec<String> = l.iter().map(|x| format!("#{x}")).collect();
        w.ent_g(
            "IFCRELAGGREGATES",
            &format!("espacios-{s}"),
            &format!("#{hist},$,$,#{s},({})", v.join(",")),
        );
    }
    for (mi, l) in &con_material {
        let Some((im, _)) = mat_ifc.get(mi) else {
            continue;
        };
        let v: Vec<String> = l.iter().map(|x| format!("#{x}")).collect();
        w.ent_g(
            "IFCRELASSOCIATESMATERIAL",
            &format!("material-{mi}"),
            &format!("#{hist},$,$,({}),#{im}", v.join(",")),
        );
    }
    (w.terminar(), res)
}

/// Como se llama un elemento en el IFC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nombres {
    /// La familia (o el tipo de sistema: «Basic Wall», «Floor»…).
    pub familia: String,
    /// El tipo (vacio si no tiene).
    pub tipo: String,
    /// `ObjectType`: «Familia:Tipo».
    pub objeto: String,
    /// `Name`: «Familia:Tipo:Id» (una habitacion, su nombre).
    pub nombre: String,
}

/// Los nombres de un elemento, como en las exportaciones de Revit.
/// `elemento` busca otro elemento por su id (la familia y el tipo).
pub fn nombres<'a>(
    e: &ElementoModelo,
    elemento: &dyn Fn(u32) -> Option<&'a ElementoModelo>,
) -> Nombres {
    let familia = e
        .familia
        .and_then(elemento)
        .and_then(|f| f.nombre.clone())
        .unwrap_or_else(|| tipo_sistema(e));
    let tipo = e
        .tipo
        .and_then(elemento)
        .and_then(|t| t.nombre.clone())
        .unwrap_or_default();
    let objeto = if tipo.is_empty() {
        familia.clone()
    } else {
        format!("{familia}:{tipo}")
    };
    let nombre = match (&e.nombre, e.clase.as_str()) {
        (Some(n), "RoomElem") => n.clone(),
        _ => format!("{objeto}:{}", e.id),
    };
    Nombres {
        familia,
        tipo,
        objeto,
        nombre,
    }
}

/// Si la geometria de un elemento son solo ejemplares de tipos con malla
/// propia (sin ejemplares anidados): en el IFC va como `IfcMappedItem` de la
/// forma de cada tipo. Las caras de esa forma llevan el estilo de su
/// material si lo traen; las que no, van sin estilo (un visor les da el
/// color de su clase).
pub fn es_ejemplar_simple(g: &GeometriaModelo, id: u32) -> bool {
    let Some(geo) = g.elementos.get(&id) else {
        return false;
    };
    geo.malla.vacia()
        && !geo.ejemplares.is_empty()
        && geo.ejemplares.iter().all(|x| {
            g.elementos
                .get(&x.simbolo)
                .is_some_and(|s| s.ejemplares.is_empty() && !s.malla.vacia())
        })
}

/// El GlobalId que da [`exportar`] a un elemento (clave `elemento-<id>`) o a
/// la planta de un nivel (`nivel-<id>`), con la semilla del documento (el
/// GUID de `BasicFileInfo`, ver [`crate::Revit::a_ifc`]). Para que quien
/// dibuje el modelo sin pasar por el IFC use las mismas claves.
pub fn global_id(semilla: &str, clave: &str) -> String {
    paso::guid(paso::semilla(semilla), clave)
}

fn tipo_sistema(e: &ElementoModelo) -> String {
    match e.clase.as_str() {
        "SWall" | "VWall" => "Basic Wall".into(),
        "Floor" => "Floor".into(),
        "RoomElem" => "Room".into(),
        "RbsPipeCurve" => "Pipe Types".into(),
        "RbsDuctCurve" => "Duct Types".into(),
        c => c.to_string(),
    }
}

fn numero_local(e: &ElementoModelo) -> Option<String> {
    e.parametros
        .iter()
        .find(|p| p.id == -1006901)
        .map(|p| p.valor.como_texto())
}

fn estilo_superficie(w: &mut Escritor, nombre: &str, c: Color, transp: f64) -> usize {
    let rgb = w.ent(&format!(
        "IFCCOLOURRGB($,{},{},{})",
        real(f64::from(c.r) / 255.0),
        real(f64::from(c.g) / 255.0),
        real(f64::from(c.b) / 255.0)
    ));
    let rend = w.ent(&format!(
        "IFCSURFACESTYLERENDERING(#{rgb},{},$,$,$,$,$,$,.NOTDEFINED.)",
        real(transp.clamp(0.0, 1.0))
    ));
    w.ent(&format!(
        "IFCSURFACESTYLE({},.BOTH.,(#{rend}))",
        texto(nombre)
    ))
}

/// Los `IfcTriangulatedFaceSet` (en metros) de una malla: uno por material
/// de sus caras, todos sobre la misma lista de puntos, cada uno con el
/// estilo de su material (o `por_defecto`, el del elemento, si la cara no
/// trae material).
fn caras_malla(
    w: &mut Escritor,
    modelo: &Modelo,
    m: &Malla,
    materiales: &BTreeMap<u32, (usize, Option<usize>)>,
    por_defecto: Option<usize>,
) -> Vec<usize> {
    if m.vacia() {
        return Vec::new();
    }
    let n = m.posiciones.len() as u32;
    let grupos: Vec<(u32, Vec<u32>)> = m
        .agrupar(|t| material_de_tramo(modelo, t))
        .into_iter()
        .map(|(mat, idx)| {
            let idx: Vec<u32> = idx
                .chunks_exact(3)
                .filter(|c| c.iter().all(|i| *i < n))
                .flatten()
                .copied()
                .collect();
            (mat, idx)
        })
        .filter(|(_, idx)| !idx.is_empty())
        .collect();
    if grupos.is_empty() {
        return Vec::new();
    }
    let mut s = String::with_capacity(m.posiciones.len() * 40);
    s.push_str("IFCCARTESIANPOINTLIST3D((");
    for (k, p) in m.posiciones.iter().enumerate() {
        if k > 0 {
            s.push(',');
        }
        s.push('(');
        paso::real_en(&mut s, f64::from(p[0]) * PIE);
        s.push(',');
        paso::real_en(&mut s, f64::from(p[1]) * PIE);
        s.push(',');
        paso::real_en(&mut s, f64::from(p[2]) * PIE);
        s.push(')');
    }
    s.push_str("))");
    let pl = w.ent(&s);
    let mut out = Vec::with_capacity(grupos.len());
    for (mat, idx) in grupos {
        let mut t = String::with_capacity(idx.len() * 8);
        let _ = write!(t, "IFCTRIANGULATEDFACESET(#{pl},$,.T.,(");
        for (k, c) in idx.chunks_exact(3).enumerate() {
            if k > 0 {
                t.push(',');
            }
            let _ = write!(t, "({},{},{})", c[0] + 1, c[1] + 1, c[2] + 1);
        }
        t.push_str("),$)");
        let fs = w.ent(&t);
        let estilo = materiales.get(&mat).and_then(|x| x.1).or(por_defecto);
        if let Some(e) = estilo {
            w.ent(&format!("IFCSTYLEDITEM(#{fs},(#{e}),$)"));
        }
        out.push(fs);
    }
    out
}

fn propiedades(
    w: &mut Escritor,
    hist: usize,
    producto: usize,
    e: &ElementoModelo,
    familia: &str,
    tipo: &str,
    m: &Modelo,
) {
    let mut props = Vec::new();
    let mut agregar = |w: &mut Escritor, nombre: &str, valor: String| {
        props.push(w.ent(&format!(
            "IFCPROPERTYSINGLEVALUE({},$,{valor},$)",
            texto(nombre)
        )));
    };
    if let Some(c) = &e.categoria_nombre {
        agregar(w, "Category", format!("IFCLABEL({})", texto(c)));
    }
    agregar(w, "Family", format!("IFCLABEL({})", texto(familia)));
    if !tipo.is_empty() {
        agregar(w, "Type", format!("IFCLABEL({})", texto(tipo)));
    }
    agregar(w, "ElementId", format!("IFCINTEGER({})", e.id));
    if let Some(n) = e.nivel.and_then(|n| m.nombre(n)) {
        agregar(w, "Level", format!("IFCLABEL({})", texto(n)));
    }
    if let Some(f) = e.fase_creada.and_then(|n| m.nombre(n)) {
        agregar(w, "Phase Created", format!("IFCLABEL({})", texto(f)));
    }
    let mut vistos = BTreeSet::new();
    for p in &e.parametros {
        let Some(n) = &p.nombre else { continue };
        if !vistos.insert(n.clone()) {
            continue;
        }
        let v = match &p.valor {
            ValorParametro::Real(x) => format!("IFCREAL({})", real(*x)),
            ValorParametro::Entero(x) => format!("IFCINTEGER({x})"),
            ValorParametro::Texto(s) => format!("IFCTEXT({})", texto(s)),
            ValorParametro::Id(i) => match u32::try_from(*i).ok().and_then(|i| m.nombre(i)) {
                Some(n) => format!("IFCLABEL({})", texto(n)),
                None => format!("IFCINTEGER({i})"),
            },
        };
        agregar(w, n, v);
    }
    if props.is_empty() {
        return;
    }
    let l: Vec<String> = props.iter().map(|x| format!("#{x}")).collect();
    let ps = w.ent_g(
        "IFCPROPERTYSET",
        &format!("pset-{}", e.id),
        &format!("#{hist},'Revit',$,({})", l.join(",")),
    );
    w.ent_g(
        "IFCRELDEFINESBYPROPERTIES",
        &format!("rel-pset-{}", e.id),
        &format!("#{hist},$,$,(#{producto}),#{ps}"),
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::geometria::{Detalle, Geometria, Malla};

    fn elemento(id: u32, clase: &str, categoria: i64) -> ElementoModelo {
        let mut e = crate::elementos::extraer(id, 1, None, None);
        e.clase = clase.to_string();
        e.categoria = Some(categoria);
        e
    }

    /// Una caja de `a` a `b` (12 triangulos).
    fn caja(a: [f32; 3], b: [f32; 3]) -> Malla {
        let p = |k: usize| {
            [
                if k & 1 == 0 { a[0] } else { b[0] },
                if k & 2 == 0 { a[1] } else { b[1] },
                if k & 4 == 0 { a[2] } else { b[2] },
            ]
        };
        let caras = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        Malla {
            posiciones: (0..8).map(p).collect(),
            indices: caras
                .iter()
                .flat_map(|f| [f[0], f[1], f[2], f[0], f[2], f[3]])
                .collect(),
            materiales: Vec::new(),
        }
    }

    /// La copia que guarda un tipo de grupo (lo que lleva `contenedor`),
    /// calcada sobre el elemento del proyecto: se dibuja el del proyecto,
    /// venga antes o despues en el archivo.
    #[test]
    fn de_la_copia_de_un_grupo_calcada_sobre_lo_colocado_queda_lo_colocado() {
        const SUELOS: i64 = -2000032;
        let colocado = elemento(10, "Floor", SUELOS);
        let mut copia = elemento(9, "Floor", SUELOS);
        copia.contenedor = Some(500);
        let mut g = GeometriaModelo {
            elementos: Default::default(),
            detalle: Detalle::Bajo,
        };
        for id in [9, 10] {
            g.elementos.insert(
                id,
                Geometria {
                    malla: caja([0.0; 3], [10.0, 10.0, 1.0]),
                    ..Default::default()
                },
            );
        }
        let m = Modelo {
            elementos: vec![copia, colocado],
            ..Default::default()
        };
        // En la escena, ni una cara dos veces en el mismo sitio, y es la
        // del proyecto.
        let mut vistos = std::collections::HashSet::new();
        crate::escena::recorrer(&m, &g, "semilla", None, |x| {
            assert_eq!(x.id, 10);
            for p in &x.piezas {
                for t in p.indices.chunks_exact(3) {
                    let q = |i: u32| p.posiciones[i as usize];
                    assert!(vistos.insert(clave_de_triangulo([q(t[0]), q(t[1]), q(t[2])])));
                }
            }
        });
        assert_eq!(vistos.len(), 12);
    }

    /// Una escalera por componentes trae la forma de su tramo, que es otro
    /// elemento: en la escena cada cara sale una sola vez (la del tramo), y
    /// de la escalera queda solo lo que no es de ninguna parte.
    #[test]
    fn la_escalera_no_repite_las_caras_de_sus_tramos() {
        const ESCALERAS: i64 = -2000120;
        const TRAMOS: i64 = -2000919;
        let tramo = caja([0.0; 3], [3.0, 1.0, 0.5]);
        let zanca = caja([0.0, 1.5, 0.0], [3.0, 1.6, 0.5]);
        let mut entera = tramo.clone();
        entera.agregar(&zanca, None);
        let mut g = GeometriaModelo {
            elementos: Default::default(),
            detalle: Detalle::Bajo,
        };
        g.elementos.insert(
            20,
            Geometria {
                malla: entera,
                ..Default::default()
            },
        );
        g.elementos.insert(
            21,
            Geometria {
                malla: tramo,
                ..Default::default()
            },
        );
        let m = Modelo {
            elementos: vec![
                elemento(20, "StairsElement", ESCALERAS),
                elemento(21, "StairsRun", TRAMOS),
            ],
            ..Default::default()
        };
        let mut vistos = std::collections::HashSet::new();
        let mut por_elemento = std::collections::BTreeMap::new();
        crate::escena::recorrer(&m, &g, "semilla", None, |x| {
            for p in &x.piezas {
                for t in p.indices.chunks_exact(3) {
                    let q = |i: u32| p.posiciones[i as usize];
                    assert!(
                        vistos.insert(clave_de_triangulo([q(t[0]), q(t[1]), q(t[2])])),
                        "una cara dos veces en el mismo sitio"
                    );
                    *por_elemento.entry(x.id).or_insert(0) += 1;
                }
            }
        });
        // El tramo entero y, de la escalera, solo la zanca.
        assert_eq!(por_elemento.get(&21), Some(&12));
        assert_eq!(por_elemento.get(&20), Some(&12));
    }

    /// Dos suelos de distinto tipo calcados uno sobre otro: se dibuja uno.
    /// Otro mas grueso con la cara de arriba a la misma cota: esa cara sale
    /// una vez y el resto, entero. Y el que solo toca (uno encima del otro,
    /// las caras de contacto miran una contra otra) se dibuja entero.
    #[test]
    fn una_cara_calcada_sobre_otra_sale_una_vez() {
        const SUELOS: i64 = -2000032;
        let losa = caja([0.0; 3], [10.0, 10.0, 1.0]);
        let gruesa = caja([0.0, 0.0, -1.0], [10.0, 10.0, 1.0]);
        let acabado = caja([0.0, 0.0, 1.0], [10.0, 10.0, 1.2]);
        let mut g = GeometriaModelo {
            elementos: Default::default(),
            detalle: Detalle::Bajo,
        };
        for (id, m) in [(30, &losa), (31, &losa), (32, &acabado), (33, &gruesa)] {
            g.elementos.insert(
                id,
                Geometria {
                    malla: m.clone(),
                    ..Default::default()
                },
            );
        }
        let m = Modelo {
            elementos: (30..34).map(|id| elemento(id, "Floor", SUELOS)).collect(),
            ..Default::default()
        };
        let mut por_elemento = std::collections::BTreeMap::new();
        crate::escena::recorrer(&m, &g, "semilla", None, |x| {
            let n: usize = x.piezas.iter().map(|p| p.indices.len() / 3).sum();
            por_elemento.insert(x.id, n);
        });
        assert_eq!(
            por_elemento,
            [(30, 12), (32, 12), (33, 10)].into_iter().collect()
        );
    }

    #[test]
    fn las_masas_conceptuales_no_se_dibujan() {
        // Un muro (-2000011) si; la forma de una masa en sitio
        // (`OST_MassForm`, -2003404) y la masa misma, no. Una categoria
        // integrada que no se conoce, fuera de las de masa, si (como antes).
        assert!(exportable(&elemento(1, "SWall", -2_000_011)));
        assert!(!exportable(&elemento(2, "ExtrusionElem", -2_003_404)));
        assert!(!exportable(&elemento(3, "FamilyInstance", -2_003_400)));
        assert!(exportable(&elemento(4, "ExtrusionElem", -2_009_999)));
        assert!(es_de_masa(-2_003_423) && !es_de_masa(-2_003_424) && !es_de_masa(-2_003_399));
    }

    #[test]
    fn la_huella_distingue_hacia_donde_mira() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 3.0]);
        assert_eq!(huella_con_sentido([a, b, c]), huella_con_sentido([b, c, a]));
        assert_eq!(huella_con_sentido([a, b, c]), huella_con_sentido([c, a, b]));
        assert_ne!(huella_con_sentido([a, b, c]), huella_con_sentido([a, c, b]));
    }

    #[test]
    fn la_clave_de_un_triangulo_no_depende_del_orden() {
        let (a, b, c) = ([0.0, 0.0, 0.0], [1.0, 0.00001, 0.0], [0.0, 2.0, 3.0]);
        assert_eq!(clave_de_triangulo([a, b, c]), clave_de_triangulo([c, a, b]));
        assert_eq!(clave_de_triangulo([a, b, c]), clave_de_triangulo([b, a, c]));
        assert_ne!(
            clave_de_triangulo([a, b, c]),
            clave_de_triangulo([a, b, [0.0, 2.0, 3.01]])
        );
    }
}
