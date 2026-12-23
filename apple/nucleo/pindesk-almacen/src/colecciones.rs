//! **El repositorio de colecciones de verdad** (PT2; `RepositorioDeBasesAlmacen.kt`
//! de Android), sobre el contrato del almacen: cada coleccion es un chat
//! (`col` + su codigo, como `ChatsDeColeccion` de Android) con un mensaje
//! `MINIAPP "basedatos"` (el esquema) y un mensaje `MINIAPP "fila"` por fila
//! (§4.1). Lee con los codecs de PT1 y escribe con el aplicador (validacion,
//! permisos de la decision 9 y la inversa para deshacer), y luego:
//!
//! - **solo lo que cambio**: cada operacion pone o anade los mensajes de las
//!   filas tocadas (y el de la base si cambio el esquema) en **una
//!   transaccion** del almacen, decidida sobre lo ultimo (revision S4, B1:
//!   leer, decidir y escribir con la llave puesta);
//! - **papelera** (§11.3): borrar filas deja su marca de borrado con testigo
//!   (viaja como cualquier borrado, `vista::anotar_borrados`) y las mete en
//!   la papelera de siempre; restaurarlas las devuelve con todos sus valores
//!   (`borrados::devolver_varios`);
//! - [`CambioEnBase`] por base, tambien para lo que llega por sincronizacion
//!   (de los avisos del almacen y de la firma de cada chat).
//!
//! Lo que guarda es lo mismo que guarda el movil: viaja con la
//! sincronizacion de siempre y se junta registro a registro
//! (`pindesk_sincro::registros`).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_bases::aplicador::{self, ContextoDeAplicacion, EstadoDeBase, Resultado};
use pindesk_bases::formato::{DocumentoDeRegistros, basedatos, fila as codec_fila};
use pindesk_bases::modelo::*;
use pindesk_bases::orden;
use pindesk_bases::repositorio::{ALFABETO_IDS, Azar, InstantaneaFilas, RepositorioDeBases};
use pindesk_bases::servicios::*;
use pindesk_proyecto::almacen::{Ficha, Indice};
use pindesk_proyecto::cuaderno::Clase;

use crate::contrato::{AlmacenDeMensajes, Espera, Mensaje, transaccion};

const ALFABETO_UID: &str = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

/// El prefijo del chat de una coleccion (`ChatsDeColeccion.PREFIJO`).
pub const PREFIJO: &str = "col";

/// El chat propio de la coleccion `base`.
pub fn chat_de(base: &str) -> String {
    format!("{PREFIJO}{base}")
}

/// **Borra una base para siempre** (desde su papelera): su chat entero se
/// va, con su lapida para los demas aparatos. Lo que enlazaba y sigue siendo
/// de un mensaje vivo o de otra base se queda; lo que solo tenia ella va a
/// la papelera como archivo suelto. Falla sin tocar nada si no se puede leer
/// que esta enlazado. `false`: no estaba.
pub fn borrar_base_para_siempre(raiz: &Path, base: &str, ahora: i64) -> std::io::Result<bool> {
    let disco = pindesk_proyecto::vista::DiscoPc::nuevo(raiz);
    let Some(ficha) = disco.leer_ficha_de(&chat_de(base))? else {
        return Ok(false);
    };
    let (n, _) = pindesk_proyecto::almacen::borrar_proyectos(raiz, &[ficha.id], ahora)?;
    Ok(n > 0)
}

/// La etiqueta de la operacion vacia (no habia nada que hacer).
pub const NADA: &str = "nada";

fn editado_de(m: &Mensaje) -> i64 {
    m.resto
        .get("editado")
        .and_then(|e| e.get("fecha"))
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(m.cuando)
}

fn meta(m: &Mensaje, chat: &str) -> MetaFila {
    MetaFila {
        creado: m.cuando,
        editado: editado_de(m),
        creado_por: m.aparato.as_ref().map(|a| format!("ap:{a}")),
        editado_por: None,
        chat: chat.to_string(),
        padre: None,
        aparato_creador: m.aparato.clone().unwrap_or_default(),
    }
}

fn es_base(m: &Mensaje) -> bool {
    !crate::sistema::es_esquema(m)
        && m.miniapp.as_deref() != Some(codec_fila::DOC)
        && DocumentoDeRegistros::tipo_de(Some(&m.texto)).as_deref() == Some(basedatos::DOC)
}

