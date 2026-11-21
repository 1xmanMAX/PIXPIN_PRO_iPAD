//! **El replanteo y el levantamiento en campo, para Swift** (Windows 0.24.4
//! y 0.24.5, `apps/pindesk/src/replanteo.rs`; Android 0.238-0.239,
//! `planos/replanteo/`). Todo lo que se cuenta es de `pindesk_replanteo`
//! (`estado::Estado`, «la ventana sin la ventana»); aqui solo se abre el
//! archivo, se guarda el avance y se pasa a records lo que la pantalla
//! pinta.
//!
//! El avance (hecho o pendiente, la estacion, la union, lo tomado y las
//! lineas) va en `anot-<uid del mensaje>.replanteo.json` y viaja con su chat;
//! un fichero que no es del chat lo guarda en `cache/replanteo/`, que no
//! viaja. Lo que llega de otro aparato mientras esta abierto se junta con
//! [`ReplanteoMac::mirar`].

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use pindesk_proyecto::anotado as an;
use pindesk_replanteo::avance::{self, Union};
use pindesk_replanteo::cuentas;
use pindesk_replanteo::estado::{Editando, Estado, Filtro, Fuente};
use pindesk_replanteo::formulario::Formulario;
use pindesk_replanteo::perfil::{self, Clase, Perfil};
use pindesk_replanteo::puntos::{Ejes, Punto};

use crate::textos::CatalogoDeTextos;
use crate::{ErrorNucleo, MensajeChat, Nucleo};

/// Un punto del plano y de la lista.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoReplanteo {
    pub nombre: String,
    pub norte: f64,
    pub este: f64,
    pub cota: Option<f64>,
    /// Las coordenadas como estan en el archivo (todas sus cifras).
    pub texto_norte: String,
    pub texto_este: String,
    pub texto_cota: Option<String>,
    pub descripcion: String,
    /// Tomado en campo (no del diseño).
    pub tomado: bool,
    pub hecho: bool,
    /// Si cuenta para el avance (no la estacion ni el punto atras).
    pub cuenta: bool,
}

/// Una linea del levantamiento (a mano o por codigo).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineaReplanteo {
    pub id: String,
    pub codigo: Option<String>,
    pub cerrada: bool,
    pub nombres: Vec<String>,
    pub este: Vec<f64>,
    pub norte: Vec<f64>,
    pub largo: f64,
    pub area: Option<f64>,
}

/// **Lo que se ve ahora** (el plano, la lista y la barra).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VistaReplanteo {
    /// Sube con cada cambio.
    pub version: u64,
    pub puntos: Vec<PuntoReplanteo>,
    /// Los nombres de la lista (con el filtro y la busqueda), en su orden.
    pub lista: Vec<String>,
    pub total: u32,
    pub hechos: u32,
    pub faltan: u32,
    pub tomados: u32,
    pub estacion: Option<String>,
    pub atras: Option<String>,
    /// `no`, `archivo` o `toques`.
    pub union: String,
    /// Lo unido (los puntos en el orden de la union).
    pub unidos_este: Vec<f64>,
    pub unidos_norte: Vec<f64>,
    pub lineas: Vec<LineaReplanteo>,
    /// La linea que se esta trazando (su id).
    pub trazando: Option<String>,
    pub elegido: Option<String>,
    pub linea_elegida: Option<String>,
    /// Eligiendo puntos para un perfil: los tocados en orden.
    pub eligiendo: Option<Vec<String>>,
    /// Si hay un perfil abierto.
    pub con_perfil: bool,
    /// El sistema de coordenadas (su nombre), si lo hay.
    pub sistema: Option<String>,
    pub decimales: u32,
    /// `None`, sin malla; `Some(0)`, automatica; si no, el paso en metros.
    pub malla: Option<f64>,
    /// `NE` o `EN`: el orden de los ejes en el archivo.
    pub ejes: String,
    pub omitidas: u32,
}

