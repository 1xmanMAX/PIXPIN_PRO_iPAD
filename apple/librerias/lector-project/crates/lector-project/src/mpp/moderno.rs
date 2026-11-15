//! MPP9 (Project 2000-2003), MPP12 (2007) y MPP14 (2010-2024): mismos bloques, distinto reparto.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::bytes::{f64_en, i32_en, trozo, u16_en, u32_en};
use crate::calculo;
use crate::calendario::Calendarios;
use crate::cfb::{Carpeta, Compuesto};
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::{
    Asignacion, Duracion, Entidad, LineaBase, Origen, Proyecto, Recurso, Restriccion, Tarea,
    TipoRecurso, TipoVinculo, Unidad, Vinculo,
};
use crate::rtf;
use crate::texto;

use super::bloques::{descifrar, Fijos, Variables};
use super::calendarios;
use super::campos::Mapa;
use super::personalizados::{self, Listas};
use super::props::Props;
use super::registro::{bit, bit_de_palabra, Contexto, Registro};
use super::tipos;

/// Tope de lectura de un registro de tarea en MPP9/MPP12.
const MAX_REGISTRO: usize = 768;

/// Los flujos de una carpeta «TBknd…».
struct Tabla {
    fijos: Fijos,
    fijos2: Fijos,
    var: Variables,
    props: Props,
}

struct Lector<'a> {
    cfb: &'a Compuesto<'a>,
    proyecto: Option<Carpeta>,
    ctx: Contexto,
    /// Mascara XOR de los flujos cifrados (0 = sin cifrar).
    mascara: u8,
}

impl<'a> Lector<'a> {
    /// `tam`: tamano del elemento de FixedMeta; `tam2`: candidatos para Fixed2Meta;
    /// `cifrados`: si FixedData/Fixed2Data y Props de esta tabla van cifrados.
    fn tabla(
        &self,
        nombre: &str,
        tam: usize,
        tam2: &[usize],
        cifrados: bool,
        props_cifrado: bool,
    ) -> Tabla {
        let dir = self.proyecto.and_then(|p| self.cfb.carpeta(p, nombre));
        let m = if cifrados { self.mascara } else { 0 };
        let f = |n: &str| self.cfb.flujo_o_vacio(dir, n);
        let fijos = Fijos::leer(f("FixedMeta"), tam, descifrar(f("FixedData"), m));
        let meta2 = f("Fixed2Meta");
        let t2 = Fijos::elegir_tamano(meta2.len(), tam2, fijos.cantidad());
        let fijos2 = Fijos::leer(meta2, t2, descifrar(f("Fixed2Data"), m));
        let var = Variables::leer(&f("VarMeta"), f("Var2Data"), self.ctx.ver == 9);
        let props = Props::leer(&descifrar(
            f("Props"),
            if props_cifrado { self.mascara } else { 0 },
        ));
        Tabla {
            fijos,
            fijos2,
            var,
            props,
        }
    }

    fn mapa(&self, props: &Props, e: Entidad, principal: u32, secundaria: u32) -> Mapa {
        let mpp9 = self.ctx.ver == 9;
        let col = self.ctx.columna();
        if let Some(b) = props.bytes(principal) {
            let m = Mapa::leer(e, b, mpp9, None);
            if !m.vacio() {
                return m;
            }
        }
        if let Some(b) = props.bytes(secundaria) {
            // El mapa secundario es reducido: lo que no cita se busca en las ubicaciones por defecto.
            let m = Mapa::leer(e, b, mpp9, Some(col));
            if !m.vacio() {
                return m;
            }
        }
        Mapa::por_defecto(e, col)
    }
}

