//! Project 98 (MPP8): sin mapa de campos; registros de tamano fijo y datos variables en bloques
//! encadenados («FixDeferFix»).

use std::collections::{HashMap, HashSet};

use crate::bytes::{f64_en, i32_en, trozo, u16_en, u32_en, u8_en};
use crate::calculo;
use crate::calendario::{resolver_excepciones, tramo_de, Calendarios, ExcepcionCruda};
use crate::cfb::{Carpeta, Compuesto};
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::{
    semana_estandar, Asignacion, Calendario, Campo, Conversion, Dia, Duracion, LineaBase, Origen,
    Proyecto, Recurso, Restriccion, Semana, Tarea, TipoVinculo, Tramo, Unidad, Valor, Vinculo,
};
use crate::rtf;
use crate::texto;
use crate::tiempo::FechaHora;

use super::props::Props;
use super::tipos;

/// Datos de longitud variable: bloques encadenados dentro de «FixDeferFix».
struct Diferidos(Vec<u8>);

impl Diferidos {
    /// El dato al que remite `v` (offset real = -1 - v).
    fn dato(&self, v: i32) -> Option<Vec<u8>> {
        let off = -1i64 - v as i64;
        if off <= 0 || off as usize >= self.0.len() {
            return None;
        }
        let off = off as usize;
        let mut siguiente = i32_en(&self.0, off)?;
        let total = i32_en(&self.0, off + 4)?;
        if total < 0 || total as usize > self.0.len() {
            return None;
        }
        let total = total as usize;
        let mut salida = trozo(&self.0, off + 8, 28.min(total)).to_vec();
        let mut saltos = 0;
        while salida.len() < total && siguiente > 0 && saltos <= self.0.len() / 32 {
            let o = siguiente as usize;
            let parte = trozo(&self.0, o + 4, 32.min(total - salida.len()));
            if parte.is_empty() {
                break;
            }
            salida.extend_from_slice(parte);
            siguiente = i32_en(&self.0, o).unwrap_or(-1);
            saltos += 1;
        }
        Some(salida)
    }

    fn texto(&self, v: i32) -> Option<String> {
        texto::no_vacio(texto::utf16(&self.dato(v)?))
    }

    /// Datos extendidos: una lista de (clave -> valor).
    fn extendidos(&self, v: i32) -> HashMap<i32, Vec<u8>> {
        let mut m = HashMap::new();
        let Some(b) = self.dato(v) else { return m };
        let mut pos = 0usize;
        while let (Some(t), Some(clave)) = (u32_en(&b, pos), i32_en(&b, pos + 4)) {
            let t = t as usize;
            if t > b.len().saturating_sub(pos + 8) {
                break;
            }
            m.entry(clave)
                .or_insert_with(|| b[pos + 8..pos + 8 + t].to_vec());
            pos += 8 + t;
        }
        m
    }
}

/// Entero sin signo de 48 bits.
fn crudo6(b: &[u8], off: usize) -> Option<f64> {
    let t = b.get(off..off + 6)?;
    Some(t.iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64) as f64)
}

/// Importe de 6 bytes, en centesimas.
fn seis(b: &[u8], off: usize) -> Option<f64> {
    crudo6(b, off).map(|v| v / 100.0)
}

/// Trabajo de 6 bytes, en milesimas de minuto (como el de 8 bytes de las demas versiones): se
/// comprobo con legacy/sample98.mpp, cuyo gemelo MPX da 500 h donde el dato vale 30 000 000.
fn horas6(b: &[u8], off: usize) -> Option<f64> {
    crudo6(b, off).map(|v| v / 60_000.0)
}

fn fecha(b: &[u8], off: usize) -> Option<FechaHora> {
    tipos::fecha_hora(trozo(b, off, 4))
}

struct Tabla {
    fijos: Vec<u8>,
    dif: Diferidos,
}

