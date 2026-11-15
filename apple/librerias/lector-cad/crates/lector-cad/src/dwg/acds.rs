//! **AcDb:AcDsPrototype_1b** (2013+), el almacen de datos de [ODA 24]: aqui
//! guarda AutoCAD el SAB de cada REGION, 3DSOLID, BODY y superficie (la
//! entidad se queda sin datos ACIS). Es un flujo de bytes (no de bits) con
//! segmentos de 0x40/0x80 bytes; los que interesan son el indice de
//! segmentos («segidx»), el indice de datos («datidx»), los de datos
//! («_data_») y las paginas de los blobs grandes («blob01»).

use std::collections::HashMap;

fn u32le(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        d.get(o..o.checked_add(4)?)?.try_into().ok()?,
    ))
}
fn u64le(d: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        d.get(o..o.checked_add(8)?)?.try_into().ok()?,
    ))
}

/// Tamano de la cabecera de un segmento: firma (2), nombre (6), ocho
/// enteros de 4 y 8 bytes de relleno.
const CAB_SEGMENTO: usize = 48;
/// Marca de un registro que es una referencia a un blob (varios segmentos).
const BLOB: u32 = 0xbb10_6bb1;

/// Un segmento: su posicion y su tamano.
#[derive(Clone, Copy)]
struct Segmento {
    pos: usize,
    tam: usize,
}

/// Los SAB por handle de entidad. Lo roto se salta.
pub fn sab_por_handle(d: &[u8], max: usize) -> HashMap<u64, Vec<u8>> {
    let mut r = HashMap::new();
    let _ = leer(d, max, &mut r);
    r
}

fn leer(d: &[u8], max: usize, r: &mut HashMap<u64, Vec<u8>>) -> Option<()> {
    // Cabecera del fichero (14 enteros de 4 bytes).
    let segidx_pos = u32le(d, 24)? as usize;
    let n_seg = u32le(d, 32)? as usize;
    let datidx = u32le(d, 40)? as usize;
    if n_seg > 1_000_000 {
        return None;
    }
    // El indice de segmentos: (u64 posicion, u32 tamano) por segmento.
    let mut segs = Vec::with_capacity(n_seg.min(65_536));
    let base = segidx_pos.checked_add(CAB_SEGMENTO)?;
    for i in 0..n_seg {
        let o = base.checked_add(i.checked_mul(12)?)?;
        let pos = usize::try_from(u64le(d, o)?).ok()?;
        let tam = u32le(d, o + 8)? as usize;
        segs.push(Segmento { pos, tam });
    }
    // El indice de datos: (segmento, desplazamiento local, esquema).
    let di = segs.get(datidx)?;
    let o = di.pos.checked_add(CAB_SEGMENTO)?;
    let n = u32le(d, o)? as usize;
    if n > 10_000_000 {
        return None;
    }
    let mut por_segmento: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let e = o.checked_add(8)?.checked_add(i.checked_mul(12)?)?;
        let seg = u32le(d, e)? as usize;
        let local = u32le(d, e + 4)? as usize;
        if seg == 0 {
            continue;
        }
        por_segmento.entry(seg).or_default().push(local);
    }
    let mut total = 0usize;
    for (seg, locales) in por_segmento {
        let Some(s) = segs.get(seg).copied() else {
            continue;
        };
        if d.get(s.pos + 2..s.pos + 8) != Some(b"_data_") {
            continue;
        }
        // Las cabeceras de registro (tras la del segmento, en el
        // desplazamiento del indice): tamano, ?, handle (u64) y el
        // desplazamiento de sus datos desde el comienzo de los datos, que esta
        // en la «alineacion de datos de objeto» de la cabecera (en unidades
        // de 16 bytes).
        let alineacion = u32le(d, s.pos + 36)? as usize;
        let inicio_datos = s.pos.checked_add(alineacion.checked_mul(16)?)?;
        let mut cabs: Vec<(u64, usize)> = Vec::new();
        for &l in &locales {
            let h = s.pos.checked_add(CAB_SEGMENTO)?.checked_add(l)?;
            let handle = u64le(d, h + 8)?;
            let off = u32le(d, h + 16)? as usize;
            cabs.push((handle, off));
        }
        let fin_seg = s.pos.saturating_add(s.tam).min(d.len());
        for (handle, off) in cabs {
            let ini = inicio_datos.checked_add(off)?;
            let Some(tam) = u32le(d, ini) else { continue };
            let datos = if tam == BLOB {
                blob(d, &segs, ini + 4, max)
            } else {
                let t = tam as usize;
                d.get(ini + 4..(ini + 4).saturating_add(t).min(fin_seg))
                    .map(<[u8]>::to_vec)
            };
            let Some(datos) = datos else { continue };
            if !crate::acis::es_sab(&datos) {
                continue;
            }
            total = total.saturating_add(datos.len());
            if total > max {
                return None;
            }
            r.insert(handle, datos);
        }
    }
    Some(())
}

/// Un blob repartido en paginas «blob01».
fn blob(d: &[u8], segs: &[Segmento], o: usize, max: usize) -> Option<Vec<u8>> {
    let total = usize::try_from(u64le(d, o)?).ok()?;
    let paginas = u32le(d, o + 8)? as usize;
    if total > max || paginas > 65_536 {
        return None;
    }
    let mut r = Vec::with_capacity(total);
    for i in 0..paginas {
        let e = o.checked_add(28)?.checked_add(i.checked_mul(8)?)?;
        let seg = u32le(d, e)? as usize;
        let s = segs.get(seg)?;
        // Cabecera del segmento y la de la pagina (tamano total, inicio,
        // indice, cuenta, tamano de la pagina).
        let p = s.pos.checked_add(CAB_SEGMENTO)?;
        let tam = usize::try_from(u64le(d, p + 24)?).ok()?;
        r.extend_from_slice(d.get(p + 32..p.checked_add(32)?.checked_add(tam)?)?);
        if r.len() > max {
            return None;
        }
    }
    r.truncate(total);
    Some(r)
}