pub fn leer(cfb: &Compuesto, ver: u8, app: u32) -> Resultado<Proyecto> {
    let raiz = cfb.raiz();
    let (nombre_props, nombre_carpeta, origen) = match ver {
        9 => ("Props9", "   19", Origen::Mpp9),
        12 => ("Props12", "   112", Origen::Mpp12),
        _ => ("Props14", "   114", Origen::Mpp14),
    };
    // Contrasena y cifrado: en el «Props» de la raiz.
    let props_raiz = Props::leer(&cfb.flujo_o_vacio(Some(raiz), nombre_props));
    let proteccion = props_raiz.u8(893_386_752).unwrap_or(0);
    if proteccion & 0x01 != 0 && (ver != 14 || props_raiz.hay(893_386_756)) {
        return Err(ErrorLectura::ConContrasena);
    }
    let codigo = props_raiz.u8(893_386_759).unwrap_or(0);
    let mascara = if proteccion != 0 && codigo != 0 {
        0xFF - codigo
    } else {
        0
    };

    let Some(carpeta) = cfb.carpeta(raiz, nombre_carpeta) else {
        return Err(ErrorLectura::Cortado(
            "falta la carpeta del proyecto".into(),
        ));
    };
    let bruto = cfb
        .flujo(carpeta, "Props")
        .ok_or_else(|| ErrorLectura::Cortado("faltan las propiedades del proyecto".into()))?;
    let props = Props::leer(&descifrar(bruto, mascara));

    let mut p = Proyecto::nuevo(origen);
    let nombre_calendario = super::propiedades_del_proyecto(&props, &mut p.propiedades);
    let ctx = Contexto {
        ver,
        app,
        conv: p.propiedades.conversion,
        unidad: p.propiedades.unidad_duracion,
        pagina: super::pagina_del_documento(cfb),
    };
    let l = Lector {
        cfb,
        proyecto: Some(carpeta),
        ctx,
        mascara,
    };
    let mpp9 = ver == 9;

    let listas = Listas::leer(cfb, cfb.carpeta(carpeta, "TBkndOutlCode"), &l.ctx);

    // Calendarios.
    let defecto = calendarios::horas_por_defecto(props.bytes(37_753_736), mpp9);
    let mut cals = calendarios::leer(
        cfb,
        cfb.carpeta(carpeta, "TBkndCal"),
        &l.ctx,
        mascara,
        &defecto,
    );

    // Recursos.
    let t_rec = l.tabla(
        "TBkndRsc",
        37,
        if ver == 12 { &[49] } else { &[50, 51, 49] },
        true,
        true,
    );
    let mapa_rec = l.mapa(&props, Entidad::Recurso, 131_093, 50_331_669);
    p.recursos = recursos(&l, &t_rec, &mapa_rec, &listas);
    let validos: HashSet<i32> = p.recursos.iter().map(|r| r.uid).collect();
    // Los calendarios derivados son de un recurso: sin recurso valido no se entregan.
    cals.retain(|c| c.base.is_none() || c.recurso.is_some_and(|r| validos.contains(&r)));
    let de_recursos = calendarios::de_recursos(&cals);
    for r in &mut p.recursos {
        r.calendario = de_recursos.get(&r.uid).copied();
    }
    for c in &mut cals {
        if c.base.is_some() {
            if let Some(r) = c
                .recurso
                .and_then(|u| p.recursos.iter().find(|r| r.uid == u))
            {
                c.nombre = r.nombre.clone();
            }
        }
    }
    p.calendarios = cals;
    p.propiedades.calendario =
        calculo::calendario_del_proyecto(&p, None, nombre_calendario.as_deref());

    // Tareas.
    let t_tar = l.tabla(
        "TBkndTask",
        47,
        if ver == 12 {
            &[86]
        } else {
            &[92, 93, 94, 95, 96, 86]
        },
        mpp9,
        true,
    );
    let mapa_tar = l.mapa(&props, Entidad::Tarea, 131_092, 50_331_668);
    let leidas = tareas(&l, &t_tar, &mapa_tar, &listas, &p);
    p.tareas = leidas.tareas;
    let madres = calculo::madres_por_uid(&p.tareas, &leidas.madres);
    calculo::aplicar_jerarquia(&mut p.tareas, &madres, false);

    // Holgura total y critica: no se guardan.
    {
        let cs = Calendarios::nuevo(&p.calendarios);
        let conv = p.propiedades.conversion;
        for t in p.tareas.iter_mut().filter(|t| !t.nula) {
            t.holgura_total = calculo::holgura_total(t, &cs, p.propiedades.calendario, &conv);
            t.critica = calculo::es_critica(
                t,
                &conv,
                p.propiedades.limite_critica,
                leidas.con_textos.contains(&t.uid),
            );
        }
    }

    // Vinculos y asignaciones.
    let vs = vinculos(&l);
    calculo::repartir_vinculos(&mut p.tareas, vs);
    let t_asg = l.tabla("TBkndAssn", 34, &[53], true, false);
    let mapa_asg = l.mapa(&props, Entidad::Asignacion, 131_095, 50_331_671);
    p.asignaciones = asignaciones(&l, &t_asg, &mapa_asg, &listas, &p);

    // Alias de los campos personalizados.
    if mpp9 {
        personalizados::alias_mpp9(&props, &mut p.alias);
    } else {
        personalizados::alias_de_tabla(&t_tar.props, &mut p.alias);
        personalizados::alias_de_tabla(&t_rec.props, &mut p.alias);
        personalizados::alias_de_tabla(&t_asg.props, &mut p.alias);
    }
    calculo::completar_fechas_del_proyecto(&mut p);
    Ok(p)
}

