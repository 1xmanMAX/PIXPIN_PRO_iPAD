//! **Archivos hostiles**: miles de variantes rotas de la muestra (bytes
//! cambiados, trozos borrados o repetidos, numeros enormes, referencias a
//! nada, ciclos, listas sin cerrar, cortes a mitad) y nada debe entrar en
//! panico ni colgarse. Cada variante se abre, se recorre la estructura, las
//! propiedades y los materiales, y se triangula.
//!
//! `LIFC_MUTACIONES=N` cambia cuantas variantes se prueban (por defecto 1500).
//! La prueba de carpeta (`#[ignore]`) hace lo mismo con archivos reales:
//! `LIFC_CARPETA=/ruta/a/ifcs cargo test --release -- --ignored carpeta`.

mod muestra;

use std::time::{Duration, Instant};

use lector_ifc::{Modelo, Opciones};

/// xorshift64*: repetible sin dependencias.
struct Azar(u64);

impl Azar {
    fn sig(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn hasta(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.sig() % n as u64) as usize
        }
    }
}

const TROZOS: &[&[u8]] = &[
    b"#",
    b"(",
    b")",
    b",",
    b";",
    b"'",
    b"$",
    b"*",
    b".T.",
    b"1.E308",
    b"-1.E308",
    b"1.E999",
    b"#999999999",
    b"#4294967295",
    b"((((((((",
    b"))))",
    b"IFCWALL(",
    b"\\X2\\",
    b"\\X0\\",
    b"0.",
    b"-0.",
    b"1E-320",
    b"NaN",
    b"/*",
    b"*/",
    b"\"",
    b"\n",
    b"ENDSEC;",
    b"#40",
    b"IFCMAPPEDITEM(#87,#88)",
    b"IFCBOOLEANRESULT(.DIFFERENCE.,#114,#114)",
    b"9999999999",
];

fn mutar(base: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut v = base.to_vec();
    let golpes = 1 + az.hasta(4);
    for _ in 0..golpes {
        if v.is_empty() {
            break;
        }
        let i = az.hasta(v.len());
        match az.hasta(8) {
            0 => v[i] = (az.sig() & 0xFF) as u8,
            1 => {
                let n = 1 + az.hasta(40);
                v.drain(i..(i + n).min(v.len()));
            }
            2 => {
                let n = 1 + az.hasta(200);
                let trozo: Vec<u8> = v[i..(i + n).min(v.len())].to_vec();
                let j = az.hasta(v.len());
                v.splice(j..j, trozo);
            }
            3 | 4 => {
                let t = TROZOS[az.hasta(TROZOS.len())];
                v.splice(i..i, t.iter().copied());
            }
            5 => v.truncate(i),
            6 => {
                // Una referencia a otra entidad cualquiera (ciclos incluidos).
                if let Some(k) = v[i..].iter().position(|&c| c == b'#') {
                    let j = i + k + 1;
                    let fin = v[j..]
                        .iter()
                        .position(|c| !c.is_ascii_digit())
                        .map_or(v.len(), |e| j + e);
                    let nuevo = format!("{}", 1 + az.hasta(400));
                    v.splice(j..fin, nuevo.bytes());
                }
            }
            _ => {
                // Un numero cualquiera por otro enorme o diminuto.
                if let Some(k) = v[i..].iter().position(|c| c.is_ascii_digit()) {
                    let j = i + k;
                    let fin = v[j..]
                        .iter()
                        .position(|c| !(c.is_ascii_digit() || *c == b'.'))
                        .map_or(v.len(), |e| j + e);
                    let t: &[u8] =
                        [&b"1.E300"[..], b"0.", b"-1.", b"123456789012.", b"1.E-300"][az.hasta(5)];
                    v.splice(j..fin, t.iter().copied());
                }
            }
        }
    }
    v
}

/// Lo que haria un visor con un archivo: todo.
fn recorrer(b: &[u8], hilos: usize) {
    let Ok(m) = Modelo::abrir_archivo(b) else {
        return;
    };
    let e = m.estructura();
    for p in &e.plantas {
        let _ = m.propiedades(p.id);
    }
    for id in m
        .ids_donde(lector_ifc::esquema::es_producto)
        .into_iter()
        .take(200)
    {
        let _ = m.propiedades(id);
        let _ = m.material(id);
        let _ = m.color_de_material(id);
        let _ = m.planta_de(id);
    }
    let op = Opciones {
        hilos,
        max_triangulos_elemento: 200_000,
        ..Opciones::default()
    };
    let r = m.geometria(&op, |g| {
        for i in &g.instancias {
            let n = i.malla.posiciones.len() / 3;
            assert!(
                i.malla.indices.iter().all(|&k| (k as usize) < n),
                "indice fuera de la malla"
            );
            assert_eq!(i.malla.normales.len(), i.malla.posiciones.len());
        }
    });
    assert!(r.elementos >= r.con_geometria);
    // La red de catch_unwind no debe haber hecho falta.
    assert!(
        !r.avisos.keys().any(|k| k.contains("error interno")),
        "un elemento entro en panico: {:?}",
        r.avisos
    );
}

