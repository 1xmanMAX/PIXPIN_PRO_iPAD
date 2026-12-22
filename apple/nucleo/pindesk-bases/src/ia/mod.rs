//! **IA dentro de Colecciones (PT10, especificacion §8.5, decision 10)**:
//! crear filas desde una foto, un PDF o unos mensajes, o rellenar las
//! propiedades vacias de unas filas, **con vista previa y confirmacion** y
//! solo con conexion. Porte puro de `bases/ia/*.kt` de Android (231537ab3b).
//!
//! | Modulo | De Android | Que es |
//! |---|---|---|
//! | este | `Proveedor.kt`, `Propuesta.kt`, `Edicion.kt`, `Relaciones.kt` | el servicio (un trait), la propuesta inmutable y sus ediciones |
//! | [`indicaciones`] | `Esquema.kt` | que propiedades se piden y las indicaciones para el modelo |
//! | [`lector_de_respuesta`] | `LectorDeRespuesta.kt` | sacar el JSON de la respuesta sin fiarse |
//! | [`interprete`] | `Interprete.kt` | de lo que dice el modelo a valores validados |
//! | [`asistente`] | `AsistenteDeFilas.kt` | proponer (sin escribir) y confirmar (un solo lote) |
//!
//! El servicio de verdad lo pone la app con el cliente de IA de Windows
//! (`pindesk-ia`); aqui solo hay el trait [`ProveedorDeIa`]. **Nada de este
//! modulo manda nada a la red**: las pruebas usan un proveedor falso.

pub mod asistente;
pub mod indicaciones;
pub mod interprete;
pub mod lector_de_respuesta;

use std::collections::HashMap;

use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::CodigoDeValidacion;

pub use asistente::AsistenteDeFilas;
pub use indicaciones::{EsquemaParaIa, Indicaciones, ModoIa};
pub use interprete::Interprete;
pub use lector_de_respuesta::LectorDeRespuesta;

// ─────────────────────────────── El servicio ───────────────────────────────

/// Si la IA se puede usar ahora: solo con conexion y con un servicio
/// configurado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Disponibilidad {
    /// `nombre`: el servicio que contestara («DeepSeek», «Claude»…).
    Lista(String),
    SinConexion,
    /// Sin clave del proveedor elegido. `nombre`: el proveedor elegido.
    SinClave(String),
}

impl Disponibilidad {
    pub fn lista(&self) -> bool {
        matches!(self, Disponibilidad::Lista(_))
    }
}

/// Lo que se manda al servicio: indicaciones, el texto y, si hay, las
/// imagenes o el PDF. Nunca lleva claves.
#[derive(Clone, Debug, PartialEq)]
pub struct PeticionDeIa {
    pub sistema: String,
    pub usuario: String,
    /// Bytes y tipo MIME.
    pub imagenes: Vec<(Vec<u8>, String)>,
    /// El PDF entero (solo si el servicio lo lee).
    pub pdf: Option<Vec<u8>>,
    pub max_tokens: u32,
}

impl PeticionDeIa {
    /// Lo que se deja contestar al modelo, de serie.
    pub const MAX_TOKENS: u32 = 8_000;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodigoDeFalloIa {
    SinConexion,
    SinClave,
    Servicio,
    RespuestaIlegible,
    SinFilas,
    Cancelado,
    NadaQueRellenar,
    SoloLectura,
    OrigenIlegible,
}

/// Un fallo, sin textos: la interfaz lo traduce. `detalle`: para el
/// registro (nunca con la clave).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FalloDeIa {
    pub codigo: CodigoDeFalloIa,
    pub detalle: Option<String>,
}

impl FalloDeIa {
    pub fn de(codigo: CodigoDeFalloIa) -> FalloDeIa {
        FalloDeIa {
            codigo,
            detalle: None,
        }
    }

    pub fn con(codigo: CodigoDeFalloIa, detalle: &str) -> FalloDeIa {
        FalloDeIa {
            codigo,
            detalle: Some(detalle.into()),
        }
    }
}

/// **El servicio de IA.** `pedir` bloquea hasta tener la respuesta entera:
/// se llama fuera del hilo de la interfaz.
pub trait ProveedorDeIa {
    fn disponibilidad(&self) -> Disponibilidad;
    /// Si lee un PDF entero. Si no, se le manda el texto sacado del PDF y,
    /// si es escaneado, sus hojas en imagen.
    fn lee_pdf(&self) -> bool;
    fn ve_imagenes(&self) -> bool;
    fn pedir(&self, p: &PeticionDeIa) -> Result<String, FalloDeIa>;
}

