//! Tiempo laborable: que horas se trabajan en una fecha, cuanto trabajo hay entre dos instantes y
//! el despliegue de las excepciones periodicas en fechas sueltas.

use std::collections::HashMap;

use crate::modelo::{Calendario, Dia, Excepcion, Tramo};
use crate::tiempo::{dias_del_mes, Fecha, FechaHora};

/// Tope de fechas que puede dar una excepcion periodica (un archivo danado pide millones).
pub const MAX_FECHAS: usize = 20_000;
/// Tope de dias que se recorren al medir trabajo entre dos instantes.
const MAX_DIAS: i64 = 200_000;
/// Tope de pasos al subir por la herencia de calendarios.
const MAX_HERENCIA: usize = 32;

/// Como se repite una excepcion. Los dias de la semana van con 0 = domingo ... 6 = sabado, como en
/// los archivos; las posiciones, 0 = primero ... 3 = cuarto, 4 = ultimo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regla {
    /// Cada `n` dias (n >= 2; con n = 1 es un tramo continuo y no se usa esta regla).
    Diaria {
        cada: u32,
    },
    /// `dias`: bit 0 = domingo ... bit 6 = sabado.
    Semanal {
        dias: u8,
        cada: u32,
    },
    MensualDia {
        dia: u32,
        cada: u32,
    },
    MensualRelativa {
        posicion: u32,
        dia_semana: u32,
        cada: u32,
    },
    /// `mes`: 1 a 12.
    AnualFecha {
        mes: u32,
        dia: u32,
    },
    AnualRelativa {
        mes: u32,
        posicion: u32,
        dia_semana: u32,
    },
}

impl Regla {
    /// Precedencia entre excepciones que se pisan, de menor a mayor.
    fn rango(self) -> u8 {
        match self {
            Regla::Semanal { .. } => 0,
            Regla::MensualDia { .. } | Regla::MensualRelativa { .. } => 1,
            Regla::AnualFecha { .. } | Regla::AnualRelativa { .. } => 2,
            Regla::Diaria { .. } => 3,
        }
    }
}

/// 0 = domingo ... 6 = sabado.
fn dia_dom0(f: Fecha) -> u32 {
    ((f.dia_semana() + 1) % 7) as u32
}

/// La `posicion`-esima vez (0-3, 4 = ultima) que cae `dia_semana` (0 = domingo) en ese mes.
fn relativa(anio: i32, mes: u32, posicion: u32, dia_semana: u32) -> Option<Fecha> {
    let primero = Fecha::de_amd(anio, mes, 1)?;
    let salto = (dia_semana % 7 + 7 - dia_dom0(primero)) % 7;
    let n = dias_del_mes(anio, mes);
    let mut dia = 1 + salto + 7 * posicion.min(4);
    while dia > n {
        if dia <= 7 {
            return None;
        }
        dia -= 7;
    }
    Fecha::de_amd(anio, mes, dia)
}

fn dia_o_ultimo(anio: i32, mes: u32, dia: u32) -> Option<Fecha> {
    Fecha::de_amd(anio, mes, dia.min(dias_del_mes(anio, mes)))
}

