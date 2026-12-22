//! **El replanteo en el Mac** (Windows `apps/pindesk/src/replanteo.rs`,
//! 0.24.5): un fichero de puntos del chat (PNEZD, PENZD, NEZ... de Civil 3D)
//! se abre en su ventana para ir marcando los hechos y los que faltan, poner
//! la estacion y el punto atras, ver las cuentas hasta cada punto, tomar
//! puntos en campo, mirar el perfil con la pendiente de cada tramo y
//! exportarlo (CSV, PNEZD, DXF).
//!
//! Todo lo que se cuenta y se guarda es `pindesk-replanteo`, el mismo de
//! Windows y del movil: el avance va en `anot-<uid>.replanteo.json` al lado
//! del adjunto (viaja con la sincronizacion) o, si el fichero no es del
//! chat, en la cache. Aqui solo se traduce para Swift.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pindesk_replanteo::avance::Union;
use pindesk_replanteo::estado::{Editando, Estado, Filtro, Fuente};
use pindesk_replanteo::formulario::Formulario;
use pindesk_replanteo::perfil::{Clase, Perfil};
use pindesk_replanteo::puntos::Ejes;

use crate::textos::CatalogoDeTextos;
use pindesk_replanteo::puntos::Punto;
use pindesk_replanteo::{avance, cuentas, perfil};

use crate::{ErrorNucleo, Nucleo};

/// Por que no se puede guardar un punto: el campo que hay que corregir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FaltaDelPunto {
    Nombre,
    NombreUsado,
    Este,
    Norte,
    Cota,
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// **Si `ruta` es un fichero de puntos** (por lo que lleva dentro, como en
/// Windows y el movil: una tabla normal no lo es). `nombre`: el del mensaje.
#[uniffi::export]
pub fn es_fichero_de_puntos(ruta: String, nombre: Option<String>) -> bool {
    pindesk_replanteo::puntos::es_de_puntos(Path::new(&ruta), nombre.as_deref())
}

/// Un punto de la lista: del diseño (el fichero) o tomado en campo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PuntoDeReplanteo {
    pub nombre: String,
    pub norte: f64,
    pub este: f64,
    pub cota: Option<f64>,
    pub descripcion: String,
    /// Las cifras como venian en el fichero (lo que se ensena y se copia).
    pub texto_norte: String,
    pub texto_este: String,
    pub texto_cota: Option<String>,
    /// Tomado en campo (y no del fichero).
    pub tomado: bool,
    /// Marcado como hecho (los tomados cuentan como hechos).
    pub hecho: bool,
    /// Si es un tomado: su id (para cambiarlo), su codigo y de que punto
    /// del diseño es el replanteo.
    pub id: Option<String>,
    pub codigo: String,
    pub de: Option<String>,
    /// Si se ve normal (esta en el filtro por categoria); si no, atenuado
    /// y sin tocar (Windows 79a54c7d).
    pub se_ve: bool,
    /// Su color de la leyenda (`0xRRGGBB`, de dia): el fijo de su codigo
    /// o el de la paleta.
    pub color: u32,
    /// Con que se pinta (las reglas de los codigos, como Android).
    pub simbolo: SimboloDePunto,
    /// La letra de su caja (agua, desague, luz).
    pub letra: Option<String>,
}

/// **El simbolo de un punto en el plano** (`reglas::Simbolo`; Android
/// `ReglasDeCodigos.Simbolo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SimboloDePunto {
    Triangulo,
    Rombo,
    CirculoCruz,
    Cuadrado,
    Circulo,
    /// Terreno: un punto pequeño.
    Punto,
    /// Un vertice de una linea (fachada, muro, lote, eje, borde).
    Vertice,
    Arbol,
    Poste,
    /// Un cuadradito con su letra.
    Caja,
    Grifo,
    Senal,
    Bm,
    Puerta,
    Cochera,
    /// Un codigo que no se conoce: un aspa roja.
    Desconocido,
}

impl From<pindesk_replanteo::reglas::Simbolo> for SimboloDePunto {
    fn from(s: pindesk_replanteo::reglas::Simbolo) -> Self {
        use pindesk_replanteo::reglas::Simbolo as S;
        match s {
            S::Triangulo => Self::Triangulo,
            S::Rombo => Self::Rombo,
            S::CirculoCruz => Self::CirculoCruz,
            S::Cuadrado => Self::Cuadrado,
            S::Circulo => Self::Circulo,
            S::Punto => Self::Punto,
            S::Vertice => Self::Vertice,
            S::Arbol => Self::Arbol,
            S::Poste => Self::Poste,
            S::Caja => Self::Caja,
            S::Grifo => Self::Grifo,
            S::Senal => Self::Senal,
            S::Bm => Self::Bm,
            S::Puerta => Self::Puerta,
            S::Cochera => Self::Cochera,
            S::Desconocido => Self::Desconocido,
        }
    }
}

/// Una caja en la pantalla (o un tramo, de `x0, y0` a `x1, y1`).
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CajaDelPlano {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// La etiqueta de un punto: donde esta el punto y lo que ocupa.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct EtiquetaPorPoner {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    /// Van primero las de mas (el elegido).
    pub prioridad: i32,
}