// ─────────────────────────────── El origen ───────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoDeOrigen {
    Foto,
    Pdf,
    Texto,
}

/// Lo que se le dio a la IA, para la vista previa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumenDeOrigen {
    pub tipo: TipoDeOrigen,
    pub nombre: String,
    pub paginas: Option<u32>,
    pub mensajes: usize,
}

/// **Lo que se le da a la IA.** `mensaje`/`mensajes`: si ya es un mensaje
/// de un chat, su uid (se enlaza tal cual).
#[derive(Clone, Debug, PartialEq)]
pub enum Origen {
    Foto {
        bytes: Vec<u8>,
        mime: String,
        nombre: String,
        mensaje: Option<String>,
    },
    /// `texto`: el sacado del PDF; `hojas`: imagenes de las primeras hojas
    /// de uno escaneado.
    Pdf {
        bytes: Vec<u8>,
        nombre: String,
        texto: Option<String>,
        paginas: Option<u32>,
        hojas: Vec<(Vec<u8>, String)>,
        mensaje: Option<String>,
    },
    /// Texto pegado o mensajes de un chat (`mensajes`: sus uids, en orden).
    Texto {
        texto: String,
        nombre: String,
        mensajes: Vec<String>,
    },
}

impl Origen {
    pub fn resumen(&self) -> ResumenDeOrigen {
        match self {
            Origen::Foto { nombre, .. } => ResumenDeOrigen {
                tipo: TipoDeOrigen::Foto,
                nombre: nombre.clone(),
                paginas: None,
                mensajes: 0,
            },
            Origen::Pdf {
                nombre, paginas, ..
            } => ResumenDeOrigen {
                tipo: TipoDeOrigen::Pdf,
                nombre: nombre.clone(),
                paginas: *paginas,
                mensajes: 0,
            },
            Origen::Texto {
                nombre, mensajes, ..
            } => ResumenDeOrigen {
                tipo: TipoDeOrigen::Texto,
                nombre: nombre.clone(),
                paginas: None,
                mensajes: mensajes.len(),
            },
        }
    }
}

/// Como queda enlazado el origen a cada fila.
#[derive(Clone, Debug, PartialEq)]
pub struct EnlaceDeOrigen {
    pub refs: Vec<RefArchivo>,
    pub mensaje: Option<String>,
    pub modo: Option<ModoMedio>,
}

/// Guarda el origen como mensaje del chat de la coleccion (si hace falta) y
/// dice como enlazarlo. Solo al confirmar.
pub trait GuardaDeOrigen {
    fn enlazar(&mut self, origen: &Origen, base: &Base) -> EnlaceDeOrigen;
}

/// La de serie: enlaza los mensajes que ya existen; una foto o un PDF sin
/// mensaje quedan solo citados en el cuerpo.
pub struct EnlaceSoloDeMensajes;

impl GuardaDeOrigen for EnlaceSoloDeMensajes {
    fn enlazar(&mut self, origen: &Origen, _base: &Base) -> EnlaceDeOrigen {
        match origen {
            Origen::Foto { mensaje, .. } => EnlaceDeOrigen {
                refs: mensaje
                    .iter()
                    .map(|m| RefArchivo::mensaje(m.clone()))
                    .collect(),
                mensaje: mensaje.clone(),
                modo: Some(ModoMedio::Imagen),
            },
            Origen::Pdf { mensaje, .. } => EnlaceDeOrigen {
                refs: mensaje
                    .iter()
                    .map(|m| RefArchivo::mensaje(m.clone()))
                    .collect(),
                mensaje: mensaje.clone(),
                modo: Some(ModoMedio::Archivo),
            },
            Origen::Texto { mensajes, .. } => EnlaceDeOrigen {
                refs: mensajes
                    .iter()
                    .map(|m| RefArchivo::mensaje(m.clone()))
                    .collect(),
                mensaje: None,
                modo: None,
            },
        }
    }
}

// ─────────────────────────────── La propuesta ───────────────────────────────

/// Como llego un valor: tal cual, arreglado o rechazado por la validacion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoDeValor {
    Bien,
    Convertido,
    Rechazado,
}

/// **Un valor propuesto**, ya convertido y validado; si se rechazo, `valor`
/// es nada y `motivo` dice por que. `crudo`: lo que escribio el modelo (o la
/// persona). `editado`: lo cambio la persona en la vista previa.
#[derive(Clone, Debug, PartialEq)]
pub struct ValorPropuesto {
    pub prop: IdProp,
    pub valor: Option<Valor>,
    pub crudo: String,
    pub estado: EstadoDeValor,
    pub motivo: Option<CodigoDeValidacion>,
    pub editado: bool,
}