fn tabla(cfb: &Compuesto, proyecto: Carpeta, nombre: &str) -> Tabla {
    let dir = cfb.carpeta(proyecto, nombre);
    Tabla {
        fijos: cfb.flujo_o_vacio(dir, "FixFix   0"),
        dif: Diferidos(cfb.flujo_o_vacio(dir, "FixDeferFix   0")),
    }
}

pub fn leer(cfb: &Compuesto) -> Resultado<Proyecto> {
    let Some(carpeta) = cfb.carpeta(cfb.raiz(), "   1") else {
        return Err(ErrorLectura::Cortado(
            "falta la carpeta del proyecto".into(),
        ));
    };
    let bruto = cfb
        .flujo(carpeta, "Props")
        .ok_or_else(|| ErrorLectura::Cortado("faltan las propiedades del proyecto".into()))?;
    let props = Props::leer_mpp8(&bruto);
    let mut p = Proyecto::nuevo(Origen::Mpp8);
    let nombre_calendario = super::propiedades_del_proyecto(&props, &mut p.propiedades);
    let conv = p.propiedades.conversion;
    let unidad = p.propiedades.unidad_duracion;
    let pagina = super::pagina_del_documento(cfb);

    p.calendarios = calendarios(&tabla(cfb, carpeta, "TBkndCal"));
    p.recursos = recursos(&tabla(cfb, carpeta, "TBkndRsc"), &p.calendarios, pagina);
    // Un calendario derivado se llama como su recurso.
    let nombres: HashMap<i32, String> = p
        .recursos
        .iter()
        .filter_map(|r| Some((r.calendario?, r.nombre.clone())))
        .collect();
    for c in p.calendarios.iter_mut().filter(|c| c.base.is_some()) {
        if let Some(n) = nombres.get(&c.uid) {
            c.nombre = n.clone();
        }
    }
    // Los calendarios derivados que no usa ningun recurso no se entregan.
    p.calendarios
        .retain(|c| c.base.is_none() || nombres.contains_key(&c.uid));
    p.propiedades.calendario =
        calculo::calendario_del_proyecto(&p, None, nombre_calendario.as_deref());

    p.tareas = tareas(&tabla(cfb, carpeta, "TBkndTask"), &conv, unidad, pagina);
    calculo::ordenar_por_id(&mut p.tareas);
    let madres = calculo::madres_por_nivel(&p.tareas);
    calculo::aplicar_jerarquia(&mut p.tareas, &madres, false);
    {
        let cs = Calendarios::nuevo(&p.calendarios);
        for t in &mut p.tareas {
            t.holgura_total = calculo::holgura_total(t, &cs, p.propiedades.calendario, &conv);
            t.critica = calculo::es_critica(t, &conv, p.propiedades.limite_critica, false);
        }
    }
    let vs = vinculos(&tabla(cfb, carpeta, "TBkndCons").fijos);
    calculo::repartir_vinculos(&mut p.tareas, vs);
    p.asignaciones = asignaciones(&tabla(cfb, carpeta, "TBkndAssn").fijos, &p);
    calculo::completar_fechas_del_proyecto(&mut p);
    Ok(p)
}

