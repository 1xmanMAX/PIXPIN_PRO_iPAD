//! **Resumenes** (§7.6; `Resumenes.kt`): la cuenta sobre las filas
//! relacionadas. Lo usan las propiedades RESUMEN y las funciones de relacion
//! (suma_de, media_de…). Un valor con error en una fila relacionada cuenta
//! como vacio (§6.5). Tambien las sugerencias de E-PROP y E-FUNC.

use std::collections::BTreeSet;

use super::ex::Destino;
use super::lexico::normalizar;
use super::nucleo::*;
use super::numeros::{self, Big, Modo};
use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::Dato;

/// Filas relacionadas de una fila (lado duenio: lo guardado; lado inverso:
/// el indice de la base destino, §8.1).
pub(crate) fn ids(c: &mut Comun, fila: &Fila, rel: &InfoRelacion) -> Vec<IdFila> {
    let Some(inv) = &rel.inversa else {
        return match fila.valores.get(&rel.prop) {
            Some(Valor::Relacion(f)) => f.iter().cloned().collect(),
            _ => Vec::new(),
        };
    };
    let Some(inst) = c.instantanea(&rel.destino) else {
        return Vec::new();
    };
    c.motor
        .inversas(&inst, inv)
        .get(&fila.id)
        .cloned()
        .unwrap_or_default()
}

/// Las filas que se encuentran (las que aun no han llegado no cuentan, §12.2).
pub(crate) fn filas<'i>(
    c: &mut Comun,
    fila: &Fila,
    rel: &InfoRelacion,
    inst: Option<&'i InstantaneaFilas>,
) -> R<Vec<&'i Fila>> {
    let ids = ids(c, fila, rel);
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let Some(inst) = inst else {
        return Ok(Vec::new());
    };
    let mut r = Vec::with_capacity(ids.len());
    for id in &ids {
        c.paso(-1, -1)?;
        if let Some(f) = inst.fila(id) {
            r.push(f);
        }
    }
    Ok(r)
}

pub(crate) fn es_porcentaje(f: FuncionResumen) -> bool {
    matches!(
        f,
        FuncionResumen::PctMarcadas | FuncionResumen::PctGrupoHecho
    )
}

pub(crate) fn tipo(f: FuncionResumen, destino: Option<&TipoF>) -> TipoF {
    use FuncionResumen as F;
    match f {
        F::Contar
        | F::ContarValores
        | F::ContarVacias
        | F::Distintos
        | F::Marcadas
        | F::PctMarcadas
        | F::PctGrupoHecho
        | F::Suma
        | F::Media
        | F::Mediana => TipoF::Num,
        F::Min | F::Max => match destino {
            Some(TipoF::Fecha) => TipoF::Fecha,
            Some(TipoF::Num) => TipoF::Num,
            _ => TipoF::Desc,
        },
        F::RangoFechas => TipoF::Fecha,
        F::Mostrar => TipoF::Lista(Box::new(match destino {
            None => TipoF::Desc,
            Some(TipoF::Lista(d)) => (**d).clone(),
            Some(d) => d.clone(),
        })),
        F::MasReciente => destino.cloned().unwrap_or(TipoF::Desc),
    }
}

pub(crate) fn formato(
    f: FuncionResumen,
    destino: Option<&FormatoDeResultado>,
) -> Option<FormatoDeResultado> {
    use FuncionResumen as F;
    if es_porcentaje(f) {
        return Some(FormatoDeResultado::Porcentaje);
    }
    match f {
        F::Suma | F::Media | F::Mediana | F::Min | F::Max | F::MasReciente => destino.cloned(),
        _ => None,
    }
}

/// El valor del destino en cada fila (los errores como vacio; E-TIEMPO si corta).
pub(crate) fn valores(filas: &[&Fila], destino: Option<&Destino>, c: &mut Comun) -> R<Vec<Dato>> {
    let Some(d) = destino else {
        return Ok(filas.iter().map(|_| Dato::Vacio).collect());
    };
    let mut r = Vec::with_capacity(filas.len());
    for f in filas {
        match d.lector.leer(c, f) {
            Ok(v) => r.push(v),
            Err(e) if e.codigo == "E-TIEMPO" => return Err(e),
            Err(_) => r.push(Dato::Vacio),
        }
    }
    Ok(r)
}

