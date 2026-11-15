//! **Los niveles de un IFC**, del arbol espacial de `lector-ifc`
//! ([`lector_ifc::Estructura`]): los `IfcBuildingStorey` con su nombre, su
//! cota en metros (con la unidad de longitud del proyecto: un archivo en pies
//! da sus cotas en pies pasados a metros) y su `GlobalId`, y en cual esta cada
//! elemento (lo contenido en un espacio, por el nivel del espacio; las piezas
//! de algo, como los tramos de una escalera, por el nivel de ese algo).
//!
//! Hasta el 9-nov-2026 esto recorria el texto STEP por su cuenta y tomaba el
//! primer `IfcSIUnit` de longitud que encontraba: en un archivo en pies ese
//! era el metro en el que se define el pie, y las cotas salian en pies
//! tratadas como metros (10,17 en vez de 3,10 en el Duplex de Revit).

use std::collections::HashMap;

use lector_ifc::{Estructura, NodoEspacial};
use pindesk_cad::modelo3d::Nivel;

/// Los niveles del modelo y donde esta cada uno en la lista.
#[derive(Debug, Default)]
pub struct Niveles {
    /// En el orden de la estructura (de abajo arriba).
    pub niveles: Vec<Nivel>,
    /// El id del `IfcBuildingStorey` en el archivo → su posicion en
    /// [`Niveles::niveles`].
    pub indice: HashMap<u32, u32>,
}

impl Niveles {
    /// El nivel (su posicion) de una planta del archivo.
    pub fn de_planta(&self, planta: Option<u32>) -> Option<u32> {
        self.indice.get(&planta?).copied()
    }
}

/// De que edificio es cada planta, recorriendo el arbol: `(planta,
/// edificio)` por sus ids, con el nombre del edificio.
fn edificios(nodos: &[NodoEspacial], edificio: Option<&str>, out: &mut HashMap<u32, String>) {
    for n in nodos {
        let es_edificio = n.tipo == "IFCBUILDING";
        let suyo = if es_edificio {
            Some(nombre_de_nodo(n))
        } else {
            edificio
        };
        if n.tipo == "IFCBUILDINGSTOREY"
            && let Some(e) = suyo
        {
            out.insert(n.id, e.to_string());
        }
        edificios(&n.hijos, suyo, out);
    }
}

fn nombre_de_nodo(n: &NodoEspacial) -> &str {
    let nombre = n.nombre.trim();
    if nombre.is_empty() {
        n.nombre_largo.as_deref().map(str::trim).unwrap_or_default()
    } else {
        nombre
    }
}

