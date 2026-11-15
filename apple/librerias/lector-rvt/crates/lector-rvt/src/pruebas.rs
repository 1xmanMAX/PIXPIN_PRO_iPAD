//! Pruebas: un Revit sintetico armado aqui (un escritor CFB minimo),
//! mutaciones al azar sobre el y sobre las muestras reales si las hay, y la
//! prueba de carpeta (`LECTOR_RVT_CARPETA`, ignorada por defecto).

use super::*;
use crate::sintetico::{construir_cfb, revit_sintetico};

fn gzip(datos: &[u8]) -> Vec<u8> {
    crate::sintetico::gzip(datos)
}

// ----------------------------------------------------------------- pruebas

#[test]
fn lee_el_sintetico() {
    let r = Revit::abrir_bytes(revit_sintetico()).unwrap();
    let i = r.info();
    assert_eq!(i.version, 2024);
    assert_eq!(i.build.as_deref(), Some("20230308_1635(x64)"));
    assert_eq!(i.compartido, Some(true));
    assert_eq!(i.usuario.as_deref(), Some("max"));
    assert_eq!(i.idioma.as_deref(), Some("ESP"));
    assert_eq!(i.incrementos, Some(7));
    assert_eq!(i.propiedad("Author"), Some("Autodesk Revit"));
    assert_eq!(r.tipo(), TipoDocumento::Familia);
    let f = r.familia().unwrap();
    assert_eq!(f.titulo.as_deref(), Some("mesa"));
    assert_eq!(f.omniclass.as_deref(), Some("23.40.20.14.17"));
    assert_eq!(f.categoria_revit.as_deref(), Some("Furniture"));
    assert_eq!(
        f.parametro("OmniClass Number").unwrap().valor,
        "23.40.20.14.17"
    );
    let fam = f.familia.as_ref().unwrap();
    assert_eq!(fam.tipos[0].parametros[0].unidades.as_deref(), Some("mm"));

    let m = r.miniatura().unwrap().unwrap();
    assert_eq!((m.ancho, m.alto, m.completo), (16, 9, true));
    assert!(m.png.starts_with(&vista_previa::FIRMA_PNG) && m.png.ends_with(b"IEND\0\0\0\0"));

    let p = r.particiones();
    assert_eq!(
        p.iter().map(|x| x.numero).collect::<Vec<_>>(),
        vec![67, 100]
    );
    let ix = r.indexar_particiones().unwrap();
    assert_eq!(ix[0].miembros, 3);
    assert_eq!(ix[0].inflado, 70_000 + 15 + 200_000);
    let d = r.inflar_flujo("Partitions/67").unwrap();
    assert_eq!(d.fines, vec![70_000, 70_015, 270_015]);

    let t = r.elementos().unwrap();
    assert_eq!(t.registro, 40);
    assert_eq!(t.elementos.len(), 3);
    assert_eq!(t.buscar(20).unwrap().dueno, Some(7));

    let e = r.esquema().unwrap();
    assert_eq!(e.por_nombre("Plane").unwrap().etiqueta, 13);
    assert_eq!(e.parada, None);
    assert_eq!(r.subproyectos().unwrap(), vec!["Workset 1".to_string()]);
    assert!(r.niveles().unwrap().is_empty());
    let _ = r.resumen();
}

#[test]
fn no_es_revit() {
    assert_eq!(Revit::abrir_bytes(vec![]).unwrap_err(), Error::NoEsCfb);
    assert_eq!(
        Revit::abrir_bytes(b"PK\x03\x04hola".to_vec()).unwrap_err(),
        Error::NoEsCfb
    );
    let otro = construir_cfb(&[("WordDocument", vec![1, 2, 3])]);
    assert_eq!(Revit::abrir_bytes(otro).unwrap_err(), Error::NoEsRevit);
}

#[test]
fn flujo_grande_en_varios_tramos() {
    let datos: Vec<u8> = (0..300_000u32).map(|x| (x * 7 % 256) as u8).collect();
    let b = construir_cfb(&[
        ("BasicFileInfo", vec![0; 10]),
        ("Partitions/1", datos.clone()),
    ]);
    let r = Revit::abrir_bytes(b).unwrap();
    assert_eq!(r.leer_flujo("Partitions/1").unwrap(), datos);
    assert_eq!(r.leer_flujo("partitions/1").unwrap(), datos);
}

/// Generador sin dependencias (xorshift), con semilla fija: repetible.
struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn hasta(&mut self, n: usize) -> usize {
        (self.sig() % n.max(1) as u64) as usize
    }
}