fn recursos(l: &Lector, t: &Tabla, mapa: &Mapa, listas: &Listas) -> Vec<Recurso> {
    let ctx = &l.ctx;
    let mut salida: Vec<Recurso> = Vec::new();
    let mut indice: HashMap<i32, usize> = HashMap::new();
    for i in 3..t.fijos.cantidad() {
        if t.fijos.indicadores(i) & 0x06 != 0 {
            continue;
        }
        let Some(r) = t.fijos.registro(i) else {
            continue;
        };
        if r.len() < mapa.necesario[0] {
            continue;
        }
        let meta = t.fijos.elemento(i);
        let meta2 = t.fijos2.elemento(i);
        let mut reg = Registro {
            f0: Cow::Borrowed(r),
            f1: t.fijos2.registro(i).unwrap_or(&[]),
            uid: 0,
            var: &t.var,
            mapa,
            ctx,
        };
        let Some(uid) = reg.i32(27) else { continue };
        if !t.var.tiene(uid) {
            continue; // restos sin datos
        }
        reg.uid = uid;
        let mut x = Recurso::nuevo(uid, reg.i32(0).unwrap_or(0));
        x.nombre = reg.texto(1).unwrap_or_default();
        if uid == 0 && x.nombre.is_empty() {
            continue; // el recurso interno que Project crea en todos los archivos
        }
        let de_trabajo = if ctx.v2013() {
            bit(meta, 12, 0x10)
        } else {
            bit(meta, 9, 0x02)
        };
        x.tipo = if de_trabajo {
            TipoRecurso::Trabajo
        } else if ctx.ver != 9 && bit(meta2, 8, 0x10) {
            TipoRecurso::Costo
        } else {
            TipoRecurso::Material
        };
        x.iniciales = reg.texto(2);
        x.grupo = reg.texto(3);
        x.correo = reg.texto(35);
        x.etiqueta_material = reg.texto(299);
        x.codigo = reg.texto(10);
        x.capacidad = reg.f64(4).map(|v| v / 100.0);
        x.tasa = reg.f64(6);
        x.tasa_extra = reg.f64(7);
        x.costo_por_uso = reg.moneda(18);
        x.costo = reg.moneda(12);
        x.trabajo = reg.horas(13).map(|h| Duracion::nueva(h, Unidad::Horas));
        x.notas = reg
            .bytes(20)
            .or_else(|| reg.bytes(28))
            .and_then(|b| rtf::nota(b, ctx.pagina));
        // La Marca10 va antes que la Marca1.
        let marca = |n: u8| -> bool {
            let n = n as u32;
            if ctx.v2013() {
                match n {
                    10 => bit_de_palabra(meta, 19, 6),
                    1..=9 => bit_de_palabra(meta, 19, 6 + n),
                    _ => bit_de_palabra(meta, 24, n - 4),
                }
            } else {
                match n {
                    10 => bit_de_palabra(meta, 28, 5),
                    1..=9 => bit_de_palabra(meta, 28, 5 + n),
                    _ => bit_de_palabra(meta, 28, 4 + n),
                }
            }
        };
        x.campos = personalizados::leer(&reg, Entidad::Recurso, listas, &marca);
        match indice.get(&uid) {
            // Repetidos: en MPP9 vale el ultimo; en MPP12/14, el primero.
            Some(&k) if ctx.ver == 9 => salida[k] = x,
            Some(_) => {}
            None => {
                indice.insert(uid, salida.len());
                salida.push(x);
            }
        }
    }
    salida.sort_by_key(|r| r.id);
    salida
}