/// Los niveles de la estructura espacial. Si las plantas son de mas de un
/// edificio, el nombre de cada una lleva delante el de su edificio («Torre A
/// · Planta 2»): sin eso, dos «Planta 2» no se distinguen en el panel.
pub fn de_estructura(est: &Estructura) -> Niveles {
    let mut de_edificio = HashMap::new();
    edificios(&est.raices, None, &mut de_edificio);
    let distintos: std::collections::HashSet<&str> = est
        .plantas
        .iter()
        .filter_map(|p| de_edificio.get(&p.id).map(String::as_str))
        .collect();
    let varios = distintos.len() > 1;
    let mut n = Niveles::default();
    for p in &est.plantas {
        let nombre = p.nombre.trim().to_string();
        let nombre = match de_edificio.get(&p.id).filter(|e| varios && !e.is_empty()) {
            Some(e) if nombre.is_empty() => e.clone(),
            Some(e) => format!("{e} · {nombre}"),
            None => nombre,
        };
        n.indice.insert(p.id, n.niveles.len() as u32);
        n.niveles.push(Nivel {
            nombre,
            cota: p.cota,
            clave: p.global_id.trim().to_string(),
        });
    }
    n
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn niveles_de(ifc: &str) -> (Niveles, lector_ifc::Estructura) {
        let m = lector_ifc::Modelo::abrir(ifc.as_bytes()).unwrap();
        let est = m.estructura();
        (de_estructura(&est), est)
    }

    /// Un IFC con dos plantas en milimetros, un muro, una escalera con su
    /// tramo y una habitacion con un mueble.
    const IFC_MM: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCUNITASSIGNMENT((#1));\n\
#3=IFCPROJECT('p',$,'Obra',$,$,$,$,$,#2);\n\
#4=IFCBUILDING('b',$,'Casa',$,$,$,$,$,.ELEMENT.,$,$,$);\n\
#38=IFCBUILDINGSTOREY('3Zu',$,'1ER PISO',$,'Nivel:8mm Head',$,$,'1ER PISO',.ELEMENT.,3400.);\n\
#42=IFCBUILDINGSTOREY('15Z',$,'Planta \\X2\\00F1\\X0\\o; dos',$,$,$,$,$,.ELEMENT.,6650.);\n\
#43=IFCBUILDINGSTOREY('16Z',$,'',$,$,$,$,'Azotea',.ELEMENT.,9000.);\n\
#50=IFCSPACE('sp',$,'Sala',$,$,$,$,$,.ELEMENT.,.INTERNAL.,$);\n\
#100=IFCWALL('a',$,'Muro',$,$,$,$,'1',$);\n\
#101=IFCSTAIR('b2',$,'Escalera',$,$,$,$,'1',$);\n\
#102=IFCSTAIRFLIGHT('c',$,'Tramo',$,$,$,$,'1',$,$,$,$,$);\n\
#103=IFCFURNITURE('d',$,'Mesa',$,$,$,$,'1',$);\n\
#10=IFCRELAGGREGATES('r1',$,$,$,#3,(#4));\n\
#11=IFCRELAGGREGATES('r2',$,$,$,#4,(#38,#42,#43));\n\
#12=IFCRELAGGREGATES('r3',$,$,$,#38,(#50));\n\
#200=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,(#100,#101),#42);\n\
#201=IFCRELAGGREGATES('s',$,$,$,#101,(#102));\n\
#202=IFCRELCONTAINEDINSPATIALSTRUCTURE('r4',$,$,$,(#103),#50);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn lee_niveles_y_quien_esta_en_cada_uno() {
        let (n, est) = niveles_de(IFC_MM);
        assert_eq!(n.niveles.len(), 3);
        assert_eq!(n.niveles[0].nombre, "1ER PISO");
        assert!((n.niveles[0].cota - 3.4).abs() < 1e-9, "en metros");
        // El `;` dentro del nombre no corta y la ñ se traduce.
        assert_eq!(n.niveles[1].nombre, "Planta ño; dos");
        // Sin nombre, el nombre largo.
        assert_eq!(n.niveles[2].nombre, "Azotea");
        // Su GlobalId, la clave estable.
        assert_eq!(
            (n.niveles[0].clave.as_str(), n.niveles[1].clave.as_str()),
            ("3Zu", "15Z")
        );
        let nivel = |id: u32| n.de_planta(est.planta_de.get(&id).copied());
        assert_eq!(nivel(100), Some(1));
        // El tramo, por su escalera; el mueble, por la planta de su sala.
        assert_eq!(nivel(102), Some(1));
        assert_eq!(nivel(103), Some(0));
        // Caso negativo: lo que no esta en ningun nivel, no sale.
        assert_eq!(nivel(38), None);
        assert_eq!(n.de_planta(None), None);
    }

    /// El fallo de antes: un archivo en pies cuyo pie se define con un
    /// `IfcSIUnit` metro (lo que escribe Revit). Las cotas en pies pasan a
    /// metros: 10,17 pies son 3,10 m.
    #[test]
    fn un_archivo_en_pies_da_sus_cotas_en_metros() {
        let ifc = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC2X3'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n\
#2=IFCDIMENSIONALEXPONENTS(1,0,0,0,0,0,0);\n\
#3=IFCMEASUREWITHUNIT(IFCRATIOMEASURE(0.3048),#1);\n\
#4=IFCCONVERSIONBASEDUNIT(#2,.LENGTHUNIT.,'FOOT',#3);\n\
#5=IFCUNITASSIGNMENT((#4));\n\
#6=IFCPROJECT('p',$,'Duplex',$,$,$,$,$,#5);\n\
#7=IFCBUILDINGSTOREY('n1',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#8=IFCBUILDINGSTOREY('n2',$,'Level 2',$,$,$,$,$,.ELEMENT.,10.1706);\n\
#9=IFCRELAGGREGATES('r',$,$,$,#6,(#7,#8));\n\
ENDSEC;\nEND-ISO-10303-21;\n";
        let (n, _) = niveles_de(ifc);
        assert_eq!(n.niveles.len(), 2);
        assert!(
            (n.niveles[1].cota - 3.1).abs() < 0.001,
            "{}",
            n.niveles[1].cota
        );
        // Caso negativo: no en pies tratados como metros.
        assert!((n.niveles[1].cota - 10.1706).abs() > 1.0);
    }

    #[test]
    fn con_dos_edificios_cada_planta_lleva_el_suyo() {
        let ifc = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n\
#2=IFCUNITASSIGNMENT((#1));\n\
#3=IFCPROJECT('p',$,'Obra',$,$,$,$,$,#2);\n\
#4=IFCBUILDING('a',$,'Torre A',$,$,$,$,$,.ELEMENT.,$,$,$);\n\
#5=IFCBUILDING('b',$,'Torre B',$,$,$,$,$,.ELEMENT.,$,$,$);\n\
#6=IFCBUILDINGSTOREY('a1',$,'Planta 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#7=IFCBUILDINGSTOREY('b1',$,'Planta 1',$,$,$,$,$,.ELEMENT.,0.5);\n\
#8=IFCRELAGGREGATES('r1',$,$,$,#3,(#4,#5));\n\
#9=IFCRELAGGREGATES('r2',$,$,$,#4,(#6));\n\
#10=IFCRELAGGREGATES('r3',$,$,$,#5,(#7));\n\
ENDSEC;\nEND-ISO-10303-21;\n";
        let (n, _) = niveles_de(ifc);
        let nombres: Vec<&str> = n.niveles.iter().map(|x| x.nombre.as_str()).collect();
        assert_eq!(nombres, ["Torre A · Planta 1", "Torre B · Planta 1"]);
        // Caso negativo: con un solo edificio, el nombre tal cual.
        let (n, _) = niveles_de(IFC_MM);
        assert!(!n.niveles[0].nombre.contains("Casa"));
    }
}
