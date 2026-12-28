//! **La IA de las bases en la Mesa del Mac** (Windows d0228840 y 2463b87b,
//! `ventana_chat/mesa/ia.rs`): crear filas desde un texto, una foto o un PDF,
//! o rellenar las propiedades vacías de unas filas, **con vista previa,
//! edición y confirmación**. Pedir y validar es `pindesk_bases::ia`; el
//! servicio, `pindesk_ia::filas_de_coleccion::ProveedorConMotor` con el motor
//! elegido en Ajustes › Asistente (o el servidor de PinDesk con la cuenta).
//!
//! - `ia_proponer` bloquea (la red): Swift la llama fuera del hilo principal.
//!   La propuesta queda aquí; nada se escribe.
//! - `ia_descartar`/`ia_editar` cambian la propuesta (inmutable: otra).
//! - `ia_confirmar` escribe un solo lote por el estado de la base (un paso de
//!   deshacer). La foto o el PDF se guardan entonces como mensaje del chat de
//!   la base y se enlazan a cada fila.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pindesk_bases::conversion::{self, ContextoDeConversion};
use pindesk_bases::ia::{
    AsistenteDeFilas, AvisoDeIa, CodigoDeFalloIa, Disponibilidad, EdicionDePropuesta, EnlaceDeOrigen,
    EnlaceSoloDeMensajes, EsquemaParaIa, EstadoDeValor, GuardaDeOrigen, ModoIa, Origen, Propuesta,
    ProveedorDeIa, ResumenDeOrigen, TipoDeOrigen, TitulosDeRelacion,
};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::CodigoDeValidacion;

use super::{MesaMac, catalogo, hoy};

/// Un valor propuesto, como se enseña.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ValorIaMac {
    pub prop: String,
    pub nombre: String,
    /// Como quedaría escrito («12/03/2026»); vacío si no vale.
    pub texto: String,
    /// Lo que escribió el modelo (o la persona).
    pub crudo: String,
    /// `bien`, `convertido` o `rechazado`.
    pub estado: String,
    /// Por qué no vale (ya traducido).
    pub motivo: Option<String>,
    pub editado: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FilaIaMac {
    pub clave: u32,
    /// Al rellenar, el título de la fila que se rellena.
    pub titulo: Option<String>,
    pub incluida: bool,
    pub valores: Vec<ValorIaMac>,
}

/// La propiedad que se puede editar en la vista previa.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CampoIaMac {
    pub prop: String,
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PropuestaIaMac {
    pub rellenar: bool,
    pub proveedor: String,
    pub filas: Vec<FilaIaMac>,
    pub campos: Vec<CampoIaMac>,
    /// Filas que se crearían (o valores que se rellenarían).
    pub por_escribir: u32,
    /// «Crear 3 filas» / «Rellenar 5 valores».
    pub boton: String,
    /// Los avisos de la respuesta, ya traducidos.
    pub avisos: Vec<String>,
    /// De dónde («acta.pdf»), si hay.
    pub origen: Option<String>,
}

/// Lo que contesta `ia_proponer`: la propuesta o el fallo traducido.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ResultadoIaMac {
    pub propuesta: Option<PropuestaIaMac>,
    pub fallo: Option<String>,
}

/// Si la IA se puede usar ahora y con qué (`lista`, `sin-conexion` o
/// `sin-clave`, y el nombre del servicio).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DisponibilidadIaMac {
    pub estado: String,
    pub servicio: String,
}

/// La IA en curso: la base, la propuesta y su origen.
pub(super) struct EnCurso {
    base: IdBase,
    propuesta: Propuesta,
    origen: Option<Origen>,
}