/// Las fechas de una excepcion periodica. Con fecha final se dan las fechas <= `fin`; sin ella,
/// `repeticiones` fechas (al menos una).
pub fn desplegar(inicio: Fecha, fin: Option<Fecha>, repeticiones: u32, regla: Regla) -> Vec<Fecha> {
    let tope = match fin {
        Some(_) => MAX_FECHAS,
        None => (repeticiones.max(1) as usize).min(MAX_FECHAS),
    };
    let mut fechas = Vec::new();
    // Devuelve false cuando hay que parar.
    let poner = |f: Fecha, fechas: &mut Vec<Fecha>| -> bool {
        if fin.is_some_and(|x| f > x) {
            return false;
        }
        if f >= inicio {
            fechas.push(f);
        }
        fechas.len() < tope
    };
    let (a0, m0, d0) = inicio.amd();
    // Meses contados desde el ano 0, para avanzar de N en N sin cuidar el cambio de ano.
    let mes_abs = |k: i64| -> (i32, u32) { (k.div_euclid(12) as i32, k.rem_euclid(12) as u32 + 1) };
    let k0 = a0 as i64 * 12 + m0 as i64 - 1;
    // Corta los recorridos que nunca producen fechas (reglas imposibles) o que no avanzan.
    let mut vueltas = 0usize;
    let mut seguir = || {
        vueltas += 1;
        vueltas <= MAX_FECHAS * 8
    };
    match regla {
        Regla::Diaria { cada } => {
            let paso = cada.clamp(1, 100_000) as i32;
            let mut f = inicio;
            while seguir() && poner(f, &mut fechas) {
                f = f.mas_dias(paso);
            }
        }
        Regla::Semanal { dias, cada } => {
            if dias & 0x7F == 0 {
                return fechas;
            }
            let paso = cada.clamp(1, 10_000) as i32 * 7;
            let mut domingo = inicio.mas_dias(-(dia_dom0(inicio) as i32));
            'fuera: while seguir() {
                for d in 0..7 {
                    if dias & (1 << d) != 0 && !poner(domingo.mas_dias(d), &mut fechas) {
                        break 'fuera;
                    }
                }
                domingo = domingo.mas_dias(paso);
            }
        }
        Regla::MensualDia { dia, cada } => {
            if dia < 1 {
                return fechas;
            }
            let paso = cada.clamp(1, 1200) as i64;
            let mut k = if dia >= d0 { k0 } else { k0 + 1 };
            while seguir() {
                let (a, m) = mes_abs(k);
                match dia_o_ultimo(a, m, dia) {
                    Some(f) if poner(f, &mut fechas) => {}
                    _ => break,
                }
                k += paso;
            }
        }
        Regla::MensualRelativa {
            posicion,
            dia_semana,
            cada,
        } => {
            let paso = cada.clamp(1, 1200) as i64;
            let mut k = k0;
            while seguir() {
                let (a, m) = mes_abs(k);
                match relativa(a, m, posicion, dia_semana) {
                    Some(f) if poner(f, &mut fechas) => {}
                    _ => break,
                }
                k += paso;
            }
        }
        Regla::AnualFecha { mes, dia } => {
            if !(1..=12).contains(&mes) || dia < 1 {
                return fechas;
            }
            let mut a = a0;
            while seguir() {
                match dia_o_ultimo(a, mes, dia) {
                    Some(f) if poner(f, &mut fechas) => {}
                    _ => break,
                }
                a += 1;
            }
        }
        Regla::AnualRelativa {
            mes,
            posicion,
            dia_semana,
        } => {
            if !(1..=12).contains(&mes) {
                return fechas;
            }
            let mut a = a0;
            while seguir() {
                match relativa(a, mes, posicion, dia_semana) {
                    Some(f) if poner(f, &mut fechas) => {}
                    _ => break,
                }
                a += 1;
            }
        }
    }
    fechas
}

/// Una excepcion tal como viene en el archivo, antes de desplegarla y de resolver solapes.
#[derive(Debug, Clone)]
pub struct ExcepcionCruda {
    pub nombre: Option<String>,
    pub desde: Fecha,
    /// `None`: la periodica se corta por numero de repeticiones.
    pub hasta: Option<Fecha>,
    pub tramos: Vec<Tramo>,
    pub regla: Option<Regla>,
    pub repeticiones: u32,
    /// Tramo continuo que el archivo declara como «diaria»: cuenta como diaria en la precedencia.
    pub diaria: bool,
}

