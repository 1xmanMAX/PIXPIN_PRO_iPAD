//! **El modelo de la tabla** (PT6a, §9.1 y §11.4), puro: porte de
//! `ui/tabla/ModeloDeTabla.kt`. Que columnas hay y donde empieza cada una,
//! cuales se ven con un desplazamiento dado (la ventana de columnas), la
//! lista plana de cabeceras de grupo, filas y «+ Nueva» que pinta la tabla,
//! y como se mueve la celda activa con el teclado. Las medidas van en px a
//! escala 100 (los dp de Android); quien pinta las multiplica por su escala.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::consultas::{GrupoResultado, ResultadoConsulta};
use crate::modelo::*;

/// Una columna: su propiedad, su ancho y su posicion dentro de su zona (la
/// fija o la que se desplaza). `indice` cuenta todas seguidas (fijas
/// primero): es la columna del teclado.
#[derive(Clone, Debug, PartialEq)]
pub struct Columna {
    pub prop: Propiedad,
    pub ancho: i32,
    pub x: i32,
    pub fija: bool,
    pub indice: usize,
}

impl Columna {
    pub fn fin(&self) -> i32 {
        self.x + self.ancho
    }
}

/// Las columnas de la vista: las fijas (a la izquierda, no se desplazan de
/// lado) y las moviles.
#[derive(Clone, Debug, PartialEq)]
pub struct Columnas {
    pub fijas: Vec<Columna>,
    pub moviles: Vec<Columna>,
}

impl Columnas {
    pub fn todas(&self) -> impl Iterator<Item = &Columna> {
        self.fijas.iter().chain(self.moviles.iter())
    }
    pub fn cuantas(&self) -> usize {
        self.fijas.len() + self.moviles.len()
    }
    pub fn ancho_fijas(&self) -> i32 {
        self.fijas.last().map_or(0, Columna::fin)
    }
    pub fn ancho_moviles(&self) -> i32 {
        self.moviles.last().map_or(0, Columna::fin)
    }
    pub fn por_indice(&self, i: usize) -> Option<&Columna> {
        self.todas().nth(i)
    }

    /// Lo maximo que se puede desplazar de lado para `visible` px de zona
    /// movil (mas la columna «+» de `extra` px).
    pub fn desplazamiento_maximo(&self, visible: f32, extra: i32) -> f32 {
        ((self.ancho_moviles() + extra) as f32 - visible).max(0.0)
    }

    /// **La ventana de columnas** (§11.4): las moviles que se ven con
    /// `desplazamiento` px en una zona de `visible` px, mas `margen` a cada
    /// lado. Nada si no hay moviles. Solo cambia al cruzar el borde de una
    /// columna.
    pub fn ventana(
        &self,
        desplazamiento: f32,
        visible: f32,
        margen: usize,
    ) -> Option<RangeInclusive<usize>> {
        if self.moviles.is_empty() {
            return None;
        }
        let ultima = self.moviles.len() - 1;
        let desde = desplazamiento.max(0.0);
        let hasta = desde + visible.max(0.0);
        let a = self
            .moviles
            .iter()
            .position(|c| c.fin() as f32 > desde)
            .unwrap_or(ultima);
        let b = self
            .moviles
            .iter()
            .rposition(|c| (c.x as f32) < hasta)
            .unwrap_or(a);
        let a = a.saturating_sub(margen);
        let b = (b + margen).min(ultima);
        Some(a..=a.max(b))
    }

    /// El desplazamiento que deja entera a la vista la movil `i` (o el mismo
    /// si ya se ve).
    pub fn desplazamiento_para_ver(&self, i: usize, actual: f32, visible: f32) -> f32 {
        let Some(c) = self.moviles.get(i) else {
            return actual;
        };
        if (c.x as f32) < actual {
            c.x as f32
        } else if c.fin() as f32 > actual + visible {
            (c.fin() as f32 - visible).max(0.0)
        } else {
            actual
        }
    }

    pub fn columna_de(&self, prop: &IdProp) -> Option<&Columna> {
        self.todas().find(|c| &c.prop.id == prop)
    }
}

pub const ANCHO_MIN: i32 = 48;
pub const ANCHO_MAX: i32 = 480;
pub const ESTRECHA: i32 = 96;
pub const NORMAL: i32 = 140;
pub const ANCHA: i32 = 220;
/// La columna «+» del final (anadir una propiedad).
pub const ANCHO_MAS: i32 = 56;
/// Las fijas no ocupan mas de esta parte de la pantalla.
pub const PARTE_FIJA_MAX: f32 = 0.6;
pub const FIJAS_MAX: i32 = 3;
/// La casilla de la seleccion, delante de las fijas.
pub const ANCHO_CASILLA: i32 = 48;