/// La esquina de arriba a la izquierda de una etiqueta puesta.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct EtiquetaPuesta {
    pub x: f32,
    pub y: f32,
}

/// **Coloca las etiquetas de los puntos sin que se pisen** (Android
/// `EtiquetasDelPlano`): la que no cabe no sale. `obstaculos`: donde no puede
/// ir ninguna; `lineas`: lo que se prefiere no cruzar.
#[uniffi::export]
pub fn colocar_etiquetas_de_puntos(
    etiquetas: Vec<EtiquetaPorPoner>,
    radio: f32,
    hueco: f32,
    obstaculos: Vec<CajaDelPlano>,
    lineas: Vec<CajaDelPlano>,
) -> Vec<Option<EtiquetaPuesta>> {
    use pindesk_replanteo::etiquetas::{colocar, Candidata};
    let cs: Vec<Candidata> = etiquetas
        .iter()
        .map(|e| Candidata {
            x: e.x,
            y: e.y,
            ancho: e.ancho,
            alto: e.alto,
            prioridad: e.prioridad,
        })
        .collect();
    let caja = |c: &CajaDelPlano| [c.x0, c.y0, c.x1, c.y1];
    let obstaculos: Vec<[f32; 4]> = obstaculos.iter().map(caja).collect();
    let lineas: Vec<[f32; 4]> = lineas.iter().map(caja).collect();
    colocar(&cs, radio, hueco, &obstaculos, &lineas)
        .into_iter()
        .map(|p| {
            p.map(|p| EtiquetaPuesta {
                x: p.izquierda,
                y: p.arriba,
            })
        })
        .collect()
}

/// Una entrada de la leyenda: un codigo (`BC`, `VE`…, vacio «Sin codigo»),
/// cuantos puntos, su color y si se ve con el filtro puesto.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EntradaDeLeyenda {
    pub clave: String,
    pub cuantos: u32,
    pub color: u32,
    pub se_ve: bool,
    pub simbolo: SimboloDePunto,
    pub letra: Option<String>,
}

/// La paleta de la leyenda (`replanteo/pintar.rs` de Windows), de dia.
const PALETA: [u32; 8] = [
    0x1565C0, 0xC62828, 0x6A1B9A, 0x00897B, 0xEF6C00, 0x5D4037, 0xAD1457, 0x283593,
];

/// **Las cuentas desde la estacion** hasta un punto: azimut (y el angulo
/// con el punto atras si lo hay), distancia horizontal, desnivel e
/// inclinada; los angulos ya en grados sexagesimales.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CuentasDeReplanteo {
    pub azimut: f64,
    pub azimut_dms: String,
    pub rumbo: String,
    pub angulo_dms: Option<String>,
    pub distancia: f64,
    pub desnivel: Option<f64>,
    pub inclinada: Option<f64>,
}

/// Un tramo del perfil, de `desde` a `hasta`: la progresiva de cada punta,
/// la distancia horizontal, el desnivel y la pendiente en % (`None` sin
/// cota o vertical).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TramoDePerfil {
    pub desde: String,
    pub hasta: String,
    pub progresiva_desde: f64,
    pub progresiva_hasta: f64,
    pub cota_desde: Option<f64>,
    pub cota_hasta: Option<f64>,
    pub horizontal: f64,
    pub desnivel: Option<f64>,
    pub pendiente: Option<f64>,
}

/// Una linea del levantamiento (a mano o por codigo).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineaDeReplanteo {
    pub id: String,
    pub codigo: Option<String>,
    pub puntos: Vec<String>,
    pub cerrada: bool,
    pub largo: f64,
}

/// Lo que cabe en una ventana: un fichero de puntos abierto.
#[derive(uniffi::Object)]
pub struct ReplanteoMac {
    estado: Mutex<Estado>,
    /// Donde se guarda el avance.
    fichero: PathBuf,
    /// Si el avance viaja (es un adjunto del chat).
    viaja: bool,
    nombre: String,
}

impl ReplanteoMac {
    pub(crate) fn con<T>(&self, f: impl FnOnce(&mut Estado) -> T) -> T {
        let mut e = self.estado.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut e)
    }

    fn punto(e: &Estado, p: &Punto) -> PuntoDeReplanteo {
        let t = if p.tomado { e.tomado(&p.nombre) } else { None };
        let estilo = e.leyenda.estilo(p);
        PuntoDeReplanteo {
            nombre: p.nombre.clone(),
            norte: p.norte,
            este: p.este,
            cota: p.cota,
            descripcion: p.descripcion.clone(),
            texto_norte: p.texto_norte.clone(),
            texto_este: p.texto_este.clone(),
            texto_cota: p.texto_cota.clone(),
            tomado: p.tomado,
            hecho: p.tomado || e.avance.hecho(&p.nombre),
            id: t.map(|t| t.id.clone()),
            codigo: t.map(|t| t.codigo.clone()).unwrap_or_default(),
            de: t.and_then(|t| t.de.clone()),
            se_ve: e.se_ve(p),
            color: estilo
                .color
                .unwrap_or(PALETA[e.leyenda.color(p) % PALETA.len()]),
            simbolo: estilo.simbolo.into(),
            letra: estilo.letra().map(String::from),
        }
    }
}

