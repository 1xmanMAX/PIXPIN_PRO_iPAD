//! **Vistas enlazadas** (§10.2, PT8; `ConsultaEnlazada`, `RellenoDesdeFiltro`
//! y `FiltroSugerido` de Android). Puro: el repositorio y el motor se dan.
//!
//! - La vista de un bloque es la suya propia, la que nombra o, si se borro,
//!   la primera viva de la coleccion. Su filtro extra se combina con Y con el
//!   de la vista; `EstaFila` es la fila o pagina que contiene el bloque.
//! - Lo que se enseña es compacto: las primeras N filas, las columnas del
//!   tablero, la agenda del calendario de hoy en adelante o lo de los
//!   proximos 30 dias del cronograma.
//! - El «+» rellena lo que el filtro obliga a tener, para que la fila nueva
//!   aparezca en la vista que la creo.

use std::collections::BTreeMap;

use crate::aplicador::Resultado;
use crate::consultas::{Consulta, GrupoResultado, MotorDeConsultas, ResultadoConsulta};
use crate::fecha::{Dia, Instante};
use crate::formulas::Contexto;
use crate::interfaz::cuerpo;
use crate::modelo::*;
use crate::repositorio::{Azar, InstantaneaFilas, RepositorioDeBases};
use crate::servicios::{
    Aplicado, CambioEnBase, CodigoDeError, ErrorDeBase, Operacion, PlantillaDeBase, ResumenBase,
};

/// Alturas que admite el bloque (`alto`).
pub const ALTOS: [i32; 3] = [3, 5, 10];
/// Como mucho 10 vistas enlazadas por pagina.
pub const MAXIMO_POR_PAGINA: usize = 10;
/// El cronograma compacto enseña los proximos 30 dias.
pub const DIAS_DE_CRONOGRAMA: i64 = 30;

/// Lo compacto de cada tipo de vista.
#[derive(Clone, Debug, PartialEq)]
pub enum Compacto {
    /// Tabla, lista, galeria y grafico: las primeras N filas. Cronograma: las
    /// de los proximos dias.
    Filas(Vec<IdFila>),
    /// Tablero: sus columnas (etiqueta, las primeras N, cuantas hay).
    Columnas(Vec<(String, Vec<IdFila>, usize)>),
    /// Calendario, como agenda: de hoy en adelante, por dia.
    Agenda(Vec<(Dia, Vec<IdFila>)>),
}

/// Lo que pinta un bloque de vista enlazada.
#[derive(Clone, Debug)]
pub enum EstadoEnlazado {
    /// «Coleccion no disponible (sin acceso o borrada)»: el bloque conserva
    /// su configuracion.
    NoDisponible,
    Listo(Box<Enlazada>),
}

#[derive(Clone, Debug)]
pub struct Enlazada {
    pub base: Base,
    pub vista: Vista,
    pub resultado: ResultadoConsulta,
    pub filas: InstantaneaFilas,
    /// El de la vista y el extra unidos con Y (lo que rellena el «+»).
    pub filtro: Option<Filtro>,
    pub compacto: Compacto,
}

/// La altura del bloque (la primera de [`ALTOS`] que llega).
pub fn alto(a: i32) -> usize {
    ALTOS
        .iter()
        .copied()
        .find(|x| *x >= a)
        .unwrap_or(ALTOS[ALTOS.len() - 1]) as usize
}

/// La vista que enseña el bloque.
pub fn vista_de(base: &Base, vista: Option<&IdVista>, propia: Option<&Vista>) -> Option<Vista> {
    if let Some(p) = propia {
        return Some(p.clone());
    }
    let vivas = base.vistas_vivas();
    vivas
        .iter()
        .find(|v| Some(&v.id) == vista)
        .or(vivas.first())
        .map(|v| (*v).clone())
}

/// Cuantas vistas enlazadas hay en un cuerpo; si cabe otra.
pub fn cabe_otra(cuerpo: &[Bloque]) -> bool {
    cuerpo
        .iter()
        .filter(|b| matches!(b.clase, ClaseBloque::VistaEnlazada { .. }))
        .count()
        < MAXIMO_POR_PAGINA
}

