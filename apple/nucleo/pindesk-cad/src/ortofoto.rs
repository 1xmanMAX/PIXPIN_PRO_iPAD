//! **La ortofoto del plano, lista para ponerla debajo** (Android 0.236,
//! `planos/civil/OrtofotoDelPlano.kt`): se busca la imagen de la IMAGE del
//! plano (`pindesk_docs::referencias`), se lee reducida con Windows (WIC:
//! GeoTIFF, JPEG, PNG, WebP, BMP...) y se coloca: por su propia
//! georreferencia (la de la GeoTIFF o su world file) o, si no la trae,
//! estirada al marco de la IMAGE (su esquina y sus vectores u y v).
//!
//! **ECW** (versiones 1 y 2, Android 0.237) se lee con el lector propio
//! ([`crate::ecw`], `librerias/lector-ecw`): de su piramide, la resolucion
//! que cabe en [`MAX_LADO`], colocada por su cabecera, su world file o el
//! marco de la IMAGE, con el fondo de fuera de la ortofoto transparente si se
//! pide. Un ECW v3 aun no: se usa la misma exportada en otro formato si esta
//! y, si no, se dice. **JPEG 2000 y MrSID no se leen** (MrSID es cerrado y
//! JPEG 2000 no tiene aqui un decodificador libre): se dice, con como
//! exportarla, y si a su lado esta la exportada con el mismo nombre se usa
//! sola.
//!
//! **Nada sale a la red**: la imagen es un archivo que esta junto al plano
//! (o en su ZIP); no se pide ninguna tesela a ningun servicio, como en
//! Android. Lo leido se guarda reducido en la cache (`<cache>/`): abrir el
//! plano otra vez no vuelve a leer gigas.

use std::path::{Path, PathBuf};

use pindesk_docs::referencias::{self, Hallazgo};
use pindesk_geom::civil::{EtiquetasGeo, Georreferencia, georreferencia};

use crate::civil::{ImagenCivil, LoCivil};

/// El lado mas largo con que se lee (como Android).
pub const MAX_LADO: u32 = 4096;
/// Cuantas ortofotos leidas se quedan en la cache.
const EN_CACHE: usize = 8;

/// La ortofoto leida: sus pixeles RGBA (por filas, de arriba abajo), sus
/// esquinas en el dibujo (arriba-izquierda, arriba-derecha, abajo-derecha,
/// abajo-izquierda; coordenadas absolutas), su archivo y su EPSG si lo dice.
#[derive(Debug, Clone)]
pub struct Lista {
    pub rgba: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    pub esquinas: [[f64; 2]; 4],
    pub archivo: PathBuf,
    pub epsg: Option<u32>,
    /// Un ECW con fondo blanco o negro alrededor (el interruptor «Fondo
    /// transparente» tiene sentido).
    pub con_fondo: bool,
}

/// Lo que paso al buscarla y leerla.
#[derive(Debug, Clone)]
pub enum Resultado {
    Hecha(Lista),
    /// En un formato que no se lee: su extension y el nombre que se busco.
    /// Con «ecw», un ECW v3 (los demas se leen).
    SinLeer {
        extension: String,
        nombre: String,
    },
    NoEsta {
        nombre: String,
    },
    Rota {
        motivo: String,
    },
}