impl ValorPropuesto {
    pub fn valido(&self) -> bool {
        self.estado != EstadoDeValor::Rechazado && self.valor.is_some()
    }
}

/// **Una fila propuesta.** Al crear, `fila` es nada; al rellenar, la fila
/// existente (y `valores` solo trae propiedades vacias).
#[derive(Clone, Debug, PartialEq)]
pub struct FilaPropuesta {
    pub clave: usize,
    pub fila: Option<IdFila>,
    /// En el orden en que llegaron.
    pub valores: Vec<ValorPropuesto>,
    pub incluida: bool,
    /// Claves del modelo que no son de ninguna propiedad rellenable.
    pub ignoradas: Vec<String>,
}

impl FilaPropuesta {
    pub fn validos(&self) -> Vec<(IdProp, Valor)> {
        self.valores
            .iter()
            .filter(|v| v.valido())
            .filter_map(|v| v.valor.clone().map(|x| (v.prop.clone(), x)))
            .collect()
    }

    pub fn rechazados(&self) -> usize {
        self.valores
            .iter()
            .filter(|v| v.estado == EstadoDeValor::Rechazado)
            .count()
    }

    pub fn convertidos(&self) -> usize {
        self.valores
            .iter()
            .filter(|v| v.estado == EstadoDeValor::Convertido && !v.editado)
            .count()
    }

    pub fn valor(&self, p: &IdProp) -> Option<&ValorPropuesto> {
        self.valores.iter().find(|v| &v.prop == p)
    }
}

/// Avisos sobre la respuesta entera.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AvisoDeIa {
    RespuestaReparada,
    RespuestaCortada,
    FilasRecortadas,
    FilasNoValidas,
    ClavesDesconocidas,
    FueraDeLoPedido,
}

/// **La propuesta entera**, lo que ensena la vista previa. Inmutable:
/// editar devuelve otra ([`EdicionDePropuesta`]). Nada esta escrito.
#[derive(Clone, Debug, PartialEq)]
pub struct Propuesta {
    pub base: IdBase,
    pub rellenar: bool,
    pub filas: Vec<FilaPropuesta>,
    pub origen: Option<ResumenDeOrigen>,
    /// En el orden en que aparecieron.
    pub avisos: Vec<(AvisoDeIa, usize)>,
    pub proveedor: String,
}

impl Propuesta {
    pub fn incluidas(&self) -> Vec<&FilaPropuesta> {
        self.filas
            .iter()
            .filter(|f| f.incluida && !f.validos().is_empty())
            .collect()
    }

    /// Lo que se escribiria al confirmar: filas al crear, valores al rellenar.
    pub fn por_escribir(&self) -> usize {
        if self.rellenar {
            self.incluidas().iter().map(|f| f.validos().len()).sum()
        } else {
            self.incluidas().len()
        }
    }

    pub fn aviso(&self, a: AvisoDeIa) -> usize {
        self.avisos
            .iter()
            .find(|(x, _)| *x == a)
            .map_or(0, |(_, n)| *n)
    }
}

/// **Lo que la persona cambia en la vista previa**: cada cambio devuelve
/// otra [`Propuesta`]; los valores escritos pasan por el mismo
/// [`Interprete`] que los del modelo.
pub struct EdicionDePropuesta;

impl EdicionDePropuesta {
    pub fn descartar(p: &Propuesta, clave: usize, descartada: bool) -> Propuesta {
        cambiar_fila(p, clave, |f| f.incluida = !descartada)
    }

    pub fn incluir_todas(p: &Propuesta, incluir: bool) -> Propuesta {
        let mut r = p.clone();
        for f in &mut r.filas {
            f.incluida = incluir;
        }
        r
    }

    /// Pone (o quita, con `nuevo` nada) el valor de `prop` en la fila.
    pub fn poner(
        p: &Propuesta,
        clave: usize,
        prop: &IdProp,
        nuevo: Option<ValorPropuesto>,
    ) -> Propuesta {
        cambiar_fila(p, clave, |f| match nuevo.clone() {
            None => f.valores.retain(|v| &v.prop != prop),
            Some(n) => match f.valores.iter_mut().find(|v| &v.prop == prop) {
                Some(v) => *v = n,
                None => f.valores.push(n),
            },
        })
    }