#[uniffi::export]
impl ReplanteoMac {
    /// El nombre del fichero (el del mensaje).
    pub fn nombre(&self) -> String {
        self.nombre.clone()
    }

    /// Si el avance viaja con el chat (si no, se queda en este Mac).
    pub fn viaja(&self) -> bool {
        self.viaja
    }

    /// Sube con cada cambio (para repintar).
    pub fn version(&self) -> u64 {
        self.con(|e| e.version)
    }

    /// Todos: los del diseño y los tomados, en orden.
    pub fn puntos(&self) -> Vec<PuntoDeReplanteo> {
        self.con(|e| {
            let e = &*e;
            e.puntos().iter().map(|p| Self::punto(e, p)).collect()
        })
    }

    pub fn hechos(&self) -> u32 {
        self.con(|e| e.hechos() as u32)
    }

    pub fn total(&self) -> u32 {
        self.con(|e| e.total() as u32)
    }

    /// Los decimales del fichero (para ensenar las cifras igual).
    pub fn decimales(&self) -> u32 {
        self.con(|e| e.decimales() as u32)
    }

    pub fn estacion(&self) -> Option<String> {
        self.con(|e| e.estacion().map(|p| p.nombre.clone()))
    }

    pub fn atras(&self) -> Option<String> {
        self.con(|e| e.atras().map(|p| p.nombre.clone()))
    }

    pub fn poner_estacion(&self, nombre: Option<String>) {
        self.con(|e| e.poner_estacion(nombre));
    }

    pub fn poner_atras(&self, nombre: Option<String>) {
        self.con(|e| e.poner_atras(nombre, false));
    }

    /// Marca o desmarca `nombre` como hecho.
    pub fn alternar(&self, nombre: String) {
        self.con(|e| e.alternar(&nombre));
    }

    pub fn marcar(&self, nombre: String, hecho: bool) {
        self.con(|e| e.marcar(&nombre, hecho));
    }

    /// El siguiente que falta (el mas cercano al ultimo hecho), o `None`.
    pub fn siguiente(&self) -> Option<String> {
        self.con(|e| e.siguiente())
    }

    /// El nombre que se propone para el proximo punto tomado.
    pub fn nombre_siguiente(&self) -> String {
        self.con(|e| e.nombre_siguiente())
    }

    /// Los codigos usados hace poco (para elegir rapido).
    pub fn codigos_recientes(&self) -> Vec<String> {
        self.con(|e| e.codigos_recientes(8))
    }

    /// **Lo que falta para guardar un punto** (Windows 82a82ba0,
    /// `formulario::Formulario::revisar`, el `MeterPunto` de Android): el
    /// primer campo mal, en el orden nombre, este, norte y cota (en blanco
    /// vale). `None`: se puede guardar.
    pub fn revisar_punto(
        &self,
        nombre: String,
        este: String,
        norte: String,
        cota: String,
        id: Option<String>,
    ) -> Option<FaltaDelPunto> {
        use pindesk_replanteo::formulario::{Falta, Formulario};
        let f = Formulario {
            id,
            nombre,
            este,
            norte,
            cota,
            ..Default::default()
        };
        self.con(|e| f.revisar(e)).map(|x| match x {
            Falta::Nombre => FaltaDelPunto::Nombre,
            Falta::NombreUsado => FaltaDelPunto::NombreUsado,
            Falta::Este => FaltaDelPunto::Este,
            Falta::Norte => FaltaDelPunto::Norte,
            Falta::Cota => FaltaDelPunto::Cota,
        })
    }

    /// **Las categorias a un clic** (`Formulario::codigos_sugeridos`): las
    /// usadas hace poco y las de las reglas, por lo ya escrito.
    pub fn codigos_sugeridos(&self, codigo: String) -> Vec<String> {
        let f = pindesk_replanteo::formulario::Formulario {
            codigo,
            ..Default::default()
        };
        self.con(|e| f.codigos_sugeridos(e))
    }

    /// **Las cuentas desde la estacion hasta `nombre`**; `None` sin
    /// estacion o si es la propia estacion.
    pub fn cuentas(&self, nombre: String) -> Option<CuentasDeReplanteo> {
        self.con(|e| {
            let est = e.estacion()?.clone();
            let p = e.punto(&nombre)?.clone();
            if est.nombre == p.nombre {
                return None;
            }
            let atras = e.atras().cloned();
            let d = cuentas::desde_la_estacion(&est, atras.as_ref(), &p);
            Some(CuentasDeReplanteo {
                azimut: d.azimut,
                azimut_dms: cuentas::dms(d.azimut, 0),
                rumbo: cuentas::rumbo(d.azimut),
                angulo_dms: d.angulo.map(|a| cuentas::dms(a, 0)),
                distancia: d.distancia,
                desnivel: d.desnivel,
                inclinada: d.inclinada,
            })
        })
    }

