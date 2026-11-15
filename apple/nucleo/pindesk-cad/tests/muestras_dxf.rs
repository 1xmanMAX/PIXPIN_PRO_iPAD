//! **Los planos de muestra se abren y se ven** (regresion del cambio a
//! `lector-cad`, nov-2026): tres DXF pequenos hechos a mano para esto
//! (`tests/muestras`, los escribe `generar.py`): uno R12 y uno 2000 en ASCII y el mismo
//! 2000 en binario. Se leen, se convierten como en el visor, por capas como
//! al exportar, en 3D, sus textos se encuentran y se exportan a DXF R12.

use std::path::{Path, PathBuf};

use pindesk_cad::convertir::{self, Convertidor};
use pindesk_cad::leer;

fn muestra(nombre: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("muestras")
        .join(nombre)
}

const MUESTRAS: [&str; 3] = [
    "planta-r12.dxf",
    "planta-2000.dxf",
    "planta-2000-binario.dxf",
];

#[test]
fn las_muestras_se_abren_y_tienen_lo_que_se_dibujo() {
    for n in MUESTRAS {
        let d = leer::leer(&muestra(n)).unwrap_or_else(|e| panic!("{n}: {e}"));
        assert!(d.avisos.is_empty(), "{n}: {:?}", d.avisos);
        let tipos: Vec<String> = d.cuenta_por_tipo().into_iter().map(|(t, _)| t).collect();
        for t in ["CIRCLE", "INSERT", "TEXT"] {
            assert!(tipos.iter().any(|x| x == t), "{n}: falta {t} en {tipos:?}");
        }
        if n.starts_with("planta-2000") {
            for t in [
                "LWPOLYLINE",
                "HATCH",
                "MTEXT",
                "DIMENSION",
                "LEADER",
                "ELLIPSE",
                "SPLINE",
                "SOLID",
                "POINT",
            ] {
                assert!(tipos.iter().any(|x| x == t), "{n}: falta {t} en {tipos:?}");
            }
            assert_eq!(d.cabecera.insunits, 4, "{n}: en milimetros");
            assert_eq!(d.cabecera.dimasz, 120.0, "{n}: la flecha de las cotas");
        } else {
            assert!(tipos.iter().any(|x| x == "POLYLINE"), "{n}: {tipos:?}");
            assert!(tipos.iter().any(|x| x == "ARC") || d.bloque("PUERTA").is_some());
        }
    }
}

#[test]
fn las_muestras_se_convierten_como_en_el_visor() {
    for n in MUESTRAS {
        let (m, c) = convertir::convertir_fichero(&muestra(n)).unwrap();
        assert!(!m.vacio(), "{n}");
        assert!(c.entidades >= 15, "{n}: {} entidades", c.entidades);
        assert!(c.letras > 10, "{n}: {} letras", c.letras);
        // La caja de lo dibujado es la del plano (el muro de fuera).
        let caja = m.caja_util();
        let (ancho, alto) = ((caja[2] - caja[0]) as f64, (caja[3] - caja[1]) as f64);
        let (w, h) = if n == "planta-r12.dxf" {
            (1200.0, 800.0)
        } else {
            (6000.0, 4000.0)
        };
        assert!(
            ancho >= w * 0.99 && ancho <= w * 1.2 && alto >= h * 0.99 && alto <= h * 1.3,
            "{n}: caja {caja:?}"
        );
        // Lo de la capa apagada (R12) o congelada (2000) no se ve: si se
        // viera, la diagonal o el circulo grande llenarian el centro sin
        // agrandar la caja, asi que se mira por capas.
        assert!(m.sin_dibujar.is_empty(), "{n}: {:?}", m.sin_dibujar);
    }
}

#[test]
fn el_dxf_binario_se_ve_igual_que_el_ascii() {
    let (a, ca) = convertir::convertir_fichero(&muestra("planta-2000.dxf")).unwrap();
    let (b, cb) = convertir::convertir_fichero(&muestra("planta-2000-binario.dxf")).unwrap();
    assert_eq!(ca.entidades, cb.entidades);
    assert_eq!(ca.letras, cb.letras);
    assert_eq!(a.lineas.len(), b.lineas.len());
    assert_eq!(a.triangulos.len(), b.triangulos.len());
    assert_eq!(a.arcos.len(), b.arcos.len());
    assert_eq!(a.letras.len(), b.letras.len());
}

