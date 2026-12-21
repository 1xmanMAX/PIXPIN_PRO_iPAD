//! **La disposicion del calendario, pura** (PT6c, §9.5, §12.2):
//! `DisposicionDelCalendario.kt` de Android. La rejilla del mes y de la
//! semana, que dias ocupa cada fila en la zona del aparato, las barras de
//! los rangos con sus carriles, los bloques por hora y como cambia una
//! fecha al moverla. Todo con [`Dia`], nunca sumando 24 h a un instante: los
//! cambios de hora no pierden ni repiten dias.
//!
//! Los dias de la semana van de 1 (lunes) a 7 (domingo), como
//! `DayOfWeek.getValue`.

use std::collections::{BTreeMap, HashMap};

use crate::fecha::{Dia, Hora, Instante};
use crate::formulas::zonas::Zona;
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;

/// El fin del dia (`LocalTime.MAX`).
pub const FIN_DEL_DIA: Hora = Hora {
    hora: 23,
    minuto: 59,
    segundo: 59,
    nanos: 999_999_999,
};

/// Lo que ocupa una fila, en dias y horas locales del aparato. Sin horas =
/// de todo el dia.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tramo {
    pub fila: IdFila,
    pub desde: Dia,
    pub hasta: Dia,
    pub hora_desde: Option<Hora>,
    pub hora_hasta: Option<Hora>,
}

impl Tramo {
    pub fn todo_el_dia(&self) -> bool {
        self.hora_desde.is_none()
    }
    pub fn varios_dias(&self) -> bool {
        self.hasta > self.desde
    }
    pub fn cubre(&self, d: &Dia) -> bool {
        *d >= self.desde && *d <= self.hasta
    }
}

/// Una barra de un tramo en una semana: columnas `col0..=col1` y su carril.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Barra {
    pub tramo: Tramo,
    pub col0: usize,
    pub col1: usize,
    pub carril: usize,
    pub sigue_antes: bool,
    pub sigue_despues: bool,
}

/// Un tramo con hora dentro de un dia de la vista Semana (minutos de pared).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BloqueDeHora {
    pub tramo: Tramo,
    pub minuto_desde: u32,
    pub minuto_hasta: u32,
    pub columna: usize,
    pub columnas: usize,
}

/// Las filas que salen en el calendario y las que no tienen fecha.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilasDelCalendario {
    pub tramos: Vec<Tramo>,
    pub sin_fecha: Vec<IdFila>,
}

impl FilasDelCalendario {
    pub fn de(&self, f: &IdFila) -> Option<&Tramo> {
        self.tramos.iter().find(|t| t.fila == *f)
    }

    /// Los tramos que tocan `d`: lo de varios dias y todo el dia primero,
    /// luego por hora.
    pub fn del_dia(&self, d: &Dia) -> Vec<&Tramo> {
        let mut v: Vec<&Tramo> = self.tramos.iter().filter(|t| t.cubre(d)).collect();
        v.sort_by_key(|t| {
            let con_hora = !t.todo_el_dia() && !t.varios_dias();
            let h = if t.desde < *d {
                Hora::MEDIANOCHE
            } else {
                t.hora_desde.unwrap_or(Hora::MEDIANOCHE)
            };
            (con_hora, h)
        });
        v
    }
}