    /// Escrito a mano: se lee y se valida como lo del modelo. Vacio = quitar.
    pub fn escribir(
        p: &Propuesta,
        clave: usize,
        texto: &str,
        interprete: &Interprete,
        campo: &Propiedad,
    ) -> Propuesta {
        let Some(fila) = p.filas.iter().find(|f| f.clave == clave) else {
            return p.clone();
        };
        let nuevo = interprete.desde_texto(campo, texto, fila.fila.as_ref());
        Self::poner(p, clave, &campo.id, nuevo)
    }

    /// Una opcion, una casilla o varias opciones elegidas en la vista previa.
    pub fn elegir(
        p: &Propuesta,
        clave: usize,
        campo: &Propiedad,
        v: Option<Valor>,
        crudo: &str,
        interprete: &Interprete,
    ) -> Propuesta {
        let Some(fila) = p.filas.iter().find(|f| f.clave == clave) else {
            return p.clone();
        };
        let nuevo = interprete.desde_valor(campo, v, crudo, fila.fila.as_ref());
        Self::poner(p, clave, &campo.id, nuevo)
    }
}

fn cambiar_fila(p: &Propuesta, clave: usize, f: impl Fn(&mut FilaPropuesta)) -> Propuesta {
    let mut r = p.clone();
    for x in r.filas.iter_mut().filter(|x| x.clave == clave) {
        f(x);
    }
    r
}

// ─────────────────────────────── Relaciones ───────────────────────────────

/// **Los titulos de las colecciones a las que apuntan las relaciones**, para
/// que la IA pueda rellenar una RELACION por el titulo de la fila destino.
/// Solo casan los titulos **unicos** en su coleccion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitulosDeRelacion {
    por_destino: Vec<(IdBase, Vec<(String, IdFila)>)>,
    unicos: HashMap<IdBase, HashMap<String, IdFila>>,
}

impl TitulosDeRelacion {
    pub const MAX_EN_INDICACIONES: usize = 60;

    pub fn ninguna() -> TitulosDeRelacion {
        TitulosDeRelacion::default()
    }

    pub fn new(por_destino: Vec<(IdBase, Vec<(String, IdFila)>)>) -> TitulosDeRelacion {
        let mut unicos = HashMap::new();
        for (b, l) in &por_destino {
            let mut cuenta: HashMap<String, (usize, IdFila)> = HashMap::new();
            for (t, f) in l {
                let k = interprete::normal(t);
                if k.is_empty() {
                    continue;
                }
                cuenta
                    .entry(k)
                    .and_modify(|e| e.0 += 1)
                    .or_insert((1, f.clone()));
            }
            let m: HashMap<String, IdFila> = cuenta
                .into_iter()
                .filter(|(_, (n, _))| *n == 1)
                .map(|(k, (_, f))| (k, f))
                .collect();
            unicos.insert(b.clone(), m);
        }
        TitulosDeRelacion {
            por_destino,
            unicos,
        }
    }

    /// Desde los esquemas y las filas de las colecciones destino.
    pub fn de(destinos: &[(Base, InstantaneaFilas)]) -> TitulosDeRelacion {
        TitulosDeRelacion::new(
            destinos
                .iter()
                .map(|(b, filas)| {
                    let l = match b.titulo() {
                        None => Vec::new(),
                        Some(t) => filas
                            .filas()
                            .filter_map(|f| match f.valores.get(&t.id) {
                                Some(Valor::Texto(s)) => Some((s.clone(), f.id.clone())),
                                _ => None,
                            })
                            .collect(),
                    };
                    (b.id.clone(), l)
                })
                .collect(),
        )
    }

    pub fn destinos(&self) -> Vec<IdBase> {
        self.por_destino.iter().map(|(b, _)| b.clone()).collect()
    }

    pub fn buscar(&self, destino: &IdBase, titulo: &str) -> Option<IdFila> {
        self.unicos
            .get(destino)?
            .get(&interprete::normal(titulo))
            .cloned()
    }

    /// Los titulos que se le ensenan al modelo (como mucho `maximo`).
    pub fn titulos(&self, destino: &IdBase, maximo: usize) -> Vec<String> {
        let mut r: Vec<String> = Vec::new();
        if let Some((_, l)) = self.por_destino.iter().find(|(b, _)| b == destino) {
            for (t, _) in l {
                if !t.trim().is_empty() && !r.contains(t) {
                    r.push(t.clone());
                    if r.len() == maximo {
                        break;
                    }
                }
            }
        }
        r
    }
}
