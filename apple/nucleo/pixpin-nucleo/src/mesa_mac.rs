//! **Mesa** del Mac (Windows e2cdd250 y 657a2164, Android PT5 «Colecciones:
//! armazon de interfaz»): las colecciones de `pindesk_bases` en una
//! pantalla propia. Como en Windows (PT2, 9fad91bf), **los datos se guardan
//! de verdad**: [`Nucleo::mesa`] usa el repositorio de colecciones del
//! almacen (`pindesk_almacen::colecciones`), cada coleccion en su chat de
//! coleccion. [`MesaMac::nueva`] sigue en memoria con la coleccion de muestra
//! «Registro de planos» (pruebas, o sin identidad de este equipo), y entonces
//! la Mesa avisa de que lo hecho se pierde al cerrar.
//!
//! Aqui va la logica (la lista de colecciones y sus filas ya en texto, la
//! busqueda sin tildes); SwiftUI solo pinta (K/Mesa/Mesa.swift).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::conversion::{self, ContextoDeConversion};
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::interfaz::arbol_de_filtro::{self, ClaseDeOperando};
use pindesk_bases::interfaz::{EstadoDeBase, RepoCompartido, vistas};
use pindesk_bases::modelo::{
    Agrupacion, ColumnaVisible, CriterioOrden, Filtro, FuncionCalculo, IdBase, IdFila, IdOpcion, IdProp, IdVista, Operador, Operando, RutaProp, TipoProp, TipoVista, Valor,
    Vista,
};
use pindesk_bases::repositorio::RepositorioDeBasesFalso;
use pindesk_bases::servicios::{CambioEsquema, Operacion};

use crate::Nucleo;

/// Una coleccion en la lista del inicio.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ColeccionMac {
    pub id: String,
    pub nombre: String,
    pub icono: Option<String>,
    pub filas: u32,
    /// Una coleccion del sistema (chats, mensajes, tareas...; Windows PT9),
    /// no una propia.
    pub sistema: bool,
    /// La descripcion (Mesa v3, Windows 9e4bba38).
    pub descripcion: Option<String>,
    /// ms en que se tiro a la papelera de bases; nada si esta viva.
    pub en_papelera: Option<i64>,
}

fn coleccion_mac(b: pindesk_bases::servicios::ResumenBase) -> ColeccionMac {
    ColeccionMac {
        sistema: b.id.es_del_sistema(),
        id: b.id.0,
        nombre: b.nombre,
        icono: b.icono,
        filas: b.filas as u32,
        descripcion: b.descripcion.filter(|d| !d.trim().is_empty()),
        en_papelera: b.en_papelera,
    }
}

/// Una fila de la coleccion: su titulo y sus valores, en el orden de las
/// columnas ([`TablaMac::columnas`]).
/// **Una celda de relacion** (Windows 5f723fa8): con que base, si admite
/// varias y las filas de esa base que tiene puestas.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RelacionDeCeldaMac {
    pub destino: String,
    pub varias: bool,
    pub puestas: Vec<String>,
}

/// La base de una RELACION nueva o el rollup que se guarda con la propiedad
/// (Windows 5f723fa8): `destino` para una relacion; `relacion`, `propiedad`
/// (nada: las filas) y `funcion` (`contar`, `suma`...) para un rollup.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EnlaceDePropiedadMac {
    pub destino: Option<String>,
    pub relacion: Option<String>,
    pub propiedad: Option<String>,
    pub funcion: Option<String>,
    /// La fuente de una FORMULA.
    pub formula: Option<String>,
}

/// Lo que ofrece el editor para una relacion o un rollup de `prop` (nada:
/// una nueva): las bases con que relacionar, si aun se puede elegir, las
/// relaciones de esta base, las propiedades resumibles de la otra y los
/// calculos que les valen; y lo puesto.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OpcionesDeRelacionMac {
    pub bases: Vec<OpcionMac>,
    pub se_elige_la_base: bool,
    pub destino: Option<String>,
    pub relaciones: Vec<OpcionMac>,
    pub relacion: Option<String>,
    pub propiedades: Vec<OpcionMac>,
    pub propiedad: Option<String>,
    pub funciones: Vec<OpcionMac>,
    pub funcion: Option<String>,
}

fn clave_de_funcion(f: pindesk_bases::modelo::FuncionResumen) -> &'static str {
    use pindesk_bases::modelo::FuncionResumen as F;
    match f {
        F::Contar => "col-calc-contar",
        F::ContarValores => "col-calc-contar-valores",
        F::ContarVacias => "col-calc-contar-vacias",
        F::Distintos => "col-calc-distintos",
        F::Suma => "col-calc-suma",
        F::Media => "col-calc-media",
        F::Mediana => "col-calc-mediana",
        F::Min => "col-calc-min",
        F::Max => "col-calc-max",
        F::RangoFechas => "col-calc-rango",
        F::Marcadas => "col-calc-marcadas",
        F::PctMarcadas => "col-calc-pct-marcadas",
        F::PctGrupoHecho => "col-calc-pct-hecho",
        F::Mostrar => "col-rollup-mostrar",
        F::MasReciente => "col-calc-mas-tardia",
    }
}

/// Lo que paso al pulsar un boton: `que` es «nada», «no» (con `texto`, por
/// que), «preguntar» (`boton` es el titulo y `texto` la pregunta), «fallo» o
/// «hecho» (con los `enlaces` que abrir).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PulsadoMac {
    pub que: String,
    pub texto: Option<String>,
    pub boton: Option<String>,
    pub enlaces: Vec<String>,
}

fn clave_de_motivo(m: pindesk_bases::botones::Motivo) -> &'static str {
    use pindesk_bases::botones::Motivo;
    match m {
        Motivo::SinAcciones => "col-boton-m-sin-acciones",
        Motivo::PropiedadBorrada => "col-boton-m-borrada",
        Motivo::PropiedadDeOtroTipo => "col-boton-m-tipo",
        Motivo::OpcionBorrada => "col-boton-m-opcion",
        Motivo::ValorNoValido => "col-boton-m-valor",
        Motivo::BaseNoDisponible => "col-boton-m-base",
        Motivo::SinPermiso => "col-boton-m-permiso",
        Motivo::SinEnlace => "col-boton-m-enlace",
        Motivo::AccionDesconocida => "col-boton-m-desconocida",
        Motivo::EnPlantilla => "col-boton-m-plantilla",
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FilaMac {
    pub id: String,
    pub titulo: String,
    pub valores: Vec<String>,
    /// La etiqueta de su grupo si la vista agrupa («» si no).
    pub grupo: String,
    /// Por columna, si es una casilla marcada (la rejilla, Windows 169182ed).
    pub marcadas: Vec<bool>,
    /// Por columna, los nombres de sus archivos (las fichas, Windows eb5e36ec).
    pub archivos: Vec<Vec<String>>,
}

/// Una vista de la coleccion (sus pestanas).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VistaMac {
    pub id: String,
    pub nombre: String,
    /// `tabla`, `tablero`, `lista`… (el nombre en disco).
    pub tipo: String,
}

/// Una propiedad para «Ver»: si se ve en la vista, si se puede agrupar y,
/// para el filtro, sus operadores y sus opciones.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PropiedadMac {
    pub id: String,
    pub nombre: String,
    /// Su tipo (`texto`, `seleccion`…), para el editor de propiedad.
    pub tipo: String,
    pub visible: bool,
    pub agrupable: bool,
    pub operadores: Vec<OperadorMac>,
    pub opciones: Vec<OpcionMac>,
    /// Los calculos al pie que admite (su nombre en disco; el primero,
    /// `ninguno`) y el puesto en la vista.
    pub calculos: Vec<String>,
    pub calculo: String,
    /// Lo que da ese calculo con las filas que se ven («» sin calculo).
    pub resultado: String,
}

/// La clave del texto de un calculo (`col-calc-suma`).
/// **Un lugar de una base** (Windows 045e1991, `mesa/lugar.rs`), leido de
/// lo guardado en su celda: el nombre, el punto si lo lleva y que se abre
/// en el mapa (el punto, el enlace que lleve el texto o buscar el nombre).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LugarMac {
    pub nombre: String,
    pub latitud: Option<f64>,
    pub longitud: Option<f64>,
    /// El enlace de mapa que lleva el texto, si no tiene punto.
    pub enlace: Option<String>,
    /// Lo que se busca en el mapa, si no hay punto ni enlace.
    pub buscar: Option<String>,
}

/// Lee el lugar guardado en una celda; nada si esta vacio.
#[uniffi::export]
pub fn lugar_de_celda(guardado: String) -> Option<LugarMac> {
    use pindesk_bases::lugar::{LugarDeMapa, QueAbrir};
    let l = LugarDeMapa::de(&guardado);
    let que = l.que_abrir()?;
    Some(LugarMac {
        nombre: l.nombre.clone(),
        latitud: l.punto.map(|p| p.0),
        longitud: l.punto.map(|p| p.1),
        enlace: match &que {
            QueAbrir::Enlace(u) => Some(pindesk_bases::validacion::url(u).unwrap_or_else(|| u.clone())),
            _ => None,
        },
        buscar: match que {
            QueAbrir::Buscar(t) => Some(t),
            _ => None,
        },
    })
}

/// «Usar mi ubicacion» (Windows 045e1991): lo que se guarda con el punto
/// hallado, conservando el nombre que ya tenia la celda.
#[uniffi::export]
pub fn lugar_con_punto(guardado: String, latitud: f64, longitud: f64) -> String {
    use pindesk_bases::lugar::LugarDeMapa;
    let nombre = LugarDeMapa::de(&guardado).nombre;
    LugarDeMapa::nuevo(&nombre, Some((latitud, longitud))).texto()
}

#[uniffi::export]
pub fn clave_de_calculo(funcion: String) -> String {
    match funcion.as_str() {
        "pct_grupo_hecho" => "col-calc-pct-hecho".into(),
        f => format!("col-calc-{}", f.replace('_', "-")),
    }
}

/// Un operador del filtro y el valor que pide: `ninguno`, `texto`,
/// `numero`, `opcion` u `otro` (ese, con su valor de por defecto).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OperadorMac {
    pub nombre: String,
    pub clase: String,
}

/// Una opcion de una propiedad de seleccion o estado.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct OpcionMac {
    pub id: String,
    pub nombre: String,
}

/// **Una condicion del filtro**: la propiedad, el operador (su nombre en
/// disco, `contiene`) y el valor en texto (el id de la opcion en las de
/// seleccion).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CondicionMac {
    pub prop: String,
    pub op: String,
    pub valor: String,
    /// 0: del filtro; k: del k-esimo grupo (`FiltroMac::grupos`).
    pub grupo: u32,
}

/// **El filtro de la vista** (§6): todas o alguna de sus condiciones. Uno
/// con grupos dentro (de otro aparato) no se edita aqui (`editable`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FiltroMac {
    pub todas: bool,
    pub condiciones: Vec<CondicionMac>,
    /// Los grupos (un nivel, Windows e2cdd250): «todas» de cada uno.
    pub grupos: Vec<bool>,
    pub editable: bool,
}

fn nombre_de_clase(c: ClaseDeOperando) -> &'static str {
    match c {
        ClaseDeOperando::Ninguno => "ninguno",
        ClaseDeOperando::Texto => "texto",
        ClaseDeOperando::Numero => "numero",
        ClaseDeOperando::Opcion => "opcion",
        _ => "otro",
    }
}

/// El filtro de la vista para la pantalla: sus condiciones y un nivel de
/// grupos; uno mas hondo (de otro aparato) solo se ve.
fn filtro_mac(f: Option<&Filtro>) -> FiltroMac {
    let (todas, hijos) = match f {
        Some(Filtro::Grupo { todas, hijos }) => (*todas, hijos.as_slice()),
        _ => (true, &[][..]),
    };
    let mut editable = Filtro::profundidad(f) <= 2;
    let condicion = |h: &Filtro, grupo: u32| match h {
        Filtro::Condicion { ruta, op, valor } => Some(CondicionMac {
            prop: ruta.prop.0.clone(),
            op: op.nombre().to_string(),
            valor: match valor {
                Some(Operando::Texto(t)) => t.clone(),
                Some(Operando::Lit(Valor::Texto(t))) => t.clone(),
                Some(Operando::Lit(Valor::Numero(n))) => n.canonico().texto_plano(),
                Some(Operando::Lit(Valor::Opcion(o))) => o.0.clone(),
                _ => String::new(),
            },
            grupo,
        }),
        Filtro::Grupo { .. } => None,
    };
    let mut condiciones = Vec::new();
    let mut grupos = Vec::new();
    for h in hijos {
        match h {
            Filtro::Grupo { todas, hijos } => {
                grupos.push(*todas);
                let k = grupos.len() as u32;
                for x in hijos {
                    match condicion(x, k) {
                        Some(c) => condiciones.push(c),
                        None => editable = false,
                    }
                }
            }
            c => condiciones.extend(condicion(c, 0)),
        }
    }
    FiltroMac { todas, condiciones, grupos, editable }
}

/// **La coleccion para pintar**: las propiedades visibles (sin el titulo) y
/// las filas que pasan la busqueda.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TablaMac {
    pub nombre: String,
    pub columnas: Vec<String>,
    pub filas: Vec<FilaMac>,
    pub total: u32,
    pub puede_deshacer: bool,
    pub puede_rehacer: bool,
    pub solo_lectura: bool,
    /// «Ver»: las propiedades (sin el titulo), el orden y el agrupar de la
    /// vista puesta.
    pub propiedades: Vec<PropiedadMac>,
    pub orden_por: Option<String>,
    pub orden_asc: bool,
    pub agrupar_por: Option<String>,
    /// Las pestanas: las vistas vivas, la puesta y los tipos que admite
    /// «Vista nueva» (los que la coleccion puede pintar, §12.2).
    pub vistas: Vec<VistaMac>,
    pub vista_puesta: Option<String>,
    pub tipos_nuevos: Vec<String>,
    pub filtro: FiltroMac,
    /// «Ver › Diseño»: «Ajustar texto» de una tabla (nada si no es tabla).
    pub ajustar_texto: Option<bool>,
    /// Los ids de `columnas`, en su orden (la rejilla).
    pub columnas_ids: Vec<String>,
}

/// Lo de dentro del cerrojo: el repositorio compartido (`Rc<RefCell>`) y el
/// estado de la coleccion abierta, que lo comparte.
struct Dentro {
    repo: RepoCompartido,
    estado: Option<EstadoDeBase>,
    /// Quien soy en las filas (`ap:<aparato>`: «creada por mi»).
    yo: BTreeSet<String>,
    /// Si lo hecho se guarda (el almacen) o vive en memoria.
    guarda: bool,
    /// Para las plantillas propias (Windows `almacen_y_raiz`): el almacen,
    /// la raiz y el codigo de este aparato. Sin ellos (en memoria), no hay.
    propias: Option<(Arc<dyn pindesk_almacen::AlmacenDeMensajes>, std::path::PathBuf, String)>,
    /// El id con que se abrio `estado` (el de la coleccion o el del modo
    /// plantilla, [`MODO_PLANTILLA`]).
    clave: String,
    /// El indice del Inbox (Mesa v3): de la foto del sistema, con el nombre
    /// de cada base por su chat. Solo con el almacen.
    leer_inbox: Option<LeerInbox>,
    /// La vista prestada de «Ver todas» ([`MODO_PRESTADA`]).
    prestada: Option<pindesk_bases::modelo::Vista>,
    /// «Editar el filtro» de una vista enlazada (Windows d1376211): el
    /// bloque (coleccion, fila, bloque) al que vuelve el filtro puesto.
    filtro_de: Option<(String, String, String)>,
}

type LeerInbox = Rc<dyn Fn(&std::collections::HashMap<String, String>) -> pindesk_bases::interfaz::inbox::Indice>;

/// **El modo plantilla** (Windows 1f83ea5e, `plantillas::modo`): el id
/// `~plantilla~<coleccion>~<plantilla>` abre la coleccion sobre un
/// `RepositorioDePlantilla`, con una sola fila virtual (`plantilla:<id>`)
/// que es la plantilla: el documento de fila la edita como a una fila mas.
pub const MODO_PLANTILLA: &str = "~plantilla~";

/// **«Ver todas» de una vista enlazada** (Windows 58b4a3ea): el id
/// `~prestada~<coleccion>` abre la coleccion sobre un
/// `RepositorioDeVistaPrestada` con la vista del bloque (su filtro y el
/// extra unidos con Y); cambiarla no toca la coleccion, las filas si.
pub const MODO_PRESTADA: &str = "~prestada~";
// SAFETY: el `Rc` del repositorio y sus clones (el del `EstadoDeBase`) viven
// todos aqui dentro y se mueven juntos; nada sale de `Dentro`, y todo acceso
// pasa por el `Mutex` de `MesaMac`. El reloj es una `fn` sin estado.
unsafe impl Send for Dentro {}

/// La Mesa: el repositorio en memoria (se pierde al cerrar).
#[derive(uniffi::Object)]
pub struct MesaMac {
    dentro: Mutex<Dentro>,
    /// La IA de las bases en curso (`mesa_ia.rs`).
    ia: Mutex<Option<ia::EnCurso>>,
    /// El boton que se edita (`mesa_boton.rs`).
    boton: Mutex<Option<boton::Borrador>>,
}

#[path = "mesa_boton.rs"]
mod boton;
pub use boton::{AccionDeBotonMac, EditorDeBotonMac, EleccionDeBotonMac, ElegibleMac, ValorDeBotonMac};

#[path = "mesa_ia.rs"]
mod ia;
pub use ia::{CampoIaMac, DisponibilidadIaMac, FilaIaMac, PropuestaIaMac, ResultadoIaMac, ValorIaMac};

fn hoy() -> Dia {
    Dia::de_ordinal(crate::ahora_ms().div_euclid(86_400_000))
}

/// El «ahora» de las formulas (en UTC, como el reloj del repositorio).
fn ahora() -> Ahora {
    let ms = crate::ahora_ms().rem_euclid(86_400_000);
    Ahora {
        fecha: hoy(),
        hora: Hora::nueva((ms / 3_600_000) as u32, (ms / 60_000 % 60) as u32, (ms / 1000 % 60) as u32)
            .unwrap_or(Hora::hm(0, 0)),
        zona: "+00:00".into(),
    }
}

/// Las filas de la vista en su orden (los grupos, aplanados), con la
/// etiqueta de su grupo.
fn en_orden(grupos: &[GrupoResultado], v: &mut Vec<(IdFila, String)>) {
    for g in grupos {
        if g.subgrupos.is_empty() {
            let etiqueta = if g.clave == GrupoResultado::SIN_GRUPO { String::new() } else { g.etiqueta.clone() };
            v.extend(g.filas.iter().map(|f| (f.clone(), etiqueta.clone())));
        } else {
            en_orden(&g.subgrupos, v);
        }
    }
}

impl MesaMac {
    /// Cambia la vista puesta de la coleccion `id` (entra en deshacer).
    fn con_vista(&self, id: &str, cambio: impl FnOnce(&mut Vista)) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(id) else { return false };
        let Some(mut v) = e.vista().cloned() else { return false };
        cambio(&mut v);
        e.cambiar_vista(v)
    }
}

impl Dentro {
    /// El estado de la coleccion `id` (la abre si era otra).
    fn abrir(&mut self, id: &str) -> Option<&mut EstadoDeBase> {
        let (base, repo): (&str, RepoCompartido) = match id.strip_prefix(MODO_PLANTILLA).and_then(|r| r.split_once('~')) {
            Some((b, p)) => (
                b,
                Rc::new(RefCell::new(pindesk_bases::plantillas::modo::RepositorioDePlantilla::new(
                    self.repo.clone(),
                    IdBase::new(b),
                    p,
                ))),
            ),
            None => match (id.strip_prefix(MODO_PRESTADA), self.prestada.as_ref()) {
                (Some(b), Some(v)) => (
                    b,
                    Rc::new(RefCell::new(pindesk_bases::interfaz::enlazada::RepositorioDeVistaPrestada::new(
                        self.repo.clone(),
                        IdBase::new(b),
                        v.clone(),
                    ))),
                ),
                (Some(_), None) => return None,
                _ => (id, self.repo.clone()),
            },
        };
        let otra = self.estado.as_ref().is_none_or(|e| e.base().is_none_or(|b| b.id.0 != base));
        if otra || self.clave != id {
            let mut e = EstadoDeBase::new(IdBase::new(base), repo, Box::new(ahora)).con_yo(self.yo.clone());
            e.recargar();
            e.base()?;
            self.estado = Some(e);
            self.clave = id.to_string();
        }
        self.estado.as_mut()
    }
}

#[uniffi::export]
impl MesaMac {
    /// **Una Mesa nueva** con la coleccion de muestra.
    #[uniffi::constructor]
    pub fn nueva() -> Arc<MesaMac> {
        let (repo, _) = RepositorioDeBasesFalso::con_ejemplos(Box::new(crate::ahora_ms), 7);
        let repo: RepoCompartido = Rc::new(RefCell::new(repo));
        Arc::new(MesaMac {
            dentro: Mutex::new(Dentro { repo, estado: None, yo: BTreeSet::new(), guarda: false, propias: None, clave: String::new(), leer_inbox: None, prestada: None, filtro_de: None }),
            ia: Mutex::new(None),
            boton: Mutex::new(None),
        })
    }

    /// **«Mis plantillas»** (Windows 5d86cbbe): las propias, por cuando se
    /// crearon. Vacio con la Mesa en memoria.
    pub fn plantillas_propias(&self) -> Vec<PlantillaPropiaMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some((almacen, _, _)) = d.propias.as_ref() else {
            return Vec::new();
        };
        propias::listar(&**almacen)
            .into_iter()
            .map(|p| PlantillaPropiaMac {
                id: p.id.clone(),
                nombre: p.nombre.clone(),
                icono: p.esquema.icono.clone(),
                filas: p.filas_de_ejemplo.len() as u32,
            })
            .collect()
    }

    /// Una coleccion nueva desde la plantilla propia `id`.
    pub fn crear_de_propia(&self, id: String, titulo: String, vista: String) -> Option<String> {
        let p = {
            let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let (almacen, _, _) = d.propias.as_ref()?;
            propias::listar(&**almacen).into_iter().find(|p| p.id == id)?
        };
        Some(self.crear_desde(p.nombre.clone(), Some(&p), titulo, vista))
    }

    /// **«Guardar como plantilla»** la coleccion `id` (con sus filas como
    /// ejemplo si `con_filas`). Devuelve el nombre con que quedo, o `None` si
    /// no se pudo (la Mesa en memoria, o el almacen fallo).
    pub fn guardar_como_plantilla(&self, id: String, con_filas: bool) -> Option<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let (almacen, raiz, aparato) = d.propias.clone()?;
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let filas: Vec<pindesk_bases::modelo::Fila> = e.filas().filas().cloned().collect();
        let nuevo = pindesk_proyecto::codigos::nuevo();
        let p = pindesk_bases::plantillas::propias::desde_coleccion(&base, &filas, &nuevo, &base.nombre, con_filas);
        propias::guardar(&*almacen, &raiz, &aparato, &p).then(|| p.nombre.clone())
    }

    /// Borra la plantilla propia `id` (en todos los aparatos: es un mensaje
    /// del chat reservado).
    pub fn borrar_plantilla(&self, id: String) -> bool {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        d.propias.as_ref().is_some_and(|(almacen, _, _)| propias::borrar(&**almacen, &id))
    }

    /// Si lo hecho se guarda (sin el aviso `col-win-aviso-prueba`).
    pub fn guarda(&self) -> bool {
        self.dentro.lock().unwrap_or_else(|e| e.into_inner()).guarda
    }

    /// **Una coleccion nueva** (Windows `crear_coleccion`): con el nombre de
    /// serie, su titulo y su primera vista nombrados (los textos los pone
    /// Swift: `col-coleccion-nueva-nombre`, `col-prop-nombre`,
    /// `col-vista-todos`). Devuelve su id para abrirla.
    pub fn crear_coleccion(&self, nombre: String, titulo: String, vista: String) -> String {
        self.crear_desde(nombre, None, titulo, vista)
    }

    /// **Una coleccion desde una plantilla de serie** (Windows 6f5c549b,
    /// `ColeccionDeSerie`): obra o estudios, con sus filas de ejemplo y sus
    /// plantillas de fila, en el idioma de `locale`. `None` si no hay tal id.
    pub fn crear_de_serie(&self, id: String, locale: String, titulo: String, vista: String) -> Option<String> {
        let s = pindesk_bases::plantillas::serie::de(&id)?;
        let t = textos_de_serie(&locale);
        let p = s.construir(&t, hoy());
        Some(self.crear_desde(p.nombre.clone(), Some(&p), titulo, vista))
    }
}

impl MesaMac {
    /// Windows `crear_coleccion_desde`: la crea (en blanco o desde `desde`),
    /// nombra el titulo y la primera vista si vienen sin nombre, y la deja
    /// para abrirla.
    fn crear_desde(
        &self,
        nombre: String,
        desde: Option<&pindesk_bases::servicios::PlantillaDeBase>,
        titulo: String,
        vista: String,
    ) -> String {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let id = d.repo.borrow_mut().crear_base(&nombre, None, desde);
        {
            let mut r = d.repo.borrow_mut();
            if let Some(b) = r.base(&id) {
                if let Some(mut p) = b.titulo().cloned().filter(|p| p.nombre.trim().is_empty()) {
                    p.nombre = titulo;
                    let _ = r.aplicar(&Operacion::EditarEsquema {
                        base: id.clone(),
                        cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
                    });
                }
                if let Some(mut v) =
                    b.vistas_vivas().first().map(|v| (*v).clone()).filter(|v| v.nombre.trim().is_empty())
                {
                    v.nombre = vista;
                    let _ = r.aplicar(&Operacion::EditarVista {
                        base: id.clone(),
                        id: v.id.clone(),
                        vista: Some(Box::new(v)),
                    });
                }
            }
            let _ = r.tomar_cambios();
        }
        d.estado = None;
        id.0
    }
}

#[uniffi::export]
impl MesaMac {