#[test]
fn mil_variantes_rotas_sin_panico() {
    let n: usize = std::env::var("LIFC_MUTACIONES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1500);
    let base = muestra::IFC.as_bytes();
    let mut az = Azar(0x9E37_79B9_7F4A_7C15);
    let t0 = Instant::now();
    let mut lenta = Duration::ZERO;
    for k in 0..n {
        let v = mutar(base, &mut az);
        let t = Instant::now();
        recorrer(&v, if k % 7 == 0 { 3 } else { 1 });
        lenta = lenta.max(t.elapsed());
    }
    // Ninguna variante deberia tardar: la muestra se lee en milisegundos.
    assert!(
        lenta < Duration::from_secs(5),
        "una variante tardo {lenta:?}"
    );
    eprintln!(
        "{n} variantes en {:?} (la mas lenta {lenta:?})",
        t0.elapsed()
    );
}

#[test]
fn casos_extremos_a_mano() {
    let casos: &[&str] = &[
        "",
        "ISO-10303-21;",
        "ISO-10303-21;HEADER;ENDSEC;DATA;",
        "ISO-10303-21;HEADER;ENDSEC;DATA;#1=IFCWALL(",
        "ISO-10303-21;HEADER;ENDSEC;DATA;#1=IFCLOCALPLACEMENT(#1,#1);#2=IFCWALL('a',$,$,$,$,#1,#3,$);#3=IFCPRODUCTDEFINITIONSHAPE($,$,(#4));#4=IFCSHAPEREPRESENTATION($,'Body','x',(#5));#5=IFCBOOLEANRESULT(.UNION.,#5,#5);ENDSEC;",
        "ISO-10303-21;HEADER;ENDSEC;DATA;#2=IFCWALL('a',$,$,$,$,$,#3,$);#3=IFCPRODUCTDEFINITIONSHAPE($,$,(#4));#4=IFCSHAPEREPRESENTATION($,'Body','x',(#5));#5=IFCMAPPEDITEM(#6,$);#6=IFCREPRESENTATIONMAP($,#4);ENDSEC;",
        "ISO-10303-21;HEADER;ENDSEC;DATA;#1=IFCRELAGGREGATES('',$,$,$,#2,(#3));#2=IFCBUILDINGSTOREY('',$,$,$,$,$,$,$,$,1.E308);#3=IFCRELAGGREGATES('',$,$,$,#3,(#2));#4=IFCPROJECT('',$,$,$,$,$,$,$,$);#5=IFCRELAGGREGATES('',$,$,$,#2,(#2,#4));ENDSEC;",
        // Un arco recortado con un parametro de 1e300 (colgaba un `while`).
        "ISO-10303-21;HEADER;ENDSEC;DATA;#2=IFCWALL('a',$,$,$,$,$,#3,$);#3=IFCPRODUCTDEFINITIONSHAPE($,$,(#4));#4=IFCSHAPEREPRESENTATION($,'Body','x',(#5));#5=IFCEXTRUDEDAREASOLID(#6,$,#9,1.);#6=IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#7);#7=IFCTRIMMEDCURVE(#8,(IFCPARAMETERVALUE(1.E300)),(IFCPARAMETERVALUE(360.)),.T.,.PARAMETER.);#8=IFCCIRCLE($,1.);#9=IFCDIRECTION((0.,0.,1.));ENDSEC;",
        "ISO-10303-21;HEADER;ENDSEC;DATA;#1=IFCPROPERTYSET('',$,'p',$,(#2));#2=IFCCOMPLEXPROPERTY('c',$,$,(#2));#3=IFCRELDEFINESBYPROPERTIES('',$,$,$,(#4),#1);#4=IFCWALL($,$,$,$,$,$,$,$);ENDSEC;",
    ];
    for c in casos {
        recorrer(c.as_bytes(), 1);
    }
    // Una lista anidada mil veces: error, no desborde de pila.
    let hondo = format!(
        "ISO-10303-21;HEADER;ENDSEC;DATA;#1=X({}{});ENDSEC;",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    recorrer(hondo.as_bytes(), 1);
    // Un zip roto.
    recorrer(b"PK\x03\x04basura", 1);
}

/// Archivos reales de una carpeta (no se suben al repositorio): se leen
/// enteros y con algunas mutaciones cada uno.
#[test]
#[ignore]
fn carpeta() {
    let Some(dir) = std::env::var_os("LIFC_CARPETA") else {
        eprintln!("LIFC_CARPETA sin definir: nada que probar");
        return;
    };
    let mut pila = vec![std::path::PathBuf::from(dir)];
    let mut archivos = Vec::new();
    while let Some(p) = pila.pop() {
        if p.is_dir() {
            for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                pila.push(e.path());
            }
        } else if p
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ifc") || e.eq_ignore_ascii_case("ifczip"))
        {
            archivos.push(p);
        }
    }
    archivos.sort();
    let mut az = Azar(42);
    let (mut abiertos, mut fallidos) = (0, 0);
    for a in &archivos {
        let Ok(b) = std::fs::read(a) else { continue };
        if std::env::var_os("LIFC_VERBOSO").is_some() {
            eprintln!("{}", a.display());
        }
        if Modelo::abrir_archivo(&b).is_ok() {
            abiertos += 1;
        } else {
            fallidos += 1;
        }
        let t = Instant::now();
        recorrer(&b, 0);
        let veces: usize = std::env::var("LIFC_VECES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3);
        if b.len() < 4 << 20 {
            for _ in 0..veces {
                let v = mutar(&b, &mut az);
                // Para reproducir un cuelgue: la variante en curso, en disco.
                if let Some(u) = std::env::var_os("LIFC_ULTIMA") {
                    let _ = std::fs::write(u, &v);
                }
                recorrer(&v, 1);
            }
        }
        if t.elapsed() > Duration::from_secs(10) {
            eprintln!("LENTO {:?}: {}", t.elapsed(), a.display());
        }
    }
    eprintln!(
        "{} archivos: {abiertos} abiertos, {fallidos} no son IFC legibles",
        archivos.len()
    );
}