/// Despliega las periodicas y ordena por precedencia (manda la primera que cubre una fecha):
/// no periodicas > diarias > anuales > mensuales > semanales y, dentro del grupo, la ultima del archivo.
pub fn resolver_excepciones(crudas: Vec<ExcepcionCruda>) -> Vec<Excepcion> {
    // (rango, orden en el archivo, excepcion)
    let mut todas: Vec<(u8, usize, Excepcion)> = Vec::new();
    let mut total = 0usize;
    for (orden, c) in crudas.into_iter().enumerate() {
        match c.regla {
            None => {
                let hasta = c.hasta.unwrap_or(c.desde).max(c.desde);
                let rango = if c.diaria { 3 } else { 4 };
                todas.push((
                    rango,
                    orden,
                    Excepcion {
                        nombre: c.nombre,
                        desde: c.desde,
                        hasta,
                        tramos: c.tramos,
                        periodica: false,
                    },
                ));
            }
            Some(regla) => {
                let fechas = desplegar(c.desde, c.hasta, c.repeticiones, regla);
                let una = fechas.len() == 1;
                for f in fechas {
                    if total >= MAX_FECHAS * 4 {
                        break;
                    }
                    total += 1;
                    let rango = if una { 4 } else { regla.rango() };
                    todas.push((
                        rango,
                        orden,
                        Excepcion {
                            nombre: c.nombre.clone(),
                            desde: f,
                            hasta: f,
                            tramos: c.tramos.clone(),
                            periodica: !una,
                        },
                    ));
                }
            }
        }
    }
    todas.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then(a.2.desde.cmp(&b.2.desde))
    });
    // Una fecha suelta ya cubierta por otra que manda mas no se entrega.
    let mut vistas: HashMap<Fecha, ()> = HashMap::new();
    let mut rangos: Vec<(Fecha, Fecha)> = Vec::new();
    let mut salida = Vec::with_capacity(todas.len());
    for (_, _, e) in todas {
        if e.desde == e.hasta {
            if vistas.contains_key(&e.desde)
                || rangos.iter().any(|r| r.0 <= e.desde && e.desde <= r.1)
            {
                continue;
            }
            vistas.insert(e.desde, ());
        } else {
            rangos.push((e.desde, e.hasta));
        }
        salida.push(e);
    }
    salida
}

/// Los calendarios de un proyecto con indices para consultar rapido.
pub struct Calendarios<'a> {
    lista: &'a [Calendario],
    por_uid: HashMap<i32, usize>,
    /// Por calendario: fecha suelta -> indice de la excepcion, y las de varios dias.
    sueltas: Vec<HashMap<Fecha, usize>>,
    tramos: Vec<Tramos>,
}

/// Las excepciones de varios dias de un calendario, en trozos: la recta de
/// fechas partida donde empieza o acaba alguna, y en cada trozo la primera
/// (la de menor indice) que lo cubre. Antes se buscaba en todas, una por
/// una, en cada consulta (y se consulta una vez por dia).
#[derive(Default)]
struct Tramos {
    /// Donde empieza cada trozo, en orden.
    desde: Vec<i64>,
    /// La excepcion que manda en el trozo (`usize::MAX`: ninguna).
    manda: Vec<usize>,
}

impl Tramos {
    fn nuevos(c: &Calendario, js: &[usize]) -> Tramos {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        // (fecha, entra, excepcion); las que salen el dia siguiente al ultimo.
        let mut eventos: Vec<(i64, bool, usize)> = Vec::with_capacity(js.len() * 2);
        for &j in js {
            let e = &c.excepciones[j];
            if e.desde <= e.hasta {
                eventos.push((i64::from(e.desde.0), true, j));
                eventos.push((i64::from(e.hasta.0) + 1, false, j));
            }
        }
        eventos.sort_unstable();
        let mut t = Tramos::default();
        let mut activas: BinaryHeap<Reverse<usize>> = BinaryHeap::new();
        let mut dentro = vec![0u32; c.excepciones.len()];
        let mut k = 0;
        while k < eventos.len() {
            let x = eventos[k].0;
            while k < eventos.len() && eventos[k].0 == x {
                let (_, entra, j) = eventos[k];
                if entra {
                    dentro[j] += 1;
                    activas.push(Reverse(j));
                } else {
                    dentro[j] -= 1;
                }
                k += 1;
            }
            while activas.peek().is_some_and(|r| dentro[r.0] == 0) {
                activas.pop();
            }
            t.desde.push(x);
            t.manda.push(activas.peek().map_or(usize::MAX, |r| r.0));
        }
        t
    }