    /// Las colecciones, por nombre.
    pub fn colecciones(&self) -> Vec<ColeccionMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<ColeccionMac> = d
            .repo
            .borrow()
            .bases()
            .into_iter()
            .map(coleccion_mac)
            .collect();
        v.sort_by(|a, b| crate::galeria::plegar(&a.nombre).cmp(&crate::galeria::plegar(&b.nombre)));
        v
    }

    /// **La coleccion `id`** con las filas que dicen `busqueda`, en el orden
    /// de su vista (`EstadoDeBase`, como la pantalla de Windows).
    pub fn tabla(&self, id: String, busqueda: String) -> Option<TablaMac> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let q = busqueda.trim();
        e.buscar((!q.is_empty()).then_some(q));
        let base = e.base()?.clone();
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let titulo = base.titulo().map(|p| p.id.clone());
        let vista = e.vista().cloned();
        let todas: Vec<_> = base.vivas().into_iter().filter(|p| p.tipo != TipoProp::Titulo).cloned().collect();
        // Las columnas: las visibles de la vista, en su orden (sin elegir
        // ninguna, todas).
        let columnas: Vec<_> = match vista.as_ref().filter(|v| !v.visibles.is_empty()) {
            Some(v) => v.visibles.iter().filter_map(|c| todas.iter().find(|p| p.id == c.prop)).cloned().collect(),
            None => todas.clone(),
        };
        let agrupables: Vec<IdProp> = vistas::agrupables(&base).into_iter().map(|p| p.id.clone()).collect();
        let propiedades = todas
            .iter()
            .map(|p| PropiedadMac {
                id: p.id.0.clone(),
                nombre: p.nombre.clone(),
                tipo: p.tipo.nombre().to_string(),
                visible: columnas.iter().any(|c| c.id == p.id),
                agrupable: agrupables.contains(&p.id),
                operadores: arbol_de_filtro::operadores_de(p.tipo)
                    .into_iter()
                    .map(|o| OperadorMac {
                        nombre: o.nombre().to_string(),
                        clase: nombre_de_clase(arbol_de_filtro::clase(p.tipo, o)).to_string(),
                    })
                    .collect(),
                calculos: vistas::calculos_de(p.tipo).into_iter().map(|f| f.nombre().to_string()).collect(),
                calculo: vista
                    .as_ref()
                    .and_then(|v| v.calculos.get(&p.id))
                    .map_or("ninguno", |f| f.nombre())
                    .to_string(),
                resultado: e.resultado().calculos.get(&p.id).map(|c| c.texto.clone()).unwrap_or_default(),
                opciones: p
                    .opciones()
                    .map(|o| o.vivas().into_iter().map(|x| OpcionMac { id: x.id.0.clone(), nombre: x.nombre.clone() }).collect())
                    .unwrap_or_default(),
            })
            .collect();
        let mut orden = Vec::new();
        en_orden(&e.resultado().grupos, &mut orden);
        // Lo calculado (formulas, rollups, los titulos de una relacion),
        // tambien con datos de otras bases (Windows 5f723fa8).
        let motor = Arc::new(pindesk_bases::formulas::MotorDeFormulas::new(
            pindesk_store::textos_formato::formateador_para(pindesk_store::Idioma::Espanol),
            Arc::new(pindesk_store::textos_formulas::TextosDeFormulasFluent::nuevo(pindesk_store::Idioma::Espanol)),
        ));
        let calculados = e.valores(motor, 0);
        let filas = orden
            .iter()
            .filter_map(|(id, g)| Some((e.filas().fila(id)?, g)))
            .map(|(f, grupo)| FilaMac {
                grupo: grupo.clone(),
                id: f.id.0.clone(),
                titulo: match titulo.as_ref().and_then(|t| f.valores.get(t)) {
                    Some(Valor::Texto(t)) => t.trim().to_string(),
                    _ => String::new(),
                },
                valores: columnas
                    .iter()
                    .map(|p| {
                        // Un boton no tiene valor: su texto (Windows 045e1991).
                        if p.tipo == TipoProp::Boton {
                            return pindesk_bases::botones::texto_del_boton(p).to_string();
                        }
                        if matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen | TipoProp::Relacion)
                            && let Some(c) = calculados.as_ref()
                        {
                            return c.texto(f, p);
                        }
                        f.valores.get(&p.id).map(|v| conversion::texto(p, v, &ctx)).unwrap_or_default()
                    })
                    .collect(),
                marcadas: columnas.iter().map(|p| matches!(f.valores.get(&p.id), Some(Valor::Casilla(true)))).collect(),
                archivos: columnas
                    .iter()
                    .map(|p| match f.valores.get(&p.id) {
                        Some(Valor::Archivos(l)) => l.iter().map(nombre_de_archivo).collect(),
                        _ => Vec::new(),
                    })
                    .collect(),
            })
            .collect();
        Some(TablaMac {
            nombre: base.nombre.clone(),
            columnas: columnas.iter().map(|p| p.nombre.clone()).collect(),
            total: e.filas().tamano() as u32,
            filas,
            puede_deshacer: e.puede_deshacer(),
            puede_rehacer: e.puede_rehacer(),
            solo_lectura: e.solo_lectura(),
            propiedades,
            orden_por: vista.as_ref().and_then(|v| v.ordenes.first()).map(|o| o.ruta.prop.0.clone()),
            orden_asc: vista.as_ref().and_then(|v| v.ordenes.first()).is_none_or(|o| o.asc),
            agrupar_por: vista.as_ref().and_then(|v| v.agrupar.as_ref()).map(|a| a.ruta.prop.0.clone()),
            vistas: base
                .vistas_vivas()
                .into_iter()
                .map(|v| VistaMac { id: v.id.0.clone(), nombre: v.nombre.clone(), tipo: v.tipo.nombre().to_string() })
                .collect(),
            vista_puesta: vista.as_ref().map(|v| v.id.0.clone()),
            filtro: filtro_mac(vista.as_ref().and_then(|v| v.filtro.as_ref())),
            tipos_nuevos: TipoVista::TODOS
                .iter()
                .filter(|t| vistas::opciones_por_defecto(**t, &base, None, None).is_some())
                .map(|t| t.nombre().to_string())
                .collect(),
            columnas_ids: columnas.iter().map(|p| p.id.0.clone()).collect(),
            ajustar_texto: match vista.as_ref().map(|v| &v.opciones) {
                Some(pindesk_bases::modelo::OpcionesVista::Tabla { ajustar_texto, .. }) => Some(*ajustar_texto),
                _ => None,
            },
        })
    }

    /// **«Ver › Diseño»** (Windows e2cdd250, `SubVer::Diseno`): la vista
    /// puesta pasa a ser de `tipo`, con las opciones que le tocan (un
    /// tablero sin agrupar agrupa por sus columnas). Un paso de deshacer.
    pub fn cambiar_tipo_de_vista(&self, id: String, tipo: String) -> bool {
        use pindesk_bases::modelo::OpcionesVista;
        let Some(tipo) = TipoVista::de_nombre(&tipo) else { return false };
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let (Some(mut v), Some(b)) = (e.vista().cloned(), e.base().cloned()) else { return false };
        if v.tipo == tipo {
            return false;
        }
        let Some(o) = vistas::opciones_por_defecto(tipo, &b, None, Some(&v.opciones)) else { return false };
        if let OpcionesVista::Tablero { columnas_por, .. } = &o
            && v.agrupar.is_none()
        {
            v.agrupar = Some(Agrupacion::de(columnas_por.clone()));
        }
        v.tipo = tipo;
        v.opciones = o;
        e.cambiar_vista(v)
    }

    /// **Mover una columna** de la vista puesta (`delta` -1 o +1; Windows
    /// 169182ed). Sin columnas elegidas, primero todas.
    pub fn mover_columna(&self, id: String, prop: String, delta: i32) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let prop = IdProp::new(prop);
        if e.vista().is_some_and(|v| v.visibles.is_empty()) {
            let (Some(mut v), Some(b)) = (e.vista().cloned(), e.base().cloned()) else { return false };
            v.visibles = b
                .vivas()
                .into_iter()
                .filter(|p| p.tipo != TipoProp::Titulo)
                .map(|p| pindesk_bases::modelo::ColumnaVisible::de(p.id.clone()))
                .collect();
            if !e.cambiar_vista(v) {
                return false;
            }
        }
        e.mover_columna(&prop, delta)
    }

    /// «Ver › Diseño › Ajustar texto» de una tabla.
    pub fn alternar_ajustar_texto(&self, id: String) -> bool {
        use pindesk_bases::modelo::OpcionesVista;
        let mut hecho = false;
        self.con_vista(&id, |v| {
            if let OpcionesVista::Tabla { ajustar_texto, .. } = &mut v.opciones {
                *ajustar_texto = !*ajustar_texto;
                hecho = true;
            }
        }) && hecho
    }

    /// **«+ Nueva»**: una fila con `titulo` en la coleccion `id`.
    pub fn nueva_fila(&self, id: String, titulo: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(t) = e.base().and_then(|b| b.titulo()).map(|p| p.id.clone()) else { return false };
        let mut valores = BTreeMap::new();
        if !titulo.trim().is_empty() {
            valores.insert(t, Valor::texto(titulo.trim()));
        }
        e.crear_fila(valores).is_some()
    }

    /// **Borra** las filas `filas` de la coleccion `id` (se deshace).
    pub fn borrar_filas(&self, id: String, filas: Vec<String>) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        e.cancelar_seleccion();
        for f in &filas {
            e.alternar(&IdFila::new(f.clone()));
        }
        e.borrar_seleccion()
    }

    /// **«Ver» › Ordenar**: por `prop` (nada: el orden de siempre).
    pub fn ordenar(&self, id: String, prop: Option<String>, asc: bool) -> bool {
        self.con_vista(&id, |v| {
            v.ordenes = prop.map(|p| CriterioOrden { ruta: RutaProp::de(IdProp::new(p)), asc }).into_iter().collect();
        })
    }

    /// **«Ver» › Agrupar**: por `prop` (nada: sin grupos).
    pub fn agrupar(&self, id: String, prop: Option<String>) -> bool {
        self.con_vista(&id, |v| {
            v.agrupar = prop.map(|p| Agrupacion::de(RutaProp::de(IdProp::new(p))));
            if v.agrupar.is_none() {
                v.subagrupar = None;
            }
        })
    }

    /// **«Ver» › Filtro**: todas (Y) o alguna (O) de `condiciones`; ninguna,
    /// sin filtro. Una condicion con una propiedad u operador que no esta
    /// se salta; el valor se lee segun lo que pide el operador.
    pub fn poner_filtro(&self, id: String, todas: bool, condiciones: Vec<CondicionMac>) -> bool {
        self.poner_filtro_con_grupos(id, todas, Vec::new(), condiciones)
    }

    /// Igual, con grupos (Windows e2cdd250): las condiciones con `grupo` k
    /// van en el k-esimo, que es «todas» o «alguna» segun `grupos[k-1]`. Un
    /// grupo vacio no se guarda.
    pub fn poner_filtro_con_grupos(&self, id: String, todas: bool, grupos: Vec<bool>, condiciones: Vec<CondicionMac>) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(base) = e.base().cloned() else { return false };
        let hijos: Vec<(u32, Filtro)> = condiciones
            .iter()
            .take(Filtro::CONDICIONES_MAXIMAS)
            .filter_map(|c| {
                let p = base.propiedad(&IdProp::new(c.prop.clone()))?;
                let op = Operador::de_nombre(&c.op).filter(|o| arbol_de_filtro::operadores_de(p.tipo).contains(o))?;
                let t = c.valor.trim();
                let valor = match arbol_de_filtro::clase(p.tipo, op) {
                    ClaseDeOperando::Ninguno => None,
                    ClaseDeOperando::Texto => Some(Operando::Texto(t.to_string())),
                    ClaseDeOperando::Numero => match Decimal::leer(&t.replace(',', ".")) {
                        Some(n) => Some(Operando::Lit(Valor::Numero(n))),
                        None => arbol_de_filtro::operando_por_defecto(p, op, None),
                    },
                    ClaseDeOperando::Opcion if !t.is_empty() => Some(Operando::Lit(Valor::Opcion(IdOpcion::new(t)))),
                    _ => arbol_de_filtro::operando_por_defecto(p, op, None),
                };
                Some((c.grupo, Filtro::Condicion { ruta: RutaProp::de(p.id.clone()), op, valor }))
            })
            .collect();
        let mut raiz: Vec<Filtro> = hijos.iter().filter(|(g, _)| *g == 0).map(|(_, f)| f.clone()).collect();
        for (k, t) in grupos.iter().enumerate() {
            let de: Vec<Filtro> = hijos.iter().filter(|(g, _)| *g as usize == k + 1).map(|(_, f)| f.clone()).collect();
            if !de.is_empty() {
                raiz.push(Filtro::Grupo { todas: *t, hijos: de });
            }
        }
        let Some(mut v) = e.vista().cloned() else { return false };
        v.filtro = arbol_de_filtro::para_guardar(&Filtro::Grupo { todas, hijos: raiz });
        e.cambiar_vista(v)
    }

    /// **El editor de propiedad** (Windows e2cdd250, `mesa/hojas.rs`): los
    /// tipos de su rejilla: los veintidos de «Selecciona el tipo» (Windows
    /// 045e1991, `selector_de_tipo::GRUPOS`), en el orden en que se leen.
    pub fn tipos_de_propiedad(&self) -> Vec<String> {
        pindesk_bases::interfaz::selector_de_tipo::GRUPOS.iter().flat_map(|g| g.iter()).map(|t| t.nombre().to_string()).collect()
    }

    /// **«Selecciona el tipo» con su buscador** (Windows 045e1991,
    /// `selector_de_tipo::visibles`): sin nada escrito, los tres grupos; si
    /// no, los que lo llevan en su nombre (sin acentos), juntos.
    pub fn tipos_visibles(&self, busca: String, locale: String) -> Vec<Vec<String>> {
        let cat = catalogo(&locale);
        let nombre = |t: TipoProp| cat.t(&format!("col-tipo-{}", t.nombre().replace('_', "-")));
        pindesk_bases::interfaz::selector_de_tipo::visibles(&busca, &nombre)
            .into_iter()
            .map(|g| g.into_iter().map(|t| t.nombre().to_string()).collect())
            .collect()
    }

    /// **Guarda el editor de propiedad**: `prop` nada crea una nueva
    /// (visible en todas las vistas); si cambia de tipo, primero la
    /// conversion (con «(antes)»); despues el nombre y las opciones nuevas
    /// (`opciones_nuevas`) o quitadas (`quitar_opciones`). Un paso de deshacer
    /// por cambio, como en Windows.
    pub fn guardar_propiedad(
        &self,
        id: String,
        prop: Option<String>,
        nombre: String,
        tipo: String,
        opciones_nuevas: Vec<String>,
        quitar_opciones: Vec<String>,
        locale: String,
    ) -> bool {
        self.guardar_propiedad_con(id, prop, nombre, tipo, opciones_nuevas, quitar_opciones, None, locale)
    }

    /// Lo mismo, con la base de una RELACION nueva o el rollup (Windows
    /// 5f723fa8, `mesa/relaciones.rs`). La base de una relacion guardada no
    /// cambia: sus filas son de la de antes.
    #[allow(clippy::too_many_arguments)]
    pub fn guardar_propiedad_con(
        &self,
        id: String,
        prop: Option<String>,
        nombre: String,
        tipo: String,
        opciones_nuevas: Vec<String>,
        quitar_opciones: Vec<String>,
        enlace: Option<EnlaceDePropiedadMac>,
        locale: String,
    ) -> bool {
        use pindesk_bases::interfaz::editor_de_relaciones as rel;
        use pindesk_bases::modelo::{ConfigProp, FuncionResumen, GrupoEstado, Orden, Propiedad};
        let cat = catalogo(&locale);
        let nombre = nombre.trim().to_string();
        let Some(tipo) = TipoProp::de_nombre(&tipo) else { return false };
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(base) = e.base().cloned() else { return false };
        let grupo = |g: GrupoEstado| {
            cat.t(match g {
                GrupoEstado::PorHacer => "col-grupo-por-hacer",
                GrupoEstado::EnCurso => "col-grupo-en-curso",
                GrupoEstado::Hecho => "col-grupo-hecho",
            })
        };
        let mut p = match prop.as_ref().and_then(|p| base.propiedad(&IdProp::new(p.clone()))) {
            Some(p) => p.clone(),
            None => {
                if nombre.is_empty() {
                    return false;
                }
                let mut ids = || e.nuevo_id();
                let config = match vistas::config_por_defecto(tipo, &base, false, &grupo, &mut ids) {
                    Some(c) => c,
                    None => match enlace.as_ref().and_then(|x| x.relacion.clone()) {
                        Some(r) if tipo == TipoProp::Resumen => rel::rollup_de(&IdProp::new(r)),
                        _ => return false,
                    },
                };
                Propiedad::nueva(IdProp::new(e.nuevo_id()), &nombre, tipo, config, Orden::new("m"))
            }
        };
        // Si aun se puede elegir la base de la relacion: nueva o no lo era.
        let sin_guardar = prop.as_ref().and_then(|x| base.propiedad(&IdProp::new(x.clone()))).is_none_or(|x| x.tipo != TipoProp::Relacion);
        if p.tipo != tipo {
            if p.tipo == TipoProp::Titulo {
                return false;
            }
            let mut ids = || e.nuevo_id();
            let config = match vistas::config_por_defecto(tipo, &base, true, &grupo, &mut ids) {
                Some(c) => c,
                None => match enlace.as_ref().and_then(|x| x.relacion.clone()) {
                    Some(r) if tipo == TipoProp::Resumen => rel::rollup_de(&IdProp::new(r)),
                    _ => return false,
                },
            };
            p.tipo = tipo;
            p.config = config;
        }
        // Las acciones del boton que se editaban (`mesa_boton.rs`).
        if tipo == TipoProp::Boton
            && let Some(c) = self.boton.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|b| b.config_para(&id, prop.as_deref()))
        {
            p.config = c;
        }
        if let Some(x) = &enlace {
            if tipo == TipoProp::Formula
                && let Some(f) = &x.formula
            {
                p.config = ConfigProp::Formula { fuente: f.clone() };
            }
            if tipo == TipoProp::Relacion
                && sin_guardar
                && let Some(d) = &x.destino
            {
                p.config = rel::con_destino(&p.config, &IdBase::new(d.clone()));
            }
            if tipo == TipoProp::Resumen {
                if let Some(r) = &x.relacion
                    && !matches!(&p.config, ConfigProp::Resumen { relacion, .. } if relacion.0 == *r)
                {
                    p.config = rel::rollup_de(&IdProp::new(r.clone()));
                }
                let destino = match &p.config {
                    ConfigProp::Resumen { relacion, .. } => match base.propiedad(relacion).map(|r| &r.config) {
                        Some(ConfigProp::Relacion { destino, .. }) => e.repo().borrow().base(destino),
                        _ => None,
                    },
                    _ => None,
                };
                let otra = x.propiedad.as_ref().and_then(|q| destino.as_ref()?.propiedad(&IdProp::new(q.clone())).cloned());
                p.config = rel::con_propiedad(&p.config, otra.as_ref());
                if let Some(f) = x.funcion.as_deref().and_then(FuncionResumen::de_nombre)
                    && rel::funciones(otra.as_ref().map(|o| o.tipo)).contains(&f)
                {
                    p.config = rel::con_funcion(&p.config, f);
                }
            }
        }
        if !nombre.is_empty() {
            p.nombre = nombre;
        }
        let quitar: BTreeSet<String> = quitar_opciones.into_iter().collect();
        let nuevas: Vec<String> = opciones_nuevas.into_iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
        if let Some(actuales) = p.opciones().map(|o| o.opciones.clone()) {
            let mut todas = actuales;
            for o in todas.iter_mut().filter(|o| quitar.contains(&o.id.0)) {
                o.borrada = Some(crate::ahora_ms());
            }
            for n in &nuevas {
                let op = e.opcion_nueva(&p, n, &todas, None);
                todas.push(op);
            }
            if let ConfigProp::Opciones(o) = &mut p.config {
                o.opciones = todas;
            }
        }
        let antes = |n: &str| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("d1", n.to_string());
            cat.t_args("col-fmt-antes", &a)
        };
        e.guardar_propiedad(&p, &antes)
    }

    /// «Duplicar propiedad»: una copia («Nombre (copia)») con sus opciones.
    pub fn duplicar_propiedad(&self, id: String, prop: String, locale: String) -> bool {
        let cat = catalogo(&locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(p) = e.base().and_then(|b| b.propiedad(&IdProp::new(prop.clone()))).cloned() else { return false };
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", p.nombre.clone());
        e.duplicar_propiedad(&p.id, &cat.t_args("col-vista-copia", &a)).is_some()
    }

    /// «Borrar propiedad» (se restaura 90 dias; el titulo no se borra).
    pub fn borrar_propiedad(&self, id: String, prop: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        e.borrar_propiedad(&IdProp::new(prop))
    }

    /// **«Ver» › Calculos al pie**: `funcion` (su nombre en disco;
    /// `ninguno` lo quita) para la columna `prop`.
    pub fn poner_calculo(&self, id: String, prop: String, funcion: String) -> bool {
        let Some(f) = FuncionCalculo::de_nombre(&funcion) else { return false };
        self.con_vista(&id, |v| {
            let p = IdProp::new(prop);
            if f == FuncionCalculo::Ninguno {
                v.calculos.remove(&p);
            } else {
                v.calculos.insert(p, f);
            }
        })
    }

    /// **El grafico de la vista puesta** si es de tipo Grafico (Windows
    /// `PintorDeGrafico`): las categorias con su valor, con las filas que
    /// deja el filtro y la busqueda. `locale` da el formato de los numeros.
    pub fn grafico(&self, id: String, locale: String) -> Option<GraficoMac> {
        use pindesk_bases::interfaz::grafico as gr;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let vista = e.vista()?.clone();
        let pindesk_bases::modelo::OpcionesVista::Grafico { .. } = &vista.opciones else {
            return None;
        };
        let base = e.base()?.clone();
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let fmt = pindesk_store::textos_formato::formateador_para(idioma);
        let cx = gr::Contexto { base: &base, filas: e.filas(), fmt: &fmt, hoy: hoy(), desfase_ms: 0 };
        let datos = gr::agrupar(
            &cx,
            &vista.opciones,
            &e.resultado().filas(),
            vista.agrupar.as_ref(),
            Some(e.resultado()),
            &vista.calculos,
        );
        let forma = match gr::forma_de(&vista) {
            gr::FormaDeGrafico::Barras => "barras",
            gr::FormaDeGrafico::Columnas => "columnas",
            gr::FormaDeGrafico::Anillo => "anillo",
        };
        let opcion = |p: &pindesk_bases::modelo::Propiedad| OpcionMac { id: p.id.0.clone(), nombre: p.nombre.clone() };
        Some(GraficoMac {
            forma: forma.into(),
            eje: datos.eje.as_ref().map(|p| p.0.clone()),
            funcion: datos.funcion.nombre().into(),
            de: datos.de.as_ref().map(|p| p.0.clone()),
            barras: datos
                .categorias
                .iter()
                .map(|c| BarraMac {
                    clave: c.clave.clone(),
                    etiqueta: c.etiqueta.clone(),
                    color: c.color.nombre().into(),
                    valor: c.valor.as_ref().and_then(|v| v.to_string().parse().ok()),
                    texto: c.valor.as_ref().map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                    porcentaje: datos.porcentaje(c).map(|p| p.to_string()),
                    filas: c.filas.len() as u32,
                    otros: c.otros,
                })
                .collect(),
            suma: datos.suma.as_ref().map(|v| v.to_string()),
            ejes: base.vivas().into_iter().filter(|p| gr::es_agrupable(p)).map(opcion).collect(),
            numericas: base.vivas().into_iter().filter(|p| gr::es_numerica(p)).map(opcion).collect(),
            funciones: gr::FUNCIONES_DE_GRAFICO.iter().map(|f| f.nombre().to_string()).collect(),
        })
    }

    /// La forma del grafico: «barras», «columnas» o «anillo».
    pub fn poner_forma_grafico(&self, id: String, forma: String) -> bool {
        use pindesk_bases::interfaz::grafico as gr;
        let f = match forma.as_str() {
            "columnas" => gr::FormaDeGrafico::Columnas,
            "anillo" => gr::FormaDeGrafico::Anillo,
            _ => gr::FormaDeGrafico::Barras,
        };
        self.con_vista(&id, |v| *v = gr::con_forma(v, f))
    }

    /// **El eje y lo que se calcula** (`eje`, `funcion` sobre `de`), como el
    /// menu del grafico de Windows: la vista queda agrupada por el eje para
    /// que el motor de los grupos y sus calculos (`vista_con_motor`).
    pub fn poner_datos_grafico(&self, id: String, eje: String, funcion: String, de: Option<String>) -> bool {
        use pindesk_bases::interfaz::grafico as gr;
        use pindesk_bases::modelo::OpcionesVista;
        let Some(valor) = FuncionCalculo::de_nombre(&funcion) else { return false };
        self.con_vista(&id, |v| {
            let OpcionesVista::Grafico { forma, .. } = &v.opciones else { return };
            let o = OpcionesVista::Grafico {
                forma: *forma,
                eje: RutaProp::de(IdProp::new(eje)),
                valor,
                de: de.map(IdProp::new),
            };
            *v = gr::vista_con_motor(v, o);
        })
    }

    /// **Pegar filas** (Windows `pegar_filas`/`pegar_ya`): lo copiado de
    /// Excel, una web o Markdown (`texto`, y el `html` del portapapeles si lo
    /// hay) entra como filas nuevas, en una sola operacion que se deshace de
    /// un toque. Por encima de `pegar::CONFIRMAR` celdas pide `seguro`.
    pub fn pegar_filas(&self, id: String, texto: Option<String>, html: Option<String>, decimal: String, seguro: bool) -> PegadoMac {
        use pindesk_bases::conectores::exportadores::Alcance;
        use pindesk_bases::conectores::pegar;
        let celdas = pegar::celdas(texto.as_deref(), html.as_deref());
        let n = celdas.iter().map(Vec::len).sum::<usize>();
        let mut r = PegadoMac { celdas: n as u32, hecho: false, creadas: 0, cambiadas: 0, confirmar: false };
        if celdas.is_empty() {
            return r;
        }
        if n > pegar::CONFIRMAR && !seguro {
            r.confirmar = true;
            return r;
        }
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return r };
        let Some(base) = e.base().cloned() else { return r };
        let columnas: Vec<IdProp> = e
            .vista()
            .map(|v| v.visibles.iter().map(|x| x.prop.clone()).collect())
            .filter(|v: &Vec<IdProp>| !v.is_empty())
            .unwrap_or_else(|| Alcance::columnas_de(&base));
        let p = pegar::como_filas_nuevas(&base, &columnas, &celdas, decimal.chars().next().unwrap_or('.'));
        let Some(op) = p.op else { return r };
        r.hecho = e.aplicar(op).is_some();
        r.creadas = p.creadas as u32;
        r.cambiadas = p.cambiadas as u32;
        r
    }

    /// **La vista Lista** de la vista puesta (con la busqueda de `tabla`).
    /// `locale` da el nombre del grupo «Sin valor».
    pub fn lista(&self, id: String, locale: String) -> Option<ListaMac> {
        self.agrupada(id, locale, false)
    }

    /// **El Tablero** (Windows 169182ed, `mesa/tablero.rs`): las columnas
    /// del grupo (con «Sin valor» siempre como destino; sin las ocultas) y
    /// sus carriles, con las tarjetas en su orden.
    pub fn tablero(&self, id: String, locale: String) -> Option<ListaMac> {
        self.agrupada(id, locale, true)
    }

    /// **Llevar una tarjeta** a la columna y el carril dados, en el hueco
    /// `indice` (Windows `tablero::plan` → `PedidoDeVista::MoverFila`): un
    /// solo paso de deshacer con el valor nuevo y el orden a mano.
    pub fn mover_tarjeta(&self, id: String, fila: String, columna: String, carril: String, indice: u32) -> bool {
        use pindesk_bases::interfaz::grupos::{Agrupado, Lugar, planear};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let (Some(base), Some(vista)) = (e.base().cloned(), e.vista().cloned()) else { return false };
        let m = Agrupado::de(&base, &vista, e.resultado(), "", true, &|_| None, None);
        let f = IdFila::new(fila);
        let Some(de) = m.lugar_de(&f, None) else { return false };
        let a = Lugar::new(&columna, &carril, indice as usize);
        let Some(x) = e.filas().fila(&f).cloned() else { return false };
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let Some(p) = planear(&m, &vista, &x, &de, &a, &mut azar) else { return false };
        let ordenes: Vec<_> = p.ordenes.into_iter().map(|(f, o)| (f, Some(o))).collect();
        e.mover_fila(&f, &p.valores, &ordenes)
    }

    /// **Arrastrar una fila** de la tabla sin agrupar al hueco `indice` (sin
    /// contarla; Windows `tabla::mover_a`): solo en orden manual (ningún
    /// orden por una propiedad) y un solo paso de deshacer.
    pub fn mover_fila_a(&self, id: String, fila: String, indice: u32) -> bool {
        use pindesk_bases::interfaz::{colocar::colocar, tabla::a_mano};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let (Some(base), Some(vista)) = (e.base().cloned(), e.vista().cloned()) else { return false };
        if e.solo_lectura() || base.id.es_del_sistema() || !a_mano(&base, &vista) || vista.agrupar.is_some() {
            return false;
        }
        let mut orden = Vec::new();
        en_orden(&e.resultado().grupos, &mut orden);
        let tramo: Vec<IdFila> = orden.into_iter().map(|(f, _)| f).collect();
        let f = IdFila::new(fila);
        let Some(de) = tramo.iter().position(|x| *x == f) else { return false };
        let a = (indice as usize).min(tramo.len() - 1);
        if a == de {
            return false;
        }
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let ordenes: Vec<_> = colocar(&tramo, &vista.manual, &f, a, &mut azar).into_iter().map(|(f, o)| (f, Some(o))).collect();
        e.mover_fila(&f, &BTreeMap::new(), &ordenes)
    }
}

impl MesaMac {
    fn agrupada(&self, id: String, locale: String, tablero: bool) -> Option<ListaMac> {
        use pindesk_bases::interfaz::grupos::Agrupado;
        use pindesk_bases::interfaz::tabla::partir_codigo;
        use pindesk_bases::modelo::OpcionesVista;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let vista = e.vista()?.clone();
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let vacia = pindesk_store::Catalogo::nuevo(idioma).t("col-tb-sin-valor");
        let m = Agrupado::de(&base, &vista, e.resultado(), &vacia, tablero, &|_| None, None);
        let max = match &vista.opciones {
            OpcionesVista::Lista { mostrar } => (*mostrar).clamp(0, 6) as usize,
            _ => 3,
        };
        let fuera = |p: &pindesk_bases::modelo::Propiedad| {
            p.tipo == TipoProp::Titulo
                || m.prop_columna.as_ref().is_some_and(|c| c.id == p.id)
                || m.prop_carril.as_ref().is_some_and(|c| c.id == p.id)
        };
        let props: Vec<_> = vista
            .visibles
            .iter()
            .filter_map(|c| base.propiedad(&c.prop))
            .filter(|p| p.borrada.is_none() && !fuera(p))
            .take(max)
            .cloned()
            .collect();
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let titulo = base.titulo().map(|p| p.id.clone());
        let filas = e.filas();
        let fila = |f: &IdFila| {
            let x = filas.fila(f)?;
            let t = match titulo.as_ref().and_then(|t| x.valores.get(t)) {
                Some(Valor::Texto(t)) => t.trim().to_string(),
                _ => String::new(),
            };
            let (codigo, resto) = partir_codigo(&t);
            Some(FilaListaMac {
                id: f.0.clone(),
                codigo,
                titulo: resto,
                valores: props
                    .iter()
                    .map(|p| x.valores.get(&p.id).map(|v| conversion::texto(p, v, &ctx)).unwrap_or_default())
                    .collect(),
            })
        };
        let con_carriles = m.con_carriles();
        Some(ListaMac {
            agrupada: m.prop_columna.is_some(),
            subagrupada: con_carriles,
            mostrar: props.iter().map(|p| p.nombre.clone()).collect(),
            grupos: m
                .columnas
                .iter()
                .filter(|c| !(tablero && c.oculta))
                .map(|c| GrupoListaMac {
                    clave: c.clave.clone(),
                    etiqueta: c.etiqueta.clone(),
                    color: c.opcion.as_ref().map(|o| o.color.nombre().to_string()),
                    total: c.total() as u32,
                    plegado: c.plegada,
                    subgrupos: c
                        .carriles
                        .iter()
                        .map(|l| SubgrupoListaMac {
                            clave: l.clave.clone(),
                            etiqueta: l.etiqueta.clone(),
                            plegado: con_carriles && m.carriles_plegados.contains(&l.clave),
                            filas: l.filas.iter().filter_map(fila).collect(),
                        })
                        .collect(),
                })
                .collect(),
        })
    }

}

#[uniffi::export]
impl MesaMac {
    /// **La Semana** que contiene el dia `ordinal` (nada: la de hoy) de la
    /// vista de calendario puesta. `desfase_min`: la hora del Mac menos la
    /// UTC; `locale` da el primer dia de la semana (lunes o domingo).
    pub fn semana(&self, id: String, ordinal: Option<i64>, locale: String, desfase_min: i32) -> Option<SemanaMac> {
        use pindesk_bases::interfaz::calendario as cal;
        use pindesk_bases::modelo::OpcionesVista;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let vista = e.vista()?.clone();
        let OpcionesVista::Calendario { fecha, modo } = &vista.opciones else { return None };
        let zona = zona_de(desfase_min);
        let hoy = cal::hoy(crate::ahora_ms().div_euclid(1000), &zona);
        let ancla = ordinal.map(Dia::de_ordinal).unwrap_or(hoy);
        let primero = cal::primer_dia_de_semana(&locale);
        let semana = cal::semana(&ancla, primero);
        let valida = base.propiedad(fecha).filter(|p| cal::es_de_fecha(Some(p)) && p.borrada.is_none()).is_some();
        let filas = cal::filas(&e.resultado().filas(), e.filas(), &base, fecha, &zona);
        let titulo_de = |f: &IdFila| {
            let t = base.titulo().map(|p| p.id.clone());
            match t.as_ref().and_then(|t| e.filas().fila(f)?.valores.get(t).cloned()) {
                Some(Valor::Texto(t)) => t.trim().to_string(),
                _ => String::new(),
            }
        };
        let (arriba, con_hora): (Vec<cal::Tramo>, Vec<cal::Tramo>) =
            filas.tramos.iter().cloned().partition(|t| t.todo_el_dia() || t.desde.dias_hasta(&t.hasta) > 1);
        let barras = cal::barras_de_semana(&semana, &arriba, true);
        let mut bloques = Vec::new();
        for (i, dia) in semana.iter().enumerate() {
            for b in cal::bloques_del_dia(dia, &con_hora, 30) {
                bloques.push(BloqueSemanaMac {
                    fila: b.tramo.fila.0.clone(),
                    titulo: titulo_de(&b.tramo.fila),
                    dia: i as u32,
                    minuto_desde: b.minuto_desde,
                    minuto_hasta: b.minuto_hasta,
                    columna: b.columna as u32,
                    columnas: b.columnas as u32,
                });
            }
        }
        Some(SemanaMac {
            fecha: valida.then(|| fecha.0.clone()),
            fechas: base
                .vivas()
                .into_iter()
                .filter(|p| cal::es_de_fecha(Some(p)))
                .map(|p| OpcionMac { id: p.id.0.clone(), nombre: p.nombre.clone() })
                .collect(),
            modo: modo.nombre().into(),
            dias: semana
                .iter()
                .map(|x| DiaMac {
                    ordinal: x.ordinal(),
                    numero: x.dia,
                    mes: x.mes,
                    anio: x.anio,
                    dia_semana: x.dia_de_la_semana(),
                    hoy: *x == hoy,
                })
                .collect(),
            ocultas: barras.iter().filter(|b| b.carril >= 3).count() as u32,
            barras: barras
                .iter()
                .filter(|b| b.carril < 3)
                .map(|b| BarraSemanaMac {
                    fila: b.tramo.fila.0.clone(),
                    titulo: titulo_de(&b.tramo.fila),
                    col0: b.col0 as u32,
                    col1: b.col1 as u32,
                    carril: b.carril as u32,
                    sigue_antes: b.sigue_antes,
                    sigue_despues: b.sigue_despues,
                })
                .collect(),
            primer_minuto: bloques.iter().map(|b| b.minuto_desde).min().unwrap_or(8 * 60),
            bloques,
            sin_fecha: filas.sin_fecha.len() as u32,
        })
    }

    /// **El Mes** `anio`-`mes` (nada: el de hoy) de la vista de calendario.
    /// `carriles`: cuantas barras caben por dia; las demas cuentan en
    /// `ocultas` («+n»).
    pub fn mes(&self, id: String, anio: Option<i32>, mes: Option<u32>, locale: String, desfase_min: i32, carriles: u32) -> Option<MesMac> {
        use pindesk_bases::interfaz::calendario as cal;
        use pindesk_bases::modelo::OpcionesVista;
        let zona = zona_de(desfase_min);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let vista = e.vista()?.clone();
        let OpcionesVista::Calendario { fecha, modo } = &vista.opciones else { return None };
        let hoy = cal::hoy(crate::ahora_ms().div_euclid(1000), &zona);
        let (anio, mes) = match (anio, mes) {
            (Some(a), Some(m)) if (1..=12).contains(&m) => (a, m),
            _ => (hoy.anio, hoy.mes),
        };
        let primero = cal::primer_dia_de_semana(&locale);
        let prop = base.propiedad(fecha).filter(|p| cal::es_de_fecha(Some(p)) && p.borrada.is_none()).cloned();
        let filas = cal::filas(&e.resultado().filas(), e.filas(), &base, fecha, &zona);
        let titulo = base.titulo().map(|p| p.id.clone());
        let titulo_de = |f: &IdFila| match titulo.as_ref().and_then(|t| e.filas().fila(f)?.valores.get(t).cloned()) {
            Some(Valor::Texto(t)) => t.trim().to_string(),
            _ => String::new(),
        };
        let dia_mac = |x: &Dia| DiaMac {
            ordinal: x.ordinal(),
            numero: x.dia,
            mes: x.mes,
            anio: x.anio,
            dia_semana: x.dia_de_la_semana(),
            hoy: *x == hoy,
        };
        let semanas = cal::semanas_del_mes(anio, mes, primero)
            .iter()
            .map(|sem| {
                let barras = cal::barras_de_semana(sem, &filas.tramos, true);
                let mut ocultas = vec![0u32; 7];
                for b in barras.iter().filter(|b| b.carril as u32 >= carriles) {
                    for c in b.col0..=b.col1.min(6) {
                        ocultas[c] += 1;
                    }
                }
                SemanaDelMesMac {
                    dias: sem.iter().map(dia_mac).collect(),
                    barras: barras
                        .iter()
                        .filter(|b| (b.carril as u32) < carriles)
                        .map(|b| BarraSemanaMac {
                            fila: b.tramo.fila.0.clone(),
                            titulo: titulo_de(&b.tramo.fila),
                            col0: b.col0 as u32,
                            col1: b.col1 as u32,
                            carril: b.carril as u32,
                            sigue_antes: b.sigue_antes,
                            sigue_despues: b.sigue_despues,
                        })
                        .collect(),
                    ocultas,
                }
            })
            .collect();
        Some(MesMac {
            fecha: prop.as_ref().map(|p| p.id.0.clone()),
            fechas: base
                .vivas()
                .into_iter()
                .filter(|p| cal::es_de_fecha(Some(p)))
                .map(|p| OpcionMac { id: p.id.0.clone(), nombre: p.nombre.clone() })
                .collect(),
            modo: modo.nombre().into(),
            anio,
            mes,
            semanas,
            movible: cal::se_puede_mover(prop.as_ref()) && !e.solo_lectura(),
            sin_fecha: filas.sin_fecha.len() as u32,
        })
    }

    /// **«Nueva fila el …»**: una fila con la fecha de ese dia (Windows
    /// `valor_para_dia`; si la fecha es un rango, empieza y acaba ese dia).
    pub fn nueva_fila_el_dia(&self, id: String, ordinal: i64, titulo: String) -> bool {
        use pindesk_bases::interfaz::calendario as cal;
        use pindesk_bases::modelo::OpcionesVista;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(base) = e.base().cloned() else { return false };
        let Some(OpcionesVista::Calendario { fecha, .. }) = e.vista().map(|v| v.opciones.clone()) else { return false };
        let Some(v) = base.propiedad(&fecha).and_then(|p| cal::valor_para_dia(p, &Dia::de_ordinal(ordinal))) else {
            return false;
        };
        let mut valores = BTreeMap::from([(fecha, v)]);
        if let Some(t) = base.titulo().map(|p| p.id.clone())
            && !titulo.trim().is_empty()
        {
            valores.insert(t, Valor::texto(titulo.trim()));
        }
        e.crear_fila(valores).is_some()
    }

    /// **Mover una fila a otro dia** del calendario (soltarla en el Mes):
    /// conserva la hora y lo que dura (`calendario::mover_a`).
    pub fn mover_al_dia(&self, id: String, fila: String, ordinal: i64, desfase_min: i32) -> bool {
        use pindesk_bases::interfaz::calendario as cal;
        use pindesk_bases::modelo::OpcionesVista;
        let zona = zona_de(desfase_min);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(base) = e.base().cloned() else { return false };
        let Some(OpcionesVista::Calendario { fecha, .. }) = e.vista().map(|v| v.opciones.clone()) else { return false };
        if !cal::se_puede_mover(base.propiedad(&fecha)) {
            return false;
        }
        let f = IdFila::new(fila);
        let Some(Valor::Fecha { inicio, fin }) = e.filas().fila(&f).and_then(|x| x.valores.get(&fecha).cloned()) else {
            return false;
        };
        let v = cal::mover_a(&inicio, fin.as_ref(), &Dia::de_ordinal(ordinal), &zona);
        e.poner_valor(&f, &fecha, Some(v))
    }