/// La ortofoto de la IMAGE mas grande de `civil`. `raices`: donde buscar
/// (la carpeta del plano, la de su ZIP); `sueltos`: archivos por su nombre
/// visible; `cache`: donde guardarla reducida; `transparente`: el fondo de
/// fuera de un ECW, sin pintar. Bloquea: fuera del hilo de la ventana. `None`
/// si el plano no tiene ninguna IMAGE.
pub fn preparar(
    civil: &LoCivil,
    nombre_plano: Option<&str>,
    raices: &[PathBuf],
    sueltos: &[(String, PathBuf)],
    cache: Option<&Path>,
    transparente: bool,
) -> Option<Resultado> {
    let im = civil.imagen_principal()?;
    let nombre = referencias::trozos(&im.ruta)
        .last()
        .cloned()
        .unwrap_or_else(|| im.ruta.clone());
    let sin_ecw: Vec<&str> = referencias::QUE_SE_LEEN
        .iter()
        .copied()
        .filter(|e| *e != "ecw")
        .collect();
    // Un ECW que no se pudo leer (un v3): la misma en otro formato, si esta.
    let mut rechazado: Option<crate::ecw::Fallo> = None;
    loop {
        let leibles: &[&str] = if rechazado.is_some() {
            &sin_ecw
        } else {
            &referencias::QUE_SE_LEEN
        };
        let r = match referencias::imagen_entre(&im.ruta, nombre_plano, raices, sueltos, leibles) {
            Hallazgo::Imagen { archivo, .. } => {
                match leer_con(&archivo, Some(im), cache, transparente) {
                    Err(f @ crate::ecw::Fallo::NoSoportado { .. }) if rechazado.is_none() => {
                        rechazado = Some(f);
                        continue;
                    }
                    Err(
                        crate::ecw::Fallo::NoSoportado { motivo, .. }
                        | crate::ecw::Fallo::Roto(motivo),
                    ) => Resultado::Rota { motivo },
                    Ok(r) => r,
                }
            }
            otro => sin_imagen(otro, rechazado.as_ref(), nombre),
        };
        return Some(r);
    }
}

/// **Lo que se dice sin imagen que leer**: lo que se encontro (`h`, que no
/// es una imagen), si antes se rechazo un ECW (`rechazado`) y el nombre que
/// se busco. Tras un ECW v3, el aviso del v3 (como Android); tras otro ECW
/// que no se lee, por que.
pub fn sin_imagen(h: Hallazgo, rechazado: Option<&crate::ecw::Fallo>, nombre: String) -> Resultado {
    let tras_el_ecw = |nombre: String| match rechazado {
        Some(crate::ecw::Fallo::NoSoportado {
            version: Some(3), ..
        })
        | None => Resultado::SinLeer {
            extension: "ecw".into(),
            nombre,
        },
        Some(crate::ecw::Fallo::NoSoportado { motivo, .. } | crate::ecw::Fallo::Roto(motivo)) => {
            Resultado::Rota {
                motivo: motivo.clone(),
            }
        }
    };
    match h {
        Hallazgo::NoEsta if rechazado.is_some() => tras_el_ecw(nombre),
        Hallazgo::SinLeer { extension, .. } if extension == "ecw" => tras_el_ecw(nombre),
        Hallazgo::SinLeer { extension, .. } => Resultado::SinLeer { extension, nombre },
        Hallazgo::NoEsta | Hallazgo::Imagen { .. } => Resultado::NoEsta { nombre },
    }
}

/// Si `archivo` es un ECW (por su extension).
pub fn es_ecw(archivo: &Path) -> bool {
    archivo
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ecw"))
}

fn clave(archivo: &Path) -> String {
    let m = std::fs::metadata(archivo).ok();
    let fecha = m
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis());
    let texto = format!("{}|{}|{fecha}", archivo.display(), m.map_or(0, |m| m.len()));
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Las etiquetas geograficas de una TIFF, leyendo solo lo que hace falta.
fn etiquetas_de(archivo: &Path) -> Option<EtiquetasGeo> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(archivo).ok()?;
    let tamano = f.metadata().ok()?.len();
    let mut leer = |desde: u64, n: usize| -> Option<Vec<u8>> {
        if desde.checked_add(n as u64)? > tamano {
            return None;
        }
        f.seek(SeekFrom::Start(desde)).ok()?;
        let mut b = vec![0u8; n];
        f.read_exact(&mut b).ok()?;
        Some(b)
    };
    georreferencia::etiquetas_geotiff(tamano, &mut leer)
}

