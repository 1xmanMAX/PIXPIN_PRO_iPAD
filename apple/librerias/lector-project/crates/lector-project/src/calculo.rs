//! Lo que los archivos no guardan y hay que deducir: jerarquia, resumen, EDT y numero de esquema,
//! holgura total, tarea critica, y la limpieza final de vinculos y calendarios.

use std::collections::{HashMap, HashSet};

use crate::calendario::Calendarios;
use crate::modelo::{Conversion, Duracion, Proyecto, Restriccion, Tarea, Unidad};

/// Tope de pasos al subir por una cadena de madres (un archivo danado puede cerrar un ciclo).
const MAX_NIVELES: usize = 1000;

/// Ordena por ID (las nulas y las repetidas conservan su orden relativo).
pub fn ordenar_por_id(tareas: &mut [Tarea]) {
    tareas.sort_by_key(|t| t.id);
}

/// Madre de cada tarea (indice en la lista) a partir del nivel de esquema, recorriendo en orden.
/// La tarea de nivel 0 queda como madre de las de primer nivel; las nulas no participan.
pub fn madres_por_nivel(tareas: &[Tarea]) -> Vec<Option<usize>> {
    let mut madres = vec![None; tareas.len()];
    let mut abiertas: Vec<usize> = Vec::new();
    for (i, t) in tareas.iter().enumerate() {
        if t.nula {
            continue;
        }
        while abiertas.last().is_some_and(|&m| tareas[m].nivel >= t.nivel) {
            abiertas.pop();
        }
        madres[i] = abiertas.last().copied();
        abiertas.push(i);
    }
    madres
}

/// Madre de cada tarea a partir del ID unico de la madre que da el archivo (`None` = no lo dice
/// o no existe: se recurre al nivel). El 0 es la tarea de resumen del proyecto.
pub fn madres_por_uid(tareas: &[Tarea], madre_uid: &HashMap<i32, i32>) -> Vec<Option<usize>> {
    let indice: HashMap<i32, usize> = tareas
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.nula)
        .map(|(i, t)| (t.uid, i))
        .collect();
    let por_nivel = madres_por_nivel(tareas);
    let mut madres = vec![None; tareas.len()];
    for (i, t) in tareas.iter().enumerate() {
        if t.nula {
            continue;
        }
        madres[i] = match madre_uid.get(&t.uid) {
            // La tarea de resumen del proyecto no cuelga de nadie.
            Some(-1) => None,
            Some(m) => match indice.get(m) {
                Some(&j) if j != i => Some(j),
                _ => por_nivel[i].filter(|_| *m != 0 || indice.contains_key(&0)),
            },
            None => por_nivel[i],
        };
    }
    // Un ciclo de madres (archivo danado) se rompe soltando la tarea que lo cierra.
    for i in 0..tareas.len() {
        let mut j = i;
        let mut pasos = 0;
        while let Some(m) = madres[j] {
            pasos += 1;
            if m == i || pasos > MAX_NIVELES {
                madres[i] = None;
                break;
            }
            j = m;
        }
    }
    madres
}