    /// **La Galeria** de la vista puesta (con la busqueda de `tabla`).
    pub fn galeria(&self, id: String, locale: String) -> Option<GaleriaMac> {
        use pindesk_bases::interfaz::galeria::{self as ga, OrigenDePortada};
        use pindesk_bases::interfaz::grupos::Agrupado;
        use pindesk_bases::interfaz::tabla::partir_codigo;
        use pindesk_bases::modelo::{OpcionesVista, Portada};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        // Los archivos del chat de la coleccion, por uid (Windows `adjunto`).
        let propias = d.propias.clone();
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let vista = e.vista()?.clone();
        let OpcionesVista::Galeria { portada, tamano, ajuste } = &vista.opciones else { return None };
        let chat = pindesk_almacen::colecciones::chat_de(base.id.as_str());
        let rutas: BTreeMap<String, String> = match &propias {
            Some((almacen, raiz, _)) => almacen
                .del_chat(&chat)
                .map(|l| {
                    l.iter()
                        .filter_map(|m| {
                            let uid = m.uid.clone()?;
                            let rel = m.ruta.as_deref().filter(|r| !r.is_empty())?;
                            let r = pindesk_proyecto::vista::ruta_real(raiz, &chat, rel)?;
                            let r = pindesk_proyecto::vista::con_la_extension_del_nombre(raiz, r, &m.nombre);
                            r.is_file().then(|| (uid, r.display().to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            None => BTreeMap::new(),
        };
        let se_pinta = |uid: &str| {
            rutas.get(uid).is_some_and(|r| {
                let r = r.to_ascii_lowercase();
                [".png", ".jpg", ".jpeg", ".gif", ".webp", ".heic", ".bmp", ".tif", ".tiff", ".pdf"].iter().any(|x| r.ends_with(x))
            })
        };
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let vacia = pindesk_store::Catalogo::nuevo(idioma).t("col-tb-sin-valor");
        let m = Agrupado::de(&base, &vista, e.resultado(), &vacia, false, &|_| None, None);
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let titulo = base.titulo().map(|p| p.id.clone());
        let props: Vec<_> = vista
            .visibles
            .iter()
            .filter_map(|c| base.propiedad(&c.prop))
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .cloned()
            .collect();
        let filas = e.filas();
        let tarjeta = |f: &IdFila| {
            let x = filas.fila(f)?;
            let t = match titulo.as_ref().and_then(|t| x.valores.get(t)) {
                Some(Valor::Texto(t)) => t.trim().to_string(),
                _ => String::new(),
            };
            let (codigo, resto) = partir_codigo(&t);
            let (portada, enlace) = match ga::origen(x, portada, &base, &se_pinta) {
                Some(OrigenDePortada::Mensaje(uid)) => (rutas.get(&uid).cloned(), None),
                Some(OrigenDePortada::Enlace(u)) => (None, Some(u)),
                None => (None, None),
            };
            Some(TarjetaMac {
                id: f.0.clone(),
                codigo,
                titulo: resto,
                portada,
                enlace,
                valores: props
                    .iter()
                    .filter_map(|p| {
                        let v = x.valores.get(&p.id)?;
                        let texto = conversion::texto(p, v, &ctx);
                        (!texto.trim().is_empty()).then(|| ValorDeTarjetaMac { nombre: p.nombre.clone(), texto })
                    })
                    .take(4)
                    .collect(),
            })
        };
        Some(GaleriaMac {
            tamano: tamano.nombre().into(),
            ajuste: ajuste.nombre().into(),
            portada: match portada {
                Portada::Ninguna => "ninguna".into(),
                Portada::PrimeraImagen => "imagen".into(),
                Portada::Prop(p) => p.0.clone(),
            },
            portadas: ga::propiedades_de_portada(&base)
                .into_iter()
                .map(|p| OpcionMac { id: p.id.0.clone(), nombre: p.nombre.clone() })
                .collect(),
            agrupada: m.prop_columna.is_some(),
            grupos: m
                .columnas
                .iter()
                .map(|c| GrupoDeGaleriaMac {
                    clave: c.clave.clone(),
                    etiqueta: c.etiqueta.clone(),
                    color: c.opcion.as_ref().map(|o| o.color.nombre().to_string()),
                    plegado: c.plegada,
                    tarjetas: c.filas().iter().filter_map(tarjeta).collect(),
                })
                .collect(),
        })
    }

    /// **El Cronograma** de la vista puesta (con la busqueda de `tabla`).
    pub fn cronograma(&self, id: String, locale: String, desfase_min: i32) -> Option<CronogramaMac> {
        use pindesk_bases::interfaz::calendario as cal;
        use pindesk_bases::interfaz::cronograma::{self as cr, EscalaCrono, ModeloCronograma, Renglon};
        use pindesk_bases::modelo::OpcionesVista;
        let zona = zona_de(desfase_min);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let vista = e.vista()?.clone();
        let OpcionesVista::Cronograma { inicio, fin, dependencias, .. } = &vista.opciones else { return None };
        let hoy = cal::hoy(crate::ahora_ms().div_euclid(1000), &zona);
        let mo = ModeloCronograma::construir(&base, &vista.opciones, e.resultado(), e.filas(), &zona, hoy);
        let escala = cr::escala_de(&vista);
        let px = escala.px_por_dia();
        let unidad = cr::unidad_para(px);
        let primero = cal::primer_dia_de_semana(&locale);
        let color = cr::propiedad_de_color(&base, &vista).cloned();
        let titulo = base.titulo().map(|p| p.id.clone());
        let filas = e.filas();
        let dia_mac = |x: &Dia| DiaMac {
            ordinal: x.ordinal(),
            numero: x.dia,
            mes: x.mes,
            anio: x.anio,
            dia_semana: x.dia_de_la_semana(),
            hoy: *x == hoy,
        };
        let renglones = mo
            .renglones
            .iter()
            .map(|r| match r {
                Renglon::Carril { clave, etiqueta, n } => RenglonMac {
                    carril: true,
                    clave: clave.clone(),
                    fila: String::new(),
                    texto: etiqueta.clone(),
                    n: *n as u32,
                    inicio: None,
                    fin: None,
                    hito: false,
                    predecesoras: Vec::new(),
                    incumplida: false,
                    color: None,
                },
                Renglon::Tarea { clave, id, n } => {
                    let x = filas.fila(id);
                    let texto = match titulo.as_ref().and_then(|t| x?.valores.get(t)) {
                        Some(Valor::Texto(t)) => t.trim().to_string(),
                        _ => String::new(),
                    };
                    let c = color.as_ref().and_then(|p| match x?.valores.get(&p.id)? {
                        Valor::Opcion(o) => p.opciones()?.vivas().into_iter().find(|v| v.id == *o).map(|v| v.color.nombre().to_string()),
                        _ => None,
                    });
                    let t = mo.tramos.get(id);
                    RenglonMac {
                        carril: false,
                        clave: clave.clone(),
                        fila: id.0.clone(),
                        texto,
                        n: *n as u32,
                        inicio: t.map(|t| t.inicio.en_dias()),
                        fin: t.map(|t| t.fin_excl.en_dias()),
                        hito: t.is_some_and(|t| t.hito),
                        predecesoras: mo.predecesoras.get(id).map(|v| v.iter().map(|p| p.0.clone()).collect()).unwrap_or_default(),
                        incumplida: mo.incumplidas.get(id).is_some_and(|v| !v.is_empty()),
                        color: c,
                    }
                }
            })
            .collect();
        let (fechas, relaciones) = cr::candidatas(&base, &vista);
        let op = |p: &&pindesk_bases::modelo::Propiedad| OpcionMac { id: p.id.0.clone(), nombre: p.nombre.clone() };
        Some(CronogramaMac {
            inicio: inicio.0.clone(),
            fin: fin.as_ref().map(|p| p.0.clone()),
            dependencias: dependencias.as_ref().map(|p| p.0.clone()),
            escala: match escala {
                EscalaCrono::Dia => "dia",
                EscalaCrono::Semana => "semana",
                EscalaCrono::Mes => "mes",
                EscalaCrono::Trimestre => "trimestre",
            }
            .into(),
            px_por_dia: px,
            desde: mo.desde.ordinal(),
            hasta: mo.hasta.ordinal(),
            hoy: hoy.ordinal(),
            marcas: cr::marcas(mo.desde, mo.hasta, unidad, primero, 400).iter().map(dia_mac).collect(),
            renglones,
            incumplidas: mo.num_incumplidas() as u32,
            fechas: fechas.iter().map(op).collect(),
            relaciones: relaciones.iter().map(op).collect(),
        })
    }

    /// Las fechas de la tarea `fila` (sin fecha: hoy y hito).
    pub fn fechas_de_tarea(&self, id: String, fila: String) -> Option<FechasDeTareaMac> {
        use pindesk_bases::interfaz::cronograma as cr;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let v = e.vista()?.clone();
        let f = e.filas().fila(&IdFila::new(fila))?;
        let fechas = cr::fechas_de(f, &v.opciones);
        let inicio = fechas.as_ref().map_or_else(hoy, |(a, _)| a.fecha);
        let fin = fechas.and_then(|(_, b)| b).map(|b| b.fecha).filter(|b| *b != inicio);
        Some(FechasDeTareaMac { inicio: inicio.ordinal(), fin: fin.map(|x| x.ordinal()) })
    }

    /// **«Aplicar»** los detalles de la tarea: un solo paso de deshacer
    /// (`valores_con_fechas` → `poner_valores`; el fin nunca antes del inicio).
    pub fn poner_fechas_de_tarea(&self, id: String, fila: String, inicio: i64, fin: Option<i64>) -> bool {
        use pindesk_bases::interfaz::cronograma as cr;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(v) = e.vista().cloned() else { return false };
        let fila = IdFila::new(fila);
        let Some(f) = e.filas().fila(&fila) else { return false };
        let cambios: Vec<_> = cr::valores_con_fechas(f, &v.opciones, Dia::de_ordinal(inicio), fin.map(Dia::de_ordinal))
            .into_iter()
            .map(|(p, x)| (fila.clone(), p, x))
            .collect();
        if cambios.is_empty() {
            return true;
        }
        // Un rango en una fecha que no lo admite (sin «Fin» aparte) falla:
        // `RangoNoPermitido`, como en Windows.
        let hecho = e.poner_valores(&cambios);
        if !hecho {
            e.olvidar_error();
        }
        hecho
    }

    /// El Cronograma: la escala («dia», «semana», «mes», «trimestre»), el
    /// «Fin» y el «Depende de» (Windows a441f701). `quitar_*` los deja sin.
    pub fn poner_cronograma(
        &self,
        id: String,
        escala: Option<String>,
        fin: Option<String>,
        quitar_fin: bool,
        dependencias: Option<String>,
        quitar_dependencias: bool,
    ) -> bool {
        use pindesk_bases::interfaz::cronograma::{self as cr, EscalaCrono};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let (Some(base), Some(mut v)) = (e.base().cloned(), e.vista().cloned()) else { return false };
        if let Some(x) = escala {
            let es = match x.as_str() {
                "dia" => EscalaCrono::Dia,
                "semana" => EscalaCrono::Semana,
                "trimestre" => EscalaCrono::Trimestre,
                _ => EscalaCrono::Mes,
            };
            v = cr::con_escala(&v, es);
        }
        if fin.is_some() || quitar_fin {
            v = cr::con_fin(&v, fin.map(IdProp::new));
        }
        if dependencias.is_some() || quitar_dependencias {
            v = cr::con_dependencias(&v, &base, dependencias.map(IdProp::new));
        }
        e.cambiar_vista(v)
    }

    /// La Galeria: el tamano («p», «m», «g»), el ajuste («recortar»,
    /// «encajar») y la portada («ninguna», «imagen» o una propiedad).
    pub fn poner_galeria(&self, id: String, tamano: Option<String>, ajuste: Option<String>, portada: Option<String>) -> bool {
        use pindesk_bases::modelo::{Ajuste, OpcionesVista, Portada, Tamano};
        self.con_vista(&id, |v| {
            if let OpcionesVista::Galeria { portada: p, tamano: t, ajuste: a } = &mut v.opciones {
                if let Some(x) = tamano.as_deref().and_then(Tamano::de_nombre) {
                    *t = x;
                }
                if let Some(x) = ajuste.as_deref().and_then(Ajuste::de_nombre) {
                    *a = x;
                }
                if let Some(x) = portada {
                    *p = match x.as_str() {
                        "ninguna" => Portada::Ninguna,
                        "imagen" => Portada::PrimeraImagen,
                        _ => Portada::Prop(IdProp::new(x)),
                    };
                }
            }
        })
    }

    /// El calendario: la propiedad de fecha y el modo («mes» o «semana»).
    pub fn poner_calendario(&self, id: String, fecha: Option<String>, modo: Option<String>) -> bool {
        use pindesk_bases::modelo::{ModoCal, OpcionesVista};
        self.con_vista(&id, |v| {
            if let OpcionesVista::Calendario { fecha: f, modo: m } = &mut v.opciones {
                if let Some(x) = fecha {
                    *f = IdProp::new(x);
                }
                if let Some(x) = modo.as_deref().and_then(ModoCal::de_nombre) {
                    *m = x;
                }
            }
        })
    }

}

#[uniffi::export]
impl MesaMac {
    /// **Plegar o desplegar** un grupo (`nivel` 0) o subgrupo (1) de la vista.
    pub fn plegar_grupo(&self, id: String, nivel: u8, clave: String) -> bool {
        self.con_vista(&id, |v| {
            let a = if nivel == 0 { v.agrupar.as_mut() } else { v.subagrupar.as_mut() };
            if let Some(a) = a
                && !a.plegados.remove(&clave)
            {
                a.plegados.insert(clave);
            }
        })
    }

    /// **«+ Nueva fila» en un grupo** de la Lista (o del tablero): rellena lo
    /// que fija el grupo y el subgrupo (`interfaz::grupos::valores_de_sitio`).
    pub fn nueva_fila_en(&self, id: String, grupo: String, subgrupo: String, titulo: String) -> bool {
        use pindesk_bases::interfaz::grupos::{Agrupado, valores_de_sitio};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let (Some(base), Some(vista)) = (e.base().cloned(), e.vista().cloned()) else { return false };
        let m = Agrupado::de(&base, &vista, e.resultado(), "", false, &|_| None, None);
        let mut valores = valores_de_sitio(&m, &grupo, &subgrupo);
        if let Some(t) = base.titulo().map(|p| p.id.clone())
            && !titulo.trim().is_empty()
        {
            valores.insert(t, Valor::texto(titulo.trim()));
        }
        e.crear_fila(valores).is_some()
    }

    /// **Importar un archivo** (Windows `conectores.rs`, PT9): CSV, XLSX,
    /// Markdown o la copia completa en JSON. Con `destino` (la coleccion
    /// abierta, si se puede escribir) entra en ella en un solo paso de
    /// deshacer; si no, es una coleccion nueva con el nombre del archivo
    /// (el JSON completo se restaura tal cual). Las columnas van donde las
    /// pone la vista previa del nucleo (por nombre, o nuevas con su tipo).
    pub fn importar(&self, bytes: Vec<u8>, archivo: String, destino: Option<String>, locale: String) -> ImportadoMac {
        use pindesk_bases::conectores::importador::{ErrorDeImportacion, Importador, InformeDeImportacion, PlanDeImportacion, VistaPrevia};
        use pindesk_bases::conectores::{lector_csv, restaurar};
        let mal = |e: &str| ImportadoMac {
            ok: false,
            base: None,
            creadas: 0,
            actualizadas: 0,
            sin_convertir: 0,
            propiedades_nuevas: 0,
            error: Some(e.into()),
        };
        let Ok(leida) = pindesk_proyecto::colecciones::leer(&bytes, &archivo, None, &lector_csv::Opciones::default(), 0) else {
            return mal("col-imp-no-se-lee");
        };
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let destino = destino.map(IdBase::new).filter(|id| {
            !id.es_del_sistema() && d.abrir(&id.0).is_some_and(|e| !e.solo_lectura())
        });
        let base = destino.as_ref().and_then(|id| d.repo.borrow().base(id));
        let previa = VistaPrevia::de(&leida, base.as_ref());
        if leida.coleccion.is_none() && previa.columnas.is_empty() {
            return mal("col-imp-vacia");
        }
        let nombre = std::path::Path::new(&archivo)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(archivo.clone());
        let plan = PlanDeImportacion { destinos: previa.destinos(), clave: None, nombre_base: nombre.clone() };
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let cat = pindesk_store::Catalogo::nuevo(idioma);
        let mut imp = Importador::new(crate::ahora_ms() as u64);
        imp.zona = "+00:00".into();
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", "\u{1}");
        let antes = cat.t_args("col-imp-antes", &a);
        imp.nombre_antes = Box::new(move |n| antes.replace('\u{1}', n));
        imp.nombre_vista = cat.t("col-vista-todos");
        let informe = match (&leida.coleccion, &destino) {
            (Some(c), None) => {
                let r = restaurar::coleccion(&mut *d.repo.borrow_mut(), c, None, Some(&nombre));
                InformeDeImportacion {
                    base: r.base,
                    creadas: r.filas.len(),
                    actualizadas: 0,
                    sin_convertir: Vec::new(),
                    total_sin_convertir: 0,
                    propiedades_nuevas: 0,
                    error: r.error,
                    filas_creadas: r.filas,
                }
            }
            (_, Some(id)) => {
                // A la coleccion abierta: un solo paso de deshacer.
                let filas = d.repo.borrow().filas(id);
                let prep = imp.preparar(&leida, &plan, base.as_ref(), Some(&filas), &mut |_| true);
                let mut inf = prep.informe;
                inf.base = Some(id.clone());
                if inf.ok() && !prep.lote.is_empty() {
                    let e = d.abrir(&id.0).expect("abierta arriba");
                    match e.aplicar(Operacion::Lote { base: id.clone(), ops: prep.lote, etiqueta: "importar".into() }) {
                        Some(a) => inf.filas_creadas = a.creadas,
                        None => {
                            e.olvidar_error();
                            inf.error = Some(ErrorDeImportacion::NoSePudoEscribir);
                        }
                    }
                    e.olvidar_hecho();
                }
                inf
            }
            (None, None) => imp.importar(&mut *d.repo.borrow_mut(), &leida, &plan, None, None, "importar", &mut |_| true),
        };
        let _ = d.repo.borrow_mut().tomar_cambios();
        if let Some(e) = d.estado.as_mut() {
            e.recargar();
        }
        let error = informe.error.as_ref().map(|e| {
            match e {
                ErrorDeImportacion::DemasiadasFilas => "col-imp-err-filas",
                ErrorDeImportacion::DemasiadasColumnas => "col-imp-err-columnas",
                ErrorDeImportacion::SinPermiso => "col-imp-err-permiso",
                ErrorDeImportacion::NoSePudoEscribir => "col-imp-err-escribir",
                ErrorDeImportacion::Vacia => "col-imp-vacia",
                ErrorDeImportacion::Cancelada => "col-exp-error",
            }
            .to_string()
        });
        ImportadoMac {
            ok: informe.ok(),
            base: informe.base.map(|b| b.0),
            creadas: informe.creadas as u32,
            actualizadas: informe.actualizadas as u32,
            sin_convertir: informe.total_sin_convertir as u32,
            propiedades_nuevas: informe.propiedades_nuevas as u32,
            error,
        }
    }

    /// **Exportar › A una tabla del chat**: las celdas de la vista (o de la
    /// coleccion entera) como texto, con la cabecera; la coleccion no cambia.
    pub fn a_tabla(&self, id: String, entera: bool) -> Option<TablaDeColeccionMac> {
        use pindesk_bases::conectores::exportadores::{Alcance, TextoDeCelda};
        use pindesk_bases::conectores::filas_de_fuera::ConvertirEnColeccion;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?;
        let filas = e.filas();
        let a = match e.vista() {
            Some(v) if !entera => Alcance::de_vista(base, v, e.resultado().filas()),
            _ => Alcance::entera(base, filas),
        };
        let valores = ConvertirEnColeccion::a_tabla(base, &a, filas, &TextoDeCelda::new(','));
        let chat = base.dentro_de.as_ref().and_then(|d| d.as_str().strip_prefix("chat:").map(str::to_string));
        Some(TablaDeColeccionMac { chat, nombre: base.nombre.clone(), filas: valores })
    }

    /// **Exportar** (Windows `conectores.rs`, PT9): la vista puesta (sus
    /// filas filtradas y ordenadas y sus columnas visibles) o, con `entera`,
    /// la coleccion entera, a `csv`, `xlsx`, `md` o `json`. `decimal` es el
    /// separador decimal del sistema (el CSV usa `;` si es la coma).
    pub fn exportar(&self, id: String, formato: String, entera: bool, decimal: String) -> Option<ExportadoMac> {
        use pindesk_bases::conectores::exportadores::{Alcance, ExportadorCsv, ExportadorMarkdown, ExportadorXlsx, exportar_json};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?;
        let filas = e.filas();
        let a = match e.vista() {
            Some(v) if !entera => Alcance::de_vista(base, v, e.resultado().filas()),
            _ => Alcance::entera(base, filas),
        };
        let (extension, bytes) = match formato.as_str() {
            "csv" => {
                let sep = ExportadorCsv::separador_para(decimal.chars().next().unwrap_or('.'));
                let mut v = Vec::new();
                ExportadorCsv::new(sep).escribir(base, &a, filas, &mut v).ok()?;
                ("csv", v)
            }
            "xlsx" => ("xlsx", ExportadorXlsx::default().escribir(base, &a, filas)),
            "md" => ("md", ExportadorMarkdown::default().texto(base, &a, filas).into_bytes()),
            "json" => {
                let mut v = Vec::new();
                exportar_json(base, &a, filas, &mut v).ok()?;
                ("json", v)
            }
            _ => return None,
        };
        let nombre = base.nombre.trim();
        Some(ExportadoMac {
            nombre: if nombre.is_empty() { String::new() } else { format!("{nombre}.{extension}") },
            extension: extension.into(),
            bytes,
        })
    }

    /// **«Ver» › Propiedades**: ensenar u ocultar `prop` en la vista.
    pub fn alternar_visible(&self, id: String, prop: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        // La primera vez que se oculta una, la vista pasa a decir cuales.
        if let Some(mut v) = e.vista().cloned()
            && v.visibles.is_empty()
            && let Some(b) = e.base()
        {
            v.visibles = b
                .vivas()
                .into_iter()
                .filter(|p| p.tipo != TipoProp::Titulo)
                .map(|p| ColumnaVisible::de(p.id.clone()))
                .collect();
            if !e.cambiar_vista(v) {
                return false;
            }
        }
        e.alternar_visible(&IdProp::new(prop))
    }

    /// **Una pestana**: pone la vista `vista`.
    pub fn elegir_vista(&self, id: String, vista: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let v = IdVista::new(vista);
        if !e.base().is_some_and(|b| b.vistas_vivas().iter().any(|x| x.id == v)) {
            return false;
        }
        e.elegir_vista(&v);
        true
    }

    /// **«Vista nueva»** de tipo `tipo` (`tabla`, `tablero`…) con `nombre`,
    /// con lo que elige la coleccion por defecto; queda puesta.
    pub fn vista_nueva(&self, id: String, nombre: String, tipo: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(t) = TipoVista::de_nombre(&tipo) else { return false };
        let Some(o) = e.base().and_then(|b| vistas::opciones_por_defecto(t, b, None, None)) else { return false };
        let nombre = if nombre.trim().is_empty() { "Vista".to_string() } else { nombre };
        e.crear_vista(&nombre, t, o, None).is_some()
    }

    /// Renombra la vista `vista`.
    pub fn renombrar_vista(&self, id: String, vista: String, nombre: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        if nombre.trim().is_empty() {
            return false;
        }
        d.abrir(&id).is_some_and(|e| e.renombrar_vista(&IdVista::new(vista), nombre.trim()))
    }

    /// **Cambia el titulo** de la fila `fila` (vacio: sin titulo).
    pub fn poner_titulo(&self, id: String, fila: String, titulo: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(t) = e.base().and_then(|b| b.titulo()).map(|p| p.id.clone()) else { return false };
        let v = (!titulo.trim().is_empty()).then(|| Valor::texto(titulo.trim()));
        e.poner_valor(&IdFila::new(fila), &t, v)
    }

    /// Deshace lo ultimo hecho en la coleccion `id`.
    pub fn deshacer(&self, id: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        d.abrir(&id).is_some_and(|e| e.deshacer())
    }

    /// Rehace lo deshecho en la coleccion `id`.
    pub fn rehacer(&self, id: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        d.abrir(&id).is_some_and(|e| e.rehacer())
    }
}

#[uniffi::export]
impl Nucleo {
    /// **La Mesa sobre el almacen de verdad** de la raiz de datos (Windows
    /// `Mesa::en`): lo hecho se guarda en los chats de coleccion. Sin
    /// identidad de este equipo, la Mesa en memoria de [`MesaMac::nueva`].
    /// Con `locale` (el de Swift) se nombran las colecciones del sistema.
    pub fn mesa(&self, locale: String) -> Arc<MesaMac> {
        mesa_en(self.ruta(), &locale)
    }
}

/// Una barra o un sector del grafico (Windows 12be1010, `Categoria`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BarraMac {
    pub clave: String,
    pub etiqueta: String,
    /// La familia de color (`gris`, `azul`, `verde`...).
    pub color: String,
    /// El valor para dibujar (`None`: sin dato).
    pub valor: Option<f64>,
    /// El valor escrito, como lo da el nucleo.
    pub texto: String,
    /// «12,5» (sin %) si tiene sentido sumar.
    pub porcentaje: Option<String>,
    pub filas: u32,
    pub otros: bool,
}

/// **El grafico listo para pintar** (`pindesk_bases::interfaz::grafico`):
/// Swift Charts solo dibuja lo que sale de aqui.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GraficoMac {
    /// «barras», «columnas» o «anillo».
    pub forma: String,
    /// La propiedad del eje (las categorias).
    pub eje: Option<String>,
    /// La funcion que se usa de verdad (contar si la pedida no tiene numero).
    pub funcion: String,
    /// La propiedad numerica de la funcion.
    pub de: Option<String>,
    pub barras: Vec<BarraMac>,
    pub suma: Option<String>,
    /// Las propiedades que valen de eje y las numericas, para los menus.
    pub ejes: Vec<OpcionMac>,
    pub numericas: Vec<OpcionMac>,
    pub funciones: Vec<String>,
}

/// Lo que hizo **pegar filas**: `celdas` 0 si no habia tabla; con mas de
/// `confirmar` celdas y sin `seguro`, no pega (Swift pregunta antes).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PegadoMac {
    pub celdas: u32,
    pub hecho: bool,
    pub creadas: u32,
    pub cambiadas: u32,
    pub confirmar: bool,
}

/// **Lo que va a una tabla del chat** (Windows `FormatoDeExportar::Tabla`):
/// el chat de la coleccion (si es de un chat), su nombre y las celdas con la
/// cabecera. Swift lo pasa a `Nucleo::crear_tabla_con_filas`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TablaDeColeccionMac {
    pub chat: Option<String>,
    pub nombre: String,
    pub filas: Vec<Vec<String>>,
}

/// Un dia de la Semana.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DiaMac {
    /// Dias desde el 1-ene-1970 (para volver a pedir la semana).
    pub ordinal: i64,
    pub numero: u32,
    pub mes: u32,
    pub anio: i32,
    /// 1 lunes ... 7 domingo.
    pub dia_semana: u32,
    pub hoy: bool,
}

/// Una barra de arriba de la Semana (todo el dia o varios dias).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BarraSemanaMac {
    pub fila: String,
    pub titulo: String,
    pub col0: u32,
    pub col1: u32,
    pub carril: u32,
    pub sigue_antes: bool,
    pub sigue_despues: bool,
}

/// Un bloque con hora en un dia de la Semana (minutos de pared).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BloqueSemanaMac {
    pub fila: String,
    pub titulo: String,
    /// La columna del dia (0..7).
    pub dia: u32,
    pub minuto_desde: u32,
    pub minuto_hasta: u32,
    /// Los que se solapan, en columnas.
    pub columna: u32,
    pub columnas: u32,
}

/// **La vista Semana del calendario** (Windows 8966a6d5, `mesa/semana.rs`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SemanaMac {
    /// La propiedad de fecha (nada: la vista no tiene ninguna valida).
    pub fecha: Option<String>,
    pub fechas: Vec<OpcionMac>,
    /// «mes» o «semana» (la vista Mes sigue en la checklist).
    pub modo: String,
    pub dias: Vec<DiaMac>,
    pub barras: Vec<BarraSemanaMac>,
    /// Las barras que no caben en los tres carriles («+n»).
    pub ocultas: u32,
    pub bloques: Vec<BloqueSemanaMac>,
    /// Donde se abre (Windows 75f9738c): el primer minuto con algo esa
    /// semana, o las 8:00.
    pub primer_minuto: u32,
    pub sin_fecha: u32,
}

/// Un renglon del **Cronograma**: la cabecera de un grupo (`carril`) o una
/// tarea con su tramo en dias (con fraccion) desde el 1-1-1970.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RenglonMac {
    pub carril: bool,
    pub clave: String,
    /// La fila (vacio en un carril).
    pub fila: String,
    /// La etiqueta del carril o el titulo de la tarea.
    pub texto: String,
    pub n: u32,
    pub inicio: Option<f64>,
    pub fin: Option<f64>,
    pub hito: bool,
    /// Las filas de las que depende.
    pub predecesoras: Vec<String>,
    /// Empieza antes de que acabe alguna de ellas.
    pub incumplida: bool,
    /// La familia de color (de la propiedad de color del cronograma).
    pub color: Option<String>,
}

/// **Los detalles de una tarea del cronograma** (Windows 038643c0,
/// `mesa/tarea.rs`): el inicio y el fin (nada: hito) en ordinales de dia.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FechasDeTareaMac {
    pub inicio: i64,
    pub fin: Option<i64>,
}

/// **El Cronograma** (Windows 213187e4, a441f701; `mesa/cronograma.rs`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CronogramaMac {
    pub inicio: String,
    pub fin: Option<String>,
    pub dependencias: Option<String>,
    /// «dia», «semana», «mes» o «trimestre».
    pub escala: String,
    pub px_por_dia: f32,
    pub desde: i64,
    pub hasta: i64,
    pub hoy: i64,
    /// Los dias de las marcas de la cabecera.
    pub marcas: Vec<DiaMac>,
    pub renglones: Vec<RenglonMac>,
    pub incumplidas: u32,
    /// Lo que puede ser el «Fin» (fechas) y el «Depende de» (relaciones).
    pub fechas: Vec<OpcionMac>,
    pub relaciones: Vec<OpcionMac>,
}

/// Un valor de una tarjeta de la Galeria, con el nombre de su propiedad.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ValorDeTarjetaMac {
    pub nombre: String,
    pub texto: String,
}

/// Una tarjeta de la **Galeria**: la portada (la ruta del archivo del chat
/// de la coleccion, imagen o PDF, o un enlace), el codigo, el titulo y hasta
/// cuatro propiedades visibles con valor.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TarjetaMac {
    pub id: String,
    pub codigo: Option<String>,
    pub titulo: String,
    pub portada: Option<String>,
    pub enlace: Option<String>,
    pub valores: Vec<ValorDeTarjetaMac>,
}

/// Un grupo de la Galeria (sin agrupar, uno con clave «»).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GrupoDeGaleriaMac {
    pub clave: String,
    pub etiqueta: String,
    pub color: Option<String>,
    pub plegado: bool,
    pub tarjetas: Vec<TarjetaMac>,
}

/// **La vista Galeria** (Windows fd07781e, 923c56d2, b67a6532).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GaleriaMac {
    /// «p», «m» o «g».
    pub tamano: String,
    /// «recortar» o «encajar».
    pub ajuste: String,
    /// «ninguna», «imagen» (la primera del cuerpo) o el id de una propiedad.
    pub portada: String,
    /// Las propiedades ARCHIVOS que pueden dar portada.
    pub portadas: Vec<OpcionMac>,
    pub agrupada: bool,
    pub grupos: Vec<GrupoDeGaleriaMac>,
}

/// Una semana del Mes: sus dias y sus barras (tambien las de un dia).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SemanaDelMesMac {
    pub dias: Vec<DiaMac>,
    pub barras: Vec<BarraSemanaMac>,
    /// Por columna (0..7), cuantas barras no caben en los carriles.
    pub ocultas: Vec<u32>,
}

/// **La vista Mes del calendario** (Windows fd07781e, `mesa/calendario.rs`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MesMac {
    pub fecha: Option<String>,
    pub fechas: Vec<OpcionMac>,
    pub modo: String,
    pub anio: i32,
    pub mes: u32,
    pub semanas: Vec<SemanaDelMesMac>,
    /// Si las filas se pueden mover de dia (fecha que no es formula...).
    pub movible: bool,
    pub sin_fecha: u32,
}

/// Una fila de la vista **Lista**: el codigo (`partir_codigo`), el titulo y
/// los valores de las propiedades de la derecha ([`ListaMac::mostrar`]).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FilaListaMac {
    pub id: String,
    pub codigo: Option<String>,
    pub titulo: String,
    pub valores: Vec<String>,
}

/// Un subgrupo (carril) de la Lista; sin subagrupar hay uno con clave «».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SubgrupoListaMac {
    pub clave: String,
    pub etiqueta: String,
    pub plegado: bool,
    pub filas: Vec<FilaListaMac>,
}

/// Un grupo de la Lista (la columna de `interfaz::grupos::Agrupado`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GrupoListaMac {
    pub clave: String,
    pub etiqueta: String,
    /// La familia de color si el grupo es una opcion.
    pub color: Option<String>,
    pub total: u32,
    pub plegado: bool,
    pub subgrupos: Vec<SubgrupoListaMac>,
}

/// **La vista Lista** (Windows efa14bd2, `mesa/lista.rs`): grupos y
/// subgrupos plegables con su recuento, y hasta `mostrar` propiedades.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ListaMac {
    pub agrupada: bool,
    pub subagrupada: bool,
    /// Los nombres de las propiedades de la derecha.
    pub mostrar: Vec<String>,
    pub grupos: Vec<GrupoListaMac>,
}

/// Lo que hizo **importar** un archivo (Windows `InformeDeImportacion`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ImportadoMac {
    pub ok: bool,
    /// La coleccion donde quedo (la nueva o la abierta).
    pub base: Option<String>,
    pub creadas: u32,
    pub actualizadas: u32,
    pub sin_convertir: u32,
    pub propiedades_nuevas: u32,
    /// La clave del texto del error (`col-imp-no-se-lee`, `col-imp-vacia`...).
    pub error: Option<String>,
}

/// Un archivo exportado, para el «Guardar como» de Swift.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ExportadoMac {
    /// «Nombre.csv» (sin nombre: solo la extension; Swift pone el suyo).
    pub nombre: String,
    pub extension: String,
    pub bytes: Vec<u8>,
}

/// Una plantilla propia («Mis plantillas»).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlantillaPropiaMac {
    pub id: String,
    pub nombre: String,
    pub icono: Option<String>,
    /// Las filas de ejemplo que lleva.
    pub filas: u32,
}

/// Un **bloque del cuerpo** de la fila (Windows 72ef7c31, `mesa/fila.rs`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BloqueMac {
    pub id: String,
    /// `parrafo`, `titulo1`..`titulo3`, `lista`, `numerada`, `casilla`,
    /// `cita`, `destacado`, `codigo`, `desplegable`, `separador`; o, si no es
    /// de texto, `medio`, `enlace`, `subpagina`, `vista`, `otro`.
    pub estilo: String,
    pub texto: String,
    pub hecha: Option<bool>,
    pub sangria: i32,
    /// El numero de un elemento de lista numerada.
    pub numero: Option<u32>,
    /// Un plegable con hijos.
    pub con_hijos: bool,
    /// Los hilos de comentario abiertos del bloque (Windows 26689aeb).
    pub comentarios: u32,
}

#[uniffi::export]
impl MesaMac {
    /// **Lo escrito en una propiedad** de la fila (convertido a su tipo;
    /// vacio la vacia). Un paso de deshacer.
    pub fn poner_valor_de_fila(&self, id: String, fila: String, prop: String, texto: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(p) = e.base().and_then(|b| b.propiedad(&IdProp::new(prop.clone()))).cloned() else { return false };
        let Some(v) = e.valor_de_texto(&p, &texto) else { return false };
        let hecho = e.poner_valor(&IdFila::new(fila), &p.id, v);
        if !hecho {
            e.olvidar_error();
        }
        hecho
    }