    /// La primera excepcion de varios dias que cubre `f`.
    fn en(&self, f: Fecha) -> Option<usize> {
        let k = self.desde.partition_point(|&d| d <= i64::from(f.0));
        let j = *self.manda.get(k.checked_sub(1)?)?;
        (j != usize::MAX).then_some(j)
    }
}

static SIN_TRAMOS: [Tramo; 0] = [];

impl<'a> Calendarios<'a> {
    pub fn nuevo(lista: &'a [Calendario]) -> Calendarios<'a> {
        let mut por_uid = HashMap::new();
        let mut sueltas = Vec::with_capacity(lista.len());
        let mut tramos = Vec::with_capacity(lista.len());
        for (i, c) in lista.iter().enumerate() {
            por_uid.entry(c.uid).or_insert(i);
            let mut s = HashMap::new();
            let mut t = Vec::new();
            for (j, e) in c.excepciones.iter().enumerate() {
                if e.desde == e.hasta {
                    s.entry(e.desde).or_insert(j);
                } else {
                    t.push(j);
                }
            }
            sueltas.push(s);
            tramos.push(Tramos::nuevos(c, &t));
        }
        Calendarios {
            lista,
            por_uid,
            sueltas,
            tramos,
        }
    }

    pub fn existe(&self, uid: i32) -> bool {
        self.por_uid.contains_key(&uid)
    }

    fn base_de(&self, i: usize) -> Option<usize> {
        let b = self.lista[i].base?;
        let j = *self.por_uid.get(&b)?;
        (j != i).then_some(j)
    }

    /// La excepcion del propio calendario que manda en esa fecha.
    fn excepcion(&self, i: usize, f: Fecha) -> Option<&'a Excepcion> {
        let suelta = self.sueltas[i].get(&f).copied();
        let tramo = self.tramos[i].en(f);
        let j = match (suelta, tramo) {
            (Some(a), Some(b)) => a.min(b),
            (a, b) => a.or(b)?,
        };
        Some(&self.lista[i].excepciones[j])
    }

    /// Los tramos de trabajo de una fecha, o `None` si el calendario (y sus bases) no lo dicen.
    fn consulta(&self, uid: i32, f: Fecha) -> Option<&'a [Tramo]> {
        let i0 = *self.por_uid.get(&uid)?;
        // 1 y 2: excepciones, del calendario hacia sus bases.
        let mut i = i0;
        for _ in 0..MAX_HERENCIA {
            if let Some(e) = self.excepcion(i, f) {
                return Some(&e.tramos);
            }
            match self.base_de(i) {
                Some(j) => i = j,
                None => break,
            }
        }
        let ds = f.dia_semana();
        // 3: semanas laborales con vigencia.
        let mut i = i0;
        for _ in 0..MAX_HERENCIA {
            for s in &self.lista[i].semanas {
                if s.desde.is_none_or(|d| d <= f) && s.hasta.is_none_or(|h| f <= h) {
                    match &s.dias[ds] {
                        Dia::Laborable(t) => return Some(t),
                        Dia::NoLaborable => return Some(&SIN_TRAMOS),
                        Dia::Heredado => {}
                    }
                }
            }
            match self.base_de(i) {
                Some(j) => i = j,
                None => break,
            }
        }
        // 4: la semana tipo, subiendo mientras el dia sea heredado.
        let mut i = i0;
        for _ in 0..MAX_HERENCIA {
            match &self.lista[i].semana[ds] {
                Dia::Laborable(t) => return Some(t),
                Dia::NoLaborable => return Some(&SIN_TRAMOS),
                Dia::Heredado => i = self.base_de(i)?,
            }
        }
        None
    }

    /// Tramos de trabajo de una fecha (vacio = no laborable). Sin respuesta: no laborable.
    pub fn horas(&self, uid: i32, f: Fecha) -> &'a [Tramo] {
        self.consulta(uid, f).unwrap_or(&SIN_TRAMOS)
    }

    /// Lo que pregunta el producto para sombrear dias: sin calendario, o agotada la herencia sin
    /// respuesta, laborable de lunes a viernes.
    pub fn es_laborable(&self, uid: Option<i32>, f: Fecha) -> bool {
        match uid.and_then(|u| self.consulta(u, f)) {
            Some(t) => !t.is_empty(),
            None => f.dia_semana() < 5,
        }
    }

    /// Minutos laborables entre dos instantes; negativo si `b` es anterior a `a`.
    pub fn trabajo_entre(&self, uid: i32, a: FechaHora, b: FechaHora) -> i64 {
        if b < a {
            return -self.trabajo_entre(uid, b, a);
        }
        if b.fecha.0 as i64 - a.fecha.0 as i64 > MAX_DIAS {
            return 0;
        }
        let mut total = 0i64;
        // Por cuenta de dias, no comparando fechas: una fecha en el limite de i32 no avanza.
        for i in 0..=(b.fecha.0 as i64 - a.fecha.0 as i64) as i32 {
            let f = a.fecha.mas_dias(i);
            let desde = if f == a.fecha { a.minuto } else { 0 };
            let hasta = if f == b.fecha { b.minuto } else { 1440 };
            for t in self.horas(uid, f) {
                let (x, y) = (t.desde.max(desde), t.hasta.min(hasta));
                if y > x {
                    total += (y - x) as i64;
                }
            }
        }
        total
    }
}