/// El world file de `imagen` que este a su lado (con el nombre en
/// cualquier caja), leido.
fn world_file_de(imagen: &Path) -> Option<Georreferencia> {
    let carpeta = imagen.parent()?;
    let nombre = imagen.file_name()?.to_string_lossy().into_owned();
    let base = nombre.rsplit_once('.').map_or(nombre.as_str(), |(b, _)| b);
    let buscados: Vec<String> = georreferencia::extensiones_de_world_file(&nombre)
        .iter()
        .map(|e| format!("{base}.{e}").to_lowercase())
        .collect();
    let f = std::fs::read_dir(carpeta).ok()?.flatten().find(|e| {
        e.file_type().is_ok_and(|t| t.is_file())
            && buscados.contains(&e.file_name().to_string_lossy().to_lowercase())
    })?;
    // Un world file son seis lineas: uno de mas de 4 kB no lo es.
    if f.metadata().ok()?.len() > 4096 {
        return None;
    }
    Georreferencia::de_world_file(&std::fs::read_to_string(f.path()).ok()?)
}

/// Lee `archivo` reducido y lo coloca (por su georreferencia o en el marco
/// de `im`). Un ECW, con su fondo sin pintar.
pub fn leer(archivo: &Path, im: Option<&ImagenCivil>, cache: Option<&Path>) -> Resultado {
    match leer_con(archivo, im, cache, true) {
        Ok(r) => r,
        Err(crate::ecw::Fallo::NoSoportado { motivo, .. } | crate::ecw::Fallo::Roto(motivo)) => {
            Resultado::Rota { motivo }
        }
    }
}

/// La marca, en el `.geo` de la cache, de un ECW con fondo alrededor (no es
/// un numero: quien leia la cache antes la salta).
const CON_FONDO: &str = "fondo";

/// Como [`leer`]; `Err` solo si es un ECW que no se lee (para buscar la
/// misma en otro formato) o roto.
fn leer_con(
    archivo: &Path,
    im: Option<&ImagenCivil>,
    cache: Option<&Path>,
    transparente: bool,
) -> Result<Resultado, crate::ecw::Fallo> {
    let ecw = es_ecw(archivo);
    // Un ECW con el fondo pintado o sin pintar son dos imagenes.
    let k = if ecw && !transparente {
        format!("{}-opaca", clave(archivo))
    } else {
        clave(archivo)
    };
    let en_cache = cache.map(|c| (c.join(format!("{k}.png")), c.join(format!("{k}.geo"))));
    let mut con_fondo = false;
    let mut leida: Option<(
        pindesk_codec::imagen::ImagenRgba,
        Option<Georreferencia>,
        Option<u32>,
    )> = None;
    if let Some((png, geo)) = &en_cache
        && let (Ok(img), Ok(t)) = (pindesk_codec::cargar(png), std::fs::read_to_string(geo))
    {
        let n: Vec<&str> = t.trim().split(',').collect();
        con_fondo = n.contains(&CON_FONDO);
        let epsg = n.first().and_then(|e| e.parse().ok());
        let g: Vec<f64> = n.iter().skip(1).filter_map(|v| v.parse().ok()).collect();
        let g = (g.len() == 6).then(|| Georreferencia {
            a: g[0],
            b: g[1],
            c: g[2],
            d: g[3],
            e: g[4],
            f: g[5],
        });
        leida = Some((img, g, epsg));
    }
    if leida.is_none() {
        let (imagen, ancho_completo, mut geo, mut epsg) = if ecw {
            let l = crate::ecw::leer(archivo, MAX_LADO, transparente)?;
            con_fondo = l.fondo.is_some();
            (
                pindesk_codec::imagen::ImagenRgba {
                    ancho: l.ancho,
                    alto: l.alto,
                    pixeles: l.rgba,
                },
                l.ancho_completo,
                l.geo,
                l.epsg,
            )
        } else {
            let v = match pindesk_codec::vista::cargar_para_ver(archivo, (MAX_LADO, MAX_LADO)) {
                Ok(v) => v,
                Err(e) => {
                    return Ok(Resultado::Rota {
                        motivo: e.to_string(),
                    });
                }
            };
            (v.imagen, v.ancho_completo, None, None)
        };
        let ext = archivo
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "tif" | "tiff")
            && let Some(et) = etiquetas_de(archivo)
        {
            geo = Georreferencia::de_geotiff(&et);
            epsg = et.epsg();
        }
        // La del ECW ya viene a la escala de lo leido; la del world file es
        // la de la imagen entera.
        let geo = geo.or_else(|| {
            world_file_de(archivo)
                .map(|g| g.reducida(ancho_completo as f64 / imagen.ancho.max(1) as f64))
        });
        if let Some((png, geo_f)) = &en_cache {
            if let Some(c) = cache {
                let _ = std::fs::create_dir_all(c);
                podar(c);
            }
            if let Ok(b) = pindesk_codec::imagen::codificar_png(&imagen) {
                let _ = std::fs::write(png, b);
                let mut t = epsg.map(|e: u32| e.to_string()).unwrap_or_default();
                if let Some(g) = geo {
                    t.push_str(&format!(",{},{},{},{},{},{}", g.a, g.b, g.c, g.d, g.e, g.f));
                }
                if con_fondo {
                    t.push_str(&format!(",{CON_FONDO}"));
                }
                let _ = std::fs::write(geo_f, t);
            }
        }
        leida = Some((imagen, geo, epsg));
    }
    let Some((img, geo, epsg)) = leida else {
        return Ok(Resultado::Rota {
            motivo: String::new(),
        });
    };
    let Some(g) = geo.or_else(|| {
        im.map(|i| {
            Georreferencia::de_imagen_del_plano(i.esquina, i.u, i.v, i.px, img.ancho, img.alto)
        })
    }) else {
        return Ok(Resultado::Rota {
            motivo: String::new(),
        });
    };
    Ok(Resultado::Hecha(Lista {
        esquinas: g.esquinas(img.ancho, img.alto),
        ancho: img.ancho,
        alto: img.alto,
        rgba: img.pixeles,
        archivo: archivo.to_path_buf(),
        epsg,
        con_fondo,
    }))
}