/// Lo que se está pidiendo (para «Cancelar»).
static CANCELAR: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn proveedor_real(motor: &str) -> (Box<dyn ProveedorDeIa + Send>, Disponibilidad) {
    use pindesk_ia::nube::{MotorNube, claves};
    let p = crate::asistente::turno::eleccion_publica(motor);
    let mut nombre = p.nombre().to_string();
    let mut m: Option<Arc<dyn pindesk_ia::motor::Motor>> = match claves::leer(p) {
        Some(clave) => Some(Arc::new(MotorNube::nuevo(p, clave))),
        None => crate::cuenta::motor_por_el_servidor().map(|m| Arc::new(m) as Arc<dyn pindesk_ia::motor::Motor>),
    };
    // La IA de Apple, si se eligio o si no hay otra.
    if (m.is_none() || motor == crate::ia_apple::ID)
        && let Some(apple) = crate::ia_apple::motor(crate::ia_apple::VENTANA_DEL_ASISTENTE)
    {
        nombre = apple.nombre().to_string();
        m = Some(apple);
    }
    let disp = if m.is_some() { Disponibilidad::Lista(nombre) } else { Disponibilidad::SinClave(nombre) };
    let d = disp.clone();
    let lee_pdf = p == pindesk_ia::nube::Proveedor::Claude;
    let prov = pindesk_ia::filas_de_coleccion::ProveedorConMotor::new(move || m.clone(), move || d.clone(), lee_pdf);
    *CANCELAR.lock().unwrap_or_else(|e| e.into_inner()) = Some(prov.cancelador());
    (Box::new(prov), disp)
}

fn clave_de_fallo(f: CodigoDeFalloIa) -> &'static str {
    match f {
        CodigoDeFalloIa::RespuestaIlegible => "col-ia-fallo-ilegible",
        CodigoDeFalloIa::SinFilas => "col-ia-fallo-sin-filas",
        CodigoDeFalloIa::OrigenIlegible => "col-ia-fallo-origen",
        CodigoDeFalloIa::NadaQueRellenar => "col-ia-fallo-nada",
        CodigoDeFalloIa::SinConexion => "col-ia-sin-conexion-expl",
        CodigoDeFalloIa::SinClave => "col-ia-sin-clave-expl",
        CodigoDeFalloIa::SoloLectura => "col-ia-solo-lectura-expl",
        _ => "col-ia-fallo-servicio",
    }
}

fn motivo(c: Option<CodigoDeValidacion>) -> &'static str {
    match c {
        Some(CodigoDeValidacion::OpcionNoExiste | CodigoDeValidacion::OpcionBorrada | CodigoDeValidacion::DemasiadasOpciones) => {
            "col-ia-motivo-opcion"
        }
        Some(CodigoDeValidacion::NumeroNoValido | CodigoDeValidacion::DemasiadasCifras) => "col-ia-motivo-numero",
        Some(CodigoDeValidacion::TituloDemasiadoLargo | CodigoDeValidacion::DemasiadoTexto) => "col-ia-motivo-largo",
        _ => "col-ia-motivo-formato",
    }
}

fn nombre_de(r: &ResumenDeOrigen, cat: &pindesk_store::Catalogo) -> String {
    if r.tipo == TipoDeOrigen::Texto && r.mensajes > 0 {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("d1", r.nombre.clone());
        cat.t_args("col-ia-mensajes-de", &a)
    } else {
        r.nombre.clone()
    }
}

fn con_n(cat: &pindesk_store::Catalogo, clave: &str, n: usize) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", n as i64);
    cat.t_args(clave, &a)
}

/// Los títulos de las filas de las bases a las que apuntan sus relaciones
/// (para rellenar una relación por su título).
fn titulos_de_relacion(repo: &dyn pindesk_bases::repositorio::RepositorioDeBases, base: &Base) -> TitulosDeRelacion {
    let mut destinos: Vec<IdBase> = base
        .vivas()
        .iter()
        .filter_map(|p| match &p.config {
            ConfigProp::Relacion { destino, .. } => Some(destino.clone()),
            _ => None,
        })
        .collect();
    destinos.dedup();
    if destinos.is_empty() {
        return TitulosDeRelacion::ninguna();
    }
    TitulosDeRelacion::new(
        destinos
            .into_iter()
            .filter_map(|d| {
                let b = repo.base(&d)?;
                let titulo = b.titulo()?.id.clone();
                let filas = repo.filas(&d);
                let l = filas
                    .ids()
                    .into_iter()
                    .filter_map(|id| match filas.fila(&id)?.valores.get(&titulo) {
                        Some(Valor::Texto(s)) => Some((s.clone(), id)),
                        _ => None,
                    })
                    .collect();
                Some((d, l))
            })
            .collect(),
    )
}