/// Desde la estacion: lo que se mete en el instrumento.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DesdeLaEstacionMac {
    pub azimut: String,
    pub rumbo: String,
    pub angulo: Option<String>,
    pub distancia: String,
    pub desnivel: Option<String>,
    pub inclinada: Option<String>,
}

/// Lo que se separo un tomado del punto del diseño que replantea.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SeparacionReplanteo {
    pub nombre: String,
    pub d_norte: String,
    pub d_este: String,
    pub d_cota: Option<String>,
    pub horizontal: String,
}

/// **La ficha del punto elegido.**
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FichaReplanteo {
    pub punto: PuntoReplanteo,
    pub desde: Option<DesdeLaEstacionMac>,
    pub separaciones: Vec<SeparacionReplanteo>,
    /// Si es un tomado: su codigo y de que punto es el replanteo.
    pub codigo: Option<String>,
    pub de: Option<String>,
}

/// Un vertice del perfil.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VerticePerfil {
    pub nombre: String,
    pub progresiva: f64,
    pub cota: Option<f64>,
}

/// Un tramo del perfil.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TramoPerfil {
    pub desde: u32,
    pub hasta: u32,
    pub horizontal: f64,
    pub desnivel: Option<f64>,
    pub pendiente: Option<f64>,
    /// `suave`, `moderada`, `fuerte` o `sin-z`.
    pub clase: String,
    pub texto: String,
}

/// **El perfil en elevacion** con la pendiente de cada tramo (Android 0.239).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PerfilReplanteo {
    pub titulo: String,
    pub cerrada: bool,
    pub invertido: bool,
    pub vertices: Vec<VerticePerfil>,
    pub tramos: Vec<TramoPerfil>,
    pub planta: f64,
    pub real: f64,
    pub subida: f64,
    pub bajada: f64,
    pub desnivel: Option<f64>,
    pub maxima: Option<f64>,
    pub minima: Option<f64>,
    /// La exageracion vertical guardada (`0`: automatica).
    pub exageracion: f64,
    pub suave: f64,
    pub fuerte: f64,
    pub decimales: u32,
}

/// Un tomado, para editarlo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TomadoReplanteo {
    pub id: String,
    pub nombre: String,
    pub norte: String,
    pub este: String,
    pub cota: Option<String>,
    pub codigo: String,
    pub de: Option<String>,
}

/// **El formulario de un punto tomado** (Android `MeterPunto.kt`): con sus
/// coordenadas o como lo da la estacion. Las alturas se quedan de un punto
/// al siguiente.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FormularioReplanteo {
    /// El id del tomado que se edita (`None`: uno nuevo).
    pub id: Option<String>,
    pub nombre: String,
    pub norte: String,
    pub este: String,
    pub cota: String,
    pub codigo: String,
    /// De que punto del diseño es el replanteo.
    pub de: Option<String>,
    /// Desde la estacion (si no, con sus coordenadas).
    pub polar: bool,
    pub angulo: String,
    pub distancia: String,
    pub inclinada: bool,
    pub vertical: String,
    pub cenital: bool,
    pub altura_instrumento: String,
    pub altura_prisma: String,
    /// Si hay estacion (si no, solo coordenadas).
    pub hay_estacion: bool,
}

impl FormularioReplanteo {
    fn de(f: Formulario, e: &Estado) -> FormularioReplanteo {
        FormularioReplanteo {
            id: f.id,
            nombre: f.nombre,
            norte: f.norte,
            este: f.este,
            cota: f.cota,
            codigo: f.codigo,
            de: f.de,
            polar: f.polar,
            angulo: f.angulo,
            distancia: f.distancia,
            inclinada: f.inclinada,
            vertical: f.vertical,
            cenital: f.cenital,
            altura_instrumento: e.altura_instrumento.clone(),
            altura_prisma: e.altura_prisma.clone(),
            hay_estacion: e.estacion().is_some(),
        }
    }