fn tareas(t: &Tabla, conv: &Conversion, unidad_proyecto: Unidad, pagina: u32) -> Vec<Tarea> {
    let tam = if t.fijos.len() % 316 == 0 { 316 } else { 366 };
    let mut salida = Vec::new();
    let mut vistos = HashSet::new();
    for r in t.fijos.chunks_exact(tam) {
        let (Some(uid), Some(id)) = (i32_en(r, 0), i32_en(r, 4)) else {
            continue;
        };
        if uid < 1 || r[8] & 0x01 != 0 {
            continue;
        }
        // Regla empirica de eliminacion sobre el indicador del offset 272.
        let e = u16_en(r, 272).unwrap_or(0);
        if e & 0xC0 == 0 && e & 0x03 != 0 && e != 0x0031 && e != 0x203D {
            continue;
        }
        if !vistos.insert(uid) {
            continue;
        }
        let mut x = Tarea::nueva(uid, id);
        let u = |codigo: Option<u16>| {
            codigo
                .and_then(|c| tipos::unidad(c).0)
                .unwrap_or(unidad_proyecto)
        };
        let unidad = u(u16_en(r, 72));
        x.nombre = i32_en(r, 264)
            .and_then(|v| t.dif.texto(v))
            .unwrap_or_default();
        x.hito = r[12] & 0x01 != 0;
        x.fin = fecha(r, 20);
        x.fin_temprano = x.fin;
        x.inicio_tardio = fecha(r, 24);
        x.nivel = u16_en(r, 48).unwrap_or(1) as i32;
        x.duracion = i32_en(r, 68).and_then(|d| tipos::duracion(d, unidad, conv));
        x.restriccion = Restriccion::de_codigo(u16_en(r, 88).unwrap_or(0) as u32);
        x.inicio = fecha(r, 96);
        x.inicio_temprano = x.inicio;
        x.inicio_real = fecha(r, 104);
        x.fin_real = fecha(r, 108);
        x.fecha_restriccion = fecha(r, 120);
        x.prioridad = u16_en(r, 128).map(|v| (v.min(9) as i32 + 1) * 100);
        x.porcentaje = u16_en(r, 130).filter(|v| *v <= 100).map(f64::from);
        x.porcentaje_trabajo = u16_en(r, 132).filter(|v| *v <= 100).map(f64::from);
        x.fin_tardio = fecha(r, 160);
        x.trabajo = horas6(r, 168).map(|h| Duracion::nueva(h, Unidad::Horas));
        x.costo = seis(r, 222);
        x.costo_fijo = seis(r, 228);
        x.costo_real = seis(r, 234);
        let (lb_i, lb_f) = (fecha(r, 112), fecha(r, 116));
        if lb_i.is_some() || lb_f.is_some() {
            x.lineas_base.push(LineaBase {
                numero: 0,
                inicio: lb_i,
                fin: lb_f,
                duracion: i32_en(r, 82).and_then(|d| tipos::duracion(d, unidad, conv)),
                trabajo: horas6(r, 174),
                costo: seis(r, 246),
            });
        }

        let ext = i32_en(r, 312)
            .map(|v| t.dif.extendidos(v))
            .unwrap_or_default();
        let ref_texto = |clave: i32| {
            ext.get(&clave)
                .and_then(|b| i32_en(b, 0))
                .and_then(|v| t.dif.texto(v))
        };
        x.edt = ref_texto(104);
        let mut campos: Vec<Campo> = Vec::new();
        let mut poner = |nombre: String, v: Option<Valor>| {
            if let Some(valor) = v {
                campos.push(Campo { nombre, valor });
            }
        };
        for n in 1..=30i32 {
            let clave = if n <= 10 { 105 + n } else { 173 + n };
            poner(format!("Text{n}"), ref_texto(clave).map(Valor::Texto));
        }
        for n in 1..=20i32 {
            let clave = if n <= 10 { 136 + n } else { 193 + n };
            poner(
                format!("Number{n}"),
                ext.get(&clave)
                    .and_then(|b| f64_en(b, 0))
                    .filter(|v| *v != 0.0)
                    .map(Valor::Numero),
            );
        }
        for n in 1..=10i32 {
            poner(
                format!("Date{n}"),
                ext.get(&(173 + n))
                    .and_then(|b| fecha(b, 0))
                    .map(Valor::Fecha),
            );
        }
        for n in 1..=10i32 {
            poner(
                format!("Start{n}"),
                ext.get(&(114 + 2 * n))
                    .and_then(|b| fecha(b, 0))
                    .map(Valor::Fecha),
            );
        }
        for n in 1..=10i32 {
            poner(
                format!("Finish{n}"),
                ext.get(&(115 + 2 * n))
                    .and_then(|b| fecha(b, 0))
                    .map(Valor::Fecha),
            );
        }
        for n in 1..=10i32 {
            poner(
                format!("Cost{n}"),
                ext.get(&(236 + n))
                    .and_then(|b| seis(b, 0))
                    .filter(|v| *v != 0.0)
                    .map(Valor::Costo),
            );
        }
        for n in 1..=10i32 {
            let du = u(ext.get(&(146 + 2 * n)).and_then(|b| u16_en(b, 0)));
            let d = ext
                .get(&(145 + 2 * n))
                .and_then(|b| i32_en(b, 0))
                .and_then(|d| tipos::duracion(d, du, conv));
            poner(
                format!("Duration{n}"),
                d.filter(|d| d.valor != 0.0).map(Valor::Duracion),
            );
        }
        // Marcas. En los registros de 316 bytes: bits 1 a 20 de los tres bytes del offset 268,
        // validados por la mascara de 20 bits del offset 303 (cuyo bit 0 corresponde a la Marca1).
        // En los de 366 (MPP8 guardado por Project 2000 o posterior): tres bytes en el offset 353,
        // con la Marca1 en el bit 0. Comprobado con legacy/mpp8flags2.mpp y generated/task-flags.
        let tres = |off: usize| {
            (0..3).fold(0u32, |a, k| {
                a | (u8_en(r, off + k).unwrap_or(0) as u32) << (8 * k)
            })
        };
        let bits = if tam == 366 {
            tres(353)
        } else {
            (tres(268) >> 1) & tres(303)
        };
        for n in 1..=20u32 {
            poner(
                format!("Flag{n}"),
                (bits & (1 << (n - 1)) != 0).then_some(Valor::SiNo(true)),
            );
        }
        x.campos = campos;
        x.hipervinculo = ext
            .get(&236)
            .and_then(|b| i32_en(b, 0))
            .and_then(|v| t.dif.dato(v))
            .and_then(|b| hipervinculo(&b));
        x.notas = ext
            .get(&247)
            .and_then(|b| i32_en(b, 0))
            .and_then(|v| t.dif.dato(v))
            .and_then(|b| rtf::nota(&b, pagina));
        if x.notas.is_none() && tam == 366 {
            // Bloque auxiliar cuyo offset 8 remite al texto; solo vale si es RTF.
            x.notas = i32_en(r, 362)
                .and_then(|v| t.dif.dato(v))
                .filter(|b| b.len() >= 12)
                .and_then(|b| i32_en(&b, 8))
                .and_then(|v| t.dif.dato(v))
                .filter(|b| b.contains(&b'{'))
                .and_then(|b| rtf::nota(&b, pagina));
        }
        salida.push(x);
    }
    salida
}

