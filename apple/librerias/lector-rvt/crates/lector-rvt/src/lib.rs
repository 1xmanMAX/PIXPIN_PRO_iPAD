//! lector-rvt — lee archivos de Autodesk Revit (`.rvt`, `.rfa`, `.rte`,
//! `.rft`) sin Revit, en Rust puro y sin `unsafe`.
//!
//! Revit no publica su formato. Lo que aqui se lee:
//!
//! - **Nivel 1 (solido):** version y build, informacion del proyecto
//!   (`ProjectInformation`), trabajo compartido, la miniatura PNG y la
//!   familia y su categoria (`PartAtom`). Se lee al abrir y es barato: solo
//!   flujos chicos.
//! - **Nivel 2:** el listado de particiones (sin descomprimir), su indice
//!   (descomprimiendo de a un miembro), la tabla de elementos
//!   (`Global/ElemTable`), el esquema de clases (`Formats/Latest`, con sus
//!   campos), los subproyectos, y el **grafo de objetos** de las particiones
//!   ([`grafo`]): cualquier registro leido con el esquema. Sobre el:
//!   [`Revit::modelo`] (elementos con categoria, tipo, familia, nivel, fases,
//!   anfitrion, caja, colocacion, parametros y materiales; familias, niveles,
//!   fases, definiciones de parametros, materiales, vistas y hojas).
//! - **Nivel 3:** [`Revit::geometria`] (el B-rep teselado, los ejemplares de
//!   familia sin duplicar, el bufer [`geometria::buffer`]) y [`Revit::a_ifc`]
//!   (IFC4). Ver `docs/formato-rvt.md`.
//!
//! Todo lo de nivel 2 se hace solo cuando se pide. La entrada se trata como
//! hostil: topes de tamano en cada paso y ningun panico (ver las pruebas de
//! mutaciones).
//!
//! ```no_run
//! let rvt = lector_rvt::Revit::abrir_archivo("obra.rvt".as_ref())?;
//! println!("Revit {} ({:?})", rvt.info().version, rvt.info().build);
//! if let Some(png) = rvt.miniatura()? {
//!     std::fs::write("miniatura.png", png.png)?;
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#![forbid(unsafe_code)]

pub mod anotaciones;
pub mod atom;
pub mod cfb;
pub mod dibujos;
mod dispersion;
pub mod elementos;
pub mod error;
pub mod escena;
pub mod esquema;
pub mod geometria;
pub mod grafo;
pub mod ifc;
pub mod inflar;
pub mod info;
pub mod materiales;
pub mod modelo;
pub mod niveles;
pub mod parametros;
pub mod particiones;
#[cfg(any(test, feature = "sintetico"))]
#[doc(hidden)]
pub mod sintetico;
pub mod tablas;
pub mod vista_previa;
pub mod vistas;
pub mod xml;
pub mod zip;

pub use atom::Atom;
pub use elementos::{Elemento, TablaElementos};
pub use error::{Error, Resultado};
pub use escena::{ElementoEscena, Escena, NivelEscena, Pieza};
pub use esquema::{Clase, Esquema};
pub use info::InfoArchivo;
pub use modelo::Modelo;
pub use niveles::Nivel;
pub use particiones::{IndiceParticion, Particion};

use cfb::{Cfb, LimitesCfb, Origen, OrigenArchivo, OrigenMemoria, Tipo};
use std::sync::{Arc, Mutex, OnceLock};

/// Version de la libreria.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Las versiones de Revit cuyo modelo y geometria se leen (las del corpus de
/// `verificacion/`). El nivel 1 (version, miniatura, familia) vale tambien
/// fuera de ellas; el grafo de un Revit anterior a 2016 no se entiende.
pub const VERSIONES_SOPORTADAS: std::ops::RangeInclusive<u32> = 2016..=2027;