pub fn ancho_por_defecto(tipo: TipoProp) -> i32 {
    match tipo {
        TipoProp::Titulo => 180,
        TipoProp::Texto
        | TipoProp::Relacion
        | TipoProp::Multi
        | TipoProp::Url
        | TipoProp::Correo
        | TipoProp::Formula => 160,
        TipoProp::Numero | TipoProp::Id | TipoProp::Casilla => ESTRECHA,
        _ => NORMAL,
    }
}

pub fn ancho(c: &ColumnaVisible, p: &Propiedad) -> i32 {
    c.ancho
        .unwrap_or_else(|| ancho_por_defecto(p.tipo))
        .clamp(ANCHO_MIN, ANCHO_MAX)
}

fn fijas_de(vista: &Vista) -> i32 {
    match &vista.opciones {
        OpcionesVista::Tabla { fijas, .. } => *fijas,
        _ => 1,
    }
}

/// Las columnas de `vista` sobre `base`: las visibles vivas en su orden, con
/// el titulo siempre delante si la vista no lo lleva. Las primeras `fijas`
/// (0–3) son fijas mientras quepan en [`PARTE_FIJA_MAX`] de `ancho_pantalla`.
pub fn columnas(base: &Base, vista: &Vista, ancho_pantalla: i32, con_casilla: bool) -> Columnas {
    let mut vivas: Vec<(ColumnaVisible, &Propiedad)> = Vec::new();
    for c in &vista.visibles {
        if let Some(p) = base.propiedad(&c.prop).filter(|p| p.borrada.is_none())
            && !vivas.iter().any(|(_, q)| q.id == p.id)
        {
            vivas.push((c.clone(), p));
        }
    }
    if let Some(t) = base.titulo()
        && !vivas.iter().any(|(_, p)| p.id == t.id)
    {
        vivas.insert(0, (ColumnaVisible::de(t.id.clone()), t));
    }
    let anchos: Vec<i32> = vivas.iter().map(|(c, p)| ancho(c, p)).collect();
    let mut fijas = (fijas_de(vista).clamp(0, FIJAS_MAX) as usize).min(vivas.len());
    let tope = ancho_pantalla as f32 * PARTE_FIJA_MAX
        - if con_casilla {
            ANCHO_CASILLA as f32
        } else {
            0.0
        };
    while fijas > 0 && anchos[..fijas].iter().sum::<i32>() as f32 > tope {
        fijas -= 1;
    }
    let mut a = Vec::new();
    let mut m = Vec::new();
    let mut x = 0;
    for (i, (_, p)) in vivas.iter().enumerate() {
        if i == fijas {
            x = 0;
        }
        let col = Columna {
            prop: (*p).clone(),
            ancho: anchos[i],
            x,
            fija: i < fijas,
            indice: i,
        };
        if i < fijas {
            a.push(col);
        } else {
            m.push(col);
        }
        x += anchos[i];
    }
    Columnas {
        fijas: a,
        moviles: m,
    }
}

fn con_visibles(
    vista: &Vista,
    base: &Base,
    cambio: impl FnOnce(Vec<ColumnaVisible>) -> Vec<ColumnaVisible>,
) -> Vista {
    let mut l = vista.visibles.clone();
    if let Some(t) = base.titulo()
        && !l.iter().any(|c| c.prop == t.id)
    {
        l.insert(0, ColumnaVisible::de(t.id.clone()));
    }
    Vista {
        visibles: cambio(l),
        ..vista.clone()
    }
}

/// La vista con el ancho de `prop` cambiado (se guarda al soltar, §9.1).
pub fn con_ancho(vista: &Vista, base: &Base, prop: &IdProp, ancho: i32) -> Vista {
    con_visibles(vista, base, |l| {
        l.into_iter()
            .map(|mut c| {
                if &c.prop == prop {
                    c.ancho = Some(ancho.clamp(ANCHO_MIN, ANCHO_MAX));
                }
                c
            })
            .collect()
    })
}