    /// Las opciones puestas de una seleccion o estado (la primera) o de un
    /// multi (todas); ninguna la vacia.
    pub fn poner_opciones_de_fila(&self, id: String, fila: String, prop: String, opciones: Vec<String>) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let Some(p) = e.base().and_then(|b| b.propiedad(&IdProp::new(prop))).cloned() else { return false };
        let v = match p.tipo {
            _ if opciones.is_empty() => None,
            TipoProp::Multi => Some(Valor::Opciones(opciones.into_iter().map(IdOpcion::new).collect())),
            TipoProp::Seleccion | TipoProp::Estado => Some(Valor::Opcion(IdOpcion::new(opciones[0].clone()))),
            _ => return false,
        };
        let hecho = e.poner_valor(&IdFila::new(fila), &p.id, v);
        if !hecho {
            e.olvidar_error();
        }
        hecho
    }

    /// **Lo que cambio en las bases sin pasar por la abierta** (Windows
    /// 5f723fa8, `Mesa::atender_cambios`): la sincronizacion, otra ventana,
    /// una fila hecha en otra base. Si es de la abierta o de una de la que
    /// lee (relaciones, rollups), se vuelve a consultar. Devuelve si habia
    /// algo.
    pub fn atender_cambios(&self) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let cambios = d.repo.borrow_mut().tomar_cambios();
        if cambios.is_empty() {
            return false;
        }
        if let Some(e) = d.estado.as_mut() {
            e.escuchar(&cambios);
        }
        true
    }

    /// La relacion de la celda `prop` de `fila`; nada si no lo es.
    pub fn relacion_de_celda(&self, id: String, fila: String, prop: String) -> Option<RelacionDeCeldaMac> {
        use pindesk_bases::modelo::ConfigProp;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let p = e.base()?.propiedad(&IdProp::new(prop))?.clone();
        let ConfigProp::Relacion { destino, varias, .. } = &p.config else { return None };
        let puestas = match e.filas().fila(&IdFila::new(fila)).and_then(|f| f.valores.get(&p.id)) {
            Some(Valor::Relacion(l)) => l.iter().map(|f| f.0.clone()).collect(),
            _ => Vec::new(),
        };
        Some(RelacionDeCeldaMac { destino: destino.0.clone(), varias: *varias, puestas })
    }

    /// Pone las `filas` de la otra base en la relacion (ninguna: la vacia);
    /// un paso de deshacer.
    pub fn poner_relacion(&self, id: String, fila: String, prop: String, filas: Vec<String>) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let v = (!filas.is_empty()).then(|| Valor::Relacion(filas.into_iter().map(IdFila::new).collect()));
        let hecho = e.poner_valor(&IdFila::new(fila), &IdProp::new(prop), v);
        if !hecho {
            e.olvidar_error();
        }
        hecho
    }

    /// **La fuente de una formula** guardada (vacia si no lo es).
    pub fn fuente_de_formula(&self, id: String, prop: String) -> String {
        use pindesk_bases::modelo::ConfigProp;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return String::new() };
        match e.base().and_then(|b| b.propiedad(&IdProp::new(prop))).map(|p| &p.config) {
            Some(ConfigProp::Formula { fuente }) => fuente.clone(),
            _ => String::new(),
        }
    }

    /// **El error de una formula** mientras se escribe (Windows 5f723fa8,
    /// el campo con el error del compilador debajo): `None` si compila.
    /// `prop`: la editada (nada, una nueva).
    pub fn comprobar_formula(&self, id: String, prop: Option<String>, fuente: String, locale: String) -> Option<String> {
        use pindesk_bases::formulas::MotorDeFormulas;
        use pindesk_bases::modelo::{ConfigProp, Orden, Propiedad};
        if fuente.trim().is_empty() {
            return None;
        }
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let motor = MotorDeFormulas::new(
            pindesk_store::textos_formato::formateador_para(idioma),
            Arc::new(pindesk_store::textos_formulas::TextosDeFormulasFluent::nuevo(idioma)),
        );
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let mut p = match prop.and_then(|x| base.propiedad(&IdProp::new(x)).cloned()) {
            Some(p) => p,
            None => Propiedad::nueva(IdProp::new("~formula~"), "", TipoProp::Formula, ConfigProp::Formula { fuente: String::new() }, Orden::new("z")),
        };
        p.tipo = TipoProp::Formula;
        p.config = ConfigProp::Formula { fuente };
        e.comprobar(&motor, &p).err().map(|x| x.mensaje)
    }

    /// **Lo que ofrece el editor de propiedad** para una relacion o un
    /// rollup (Windows 5f723fa8). `prop`: la editada (nada, una nueva);
    /// `elegido`: lo que se va eligiendo (manda sobre lo guardado).
    pub fn opciones_de_relacion(&self, id: String, prop: Option<String>, elegido: Option<EnlaceDePropiedadMac>, locale: String) -> Option<OpcionesDeRelacionMac> {
        use pindesk_bases::interfaz::editor_de_relaciones as rel;
        use pindesk_bases::modelo::ConfigProp;
        let cat = catalogo(&locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let repo = e.repo().clone();
        let repo = repo.borrow();
        let guardada = prop.as_ref().and_then(|p| base.propiedad(&IdProp::new(p.clone())));
        let op = |id: &str, nombre: String| OpcionMac { id: id.to_string(), nombre };
        // Las bases: ni las de la papelera ni las del sistema; esta primero.
        let mut bases = vec![op(&base.id.0, cat.t("col-rel-esta-base"))];
        for b in repo.bases() {
            if b.id != base.id && !b.id.es_del_sistema() && b.en_papelera.is_none() {
                bases.push(op(&b.id.0, b.nombre.clone()));
            }
        }
        let se_elige_la_base = guardada.is_none_or(|p| p.tipo != TipoProp::Relacion);
        let destino = elegido.as_ref().and_then(|x| x.destino.clone()).filter(|_| se_elige_la_base).or_else(|| match guardada.map(|p| &p.config) {
            Some(ConfigProp::Relacion { destino, .. }) => Some(destino.0.clone()),
            _ => None,
        });
        let relaciones: Vec<OpcionMac> = rel::relaciones(&base).into_iter().map(|p| op(&p.id.0, p.nombre.clone())).collect();
        let (mut relacion, mut propiedad, mut funcion) = match guardada.map(|p| &p.config) {
            Some(ConfigProp::Resumen { relacion, propiedad, funcion, .. }) => (Some(relacion.0.clone()), propiedad.as_ref().map(|p| p.0.clone()), Some(*funcion)),
            _ => (None, None, None),
        };
        if let Some(x) = &elegido {
            if x.relacion.is_some() && x.relacion != relacion {
                relacion = x.relacion.clone();
                propiedad = None;
                funcion = None;
            }
            if x.propiedad != propiedad && (x.propiedad.is_some() || x.relacion.is_some()) {
                propiedad = x.propiedad.clone();
            }
            if let Some(f) = x.funcion.as_deref().and_then(pindesk_bases::modelo::FuncionResumen::de_nombre) {
                funcion = Some(f);
            }
        }
        let relacion = relacion.or_else(|| relaciones.first().map(|r| r.id.clone()));
        let otra = relacion.as_ref().and_then(|r| match base.propiedad(&IdProp::new(r.clone())).map(|p| &p.config) {
            Some(ConfigProp::Relacion { destino, .. }) => repo.base(destino),
            _ => None,
        });
        let propiedades: Vec<OpcionMac> = otra.as_ref().map(|o| rel::resumibles(o).into_iter().map(|p| op(&p.id.0, p.nombre.clone())).collect()).unwrap_or_default();
        let tipo = propiedad.as_ref().and_then(|p| otra.as_ref()?.propiedad(&IdProp::new(p.clone())).map(|p| p.tipo));
        let validas = rel::funciones(tipo);
        let funcion = funcion.filter(|f| validas.contains(f)).or_else(|| validas.first().copied());
        Some(OpcionesDeRelacionMac {
            bases,
            se_elige_la_base,
            destino,
            relaciones,
            relacion,
            propiedades,
            propiedad,
            funciones: validas.iter().map(|f| op(f.nombre(), cat.t(clave_de_funcion(*f)))).collect(),
            funcion: funcion.map(|f| f.nombre().to_string()),
        })
    }

    /// **Pulsar un botón** (Windows 045e1991, `mesa/boton.rs`) de la fila,
    /// en la tabla o en su página: un solo paso de deshacer aunque escriba en
    /// otra base; si se configuró, primero se pregunta (`confirmado`). Un
    /// doble clic cuenta una vez.
    pub fn pulsar_boton(&self, id: String, fila: String, prop: String, confirmado: bool, locale: String) -> PulsadoMac {
        use pindesk_bases::interfaz::estado::Pulsado;
        let cat = catalogo(&locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let nada = PulsadoMac { que: "nada".into(), texto: None, boton: None, enlaces: Vec::new() };
        let Some(e) = d.abrir(&id) else { return nada };
        match e.pulsar_boton(&IdFila::new(fila), &IdProp::new(prop), confirmado) {
            Pulsado::Nada => nada,
            Pulsado::NoSePuede(f) => {
                let mut t = format!("{}: {}", cat.t("col-boton-nada"), cat.t(clave_de_motivo(f.motivo)));
                if let Some(n) = f.nombre.as_ref().filter(|n| !n.trim().is_empty()) {
                    t.push_str(&format!(" ({n})"));
                }
                PulsadoMac { que: "no".into(), texto: Some(t), ..nada }
            }
            Pulsado::Preguntar { boton, titulo } => {
                let texto = if titulo.trim().is_empty() {
                    cat.t("col-boton-pregunta")
                } else {
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("d1", titulo);
                    cat.t_args("col-boton-pregunta-en", &a)
                };
                PulsadoMac { que: "preguntar".into(), texto: Some(texto), boton: Some(boton), enlaces: Vec::new() }
            }
            Pulsado::Fallo => {
                e.olvidar_error();
                PulsadoMac { que: "fallo".into(), ..nada }
            }
            Pulsado::Hecho(enlaces) => PulsadoMac { que: "hecho".into(), texto: None, boton: None, enlaces },
        }
    }

    pub fn poner_casilla_de_fila(&self, id: String, fila: String, prop: String, valor: bool) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        e.poner_valor(&IdFila::new(fila), &IdProp::new(prop), Some(Valor::Casilla(valor)))
    }

    /// **«Pegar un enlace»** en una propiedad de archivos (Windows eb5e36ec,
    /// `adjuntar.rs`): el primer enlace de `texto` (sin espacios) se añade a
    /// los archivos de la celda. El aviso: añadido, ya estaba o no hay enlace;
    /// `None` si no se pudo escribir.
    pub fn pegar_enlace_en_fila(&self, id: String, fila: String, prop: String, texto: String, locale: String) -> Option<String> {
        use pindesk_bases::interfaz::enlaces::{self, AEnlazar, PropiedadNueva};
        let cat = catalogo(&locale);
        let s = texto.trim();
        let Some(u) = (!s.is_empty() && !s.contains(char::is_whitespace)).then(|| pindesk_proyecto::cuaderno::primer_enlace(s)).flatten()
        else {
            return Some(cat.t("mesa-win-sin-enlace"));
        };
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let b = e.base()?.clone();
        let prop = IdProp::new(prop);
        if b.propiedad(&prop).is_none_or(|p| p.tipo != TipoProp::Archivos) {
            return None;
        }
        let f = e.filas().fila(&IdFila::new(fila))?.clone();
        let nueva = PropiedadNueva { nombre: cat.t("mesa-b-prop-archivos"), id: prop.clone() };
        let l = [AEnlazar { nombre: u.clone(), archivo: pindesk_bases::modelo::RefArchivo::Enlace(u) }];
        let Some(pindesk_bases::servicios::Operacion::PonerValor { v, .. }) = enlaces::enlazar(&b, &f, &l, Some(&prop), &nueva) else {
            return Some(cat.t("mesa-b-ya-estaban"));
        };
        if !e.poner_valor(&f.id, &prop, v) {
            e.olvidar_error();
            return None;
        }
        let titulo = enlaces::titulo_de_fila(&b, &f);
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", 1_i64);
        a.set("d2", if titulo.trim().is_empty() { cat.t("col-sin-nombre") } else { titulo });
        Some(cat.t_args("mesa-anadidos-a", &a))
    }
}

/// Una propiedad de la fila abierta, con su valor y lo que hace falta para
/// editarla (Windows 72ef7c31: el mismo editor que la celda).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PropiedadDeFilaMac {
    pub prop: String,
    pub nombre: String,
    /// El tipo en disco (`texto`, `numero`, `seleccion`, `casilla`...).
    pub tipo: String,
    /// El valor como se ve.
    pub texto: String,
    /// El texto que se edita (el del editor de una linea).
    pub para_editar: String,
    /// Las opciones vivas de una seleccion, estado o multi, y las puestas.
    pub opciones: Vec<OpcionMac>,
    pub elegidas: Vec<String>,
    pub casilla: Option<bool>,
    /// Calculada, archivos, relacion o persona: aqui solo se ve.
    pub solo_ver: bool,
}

/// **La fila como documento**: el titulo, las propiedades con su valor, el
/// cuerpo y las filas vecinas (en el orden de la vista).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DocumentoMac {
    pub fila: String,
    pub titulo: String,
    pub propiedades: Vec<PropiedadDeFilaMac>,
    pub bloques: Vec<BloqueMac>,
    pub anterior: Option<String>,
    pub siguiente: Option<String>,
    pub solo_lectura: bool,
    /// Se pueden comentar sus bloques (no en las colecciones del sistema
    /// ni en la Mesa de prueba).
    pub se_comenta: bool,
}

use pindesk_bases::modelo::{Bloque, ClaseBloque, EstiloTexto, IdBloque};

const ESTILOS_DE_BLOQUE: [(EstiloTexto, bool, &str); 12] = [
    (EstiloTexto::Parrafo, false, "parrafo"),
    (EstiloTexto::Titulo1, false, "titulo1"),
    (EstiloTexto::Titulo2, false, "titulo2"),
    (EstiloTexto::Titulo3, false, "titulo3"),
    (EstiloTexto::Lista, false, "lista"),
    (EstiloTexto::Numerada, false, "numerada"),
    (EstiloTexto::Casilla, false, "casilla"),
    (EstiloTexto::Cita, false, "cita"),
    (EstiloTexto::Cita, true, "destacado"),
    (EstiloTexto::Codigo, false, "codigo"),
    (EstiloTexto::Desplegable, false, "desplegable"),
    (EstiloTexto::Separador, false, "separador"),
];

/// Los estilos de bloque de texto, en el orden de «Convertir en».
#[uniffi::export]
pub fn estilos_de_bloque() -> Vec<String> {
    ESTILOS_DE_BLOQUE.iter().map(|(_, _, c)| c.to_string()).collect()
}

fn estilo_de_clave(c: &str) -> Option<(EstiloTexto, bool)> {
    ESTILOS_DE_BLOQUE.iter().find(|(_, _, k)| *k == c).map(|(e, a, _)| (*e, *a))
}

fn clave_de_bloque(b: &Bloque) -> &'static str {
    use pindesk_bases::interfaz::cuerpo;
    match &b.clase {
        ClaseBloque::Texto { estilo, .. } => {
            let aviso = *estilo == EstiloTexto::Cita && cuerpo::aviso_de(b).is_some();
            ESTILOS_DE_BLOQUE
                .iter()
                .find(|(e, a, _)| e == estilo && *a == aviso)
                .map_or("parrafo", |(_, _, k)| k)
        }
        ClaseBloque::Medio { modo: pindesk_bases::modelo::ModoMedio::Imagen, .. } => "imagen",
        ClaseBloque::Medio { .. } => "medio",
        ClaseBloque::Enlace { .. } => "enlace",
        ClaseBloque::Subpagina { .. } => "subpagina",
        ClaseBloque::VistaEnlazada { .. } => "vista",
        ClaseBloque::Desconocido { .. } => "otro",
    }
}

#[uniffi::export]
impl MesaMac {
    /// **La fila `fila` como documento**.
    pub fn documento(&self, id: String, fila: String) -> Option<DocumentoMac> {
        use pindesk_bases::interfaz::cuerpo;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let base = e.base()?.clone();
        let f = e.filas().fila(&IdFila::new(fila.clone()))?.clone();
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let titulo = base
            .titulo()
            .and_then(|p| f.valores.get(&p.id).map(|v| conversion::texto(p, v, &ctx)))
            .unwrap_or_default();
        let propiedades = base
            .propiedades
            .iter()
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .map(|p| {
                let v = f.valores.get(&p.id);
                PropiedadDeFilaMac {
                    prop: p.id.0.clone(),
                    nombre: p.nombre.clone(),
                    tipo: p.tipo.nombre().into(),
                    // Un boton no tiene valor: su texto (Windows 045e1991).
                    texto: if p.tipo == TipoProp::Boton {
                        pindesk_bases::botones::texto_del_boton(p).to_string()
                    } else {
                        v.map(|v| conversion::texto(p, v, &ctx)).unwrap_or_default()
                    },
                    para_editar: e.texto_para_editar(p, v),
                    opciones: p
                        .opciones()
                        .map(|o| o.vivas().into_iter().map(|x| OpcionMac { id: x.id.0.clone(), nombre: x.nombre.clone() }).collect())
                        .unwrap_or_default(),
                    elegidas: match v {
                        Some(Valor::Opcion(o)) => vec![o.0.clone()],
                        Some(Valor::Opciones(os)) => os.iter().map(|o| o.0.clone()).collect(),
                        _ => Vec::new(),
                    },
                    casilla: (p.tipo == TipoProp::Casilla).then(|| matches!(v, Some(Valor::Casilla(true)))),
                    solo_ver: p.tipo.es_de_solo_lectura()
                        || matches!(p.tipo, TipoProp::Archivos | TipoProp::Relacion | TipoProp::Persona),
                }
            })
            .collect();
        let vis = cuerpo::visibles(&cuerpo::ordenado(f.cuerpo.clone()));
        let fichero = comentarios::fichero(&d, &id, &fila);
        let abiertos = fichero.as_deref().map(comentarios::abiertos_por_bloque).unwrap_or_default();
        let e = d.abrir(&id)?;
        let bloques = vis
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let estilo = clave_de_bloque(b);
                BloqueMac {
                    id: b.id.0.clone(),
                    estilo: estilo.into(),
                    texto: match &b.clase {
                        ClaseBloque::Medio { pie, .. } => pie.clone().unwrap_or_default(),
                        ClaseBloque::Enlace { url } => url.clone(),
                        _ => cuerpo::texto_de(b),
                    },
                    hecha: match &b.clase {
                        ClaseBloque::Texto { hecha, .. } => *hecha,
                        _ => None,
                    },
                    sangria: b.sangria.max(0),
                    numero: (estilo == "numerada").then(|| cuerpo::numero_de_lista(&vis, i) as u32),
                    con_hijos: cuerpo::fin_de_hijos(&vis, i) > i,
                    comentarios: abiertos.get(&b.id.0).copied().unwrap_or(0) as u32,
                }
            })
            .collect();
        let orden: Vec<String> = e.resultado().filas().iter().map(|x| x.0.clone()).collect();
        let i = orden.iter().position(|x| *x == fila);
        Some(DocumentoMac {
            fila,
            titulo,
            propiedades,
            bloques,
            anterior: i.and_then(|i| i.checked_sub(1)).and_then(|j| orden.get(j).cloned()),
            siguiente: i.and_then(|i| orden.get(i + 1).cloned()),
            solo_lectura: e.solo_lectura(),
            se_comenta: fichero.is_some(),
        })
    }

    /// **Lo escrito en un bloque**; `seguir` (Intro) abre uno nuevo debajo
    /// (una lista sigue siendo lista; una vacia vuelve a parrafo). Devuelve
    /// el bloque que queda para escribir.
    pub fn escribir_bloque(&self, id: String, fila: String, bloque: String, texto: String, seguir: bool) -> Option<String> {
        use pindesk_bases::interfaz::cuerpo;
        use pindesk_bases::servicios::CambioBloque;
        self.con_cuerpo(&id, &fila, |cuerpo_, azar| {
            let b = cuerpo_.iter().find(|b| b.id.0 == bloque)?.clone();
            let estilo = match &b.clase {
                ClaseBloque::Texto { estilo, .. } => Some(*estilo),
                _ => None,
            };
            let sigue_lista =
                matches!(estilo, Some(EstiloTexto::Lista | EstiloTexto::Numerada | EstiloTexto::Casilla));
            if seguir && texto.is_empty() && sigue_lista {
                return Some((vec![CambioBloque::Poner(cuerpo::con_estilo(&b, EstiloTexto::Parrafo, false))], Some(bloque.clone())));
            }
            let mut cambios = Vec::new();
            if cuerpo::texto_de(&b) != texto {
                cambios.push(CambioBloque::Poner(cuerpo::con_texto(&b, &texto)));
            }
            let mut sigue = Some(bloque.clone());
            if seguir {
                let con_cambio = cuerpo::aplicar(cuerpo_, &cambios);
                let e = if sigue_lista { estilo.unwrap_or(EstiloTexto::Parrafo) } else { EstiloTexto::Parrafo };
                let n = cuerpo::nuevo_texto(&con_cambio, Some(&b.id), e, azar, "", false);
                sigue = Some(n.id.0.clone());
                cambios.push(CambioBloque::Poner(n));
            }
            Some((cambios, sigue))
        })
        .flatten()
    }

    /// **Un bloque nuevo** de `estilo` detras de `tras` (nada: al principio).
    pub fn bloque_nuevo(&self, id: String, fila: String, tras: Option<String>, estilo: String) -> Option<String> {
        use pindesk_bases::interfaz::cuerpo;
        use pindesk_bases::servicios::CambioBloque;
        let (e, aviso) = estilo_de_clave(&estilo).unwrap_or((EstiloTexto::Parrafo, false));
        self.con_cuerpo(&id, &fila, |cuerpo_, azar| {
            let n = cuerpo::nuevo_texto(cuerpo_, tras.map(IdBloque::new).as_ref(), e, azar, "", aviso);
            let nid = n.id.0.clone();
            Some((vec![CambioBloque::Poner(n)], Some(nid)))
        })
        .flatten()
    }

    /// **«Vista de otra base de datos»** (Windows 43ae2041): un bloque de
    /// vista enlazada a `destino`, con su primera vista y el filtro
    /// sugerido. Como mucho diez por página.
    pub fn insertar_vista_enlazada(&self, id: String, fila: String, tras: Option<String>, destino: String) -> Option<String> {
        use pindesk_bases::interfaz::enlazada as enl;
        use pindesk_bases::servicios::CambioBloque;
        let destino = {
            let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let b = d.repo.borrow().base(&IdBase::new(destino))?;
            b
        };
        let contenedor = IdBase::new(id.clone());
        self.con_cuerpo(&id, &fila, |cuerpo_, azar| {
            if !enl::cabe_otra(cuerpo_) {
                return None;
            }
            let n = enl::bloque_nuevo(cuerpo_, tras.map(IdBloque::new).as_ref(), &destino, Some(&contenedor), azar);
            let nid = n.id.0.clone();
            Some((vec![CambioBloque::Poner(n)], Some(nid)))
        })
        .flatten()
    }

    /// **«Ver todas»** de una vista enlazada (Windows 58b4a3ea): el id con
    /// que se abre su coleccion sobre la vista prestada del bloque.
    pub fn ver_todas(&self, id: String, fila: String, bloque: String) -> Option<String> {
        use pindesk_bases::interfaz::enlazada as enl;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let b = {
            let e = d.abrir(&id)?;
            let f = e.filas().fila(&IdFila::new(fila))?;
            f.cuerpo.iter().find(|b| b.id.0 == bloque)?.clone()
        };
        let ClaseBloque::VistaEnlazada { base, vista, propia, filtro_extra, .. } = &b.clase else { return None };
        let destino = d.repo.borrow().base(base)?;
        let v = enl::vista_de(&destino, vista.as_ref(), propia.as_deref())?;
        let filtro = enl::combinar(v.filtro.as_ref(), filtro_extra.as_ref());
        d.prestada = Some(pindesk_bases::modelo::Vista { filtro, ..v });
        d.estado = None;
        d.clave.clear();
        Some(format!("{MODO_PRESTADA}{}", base.0))
    }

    /// **«Editar el filtro»** de una vista enlazada (Windows d1376211): la
    /// coleccion de origen sobre la vista prestada con solo el filtro extra
    /// del bloque; `guardar_filtro_de_enlazada` lo devuelve al bloque.
    pub fn editar_filtro_de_enlazada(&self, id: String, fila: String, bloque: String) -> Option<String> {
        use pindesk_bases::interfaz::enlazada as enl;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let b = {
            let e = d.abrir(&id)?;
            let f = e.filas().fila(&IdFila::new(fila.clone()))?;
            f.cuerpo.iter().find(|b| b.id.0 == bloque)?.clone()
        };
        let ClaseBloque::VistaEnlazada { base, vista, propia, filtro_extra, .. } = &b.clase else { return None };
        let destino = d.repo.borrow().base(base)?;
        let v = enl::vista_de(&destino, vista.as_ref(), propia.as_deref())?;
        d.prestada = Some(pindesk_bases::modelo::Vista { filtro: filtro_extra.clone(), ..v });
        d.filtro_de = Some((id, fila, bloque));
        d.estado = None;
        d.clave.clear();
        Some(format!("{MODO_PRESTADA}{}", base.0))
    }

    /// Al volver de «Editar el filtro»: lo puesto en la vista prestada pasa
    /// a ser el filtro extra del bloque (un paso de deshacer del documento).
    pub fn guardar_filtro_de_enlazada(&self) -> bool {
        use pindesk_bases::servicios::CambioBloque;
        let (id, fila, bloque, filtro) = {
            let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let Some((id, fila, bloque)) = d.filtro_de.take() else { return false };
            let filtro = if d.clave.starts_with(MODO_PRESTADA) {
                d.estado.as_ref().and_then(|e| e.vista().map(|v| v.filtro.clone()))
            } else {
                None
            };
            let Some(filtro) = filtro else { return false };
            (id, fila, bloque, filtro)
        };
        self.con_cuerpo(&id, &fila, |cuerpo_, _| {
            let mut b = cuerpo_.iter().find(|b| b.id.0 == bloque)?.clone();
            let ClaseBloque::VistaEnlazada { filtro_extra, .. } = &mut b.clase else { return None };
            *filtro_extra = filtro;
            Some((vec![CambioBloque::Poner(b)], ()))
        })
        .is_some()
    }

    /// **Las opciones de una vista enlazada** (Windows 43ae2041): `vista:<id>`
    /// («Cambiar vista») o `alto:<3|5|10>`. Quitarla es `accion_de_bloque`
    /// con `borrar` (la base no se toca). Un paso de deshacer.
    pub fn opcion_de_enlazada(&self, id: String, fila: String, bloque: String, opcion: String) -> bool {
        use pindesk_bases::interfaz::enlazada as enl;
        use pindesk_bases::servicios::CambioBloque;
        self.con_cuerpo(&id, &fila, |cuerpo_, _| {
            let mut b = cuerpo_.iter().find(|b| b.id.0 == bloque)?.clone();
            let ClaseBloque::VistaEnlazada { vista, propia, alto, .. } = &mut b.clase else { return None };
            if let Some(v) = opcion.strip_prefix("vista:") {
                *vista = Some(IdVista::new(v.to_string()));
                *propia = None;
            } else if let Some(a) = opcion.strip_prefix("alto:") {
                let a: i32 = a.parse().ok()?;
                if !enl::ALTOS.contains(&a) {
                    return None;
                }
                *alto = a;
            } else {
                return None;
            }
            Some((vec![CambioBloque::Poner(b)], ()))
        })
        .is_some()
    }

    /// **Lo del menu de un bloque**: `convertir:<estilo>`, `sangrar`,
    /// `quitar-sangria`, `subir`, `bajar`, `duplicar`, `borrar`, `marcar`,
    /// `desmarcar`; o `antes:<bloque>`/`al-final` para moverlo (con sus
    /// hijos) al soltarlo. Un paso de deshacer.
    pub fn accion_de_bloque(&self, id: String, fila: String, bloque: String, accion: String) -> bool {
        use pindesk_bases::interfaz::cuerpo;
        use pindesk_bases::servicios::CambioBloque;
        self.con_cuerpo(&id, &fila, |cuerpo_, azar| {
            let bid = IdBloque::new(bloque.clone());
            let b = cuerpo_.iter().find(|b| b.id == bid)?.clone();
            let cambios = match accion.as_str() {
                "sangrar" => cuerpo::sangrar(cuerpo_, &bid, 1),
                "quitar-sangria" => cuerpo::sangrar(cuerpo_, &bid, -1),
                "subir" => cuerpo::mover(cuerpo_, &bid, true),
                "bajar" => cuerpo::mover(cuerpo_, &bid, false),
                "duplicar" => cuerpo::duplicar(cuerpo_, &bid, azar),
                "borrar" => cuerpo::quitar(cuerpo_, &bid),
                "marcar" => vec![CambioBloque::Poner(cuerpo::con_hecha(&b, true))],
                "desmarcar" => vec![CambioBloque::Poner(cuerpo::con_hecha(&b, false))],
                "al-final" => cuerpo::mover_antes_de(cuerpo_, &bid, None),
                a => {
                    if let Some(antes) = a.strip_prefix("antes:") {
                        cuerpo::mover_antes_de(cuerpo_, &bid, Some(&IdBloque::new(antes)))
                    } else {
                        let (e, aviso) = estilo_de_clave(a.strip_prefix("convertir:")?)?;
                        vec![CambioBloque::Poner(cuerpo::con_estilo(&b, e, aviso))]
                    }
                }
            };
            Some((cambios, ()))
        })
        .is_some()
    }

    /// **«Copiar como texto»**: el titulo, las propiedades con valor y el
    /// cuerpo en Markdown.
    pub fn fila_como_texto(&self, id: String, fila: String) -> Option<String> {
        let doc = self.documento(id, fila)?;
        let mut s = format!("# {}\n\n", doc.titulo);
        for p in &doc.propiedades {
            if !p.texto.trim().is_empty() {
                s.push_str(&format!("{}: {}\n", p.nombre, p.texto));
            }
        }
        if !doc.bloques.is_empty() {
            s.push('\n');
        }
        for b in &doc.bloques {
            let t = &b.texto;
            let linea = match b.estilo.as_str() {
                "titulo1" => format!("# {t}"),
                "titulo2" => format!("## {t}"),
                "titulo3" => format!("### {t}"),
                "lista" | "desplegable" => format!("- {t}"),
                "numerada" => format!("{}. {t}", b.numero.unwrap_or(1)),
                "casilla" => format!("- [{}] {t}", if b.hecha == Some(true) { "x" } else { " " }),
                "cita" | "destacado" => format!("> {t}"),
                "codigo" => format!("```\n{t}\n```"),
                "separador" => "---".into(),
                _ => t.clone(),
            };
            if !linea.is_empty() {
                s.push_str(&"  ".repeat(b.sangria as usize));
                s.push_str(&linea);
            }
            s.push('\n');
        }
        Some(s)
    }
}

impl MesaMac {
    /// Calcula los cambios del cuerpo de `fila` y los aplica en un paso.
    /// `Some(lo que devuelve f)` si se aplico (o no habia nada que cambiar).
    fn con_cuerpo<T>(
        &self,
        id: &str,
        fila: &str,
        f: impl FnOnce(&[Bloque], &mut pindesk_bases::repositorio::Azar) -> Option<(Vec<pindesk_bases::servicios::CambioBloque>, T)>,
    ) -> Option<T> {
        use pindesk_bases::interfaz::cuerpo;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(id)?;
        if e.solo_lectura() {
            return None;
        }
        let fid = IdFila::new(fila);
        let cuerpo_ = cuerpo::ordenado(e.filas().fila(&fid)?.cuerpo.clone());
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let (cambios, r) = f(&cuerpo_, &mut azar)?;
        if cambios.is_empty() || e.editar_bloques(&fid, cambios) {
            Some(r)
        } else {
            e.olvidar_error();
            None
        }
    }
}

/// Una respuesta en un hilo de comentario.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RespuestaMac {
    pub autor: String,
    pub cuando: i64,
    pub texto: String,
}

/// Un hilo de comentario de un bloque (Windows 26689aeb).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HiloMac {
    pub id: String,
    pub autor: String,
    pub cuando: i64,
    pub texto: String,
    pub resuelto: bool,
    pub respuestas: Vec<RespuestaMac>,
}

/// Los comentarios de un bloque; `ilegible`: el fichero esta pero no se
/// entiende, y no se escribe encima (se perderian).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ComentariosDeBloqueMac {
    pub hilos: Vec<HiloMac>,
    pub ilegible: bool,
}

#[uniffi::export]
impl MesaMac {
    pub fn comentarios_de_bloque(&self, id: String, fila: String, bloque: String) -> ComentariosDeBloqueMac {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(f) = comentarios::fichero(&d, &id, &fila) else {
            return ComentariosDeBloqueMac { hilos: Vec::new(), ilegible: false };
        };
        match comentarios::leer(&f) {
            Err(_) => ComentariosDeBloqueMac { hilos: Vec::new(), ilegible: true },
            Ok(c) => ComentariosDeBloqueMac {
                hilos: c
                    .comentarios
                    .iter()
                    .filter(|h| comentarios::bloque_de(h) == Some(bloque.as_str()))
                    .map(|h| HiloMac {
                        id: h.id.clone(),
                        autor: h.autor.clone(),
                        cuando: h.cuando,
                        texto: h.texto.clone(),
                        resuelto: h.resuelto,
                        respuestas: h
                            .respuestas
                            .iter()
                            .map(|r| RespuestaMac { autor: r.autor.clone(), cuando: r.cuando, texto: r.texto.clone() })
                            .collect(),
                    })
                    .collect(),
                ilegible: false,
            },
        }
    }

    /// **Lo escrito**: un hilo nuevo sobre el bloque (anclado a su texto) o
    /// una respuesta a `responder`.
    pub fn comentar(&self, id: String, fila: String, bloque: String, texto: String, responder: Option<String>) -> bool {
        use pindesk_bases::interfaz::cuerpo;
        use pindesk_docs::md_comentarios::Ancla;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let cita = d
            .abrir(&id)
            .and_then(|e| e.filas().fila(&IdFila::new(fila.clone()))?.cuerpo.iter().find(|b| b.id.0 == bloque).map(cuerpo::texto_de))
            .unwrap_or_default();
        comentarios::cambiar(&d, &id, &fila, |c, quien, ahora| match responder {
            Some(h) => c.responder(&h, quien, ahora, &texto).is_some(),
            None => {
                let cita: String = cita.chars().take(200).collect();
                let ancla = Ancla { cita: if cita.trim().is_empty() { "¶".into() } else { cita }, ..Default::default() };
                match c.nuevo(ancla, quien, ahora, &texto) {
                    Some(hid) => {
                        if let Some(h) = c.comentarios.iter_mut().find(|h| h.id == hid) {
                            h.resto.insert(comentarios::CLAVE.into(), serde_json::Value::String(bloque.clone()));
                        }
                        true
                    }
                    None => false,
                }
            }
        })
    }

    /// Resuelve (`si`) o reabre un hilo.
    pub fn resolver_comentario(&self, id: String, fila: String, hilo: String, si: bool) -> bool {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        comentarios::cambiar(&d, &id, &fila, |c, quien, ahora| c.resolver(&hilo, si, quien, ahora))
    }
}

/// **Comentarios por bloque de una fila** (Windows `mesa/comentarios.rs`):
/// donde los de las notas, `pins/draw/anot-<uid>.comentarios.json` del chat
/// de la coleccion, con el formato de `pindesk_docs::md_comentarios`; cada
/// hilo lleva `bloque` en su resto.
mod comentarios {
    use super::*;
    use pindesk_docs::md_comentarios::{self as mc, Comentarios, Hilo, Quien};
    use std::path::{Path, PathBuf};

    pub(super) const CLAVE: &str = "bloque";

    pub(super) fn bloque_de(h: &Hilo) -> Option<&str> {
        h.resto.get(CLAVE)?.as_str()
    }

    fn uid_de(fila: &str) -> String {
        fila.trim_start_matches("msg:")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect()
    }

    pub(super) fn fichero(d: &Dentro, base: &str, fila: &str) -> Option<PathBuf> {
        let (_, raiz, _) = d.propias.as_ref()?;
        let base = base.strip_prefix(MODO_PRESTADA).unwrap_or(base);
        if IdBase::new(base).es_del_sistema() || base.starts_with(MODO_PLANTILLA) {
            return None;
        }
        let sitio = pindesk_proyecto::anotado::Base {
            raiz: raiz.clone(),
            chat: pindesk_almacen::colecciones::chat_de(base),
            base: format!("{}{}", pindesk_sincro::anotado::PREFIJO, uid_de(fila)),
        };
        Some(sitio.fichero(pindesk_sincro::anotado::COMENTARIOS))
    }

    pub(super) fn leer(f: &Path) -> Result<Comentarios, String> {
        match pindesk_proyecto::anotado::leer(f) {
            None => Ok(Comentarios::default()),
            Some(t) => mc::leer(&t),
        }
    }

