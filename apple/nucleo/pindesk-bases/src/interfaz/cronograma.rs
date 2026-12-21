//! **La linea de tiempo, sin pintar** (PT6d, §9.6): `CalculoDeCronograma.kt`
//! de Android. De las filas a barras e hitos, dependencias incumplidas,
//! marcas de la escala, el encuadre (zoom y desplazamiento) y **las
//! dependientes que se empujan al mover una barra** ([`plan_al_mover`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::consultas::{GrupoResultado, ResultadoConsulta};
use crate::fecha::{Dia, Hora, Instante};
use crate::formulas::zonas::Zona;
use crate::interfaz::calendario::a_local;
use crate::json::{self, Json, Objeto};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;

/// Las cuatro escalas y su zoom de partida en px por dia (a escala 100).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscalaCrono {
    Dia,
    Semana,
    Mes,
    Trimestre,
}

impl EscalaCrono {
    pub fn px_por_dia(self) -> f32 {
        match self {
            EscalaCrono::Dia => 44.0,
            EscalaCrono::Semana => 10.0,
            EscalaCrono::Mes => 2.4,
            EscalaCrono::Trimestre => 0.9,
        }
    }
}

pub(crate) fn opc(v: &Vista) -> Option<&Objeto> {
    v.resto.as_ref()?.get("opc")?.como_objeto()
}

/// Lo que dice la vista: Dia si lleva `opc.dia` en el resto; si no, la del
/// contrato.
pub fn escala_de(v: &Vista) -> EscalaCrono {
    let OpcionesVista::Cronograma { escala, .. } = &v.opciones else {
        return EscalaCrono::Mes;
    };
    if matches!(opc(v).and_then(|o| o.get("dia")), Some(Json::Logico(true))) {
        return EscalaCrono::Dia;
    }
    match escala {
        Escala::Semana => EscalaCrono::Semana,
        Escala::Trimestre => EscalaCrono::Trimestre,
        _ => EscalaCrono::Mes,
    }
}

/// El `resto` con una clave propia dentro de `opc` (o sin ella).
pub(crate) fn resto_con_opcion(
    resto: Option<&Objeto>,
    clave: &str,
    valor: Option<Json>,
) -> Option<Objeto> {
    let propias = |o: Option<&Objeto>| -> Objeto {
        o.map(|o| {
            o.iter()
                .filter(|(k, _)| !k.starts_with('\u{0}'))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
    };
    let mut r = propias(resto);
    let mut o = propias(r.get("opc").and_then(Json::como_objeto));
    match valor {
        Some(v) => {
            o.insert(clave.into(), v);
        }
        None => {
            o.remove(clave);
        }
    }
    match json::resto_hecho(o) {
        Some(o) => {
            r.insert("opc".into(), Json::Objeto(o));
        }
        None => {
            r.remove("opc");
        }
    }
    json::resto_hecho(r)
}

/// La vista con otra escala (Dia = Semana en el contrato + la marca).
pub fn con_escala(v: &Vista, e: EscalaCrono) -> Vista {
    let OpcionesVista::Cronograma {
        inicio,
        fin,
        dependencias,
        ..
    } = &v.opciones
    else {
        return v.clone();
    };
    let contrato = match e {
        EscalaCrono::Dia | EscalaCrono::Semana => Escala::Semana,
        EscalaCrono::Mes => Escala::Mes,
        EscalaCrono::Trimestre => Escala::Trimestre,
    };
    Vista {
        opciones: OpcionesVista::Cronograma {
            inicio: inicio.clone(),
            fin: fin.clone(),
            escala: contrato,
            dependencias: dependencias.clone(),
        },
        resto: resto_con_opcion(
            v.resto.as_ref(),
            "dia",
            (e == EscalaCrono::Dia).then_some(Json::Logico(true)),
        ),
        ..v.clone()
    }
}

/// La vista con otro «Fin» (nada = el rango de la de inicio), como
/// `ElegirFin` de Android.
pub fn con_fin(v: &Vista, nuevo: Option<IdProp>) -> Vista {
    let mut v2 = v.clone();
    if let OpcionesVista::Cronograma { inicio, fin, .. } = &mut v2.opciones {
        *fin = nuevo.filter(|p| p != inicio);
    }
    v2
}

/// La vista con otro «Depende de» (nada = ninguna; solo una relacion
/// valida, [`es_dependencia_valida`]).
pub fn con_dependencias(v: &Vista, base: &Base, nueva: Option<IdProp>) -> Vista {
    let mut v2 = v.clone();
    if let OpcionesVista::Cronograma { dependencias, .. } = &mut v2.opciones {
        *dependencias = nueva.filter(|p| es_dependencia_valida(base, p));
    }
    v2
}

/// Las fechas que pueden ser el «Fin» y las relaciones que pueden ser el
/// «Depende de».
pub fn candidatas<'a>(base: &'a Base, v: &Vista) -> (Vec<&'a Propiedad>, Vec<&'a Propiedad>) {
    let inicio = match &v.opciones {
        OpcionesVista::Cronograma { inicio, .. } => Some(inicio),
        _ => None,
    };
    let fechas = base
        .vivas()
        .into_iter()
        .filter(|p| p.tipo == TipoProp::Fecha && Some(&p.id) != inicio)
        .collect();
    let relaciones = base
        .vivas()
        .into_iter()
        .filter(|p| es_dependencia_valida(base, &p.id))
        .collect();
    (fechas, relaciones)
}

/// Un momento local: dia y segundos desde las 00:00.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Momento {
    pub dia: Dia,
    pub s: u32,
}