/// Si el modelo de un archivo de esa version se sabe leer (ver
/// [`VERSIONES_SOPORTADAS`]). 0 (version desconocida) no.
pub fn version_soportada(version: u32) -> bool {
    VERSIONES_SOPORTADAS.contains(&version)
}

/// Topes para entradas hostiles. Los valores por defecto sobran para
/// cualquier archivo real (el proyecto de muestra de 34 MB descomprime sus
/// particiones a ~150 MB).
#[derive(Debug, Clone, Copy)]
pub struct Limites {
    /// Tamano maximo del archivo.
    pub max_archivo: u64,
    /// Tope de los flujos chicos que se leen al abrir (`BasicFileInfo`, `PartAtom`…).
    pub max_metadatos: u64,
    /// Tope de un flujo guardado (comprimido).
    pub max_flujo: u64,
    /// Tope descomprimido de un miembro gzip.
    pub max_miembro: usize,
    /// Tope descomprimido de un flujo entero.
    pub max_inflado: usize,
    /// Entradas del directorio CFB.
    pub max_entradas: usize,
    /// Registros de `Global/ElemTable` (y de cada particion).
    pub max_elementos: usize,
    /// Particiones que se leen a la vez con la feature `paralelo` (cada una
    /// ocupa su tamano descomprimido en memoria). 1 = de a una.
    pub hilos: usize,
    /// **Leer cada particion en corriente** (para un telefono): se
    /// descomprime y se lee de a poco, sin tener nunca entero ni el flujo
    /// guardado ni el descomprimido. Pide una fraccion de la memoria (la
    /// obra de muestra de 95 MB: de 400 MB a menos de 200) y da lo mismo;
    /// dentro de una particion lee con un solo hilo.
    pub en_corriente: bool,
}

impl Default for Limites {
    fn default() -> Self {
        Self {
            max_archivo: 8 * 1024 * 1024 * 1024,
            max_metadatos: 16 * 1024 * 1024,
            max_flujo: 1024 * 1024 * 1024,
            max_miembro: 256 * 1024 * 1024,
            max_inflado: 1536 * 1024 * 1024,
            max_entradas: 200_000,
            max_elementos: 20_000_000,
            hilos: 2,
            en_corriente: false,
        }
    }
}

/// Que clase de documento es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum TipoDocumento {
    /// Un proyecto (`.rvt`, `.rte`): tiene `ProjectInformation` o no tiene `PartAtom`.
    Proyecto,
    /// Una familia (`.rfa`, `.rft`): tiene `PartAtom`.
    Familia,
}

/// Un flujo del contenedor.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Flujo {
    pub ruta: String,
    pub tam: u64,
}

/// La miniatura: el PNG tal cual y sus medidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miniatura {
    pub png: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    /// `false` si el PNG venia cortado (no llega a `IEND`).
    pub completo: bool,
}

/// Un flujo descomprimido: todos sus miembros seguidos.
#[derive(Debug, Clone, Default)]
pub struct Inflado {
    pub datos: Vec<u8>,
    /// Donde termina cada miembro dentro de `datos`.
    pub fines: Vec<usize>,
}

/// Lo de nivel 1, todo junto (lo que se lee al abrir).
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Resumen {
    pub libreria: &'static str,
    pub tipo: TipoDocumento,
    pub info: InfoArchivo,
    /// `ProjectInformation` (proyectos).
    pub proyecto: Option<Atom>,
    /// `PartAtom` (familias).
    pub familia: Option<Atom>,
    /// La miniatura: medidas y bytes, sin los bytes.
    pub miniatura: Option<vista_previa::Miniatura>,
    pub particiones: Vec<Particion>,
    pub flujos: Vec<Flujo>,
}

/// Un archivo de Revit abierto. Se puede usar desde varios hilos: las
/// lecturas del contenedor pasan por un cerrojo.
pub struct Revit {
    cfb: Mutex<Cfb<Box<dyn Origen>>>,
    limites: Limites,
    info: InfoArchivo,
    proyecto: Option<Atom>,
    familia: Option<Atom>,
    flujos: Vec<Flujo>,
    esquema: OnceLock<Result<Arc<Esquema>, Error>>,
}