    pub(super) fn abiertos_por_bloque(f: &Path) -> BTreeMap<String, usize> {
        let mut m = BTreeMap::new();
        if let Ok(c) = leer(f) {
            for h in c.comentarios.iter().filter(|h| !h.resuelto) {
                if let Some(b) = bloque_de(h) {
                    *m.entry(b.to_string()).or_insert(0) += 1;
                }
            }
        }
        m
    }

    fn quien(d: &Dentro) -> Quien {
        let raiz = d.propias.as_ref().map(|(_, r, _)| r.clone());
        match raiz.and_then(|r| pindesk_proyecto::identidad::Identidad::leer_o_crear(&r, "Mac").ok()) {
            Some(i) => Quien { autor: i.yo.nombre, aparato: i.yo.id },
            None => Quien { autor: "Mac".into(), aparato: "mac".into() },
        }
    }

    /// Lee, cambia con `f` y escribe; nada si el fichero no se entiende.
    pub(super) fn cambiar(
        d: &Dentro,
        base: &str,
        fila: &str,
        f: impl FnOnce(&mut Comentarios, &Quien, i64) -> bool,
    ) -> bool {
        let Some(ruta) = fichero(d, base, fila) else { return false };
        let Ok(mut c) = leer(&ruta) else { return false };
        if !f(&mut c, &quien(d), crate::ahora_ms()) {
            return false;
        }
        if let Some(p) = ruta.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        pindesk_proyecto::anotado::escribir(&ruta, &mc::escribir(&c)).is_ok()
    }
}

/// **Un elemento del Inbox** (Mesa v3): un archivo o un enlace de un chat.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ElementoInboxMac {
    pub uid: String,
    /// El chat de donde viene y el id de su mensaje («Ver en el chat»).
    pub chat: String,
    pub mensaje: String,
    /// El nombre del chat (o de la base, si se subio a una).
    pub origen: String,
    pub de_base: bool,
    pub nombre: String,
    /// `foto`, `video`, `documento`, `audio` o `enlace`.
    pub tipo: String,
    pub cuando: i64,
    pub bytes: i64,
    pub enlace: Option<String>,
    pub extension: String,
    pub duracion_ms: i64,
    /// Ya esta en alguna base.
    pub enlazado: bool,
}

/// Un dia del Inbox: «Hoy · 3», «Ayer · 1», «12 dic · 5».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DiaInboxMac {
    pub titulo: String,
    pub elementos: Vec<ElementoInboxMac>,
}

/// Una vista del Inbox con su contador.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VistaInboxMac {
    pub id: String,
    pub nombre: String,
    pub cuantos: u32,
}

/// **Lo que se ve del Inbox** con un filtro.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct InboxMac {
    pub vistas: Vec<VistaInboxMac>,
    /// Los chats que aportan algo (para «Chat: …»).
    pub chats: Vec<OpcionMac>,
    pub dias: Vec<DiaInboxMac>,
    pub total: u32,
    /// La vista puesta se ve en cuadricula (Fotos).
    pub galeria: bool,
}

/// **La portada de la Mesa** (Mesa v3): la tarjeta del Inbox, tus bases y
/// «Mas vistas de tus datos».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PortadaMac {
    /// «Todo lo de tus chats · 120 elementos» o el texto de vacia.
    pub detalle: String,
    /// «12 fotos · 3 documentos…».
    pub cuentas: String,
    pub recientes: Vec<ElementoInboxMac>,
    pub total: u32,
    pub bases: Vec<ColeccionMac>,
    /// Las que se hacen solas: primero las que no estan en el Inbox.
    pub mas_vistas: Vec<ColeccionMac>,
    pub tambien_en_el_inbox: Vec<ColeccionMac>,
}

fn clave_de_vista_inbox(v: pindesk_bases::interfaz::inbox::VistaDelInbox) -> &'static str {
    use pindesk_bases::interfaz::inbox::VistaDelInbox as V;
    match v {
        V::Todo => "todo",
        V::Fotos => "fotos",
        V::Documentos => "documentos",
        V::Audios => "audios",
        V::Enlaces => "enlaces",
        V::SinClasificar => "sin-clasificar",
    }
}

fn tipo_inbox(t: pindesk_bases::sistema::TipoDelInbox) -> &'static str {
    use pindesk_bases::sistema::TipoDelInbox as T;
    match t {
        T::Foto => "foto",
        T::Video => "video",
        T::Documento => "documento",
        T::Audio => "audio",
        T::Enlace => "enlace",
    }
}

fn catalogo(locale: &str) -> pindesk_store::Catalogo {
    pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
        locale,
        pindesk_store::ajustes::PreferenciaIdioma::Sistema,
    ))
}

/// `clave` con un numero en `d1` (los plurales de Fluent).
fn con_numero(cat: &pindesk_store::Catalogo, clave: &str, n: usize) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("d1", n as i64);
    cat.t_args(clave, &a)
}

impl Dentro {
    /// El indice del Inbox y lo que ya esta en alguna base.
    fn indice_del_inbox(
        &self,
    ) -> Option<(pindesk_bases::interfaz::inbox::Indice, std::collections::HashSet<String>)> {
        let leer = self.leer_inbox.clone()?;
        let bases: std::collections::HashMap<String, String> = self
            .repo
            .borrow()
            .bases()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema() && !b.chat.is_empty())
            .map(|b| (b.chat, b.nombre))
            .collect();
        let indice = leer(&bases);
        let enlazados = pindesk_bases::interfaz::enlaces::enlazados(&*self.repo.borrow());
        Some((indice, enlazados))
    }
}

fn elemento_mac(
    ix: &pindesk_bases::interfaz::inbox::Indice,
    e: &pindesk_bases::interfaz::inbox::Elemento,
    enlazados: &std::collections::HashSet<String>,
    cat: &pindesk_store::Catalogo,
) -> ElementoInboxMac {
    let o = ix.origen(e);
    ElementoInboxMac {
        uid: e.uid.clone(),
        chat: o.chat.clone(),
        mensaje: e.id_mensaje.clone(),
        origen: if o.nombre.trim().is_empty() { cat.t("mesa-inbox-chat-sin-nombre") } else { o.nombre.clone() },
        de_base: o.es_base,
        nombre: e.nombre.clone(),
        tipo: tipo_inbox(e.tipo).into(),
        cuando: e.cuando,
        bytes: e.bytes,
        enlace: e.enlace.clone(),
        extension: e.extension.clone(),
        duracion_ms: e.duracion_ms,
        enlazado: enlazados.contains(&e.uid),
    }
}

#[uniffi::export]
impl MesaMac {
    /// **La portada** (Windows eb5e36ec, `mesa/portada.rs`).
    pub fn portada(&self, locale: String, recientes: u32) -> PortadaMac {
        use pindesk_bases::sistema::{BaseDelSistema as S, TipoDelInbox as T};
        let cat = catalogo(&locale);
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let todas: Vec<ColeccionMac> = d.repo.borrow().bases().into_iter().map(coleccion_mac).collect();
        let mut bases: Vec<ColeccionMac> = todas.iter().filter(|c| !c.sistema).cloned().collect();
        bases.sort_by(|a, b| crate::galeria::plegar(&a.nombre).cmp(&crate::galeria::plegar(&b.nombre)));
        let del = |l: &[S]| -> Vec<ColeccionMac> {
            l.iter().filter_map(|s| todas.iter().find(|c| c.id == s.id().0).cloned()).collect()
        };
        let mas_vistas = del(&[S::Chats, S::Tareas, S::Lienzos]);
        let tambien_en_el_inbox = del(&[S::Mensajes, S::Archivos, S::Fotos, S::Grabaciones]);
        let (detalle, cuentas, rec, total) = match d.indice_del_inbox() {
            Some((ix, enl)) if ix.tamano() > 0 => {
                let total = ix.tamano();
                let detalle = {
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("d1", con_numero(&cat, "mesa-n-elementos", total));
                    cat.t_args("mesa-inbox-todo-lo-de", &a)
                };
                let cuentas: Vec<String> = [
                    ("mesa-n-fotos", ix.de_tipo(T::Foto) + ix.de_tipo(T::Video)),
                    ("mesa-n-documentos", ix.de_tipo(T::Documento)),
                    ("mesa-n-audios", ix.de_tipo(T::Audio)),
                    ("mesa-n-enlaces", ix.de_tipo(T::Enlace)),
                ]
                .into_iter()
                .filter(|(_, k)| *k > 0)
                .map(|(c, k)| con_numero(&cat, c, k))
                .collect();
                let rec = ix
                    .recientes(recientes as usize)
                    .into_iter()
                    .map(|i| elemento_mac(&ix, &ix.elementos[i], &enl, &cat))
                    .collect();
                (detalle, cuentas.join(" · "), rec, total as u32)
            }
            _ => (cat.t("mesa-inbox-tarjeta-vacia"), String::new(), Vec::new(), 0),
        };
        PortadaMac { detalle, cuentas, recientes: rec, total, bases, mas_vistas, tambien_en_el_inbox }
    }

    /// **El Inbox** con su filtro: la vista (`todo`, `fotos`, `documentos`,
    /// `audios`, `enlaces`, `sin-clasificar`), el chat, la busqueda y el
    /// orden, partido en dias en la zona del Mac.
    pub fn inbox(
        &self,
        vista: String,
        chat: Option<String>,
        busqueda: String,
        recientes_primero: bool,
        desfase_min: i32,
        locale: String,
    ) -> InboxMac {
        use pindesk_bases::interfaz::inbox::{self as ib, DiaDelInbox, Filtro, Pieza, VistaDelInbox as V};
        let cat = catalogo(&locale);
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some((ix, enl)) = d.indice_del_inbox() else {
            return InboxMac { vistas: Vec::new(), chats: Vec::new(), dias: Vec::new(), total: 0, galeria: false };
        };
        drop(d);
        let v = V::TODAS.into_iter().find(|v| clave_de_vista_inbox(*v) == vista).unwrap_or_default();
        let filtro = Filtro { vista: v, chat: chat.filter(|c| !c.is_empty()), busqueda, recientes_primero };
        let r = ix.consultar(&filtro, &enl);
        let zona = zona_de(desfase_min);
        let hoy_ = ib::dia_de(crate::ahora_ms(), &zona);
        let fmt = pindesk_store::textos_formato::formateador_para(pindesk_store::resolver_idioma(
            &locale,
            pindesk_store::ajustes::PreferenciaIdioma::Sistema,
        ));
        let mut dias: Vec<DiaInboxMac> = Vec::new();
        for p in ib::piezas(&ix, &r, &zona, hoy_, 1) {
            match p {
                Pieza::Cabecera(dia, n) => {
                    let nombre = match dia {
                        DiaDelInbox::Hoy => cat.t("mesa-inbox-hoy"),
                        DiaDelInbox::Ayer => cat.t("mesa-inbox-ayer"),
                        DiaDelInbox::Fecha(x) if x.anio == hoy_.anio => fmt.dia_y_mes(&x),
                        DiaDelInbox::Fecha(x) => fmt.dia(&x, pindesk_bases::modelo::FormatoFecha::Corta, &hoy_),
                    };
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("d1", nombre);
                    a.set("d2", n as i64);
                    dias.push(DiaInboxMac { titulo: cat.t_args("mesa-inbox-dia-n", &a), elementos: Vec::new() });
                }
                Pieza::Elementos(l) => {
                    if let Some(dia) = dias.last_mut() {
                        dia.elementos.extend(l.iter().map(|i| elemento_mac(&ix, &ix.elementos[*i], &enl, &cat)));
                    }
                }
            }
        }
        let vistas = V::TODAS
            .into_iter()
            .map(|x| VistaInboxMac {
                id: clave_de_vista_inbox(x).into(),
                nombre: cat.t(&format!("mesa-inbox-v-{}", clave_de_vista_inbox(x))),
                cuantos: r.contador(x) as u32,
            })
            .collect();
        let chats = ix
            .origenes
            .iter()
            .filter(|o| !o.es_base)
            .map(|o| OpcionMac {
                id: o.chat.clone(),
                nombre: if o.nombre.trim().is_empty() { cat.t("mesa-inbox-chat-sin-nombre") } else { o.nombre.clone() },
            })
            .collect();
        InboxMac { vistas, chats, dias, total: r.indices.len() as u32, galeria: v.es_galeria() }
    }

    /// La ruta del fichero de un elemento en este Mac (miniatura, abrir).
    pub fn ruta_del_inbox(&self, chat: String, mensaje: String) -> Option<String> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let (_, raiz, _) = d.propias.as_ref()?;
        let m = desde_chat::mensaje(&d, &chat, &mensaje)?;
        let r = pindesk_proyecto::vista::ruta_real(raiz, &chat, m.ruta.as_deref()?)?;
        Some(r.display().to_string())
    }

    /// **El archivo de un bloque de archivo o imagen** del documento de la
    /// fila (en el chat de su base), para su vista previa y para abrirlo.
    pub fn ruta_de_bloque(&self, id: String, fila: String, bloque: String) -> Option<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let (chat, msg) = {
            let e = d.abrir(&id)?;
            let chat = e.base()?.chat.clone();
            let f = e.filas().fila(&IdFila::new(fila))?;
            let b = f.cuerpo.iter().find(|b| b.id.0 == bloque)?;
            let ClaseBloque::Medio { msg, .. } = &b.clase else { return None };
            (chat, msg.clone())
        };
        let m = desde_chat::mensaje(&d, &chat, &msg)?;
        let (_, raiz, _) = d.propias.as_ref()?;
        let r = pindesk_proyecto::vista::ruta_real(raiz, &chat, m.ruta.as_deref()?)?;
        Some(r.display().to_string())
    }

    /// **Una vista enlazada del documento de la fila, viva** (Windows
    /// 43ae2041, `mesa/enlazadas.rs`): la base y la vista que enseña, sus
    /// primeras filas (por columnas si es un tablero) y cuántas cumplen el
    /// filtro. `None` si el bloque no es una vista enlazada; `disponible`
    /// falso si la base ya no está.
    pub fn vista_enlazada(&self, id: String, fila: String, bloque: String, locale: String) -> Option<EnlazadaMac> {
        use pindesk_bases::interfaz::enlazada::{self as enl, Compacto, EstadoEnlazado};
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let yo = d.yo.clone();
        let b = {
            let e = d.abrir(&id)?;
            let f = e.filas().fila(&IdFila::new(fila.clone()))?;
            f.cuerpo.iter().find(|b| b.id.0 == bloque)?.clone()
        };
        let ClaseBloque::VistaEnlazada { base: destino, alto, .. } = &b.clase else { return None };
        let alto = enl::alto(*alto) as i32;
        let idioma = pindesk_store::resolver_idioma(&locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
        let motor = pindesk_bases::consultas::MotorDeConsultasColumnar::new(
            pindesk_store::textos_formato::formateador_para(idioma),
        );
        let mut ctx = pindesk_bases::formulas::Contexto::new(
            ahora(),
            std::sync::Arc::new(|_| None),
            std::sync::Arc::new(|_| None),
        );
        ctx.yo = yo;
        ctx.esta_fila = Some(IdFila::new(fila));
        let estado = enl::consultar(&*d.repo.borrow(), &b, &motor, &ctx);
        let EstadoEnlazado::Listo(l) = estado else {
            return Some(EnlazadaMac {
                base: destino.0.clone(),
                nombre: String::new(),
                vista: String::new(),
                tipo: String::new(),
                disponible: false,
                total: 0,
                columnas: Vec::new(),
                vista_id: String::new(),
                vistas: Vec::new(),
                alto: 0,
            });
        };
        let titulo = |f: &IdFila| {
            l.filas
                .fila(f)
                .map(|x| pindesk_bases::interfaz::enlaces::titulo_de_fila(&l.base, x))
                .unwrap_or_default()
        };
        let filas_mac = |v: &[IdFila]| -> Vec<FilaEnlazadaMac> {
            v.iter().map(|f| FilaEnlazadaMac { id: f.0.clone(), titulo: titulo(f) }).collect()
        };
        let columnas = match &l.compacto {
            Compacto::Filas(v) => vec![ColumnaEnlazadaMac { etiqueta: String::new(), filas: filas_mac(v), cuantas: v.len() as u32 }],
            Compacto::Columnas(c) => c
                .iter()
                .map(|(et, v, n)| ColumnaEnlazadaMac { etiqueta: et.clone(), filas: filas_mac(v), cuantas: *n as u32 })
                .collect(),
            Compacto::Agenda(dias) => dias
                .iter()
                .map(|(dia, v)| ColumnaEnlazadaMac { etiqueta: dia.to_string(), filas: filas_mac(v), cuantas: v.len() as u32 })
                .collect(),
        };
        Some(EnlazadaMac {
            base: l.base.id.0.clone(),
            nombre: l.base.nombre.clone(),
            vista: l.vista.nombre.clone(),
            tipo: l.vista.tipo.clone().nombre().to_string(),
            disponible: true,
            total: l.resultado.coinciden as u32,
            columnas,
            vista_id: l.vista.id.0.clone(),
            vistas: l
                .base
                .vistas_vivas()
                .into_iter()
                .map(|v| FilaEnlazadaMac { id: v.id.0.clone(), titulo: v.nombre.clone() })
                .collect(),
            alto,
        })
    }

    /// Las bases donde se puede escribir, para «Añadir a una base».
    pub fn bases_para_anadir(&self) -> Vec<ColeccionMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let r = d.repo.borrow();
        let mut v: Vec<ColeccionMac> = r
            .bases()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema() && b.permisos.puede_editar(&d.yo))
            .map(coleccion_mac)
            .collect();
        v.sort_by(|a, b| crate::galeria::plegar(&a.nombre).cmp(&crate::galeria::plegar(&b.nombre)));
        v
    }

    /// «Nueva base de datos» en blanco (Nombre, Archivos, Fecha de entrega
    /// y Estado), para «Añadir a una base».
    pub fn base_en_blanco(&self, nombre: String, locale: String) -> String {
        use pindesk_bases::interfaz::esquemas::{self, ComoEmpezar};
        let cat = catalogo(&locale);
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let como = ComoEmpezar::EnBlanco;
        let p = esquemas::de(como, &nombre, Some(como.icono()), &|c| cat.t(c));
        let id = d.repo.borrow_mut().crear_base(&nombre, None, Some(&p));
        let _ = d.repo.borrow_mut().tomar_cambios();
        id.0
    }

    /// **«Añadir a una base»** (Windows `a_una_base.rs`): una fila nueva por
    /// cada elemento, con su archivo enlazado (la referencia al mensaje con
    /// sus datos; el archivo sigue en su chat). Devuelve el aviso
    /// («3 añadidos a Obra») o nada si no se pudo.
    pub fn anadir_a_base(&self, base: String, uids: Vec<String>, locale: String) -> Option<String> {
        self.anadir_a(base, None, None, uids, locale)
    }

    /// **«A una fila existente»** (Windows eb5e36ec, `a_una_base.rs`): lo
    /// elegido se enlaza en la primera propiedad de archivos de `fila` (si no
    /// hay, se crea). «Ya estaban» si no habia nada nuevo.
    pub fn anadir_a_fila(&self, base: String, fila: String, uids: Vec<String>, locale: String) -> Option<String> {
        self.anadir_a(base, Some(fila), None, uids, locale)
    }

    /// **«Elegir del Inbox»** desde una celda de archivos (Windows eb5e36ec,
    /// `adjuntar.rs`): lo elegido entra en esa propiedad de esa fila.
    pub fn anadir_a_celda(&self, base: String, fila: String, prop: String, uids: Vec<String>, locale: String) -> Option<String> {
        self.anadir_a(base, Some(fila), Some(prop), uids, locale)
    }

    /// **Lo que quedo a medias** al cerrarse la app mientras se copiaba
    /// (Windows `retomar_lo_apuntado`): se sigue; tras `MAX_INTENTOS`, se
    /// deja y se dice que no se copio. Los avisos, uno por pedido. Tarda:
    /// llamar fuera del hilo principal, al abrir la Mesa.
    pub fn retomar_por_enlazar(&self, locale: String) -> Vec<String> {
        use pindesk_almacen::por_enlazar;
        let cat = catalogo(&locale);
        let Some(raiz) = self.dentro.lock().unwrap_or_else(|e| e.into_inner()).propias.as_ref().map(|p| p.1.clone()) else {
            return Vec::new();
        };
        let mut avisos = Vec::new();
        // Los que hacen una fila de un mensaje son de la IA de Windows.
        for mut p in por_enlazar::pendientes(&raiz).into_iter().filter(|p| p.mensaje.is_none()) {
            p.intentos += 1;
            if p.intentos > por_enlazar::MAX_INTENTOS {
                por_enlazar::quitar(&raiz, &p.id);
                if let Some(t) = &p.tirar {
                    let _ = std::fs::remove_dir_all(t);
                }
                let mut l = p.fallidos;
                l.extend(p.ficheros.into_iter().map(|f| f.1));
                l.extend(p.elementos.into_iter().map(|x| x.nombre));
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("d1", l.join(", "));
                avisos.push(cat.t_args("mesa-b-no-copiados", &a));
                continue;
            }
            let _ = por_enlazar::poner(&raiz, &p);
            if let Some(a) = self.seguir_enlazando(p, &cat) {
                avisos.push(a);
            }
        }
        avisos
    }

    /// «Desde el equipo…» en una celda de archivos (`prop`), en la fila
    /// abierta (sin `prop`) o como filas nuevas (sin `fila`).
    pub fn adjuntar_del_equipo(
        &self,
        base: String,
        fila: Option<String>,
        prop: Option<String>,
        rutas: Vec<String>,
        locale: String,
    ) -> Option<String> {
        self.del_equipo(base, fila, prop, rutas, locale)
    }

    /// Las filas de `base` para «A una fila existente» (id y titulo).
    pub fn filas_para_anadir(&self, base: String) -> Vec<FilaEnlazadaMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let r = d.repo.borrow();
        let id = IdBase::new(base);
        let Some(b) = r.base(&id) else { return Vec::new() };
        r.filas(&id)
            .filas()
            .map(|f| FilaEnlazadaMac { id: f.id.0.clone(), titulo: pindesk_bases::interfaz::enlaces::titulo_de_fila(&b, f) })
            .collect()
    }
}

impl MesaMac {
    fn anadir_a(&self, base: String, fila: Option<String>, prop: Option<String>, uids: Vec<String>, locale: String) -> Option<String> {
        let prop = prop.map(IdProp::new);
        use pindesk_bases::interfaz::enlaces::AEnlazar;
        let cat = catalogo(&locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let (ix, _) = d.indice_del_inbox()?;
        let raiz = d.propias.as_ref()?.1.clone();
        let l: Vec<AEnlazar> = uids
            .iter()
            .filter_map(|u| ix.con_uid(u))
            .filter_map(|e| {
                let o = ix.origen(e);
                let archivo = match (&e.tipo, &e.enlace) {
                    (pindesk_bases::sistema::TipoDelInbox::Enlace, Some(u)) if e.uid.is_empty() => pindesk_bases::modelo::RefArchivo::Enlace(u.clone()),
                    _ => match desde_chat::mensaje(&d, &o.chat, &e.id_mensaje) {
                        Some(m) => pindesk_proyecto::referencia_de_archivo::de_hasta(
                            &raiz,
                            &o.chat,
                            &m,
                            (!o.es_base).then_some(o.nombre.as_str()),
                            64 << 20,
                        ),
                        None => pindesk_bases::modelo::RefArchivo::mensaje(e.uid.clone()),
                    },
                };
                Some(AEnlazar { archivo, nombre: e.nombre.clone() })
            })
            .collect();
        enlazar_lista(&mut d, &cat, base, fila, prop, &l)
    }

    /// **«Desde el equipo»** (Windows eb5e36ec, `adjuntar.rs` y
    /// `en_fondo.rs`): los ficheros de `rutas` se copian al chat de la base
    /// (apuntados en `sincro/por-enlazar` mientras tanto) y se enlazan a esa
    /// celda, a esa fila o como filas nuevas. Tarda: llamar fuera del hilo
    /// principal. `None` si no se pudo nada.
    fn del_equipo(&self, base: String, fila: Option<String>, prop: Option<String>, rutas: Vec<String>, locale: String) -> Option<String> {
        use pindesk_almacen::por_enlazar::{self, PorEnlazar};
        let cat = catalogo(&locale);
        let raiz = self.dentro.lock().unwrap_or_else(|e| e.into_inner()).propias.as_ref()?.1.clone();
        let p = PorEnlazar {
            fila: fila.clone().map(|f| (IdFila::new(f), prop.clone().map(IdProp::new))),
            ficheros: rutas
                .iter()
                .map(std::path::PathBuf::from)
                .map(|r| {
                    let n = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    (r, n)
                })
                .collect(),
            ..PorEnlazar::nuevo(IdBase::new(base.clone()))
        };
        let _ = por_enlazar::poner(&raiz, &p);
        self.seguir_enlazando(p, &cat)
    }

    /// El mensaje del fichero recien guardado en `ruta` (relativa) del chat
    /// `chat`, con el numero siguiente (Windows `GuardaEnElChat::apuntar`).
    fn apuntar_adjunto(&self, chat: &str, nombre: &str, ruta: &str, bytes: i64) -> Option<pindesk_proyecto::cuaderno::Mensaje> {
        use pindesk_proyecto::cuaderno::{self, Mensaje, Sello};
        static APUNTANDO: Mutex<()> = Mutex::new(());
        let (almacen, _, aparato) = self.dentro.lock().unwrap_or_else(|e| e.into_inner()).propias.clone()?;
        let _uno = APUNTANDO.lock().unwrap_or_else(|e| e.into_inner());
        let numero = almacen.del_chat(chat).map(|v| v.iter().map(|m| m.numero).max().unwrap_or(0) + 1).unwrap_or(1);
        let m = Mensaje::adjunto(
            cuaderno::clase_de_nombre(nombre),
            nombre,
            ruta,
            bytes,
            &Sello { cuando: crate::ahora_ms(), numero, aparato, proyecto: chat.to_string() },
        );
        m.uid.as_ref()?;
        let nuevo = m.clone();
        pindesk_almacen::contrato::transaccion(&*almacen, chat, pindesk_almacen::Espera::Duradera, |t| {
            t.anadir(vec![m]);
            Ok(())
        })
        .ok()?;
        Some(nuevo)
    }

    /// Copia lo que falte de `p` y lo enlaza; con la fila hecha, se quita
    /// de lo apuntado. Uno a la vez por pedido (`EN_MARCHA`).
    fn seguir_enlazando(&self, mut p: pindesk_almacen::por_enlazar::PorEnlazar, cat: &pindesk_store::Catalogo) -> Option<String> {
        use pindesk_almacen::por_enlazar;
        static EN_MARCHA: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
        if !EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner()).insert(p.id.clone()) {
            return None;
        }
        struct Suelta(String);
        impl Drop for Suelta {
            fn drop(&mut self) {
                EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
            }
        }
        let _suelta = Suelta(p.id.clone());
        let raiz = self.dentro.lock().unwrap_or_else(|e| e.into_inner()).propias.as_ref()?.1.clone();
        let base = p.base.0.clone();
        let (fila, prop) = match p.fila.clone() {
            Some((f, pr)) => (Some(f.0), pr),
            None => (None, None),
        };
        let chat = pindesk_almacen::colecciones::chat_de(&base);
        let guardar = |nombre: &str, origen: &std::path::Path| -> Option<pindesk_proyecto::cuaderno::Mensaje> {
            let (ruta, bytes) = pindesk_proyecto::almacen::copiar_adjunto(&raiz, &chat, nombre, origen).ok()?;
            self.apuntar_adjunto(&chat, nombre, &ruta, bytes)
        };
        if !por_enlazar::copiar(&raiz, &mut p, &guardar) || p.elementos.is_empty() {
            return None;
        }
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let aviso = enlazar_lista(&mut d, cat, base, fila, prop, &p.elementos)?;
        por_enlazar::quitar(&raiz, &p.id);
        Some(if p.fallidos.is_empty() { aviso } else { format!("{aviso} · {}", p.fallidos.join(", ")) })
    }
}

/// Enlaza `l` a la celda (`fila` y `prop`), a la fila, o como filas nuevas
/// de `base`, y dice donde («2 añadidos a «Obra»»).
fn enlazar_lista(
    d: &mut Dentro,
    cat: &pindesk_store::Catalogo,
    base: String,
    fila: Option<String>,
    prop: Option<IdProp>,
    l: &[pindesk_bases::interfaz::enlaces::AEnlazar],
) -> Option<String> {
    use pindesk_bases::interfaz::enlaces::{self, PropiedadNueva};
    {
        let id = IdBase::new(base);
        let b = d.repo.borrow().base(&id)?;
        let nueva = PropiedadNueva {
            nombre: cat.t("mesa-b-prop-archivos"),
            id: IdProp::new(pindesk_proyecto::codigos::nuevo()),
        };
        let base_nombre = if b.nombre.trim().is_empty() { cat.t("col-sin-nombre") } else { b.nombre.clone() };
        let (op, donde) = match &fila {
            Some(f) => {
                let filas = d.repo.borrow().filas(&id);
                let f = filas.fila(&IdFila::new(f.clone()))?;
                let titulo = enlaces::titulo_de_fila(&b, f);
                (enlaces::enlazar(&b, f, l, prop.as_ref(), &nueva), if titulo.trim().is_empty() { base_nombre.clone() } else { titulo })
            }
            None => (enlaces::filas_nuevas(&b, l, &nueva), base_nombre.clone()),
        };
        let Some(op) = op else {
            return Some(cat.t("mesa-b-ya-estaban"));
        };
        let hecho = d.repo.borrow_mut().aplicar(&op).is_ok();
        let _ = d.repo.borrow_mut().tomar_cambios();
        if !hecho {
            return None;
        }
        if d.estado.as_ref().is_some_and(|e| e.base().is_some_and(|x| x.id == id)) {
            d.estado = None;
            d.clave.clear();
        }
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", enlaces::sin_repetir(l).len() as i64);
        a.set("d2", donde);
        Some(cat.t_args("mesa-anadidos-a", &a))
    }
}

/// **La papelera de bases** (Mesa v3, Windows 9e4bba38 y c3e600e5).
#[uniffi::export]
impl MesaMac {
    /// Las bases tiradas, la mas reciente primero.
    pub fn papelera(&self) -> Vec<ColeccionMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let v = d.repo.borrow().bases_en_la_papelera();
        v.into_iter().map(coleccion_mac).collect()
    }

    /// Manda la base a la papelera (`true`) o la saca de ella. Sale de la
    /// lista y deja de estar abierta.
    pub fn a_la_papelera(&self, id: String, tirar: bool) -> bool {
        let base = IdBase::new(id);
        if base.es_del_sistema() {
            return false;
        }
        let cuando = tirar.then(crate::ahora_ms);
        self.cambiar_cabecera(&base, CambioEsquema::papelera(cuando))
    }

    /// La descripcion de la base; en blanco la quita.
    pub fn poner_descripcion(&self, id: String, texto: String) -> bool {
        self.cambiar_cabecera(&IdBase::new(id), CambioEsquema::descripcion(texto.trim()))
    }

    /// **«Borrar para siempre»** una base de la papelera: su chat se va; lo
    /// que enlazaba y sigue en un chat o en otra base se queda
    /// (`colecciones::borrar_base_para_siempre`). Solo con el almacen.
    pub fn borrar_para_siempre(&self, id: String) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_, raiz, _)) = d.propias.as_ref() else { return false };
        let raiz = raiz.clone();
        if !d.repo.borrow().bases_en_la_papelera().iter().any(|b| b.id.0 == id) {
            return false;
        }
        let hecho = pindesk_almacen::colecciones::borrar_base_para_siempre(&raiz, &id, crate::ahora_ms())
            .unwrap_or(false);
        if hecho {
            d.estado = None;
            d.clave.clear();
            let _ = d.repo.borrow_mut().tomar_cambios();
        }
        hecho
    }
}

#[uniffi::export]
impl MesaMac {
    /// **«Duplicar la base de datos»** (Windows 2b66eb1e y 111e1557): una
    /// copia con sus vistas, sus filas en el mismo orden y sus relaciones
    /// consigo misma; los archivos siguen siendo los mismos, enlazados.
    /// Devuelve el id de la copia y el aviso («Copia creada: …», y cuántas
    /// cosas no se pudieron copiar).
    pub fn duplicar_base(&self, id: String, locale: String) -> Option<CopiaDeBaseMac> {
        let cat = catalogo(&locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let id = IdBase::new(id);
        if id.es_del_sistema() {
            return None;
        }
        let b = d.repo.borrow().base(&id)?;
        let original = if b.nombre.trim().is_empty() { cat.t("col-sin-nombre") } else { b.nombre.clone() };
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", original);
        let nombre = cat.t_args("col-vista-copia", &a);
        let c = {
            let mut r = d.repo.borrow_mut();
            let c = pindesk_bases::interfaz::copia::duplicar(&mut *r, &id, &nombre, &mut pindesk_proyecto::codigos::nuevo);
            let _ = r.tomar_cambios();
            c
        }?;
        d.estado = None;
        d.clave.clear();
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", nombre.clone());
        let mut aviso = cat.t_args("mesa-b-duplicada", &a);
        if c.sin_copiar > 0 {
            aviso = format!("{aviso} · {}", con_numero(&cat, "mesa-b-duplicada-sin", c.sin_copiar));
        }
        Some(CopiaDeBaseMac { id: c.base.0, aviso })
    }
}

/// Una vista enlazada, viva (`vista_enlazada`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EnlazadaMac {
    pub base: String,
    pub nombre: String,
    pub vista: String,
    pub tipo: String,
    pub disponible: bool,
    /// Cuántas filas cumplen el filtro.
    pub total: u32,
    /// Una sola sin etiqueta (tabla, lista, galería…), una por columna del
    /// tablero o una por día de la agenda.
    pub columnas: Vec<ColumnaEnlazadaMac>,
    /// La vista elegida y las que se pueden elegir («Cambiar vista»).
    pub vista_id: String,
    pub vistas: Vec<FilaEnlazadaMac>,
    /// La altura (3, 5 o 10 filas).
    pub alto: i32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ColumnaEnlazadaMac {
    pub etiqueta: String,
    pub filas: Vec<FilaEnlazadaMac>,
    pub cuantas: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FilaEnlazadaMac {
    pub id: String,
    pub titulo: String,
}

/// La copia de una base y lo que se dice.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CopiaDeBaseMac {
    pub id: String,
    pub aviso: String,
}

impl MesaMac {
    fn cambiar_cabecera(&self, base: &IdBase, cambio: CambioEsquema) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let op = Operacion::EditarEsquema { base: base.clone(), cambio };
        let hecho = d.repo.borrow_mut().aplicar(&op).is_ok();
        let _ = d.repo.borrow_mut().tomar_cambios();
        // Lo abierto se relee: puede que ya no este en la lista.
        d.estado = None;
        d.clave.clear();
        hecho
    }
}

/// **Abrir una plantilla para editarla** (Windows 1f83ea5e): el id con
/// que se abre (para `documento`, `escribir_bloque`, `deshacer`...) y su fila
/// virtual.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ModoPlantillaMac {
    pub id: String,
    pub fila: String,
    pub nombre: String,
}

/// Un valor relativo de la plantilla: la propiedad, los que admite su tipo
/// (`hoy`, `ahora`, `yo`, `esta-pagina`) y el puesto.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RelativoMac {
    pub prop: String,
    pub nombre: String,
    pub opciones: Vec<OpcionMac>,
    pub puesto: Option<String>,
}