/// La vista con `prop` movida `delta` puestos entre las visibles.
pub fn con_movida(vista: &Vista, base: &Base, prop: &IdProp, delta: i32) -> Vista {
    con_visibles(vista, base, |mut l| {
        if let Some(i) = l.iter().position(|c| &c.prop == prop) {
            let j = (i as i32 + delta).clamp(0, l.len() as i32 - 1) as usize;
            let c = l.remove(i);
            l.insert(j, c);
        }
        l
    })
}

/// La vista sin `prop` entre las visibles (el titulo no se oculta).
pub fn con_oculta(vista: &Vista, base: &Base, prop: &IdProp) -> Vista {
    if base
        .propiedad(prop)
        .is_some_and(|p| p.tipo == TipoProp::Titulo)
    {
        return vista.clone();
    }
    con_visibles(vista, base, |l| {
        l.into_iter().filter(|c| &c.prop != prop).collect()
    })
}

/// La vista con las primeras `n` columnas fijas.
pub fn con_fijas(vista: &Vista, n: i32) -> Vista {
    let opciones = match &vista.opciones {
        OpcionesVista::Tabla {
            ajustar_texto,
            altura_fila,
            ..
        } => OpcionesVista::Tabla {
            fijas: n.clamp(0, FIJAS_MAX),
            ajustar_texto: *ajustar_texto,
            altura_fila: *altura_fila,
        },
        _ => match OpcionesVista::tabla() {
            OpcionesVista::Tabla {
                ajustar_texto,
                altura_fila,
                ..
            } => OpcionesVista::Tabla {
                fijas: n.clamp(0, FIJAS_MAX),
                ajustar_texto,
                altura_fila,
            },
            o => o,
        },
    };
    Vista {
        opciones,
        ..vista.clone()
    }
}

/// «Codigo y titulo» (maqueta 01): un titulo que empieza por un codigo
/// («E-101 Cimentacion») se pinta con el codigo arriba, en el color de
/// acento, y el resto debajo. Sin codigo, todo es titulo. Es la expresion
/// `^([\p{Lu}]{1,4}-?\d{1,5}[\p{L}]?)\s+(\S.*)$` de Android, a mano.
pub fn partir_codigo(titulo: &str) -> (Option<String>, String) {
    let t = titulo.trim();
    let c: Vec<char> = t.chars().collect();
    let sin = (None, titulo.to_string());
    let mut i = 0;
    while i < c.len() && i < 4 && c[i].is_uppercase() {
        i += 1;
    }
    if i == 0 {
        return sin;
    }
    // Las mayusculas pueden ser 1–4; si hay mas, no es un codigo.
    if i < c.len() && c[i].is_uppercase() {
        return sin;
    }
    if i < c.len() && c[i] == '-' {
        i += 1;
    }
    let d0 = i;
    while i < c.len() && i - d0 < 5 && c[i].is_ascii_digit() {
        i += 1;
    }
    if i == d0 || (i < c.len() && c[i].is_ascii_digit()) {
        return sin;
    }
    if i < c.len() && c[i].is_alphabetic() {
        i += 1;
    }
    let fin_codigo = i;
    let e0 = i;
    while i < c.len() && c[i].is_whitespace() {
        i += 1;
    }
    if i == e0 || i >= c.len() {
        return sin;
    }
    (
        Some(c[..fin_codigo].iter().collect()),
        c[i..].iter().collect(),
    )
}

// ─────────────────────────────── La lista plana ───────────────────────────────

/// Lo que pinta cada elemento de la tabla. `clave` es unica (una fila de
/// varios grupos sale una vez en cada uno).
#[derive(Clone, Debug, PartialEq)]
pub enum ElementoDeTabla {
    /// La cabecera de un grupo (`nivel` 0) o de un subgrupo (1). `ruta`:
    /// claves de los grupos que la contienen.
    Cabecera {
        grupo: GrupoResultado,
        nivel: usize,
        plegado: bool,
        ruta: Vec<String>,
        clave: String,
    },
    /// Una fila; `n` es su numero entre las filas que se ven.
    DeFila { id: IdFila, n: usize, clave: String },
    /// «+ Nueva» al final de un grupo o de la tabla.
    Anadir {
        valores: BTreeMap<IdProp, Valor>,
        clave: String,
    },
}

impl ElementoDeTabla {
    pub const TIPO_CABECERA: u8 = 0;
    pub const TIPO_FILA: u8 = 1;
    pub const TIPO_ANADIR: u8 = 2;