struct Leidas {
    tareas: Vec<Tarea>,
    /// ID unico de la madre segun el archivo.
    madres: HashMap<i32, i32>,
    /// Tareas manuales con textos en lugar de fechas: nunca son criticas.
    con_textos: HashSet<i32>,
}

fn tareas(l: &Lector, t: &Tabla, mapa: &Mapa, listas: &Listas, p: &Proyecto) -> Leidas {
    let ctx = &l.ctx;
    let v14 = ctx.ver == 14;
    let corto = if ctx.ver == 9 { 8 } else { 16 };
    let mut completas: Vec<(f64, Tarea)> = Vec::new();
    let mut nulas: Vec<Tarea> = Vec::new();
    let mut vistos: HashSet<i32> = HashSet::new();
    let mut madres = HashMap::new();
    let mut con_textos = HashSet::new();
    for i in 3..t.fijos.cantidad() {
        let ind = t.fijos.indicadores(i);
        let Some(r) = t.fijos.registro(i) else {
            continue;
        };
        if ind & 0x02 != 0 {
            continue; // eliminada: el registro sigue ahi con los datos viejos
        }
        if ind & 0x04 != 0 {
            let r = trozo(r, 0, corto);
            if let (Some(uid), Some(id)) = (i32_en(r, 0), i32_en(r, 4)) {
                if uid > 0 {
                    nulas.push(Tarea::nula(uid, id));
                }
            }
            continue;
        }
        let limite = if v14 {
            mapa.necesario[0].max(1)
        } else {
            MAX_REGISTRO
        };
        let mut f0 = Cow::Borrowed(trozo(r, 0, limite));
        let truncado = f0.len() < mapa.necesario[0];
        if truncado {
            if ctx.ver == 9 {
                continue;
            }
            // En MPP14 (y para la tarea 0 de MPP12) se completa con ceros y se lee igual.
            let mut v = f0.into_owned();
            v.resize(mapa.necesario[0], 0);
            f0 = Cow::Owned(v);
        }
        let f1 = t.fijos2.registro(i).unwrap_or(&[]);
        let meta = t.fijos.elemento(i);
        let meta2 = t.fijos2.elemento(i);
        let mut reg = Registro {
            f0,
            f1,
            uid: 0,
            var: &t.var,
            mapa,
            ctx,
        };
        let Some(uid) = reg.i32(86) else { continue };
        if truncado && ctx.ver == 12 && uid != 0 {
            continue;
        }
        reg.uid = uid;
        let id = reg.i32(23).unwrap_or(0);
        if vistos.contains(&uid) {
            continue; // repetido: vale el primero
        }
        let nombre = reg.texto(14);
        if nombre.is_none() && !t.var.tiene(uid) && uid != 0 {
            continue; // resto de una tarea borrada
        }

        // Comienzo, fin y duracion: en MPP14 hay un juego «programado» y otro «del usuario».
        let manual =
            v14 && meta2.len() >= 12 && bit(meta2, 8, if ctx.v2013() { 0x80 } else { 0x08 });
        let activa =
            !v14 || meta2.len() < 12 || bit(meta2, 8, if ctx.v2013() { 0x40 } else { 0x04 });
        let (inicio, fin, duracion);
        if v14 {
            let (ip, fp, dp) = (reg.fecha(35), reg.fecha(36), reg.duracion(29, 181));
            let (iu, fu) = (reg.fecha(1283), reg.fecha(1284));
            if manual {
                inicio = iu.or(ip);
                fin = fu.or(fp);
                duracion = reg.duracion(1288, 1289).or(dp);
            } else {
                inicio = ip.or(iu);
                fin = fp.or(fu);
                duracion = dp.or_else(|| reg.duracion(1288, 1289));
            }
        } else {
            inicio = reg.fecha(35);
            fin = reg.fecha(36);
            duracion = reg.duracion(29, 181);
        }
        if nombre.is_none() && inicio.is_none() && fin.is_none() && uid != 0 {
            // Registro completo sin nombre ni fechas: una fila en blanco.
            vistos.insert(uid);
            nulas.push(Tarea::nula(uid, id));
            continue;
        }
        vistos.insert(uid);

        let mut x = Tarea::nueva(uid, id);
        x.nombre = nombre.unwrap_or_default();
        x.edt = reg.texto(16);
        x.nivel = reg
            .u16(249)
            .or_else(|| reg.u16(85))
            .map(|v| v as i16 as i32)
            .unwrap_or(if uid == 0 { 0 } else { 1 })
            .clamp(0, 1000);
        if let Some(m) = reg.i32(160) {
            madres.insert(uid, m);
        }
        x.inicio = inicio;
        x.fin = fin;
        x.duracion = duracion;
        x.manual = manual;
        x.activa = activa;
        x.trabajo = reg.horas(0).map(|h| Duracion::nueva(h, Unidad::Horas));
        x.inicio_real = reg.fecha(41);
        x.fin_real = reg.fecha(42);
        x.inicio_temprano = reg.fecha(37);
        x.fin_temprano = reg.fecha(38);
        x.inicio_tardio = reg.fecha(39);
        x.fin_tardio = reg.fecha(40);
        x.porcentaje = reg.porcentaje(32);
        x.porcentaje_trabajo = reg.porcentaje(33);
        x.hito = if ctx.v2013() {
            bit(meta, 10, 0x02)
        } else {
            bit(meta, 8, 0x20)
        };
        x.holgura_libre = reg.duracion(21, 181);
        x.costo = reg.moneda(5);
        x.costo_real = reg.moneda(7);
        x.costo_fijo = reg.moneda(8);
        x.restriccion = Restriccion::de_codigo(reg.u16(17).unwrap_or(0) as u32);
        x.fecha_restriccion = reg.fecha(18);
        x.fecha_limite = reg.fecha(437);
        x.prioridad = reg.u16(25).map(|v| (v as i32).min(1000));
        x.calendario = reg
            .i32(401)
            .filter(|c| *c > 0 && p.calendarios.iter().any(|k| k.uid == *c));
        x.notas = reg
            .bytes(15)
            .or_else(|| reg.bytes(94))
            .and_then(|b| rtf::nota(b, ctx.pagina));
        x.hipervinculo = reg.bytes(215).and_then(hipervinculo);
        x.subproyecto = reg.i32(458).is_some_and(|v| v != 0);
        x.externa = reg.i32(255).is_some_and(|v| v != 0);

        // Ajustes heredados de la practica para restricciones tardias.
        match x.restriccion {
            Restriccion::LoMasTardePosible => {
                if let (Some(a), Some(b)) = (x.inicio, x.inicio_tardio) {
                    if a < b {
                        x.inicio = Some(b);
                    }
                }
                if let (Some(a), Some(b)) = (x.fin, x.fin_tardio) {
                    if a < b {
                        x.fin = Some(b);
                    }
                }
            }
            Restriccion::NoComenzarDespuesDel | Restriccion::NoFinalizarDespuesDel => {
                if let (Some(a), Some(b), Some(tardio)) = (x.inicio, x.fin, x.fin_tardio) {
                    if b < a {
                        x.fin = Some(tardio);
                    }
                }
            }
            _ => {}
        }
        if manual
            && x.inicio_real.is_none()
            && [1285u16, 1286, 1287]
                .iter()
                .any(|&c| reg.bytes(c).is_some())
        {
            con_textos.insert(uid);
        }
        x.lineas_base = lineas_base(&reg, v14);
        let marca = |n: u8| -> bool {
            let n = n as u32;
            if ctx.v2013() {
                if n <= 10 {
                    bit_de_palabra(meta, 24, n)
                } else {
                    bit_de_palabra(meta, 33, n - 10)
                }
            } else if v14 {
                bit_de_palabra(meta, 35, 5 + n)
            } else {
                let k = 4 + n as usize; // 20 bits seguidos desde el bit 5 del byte 37
                bit(meta, 37 + k / 8, 1 << (k % 8))
            }
        };
        x.campos = personalizados::leer(&reg, Entidad::Tarea, listas, &marca);

        // Clave de posicion (orden verdadero de la tabla) en MPP12/14; en MPP9, el ID.
        let clave = if ctx.ver == 9 {
            id as f64
        } else {
            f64_en(reg.f1, 16).unwrap_or(id as f64)
        };
        completas.push((clave, x));
    }

    completas.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    // Una nula no puede repetir el ID unico de una tarea real ni el ID de otra nula.
    let mut ids_nulas = HashSet::new();
    nulas.retain(|n| !completas.iter().any(|c| c.1.uid == n.uid) && ids_nulas.insert(n.id));
    if ctx.ver == 9 {
        // En MPP9 el ID es el del registro: una fila en blanco no puede ocupar el de una tarea real
        // (resto de una fila borrada; pasa en legacy/bug1.mpp).
        let reales: HashSet<i32> = completas.iter().map(|c| c.1.id).collect();
        nulas.retain(|n| !reales.contains(&n.id));
    } else {
        renumerar(&mut completas, &ids_nulas);
    }
    let mut todas: Vec<Tarea> = completas.into_iter().map(|c| c.1).collect();
    todas.extend(nulas);
    calculo::ordenar_por_id(&mut todas);
    Leidas {
        tareas: todas,
        madres,
        con_textos,
    }
}

