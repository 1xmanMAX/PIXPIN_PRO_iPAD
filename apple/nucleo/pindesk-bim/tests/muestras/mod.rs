//! Muestras de IFC hechas aqui, a mano (ninguna de terceros): una casa
//! pequena con lo que se ve en los modelos de verdad (muros extruidos, una
//! puerta como hueco restado, losas, ventanas mapeadas, una de ellas en
//! espejo, una habitacion con un mueble dentro, dos plantas), y un muro en
//! pies.

#![allow(dead_code)]

use std::fmt::Write as _;

/// Un escritor STEP minimo: cada entidad con su numero.
pub struct Paso {
    texto: String,
    n: u32,
}

impl Paso {
    pub fn nuevo() -> Self {
        Paso {
            texto: String::new(),
            n: 0,
        }
    }

    /// Una entidad: devuelve su `#n`.
    pub fn e(&mut self, s: &str) -> String {
        self.n += 1;
        let _ = writeln!(self.texto, "#{}={};", self.n, s);
        format!("#{}", self.n)
    }

    pub fn terminar(self, esquema: &str) -> String {
        format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\n\
FILE_NAME('muestra.ifc','2026-11-09T00:00:00',(''),(''),'pindesk-bim','pruebas','');\n\
FILE_SCHEMA(('{esquema}'));\nENDSEC;\nDATA;\n{}ENDSEC;\nEND-ISO-10303-21;\n",
            self.texto
        )
    }
}

/// Lo comun: unidades, contexto, proyecto, sitio, edificio.
pub struct Base {
    pub ctx: String,
    pub origen: String,
    pub z: String,
    pub x: String,
    pub edificio: String,
    pub lp_edificio: String,
}

pub fn base(p: &mut Paso, unidad: &str, nombre: &str, sitio: [f64; 3]) -> Base {
    let ul = match unidad {
        "mm" => p.e("IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)"),
        "pie" => {
            // Como lo escribe Revit: el pie, definido con el metro.
            let m = p.e("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)");
            let d = p.e("IFCDIMENSIONALEXPONENTS(1,0,0,0,0,0,0)");
            let r = p.e(&format!("IFCMEASUREWITHUNIT(IFCRATIOMEASURE(0.3048),{m})"));
            p.e(&format!(
                "IFCCONVERSIONBASEDUNIT({d},.LENGTHUNIT.,'FOOT',{r})"
            ))
        }
        _ => p.e("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)"),
    };
    let ua = p.e("IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)");
    let unidades = p.e(&format!("IFCUNITASSIGNMENT(({ul},{ua}))"));
    let origen = p.e("IFCCARTESIANPOINT((0.,0.,0.))");
    let z = p.e("IFCDIRECTION((0.,0.,1.))");
    let x = p.e("IFCDIRECTION((1.,0.,0.))");
    let eje = p.e(&format!("IFCAXIS2PLACEMENT3D({origen},{z},{x})"));
    let ctx = p.e(&format!(
        "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,{eje},$)"
    ));
    let proyecto = p.e(&format!(
        "IFCPROJECT('0PinDeskProyecto000001',$,'{nombre}',$,$,$,$,({ctx}),{unidades})"
    ));
    // El sitio, donde diga (un modelo georreferenciado esta a cientos de
    // kilometros del cero).
    let pt_sitio = p.e(&format!(
        "IFCCARTESIANPOINT(({:.1},{:.1},{:.1}))",
        sitio[0], sitio[1], sitio[2]
    ));
    let eje_sitio = p.e(&format!("IFCAXIS2PLACEMENT3D({pt_sitio},{z},{x})"));
    let lp_sitio = p.e(&format!("IFCLOCALPLACEMENT($,{eje_sitio})"));
    let sitio = p.e(&format!(
        "IFCSITE('0PinDeskSitio000000001',$,'Sitio',$,$,{lp_sitio},$,$,.ELEMENT.,$,$,$,$,$)"
    ));
    let lp_edificio = p.e(&format!("IFCLOCALPLACEMENT({lp_sitio},{eje})"));
    let edificio = p.e(&format!(
        "IFCBUILDING('0PinDeskEdificio000001',$,'{nombre}',$,$,{lp_edificio},$,$,.ELEMENT.,$,$,$)"
    ));
    p.e(&format!(
        "IFCRELAGGREGATES('0PinDeskAgrega00000001',$,$,$,{proyecto},({sitio}))"
    ));
    p.e(&format!(
        "IFCRELAGGREGATES('0PinDeskAgrega00000002',$,$,$,{sitio},({edificio}))"
    ));
    Base {
        ctx,
        origen,
        z,
        x,
        edificio,
        lp_edificio,
    }
}