/// El primer dia de la semana segun el pais del idioma (`es-ES` lunes,
/// `en-US` domingo; tabla de CLDR).
pub fn primer_dia_de_semana(idioma: &str) -> u32 {
    let pais = idioma
        .rsplit(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    const DOMINGO: &[&str] = &[
        "AG", "AS", "BD", "BR", "BS", "BT", "BW", "BZ", "CA", "CO", "DM", "DO", "ET", "GT", "GU",
        "HK", "HN", "ID", "IL", "IN", "JM", "JP", "KE", "KH", "KR", "LA", "MH", "MM", "MO", "MT",
        "MX", "MZ", "NI", "NP", "PA", "PE", "PH", "PK", "PR", "PT", "PY", "SA", "SG", "SV", "TH",
        "TT", "TW", "UM", "US", "VE", "VI", "WS", "YE", "ZA", "ZW",
    ];
    const SABADO: &[&str] = &[
        "AE", "AF", "BH", "DJ", "DZ", "EG", "IQ", "IR", "JO", "KW", "LY", "OM", "QA", "SD", "SY",
    ];
    if DOMINGO.contains(&pais.as_str()) {
        7
    } else if SABADO.contains(&pais.as_str()) {
        6
    } else {
        1
    }
}

pub fn inicio_de_semana(d: &Dia, primero: u32) -> Dia {
    let atras = (d.dia_de_la_semana() + 7 - primero) % 7;
    d.mas_dias(-i64::from(atras))
}

/// Los siete dias de la semana en su orden, desde `primero`.
pub fn dias_de_semana(primero: u32) -> Vec<u32> {
    (0..7).map(|i| (primero - 1 + i) % 7 + 1).collect()
}

/// La semana que contiene `d`.
pub fn semana(d: &Dia, primero: u32) -> Vec<Dia> {
    let a = inicio_de_semana(d, primero);
    (0..7).map(|i| a.mas_dias(i)).collect()
}

/// Las semanas que se ven en un mes (de 4 a 6), con los dias vecinos.
pub fn semanas_del_mes(anio: i32, mes: u32, primero: u32) -> Vec<Vec<Dia>> {
    let uno = Dia { anio, mes, dia: 1 };
    let ultimo = Dia {
        anio,
        mes,
        dia: crate::fecha::dias_del_mes(anio, mes),
    };
    let mut a = inicio_de_semana(&uno, primero);
    let mut r = Vec::with_capacity(6);
    while a <= ultimo {
        r.push((0..7).map(|i| a.mas_dias(i)).collect());
        a = a.mas_dias(7);
    }
    r
}

/// «Hoy» en la zona del aparato a partir de un instante (s desde 1970).
pub fn hoy(ahora_s: i64, zona: &Zona) -> Dia {
    zona.local(ahora_s).0
}

/// Un instante en fecha y hora de pared del aparato. Todo el dia: nada.
/// Con zona: el mismo instante en `zona`. Sin zona (o una que no se
/// conoce): hora flotante, tal cual.
pub fn a_local(i: &Instante, zona: &Zona) -> Option<(Dia, Hora)> {
    let h = i.hora?;
    let Some(z) = i.zona.as_deref().and_then(Zona::de) else {
        return Some((i.fecha, h));
    };
    let s = z.epoca_de(&i.fecha, &h);
    let (d, mut hl) = zona.local(s);
    hl.nanos = h.nanos;
    Some((d, hl))
}

fn dia_local(i: &Instante, zona: &Zona) -> Dia {
    a_local(i, zona).map_or(i.fecha, |(d, _)| d)
}

/// El tramo de un valor de fecha (un fin anterior al inicio se cambia).
pub fn tramo(fila: &IdFila, inicio: &Instante, fin: Option<&Instante>, zona: &Zona) -> Tramo {
    let (mut a, mut b) = (
        inicio.clone(),
        fin.cloned().unwrap_or_else(|| inicio.clone()),
    );
    if b < a {
        std::mem::swap(&mut a, &mut b);
    }
    if a.todo_el_dia() || b.todo_el_dia() {
        let d0 = dia_local(&a, zona);
        let d1 = dia_local(&b, zona).max(d0);
        return Tramo {
            fila: fila.clone(),
            desde: d0,
            hasta: d1,
            hora_desde: None,
            hora_hasta: None,
        };
    }
    let la = a_local(&a, zona).expect("con hora");
    let mut lb = a_local(&b, zona).expect("con hora");
    if lb < la {
        lb = la;
    }
    // Lo que acaba justo a medianoche no ocupa el dia siguiente.
    let medianoche = lb.1.hora == 0 && lb.1.minuto == 0 && lb.1.segundo == 0 && lb.1.nanos == 0;
    let fin_dia = if medianoche && lb.0 > la.0 {
        lb.0.mas_dias(-1)
    } else {
        lb.0
    };
    let fin_hora = if fin_dia < lb.0 { FIN_DEL_DIA } else { lb.1 };
    Tramo {
        fila: fila.clone(),
        desde: la.0,
        hasta: fin_dia,
        hora_desde: Some(la.1),
        hora_hasta: Some(fin_hora),
    }
}

/// El tramo de una marca en milisegundos (CREADO, EDITADO).
pub fn tramo_de_ms(fila: &IdFila, ms: i64, zona: &Zona) -> Tramo {
    let (d, h) = zona.local(ms.div_euclid(1000));
    Tramo {
        fila: fila.clone(),
        desde: d,
        hasta: d,
        hora_desde: Some(h),
        hora_hasta: Some(h),
    }
}

/// Si la propiedad sirve de fecha de un calendario.
pub fn es_de_fecha(p: Option<&Propiedad>) -> bool {
    p.is_some_and(|p| {
        matches!(
            p.tipo,
            TipoProp::Fecha | TipoProp::Creado | TipoProp::Editado
        )
    })
}

/// Si se puede cambiar desde el calendario (CREADO y EDITADO no).
pub fn se_puede_mover(p: Option<&Propiedad>) -> bool {
    p.is_some_and(|p| p.tipo == TipoProp::Fecha)
}

/// El tramo de `f` segun `p`, si tiene fecha.
pub fn tramo_de(f: &Fila, p: &Propiedad, zona: &Zona) -> Option<Tramo> {
    match p.tipo {
        TipoProp::Fecha => match f.valores.get(&p.id) {
            Some(Valor::Fecha { inicio, fin }) => Some(tramo(&f.id, inicio, fin.as_ref(), zona)),
            _ => None,
        },
        TipoProp::Creado => Some(tramo_de_ms(&f.id, f.meta.creado, zona)),
        TipoProp::Editado => Some(tramo_de_ms(&f.id, f.meta.editado, zona)),
        _ => None,
    }
}

/// Reparte `ids` (las del resultado, en su orden) entre tramos y sin fecha.
pub fn filas(
    ids: &[IdFila],
    filas: &InstantaneaFilas,
    base: &Base,
    prop: &IdProp,
    zona: &Zona,
) -> FilasDelCalendario {
    let Some(p) = base
        .propiedad(prop)
        .filter(|p| es_de_fecha(Some(p)) && p.borrada.is_none())
    else {
        return FilasDelCalendario {
            tramos: Vec::new(),
            sin_fecha: ids.to_vec(),
        };
    };
    let mut r = FilasDelCalendario::default();
    for id in ids {
        let Some(f) = filas.fila(id) else { continue };
        match tramo_de(f, p, zona) {
            Some(t) => r.tramos.push(t),
            None => r.sin_fecha.push(id.clone()),
        }
    }
    r
}

/// Cuantos tramos tocan cada dia entre `desde` y `hasta`.
pub fn por_dia<'a>(tramos: &'a [Tramo], desde: &Dia, hasta: &Dia) -> BTreeMap<Dia, Vec<&'a Tramo>> {
    let mut r: BTreeMap<Dia, Vec<&Tramo>> = BTreeMap::new();
    for t in tramos {
        if t.hasta < *desde || t.desde > *hasta {
            continue;
        }
        let mut d = t.desde.max(*desde);
        let fin = t.hasta.min(*hasta);
        while d <= fin {
            r.entry(d).or_default().push(t);
            d = d.mas_dias(1);
        }
    }
    r
}

