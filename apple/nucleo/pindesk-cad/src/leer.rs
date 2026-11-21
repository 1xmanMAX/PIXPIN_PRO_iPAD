//! Abrir un DWG o un DXF con `lector-cad` (la libreria propia,
//! `librerias/lector-cad`).
use std::path::Path;

pub use lector_cad::Dibujo;

/// Si los primeros bytes son de un DWG (`AC10xx`).
pub fn es_dwg(cabeza: &[u8]) -> bool {
    cabeza.len() >= 6 && cabeza.starts_with(b"AC10")
}

/// Como se lee: lo de siempre de la libreria (sus topes para un fichero no
/// confiable), sin las cajas de cada entidad, que aqui no se usan (la
/// conversion hace las suyas al trocear).
pub(crate) fn opciones() -> lector_cad::Opciones {
    lector_cad::Opciones {
        cajas: false,
        ..Default::default()
    }
}

/// **Lo que se le dice al usuario** cuando un plano no se abre. Los dos que
/// el usuario puede arreglar (la contrasena y la version) dicen como.
pub fn mensaje(e: &lector_cad::Error) -> String {
    use lector_cad::Error;
    match e {
        Error::Cifrado => "El plano está protegido con contraseña. Guárdalo sin contraseña \
                           (en AutoCAD: Opciones de seguridad) para abrirlo aquí."
            .into(),
        Error::VersionNoSoportada(v) => format!(
            "El plano es de una versión de AutoCAD que no se lee ({v}). Se leen los DWG de \
             R13 a 2018 y posteriores y los DXF de R12 en adelante: guárdalo en una de esas \
             versiones."
        ),
        Error::FormatoDesconocido => "No es un plano DWG ni DXF.".into(),
        Error::Truncado(donde) => format!("El plano está incompleto ({donde})."),
        Error::Corrupto(m) => format!("El plano está dañado: {m}."),
        Error::Limite(que) => format!("El plano es demasiado grande para abrirlo ({que})."),
        Error::Io(m) => format!("No se puede leer el archivo: {m}."),
    }
}

/// Lee el plano. Siempre tolerante: lo que no se entiende se salta y queda
/// en `Dibujo::avisos`, que van al registro.
pub fn leer(ruta: &Path) -> Result<Dibujo, String> {
    let d = lector_cad::leer_archivo(ruta, &opciones()).map_err(|e| {
        tracing::warn!(plano = %ruta.display(), error = %e, "no se pudo leer el plano");
        mensaje(&e)
    })?;
    avisar(ruta, &d);
    Ok(d)
}

/// Lee un plano de memoria (las pruebas y quien ya tiene los bytes).
pub fn leer_bytes(datos: &[u8]) -> Result<Dibujo, String> {
    let d = lector_cad::leer(datos, &opciones()).map_err(|e| mensaje(&e))?;
    avisar(Path::new("(memoria)"), &d);
    Ok(d)
}

/// Los objetos rotos que se saltaron, al registro (como mucho unos pocos
/// uno a uno y la cuenta del resto: un plano danado puede traer miles).
fn avisar(ruta: &Path, d: &Dibujo) {
    const UNO_A_UNO: usize = 20;
    for a in d.avisos.iter().take(UNO_A_UNO) {
        tracing::warn!(plano = %ruta.display(), aviso = %a, "se salto algo del plano");
    }
    if d.avisos.len() > UNO_A_UNO {
        tracing::warn!(
            plano = %ruta.display(),
            mas = d.avisos.len() - UNO_A_UNO,
            "y mas cosas saltadas del plano"
        );
    }
}