/// Misma estructura que en las demas versiones: cuatro textos con cabecera de 12 bytes cada uno.
fn hipervinculo(b: &[u8]) -> Option<String> {
    let mut textos = Vec::new();
    let mut pos = 12usize;
    for _ in 0..4 {
        let Some(largo) = u32_en(b, pos) else { break };
        textos.push(texto::utf16(trozo(b, pos + 12, largo as usize)));
        pos = pos.saturating_add(12).saturating_add(largo as usize);
    }
    textos
        .get(1)
        .cloned()
        .and_then(texto::no_vacio)
        .or_else(|| textos.first().cloned().and_then(texto::no_vacio))
}

fn recursos(t: &Tabla, cals: &[Calendario], pagina: u32) -> Vec<Recurso> {
    let mut salida = Vec::new();
    let mut vistos = HashSet::new();
    for r in t.fijos.chunks_exact(196) {
        let (Some(uid), Some(id)) = (i32_en(r, 0), i32_en(r, 4)) else {
            continue;
        };
        if uid < 1 || r[8] & 0x01 != 0 || u16_en(r, 164) != Some(0) || !vistos.insert(uid) {
            continue;
        }
        let mut x = Recurso::nuevo(uid, id);
        x.calendario = i32_en(r, 24).filter(|c| cals.iter().any(|k| k.uid == *c));
        x.tasa = f64_en(r, 36);
        x.tasa_extra = f64_en(r, 44);
        x.capacidad = i32_en(r, 52).map(|v| v as f64 / 100.0);
        x.trabajo = horas6(r, 56).map(|h| Duracion::nueva(h, Unidad::Horas));
        x.costo_por_uso = seis(r, 80);
        x.costo = seis(r, 120);
        x.nombre = i32_en(r, 156)
            .and_then(|v| t.dif.texto(v))
            .unwrap_or_default();
        x.iniciales = i32_en(r, 160).and_then(|v| t.dif.texto(v));
        let ext = i32_en(r, 192)
            .map(|v| t.dif.extendidos(v))
            .unwrap_or_default();
        let ref_texto = |clave: i32| {
            ext.get(&clave)
                .and_then(|b| i32_en(b, 0))
                .and_then(|v| t.dif.texto(v))
        };
        x.grupo = ref_texto(61);
        x.correo = ref_texto(63);
        for n in 1..=30i32 {
            if let Some(s) = ref_texto(63 + n) {
                x.campos.push(Campo {
                    nombre: format!("Text{n}"),
                    valor: Valor::Texto(s),
                });
            }
        }
        for n in 1..=20i32 {
            if let Some(v) = ext
                .get(&(113 + n))
                .and_then(|b| f64_en(b, 0))
                .filter(|v| *v != 0.0)
            {
                x.campos.push(Campo {
                    nombre: format!("Number{n}"),
                    valor: Valor::Numero(v),
                });
            }
        }
        x.notas = ext
            .get(&169)
            .and_then(|b| i32_en(b, 0))
            .and_then(|v| t.dif.dato(v))
            .and_then(|b| rtf::nota(&b, pagina));
        salida.push(x);
    }
    salida.sort_by_key(|r| r.id);
    salida
}