impl Momento {
    pub fn inicio_de(dia: Dia) -> Momento {
        Momento { dia, s: 0 }
    }
    pub fn mas_dias(&self, n: i64) -> Momento {
        Momento {
            dia: self.dia.mas_dias(n),
            s: self.s,
        }
    }
    pub fn mas_horas(&self, h: u32) -> Momento {
        let t = self.s + h * 3600;
        Momento {
            dia: self.dia.mas_dias(i64::from(t / 86_400)),
            s: t % 86_400,
        }
    }
    /// Dias (con fraccion) desde el 1-1-1970.
    pub fn en_dias(&self) -> f64 {
        self.dia.ordinal() as f64 + f64::from(self.s) / 86_400.0
    }
}

fn segundos(h: &Hora) -> u32 {
    h.hora * 3600 + h.minuto * 60 + h.segundo
}

/// Un instante guardado en la hora local del aparato (las de todo el dia no
/// se desplazan).
pub fn momento(i: &Instante, zona: &Zona) -> Momento {
    match a_local(i, zona) {
        None => Momento::inicio_de(i.fecha),
        Some((d, h)) => Momento {
            dia: d,
            s: segundos(&h),
        },
    }
}

/// **El tramo de una fila** (fin exclusivo; un hito: fin = inicio).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tramo {
    pub inicio: Momento,
    pub fin_excl: Momento,
    pub hito: bool,
    pub todo_el_dia: bool,
}

impl Tramo {
    pub fn fin_de_dependencia(&self) -> Momento {
        if self.hito {
            self.inicio
        } else {
            self.fin_excl
        }
    }
    pub fn punto_del_hito(&self) -> Momento {
        if self.todo_el_dia {
            self.inicio.mas_horas(12)
        } else {
            self.inicio
        }
    }
}

fn opciones_de(o: &OpcionesVista) -> Option<(&IdProp, Option<&IdProp>, Option<&IdProp>)> {
    match o {
        OpcionesVista::Cronograma {
            inicio,
            fin,
            dependencias,
            ..
        } => Some((inicio, fin.as_ref(), dependencias.as_ref())),
        _ => None,
    }
}

fn fin_separado<'a>(inicio: &IdProp, fin: Option<&'a IdProp>) -> Option<&'a IdProp> {
    fin.filter(|f| *f != inicio)
}

/// Inicio y fin de una fila segun las opciones.
pub fn fechas_de(f: &Fila, o: &OpcionesVista) -> Option<(Instante, Option<Instante>)> {
    let (ini, fin, _) = opciones_de(o)?;
    let Some(Valor::Fecha {
        inicio,
        fin: fin_rango,
    }) = f.valores.get(ini)
    else {
        return None;
    };
    let fin = match fin_separado(ini, fin) {
        Some(p) => match f.valores.get(p) {
            Some(Valor::Fecha { inicio, fin }) => {
                Some(fin.clone().unwrap_or_else(|| inicio.clone()))
            }
            _ => None,
        },
        None => fin_rango.clone(),
    };
    Some((inicio.clone(), fin))
}