pub(crate) fn calcular(
    func: FuncionResumen,
    filas: &[&Fila],
    destino: Option<&Destino>,
    c: &mut Comun,
    desde: i32,
    hasta: i32,
) -> R<Dato> {
    use FuncionResumen as F;
    if func == F::Contar {
        return Ok(num_entero(filas.len() as i64));
    }
    let vs = valores(filas, destino, c)?;
    let cuenta = |n: usize| num_entero(n as i64);
    Ok(match func {
        F::ContarValores => cuenta(vs.iter().filter(|v| !es_vacio(v)).count()),
        F::ContarVacias => cuenta(vs.iter().filter(|v| es_vacio(v)).count()),
        F::Distintos => {
            let claves: BTreeSet<String> = aplanado(&vs)
                .iter()
                .filter(|v| !es_vacio(v))
                .map(clave)
                .collect();
            cuenta(claves.len())
        }
        F::Suma => {
            let s = numeros_de(&vs)
                .iter()
                .fold(Big::cero(), |a, x| numeros::sumar(&a, &Big::de(x)));
            normal(&s, Some(c), desde, hasta)?
        }
        F::Media => {
            let l = numeros_de(&vs);
            if l.is_empty() {
                Dato::Vacio
            } else {
                media(&l, c, desde, hasta)?
            }
        }
        F::Mediana => {
            let mut l = numeros_de(&vs);
            l.sort();
            if l.is_empty() {
                Dato::Vacio
            } else if l.len() % 2 == 1 {
                normal(&Big::de(&l[l.len() / 2]), Some(c), desde, hasta)?
            } else {
                let s = numeros::sumar(&Big::de(&l[l.len() / 2 - 1]), &Big::de(&l[l.len() / 2]));
                // divide(2) exacto: por 5 y una cifra mas.
                let mitad = numeros::multiplicar(&s, &Big::entero(5)).mover_derecha(-1);
                normal(&mitad, Some(c), desde, hasta)?
            }
        }
        F::Min | F::Max => extremo(&aplanado(&vs), func == F::Max, c),
        F::RangoFechas => rango(&vs, c),
        F::Marcadas => cuenta(
            vs.iter()
                .filter(|v| matches!(v, Dato::Logico(true)))
                .count(),
        ),
        F::PctMarcadas => {
            if filas.is_empty() {
                Dato::Vacio
            } else {
                pct(
                    vs.iter()
                        .filter(|v| matches!(v, Dato::Logico(true)))
                        .count(),
                    filas.len(),
                    c,
                )?
            }
        }
        F::PctGrupoHecho => match pct_hecho(filas, destino) {
            Some((_, 0)) | None => Dato::Vacio,
            Some((h, t)) => pct(h, t, c)?,
        },
        F::Mostrar => {
            let l: Vec<Dato> = aplanado(&vs).into_iter().filter(|v| !es_vacio(v)).collect();
            if l.is_empty() {
                Dato::Vacio
            } else {
                Dato::Lista(l)
            }
        }
        F::MasReciente => {
            let mut mejor: Option<usize> = None;
            for (i, f) in filas.iter().enumerate() {
                let es_mejor = match mejor {
                    None => true,
                    Some(m) => {
                        f.meta.editado > filas[m].meta.editado
                            || (f.meta.editado == filas[m].meta.editado && f.id > filas[m].id)
                    }
                };
                if es_mejor {
                    mejor = Some(i);
                }
            }
            match mejor {
                Some(m) => vs[m].clone(),
                None => Dato::Vacio,
            }
        }
        F::Contar => cuenta(filas.len()),
    })
}

fn texto_instante(i: &Instante) -> String {
    format!("{}|{:?}|{:?}", i.fecha, i.hora, i.zona)
}

fn clave(d: &Dato) -> String {
    match d {
        Dato::Txt(t) => format!("t{}", normalizar(t)),
        Dato::Num(n) => format!("n{}", n.canonico().texto_plano()),
        Dato::Fecha { inicio, fin } => format!(
            "f{}{}",
            texto_instante(inicio),
            fin.as_ref().map_or_else(|| "null".into(), texto_instante)
        ),
        otro => format!("{otro:?}"),
    }
}

pub(crate) fn numeros_de(vs: &[Dato]) -> Vec<Decimal> {
    aplanado(vs)
        .into_iter()
        .filter_map(|d| match d {
            Dato::Num(n) => Some(n),
            _ => None,
        })
        .collect()
}

pub(crate) fn media(l: &[Decimal], c: &Comun, desde: i32, hasta: i32) -> R<Dato> {
    let s = l
        .iter()
        .fold(Big::cero(), |a, x| numeros::sumar(&a, &Big::de(x)));
    let q = numeros::dividir(&s, &Big::entero(l.len() as i64), 20, Modo::MitadPar);
    normal(&q, Some(c), desde, hasta)
}