#[test]
fn por_capas_van_tambien_las_apagadas_pero_marcadas() {
    for (n, oculta) in [
        ("planta-r12.dxf", "OCULTA"),
        ("planta-2000.dxf", "CONGELADA"),
    ] {
        let p = convertir::convertir_fichero_por_capas(&muestra(n)).unwrap();
        let g = p
            .grupos
            .iter()
            .find(|g| g.capa == oculta)
            .unwrap_or_else(|| panic!("{n}: sin la capa {oculta}"));
        assert!(!g.encendida, "{n}: {oculta} va apagada");
        assert!(
            p.grupos
                .iter()
                .any(|g| g.capa == "MUROS" && g.encendida && !g.modelo.vacio())
        );
        // Los muros de 2000 llevan su grosor (0,50 mm), por capa.
        if n == "planta-2000.dxf" {
            assert!(
                p.grupos.iter().any(|g| g.capa == "MUROS" && g.grosor == 50),
                "{:?}",
                p.grupos
                    .iter()
                    .map(|g| (&g.capa, g.grosor))
                    .collect::<Vec<_>>()
            );
        }
        // Y en el visor no: el mismo plano sin esa capa pinta menos.
        let d = leer::leer(&muestra(n)).unwrap();
        let (m, _) = Convertidor::nuevo(&d).convertir();
        let total: usize = p
            .grupos
            .iter()
            .map(|g| g.modelo.lineas.len() + g.modelo.arcos.len())
            .sum();
        assert!(m.lineas.len() + m.arcos.len() < total, "{n}");
    }
}

#[test]
fn los_textos_se_encuentran_donde_estan() {
    let t = convertir::textos_del_fichero(&muestra("planta-r12.dxf")).unwrap();
    let sala = t.iter().find(|t| t.texto == "SALA").expect("SALA");
    assert!((sala.x - 200.0).abs() < 1e-6 && (sala.y - 400.0).abs() < 1e-6);
    assert!((sala.alto - 30.0).abs() < 1e-9);
    assert!(t.iter().any(|t| t.texto == "COCINA"));
    // Los codigos %% se cambian por su simbolo.
    assert!(t.iter().any(|t| t.texto == "Columna Ø50"), "{t:?}");

    let t = convertir::textos_del_fichero(&muestra("planta-2000.dxf")).unwrap();
    // El MTEXT pierde su formato y el \U+00B2 es un ².
    assert!(
        t.iter().any(|t| t.texto == "DORMITORIO 12 m²"),
        "{:?}",
        t.iter().map(|t| &t.texto).collect::<Vec<_>>()
    );
    assert!(t.iter().any(|t| t.texto == "PASILLO"));
    // Los atributos de los INSERT, con su valor.
    for s in ["S1", "S2"] {
        assert!(t.iter().any(|t| t.texto == s), "falta el atributo {s}");
    }
    // Y el texto de la cota, de dentro de su bloque.
    assert!(t.iter().any(|t| t.texto == "6000"));
}