/// MPP12/14: el campo ID puede estar desactualizado, asi que las tareas (ya ordenadas por su clave
/// de posicion) se numeran de nuevo; las nulas conservan su ID y las demas las rodean.
fn renumerar(completas: &mut [(f64, Tarea)], ids_nulas: &HashSet<i32>) {
    let mut siguiente = if completas.iter().any(|c| c.1.uid == 0) {
        0
    } else {
        1
    };
    for (_, x) in completas {
        while ids_nulas.contains(&siguiente) {
            siguiente += 1;
        }
        x.id = siguiente;
        siguiente += 1;
    }
}

/// Lineas base 0 a 10 de una tarea. En MPP14 los ID antiguos son los valores «estimados» y sirven
/// de reserva cuando falta el definitivo.
fn lineas_base(reg: &Registro, v14: bool) -> Vec<LineaBase> {
    // (comienzo, fin, duracion, unidad, trabajo, costo) por linea base, con los ID de MPP9/12.
    const IDS: [(u16, u16, u16, u16, u16, u16); 11] = [
        (43, 44, 27, 179, 1, 6),
        (482, 483, 487, 488, 485, 484),
        (493, 494, 498, 499, 496, 495),
        (504, 505, 509, 510, 507, 506),
        (515, 516, 520, 521, 518, 517),
        (526, 527, 531, 532, 529, 528),
        (544, 545, 549, 550, 547, 546),
        (555, 556, 560, 561, 558, 557),
        (566, 567, 571, 572, 569, 568),
        (577, 578, 582, 583, 580, 579),
        (588, 589, 593, 594, 591, 590),
    ];
    let mut salida = Vec::new();
    for (n, &(ci, cf, cd, cu, ct, cc)) in IDS.iter().enumerate() {
        // Definitivos de MPP14: 1299-1301 para la 0 y de tres en tres hasta 1329-1331.
        let d = 1299 + 3 * n as u16;
        let (inicio, fin, duracion) = if v14 {
            (
                reg.fecha(d).or_else(|| reg.fecha(ci)),
                reg.fecha(d + 1).or_else(|| reg.fecha(cf)),
                reg.duracion(d + 2, cu).or_else(|| reg.duracion(cd, cu)),
            )
        } else {
            (reg.fecha(ci), reg.fecha(cf), reg.duracion(cd, cu))
        };
        let lb = LineaBase {
            numero: n as u8,
            inicio,
            fin,
            duracion: duracion.filter(|d| d.valor != 0.0 || inicio.is_some()),
            trabajo: reg.horas(ct),
            costo: reg.moneda(cc),
        };
        if !lb.vacia() {
            salida.push(lb);
        }
    }
    salida
}