/// **«Cambiar inicio y fin» sin arrastrar** (`valoresConFechas`): los
/// valores que escriben esos dias (`nuevo_fin` nada = hito), con la hora
/// que tuvieran; el fin nunca antes del inicio. Solo lo que cambia.
pub fn valores_con_fechas(
    f: &Fila,
    o: &OpcionesVista,
    nuevo_inicio: Dia,
    nuevo_fin: Option<Dia>,
) -> Vec<(IdProp, Option<Valor>)> {
    let Some((ini_p, fin_p, _)) = opciones_de(o) else {
        return Vec::new();
    };
    let (ini, fin) = fechas_de(f, o).unwrap_or((Instante::dia(nuevo_inicio), None));
    let a = Instante {
        fecha: nuevo_inicio,
        ..ini.clone()
    };
    let mut b = nuevo_fin.map(|d| Instante {
        fecha: d,
        ..fin.unwrap_or(ini)
    });
    if b.as_ref().is_some_and(|b| b.fecha < a.fecha) {
        b = Some(a.clone());
    }
    if b.as_ref() == Some(&a) {
        b = None;
    }
    let r: Vec<(IdProp, Option<Valor>)> = match fin_separado(ini_p, fin_p) {
        Some(fp) => vec![
            (
                ini_p.clone(),
                Some(Valor::Fecha {
                    inicio: a,
                    fin: None,
                }),
            ),
            (
                fp.clone(),
                b.map(|b| Valor::Fecha {
                    inicio: b,
                    fin: None,
                }),
            ),
        ],
        None => vec![(ini_p.clone(), Some(Valor::Fecha { inicio: a, fin: b }))],
    };
    r.into_iter()
        .filter(|(k, v)| f.valores.get(k) != v.as_ref())
        .collect()
}

pub fn tramo_de(f: &Fila, o: &OpcionesVista, zona: &Zona) -> Option<Tramo> {
    let (i, fi) = fechas_de(f, o)?;
    let mut a = momento(&i, zona);
    let mut todo_a = i.hora.is_none();
    let Some(fi) = fi else {
        return Some(Tramo {
            inicio: a,
            fin_excl: a,
            hito: true,
            todo_el_dia: todo_a,
        });
    };
    let mut b = momento(&fi, zona);
    let mut todo_b = fi.hora.is_none();
    if b < a {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut todo_a, &mut todo_b);
    }
    if a == b {
        return Some(Tramo {
            inicio: a,
            fin_excl: a,
            hito: true,
            todo_el_dia: todo_a,
        });
    }
    let fin_excl = if todo_b {
        Momento::inicio_de(b.dia.mas_dias(1))
    } else {
        b
    };
    Some(Tramo {
        inicio: a,
        fin_excl,
        hito: false,
        todo_el_dia: todo_a && todo_b,
    })
}

/// Las predecesoras de una fila (su relacion «depende de», sin ella misma).
pub fn predecesoras_de(f: &Fila, dep: Option<&IdProp>) -> Vec<IdFila> {
    let Some(dep) = dep else { return Vec::new() };
    match f.valores.get(dep) {
        Some(Valor::Relacion(s)) => s.iter().filter(|x| **x != f.id).cloned().collect(),
        _ => Vec::new(),
    }
}

fn incumple(p: &Tramo, s: &Tramo) -> bool {
    s.inicio < p.fin_de_dependencia()
}

/// **Dependencias incumplidas**: las que empiezan antes de que acabe su
/// predecesora. Por fila, las predecesoras que incumple.
pub fn dependencias_incumplidas(
    tramos: &HashMap<IdFila, Tramo>,
    predecesoras: &BTreeMap<IdFila, Vec<IdFila>>,
) -> BTreeMap<IdFila, BTreeSet<IdFila>> {
    let mut r = BTreeMap::new();
    for (fila, preds) in predecesoras {
        let Some(t) = tramos.get(fila) else { continue };
        let malas: BTreeSet<IdFila> = preds
            .iter()
            .filter(|p| tramos.get(*p).is_some_and(|tp| incumple(tp, t)))
            .cloned()
            .collect();
        if !malas.is_empty() {
            r.insert(fila.clone(), malas);
        }
    }
    r
}

/// Un renglon: la cabecera de un carril (grupo) o una tarea.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renglon {
    Carril {
        clave: String,
        etiqueta: String,
        n: usize,
    },
    Tarea {
        clave: String,
        id: IdFila,
        n: usize,
    },
}

/// **Todo lo que la linea de tiempo pinta**, calculado una vez.
#[derive(Clone, Debug)]
pub struct ModeloCronograma {
    pub renglones: Vec<Renglon>,
    pub tramos: HashMap<IdFila, Tramo>,
    pub predecesoras: BTreeMap<IdFila, Vec<IdFila>>,
    pub incumplidas: BTreeMap<IdFila, BTreeSet<IdFila>>,
    pub desde: Dia,
    pub hasta: Dia,
    pub renglon_de: HashMap<IdFila, usize>,
}

/// Margen alrededor de las fechas.
pub const MARGEN_DIAS: i64 = 21;