    /// El formulario del nucleo (y las alturas, al estado).
    fn al_estado(&self, e: &mut Estado) -> Formulario {
        e.altura_instrumento = self.altura_instrumento.clone();
        e.altura_prisma = self.altura_prisma.clone();
        Formulario {
            id: self.id.clone(),
            nombre: self.nombre.clone(),
            norte: self.norte.clone(),
            este: self.este.clone(),
            cota: self.cota.clone(),
            codigo: self.codigo.clone(),
            de: self.de.clone(),
            polar: self.polar,
            angulo: self.angulo.clone(),
            distancia: self.distancia.clone(),
            inclinada: self.inclinada,
            vertical: self.vertical.clone(),
            cenital: self.cenital,
        }
    }
}

struct Dentro {
    e: Estado,
    fichero: PathBuf,
    visto: Option<SystemTime>,
}

/// **Un archivo de puntos abierto** en la pantalla de replanteo.
#[derive(uniffi::Object)]
pub struct ReplanteoMac {
    dentro: Mutex<Dentro>,
    /// Si el avance viaja con su chat.
    pub viaja: bool,
}

fn modificado(f: &Path) -> Option<SystemTime> {
    std::fs::metadata(f).and_then(|m| m.modified()).ok()
}

fn filtro_de(t: &str) -> Filtro {
    match t {
        "faltan" => Filtro::Faltan,
        "hechos" => Filtro::Hechos,
        "tomados" => Filtro::Tomados,
        _ => Filtro::Todos,
    }
}

fn punto_mac(e: &Estado, p: &Punto) -> PuntoReplanteo {
    PuntoReplanteo {
        nombre: p.nombre.clone(),
        norte: p.norte,
        este: p.este,
        cota: p.cota,
        texto_norte: p.texto_norte.clone(),
        texto_este: p.texto_este.clone(),
        texto_cota: p.texto_cota.clone(),
        descripcion: p.descripcion.clone(),
        tomado: p.tomado,
        hecho: e.avance.hecho(&p.nombre),
        cuenta: e.cuenta(p),
    }
}

fn clase_de(c: Clase) -> &'static str {
    match c {
        Clase::Suave => "suave",
        Clase::Moderada => "moderada",
        Clase::Fuerte => "fuerte",
        Clase::SinZ => "sin-z",
    }
}

fn perfil_mac(e: &Estado, f: &Fuente, p: &Perfil, t: &CatalogoDeTextos) -> PerfilReplanteo {
    let g = e.guardado_de(Some(f));
    let dec = e.decimales();
    let (sin_z, vertical) = (t.catalogo().t("perfil-sin-z"), t.catalogo().t("perfil-vertical-tramo"));
    PerfilReplanteo {
        titulo: e.titulo_de(Some(f)),
        cerrada: p.cerrada,
        invertido: g.invertido,
        vertices: p
            .vertices
            .iter()
            .map(|v| VerticePerfil {
                nombre: v.punto.nombre.clone(),
                progresiva: v.progresiva,
                cota: v.cota(),
            })
            .collect(),
        tramos: p
            .tramos
            .iter()
            .map(|x| TramoPerfil {
                desde: x.desde.indice as u32,
                hasta: x.hasta.indice as u32,
                horizontal: x.horizontal,
                desnivel: x.desnivel,
                pendiente: x.pendiente,
                clase: clase_de(perfil::clase(x, &g)).into(),
                texto: perfil::texto_de_tramo(x, dec, &sin_z, &vertical),
            })
            .collect(),
        planta: p.planta(),
        real: p.real(),
        subida: p.subida(),
        bajada: p.bajada(),
        desnivel: p.desnivel(),
        maxima: p.maxima().and_then(|v| v.cota()),
        minima: p.minima().and_then(|v| v.cota()),
        exageracion: g.exageracion,
        suave: g.suave,
        fuerte: g.fuerte,
        decimales: dec as u32,
    }
}

impl ReplanteoMac {
    fn con<T>(&self, f: impl FnOnce(&mut Estado) -> T) -> T {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut d.e)
    }
}