impl std::fmt::Debug for Revit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Revit")
            .field("version", &self.info.version)
            .field("flujos", &self.flujos.len())
            .finish()
    }
}

fn numero_de_particion(ruta: &str) -> Option<u32> {
    ruta.strip_prefix("Partitions/")?.parse().ok()
}

impl Revit {
    /// Abre un archivo del disco. Solo lee lo que hace falta (no lo carga entero).
    pub fn abrir_archivo(ruta: &std::path::Path) -> Resultado<Self> {
        Self::abrir_archivo_con(ruta, Limites::default())
    }

    pub fn abrir_archivo_con(ruta: &std::path::Path, limites: Limites) -> Resultado<Self> {
        let o = OrigenArchivo::abrir(ruta)?;
        if o.largo() > limites.max_archivo {
            return Err(Error::Limite("archivo demasiado grande"));
        }
        Self::abrir_origen(Box::new(o), limites)
    }

    /// Abre unos bytes en memoria.
    pub fn abrir_bytes(bytes: Vec<u8>) -> Resultado<Self> {
        Self::abrir_bytes_con(bytes, Limites::default())
    }

    pub fn abrir_bytes_con(bytes: Vec<u8>, limites: Limites) -> Resultado<Self> {
        if bytes.len() as u64 > limites.max_archivo {
            return Err(Error::Limite("archivo demasiado grande"));
        }
        Self::abrir_origen(Box::new(OrigenMemoria(bytes)), limites)
    }

    /// Abre desde cualquier origen.
    pub fn abrir_origen(origen: Box<dyn Origen>, limites: Limites) -> Resultado<Self> {
        let mut cfb = Cfb::abrir(
            origen,
            LimitesCfb {
                max_entradas: limites.max_entradas,
                max_flujo: limites.max_flujo,
            },
        )?;
        if cfb.buscar("BasicFileInfo").is_none() {
            return Err(Error::NoEsRevit);
        }
        let bfi = cfb.leer("BasicFileInfo", limites.max_metadatos)?;
        let info = info::leer(&bfi);
        let familia = match cfb.buscar("PartAtom") {
            Some(_) => atom::leer(&cfb.leer("PartAtom", limites.max_metadatos)?),
            None => None,
        };
        let proyecto = match cfb.buscar("ProjectInformation") {
            Some(_) => {
                let z = cfb.leer("ProjectInformation", limites.max_metadatos)?;
                // Un ZIP roto no impide abrir: solo falta esa parte.
                zip::primera_entrada(&z, limites.max_metadatos as usize)
                    .ok()
                    .and_then(|x| atom::leer(&x))
            }
            None => None,
        };
        let mut flujos: Vec<Flujo> = cfb
            .entradas()
            .iter()
            .filter(|e| e.tipo == Tipo::Flujo)
            .map(|e| Flujo {
                ruta: e.ruta.clone(),
                tam: e.tam,
            })
            .collect();
        flujos.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        Ok(Self {
            cfb: Mutex::new(cfb),
            limites,
            info,
            proyecto,
            familia,
            flujos,
            esquema: OnceLock::new(),
        })
    }

    fn cfb(&self) -> std::sync::MutexGuard<'_, Cfb<Box<dyn Origen>>> {
        // Un panico con el cerrojo tomado no deja el contenedor a medias
        // (solo se lee), asi que se sigue usando.
        self.cfb.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn info(&self) -> &InfoArchivo {
        &self.info
    }

    /// `ProjectInformation` de un proyecto.
    pub fn proyecto(&self) -> Option<&Atom> {
        self.proyecto.as_ref()
    }

    /// `PartAtom` de una familia: titulo, categoria, OmniClass, tipos.
    pub fn familia(&self) -> Option<&Atom> {
        self.familia.as_ref()
    }