/// La consulta viva de un bloque `b` (que debe ser una vista enlazada).
pub fn consultar(
    repo: &dyn RepositorioDeBases,
    b: &Bloque,
    motor: &dyn MotorDeConsultas,
    ctx: &Contexto,
) -> EstadoEnlazado {
    let ClaseBloque::VistaEnlazada {
        base,
        vista,
        propia,
        filtro_extra,
        alto: a,
    } = &b.clase
    else {
        return EstadoEnlazado::NoDisponible;
    };
    let Some(esquema) = repo.base(base) else {
        return EstadoEnlazado::NoDisponible;
    };
    let Some(v) = vista_de(&esquema, vista.as_ref(), propia.as_deref()) else {
        return EstadoEnlazado::NoDisponible;
    };
    let filas = repo.filas(base);
    let c = Consulta {
        base: esquema.clone(),
        vista: v.clone(),
        filtro_extra: filtro_extra.clone(),
        busqueda: None,
    };
    let resultado = motor.ejecutar(&c, &filas, ctx);
    let compacto = compactar(&esquema, &v, &resultado, &filas, ctx.ahora.fecha, alto(*a));
    EstadoEnlazado::Listo(Box::new(Enlazada {
        filtro: combinar(v.filtro.as_ref(), filtro_extra.as_ref()),
        base: esquema,
        vista: v,
        resultado,
        filas,
        compacto,
    }))
}

fn fecha_de(f: Option<&Fila>, p: Option<&IdProp>) -> Option<(Dia, Dia)> {
    match f?.valores.get(p?)? {
        Valor::Fecha { inicio, fin } => {
            Some((inicio.fecha, fin.as_ref().map_or(inicio.fecha, |x| x.fecha)))
        }
        _ => None,
    }
}

/// Lo que cabe en el bloque segun el tipo de vista y la altura.
pub fn compactar(
    _base: &Base,
    vista: &Vista,
    r: &ResultadoConsulta,
    filas: &InstantaneaFilas,
    hoy: Dia,
    alto: usize,
) -> Compacto {
    let todas = r.filas();
    match (&vista.tipo, &vista.opciones) {
        (TipoVista::Tablero, _) => {
            let grupos: Vec<&GrupoResultado> = r
                .grupos
                .iter()
                .filter(|g| g.clave != GrupoResultado::SIN_GRUPO)
                .collect();
            if grupos.is_empty() {
                return Compacto::Columnas(vec![(
                    String::new(),
                    todas.iter().take(alto).cloned().collect(),
                    todas.len(),
                )]);
            }
            Compacto::Columnas(
                grupos
                    .into_iter()
                    .map(|g| {
                        let mut ids = Vec::new();
                        fn rec(g: &GrupoResultado, ids: &mut Vec<IdFila>) {
                            for f in &g.filas {
                                if !ids.contains(f) {
                                    ids.push(f.clone());
                                }
                            }
                            for s in &g.subgrupos {
                                rec(s, ids);
                            }
                        }
                        rec(g, &mut ids);
                        let n = ids.len();
                        ids.truncate(alto);
                        (g.etiqueta.clone(), ids, n)
                    })
                    .collect(),
            )
        }
        (TipoVista::Calendario, OpcionesVista::Calendario { fecha, .. }) => {
            let mut con_fecha: Vec<(Dia, IdFila)> = todas
                .iter()
                .filter_map(|id| {
                    let (a, b) = fecha_de(filas.fila(id), Some(fecha))?;
                    (b >= hoy).then(|| (a.max(hoy), id.clone()))
                })
                .collect();
            con_fecha.sort_by_key(|x| x.0);
            con_fecha.truncate(alto);
            let mut agenda: Vec<(Dia, Vec<IdFila>)> = Vec::new();
            for (d, id) in con_fecha {
                match agenda.last_mut() {
                    Some((x, l)) if *x == d => l.push(id),
                    _ => agenda.push((d, vec![id])),
                }
            }
            Compacto::Agenda(agenda)
        }
        (TipoVista::Cronograma, o) => {
            let limite = hoy.mas_dias(DIAS_DE_CRONOGRAMA);
            let mut l: Vec<(Instante, IdFila)> = todas
                .iter()
                .filter_map(|id| {
                    let f = filas.fila(id)?;
                    let (a, b) = crate::interfaz::cronograma::fechas_de(f, o)?;
                    let fin = b.as_ref().map_or(a.fecha, |x| x.fecha);
                    (fin >= hoy && a.fecha <= limite).then(|| (a, id.clone()))
                })
                .collect();
            l.sort_by_key(|x| x.0.fecha);
            Compacto::Filas(l.into_iter().map(|x| x.1).take(alto).collect())
        }
        (TipoVista::Galeria, _) => {
            Compacto::Filas(todas.iter().take(alto.max(6)).cloned().collect())
        }
        _ => Compacto::Filas(todas.iter().take(alto).cloned().collect()),
    }
}