#[uniffi::export]
impl ReplanteoMac {
    /// **Lo que se ve**, con el filtro (`todos`, `faltan`, `hechos`,
    /// `tomados`) y lo buscado.
    pub fn vista(&self, filtro: String, buscar: String) -> VistaReplanteo {
        self.con(|e| {
            e.filtro = filtro_de(&filtro);
            e.buscar = buscar;
            let puntos: Vec<PuntoReplanteo> = e.puntos().iter().map(|p| punto_mac(e, p)).collect();
            let unidos = e.unidos();
            let lineas = e
                .lineas()
                .into_iter()
                .map(|l| LineaReplanteo {
                    id: l.id.clone(),
                    codigo: l.codigo.clone(),
                    cerrada: l.cerrada,
                    nombres: l.puntos.iter().map(|p| p.nombre.clone()).collect(),
                    este: l.puntos.iter().map(|p| p.este).collect(),
                    norte: l.puntos.iter().map(|p| p.norte).collect(),
                    largo: l.largo(),
                    area: l.cerrada.then(|| l.area()),
                })
                .collect();
            VistaReplanteo {
                version: e.version,
                lista: e.de_la_lista().iter().map(|p| p.nombre.clone()).collect(),
                total: e.total() as u32,
                hechos: e.hechos() as u32,
                faltan: e.cuantos(Filtro::Faltan) as u32,
                tomados: e.cuantos(Filtro::Tomados) as u32,
                estacion: e.estacion().map(|p| p.nombre.clone()),
                atras: e.atras().map(|p| p.nombre.clone()),
                union: e.union().id().into(),
                unidos_este: unidos.iter().map(|p| p.este).collect(),
                unidos_norte: unidos.iter().map(|p| p.norte).collect(),
                lineas,
                trazando: e.linea_en_curso().map(|l| l.id.clone()),
                elegido: e.elegido.clone(),
                linea_elegida: e.linea_elegida.clone(),
                eligiendo: e.eligiendo.clone(),
                con_perfil: e.perfil.is_some(),
                sistema: e.sistema().map(|s| s.nombre("")),
                decimales: e.decimales() as u32,
                malla: e.malla,
                ejes: match e.ejes() {
                    Ejes::NE => "NE".into(),
                    Ejes::EN => "EN".into(),
                },
                omitidas: e.leido.omitidas.len() as u32,
                puntos,
            }
        })
    }

    /// **La ficha de `nombre`**: sus coordenadas, desde la estacion y lo
    /// que se separo lo tomado.
    pub fn ficha(&self, nombre: String) -> Option<FichaReplanteo> {
        self.con(|e| {
            let p = e.punto(&nombre)?.clone();
            let dec = e.decimales();
            let desde = e.estacion().filter(|s| s.nombre != p.nombre).map(|s| {
                let d = cuentas::desde_la_estacion(s, e.atras(), &p);
                DesdeLaEstacionMac {
                    azimut: cuentas::dms(d.azimut, 0),
                    rumbo: cuentas::rumbo(d.azimut),
                    angulo: d.angulo.map(|a| cuentas::dms(a, 0)),
                    distancia: cuentas::metros(d.distancia, dec),
                    desnivel: d.desnivel.map(|z| cuentas::con_signo(z, dec)),
                    inclinada: d.inclinada.map(|z| cuentas::metros(z, dec)),
                }
            });
            let separaciones = e
                .replanteos_de(&p)
                .iter()
                .map(|t| SeparacionReplanteo {
                    nombre: t.nombre.clone(),
                    d_norte: cuentas::con_signo(t.norte - p.norte, dec),
                    d_este: cuentas::con_signo(t.este - p.este, dec),
                    d_cota: t.cota.zip(p.cota).map(|(a, b)| cuentas::con_signo(a - b, dec)),
                    horizontal: cuentas::metros(cuentas::distancia(&p, t), dec),
                })
                .collect();
            let tomado = e.tomado(&nombre).cloned();
            Some(FichaReplanteo {
                punto: punto_mac(e, &p),
                desde,
                separaciones,
                codigo: tomado.as_ref().map(|t| t.codigo.clone()),
                de: tomado.and_then(|t| t.de),
            })
        })
    }