/// «Depende de» vale si es una relacion viva con la misma base.
pub fn es_dependencia_valida(base: &Base, id: &IdProp) -> bool {
    base.propiedad(id).is_some_and(|p| {
        p.borrada.is_none()
            && p.tipo == TipoProp::Relacion
            && matches!(&p.config, ConfigProp::Relacion { destino, .. } if *destino == base.id)
    })
}

fn primero_de_mes(d: Dia) -> Dia {
    Dia { dia: 1, ..d }
}

fn primero_del_mes_siguiente(d: Dia) -> Dia {
    if d.mes == 12 {
        Dia {
            anio: d.anio + 1,
            mes: 1,
            dia: 1,
        }
    } else {
        Dia {
            mes: d.mes + 1,
            dia: 1,
            ..d
        }
    }
}

impl ModeloCronograma {
    pub fn construir(
        base: &Base,
        o: &OpcionesVista,
        resultado: &ResultadoConsulta,
        filas: &InstantaneaFilas,
        zona: &Zona,
        hoy: Dia,
    ) -> ModeloCronograma {
        let mut renglones = Vec::new();
        let mut renglon_de: HashMap<IdFila, usize> = HashMap::new();
        let mut orden: Vec<IdFila> = Vec::new();
        let mut n = 0;
        fn rec(
            g: &GrupoResultado,
            ruta: &str,
            renglones: &mut Vec<Renglon>,
            renglon_de: &mut HashMap<IdFila, usize>,
            orden: &mut Vec<IdFila>,
            n: &mut usize,
        ) {
            if g.clave != GrupoResultado::SIN_GRUPO {
                renglones.push(Renglon::Carril {
                    clave: format!("g:{ruta}{}", g.clave),
                    etiqueta: g.etiqueta.clone(),
                    n: g.filas.len(),
                });
            }
            if g.subgrupos.is_empty() {
                for id in &g.filas {
                    if !renglon_de.contains_key(id) {
                        renglon_de.insert(id.clone(), renglones.len());
                        orden.push(id.clone());
                    }
                    renglones.push(Renglon::Tarea {
                        clave: format!("f:{ruta}{}:{}", g.clave, id.0),
                        id: id.clone(),
                        n: *n,
                    });
                    *n += 1;
                }
            } else {
                for s in &g.subgrupos {
                    rec(
                        s,
                        &format!("{ruta}{}/", g.clave),
                        renglones,
                        renglon_de,
                        orden,
                        n,
                    );
                }
            }
        }
        for g in &resultado.grupos {
            rec(g, "", &mut renglones, &mut renglon_de, &mut orden, &mut n);
        }
        let dep = opciones_de(o)
            .and_then(|(_, _, d)| d)
            .filter(|d| es_dependencia_valida(base, d));
        let mut tramos = HashMap::new();
        let mut preds = BTreeMap::new();
        for id in &orden {
            let Some(f) = filas.fila(id) else { continue };
            if let Some(t) = tramo_de(f, o, zona) {
                tramos.insert(id.clone(), t);
            }
            let p = predecesoras_de(f, dep);
            if !p.is_empty() {
                for q in &p {
                    if !tramos.contains_key(q)
                        && let Some(t) = filas.fila(q).and_then(|fq| tramo_de(fq, o, zona))
                    {
                        tramos.insert(q.clone(), t);
                    }
                }
                preds.insert(id.clone(), p);
            }
        }
        let incumplidas = dependencias_incumplidas(&tramos, &preds);
        let visibles: Vec<&Tramo> = orden.iter().filter_map(|id| tramos.get(id)).collect();
        let minimo = visibles.iter().map(|t| t.inicio.dia).min().unwrap_or(hoy);
        let maximo = visibles.iter().map(|t| t.fin_excl.dia).max().unwrap_or(hoy);
        let desde = primero_de_mes(minimo.min(hoy).mas_dias(-MARGEN_DIAS));
        let hasta = primero_del_mes_siguiente(maximo.max(hoy).mas_dias(MARGEN_DIAS));
        ModeloCronograma {
            renglones,
            tramos,
            predecesoras: preds,
            incumplidas,
            desde,
            hasta,
            renglon_de,
        }
    }

    pub fn num_incumplidas(&self) -> usize {
        self.incumplidas.values().map(BTreeSet::len).sum()
    }
}