fn asistente(proveedor: Box<dyn ProveedorDeIa>, locale: &str) -> AsistenteDeFilas {
    let idioma = pindesk_store::resolver_idioma(locale, pindesk_store::ajustes::PreferenciaIdioma::Sistema);
    AsistenteDeFilas::new(proveedor, hoy(), "UTC").con_formateador(pindesk_store::textos_formato::formateador_para(idioma))
}

/// Guarda la foto o el PDF de origen como mensaje del chat de la base (el
/// mismo camino que «Desde el equipo») y lo enlaza.
struct GuardaEnElChat<'m> {
    mesa: &'m MesaMac,
}

impl GuardaDeOrigen for GuardaEnElChat<'_> {
    fn enlazar(&mut self, origen: &Origen, base: &Base) -> EnlaceDeOrigen {
        let guardar = |nombre: &str, bytes: &[u8]| -> Option<String> {
            let raiz = self.mesa.dentro.lock().unwrap_or_else(|e| e.into_inner()).propias.as_ref()?.1.clone();
            let chat = pindesk_almacen::colecciones::chat_de(base.id.as_str());
            let ruta = pindesk_proyecto::almacen::guardar_adjunto(&raiz, &chat, nombre, bytes).ok()?;
            self.mesa.apuntar_adjunto(&chat, nombre, &ruta, bytes.len() as i64)?.uid
        };
        let guardado = match origen {
            Origen::Foto { bytes, nombre, mime, mensaje: None } => guardar(nombre, bytes).map(|uid| Origen::Foto {
                bytes: Vec::new(),
                mime: mime.clone(),
                nombre: nombre.clone(),
                mensaje: Some(uid),
            }),
            Origen::Pdf { bytes, nombre, paginas, mensaje: None, .. } => guardar(nombre, bytes).map(|uid| Origen::Pdf {
                bytes: Vec::new(),
                nombre: nombre.clone(),
                texto: None,
                paginas: *paginas,
                hojas: Vec::new(),
                mensaje: Some(uid),
            }),
            _ => None,
        };
        EnlaceSoloDeMensajes.enlazar(guardado.as_ref().unwrap_or(origen), base)
    }
}