/// **Las barras de una semana** (siete dias seguidos), con carriles: cada
/// una en el primer carril libre, las mas largas y tempranas primero.
pub fn barras_de_semana(semana: &[Dia], tramos: &[Tramo], tambien_de_un_dia: bool) -> Vec<Barra> {
    assert_eq!(semana.len(), 7);
    let (a, b) = (semana[0], semana[6]);
    let mut en: Vec<&Tramo> = tramos
        .iter()
        .filter(|t| (t.varios_dias() || tambien_de_un_dia) && t.hasta >= a && t.desde <= b)
        .collect();
    en.sort_by(|x, y| {
        x.desde
            .cmp(&y.desde)
            .then_with(|| {
                y.desde
                    .dias_hasta(&y.hasta)
                    .cmp(&x.desde.dias_hasta(&x.hasta))
            })
            .then_with(|| x.fila.cmp(&y.fila))
    });
    let mut ocupado: Vec<[bool; 7]> = Vec::new();
    let mut r = Vec::with_capacity(en.len());
    for t in en {
        let c0 = a.dias_hasta(&t.desde.max(a)) as usize;
        let c1 = a.dias_hasta(&t.hasta.min(b)) as usize;
        let carril = match ocupado.iter().position(|f| (c0..=c1).all(|c| !f[c])) {
            Some(c) => c,
            None => {
                ocupado.push([false; 7]);
                ocupado.len() - 1
            }
        };
        for x in &mut ocupado[carril][c0..=c1] {
            *x = true;
        }
        r.push(Barra {
            tramo: t.clone(),
            col0: c0,
            col1: c1,
            carril,
            sigue_antes: t.desde < a,
            sigue_despues: t.hasta > b,
        });
    }
    r
}