/// La propiedad que colorea las barras: la primera ESTADO viva (visible si
/// la hay); si no, la primera SELECCION.
pub fn propiedad_de_color<'a>(base: &'a Base, vista: &Vista) -> Option<&'a Propiedad> {
    let vivas: Vec<&Propiedad> = base
        .propiedades
        .iter()
        .filter(|p| p.borrada.is_none())
        .collect();
    let visibles: HashSet<&IdProp> = vista.visibles.iter().map(|c| &c.prop).collect();
    let primera = |t: TipoProp| {
        let l: Vec<&&Propiedad> = vivas.iter().filter(|p| p.tipo == t).collect();
        l.iter()
            .find(|p| visibles.contains(&p.id))
            .or(l.first())
            .map(|p| **p)
    };
    primera(TipoProp::Estado).or_else(|| primera(TipoProp::Seleccion))
}

// ─────────────────────────────── Marcas de la cabecera ───────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnidadDeMarca {
    Dia,
    Semana,
    Mes,
    Trimestre,
}

pub fn unidad_para(px_por_dia: f32) -> UnidadDeMarca {
    if px_por_dia >= 22.0 {
        UnidadDeMarca::Dia
    } else if px_por_dia >= 5.0 {
        UnidadDeMarca::Semana
    } else if px_por_dia >= 1.4 {
        UnidadDeMarca::Mes
    } else {
        UnidadDeMarca::Trimestre
    }
}

pub fn inicio_de_marca(d: Dia, u: UnidadDeMarca, semana: u32) -> Dia {
    match u {
        UnidadDeMarca::Dia => d,
        UnidadDeMarca::Semana => crate::interfaz::calendario::inicio_de_semana(&d, semana),
        UnidadDeMarca::Mes => primero_de_mes(d),
        UnidadDeMarca::Trimestre => Dia {
            anio: d.anio,
            mes: (d.mes - 1) / 3 * 3 + 1,
            dia: 1,
        },
    }
}

pub fn siguiente_marca(d: Dia, u: UnidadDeMarca) -> Dia {
    match u {
        UnidadDeMarca::Dia => d.mas_dias(1),
        UnidadDeMarca::Semana => d.mas_dias(7),
        UnidadDeMarca::Mes => primero_del_mes_siguiente(d),
        UnidadDeMarca::Trimestre => {
            primero_del_mes_siguiente(primero_del_mes_siguiente(primero_del_mes_siguiente(d)))
        }
    }
}

/// Las marcas entre `a` y `b` (la primera puede empezar antes de `a`).
pub fn marcas(a: Dia, b: Dia, u: UnidadDeMarca, semana: u32, maximo: usize) -> Vec<Dia> {
    let mut r = Vec::new();
    let mut d = inicio_de_marca(a, u, semana);
    while d < b && r.len() < maximo {
        r.push(d);
        d = siguiente_marca(d, u);
    }
    r
}

// ─────────────────────────────── El encuadre ───────────────────────────────

/// El intervalo que se puede recorrer (dias) y el ancho de las barras (px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limites {
    pub desde: f64,
    pub hasta: f64,
    pub ancho_visible: f32,
}

/// **El encuadre del area de barras**: px por dia y el dia del borde
/// izquierdo (en dias absolutos: que cambien los datos no corre lo visto).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Encuadre {
    pub px_por_dia: f32,
    pub dia0: f64,
}

impl Encuadre {
    pub fn x(&self, dia: f64) -> f32 {
        ((dia - self.dia0) * f64::from(self.px_por_dia)) as f32
    }
    pub fn dia(&self, x: f32) -> f64 {
        self.dia0 + f64::from(x / self.px_por_dia)
    }
    pub fn limitado(&self, l: &Limites) -> Encuadre {
        let max = l
            .desde
            .max(l.hasta - f64::from(l.ancho_visible / self.px_por_dia));
        Encuadre {
            dia0: self.dia0.clamp(l.desde, max),
            ..*self
        }
    }
    pub fn desplazar(&self, dx: f32, l: &Limites) -> Encuadre {
        Encuadre {
            dia0: self.dia0 + f64::from(dx / self.px_por_dia),
            ..*self
        }
        .limitado(l)
    }
    /// Acerca o aleja alrededor de `foco` (px desde el borde izquierdo).
    pub fn zoom(&self, factor: f32, foco: f32, min_px: f32, max_px: f32, l: &Limites) -> Encuadre {
        let nuevo = (self.px_por_dia * factor).clamp(min_px, max_px);
        if nuevo == self.px_por_dia {
            return *self;
        }
        let en_foco = self.dia(foco);
        Encuadre {
            px_por_dia: nuevo,
            dia0: en_foco - f64::from(foco / nuevo),
        }
        .limitado(l)
    }
    /// El de partida: «hoy» a un cuarto del ancho (si cae dentro), o el
    /// principio de las barras.
    pub fn inicial(
        m: &ModeloCronograma,
        px_por_dia: f32,
        ancho_visible: f32,
        hoy: Dia,
    ) -> Encuadre {
        let primera = m
            .tramos
            .values()
            .map(|t| t.inicio)
            .min()
            .map_or(hoy.ordinal() as f64, |x| x.en_dias());
        let foco = if hoy >= m.desde && hoy < m.hasta {
            hoy.ordinal() as f64
        } else {
            primera
        };
        Encuadre {
            px_por_dia,
            dia0: foco - f64::from(ancho_visible / 4.0 / px_por_dia),
        }
        .limitado(&m.limites(ancho_visible))
    }
}