/// Deja las [`EN_CACHE`] ortofotos mas recientes (cada una son dos ficheros).
fn podar(c: &Path) {
    let Ok(l) = std::fs::read_dir(c) else { return };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = l
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, p) in v.into_iter().skip(EN_CACHE * 2) {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::ecw::Fallo;

    fn sin_leer(e: &str) -> Hallazgo {
        Hallazgo::SinLeer {
            archivo: None,
            extension: e.into(),
        }
    }

    #[test]
    fn tras_un_ecw_v3_se_dice_el_v3_y_lo_demas_como_antes() {
        let v3 = Fallo::NoSoportado {
            version: Some(3),
            motivo: "v3".into(),
        };
        let otro = Fallo::NoSoportado {
            version: None,
            motivo: "raro".into(),
        };
        let n = || "orto.ecw".to_string();
        // El v3 sin otra exportada: el aviso del v3 (extension «ecw»).
        for h in [Hallazgo::NoEsta, sin_leer("ecw")] {
            assert!(matches!(
                sin_imagen(h, Some(&v3), n()),
                Resultado::SinLeer { extension, .. } if extension == "ecw"
            ));
        }
        // Otro ECW que no se lee: por que (sin el aviso de exportar).
        assert!(matches!(
            sin_imagen(Hallazgo::NoEsta, Some(&otro), n()),
            Resultado::Rota { motivo } if motivo == "raro"
        ));
        // Sin ECW de por medio: como antes.
        assert!(matches!(
            sin_imagen(Hallazgo::NoEsta, None, n()),
            Resultado::NoEsta { .. }
        ));
        assert!(matches!(
            sin_imagen(sin_leer("jp2"), Some(&v3), n()),
            Resultado::SinLeer { extension, .. } if extension == "jp2"
        ));
        assert!(es_ecw(Path::new("a/ORTO.ECW")) && !es_ecw(Path::new("a/orto.tif")));
    }
}