    /// **Guarda un punto tomado** (nuevo sin `id`, o el cambiado). Las
    /// cifras, en texto como se escriben (coma o punto). `de`: el punto del
    /// diseño del que es el replanteo (que queda hecho). `false` si falta el
    /// nombre, las cifras no se leen o el nombre ya es de otro.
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
            e.guardar_tomado(
                &nombre,
                &norte,
                &este,
                cota.as_deref(),
                &codigo,
                de.as_deref(),
                id.as_deref(),
            )
            .is_some()
        })
    }

    pub fn borrar_tomado(&self, nombre: String) {
        self.con(|e| e.borrar_tomado(&nombre));
    }

    /// **La leyenda** (Windows 4123e1a2 y 79a54c7d): los codigos de los
    /// puntos, de mas a menos, con su color y si se ven con el filtro.
    pub fn leyenda(&self) -> Vec<EntradaDeLeyenda> {
        self.con(|e| {
            let filtro = e.filtro_activo();
            let todas = e.categorias();
            e.leyenda
                .entradas
                .iter()
                .map(|x| EntradaDeLeyenda {
                    clave: x.clave.clone(),
                    cuantos: x.cuantos as u32,
                    color: x.estilo.color.unwrap_or(PALETA[x.color % PALETA.len()]),
                    simbolo: x.estilo.simbolo.into(),
                    letra: x.estilo.letra().map(String::from),
                    se_ve: !filtro
                        || e.puntos().iter().any(|p| {
                            pindesk_replanteo::filtro::categoria(p) == x.clave && e.se_ve(p)
                        }),
                })
                .filter(|_| !todas.is_empty())
                .collect::<Vec<_>>()
        })
    }

    /// La casilla de una categoria: se ve o deja de verse.
    pub fn alternar_categoria(&self, clave: String) {
        self.con(|e| e.alternar_categoria(&clave));
    }

    /// «Solo esta».
    pub fn solo_categoria(&self, clave: String) {
        self.con(|e| e.solo_categoria(&clave));
    }

    /// «Todos»: sin filtro.
    pub fn quitar_filtro(&self) {
        self.con(|e| e.quitar_filtro());
    }

    pub fn filtro_activo(&self) -> bool {
        self.con(|e| e.filtro_activo())
    }

    /// **Importa los puntos de una estacion total** (Leica GSI, Sokkia SDR,
    /// Nikon RAW, Trimble JobXML, DXF o CSV; Windows 6350065e) como tomados.
    /// Devuelve el resumen («12 puntos importados (Leica GSI-16) · …») en el
    /// idioma de `textos`.
    pub fn importar_de_estacion(
        &self,
        ruta: String,
        textos: Arc<crate::textos::CatalogoDeTextos>,
    ) -> String {
        use pindesk_replanteo::estacion_total;
        let t = textos.catalogo();
        let con = |clave: &str, args: &[(&str, String)]| {
            let mut a = fluent_bundle::FluentArgs::new();
            for (k, v) in args {
                a.set(*k, v.clone());
            }
            t.t_args(clave, &a)
        };
        let leido = std::fs::metadata(&ruta)
            .ok()
            .filter(|m| m.len() <= 64 * 1024 * 1024)
            .and_then(|_| std::fs::read(&ruta).ok())
            .filter(|b| !b.contains(&0))
            .map(|b| estacion_total::leer_bytes(&b));
        match leido {
            None => t.t("levantamiento-no-se-pudo-leer"),
            Some(l) if l.puntos.is_empty() => t.t("levantamiento-sin-puntos"),
            Some(l) => {
                let r = self.con(|e| e.anadir_tomados(&l.puntos));
                let mut v = vec![con(
                    "levantamiento-importados",
                    &[("n", r.nuevos.to_string()), ("formato", l.etiqueta())],
                )];
                for (clave, n) in [
                    ("levantamiento-reducidos", l.reducidos),
                    ("levantamiento-omitidas", l.no_entendidas()),
                    ("levantamiento-repetidos", r.repetidos),
                    ("levantamiento-renombrados", r.renombrados),
                ] {
                    if n > 0 {
                        v.push(con(clave, &[("n", n.to_string())]));
                    }
                }
                v.join(" · ")
            }
        }
    }

    /// Deshace el ultimo cambio de los tomados (⌘Z). `true` si habia algo.
    pub fn deshacer(&self) -> bool {
        self.con(|e| e.deshacer())
    }

    /// Todos los puntos en PDENZ (el orden de otras estaciones).
    pub fn exportar_pdenz(&self) -> String {
        self.con(|e| {
            pindesk_replanteo::estacion_total::exportar(
                e.puntos(),
                pindesk_replanteo::estacion_total::Orden::Pdenz,
            )
        })
    }

    /// Las lineas del levantamiento.
    pub fn lineas(&self) -> Vec<LineaDeReplanteo> {
        self.con(|e| {
            e.lineas()
                .into_iter()
                .map(|l| LineaDeReplanteo {
                    largo: l.largo(),
                    id: l.id.clone(),
                    codigo: l.codigo.clone(),
                    puntos: l.puntos.iter().map(|p| p.nombre.clone()).collect(),
                    cerrada: l.cerrada,
                })
                .collect()
        })
    }

    /// Une los puntos de `codigo` en una linea (como «Por codigo»).
    pub fn unir_por_codigo(&self, codigo: String, cerrada: bool) {
        self.con(|e| e.poner_por_codigo(&codigo, true, cerrada));
    }

    pub fn borrar_linea(&self, id: String) {
        self.con(|e| e.borrar_linea(&id));
    }

    /// **El perfil de unos puntos en orden**: un tramo por cada par.
    pub fn perfil_de_puntos(&self, nombres: Vec<String>) -> Vec<TramoDePerfil> {
        self.con(|e| tramos(e.perfil_de(Some(&Fuente::DePuntos(nombres)))))
    }

    /// El perfil de una linea (por su id).
    pub fn perfil_de_linea(&self, id: String) -> Vec<TramoDePerfil> {
        self.con(|e| tramos(e.perfil_de(Some(&Fuente::DeLinea(id)))))
    }

    /// **El avance en CSV** (con la hora local en que se marco cada uno:
    /// `desfase_ms` es lo que hay que sumar a UTC). `hecho` y `falta`: los
    /// textos de la columna del estado, en el idioma de la interfaz.
    pub fn exportar_csv(&self, desfase_ms: i64, hecho: String, falta: String) -> String {
        self.con(|e| avance::exportar_csv(e.puntos(), &e.avance, desfase_ms, &hecho, &falta))
    }

    /// Todos los puntos en PNEZD (lo que importa Civil 3D).
    pub fn exportar_pnezd(&self) -> String {
        self.con(|e| avance::exportar_pnezd(e.puntos()))
    }

    /// Un DXF R12 con los puntos, sus rotulos, las lineas y los perfiles.
    pub fn exportar_dxf(&self) -> String {
        self.con(|e| {
            let lineas = e.lineas();
            avance::exportar_dxf(e.puntos(), &lineas, 0.25, &e.perfiles_para_dxf())
        })
    }

    /// **Guarda el avance** si hubo cambios (juntando lo que otro aparato
    /// dejara en el disco). `true` si se escribio.
    pub fn guardar(&self) -> bool {
        self.con(|e| {
            if !e.por_guardar {
                return false;
            }
            match avance::guardar(&self.fichero, &e.avance) {
                Ok(junto) => {
                    e.al_llegar(&junto);
                    e.por_guardar = false;
                    true
                }
                Err(err) => {
                    eprintln!("PinDesk: no se guardo el avance del replanteo: {err}");
                    false
                }
            }
        })
    }

    /// Lee otra vez el avance del disco (lo que llego de otro aparato) y lo
    /// junta. `true` si cambio algo.
    pub fn recargar(&self) -> bool {
        let otro = avance::leer(&self.fichero);
        self.con(|e| e.al_llegar(&otro))
    }
}