fn asignaciones(fijos: &[u8], p: &Proyecto) -> Vec<Asignacion> {
    let tareas: HashSet<i32> = p.tareas.iter().map(|t| t.uid).collect();
    let recursos: HashSet<i32> = p.recursos.iter().map(|r| r.uid).collect();
    let leer = |tam: usize| -> (Vec<Asignacion>, usize) {
        let mut salida = Vec::new();
        let mut huerfanas = 0;
        let mut pares = HashSet::new();
        for r in fijos.chunks_exact(tam) {
            let (Some(uid), Some(tarea), Some(recurso)) =
                (i32_en(r, 0), i32_en(r, 16), i32_en(r, 20))
            else {
                continue;
            };
            // En esta tabla no hay cabeceras: el ID unico 0 es una asignacion real.
            if uid < 0 || r[168] == 2 {
                continue;
            }
            if !tareas.contains(&tarea) || !recursos.contains(&recurso) {
                if !tareas.contains(&tarea) && !recursos.contains(&recurso) {
                    huerfanas += 1;
                }
                continue;
            }
            if !pares.insert((tarea, recurso)) {
                continue;
            }
            let mut a = Asignacion::nueva(uid, tarea, Some(recurso));
            a.inicio = fecha(r, 24);
            a.fin = fecha(r, 28);
            a.unidades = u16_en(r, 80).map(|v| v as f64 / 100.0);
            a.trabajo = horas6(r, 84);
            a.trabajo_real = horas6(r, 96);
            a.costo = seis(r, 132);
            salida.push(a);
        }
        (salida, huerfanas)
    };
    // 204 bytes por registro, o 238 si el flujo no cuadra con 204.
    if fijos.len() % 204 != 0 {
        return leer(238).0;
    }
    let (con204, huerfanas) = leer(204);
    if huerfanas > 0 && fijos.len() % 238 == 0 {
        return leer(238).0;
    }
    con204
}