impl MesaMac {
    /// La vista previa de `p` para Swift.
    fn propuesta_mac(&self, p: &Propuesta, base: &Base, cat: &pindesk_store::Catalogo) -> PropuestaIaMac {
        let ctx = ContextoDeConversion::nuevo(base.id.clone(), hoy(), "UTC");
        let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let filas_base = d.repo.borrow().filas(&base.id);
        let titulo = base.titulo().map(|t| t.id.clone());
        let filas = p
            .filas
            .iter()
            .map(|f| FilaIaMac {
                clave: f.clave as u32,
                titulo: f.fila.as_ref().and_then(|id| {
                    match titulo.as_ref().and_then(|t| filas_base.fila(id)?.valores.get(t).cloned()) {
                        Some(Valor::Texto(s)) => Some(s),
                        _ => None,
                    }
                }),
                incluida: f.incluida,
                valores: f
                    .valores
                    .iter()
                    .map(|v| {
                        let prop = base.propiedad(&v.prop);
                        ValorIaMac {
                            prop: v.prop.0.clone(),
                            nombre: prop.map(|p| p.nombre.clone()).unwrap_or_default(),
                            texto: match (prop, &v.valor) {
                                (Some(p), Some(x)) => conversion::texto(p, x, &ctx),
                                _ => String::new(),
                            },
                            crudo: v.crudo.clone(),
                            estado: match v.estado {
                                EstadoDeValor::Bien => "bien",
                                EstadoDeValor::Convertido => "convertido",
                                EstadoDeValor::Rechazado => "rechazado",
                            }
                            .into(),
                            motivo: (v.estado == EstadoDeValor::Rechazado).then(|| cat.t(motivo(v.motivo))),
                            editado: v.editado,
                        }
                    })
                    .collect(),
            })
            .collect();
        let campos = EsquemaParaIa::campos(base, false, &[])
            .into_iter()
            .map(|p| CampoIaMac { prop: p.id.0.clone(), nombre: p.nombre.clone(), tipo: p.tipo.nombre().to_string() })
            .collect();
        let n = p.por_escribir();
        let avisos = p
            .avisos
            .iter()
            .map(|(a, n)| match a {
                AvisoDeIa::RespuestaReparada => cat.t("col-ia-aviso-reparada"),
                AvisoDeIa::RespuestaCortada => cat.t("col-ia-aviso-cortada"),
                AvisoDeIa::FilasRecortadas => con_n(cat, "col-ia-aviso-recortadas", *n),
                AvisoDeIa::FilasNoValidas => con_n(cat, "col-ia-aviso-no-validas", *n),
                AvisoDeIa::ClavesDesconocidas | AvisoDeIa::FueraDeLoPedido => con_n(cat, "col-ia-aviso-ignoradas", *n),
            })
            .collect();
        PropuestaIaMac {
            rellenar: p.rellenar,
            proveedor: p.proveedor.clone(),
            filas,
            campos,
            por_escribir: n as u32,
            boton: con_n(cat, if p.rellenar { "col-ia-rellenar-n" } else { "col-ia-crear-n" }, n),
            avisos,
            origen: p.origen.as_ref().map(|r| nombre_de(r, cat)),
        }
    }

    /// Pide la propuesta con `proveedor` (el real o, en las pruebas, uno
    /// falso). `filas` vacío: crear; si no, rellenar esas.
    pub(super) fn proponer_con(
        &self,
        id: &str,
        filas: &[String],
        origen: Option<Origen>,
        proveedor: Box<dyn ProveedorDeIa>,
        locale: &str,
    ) -> ResultadoIaMac {
        let cat = catalogo(locale);
        let fallo = |c: CodigoDeFalloIa| ResultadoIaMac { propuesta: None, fallo: Some(cat.t(clave_de_fallo(c))) };
        let (base, modo, solo, relaciones) = {
            let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let Some(e) = d.abrir(id) else { return fallo(CodigoDeFalloIa::Servicio) };
            let Some(base) = e.base().cloned() else { return fallo(CodigoDeFalloIa::Servicio) };
            let solo = e.solo_lectura() || base.id.es_del_sistema();
            let modo = if filas.is_empty() {
                ModoIa::Crear
            } else {
                ModoIa::Rellenar(filas.iter().filter_map(|f| e.filas().fila(&IdFila::new(f.clone())).cloned()).collect())
            };
            let relaciones = titulos_de_relacion(&*d.repo.borrow(), &base);
            (base, modo, solo, relaciones)
        };
        let asis = asistente(proveedor, locale);
        let interprete = asis.interprete_de(&base, relaciones.clone());
        match asis.proponer(&base, &modo, origen.as_ref(), solo, &relaciones, &interprete) {
            Ok(p) => {
                let mac = self.propuesta_mac(&p, &base, &cat);
                *self.ia.lock().unwrap_or_else(|e| e.into_inner()) = Some(EnCurso { base: base.id.clone(), propuesta: p, origen });
                ResultadoIaMac { propuesta: Some(mac), fallo: None }
            }
            Err(f) => fallo(f.codigo),
        }
    }