fn tramos(p: Option<perfil::Perfil>) -> Vec<TramoDePerfil> {
    p.map(|p| {
        p.tramos
            .into_iter()
            .map(|t| TramoDePerfil {
                desde: t.desde.punto.nombre.clone(),
                hasta: t.hasta.punto.nombre.clone(),
                progresiva_desde: t.desde.progresiva,
                progresiva_hasta: t.hasta.progresiva,
                cota_desde: t.desde.punto.cota,
                cota_hasta: t.hasta.punto.cota,
                horizontal: t.horizontal,
                desnivel: t.desnivel,
                pendiente: t.pendiente,
            })
            .collect()
    })
    .unwrap_or_default()
}

#[uniffi::export]
impl Nucleo {
    /// **Abre el replanteo de `ruta`** (un fichero de puntos; `nombre`, el
    /// del mensaje). El avance, al lado del adjunto si es del chat (viaja);
    /// si no, en la cache de este Mac.
    pub fn abrir_replanteo(
        &self,
        ruta: String,
        nombre: String,
    ) -> Result<Arc<ReplanteoMac>, ErrorNucleo> {
        let ruta = PathBuf::from(ruta);
        let bytes = std::fs::read(&ruta)?;
        let texto = pindesk_replanteo::texto::texto_de(&bytes);
        let (fichero, viaja) =
            match pindesk_proyecto::anotado::base_del_documento(&self.raiz, &ruta) {
                Some(b) => (b.fichero(avance::TERMINACION), true),
                None => (
                    avance::archivo_suelto(&self.raiz.join("cache"), &ruta.to_string_lossy()),
                    false,
                ),
            };
        let yo = self.identidad().map(|i| i.yo.codigo()).unwrap_or_default();
        let e = Estado::nuevo(texto, avance::leer(&fichero), &yo, ahora_ms);
        Ok(Arc::new(ReplanteoMac {
            estado: Mutex::new(e),
            fichero,
            viaja,
            nombre,
        }))
    }