/// Topes chicos: una mutacion no puede pedir gigas.
fn limites_chicos() -> Limites {
    Limites {
        max_archivo: 64 << 20,
        max_metadatos: 1 << 20,
        max_flujo: 32 << 20,
        max_miembro: 8 << 20,
        max_inflado: 32 << 20,
        max_entradas: 10_000,
        max_elementos: 1_000_000,
        hilos: 2,
        en_corriente: false,
    }
}

/// El modelo, la geometria y la escena con cada particion leida en
/// corriente (`Limites::en_corriente`).
fn en_corriente(b: Vec<u8>, base: Limites) -> Option<Revit> {
    Revit::abrir_bytes_con(
        b,
        Limites {
            en_corriente: true,
            ..base
        },
    )
    .ok()
}

/// Todo lo que la API sabe hacer, sin mirar el resultado: no debe entrar en panico.
pub(crate) fn ejercitar(b: Vec<u8>) {
    if let Some(r) = en_corriente(b.clone(), limites_chicos()) {
        let _ = r.modelo();
        let _ = r.geometria(geometria::Detalle::Bajo);
        let _ = r.escena(geometria::Detalle::Bajo);
    }
    let Ok(r) = Revit::abrir_bytes_con(b, limites_chicos()) else {
        return;
    };
    let _ = r.resumen();
    let _ = r.miniatura();
    let _ = r.indexar_particiones();
    let _ = r.elementos();
    let _ = r.esquema();
    let _ = r.subproyectos();
    let _ = r.niveles();
    for f in r.flujos().to_vec() {
        let _ = r.inflar_flujo(&f.ruta);
    }
    let _ = r.modelo();
    if let Ok(g) = r.geometria(geometria::Detalle::Bajo) {
        let _ = geometria::buffer::serializar(&g, &|_| true);
        for id in g.elementos.keys() {
            let _ = g.mundo(*id);
        }
    }
    let _ = r.a_ifc(geometria::Detalle::Bajo);
    let _ = r.escena(geometria::Detalle::Bajo);
}