    pub fn tipo(&self) -> TipoDocumento {
        if self.familia.is_some() && self.proyecto.is_none() {
            TipoDocumento::Familia
        } else {
            TipoDocumento::Proyecto
        }
    }

    pub fn limites(&self) -> Limites {
        self.limites
    }

    /// Los flujos del contenedor, ordenados por ruta.
    pub fn flujos(&self) -> &[Flujo] {
        &self.flujos
    }

    /// Lee un flujo tal como esta guardado.
    pub fn leer_flujo(&self, ruta: &str) -> Resultado<Vec<u8>> {
        self.cfb().leer(ruta, self.limites.max_flujo)
    }

    /// La miniatura PNG (`None` si el archivo no trae). Lee solo ese flujo.
    pub fn miniatura(&self) -> Resultado<Option<Miniatura>> {
        let Some(d) = self.flujo_vista_previa()? else {
            return Ok(None);
        };
        Ok(vista_previa::buscar(&d).map(|m| Miniatura {
            png: d[m.inicio..m.inicio + m.largo].to_vec(),
            ancho: m.ancho,
            alto: m.alto,
            completo: m.completo,
        }))
    }

    fn flujo_vista_previa(&self) -> Resultado<Option<Vec<u8>>> {
        let mut c = self.cfb();
        if c.buscar("RevitPreview4.0").is_none() {
            return Ok(None);
        }
        c.leer("RevitPreview4.0", self.limites.max_metadatos)
            .map(Some)
    }

    /// Las particiones, por numero, sin descomprimir nada.
    pub fn particiones(&self) -> Vec<Particion> {
        let mut v: Vec<Particion> = self
            .flujos
            .iter()
            .filter_map(|f| {
                Some(Particion {
                    numero: numero_de_particion(&f.ruta)?,
                    ruta: f.ruta.clone(),
                    guardado: f.tam,
                })
            })
            .collect();
        v.sort_by_key(|p| p.numero);
        v
    }

    /// Lee un flujo y le quita las colas de pagina si las lleva.
    fn guardado_limpio(&self, ruta: &str) -> Resultado<Vec<u8>> {
        let mut g = self.leer_flujo(ruta)?;
        if inflar::va_en_paginas(ruta) {
            inflar::quitar_colas_en(&mut g);
        }
        Ok(g)
    }

    /// Descomprime un flujo entero (`Partitions/46`, `Global/Latest`…).
    pub fn inflar_flujo(&self, ruta: &str) -> Resultado<Inflado> {
        let g = self.guardado_limpio(ruta)?;
        let (datos, fines) =
            inflar::inflar_todo(&g, self.limites.max_miembro, self.limites.max_inflado)?;
        Ok(Inflado { datos, fines })
    }

    /// **El documento del archivo de una particion**, descomprimido: como
    /// [`Revit::inflar_flujo`], pero se deja de descomprimir donde empiezan
    /// los documentos de las familias cargadas, que van detras y que ni el
    /// modelo ni la geometria leen (en una obra suelen ser la mitad de la
    /// particion: decenas de megas que no hace falta tener en memoria).
    /// `grafo::cadena::recorrer` da sobre esto los mismos registros del
    /// documento 0 que sobre el flujo entero.
    pub fn inflar_documento(
        &self,
        ruta: &str,
        reglas: &grafo::cadena::Reglas,
    ) -> Resultado<Inflado> {
        let g = self.guardado_limpio(ruta)?;
        let mut frontera = grafo::cadena::Frontera::default();
        let (datos, fines) = inflar::inflar_hasta(
            &g,
            self.limites.max_miembro,
            self.limites.max_inflado,
            |d| frontera.avanzar(d, reglas),
        )?;
        Ok(Inflado { datos, fines })
    }

