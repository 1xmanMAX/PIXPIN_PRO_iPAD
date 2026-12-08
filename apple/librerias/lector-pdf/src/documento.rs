//! **El documento abierto**: los bytes (mapeados del disco, sin copiarlos), el índice de objetos, el descifrado y la
//! caché de objetos ya leídos, acotada en memoria. Todo perezoso: abrir lee el final del archivo y su índice; cada
//! objeto se lee la primera vez que alguien lo pide.
//!
//! Es `Sync`: varias páginas se pueden leer a la vez desde varios hilos (la caché va con un candado corto; leer y
//! decodificar, fuera de él).

use crate::cache::Lru;
use crate::cifrado::Cifrador;
use crate::error::{Error, Resultado};
use crate::filtros::{self, Decodificado};
use crate::lexico::Lexico;
use crate::objeto::{Datos, Dicc, Flujo, Obj, Ref};
use crate::xref::{self, Entrada, Xref};
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Los límites contra archivos malos y el tamaño de las cachés.
#[derive(Clone, Debug)]
pub struct Opciones {
    /// Bytes máximos de un flujo descomprimido (una bomba de compresión se corta aquí).
    pub tope_flujo: usize,
    /// Memoria (aproximada) de la caché de objetos.
    pub tope_cache: usize,
    /// Memoria de la caché de paquetes de objetos (`/ObjStm`) ya descomprimidos.
    pub tope_paquetes: usize,
    /// Páginas como mucho (un árbol de páginas con bucles o inflado no pasa de aquí).
    pub tope_paginas: usize,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones { tope_flujo: 256 << 20, tope_cache: 24 << 20, tope_paquetes: 24 << 20, tope_paginas: 1_000_000 }
    }
}

/// Los bytes del archivo: mapeados del disco (lo normal) o en memoria.
pub enum Fuente {
    Mapa(memmap2::Mmap),
    Memoria(Vec<u8>),
}

impl Deref for Fuente {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Fuente::Mapa(m) => m,
            Fuente::Memoria(v) => v,
        }
    }
}

/// Un paquete de objetos (`/Type /ObjStm`) ya descomprimido.
struct Paquete {
    datos: Vec<u8>,
    /// (número de objeto, desplazamiento desde `/First`)
    ofs: Vec<(u32, usize)>,
    primero: usize,
}

/// Un objeto que puede ser prestado (ya estaba directo) o de la caché.
pub enum Val<'a> {
    B(&'a Obj),
    A(Arc<Obj>),
}

impl Deref for Val<'_> {
    type Target = Obj;
    fn deref(&self) -> &Obj {
        match self {
            Val::B(o) => o,
            Val::A(a) => a,
        }
    }
}

static NULO: Obj = Obj::Nulo;

pub struct Documento {
    pub(crate) fuente: Fuente,
    xref: RwLock<Arc<Xref>>,
    reparando: Mutex<bool>,
    pub(crate) cifrador: Option<Cifrador>,
    /// El número del objeto `/Encrypt` (sus cadenas no se descifran).
    encrypt_num: Option<u32>,
    /// Si está cifrado y ninguna contraseña valió: se sabe cuántas páginas tiene, pero no se lee su contenido.
    pub necesita_clave: bool,
    pub cifrado: bool,
    objetos: Mutex<Lru<Arc<Obj>>>,
    paquetes: Mutex<Lru<Arc<Paquete>>>,
    pub opciones: Opciones,
    pub(crate) paginas: OnceLock<Vec<crate::paginas::Pagina>>,
    mapa_paginas: OnceLock<std::collections::HashMap<u32, usize>>,
    nombres: OnceLock<std::collections::HashMap<Vec<u8>, Obj>>,
    pub(crate) fuentes: Mutex<std::collections::HashMap<u32, Arc<crate::texto::fuentes::Fuente>>>,
    pub(crate) cancelado: AtomicBool,
    pub(crate) progreso: AtomicUsize,
    pub(crate) indice: RwLock<Option<Arc<crate::buscar::Indice>>>,
    pub version: String,
    /// Lo del dibujo de las páginas (fuentes, glifos y listas de dibujo). Ver [crate::dibujo].
    pub(crate) dibujo: crate::dibujo::Cache,
    /// La capa de texto de OCR de los escaneados (ver [crate::ocr]).
    pub(crate) ocr: Mutex<crate::ocr::CapaOcr>,
    pub(crate) huella_c: OnceLock<[u8; 32]>,
    ruta: Option<(std::path::PathBuf, u64)>,
}