/// Fija madre (de salida), resumen, EDT y numero de esquema. Las tareas deben venir en orden de ID.
pub fn aplicar_jerarquia(tareas: &mut [Tarea], madres: &[Option<usize>], conservar_esquema: bool) {
    let n = tareas.len();
    let mut tiene_hijas = vec![false; n];
    for m in madres.iter().flatten() {
        tiene_hijas[*m] = true;
    }
    // La tarea de resumen del proyecto: nivel 0 (o ID unico 0 sin madre).
    let es_raiz = |t: &Tarea, i: usize| {
        !t.nula && madres[i].is_none() && t.nivel == 0 && (t.id == 0 || t.uid == 0)
    };
    let mut cuenta: HashMap<Option<usize>, u32> = HashMap::new();
    let mut esquema: Vec<Option<String>> = vec![None; n];
    let mut edt: Vec<Option<String>> = vec![None; n];
    for i in 0..n {
        if tareas[i].nula {
            continue;
        }
        let raiz = es_raiz(&tareas[i], i);
        tareas[i].resumen = tiene_hijas[i] || tareas[i].subproyecto;
        let propia = tareas[i].edt.clone().filter(|s| !s.is_empty());
        if raiz {
            esquema[i] = Some("0".into());
            edt[i] = propia.or(Some("0".into()));
            tareas[i].madre = None;
            continue;
        }
        // Las de primer nivel cuentan juntas, cuelguen o no de la tarea de resumen del proyecto.
        let madre = madres[i].filter(|&m| !es_raiz(&tareas[m], m));
        let k = cuenta.entry(madre).or_insert(0);
        *k += 1;
        let k = *k;
        let (num_madre, edt_madre) = match madre {
            Some(m) => (esquema[m].clone(), edt[m].clone()),
            None => (None, None),
        };
        esquema[i] = Some(match &num_madre {
            Some(p) if p != "0" => format!("{p}.{k}"),
            _ => k.to_string(),
        });
        edt[i] = propia.or_else(|| {
            Some(match &edt_madre {
                Some(p) if !p.is_empty() => format!("{p}.{k}"),
                _ => k.to_string(),
            })
        });
        tareas[i].madre = madre.map(|m| tareas[m].uid);
    }
    for i in 0..n {
        if tareas[i].nula {
            continue;
        }
        if !(conservar_esquema && tareas[i].numero_esquema.is_some()) {
            tareas[i].numero_esquema = esquema[i].take();
        }
        tareas[i].edt = edt[i].take();
    }
}

/// Minutos convertidos a la unidad de la duracion de la tarea; `None` para porcentajes y anos.
fn minutos_a(conv: &Conversion, minutos: f64, u: Unidad) -> Option<f64> {
    match u {
        Unidad::Porcentaje | Unidad::PorcentajeT | Unidad::Anios | Unidad::AniosT => None,
        _ => Some(conv.desde_minutos(minutos, u)),
    }
}

/// Holgura total de una tarea a partir de sus fechas tempranas y tardias, en la unidad de su duracion.
pub fn holgura_total(
    t: &Tarea,
    cals: &Calendarios,
    cal_proyecto: Option<i32>,
    conv: &Conversion,
) -> Option<Duracion> {
    let unidad = t.duracion?.unidad;
    let cal = t.calendario.filter(|c| cals.existe(*c)).or(cal_proyecto);
    let entre = |a, b| -> Option<f64> {
        let (a, b): (crate::tiempo::FechaHora, crate::tiempo::FechaHora) = (a?, b?);
        let minutos = if t.restriccion == Restriccion::LoMasTardePosible {
            0.0
        } else if unidad.transcurrida() {
            (b.minutos() - a.minutos()) as f64
        } else {
            match cal {
                Some(c) => cals.trabajo_entre(c, a, b) as f64,
                None => 0.0,
            }
        };
        minutos_a(conv, minutos, unidad)
    };
    let de_inicio = entre(t.inicio_temprano, t.inicio_tardio);
    let de_fin = entre(t.fin_temprano, t.fin_tardio);
    let valor = if t.inicio_real.is_some() {
        de_fin?
    } else {
        de_inicio?.min(de_fin?)
    };
    Some(Duracion::nueva(valor, unidad))
}

/// La regla de tarea critica de Project. `con_textos`: tarea manual con textos en lugar de fechas.
pub fn es_critica(t: &Tarea, conv: &Conversion, limite_dias: i32, con_textos: bool) -> bool {
    if t.nula || t.fin_real.is_some() || con_textos {
        return false;
    }
    let Some(h) = t.holgura_total else {
        return false;
    };
    if t.porcentaje.is_some_and(|p| p.trunc() == 100.0) {
        return false;
    }
    if limite_dias == 0 {
        h.valor <= 0.0
    } else {
        conv.en_dias(h) <= limite_dias as f64
    }
}