/// El bloque de hipervinculo: cuatro textos (a mostrar, direccion, subdireccion, sugerencia).
/// Se entrega la direccion; si esta vacia, el texto a mostrar.
fn hipervinculo(b: &[u8]) -> Option<String> {
    let mut textos: Vec<String> = Vec::new();
    let mut pos = 12usize;
    for _ in 0..4 {
        let Some(largo) = u32_en(b, pos) else { break };
        let t = trozo(b, pos + 12, largo as usize);
        textos.push(texto::utf16(t));
        pos = pos.saturating_add(12).saturating_add(largo as usize);
    }
    let direccion = textos.get(1).cloned().and_then(texto::no_vacio);
    direccion.or_else(|| textos.first().cloned().and_then(texto::no_vacio))
}

fn vinculos(l: &Lector) -> Vec<Vinculo> {
    let ctx = &l.ctx;
    let dir = l.proyecto.and_then(|c| l.cfb.carpeta(c, "TBkndCons"));
    let fijos = Fijos::leer(
        l.cfb.flujo_o_vacio(dir, "FixedMeta"),
        10,
        descifrar(l.cfb.flujo_o_vacio(dir, "FixedData"), l.mascara),
    );
    let mut salida = Vec::new();
    for i in 0..fijos.cantidad() {
        let e = fijos.elemento(i);
        if u16_en(e, 0) != Some(0) {
            continue; // eliminado
        }
        let Some(off) = fijos.offset(i) else { continue };
        let r = trozo(&fijos.datos, off, 20);
        let (Some(pred), Some(suc), Some(tipo)) = (i32_en(r, 4), i32_en(r, 8), u16_en(r, 12))
        else {
            continue;
        };
        let (unidad, decimas) = if ctx.v2013() {
            (u16_en(r, 18), i32_en(r, 14))
        } else {
            (u16_en(r, 14), i32_en(r, 16))
        };
        let (Some(unidad), Some(decimas)) = (unidad, decimas) else {
            continue;
        };
        if pred == 0 || suc == 0 {
            continue;
        }
        let u = tipos::unidad(unidad).0.unwrap_or(ctx.unidad);
        let posposicion = tipos::posposicion(decimas, u, &ctx.conv);
        salida.push(Vinculo {
            predecesora: pred,
            sucesora: suc,
            tipo: TipoVinculo::de_codigo(tipo as u32),
            posposicion,
        });
    }
    salida
}