fn leer_base(m: &Mensaje, chat: &str) -> Option<Base> {
    basedatos::leer(&m.texto, &IdBase::new(m.codigo_unico()), chat).ok()
}

fn leer_fila(m: &Mensaje, b: &Base, chat: &str) -> Option<Fila> {
    let esquema = |p: &IdProp| b.propiedad(p).cloned();
    codec_fila::leer(
        &m.texto,
        &IdFila::new(m.codigo_unico()),
        &meta(m, chat),
        &esquema,
    )
    .ok()
    .filter(|f| f.base == b.id)
}

/// Lo leido de una coleccion la ultima vez (§11.4): solo se descifra lo
/// que cambio.
struct Leida {
    texto_de_base: String,
    base: Base,
    /// uid → (clave del mensaje leido, fila).
    por_uid: HashMap<String, (String, Option<Fila>)>,
    inst: InstantaneaFilas,
}

fn clave_de_lectura(m: &Mensaje) -> String {
    format!(
        "{}\u{1}{}\u{1}{}",
        m.cuando,
        m.aparato.as_deref().unwrap_or(""),
        m.texto
    )
}

/// El repositorio.
pub struct RepositorioDeBasesAlmacen {
    raiz: PathBuf,
    almacen: Arc<dyn AlmacenDeMensajes>,
    aparato: String,
    /// Identidades de quien escribe (`ap:<aparato>`).
    pub yo: BTreeSet<String>,
    reloj: Box<dyn FnMut() -> i64>,
    azar: Azar,
    zona: String,
    leidas: RefCell<HashMap<IdBase, Leida>>,
    version: Cell<i64>,
    cambios: Vec<CambioEnBase>,
    /// La version del almacen ya traducida a cambios, y la firma de cada
    /// chat de coleccion (lo que llega por sincronizacion escribe a mano).
    visto: u64,
    firmas: HashMap<String, u64>,
    /// El historial por fila (§11.2), local.
    historial: crate::historial::HistorialDeFilas,
    /// El origen con que se apunta lo que se aplica (`historial::LOCAL`…).
    origen: &'static str,
}

impl RepositorioDeBasesAlmacen {
    pub fn new(
        raiz: &Path,
        almacen: Arc<dyn AlmacenDeMensajes>,
        aparato: &str,
        reloj: Box<dyn FnMut() -> i64>,
        semilla: u64,
    ) -> RepositorioDeBasesAlmacen {
        let visto = almacen.version();
        let mut r = RepositorioDeBasesAlmacen {
            raiz: raiz.to_path_buf(),
            almacen,
            aparato: aparato.to_string(),
            yo: [format!("ap:{aparato}")].into(),
            reloj,
            azar: Azar::new(semilla),
            zona: "UTC".into(),
            leidas: RefCell::new(HashMap::new()),
            version: Cell::new(0),
            cambios: Vec::new(),
            visto,
            firmas: HashMap::new(),
            historial: crate::historial::HistorialDeFilas::de(raiz),
            origen: crate::historial::LOCAL,
        };
        r.firmas = r.firmas_de_ahora();
        r
    }

    pub fn almacen(&self) -> &Arc<dyn AlmacenDeMensajes> {
        &self.almacen
    }

    /// Los chats de coleccion de la lista de fichas.
    fn chats_de_coleccion(&self) -> Vec<String> {
        Indice::leer(&self.raiz)
            .proyectos
            .iter()
            .map(|f| f.id.clone())
            .filter(|c| crate::migracion::es_chat_de_coleccion(c))
            // Los esquemas del sistema (chat «Mesa») no son colecciones.
            .filter(|c| c != crate::sistema::CHAT)
            .collect()
    }

    fn firmas_de_ahora(&self) -> HashMap<String, u64> {
        self.chats_de_coleccion()
            .into_iter()
            .map(|c| {
                let f = self.almacen.firma(&c);
                (c, f)
            })
            .collect()
    }

    fn mensajes_de(&self, chat: &str) -> Arc<Vec<Mensaje>> {
        self.almacen.del_chat(chat).unwrap_or_default()
    }