/// Una colocacion en `(x, y, z)` (con su giro en planta si `eje_x` no es X).
pub fn colocar(p: &mut Paso, b: &Base, punto: [f64; 3], eje_x: Option<[f64; 3]>) -> String {
    let pt = p.e(&format!(
        "IFCCARTESIANPOINT(({:.1},{:.1},{:.1}))",
        punto[0], punto[1], punto[2]
    ));
    let x = match eje_x {
        Some(d) => p.e(&format!(
            "IFCDIRECTION(({:.1},{:.1},{:.1}))",
            d[0], d[1], d[2]
        )),
        None => b.x.clone(),
    };
    let ax = p.e(&format!("IFCAXIS2PLACEMENT3D({pt},{},{x})", b.z));
    p.e(&format!("IFCLOCALPLACEMENT({},{ax})", b.lp_edificio))
}

/// Un prisma: un rectangulo de `ancho × fondo` centrado en `(cx, cy)` y
/// extruido `alto` hacia arriba. Devuelve el solido.
pub fn caja(p: &mut Paso, b: &Base, c: [f64; 2], ancho: f64, fondo: f64, alto: f64) -> String {
    let pc = p.e(&format!("IFCCARTESIANPOINT(({:.1},{:.1}))", c[0], c[1]));
    let d2 = p.e("IFCDIRECTION((1.,0.))");
    let a2 = p.e(&format!("IFCAXIS2PLACEMENT2D({pc},{d2})"));
    let perfil = p.e(&format!(
        "IFCRECTANGLEPROFILEDEF(.AREA.,$,{a2},{ancho:.1},{fondo:.1})"
    ));
    let a3 = p.e(&format!("IFCAXIS2PLACEMENT3D({},$,$)", b.origen));
    p.e(&format!(
        "IFCEXTRUDEDAREASOLID({perfil},{a3},{},{alto:.1})",
        b.z
    ))
}

/// La forma de un producto con esos items.
pub fn forma(p: &mut Paso, b: &Base, tipo: &str, items: &[String]) -> String {
    let rep = p.e(&format!(
        "IFCSHAPEREPRESENTATION({},'Body','{tipo}',({}))",
        b.ctx,
        items.join(",")
    ));
    p.e(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,({rep}))"))
}

/// Un GlobalId de prueba (22 caracteres) a partir de un nombre.
pub fn guid(nombre: &str) -> String {
    let mut g: String = nombre
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(22)
        .collect();
    while g.len() < 22 {
        g.push('0');
    }
    g
}

/// **La casa**: dos plantas (planta baja a 0, planta alta a 3 m), en
/// milimetros.
///
/// - Planta baja: cuatro muros de 8 × 6 m (200 de espesor, 2800 de alto),
///   el del sur con una puerta (un `IfcOpeningElement` de 900 × 2100 que se
///   resta); la losa del suelo; una habitacion (`IfcSpace`, que no se
///   dibuja) con una mesa dentro; tres ventanas de la misma forma mapeada
///   en el muro norte, la tercera en espejo.
/// - Planta alta: la cubierta (`IfcRoof`, una losa de 8,4 × 6,4 m).
pub fn casa() -> String {
    casa_en([0.0; 3])
}