impl ModeloCronograma {
    pub fn limites(&self, ancho_visible: f32) -> Limites {
        Limites {
            desde: self.desde.ordinal() as f64,
            hasta: self.hasta.ordinal() as f64,
            ancho_visible,
        }
    }
}

// ─────────────────────────────── Cambiar fechas ───────────────────────────────

/// Que se mueve: la barra entera, su inicio o su fin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asidero {
    Todo,
    Inicio,
    Fin,
}

fn mas(i: &Instante, d: i64) -> Instante {
    Instante {
        fecha: i.fecha.mas_dias(d),
        ..i.clone()
    }
}

/// **Los valores nuevos al mover `dias` dias** la barra, su inicio o su fin.
/// Conserva horas y zonas; el inicio nunca pasa del fin ni al reves.
pub fn valores_al_mover(
    f: &Fila,
    o: &OpcionesVista,
    asidero: Asidero,
    dias: i64,
) -> BTreeMap<IdProp, Option<Valor>> {
    let mut r = BTreeMap::new();
    if dias == 0 {
        return r;
    }
    let Some((p_ini, p_fin, _)) = opciones_de(o) else {
        return r;
    };
    let Some(Valor::Fecha {
        inicio: ini,
        fin: vi_fin,
    }) = f.valores.get(p_ini)
    else {
        return r;
    };
    let separada = fin_separado(p_ini, p_fin);
    let vf = separada.and_then(|p| match f.valores.get(p) {
        Some(Valor::Fecha { inicio, fin }) => Some((inicio.clone(), fin.clone())),
        _ => None,
    });
    let fin: Option<Instante> = if separada.is_some() {
        vf.as_ref()
            .map(|(i, fi)| fi.clone().unwrap_or_else(|| i.clone()))
    } else {
        vi_fin.clone()
    };
    let antes = |a: &Instante, b: &Instante| {
        a.fecha < b.fecha
            || (a.fecha == b.fecha
                && a.hora.unwrap_or(Hora::MEDIANOCHE) < b.hora.unwrap_or(Hora::MEDIANOCHE))
    };
    let (ni, nf) = match asidero {
        Asidero::Todo => (mas(ini, dias), fin.as_ref().map(|x| mas(x, dias))),
        Asidero::Inicio => {
            let n = mas(ini, dias);
            let ni = match &fin {
                Some(fi) if antes(fi, &n) => Instante {
                    hora: n.hora.or(fi.hora),
                    ..fi.clone()
                },
                _ => n,
            };
            (ni, fin.clone())
        }
        Asidero::Fin => {
            let n = mas(fin.as_ref().unwrap_or(ini), dias);
            let nf = if antes(&n, ini) { ini.clone() } else { n };
            (ini.clone(), Some(nf))
        }
    };
    let fin_final = nf.filter(|x| *x != ni);
    match separada {
        Some(pf) => {
            r.insert(
                p_ini.clone(),
                Some(Valor::Fecha {
                    inicio: ni,
                    fin: vi_fin.as_ref().map(|x| {
                        if asidero == Asidero::Todo {
                            mas(x, dias)
                        } else {
                            x.clone()
                        }
                    }),
                }),
            );
            if fin_final.is_some() || vf.is_some() {
                r.insert(
                    pf.clone(),
                    fin_final.map(|x| Valor::Fecha {
                        inicio: x,
                        fin: None,
                    }),
                );
            }
        }
        None => {
            r.insert(
                p_ini.clone(),
                Some(Valor::Fecha {
                    inicio: ni,
                    fin: fin_final,
                }),
            );
        }
    }
    r.retain(|k, v| f.valores.get(k) != v.as_ref());
    r
}

// ─────────────────────────────── Al mover: empujar las dependientes ───────────────────────────────

/// Que hace la vista cuando mover una barra dejaria incumplida una
/// sucesora (en `opc.alMover` del resto).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlMover {
    Preguntar,
    Siempre,
    Nunca,
}

