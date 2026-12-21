//! **Lo propio de las colecciones del sistema, donde toca** (porte de
//! `bases/sistema/LoPropioQueViaja.kt` de Android 0.287.0): en vez de un
//! archivo local por coleccion ([`LoPropioEnDisco`]), lo que el usuario anade
//! a Chats, Mensajes, Tareas, Archivos, Fotos, Lienzos y Grabaciones vive en
//! el almacen y viaja con la sincronizacion como cualquier mensaje:
//!
//! | Que | Donde |
//! |---|---|
//! | El esquema propio de cada coleccion | Un documento `basedatos` con `fuente = "sistema:<n>"` en el chat «Mesa» ([`crate::sistema`]) |
//! | Los valores de un chat | `propiedades` de su ficha → `{"sistema:chats":{"<prop>":v}}` («Mensajes guardados»: en la ficha de Mesa, [`sistema::GUARDADOS`]) |
//! | Los de un mensaje, archivo, foto, lienzo o grabacion | `propiedades` del mensaje → `{"sistema:<n>":{"<prop>":v}}` |
//! | Los de una tarea | `propiedades` del mensaje de su lista → `{"sistema:tareas#<marcador>":{"<prop>":v}}` |
//!
//! Al guardar, el esquema se junta a tres bandas con lo que haya (lo que
//! llego entre medias no se pisa) y los valores se escriben **clave a clave**
//! (solo las diferencias con lo que se entrego). Un mensaje al que se le quita
//! su ultimo valor vuelve a quedar sin `propiedades` (el mismo JSON que antes
//! de tenerlas). Las tareas nombradas por su posicion (`#i<n>`) no guardan
//! nada: primero necesitan su marcador.
//!
//! **Migra una vez** lo del archivo local de antes ([`LoPropioQueViaja::migrar`]).
//!
//! **`filaEstable`**: una tarea nombrada por su posicion recibe su marcador
//! al ponerle su primer valor (si la puerta deja escribirlo en su lista), y
//! sus valores se guardan ya con el.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use pindesk_bases::formato::{basedatos, valores_en_disco};
use pindesk_bases::json::{self, Json};
use pindesk_bases::modelo::*;
use pindesk_bases::sistema::{
    AlmacenDeLoPropio, BaseDelSistema, ChatDelSistema, LoPropio, LoPropioEnDisco, PropsDelSistema,
};
use pindesk_frase::marcador;
use pindesk_proyecto::almacen::{self, Ficha, Indice};
use pindesk_proyecto::cuaderno::{self, Clase, Cuaderno, Mensaje};

use crate::sistema;

/// La clave de `propiedades` en mensajes y fichas.
pub const PROPIEDADES: &str = "propiedades";
/// El `chat` de las filas del sistema: el esquema leido se compara con el fijo.
const CHAT_DE_LAS_FILAS: &str = "sistema";
/// El registro del esquema que marca **una propiedad borrada del todo**:
/// `{"cuando":ms,"id":"<prop>","k":"pq"}`.
pub const K_QUITADA: &str = "pq";
/// Lo que se espera antes de limpiar los valores de una propiedad borrada.
pub const GRACIA_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Cuantos mensajes o chats se limpian, como mucho, en cada guardado.
pub const TOPE_DE_LIMPIEZA: usize = 50;

/// `sistema:tareas#`
fn prefijo_de_tarea() -> String {
    format!("{}#", BaseDelSistema::Tareas.id().as_str())
}

/// La clave de los valores de una tarea en `propiedades` del mensaje de su lista.
pub fn clave_de_tarea(marca: &str) -> String {
    format!("{}{marca}", prefijo_de_tarea())
}

/// Las colecciones cuyas filas son mensajes, por su id.
fn de_mensajes(k: &str) -> Option<BaseDelSistema> {
    [
        BaseDelSistema::Mensajes,
        BaseDelSistema::Archivos,
        BaseDelSistema::Fotos,
        BaseDelSistema::Lienzos,
        BaseDelSistema::Grabaciones,
    ]
    .into_iter()
    .find(|b| b.id().as_str() == k)
}

fn unico(m: &Mensaje) -> String {
    m.uid.clone().unwrap_or_else(|| m.id.clone())
}

fn es_lista(m: &Mensaje) -> bool {
    m.clase == Some(Clase::MiniApp) && m.miniapp.as_deref() == Some(pindesk_proyecto::mini::TAREAS)
}

fn fila_de_tarea(lista: &Mensaje, marca: &str) -> IdFila {
    IdFila::new(format!("tarea:{}#{marca}", unico(lista)))
}