    /// El documento de una particion leido en corriente (ver
    /// [`grafo::documento::leer_en_corriente`]): el flujo guardado se lee
    /// del contenedor de a trozos.
    pub(crate) fn documento_en_corriente(
        &self,
        ruta: &str,
        reglas: &grafo::cadena::Reglas,
        e: &Esquema,
        que: grafo::documento::Que,
        cada: impl FnMut(grafo::documento::Trozo),
    ) -> Resultado<()> {
        let mut trozos = self.cfb().abrir_trozos(ruta, self.limites.max_flujo)?;
        let mut colas = inflar::ColasEnCorriente::nuevo(trozos.tam(), inflar::va_en_paginas(ruta));
        let mut crudo: Vec<u8> = Vec::new();
        grafo::documento::leer_en_corriente(
            |out| {
                crudo.clear();
                let n = self.cfb().leer_trozo(&mut trozos, 256 * 1024, &mut crudo)?;
                colas.limpiar(&crudo, out);
                Ok(n)
            },
            self.limites.max_miembro,
            self.limites.max_inflado,
            reglas,
            e,
            que,
            self.limites.max_elementos,
            cada,
        )
    }

    /// Recorre los miembros de un flujo de a uno, sin juntarlos: memoria de
    /// un miembro como mucho. `cada` devuelve `false` para parar.
    pub fn recorrer_miembros<F: FnMut(&[u8]) -> bool>(
        &self,
        ruta: &str,
        mut cada: F,
    ) -> Resultado<usize> {
        let g = self.guardado_limpio(ruta)?;
        let mut n = 0;
        inflar::miembros(
            &g,
            self.limites.max_miembro,
            self.limites.max_inflado,
            |m| {
                n += 1;
                cada(&m.datos)
            },
        )?;
        Ok(n)
    }

    /// El indice de las particiones: cuantos miembros y cuanto descomprimen.
    /// Descomprime cada una de a un miembro y no guarda nada.
    pub fn indexar_particiones(&self) -> Resultado<Vec<IndiceParticion>> {
        let mut out = Vec::new();
        for p in self.particiones() {
            let g = self.guardado_limpio(&p.ruta)?;
            let mut trozos = Vec::new();
            let mut inflado = 0u64;
            inflar::miembros(
                &g,
                self.limites.max_miembro,
                self.limites.max_inflado,
                |m| {
                    inflado += m.datos.len() as u64;
                    trozos.push((m.inicio, m.datos.len()));
                    true
                },
            )?;
            out.push(IndiceParticion {
                ruta: p.ruta,
                numero: p.numero,
                guardado: p.guardado,
                miembros: trozos.len(),
                inflado,
                trozos,
            });
        }
        Ok(out)
    }

    /// `Global/ElemTable`: cada ElementId y su dueno.
    pub fn elementos(&self) -> Resultado<TablaElementos> {
        let d = self.inflar_flujo("Global/ElemTable")?;
        elementos::leer(&d.datos, self.info.version, self.limites.max_elementos)
    }

    /// `Formats/Latest`: las clases del esquema con su etiqueta y sus campos.
    pub fn esquema(&self) -> Resultado<Esquema> {
        Ok((*self.esquema_compartido()?).clone())
    }

    /// El esquema, leido una vez y compartido.
    pub fn esquema_compartido(&self) -> Resultado<Arc<Esquema>> {
        self.esquema
            .get_or_init(|| {
                let d = self.inflar_flujo("Formats/Latest")?;
                Ok(Arc::new(esquema::leer(&d.datos)))
            })
            .clone()
    }

    /// El modelo entero: elementos con su categoria, tipo, familia, nivel,
    /// fases, anfitrion, caja, colocacion y parametros; familias, niveles,
    /// fases, definiciones de parametros, materiales, vistas y hojas. Lee
    /// todas las particiones (de a una, o varias a la vez con la feature
    /// `paralelo`).
    pub fn modelo(&self) -> Resultado<Modelo> {
        modelo::construir(self)
    }

    /// La geometria del documento teselada: la malla de cada elemento y los
    /// ejemplares de familia como referencias a la malla de su tipo.
    pub fn geometria(&self, detalle: geometria::Detalle) -> Resultado<geometria::GeometriaModelo> {
        geometria::modelo::construir(self, detalle)
    }