// ─────────────────────────────── El «+» que rellena ───────────────────────────────

/// El filtro de la vista y el extra del bloque, unidos con Y.
pub fn combinar(de_vista: Option<&Filtro>, extra: Option<&Filtro>) -> Option<Filtro> {
    let vacio = |f: &&Filtro| matches!(f, Filtro::Grupo { hijos, .. } if hijos.is_empty());
    let partes: Vec<Filtro> = [de_vista, extra]
        .into_iter()
        .flatten()
        .filter(|f| !vacio(f))
        .cloned()
        .collect();
    match partes.len() {
        0 => None,
        1 => Some(match partes.into_iter().next().expect("una") {
            g @ Filtro::Grupo { .. } => g,
            c => Filtro::Grupo {
                todas: true,
                hijos: vec![c],
            },
        }),
        _ => Some(Filtro::Grupo {
            todas: true,
            hijos: partes,
        }),
    }
}

/// Los valores que fija `filtro` en una fila nueva de `base`. Solo lo que se
/// cumple siempre (la raiz y los grupos «todas»); ni calculadas ni rutas a
/// traves de una relacion. Si dos condiciones fijan la misma propiedad, las
/// de conjunto se suman y en las demas manda la primera.
pub fn valores_del_filtro(
    base: &Base,
    filtro: Option<&Filtro>,
    esta_fila: Option<&IdFila>,
    yo: Option<&RefPersona>,
    hoy: Dia,
) -> BTreeMap<IdProp, Valor> {
    fn recorrer(
        f: &Filtro,
        base: &Base,
        esta_fila: Option<&IdFila>,
        yo: Option<&RefPersona>,
        hoy: Dia,
        r: &mut BTreeMap<IdProp, Valor>,
    ) {
        match f {
            Filtro::Grupo { todas, hijos } => {
                if *todas || hijos.len() == 1 {
                    for h in hijos {
                        recorrer(h, base, esta_fila, yo, hoy, r);
                    }
                }
            }
            Filtro::Condicion { ruta, op, valor } => {
                if ruta.atraves.is_some() {
                    return;
                }
                let Some(p) = base
                    .propiedad(&ruta.prop)
                    .filter(|p| p.borrada.is_none() && !p.tipo.es_de_solo_lectura())
                else {
                    return;
                };
                let Some(v) = valor_de(p, *op, valor.as_ref(), esta_fila, yo, hoy) else {
                    return;
                };
                let junto = match r.remove(&p.id) {
                    Some(a) => juntar(a, v),
                    None => v,
                };
                r.insert(p.id.clone(), junto);
            }
        }
    }
    let mut r = BTreeMap::new();
    if let Some(f) = filtro {
        recorrer(f, base, esta_fila, yo, hoy, &mut r);
    }
    r
}

fn juntar(a: Valor, b: Valor) -> Valor {
    match (a, b) {
        (Valor::Opciones(mut x), Valor::Opciones(y)) => {
            x.extend(y);
            Valor::Opciones(x)
        }
        (Valor::Relacion(mut x), Valor::Relacion(y)) => {
            x.extend(y);
            Valor::Relacion(x)
        }
        (Valor::Personas(mut x), Valor::Personas(y)) => {
            for p in y {
                if !x.iter().any(|q| q.id == p.id) {
                    x.push(p);
                }
            }
            Valor::Personas(x)
        }
        (a, _) => a,
    }
}

fn lit(o: Option<&Operando>) -> Option<&Valor> {
    match o? {
        Operando::Lit(v) => Some(v),
        Operando::Lista(l) if l.len() == 1 => l.first(),
        _ => None,
    }
}

fn opcion_viva(p: &Propiedad, id: &IdOpcion) -> bool {
    p.config
        .opciones()
        .is_some_and(|o| o.vivas().iter().any(|x| x.id == *id))
}