    /// **Un levantamiento nuevo** en el chat (la hoja «+» de Windows): un
    /// fichero de puntos vacio con su nombre de fecha y hora local
    /// (`desfase_ms`), que se abre en el replanteo para tomar puntos.
    pub fn nuevo_levantamiento(
        &self,
        chat: String,
        desfase_ms: i64,
    ) -> Result<crate::MensajeChat, ErrorNucleo> {
        let nombre = pindesk_replanteo::nuevo::nombre(ahora_ms() + desfase_ms);
        let dir = self.raiz.join("cache");
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join(nombre.replace(' ', "_"));
        std::fs::write(&tmp, pindesk_replanteo::nuevo::texto())?;
        let m = self.adjuntar(chat, tmp.to_string_lossy().into_owned(), Some(nombre));
        let _ = std::fs::remove_file(&tmp);
        m
    }
}

// ---------------------------------------------------------------- el iPad
//
// Lo que la pantalla del iPad y el iPhone pinta de una vez (`vista`, la
// ficha del elegido, las lineas con sus coordenadas), el formulario de un
// punto tomado tambien desde la estacion, el trazado de lineas y el perfil
// abierto con sus tramos clasificados (Android `ReplanteoActivity.kt`).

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

/// **El formulario de un punto tomado** (Android `MeterPunto.kt`; el dueño,
/// 29-nov-2026: «al añadir un punto, solo el nombre, el este, el norte, la
/// cota y la categoria»). Lo de la estacion total se importa de su archivo.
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
}

impl FormularioReplanteo {
    fn de(f: Formulario) -> FormularioReplanteo {
        FormularioReplanteo {
            id: f.id,
            nombre: f.nombre,
            norte: f.norte,
            este: f.este,
            cota: f.cota,
            codigo: f.codigo,
            de: f.de,
        }
    }

    fn al_nucleo(&self) -> Formulario {
        Formulario {
            id: self.id.clone(),
            nombre: self.nombre.clone(),
            norte: self.norte.clone(),
            este: self.este.clone(),
            cota: self.cota.clone(),
            codigo: self.codigo.clone(),
            de: self.de.clone(),
        }
    }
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
    let (sin_z, vertical) = (
        t.catalogo().t("perfil-sin-z"),
        t.catalogo().t("perfil-vertical-tramo"),
    );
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

#[uniffi::export]
impl ReplanteoMac {
    /// El punto atras, el de la descripcion (automatico).
    pub fn poner_atras_automatico(&self) {
        self.con(|e| e.poner_atras(None, true));
    }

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
                    d_cota: t
                        .cota
                        .zip(p.cota)
                        .map(|(a, b)| cuentas::con_signo(a - b, dec)),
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

    pub fn tocar(&self, nombre: Option<String>) {
        self.con(|e| e.tocar(nombre.as_deref()));
    }

    // `modo`, no `union`: `union` es palabra reservada en C y rompe la
    // cabecera que UniFFI genera para Swift.
    pub fn poner_union(&self, modo: String) {
        self.con(|e| e.poner_union(Union::de(Some(&modo))));
    }

    pub fn borrar_trazo(&self) {
        self.con(|e| e.borrar_trazo());
    }

    pub fn cambiar_ejes(&self) {
        self.con(|e| e.cambiar_ejes());
    }