    /// Los mensajes `basedatos` de un chat.
    fn bases_del_chat(&self, chat: &str) -> Vec<(IdBase, Mensaje)> {
        if chat == crate::sistema::CHAT {
            return Vec::new();
        }
        self.mensajes_de(chat)
            .iter()
            .filter(|m| es_base(m))
            .map(|m| (IdBase::new(m.codigo_unico()), m.clone()))
            .collect()
    }

    fn mensaje_de_base(&self, id: &IdBase) -> Option<(String, Mensaje)> {
        let chat = chat_de(id.as_str());
        if let Some((_, m)) = self
            .bases_del_chat(&chat)
            .into_iter()
            .find(|(b, _)| b == id)
        {
            return Some((chat, m));
        }
        self.chats_de_coleccion().into_iter().find_map(|c| {
            self.bases_del_chat(&c)
                .into_iter()
                .find(|(b, _)| b == id)
                .map(|(_, m)| (c, m))
        })
    }

    /// La coleccion al dia, descifrando solo lo que cambio.
    fn leida(
        &self,
        id: &IdBase,
        chat: &str,
        mb: &Mensaje,
        mensajes: &[Mensaje],
    ) -> Option<InstantaneaFilas> {
        let mut leidas = self.leidas.borrow_mut();
        let antes = leidas.remove(id).filter(|l| l.texto_de_base == mb.texto);
        let b = match &antes {
            Some(l) => l.base.clone(),
            None => leer_base(mb, chat)?,
        };
        let mut por_uid: HashMap<String, (String, Option<Fila>)> = HashMap::new();
        let mut cambiadas: Vec<Fila> = Vec::new();
        let mut orden_filas: Vec<Fila> = Vec::new();
        for m in mensajes.iter().filter(|m| {
            DocumentoDeRegistros::tipo_de(Some(&m.texto)).as_deref() == Some(codec_fila::DOC)
        }) {
            let uid = m.codigo_unico();
            let clave = clave_de_lectura(m);
            let par = match antes
                .as_ref()
                .and_then(|l| l.por_uid.get(&uid))
                .filter(|(c, _)| *c == clave)
            {
                Some(p) => p.clone(),
                None => {
                    let f = leer_fila(m, &b, chat);
                    if let Some(f) = &f {
                        cambiadas.push(f.clone());
                    }
                    (clave, f)
                }
            };
            if let Some(f) = &par.1 {
                orden_filas.push(f.clone());
            }
            por_uid.entry(uid).or_insert(par);
        }
        let inst = match antes {
            None => {
                self.version.set(self.version.get() + 1);
                InstantaneaFilas::de(id.clone(), orden_filas, self.version.get())
            }
            Some(l) => {
                let quitadas: BTreeSet<IdFila> = l
                    .por_uid
                    .iter()
                    .filter(|(u, (_, f))| {
                        f.is_some() && por_uid.get(*u).is_none_or(|(_, g)| g.is_none())
                    })
                    .filter_map(|(_, (_, f))| f.as_ref().map(|f| f.id.clone()))
                    .collect();
                if cambiadas.is_empty() && quitadas.is_empty() {
                    l.inst
                } else {
                    l.inst.con(&cambiadas, &quitadas)
                }
            }
        };
        leidas.insert(
            id.clone(),
            Leida {
                texto_de_base: mb.texto.clone(),
                base: b,
                por_uid,
                inst: inst.clone(),
            },
        );
        Some(inst)
    }

    /// Las filas de la base que estan en la papelera de siempre.
    fn papelera_de(&self, b: &Base) -> BTreeMap<IdFila, Fila> {
        let d = pindesk_proyecto::vista::DiscoPc::nuevo(&self.raiz);
        let Some(chat) = pindesk_proyecto::vista::chat_de_ficha(&self.raiz, &b.chat) else {
            return BTreeMap::new();
        };
        pindesk_sincro::borrados::papelera(&d)
            .into_iter()
            .filter(|t| t.chat == chat)
            .filter_map(|t| t.mensaje())
            .filter_map(|j| serde_json::from_value::<Mensaje>(j.a_valor()).ok())
            .filter_map(|m| leer_fila(&m, b, &b.chat))
            .map(|f| (f.id.clone(), f))
            .collect()
    }