    /// Toca un punto (`None`: ninguno): se elige; trazando, se añade.
    pub fn tocar(&self, nombre: Option<String>) {
        self.con(|e| e.tocar(nombre.as_deref()));
    }

    /// Marca o desmarca `nombre` como hecho.
    pub fn alternar(&self, nombre: String) {
        self.con(|e| e.alternar(&nombre));
    }

    /// El siguiente que falta (el mas cercano al ultimo hecho).
    pub fn siguiente(&self) -> Option<String> {
        self.con(|e| e.siguiente())
    }

    pub fn poner_estacion(&self, nombre: Option<String>) {
        self.con(|e| e.poner_estacion(nombre));
    }

    /// `automatico`: el de la descripcion; si no, `nombre` (o ninguno).
    pub fn poner_atras(&self, nombre: Option<String>, automatico: bool) {
        self.con(|e| e.poner_atras(nombre, automatico));
    }

    /// `no`, `archivo` o `toques`.
    pub fn poner_union(&self, union: String) {
        self.con(|e| e.poner_union(Union::de(Some(&union))));
    }

    pub fn borrar_trazo(&self) {
        self.con(|e| e.borrar_trazo());
    }

    /// Norte y este al reves (el archivo los traia cambiados).
    pub fn cambiar_ejes(&self) {
        self.con(|e| e.cambiar_ejes());
    }

    /// `None`, sin malla; `Some(0)`, automatica; si no, el paso.
    pub fn poner_malla(&self, paso: Option<f64>) {
        self.con(|e| {
            e.malla = paso;
            e.version += 1;
        });
    }

    // ------------------------------------------------------ el levantamiento

    pub fn nombre_siguiente(&self) -> String {
        self.con(|e| e.nombre_siguiente())
    }

    pub fn codigos_recientes(&self) -> Vec<String> {
        self.con(|e| e.codigos_recientes(8))
    }

    /// Con un punto del diseño elegido, de cual seria el replanteo.
    pub fn replanteo_de_lo_elegido(&self) -> Option<String> {
        self.con(|e| {
            e.meter_punto();
            e.editando = None;
            e.replanteo_de.clone()
        })
    }

    pub fn tomado(&self, nombre: String) -> Option<TomadoReplanteo> {
        self.con(|e| {
            e.tomado(&nombre).map(|t| TomadoReplanteo {
                id: t.id.clone(),
                nombre: t.nombre.clone(),
                norte: t.norte.clone(),
                este: t.este.clone(),
                cota: t.cota.clone(),
                codigo: t.codigo.clone(),
                de: t.de.clone(),
            })
        })
    }

    /// **Guarda un punto tomado** (nuevo sin `id`). `false` si falta el
    /// nombre, las cifras no se leen o el nombre ya es de otro punto.
    #[allow(clippy::too_many_arguments)]
    pub fn guardar_tomado(
        &self,
        nombre: String,
        norte: String,
        este: String,
        cota: Option<String>,
        codigo: String,
        de: Option<String>,
        id: Option<String>,
    ) -> bool {
        self.con(|e| {
            e.guardar_tomado(&nombre, &norte, &este, cota.as_deref(), &codigo, de.as_deref(), id.as_deref())
                .is_some()
        })
    }

    /// **Abre el formulario**: uno nuevo (con un punto del diseño elegido,
    /// como su replanteo) o el del tomado `nombre`.
    pub fn abrir_formulario(&self, tomado: Option<String>) -> Option<FormularioReplanteo> {
        self.con(|e| {
            match tomado {
                Some(n) => e.editando = Some(Editando::Tomado(n)),
                None => e.meter_punto(),
            }
            let f = Formulario::abrir(e);
            e.editando = None;
            f.map(|f| FormularioReplanteo::de(f, e))
        })
    }