/// La casa con su sitio en `sitio` (en milimetros).
pub fn casa_en(sitio: [f64; 3]) -> String {
    let mut p = Paso::nuevo();
    let b = base(&mut p, "mm", "Casa", sitio);
    let eje = p.e(&format!(
        "IFCAXIS2PLACEMENT3D({},{},{})",
        b.origen, b.z, b.x
    ));
    let lp_baja = p.e(&format!("IFCLOCALPLACEMENT({},{eje})", b.lp_edificio));
    let baja = p.e(&format!(
        "IFCBUILDINGSTOREY('{}',$,'Planta baja',$,$,{lp_baja},$,$,.ELEMENT.,0.)",
        guid("PlantaBaja")
    ));
    let pt_alta = p.e("IFCCARTESIANPOINT((0.,0.,3000.))");
    let eje_alta = p.e(&format!("IFCAXIS2PLACEMENT3D({pt_alta},{},{})", b.z, b.x));
    let lp_alta = p.e(&format!("IFCLOCALPLACEMENT({},{eje_alta})", b.lp_edificio));
    let alta = p.e(&format!(
        "IFCBUILDINGSTOREY('{}',$,'Planta alta',$,$,{lp_alta},$,$,.ELEMENT.,3000.)",
        guid("PlantaAlta")
    ));
    p.e(&format!(
        "IFCRELAGGREGATES('{}',$,$,$,{},({baja},{alta}))",
        guid("AgregaPlantas"),
        b.edificio
    ));

    let mut en_baja = Vec::new();
    let mut en_alta = Vec::new();
    // Los muros: (nombre, centro, ancho, fondo).
    let muros = [
        ("Muro sur", [4000.0, 100.0], 8000.0, 200.0),
        ("Muro norte", [4000.0, 5900.0], 8000.0, 200.0),
        ("Muro oeste", [100.0, 3000.0], 200.0, 5600.0),
        ("Muro este", [7900.0, 3000.0], 200.0, 5600.0),
    ];
    let mut muro_sur = String::new();
    for (k, (nombre, c, ancho, fondo)) in muros.iter().enumerate() {
        let lp = colocar(&mut p, &b, [0.0, 0.0, 0.0], None);
        let s = caja(&mut p, &b, *c, *ancho, *fondo, 2800.0);
        let f = forma(&mut p, &b, "SweptSolid", &[s]);
        let m = p.e(&format!(
            "IFCWALL('{}',$,'{nombre}',$,$,{lp},{f},$,.STANDARD.)",
            guid(&format!("Muro{k}"))
        ));
        if k == 0 {
            muro_sur = m.clone();
        }
        en_baja.push(m);
    }
    // La puerta: un hueco de 900 × 2100 en el muro sur, que se resta.
    let lp = colocar(&mut p, &b, [0.0, 0.0, 0.0], None);
    let s = caja(&mut p, &b, [2000.0, 100.0], 900.0, 600.0, 2100.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    let hueco = p.e(&format!(
        "IFCOPENINGELEMENT('{}',$,'Hueco de la puerta',$,$,{lp},{f},$,.OPENING.)",
        guid("HuecoPuerta")
    ));
    p.e(&format!(
        "IFCRELVOIDSELEMENT('{}',$,$,$,{muro_sur},{hueco})",
        guid("VaciaPuerta")
    ));
    // La losa del suelo.
    let lp = colocar(&mut p, &b, [0.0, 0.0, -200.0], None);
    let s = caja(&mut p, &b, [4000.0, 3000.0], 8000.0, 6000.0, 200.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    en_baja.push(p.e(&format!(
        "IFCSLAB('{}',$,'Losa',$,$,{lp},{f},$,.FLOOR.)",
        guid("Losa")
    )));
    // Las ventanas: una forma (1200 × 300 × 1000, asoma del muro) y tres usos; la tercera
    // con el eje X dado la vuelta (un espejo).
    let s = caja(&mut p, &b, [0.0, 0.0], 1200.0, 300.0, 1000.0);
    let rep = p.e(&format!(
        "IFCSHAPEREPRESENTATION({},'Body','SweptSolid',({s}))",
        b.ctx
    ));
    let a0 = p.e(&format!("IFCAXIS2PLACEMENT3D({},$,$)", b.origen));
    let mapa = p.e(&format!("IFCREPRESENTATIONMAP({a0},{rep})"));
    for (k, (x, espejo)) in [(2000.0, false), (4000.0, false), (6000.0, true)]
        .into_iter()
        .enumerate()
    {
        let lp = colocar(&mut p, &b, [x, 5900.0, 1000.0], None);
        let eje1 = if espejo {
            p.e("IFCDIRECTION((-1.,0.,0.))")
        } else {
            p.e("IFCDIRECTION((1.,0.,0.))")
        };
        let eje2 = p.e("IFCDIRECTION((0.,1.,0.))");
        let op = p.e(&format!(
            "IFCCARTESIANTRANSFORMATIONOPERATOR3D({eje1},{eje2},{},1.,$)",
            b.origen
        ));
        let item = p.e(&format!("IFCMAPPEDITEM({mapa},{op})"));
        let f = forma(&mut p, &b, "MappedRepresentation", &[item]);
        en_baja.push(p.e(&format!(
            "IFCWINDOW('{}',$,'Ventana {}',$,$,{lp},{f},$,1000.,1200.,.WINDOW.,.NOTDEFINED.,$)",
            guid(&format!("Ventana{k}")),
            k + 1
        )));
    }
    // La habitacion (no se dibuja) y una mesa dentro.
    let lp = colocar(&mut p, &b, [0.0, 0.0, 0.0], None);
    let s = caja(&mut p, &b, [4000.0, 3000.0], 7600.0, 5600.0, 2800.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    let sala = p.e(&format!(
        "IFCSPACE('{}',$,'Sala',$,$,{lp},{f},$,.ELEMENT.,.INTERNAL.,$)",
        guid("Sala")
    ));
    p.e(&format!(
        "IFCRELAGGREGATES('{}',$,$,$,{baja},({sala}))",
        guid("AgregaSala")
    ));
    let lp = colocar(&mut p, &b, [0.0, 0.0, 0.0], None);
    let s = caja(&mut p, &b, [4000.0, 3000.0], 1800.0, 900.0, 750.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    let mesa = p.e(&format!(
        "IFCFURNITURE('{}',$,'Mesa',$,$,{lp},{f},$,$)",
        guid("Mesa")
    ));
    p.e(&format!(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',$,$,$,({mesa}),{sala})",
        guid("ContieneSala")
    ));
    // La cubierta, en la planta alta.
    let lp = colocar(&mut p, &b, [0.0, 0.0, 2800.0], None);
    let s = caja(&mut p, &b, [4000.0, 3000.0], 8400.0, 6400.0, 200.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    en_alta.push(p.e(&format!(
        "IFCROOF('{}',$,'Cubierta',$,$,{lp},{f},$,.FLAT_ROOF.)",
        guid("Cubierta")
    )));
    p.e(&format!(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',$,$,$,({}),{baja})",
        guid("ContieneBaja"),
        en_baja.join(",")
    ));
    p.e(&format!(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',$,$,$,({}),{alta})",
        guid("ContieneAlta"),
        en_alta.join(",")
    ));
    p.terminar("IFC4")
}

/// **Un muro en pies** (como exporta Revit en un proyecto imperial): 10 pies
/// de largo, 1 de espesor y 9 de alto, en la planta «Level 2» a 10 pies.
pub fn muro_en_pies() -> String {
    let mut p = Paso::nuevo();
    let b = base(&mut p, "pie", "Duplex", [0.0; 3]);
    let pt = p.e("IFCCARTESIANPOINT((0.,0.,10.))");
    let eje = p.e(&format!("IFCAXIS2PLACEMENT3D({pt},{},{})", b.z, b.x));
    let lp_planta = p.e(&format!("IFCLOCALPLACEMENT({},{eje})", b.lp_edificio));
    let planta = p.e(&format!(
        "IFCBUILDINGSTOREY('{}',$,'Level 2',$,$,{lp_planta},$,$,.ELEMENT.,10.)",
        guid("Level2")
    ));
    p.e(&format!(
        "IFCRELAGGREGATES('{}',$,$,$,{},({planta}))",
        guid("AgregaLevel"),
        b.edificio
    ));
    let pt = p.e(&format!(
        "IFCAXIS2PLACEMENT3D({},{},{})",
        b.origen, b.z, b.x
    ));
    let lp = p.e(&format!("IFCLOCALPLACEMENT({lp_planta},{pt})"));
    let s = caja(&mut p, &b, [5.0, 0.5], 10.0, 1.0, 9.0);
    let f = forma(&mut p, &b, "SweptSolid", &[s]);
    let muro = p.e(&format!(
        "IFCWALL('{}',$,'Basic Wall',$,$,{lp},{f},$,.STANDARD.)",
        guid("MuroPies")
    ));
    p.e(&format!(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE('{}',$,$,$,({muro}),{planta})",
        guid("ContienePies")
    ));
    p.terminar("IFC2X3")
}
