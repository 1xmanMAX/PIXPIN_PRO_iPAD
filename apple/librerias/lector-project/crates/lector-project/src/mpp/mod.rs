//! Archivos .mpp y .mpt de Microsoft Project (98 a 2024), desde el archivo compuesto.

mod bloques;
mod calendarios;
pub(crate) mod campos;
mod moderno;
mod mpp8;
mod personalizados;
mod props;
mod registro;
mod tabla;
mod tipos;

use crate::cfb::Compuesto;
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::{Propiedades, Proyecto, Unidad};
use crate::oleps;

use props::Props;

/// Lo que dice «\x01CompObj»: version del archivo y de la aplicacion que lo guardo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Version {
    archivo: u8,
    aplicacion: u32,
}

fn version(cfb: &Compuesto) -> Resultado<Version> {
    let Some(b) = cfb.flujo(cfb.raiz(), "\u{1}CompObj") else {
        // Un archivo compuesto sin identificacion de Project (un .doc, un .xls...).
        return Err(ErrorLectura::FormatoDesconocido);
    };
    let cadena = |pos: usize| -> Option<(String, usize)> {
        let n = crate::bytes::u32_en(&b, pos)? as usize;
        let t = b.get(pos + 4..(pos + 4).checked_add(n)?)?;
        Some((
            t.iter()
                .take_while(|&&c| c != 0)
                .map(|&c| c as char)
                .collect(),
            pos + 4 + n,
        ))
    };
    let (aplicacion, sig) = cadena(28).ok_or(ErrorLectura::FormatoDesconocido)?;
    let (formato, _) = cadena(sig).ok_or(ErrorLectura::FormatoDesconocido)?;
    let Some(resto) = formato.strip_prefix("MSProject.") else {
        return Err(ErrorLectura::FormatoDesconocido);
    };
    // MPP = proyecto, MPT = plantilla, GLOBAL = plantilla global: por dentro son iguales.
    let numero = resto.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let archivo = match numero.parse::<u32>() {
        Ok(8) => 8,
        Ok(9) => 9,
        Ok(12) => 12,
        Ok(14) => 14,
        Ok(4) => return Err(ErrorLectura::VersionNoSoportada("Project 4.x/95".into())),
        _ => return Err(ErrorLectura::VersionNoSoportada(formato)),
    };
    // «Microsoft Project 9.0» o «Microsoft.Project 14.0»: el numero antes de «.0».
    let por_defecto = archivo as u32;
    let aplicacion = aplicacion
        .get("Microsoft Project ".len()..)
        .and_then(|s| s.split('.').next())
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|v| (4..100).contains(v))
        .unwrap_or(por_defecto);
    Ok(Version {
        archivo,
        aplicacion,
    })
}

pub fn leer(datos: &[u8]) -> Resultado<Proyecto> {
    let cfb = Compuesto::abrir(datos)?;
    let v = version(&cfb)?;
    let mut p = if v.archivo == 8 {
        mpp8::leer(&cfb)?
    } else {
        moderno::leer(&cfb, v.archivo, v.aplicacion)?
    };
    p.propiedades.version_aplicacion = Some(v.aplicacion);
    resumen_del_documento(&cfb, &mut p.propiedades);
    Ok(p)
}

/// Pagina de codigos de un byte declarada en el resumen del documento (1252 si no sirve).
fn pagina_del_documento(cfb: &Compuesto) -> u32 {
    let s = cfb
        .flujo(cfb.raiz(), "\u{5}SummaryInformation")
        .map(|b| oleps::leer(&b))
        .unwrap_or_default();
    match s.get(&1) {
        Some(oleps::Propiedad::Entero(p)) if matches!(*p, 874 | 1250..=1258) => *p as u32,
        _ => 1252,
    }
}

/// El resumen OLE manda sobre las propiedades internas cuando trae valor.
fn resumen_del_documento(cfb: &Compuesto, p: &mut Propiedades) {
    let s = cfb
        .flujo(cfb.raiz(), "\u{5}SummaryInformation")
        .map(|b| oleps::leer(&b))
        .unwrap_or_default();
    let d = cfb
        .flujo(cfb.raiz(), "\u{5}DocumentSummaryInformation")
        .map(|b| oleps::leer(&b))
        .unwrap_or_default();
    let poner = |destino: &mut Option<String>, v: Option<String>| {
        if v.is_some() {
            *destino = v;
        }
    };
    poner(&mut p.titulo, oleps::texto_de(&s, 2));
    poner(&mut p.asunto, oleps::texto_de(&s, 3));
    poner(&mut p.autor, oleps::texto_de(&s, 4));
    poner(&mut p.palabras_clave, oleps::texto_de(&s, 5));
    poner(&mut p.comentarios, oleps::texto_de(&s, 6));
    poner(&mut p.categoria, oleps::texto_de(&d, 2));
    poner(&mut p.responsable, oleps::texto_de(&d, 14));
    poner(&mut p.empresa, oleps::texto_de(&d, 15));
    p.creado = oleps::fecha_de(&s, 12);
    p.guardado = oleps::fecha_de(&s, 13);
}

/// Las propiedades del proyecto comunes a todas las versiones (claves del «Props» del proyecto).
fn propiedades_del_proyecto(props: &Props, p: &mut Propiedades) -> Option<String> {
    p.empresa = props.texto(37_748_736);
    p.responsable = props.texto(37_748_737);
    p.inicio = props.fecha(37_748_738);
    p.fin = props.fecha(37_748_739);
    p.desde_el_comienzo = props.u16(37_748_740).is_none_or(|v| v != 0);
    p.comentarios = props.texto(37_748_741);
    p.titulo = props.texto(37_748_744);
    p.asunto = props.texto(37_748_745);
    p.autor = props.texto(37_748_748);
    p.palabras_clave = props.texto(37_748_749);
    p.moneda = props.texto(37_748_752);
    p.limite_critica = props.i32(37_748_756).unwrap_or(0);
    let positivo = |v: Option<f64>, defecto: f64| v.filter(|x| *x > 0.0).unwrap_or(defecto);
    p.conversion.minutos_dia = positivo(props.i32(37_748_765).map(f64::from), 480.0);
    p.conversion.minutos_semana = positivo(props.i32(37_748_766).map(f64::from), 2400.0);
    p.conversion.dias_mes = positivo(props.u16(37_753_743).map(f64::from), 20.0);
    p.unidad_duracion = props
        .u16(37_748_757)
        .and_then(|c| tipos::unidad(c).0)
        .unwrap_or(Unidad::Dias);
    p.fecha_estado = props.fecha(37_748_805);
    p.categoria = props.texto(37_748_809);
    p.codigo_moneda = props.texto(37_753_787);
    props.texto(37_748_750)
}