    /// Lo calculado desde la estacion («N …  E …  Z …»).
    pub fn calculado(&self, formulario: FormularioReplanteo) -> String {
        self.con(|e| formulario.al_estado(e).calculado(e))
    }

    /// **Guarda el punto del formulario**. `false` si falta una cifra o el
    /// nombre ya es de otro punto.
    pub fn guardar_formulario(&self, formulario: FormularioReplanteo) -> bool {
        self.con(|e| formulario.al_estado(e).guardar(e))
    }

    /// «Guardar y otro»: el nombre siguiente y lo medido en blanco.
    pub fn formulario_para_otro(&self, formulario: FormularioReplanteo) -> FormularioReplanteo {
        self.con(|e| {
            let mut f = formulario.al_estado(e);
            f.limpiar_para_otro(e);
            FormularioReplanteo::de(f, e)
        })
    }

    pub fn borrar_tomado(&self, nombre: String) {
        self.con(|e| e.borrar_tomado(&nombre));
    }

    pub fn empezar_linea(&self) {
        self.con(|e| e.empezar_linea());
    }

    pub fn deshacer_en_linea(&self) {
        self.con(|e| e.deshacer_en_linea());
    }

    pub fn terminar_linea(&self, cerrar: bool) {
        self.con(|e| e.terminar_linea(cerrar));
    }

    pub fn borrar_linea(&self, id: String) {
        self.con(|e| e.borrar_linea(&id));
    }

    /// Une los tomados de un codigo (`unir` falso: lo deshace).
    pub fn poner_por_codigo(&self, codigo: String, unir: bool, cerrada: bool) {
        self.con(|e| e.poner_por_codigo(&codigo, unir, cerrada));
    }

    pub fn codigos(&self) -> Vec<String> {
        self.con(|e| e.codigos())
    }

    pub fn elegir_linea(&self, id: Option<String>) {
        self.con(|e| e.elegir_linea(id));
    }

    // ------------------------------------------------------------ el perfil

    pub fn ver_perfil_de_linea(&self, id: String) {
        self.con(|e| e.ver_perfil(Fuente::DeLinea(id)));
    }

    /// `false` si lo unido no tiene dos puntos.
    pub fn ver_perfil_de_la_union(&self) -> bool {
        self.con(|e| e.ver_perfil_de_la_union())
    }

    pub fn empezar_a_elegir(&self) {
        self.con(|e| e.empezar_a_elegir());
    }

    pub fn deshacer_elegido(&self) {
        self.con(|e| e.deshacer_elegido());
    }

    pub fn cancelar_elegir(&self) {
        self.con(|e| e.cancelar_elegir());
    }

    /// `false` si no hay dos elegidos.
    pub fn perfil_de_los_elegidos(&self) -> bool {
        self.con(|e| e.perfil_de_los_elegidos())
    }

    pub fn cerrar_perfil(&self) {
        self.con(|e| e.cerrar_perfil());
    }

    pub fn invertir_perfil(&self) {
        self.con(|e| e.invertir_perfil());
    }

    /// La exageracion vertical (`0`: automatica).
    pub fn poner_exageracion(&self, v: f64) {
        self.con(|e| e.cambiar_perfil(|g| perfil::Guardado { exageracion: v.max(0.0), ..g }));
    }

    /// Los umbrales de la pendiente (en %): `false` si no se leen.
    pub fn poner_umbrales(&self, suave: String, fuerte: String) -> bool {
        self.con(|e| match perfil::umbrales(&suave, &fuerte) {
            Some((s, f)) => {
                e.cambiar_perfil(|g| perfil::Guardado { suave: s, fuerte: f, ..g });
                true
            }
            None => false,
        })
    }