/// `#i<n>`: la posicion de una tarea sin marcador.
fn posicion(marca: &str) -> Option<usize> {
    let n = marca.strip_prefix('i')?;
    (!n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        .then(|| n.parse().ok())
        .flatten()
}

/// La lista (uid o id) y el marcador de una fila `tarea:<lista>#<marca>`.
fn partes_de_tarea(fila: &IdFila) -> Option<(&str, &str)> {
    fila.as_str().strip_prefix("tarea:")?.rsplit_once('#')
}

fn a_json(v: &serde_json::Value) -> Option<Json> {
    json::leer(&serde_json::to_string(v).ok()?)
}

fn de_json(j: &Json) -> serde_json::Value {
    serde_json::from_str(&json::escribir(j)).unwrap_or(serde_json::Value::Null)
}

type Props = serde_json::Map<String, serde_json::Value>;

fn props_de(resto: &Props) -> Option<&Props> {
    resto.get(PROPIEDADES).and_then(|v| v.as_object())
}

/// `resto` con `propiedades` nuevas (`None` = sin la clave).
fn con_props(resto: &Props, props: Option<Props>) -> Props {
    let mut r = resto.clone();
    match props {
        Some(p) => r.insert(PROPIEDADES.into(), serde_json::Value::Object(p)),
        None => r.remove(PROPIEDADES),
    };
    r
}

/// `propiedades` con los `cambios` (`None` = quitar) bajo `clave`. **Nunca un
/// objeto vacio**: sin nada dentro, la clave se va; sin claves, `None`.
pub fn con_cambios(
    props: Option<&Props>,
    clave: &str,
    cambios: &BTreeMap<IdProp, Option<Valor>>,
) -> Option<Props> {
    let mut dentro = props
        .and_then(|p| p.get(clave))
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    for (p, v) in cambios {
        match v {
            None => {
                dentro.remove(p.as_str());
            }
            Some(v) => {
                dentro.insert(p.as_str().into(), de_json(&valores_en_disco::escribir(v)));
            }
        }
    }
    let mut todo = props.cloned().unwrap_or_default();
    if dentro.is_empty() {
        todo.remove(clave);
    } else {
        todo.insert(clave.into(), serde_json::Value::Object(dentro));
    }
    (!todo.is_empty()).then_some(todo)
}

fn sin_clave(props: Option<&Props>, clave: &str) -> Option<Props> {
    let mut p = props?.clone();
    p.remove(clave);
    (!p.is_empty()).then_some(p)
}

/// Un esquema sin nada propio: no merece crear el chat «Mesa».
pub fn vacio(e: &Base) -> bool {
    e.propiedades.is_empty()
        && e.vistas.is_empty()
        && e.plantillas.is_empty()
        && e.reglas.is_empty()
}

/// **Lo que se guarda del esquema de una coleccion del sistema**: de las
/// calculadas, solo las que el usuario ajusto (sin sus opciones y sin su
/// nombre si es el de serie); de las vistas de serie, solo las cambiadas, y con
/// el nombre vacio si es el de serie. Lo propio, entero.
pub fn reducir(esquema: &Base, fija: &Base) -> Base {
    let propiedades = esquema
        .propiedades
        .iter()
        .filter_map(|p| {
            let Some(f) = fija.propiedad(&p.id) else {
                return (!PropsDelSistema::es_del_sistema(&p.id)).then(|| p.clone());
            };
            let nombre = if p.nombre == f.nombre {
                String::new()
            } else {
                p.nombre.clone()
            };
            if nombre.is_empty()
                && p.orden == f.orden
                && p.oculta == f.oculta
                && p.descripcion == f.descripcion
                && p.ver_en_ficha == f.ver_en_ficha
                && p.resto.is_none()
            {
                return None;
            }
            let config = match &f.config {
                ConfigProp::Opciones(o) => ConfigProp::Opciones(Opciones {
                    opciones: Vec::new(),
                    ..o.clone()
                }),
                c => c.clone(),
            };
            Some(Propiedad {
                nombre,
                config,
                ..p.clone()
            })
        })
        .collect();
    let vistas = esquema
        .vistas
        .iter()
        .filter_map(|v| match fija.vistas.iter().find(|f| f.id == v.id) {
            None => Some(v.clone()),
            Some(f) if v == f => None,
            Some(f) if v.nombre == f.nombre => Some(Vista {
                nombre: String::new(),
                ..v.clone()
            }),
            Some(_) => Some(v.clone()),
        })
        .collect();
    Base {
        propiedades,
        vistas,
        ..esquema.clone()
    }
}

/// **Donde vive lo que viaja**: los mensajes y los chats (las fichas).
pub trait SitioDeLoPropio {
    /// Todos los mensajes, los del chat «Mesa» incluidos.
    fn mensajes(&self) -> Vec<Mensaje>;
    /// Reescribe los `cambiados` (su texto y sus `propiedades`) y anade los
    /// `nuevos` (en el chat de su `proyecto`).
    fn escribir(&mut self, cambiados: &[Mensaje], nuevos: &[Mensaje]);
    fn chats(&self) -> Vec<Ficha>;
    fn guardar_chat(&mut self, f: &Ficha);
}

/// El sitio de verdad: `proyectos/indice.json` y los cuadernos de cada chat.
pub struct SitioEnElAlmacen {
    raiz: PathBuf,
    /// Codigo unico de cada mensaje leido → la carpeta de su chat.
    donde: RefCell<HashMap<String, PathBuf>>,
}

impl SitioEnElAlmacen {
    pub fn new(raiz: impl Into<PathBuf>) -> Self {
        SitioEnElAlmacen {
            raiz: raiz.into(),
            donde: RefCell::default(),
        }
    }
}

impl SitioDeLoPropio for SitioEnElAlmacen {
    fn mensajes(&self) -> Vec<Mensaje> {
        let mut todos = Vec::new();
        let mut donde = self.donde.borrow_mut();
        donde.clear();
        for f in Indice::leer(&self.raiz).proyectos {
            let carpeta = almacen::carpeta(&self.raiz, &f.id);
            let Ok(c) = Cuaderno::leer_de(&carpeta) else {
                continue;
            };
            for mut m in c.mensajes {
                // El cuaderno no siempre guarda su chat: el de Mesa se sabe por la carpeta.
                if f.id == sistema::CHAT && m.proyecto.is_none() {
                    m.proyecto = Some(sistema::CHAT.into());
                }
                donde.insert(unico(&m), carpeta.clone());
                todos.push(m);
            }
        }
        todos
    }

    fn escribir(&mut self, cambiados: &[Mensaje], nuevos: &[Mensaje]) {
        let donde = self.donde.borrow();
        for m in cambiados {
            let Some(carpeta) = donde.get(&unico(m)) else {
                continue;
            };
            let _ = cuaderno::cambiar(carpeta, &m.id, |x| {
                let props = m.resto.get(PROPIEDADES).cloned();
                let mismo = x.texto == m.texto && x.resto.get(PROPIEDADES) == props.as_ref();
                if mismo {
                    return false;
                }
                x.texto = m.texto.clone();
                match props {
                    Some(p) => x.resto.insert(PROPIEDADES.into(), p),
                    None => x.resto.remove(PROPIEDADES),
                };
                true
            });
        }
        for m in nuevos {
            let chat = m.proyecto.as_deref().unwrap_or(sistema::CHAT);
            let _ = cuaderno::anadir(&almacen::carpeta(&self.raiz, chat), m);
        }
    }

    fn chats(&self) -> Vec<Ficha> {
        Indice::leer(&self.raiz).proyectos
    }

    fn guardar_chat(&mut self, f: &Ficha) {
        let Ok(mut indice) = Indice::leer_si_esta(&self.raiz) else {
            if !almacen::ruta(&self.raiz).exists() {
                let indice = Indice {
                    proyectos: vec![f.clone()],
                    resto: Default::default(),
                };
                let _ = indice.guardar(&self.raiz);
            }
            return;
        };
        match indice.proyectos.iter_mut().find(|x| x.id == f.id) {
            Some(x) => x.resto = f.resto.clone(),
            None => indice.proyectos.push(f.clone()),
        }
        let _ = indice.guardar(&self.raiz);
    }
}

/// La ficha del chat «Mesa», igual en todos los aparatos.
pub fn ficha_de_mesa() -> Ficha {
    Ficha {
        id: sistema::CHAT.into(),
        nombre: sistema::NOMBRE.into(),
        uid: Some(sistema::UID_DEL_CHAT.into()),
        creado: sistema::NACIO,
        aparato: Some(sistema::APARATO.into()),
        tocado: sistema::NACIO,
        ..Default::default()
    }
}

/// El documento de esquema de `b` en el chat «Mesa».
pub fn documento(b: BaseDelSistema, texto: String) -> Mensaje {
    let uid = sistema::uid_de(b.nombre());
    Mensaje {
        id: format!("base-{uid}"),
        cuando: sistema::NACIO,
        clase: Some(Clase::MiniApp),
        texto,
        miniapp: Some(basedatos::DOC.into()),
        proyecto: Some(sistema::CHAT.into()),
        uid: Some(uid),
        aparato: Some(sistema::APARATO.into()),
        ..Default::default()
    }
}

/// Lo leido de una vez para todas las colecciones.
struct Lectura {
    textos: HashMap<BaseDelSistema, String>,
    propios: HashMap<BaseDelSistema, LoPropio>,
    /// Los valores de una tarea que estan en otra lista (la tarea se movio):
    /// fila → codigo de aquel mensaje.
    adoptados: HashMap<IdFila, String>,
    mensajes: Vec<Mensaje>,
    chats: Vec<Ficha>,
}

impl Lectura {
    fn mensaje(&self, clave: &str) -> Option<&Mensaje> {
        self.mensajes
            .iter()
            .find(|m| m.uid.as_deref() == Some(clave))
            .or_else(|| self.mensajes.iter().find(|m| m.id == clave))
    }
}

#[derive(Clone)]
struct Entregado {
    propio: Option<LoPropio>,
    texto: Option<String>,
}

/// Lo que se va a escribir de una vez.
#[derive(Default)]
struct Lote {
    cambiados: BTreeMap<String, Mensaje>,
    nuevos: Vec<Mensaje>,
    chats: BTreeMap<String, Ficha>,
}

impl Lote {
    fn mensaje(&self, l: &Lectura, clave: &str) -> Option<Mensaje> {
        let m = l.mensaje(clave)?;
        Some(
            self.cambiados
                .get(&unico(m))
                .cloned()
                .unwrap_or_else(|| m.clone()),
        )
    }
    fn poner(&mut self, m: Mensaje) {
        self.cambiados.insert(unico(&m), m);
    }
    fn chat(&self, l: &Lectura, id: &str) -> Option<Ficha> {
        self.chats
            .get(id)
            .cloned()
            .or_else(|| l.chats.iter().find(|f| f.id == id).cloned())
    }
    fn escribir(self, sitio: &mut dyn SitioDeLoPropio) {
        let cambiados: Vec<Mensaje> = self.cambiados.into_values().collect();
        sitio.escribir(&cambiados, &self.nuevos);
        for f in self.chats.values() {
            sitio.guardar_chat(f);
        }
    }
}

/// La fila de la coleccion de chats de una ficha.
fn id_de_chat(f: &Ficha) -> String {
    if f.es_guardados() {
        ChatDelSistema::GENERAL.into()
    } else {
        f.id.clone()
    }
}

pub struct LoPropioQueViaja<S: SitioDeLoPropio> {
    sitio: RefCell<S>,
    /// La carpeta de [`LoPropioEnDisco`] que hay que migrar.
    viejo: Option<PathBuf>,
    /// El esquema de serie de cada coleccion ([`reducir`]).
    fija: Option<Box<dyn Fn(BaseDelSistema) -> Base>>,
    reloj: Box<dyn Fn() -> i64>,
    /// Si se puede escribir el marcador de una tarea en esta lista
    /// (`PuertaDelMarcador`). Por omision, si.
    puerta: Box<dyn Fn(&Mensaje) -> bool>,
    azar: RefCell<Box<dyn FnMut(usize) -> usize>>,
    entregado: RefCell<HashMap<BaseDelSistema, Entregado>>,
    migrado: Cell<bool>,
    /// Lo que no encontro sitio en la ultima migracion (se queda en el `.migrado`).
    sin_sitio: Cell<usize>,
}

impl<S: SitioDeLoPropio> LoPropioQueViaja<S> {
    pub fn new(sitio: S, viejo: Option<PathBuf>) -> Self {
        let mut semilla = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9, |d| d.as_nanos() as u64)
            | 1;
        LoPropioQueViaja {
            sitio: RefCell::new(sitio),
            migrado: Cell::new(viejo.is_none()),
            viejo,
            fija: None,
            reloj: Box::new(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as i64)
            }),
            puerta: Box::new(|_| true),
            azar: RefCell::new(Box::new(move |n| {
                semilla ^= semilla << 13;
                semilla ^= semilla >> 7;
                semilla ^= semilla << 17;
                (semilla % n.max(1) as u64) as usize
            })),
            entregado: RefCell::default(),
            sin_sitio: Cell::new(0),
        }
    }

    pub fn con_fija(mut self, fija: impl Fn(BaseDelSistema) -> Base + 'static) -> Self {
        self.fija = Some(Box::new(fija));
        self
    }

    pub fn con_reloj(mut self, reloj: impl Fn() -> i64 + 'static) -> Self {
        self.reloj = Box::new(reloj);
        self
    }

    pub fn con_puerta(mut self, puerta: impl Fn(&Mensaje) -> bool + 'static) -> Self {
        self.puerta = Box::new(puerta);
        self
    }

    pub fn con_azar(mut self, azar: impl FnMut(usize) -> usize + 'static) -> Self {
        self.azar = RefCell::new(Box::new(azar));
        self
    }

    pub fn sin_sitio(&self) -> usize {
        self.sin_sitio.get()
    }

    pub fn sitio(&self) -> std::cell::Ref<'_, S> {
        self.sitio.borrow()
    }

    fn migrar_si_falta(&self) {
        if !self.migrado.get() {
            self.migrar();
            self.migrado.set(true);
        }
    }

    // ───────────────────────── Leer ─────────────────────────

    fn leer_todo(&self) -> Lectura {
        let sitio = self.sitio.borrow();
        let mensajes = sitio.mensajes();
        let chats = sitio.chats();
        drop(sitio);
        let mut textos = HashMap::new();
        for m in &mensajes {
            if sistema::es_esquema(m) {
                if let Some(b) = sistema::base_de(m.uid.as_deref())
                    .and_then(|n| BaseDelSistema::TODAS.into_iter().find(|b| b.nombre() == n))
                {
                    textos.entry(b).or_insert_with(|| m.texto.clone());
                }
            }
        }
        let mut esquemas = HashMap::new();
        for (b, t) in &textos {
            if let Some(e) = basedatos::leer(t, &b.id(), CHAT_DE_LAS_FILAS).ok() {
                esquemas.insert(*b, e);
            }
        }
        let mut valores: HashMap<BaseDelSistema, BTreeMap<IdFila, BTreeMap<IdProp, Valor>>> =
            HashMap::new();
        let poner = |valores: &mut HashMap<_, BTreeMap<IdFila, BTreeMap<IdProp, Valor>>>,
                     b: BaseDelSistema,
                     fila: IdFila,
                     crudo: Option<&serde_json::Value>| {
            let Some(e) = esquemas.get(&b) else { return };
            let Some(crudo) = crudo.and_then(|c| c.as_object()) else {
                return;
            };
            let v = valores_de(crudo, e);
            if !v.is_empty() {
                valores.entry(b).or_default().insert(fila, v);
            }
        };
        let prefijo = prefijo_de_tarea();
        let mut huerfanos: HashMap<String, Vec<(String, serde_json::Value)>> = HashMap::new();
        for m in &mensajes {
            let Some(props) = props_de(&m.resto) else {
                continue;
            };
            let marcas = if es_lista(m) {
                marcador::en_documento(&m.texto)
            } else {
                HashMap::new()
            };
            for (k, v) in props {
                if let Some(marca) = k.strip_prefix(&prefijo) {
                    if marcas.contains_key(marca) {
                        poner(
                            &mut valores,
                            BaseDelSistema::Tareas,
                            fila_de_tarea(m, marca),
                            Some(v),
                        );
                    } else {
                        huerfanos
                            .entry(marca.to_string())
                            .or_default()
                            .push((unico(m), v.clone()));
                    }
                } else if let Some(b) = de_mensajes(k) {
                    poner(
                        &mut valores,
                        b,
                        IdFila::new(format!("msg:{}", unico(m))),
                        Some(v),
                    );
                }
            }
        }
        // Una tarea que se movio de lista lleva su marcador, pero sus valores
        // se quedaron en la lista de antes: si solo hay un sitio, son suyos.
        let mut adoptados = HashMap::new();
        if !huerfanos.is_empty() {
            for l in mensajes.iter().filter(|m| es_lista(m)) {
                for marca in marcador::en_documento(&l.texto).keys() {
                    let fila = fila_de_tarea(l, marca);
                    let ya = valores
                        .get(&BaseDelSistema::Tareas)
                        .is_some_and(|v| v.contains_key(&fila))
                        || props_de(&l.resto)
                            .is_some_and(|p| p.contains_key(&clave_de_tarea(marca)));
                    if ya {
                        continue;
                    }
                    let Some([(de, v)]) = huerfanos.get(marca).map(Vec::as_slice) else {
                        continue;
                    };
                    poner(&mut valores, BaseDelSistema::Tareas, fila.clone(), Some(v));
                    if valores
                        .get(&BaseDelSistema::Tareas)
                        .is_some_and(|v| v.contains_key(&fila))
                    {
                        adoptados.insert(fila, de.clone());
                    }
                }
            }
        }
        for f in &chats {
            let Some(props) = props_de(&f.resto) else {
                continue;
            };
            if f.id != sistema::CHAT {
                poner(
                    &mut valores,
                    BaseDelSistema::Chats,
                    IdFila::new(format!("chat:{}", id_de_chat(f))),
                    props.get(BaseDelSistema::Chats.id().as_str()),
                );
            } else {
                poner(
                    &mut valores,
                    BaseDelSistema::Chats,
                    IdFila::new(format!("chat:{}", ChatDelSistema::GENERAL)),
                    props.get(sistema::GUARDADOS),
                );
            }
        }
        let propios = esquemas
            .into_iter()
            .map(|(b, e)| {
                let v = valores.remove(&b).unwrap_or_default();
                (
                    b,
                    LoPropio {
                        esquema: e,
                        valores: v,
                    },
                )
            })
            .collect();
        Lectura {
            textos,
            propios,
            adoptados,
            mensajes,
            chats,
        }
    }

    // ───────────────────────── Escribir ─────────────────────────

    fn crear_mesa(&self, l: &Lectura, lote: &mut Lote) {
        if lote.chat(l, sistema::CHAT).is_none() {
            lote.chats.insert(sistema::CHAT.into(), ficha_de_mesa());
        }
    }

    /// Lleva los `cambios` de `fila` a su mensaje o a su ficha. `todos`: sus
    /// valores como quedan (una tarea adoptada se escribe entera). Devuelve si
    /// encontro donde.
    fn poner_en_su_sitio(
        &self,
        b: BaseDelSistema,
        fila: &IdFila,
        cambios: &BTreeMap<IdProp, Option<Valor>>,
        todos: &BTreeMap<IdProp, Valor>,
        ahora: &Lectura,
        lote: &mut Lote,
    ) -> bool {
        let r = fila.as_str();
        if let Some(id) = r.strip_prefix("chat:") {
            if b != BaseDelSistema::Chats {
                return false;
            }
            let general = id == ChatDelSistema::GENERAL;
            if general {
                self.crear_mesa(ahora, lote);
            }
            let ficha = if general {
                lote.chat(ahora, sistema::CHAT)
            } else {
                lote.chat(ahora, id)
            };
            let Some(mut f) = ficha else { return false };
            let clave = if general {
                sistema::GUARDADOS.to_string()
            } else {
                b.id().as_str().to_string()
            };
            let props = con_cambios(props_de(&f.resto), &clave, cambios);
            if props.as_ref() != props_de(&f.resto) {
                f.resto = con_props(&f.resto, props);
                lote.chats.insert(f.id.clone(), f);
            }
            true
        } else if let Some(clave) = r.strip_prefix("msg:") {
            if de_mensajes(b.id().as_str()).is_none() {
                return false;
            }
            let Some(mut m) = lote.mensaje(ahora, clave) else {
                return false;
            };
            let props = con_cambios(props_de(&m.resto), b.id().as_str(), cambios);
            if props.as_ref() != props_de(&m.resto) {
                m.resto = con_props(&m.resto, props);
                lote.poner(m);
            }
            true
        } else if r.starts_with("tarea:") {
            if b != BaseDelSistema::Tareas {
                return false;
            }
            let Some((lista, marca)) = partes_de_tarea(fila) else {
                return false;
            };
            // Por su posicion no se guarda nada: primero recibe su marcador.
            if marca.is_empty() || posicion(marca).is_some() {
                return false;
            }
            let Some(mut m) = lote.mensaje(ahora, lista) else {
                return false;
            };
            let clave = clave_de_tarea(marca);
            let de = ahora.adoptados.get(fila);
            let props = match de {
                None => con_cambios(props_de(&m.resto), &clave, cambios),
                Some(_) => {
                    let todos = todos
                        .iter()
                        .map(|(k, v)| (k.clone(), Some(v.clone())))
                        .collect();
                    con_cambios(props_de(&m.resto), &clave, &todos)
                }
            };
            if props.as_ref() != props_de(&m.resto) {
                m.resto = con_props(&m.resto, props);
                lote.poner(m);
            }
            // Se mudan: fuera del mensaje de la lista de antes.
            if let Some(de) = de {
                if let Some(mut v) = lote.mensaje(ahora, de) {
                    v.resto = con_props(&v.resto, sin_clave(props_de(&v.resto), &clave));
                    lote.poner(v);
                }
            }
            true
        } else {
            false
        }
    }

    /// El esquema que se va a guardar, con lo que el repositorio no lleva
    /// encima (registros que no se entienden, claves de mas de la cabecera) y
    /// una marca [`K_QUITADA`] por cada propiedad propia que ya no esta.
    fn con_lo_que_no_se_ve(&self, e: &Base, antes: Option<&Base>) -> Base {
        let Some(antes) = antes else {
            return e.clone();
        };
        let ahora: HashSet<&str> = e.propiedades.iter().map(|p| p.id.as_str()).collect();
        let resto_de = if e.resto.is_empty() {
            &antes.resto
        } else {
            &e.resto
        };
        let mut resto: Vec<RegistroCrudo> = resto_de
            .iter()
            .filter(|r| {
                !(r.k.as_deref() == Some(K_QUITADA)
                    && r.id.as_deref().is_some_and(|i| ahora.contains(i)))
            })
            .cloned()
            .collect();
        let marcadas: HashSet<String> = resto
            .iter()
            .filter(|r| r.k.as_deref() == Some(K_QUITADA))
            .filter_map(|r| r.id.clone())
            .collect();
        for p in &antes.propiedades {
            let id = p.id.as_str();
            if PropsDelSistema::es_del_sistema(&p.id) || ahora.contains(id) || marcadas.contains(id)
            {
                continue;
            }
            let mut o = json::Objeto::new();
            o.insert("cuando".into(), Json::entero((self.reloj)()));
            o.insert("id".into(), Json::texto(id));
            o.insert("k".into(), Json::texto(K_QUITADA));
            resto.push(RegistroCrudo {
                linea: json::escribir(&Json::Objeto(o)),
                k: Some(K_QUITADA.into()),
                id: Some(id.into()),
                ancla: None,
            });
        }
        Base {
            resto,
            resto_cabecera: e
                .resto_cabecera
                .clone()
                .or_else(|| antes.resto_cabecera.clone()),
            ..e.clone()
        }
    }

    /// Las propiedades borradas del todo hace mas de [`GRACIA_MS`].
    fn caducadas(&self, e: &Base) -> HashSet<String> {
        let limite = (self.reloj)() - GRACIA_MS;
        let estan: HashSet<&str> = e.propiedades.iter().map(|p| p.id.as_str()).collect();
        e.resto
            .iter()
            .filter(|r| r.k.as_deref() == Some(K_QUITADA))
            .filter_map(|r| {
                let id = r.id.as_deref()?;
                if estan.contains(id) {
                    return None;
                }
                let cuando = match json::leer(&r.linea)? {
                    Json::Objeto(o) => match o.get("cuando")? {
                        Json::Numero(n) => n.parse::<i64>().ok()?,
                        _ => return None,
                    },
                    _ => return None,
                };
                (cuando <= limite).then(|| id.to_string())
            })
            .collect()
    }

    /// **Limpieza perezosa**: quita de hasta [`TOPE_DE_LIMPIEZA`] mensajes o
    /// chats los valores de las propiedades `fuera` de `b`.
    fn limpiar(
        &self,
        b: BaseDelSistema,
        fuera: &HashSet<String>,
        ahora: &Lectura,
        lote: &mut Lote,
    ) {
        if fuera.is_empty() {
            return;
        }
        let limpio = |props: &Props, es_clave: &dyn Fn(&str) -> bool| -> Option<Props> {
            let mut todo = props.clone();
            for (k, v) in props {
                let Some(o) = v.as_object() else { continue };
                if !es_clave(k) || !o.keys().any(|x| fuera.contains(x)) {
                    continue;
                }
                let dentro: Props = o
                    .iter()
                    .filter(|(x, _)| !fuera.contains(*x))
                    .map(|(x, y)| (x.clone(), y.clone()))
                    .collect();
                if dentro.is_empty() {
                    todo.remove(k);
                } else {
                    todo.insert(k.clone(), serde_json::Value::Object(dentro));
                }
            }
            (!todo.is_empty()).then_some(todo)
        };
        let mut n = 0;
        let id = b.id().as_str().to_string();
        if b == BaseDelSistema::Chats {
            for f0 in &ahora.chats {
                if n >= TOPE_DE_LIMPIEZA {
                    return;
                }
                let mut f = lote
                    .chats
                    .get(&f0.id)
                    .cloned()
                    .unwrap_or_else(|| f0.clone());
                let Some(props) = props_de(&f.resto).cloned() else {
                    continue;
                };
                let nuevo = limpio(&props, &|k| k == id || k == sistema::GUARDADOS);
                if nuevo.as_ref() != Some(&props) {
                    f.resto = con_props(&f.resto, nuevo);
                    lote.chats.insert(f.id.clone(), f);
                    n += 1;
                }
            }
            return;
        }
        let prefijo = prefijo_de_tarea();
        let es_clave = |k: &str| {
            if b == BaseDelSistema::Tareas {
                k.starts_with(&prefijo)
            } else {
                k == id
            }
        };
        for m0 in &ahora.mensajes {
            if n >= TOPE_DE_LIMPIEZA {
                return;
            }
            if props_de(&m0.resto).is_none() {
                continue;
            }
            let mut m = lote
                .cambiados
                .get(&unico(m0))
                .cloned()
                .unwrap_or_else(|| m0.clone());
            let Some(props) = props_de(&m.resto).cloned() else {
                continue;
            };
            let nuevo = limpio(&props, &es_clave);
            if nuevo.as_ref() != Some(&props) {
                m.resto = con_props(&m.resto, nuevo);
                lote.poner(m);
                n += 1;
            }
        }
    }

    // ───────────────────────── Migrar ─────────────────────────

    /// **Del archivo local al sitio que viaja, una sola vez** por coleccion:
    /// lo de `<nombre>.json` se **suma** a lo que ya hubiera (del esquema
    /// entra lo que falta; un valor solo se pone donde no habia ninguno). Las
    /// tareas nombradas por su posicion reciben su marcador. Al acabar, el
    /// archivo se renombra a `<nombre>.json.migrado`. Si se corta a medias,
    /// la proxima vez se repite y da lo mismo.
    pub fn migrar(&self) {
        let Some(carpeta) = self.viejo.clone() else {
            return;
        };
        let de_antes = LoPropioEnDisco::new(&carpeta);
        let mut fuera = 0;
        for b in BaseDelSistema::TODAS {
            let archivo = carpeta.join(format!("{}.json", b.nombre()));
            if !archivo.is_file() {
                continue;
            }
            let Some(mut l) = de_antes.leer(b) else {
                continue;
            };
            if let Some(f) = &self.fija {
                l.esquema = reducir(&l.esquema, &f(b));
            }
            if b == BaseDelSistema::Tareas && self.aplazar_tareas(&l) {
                continue;
            }
            let ahora = self.leer_todo();
            let mut lote = Lote::default();
            let suyo = basedatos::escribir(&Base {
                fuente: Some(b.id().as_str().into()),
                ..l.esquema.clone()
            });
            match ahora.textos.get(&b) {
                None => {
                    if !vacio(&l.esquema) || !l.valores.is_empty() {
                        self.crear_mesa(&ahora, &mut lote);
                        lote.nuevos.push(documento(b, suyo));
                    }
                }
                Some(hay) => {
                    let junto = pindesk_sincro::registros::juntar(
                        None,
                        hay,
                        &suyo,
                        true,
                        &mut Default::default(),
                    )
                    .unwrap_or_else(|| hay.clone());
                    if &junto != hay {
                        if let Some(mut m) = lote.mensaje(&ahora, &sistema::uid_de(b.nombre())) {
                            m.texto = junto;
                            lote.poner(m);
                        }
                    }
                }
            }
            lote.escribir(&mut *self.sitio.borrow_mut());
            let ahora = self.leer_todo();
            let hay_valores = ahora
                .propios
                .get(&b)
                .map(|p| p.valores.clone())
                .unwrap_or_default();
            let vivas: HashSet<IdProp> = vivas(&l.esquema).into_iter().collect();
            let mut valores = Lote::default();
            for (fila0, v0) in &l.valores {
                let v: BTreeMap<IdProp, Valor> = v0
                    .iter()
                    .filter(|(k, _)| vivas.contains(*k))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                if v.is_empty() {
                    continue;
                }
                let Some(fila) = self.estable_al_migrar(b, fila0, &ahora, &mut valores) else {
                    fuera += v.len();
                    continue;
                };
                let faltan: BTreeMap<IdProp, Valor> = v
                    .into_iter()
                    .filter(|(k, _)| !hay_valores.get(&fila).is_some_and(|h| h.contains_key(k)))
                    .collect();
                if faltan.is_empty() {
                    continue;
                }
                let cambios = faltan
                    .iter()
                    .map(|(k, v)| (k.clone(), Some(v.clone())))
                    .collect();
                if !self.poner_en_su_sitio(b, &fila, &cambios, &faltan, &ahora, &mut valores) {
                    fuera += faltan.len();
                }
            }
            valores.escribir(&mut *self.sitio.borrow_mut());
            let destino = carpeta.join(format!("{}.json.migrado", b.nombre()));
            if std::fs::rename(&archivo, &destino).is_err()
                && std::fs::copy(&archivo, &destino).is_ok()
            {
                let _ = std::fs::remove_file(&archivo);
            }
        }
        self.sin_sitio.set(fuera);
    }

    /// Si alguna tarea de `l` necesitaria un marcador nuevo en una lista donde
    /// la puerta no deja escribirlo.
    fn aplazar_tareas(&self, l: &LoPropio) -> bool {
        let ahora = self.leer_todo();
        l.valores.keys().any(|fila| {
            let Some((lista, marca)) = partes_de_tarea(fila) else {
                return false;
            };
            let Some(i) = posicion(marca) else {
                return false;
            };
            let Some(lista) = ahora.mensaje(lista).filter(|m| es_lista(m)) else {
                return false;
            };
            let Some(crudo) = marcador::casillas(&lista.texto).get(i).cloned() else {
                return false;
            };
            let tiene = marcador::de(&crudo)
                .is_some_and(|m| marcador::en_documento(&lista.texto).get(m) == Some(&1));
            !tiene && !(self.puerta)(lista)
        })
    }

    /// La fila estable de una tarea nombrada por su posicion, al ponerle un
    /// valor: como al migrar, pero sin escribir un marcador nuevo en una
    /// lista donde la puerta no lo deja.
    fn fila_estable(&self, fila: &IdFila, ahora: &Lectura, lote: &mut Lote) -> Option<IdFila> {
        let (lista, marca) = partes_de_tarea(fila)?;
        let i = posicion(marca)?;
        let l = lote.mensaje(ahora, lista).filter(es_lista)?;
        let crudo = marcador::casillas(&l.texto).get(i).cloned()?;
        let tiene = marcador::de(&crudo)
            .is_some_and(|m| marcador::en_documento(&l.texto).get(m) == Some(&1));
        if !tiene && !(self.puerta)(&l) {
            return None;
        }
        self.estable_al_migrar(BaseDelSistema::Tareas, fila, ahora, lote)
    }

    /// La fila de una tarea que se nombraba por su posicion: su marcador de
    /// ahora o uno nuevo en su linea.
    fn estable_al_migrar(
        &self,
        b: BaseDelSistema,
        fila: &IdFila,
        ahora: &Lectura,
        lote: &mut Lote,
    ) -> Option<IdFila> {
        if b != BaseDelSistema::Tareas {
            return Some(fila.clone());
        }
        let (lista, marca) = partes_de_tarea(fila)?;
        let Some(i) = posicion(marca) else {
            return Some(fila.clone());
        };
        let mut lista = lote.mensaje(ahora, lista).filter(es_lista)?;
        let crudo = marcador::casillas(&lista.texto).get(i).cloned()?;
        if let Some(m) = marcador::de(&crudo) {
            if marcador::en_documento(&lista.texto).get(m) == Some(&1) {
                return Some(fila_de_tarea(&lista, m));
            }
        }
        let marca = {
            let mut azar = self.azar.borrow_mut();
            marcador::nuevo(&lista.texto, &mut **azar)
        };
        lista.texto = marcador::poner(&lista.texto, i, &marca, None)?;
        let f = fila_de_tarea(&lista, &marca);
        lote.poner(lista);
        Some(f)
    }
}