    pub fn clave(&self) -> &str {
        match self {
            ElementoDeTabla::Cabecera { clave, .. }
            | ElementoDeTabla::DeFila { clave, .. }
            | ElementoDeTabla::Anadir { clave, .. } => clave,
        }
    }
    pub fn tipo(&self) -> u8 {
        match self {
            ElementoDeTabla::Cabecera { .. } => Self::TIPO_CABECERA,
            ElementoDeTabla::DeFila { .. } => Self::TIPO_FILA,
            ElementoDeTabla::Anadir { .. } => Self::TIPO_ANADIR,
        }
    }
    pub fn es_fila(&self) -> bool {
        matches!(self, ElementoDeTabla::DeFila { .. })
    }
}

/// Aplana `r` para la tabla: cabecera de cada grupo y subgrupo (salvo el
/// unico de una vista sin agrupar), sus filas si no esta plegado y, si
/// `puede_crear`, un «+ Nueva» al final de cada grupo hoja (o de la tabla)
/// con los valores que fija ese grupo.
pub fn aplanar(
    r: &ResultadoConsulta,
    base: &Base,
    vista: &Vista,
    puede_crear: bool,
) -> Vec<ElementoDeTabla> {
    struct Ctx<'a> {
        base: &'a Base,
        vista: &'a Vista,
        puede_crear: bool,
        n: usize,
        l: Vec<ElementoDeTabla>,
    }
    fn rec(
        cx: &mut Ctx,
        g: &GrupoResultado,
        nivel: usize,
        ruta: &[String],
        valores: &BTreeMap<IdProp, Valor>,
    ) {
        let sin_grupo = g.clave == GrupoResultado::SIN_GRUPO;
        let prefijo = if ruta.is_empty() {
            String::new()
        } else {
            format!("{}/", ruta.join("/"))
        };
        let agr = if nivel == 0 {
            cx.vista.agrupar.as_ref()
        } else {
            cx.vista.subagrupar.as_ref()
        };
        let plegado = !sin_grupo && agr.is_some_and(|a| a.plegados.contains(&g.clave));
        if !sin_grupo {
            cx.l.push(ElementoDeTabla::Cabecera {
                grupo: g.clone(),
                nivel,
                plegado,
                ruta: ruta.to_vec(),
                clave: format!("g:{prefijo}{}", g.clave),
            });
        }
        if plegado {
            return;
        }
        let mut aqui = valores.clone();
        if !sin_grupo && let Some(a) = agr {
            aqui.extend(valores_de_grupo(
                cx.base,
                &a.ruta.prop,
                a.por,
                &g.clave,
                &g.etiqueta,
            ));
        }
        if !g.subgrupos.is_empty() {
            let mut r2 = ruta.to_vec();
            r2.push(g.clave.clone());
            for s in &g.subgrupos {
                rec(cx, s, nivel + 1, &r2, &aqui);
            }
            return;
        }
        for f in &g.filas {
            let clave = if sin_grupo && ruta.is_empty() {
                f.as_str().to_string()
            } else {
                format!("f:{prefijo}{}:{}", g.clave, f.as_str())
            };
            cx.l.push(ElementoDeTabla::DeFila {
                id: f.clone(),
                n: cx.n,
                clave,
            });
            cx.n += 1;
        }
        if cx.puede_crear && g.clave != GrupoResultado::CLAVE_OTROS {
            cx.l.push(ElementoDeTabla::Anadir {
                valores: aqui,
                clave: format!("+:{prefijo}{}", g.clave),
            });
        }
    }
    let mut cx = Ctx {
        base,
        vista,
        puede_crear,
        n: 0,
        l: Vec::new(),
    };
    for g in &r.grupos {
        rec(&mut cx, g, 0, &[], &BTreeMap::new());
    }
    if puede_crear && r.grupos.is_empty() {
        cx.l.push(ElementoDeTabla::Anadir {
            valores: BTreeMap::new(),
            clave: "+:".into(),
        });
    }
    cx.l
}

/// El grupo de estado de una clave del motor (`POR_HACER`, `EN_CURSO`, `HECHO`).
pub fn grupo_de_clave(clave: &str) -> Option<GrupoEstado> {
    match clave {
        "POR_HACER" => Some(GrupoEstado::PorHacer),
        "EN_CURSO" => Some(GrupoEstado::EnCurso),
        "HECHO" => Some(GrupoEstado::Hecho),
        _ => None,
    }
}