    /// El perfil abierto, si lo hay.
    pub fn perfil(&self, textos: Arc<CatalogoDeTextos>) -> Option<PerfilReplanteo> {
        self.con(|e| {
            let f = e.perfil.clone()?;
            let p = e.perfil_de(Some(&f))?;
            Some(perfil_mac(e, &f, &p, &textos))
        })
    }

    /// El perfil de la linea `id` (su ficha, sin abrirlo).
    pub fn perfil_de_linea(&self, id: String, textos: Arc<CatalogoDeTextos>) -> Option<PerfilReplanteo> {
        self.con(|e| {
            let f = Fuente::DeLinea(id);
            let p = e.perfil_de(Some(&f))?;
            Some(perfil_mac(e, &f, &p, &textos))
        })
    }

    // ----------------------------------------------------------- exportar

    /// El avance en CSV (cada punto con su estado y cuando se marco).
    pub fn exportar_csv(&self, desfase_ms: i64, textos: Arc<CatalogoDeTextos>) -> String {
        let c = textos.catalogo();
        self.con(|e| {
            avance::exportar_csv(e.puntos(), &e.avance, desfase_ms, &c.t("replanteo-estado-hecho"), &c.t("replanteo-estado-falta"))
        })
    }

    /// Los puntos en PNEZD, para Civil 3D.
    pub fn exportar_pnezd(&self) -> String {
        self.con(|e| avance::exportar_pnezd(e.puntos()))
    }

    /// Todo en DXF R12 (puntos, lineas y perfiles).
    pub fn exportar_dxf(&self) -> String {
        self.con(|e| avance::exportar_dxf(e.puntos(), &e.lineas(), 0.25, &e.perfiles_para_dxf()))
    }

    /// El perfil abierto en CSV.
    pub fn perfil_csv(&self, textos: Arc<CatalogoDeTextos>) -> Option<String> {
        let c = textos.catalogo();
        self.con(|e| {
            let p = e.perfil_actual()?;
            Some(perfil::csv(&p, e.decimales(), &c.t("perfil-sin-z"), &c.t("perfil-vertical-tramo")))
        })
    }

    // ---------------------------------------------------- guardar y mirar

    /// **Lo cambiado, al disco** (juntado con lo que haya llegado). `None`
    /// si fue bien o no habia nada; si no, el motivo.
    pub fn guardar(&self) -> Option<String> {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        if !d.e.por_guardar {
            return None;
        }
        d.e.por_guardar = false;
        match avance::guardar(&d.fichero, &d.e.avance) {
            Ok(junto) => {
                d.e.al_llegar(&junto);
                d.visto = modificado(&d.fichero);
                None
            }
            Err(x) => {
                d.e.por_guardar = true;
                Some(x.to_string())
            }
        }
    }

    /// **Lo que llego de otro aparato**: si el fichero del avance cambio, se
    /// junta. `true` si cambio algo.
    pub fn mirar(&self) -> bool {
        let mut d = self.dentro.lock().unwrap_or_else(|e| e.into_inner());
        let ahora = modificado(&d.fichero);
        if ahora == d.visto {
            return false;
        }
        d.visto = ahora;
        let leido = avance::leer(&d.fichero);
        d.e.al_llegar(&leido)
    }

    pub fn viaja(&self) -> bool {
        self.viaja
    }
}

/// **Si `ruta` se abre en el replanteo**: un fichero de puntos por lo que
/// lleva dentro (`nombre`: el del mensaje). Una tabla normal no.
#[uniffi::export]
pub fn es_de_puntos(ruta: String, nombre: Option<String>) -> bool {
    pindesk_replanteo::puntos::es_de_puntos(Path::new(&ruta), nombre.as_deref())
}