#[test]
fn el_plano_se_exporta_a_dxf_r12_y_se_vuelve_a_abrir() {
    let dir = std::env::temp_dir().join(format!("pindesk-cad-muestras-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let salida = dir.join("planta.dxf");
    leer::a_dxf(&muestra("planta-2000.dxf"), &salida).unwrap();
    let d = leer::leer(&salida).unwrap();
    assert_eq!(d.version, lector_cad::Version::R12);
    let (m, c) = convertir::convertir_fichero(&salida).unwrap();
    assert!(!m.vacio() && c.entidades > 10);
    let t = convertir::textos_del_fichero(&salida).unwrap();
    assert!(t.iter().any(|t| t.texto == "S1"), "{t:?}");
    // Caso negativo: a una carpeta que no existe no se escribe.
    assert!(leer::a_dxf(&muestra("planta-2000.dxf"), &dir.join("no").join("x.dxf")).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn el_plano_tambien_se_ve_en_3d() {
    let m = pindesk_cad::convertir3d::convertir3d_fichero(&muestra("planta-2000.dxf")).unwrap();
    assert!(!m.vertices.is_empty() && !m.lineas.is_empty());
    // Un plano sin nada 3D sigue siendo rayas (y las caras de sus SOLID planos).
    for e in &m.elementos {
        assert!(
            ["Lineas", "Caras", "Punto"].contains(&e.tipo.as_str()),
            "{e:?}"
        );
    }
}

/// El elemento de clave `clave` (y que existe).
fn elemento<'a>(
    m: &'a pindesk_cad::modelo3d::Modelo3d,
    clave: &str,
) -> &'a pindesk_cad::modelo3d::Elemento {
    let i = m
        .elemento_de_clave(clave)
        .unwrap_or_else(|| panic!("no esta {clave}"));
    &m.elementos[i as usize]
}

/// Los colores (RGBA, rojo abajo) de los vertices de un elemento.
fn colores(m: &pindesk_cad::modelo3d::Modelo3d, el: u32) -> Vec<u32> {
    let mut v: Vec<u32> = m
        .vertices
        .iter()
        .filter(|x| x.elemento == el)
        .map(|x| x.color)
        .collect();
    v.dedup();
    v
}

/// **Los solidos, superficies y mallas de un plano se ven en 3D**
/// (`solidos-3d.dxf`): cada uno un elemento con su handle de clave (los de
/// un bloque, con el del INSERT delante), su capa como nivel, su color
/// resuelto, cerrado y con su volumen, y nada de la capa congelada.
#[test]
fn los_solidos_mallas_y_espesores_se_ven_en_3d() {
    use pindesk_cad::convertir3d;
    let m = convertir3d::convertir3d_fichero(&muestra("solidos-3d.dxf")).unwrap();
    // Milimetros ($INSUNITS 4).
    assert!((m.metros - 0.001).abs() < 1e-9, "{}", m.metros);
    let tipo = |c: &str| elemento(&m, c).tipo.clone();
    assert_eq!(tipo("50"), "3DSOLID");
    assert_eq!(tipo("51"), "MESH");
    assert_eq!(tipo("52"), "POLYFACE");
    assert_eq!(tipo("70"), "LINE");
    assert_eq!(tipo("71"), "LWPOLYLINE");
    // La columna del bloque, una vez por INSERT, con el handle del INSERT delante.
    assert_eq!(tipo("40/30"), "3DSOLID");
    assert_eq!(tipo("41/30"), "3DSOLID");
    // Las dos 3DFACE, juntas en un elemento de su capa.
    assert_eq!(tipo("caras:CARAS"), "Caras");
    // Lo de la capa congelada no esta (su esfera es el handle 80).
    assert!(m.elemento_de_clave("80").is_none());
    let capas: Vec<&str> = m.niveles.iter().map(|n| n.nombre.as_str()).collect();
    assert_eq!(capas, ["0", "CARAS", "MALLAS", "MUROS", "SOLIDOS"]);
    for (clave, capa) in [("50", "SOLIDOS"), ("40/30", "SOLIDOS"), ("52", "MALLAS")] {
        let n = elemento(&m, clave).nivel.unwrap() as usize;
        assert_eq!(m.niveles[n].nombre, capa, "{clave}");
    }
    // La columna del primer INSERT, PorBloque y el INSERT por capa: azul
    // (la capa SOLIDOS, color 5); la del segundo, su color verdadero.
    let azul = 0xffff_0000;
    let marron = 0xff40_80c0;
    assert_eq!(colores(&m, m.elemento_de_clave("40/30").unwrap()), [azul]);
    assert_eq!(colores(&m, m.elemento_de_clave("41/30").unwrap()), [marron]);
    // La esfera, amarilla (color 2), cerrada y con su volumen (4/3 pi r³).
    let esfera = elemento(&m, "50");
    assert_eq!(
        colores(&m, m.elemento_de_clave("50").unwrap()),
        [0xff00_ffff]
    );
    let v = 4.0 / 3.0 * std::f64::consts::PI * 600f64.powi(3);
    assert!(esfera.medidas.cerrado, "{:?}", esfera.medidas);
    assert!(
        (esfera.medidas.volumen as f64 / v - 1.0).abs() < 0.03,
        "{} de {v}",
        esfera.medidas.volumen
    );
    // La columna, cerrada: pi r² h, y puesta en (1000, 1000) de 0 a 2800.
    let col = elemento(&m, "40/30");
    let v = std::f64::consts::PI * 200f64.powi(2) * 2800.0;
    assert!(col.medidas.cerrado);
    assert!((col.medidas.volumen as f64 / v - 1.0).abs() < 0.03);
    let el = m.elemento_de_clave("40/30").unwrap();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for x in m.vertices.iter().filter(|x| x.elemento == el) {
        for k in 0..3 {
            let p = m.origen[k] + x.pos[k] as f64;
            lo[k] = lo[k].min(p);
            hi[k] = hi[k].max(p);
        }
    }
    for (k, (a, b)) in [(800.0, 1200.0), (800.0, 1200.0), (0.0, 2800.0)]
        .into_iter()
        .enumerate()
    {
        assert!(
            // El circulo es un poligono: unos milimetros dentro.
            (lo[k] - a).abs() < 5.0 && (hi[k] - b).abs() < 5.0,
            "{lo:?} {hi:?}"
        );
    }
    // El MESH suavizado: cerrado y redondeado (menos que el cubo de 800).
    let mesh = elemento(&m, "51");
    assert!(mesh.medidas.cerrado);
    assert!(mesh.medidas.volumen > 0.0 && (mesh.medidas.volumen as f64) < 800f64.powi(3));
    // El muro con espesor no sale ademas como raya (ya es su malla); el
    // circulo plano de la capa 0 si, como raya.
    assert!(m.elemento_de_clave("lineas:MUROS").is_none());
    assert_eq!(tipo("lineas:0"), "Lineas");
    // Las normales: la esfera las trae suaves (muchas distintas).
    let mut normales: Vec<u32> = m
        .vertices
        .iter()
        .filter(|x| x.elemento == m.elemento_de_clave("50").unwrap())
        .map(|x| x.normal)
        .collect();
    normales.sort_unstable();
    normales.dedup();
    assert!(normales.len() > 50, "{}", normales.len());
    // Y vuelve igual de la cache.
    let b = pindesk_cad::modelo3d::Modelo3d::de_bytes(&m.a_bytes()).unwrap();
    assert_eq!(b, m);
}

/// **El plano dice si tiene 3D** al leerlo en 2D (en `sin_dibujar`), para
/// que el visor ofrezca verlo en 3D; uno sin 3D no dice nada.
#[test]
fn el_plano_en_2d_dice_si_tiene_3d() {
    use pindesk_cad::convertir3d::{CON_3D, cuantos_3d, lo_que_tiene_3d};
    let d = leer::leer(&muestra("solidos-3d.dxf")).unwrap();
    let tiene: Vec<(String, u32)> = lo_que_tiene_3d(&d);
    let tiene: Vec<(&str, u32)> = tiene.iter().map(|(t, n)| (t.as_str(), *n)).collect();
    // La esfera y la columna (su bloque cuenta una vez); la congelada, no.
    assert_eq!(
        tiene,
        [
            ("3DFACE", 2),
            ("3DSOLID", 2),
            ("LINE", 1),
            ("LWPOLYLINE", 1),
            ("MESH", 1),
            ("POLYLINE", 1)
        ]
    );
    let (m, _) = convertir::convertir_fichero(&muestra("solidos-3d.dxf")).unwrap();
    assert_eq!(cuantos_3d(&m.sin_dibujar), 8);
    assert!(
        m.sin_dibujar
            .iter()
            .any(|(t, _)| t == &format!("{CON_3D}MESH"))
    );
    // Lo plano sigue dibujandose en planta.
    assert!(!m.vacio());
    // Caso negativo: las plantas sin 3D no apuntan nada.
    for n in MUESTRAS {
        let d = leer::leer(&muestra(n)).unwrap();
        assert!(lo_que_tiene_3d(&d).is_empty(), "{n}");
        let (m, _) = convertir::convertir_fichero(&muestra(n)).unwrap();
        assert_eq!(cuantos_3d(&m.sin_dibujar), 0, "{n}");
    }
}

#[test]
fn un_plano_roto_o_que_no_es_plano_dice_por_que() {
    // Un DXF cortado a la mitad se abre con lo que tiene o dice que esta
    // incompleto, nunca se cae.
    let datos = std::fs::read(muestra("planta-2000.dxf")).unwrap();
    for corte in [datos.len() / 3, datos.len() / 2, datos.len() - 7] {
        let _ = leer::leer_bytes(&datos[..corte]);
    }
    let e = leer::leer(&muestra("no-existe.dwg")).unwrap_err();
    assert!(e.contains("No se puede leer el archivo"), "{e}");
    let e = leer::leer_bytes(b"PK\x03\x04 un zip").unwrap_err();
    assert!(e.contains("No es un plano DWG ni DXF"), "{e}");
}

/// La secuencia con que AutoCAD enmascara la cabecera de un DWG 2004+.
fn secuencia(n: usize) -> Vec<u8> {
    let mut s: u32 = 1;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
            (s >> 16) as u8
        })
        .collect()
}

#[test]
fn un_dwg_con_contrasena_o_de_otra_version_lo_dice_claro() {
    let mut v = vec![0u8; 0x200];
    // De antes de R13.
    v[..6].copy_from_slice(b"AC1009");
    let e = leer::leer_bytes(&v).unwrap_err();
    assert!(e.contains("versión de AutoCAD que no se lee"), "{e}");
    // De una version futura.
    v[..6].copy_from_slice(b"AC1040");
    let e = leer::leer_bytes(&v).unwrap_err();
    assert!(e.contains("versión") && e.contains("guárdalo"), "{e}");
    // 2004 con contrasena: la cabecera valida y el bit de cifrado.
    v[..6].copy_from_slice(b"AC1018");
    let mask = secuencia(0x6c);
    for (k, b) in b"AcFssFcAJMB".iter().enumerate() {
        v[0x80 + k] = b ^ mask[k];
    }
    v[0x18] = 1;
    let e = leer::leer_bytes(&v).unwrap_err();
    assert!(e.contains("contraseña"), "{e}");
}