fn valor_de(
    p: &Propiedad,
    op: Operador,
    o: Option<&Operando>,
    esta_fila: Option<&IdFila>,
    yo: Option<&RefPersona>,
    hoy: Dia,
) -> Option<Valor> {
    let igual = matches!(op, Operador::Es | Operador::Igual);
    match p.tipo {
        TipoProp::Relacion => {
            if !matches!(op, Operador::Contiene | Operador::Es | Operador::AlgunaDe) {
                return None;
            }
            match o {
                Some(Operando::EstaFila) => esta_fila.map(|f| Valor::Relacion([f.clone()].into())),
                _ => match lit(o)? {
                    Valor::Relacion(s) if !s.is_empty() => Some(Valor::Relacion(s.clone())),
                    _ => None,
                },
            }
        }
        TipoProp::Seleccion | TipoProp::Estado => {
            if igual || op == Operador::AlgunaDe {
                match lit(o)? {
                    Valor::Opcion(id) if opcion_viva(p, id) => Some(Valor::Opcion(id.clone())),
                    _ => None,
                }
            } else if op == Operador::GrupoEs {
                let Some(Operando::Grupo(g)) = o else {
                    return None;
                };
                p.config
                    .opciones()?
                    .vivas()
                    .into_iter()
                    .find(|x| x.grupo == Some(*g))
                    .map(|x| Valor::Opcion(x.id.clone()))
            } else {
                None
            }
        }
        TipoProp::Multi => match op {
            Operador::Es | Operador::Contiene | Operador::AlgunaDe => match lit(o)? {
                Valor::Opcion(id) if opcion_viva(p, id) => {
                    Some(Valor::Opciones([id.clone()].into()))
                }
                Valor::Opciones(s) => {
                    let s: std::collections::BTreeSet<IdOpcion> =
                        s.iter().filter(|x| opcion_viva(p, x)).cloned().collect();
                    (!s.is_empty()).then_some(Valor::Opciones(s))
                }
                _ => None,
            },
            Operador::TodasDe => {
                let Some(Operando::Lista(l)) = o else {
                    return None;
                };
                let s: std::collections::BTreeSet<IdOpcion> = l
                    .iter()
                    .flat_map(|v| match v {
                        Valor::Opcion(id) => vec![id.clone()],
                        Valor::Opciones(s) => s.iter().cloned().collect(),
                        _ => Vec::new(),
                    })
                    .filter(|x| opcion_viva(p, x))
                    .collect();
                (!s.is_empty()).then_some(Valor::Opciones(s))
            }
            _ => None,
        },
        TipoProp::Titulo
        | TipoProp::Texto
        | TipoProp::Url
        | TipoProp::Correo
        | TipoProp::Telefono
        | TipoProp::Lugar => {
            if !igual {
                return None;
            }
            match o {
                Some(Operando::Texto(t)) if !t.trim().is_empty() => Some(Valor::Texto(t.clone())),
                _ => match lit(o)? {
                    Valor::Texto(t) if !t.trim().is_empty() => Some(Valor::Texto(t.clone())),
                    _ => None,
                },
            }
        }
        TipoProp::Numero => match (igual, lit(o)) {
            (true, Some(v @ Valor::Numero(_))) => Some(v.clone()),
            _ => None,
        },
        TipoProp::Casilla => {
            if op == Operador::Marcada {
                Some(Valor::Casilla(true))
            } else if igual {
                matches!(lit(o), Some(Valor::Casilla(true))).then_some(Valor::Casilla(true))
            } else {
                None
            }
        }
        TipoProp::Persona => {
            if op == Operador::SoyYo {
                yo.map(|y| Valor::Personas(vec![y.clone()]))
            } else if igual || op == Operador::Contiene {
                match lit(o)? {
                    Valor::Personas(l) if !l.is_empty() => Some(Valor::Personas(l.clone())),
                    _ => None,
                }
            } else {
                None
            }
        }
        TipoProp::Fecha => {
            if !(igual || op == Operador::Relativa) {
                return None;
            }
            match o {
                Some(Operando::FechaRel(r, _)) => {
                    let d = match r {
                        RelativaFecha::Hoy => hoy,
                        RelativaFecha::Ayer => hoy.mas_dias(-1),
                        RelativaFecha::Manana => hoy.mas_dias(1),
                        _ => return None,
                    };
                    Some(Valor::fecha(Instante::dia(d)))
                }
                _ => match lit(o)? {
                    v @ Valor::Fecha { .. } => Some(v.clone()),
                    _ => None,
                },
            }
        }
        _ => None,
    }
}

// ─────────────────────────────── El bloque nuevo ───────────────────────────────