fn clave_de_relativo(v: &pindesk_bases::modelo::ValorPlantilla) -> Option<&'static str> {
    use pindesk_bases::modelo::ValorPlantilla as V;
    match v {
        V::Hoy => Some("hoy"),
        V::Ahora => Some("ahora"),
        V::Yo => Some("yo"),
        V::EstaPagina => Some("esta-pagina"),
        V::Fijo(_) => None,
    }
}

#[uniffi::export]
impl MesaMac {
    /// El id del modo plantilla para `plantilla` de la coleccion `id`.
    pub fn modo_plantilla(&self, id: String, plantilla: String) -> Option<ModoPlantillaMac> {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let p = pf::de(e.base()?, Some(&plantilla))?;
        Some(ModoPlantillaMac {
            id: format!("{MODO_PLANTILLA}{id}~{plantilla}"),
            fila: format!("{}{plantilla}", pindesk_bases::plantillas::modo::PREFIJO),
            nombre: p.nombre.clone(),
        })
    }

    /// **«Nueva plantilla»** vacia (para llenarla en el modo plantilla).
    pub fn plantilla_vacia(&self, id: String, nombre: String) -> Option<String> {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let (pid, op) = {
            let base = e.base()?;
            let p = pf::nueva(base, &nombre, &mut azar, None);
            (p.id.clone(), pf::poner(base, p))
        };
        e.aplicar(op).map(|_| pid)
    }

    /// Los valores relativos que puede llevar la plantilla.
    pub fn relativos_de_plantilla(&self, id: String, plantilla: String, locale: String) -> Vec<RelativoMac> {
        use pindesk_bases::plantillas::fila as pf;
        let cat = pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
            &locale,
            pindesk_store::ajustes::PreferenciaIdioma::Sistema,
        ));
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return Vec::new() };
        let Some(base) = e.base() else { return Vec::new() };
        let Some(p) = pf::de(base, Some(&plantilla)) else { return Vec::new() };
        base.propiedades
            .iter()
            .filter(|x| x.borrada.is_none())
            .filter_map(|x| {
                let opciones: Vec<OpcionMac> = pf::relativos_para(x)
                    .iter()
                    .filter_map(clave_de_relativo)
                    .map(|k| OpcionMac { id: k.into(), nombre: cat.t(&format!("col-pla-rel-{k}")) })
                    .collect();
                (!opciones.is_empty()).then(|| RelativoMac {
                    prop: x.id.0.clone(),
                    nombre: x.nombre.clone(),
                    opciones,
                    puesto: p.valores.get(&x.id).and_then(clave_de_relativo).map(str::to_string),
                })
            })
            .collect()
    }

    /// Pone (o quita, con nada) el valor relativo `relativo` de `prop`.
    pub fn poner_relativo(&self, id: String, plantilla: String, prop: String, relativo: Option<String>) -> bool {
        use pindesk_bases::modelo::ValorPlantilla as V;
        use pindesk_bases::plantillas::fila as pf;
        let v = match relativo.as_deref() {
            None => None,
            Some("hoy") => Some(V::Hoy),
            Some("ahora") => Some(V::Ahora),
            Some("yo") => Some(V::Yo),
            Some("esta-pagina") => Some(V::EstaPagina),
            Some(_) => return false,
        };
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let op = {
            let Some(base) = e.base() else { return false };
            let Some(p) = pf::de(base, Some(&plantilla)) else { return false };
            pf::poner(base, pf::con_valor(p, &IdProp::new(prop), v))
        };
        e.aplicar(op).is_some()
    }
}

/// **Las plantillas de fila** de la coleccion (Windows 5d86cbbe,
/// `mesa/plantillas.rs`): las vivas, por su orden, y la de por defecto de
/// la vista puesta.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlantillasDeFilaMac {
    pub plantillas: Vec<OpcionMac>,
    pub defecto: Option<String>,
}

#[uniffi::export]
impl MesaMac {
    pub fn plantillas_de_fila(&self, id: String) -> PlantillasDeFilaMac {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return PlantillasDeFilaMac { plantillas: Vec::new(), defecto: None } };
        let Some(base) = e.base() else { return PlantillasDeFilaMac { plantillas: Vec::new(), defecto: None } };
        PlantillasDeFilaMac {
            plantillas: pf::vivas(base).into_iter().map(|p| OpcionMac { id: p.id.clone(), nombre: p.nombre.clone() }).collect(),
            defecto: pf::por_defecto(base, e.vista()).map(|p| p.id.clone()),
        }
    }

    /// **Una fila con la plantilla** `plantilla` (nada: en blanco) y el
    /// titulo, si se escribio (manda sobre el de la plantilla). Un paso.
    pub fn nueva_fila_con(&self, id: String, titulo: String, plantilla: Option<String>) -> Option<String> {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let yo = d.yo.iter().next().map(|id| pindesk_bases::modelo::RefPersona { id: id.clone(), nombre: String::new() });
        let e = d.abrir(&id)?;
        let a = ahora();
        let cx = pf::ContextoDePlantilla { hoy: a.fecha, hora: a.hora, yo, pagina: None };
        let op = {
            let base = e.base()?;
            let mut extra = BTreeMap::new();
            if let Some(t) = base.titulo().filter(|_| !titulo.trim().is_empty()) {
                extra.insert(t.id.clone(), Valor::texto(titulo.trim()));
            }
            pf::crear(base, pf::de(base, plantilla.as_deref()), &extra, &cx)
        };
        e.aplicar(op)?.creadas.into_iter().next().map(|f| f.0)
    }

    /// **«Guardar como plantilla»** la fila `fila`: sus valores y su cuerpo,
    /// con su titulo de nombre (o `nombre`). Devuelve el id.
    pub fn plantilla_desde_fila(&self, id: String, fila: String, nombre: String) -> Option<String> {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(&id)?;
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let (pid, op) = {
            let base = e.base()?;
            let f = e.filas().fila(&IdFila::new(fila))?.clone();
            let titulo = match base.titulo().and_then(|p| f.valores.get(&p.id)) {
                Some(Valor::Texto(s)) if !s.trim().is_empty() => s.clone(),
                _ => nombre,
            };
            let p = pf::nueva(base, &titulo, &mut azar, Some(&f));
            (p.id.clone(), pf::poner(base, p))
        };
        e.aplicar(op).map(|_| pid)
    }

    /// La plantilla de por defecto de la vista puesta (nada: en blanco).
    pub fn plantilla_de_fila_por_defecto(&self, id: String, plantilla: Option<String>) -> bool {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let op = match (e.base(), e.vista()) {
            (Some(b), Some(v)) => pf::marcar_por_defecto(b, v, plantilla.as_deref()),
            _ => return false,
        };
        e.aplicar(op).is_some()
    }

    /// **Duplicar** («… (copia)») o **borrar** una plantilla de fila.
    pub fn duplicar_o_borrar_plantilla_de_fila(&self, id: String, plantilla: String, borrar: bool, locale: String) -> bool {
        use pindesk_bases::plantillas::fila as pf;
        let cat = pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
            &locale,
            pindesk_store::ajustes::PreferenciaIdioma::Sistema,
        ));
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let op = {
            let Some(b) = e.base() else { return false };
            let Some(p) = pf::de(b, Some(&plantilla)) else { return false };
            if borrar {
                pf::borrar(b, p, crate::ahora_ms())
            } else {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("d1", p.nombre.clone());
                pf::duplicar(b, p, &cat.t_args("col-pla-copia-de", &a), &mut azar)
            }
        };
        e.aplicar(op).is_some()
    }

    pub fn renombrar_plantilla_de_fila(&self, id: String, plantilla: String, nombre: String) -> bool {
        use pindesk_bases::plantillas::fila as pf;
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let op = {
            let Some(b) = e.base() else { return false };
            let Some(p) = pf::de(b, Some(&plantilla)) else { return false };
            pf::renombrar(b, p, nombre.trim())
        };
        e.aplicar(op).is_some()
    }
}

/// Una entrada del **historial de la fila** (Windows 8a8834e0,
/// `mesa/historial.rs`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EntradaDeHistorialMac {
    /// Su sitio en la lista que se lee (para «Recuperar este valor»).
    pub indice: u32,
    pub texto: String,
    /// «14:05 · este aparato» (y «choque al sincronizar»).
    pub pie: String,
    pub choque: bool,
    pub recuperable: bool,
}

/// Un dia del historial: `titulo` es «Hoy» o «Ayer»; si no, Swift pone la
/// fecha del dia `dia` (ordinal desde 1970).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DiaDeHistorialMac {
    pub dia: i64,
    pub titulo: Option<String>,
    pub entradas: Vec<EntradaDeHistorialMac>,
}

#[uniffi::export]
impl MesaMac {
    /// **El historial de la fila**, por dia, del mas nuevo al mas viejo.
    pub fn historial(&self, id: String, fila: String, locale: String, desfase_min: i32) -> Vec<DiaDeHistorialMac> {
        use pindesk_bases::historial::{self as h, Cambio, QueLePaso};
        let cat = pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
            &locale,
            pindesk_store::ajustes::PreferenciaIdioma::Sistema,
        ));
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return Vec::new() };
        let entradas = e.historial_de(&IdFila::new(fila));
        let Some(base) = e.base().cloned() else { return Vec::new() };
        let escribe = !e.solo_lectura();
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let vacio = cat.t("col-fmt-vacio");
        let desfase = desfase_min as i64 * 60_000;
        let hoy_local = (crate::ahora_ms() + desfase).div_euclid(86_400_000);
        let describir = |en: &pindesk_bases::historial::EntradaDeHistorial| -> String {
            match &en.cambio {
                Cambio::Valor { prop, antes, despues } => {
                    let p = base.propiedad(prop);
                    let texto = |v: &Option<Valor>| match (p, v) {
                        (Some(p), Some(v)) => {
                            let t = conversion::texto(p, v, &ctx);
                            if t.trim().is_empty() { vacio.clone() } else { t }
                        }
                        _ => vacio.clone(),
                    };
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("d1", p.map_or_else(|| prop.as_str().to_string(), |p| p.nombre.clone()));
                    a.set("d2", texto(antes));
                    a.set("d3", texto(despues));
                    cat.t_args("col-hist-valor", &a)
                }
                Cambio::Bloque { antes, despues, .. } => {
                    let texto: String = despues
                        .as_ref()
                        .or(antes.as_ref())
                        .map(pindesk_bases::interfaz::cuerpo::texto_de)
                        .unwrap_or_default()
                        .chars()
                        .take(60)
                        .collect();
                    let que = cat.t(match (antes, despues) {
                        (None, _) => "col-hist-bloque-nuevo",
                        (_, None) => "col-hist-bloque-borrado",
                        _ => "col-hist-bloque-cambiado",
                    });
                    if texto.trim().is_empty() { que } else { format!("{que}: «{}»", texto.trim()) }
                }
                Cambio::Fila(q) => cat.t(match q {
                    QueLePaso::Creada => "col-hist-creada",
                    QueLePaso::Borrada => "col-hist-borrada",
                    QueLePaso::Restaurada => "col-hist-restaurada",
                }),
            }
        };
        h::por_dia(&entradas, desfase)
            .into_iter()
            .map(|(dia, lista)| DiaDeHistorialMac {
                dia: dia.ordinal(),
                titulo: if dia.ordinal() == hoy_local {
                    Some(cat.t("col-hist-hoy"))
                } else if dia.ordinal() == hoy_local - 1 {
                    Some(cat.t("col-hist-ayer"))
                } else {
                    None
                },
                entradas: lista
                    .into_iter()
                    .map(|en| {
                        let i = entradas.iter().position(|x| std::ptr::eq(x, en)).unwrap_or(0);
                        let ms = (en.cuando + desfase).rem_euclid(86_400_000);
                        let mut pie = vec![format!("{:02}:{:02}", ms / 3_600_000, ms / 60_000 % 60)];
                        pie.push(if en.aparato.trim().is_empty() {
                            cat.t("col-hist-este-aparato")
                        } else {
                            en.aparato.clone()
                        });
                        if en.choque {
                            pie.push(cat.t("col-hist-choque"));
                        }
                        EntradaDeHistorialMac {
                            indice: i as u32,
                            texto: describir(en),
                            pie: pie.join(" · "),
                            choque: en.choque,
                            recuperable: escribe
                                && !matches!(en.cambio, Cambio::Fila(_))
                                && h::recuperar(&base.id, en).is_some(),
                        }
                    })
                    .collect(),
            })
            .collect()
    }

    /// **«Recuperar este valor»**: el antes como una edicion nueva (que
    /// tambien se apunta y se puede deshacer).
    pub fn recuperar_del_historial(&self, id: String, fila: String, indice: u32) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return false };
        let entradas = e.historial_de(&IdFila::new(fila));
        let Some(op) = entradas.get(indice as usize).and_then(|x| pindesk_bases::historial::recuperar(&e.id, x)) else {
            return false;
        };
        e.aplicar(op).is_some()
    }
}

/// **Una coleccion a la que se puede anadir un mensaje** (Windows d1c7b433,
/// `mesa/desde_chat.rs`): las propias que puedo editar, con sus plantillas.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DestinoDeMensajeMac {
    pub id: String,
    pub nombre: String,
    pub icono: Option<String>,
    pub plantillas: Vec<OpcionMac>,
}

#[uniffi::export]
impl MesaMac {
    /// Si el mensaje del chat se **convierte en coleccion** (una lista de
    /// tareas o una tabla) en vez de anadirse como fila.
    pub fn se_convierte(&self, chat: String, mensaje: String) -> bool {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        desde_chat::mensaje(&d, &chat, &mensaje).is_some_and(|m| desde_chat::se_convierte(&m))
    }

    /// Las colecciones a las que se puede anadir un mensaje.
    pub fn destinos_de_mensaje(&self) -> Vec<DestinoDeMensajeMac> {
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let repo = d.repo.borrow();
        let mut v: Vec<DestinoDeMensajeMac> = repo
            .bases()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema() && b.permisos.puede_editar(&d.yo))
            .filter_map(|b| repo.base(&b.id))
            .map(|b| DestinoDeMensajeMac {
                id: b.id.0.clone(),
                nombre: b.nombre.clone(),
                icono: b.icono.clone(),
                plantillas: b
                    .plantillas
                    .iter()
                    .filter(|p| p.borrada.is_none())
                    .map(|p| OpcionMac { id: p.id.clone(), nombre: p.nombre.clone() })
                    .collect(),
            })
            .collect();
        drop(repo);
        v.sort_by_key(|b| b.nombre.to_lowercase());
        v
    }

    /// **«Convertir en coleccion»**: la lista o la tabla del mensaje, copiada
    /// a una coleccion nueva en la pagina del chat (el mensaje queda como
    /// esta). Devuelve el id de la coleccion.
    pub fn convertir_mensaje(&self, chat: String, mensaje: String, locale: String) -> Option<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let m = desde_chat::mensaje(&d, &chat, &mensaje)?;
        let cat = pindesk_store::Catalogo::nuevo(pindesk_store::resolver_idioma(
            &locale,
            pindesk_store::ajustes::PreferenciaIdioma::Sistema,
        ));
        let r = desde_chat::convertir(&mut d, &chat, &m, &cat);
        if let Some(e) = d.estado.as_mut() {
            e.recargar();
        }
        r
    }

    /// **«Anadir a una coleccion»**: el mensaje como fila de `base` (con la
    /// plantilla, si se elige). Si trae archivo y es de otro chat, el archivo
    /// se copia al chat de la coleccion y la fila cita la copia.
    pub fn anadir_mensaje(&self, chat: String, mensaje: String, base: String, plantilla: Option<String>) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(m) = desde_chat::mensaje(&d, &chat, &mensaje) else { return false };
        let ok = desde_chat::anadir(&mut d, &chat, &m, &IdBase::new(base), plantilla.as_deref());
        if let Some(e) = d.estado.as_mut() {
            e.recargar();
        }
        ok
    }
}

/// **Del chat a las colecciones** (Windows `mesa/desde_chat.rs`).
mod desde_chat {
    use super::*;
    use pindesk_bases::conectores::filas_de_fuera::{
        self, ConvertirEnColeccion, FilasDeFuera, MensajeParaFila, NombresDeTareas, TareaParaFila,
    };
    use pindesk_bases::conectores::importador::Importador;
    use pindesk_bases::modelo::{Base, ModoMedio, RefPersona};
    use pindesk_proyecto::cuaderno::{Clase, Mensaje};

    /// El mensaje `id` (o de uid `id`) del chat.
    pub(super) fn mensaje(d: &Dentro, chat: &str, id: &str) -> Option<Mensaje> {
        let (almacen, _, _) = d.propias.as_ref()?;
        almacen
            .del_chat(chat)
            .ok()?
            .iter()
            .find(|m| m.id == id || m.uid.as_deref() == Some(id))
            .cloned()
    }

    pub(super) fn se_convierte(m: &Mensaje) -> bool {
        m.clase == Some(Clase::MiniApp)
            && matches!(
                m.miniapp.as_deref(),
                Some(pindesk_proyecto::mini::TAREAS) | Some(pindesk_proyecto::tabla::MINIAPP)
            )
    }

    /// El modo del bloque con que se pinta el mensaje en el cuerpo de una
    /// fila; nada si es solo texto (`ChatYColecciones.modoDe`).
    fn modo_de(m: &Mensaje) -> Option<ModoMedio> {
        match m.clase.as_ref()? {
            Clase::Nota | Clase::Proyecto => None,
            Clase::Imagen => Some(ModoMedio::Imagen),
            Clase::Voz => Some(ModoMedio::Audio),
            Clase::Dibujo => Some(ModoMedio::Lienzo),
            Clase::Pagina => Some(ModoMedio::Plano),
            Clase::MiniApp if m.miniapp.as_deref() == Some(pindesk_proyecto::tabla::MINIAPP) => Some(ModoMedio::Tabla),
            _ if m.nombre.to_ascii_lowercase().ends_with(".pdf") => Some(ModoMedio::Plano),
            _ => Some(ModoMedio::Archivo),
        }
    }

    /// El fichero del mensaje en el disco (`fichero_del_mensaje` de Windows).
    fn fichero(raiz: &std::path::Path, chat: &str, m: &Mensaje) -> Option<std::path::PathBuf> {
        m.ruta
            .as_deref()
            .filter(|r| !r.is_empty())
            .and_then(|rel| pindesk_proyecto::vista::ruta_real(raiz, chat, rel))
            .map(|r| pindesk_proyecto::vista::con_la_extension_del_nombre(raiz, r, &m.nombre))
            .filter(|r| r.is_file())
            .or_else(|| {
                let id = m.referencia.as_deref().filter(|r| !r.is_empty() && m.clase == Some(Clase::Dibujo))?;
                Some(pindesk_proyecto::almacen::lienzo(raiz, chat, id)).filter(|r| r.is_file())
            })
    }

    /// El archivo como mensaje nuevo del chat de `base` (`GuardaEnElChat`).
    fn copiar_al_chat(d: &Dentro, base: &Base, nombre: &str, bytes: &[u8]) -> Option<String> {
        use pindesk_proyecto::cuaderno::{self, Sello};
        let (almacen, raiz, aparato) = d.propias.as_ref()?;
        let chat = pindesk_almacen::colecciones::chat_de(base.id.as_str());
        let ruta = pindesk_proyecto::almacen::guardar_adjunto(raiz, &chat, nombre, bytes).ok()?;
        let numero = almacen.del_chat(&chat).map(|v| v.iter().map(|m| m.numero).max().unwrap_or(0) + 1).unwrap_or(1);
        let m = Mensaje::adjunto(
            cuaderno::clase_de_nombre(nombre),
            nombre,
            &ruta,
            bytes.len() as i64,
            &Sello { cuando: crate::ahora_ms(), numero, aparato: aparato.clone(), proyecto: chat.clone() },
        );
        let uid = m.uid.clone()?;
        pindesk_almacen::contrato::transaccion(&**almacen, &chat, pindesk_almacen::Espera::Duradera, |t| {
            t.anadir(vec![m]);
            Ok(())
        })
        .ok()?;
        Some(uid)
    }

    /// El mensaje listo para hacerse fila de `base` (`para_fila`).
    fn para_fila(d: &Dentro, base: &Base, chat: &str, m: &Mensaje) -> MensajeParaFila {
        let (titulo, _) = FilasDeFuera::partir_titulo(&m.texto);
        let nombre = if m.nombre.trim().is_empty() { titulo } else { m.nombre.clone() };
        let solo_texto = MensajeParaFila { uid: None, texto: m.texto.clone(), nombre, modo: None };
        let Some(modo) = modo_de(m) else {
            return solo_texto;
        };
        if chat == pindesk_almacen::colecciones::chat_de(base.id.as_str()) {
            return MensajeParaFila { uid: m.uid.clone(), modo: Some(modo), ..solo_texto };
        }
        let Some((_, raiz, _)) = d.propias.as_ref() else {
            return solo_texto;
        };
        let copia = fichero(raiz, chat, m)
            .and_then(|r| {
                let bytes = std::fs::read(&r).ok()?;
                let nombre = if m.nombre.trim().is_empty() {
                    r.file_name()?.to_string_lossy().into_owned()
                } else {
                    m.nombre.clone()
                };
                Some((nombre, bytes))
            })
            .and_then(|(nombre, bytes)| copiar_al_chat(d, base, &nombre, &bytes));
        match copia {
            Some(uid) => MensajeParaFila { uid: Some(uid), modo: Some(modo), ..solo_texto },
            None => solo_texto,
        }
    }

    pub(super) fn anadir(d: &mut Dentro, chat: &str, m: &Mensaje, id: &IdBase, plantilla: Option<&str>) -> bool {
        let Some(base) = d.repo.borrow().base(id) else { return false };
        let plantilla = plantilla.and_then(|p| base.plantillas.iter().find(|x| x.id == p && x.borrada.is_none()));
        let a = ahora();
        let mut azar = pindesk_bases::repositorio::Azar::new(crate::ahora_ms() as u64);
        let yo = d.yo.iter().next().map(|id| RefPersona { id: id.clone(), nombre: String::new() });
        let mut cx = filas_de_fuera::Contexto { hoy: a.fecha, ahora: a.hora, yo, azar: &mut azar };
        let mensaje = para_fila(d, &base, chat, m);
        let op = FilasDeFuera::de_mensaje(&base, &mensaje, plantilla, &mut cx);
        let ok = d.repo.borrow_mut().aplicar(&op).is_ok();
        let _ = d.repo.borrow_mut().tomar_cambios();
        ok
    }

    pub(super) fn convertir(d: &mut Dentro, chat: &str, m: &Mensaje, cat: &pindesk_store::Catalogo) -> Option<String> {
        let (leida, plan) = if m.miniapp.as_deref() == Some(pindesk_proyecto::mini::TAREAS) {
            let tareas: Vec<TareaParaFila> = pindesk_proyecto::colecciones::de_tareas(m, chat)
                .into_iter()
                .map(|t| TareaParaFila {
                    lista: t.nombre_lista,
                    texto: t.texto,
                    hecha: t.hecha,
                    hora: t.hora,
                    etiquetas: t.etiquetas,
                })
                .collect();
            let nombre = tareas
                .first()
                .map(|t| t.lista.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| cat.t("col-coleccion-nueva-nombre"));
            ConvertirEnColeccion::de_tareas(
                &tareas,
                &NombresDeTareas {
                    titulo: cat.t("col-sis-p-nombre"),
                    hecha: cat.t("col-sis-p-hecha"),
                    lista: cat.t("col-sis-p-lista"),
                    hora: cat.t("col-sis-p-hora"),
                    etiquetas: cat.t("col-sis-p-etiquetas"),
                },
                &nombre,
            )
        } else {
            let valores = pindesk_proyecto::colecciones::tabla_de(m)?;
            let nombre =
                if m.nombre.trim().is_empty() { cat.t("col-coleccion-nueva-nombre") } else { m.nombre.clone() };
            ConvertirEnColeccion::de_tabla(&valores, &nombre, '.')
        };
        let mut imp = Importador::new(crate::ahora_ms() as u64);
        imp.zona = "+00:00".into();
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", "\u{1}");
        let antes = cat.t_args("col-imp-antes", &a);
        imp.nombre_antes = Box::new(move |n| antes.replace('\u{1}', n));
        imp.nombre_vista = cat.t("col-vista-todos");
        let inf = imp.importar(
            &mut *d.repo.borrow_mut(),
            &leida,
            &plan,
            None,
            Some(IdFila::new(format!("chat:{chat}"))),
            "convertir",
            &mut |_| true,
        );
        let _ = d.repo.borrow_mut().tomar_cambios();
        if inf.ok() { inf.base.map(|b| b.0) } else { None }
    }
}

/// **Las plantillas propias en el almacen** (Windows `mesa/plantillas.rs`,
/// «El almacen»): un mensaje «plantilla» por plantilla en el chat reservado
/// `CHAT_DE_PLANTILLAS`, con el mismo codigo en todos los aparatos, asi que
/// viajan con la sincronizacion.
mod propias {
    use pindesk_almacen::AlmacenDeMensajes;
    use pindesk_bases::plantillas::propias;
    use pindesk_bases::servicios::PlantillaDeBase;
    use pindesk_proyecto::almacen::CHAT_DE_PLANTILLAS as CHAT;

    /// El codigo del mensaje de la plantilla `id`: el mismo en todos los
    /// aparatos (guardarla otra vez pone al dia el mismo mensaje).
    fn uid_de(id: &str) -> String {
        pindesk_proyecto::codigos::de(&format!("plantilla:{id}"))
    }