/// Un tramo a partir de comienzo y duracion en minutos: si termina justo a medianoche queda en
/// 1440; si se pasa, da la vuelta.
pub fn tramo_de(comienzo: u32, duracion: u32) -> Option<Tramo> {
    if duracion == 0 || comienzo >= 1440 {
        return None;
    }
    let fin = comienzo + duracion;
    let hasta = if fin == 1440 { 1440 } else { fin % 1440 };
    // Un tramo que cruza la medianoche se corta al final del dia.
    let hasta = if hasta <= comienzo { 1440 } else { hasta };
    Some(Tramo {
        desde: comienzo as u16,
        hasta: hasta as u16,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Calendario;

    /// Los trozos dan la misma excepcion que buscarla una por una (rangos
    /// al azar que se pisan, al reves, y en los limites de i32).
    #[test]
    fn tramos_como_la_busqueda_lineal() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut azar = move |n: i32| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as i32
        };
        for caso in 0..200 {
            let mut c = Calendario::nuevo(1, "c");
            let base = if caso % 10 == 0 {
                i32::MAX - 300
            } else {
                45_000
            };
            for _ in 0..1 + azar(40) {
                let desde = base.saturating_add(azar(300));
                let hasta = if azar(8) == 0 {
                    desde - 1 - azar(5)
                } else {
                    desde.saturating_add(1 + azar(30))
                };
                c.excepciones.push(Excepcion {
                    nombre: None,
                    desde: Fecha(desde),
                    hasta: Fecha(hasta),
                    tramos: vec![],
                    periodica: false,
                });
            }
            let js: Vec<usize> = (0..c.excepciones.len()).collect();
            let t = Tramos::nuevos(&c, &js);
            for d in base.saturating_sub(10)..=base.saturating_add(400) {
                let f = Fecha(d);
                let lineal = js.iter().copied().find(|&j| {
                    let e = &c.excepciones[j];
                    e.desde <= f && f <= e.hasta
                });
                assert_eq!(t.en(f), lineal, "caso {caso} dia {d}");
            }
        }
    }

    fn f(a: i32, m: u32, d: u32) -> Fecha {
        Fecha::de_amd(a, m, d).unwrap()
    }

    #[test]
    fn semanal() {
        // Martes, cada 2 semanas, 4 veces, desde 2001-01-01.
        let r = desplegar(
            f(2001, 1, 1),
            None,
            4,
            Regla::Semanal {
                dias: 0x04,
                cada: 2,
            },
        );
        assert_eq!(
            r,
            vec![
                f(2001, 1, 2),
                f(2001, 1, 16),
                f(2001, 1, 30),
                f(2001, 2, 13)
            ]
        );
        let r = desplegar(
            f(2001, 1, 1),
            Some(f(2001, 2, 13)),
            0,
            Regla::Semanal {
                dias: 0x04,
                cada: 2,
            },
        );
        assert_eq!(r.len(), 4);
    }

    #[test]
    fn mensual_relativa() {
        // Segundo martes, cada 3 meses, 4 veces, desde 2002-01-01.
        let r = desplegar(
            f(2002, 1, 1),
            None,
            4,
            Regla::MensualRelativa {
                posicion: 1,
                dia_semana: 2,
                cada: 3,
            },
        );
        assert_eq!(r.last(), Some(&f(2002, 10, 8)));
    }

    #[test]
    fn anual_relativa() {
        // Segundo miercoles de abril, 5 veces, desde 2004-01-01.
        let r = desplegar(
            f(2004, 1, 1),
            None,
            5,
            Regla::AnualRelativa {
                mes: 4,
                posicion: 1,
                dia_semana: 3,
            },
        );
        assert_eq!(
            r,
            vec![
                f(2004, 4, 14),
                f(2005, 4, 13),
                f(2006, 4, 12),
                f(2007, 4, 11),
                f(2008, 4, 9)
            ]
        );
    }

    #[test]
    fn mensual_dia_31() {
        let r = desplegar(
            f(2003, 1, 31),
            None,
            3,
            Regla::MensualDia { dia: 31, cada: 1 },
        );
        assert_eq!(r, vec![f(2003, 1, 31), f(2003, 2, 28), f(2003, 3, 31)]);
    }

    #[test]
    fn reglas_imposibles_no_cuelgan() {
        assert!(desplegar(f(2003, 1, 31), None, 3, Regla::Semanal { dias: 0, cada: 1 }).is_empty());
        assert!(desplegar(
            f(2003, 1, 31),
            Some(f(2100, 1, 1)),
            3,
            Regla::AnualFecha { mes: 13, dia: 1 }
        )
        .is_empty());
        assert!(
            desplegar(
                f(2003, 1, 31),
                Some(Fecha(i32::MAX)),
                0,
                Regla::Diaria { cada: 2 }
            )
            .len()
                <= MAX_FECHAS
        );
    }

    #[test]
    fn trabajo() {
        let cal = [Calendario::nuevo(1, "Standard")];
        let c = Calendarios::nuevo(&cal);
        // 2006-08-25 fue viernes.
        let vie = f(2006, 8, 25);
        assert_eq!(vie.dia_semana(), 4);
        let lun = vie.mas_dias(3);
        assert_eq!(c.trabajo_entre(1, vie.a_las(1020), lun.a_las(480)), 0);
        assert_eq!(
            c.trabajo_entre(1, lun.a_las(480), lun.mas_dias(1).a_las(1020)),
            960
        );
        assert_eq!(c.trabajo_entre(1, lun.a_las(600), lun.a_las(900)), 240);
        assert_eq!(c.trabajo_entre(1, lun.a_las(900), lun.a_las(600)), -240);
    }

    #[test]
    fn precedencia() {
        let d = f(2020, 1, 7);
        let crudas = vec![
            ExcepcionCruda {
                nombre: None,
                desde: d,
                hasta: Some(d),
                tramos: vec![],
                regla: None,
                repeticiones: 0,
                diaria: false,
            },
            ExcepcionCruda {
                nombre: None,
                desde: f(2020, 1, 1),
                hasta: None,
                tramos: vec![Tramo {
                    desde: 0,
                    hasta: 60,
                }],
                regla: Some(Regla::Semanal {
                    dias: 0x04,
                    cada: 1,
                }),
                repeticiones: 3,
                diaria: false,
            },
        ];
        let r = resolver_excepciones(crudas);
        // La no periodica del 7 de enero tapa a la semanal de ese dia.
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].desde, d);
        assert!(r[0].tramos.is_empty());
    }
}