/// Reparte los vinculos en las sucesoras, quitando los que no valen: a tareas inexistentes o nulas,
/// a si misma, repetidos, y de una tarea resumen a una de sus propias subtareas.
pub fn repartir_vinculos(tareas: &mut [Tarea], vinculos: Vec<crate::modelo::Vinculo>) {
    let indice: HashMap<i32, usize> = tareas
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.nula)
        .map(|(i, t)| (t.uid, i))
        .collect();
    let madre_de: HashMap<i32, i32> = tareas
        .iter()
        .filter_map(|t| t.madre.map(|m| (t.uid, m)))
        .collect();
    let desciende = |hija: i32, de: i32| -> bool {
        let mut x = hija;
        for _ in 0..MAX_NIVELES {
            match madre_de.get(&x) {
                Some(&m) if m == de => return true,
                Some(&m) => x = m,
                None => return false,
            }
        }
        false
    };
    let mut vistos: HashSet<(i32, i32, crate::modelo::TipoVinculo, u64, Unidad)> = HashSet::new();
    for t in tareas.iter_mut() {
        t.predecesoras.clear();
    }
    for v in vinculos {
        if v.predecesora == v.sucesora || !indice.contains_key(&v.predecesora) {
            continue;
        }
        let Some(&s) = indice.get(&v.sucesora) else {
            continue;
        };
        if desciende(v.sucesora, v.predecesora) {
            continue;
        }
        if !vistos.insert((
            v.predecesora,
            v.sucesora,
            v.tipo,
            v.posposicion.valor.to_bits(),
            v.posposicion.unidad,
        )) {
            continue;
        }
        tareas[s].predecesoras.push(v);
    }
}

/// Elige el calendario del proyecto: el pedido si existe; si no, el base «Standard»; si no, el
/// primer calendario base.
pub fn calendario_del_proyecto(
    p: &Proyecto,
    pedido: Option<i32>,
    por_nombre: Option<&str>,
) -> Option<i32> {
    let bases = || p.calendarios.iter().filter(|c| c.base.is_none());
    if let Some(u) = pedido {
        if p.calendarios.iter().any(|c| c.uid == u) {
            return Some(u);
        }
    }
    if let Some(n) = por_nombre {
        if let Some(c) = bases().find(|c| c.nombre == n) {
            return Some(c.uid);
        }
    }
    bases()
        .find(|c| c.nombre == "Standard")
        .or_else(|| bases().next())
        .map(|c| c.uid)
}

/// Comienzo y fin del proyecto a partir de las tareas, si el archivo no los da.
pub fn completar_fechas_del_proyecto(p: &mut Proyecto) {
    if p.propiedades.inicio.is_none() {
        p.propiedades.inicio = p.tareas.iter().filter_map(|t| t.inicio).min();
    }
    if p.propiedades.fin.is_none() {
        p.propiedades.fin = p.tareas.iter().filter_map(|t| t.fin).max();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tarea(uid: i32, id: i32, nivel: i32) -> Tarea {
        let mut t = Tarea::nueva(uid, id);
        t.nivel = nivel;
        t
    }

    #[test]
    fn edt_generada() {
        let mut ts = vec![
            tarea(0, 0, 0),
            tarea(1, 1, 1),
            tarea(2, 2, 2),
            tarea(3, 3, 1),
        ];
        let m = madres_por_nivel(&ts);
        aplicar_jerarquia(&mut ts, &m, false);
        let edt: Vec<_> = ts.iter().map(|t| t.edt.clone().unwrap()).collect();
        assert_eq!(edt, ["0", "1", "1.1", "2"]);
        assert_eq!(ts[1].madre, None);
        assert_eq!(ts[2].madre, Some(1));
        assert!(ts[0].resumen && ts[1].resumen && !ts[2].resumen);
    }

    #[test]
    fn ciclo_de_madres() {
        let ts = vec![tarea(1, 1, 1), tarea(2, 2, 1)];
        let m: HashMap<i32, i32> = [(1, 2), (2, 1)].into();
        let r = madres_por_uid(&ts, &m);
        assert!(r.iter().any(|x| x.is_none()));
    }
}