fn vinculos(fijos: &[u8]) -> Vec<Vinculo> {
    // En Project 98 la posposicion se convierte con divisores fijos, no con los del proyecto.
    let fija = Conversion::default();
    let mut salida = Vec::new();
    for r in fijos.chunks_exact(36) {
        let (Some(pred), Some(suc), Some(tipo), Some(unidad), Some(decimas), Some(borrado)) = (
            i32_en(r, 12),
            i32_en(r, 16),
            u16_en(r, 20),
            u16_en(r, 22),
            i32_en(r, 24),
            i32_en(r, 28),
        ) else {
            continue;
        };
        if borrado != 0 || pred <= 0 || suc <= 0 {
            continue;
        }
        let u = tipos::unidad(unidad).0.unwrap_or(Unidad::Dias);
        salida.push(Vinculo {
            predecesora: pred,
            sucesora: suc,
            tipo: TipoVinculo::de_codigo(tipo as u32),
            posposicion: tipos::posposicion(decimas, u, &fija),
        });
    }
    salida
}

fn tramos(b: &[u8], n: usize, off_comienzos: usize, off_duraciones: usize) -> Vec<Tramo> {
    (0..n.min(3))
        .filter_map(|k| {
            let ini = u16_en(b, off_comienzos + 2 * k)?;
            let dur = u16_en(b, off_duraciones + 4 * k)?;
            tramo_de(tipos::hora(ini) as u32, dur as u32 / 10)
        })
        .collect()
}

fn calendarios(t: &Tabla) -> Vec<Calendario> {
    let estandar = semana_estandar();
    let mut salida: Vec<Calendario> = Vec::new();
    let mut vistos = HashSet::new();
    for r in t.fijos.chunks_exact(36) {
        let (Some(uid), Some(base)) = (i32_en(r, 0), i32_en(r, 4)) else {
            continue;
        };
        if uid < 1 || !vistos.insert(uid) {
            continue;
        }
        let derivado = base > 0 && base != uid;
        let mut c = Calendario::nuevo(uid, "");
        c.base = derivado.then_some(base);
        if !derivado {
            c.nombre = i32_en(r, 20)
                .and_then(|v| t.dif.texto(v))
                .unwrap_or_default();
        }
        let ext = i32_en(r, 32)
            .map(|v| t.dif.extendidos(v))
            .unwrap_or_default();
        let datos = ext
            .get(&8)
            .and_then(|b| i32_en(b, 0))
            .and_then(|v| t.dif.dato(v));
        // Un dia «por defecto» hereda en un calendario derivado y vale la semana estandar en uno base.
        let por_defecto = |i: usize| {
            if derivado {
                Dia::Heredado
            } else {
                estandar[i].clone()
            }
        };
        match datos {
            Some(b) => {
                let semana: Semana = std::array::from_fn(|i| {
                    let d = trozo(&b, 4 + 40 * ((i + 1) % 7), 40);
                    match (u16_en(d, 0), u16_en(d, 2)) {
                        (Some(1), _) | (None, _) | (_, None) => por_defecto(i),
                        (_, Some(n)) => {
                            let tr = tramos(d, n as usize, 8, 16);
                            if tr.is_empty() {
                                Dia::NoLaborable
                            } else {
                                Dia::Laborable(tr)
                            }
                        }
                    }
                });
                c.semana = semana;
                let n = (u16_en(&b, 0).unwrap_or(0) as usize).min(b.len().saturating_sub(284) / 44);
                let crudas = (0..n)
                    .filter_map(|k| {
                        let e = trozo(&b, 284 + 44 * k, 44);
                        let desde = tipos::fecha(u16_en(e, 0)?)?;
                        let hasta = tipos::fecha(u16_en(e, 2)?).unwrap_or(desde);
                        Some(ExcepcionCruda {
                            nombre: None,
                            desde,
                            hasta: Some(hasta),
                            tramos: tramos(e, u16_en(e, 6)? as usize, 12, 20),
                            regla: None,
                            repeticiones: 0,
                            diaria: false,
                        })
                    })
                    .collect();
                c.excepciones = resolver_excepciones(crudas);
            }
            None => c.semana = std::array::from_fn(por_defecto),
        }
        salida.push(c);
    }
    // Un derivado cuyo base no existe se descarta.
    let existentes: HashSet<i32> = salida.iter().map(|c| c.uid).collect();
    salida.retain(|c| c.base.is_none_or(|b| existentes.contains(&b)));
    salida
}