fn minutos(h: &Hora) -> u32 {
    h.hora * 60 + h.minuto
}

/// **Los bloques con hora de un dia** (vista Semana), en minutos de pared;
/// los que se solapan se reparten en columnas.
pub fn bloques_del_dia(dia: &Dia, tramos: &[Tramo], minimo_min: u32) -> Vec<BloqueDeHora> {
    let mut lista: Vec<(&Tramo, u32, u32)> = tramos
        .iter()
        .filter(|t| !t.todo_el_dia() && t.cubre(dia))
        .map(|t| {
            let a = if t.desde < *dia {
                0
            } else {
                minutos(&t.hora_desde.expect("con hora"))
            };
            let hh = t.hora_hasta.expect("con hora");
            let b = if t.hasta > *dia || hh == FIN_DEL_DIA {
                1440
            } else {
                minutos(&hh)
            };
            (t, a, b.max((a + minimo_min).min(1440)).max(a + 1))
        })
        .collect();
    lista.sort_by(|x, y| {
        x.1.cmp(&y.1)
            .then(y.2.cmp(&x.2))
            .then_with(|| x.0.fila.cmp(&y.0.fila))
    });
    let mut r = Vec::with_capacity(lista.len());
    let mut i = 0;
    while i < lista.len() {
        let mut fin = lista[i].2;
        let mut j = i + 1;
        while j < lista.len() && lista[j].1 < fin {
            fin = fin.max(lista[j].2);
            j += 1;
        }
        let mut fin_de_columna: Vec<u32> = Vec::new();
        let mut columna_de = vec![0usize; j - i];
        for k in i..j {
            let c = match fin_de_columna.iter().position(|f| *f <= lista[k].1) {
                Some(c) => {
                    fin_de_columna[c] = lista[k].2;
                    c
                }
                None => {
                    fin_de_columna.push(lista[k].2);
                    fin_de_columna.len() - 1
                }
            };
            columna_de[k - i] = c;
        }
        for k in i..j {
            r.push(BloqueDeHora {
                tramo: lista[k].0.clone(),
                minuto_desde: lista[k].1,
                minuto_hasta: lista[k].2,
                columna: columna_de[k - i],
                columnas: fin_de_columna.len(),
            });
        }
        i = j;
    }
    r
}

/// **Mover una fecha a otro dia** sin cambiar nada mas: el rango conserva
/// su largo, la hora de pared y la zona. `dia`: donde debe quedar el inicio
/// (dia local del aparato).
pub fn mover_a(inicio: &Instante, fin: Option<&Instante>, dia: &Dia, zona: &Zona) -> Valor {
    let n = dia_local(inicio, zona).dias_hasta(dia);
    let mas = |i: &Instante| Instante {
        fecha: i.fecha.mas_dias(n),
        ..i.clone()
    };
    Valor::Fecha {
        inicio: mas(inicio),
        fin: fin.map(mas),
    }
}