/// Minimo o maximo de numeros o de fechas (si se mezclan, los numeros).
pub(crate) fn extremo(vs: &[Dato], max: bool, c: &Comun) -> Dato {
    let nums: Vec<&Dato> = vs.iter().filter(|d| matches!(d, Dato::Num(_))).collect();
    let l: Vec<&Dato> = if nums.is_empty() {
        vs.iter()
            .filter(|d| matches!(d, Dato::Fecha { .. }))
            .collect()
    } else {
        nums
    };
    let Some(mut r) = l.first().copied() else {
        return Dato::Vacio;
    };
    for x in &l {
        let Some(k) = comparar(x, r, &c.zona) else {
            continue;
        };
        if (max && k > 0) || (!max && k < 0) {
            r = x;
        }
    }
    r.clone()
}

fn rango(vs: &[Dato], c: &Comun) -> Dato {
    let f: Vec<(Instante, Option<Instante>)> = aplanado(vs)
        .into_iter()
        .filter_map(|d| match d {
            Dato::Fecha { inicio, fin } => Some((inicio, fin)),
            _ => None,
        })
        .collect();
    if f.is_empty() {
        return Dato::Vacio;
    }
    let z = &c.zona;
    // minWith / maxWith: el primero de los iguales.
    let mut ini = &f[0].0;
    for (i, _) in &f {
        if segundos(i, z) < segundos(ini, z) {
            ini = i;
        }
    }
    let finales: Vec<&Instante> = f.iter().map(|(i, x)| x.as_ref().unwrap_or(i)).collect();
    let mut fin = finales[0];
    for x in &finales {
        if segundos(x, z) > segundos(fin, z) {
            fin = x;
        }
    }
    if ini == fin {
        Dato::Fecha {
            inicio: ini.clone(),
            fin: None,
        }
    } else {
        Dato::Fecha {
            inicio: ini.clone(),
            fin: Some(fin.clone()),
        }
    }
}

/// Tanto por ciento con una cifra decimal (66,7).
pub(crate) fn pct(n: usize, total: usize, c: &Comun) -> R<Dato> {
    let x = Big::entero(n as i64 * 100);
    let q = numeros::dividir_a_escala(&x, &Big::entero(total as i64), 1, Modo::MitadArriba);
    normal(&q, Some(c), -1, -1)
}

/// (en el grupo HECHO, con estado) de una propiedad ESTADO del destino.
fn pct_hecho(filas: &[&Fila], destino: Option<&Destino>) -> Option<(usize, usize)> {
    let p = destino
        .map(|d| &d.prop)
        .filter(|p| p.tipo == TipoProp::Estado)?;
    let grupos: Vec<(&IdOpcion, Option<GrupoEstado>)> = p
        .opciones()
        .map(|o| {
            o.opciones
                .iter()
                .filter(|x| x.borrada.is_none())
                .map(|x| (&x.id, x.grupo))
                .collect()
        })
        .unwrap_or_default();
    let mut hecho = 0;
    let mut con = 0;
    for f in filas {
        let Some(Valor::Opcion(id)) = f.valores.get(&p.id) else {
            continue;
        };
        let Some((_, g)) = grupos.iter().find(|(x, _)| *x == id) else {
            continue;
        };
        con += 1;
        if *g == Some(GrupoEstado::Hecho) {
            hecho += 1;
        }
    }
    Some((hecho, con))
}

/// Sugerencias para E-PROP y E-FUNC: el nombre mas parecido (distancia de
/// edicion ≤ 2, sin tildes ni mayusculas).
pub(crate) fn parecido<'a>(
    escrito: &str,
    candidatos: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let a: Vec<u16> = normalizar(escrito.trim()).encode_utf16().collect();
    if a.is_empty() {
        return None;
    }
    let tope = if a.len() <= 3 { 1 } else { 2 };
    let mut mejor = None;
    let mut d = usize::MAX;
    for c in candidatos {
        let b: Vec<u16> = normalizar(c.trim()).encode_utf16().collect();
        let x = distancia(&a, &b);
        if (1..=tope).contains(&x) && x < d {
            d = x;
            mejor = Some(c.to_string());
        }
    }
    mejor
}

/// Damerau-Levenshtein (con transposiciones de dos letras seguidas).
pub(crate) fn distancia(a: &[u16], b: &[u16]) -> usize {
    if a.len().abs_diff(b.len()) > 2 {
        return 99;
    }
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, fila) in d.iter_mut().enumerate() {
        fila[0] = i;
    }
    for (j, x) in d[0].iter_mut().enumerate() {
        *x = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let coste = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + coste);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}