    pub fn poner_malla(&self, paso: Option<f64>) {
        self.con(|e| {
            e.malla = paso;
            e.version += 1;
        });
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

    pub fn abrir_formulario(&self, tomado: Option<String>) -> Option<FormularioReplanteo> {
        self.con(|e| {
            match tomado {
                Some(n) => e.editando = Some(Editando::Tomado(n)),
                None => e.meter_punto(),
            }
            let f = Formulario::abrir(e);
            e.editando = None;
            f.map(FormularioReplanteo::de)
        })
    }

    pub fn guardar_formulario(&self, formulario: FormularioReplanteo) -> bool {
        self.con(|e| formulario.al_nucleo().guardar(e).is_ok())
    }

    pub fn formulario_para_otro(&self, formulario: FormularioReplanteo) -> FormularioReplanteo {
        self.con(|e| {
            let mut f = formulario.al_nucleo();
            f.limpiar_para_otro(e);
            FormularioReplanteo::de(f)
        })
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

    pub fn poner_por_codigo(&self, codigo: String, unir: bool, cerrada: bool) {
        self.con(|e| e.poner_por_codigo(&codigo, unir, cerrada));
    }

    pub fn codigos(&self) -> Vec<String> {
        self.con(|e| e.codigos())
    }

    pub fn elegir_linea(&self, id: Option<String>) {
        self.con(|e| e.elegir_linea(id));
    }

    pub fn ver_perfil_de_linea(&self, id: String) {
        self.con(|e| e.ver_perfil(Fuente::DeLinea(id)));
    }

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

    pub fn perfil_de_los_elegidos(&self) -> bool {
        self.con(|e| e.perfil_de_los_elegidos())
    }

    pub fn cerrar_perfil(&self) {
        self.con(|e| e.cerrar_perfil());
    }

    pub fn invertir_perfil(&self) {
        self.con(|e| e.invertir_perfil());
    }

    pub fn poner_exageracion(&self, v: f64) {
        self.con(|e| {
            e.cambiar_perfil(|g| perfil::Guardado {
                exageracion: v.max(0.0),
                ..g
            })
        });
    }

    pub fn poner_umbrales(&self, suave: String, fuerte: String) -> bool {
        self.con(|e| match perfil::umbrales(&suave, &fuerte) {
            Some((s, f)) => {
                e.cambiar_perfil(|g| perfil::Guardado {
                    suave: s,
                    fuerte: f,
                    ..g
                });
                true
            }
            None => false,
        })
    }

    pub fn perfil(&self, textos: Arc<CatalogoDeTextos>) -> Option<PerfilReplanteo> {
        self.con(|e| {
            let f = e.perfil.clone()?;
            let p = e.perfil_de(Some(&f))?;
            Some(perfil_mac(e, &f, &p, &textos))
        })
    }

    pub fn perfil_csv(&self, textos: Arc<CatalogoDeTextos>) -> Option<String> {
        let c = textos.catalogo();
        self.con(|e| {
            let p = e.perfil_actual()?;
            Some(perfil::csv(
                &p,
                e.decimales(),
                &c.t("perfil-sin-z"),
                &c.t("perfil-vertical-tramo"),
            ))
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nucleo(etiqueta: &str) -> (PathBuf, Arc<Nucleo>) {
        let r = std::env::temp_dir().join(format!(
            "pixpin-replanteo-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        (r, n)
    }

    const PNEZD: &str = "1,1000.000,2000.000,100.000,EST\n2,1000.000,2010.000,101.000,ATR\n3,1010.000,2000.000,99.000,P\n";

    #[test]
    fn se_marca_se_cuenta_y_el_avance_queda_al_lado_del_adjunto() {
        let (r, n) = nucleo("marca");
        let chat = n.crear_chat("Obra".into()).unwrap();
        let f = r.join("puntos.csv");
        std::fs::write(&f, PNEZD).unwrap();
        assert!(es_fichero_de_puntos(f.display().to_string(), None));
        let m = n
            .adjuntar(
                chat.id.clone(),
                f.display().to_string(),
                Some("puntos.csv".into()),
            )
            .unwrap();
        let ruta = pindesk_proyecto::almacen::carpeta(&r, &chat.id)
            .join(m.ruta.clone().expect("el adjunto tiene ruta"))
            .display()
            .to_string();
        let rp = n
            .abrir_replanteo(ruta.clone(), "puntos.csv".into())
            .unwrap();
        assert!(rp.viaja());
        // La estacion (EST) no cuenta: es de donde se mide.
        assert_eq!((rp.hechos(), rp.total()), (0, 2));
        // Recien abierto no hay ninguno hecho: se ven con su simbolo.
        assert!(rp.puntos().iter().all(|p| !p.hecho), "{:?}", rp.puntos());
        rp.poner_estacion(Some("1".into()));
        rp.poner_atras(Some("2".into()));
        let c = rp.cuentas("3".into()).unwrap();
        assert!((c.distancia - 10.0).abs() < 1e-9);
        assert_eq!(c.desnivel.map(|d| (d * 1000.0).round()), Some(-1000.0));
        assert!(c.angulo_dms.is_some());
        rp.alternar("3".into());
        assert_eq!(rp.hechos(), 1);
        assert!(rp.guardar());
        // Al abrirlo otra vez sigue hecho.
        let otra = n.abrir_replanteo(ruta, "puntos.csv".into()).unwrap();
        assert!(otra.puntos().iter().any(|p| p.nombre == "3" && p.hecho));
        // Caso negativo: una tabla normal no es de puntos.
        let tabla = r.join("gastos.csv");
        std::fs::write(&tabla, "Fecha,Importe\n2026-01-02,120\n").unwrap();
        assert!(!es_fichero_de_puntos(tabla.display().to_string(), None));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn cada_codigo_lleva_su_simbolo_y_las_etiquetas_no_se_pisan() {
        let (r, n) = nucleo("simbolos");
        let f = r.join("vereda.csv");
        std::fs::write(
            &f,
            "1,1000,2000,100,EST\n2,1010,2000,100,AR\n3,1020,2000,100,CAG\n4,1030,2000,100,TN\n5,1040,2000,100,XYZ\n",
        )
        .unwrap();
        let rp = n
            .abrir_replanteo(f.display().to_string(), "vereda.csv".into())
            .unwrap();
        let ps = rp.puntos();
        let de = |n: &str| ps.iter().find(|p| p.nombre == n).unwrap();
        assert_eq!(de("1").simbolo, SimboloDePunto::Triangulo);
        assert_eq!(de("2").simbolo, SimboloDePunto::Arbol);
        assert_eq!(de("2").color, 0x2E7D32);
        assert_eq!(de("3").simbolo, SimboloDePunto::Caja);
        assert_eq!(de("3").letra.as_deref(), Some("A"));
        assert_eq!(de("4").simbolo, SimboloDePunto::Punto);
        assert_eq!(de("5").simbolo, SimboloDePunto::Desconocido);
        assert!(rp
            .leyenda()
            .iter()
            .any(|e| e.clave == "AR" && e.simbolo == SimboloDePunto::Arbol));
        // Diez puntos en el mismo sitio: solo caben cuatro etiquetas.
        let una = EtiquetaPorPoner {
            x: 50.0,
            y: 50.0,
            ancho: 20.0,
            alto: 10.0,
            prioridad: 0,
        };
        let puestas = colocar_etiquetas_de_puntos(vec![una; 10], 0.0, 4.0, vec![], vec![]);
        assert_eq!(puestas.len(), 10);
        assert!((1..=4).contains(&puestas.iter().flatten().count()));
    }

    #[test]
    fn un_tomado_entra_y_el_perfil_da_la_pendiente() {
        let (r, n) = nucleo("tomado");
        let f = r.join("suelto.csv");
        std::fs::write(&f, PNEZD).unwrap();
        let rp = n
            .abrir_replanteo(f.display().to_string(), "suelto.csv".into())
            .unwrap();
        assert!(!rp.viaja());
        assert!(rp.guardar_tomado(
            "T1".into(),
            "1020,0".into(),
            "2000".into(),
            Some("98".into()),
            "BORDE".into(),
            Some("3".into()),
            None
        ));
        // Caso negativo: el nombre ya es de otro punto.
        assert!(!rp.guardar_tomado(
            "1".into(),
            "0".into(),
            "0".into(),
            None,
            String::new(),
            None,
            None
        ));
        let t = rp.puntos().into_iter().find(|p| p.nombre == "T1").unwrap();
        assert!(t.tomado && t.id.is_some() && t.codigo == "BORDE");
        assert!(
            rp.puntos().iter().any(|p| p.nombre == "3" && p.hecho),
            "el replanteo marca su punto"
        );
        let tr = rp.perfil_de_puntos(vec!["1".into(), "3".into()]);
        assert_eq!(tr.len(), 1);
        assert!((tr[0].pendiente.unwrap() + 10.0).abs() < 1e-6);
        assert!(rp.exportar_pnezd().contains("T1,"));
        assert!(rp.exportar_dxf().contains("PD_LEVANTAMIENTO"));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn la_vista_del_ipad_el_formulario_y_el_perfil() {
        let (r, n) = nucleo("ipad");
        let f = r.join("suelto.csv");
        std::fs::write(&f, PNEZD).unwrap();
        let rp = n
            .abrir_replanteo(f.display().to_string(), "suelto.csv".into())
            .unwrap();
        let v = rp.vista("todos".into(), String::new());
        assert_eq!(v.puntos.len(), 3);
        rp.alternar("3".into());
        assert_eq!(
            rp.vista("hechos".into(), String::new()).lista,
            vec!["3".to_string()]
        );
        // Un punto a mano: cinco campos.
        let mut fo = rp.abrir_formulario(None).unwrap();
        assert_eq!(rp.revisar_punto(fo.nombre.clone(), fo.este.clone(), fo.norte.clone(), fo.cota.clone(), None), Some(FaltaDelPunto::Este));
        fo.este = "1000".into();
        fo.norte = "1010".into();
        assert!(rp.revisar_punto(fo.nombre.clone(), fo.este.clone(), fo.norte.clone(), fo.cota.clone(), None).is_none());
        assert!(rp.guardar_formulario(fo.clone()));
        let otro = rp.formulario_para_otro(fo.clone());
        assert!(otro.este.is_empty() && otro.nombre != fo.nombre);
        // El perfil de dos puntos con cota.
        rp.empezar_a_elegir();
        rp.tocar(Some("1".into()));
        rp.tocar(Some("3".into()));
        assert!(rp.perfil_de_los_elegidos());
        let c = crate::textos::CatalogoDeTextos::nuevo("es".into(), "es".into());
        let p = rp.perfil(c).unwrap();
        assert_eq!(p.tramos.len(), 1);
        // Caso negativo: un punto que no esta no tiene ficha.
        assert!(rp.ficha("no-esta".into()).is_none());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_punto_nuevo_dice_el_primer_campo_que_falta() {
        let (r, n) = nucleo("falta");
        let f = r.join("suelto.csv");
        std::fs::write(&f, PNEZD).unwrap();
        let rp = n
            .abrir_replanteo(f.display().to_string(), "suelto.csv".into())
            .unwrap();
        let rev = |nombre: &str, e: &str, no: &str, z: &str| {
            rp.revisar_punto(nombre.into(), e.into(), no.into(), z.into(), None)
        };
        assert_eq!(rev("", "1", "2", ""), Some(FaltaDelPunto::Nombre));
        assert_eq!(rev("1", "1", "2", ""), Some(FaltaDelPunto::NombreUsado));
        assert_eq!(rev("N1", "x", "2", ""), Some(FaltaDelPunto::Este));
        assert_eq!(rev("N1", "1", "", ""), Some(FaltaDelPunto::Norte));
        assert_eq!(rev("N1", "1", "2", "z"), Some(FaltaDelPunto::Cota));
        // La cota en blanco vale, y la coma decimal tambien.
        assert_eq!(rev("N1", "1,5", "2", ""), None);
        assert!(!rp.codigos_sugeridos(String::new()).is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }
}