impl AlMover {
    fn clave(self) -> &'static str {
        match self {
            AlMover::Preguntar => "preguntar",
            AlMover::Siempre => "siempre",
            AlMover::Nunca => "nunca",
        }
    }
}

pub fn al_mover_de(v: &Vista) -> AlMover {
    match opc(v)
        .and_then(|o| o.get("alMover"))
        .and_then(Json::como_texto)
    {
        Some("siempre") => AlMover::Siempre,
        Some("nunca") => AlMover::Nunca,
        _ => AlMover::Preguntar,
    }
}

pub fn con_al_mover(v: &Vista, a: AlMover) -> Vista {
    Vista {
        resto: resto_con_opcion(
            v.resto.as_ref(),
            "alMover",
            (a != AlMover::Preguntar).then(|| Json::texto(a.clave())),
        ),
        ..v.clone()
    }
}

/// Las sucesoras de cada fila (quien depende de ella), en orden estable.
pub fn sucesoras_de(predecesoras: &BTreeMap<IdFila, Vec<IdFila>>) -> HashMap<IdFila, Vec<IdFila>> {
    let mut r: HashMap<IdFila, Vec<IdFila>> = HashMap::new();
    for (fila, preds) in predecesoras {
        for p in preds {
            if p != fila {
                r.entry(p.clone()).or_default().push(fila.clone());
            }
        }
    }
    for v in r.values_mut() {
        v.sort();
    }
    r
}

/// Los dias enteros que hay que empujar un tramo que empieza en `inicio`
/// para que no empiece antes de `hasta`.
pub fn dias_para_empezar_despues(inicio: Momento, hasta: Momento) -> i64 {
    if inicio >= hasta {
        return 0;
    }
    let mut n = inicio.dia.dias_hasta(&hasta.dia);
    if hasta.s < inicio.s {
        n -= 1;
    }
    if inicio.mas_dias(n) < hasta {
        n += 1;
    }
    n
}

/// **Lo que habria que empujar**: las sucesoras que pasan a incumplir, los
/// dias de cada fila empujada (en cascada) y las dependencias cortadas por
/// cerrar un ciclo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Empujes {
    pub nuevas: BTreeSet<IdFila>,
    pub dias: Vec<(IdFila, i64)>,
    pub ciclos: Vec<(IdFila, IdFila)>,
}

impl Empujes {
    pub fn vacio(&self) -> bool {
        self.dias.is_empty()
    }
}

/// Los empujes con los tramos de antes, las sucesoras y el tramo nuevo de
/// la movida. Lineal; un recorrido iterativo (sin desbordar la pila).
pub fn empujes_de_dependientes(
    tramos: &HashMap<IdFila, Tramo>,
    sucesoras: &HashMap<IdFila, Vec<IdFila>>,
    movida: &IdFila,
    nuevo: Tramo,
) -> Empujes {
    let vacio = Vec::new();
    let hijos_de = |u: &IdFila| sucesoras.get(u).unwrap_or(&vacio);
    let antes = tramos.get(movida);
    let nuevas: BTreeSet<IdFila> = hijos_de(movida)
        .iter()
        .filter(|s| {
            tramos
                .get(*s)
                .is_some_and(|ts| incumple(&nuevo, ts) && antes.is_none_or(|a| !incumple(a, ts)))
        })
        .cloned()
        .collect();
    if nuevas.is_empty() {
        return Empujes::default();
    }
    // 1. Orden topologico y dependencias que cierran ciclos.
    let mut en_camino: HashSet<IdFila> = HashSet::new();
    let mut vista: HashSet<IdFila> = HashSet::new();
    let mut cortadas: HashSet<(IdFila, IdFila)> = HashSet::new();
    let mut postorden: Vec<IdFila> = Vec::new();
    let mut pila: Vec<(IdFila, usize)> = vec![(movida.clone(), 0)];
    en_camino.insert(movida.clone());
    vista.insert(movida.clone());
    while let Some((u, i)) = pila.last().cloned() {
        let hijos = hijos_de(&u);
        if i >= hijos.len() {
            pila.pop();
            en_camino.remove(&u);
            postorden.push(u);
            continue;
        }
        pila.last_mut().expect("hay").1 = i + 1;
        let s = &hijos[i];
        if !tramos.contains_key(s) {
            continue;
        }
        if en_camino.contains(s) {
            cortadas.insert((u.clone(), s.clone()));
            continue;
        }
        if vista.insert(s.clone()) {
            pila.push((s.clone(), 0));
            en_camino.insert(s.clone());
        }
    }
    // 2. Una pasada en orden topologico.
    let mut ahora: HashMap<IdFila, Tramo> = HashMap::new();
    ahora.insert(movida.clone(), nuevo);
    let mut dias: Vec<(IdFila, i64)> = Vec::new();
    let mut ciclos = Vec::new();
    for u in postorden.iter().rev() {
        let Some(tu) = ahora.get(u).copied() else {
            continue;
        };
        for s in hijos_de(u) {
            let Some(ts) = ahora.get(s).or_else(|| tramos.get(s)).copied() else {
                continue;
            };
            if !incumple(&tu, &ts) {
                continue;
            }
            if cortadas.contains(&(u.clone(), s.clone())) {
                ciclos.push((u.clone(), s.clone()));
                continue;
            }
            let n = dias_para_empezar_despues(ts.inicio, tu.fin_de_dependencia());
            if n <= 0 {
                continue;
            }
            ahora.insert(
                s.clone(),
                Tramo {
                    inicio: ts.inicio.mas_dias(n),
                    fin_excl: ts.fin_excl.mas_dias(n),
                    ..ts
                },
            );
            match dias.iter_mut().find(|(x, _)| x == s) {
                Some((_, d)) => *d += n,
                None => dias.push((s.clone(), n)),
            }
        }
    }
    Empujes {
        nuevas,
        dias,
        ciclos,
    }
}