    /// El modelo y la geometria **en una sola pasada** por cada particion
    /// (lo mismo que [`Revit::modelo`] y [`Revit::geometria`] por separado,
    /// en menos tiempo). Con `Limites::en_corriente` es ademas lo que menos
    /// memoria pide: la particion no esta nunca entera.
    pub fn modelo_y_geometria(
        &self,
        detalle: geometria::Detalle,
    ) -> Resultado<(Modelo, geometria::GeometriaModelo)> {
        modelo::construir_con_geometria(self, detalle)
    }

    /// Los registros de un elemento (cabecera, cuerpo y grafico) leidos con
    /// el esquema: cada objeto con su clase, sus campos por nombre y sus
    /// referencias. Recorre todas las particiones.
    pub fn registros_de(&self, id: u32) -> Resultado<Vec<grafo::RegistroNombrado>> {
        grafo::registros_de(self, id)
    }

    /// El IFC4 (texto STEP) del documento: estructura espacial, elementos
    /// con geometria y propiedades, materiales.
    pub fn a_ifc(&self, detalle: geometria::Detalle) -> Resultado<(String, ifc::Resumen)> {
        let (m, g) = modelo::construir_con_geometria(self, detalle)?;
        let titulo = self
            .proyecto()
            .and_then(|p| p.titulo.clone())
            .or_else(|| self.familia().and_then(|f| f.titulo.clone()))
            .unwrap_or_else(|| "Proyecto".to_string());
        let o = ifc::Opciones {
            proyecto: titulo.clone(),
            archivo: format!("{titulo}.ifc"),
            propiedades: true,
            semilla: self.info().guid.clone().unwrap_or_default(),
            familia: (self.tipo() == TipoDocumento::Familia).then(|| {
                self.familia()
                    .and_then(|f| f.categoria_revit.clone())
                    .unwrap_or_default()
            }),
        };
        Ok(ifc::exportar(&m, &g, &o))
    }

    /// Los nombres que guarda `Global/PartitionTable` (los subproyectos).
    pub fn subproyectos(&self) -> Resultado<Vec<String>> {
        let d = self.inflar_flujo("Global/PartitionTable")?;
        Ok(particiones::cadenas_utf16(&d.datos, 1))
    }

    /// Los niveles con su cota (proyectos de Revit 2023 en adelante; en otros
    /// casos, vacio). Descomprime las particiones de a una.
    pub fn niveles(&self) -> Resultado<Vec<Nivel>> {
        if self.info.version < 2023 {
            return Ok(Vec::new());
        }
        let esquema = self.esquema()?;
        let Some(plane) = esquema.por_nombre("Plane").map(|c| c.etiqueta) else {
            return Ok(Vec::new());
        };
        let declarados: std::collections::BTreeSet<u32> =
            self.elementos()?.elementos.iter().map(|e| e.id).collect();
        let mut b = niveles::Busqueda::default();
        for p in self.particiones() {
            let d = self.inflar_flujo(&p.ruta)?;
            niveles::buscar_en(&d.datos, self.info.version, plane, &declarados, &mut b);
        }
        let mut out = b.niveles();
        out.sort_by(|a, b| a.cota_pies.total_cmp(&b.cota_pies).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    /// Todo lo de nivel 1. La miniatura se busca (sin copiar el PNG).
    pub fn resumen(&self) -> Resumen {
        let miniatura = self
            .flujo_vista_previa()
            .ok()
            .flatten()
            .and_then(|d| vista_previa::buscar(&d));
        Resumen {
            libreria: VERSION,
            tipo: self.tipo(),
            info: self.info.clone(),
            proyecto: self.proyecto.clone(),
            familia: self.familia.clone(),
            miniatura,
            particiones: self.particiones(),
            flujos: self.flujos.clone(),
        }
    }
}

#[cfg(test)]
mod pruebas;