/// **El plano como DXF** (para exportar un DWG a algo que abre cualquier
/// programa de CAD): un DXF R12, el que abre todo programa (lo que R12 no
/// tiene se baja a polilineas, TEXT e INSERT). Proceso aparte, como al abrir.
pub fn a_dxf(entrada: &Path, salida: &Path) -> Result<(), String> {
    let doc = leer(entrada)?;
    std::fs::write(salida, lector_cad::escribir::a_dxf_r12(&doc)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_contrasena_y_la_version_dicen_que_hacer() {
        let m = mensaje(&lector_cad::Error::Cifrado);
        assert!(
            m.contains("contraseña") && m.contains("sin contraseña"),
            "{m}"
        );
        let m = mensaje(&lector_cad::Error::VersionNoSoportada("AC1009".into()));
        assert!(m.contains("AC1009") && m.contains("R13"), "{m}");
        // Un fichero que no es un plano no se abre y lo dice.
        let e = leer_bytes(b"esto no es un plano").unwrap_err();
        assert!(e.contains("DWG ni DXF"), "{e}");
    }

    #[test]
    fn un_dwg_antiguo_o_con_contrasena_da_su_mensaje() {
        // Un DWG de R12 (AC1009): de antes de R13, no se lee.
        let mut viejo = b"AC1009".to_vec();
        viejo.resize(256, 0);
        let e = leer_bytes(&viejo).unwrap_err();
        assert!(e.contains("versión"), "{e}");
    }

    #[test]
    #[ignore = "lee los planos de muestra de E:/pindesk-cad/muestras"]
    fn lee_las_muestras() {
        for e in std::fs::read_dir("E:/pindesk-cad/muestras")
            .unwrap()
            .flatten()
        {
            let t = std::time::Instant::now();
            match leer(&e.path()) {
                Ok(doc) => {
                    println!(
                        "{:?}: {:?} {} entidades, {} bloques, {} avisos, {:?}\n  {:?}",
                        e.file_name(),
                        doc.version,
                        doc.modelo().len(),
                        doc.bloques.len(),
                        doc.avisos.len(),
                        t.elapsed(),
                        doc.cuenta_por_tipo()
                    );
                }
                Err(err) => println!("{:?}: ERROR {err}", e.file_name()),
            }
        }
    }
}

#[cfg(test)]
mod volcar {
    use lector_cad::{Entidad, Forma};

    /// Vuelca los textos de un plano que contengan algo (para investigar).
    #[test]
    #[ignore = "vuelca textos de una muestra"]
    fn volcar_textos() {
        let ruta = std::env::var("PINDESK_CAD_PLANO").unwrap();
        let buscar = std::env::var("PINDESK_CAD_BUSCAR").unwrap_or_default();
        let doc = super::leer(std::path::Path::new(&ruta)).unwrap();
        let mut n = 0;
        let coincide = |v: &str| match buscar.strip_prefix('=') {
            Some(e) => crate::texto::texto_plano(v).trim() == e,
            None => v.contains(&buscar),
        };
        let mut ver = |e: &Entidad, donde: &str| match &e.forma {
            Forma::TextoM(t) if coincide(&t.texto) && n < 12 => {
                n += 1;
                println!(
                    "MTEXT[{donde}] en={:?} {:?} h={} w={} ls={} est={:?} ap={} rot={} dir={:?}",
                    t.pos,
                    t.texto,
                    t.alto,
                    t.ancho,
                    t.interlineado,
                    t.estilo,
                    t.adjunto,
                    t.giro,
                    t.direccion
                );
            }
            Forma::Texto(t) if coincide(&t.texto) && n < 12 => {
                n += 1;
                println!(
                    "TEXT[{donde}] {:?} h={} wf={} est={:?} h_al={} v_al={}",
                    t.texto, t.alto, t.factor_ancho, t.estilo, t.alin_h, t.alin_v
                );
            }
            Forma::Insercion(fv) => {
                let lector_cad::modelo::Insercion {
                    bloque,
                    escala,
                    giro,
                    atributos,
                    ..
                } = &**fv;
                for at in atributos {
                    let Forma::Atributo(a) = &at.forma else {
                        continue;
                    };
                    if coincide(&a.texto.texto) && n < 12 {
                        n += 1;
                        println!(
                            "ATTRIB[{donde}] bloque={bloque:?} esc={escala:?} rot={giro} en={:?} {:?} h={} rot={} ali=({},{}) mt={}",
                            a.texto.pos,
                            a.texto.texto,
                            a.texto.alto,
                            a.texto.giro,
                            a.texto.alin_h,
                            a.texto.alin_v,
                            a.mtext.is_some()
                        );
                    }
                }
            }
            _ => {}
        };
        for b in &doc.bloques {
            for e in &b.entidades {
                ver(e, &b.nombre);
            }
        }
        for s in &doc.estilos_texto {
            println!(
                "ESTILO {:?} fuente={:?} big={:?} ttf={:?} alto={} ancho={}",
                s.nombre, s.fuente, s.fuente_grande, s.familia_ttf, s.alto, s.factor_ancho
            );
        }
    }
}

#[cfg(test)]
mod civil {
    use lector_cad::Forma;

    /// Que objetos desconocidos (Civil 3D y otros) trae un plano y cuantos
    /// con su dibujo de reserva (proxy).
    #[test]
    #[ignore = "vuelca los objetos desconocidos de PINDESK_CAD_PLANO"]
    fn volcar_desconocidos() {
        let ruta = std::env::var("PINDESK_CAD_PLANO").unwrap();
        let doc = super::leer(std::path::Path::new(&ruta)).unwrap();
        let mut cuenta = std::collections::BTreeMap::<String, (usize, usize, usize)>::new();
        for e in doc.modelo() {
            let (nombre, g) = match &e.forma {
                Forma::Desconocida { tipo, grafico } => {
                    (format!("?{tipo}"), grafico.as_ref().map_or(0, |g| g.len()))
                }
                otro => (otro.tipo().to_string(), 0),
            };
            let x = cuenta.entry(nombre).or_default();
            x.0 += 1;
            if g > 0 {
                x.1 += 1;
                x.2 += g;
            }
        }
        for (k, v) in &cuenta {
            println!("{k}: {} (con dibujo {} · {} bytes)", v.0, v.1, v.2);
        }
    }

    /// Los registros del dibujo de reserva del primer objeto de cada clase.
    #[test]
    #[ignore = "vuelca los registros proxy de PINDESK_CAD_PLANO"]
    fn volcar_registros_proxy() {
        let ruta = std::env::var("PINDESK_CAD_PLANO").unwrap();
        let doc = super::leer(std::path::Path::new(&ruta)).unwrap();
        let mut vistos = std::collections::BTreeSet::new();
        for e in doc.modelo() {
            let Forma::Desconocida {
                tipo,
                grafico: Some(g),
            } = &e.forma
            else {
                continue;
            };
            if !vistos.insert(tipo.clone()) || g.len() < 8 {
                continue;
            }
            let rd = |o: usize| u32::from_le_bytes(g[o..o + 4].try_into().unwrap());
            let (total, n) = (rd(0), rd(4));
            let mut o = 8;
            let mut v = Vec::new();
            for _ in 0..n {
                if o + 8 > g.len() {
                    break;
                }
                let (tam, clase) = (rd(o) as usize, rd(o + 4));
                v.push(format!("{clase}:{tam}"));
                o += tam.max(8);
            }
            let textos: Vec<String> = match crate::proxy::leer(g) {
                Some(crate::proxy::Reserva::Dibujo(p)) => p
                    .iter()
                    .filter_map(|p| match p {
                        crate::proxy::Primitiva::Texto { texto, .. } => Some(texto.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            println!("{tipo} total={total} n={n} [{}] {textos:?}", v.join(" "));
        }
    }
}