    /// Las filas de la papelera de una base («Restaurar»).
    pub fn papelera(&self, id: &IdBase) -> Vec<Fila> {
        self.base(id)
            .map(|b| self.papelera_de(&b).into_values().collect())
            .unwrap_or_default()
    }

    fn nuevo_uid(&mut self) -> String {
        let a: Vec<char> = ALFABETO_UID.chars().collect();
        (0..10).map(|_| a[self.azar.siguiente(a.len())]).collect()
    }

    fn nuevo_id(&mut self, largo: usize) -> String {
        let a: Vec<char> = ALFABETO_IDS.chars().collect();
        (0..largo)
            .map(|_| a[self.azar.siguiente(a.len())])
            .collect()
    }

    fn mensaje_de_fila(&self, f: &Fila, texto: String, chat: &str) -> Mensaje {
        Mensaje {
            id: format!("fila-{}", f.id.as_str()),
            cuando: f.meta.creado,
            clase: Some(Clase::MiniApp),
            texto,
            miniapp: Some(codec_fila::DOC.into()),
            proyecto: Some(chat.to_string()),
            uid: Some(f.id.as_str().to_string()),
            aparato: Some(if f.meta.aparato_creador.is_empty() {
                self.aparato.clone()
            } else {
                f.meta.aparato_creador.clone()
            }),
            ..Default::default()
        }
    }