    fn con_propuesta(&self, locale: &str, cambiar: impl FnOnce(&Propuesta, &Base) -> Propuesta) -> Option<PropuestaIaMac> {
        let cat = catalogo(locale);
        let base = {
            let ia = self.ia.lock().unwrap_or_else(|e| e.into_inner());
            let b = ia.as_ref()?.base.clone();
            self.dentro.lock().unwrap_or_else(|e| e.into_inner()).repo.borrow().base(&b)?
        };
        let mut ia = self.ia.lock().unwrap_or_else(|e| e.into_inner());
        let en = ia.as_mut()?;
        en.propuesta = cambiar(&en.propuesta, &base);
        let p = en.propuesta.clone();
        drop(ia);
        Some(self.propuesta_mac(&p, &base, &cat))
    }
}

#[uniffi::export]
impl MesaMac {
    /// Si la IA se puede usar con `motor` (el de Ajustes › Asistente).
    pub fn ia_disponible(&self, motor: String) -> DisponibilidadIaMac {
        let (_, d) = proveedor_real(&motor);
        match d {
            Disponibilidad::Lista(n) => DisponibilidadIaMac { estado: "lista".into(), servicio: n },
            Disponibilidad::SinConexion => DisponibilidadIaMac { estado: "sin-conexion".into(), servicio: String::new() },
            Disponibilidad::SinClave(n) => DisponibilidadIaMac { estado: "sin-clave".into(), servicio: n },
        }
    }

    /// **Pide la propuesta** (bloquea: la red). `filas` vacío: crear filas
    /// desde `texto` o el fichero `ruta` (foto o PDF; `texto_de_pdf`, el
    /// sacado con PDFKit, y `paginas`); con filas, rellenar sus vacías (el
    /// origen es opcional). No escribe nada.
    pub fn ia_proponer(
        &self,
        id: String,
        filas: Vec<String>,
        texto: Option<String>,
        ruta: Option<String>,
        texto_de_pdf: Option<String>,
        paginas: Option<u32>,
        motor: String,
        locale: String,
    ) -> ResultadoIaMac {
        let origen = match (texto.filter(|t| !t.trim().is_empty()), ruta) {
            (Some(t), _) => Some(Origen::Texto { texto: t, nombre: catalogo(&locale).t("col-ia-texto"), mensajes: Vec::new() }),
            (None, Some(r)) => {
                let camino = std::path::Path::new(&r);
                let nombre = camino.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let Ok(bytes) = std::fs::read(camino) else {
                    let cat = catalogo(&locale);
                    return ResultadoIaMac { propuesta: None, fallo: Some(cat.t("col-ia-fallo-origen")) };
                };
                let ext = camino.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if ext == "pdf" {
                    Some(Origen::Pdf { bytes, nombre, texto: texto_de_pdf, paginas, hojas: Vec::new(), mensaje: None })
                } else {
                    let mime = match ext.as_str() {
                        "png" => "image/png",
                        "heic" => "image/heic",
                        "webp" => "image/webp",
                        "gif" => "image/gif",
                        _ => "image/jpeg",
                    };
                    Some(Origen::Foto { bytes, mime: mime.into(), nombre, mensaje: None })
                }
            }
            (None, None) => None,
        };
        let (prov, _) = proveedor_real(&motor);
        let r = self.proponer_con(&id, &filas, origen, prov, &locale);
        *CANCELAR.lock().unwrap_or_else(|e| e.into_inner()) = None;
        r
    }

    /// «Cancelar» mientras se piensa.
    pub fn ia_cancelar(&self) {
        if let Some(c) = CANCELAR.lock().unwrap_or_else(|e| e.into_inner()).take() {
            c.store(true, Ordering::SeqCst);
        }
    }

    /// «Descartar» / «Recuperar» una fila propuesta.
    pub fn ia_descartar(&self, clave: u32, descartada: bool, locale: String) -> Option<PropuestaIaMac> {
        self.con_propuesta(&locale, |p, _| EdicionDePropuesta::descartar(p, clave as usize, descartada))
    }