/// Mover `n` dias (las acciones «Un dia antes/despues»).
pub fn mover_dias(inicio: &Instante, fin: Option<&Instante>, n: i64, zona: &Zona) -> Valor {
    let dia = dia_local(inicio, zona).mas_dias(n);
    mover_a(inicio, fin, &dia, zona)
}

/// Poner la hora de inicio a `hora` de pared del aparato (arrastrar en la
/// vista Semana), conservando la duracion real y la zona guardada.
pub fn con_hora(
    inicio: &Instante,
    fin: Option<&Instante>,
    dia: &Dia,
    hora: &Hora,
    zona: &Zona,
) -> Valor {
    let Some(hi) = inicio.hora else {
        return mover_a(inicio, fin, dia, zona);
    };
    let zi = inicio.zona.as_deref().and_then(Zona::de);
    let nuevo = zona.epoca_de(dia, hora);
    let guardar = |s: i64| -> Instante {
        match (&zi, &inicio.zona) {
            (None, None) => {
                let (d, h) = zona.local(s);
                Instante::con_hora(d, h, None)
            }
            _ => {
                let z = zi.clone().unwrap_or_else(|| zona.clone());
                let (d, h) = z.local(s);
                let nombre = inicio.zona.clone().unwrap_or_else(|| zona.id.clone());
                Instante::con_hora(d, h, Some(&nombre))
            }
        }
    };
    let nuevo_fin = match fin {
        Some(f) if f.hora.is_some() => {
            let zf = f
                .zona
                .as_deref()
                .and_then(Zona::de)
                .or_else(|| zi.clone())
                .unwrap_or_else(|| zona.clone());
            let za = zi.clone().unwrap_or_else(|| zona.clone());
            let dur =
                zf.epoca_de(&f.fecha, &f.hora.expect("con hora")) - za.epoca_de(&inicio.fecha, &hi);
            Some(guardar(nuevo + dur))
        }
        Some(f) => match mover_a(inicio, Some(f), dia, zona) {
            Valor::Fecha { fin, .. } => fin,
            _ => None,
        },
        None => None,
    };
    Valor::Fecha {
        inicio: guardar(nuevo),
        fin: nuevo_fin,
    }
}

/// El valor para una fila nueva creada en un dia (todo el dia).
pub fn valor_para_dia(p: &Propiedad, dia: &Dia) -> Option<Valor> {
    if p.tipo != TipoProp::Fecha {
        return None;
    }
    let rango = matches!(p.config, ConfigProp::Fecha { rango: true, .. });
    Some(Valor::Fecha {
        inicio: Instante::dia(*dia),
        fin: rango.then(|| Instante::dia(*dia)),
    })
}

/// El dia bajo un punto de la rejilla del mes (relativo a su esquina).
pub fn dia_en_punto(x: f32, y: f32, ancho: f32, alto: f32, semanas: &[Vec<Dia>]) -> Option<Dia> {
    if x < 0.0 || y < 0.0 || ancho <= 0.0 || alto <= 0.0 {
        return None;
    }
    let (c, f) = ((x / ancho) as usize, (y / alto) as usize);
    semanas.get(f)?.get(c).copied()
}

/// El minuto de pared (de `paso` en `paso`) bajo una altura de la columna
/// de horas.
pub fn minuto_en_altura(y: f32, alto_hora: f32, paso: u32) -> u32 {
    let m = ((y / alto_hora * 60.0) as i64).clamp(0, i64::from(1440 - paso)) as u32;
    m / paso * paso
}

/// Indice por fila de los tramos (para pintar sin buscar).
pub fn por_fila(t: &FilasDelCalendario) -> HashMap<&IdFila, &Tramo> {
    t.tramos.iter().map(|x| (&x.fila, x)).collect()
}