    /// **Leer, decidir y escribir de una vez** con la llave del almacen (la
    /// transaccion del chat): `construir` decide la operacion sobre lo
    /// ultimo (puede no haber nada que hacer).
    pub fn aplicar_con(
        &mut self,
        base: &IdBase,
        construir: impl FnOnce(&EstadoDeBase) -> Option<Operacion>,
    ) -> Resultado<Aplicado> {
        let Some((chat, _)) = self.mensaje_de_base(base) else {
            return Err(ErrorDeBase::de(CodigoDeError::BaseNoExiste));
        };
        // La papelera se lee antes (no es del almacen).
        let papelera = self
            .base(base)
            .map(|b| self.papelera_de(&b))
            .unwrap_or_default();
        let yo = self.yo.clone();
        let aparato = self.aparato.clone();
        let zona = self.zona.clone();
        let mut azar = self.azar.clone();
        let reloj_ahora = (self.reloj)();
        let mut resultado: Option<Resultado<Aplicado>> = None;
        let mut idos: Vec<Mensaje> = Vec::new();
        let mut vuelven: Vec<(String, String)> = Vec::new();
        // Para el historial: (antes, despues) de cada mensaje escrito.
        let mut escritos: Vec<(Option<Mensaje>, Mensaje)> = Vec::new();
        let mut cambio: Option<(BTreeSet<IdFila>, bool)> = None;
        let mut construir = Some(construir);
        let r = transaccion(self.almacen.as_ref(), &chat, Espera::Agrupada, |t| {
            let mensajes = t.instantanea();
            let Some(mb) = mensajes
                .iter()
                .find(|m| es_base(m) && m.codigo_unico() == base.as_str())
                .cloned()
            else {
                resultado = Some(Err(ErrorDeBase::de(CodigoDeError::BaseNoExiste)));
                return Ok(());
            };
            let Some(b) = leer_base(&mb, &chat) else {
                resultado = Some(Err(ErrorDeBase::de(CodigoDeError::BaseNoExiste)));
                return Ok(());
            };
            // Lo ya descifrado para ensenarla, si es lo mismo (§11.4).
            let leidas = self.leidas.borrow();
            let leida = leidas.get(base).filter(|l| l.texto_de_base == mb.texto);
            let fila_de = |m: &Mensaje| {
                leida
                    .and_then(|l| l.por_uid.get(&m.codigo_unico()))
                    .filter(|(c, _)| *c == clave_de_lectura(m))
                    .map_or_else(|| leer_fila(m, &b, &chat), |(_, f)| f.clone())
            };
            let mut por_fila: HashMap<IdFila, &Mensaje> = HashMap::new();
            let mut filas: BTreeMap<IdFila, Fila> = BTreeMap::new();
            for m in mensajes.iter() {
                if DocumentoDeRegistros::tipo_de(Some(&m.texto)).as_deref() != Some(codec_fila::DOC)
                {
                    continue;
                }
                if let Some(f) = fila_de(m)
                    && !filas.contains_key(&f.id)
                {
                    por_fila.insert(f.id.clone(), m);
                    filas.insert(f.id.clone(), f);
                }
            }
            let papelera: BTreeMap<IdFila, Fila> = papelera
                .iter()
                .filter(|(k, _)| !filas.contains_key(*k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let e = EstadoDeBase {
                base: b,
                filas,
                papelera,
            };
            let Some(op) = construir.take().and_then(|c| c(&e)) else {
                resultado = Some(Ok(Aplicado {
                    inversa: Operacion::Lote {
                        base: base.clone(),
                        ops: Vec::new(),
                        etiqueta: NADA.into(),
                    },
                    creadas: Vec::new(),
                    avisos: Vec::new(),
                }));
                return Ok(());
            };
            let todas: BTreeSet<IdFila> =
                e.filas.keys().chain(e.papelera.keys()).cloned().collect();
            let base_id = e.base.id.clone();
            let chats_por_uid: HashMap<String, ()> =
                mensajes.iter().map(|m| (m.codigo_unico(), ())).collect();
            let chat2 = chat.clone();
            let mut nuevo = || {
                let a: Vec<char> = ALFABETO_UID.chars().collect();
                IdFila::new(
                    (0..10)
                        .map(|_| a[azar.siguiente(a.len())])
                        .collect::<String>(),
                )
            };
            let mut ahora = || reloj_ahora;
            let mut ctx = ContextoDeAplicacion {
                yo: yo.clone(),
                aparato: aparato.clone(),
                ahora: &mut ahora,
                nuevo_id_fila: &mut nuevo,
                zona: zona.clone(),
                chat_de_mensaje: Box::new(move |uid| {
                    chats_por_uid.contains_key(uid).then(|| chat2.clone())
                }),
                existe_fila: Box::new(move |b, f| (b == &base_id).then(|| todas.contains(f))),
            };
            let a = match aplicador::aplicar(&e, &op, &mut ctx) {
                Ok(a) => a,
                Err(err) => {
                    resultado = Some(Err(err));
                    return Ok(());
                }
            };
            drop(ctx);
            let despues = &a.estado;
            // Solo lo tocado.
            if despues.base != e.base {
                let texto = basedatos::escribir(&despues.base);
                if texto != mb.texto {
                    let nuevo = Mensaje {
                        texto,
                        ..mb.clone()
                    };
                    escritos.push((Some(mb.clone()), nuevo.clone()));
                    t.poner(nuevo);
                }
            }
            let mut anadir = Vec::new();
            for (id, f) in &despues.filas {
                if e.filas.get(id) == Some(f) {
                    continue;
                }
                let texto = codec_fila::escribir(f);
                match por_fila.get(id) {
                    Some(m) => {
                        if texto != m.texto {
                            let nuevo = Mensaje {
                                texto,
                                ..(*m).clone()
                            };
                            escritos.push((Some((*m).clone()), nuevo.clone()));
                            t.poner(nuevo);
                        }
                    }
                    None if e.papelera.contains_key(id) => {
                        vuelven.push((id.as_str().to_string(), texto))
                    }
                    None => anadir.push((f.clone(), texto)),
                }
            }
            for (f, texto) in anadir {
                let m = Mensaje {
                    id: format!("fila-{}", f.id.as_str()),
                    cuando: f.meta.creado,
                    clase: Some(Clase::MiniApp),
                    texto,
                    miniapp: Some(codec_fila::DOC.into()),
                    proyecto: Some(chat.clone()),
                    uid: Some(f.id.as_str().to_string()),
                    aparato: Some(if f.meta.aparato_creador.is_empty() {
                        aparato.clone()
                    } else {
                        f.meta.aparato_creador.clone()
                    }),
                    ..Default::default()
                };
                escritos.push((None, m.clone()));
                t.anadir(vec![m]);
            }
            idos = e
                .filas
                .keys()
                .filter(|k| !despues.filas.contains_key(*k) && despues.papelera.contains_key(*k))
                .filter_map(|k| por_fila.get(k).map(|m| (*m).clone()))
                .collect();
            if !idos.is_empty() {
                let u: BTreeSet<String> = idos.iter().map(Mensaje::codigo_unico).collect();
                t.quitar(&u);
            }
            cambio = Some((a.filas.clone(), a.esquema));
            resultado = Some(Ok(a.aplicado));
            Ok(())
        });
        self.azar = azar;
        if let Err(e) = r {
            return Err(ErrorDeBase {
                detalle: Some(e.0),
                ..ErrorDeBase::de(CodigoDeError::Conflicto)
            });
        }
        // El historial (§11.2), registro a registro, ya sin la llave (N3).
        for (antes, despues) in &escritos {
            self.historial.apuntar_mensaje(
                antes.as_ref(),
                despues,
                self.origen,
                &aparato,
                reloj_ahora,
                false,
            );
        }
        for m in &idos {
            if let Some(doc) = DocumentoDeRegistros::leer(&m.texto) {
                self.historial.apuntar(
                    base.as_str(),
                    &[crate::historial::Entrada {
                        fila: m.codigo_unico(),
                        k: "cab".into(),
                        id: "cab".into(),
                        antes: Some(doc.cabecera),
                        despues: None,
                        cuando: reloj_ahora,
                        aparato: aparato.clone(),
                        origen: self.origen.into(),
                        choque: false,
                    }],
                );
            }
        }
        // Lo que se va: marca de borrado con testigo y papelera de siempre.
        if !idos.is_empty() {
            let _ = pindesk_proyecto::vista::anotar_borrados(&self.raiz, &chat, &idos, reloj_ahora);
        }
        // Lo que vuelve de la papelera, con todos sus valores; y si la
        // operacion lo cambio ademas (rehacer), encima.
        if !vuelven.is_empty() {
            let d = pindesk_proyecto::vista::DiscoPc::nuevo(&self.raiz);
            if let Some(sincro) = pindesk_proyecto::vista::chat_de_ficha(&self.raiz, &chat) {
                let claves: HashSet<String> = vuelven.iter().map(|(u, _)| u.clone()).collect();
                let _ =
                    pindesk_sincro::borrados::devolver_varios(&d, &sincro, &claves, reloj_ahora);
            }
            let _ = transaccion(self.almacen.as_ref(), &chat, Espera::Agrupada, |t| {
                for (uid, texto) in &vuelven {
                    if let Some(m) = t
                        .mensajes()
                        .iter()
                        .find(|m| &m.codigo_unico() == uid)
                        .cloned()
                        && &m.texto != texto
                    {
                        let nuevo = Mensaje {
                            texto: texto.clone(),
                            ..m.clone()
                        };
                        self.historial.apuntar_mensaje(
                            Some(&m),
                            &nuevo,
                            self.origen,
                            &aparato,
                            reloj_ahora,
                            false,
                        );
                        t.poner(nuevo);
                    }
                }
                Ok(())
            });
        }
        if let Some((filas, esquema)) = cambio {
            self.cambios.push(CambioEnBase {
                base: base.clone(),
                filas,
                esquema,
            });
            self.visto = self.almacen.version();
            self.firmas.insert(chat.clone(), self.almacen.firma(&chat));
        }
        resultado.unwrap_or_else(|| Err(ErrorDeBase::de(CodigoDeError::Conflicto)))
    }

    /// Como [`RepositorioDeBases::aplicar`], apuntando en el historial con
    /// otro `origen` (deshacer, IA, importacion…).
    pub fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        let antes = std::mem::replace(&mut self.origen, origen);
        let r = self.aplicar(op);
        self.origen = antes;
        r
    }

    /// El historial de una fila (§11.2), del mas viejo al mas nuevo.
    pub fn historial_de(&self, base: &IdBase, fila: &IdFila) -> Vec<crate::historial::Entrada> {
        self.historial.entradas(base.as_str(), Some(fila.as_str()))
    }

    /// Si `r` es la operacion vacia de [`Self::aplicar_con`].
    pub fn es_nada(r: &Resultado<Aplicado>) -> bool {
        matches!(r, Ok(a) if matches!(&a.inversa, Operacion::Lote { ops, etiqueta, .. } if ops.is_empty() && etiqueta == NADA))
    }

    fn base_nueva(
        &mut self,
        id: &IdBase,
        nombre: &str,
        chat: &str,
        dentro_de: Option<IdFila>,
    ) -> Base {
        let titulo = Propiedad::nueva(
            IdProp::new(self.nuevo_id(6)),
            "",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            orden::primera(),
        );
        let vista = Vista {
            id: IdVista::new(self.nuevo_id(6)),
            nombre: String::new(),
            tipo: TipoVista::Tabla,
            orden: orden::primera(),
            filtro: None,
            ordenes: Vec::new(),
            agrupar: None,
            subagrupar: None,
            visibles: vec![ColumnaVisible::de(titulo.id.clone())],
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        Base {
            id: id.clone(),
            nombre: nombre.into(),
            icono: None,
            chat: chat.into(),
            propiedades: vec![titulo],
            vistas: vec![vista],
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de,
            permisos: Permisos {
                solo_lectura: false,
                editores: BTreeSet::new(),
                propietario: self.yo.iter().next().cloned(),
            },
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }

    /// Pone en la lista de fichas el chat de una coleccion (un chat mas,
    /// que viaja como cualquiera, §5.3).
    fn asegurar_ficha(&self, chat: &str, nombre: &str, ahora: i64) -> std::io::Result<()> {
        let _cerrojo = pindesk_proyecto::cuaderno::cerrojo();
        Indice::cambiar(&self.raiz, |indice| {
            if indice.buscar(chat).is_none() {
                let mut f = Ficha::nueva(nombre, ahora, &self.aparato);
                f.id = chat.to_string();
                indice.proyectos.push(f);
            }
            Ok(())
        })
    }
}

impl RepositorioDeBasesAlmacen {
    /// Todas, tambien las que estan en la papelera de bases.
    fn todas_las_bases(&self) -> Vec<ResumenBase> {
        let mut salida = Vec::new();
        for chat in self.chats_de_coleccion() {
            let mensajes = self.mensajes_de(&chat);
            let filas: Vec<&Mensaje> = mensajes
                .iter()
                .filter(|m| {
                    DocumentoDeRegistros::tipo_de(Some(&m.texto)).as_deref()
                        == Some(codec_fila::DOC)
                })
                .collect();
            for m in mensajes.iter().filter(|m| es_base(m)) {
                let Some(b) = leer_base(m, &chat) else {
                    continue;
                };
                salida.push(ResumenBase {
                    id: b.id.clone(),
                    nombre: b.nombre.clone(),
                    icono: b.icono.clone(),
                    chat: b.chat.clone(),
                    filas: filas.len(),
                    dentro_de: b.dentro_de.clone(),
                    fuente: b.fuente.clone(),
                    permisos: b.permisos.clone(),
                    editado: filas
                        .iter()
                        .map(|f| editado_de(f))
                        .max()
                        .unwrap_or(m.cuando),
                    descripcion: b.descripcion.clone(),
                    en_papelera: b.en_papelera,
                });
            }
        }
        salida
    }
}

impl RepositorioDeBases for RepositorioDeBasesAlmacen {
    fn bases(&self) -> Vec<ResumenBase> {
        let mut v = self.todas_las_bases();
        v.retain(|b| b.en_papelera.is_none());
        v
    }

    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        ResumenBase::en_la_papelera(self.todas_las_bases())
    }

    fn base(&self, id: &IdBase) -> Option<Base> {
        let (chat, m) = self.mensaje_de_base(id)?;
        leer_base(&m, &chat)
    }

    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        let Some((chat, mb)) = self.mensaje_de_base(id) else {
            return InstantaneaFilas::vacia(id.clone());
        };
        let mensajes = self.mensajes_de(&chat);
        self.leida(id, &chat, &mb, &mensajes)
            .unwrap_or_else(|| InstantaneaFilas::vacia(id.clone()))
    }

    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        if let Operacion::EnVariasBases { base, partes } = op {
            return aplicar_por_partes(base, partes, &mut |p| self.aplicar(p));
        }
        let op = op.clone();
        let base = op.base().clone();
        self.aplicar_con(&base, move |_| Some(op))
    }

    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        // Lo que llego de fuera (sincronizacion, otro proceso): por la firma
        // de cada chat de coleccion y los avisos del almacen.
        let ahora = self.firmas_de_ahora();
        let mut tocados: BTreeSet<String> = ahora
            .iter()
            .filter(|(c, f)| self.firmas.get(*c) != Some(*f))
            .map(|(c, _)| c.clone())
            .collect();
        for c in self.almacen.cambios_desde(self.visto) {
            tocados.extend(
                c.chats
                    .into_iter()
                    .filter(|c| crate::migracion::es_chat_de_coleccion(c)),
            );
        }
        self.visto = self.almacen.version();
        self.firmas = ahora;
        for chat in tocados {
            for (id, _) in self.bases_del_chat(&chat) {
                if !self.cambios.iter().any(|c| c.base == id) {
                    self.cambios.push(CambioEnBase {
                        base: id,
                        filas: BTreeSet::new(),
                        esquema: true,
                    });
                }
            }
        }
        std::mem::take(&mut self.cambios)
    }

    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        let uid = self.nuevo_uid();
        let id = IdBase::new(uid.clone());
        let ahora = (self.reloj)();
        let chat = chat_de(&uid);
        let mut base = match desde {
            Some(p) => Base {
                id: id.clone(),
                nombre: nombre.into(),
                chat: chat.clone(),
                dentro_de: dentro_de.clone(),
                permisos: Permisos {
                    solo_lectura: false,
                    editores: BTreeSet::new(),
                    propietario: self.yo.iter().next().cloned(),
                },
                ..p.esquema.clone()
            },
            None => self.base_nueva(&id, nombre, &chat, dentro_de),
        };
        // Lo que el esquema dijera de si mismo, de la base nueva.
        if let Some(p) = desde {
            pindesk_bases::interfaz::copia::trasladar(&mut base, &p.esquema.id, &id);
        }
        let m = Mensaje {
            id: format!("base-{uid}"),
            cuando: ahora,
            clase: Some(Clase::MiniApp),
            texto: basedatos::escribir(&base),
            miniapp: Some(basedatos::DOC.into()),
            proyecto: Some(chat.clone()),
            uid: Some(uid.clone()),
            aparato: Some(self.aparato.clone()),
            ..Default::default()
        };
        let creada = self.asegurar_ficha(&chat, nombre, ahora).is_ok()
            && transaccion(self.almacen.as_ref(), &chat, Espera::Duradera, |t| {
                t.anadir(vec![m.clone()]);
                Ok(())
            })
            .is_ok();
        if creada {
            self.historial.apuntar_mensaje(
                None,
                &m,
                crate::historial::LOCAL,
                &self.aparato,
                ahora,
                false,
            );
            self.version.set(self.version.get() + 1);
            let mut filas = BTreeSet::new();
            if let Some(p) = desde {
                for f in &p.filas_de_ejemplo {
                    if let Ok(a) = self.aplicar(&Operacion::crear_fila(
                        id.clone(),
                        f.valores.clone(),
                        f.cuerpo.clone(),
                    )) {
                        filas.extend(a.creadas);
                    }
                }
            }
            self.cambios.retain(|c| c.base != id);
            self.cambios.push(CambioEnBase {
                base: id.clone(),
                filas,
                esquema: true,
            });
            self.visto = self.almacen.version();
            self.firmas.insert(chat.clone(), self.almacen.firma(&chat));
        }
        id
    }

    fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        RepositorioDeBasesAlmacen::aplicar_como(self, op, origen)
    }

    /// Las entradas del historial de la fila, leidas como cambios de valor,
    /// de bloque o de la fila entera (`pindesk_bases::historial`).
    fn historial_de_fila(
        &self,
        base: &IdBase,
        fila: &IdFila,
    ) -> Vec<pindesk_bases::historial::EntradaDeHistorial> {
        let esquema = self.base(base);
        let mut ya_estaba = false;
        let mut salida = Vec::new();
        for e in self.historial_de(base, fila) {
            let cambio = pindesk_bases::historial::de_registro(
                esquema.as_ref(),
                &e.k,
                &e.id,
                e.antes.as_ref(),
                e.despues.as_ref(),
                ya_estaba,
            );
            ya_estaba = true;
            if let Some(cambio) = cambio {
                salida.push(pindesk_bases::historial::EntradaDeHistorial {
                    fila: fila.clone(),
                    cambio,
                    cuando: e.cuando,
                    aparato: e.aparato,
                    origen: e.origen,
                    choque: e.choque,
                });
            }
        }
        salida
    }
}

#[allow(dead_code)]
fn _usa(r: &RepositorioDeBasesAlmacen, f: &Fila) -> Mensaje {
    r.mensaje_de_fila(f, String::new(), "")
}