/// Los ids de las propiedades propias vivas de `e`.
fn vivas(e: &Base) -> Vec<IdProp> {
    e.propiedades
        .iter()
        .filter(|p| !PropsDelSistema::es_del_sistema(&p.id) && p.borrada.is_none())
        .map(|p| p.id.clone())
        .collect()
}

/// Los valores de las propiedades propias vivas de `esquema` que hay en
/// `crudo` y casan con su tipo.
fn valores_de(crudo: &Props, esquema: &Base) -> BTreeMap<IdProp, Valor> {
    let mut v = BTreeMap::new();
    for (k, e) in crudo {
        let Some(p) = esquema.propiedad(&IdProp::new(k.as_str())) else {
            continue;
        };
        if p.borrada.is_some() || PropsDelSistema::es_del_sistema(&p.id) {
            continue;
        }
        if let Some(x) = a_json(e).and_then(|j| valores_en_disco::leer(p.tipo, &j)) {
            v.insert(p.id.clone(), x);
        }
    }
    v
}

impl<S: SitioDeLoPropio> AlmacenDeLoPropio for LoPropioQueViaja<S> {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio> {
        self.migrar_si_falta();
        let mut l = self.leer_todo();
        let propio = l.propios.remove(&b);
        self.entregado.borrow_mut().insert(
            b,
            Entregado {
                propio: propio.clone(),
                texto: l.textos.remove(&b),
            },
        );
        propio
    }

    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio) {
        self.migrar_si_falta();
        let base = self.entregado.borrow().get(&b).cloned();
        let base_propio = base.as_ref().and_then(|e| e.propio.as_ref());
        let ahora = self.leer_todo();
        let mut lote = Lote::default();
        let esquema = self.con_lo_que_no_se_ve(&l.esquema, base_propio.map(|p| &p.esquema));
        // 1. El esquema: solo si cambio, y a tres bandas con lo que haya.
        if Some(&esquema) != base_propio.map(|p| &p.esquema) {
            let mio = basedatos::escribir(&Base {
                fuente: Some(b.id().as_str().into()),
                ..esquema.clone()
            });
            match ahora.textos.get(&b) {
                None => {
                    if !vacio(&esquema) {
                        self.crear_mesa(&ahora, &mut lote);
                        lote.nuevos.push(documento(b, mio));
                    }
                }
                Some(hay) => {
                    let base_texto = base.as_ref().and_then(|e| e.texto.as_deref());
                    let junto = if Some(hay.as_str()) == base_texto {
                        mio
                    } else {
                        pindesk_sincro::registros::juntar(
                            base_texto,
                            &mio,
                            hay,
                            true,
                            &mut Default::default(),
                        )
                        .unwrap_or(mio)
                    };
                    if &junto != hay {
                        if let Some(mut m) = lote.mensaje(&ahora, &sistema::uid_de(b.nombre())) {
                            m.texto = junto;
                            lote.poner(m);
                        }
                    }
                }
            }
        }
        // 2. Los valores: las diferencias con lo entregado, propiedad a propiedad.
        let vivas = vivas(&l.esquema);
        let vacio_ = BTreeMap::new();
        let antes = base_propio.map_or(&vacio_, |p| &p.valores);
        let filas: std::collections::BTreeSet<&IdFila> =
            antes.keys().chain(l.valores.keys()).collect();
        for fila in filas {
            let a = antes.get(fila);
            let d = l.valores.get(fila);
            let cambios: BTreeMap<IdProp, Option<Valor>> = vivas
                .iter()
                .filter(|p| a.and_then(|a| a.get(*p)) != d.and_then(|d| d.get(*p)))
                .map(|p| (p.clone(), d.and_then(|d| d.get(p)).cloned()))
                .collect();
            if cambios.is_empty() {
                continue;
            }
            let todos: BTreeMap<IdProp, Valor> = d
                .map(|d| {
                    d.iter()
                        .filter(|(k, _)| vivas.contains(k))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect()
                })
                .unwrap_or_default();
            // Una tarea por su posicion: primero su marcador (`filaEstable`),
            // y entonces van todos sus valores.
            if b == BaseDelSistema::Tareas
                && !todos.is_empty()
                && partes_de_tarea(fila).is_some_and(|(_, m)| posicion(m).is_some())
            {
                if let Some(estable) = self.fila_estable(fila, &ahora, &mut lote) {
                    let todos_ = todos
                        .iter()
                        .map(|(k, v)| (k.clone(), Some(v.clone())))
                        .collect();
                    self.poner_en_su_sitio(b, &estable, &todos_, &todos, &ahora, &mut lote);
                }
                continue;
            }
            self.poner_en_su_sitio(b, fila, &cambios, &todos, &ahora, &mut lote);
        }
        // 3. Limpieza perezosa.
        self.limpiar(b, &self.caducadas(&esquema), &ahora, &mut lote);
        lote.escribir(&mut *self.sitio.borrow_mut());
        let mut despues = self.leer_todo();
        self.entregado.borrow_mut().insert(
            b,
            Entregado {
                propio: despues.propios.remove(&b),
                texto: despues.textos.remove(&b),
            },
        );
    }
}

/// La carpeta del archivo local de antes, si lo hubo: `<raiz>/mesa/sistema`,
/// como en Android (`filesDir/mesa/sistema`).
pub fn carpeta_de_antes(raiz: &Path) -> PathBuf {
    raiz.join("mesa").join("sistema")
}

#[cfg(test)]
mod pruebas;