/// Hasta aquí (bytes) el archivo se lee entero al abrirlo; más grande, se mapea.
///
/// **256 KB** (dic-2026, docs/rendimiento.md; antes 8 MB): leer entero un PDF de 5 MB para ver su primera página traía
/// del disco los 5 MB antes de nada y los dejaba en el montón. Mapeado, abrir lee el índice y el árbol de páginas
/// (452 KB en el plano del banco) y la primera página solo lo suyo (1,9 MB). Lo leído es caché del sistema, que se
/// suelta sola con poca memoria. **En Windows sigue en 8 MB**: allí un archivo mapeado no se puede sobrescribir ni
/// borrar mientras está abierto, y el programa del PC no debe bloquear los PDFs que se están viendo.
#[cfg(not(windows))]
pub const LEER_ENTERO: u64 = 256 << 10;
#[cfg(windows)]
pub const LEER_ENTERO: u64 = 8 << 20;

impl Documento {
    /// Abre el archivo mapeándolo en memoria (no se copia: el sistema trae de disco lo que se lea).
    pub fn abrir(ruta: &str, clave: Option<&[u8]>) -> Resultado<Documento> {
        let f = std::fs::File::open(ruta).map_err(|e| Error::Io(e.to_string()))?;
        let largo = f.metadata().map_err(|e| Error::Io(e.to_string()))?.len();
        if largo == 0 {
            return Err(Error::Formato("archivo vacío".into()));
        }
        // Los pequeños se leen enteros (es casi lo mismo de rápido y así nada depende de que el archivo no cambie);
        // los grandes se mapean: el sistema trae del disco solo lo que se lee y lo suelta si hace falta memoria.
        let fuente = if largo <= LEER_ENTERO {
            let mut v = Vec::with_capacity(largo as usize);
            std::io::Read::read_to_end(&mut &f, &mut v).map_err(|e| Error::Io(e.to_string()))?;
            Fuente::Memoria(v)
        } else {
            // SAFETY: el archivo se abre solo para leer. Si otro lo trunca mientras se lee, el sistema podría mandar
            // SIGBUS (como con cualquier mmap): por eso, antes de cada página se mira que siga midiendo lo mismo
            // ([Documento::sigue_igual]) y la app no reutiliza un documento abierto si el archivo cambió.
            Fuente::Mapa(unsafe { memmap2::Mmap::map(&f) }.map_err(|e| Error::Io(e.to_string()))?)
        };
        let mut d = Self::desde(fuente, clave, Opciones::default())?;
        d.ruta = Some((std::path::PathBuf::from(ruta), largo));
        Ok(d)
    }

    /// Si el archivo del disco sigue midiendo lo que medía al abrirlo (solo importa si está mapeado).
    pub fn sigue_igual(&self) -> bool {
        match (&self.fuente, &self.ruta) {
            (Fuente::Mapa(_), Some((r, l))) => std::fs::metadata(r).map(|m| m.len() == *l).unwrap_or(false),
            _ => true,
        }
    }

    pub fn desde_bytes(b: Vec<u8>, clave: Option<&[u8]>) -> Resultado<Documento> {
        Self::desde(Fuente::Memoria(b), clave, Opciones::default())
    }