fn mutar(base: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut b = base.to_vec();
    if b.len() < 8 {
        b.push(az.sig() as u8);
        return b;
    }
    match az.hasta(6) {
        0 => {
            // Bytes sueltos al azar.
            for _ in 0..1 + az.hasta(16) {
                let i = az.hasta(b.len());
                b[i] = az.sig() as u8;
            }
        }
        1 => b.truncate(az.hasta(b.len())),
        2 => {
            // Un u32 «interesante» en cualquier lado (sectores, largos, contadores).
            let i = az.hasta(b.len().saturating_sub(4));
            let v = [
                0u32,
                1,
                0x7FFF_FFFF,
                0xFFFF_FFFA,
                0xFFFF_FFFE,
                0xFFFF_FFFF,
                4096,
                0x8000_0000,
            ][az.hasta(8)];
            b[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        3 => {
            // La cabecera CFB.
            let i = az.hasta(512.min(b.len()));
            b[i] = az.sig() as u8;
        }
        4 => {
            // Copiar un trozo encima de otro (cadenas cruzadas, ciclos).
            let n = 1 + az.hasta(64.min(b.len() / 2));
            let de = az.hasta(b.len().saturating_sub(n));
            let a = az.hasta(b.len().saturating_sub(n));
            let t = b[de..de + n].to_vec();
            b[a..a + n].copy_from_slice(&t);
        }
        _ => {
            let i = az.hasta(b.len());
            b.insert(i, az.sig() as u8);
        }
    }
    b
}

#[test]
fn modelo_de_punta_a_punta() {
    let r = Revit::abrir_bytes(crate::sintetico::modelo_sintetico()).unwrap();
    assert_eq!(r.info().version, 2024);
    // El grafo: cabeceras y cuerpos leidos enteros.
    let e = r.esquema().unwrap();
    assert_eq!(e.parada, None);
    assert_eq!(e.por_nombre("EdgePnt").unwrap().etiqueta, 28);
    let reglas = grafo::reglas(&e, 2024).unwrap();
    let d = r.inflar_flujo("Partitions/5").unwrap().datos;
    let t = grafo::cadena::recorrer(&d, &reglas, 100);
    assert_eq!(t.len(), 5);
    let mut planos = grafo::objeto::Planos::para(&e);
    for x in &t {
        let l = grafo::leer_tramo(&d, x, &e, &mut planos).unwrap();
        assert!(!grafo::texto::arbol(&l, &e, Default::default()).is_empty());
    }
    // El modelo.
    let m = r.modelo().unwrap();
    assert_eq!(m.elementos.len(), 2);
    assert_eq!(m.estadistica.registros_fallidos, 0);
    let n = &m.niveles[0];
    assert_eq!(
        (n.id, n.nombre.as_str(), n.cota_pies),
        (100, "Nivel 1", 10.0)
    );
    let muro = m.elemento(200).unwrap();
    assert_eq!(muro.clase, "SWall");
    assert_eq!(muro.categoria_nombre.as_deref(), Some("OST_Walls"));
    assert_eq!((muro.nivel, muro.fase_creada), (Some(100), Some(3)));
    assert_eq!(muro.caja, Some([0.0, 0.0, 0.0, 4.0, 4.0, 0.0]));
    let p = &muro.parametros[0];
    assert_eq!((p.id, p.nombre.as_deref()), (-1_001_300, Some("Height")));
    assert_eq!(p.valor, parametros::ValorParametro::Real(3.5));
    // La geometria: la cara de 4 x 4 en dos triangulos.
    let g = r.geometria(geometria::Detalle::Medio).unwrap();
    let w = g.mundo(200);
    assert_eq!(w.triangulos(), 2);
    assert_eq!(w.caja(), Some([0.0, 0.0, 0.0, 4.0, 4.0, 0.0]));
    let b = geometria::buffer::serializar(&g, &|_| true);
    assert_eq!(&b[..4], geometria::buffer::MAGIA);
    // El IFC.
    let (ifc, res) = r.a_ifc(geometria::Detalle::Medio).unwrap();
    assert!(ifc.starts_with("ISO-10303-21;") && ifc.ends_with("END-ISO-10303-21;\n"));
    assert!(ifc.contains("FILE_SCHEMA(('IFC4'));"));
    assert_eq!(res.productos, 1);
    assert_eq!(res.por_clase.get("IFCWALL"), Some(&1));
    assert!(ifc.contains("IFCBUILDINGSTOREY(") && ifc.contains("'Nivel 1'"));
    assert!(ifc.contains(",'200',$);") || ifc.contains(",'200',$)"));
    assert!(ifc.contains("IFCPROPERTYSINGLEVALUE('Height',$,IFCREAL(3.5),$)"));
    // Lo que usa quien dibuja sin pasar por el IFC (PinDesk): la misma
    // clase, el mismo nombre y los mismos GlobalId que el IFC.
    assert!(ifc::exportable(muro));
    assert_eq!(ifc::clase_ifc(muro), "IFCWALL");
    assert!(!ifc::es_ejemplar_simple(&g, 200));
    let n = ifc::nombres(muro, &|id| m.elemento(id));
    assert_eq!(n.nombre, format!("{}:200", n.objeto));
    let semilla = r.info().guid.clone().unwrap_or_default();
    assert!(ifc.contains(&format!(
        "IFCWALL('{}',",
        ifc::global_id(&semilla, "elemento-200")
    )));
    assert!(ifc.contains(&format!(
        "IFCBUILDINGSTOREY('{}',",
        ifc::global_id(&semilla, "nivel-100")
    )));
    // Caso negativo: otra clave, otro GlobalId.
    assert_ne!(
        ifc::global_id(&semilla, "elemento-200"),
        ifc::global_id("otro", "elemento-200")
    );
    assert!(crate::version_soportada(2024) && !crate::version_soportada(2013));
    assert!(!crate::version_soportada(0));
    // La escena (el camino directo de un visor): el mismo muro, con la
    // clase como la escribe el esquema, en metros y con su planta.
    let escena = r.escena(geometria::Detalle::Medio).unwrap();
    assert_eq!(escena.niveles.len(), 1);
    assert_eq!(escena.niveles[0].nombre, "Nivel 1");
    assert!((escena.niveles[0].cota - 3.048).abs() < 1e-9);
    assert_eq!(escena.elementos.len(), 1);
    let x = &escena.elementos[0];
    assert_eq!((x.id, x.clase_ifc, x.nivel), (200, "IfcWall", Some(0)));
    assert_eq!(x.categoria.as_deref(), Some("OST_Walls"));
    assert_eq!(x.nombre, n.nombre);
    assert_eq!(x.global_id, ifc::global_id(&semilla, "elemento-200"));
    assert_eq!(x.triangulos(), 2);
    assert_eq!(escena.triangulos, 2);
    let caja = x.piezas[0]
        .posiciones
        .iter()
        .fold([f32::MAX, f32::MIN], |c, p| {
            [c[0].min(p[0]), c[1].max(p[0])]
        });
    assert!((caja[0] - 0.0).abs() < 1e-6 && (caja[1] - 1.2192).abs() < 1e-5);
    assert_eq!(x.piezas[0].color[3], 1.0);
    // El bufer de la escena: marca, version, un nivel, un elemento.
    let b = crate::escena::serializar(&escena);
    assert_eq!(&b[..4], crate::escena::MAGIA);
    assert_eq!(u32::from_le_bytes([b[4], b[5], b[6], b[7]]), 1);
    assert_eq!(u32::from_le_bytes([b[8], b[9], b[10], b[11]]), 1);
    assert_eq!(u32::from_le_bytes([b[12], b[13], b[14], b[15]]), 100);
    assert!(b.windows(7).any(|w| w == b"IfcWall"));
    // Sus aristas: el contorno del rectangulo, sin la diagonal.
    assert_eq!(x.aristas(30.0).len(), 4);
}

/// Un Revit anterior a 2016 (su esquema no tiene `ElementHeader`): el
/// error del modelo dice la version, no «formato no reconocido».
#[test]
fn una_version_vieja_lo_dice() {
    let e = crate::Error::VersionNoSoportada(2013);
    assert_eq!(e.codigo(), 11);
    assert!(e.to_string().contains("2013") && e.to_string().contains("2016"));
}

/// Leida en corriente, una particion da el mismo modelo, la misma
/// geometria y la misma escena que leida entera.
#[test]
fn en_corriente_da_lo_mismo() {
    for b in [
        crate::sintetico::modelo_sintetico(),
        crate::sintetico::modelo_sintetico_n(300, 6),
        crate::sintetico::modelo_sintetico_n(3000, 2),
    ] {
        let entero = Revit::abrir_bytes(b.clone()).unwrap();
        let corriente = en_corriente(b, Limites::default()).unwrap();
        let m = entero.modelo().unwrap();
        assert!(!m.elementos.is_empty());
        assert!(corriente.modelo().unwrap() == m);
        let g = entero.geometria(geometria::Detalle::Medio).unwrap();
        assert!(corriente.geometria(geometria::Detalle::Medio).unwrap() == g);
        assert!(
            corriente.escena(geometria::Detalle::Medio).unwrap()
                == entero.escena(geometria::Detalle::Medio).unwrap()
        );
        assert!(
            corriente.a_ifc(geometria::Detalle::Bajo).unwrap()
                == entero.a_ifc(geometria::Detalle::Bajo).unwrap()
        );
    }
}

#[test]
fn mutaciones_del_modelo_sintetico() {
    let base = crate::sintetico::modelo_sintetico();
    let mut az = Azar(0x5151_2026);
    for _ in 0..1500 {
        ejercitar(mutar(&base, &mut az));
    }
}

#[test]
fn mutaciones_del_grafo() {
    // Mutar la particion y el esquema ya descomprimidos y leer todo el grafo.
    let r = Revit::abrir_bytes(crate::sintetico::modelo_sintetico()).unwrap();
    let d = r.inflar_flujo("Partitions/5").unwrap().datos;
    let f = r.inflar_flujo("Formats/Latest").unwrap().datos;
    let mut az = Azar(7);
    for k in 0..1500 {
        let (dd, ff) = if k % 3 == 0 {
            (d.clone(), mutar(&f, &mut az))
        } else {
            (mutar(&d, &mut az), f.clone())
        };
        let e = esquema::leer(&ff);
        let Some(reglas) = grafo::reglas(&e, 2024) else {
            continue;
        };
        let mut planos = grafo::objeto::Planos::para(&e);
        for t in grafo::cadena::recorrer(&dd, &reglas, 1000) {
            let (l, _) = grafo::leer_tramo_parcial(&dd, &t, &e, &mut planos);
            let a = grafo::Acceso::nuevo(&l, &e);
            let _ = elementos::extraer(t.id as u32, 5, Some(&a), Some(&a));
            let _ = geometria::de_grafico(&a, geometria::Detalle::Alto);
            let _ = grafo::texto::arbol(&l, &e, Default::default());
        }
    }
}

#[test]
fn mutaciones_del_sintetico() {
    let base = revit_sintetico();
    let mut az = Azar(0x9E37_79B9_7F4A_7C15);
    for _ in 0..4000 {
        ejercitar(mutar(&base, &mut az));
    }
}

#[test]
fn mutaciones_de_cada_flujo_comprimido() {
    // Mutar dentro de los datos comprimidos (no del contenedor).
    let base = revit_sintetico();
    let r = Revit::abrir_bytes(base).unwrap();
    let mut az = Azar(42);
    for ruta in [
        "Global/ElemTable",
        "Partitions/67",
        "Formats/Latest",
        "Global/PartitionTable",
    ] {
        let d = r.inflar_flujo(ruta).unwrap().datos;
        for _ in 0..300 {
            let m = mutar(&d, &mut az);
            let _ = elementos::leer(&m, 2024, 1_000_000);
            let _ = esquema::leer(&m);
            let _ = particiones::cadenas_utf16(&m, 1);
            let mut v = niveles::Busqueda::default();
            niveles::buscar_en(&m, 2024, 13, &[0u32, 7, 20].into_iter().collect(), &mut v);
            let _ = v.niveles();
            let mut g = gzip(&m);
            let i = az.hasta(g.len());
            g[i] ^= 0x55;
            let _ = inflar::inflar_todo(&g, 1 << 20, 1 << 22);
        }
    }
    for _ in 0..500 {
        let mut x = vec![0u8; az.hasta(400)];
        x.iter_mut().for_each(|b| *b = az.sig() as u8);
        let _ = info::leer(&x);
        let _ = atom::leer(&x);
        let _ = zip::primera_entrada(&x, 1 << 20);
        let _ = vista_previa::buscar(&x);
        let _ = xml::leer(&String::from_utf8_lossy(&x));
    }
}

fn carpeta() -> Option<std::path::PathBuf> {
    std::env::var_os("LECTOR_RVT_CARPETA").map(Into::into)
}

fn archivos(c: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(c)
        .map(|r| r.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.retain(|p| {
        matches!(
            p.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("rvt" | "rfa" | "rte" | "rft")
        )
    });
    v.sort();
    v
}

/// `LECTOR_RVT_CARPETA=/ruta/a/muestras cargo test --release -- --ignored carpeta`
#[test]
#[ignore = "necesita LECTOR_RVT_CARPETA con archivos de Revit"]
fn carpeta_de_muestras() {
    let Some(c) = carpeta() else {
        eprintln!("sin LECTOR_RVT_CARPETA: nada que probar");
        return;
    };
    let lista = archivos(&c);
    assert!(!lista.is_empty(), "la carpeta no tiene .rvt/.rfa");
    for p in lista {
        let t = std::time::Instant::now();
        let r = Revit::abrir_archivo(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let abrir = t.elapsed();
        assert!(r.info().version >= 2010, "{}: sin version", p.display());
        assert!(r.info().build.is_some(), "{}: sin build", p.display());
        assert!(
            r.info().compartido.is_some(),
            "{}: sin worksharing",
            p.display()
        );
        // Algunos archivos no traen miniatura (rst_basic de 2020); si trae, entera.
        let m = r.miniatura().unwrap();
        assert!(
            m.as_ref().is_none_or(|m| m.completo),
            "{}: miniatura cortada",
            p.display()
        );
        let e = r.elementos().unwrap();
        let ix = r.indexar_particiones().unwrap();
        let n = r.niveles().unwrap();
        // Un Revit anterior a los que se leen: el nivel 1 si (lo de arriba);
        // el modelo, la geometria, la escena y el IFC lo dicen con su error.
        if !crate::version_soportada(r.info().version) {
            let v = r.info().version;
            assert_eq!(r.modelo().err(), Some(crate::Error::VersionNoSoportada(v)));
            assert!(r.geometria(geometria::Detalle::Bajo).is_err());
            assert!(r.escena(geometria::Detalle::Bajo).is_err());
            assert!(r.a_ifc(geometria::Detalle::Bajo).is_err());
            eprintln!("{}: Revit {v}, solo el nivel 1", p.display());
            continue;
        }
        // El grafo, el modelo, la geometria y el IFC.
        let t2 = std::time::Instant::now();
        let md = r
            .modelo()
            .unwrap_or_else(|e| panic!("{}: modelo: {e}", p.display()));
        let leidos = md.estadistica.registros_leidos.max(1);
        assert!(
            md.estadistica.registros_fallidos * 100 <= leidos * 3,
            "{}: mas del 3 % de los registros sin leer enteros",
            p.display()
        );
        let g = r.geometria(geometria::Detalle::Medio).unwrap();
        let (ifc, res) = r.a_ifc(geometria::Detalle::Bajo).unwrap();
        assert!(ifc.ends_with("END-ISO-10303-21;\n"));
        // La escena: cada pieza con sus indices dentro de sus puntos, puntos
        // finitos y los tramos de material de cada malla, cuadrados.
        let esc = r.escena(geometria::Detalle::Bajo).unwrap();
        for x in &esc.elementos {
            assert!(x.clase_ifc.starts_with("Ifc") && !x.global_id.is_empty());
            assert!(x.nivel.is_none_or(|k| k < esc.niveles.len()));
            for pz in &x.piezas {
                let nv = pz.posiciones.len() as u32;
                assert!(pz.indices.len() % 3 == 0 && pz.indices.iter().all(|i| *i < nv));
                assert!(pz.posiciones.iter().flatten().all(|c| c.is_finite()));
            }
        }
        // Los triangulos de cada cara suman el area de su contorno menos
        // sus agujeros: ni cuñas atravesando una losa ni trozos sin cara
        // (se admite una de cada mil: contornos que ya vienen pisandose).
        let (caras, descuadradas) = g.elementos.values().fold((0, 0), |a, gg| {
            (a.0 + gg.caras, a.1 + gg.caras_descuadradas)
        });
        assert!(
            descuadradas * 1000 <= caras,
            "{}: {descuadradas} caras descuadradas de {caras}",
            p.display()
        );
        for gg in g.elementos.values() {
            let tramos: u32 = gg.malla.materiales.iter().map(|t| t.triangulos).sum();
            assert_eq!(tramos as usize, gg.malla.triangulos(), "{}", p.display());
        }
        assert!(
            crate::escena::serializar(&esc).len() > 16,
            "{}",
            p.display()
        );
        eprintln!(
            "{}: Revit {} abrir {:?} total {:?} · {} elementos · {} particiones · {} niveles · modelo+geometria+ifc+escena {:?}: {} elementos, {} fallidos, {} con geometria, {} triangulos, {} productos IFC, {} en la escena ({} triangulos)",
            p.file_name().unwrap_or_default().to_string_lossy(),
            r.info().version,
            abrir,
            t.elapsed(),
            e.elementos.len(),
            ix.len(),
            n.len(),
            t2.elapsed(),
            md.elementos.len(),
            md.estadistica.registros_fallidos,
            g.elementos.len(),
            g.triangulos(),
            res.productos,
            esc.elementos.len(),
            esc.triangulos
        );
    }
}

/// Mutaciones sobre las muestras reales (si hay carpeta): 200 por archivo.
#[test]
#[ignore = "necesita LECTOR_RVT_CARPETA con archivos de Revit"]
fn carpeta_mutaciones() {
    let Some(c) = carpeta() else { return };
    let mut az = Azar(7);
    for p in archivos(&c) {
        let b = std::fs::read(&p).unwrap();
        if b.len() > 4 << 20 {
            continue; // los grandes, en la de carpeta: aqui solo los chicos
        }
        for _ in 0..200 {
            ejercitar(mutar(&b, &mut az));
        }
    }
}

/// El documento de cada particion, descomprimido solo hasta donde termina
/// ([`Revit::inflar_documento`]): es el principio del flujo entero y da los
/// mismos registros del documento 0. Y dice cuanto se ahorra.
/// `LECTOR_RVT_CARPETA=/ruta/a/muestras cargo test --release -- --ignored carpeta_documento`
#[test]
#[ignore = "necesita LECTOR_RVT_CARPETA con archivos de Revit"]
fn carpeta_documento_sin_las_familias() {
    use crate::grafo::cadena;
    let Some(c) = carpeta() else {
        eprintln!("sin LECTOR_RVT_CARPETA: nada que probar");
        return;
    };
    let (mut entero, mut recortado) = (0usize, 0usize);
    for p in archivos(&c) {
        let r = Revit::abrir_archivo(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let Ok(e) = r.esquema() else { continue };
        let Some(reglas) = crate::grafo::reglas(&e, r.info().version) else {
            continue;
        };
        for parte in r.particiones() {
            let todo = r.inflar_flujo(&parte.ruta).unwrap().datos;
            let doc = r.inflar_documento(&parte.ruta, &reglas).unwrap().datos;
            assert!(
                todo.starts_with(&doc),
                "{} {}: no es el principio del flujo",
                p.display(),
                parte.ruta
            );
            let del_0 = |d: &[u8]| -> Vec<cadena::Tramo> {
                cadena::recorrer(d, &reglas, usize::MAX)
                    .into_iter()
                    .filter(|t| t.documento == 0)
                    .collect()
            };
            assert!(
                del_0(&todo) == del_0(&doc),
                "{} {}: otros registros",
                p.display(),
                parte.ruta
            );
            entero += todo.len();
            recortado += doc.len();
            eprintln!(
                "{} {}: {} -> {} KB",
                p.file_name().unwrap_or_default().to_string_lossy(),
                parte.ruta,
                todo.len() / 1000,
                doc.len() / 1000
            );
        }
    }
    eprintln!(
        "en total {} -> {} MB",
        entero / 1_000_000,
        recortado / 1_000_000
    );
}

/// Con cada particion leida en corriente (`Limites::en_corriente`, lo del
/// telefono), cada archivo da el mismo modelo y la misma geometria que con
/// la particion entera en memoria.
/// `LECTOR_RVT_CARPETA=/ruta/a/muestras cargo test --release -- --ignored carpeta_en_corriente`
#[test]
#[ignore = "necesita LECTOR_RVT_CARPETA con archivos de Revit"]
fn carpeta_en_corriente_da_lo_mismo() {
    let Some(c) = carpeta() else {
        eprintln!("sin LECTOR_RVT_CARPETA: nada que probar");
        return;
    };
    for p in archivos(&c) {
        let abrir = |en_corriente: bool| {
            Revit::abrir_archivo_con(
                &p,
                Limites {
                    en_corriente,
                    ..Default::default()
                },
            )
            .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        };
        let (entero, corriente) = (abrir(false), abrir(true));
        if !crate::version_soportada(entero.info().version) {
            continue;
        }
        let t = std::time::Instant::now();
        let m = entero.modelo().unwrap();
        let t_entero = t.elapsed();
        let t = std::time::Instant::now();
        let mc = corriente.modelo().unwrap();
        let t_corriente = t.elapsed();
        if mc != m {
            eprintln!("{:?} / {:?}", m.estadistica, mc.estadistica);
            eprintln!("elementos {} / {}", m.elementos.len(), mc.elementos.len());
            for (a, b) in m.elementos.iter().zip(&mc.elementos) {
                if a != b {
                    eprintln!("entero    {a:?}\ncorriente {b:?}");
                    break;
                }
            }
            eprintln!(
                "definiciones {} materiales {} estilos {} vistas {} hojas {} niveles {} fases {} familias {}",
                m.definiciones == mc.definiciones,
                m.materiales == mc.materiales,
                m.estilos == mc.estilos,
                m.vistas == mc.vistas,
                m.hojas == mc.hojas,
                m.niveles == mc.niveles,
                m.fases == mc.fases,
                m.familias == mc.familias
            );
            panic!("{}: otro modelo", p.display());
        }
        drop((m, mc));
        let g = entero.geometria(geometria::Detalle::Bajo).unwrap();
        assert!(
            corriente.geometria(geometria::Detalle::Bajo).unwrap() == g,
            "{}: otra geometria",
            p.display()
        );
        eprintln!(
            "{}: igual (modelo en {t_entero:?} entero y {t_corriente:?} en corriente)",
            p.file_name().unwrap_or_default().to_string_lossy()
        );
    }
}

/// **Los datos del proyecto, las hojas y las revisiones** de las muestras de
/// Autodesk de 2024 (lo que dicen de verdad esos archivos, mirado en Revit):
/// cada campo que se saca, con su valor.
/// `LECTOR_RVT_CARPETA=/ruta/a/muestras cargo test --release -- --ignored carpeta_datos_del_proyecto`
#[test]
#[ignore = "necesita LECTOR_RVT_CARPETA con las muestras de Autodesk de 2024"]
fn carpeta_datos_del_proyecto() {
    let Some(c) = carpeta() else {
        eprintln!("sin LECTOR_RVT_CARPETA: nada que probar");
        return;
    };
    let abrir = |nombre: &str| {
        let p = c.join(nombre);
        p.is_file().then(|| {
            Revit::abrir_archivo_con(
                &p,
                Limites {
                    en_corriente: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .modelo()
            .unwrap()
        })
    };
    let s = |x: &Option<String>| x.clone().unwrap_or_default();
    let mut probadas = 0;
    if let Some(m) = abrir("Snowdon_Towers_Sample_Architectural.rvt") {
        probadas += 1;
        let p = m.proyecto.as_ref().expect("sin datos del proyecto");
        assert_eq!(s(&p.nombre), "Snowdon Towers");
        assert_eq!(s(&p.numero), "7765328-33-A");
        assert_eq!(s(&p.cliente), "Autodesk");
        assert!(s(&p.direccion).starts_with("43 Market ST"));
        assert_eq!(s(&p.estado), "Construction Documents");
        assert_eq!(s(&p.fecha_emision), "6/1/2023");
        assert_eq!(s(&p.autor), "Autodesk");
        assert_eq!(s(&p.edificio), "Snowdon Towers");
        // Las revisiones, en su orden.
        let r: Vec<(i64, String, String)> = m
            .revisiones
            .iter()
            .map(|r| (r.secuencia.unwrap_or(0), s(&r.fecha), s(&r.descripcion)))
            .collect();
        assert_eq!(r[0], (1, "5/1/2023".into(), "Schematic Design".into()));
        assert_eq!(r[1], (2, "6/1/2023".into(), "Not For Construction".into()));
        // La hoja A101 con su cajetin y su revision.
        let h = m
            .hojas
            .iter()
            .find(|h| h.numero.as_deref() == Some("A101"))
            .expect("sin la hoja A101");
        assert_eq!(h.nombre, "First Floor Plan");
        assert_eq!(s(&h.cajetin.dibujado_por), "APF");
        assert_eq!(s(&h.cajetin.comprobado_por), "ADSK");
        assert_eq!(s(&h.cajetin.disenado_por), "EO");
        assert_eq!(s(&h.cajetin.fecha_emision), "08/28/22");
        assert_eq!(h.cajetin.revisiones, vec![m.revisiones[1].id]);
        assert_eq!(h.ventanas.len(), 1);
        assert!(m.hojas.iter().filter(|h| h.numero.is_some()).count() >= 50);
        // Los parametros integrados con su nombre: la marca («Mark») de
        // luminarias, aparatos y ventanas, y la resistencia al fuego de
        // los tipos de puerta y de muro.
        let con = |nombre: &str| {
            m.elementos
                .iter()
                .filter(|e| {
                    e.parametros
                        .iter()
                        .any(|p| p.nombre.as_deref() == Some(nombre))
                })
                .count()
        };
        assert!(con("Mark") > 500, "con marca: {}", con("Mark"));
        assert!(con("Fire Rating") > 50 && con("Assembly Code") > 300);
    }
    if let Some(m) = abrir("racbasicsampleproject.rvt") {
        probadas += 1;
        let p = m.proyecto.as_ref().expect("sin datos del proyecto");
        assert_eq!(s(&p.nombre), "Sample House");
        assert_eq!(s(&p.numero), "001-00");
        assert_eq!(s(&p.autor), "Samuel Macalister");
        assert_eq!(s(&p.organizacion), "Autodesk");
        let h: Vec<(String, &str)> = m
            .hojas
            .iter()
            .map(|h| (s(&h.numero), h.nombre.as_str()))
            .collect();
        assert_eq!(h[0], ("A001".to_string(), "Title Sheet"));
        assert_eq!(h[1], ("A101".to_string(), "Site Plan"));
        assert_eq!(m.hojas.len(), 6);
        assert_eq!(s(&m.hojas[0].cajetin.dibujado_por), "SM");
        assert_eq!(s(&m.hojas[0].cajetin.comprobado_por), "JLH");
        assert_eq!(s(&m.hojas[0].cajetin.fecha), "11/16/12");
        assert_eq!(m.revisiones.len(), 1);
        assert_eq!(s(&m.revisiones[0].numero), "1");
    }
    if let Some(m) = abrir("DACHsampleproject.rvt") {
        probadas += 1;
        let p = m.proyecto.as_ref().expect("sin datos del proyecto");
        assert_eq!(s(&p.nombre), "GOLDEN NUGGET");
        assert_eq!(s(&p.numero), "2019-01");
        assert_eq!(s(&p.estado), "Zur Freigabe");
        assert_eq!(s(&p.fecha_emision), "04-03-2018");
        // Los parametros de proyecto de la oficina, sin los de programas.
        assert!(
            p.otros
                .iter()
                .any(|(n, v)| n == "Bauherr" && v == "GOLDEN NUGGET")
        );
        assert!(p.otros.iter().all(|(_, v)| v.chars().count() <= 200));
        assert_eq!(s(&m.revisiones[1].descripcion), "Erste Planverteilung");
        assert_eq!(m.hojas.len(), 22);
    }
    assert!(probadas > 0, "ninguna de las muestras esta en la carpeta");
    eprintln!("{probadas} muestras con sus datos");
}