    /// Las plantillas propias, por cuando se crearon.
    pub(super) fn listar(almacen: &dyn AlmacenDeMensajes) -> Vec<PlantillaDeBase> {
        let Ok(l) = almacen.del_chat(CHAT) else {
            return Vec::new();
        };
        let mut v: Vec<(i64, String, PlantillaDeBase)> = l
            .iter()
            .filter(|m| m.miniapp.as_deref() == Some(propias::DOC))
            .filter_map(|m| {
                let p = propias::leer(&m.texto)?;
                Some((propias::creada(&m.texto).unwrap_or(m.cuando), p.id.clone(), p))
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.2).collect()
    }

    /// El chat reservado, si aun no esta (o ya llego de otro aparato): mismo
    /// id en todos, asi el proyecto se junta.
    fn asegurar_chat(raiz: &std::path::Path, ahora: i64, aparato: &str) {
        // De uno en uno con los demas que cambian la lista (Windows f93a86fb).
        let _ = pindesk_proyecto::almacen::Indice::cambiar(raiz, |indice| {
            if !indice.proyectos.iter().any(|f| f.id == CHAT) {
                let mut f = pindesk_proyecto::almacen::Ficha::nueva(
                    pindesk_proyecto::almacen::NOMBRE_DEL_CHAT_DE_PLANTILLAS,
                    ahora,
                    aparato,
                );
                f.id = CHAT.into();
                indice.proyectos.push(f);
            }
            Ok(())
        });
    }

    /// Pone o anade el mensaje de `p`.
    pub(super) fn guardar(
        almacen: &dyn AlmacenDeMensajes,
        raiz: &std::path::Path,
        aparato: &str,
        p: &PlantillaDeBase,
    ) -> bool {
        use pindesk_proyecto::cuaderno::{Clase, Mensaje};
        let ahora = crate::ahora_ms();
        asegurar_chat(raiz, ahora, aparato);
        let uid = uid_de(&p.id);
        let previo = almacen.por_uid(CHAT, &uid).ok().flatten();
        let cuando = previo.as_ref().map_or(ahora, |m| propias::creada(&m.texto).unwrap_or(m.cuando));
        let texto = propias::escribir(p, cuando);
        let numero = almacen
            .del_chat(CHAT)
            .map(|v| v.iter().map(|m| m.numero).max().unwrap_or(0) + 1)
            .unwrap_or(1);
        pindesk_almacen::contrato::transaccion(almacen, CHAT, pindesk_almacen::Espera::Duradera, |tr| {
            match previo.clone() {
                Some(m) if m.texto == texto => {}
                Some(mut m) => {
                    m.texto = texto.clone();
                    tr.poner(m);
                }
                None => tr.anadir(vec![Mensaje {
                    id: format!("plantilla-{uid}"),
                    cuando,
                    numero,
                    clase: Some(Clase::MiniApp),
                    texto: texto.clone(),
                    miniapp: Some(propias::DOC.into()),
                    proyecto: Some(CHAT.into()),
                    uid: Some(uid.clone()),
                    aparato: Some(aparato.into()).filter(|a: &String| !a.is_empty()),
                    ..Default::default()
                }]),
            }
            Ok(())
        })
        .is_ok()
    }

    pub(super) fn borrar(almacen: &dyn AlmacenDeMensajes, id: &str) -> bool {
        let uid = uid_de(id);
        pindesk_almacen::contrato::transaccion(almacen, CHAT, pindesk_almacen::Espera::Duradera, |tr| {
            tr.quitar(&[uid.clone()].into());
            Ok(())
        })
        .is_ok()
    }
}

/// Una plantilla de coleccion de serie, para «Nueva colección».
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlantillaDeSerieMac {
    pub id: String,
    /// El nombre de su grupo («Obra», «Estudios»), ya traducido.
    pub grupo: String,
    pub icono: String,
    pub nombre: String,
    pub descripcion: String,
}

/// Los textos de las plantillas (`col-plt-<clave>`, con `_` como `-`), como
/// `textos_de_serie` de Windows.
/// La zona del Mac por su desfase con UTC en minutos («+01:00»).
fn zona_de(desfase_min: i32) -> pindesk_bases::formulas::zonas::Zona {
    use pindesk_bases::formulas::zonas::Zona;
    let signo = if desfase_min < 0 { '-' } else { '+' };
    let m = desfase_min.unsigned_abs();
    Zona::de(&format!("{signo}{:02}:{:02}", m / 60, m % 60)).unwrap_or_else(Zona::utc)
}

fn textos_de_serie(locale: &str) -> impl Fn(&str) -> String {
    let idioma = pindesk_store::resolver_idioma(locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
    let c = pindesk_store::Catalogo::nuevo(idioma);
    move |k: &str| c.t(&format!("col-plt-{}", k.replace('_', "-")))
}

/// **Las plantillas de serie** de «Nueva colección» (Windows 6f5c549b), por
/// grupos: primero las de obra, luego las de estudios.
#[uniffi::export]
pub fn plantillas_de_serie(locale: String) -> Vec<PlantillaDeSerieMac> {
    use pindesk_bases::plantillas::serie::{GrupoDePlantillas, TODAS};
    let t = textos_de_serie(&locale);
    let mut v = Vec::new();
    for g in [GrupoDePlantillas::Obra, GrupoDePlantillas::Estudios] {
        for s in TODAS.iter().filter(|s| s.grupo == g) {
            v.push(PlantillaDeSerieMac {
                id: s.id.into(),
                grupo: t(g.clave()),
                icono: s.icono.into(),
                nombre: s.nombre(&t),
                descripcion: s.descripcion(&t),
            });
        }
    }
    v
}

thread_local! {
    /// El catalogo de los nombres de las colecciones del sistema (Windows
    /// `CATALOGO_DEL_SISTEMA`): uno por hilo, la primera vez que se pide.
    static CATALOGO_DEL_SISTEMA: RefCell<Option<pindesk_store::Catalogo>> = const { RefCell::new(None) };
}

fn mesa_en(raiz: &std::path::Path, locale: &str) -> Arc<MesaMac> {
    let aparato = pindesk_proyecto::identidad::Identidad::leer_o_crear(raiz, "Mac")
        .map(|i| i.yo.codigo())
        .unwrap_or_default();
    if aparato.is_empty() {
        return MesaMac::nueva();
    }
    let almacen: Arc<dyn pindesk_almacen::AlmacenDeMensajes> = pindesk_almacen::del_proceso(raiz);
    let repo = pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
        raiz,
        almacen.clone(),
        &aparato,
        Box::new(crate::ahora_ms),
        crate::ahora_ms() as u64,
    );
    let yo = repo.yo.clone();
    // **Las colecciones del sistema** (PT9, Windows `Mesa::en`): los chats,
    // mensajes y tareas de siempre, vistos como colecciones, junto a las
    // propias. Lo propio de ellas viaja en el almacen (`LoPropioQueViaja`).
    let idioma = pindesk_store::resolver_idioma(locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
    let textos = pindesk_bases::sistema::TextosDelSistemaPorClaves::new(Box::new(move |clave| {
        CATALOGO_DEL_SISTEMA.with(|c| {
            c.borrow_mut().get_or_insert_with(|| pindesk_store::Catalogo::nuevo(idioma)).t(clave)
        })
    }));
    let sistema = pindesk_bases::sistema::RepositorioDelSistema::new(
        Box::new(pindesk_proyecto::colecciones::FuenteDelAlmacen::new(raiz)),
        Box::new(pindesk_almacen::lo_propio_que_viaja::LoPropioQueViaja::new(
            pindesk_almacen::lo_propio_que_viaja::SitioEnElAlmacen::new(raiz),
            Some(raiz.join("colecciones").join("sistema")),
        )),
        Some(Box::new(pindesk_proyecto::colecciones::EscritorDelAlmacen::new(raiz))),
        Box::new(textos),
        "+00:00",
        Box::new(crate::ahora_ms),
    )
    .con_identidad(yo.clone(), &aparato);
    let combinado = Rc::new(RefCell::new(pindesk_bases::sistema::RepositorioConSistema::new(repo, sistema)));
    let para_el_inbox = combinado.clone();
    let leer_inbox: LeerInbox = Rc::new(move |bases| {
        let r = para_el_inbox.borrow();
        r.sistema.refrescar();
        r.sistema.con_foto(|foto| pindesk_bases::interfaz::inbox::Indice::de(foto, bases))
    });
    let repo: RepoCompartido = combinado;
    let propias = Some((almacen, raiz.to_path_buf(), aparato.clone()));
    Arc::new(MesaMac {
        dentro: Mutex::new(Dentro {
            repo,
            estado: None,
            yo,
            guarda: true,
            propias,
            clave: String::new(),
            leer_inbox: Some(leer_inbox),
            prestada: None,
            filtro_de: None,
        }),
        ia: Mutex::new(None),
        boton: Mutex::new(None),
    })
}

/// El nombre que se ve de un archivo enlazado: el real, o el final del enlace.
fn nombre_de_archivo(a: &pindesk_bases::modelo::RefArchivo) -> String {
    use pindesk_bases::modelo::RefArchivo;
    match a {
        RefArchivo::Mensaje(uid, d) => d.as_ref().map(|d| d.nombre.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| uid.clone()),
        RefArchivo::Enlace(u) => u
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .filter(|x| !x.is_empty() && !x.contains(':'))
            .map(str::to_string)
            .unwrap_or_else(|| u.clone()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_relacion_con_otra_base_y_un_rollup_que_cuenta_sus_filas() {
        let m = MesaMac::nueva();
        let id = m.colecciones()[0].id.clone();
        let otra = m.crear_coleccion("Proveedores".into(), "Nombre".into(), "tabla".into());
        let es = || "es".to_string();
        // La base se elige: esta primero, y la otra.
        let o = m.opciones_de_relacion(id.clone(), None, None, es()).unwrap();
        assert!(o.se_elige_la_base);
        assert_eq!(o.bases[0].id, id);
        assert!(o.bases.iter().any(|b| b.id == otra));
        let enlace = |destino: Option<String>, relacion: Option<String>, funcion: Option<&str>| EnlaceDePropiedadMac {
            destino,
            relacion,
            propiedad: None,
            funcion: funcion.map(str::to_string),
            formula: None,
        };
        assert!(m.guardar_propiedad_con(id.clone(), None, "Proveedor".into(), "relacion".into(), vec![], vec![], Some(enlace(Some(otra.clone()), None, None)), es()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let r = t.propiedades.iter().find(|p| p.nombre == "Proveedor").unwrap().id.clone();
        // Guardada, su base ya no cambia.
        let o = m.opciones_de_relacion(id.clone(), Some(r.clone()), Some(enlace(Some(id.clone()), None, None)), es()).unwrap();
        assert!(!o.se_elige_la_base);
        assert_eq!(o.destino.as_deref(), Some(otra.as_str()));
        // Un rollup por esa relacion: cuenta las filas.
        let o = m.opciones_de_relacion(id.clone(), None, None, es()).unwrap();
        assert_eq!(o.relacion.as_deref(), Some(r.as_str()));
        assert!(o.propiedades.iter().any(|p| p.nombre == "Nombre"), "{o:?}");
        assert_eq!(o.funcion.as_deref(), Some("contar"));
        assert!(o.funciones.iter().all(|f| !f.nombre.starts_with("col-")), "{o:?}");
        assert!(m.guardar_propiedad_con(id.clone(), None, "Cuántos".into(), "resumen".into(), vec![], vec![], Some(enlace(None, Some(r.clone()), Some("contar"))), es()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let c = t.propiedades.iter().find(|p| p.nombre == "Cuántos").unwrap();
        assert_eq!(c.tipo, "resumen");
        let o = m.opciones_de_relacion(id.clone(), Some(c.id.clone()), None, es()).unwrap();
        assert_eq!(o.relacion.as_deref(), Some(r.as_str()));
        assert_eq!(o.funcion.as_deref(), Some("contar"));
        // La celda de la relacion: se eligen filas de la otra base y la tabla
        // ensena sus titulos.
        let fila = t.filas[0].id.clone();
        let otras = m.filas_para_anadir(otra.clone());
        let (a, b) = if otras.len() >= 2 {
            (otras[0].clone(), otras[1].clone())
        } else {
            assert!(m.nueva_fila(otra.clone(), "Ferretería Sol".into()));
            assert!(m.nueva_fila(otra.clone(), "Áridos Norte".into()));
            let o = m.filas_para_anadir(otra.clone());
            (o[0].clone(), o[1].clone())
        };
        let c0 = m.relacion_de_celda(id.clone(), fila.clone(), r.clone()).unwrap();
        assert_eq!(c0.destino, otra);
        assert!(c0.puestas.is_empty());
        assert!(m.poner_relacion(id.clone(), fila.clone(), r.clone(), vec![a.id.clone(), b.id.clone()]));
        let c1 = m.relacion_de_celda(id.clone(), fila.clone(), r.clone()).unwrap();
        assert_eq!(c1.puestas.len(), 2);
        let t2 = m.tabla(id.clone(), String::new()).unwrap();
        let ir = t2.columnas_ids.iter().position(|c| *c == r).unwrap();
        let f2 = t2.filas.iter().find(|f| f.id == fila).unwrap();
        assert!(f2.valores[ir].contains(&a.titulo), "{:?}", f2.valores[ir]);
        let ic = t2.columnas_ids.iter().position(|x| *x == c.id).unwrap();
        assert_eq!(f2.valores[ic], "2", "el rollup cuenta las dos");
                // Un cambio en la otra base que no paso por la abierta: el rollup se
        // vuelve a consultar.
        {
            let d = m.dentro.lock().unwrap();
            let mut r = d.repo.borrow_mut();
            let f = IdFila::new(a.id.clone());
            let _ = r.aplicar(&Operacion::BorrarFilas { base: IdBase::new(otra.clone()), filas: [f].into_iter().collect() });
        }
        assert!(m.atender_cambios());
        let t3 = m.tabla(id.clone(), String::new()).unwrap();
        let f3 = t3.filas.iter().find(|f| f.id == fila).unwrap();
        assert_eq!(f3.valores[ic], "1", "tras borrar una en la otra base");
        assert!(!m.atender_cambios(), "nada mas");
                // «Usar mi ubicacion»: conserva el nombre y pone el punto.
        let g = lugar_con_punto("Obra Norte".into(), -33.45, -70.66);
        let l = lugar_de_celda(g).unwrap();
        assert_eq!(l.nombre, "Obra Norte");
        assert_eq!((l.latitud, l.longitud), (Some(-33.45), Some(-70.66)));
                // El buscador de tipos: tres grupos sin nada; «formu» solo Formula.
        assert_eq!(m.tipos_visibles(String::new(), "es-ES".into()).len(), 3);
        assert_eq!(m.tipos_visibles("FÓRMU".into(), "es-ES".into()), vec![vec!["formula".to_string()]]);
        assert!(m.tipos_visibles("zzz".into(), "es-ES".into()).is_empty());
                // Una formula: el error mientras se escribe, y se guarda su fuente.
        assert!(m.comprobar_formula(id.clone(), None, "1 +".into(), es()).is_some_and(|e| !e.is_empty()));
        assert_eq!(m.comprobar_formula(id.clone(), None, "1 + 2".into(), es()), None);
        let f = EnlaceDePropiedadMac { destino: None, relacion: None, propiedad: None, funcion: None, formula: Some("2 * 3".into()) };
        assert!(m.guardar_propiedad_con(id.clone(), None, "Seis".into(), "formula".into(), vec![], vec![], Some(f), es()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let q = t.propiedades.iter().find(|p| p.nombre == "Seis").unwrap().id.clone();
        assert_eq!(m.fuente_de_formula(id.clone(), q.clone()), "2 * 3");
        let i = t.columnas_ids.iter().position(|c| *c == q).unwrap();
        assert_eq!(t.filas[0].valores[i], "6");
    }

    #[test]
    fn un_lugar_se_lee_con_su_punto_su_enlace_o_lo_que_se_busca() {
        let l = lugar_de_celda("Obra norte (40.416775, -3.703790)".into()).unwrap();
        assert_eq!(l.nombre, "Obra norte");
        assert!((l.latitud.unwrap() - 40.416775).abs() < 1e-6 && (l.longitud.unwrap() + 3.70379).abs() < 1e-6);
        assert!(l.enlace.is_none() && l.buscar.is_none());
        let l = lugar_de_celda("Calle Mayor 3, Madrid".into()).unwrap();
        assert_eq!(l.buscar.as_deref(), Some("Calle Mayor 3, Madrid"));
        let l = lugar_de_celda("https://maps.app.goo.gl/abc".into()).unwrap();
        assert!(l.enlace.as_deref().is_some_and(|u| u.starts_with("https://")), "{l:?}");
        assert!(lugar_de_celda("  ".into()).is_none());
    }

    #[test]
    fn el_editor_del_boton_pone_acciones_y_se_guarda_con_la_propiedad() {
        use pindesk_bases::modelo::{AccionDeBoton, ConfigProp, ValorPlantilla};
        let m = MesaMac::nueva();
        let id = m.colecciones()[0].id.clone();
        assert!(m.guardar_propiedad(id.clone(), None, "Revisado".into(), "casilla".into(), vec![], vec![], "es".into()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let casilla = t.propiedades.iter().find(|p| p.nombre == "Revisado").unwrap().id.clone();
        // Uno nuevo: texto, confirmacion y «Poner un valor» en la casilla.
        m.boton_empezar(id.clone(), None);
        m.boton_texto("  Revisar  ".into());
        m.boton_confirmar(true);
        assert!(m.boton_anadir("poner".into()));
        m.boton_propiedad(0, None, casilla.clone());
        let ed = m.boton_editor("es".into()).unwrap();
        assert_eq!(ed.texto, "Revisar");
        let v = &ed.acciones[0].valores[0];
        assert_eq!(v.prop, casilla);
        assert!(v.elecciones.iter().any(|e| e.clave == "marcada" && e.puesta), "{v:?}");
        assert!(v.elecciones.iter().all(|e| !e.texto.contains("col-")), "{v:?}");
        // «Crear una fila» con un valor, y luego se quita.
        assert!(m.boton_anadir("crear".into()));
        m.boton_anadir_valor(1);
        let ed = m.boton_editor("es".into()).unwrap();
        assert_eq!(ed.acciones[1].clase, "crear");
        assert_eq!(ed.acciones[1].valores.len(), 1);
        m.boton_mover(1, -1);
        assert_eq!(m.boton_editor("es".into()).unwrap().acciones[0].clase, "crear");
        m.boton_quitar(0);
        // Se guarda con la propiedad.
        assert!(m.guardar_propiedad(id.clone(), None, "Marcar".into(), "boton".into(), vec![], vec![], "es".into()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let boton = t.propiedades.iter().find(|p| p.nombre == "Marcar").unwrap().id.clone();
        {
            let mut d = m.dentro.lock().unwrap();
            let e = d.abrir(&id).unwrap();
            let p = e.base().unwrap().propiedad(&IdProp::new(boton.clone())).unwrap().clone();
            let ConfigProp::Boton { texto, acciones, confirmar } = p.config else { panic!() };
            assert_eq!(texto, "Revisar");
            assert!(confirmar);
            assert_eq!(acciones, vec![AccionDeBoton::Poner { prop: IdProp::new(casilla.clone()), v: Some(ValorPlantilla::Fijo(Valor::Casilla(true))) }]);
        }
        // Al editarlo de nuevo se lee lo guardado; vaciar el valor y guardar.
        m.boton_empezar(id.clone(), Some(boton.clone()));
        m.boton_elegir(0, None, "vaciar".into());
        assert_eq!(m.boton_editor("es".into()).unwrap().acciones[0].valores[0].puesto, "Vaciar");
        assert!(m.guardar_propiedad(id.clone(), Some(boton.clone()), "Marcar".into(), "boton".into(), vec![], vec![], "es".into()));
        let mut d = m.dentro.lock().unwrap();
        let e = d.abrir(&id).unwrap();
        let p = e.base().unwrap().propiedad(&IdProp::new(boton)).unwrap().clone();
        assert!(matches!(&p.config, ConfigProp::Boton { acciones, .. } if acciones[0] == AccionDeBoton::Poner { prop: IdProp::new(casilla), v: None }));
    }

    #[test]
        fn un_boton_pide_confirmacion_pone_su_valor_y_se_deshace_de_una_vez() {
        use pindesk_bases::modelo::{AccionDeBoton, ConfigProp, ValorPlantilla};
        let m = MesaMac::nueva();
        let id = m.colecciones()[0].id.clone();
        assert!(m.guardar_propiedad(id.clone(), None, "Revisado".into(), "casilla".into(), vec![], vec![], "es".into()));
        assert!(m.guardar_propiedad(id.clone(), None, "Marcar".into(), "boton".into(), vec![], vec![], "es".into()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let fila = t.filas[0].id.clone();
        let props = t.propiedades.clone();
        let casilla = props.iter().find(|p| p.nombre == "Revisado").unwrap().id.clone();
        let boton = props.iter().find(|p| p.nombre == "Marcar").unwrap().id.clone();
        // Sin acciones: no hace nada y dice por que.
        let r = m.pulsar_boton(id.clone(), fila.clone(), boton.clone(), false, "es".into());
        assert_eq!(r.que, "no", "{r:?}");
        assert!(r.texto.as_deref().is_some_and(|t| !t.contains("col-")), "{r:?}");
        {
            let mut d = m.dentro.lock().unwrap();
            let e = d.abrir(&id).unwrap();
            let mut p = e.base().unwrap().propiedad(&IdProp::new(boton.clone())).unwrap().clone();
            p.config = ConfigProp::Boton {
                texto: "Revisar".into(),
                acciones: vec![AccionDeBoton::Poner { prop: IdProp::new(casilla.clone()), v: Some(ValorPlantilla::Fijo(Valor::Casilla(true))) }],
                confirmar: true,
            };
            assert!(e.guardar_propiedad(&p, &|n: &str| n.to_string()));
        }
        // La celda ensena el texto del boton.
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let i = t.columnas_ids.iter().position(|c| *c == boton).unwrap();
        assert_eq!(t.filas[0].valores[i], "Revisar");
        // Dos pulsaciones en menos de medio segundo son una (`botones::Freno`).
        let espera = || std::thread::sleep(std::time::Duration::from_millis(600));
        espera();
        let r = m.pulsar_boton(id.clone(), fila.clone(), boton.clone(), false, "es".into());
        assert_eq!(r.que, "preguntar", "{r:?}");
        assert_eq!(m.pulsar_boton(id.clone(), fila.clone(), boton.clone(), true, "es".into()).que, "nada", "el doble clic");
        espera();
        let r = m.pulsar_boton(id.clone(), fila.clone(), boton.clone(), true, "es".into());
        assert_eq!(r.que, "hecho", "{r:?}");
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let j = t.columnas_ids.iter().position(|c| *c == casilla).unwrap();
        assert!(t.filas.iter().find(|f| f.id == fila).unwrap().marcadas[j]);
        assert!(m.deshacer(id.clone()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert!(!t.filas.iter().find(|f| f.id == fila).unwrap().marcadas[j]);
    }

    #[test]
    fn la_mesa_del_almacen_guarda_lo_hecho() {
        let dir = std::env::temp_dir().join(format!("mesa-almacen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let m = mesa_en(&dir, "es");
        assert!(m.guarda());
        assert!(m.colecciones().iter().all(|c| c.sistema), "{:?}", m.colecciones());
        assert!(m.colecciones().iter().any(|c| c.sistema), "las del sistema");
        let id = m.crear_coleccion("Pedidos".into(), "Nombre".into(), "Todos".into());
        assert!(m.nueva_fila(id.clone(), "Cemento".into()));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(t.nombre, "Pedidos");
        assert_eq!(t.vistas.first().map(|v| v.nombre.as_str()), Some("Todos"));
        drop(m);
        // Otra Mesa sobre la misma raiz la encuentra con su fila.
        let otra = mesa_en(&dir, "es");
        let c: Vec<_> = otra.colecciones().into_iter().filter(|c| !c.sistema).collect();
        assert_eq!(c.len(), 1, "{c:?}");
        let t = otra.tabla(c[0].id.clone(), String::new()).unwrap();
        assert!(t.filas.iter().any(|f| f.titulo == "Cemento"), "{:?}", t.filas);
        assert!(!MesaMac::nueva().guarda());
        // Desde una plantilla de serie: con su nombre y sus filas de ejemplo.
        let ps = plantillas_de_serie("es".into());
        assert_eq!(ps.len(), 7, "{ps:?}");
        assert!(ps.iter().all(|p| !p.nombre.starts_with("col-plt") && !p.grupo.is_empty()), "{ps:?}");
        let id = otra.crear_de_serie(ps[0].id.clone(), "es".into(), "Nombre".into(), "Todos".into()).unwrap();
        let t = otra.tabla(id, String::new()).unwrap();
        assert_eq!(t.nombre, ps[0].nombre);
        assert!(!t.filas.is_empty(), "filas de ejemplo");
        assert!(otra.crear_de_serie("no-existe".into(), "es".into(), String::new(), String::new()).is_none());
        // «Mis plantillas»: guardar como plantilla, crear desde ella y borrarla.
        assert!(otra.plantillas_propias().is_empty());
        let pedidos = c[0].id.clone();
        assert_eq!(otra.guardar_como_plantilla(pedidos, true).as_deref(), Some("Pedidos"));
        let mias = otra.plantillas_propias();
        assert_eq!(mias.len(), 1, "{mias:?}");
        assert_eq!(mias[0].filas, 1);
        let nueva = otra.crear_de_propia(mias[0].id.clone(), "Nombre".into(), "Todos".into()).unwrap();
        let t = otra.tabla(nueva, String::new()).unwrap();
        assert!(t.filas.iter().any(|f| f.titulo == "Cemento"), "{:?}", t.filas);
        assert!(otra.borrar_plantilla(mias[0].id.clone()));
        assert!(otra.plantillas_propias().is_empty());
        assert!(MesaMac::nueva().plantillas_propias().is_empty());
        // Duplicar (Windows 2b66eb1e): con sus filas, sin tocar la original.
        {
            let o = mesa_en(&dir, "es");
            let id = o.colecciones().into_iter().find(|c| c.nombre == "Pedidos").unwrap().id;
            let copia = o.duplicar_base(id.clone(), "es".into()).unwrap();
            assert!(copia.aviso.contains("Pedidos (copia)"), "{copia:?}");
            let t = o.tabla(copia.id.clone(), String::new()).unwrap();
            assert!(t.filas.iter().any(|f| f.titulo == "Cemento"), "{:?}", t.filas);
            assert_eq!(o.tabla(id, String::new()).unwrap().nombre, "Pedidos");
            assert!(o.a_la_papelera(copia.id.clone(), true));
            assert!(o.borrar_para_siempre(copia.id));
        }
        // «Ver › Diseño» (Windows e2cdd250).
        {
            let o = mesa_en(&dir, "es");
            let pedidos = o.colecciones().into_iter().find(|c| c.nombre == "Pedidos").unwrap().id;
            let copia = o.duplicar_base(pedidos, "es".into()).unwrap().id;
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            assert_eq!(t.ajustar_texto, Some(false), "una tabla");
            assert!(o.alternar_ajustar_texto(copia.clone()));
            assert_eq!(o.tabla(copia.clone(), String::new()).unwrap().ajustar_texto, Some(true));
            assert!(!o.cambiar_tipo_de_vista(copia.clone(), "tabla".into()), "ya lo es");
            // Mover columnas (Windows 169182ed).
            assert!(o.guardar_propiedad(copia.clone(), None, "A".into(), "texto".into(), vec![], vec![], "es".into()));
            assert!(o.guardar_propiedad(copia.clone(), None, "B".into(), "casilla".into(), vec![], vec![], "es".into()));
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            let n = t.columnas_ids.len();
            assert_eq!(t.columnas[n - 2..], ["A".to_string(), "B".to_string()]);
            assert!(t.filas.iter().all(|f| f.marcadas.len() == n && f.valores.len() == n));
            let b = t.columnas_ids[n - 1].clone();
            assert!(o.mover_columna(copia.clone(), b.clone(), -1));
            assert!(!o.mover_columna(copia.clone(), b.clone(), -(n as i32)), "fuera");
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            assert_eq!(t.columnas[n - 2..], ["B".to_string(), "A".to_string()]);
            let f = t.filas[0].id.clone();
            assert!(o.poner_casilla_de_fila(copia.clone(), f.clone(), b, true));
            // Arrastrar una fila al final y luego al principio (orden manual).
            assert!(o.nueva_fila(copia.clone(), "Segunda".into()));
            assert!(o.nueva_fila(copia.clone(), "Tercera".into()));
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            let ids: Vec<String> = t.filas.iter().map(|x| x.id.clone()).collect();
            assert!(ids.len() > 1 && t.orden_por.is_none(), "{} {:?}", ids.len(), t.orden_por);
            {
                assert!(o.mover_fila_a(copia.clone(), ids[0].clone(), ids.len() as u32 - 1));
                let ahora: Vec<String> = o.tabla(copia.clone(), String::new()).unwrap().filas.iter().map(|x| x.id.clone()).collect();
                assert_eq!(ahora.last(), Some(&ids[0]));
                assert!(o.mover_fila_a(copia.clone(), ids[0].clone(), 0));
                assert_eq!(o.tabla(copia.clone(), String::new()).unwrap().filas[0].id, ids[0]);
                assert!(!o.mover_fila_a(copia.clone(), ids[0].clone(), 0), "ya está ahí");
            }
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            assert!(t.filas.iter().find(|x| x.id == f).unwrap().marcadas[n - 2]);
            assert!(o.cambiar_tipo_de_vista(copia.clone(), "lista".into()));
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            assert_eq!(t.vistas.iter().find(|v| Some(&v.id) == t.vista_puesta.as_ref()).unwrap().tipo, "lista");
            assert_eq!(t.ajustar_texto, None);
            assert!(!o.alternar_ajustar_texto(copia.clone()), "solo en tablas");
            assert!(o.a_la_papelera(copia.clone(), true));
            assert!(o.borrar_para_siempre(copia));
        }
        // El editor de propiedad (Windows e2cdd250).
        {
            let o = mesa_en(&dir, "es");
            let pedidos = o.colecciones().into_iter().find(|c| c.nombre == "Pedidos").unwrap().id;
            let copia = o.duplicar_base(pedidos, "es".into()).unwrap().id;
            assert!(o.tipos_de_propiedad().contains(&"seleccion".to_string()));
            assert!(!o.guardar_propiedad(copia.clone(), None, " ".into(), "texto".into(), vec![], vec![], "es".into()), "sin nombre");
            assert!(o.guardar_propiedad(copia.clone(), None, "Obra".into(), "seleccion".into(), vec!["Norte".into(), "Sur".into()], vec![], "es".into()));
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            let obra = t.propiedades.iter().find(|p| p.nombre == "Obra").unwrap().clone();
            assert_eq!(obra.tipo, "seleccion");
            assert!(obra.visible, "visible al crearla");
            assert_eq!(obra.opciones.iter().map(|x| x.nombre.as_str()).collect::<Vec<_>>(), ["Norte", "Sur"]);
            let sur = obra.opciones[1].id.clone();
            assert!(o.guardar_propiedad(copia.clone(), Some(obra.id.clone()), "Zona".into(), "seleccion".into(), vec!["Este".into()], vec![sur], "es".into()));
            let t = o.tabla(copia.clone(), String::new()).unwrap();
            let zona = t.propiedades.iter().find(|p| p.id == obra.id).unwrap();
            assert_eq!(zona.nombre, "Zona");
            assert_eq!(zona.opciones.iter().map(|x| x.nombre.as_str()).collect::<Vec<_>>(), ["Norte", "Este"]);
            assert!(o.guardar_propiedad(copia.clone(), Some(obra.id.clone()), String::new(), "texto".into(), vec![], vec![], "es".into()));
            assert_eq!(o.tabla(copia.clone(), String::new()).unwrap().propiedades.iter().find(|p| p.id == obra.id).unwrap().tipo, "texto");
            assert!(o.duplicar_propiedad(copia.clone(), obra.id.clone(), "es".into()));
            assert!(o.tabla(copia.clone(), String::new()).unwrap().propiedades.iter().any(|p| p.nombre == "Zona (copia)"));
            assert!(o.borrar_propiedad(copia.clone(), obra.id.clone()));
            assert!(o.tabla(copia.clone(), String::new()).unwrap().propiedades.iter().all(|p| p.id != obra.id));
            assert!(o.a_la_papelera(copia.clone(), true));
            assert!(o.borrar_para_siempre(copia));
        }
        // Una vista enlazada viva en el documento de una fila (Windows 43ae2041).
        {
            let o = mesa_en(&dir, "es");
            let pedidos = o.colecciones().into_iter().find(|c| c.nombre == "Pedidos").unwrap().id;
            let copia = o.duplicar_base(pedidos.clone(), "es".into()).unwrap();
            let fila = o.tabla(copia.id.clone(), String::new()).unwrap().filas[0].id.clone();
            let b = o.insertar_vista_enlazada(copia.id.clone(), fila.clone(), None, pedidos.clone()).unwrap();
            let v = o.vista_enlazada(copia.id.clone(), fila.clone(), b.clone(), "es".into()).unwrap();
            assert!(v.disponible, "{v:?}");
            assert_eq!(v.base, pedidos);
            assert!(v.columnas.iter().flat_map(|c| &c.filas).count() > 0 || v.total == 0, "{v:?}");
            assert_eq!(v.alto, 5);
            assert!(o.opcion_de_enlazada(copia.id.clone(), fila.clone(), b.clone(), "alto:10".into()));
            assert!(!o.opcion_de_enlazada(copia.id.clone(), fila.clone(), b.clone(), "alto:7".into()));
            let otra_vista = v.vistas.last().unwrap().id.clone();
            assert!(o.opcion_de_enlazada(copia.id.clone(), fila.clone(), b.clone(), format!("vista:{otra_vista}")));
            let v = o.vista_enlazada(copia.id.clone(), fila.clone(), b.clone(), "es".into()).unwrap();
            assert_eq!((v.alto, v.vista_id.as_str()), (10, otra_vista.as_str()));
            assert!(o.vista_enlazada(copia.id.clone(), fila.clone(), "no".into(), "es".into()).is_none());
            // «Ver todas» (Windows 58b4a3ea): la vista prestada no toca la base.
            let prestada = o.ver_todas(copia.id.clone(), fila.clone(), b.clone()).unwrap();
            assert_eq!(prestada, format!("{MODO_PRESTADA}{pedidos}"));
            let t = o.tabla(prestada.clone(), String::new()).unwrap();
            assert_eq!(t.nombre, "Pedidos");
            assert_eq!(t.vistas.len(), 1, "solo la prestada");
            assert!(o.tabla(pedidos.clone(), String::new()).unwrap().vistas.len() >= 1);
            // «Editar el filtro» (Windows d1376211): lo puesto vuelve al bloque.
            let token = o.editar_filtro_de_enlazada(copia.id.clone(), fila.clone(), b.clone()).unwrap();
            // Pedidos solo tiene el titulo: el filtro va sobre el.
            let titulo = o.dentro.lock().unwrap().repo.borrow().base(&IdBase::new(pedidos.clone())).unwrap().titulo().unwrap().clone();
            let op = arbol_de_filtro::operadores_de(titulo.tipo)
                .into_iter()
                .find(|x| arbol_de_filtro::clase(titulo.tipo, *x) == ClaseDeOperando::Ninguno)
                .unwrap();
            let cond = CondicionMac { prop: titulo.id.0.clone(), op: op.nombre().to_string(), valor: String::new(), grupo: 0 };
            assert!(o.poner_filtro(token.clone(), true, vec![cond.clone()]));
            assert!(o.guardar_filtro_de_enlazada());
            assert!(!o.guardar_filtro_de_enlazada(), "una sola vez");
            let token = o.editar_filtro_de_enlazada(copia.id.clone(), fila.clone(), b.clone()).unwrap();
            let f = o.tabla(token, String::new()).unwrap().filtro;
            assert_eq!(f.condiciones.len(), 1, "{f:?}");
            assert_eq!((f.condiciones[0].prop.as_str(), f.condiciones[0].op.as_str()), (cond.prop.as_str(), cond.op.as_str()));
            assert!(o.guardar_filtro_de_enlazada());
            assert!(o.a_la_papelera(copia.id.clone(), true));
            assert!(o.borrar_para_siempre(copia.id));
        }
        // La papelera de bases (Windows 9e4bba38, c3e600e5).
        let id = c[0].id.clone();
        let otra = mesa_en(&dir, "es");
        assert!(otra.poner_descripcion(id.clone(), "Lo de la obra".into()));
        assert!(otra.a_la_papelera(id.clone(), true));
        assert!(otra.colecciones().iter().all(|x| x.id != id));
        let tiradas = otra.papelera();
        assert_eq!(tiradas.len(), 1);
        assert_eq!(tiradas[0].descripcion.as_deref(), Some("Lo de la obra"));
        assert!(tiradas[0].en_papelera.is_some());
        assert!(otra.a_la_papelera(id.clone(), false));
        assert!(otra.papelera().is_empty() && otra.colecciones().iter().any(|x| x.id == id));
        assert!(!otra.borrar_para_siempre(id.clone()), "solo desde la papelera");
        assert!(otra.a_la_papelera(id.clone(), true));
        assert!(otra.borrar_para_siempre(id.clone()));
        assert!(otra.papelera().is_empty());
        assert!(mesa_en(&dir, "es").colecciones().iter().all(|x| x.id != id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_portada_y_el_inbox_de_la_mesa() {
        // Windows eb5e36ec (`mesa/portada.rs`, `mesa/inbox.rs`, `a_una_base.rs`).
        let dir = std::env::temp_dir().join(format!("mesa-inbox-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = crate::Nucleo::abrir(dir.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap().id;
        let foto = dir.join("fachada.png");
        std::fs::write(&foto, b"\x89PNG\r\n\x1a\n").unwrap();
        n.adjuntar(chat.clone(), foto.display().to_string(), None).unwrap();
        let pdf = dir.join("plano.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 x").unwrap();
        n.adjuntar(chat.clone(), pdf.display().to_string(), None).unwrap();
        let m = n.mesa("es".into());
        let p = m.portada("es".into(), 8);
        assert_eq!(p.total, 2, "{p:?}");
        assert!(p.bases.is_empty());
        assert!(p.detalle.contains('2') && !p.detalle.starts_with("mesa-"), "{p:?}");
        assert!(!p.cuentas.is_empty() && !p.cuentas.contains("mesa-"), "{p:?}");
        assert_eq!(p.recientes.len(), 2);
        assert!(!p.mas_vistas.is_empty(), "las que se hacen solas");
        let i = m.inbox("todo".into(), None, String::new(), true, 60, "es".into());
        assert_eq!(i.total, 2);
        assert_eq!(i.vistas.len(), 6);
        assert_eq!(i.dias.len(), 1);
        assert!(i.dias[0].titulo.starts_with("Hoy"), "{:?}", i.dias[0].titulo);
        assert_eq!(i.chats.iter().map(|c| c.nombre.as_str()).collect::<Vec<_>>(), vec!["Obra"]);
        let docs = m.inbox("documentos".into(), None, "plano".into(), true, 0, "es".into());
        assert_eq!(docs.total, 1);
        let el = docs.dias[0].elementos[0].clone();
        assert_eq!(el.tipo, "documento");
        assert!(!el.enlazado);
        assert!(m.ruta_del_inbox(el.chat.clone(), el.mensaje.clone()).is_some_and(|r| std::path::Path::new(&r).is_file()));
        // «Añadir a una base»: una base en blanco y una fila por elemento.
        let base = m.base_en_blanco("Entregas".into(), "es".into());
        assert!(m.bases_para_anadir().iter().any(|b| b.id == base));
        let todos: Vec<String> = i.dias.iter().flat_map(|d| d.elementos.iter().map(|e| e.uid.clone())).collect();
        let aviso = m.anadir_a_base(base.clone(), todos.clone(), "es".into()).unwrap();
        assert!(!aviso.starts_with("mesa-"), "{aviso}");
        assert_eq!(m.tabla(base.clone(), String::new()).unwrap().filas.len(), 2);
        let sin = m.inbox("sin-clasificar".into(), None, String::new(), true, 0, "es".into());
        assert_eq!(sin.total, 0, "ya estan en una base");
        assert_eq!(m.portada("es".into(), 8).bases.len(), 1);
        assert!(m.anadir_a_base("no-esta".into(), todos.clone(), "es".into()).is_none());
        // «A una fila existente»: todo en la primera fila; la segunda vez, «ya estaban».
        let filas = m.filas_para_anadir(base.clone());
        assert_eq!(filas.len(), 2);
        let aviso = m.anadir_a_fila(base.clone(), filas[0].id.clone(), todos.clone(), "es".into()).unwrap();
        assert!(aviso.contains(&filas[0].titulo), "{aviso}");
        let otra = m.anadir_a_fila(base.clone(), filas[0].id.clone(), todos.clone(), "es".into()).unwrap();
        assert_ne!(otra, aviso, "ya estaban");
        assert_eq!(m.tabla(base.clone(), String::new()).unwrap().filas.len(), 2, "sin filas nuevas");
        assert!(m.anadir_a_fila(base.clone(), "no-esta".into(), todos.clone(), "es".into()).is_none());
        // «Pegar un enlace» en esa propiedad de archivos.
        let doc = m.documento(base.clone(), filas[0].id.clone()).unwrap();
        let p = doc.propiedades.iter().find(|p| p.tipo == "archivos").unwrap().prop.clone();
        let pegar = |t: &str| m.pegar_enlace_en_fila(base.clone(), filas[0].id.clone(), p.clone(), t.into(), "es".into());
        let hecho = pegar("https://ejemplo.org/plano.pdf").unwrap();
        assert!(hecho.contains(&filas[0].titulo), "{hecho}");
        assert_eq!(pegar("https://ejemplo.org/plano.pdf"), Some(otra.clone()), "ya estaba");
        assert_ne!(pegar("dos palabras").unwrap(), hecho, "sin enlace");
        let t = m.tabla(base.clone(), String::new()).unwrap();
        let k = t.columnas_ids.iter().position(|c| *c == p).unwrap();
        // «Elegir del Inbox» en la celda de la otra fila.
        assert!(m.anadir_a_celda(base.clone(), filas[1].id.clone(), p.clone(), todos.clone(), "es".into()).unwrap().contains(&filas[1].titulo));
        let t = m.tabla(base.clone(), String::new()).unwrap();
        assert!(!t.filas.iter().find(|f| f.id == filas[1].id).unwrap().archivos[k].is_empty());
        // «Desde el equipo»: se copia al chat de la base y entra en la celda.
        let suelto = dir.join("presupuesto.txt");
        std::fs::write(&suelto, b"hola").unwrap();
        let ruta = suelto.display().to_string();
        let aviso = m.adjuntar_del_equipo(base.clone(), Some(filas[1].id.clone()), Some(p.clone()), vec![ruta.clone()], "es".into()).unwrap();
        assert!(aviso.contains(&filas[1].titulo), "{aviso}");
        let t = m.tabla(base.clone(), String::new()).unwrap();
        assert!(t.filas.iter().find(|f| f.id == filas[1].id).unwrap().archivos[k].contains(&"presupuesto.txt".to_string()));
        assert!(pindesk_almacen::por_enlazar::pendientes(&dir).is_empty(), "ya no queda apuntado");
        // Retomar: lo apuntado a medias se acaba; lo imposible, al tercer intento se deja.
        let mut medias = pindesk_almacen::por_enlazar::PorEnlazar::nuevo(IdBase::new(base.clone()));
        medias.fila = Some((IdFila::new(filas[0].id.clone()), Some(IdProp::new(p.clone()))));
        medias.ficheros = vec![(suelto.clone(), "retomado.txt".into())];
        pindesk_almacen::por_enlazar::poner(&dir, &medias).unwrap();
        let mut perdida = pindesk_almacen::por_enlazar::PorEnlazar::nuevo(IdBase::new("no-esta"));
        perdida.ficheros = vec![(suelto.clone(), "perdido.txt".into())];
        perdida.intentos = pindesk_almacen::por_enlazar::MAX_INTENTOS;
        pindesk_almacen::por_enlazar::poner(&dir, &perdida).unwrap();
        let avisos = m.retomar_por_enlazar("es".into());
        assert_eq!(avisos.len(), 2, "{avisos:?}");
        assert!(avisos.iter().any(|a| a.contains("perdido.txt")), "{avisos:?}");
        assert!(pindesk_almacen::por_enlazar::pendientes(&dir).is_empty());
        let t = m.tabla(base.clone(), String::new()).unwrap();
        assert!(t.filas.iter().find(|f| f.id == filas[0].id).unwrap().archivos[k].contains(&"retomado.txt".to_string()));
        // Sin fila: una fila nueva.
        assert!(m.adjuntar_del_equipo(base.clone(), None, None, vec![ruta], "es".into()).is_some());
        assert_eq!(m.tabla(base.clone(), String::new()).unwrap().filas.len(), 3);
        assert!(m.adjuntar_del_equipo(base.clone(), None, None, vec![dir.join("no-esta").display().to_string()], "es".into()).is_none());
        assert!(t.filas.iter().find(|f| f.id == filas[0].id).unwrap().archivos[k].contains(&"plano.pdf".to_string()));
        assert!(MesaMac::nueva().inbox("todo".into(), None, String::new(), true, 0, "es".into()).dias.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_mensaje_del_chat_va_a_una_coleccion() {
        // Windows d1c7b433 (`mesa/desde_chat.rs`).
        use pindesk_almacen::AlmacenDeMensajes;
        let dir = std::env::temp_dir().join(format!("mesa-desde-chat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = crate::Nucleo::abrir(dir.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_chat("Obra".into()).unwrap().id;
        let nota = n.escribir_nota(chat.clone(), "Pedir cemento\nTres sacos".into(), None).unwrap();
        let foto = dir.join("plano.pdf");
        std::fs::write(&foto, b"%PDF-1.4 x").unwrap();
        let adj = n.adjuntar(chat.clone(), foto.display().to_string(), None).unwrap();
        let tabla = n
            .crear_tabla_con_filas(Some(chat.clone()), "Gastos".into(), vec![vec!["Cosa".into(), "Euros".into()], vec!["Cal".into(), "12".into()]], true)
            .unwrap();
        let m = n.mesa("es".into());
        assert!(m.destinos_de_mensaje().is_empty(), "solo las propias");
        let id = m.crear_coleccion("Pedidos".into(), "Nombre".into(), "Todos".into());
        let ds = m.destinos_de_mensaje();
        assert_eq!(ds.iter().map(|d| d.id.clone()).collect::<Vec<_>>(), vec![id.clone()]);
        assert!(!m.se_convierte(chat.clone(), nota.id.clone()));
        assert!(m.se_convierte(chat.clone(), tabla.id.clone()));
        // Una nota: su primera linea es el titulo.
        assert!(m.anadir_mensaje(chat.clone(), nota.id.clone(), id.clone(), None));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert!(t.filas.iter().any(|f| f.titulo == "Pedir cemento"), "{:?}", t.filas);
        // Un archivo de otro chat se copia al chat de la coleccion.
        let chat_col = pindesk_almacen::colecciones::chat_de(&id);
        let antes = pindesk_almacen::del_proceso(&dir).del_chat(&chat_col).map(|v| v.len()).unwrap_or(0);
        assert!(m.anadir_mensaje(chat.clone(), adj.id.clone(), id.clone(), None));
        let despues = pindesk_almacen::del_proceso(&dir).del_chat(&chat_col).unwrap();
        assert!(despues.len() > antes);
        let copia = despues.iter().find(|x| x.nombre == "plano.pdf").expect("la copia en el chat de la coleccion");
        assert!(copia.ruta.as_deref().is_some_and(|r| r.starts_with("archivos/")), "{copia:?}");
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert!(t.filas.iter().any(|f| f.titulo == "plano.pdf"), "{:?}", t.filas);
        // Una tabla se convierte en coleccion nueva, con sus filas.
        let nueva = m.convertir_mensaje(chat.clone(), tabla.id.clone(), "es".into()).unwrap();
        let t = m.tabla(nueva, String::new()).unwrap();
        assert_eq!(t.nombre, "Gastos");
        assert!(t.filas.iter().any(|f| f.titulo == "Cal"), "{:?}", t.filas);
        // Plantillas de fila (Windows 5d86cbbe): desde una fila, por defecto,
        // crear con ella, duplicar y borrar.
        let f0 = m.tabla(id.clone(), String::new()).unwrap().filas.into_iter().find(|f| f.titulo == "Pedir cemento").unwrap().id;
        let pl = m.plantilla_desde_fila(id.clone(), f0, "Plantilla nueva".into()).unwrap();
        let ps = m.plantillas_de_fila(id.clone());
        assert_eq!(ps.plantillas.len(), 1);
        assert_eq!(ps.plantillas[0].nombre, "Pedir cemento");
        assert!(ps.defecto.is_none());
        assert!(m.plantilla_de_fila_por_defecto(id.clone(), Some(pl.clone())));
        assert_eq!(m.plantillas_de_fila(id.clone()).defecto.as_deref(), Some(pl.as_str()));
        let nf = m.nueva_fila_con(id.clone(), String::new(), Some(pl.clone())).unwrap();
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert!(t.filas.iter().any(|f| f.id == nf), "sin titulo: la plantilla no lo copia");
        let nf2 = m.nueva_fila_con(id.clone(), "Otra".into(), Some(pl.clone())).unwrap();
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().filas.iter().find(|f| f.id == nf2).unwrap().titulo, "Otra");
        assert!(m.renombrar_plantilla_de_fila(id.clone(), pl.clone(), "Pedido".into()));
        assert!(m.duplicar_o_borrar_plantilla_de_fila(id.clone(), pl.clone(), false, "es".into()));
        let ps = m.plantillas_de_fila(id.clone());
        assert!(ps.plantillas.iter().any(|p| p.nombre == "Pedido (copia)"), "{ps:?}");
        assert!(m.duplicar_o_borrar_plantilla_de_fila(id.clone(), pl.clone(), true, "es".into()));
        assert_eq!(m.plantillas_de_fila(id.clone()).plantillas.len(), 1);
        assert!(m.borrar_filas(id.clone(), vec![nf, nf2]));
        // Comentarios por bloque (Windows 26689aeb): un hilo, una respuesta,
        // resolver; el contador de abiertos en el documento.
        let fc = m.tabla(id.clone(), String::new()).unwrap().filas.into_iter().find(|f| f.titulo == "Pedir cemento").unwrap().id;
        let bq = m.bloque_nuevo(id.clone(), fc.clone(), None, "parrafo".into()).unwrap();
        assert!(m.documento(id.clone(), fc.clone()).unwrap().se_comenta);
        assert!(m.comentar(id.clone(), fc.clone(), bq.clone(), "¿Cuántos?".into(), None));
        let cs = m.comentarios_de_bloque(id.clone(), fc.clone(), bq.clone());
        assert_eq!(cs.hilos.len(), 1);
        assert!(m.comentar(id.clone(), fc.clone(), bq.clone(), "Tres".into(), Some(cs.hilos[0].id.clone())));
        assert_eq!(m.comentarios_de_bloque(id.clone(), fc.clone(), bq.clone()).hilos[0].respuestas[0].texto, "Tres");
        let doc = m.documento(id.clone(), fc.clone()).unwrap();
        assert_eq!(doc.bloques.iter().find(|b| b.id == bq).unwrap().comentarios, 1);
        assert!(m.resolver_comentario(id.clone(), fc.clone(), cs.hilos[0].id.clone(), true));
        let doc = m.documento(id.clone(), fc.clone()).unwrap();
        assert_eq!(doc.bloques.iter().find(|b| b.id == bq).unwrap().comentarios, 0);
        assert!(m.comentarios_de_bloque(id.clone(), fc.clone(), "otro".into()).hilos.is_empty());
        assert!(!MesaMac::nueva().documento(MesaMac::nueva().colecciones()[0].id.clone(), String::new()).is_some_and(|d| d.se_comenta));
        // Historial de la fila (Windows 8a8834e0): el cambio y «Recuperar».
        let f = m.tabla(id.clone(), String::new()).unwrap().filas.into_iter().find(|f| f.titulo == "Pedir cemento").unwrap().id;
        assert!(m.poner_titulo(id.clone(), f.clone(), "Pedir cal".into()));
        let hs = m.historial(id.clone(), f.clone(), "es".into(), 0);
        assert_eq!(hs.first().and_then(|d| d.titulo.clone()).as_deref(), Some("Hoy"), "{hs:?}");
        let e = hs.iter().flat_map(|d| &d.entradas).find(|e| e.texto.contains("Pedir cal")).expect("el cambio");
        assert!(e.recuperable && e.texto.contains("Pedir cemento"), "{e:?}");
        assert!(m.recuperar_del_historial(id.clone(), f.clone(), e.indice));
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert!(t.filas.iter().any(|x| x.titulo == "Pedir cemento"));
        assert!(!m.anadir_mensaje(chat, "no-existe".into(), id, None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_fila_se_abre_como_documento_y_se_escribe() {
        // Windows 72ef7c31 (`mesa/fila.rs`).
        let m = MesaMac::nueva();
        let id = m.colecciones()[0].id.clone();
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let f = t.filas[1].id.clone();
        let d = m.documento(id.clone(), f.clone()).unwrap();
        assert_eq!(d.titulo, t.filas[1].titulo);
        assert_eq!(d.anterior.as_deref(), Some(t.filas[0].id.as_str()));
        assert!(!d.propiedades.is_empty());
        let antes = d.bloques.len();
        // Un bloque nuevo al principio, escribir e Intro: sigue otro.
        let b = m.bloque_nuevo(id.clone(), f.clone(), None, "lista".into()).unwrap();
        let sigue = m.escribir_bloque(id.clone(), f.clone(), b.clone(), "Cemento".into(), true).unwrap();
        assert_ne!(sigue, b);
        let d = m.documento(id.clone(), f.clone()).unwrap();
        assert_eq!(d.bloques.len(), antes + 2);
        assert_eq!((d.bloques[0].estilo.as_str(), d.bloques[0].texto.as_str()), ("lista", "Cemento"));
        assert_eq!(d.bloques[1].estilo, "lista", "una lista sigue siendo lista");
        // Intro en la lista vacia: vuelve a parrafo.
        assert_eq!(m.escribir_bloque(id.clone(), f.clone(), sigue.clone(), String::new(), true).as_deref(), Some(sigue.as_str()));
        assert_eq!(m.documento(id.clone(), f.clone()).unwrap().bloques[1].estilo, "parrafo");
        // Convertir, sangrar, bajar, duplicar y borrar: cada uno un paso.
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "convertir:casilla".into()));
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "marcar".into()));
        let d = m.documento(id.clone(), f.clone()).unwrap();
        assert_eq!((d.bloques[0].estilo.as_str(), d.bloques[0].hecha), ("casilla", Some(true)));
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "convertir:destacado".into()));
        assert_eq!(m.documento(id.clone(), f.clone()).unwrap().bloques[0].estilo, "destacado");
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "bajar".into()));
        assert_eq!(m.documento(id.clone(), f.clone()).unwrap().bloques[1].id, b);
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "duplicar".into()));
        assert_eq!(m.documento(id.clone(), f.clone()).unwrap().bloques.len(), antes + 3);
        assert!(m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "borrar".into()));
        assert!(m.deshacer(id.clone()));
        assert!(m.documento(id.clone(), f.clone()).unwrap().bloques.iter().any(|x| x.id == b));
        assert!(!m.accion_de_bloque(id.clone(), f.clone(), b.clone(), "convertir:nada".into()));
        let texto = m.fila_como_texto(id.clone(), f.clone()).unwrap();
        assert!(texto.starts_with(&format!("# {}", t.filas[1].titulo)) && texto.contains("> Cemento"), "{texto}");
        assert_eq!(estilos_de_bloque().len(), 12);
        // Las propiedades se editan desde el documento.
        let d = m.documento(id.clone(), f.clone()).unwrap();
        let tx = d.propiedades.iter().find(|p| !p.solo_ver && p.opciones.is_empty() && p.casilla.is_none() && p.tipo == "texto");
        if let Some(p) = tx {
            assert!(m.poner_valor_de_fila(id.clone(), f.clone(), p.prop.clone(), "Hola".into()));
            assert_eq!(m.documento(id.clone(), f.clone()).unwrap().propiedades.iter().find(|x| x.prop == p.prop).unwrap().texto, "Hola");
        }
        if let Some(p) = d.propiedades.iter().find(|p| !p.opciones.is_empty()) {
            let o = p.opciones.last().unwrap().id.clone();
            assert!(m.poner_opciones_de_fila(id.clone(), f.clone(), p.prop.clone(), vec![o.clone()]));
            assert!(m.documento(id.clone(), f.clone()).unwrap().propiedades.iter().find(|x| x.prop == p.prop).unwrap().elegidas.contains(&o));
            assert!(m.deshacer(id.clone()));
        }
        if let Some(p) = d.propiedades.iter().find(|p| p.casilla.is_some()) {
            let v = !p.casilla.unwrap();
            assert!(m.poner_casilla_de_fila(id.clone(), f.clone(), p.prop.clone(), v));
            assert_eq!(m.documento(id.clone(), f.clone()).unwrap().propiedades.iter().find(|x| x.prop == p.prop).unwrap().casilla, Some(v));
        }
        // El modo plantilla (Windows 1f83ea5e): una vacia, su cuerpo se
        // escribe con el documento, se deshace, y los relativos.
        let pl = m.plantilla_vacia(id.clone(), "Visita".into()).unwrap();
        let modo = m.modo_plantilla(id.clone(), pl.clone()).unwrap();
        assert_eq!(modo.nombre, "Visita");
        let doc = m.documento(modo.id.clone(), modo.fila.clone()).unwrap();
        assert!(doc.bloques.is_empty() && !doc.se_comenta, "{doc:?}");
        let b = m.bloque_nuevo(modo.id.clone(), modo.fila.clone(), None, "titulo2".into()).unwrap();
        assert!(m.escribir_bloque(modo.id.clone(), modo.fila.clone(), b.clone(), "Qué revisar".into(), false).is_some());
        assert_eq!(m.documento(modo.id.clone(), modo.fila.clone()).unwrap().bloques[0].texto, "Qué revisar");
        assert!(m.deshacer(modo.id.clone()));
        assert!(m.documento(modo.id.clone(), modo.fila.clone()).unwrap().bloques[0].texto.is_empty());
        assert!(m.rehacer(modo.id.clone()));
        // Lo escrito es la plantilla: una fila nueva con ella lo trae.
        let nf = m.nueva_fila_con(id.clone(), "Lunes".into(), Some(pl.clone())).unwrap();
        assert_eq!(m.documento(id.clone(), nf.clone()).unwrap().bloques[0].texto, "Qué revisar");
        let rel = m.relativos_de_plantilla(id.clone(), pl.clone(), "es".into());
        if let Some(r) = rel.first() {
            assert!(m.poner_relativo(id.clone(), pl.clone(), r.prop.clone(), Some(r.opciones[0].id.clone())));
            let r2 = m.relativos_de_plantilla(id.clone(), pl.clone(), "es".into());
            assert_eq!(r2[0].puesto.as_deref(), Some(r.opciones[0].id.as_str()));
            assert!(!r2[0].opciones[0].nombre.starts_with("col-"), "{r2:?}");
        }
    }

    #[test]
    fn la_mesa_trae_la_muestra_y_busca_sin_tildes() {
        let m = MesaMac::nueva();
        let c = m.colecciones();
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(c[0].filas > 0);
        let t = m.tabla(c[0].id.clone(), String::new()).unwrap();
        assert_eq!(t.filas.len() as u32, t.total);
        assert!(!t.columnas.is_empty());
        assert!(t.filas.iter().all(|f| f.valores.len() == t.columnas.len()));
        let uno = t.filas.iter().find(|f| !f.titulo.is_empty()).unwrap().titulo.clone();
        let buscado = m.tabla(c[0].id.clone(), uno.to_uppercase()).unwrap();
        assert!(!buscado.filas.is_empty() && buscado.filas.len() <= t.filas.len());
        assert!(m.tabla(c[0].id.clone(), "zzzz-no-esta".into()).unwrap().filas.is_empty());
        assert!(m.tabla("no-existe".into(), String::new()).is_none());
        // «+ Nueva», borrar, deshacer y rehacer.
        let id = c[0].id.clone();
        assert!(m.nueva_fila(id.clone(), "Plano nuevo".into()));
        let t2 = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(t2.total, t.total + 1);
        assert!(t2.puede_deshacer && !t2.puede_rehacer);
        let nuevo = t2.filas.iter().find(|f| f.titulo == "Plano nuevo").unwrap().id.clone();
        assert!(m.borrar_filas(id.clone(), vec![nuevo]));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, t.total);
        assert!(m.deshacer(id.clone()));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, t.total + 1);
        assert!(m.rehacer(id.clone()));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, t.total);
        // «Ver»: ordenar al reves por el titulo... por una propiedad, agrupar y ocultar.
        let t = m.tabla(id.clone(), String::new()).unwrap();
        let p0 = t.propiedades[0].id.clone();
        assert!(m.ordenar(id.clone(), Some(p0.clone()), false));
        let o = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(o.orden_por.as_deref(), Some(p0.as_str()));
        assert!(!o.orden_asc);
        let g = t.propiedades.iter().find(|p| p.agrupable).unwrap().id.clone();
        assert!(m.agrupar(id.clone(), Some(g.clone())));
        let a = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(a.agrupar_por.as_deref(), Some(g.as_str()));
        assert!(a.filas.iter().any(|f| !f.grupo.is_empty()));
        assert_eq!(a.filas.len() as u32, a.total);
        let antes = a.columnas.len();
        assert!(m.alternar_visible(id.clone(), p0.clone()));
        let v = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(v.columnas.len() + 1, antes, "{:?}", v.columnas);
        assert!(!v.propiedades.iter().find(|p| p.id == p0).unwrap().visible);
        assert!(m.agrupar(id.clone(), None));
        // Vistas: una nueva queda puesta, se renombra y se vuelve a la primera.
        let antes = m.tabla(id.clone(), String::new()).unwrap();
        assert!(antes.tipos_nuevos.contains(&"tabla".to_string()));
        assert!(m.vista_nueva(id.clone(), "Mía".into(), "tabla".into()));
        let nv = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(nv.vistas.len(), antes.vistas.len() + 1);
        let mia = nv.vistas.iter().find(|v| v.nombre == "Mía").unwrap().id.clone();
        assert_eq!(nv.vista_puesta.as_deref(), Some(mia.as_str()));
        assert!(m.renombrar_vista(id.clone(), mia.clone(), "Otra".into()));
        assert!(m.tabla(id.clone(), String::new()).unwrap().vistas.iter().any(|v| v.nombre == "Otra"));
        assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        assert!(!m.elegir_vista(id.clone(), "no-esta".into()));
        // Pegar filas: lo que copia Excel (tabuladores) entra como filas.
        let antes_de_pegar = m.tabla(id.clone(), String::new()).unwrap().total;
        let p = m.pegar_filas(id.clone(), Some("Pegada uno\nPegada dos\n".into()), None, ".".into(), false);
        assert!(p.hecho && p.creadas == 2, "{p:?}");
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, antes_de_pegar + 2);
        assert!(!m.pegar_filas(id.clone(), Some(String::new()), None, ".".into(), false).hecho);
        // Importar: un CSV a la abierta (un paso de deshacer) y otro nuevo.
        let antes_de_importar = m.tabla(id.clone(), String::new()).unwrap().total;
        let csv = "Nombre;Precio\nUno;3\nDos;4\n".as_bytes().to_vec();
        let i = m.importar(csv.clone(), "precios.csv".into(), Some(id.clone()), "es".into());
        assert!(i.ok && i.creadas == 2 && i.base.as_deref() == Some(id.as_str()), "{i:?}");
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, antes_de_importar + 2);
        assert!(m.deshacer(id.clone()));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().total, antes_de_importar);
        let n = m.colecciones().len();
        let i = m.importar(csv, "precios.csv".into(), None, "es".into());
        assert!(i.ok && i.creadas == 2 && i.base.is_some(), "{i:?}");
        assert_eq!(m.colecciones().len(), n + 1);
        assert!(m.colecciones().iter().any(|c| c.nombre == "precios"));
        assert!(!m.importar(vec![0, 159, 146, 150], "x.xlsx".into(), None, "es".into()).ok);
        // A una tabla del chat: la cabecera y una fila por fila de la vista.
        let tb = m.a_tabla(id.clone(), false).unwrap();
        assert_eq!(tb.filas.len(), m.tabla(id.clone(), String::new()).unwrap().filas.len() + 1, "{tb:?}");
        assert!(!tb.filas[0].is_empty());
        // Exportar: la vista y la coleccion entera, en los cuatro formatos.
        for f in ["csv", "xlsx", "md", "json"] {
            let x = m.exportar(id.clone(), f.into(), false, ",".into()).unwrap();
            assert!(!x.bytes.is_empty() && x.nombre.ends_with(&format!(".{f}")), "{f}: {:?}", x.nombre);
        }
        let csv = String::from_utf8(m.exportar(id.clone(), "csv".into(), true, ",".into()).unwrap().bytes).unwrap();
        assert!(csv.lines().count() > 1 && csv.contains(';'), "{csv}");
        let md = String::from_utf8(m.exportar(id.clone(), "md".into(), false, ".".into()).unwrap().bytes).unwrap();
        assert!(md.contains('|'), "{md}");
        assert!(m.exportar(id.clone(), "pdf".into(), false, ".".into()).is_none());
        // Semana (Windows 8966a6d5): la vista de calendario en modo semana.
        if antes.tipos_nuevos.contains(&"calendario".to_string()) {
            assert!(m.vista_nueva(id.clone(), "Cal".into(), "calendario".into()));
            let s0 = m.semana(id.clone(), None, "es-ES".into(), 60).unwrap();
            assert_eq!(s0.dias.len(), 7);
            assert_eq!(s0.dias[0].dia_semana, 1, "en es-ES empieza en lunes");
            assert_eq!(s0.dias.iter().filter(|x| x.hoy).count(), 1);
            assert!(!s0.fechas.is_empty(), "la muestra tiene fecha");
            if let Some(f) = s0.fechas.first() {
                assert!(m.poner_calendario(id.clone(), Some(f.id.clone()), Some("semana".into())));
                let s = m.semana(id.clone(), None, "en-US".into(), 0).unwrap();
                assert_eq!(s.modo, "semana");
                assert_eq!(s.fecha.as_deref(), Some(f.id.as_str()));
                assert_eq!(s.dias[0].dia_semana, 7, "en en-US empieza en domingo");
                let otra = m.semana(id.clone(), Some(s.dias[0].ordinal + 7), "en-US".into(), 0).unwrap();
                assert_eq!(otra.dias[0].ordinal, s.dias[0].ordinal + 7);
                assert!(s.primer_minuto <= 8 * 60);
                // Mes (Windows fd07781e): una fila nueva el dia 10 y se mueve al 12.
                assert!(m.poner_calendario(id.clone(), None, Some("mes".into())));
                let mm = m.mes(id.clone(), Some(2026), Some(3), "es-ES".into(), 0, 3).unwrap();
                assert_eq!((mm.anio, mm.mes, mm.modo.as_str()), (2026, 3, "mes"));
                assert!(mm.semanas.len() >= 4 && mm.semanas.iter().all(|w| w.dias.len() == 7));
                let dia = |n: u32| mm.semanas.iter().flat_map(|w| &w.dias).find(|x| x.mes == 3 && x.numero == n).unwrap().ordinal;
                assert!(m.nueva_fila_el_dia(id.clone(), dia(10), "El diez".into()));
                let en = |mm: &MesMac, n: i64| {
                    mm.semanas.iter().any(|w| {
                        w.barras.iter().any(|b| b.titulo == "El diez" && (b.col0..=b.col1).any(|c| w.dias[c as usize].ordinal == n))
                    })
                };
                let mm = m.mes(id.clone(), Some(2026), Some(3), "es-ES".into(), 0, 9).unwrap();
                assert!(en(&mm, dia(10)), "{mm:?}");
                let fila = mm.semanas.iter().flat_map(|w| &w.barras).find(|b| b.titulo == "El diez").unwrap().fila.clone();
                if mm.movible {
                    assert!(m.mover_al_dia(id.clone(), fila, dia(12), 0));
                    let mm = m.mes(id.clone(), Some(2026), Some(3), "es-ES".into(), 0, 9).unwrap();
                    assert!(en(&mm, dia(12)) && !en(&mm, dia(10)));
                }
            }
            assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        } else {
            panic!("sin «calendario»: {:?}", antes.tipos_nuevos);
        }
        // Galeria (Windows fd07781e): tarjetas con su titulo y sus valores.
        if antes.tipos_nuevos.contains(&"galeria".to_string()) {
            assert!(m.vista_nueva(id.clone(), "Gal".into(), "galeria".into()));
            let g = m.galeria(id.clone(), "es".into()).unwrap();
            let n: usize = g.grupos.iter().map(|x| x.tarjetas.len()).sum();
            assert_eq!(n, m.tabla(id.clone(), String::new()).unwrap().filas.len(), "{g:?}");
            assert!(g.grupos.iter().flat_map(|x| &x.tarjetas).all(|t| t.valores.len() <= 4));
            assert!(m.poner_galeria(id.clone(), Some("g".into()), Some("encajar".into()), Some("ninguna".into())));
            let g = m.galeria(id.clone(), "es".into()).unwrap();
            assert_eq!((g.tamano.as_str(), g.ajuste.as_str(), g.portada.as_str()), ("g", "encajar", "ninguna"));
            assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        } else {
            panic!("sin «galeria»: {:?}", antes.tipos_nuevos);
        }
        // Cronograma (Windows 213187e4): renglones con su tramo, escala y fin.
        if antes.tipos_nuevos.contains(&"cronograma".to_string()) {
            assert!(m.vista_nueva(id.clone(), "Crono".into(), "cronograma".into()));
            let c = m.cronograma(id.clone(), "es-ES".into(), 0).unwrap();
            assert!(c.hasta >= c.desde && !c.marcas.is_empty(), "{c:?}");
            assert!(c.renglones.iter().any(|r| !r.carril), "{c:?}");
            // Detalles de la tarea (Windows 038643c0): inicio y fin, un paso.
            let t = c.renglones.iter().find(|r| !r.carril).unwrap().fila.clone();
            let con_fin = c.fechas.first().map(|f| f.id.clone());
            if let Some(f) = &con_fin {
                assert!(m.poner_cronograma(id.clone(), None, Some(f.clone()), false, None, false));
            }
            let f0 = m.fechas_de_tarea(id.clone(), t.clone()).unwrap();
            let fin = con_fin.as_ref().map(|_| f0.inicio + 5);
            assert!(m.poner_fechas_de_tarea(id.clone(), t.clone(), f0.inicio + 2, fin));
            let f1 = m.fechas_de_tarea(id.clone(), t.clone()).unwrap();
            assert_eq!((f1.inicio, f1.fin), (f0.inicio + 2, fin));
            assert!(m.deshacer(id.clone()));
            assert_eq!(m.fechas_de_tarea(id.clone(), t.clone()).unwrap(), f0);
            assert!(m.poner_fechas_de_tarea(id.clone(), t.clone(), f0.inicio, None));
            assert_eq!(m.fechas_de_tarea(id.clone(), t.clone()).unwrap().fin, None, "hito");
            assert!(m.poner_cronograma(id.clone(), None, None, true, None, false));
            assert!(m.poner_cronograma(id.clone(), Some("semana".into()), None, false, None, false));
            assert_eq!(m.cronograma(id.clone(), "es-ES".into(), 0).unwrap().escala, "semana");
            assert!(m.poner_cronograma(id.clone(), Some("dia".into()), None, false, None, false));
            let c = m.cronograma(id.clone(), "es-ES".into(), 0).unwrap();
            assert_eq!(c.escala, "dia");
            if let Some(f) = c.fechas.first() {
                assert!(m.poner_cronograma(id.clone(), None, Some(f.id.clone()), false, None, false));
                assert_eq!(m.cronograma(id.clone(), "es-ES".into(), 0).unwrap().fin.as_deref(), Some(f.id.as_str()));
                assert!(m.poner_cronograma(id.clone(), None, None, true, None, false));
                assert!(m.cronograma(id.clone(), "es-ES".into(), 0).unwrap().fin.is_none());
            }
            assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        } else {
            panic!("sin «cronograma»: {:?}", antes.tipos_nuevos);
        }
        // Tablero (Windows 169182ed): llevar una tarjeta a otra columna.
        if antes.tipos_nuevos.contains(&"tablero".to_string()) {
            assert!(m.vista_nueva(id.clone(), "Tab".into(), "tablero".into()));
            let sel = m.tabla(id.clone(), String::new()).unwrap().propiedades.into_iter().find(|p| p.agrupable && p.opciones.len() > 1).unwrap();
            assert!(m.agrupar(id.clone(), Some(sel.id.clone())));
            let tb = m.tablero(id.clone(), "es".into()).unwrap();
            assert!(tb.grupos.iter().any(|g| g.clave == pindesk_bases::consultas::GrupoResultado::CLAVE_VACIO), "«Sin valor» siempre: {tb:?}");
            let de = tb.grupos.iter().find(|g| g.total > 0).unwrap().clone();
            let a = tb.grupos.iter().find(|g| g.clave != de.clave && g.clave != pindesk_bases::consultas::GrupoResultado::CLAVE_VACIO).unwrap().clone();
            let f = de.subgrupos[0].filas[0].id.clone();
            let carril = a.subgrupos.first().map(|l| l.clave.clone()).unwrap_or_default();
            assert!(m.mover_tarjeta(id.clone(), f.clone(), a.clave.clone(), carril, 0));
            let tb2 = m.tablero(id.clone(), "es".into()).unwrap();
            let en = |g: &str| tb2.grupos.iter().find(|x| x.clave == g).unwrap().subgrupos.iter().flat_map(|l| &l.filas).any(|x| x.id == f);
            assert!(en(&a.clave) && !en(&de.clave));
            assert!(m.deshacer(id.clone()));
            let tb3 = m.tablero(id.clone(), "es".into()).unwrap();
            assert!(tb3.grupos.iter().find(|x| x.clave == de.clave).unwrap().subgrupos.iter().flat_map(|l| &l.filas).any(|x| x.id == f));
            assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        } else {
            panic!("sin «tablero»: {:?}", antes.tipos_nuevos);
        }
        // Lista (Windows efa14bd2): agrupada, con «+ Nueva» en un grupo.
        assert!(m.vista_nueva(id.clone(), "Lista".into(), "lista".into()));
        let sel = m.tabla(id.clone(), String::new()).unwrap().propiedades.into_iter().find(|p| p.agrupable && !p.opciones.is_empty()).unwrap();
        assert!(m.agrupar(id.clone(), Some(sel.id.clone())));
        let l = m.lista(id.clone(), "es".into()).unwrap();
        assert!(l.agrupada && !l.grupos.is_empty(), "{l:?}");
        let g = l.grupos.iter().find(|g| g.clave != "").unwrap().clone();
        assert!(m.nueva_fila_en(id.clone(), g.clave.clone(), String::new(), "En el grupo".into()));
        let l2 = m.lista(id.clone(), "es".into()).unwrap();
        let g2 = l2.grupos.iter().find(|x| x.clave == g.clave).unwrap();
        assert_eq!(g2.total, g.total + 1);
        assert!(g2.subgrupos.iter().flat_map(|s| &s.filas).any(|f| f.titulo == "En el grupo"));
        assert!(m.plegar_grupo(id.clone(), 0, g.clave.clone()));
        assert!(m.lista(id.clone(), "es".into()).unwrap().grupos.iter().find(|x| x.clave == g.clave).unwrap().plegado);
        assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        // Grafico (Windows 12be1010): una vista de grafico da sus categorias.
        assert!(m.grafico(id.clone(), "es".into()).is_none(), "la tabla no es grafico");
        if antes.tipos_nuevos.contains(&"grafico".to_string()) {
            assert!(m.vista_nueva(id.clone(), "Gráfico".into(), "grafico".into()));
            let g = m.grafico(id.clone(), "es".into()).unwrap();
            assert!(!g.ejes.is_empty(), "{g:?}");
            let eje = g.ejes[0].id.clone();
            assert!(m.poner_datos_grafico(id.clone(), eje.clone(), "contar".into(), None));
            let g = m.grafico(id.clone(), "es".into()).unwrap();
            assert_eq!(g.eje.as_deref(), Some(eje.as_str()));
            assert!(!g.barras.is_empty(), "{g:?}");
            let n: u32 = g.barras.iter().map(|b| b.filas).sum();
            assert!(n > 0);
            assert!(m.poner_forma_grafico(id.clone(), "anillo".into()));
            assert_eq!(m.grafico(id.clone(), "es".into()).unwrap().forma, "anillo");
            assert!(m.poner_forma_grafico(id.clone(), "columnas".into()));
            assert_eq!(m.grafico(id.clone(), "es".into()).unwrap().forma, "columnas");
            assert!(m.elegir_vista(id.clone(), antes.vista_puesta.clone().unwrap()));
        } else {
            panic!("sin «grafico» en los tipos nuevos: {:?}", antes.tipos_nuevos);
        }
        // Filtro: «contiene» en el titulo... en una de texto, y una de opcion.
        let tt = m.tabla(id.clone(), String::new()).unwrap();
        let total = tt.filas.len();
        let sel = tt.propiedades.iter().find(|p| p.operadores.iter().any(|o| o.clase == "opcion") && !p.opciones.is_empty()).unwrap();
        let op = sel.operadores.iter().find(|o| o.clase == "opcion").unwrap().nombre.clone();
        let c = CondicionMac { prop: sel.id.clone(), op, valor: sel.opciones[0].id.clone(), grupo: 0 };
        assert!(m.poner_filtro(id.clone(), true, vec![c.clone()]));
        let fl = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(fl.filtro.condiciones, vec![c.clone()]);
        assert!(fl.filtro.editable && fl.filtro.todas);
        assert!(fl.filas.len() < total, "{} de {}", fl.filas.len(), total);
        // Una que no existe se salta; sin condiciones, sin filtro.
        let mala = CondicionMac { prop: "no-esta".into(), op: "es".into(), valor: String::new(), grupo: 0 };
        assert!(m.poner_filtro(id.clone(), false, vec![c.clone(), mala]));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().filtro.condiciones.len(), 1);
        // Un grupo (Windows e2cdd250): «alguna» de dos, dentro de «todas».
        let otra = CondicionMac { grupo: 1, valor: sel.opciones.last().unwrap().id.clone(), ..c.clone() };
        let en_grupo = CondicionMac { grupo: 1, ..c.clone() };
        assert!(m.poner_filtro_con_grupos(id.clone(), true, vec![false, true], vec![en_grupo.clone(), otra.clone()]));
        let fg = m.tabla(id.clone(), String::new()).unwrap().filtro;
        assert!(fg.editable, "{fg:?}");
        assert_eq!(fg.grupos, vec![false], "el vacio no se guarda");
        assert_eq!(fg.condiciones, vec![en_grupo, otra]);
        assert!(m.poner_filtro(id.clone(), true, Vec::new()));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().filas.len(), total);
        // Calculos al pie: contar en una columna.
        let p = tt.propiedades[0].id.clone();
        assert!(m.poner_calculo(id.clone(), p.clone(), "contar".into()));
        let cc = m.tabla(id.clone(), String::new()).unwrap();
        let pc = cc.propiedades.iter().find(|x| x.id == p).unwrap();
        assert_eq!(pc.calculo, "contar");
        assert_eq!(pc.resultado, cc.filas.len().to_string(), "{pc:?}");
        assert!(m.poner_calculo(id.clone(), p.clone(), "ninguno".into()));
        assert!(m.tabla(id.clone(), String::new()).unwrap().propiedades.iter().find(|x| x.id == p).unwrap().resultado.is_empty());
        assert!(!m.poner_calculo(id.clone(), p, "no-es".into()));
        assert_eq!(clave_de_calculo("pct_no_vacias".into()), "col-calc-pct-no-vacias");
        // El titulo de una fila.
        let f = nv.filas[0].id.clone();
        assert!(m.poner_titulo(id.clone(), f.clone(), "Cambiado".into()));
        assert!(m.tabla(id.clone(), String::new()).unwrap().filas.iter().any(|x| x.id == f && x.titulo == "Cambiado"));
        assert!(m.tabla(id.clone(), String::new()).unwrap().filas.iter().all(|f| f.grupo.is_empty()));
    }
}