    pub fn desde(fuente: Fuente, clave: Option<&[u8]>, opciones: Opciones) -> Resultado<Documento> {
        let b: &[u8] = &fuente;
        let cab = crate::lexico::buscar(&b[..b.len().min(1024)], b"%PDF-", 0);
        let version = cab
            .map(|p| String::from_utf8_lossy(&b[p + 5..(p + 8).min(b.len())]).trim().to_string())
            .unwrap_or_default();
        if cab.is_none() && crate::lexico::buscar(b, b"obj", 0).is_none() {
            return Err(Error::Formato("no es un PDF".into()));
        }
        let x = xref::cargar(b)?;
        let mut d = Documento {
            xref: RwLock::new(Arc::new(x)),
            reparando: Mutex::new(false),
            cifrador: None,
            encrypt_num: None,
            necesita_clave: false,
            cifrado: false,
            objetos: Mutex::new(Lru::new(opciones.tope_cache)),
            paquetes: Mutex::new(Lru::new(opciones.tope_paquetes)),
            opciones,
            paginas: OnceLock::new(),
            mapa_paginas: OnceLock::new(),
            nombres: OnceLock::new(),
            fuentes: Mutex::new(std::collections::HashMap::new()),
            cancelado: AtomicBool::new(false),
            progreso: AtomicUsize::new(0),
            indice: RwLock::new(None),
            ocr: Mutex::new(Default::default()),
            huella_c: OnceLock::new(),
            version,
            dibujo: Default::default(),
            ruta: None,
            fuente,
        };
        d.preparar_cifrado(clave)?;
        Ok(d)
    }

    fn preparar_cifrado(&mut self, clave: Option<&[u8]>) -> Resultado<()> {
        let trailer = self.trailer();
        let Some(e) = trailer.get(b"Encrypt").cloned() else { return Ok(()) };
        self.cifrado = true;
        self.encrypt_num = e.como_ref().map(|r| r.num);
        // Un `/Encrypt` que no es un diccionario (roto, o un objeto que falta): no se sabe descifrar, así que el
        // contenido no se lee (como sin la clave). Si no, `cifrado` sin `necesita_clave` diría que se abrió con la vacía
        // y la app leería —y mandaría a la nube— lo cifrado como si fuera texto.
        let enc = match self.resolver(&e).como_dicc() {
            Some(d) => d.clone(),
            None => {
                self.necesita_clave = true;
                return Ok(());
            }
        };
        let id0 = trailer
            .get(b"ID")
            .map(|o| self.resolver(o).clone())
            .and_then(|o| o.como_lista().and_then(|l| l.first().and_then(|x| x.como_cadena().map(|s| s.to_vec()))))
            .unwrap_or_default();
        let resolver = |o: &Obj| self.resolver(o).clone();
        match Cifrador::nuevo(&enc, &id0, clave, &resolver) {
            Ok(c) => {
                self.cifrador = Some(c);
                // Lo leído antes de tener la clave (el propio /Encrypt) puede quedarse; el resto, fuera.
                self.objetos.lock().unwrap().vaciar();
                self.paquetes.lock().unwrap().vaciar();
            }
            Err(Error::Clave) => self.necesita_clave = true,
            Err(e) => return Err(e),
        }
        Ok(())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.fuente
    }

    pub fn xref(&self) -> Arc<Xref> {
        self.xref.read().unwrap().clone()
    }

    pub fn trailer(&self) -> Dicc {
        self.xref().trailer.clone()
    }