    /// Escribe a mano el valor de `prop` en la fila propuesta `clave` (se
    /// convierte y valida como lo de la IA).
    pub fn ia_editar(&self, clave: u32, prop: String, texto: String, locale: String) -> Option<PropuestaIaMac> {
        let relaciones = {
            let ia = self.ia.lock().unwrap_or_else(|e| e.into_inner());
            let b = ia.as_ref()?.base.clone();
            let d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
            let base = d.repo.borrow().base(&b)?;
            let r = titulos_de_relacion(&*d.repo.borrow(), &base);
            r
        };
        let l = locale.clone();
        self.con_propuesta(&locale, move |p, base| {
            let Some(campo) = base.propiedad(&IdProp::new(prop)).cloned() else { return p.clone() };
            let asis = asistente(Box::new(SinServicio), &l);
            let interprete = asis.interprete_de(base, relaciones);
            EdicionDePropuesta::escribir(p, clave as usize, &texto, &interprete, &campo)
        })
    }

    /// **Escribe lo confirmado**: un lote (un paso de deshacer). El aviso
    /// («3 filas creadas con IA»); `None` si no se pudo.
    pub fn ia_confirmar(&self, locale: String) -> Option<String> {
        let cat = catalogo(&locale);
        let en = self.ia.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        let p = &en.propuesta;
        if p.por_escribir() == 0 {
            return None;
        }
        let pie = en.origen.as_ref().map(|o| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("d1", nombre_de(&o.resumen(), &cat));
            cat.t_args(if p.rellenar { "col-ia-pie-rellenada" } else { "col-ia-pie" }, &a)
        });
        let base = self.dentro.lock().unwrap_or_else(|e| e.into_inner()).repo.borrow().base(&en.base)?;
        // La guarda escribe en el chat (toma el candado): antes del lote.
        let enlace = en.origen.as_ref().map(|o| GuardaEnElChat { mesa: self }.enlazar(o, &base));
        let mut asis = asistente(Box::new(SinServicio), &locale);
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.abrir(en.base.as_str())?;
        let actuales = e.filas().clone();
        let op = asis.plan(p, &base, en.origen.as_ref(), enlace.as_ref(), pie.as_deref(), Some(&|id: &IdFila| actuales.fila(id).cloned()))?;
        if e.aplicar(op).is_none() {
            e.olvidar_error();
            return None;
        }
        let n = p.por_escribir();
        Some(con_n(&cat, if p.rellenar { "col-ia-hecho-rellenadas" } else { "col-ia-hecho-creadas" }, n))
    }

    /// Cierra la IA sin escribir nada.
    pub fn ia_cerrar(&self) {
        *self.ia.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Las filas que «Rellenar con IA» rellena: las elegidas o, sin
    /// elegidas, las visibles con algo vacío (como mucho 20).
    pub fn ia_filas_a_rellenar(&self, id: String, elegidas: Vec<String>) -> Vec<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = d.abrir(&id) else { return Vec::new() };
        let Some(base) = e.base() else { return Vec::new() };
        let campos = EsquemaParaIa::campos(base, false, &[]);
        let mut orden = Vec::new();
        super::en_orden(&e.resultado().grupos, &mut orden);
        orden
            .into_iter()
            .map(|(f, _)| f)
            .filter(|f| elegidas.is_empty() || elegidas.contains(&f.0))
            .filter(|f| e.filas().fila(f).is_some_and(|x| campos.iter().any(|p| !x.valores.contains_key(&p.id))))
            .take(20)
            .map(|f| f.0)
            .collect()
    }
}

/// Para editar y confirmar no hace falta el servicio.
struct SinServicio;

impl ProveedorDeIa for SinServicio {
    fn disponibilidad(&self) -> Disponibilidad {
        Disponibilidad::SinConexion
    }
    fn lee_pdf(&self) -> bool {
        false
    }
    fn ve_imagenes(&self) -> bool {
        false
    }
    fn pedir(&self, _: &pindesk_bases::ia::PeticionDeIa) -> Result<String, pindesk_bases::ia::FalloDeIa> {
        Err(pindesk_bases::ia::FalloDeIa::de(CodigoDeFalloIa::SinConexion))
    }
}