/// **Un cambio de fechas con sus dependientes**: todo se escribe de una vez,
/// como un solo paso de deshacer.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanAlMover {
    pub fila: IdFila,
    pub cambios: BTreeMap<IdProp, Option<Valor>>,
    pub empujes: Empujes,
    pub empujadas: Vec<(IdFila, BTreeMap<IdProp, Option<Valor>>)>,
}

impl PlanAlMover {
    pub fn afecta_a_otras(&self) -> bool {
        !self.empujes.nuevas.is_empty()
    }
    pub fn n(&self) -> usize {
        self.empujadas.len()
    }
    /// La fila movida y las empujadas, en orden.
    pub fn todos(&self) -> Vec<(IdFila, BTreeMap<IdProp, Option<Valor>>)> {
        let mut v = vec![(self.fila.clone(), self.cambios.clone())];
        v.extend(self.empujadas.iter().cloned());
        v
    }
    /// Solo la fila movida (lo de «Dejar como esta»).
    pub fn sin_empujar(&self) -> Vec<(IdFila, BTreeMap<IdProp, Option<Valor>>)> {
        vec![(self.fila.clone(), self.cambios.clone())]
    }
}

fn con_cambios(f: &Fila, cambios: &BTreeMap<IdProp, Option<Valor>>) -> Fila {
    let mut x = f.clone();
    for (p, v) in cambios {
        match v {
            Some(v) => {
                x.valores.insert(p.clone(), v.clone());
            }
            None => {
                x.valores.remove(p);
            }
        }
    }
    x
}

/// El plan de poner `cambios` en `fila`, con todas las filas de la
/// coleccion (tambien las que el filtro oculta).
pub fn plan_al_mover(
    base: &Base,
    o: &OpcionesVista,
    filas: &InstantaneaFilas,
    zona: &Zona,
    fila: &IdFila,
    cambios: BTreeMap<IdProp, Option<Valor>>,
) -> PlanAlMover {
    let sin = |cambios| PlanAlMover {
        fila: fila.clone(),
        cambios,
        empujes: Empujes::default(),
        empujadas: Vec::new(),
    };
    let Some(dep) = opciones_de(o)
        .and_then(|(_, _, d)| d)
        .filter(|d| es_dependencia_valida(base, d))
    else {
        return sin(cambios);
    };
    let Some(f) = filas.fila(fila) else {
        return sin(cambios);
    };
    let Some(nuevo) = tramo_de(&con_cambios(f, &cambios), o, zona) else {
        return sin(cambios);
    };
    let mut tramos = HashMap::new();
    let mut preds = BTreeMap::new();
    for x in filas.filas() {
        if let Some(t) = tramo_de(x, o, zona) {
            tramos.insert(x.id.clone(), t);
        }
        let p = predecesoras_de(x, Some(dep));
        if !p.is_empty() {
            preds.insert(x.id.clone(), p);
        }
    }
    let empujes = empujes_de_dependientes(&tramos, &sucesoras_de(&preds), fila, nuevo);
    let mut empujadas = Vec::new();
    for (id, d) in &empujes.dias {
        if let Some(x) = filas.fila(id) {
            let v = valores_al_mover(x, o, Asidero::Todo, *d);
            if !v.is_empty() {
                empujadas.push((id.clone(), v));
            }
        }
    }
    PlanAlMover {
        fila: fila.clone(),
        cambios,
        empujes,
        empujadas,
    }
}