#[uniffi::export]
impl Nucleo {
    /// **Abre el archivo de puntos `ruta`** con su avance.
    pub fn abrir_replanteo(&self, ruta: String) -> Result<Arc<ReplanteoMac>, ErrorNucleo> {
        let ruta = PathBuf::from(ruta);
        let bytes = std::fs::read(&ruta).map_err(|e| ErrorNucleo::Disco { detalle: e.to_string() })?;
        let texto = pindesk_replanteo::texto::texto_de(&bytes);
        let (fichero, viaja) = match an::base_del_documento(&self.raiz, &ruta) {
            Some(b) => (b.fichero(avance::TERMINACION), true),
            None => (avance::archivo_suelto(&self.raiz.join("cache"), &ruta.to_string_lossy()), false),
        };
        let yo = self.identidad().map(|i| i.yo.codigo()).unwrap_or_default();
        let guardado = avance::leer(&fichero);
        let e = Estado::nuevo(texto, guardado, &yo, crate::ahora_ms);
        Ok(Arc::new(ReplanteoMac {
            dentro: Mutex::new(Dentro { e, visto: modificado(&fichero), fichero }),
            viaja,
        }))
    }

    /// **Un levantamiento nuevo en `chat`** (el «+» del chat,
    /// «Levantamiento»): el `.csv` con solo su cabecera, como mensaje.
    pub fn crear_levantamiento(&self, chat: String, desfase_ms: i64) -> Result<MensajeChat, ErrorNucleo> {
        let nombre = pindesk_replanteo::nuevo::nombre(crate::ahora_ms() + desfase_ms);
        let texto = pindesk_replanteo::nuevo::texto();
        let tmp = std::env::temp_dir().join(nombre.replace(' ', "_"));
        std::fs::write(&tmp, texto.as_bytes()).map_err(|e| ErrorNucleo::Disco { detalle: e.to_string() })?;
        let m = self.adjuntar(chat, tmp.display().to_string(), Some(nombre));
        let _ = std::fs::remove_file(&tmp);
        m
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_archivo_de_puntos_se_abre_se_marca_y_se_guarda_suelto() {
        let dir = std::env::temp_dir().join(format!("pixpin-replanteo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("puntos.csv");
        std::fs::write(&ruta, "1,1000.000,500.000,100.0,EST\n2,1010.000,500.000,101.0,P\n3,1010.000,510.000,,P\n")
            .unwrap();
        assert!(es_de_puntos(ruta.display().to_string(), None));
        let e = Estado::nuevo(
            std::fs::read_to_string(&ruta).unwrap(),
            Default::default(),
            "yo",
            || 1_000,
        );
        let fichero = dir.join("avance.replanteo.json");
        let r = ReplanteoMac {
            dentro: Mutex::new(Dentro { e, fichero: fichero.clone(), visto: None }),
            viaja: false,
        };
        let v = r.vista("todos".into(), String::new());
        assert_eq!(v.puntos.len(), 3);
        assert_eq!(v.hechos, 0);
        r.alternar("2".into());
        assert_eq!(r.vista("hechos".into(), String::new()).lista, vec!["2".to_string()]);
        assert!(r.guardar().is_none());
        assert!(fichero.exists());
        // Caso negativo: un nombre que ya es de otro punto no se guarda.
        assert!(!r.guardar_tomado("1".into(), "1".into(), "2".into(), None, String::new(), None, None));
        assert!(r.guardar_tomado("L1".into(), "1005".into(), "505".into(), None, "BORDE".into(), None, None));
        assert_eq!(r.vista("tomados".into(), String::new()).tomados, 1);
        r.poner_estacion(Some("1".into()));
        // Desde la estacion: 10 m al norte (azimut 0, sin punto atras).
        let mut f = r.abrir_formulario(None).unwrap();
        assert!(f.hay_estacion && f.polar);
        f.angulo = "0".into();
        f.distancia = "10".into();
        assert!(r.calculado(f.clone()).contains("1010"));
        assert!(r.guardar_formulario(f.clone()));
        let siguiente = r.formulario_para_otro(f.clone());
        assert!(siguiente.distancia.is_empty() && siguiente.nombre != f.nombre);
        let f = r.ficha("3".into()).unwrap();
        assert!(f.desde.is_some());
        assert!(r.ficha("no-esta".into()).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