/// Lo que una fila nueva tiene que llevar para caer en el grupo `clave`
/// (vacio si el grupo no se puede fijar).
pub fn valores_de_grupo(
    base: &Base,
    prop: &IdProp,
    por: PorGrupo,
    clave: &str,
    etiqueta: &str,
) -> BTreeMap<IdProp, Valor> {
    let mut r = BTreeMap::new();
    if clave == GrupoResultado::CLAVE_VACIO || clave == GrupoResultado::CLAVE_OTROS {
        return r;
    }
    let Some(p) = base.propiedad(prop) else {
        return r;
    };
    if p.tipo.es_de_solo_lectura() {
        return r;
    }
    let v = match por {
        PorGrupo::GrupoEstado => grupo_de_clave(clave).and_then(|g| {
            p.opciones()
                .and_then(|o| o.vivas().into_iter().find(|x| x.grupo == Some(g)))
                .map(|o| Valor::Opcion(o.id.clone()))
        }),
        PorGrupo::Valor => match p.tipo {
            TipoProp::Seleccion | TipoProp::Estado => Some(Valor::Opcion(IdOpcion::new(clave))),
            TipoProp::Multi => Some(Valor::Opciones([IdOpcion::new(clave)].into())),
            TipoProp::Casilla => (clave == "si").then_some(Valor::Casilla(true)),
            TipoProp::Persona => Some(Valor::Personas(vec![RefPersona::nueva(clave, etiqueta)])),
            TipoProp::Relacion => Some(Valor::Relacion([IdFila::new(clave)].into())),
            _ => None,
        },
        _ => None,
    };
    if let Some(v) = v {
        r.insert(prop.clone(), v);
    }
    r
}

// ─────────────────────────────── El teclado (§9.1) ───────────────────────────────

/// La celda activa: el elemento de la lista (una fila) y la columna (indice
/// en [`Columnas::todas`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Celda {
    pub elemento: usize,
    pub columna: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tecla {
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
    Tab,
    TabAtras,
    Inicio,
    Fin,
}

/// La primera celda (la primera fila, primera columna).
pub fn primera(elementos: &[ElementoDeTabla]) -> Option<Celda> {
    elementos
        .iter()
        .position(ElementoDeTabla::es_fila)
        .map(|i| Celda {
            elemento: i,
            columna: 0,
        })
}

/// **Moverse con el teclado**: las flechas se paran en los bordes, Tab pasa
/// a la siguiente celda (y al final de la fila, a la primera de la
/// siguiente), Mayus+Tab al reves; las cabeceras y los «+ Nueva» se saltan.
/// Sin celda activa, cualquier tecla pone la primera.
pub fn mover(
    actual: Option<Celda>,
    tecla: Tecla,
    elementos: &[ElementoDeTabla],
    columnas: usize,
) -> Option<Celda> {
    if columnas == 0 {
        return None;
    }
    let Some(a) = actual
        .filter(|c| {
            elementos
                .get(c.elemento)
                .is_some_and(ElementoDeTabla::es_fila)
        })
        .map(|c| Celda {
            columna: c.columna.min(columnas - 1),
            ..c
        })
    else {
        return primera(elementos);
    };
    let fila = |desde: usize, paso: i32| -> Option<usize> {
        let mut i = desde as i64 + paso as i64;
        while i >= 0 && (i as usize) < elementos.len() {
            if elementos[i as usize].es_fila() {
                return Some(i as usize);
            }
            i += paso as i64;
        }
        None
    };
    let en = |elemento: usize, columna: usize| Celda { elemento, columna };
    Some(match tecla {
        Tecla::Arriba => fila(a.elemento, -1).map_or(a, |i| en(i, a.columna)),
        Tecla::Abajo => fila(a.elemento, 1).map_or(a, |i| en(i, a.columna)),
        Tecla::Izquierda => en(a.elemento, a.columna.saturating_sub(1)),
        Tecla::Derecha => en(a.elemento, (a.columna + 1).min(columnas - 1)),
        Tecla::Inicio => en(a.elemento, 0),
        Tecla::Fin => en(a.elemento, columnas - 1),
        Tecla::Tab => {
            if a.columna < columnas - 1 {
                en(a.elemento, a.columna + 1)
            } else {
                fila(a.elemento, 1).map_or(a, |i| en(i, 0))
            }
        }
        Tecla::TabAtras => {
            if a.columna > 0 {
                en(a.elemento, a.columna - 1)
            } else {
                fila(a.elemento, -1).map_or(a, |i| en(i, columnas - 1))
            }
        }
    })
}