fn asignaciones(
    l: &Lector,
    t: &Tabla,
    mapa: &Mapa,
    listas: &Listas,
    p: &Proyecto,
) -> Vec<Asignacion> {
    let ctx = &l.ctx;
    let largo = (if ctx.ver == 14 { 110 } else { 142 }).max(mapa.necesario[0]);
    let tareas: HashSet<i32> = p.tareas.iter().filter(|t| !t.nula).map(|t| t.uid).collect();
    let recursos: HashSet<i32> = p.recursos.iter().map(|r| r.uid).collect();
    let mut pares: HashSet<(i32, Option<i32>)> = HashSet::new();
    let mut vistos: HashSet<i32> = HashSet::new();
    let mut salida = Vec::new();
    for i in 0..t.fijos.cantidad() {
        let meta = t.fijos.elemento(i);
        if meta.first() != Some(&0) {
            continue; // eliminada
        }
        let Some(off) = t.fijos.offset(i) else {
            continue;
        };
        let mut f0 = trozo(&t.fijos.datos, off, largo).to_vec();
        f0.resize(largo, 0);
        // El bloque fijo 1: el registro de 48 bytes en la misma posicion ordinal.
        let f1 = match t.fijos2.offset(i) {
            Some(o) => trozo(&t.fijos2.datos, o, 48),
            None => trozo(&t.fijos2.datos, i * 48, 48),
        };
        let mut reg = Registro {
            f0: Cow::Owned(f0),
            f1,
            uid: 0,
            var: &t.var,
            mapa,
            ctx,
        };
        let Some(uid) = reg.i32(0) else { continue };
        // Un ID unico repetido es un resto de una asignacion anterior (pasa en sf248.mpp): vale la primera.
        if !t.var.tiene(uid) || !vistos.insert(uid) {
            continue;
        }
        reg.uid = uid;
        let Some(tarea) = reg.i32(1).filter(|u| tareas.contains(u)) else {
            continue;
        };
        // Un recurso inexistente (o -65535, «sin recurso») deja la asignacion sin recurso.
        let recurso = reg.i32(2).filter(|u| recursos.contains(u));
        if !pares.insert((tarea, recurso)) {
            continue;
        }
        let mut a = Asignacion::nueva(uid, tarea, recurso);
        a.unidades = reg.f64(7).map(|v| v / 100.0);
        a.trabajo = reg.horas(8);
        a.trabajo_real = reg.horas(10);
        a.trabajo_restante = reg.horas(12);
        a.costo = reg.moneda(26);
        a.costo_real = reg.moneda(28);
        a.inicio = reg.fecha(20);
        a.fin = reg.fecha(21);
        a.notas = reg.bytes(71).and_then(|b| rtf::nota(b, ctx.pagina));
        a.campos = personalizados::leer(&reg, Entidad::Asignacion, listas, &|_| false);
        salida.push(a);
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn numeracion_con_una_nula() {
        // Claves 1, 3, 5, 7 y 10 con una fila nula en el ID 4.
        let mut completas: Vec<(f64, Tarea)> = [(1.0, 0), (3.0, 2), (5.0, 4), (7.0, 6), (10.0, 9)]
            .iter()
            .map(|&(k, uid)| (k, Tarea::nueva(uid, uid)))
            .collect();
        renumerar(&mut completas, &HashSet::from([4]));
        assert_eq!(
            completas.iter().map(|c| c.1.id).collect::<Vec<_>>(),
            [0, 1, 2, 3, 5]
        );
        // Sin tarea de resumen del proyecto se empieza en 1.
        let mut sin_cero: Vec<(f64, Tarea)> =
            vec![(2.0, Tarea::nueva(7, 9)), (4.0, Tarea::nueva(8, 3))];
        renumerar(&mut sin_cero, &HashSet::new());
        assert_eq!(sin_cero.iter().map(|c| c.1.id).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn hipervinculo_direccion_antes_que_texto() {
        let texto16 = |s: &str| -> Vec<u8> {
            s.encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect()
        };
        let bloque = |textos: [&str; 4]| -> Vec<u8> {
            let mut b = vec![0u8; 12];
            for (i, t) in textos.iter().enumerate() {
                let datos = texto16(t);
                b.extend((datos.len() as u32).to_le_bytes());
                b.extend((i as u32).to_le_bytes());
                b.extend(12u32.to_le_bytes());
                b.extend(datos);
            }
            b
        };
        assert_eq!(
            hipervinculo(&bloque(["Ver planos", "http://ejemplo.pe/planos", "", ""])).as_deref(),
            Some("http://ejemplo.pe/planos")
        );
        assert_eq!(
            hipervinculo(&bloque(["Solo texto", "", "", ""])).as_deref(),
            Some("Solo texto")
        );
        assert_eq!(hipervinculo(&bloque(["", "", "", ""])), None);
        assert_eq!(hipervinculo(&[1, 2, 3]), None);
    }
}
