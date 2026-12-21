//! **El modelo de las vistas agrupadas de PT6b** (tablero y lista), puro:
//! porte de `ui/tablero/ModeloDeGrupos.kt`. Columnas (los grupos de
//! `vista.agrupar`) con sus carriles (los subgrupos de `vista.subagrupar`),
//! sacado solo del resultado del motor. Aqui tambien esta que cambia al
//! mover una fila de sitio ([`planear`]), que valor pone una columna
//! ([`nuevo_valor`]) y en que hueco cae el raton al arrastrar
//! ([`destino_en_lista`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::consultas::{GrupoResultado, ResultadoConsulta};
use crate::interfaz::colocar;
use crate::interfaz::tabla::grupo_de_clave;
use crate::json::{self, Json};
use crate::modelo::*;
use crate::repositorio::Azar;

/// Un sitio de una fila: columna (grupo), carril (subgrupo;
/// [`GrupoResultado::SIN_GRUPO`] si no hay) y posicion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lugar {
    pub columna: String,
    pub carril: String,
    pub indice: usize,
}

impl Lugar {
    pub fn new(columna: &str, carril: &str, indice: usize) -> Lugar {
        Lugar {
            columna: columna.into(),
            carril: carril.into(),
            indice,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Carril {
    pub clave: String,
    pub etiqueta: String,
    pub filas: Vec<IdFila>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Columna {
    pub clave: String,
    pub etiqueta: String,
    /// La opcion de la columna (seleccion o estado por valor), para el punto
    /// de color.
    pub opcion: Option<Opcion>,
    pub carriles: Vec<Carril>,
    pub plegada: bool,
    pub oculta: bool,
}

impl Columna {
    pub fn filas(&self) -> Vec<IdFila> {
        if self.carriles.len() == 1 {
            return self.carriles[0].filas.clone();
        }
        let mut vistas = BTreeSet::new();
        self.carriles
            .iter()
            .flat_map(|c| c.filas.iter())
            .filter(|f| vistas.insert((*f).clone()))
            .cloned()
            .collect()
    }
    pub fn total(&self) -> usize {
        if self.carriles.len() == 1 {
            self.carriles[0].filas.len()
        } else {
            self.filas().len()
        }
    }
    pub fn es_vacia(&self) -> bool {
        self.clave == GrupoResultado::CLAVE_VACIO
    }
    pub fn es_otros(&self) -> bool {
        self.clave == GrupoResultado::CLAVE_OTROS
    }
    pub fn carril(&self, c: &str) -> Option<&Carril> {
        self.carriles.iter().find(|x| x.clave == c)
    }
}

/// Un movimiento ya pedido que aun no ha vuelto: se pinta en su sitio nuevo
/// para que nada salte.
#[derive(Clone, Debug, PartialEq)]
pub struct Movimiento {
    pub fila: IdFila,
    pub de: Lugar,
    pub a: Lugar,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agrupado {
    /// Todas las columnas en su orden, tambien las ocultas.
    pub columnas: Vec<Columna>,
    pub prop_columna: Option<Propiedad>,
    pub por_columna: PorGrupo,
    pub prop_carril: Option<Propiedad>,
    pub por_carril: PorGrupo,
    /// Los carriles de todas las columnas (clave, etiqueta), en orden.
    pub carriles: Vec<(String, String)>,
    pub carriles_plegados: BTreeSet<String>,
    /// Sin criterios de orden en la vista: se puede colocar a mano.
    pub a_mano: bool,
    /// Mover de columna cambia la propiedad.
    pub columnas_movibles: bool,
    pub carriles_movibles: bool,
}

/// La agrupacion que de verdad usa el motor (PT3, D9): la de la vista o, en
/// un tablero sin ella, `columnas_por`.
pub fn agrupacion_de(v: &Vista) -> Option<Agrupacion> {
    v.agrupar.clone().or_else(|| match &v.opciones {
        OpcionesVista::Tablero { columnas_por, .. } => Some(Agrupacion::de(columnas_por.clone())),
        _ => None,
    })
}

/// Los carriles: la subagrupacion de la vista o, en un tablero sin
/// agrupacion propia, `carriles`.
pub fn subagrupacion_de(v: &Vista) -> Option<Agrupacion> {
    if v.agrupar.is_some() {
        return v.subagrupar.clone();
    }
    match &v.opciones {
        OpcionesVista::Tablero {
            carriles: Some(c), ..
        } => Some(Agrupacion::de(c.clone())),
        _ => v.subagrupar.clone(),
    }
}

/// Escribe en la vista la agrupacion (y los carriles) cambiados, aunque
/// vinieran de las opciones del tablero.
pub fn con_agrupacion(v: &Vista, a: Option<Agrupacion>, s: Option<Agrupacion>) -> Vista {
    Vista {
        agrupar: a,
        subagrupar: s,
        ..v.clone()
    }
}

const MOVIBLES: [TipoProp; 6] = [
    TipoProp::Seleccion,
    TipoProp::Estado,
    TipoProp::Multi,
    TipoProp::Persona,
    TipoProp::Relacion,
    TipoProp::Casilla,
];

/// Mover de columna (o carril) cambia la propiedad: solo en los tipos que
/// se pueden poner a mano.
pub fn se_puede_mover(p: &Propiedad, por: PorGrupo) -> bool {
    if p.tipo.es_de_solo_lectura() {
        return false;
    }
    match por {
        PorGrupo::GrupoEstado => p.tipo == TipoProp::Estado,
        PorGrupo::Valor => MOVIBLES.contains(&p.tipo),
        _ => false,
    }
}

impl Agrupado {
    pub fn visibles(&self) -> Vec<&Columna> {
        self.columnas.iter().filter(|c| !c.oculta).collect()
    }
    pub fn ocultas(&self) -> Vec<&Columna> {
        self.columnas.iter().filter(|c| c.oculta).collect()
    }
    pub fn con_carriles(&self) -> bool {
        self.prop_carril.is_some()
    }
    pub fn columna(&self, c: &str) -> Option<&Columna> {
        self.columnas.iter().find(|x| x.clave == c)
    }
    pub fn lista(&self, c: &str, l: &str) -> &[IdFila] {
        self.columna(c)
            .and_then(|x| x.carril(l))
            .map_or(&[], |x| x.filas.as_slice())
    }
    pub fn etiqueta_de_carril(&self, l: &str) -> &str {
        self.carriles
            .iter()
            .find(|(k, _)| k == l)
            .map_or("", |(_, e)| e.as_str())
    }

    /// Donde esta `fila` (la primera columna en que sale).
    pub fn lugar_de(&self, fila: &IdFila, en_columna: Option<&str>) -> Option<Lugar> {
        for c in &self.columnas {
            if en_columna.is_some_and(|x| x != c.clave) {
                continue;
            }
            for l in &c.carriles {
                if let Some(i) = l.filas.iter().position(|f| f == fila) {
                    return Some(Lugar::new(&c.clave, &l.clave, i));
                }
            }
        }
        None
    }

    /// Lo saca de `resultado`. `con_columna_vacia`: el tablero siempre
    /// ofrece la columna «Sin valor» como destino aunque no tenga filas;
    /// `titulo_de` da el titulo de una fila relacionada. `pendiente` se pinta
    /// ya en su sitio nuevo.
    pub fn de(
        base: &Base,
        vista: &Vista,
        resultado: &ResultadoConsulta,
        etiqueta_vacia: &str,
        con_columna_vacia: bool,
        titulo_de: &dyn Fn(&IdFila) -> Option<String>,
        pendiente: Option<&Movimiento>,
    ) -> Agrupado {
        let a = agrupacion_de(vista);
        let viva = |r: &RutaProp| {
            if r.atraves.is_some() {
                return None;
            }
            base.propiedad(&r.prop)
                .filter(|p| p.borrada.is_none())
                .cloned()
        };
        let pc = a.as_ref().and_then(|a| viva(&a.ruta));
        let s = subagrupacion_de(vista);
        let ps = if pc.is_some() {
            s.as_ref().and_then(|s| viva(&s.ruta))
        } else {
            None
        };
        let por_c = a.as_ref().map_or(PorGrupo::Valor, |a| a.por);
        let por_s = s.as_ref().map_or(PorGrupo::Valor, |s| s.por);
        let ocultas = columnas_ocultas(vista);
        let plegadas = a.as_ref().map(|a| a.plegados.clone()).unwrap_or_default();
        let etiqueta = |g: &GrupoResultado, p: Option<&Propiedad>| -> String {
            if g.clave == GrupoResultado::CLAVE_VACIO {
                etiqueta_vacia.to_string()
            } else if p.is_some_and(|p| p.tipo == TipoProp::Relacion) {
                titulo_de(&IdFila::new(g.clave.clone())).unwrap_or_else(|| g.etiqueta.clone())
            } else {
                g.etiqueta.clone()
            }
        };
        let mut globales: Vec<(String, String)> = Vec::new();
        let mut columnas: Vec<Columna> = resultado
            .grupos
            .iter()
            .map(|g| {
                let carriles: Vec<Carril> = if ps.is_some() && !g.subgrupos.is_empty() {
                    g.subgrupos
                        .iter()
                        .map(|x| Carril {
                            clave: x.clave.clone(),
                            etiqueta: etiqueta(x, ps.as_ref()),
                            filas: x.filas.clone(),
                        })
                        .collect()
                } else {
                    vec![Carril {
                        clave: GrupoResultado::SIN_GRUPO.into(),
                        etiqueta: String::new(),
                        filas: g.filas.clone(),
                    }]
                };
                if ps.is_some() {
                    for c in &carriles {
                        if !globales.iter().any(|(k, _)| *k == c.clave) {
                            globales.push((c.clave.clone(), c.etiqueta.clone()));
                        }
                    }
                }
                let opcion = pc
                    .as_ref()
                    .filter(|p| por_c == PorGrupo::Valor && p.tipo.usa_opciones())
                    .and_then(|p| p.opciones())
                    .and_then(|o| o.opcion(&IdOpcion::new(g.clave.clone())))
                    .cloned();
                Columna {
                    clave: g.clave.clone(),
                    etiqueta: etiqueta(g, pc.as_ref()),
                    opcion,
                    carriles,
                    plegada: plegadas.contains(&g.clave),
                    oculta: ocultas.contains(&g.clave),
                }
            })
            .collect();
        let mov_c = pc.as_ref().is_some_and(|p| se_puede_mover(p, por_c));
        if con_columna_vacia
            && mov_c
            && !columnas.iter().any(Columna::es_vacia)
            && !columnas.is_empty()
        {
            let carriles = if ps.is_some() && !globales.is_empty() {
                globales
                    .iter()
                    .map(|(k, e)| Carril {
                        clave: k.clone(),
                        etiqueta: e.clone(),
                        filas: Vec::new(),
                    })
                    .collect()
            } else {
                vec![Carril {
                    clave: GrupoResultado::SIN_GRUPO.into(),
                    etiqueta: String::new(),
                    filas: Vec::new(),
                }]
            };
            let v = GrupoResultado::CLAVE_VACIO.to_string();
            columnas.push(Columna {
                plegada: plegadas.contains(&v),
                oculta: ocultas.contains(&v),
                clave: v,
                etiqueta: etiqueta_vacia.into(),
                opcion: None,
                carriles,
            });
        }
        if let Some(m) = pendiente {
            columnas = con_movimiento(columnas, m);
        }
        let a_mano = !vista.ordenes.iter().any(|c| {
            base.propiedad(&c.ruta.prop)
                .is_some_and(|p| p.borrada.is_none())
        });
        Agrupado {
            columnas,
            carriles_movibles: ps.as_ref().is_some_and(|p| se_puede_mover(p, por_s)),
            prop_columna: pc,
            por_columna: por_c,
            prop_carril: ps,
            por_carril: por_s,
            carriles: globales,
            carriles_plegados: s.map(|s| s.plegados).unwrap_or_default(),
            a_mano,
            columnas_movibles: mov_c,
        }
    }
}

/// Pinta un movimiento pedido: fuera de su sitio de antes y dentro del nuevo.
pub fn con_movimiento(columnas: Vec<Columna>, m: &Movimiento) -> Vec<Columna> {
    if !columnas
        .iter()
        .any(|c| c.clave == m.a.columna && c.carril(&m.a.carril).is_some())
    {
        return columnas;
    }
    columnas
        .into_iter()
        .map(|mut c| {
            if c.clave != m.de.columna && c.clave != m.a.columna {
                return c;
            }
            for l in &mut c.carriles {
                if c.clave == m.de.columna && l.clave == m.de.carril {
                    l.filas.retain(|f| *f != m.fila);
                }
                if c.clave == m.a.columna && l.clave == m.a.carril {
                    l.filas.retain(|f| *f != m.fila);
                    let i = m.a.indice.min(l.filas.len());
                    l.filas.insert(i, m.fila.clone());
                }
            }
            c
        })
        .collect()
}

/// Que valor queda al pasar de una columna a otra.
#[derive(Clone, Debug, PartialEq)]
pub enum Destino {
    /// Nada = vaciar.
    Poner(Option<Valor>),
    Imposible,
}

/// **El valor de la propiedad `p` al pasar de la columna `de` a la `a`**.
/// Con varios valores (multi, persona o relacion varias) se sustituye la de
/// origen por la de destino (§9.2). `etiqueta` es el nombre de la columna
/// destino (el de la persona).
pub fn nuevo_valor(
    p: &Propiedad,
    por: PorGrupo,
    actual: Option<&Valor>,
    de: &str,
    a: &str,
    etiqueta: &str,
) -> Destino {
    if a == GrupoResultado::CLAVE_OTROS || a == GrupoResultado::SIN_GRUPO || !se_puede_mover(p, por)
    {
        return Destino::Imposible;
    }
    let vacia = a == GrupoResultado::CLAVE_VACIO;
    if por == PorGrupo::GrupoEstado {
        if vacia {
            return Destino::Poner(None);
        }
        let Some(g) = grupo_de_clave(a) else {
            return Destino::Imposible;
        };
        let vivas = p.opciones().map(|o| o.vivas()).unwrap_or_default();
        let ya = match actual {
            Some(Valor::Opcion(id)) => vivas.iter().find(|o| o.id == *id),
            _ => None,
        };
        if ya.is_some_and(|o| o.grupo == Some(g)) {
            return Destino::Poner(actual.cloned());
        }
        return vivas
            .iter()
            .find(|o| o.grupo == Some(g))
            .map_or(Destino::Imposible, |o| {
                Destino::Poner(Some(Valor::Opcion(o.id.clone())))
            });
    }
    match p.tipo {
        TipoProp::Seleccion | TipoProp::Estado => Destino::Poner(if vacia {
            None
        } else {
            Some(Valor::Opcion(IdOpcion::new(a)))
        }),
        TipoProp::Multi => {
            let mut ids: BTreeSet<IdOpcion> = match actual {
                Some(Valor::Opciones(s)) => s.clone(),
                _ => BTreeSet::new(),
            };
            ids.remove(&IdOpcion::new(de));
            if !vacia {
                ids.insert(IdOpcion::new(a));
            }
            Destino::Poner((!ids.is_empty()).then_some(Valor::Opciones(ids)))
        }
        TipoProp::Persona => {
            let varias = matches!(p.config, ConfigProp::Persona { varias: true });
            let mut l: Vec<RefPersona> = match (varias, actual) {
                (true, Some(Valor::Personas(v))) => {
                    v.iter().filter(|x| x.id != de).cloned().collect()
                }
                _ => Vec::new(),
            };
            if !vacia && !l.iter().any(|x| x.id == a) {
                l.push(RefPersona::nueva(a, etiqueta));
            }
            l.sort_by(|x, y| crate::json::comparar_utf16(&x.id, &y.id));
            Destino::Poner((!l.is_empty()).then_some(Valor::Personas(l)))
        }
        TipoProp::Relacion => {
            let varias = matches!(p.config, ConfigProp::Relacion { varias: true, .. });
            let mut l: BTreeSet<IdFila> = match (varias, actual) {
                (true, Some(Valor::Relacion(s))) => s.clone(),
                _ => BTreeSet::new(),
            };
            l.remove(&IdFila::new(de));
            if !vacia {
                l.insert(IdFila::new(a));
            }
            Destino::Poner((!l.is_empty()).then_some(Valor::Relacion(l)))
        }
        TipoProp::Casilla => Destino::Poner((a == "si").then_some(Valor::Casilla(true))),
        _ => Destino::Imposible,
    }
}

/// Lo que hay que escribir para un movimiento: valores (nada = vaciar) y
/// registros `vm`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PlanDeMovimiento {
    pub valores: BTreeMap<IdProp, Option<Valor>>,
    pub ordenes: Vec<(IdFila, Orden)>,
}

/// **Que cambia al llevar `fila` de `de` a `a`**: la propiedad de las
/// columnas si cambia de columna, la de los carriles si cambia de carril, y
/// el orden manual si la vista no tiene criterios de orden. Nada si no
/// cambia nada o no se puede.
pub fn planear(
    m: &Agrupado,
    vista: &Vista,
    fila: &Fila,
    de: &Lugar,
    a: &Lugar,
    azar: &mut Azar,
) -> Option<PlanDeMovimiento> {
    if de == a {
        return None;
    }
    let mut valores: BTreeMap<IdProp, Option<Valor>> = BTreeMap::new();
    let mut cambiar =
        |p: Option<&Propiedad>, por: PorGrupo, desde: &str, hasta: &str, etiqueta: &str| -> bool {
            if desde == hasta {
                return true;
            }
            let Some(p) = p else {
                return false;
            };
            let actual = match valores.get(&p.id) {
                Some(v) => v.clone(),
                None => fila.valores.get(&p.id).cloned(),
            };
            match nuevo_valor(p, por, actual.as_ref(), desde, hasta, etiqueta) {
                Destino::Imposible => false,
                Destino::Poner(v) => {
                    if v.as_ref() != fila.valores.get(&p.id) {
                        valores.insert(p.id.clone(), v);
                    } else {
                        valores.remove(&p.id);
                    }
                    true
                }
            }
        };
    let et_col = m
        .columna(&a.columna)
        .map(|c| c.etiqueta.clone())
        .unwrap_or_default();
    if !cambiar(
        m.prop_columna.as_ref(),
        m.por_columna,
        &de.columna,
        &a.columna,
        &et_col,
    ) {
        return None;
    }
    if m.con_carriles()
        && !cambiar(
            m.prop_carril.as_ref(),
            m.por_carril,
            &de.carril,
            &a.carril,
            m.etiqueta_de_carril(&a.carril),
        )
    {
        return None;
    }
    let ordenes = if m.a_mano {
        colocar::colocar(
            m.lista(&a.columna, &a.carril),
            &vista.manual,
            &fila.id,
            a.indice,
            azar,
        )
    } else {
        Vec::new()
    };
    if valores.is_empty() && ordenes.is_empty() {
        return None;
    }
    Some(PlanDeMovimiento { valores, ordenes })
}

/// Los valores de una fila nueva creada en una columna (y carril).
pub fn valores_de_sitio(m: &Agrupado, columna: &str, carril: &str) -> BTreeMap<IdProp, Valor> {
    let mut r = BTreeMap::new();
    if let Some(p) = &m.prop_columna {
        let et = m
            .columna(columna)
            .map(|c| c.etiqueta.as_str())
            .unwrap_or("");
        if let Destino::Poner(Some(v)) = nuevo_valor(
            p,
            m.por_columna,
            None,
            GrupoResultado::CLAVE_VACIO,
            columna,
            et,
        ) {
            r.insert(p.id.clone(), v);
        }
    }
    if m.con_carriles()
        && let Some(p) = &m.prop_carril
        && let Destino::Poner(Some(v)) = nuevo_valor(
            p,
            m.por_carril,
            None,
            GrupoResultado::CLAVE_VACIO,
            carril,
            m.etiqueta_de_carril(carril),
        )
    {
        r.insert(p.id.clone(), v);
    }
    r
}

// ─────────────────────────────── Columnas ocultas ───────────────────────────────

/// La clave propia del `resto` de la vista con las columnas ocultas del
/// tablero (el contrato de `Vista` no tiene campo; ver `notas-pt6b.md`).
pub const CLAVE_OCULTAS: &str = "ocultas";

pub fn columnas_ocultas(v: &Vista) -> BTreeSet<String> {
    match v.resto.as_ref().and_then(|r| r.get(CLAVE_OCULTAS)) {
        Some(Json::Lista(l)) => l
            .iter()
            .filter_map(|x| match x {
                Json::Texto(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => BTreeSet::new(),
    }
}

/// La vista con esas columnas ocultas.
pub fn con_ocultas(v: &Vista, claves: &BTreeSet<String>) -> Vista {
    // Las claves de marca (empiezan por U+0000) las vuelve a poner
    // `resto_hecho`.
    let mut r: json::Objeto = v
        .resto
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _)| !k.starts_with('\u{0}'))
        .collect();
    if claves.is_empty() {
        r.remove(CLAVE_OCULTAS);
    } else {
        let mut l: Vec<&String> = claves.iter().collect();
        l.sort_by(|a, b| json::comparar_utf16(a, b));
        r.insert(
            CLAVE_OCULTAS.into(),
            Json::Lista(l.into_iter().map(|s| Json::Texto(s.clone())).collect()),
        );
    }
    Vista {
        resto: json::resto_hecho(r),
        ..v.clone()
    }
}

// ─────────────────────────────── Arrastrar: el hueco bajo el raton ───────────────────────────────

/// Lo que hay pintado en una lista de una columna, para saber solo con la
/// geometria donde caeria una fila al soltarla.
#[derive(Clone, Debug, PartialEq)]
pub enum Pieza {
    /// La cabecera de una columna (en la lista: un grupo entero).
    Grupo(String),
    /// La cabecera de un carril.
    Cabecera(String, String),
    /// Una tarjeta (columna, carril, fila).
    Tarjeta(String, String, IdFila),
    /// «+ Nueva fila» al pie de un carril.
    Nueva(String, String),
}

/// Un elemento visible: que es y donde empieza y cuanto mide (px).
#[derive(Clone, Debug, PartialEq)]
pub struct ElementoVisible {
    pub pieza: Pieza,
    pub inicio: f32,
    pub alto: f32,
}

/// **El hueco bajo el raton** en una lista (`y` desde el borde de arriba de
/// la lista). Encima de la mitad de una tarjeta, delante de ella; debajo,
/// detras. Sobre la propia fila que se arrastra, su sitio de siempre.
/// `columna_por_defecto` es la de la lista; nada si no hay nada visible.
pub fn destino_en_lista(
    visibles: &[ElementoVisible],
    y: f32,
    fila: &IdFila,
    m: &Agrupado,
    columna_por_defecto: Option<&str>,
) -> Option<Lugar> {
    let mut ultimo: Option<Lugar> = None;
    for e in visibles {
        let abajo = e.inicio + e.alto;
        match &e.pieza {
            Pieza::Grupo(c) => {
                let primero = m
                    .columna(c)
                    .and_then(|x| x.carriles.first())
                    .map_or(GrupoResultado::SIN_GRUPO, |l| l.clave.as_str());
                let l = Lugar::new(c, primero, 0);
                if y < abajo {
                    return Some(l);
                }
                ultimo = Some(l);
            }
            Pieza::Cabecera(c, carril) => {
                let l = Lugar::new(c, carril, 0);
                if y < abajo {
                    return Some(l);
                }
                ultimo = Some(l);
            }
            Pieza::Tarjeta(c, carril, f) => {
                let lista = m.lista(c, carril);
                if f == fila {
                    let i = lista.iter().position(|x| x == fila).unwrap_or(0);
                    let l = Lugar::new(c, carril, i);
                    if y < abajo {
                        return Some(l);
                    }
                    ultimo = Some(l);
                    continue;
                }
                let i = lista
                    .iter()
                    .filter(|x| *x != fila)
                    .position(|x| x == f)
                    .unwrap_or(0);
                if y < e.inicio + e.alto / 2.0 {
                    return Some(Lugar::new(c, carril, i));
                }
                let l = Lugar::new(c, carril, i + 1);
                if y < abajo {
                    return Some(l);
                }
                ultimo = Some(l);
            }
            Pieza::Nueva(c, carril) => {
                let n = m.lista(c, carril).iter().filter(|x| *x != fila).count();
                let l = Lugar::new(c, carril, n);
                if y < abajo {
                    return Some(l);
                }
                ultimo = Some(l);
            }
        }
    }
    if ultimo.is_some() {
        return ultimo;
    }
    let c = m.columna(columna_por_defecto?)?;
    Some(Lugar::new(
        &c.clave,
        c.carriles
            .first()
            .map_or(GrupoResultado::SIN_GRUPO, |l| l.clave.as_str()),
        0,
    ))
}