/// El filtro con el que nace un bloque nuevo: si `destino` tiene una
/// relacion hacia la coleccion de la fila que lo contiene, `Relacion
/// CONTIENE EstaFila`; si no, sin filtro.
pub fn filtro_sugerido(destino: &Base, contenedor: Option<&IdBase>) -> Option<Filtro> {
    let buscada = contenedor?;
    let rel = destino.vivas().into_iter().find(|p| {
        p.tipo == TipoProp::Relacion
            && matches!(&p.config, ConfigProp::Relacion { destino: d, .. } if d == buscada)
    })?;
    Some(Filtro::Grupo {
        todas: true,
        hijos: vec![Filtro::Condicion {
            ruta: RutaProp {
                prop: rel.id.clone(),
                atraves: None,
            },
            op: Operador::Contiene,
            valor: Some(Operando::EstaFila),
        }],
    })
}

/// El bloque nuevo, detras de `tras`, con la primera vista de `destino` y el
/// filtro sugerido.
pub fn bloque_nuevo(
    cuerpo_: &[Bloque],
    tras: Option<&IdBloque>,
    destino: &Base,
    contenedor: Option<&IdBase>,
    azar: &mut Azar,
) -> Bloque {
    Bloque {
        id: cuerpo::nuevo_id(azar, cuerpo_.iter().map(|b| &b.id)),
        orden: cuerpo::orden_tras(cuerpo_, tras),
        sangria: 0,
        clase: ClaseBloque::VistaEnlazada {
            base: destino.id.clone(),
            vista: destino.vistas_vivas().first().map(|v| v.id.clone()),
            propia: None,
            filtro_extra: filtro_sugerido(destino, contenedor),
            alto: 5,
        },
        resto: None,
    }
}

/// **Una coleccion vista a traves de una vista prestada** (PT8,
/// `RepositorioDeVistaPrestada` de Android): «Ver todas» de un bloque. La
/// coleccion `base` enseña solo esa vista; el resto del esquema y las filas
/// son los de verdad. Cambiar esa vista no toca la coleccion (se queda
/// aqui y lo deshace su inversa); crear o borrar otras, no se puede. Lo
/// demas (filas, valores…) va al repositorio de verdad, con su deshacer.
pub struct RepositorioDeVistaPrestada {
    real: super::RepoCompartido,
    pub base: IdBase,
    pub vista: Vista,
    cambios: Vec<CambioEnBase>,
}

impl RepositorioDeVistaPrestada {
    pub fn new(real: super::RepoCompartido, base: IdBase, vista: Vista) -> Self {
        RepositorioDeVistaPrestada {
            real,
            base,
            vista,
            cambios: Vec::new(),
        }
    }
}

impl RepositorioDeBases for RepositorioDeVistaPrestada {
    fn bases(&self) -> Vec<ResumenBase> {
        self.real.borrow().bases()
    }
    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        self.real.borrow().bases_en_la_papelera()
    }
    fn base(&self, id: &IdBase) -> Option<Base> {
        let b = self.real.borrow().base(id)?;
        Some(if *id == self.base {
            Base {
                vistas: vec![self.vista.clone()],
                ..b
            }
        } else {
            b
        })
    }
    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        self.real.borrow().filas(id)
    }
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        self.aplicar_como(op, "")
    }
    fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        if let Operacion::EditarVista { base, id, vista } = op
            && *base == self.base
        {
            let nueva = match vista {
                Some(v) if *id == self.vista.id && v.borrada.is_none() => (**v).clone(),
                _ => return Err(ErrorDeBase::de(CodigoDeError::SinPermiso)),
            };
            let antes = std::mem::replace(&mut self.vista, nueva);
            self.cambios.push(CambioEnBase {
                base: base.clone(),
                filas: Default::default(),
                esquema: true,
            });
            return Ok(Aplicado::de(Operacion::EditarVista {
                base: base.clone(),
                id: antes.id.clone(),
                vista: Some(Box::new(antes)),
            }));
        }
        let mut r = self.real.borrow_mut();
        if origen.is_empty() {
            r.aplicar(op)
        } else {
            r.aplicar_como(op, origen)
        }
    }
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        let mut v = self.real.borrow_mut().tomar_cambios();
        v.append(&mut self.cambios);
        v
    }
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        self.real.borrow_mut().crear_base(nombre, dentro_de, desde)
    }
}