    pub fn reconstruido(&self) -> bool {
        self.xref().reconstruida
    }

    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::Relaxed);
    }

    pub fn seguir(&self) {
        self.cancelado.store(false, Ordering::Relaxed);
    }

    pub fn cancelado(&self) -> bool {
        self.cancelado.load(Ordering::Relaxed)
    }

    /// El catálogo (`/Root`).
    pub fn catalogo(&self) -> Option<Arc<Obj>> {
        let r = self.trailer().get(b"Root")?.como_ref()?;
        self.objeto(r.num).filter(|o| o.como_dicc().is_some())
    }

    /// Sigue las referencias (hasta 16 seguidas).
    pub fn resolver<'a>(&self, o: &'a Obj) -> Val<'a> {
        let mut r = match o {
            Obj::Ref(r) => *r,
            _ => return Val::B(o),
        };
        for _ in 0..16 {
            match self.objeto(r.num) {
                Some(a) => match &*a {
                    Obj::Ref(r2) => r = *r2,
                    _ => return Val::A(a),
                },
                None => return Val::B(&NULO),
            }
        }
        Val::B(&NULO)
    }

    /// `d[clave]` resuelto.
    pub fn get<'a>(&self, d: &'a Dicc, clave: &[u8]) -> Option<Val<'a>> {
        let v = d.get(clave)?;
        let r = self.resolver(v);
        if r.es_nulo() {
            None
        } else {
            Some(r)
        }
    }

    /// El objeto número `num`, leído (y guardado en la caché) si hace falta.
    pub fn objeto(&self, num: u32) -> Option<Arc<Obj>> {
        if let Some(o) = self.objetos.lock().unwrap().get(num) {
            return Some(o);
        }
        let o = match self.leer(num, 0) {
            Some(o) => o,
            None => {
                // ¿El índice estaba mal (dice que está y no está)? Se reconstruye una vez y se prueba otra. Una
                // referencia a un objeto que no existe es legal (vale null) y no hace reconstruir.
                let dice = matches!(self.xref().get(num), Entrada::Suelto { .. } | Entrada::Paquete { .. });
                if dice && self.reparar() {
                    self.leer(num, 0)?
                } else {
                    return None;
                }
            }
        };
        let a = Arc::new(o);
        self.objetos.lock().unwrap().put(num, a.clone(), a.tamano_aprox());
        Some(a)
    }

    pub(crate) fn mapa_paginas_celda(&self) -> &OnceLock<std::collections::HashMap<u32, usize>> {
        &self.mapa_paginas
    }

    pub(crate) fn nombres_celda(&self) -> &OnceLock<std::collections::HashMap<Vec<u8>, Obj>> {
        &self.nombres
    }

    pub(crate) fn reparar_ahora(&self) -> bool {
        self.reparar()
    }

    /// Reconstruye el índice (una sola vez). Devuelve si cambió algo.
    fn reparar(&self) -> bool {
        let mut hecho = self.reparando.lock().unwrap();
        if *hecho {
            return false;
        }
        *hecho = true;
        if self.xref().reconstruida {
            return false;
        }
        match xref::reconstruir(self.bytes()) {
            Ok(mut nueva) => {
                let vieja = self.xref();
                // El trailer que había (con su /Encrypt e /ID), completado con el reconstruido.
                let mut t = vieja.trailer.clone();
                for (k, v) in nueva.trailer.0.iter() {
                    if !t.contiene(k) {
                        t.0.push((k.clone(), v.clone()));
                    }
                }
                nueva.trailer = t;
                *self.xref.write().unwrap() = Arc::new(nueva);
                true
            }
            Err(_) => false,
        }
    }

    fn leer(&self, num: u32, prof: usize) -> Option<Obj> {
        if prof > 8 {
            return None;
        }
        let x = self.xref();
        match x.get(num) {
            Entrada::Suelto { ofs, .. } => self.leer_suelto(num, ofs as usize, prof),
            Entrada::Paquete { num: p, idx } => {
                if p == num {
                    return None;
                }
                self.leer_de_paquete(num, p, idx as usize, prof)
            }
            Entrada::Libre => Some(Obj::Nulo),
            Entrada::Nada => None,
        }
    }

    fn leer_suelto(&self, num: u32, ofs: usize, prof: usize) -> Option<Obj> {
        let b = self.bytes();
        if ofs >= b.len() {
            return None;
        }
        let (n, gen, mut o, ini) = xref::leer_indirecto(b, ofs)?;
        if n != num {
            return None;
        }
        let r = Ref { num, gen };
        if let Some(ini) = ini {
            let Obj::Dicc(d) = o else { return None };
            let declarado = match d.get(b"Length") {
                Some(Obj::Ref(lr)) if lr.num != num => {
                    self.leer(lr.num, prof + 1).and_then(|v| v.como_entero()).map(|v| v.max(0) as usize)
                }
                Some(v) => v.como_entero().map(|v| v.max(0) as usize),
                None => None,
            };
            let largo = xref::largo_de_flujo(b, ini, declarado);
            o = Obj::Flujo(Flujo { dicc: d, datos: Datos::Archivo { ini, largo }, de: Some(r) });
        }
        if let Some(c) = &self.cifrador {
            if Some(num) != self.encrypt_num {
                c.cadenas_de(r, &mut o);
            }
        }
        Some(o)
    }

    fn paquete(&self, p: u32, prof: usize) -> Option<Arc<Paquete>> {
        if let Some(pq) = self.paquetes.lock().unwrap().get(p) {
            return Some(pq);
        }
        // El paquete tiene que estar suelto (7.5.7): uno dentro de otro sería un bucle.
        let Entrada::Suelto { ofs, .. } = self.xref().get(p) else { return None };
        let o = self.leer_suelto(p, ofs as usize, prof + 1)?;
        let f = o.como_flujo()?;
        let datos = self.datos_flujo(f).ok()?.datos;
        let n = f.dicc.get(b"N").and_then(|o| o.como_entero()).unwrap_or(0).clamp(0, 10_000_000) as usize;
        let primero = f.dicc.get(b"First").and_then(|o| o.como_entero()).unwrap_or(0).max(0) as usize;
        let mut l = Lexico::new(&datos, 0);
        let mut ofs = Vec::with_capacity(n.min(100_000));
        for _ in 0..n {
            let (Some(a), Some(b)) = (l.entero(), l.entero()) else { break };
            ofs.push((a.min(u32::MAX as u64) as u32, b as usize));
        }
        let pq = Arc::new(Paquete { datos, ofs, primero });
        let tam = pq.datos.len() + pq.ofs.len() * 16;
        self.paquetes.lock().unwrap().put(p, pq.clone(), tam);
        Some(pq)
    }

    fn leer_de_paquete(&self, num: u32, p: u32, idx: usize, prof: usize) -> Option<Obj> {
        let pq = self.paquete(p, prof)?;
        // El índice que dice la xref; si no cuadra el número, se busca en el paquete.
        let k = match pq.ofs.get(idx) {
            Some((n, _)) if *n == num => idx,
            _ => pq.ofs.iter().position(|(n, _)| *n == num)?,
        };
        let ini = pq.primero.checked_add(pq.ofs[k].1)?;
        if ini >= pq.datos.len() {
            return None;
        }
        let mut l = Lexico::new(&pq.datos, ini);
        l.objeto()
    }

    /// Los bytes de un flujo, descifrados y decodificados (hasta el primer filtro de imagen).
    pub fn datos_flujo(&self, f: &Flujo) -> Resultado<Decodificado> {
        let crudo: std::borrow::Cow<[u8]> = match &f.datos {
            Datos::Archivo { ini, largo } => {
                let b = self.bytes();
                let ini = (*ini).min(b.len());
                let fin = ini.saturating_add(*largo).min(b.len());
                std::borrow::Cow::Borrowed(&b[ini..fin])
            }
            Datos::Propios(p) => std::borrow::Cow::Borrowed(&p[..]),
        };
        let resolver = |o: &Obj| self.resolver(o).clone();
        let (filtros_, parms) = xref::filtros_de(&f.dicc, &resolver);
        let crudo = match (&self.cifrador, f.de) {
            (Some(c), Some(r)) if self.hay_que_descifrar(f, &filtros_, &parms) => std::borrow::Cow::Owned(c.flujo(r, &crudo)),
            _ => crudo,
        };
        if self.necesita_clave && f.de.is_some() {
            return Err(Error::Clave);
        }
        filtros::decodificar(&crudo, &filtros_, &parms, self.opciones.tope_flujo)
    }

    fn hay_que_descifrar(&self, f: &Flujo, filtros_: &[Vec<u8>], parms: &[Option<Dicc>]) -> bool {
        let Some(c) = &self.cifrador else { return false };
        let tipo = f.dicc.nombre(b"Type");
        if tipo == Some(b"XRef") {
            return false;
        }
        if tipo == Some(b"Metadata") && !c.metadatos_cifrados {
            return false;
        }
        // Un filtro /Crypt con /Identity (o sin nombre) dice «este flujo va en claro».
        if let Some(i) = filtros_.iter().position(|n| n == b"Crypt") {
            let nombre = parms.get(i).and_then(|p| p.as_ref()).and_then(|p| p.nombre(b"Name")).unwrap_or(b"Identity");
            if nombre == b"Identity" {
                return false;
            }
        }
        true
    }

    /// Los bytes decodificados de un objeto flujo (resolviendo la referencia), o None.
    pub fn flujo_de(&self, o: &Obj) -> Option<Vec<u8>> {
        let v = self.resolver(o);
        let f = v.como_flujo()?;
        self.datos_flujo(f).ok().map(|d| d.datos)
    }

    /// Cuánta memoria usan las cachés ahora.
    pub fn memoria_en_cache(&self) -> usize {
        self.objetos.lock().unwrap().usado() + self.paquetes.lock().unwrap().usado()
    }
}