#[cfg(test)]
pub(super) struct Falso(pub String);

#[cfg(test)]
impl ProveedorDeIa for Falso {
    fn disponibilidad(&self) -> Disponibilidad {
        Disponibilidad::Lista("Falsa".into())
    }
    fn lee_pdf(&self) -> bool {
        false
    }
    fn ve_imagenes(&self) -> bool {
        true
    }
    fn pedir(&self, _: &pindesk_bases::ia::PeticionDeIa) -> Result<String, pindesk_bases::ia::FalloDeIa> {
        Ok(self.0.clone())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ia_propone_se_edita_y_se_confirma_en_un_paso() {
        let m = MesaMac::nueva();
        let id = m.colecciones()[0].id.clone();
        let antes = m.tabla(id.clone(), String::new()).unwrap();
        let titulo = {
            let d = m.dentro.lock().unwrap();
            let b = d.repo.borrow().base(&IdBase::new(id.clone())).unwrap();
            b.titulo().unwrap().nombre.clone()
        };
        let resp = format!(r#"{{"filas":[{{"{titulo}":"Pedir arena"}},{{"{titulo}":"Pedir grava"}}]}}"#);
        let falso = |t: &str| -> Box<dyn ProveedorDeIa> { Box::new(Falso(t.to_string())) };
        // Sin origen no se crea nada.
        let r = m.proponer_con(&id, &[], None, falso(&resp), "es");
        assert!(r.propuesta.is_none() && r.fallo.is_some());
        let origen = Origen::Texto { texto: "arena y grava".into(), nombre: "Texto".into(), mensajes: Vec::new() };
        let r = m.proponer_con(&id, &[], Some(origen.clone()), falso(&resp), "es");
        let p = r.propuesta.unwrap_or_else(|| panic!("{:?}", r.fallo));
        assert!(!p.rellenar);
        assert_eq!(p.filas.len(), 2);
        assert_eq!(p.por_escribir, 2);
        assert!(p.boton.contains('2'), "{}", p.boton);
        assert_eq!(p.filas[0].valores[0].texto, "Pedir arena");
        // Descartar la segunda y corregir la primera a mano.
        let p = m.ia_descartar(p.filas[1].clave, true, "es".into()).unwrap();
        assert_eq!(p.por_escribir, 1);
        let prop = p.filas[0].valores[0].prop.clone();
        let p = m.ia_editar(p.filas[0].clave, prop, "Pedir arena fina".into(), "es".into()).unwrap();
        assert!(p.filas[0].valores[0].editado);
        // Confirmar: una fila nueva, y se deshace de una vez.
        let aviso = m.ia_confirmar("es".into()).unwrap();
        assert!(!aviso.starts_with("col-"), "{aviso}");
        let t = m.tabla(id.clone(), String::new()).unwrap();
        assert_eq!(t.filas.len(), antes.filas.len() + 1);
        assert!(t.filas.iter().any(|f| f.titulo == "Pedir arena fina"));
        assert!(m.ia_confirmar("es".into()).is_none(), "ya no hay propuesta");
        assert!(m.deshacer(id.clone()));
        assert_eq!(m.tabla(id.clone(), String::new()).unwrap().filas.len(), antes.filas.len());
        // Una respuesta que no se lee.
        let r = m.proponer_con(&id, &[], Some(origen), falso("no es json"), "es");
        assert!(r.fallo.is_some_and(|f| !f.starts_with("col-")));
        // Rellenar: nada vacío que rellenar en filas que no existen.
        assert!(m.proponer_con(&id, &["no-esta".into()], None, falso(&resp), "es").fallo.is_some());
        assert!(m.ia_filas_a_rellenar(id.clone(), vec!["no-esta".into()]).is_empty());
    }
}
