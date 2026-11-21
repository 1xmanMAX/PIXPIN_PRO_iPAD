//! **Lo que pasa en la ventana de replanteo, sin la ventana** (Android
//! 0.238, `EstadoDelReplanteo.kt`): los puntos leidos, el avance (hecho o
//! pendiente, la estacion, la union...), el punto elegido, la lista y su
//! filtro, la malla, el encuadre del plano y el levantamiento. Cada cambio
//! del avance hecho aqui deja [`Estado::por_guardar`] puesto: la ventana lo
//! guarda (y asi viaja).

use std::collections::HashSet;

use pindesk_geom::civil::Sistema;

use crate::avance::{self, Ajustes, Avance, NINGUNO, Union};
use crate::cuentas;
use crate::levantamiento::{self as lev, Linea, Tomado, Trazada};
use crate::papel;
use crate::perfil::{self, Guardado, Perfil};
use crate::puntos::{self, Ejes, Leido, Punto};

/// El filtro de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filtro {
    Todos,
    Faltan,
    Hechos,
    Tomados,
}

impl Filtro {
    pub const TODOS: [Filtro; 4] = [
        Filtro::Todos,
        Filtro::Faltan,
        Filtro::Hechos,
        Filtro::Tomados,
    ];
}

/// **De que es el perfil que se mira** (Android 0.239): una linea (a mano o
/// por codigo, por su codigo) o unos puntos en orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fuente {
    DeLinea(String),
    DePuntos(Vec<String>),
}

/// La ventana de meter un punto: uno nuevo o el tomado (por su nombre) que
/// se edita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Editando {
    Nuevo,
    Tomado(String),
}

/// **El encuadre del plano**: el centro (este, norte) y la escala en
/// pixeles por metro; el norte arriba. `ancho` y `alto`: el plano en
/// pixeles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encuadre {
    pub centro_e: f64,
    pub centro_n: f64,
    pub escala: f64,
    pub ancho: f32,
    pub alto: f32,
    pub listo: bool,
}

impl Default for Encuadre {
    fn default() -> Self {
        Encuadre {
            centro_e: 0.0,
            centro_n: 0.0,
            escala: 1.0,
            ancho: 0.0,
            alto: 0.0,
            listo: false,
        }
    }
}

impl Encuadre {
    pub fn a_pantalla(&self, este: f64, norte: f64) -> (f32, f32) {
        (
            ((este - self.centro_e) * self.escala + f64::from(self.ancho) / 2.0) as f32,
            ((self.centro_n - norte) * self.escala + f64::from(self.alto) / 2.0) as f32,
        )
    }

    pub fn de_punto(&self, p: &Punto) -> (f32, f32) {
        self.a_pantalla(p.este, p.norte)
    }

    /// (este, norte) de un sitio del plano.
    pub fn a_terreno(&self, x: f32, y: f32) -> (f64, f64) {
        (
            self.centro_e + f64::from(x - self.ancho / 2.0) / self.escala,
            self.centro_n - f64::from(y - self.alto / 2.0) / self.escala,
        )
    }

    /// Todos los puntos a la vista, con `margen` pixeles alrededor.
    pub fn encuadrar(&mut self, puntos: &[Punto], margen: f32) {
        if puntos.is_empty() || self.ancho <= 0.0 || self.alto <= 0.0 {
            return;
        }
        let (mut e0, mut e1, mut n0, mut n1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in puntos {
            e0 = e0.min(p.este);
            e1 = e1.max(p.este);
            n0 = n0.min(p.norte);
            n1 = n1.max(p.norte);
        }
        self.centro_e = (e0 + e1) / 2.0;
        self.centro_n = (n0 + n1) / 2.0;
        let w = (e1 - e0).max(1.0);
        let h = (n1 - n0).max(1.0);
        self.escala = (f64::from((self.ancho - 2.0 * margen).max(50.0)) / w)
            .min(f64::from((self.alto - 2.0 * margen).max(50.0)) / h);
        self.listo = true;
    }

    pub fn centrar_en(&mut self, p: &Punto) {
        self.centro_e = p.este;
        self.centro_n = p.norte;
    }

    /// Acerca `factor` veces dejando quieto el sitio `foco` del plano.
    pub fn acercar(&mut self, factor: f64, foco: (f32, f32)) {
        let antes = self.a_terreno(foco.0, foco.1);
        self.escala = (self.escala * factor).clamp(1e-4, 1e5);
        let despues = self.a_terreno(foco.0, foco.1);
        self.centro_e += antes.0 - despues.0;
        self.centro_n += antes.1 - despues.1;
    }

    /// Lleva el plano `dx`, `dy` pixeles (lo que se arrastro).
    pub fn mover(&mut self, dx: f32, dy: f32) {
        self.centro_e -= f64::from(dx) / self.escala;
        self.centro_n += f64::from(dy) / self.escala;
    }

    /// El punto mas cercano a `(x, y)` a menos de `radio` pixeles.
    pub fn cercano<'a>(
        &self,
        puntos: &'a [Punto],
        x: f32,
        y: f32,
        radio: f32,
    ) -> Option<&'a Punto> {
        let mut mejor: Option<(&Punto, f32)> = None;
        for p in puntos {
            let (px, py) = self.de_punto(p);
            let d = (px - x).powi(2) + (py - y).powi(2);
            if mejor.is_none_or(|(_, m)| d < m) {
                mejor = Some((p, d));
            }
        }
        mejor.filter(|(_, d)| d.sqrt() <= radio).map(|(p, _)| p)
    }

    /// La linea (de dos puntos o mas) que pasa mas cerca de `(x, y)`, a
    /// menos de `radio` pixeles.
    pub fn linea_cercana<'a>(
        &self,
        lineas: &'a [Trazada],
        x: f32,
        y: f32,
        radio: f32,
    ) -> Option<&'a Trazada> {
        let mut mejor: Option<(&Trazada, f32)> = None;
        for l in lineas.iter().filter(|l| l.puntos.len() >= 2) {
            let mut ps: Vec<(f32, f32)> = l.puntos.iter().map(|p| self.de_punto(p)).collect();
            if l.cerrada {
                ps.push(ps[0]);
            }
            let d = ps
                .windows(2)
                .map(|w| distancia_a_tramo((x, y), w[0], w[1]))
                .fold(f32::MAX, f32::min);
            if mejor.is_none_or(|(_, m)| d < m) {
                mejor = Some((l, d));
            }
        }
        mejor.filter(|(_, d)| *d <= radio).map(|(l, _)| l)
    }
}

/// La distancia de `o` al tramo de `a` a `b` (en pixeles).
fn distancia_a_tramo(o: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let ab = (b.0 - a.0, b.1 - a.1);
    let largo2 = ab.0 * ab.0 + ab.1 * ab.1;
    let t = if largo2 == 0.0 {
        0.0
    } else {
        (((o.0 - a.0) * ab.0 + (o.1 - a.1) * ab.1) / largo2).clamp(0.0, 1.0)
    };
    (o.0 - (a.0 + ab.0 * t)).hypot(o.1 - (a.1 + ab.1 * t))
}

/// **El estado de un archivo de puntos abierto.**
pub struct Estado {
    texto: String,
    pub avance: Avance,
    pub leido: Leido,
    /// El codigo de este aparato, con el que se firma cada cambio.
    pub aparato: String,
    ahora: Box<dyn Fn() -> i64 + Send>,
    /// Hubo un cambio del avance que aun no se guardo.
    pub por_guardar: bool,
    /// Sube con cada cambio que debe repintar.
    pub version: u64,
    pub filtro: Filtro,
    pub buscar: String,
    pub elegido: Option<String>,
    /// La malla: `None`, sin malla; `Some(0.0)`, automatica; si no, el paso.
    pub malla: Option<f64>,
    /// La linea que se esta trazando (su codigo).
    pub trazando: Option<String>,
    pub editando: Option<Editando>,
    /// El punto del diseño del que sera el replanteo lo que se meta.
    pub replanteo_de: Option<String>,
    /// Las alturas de instrumento y de prisma: se quedan de un punto al
    /// siguiente (en texto, como se escribieron).
    pub altura_instrumento: String,
    pub altura_prisma: String,
    pub encuadre: Encuadre,
    /// El perfil abierto (debajo del plano), o `None` (Android 0.239).
    pub perfil: Option<Fuente>,
    /// Eligiendo puntos para un perfil: los tocados en orden; `None`, sin
    /// elegir.
    pub eligiendo: Option<Vec<String>>,
    /// La linea tocada en el plano (su ficha, con «Ver perfil»), o `None`.
    pub linea_elegida: Option<String>,
    /// El encuadre del perfil abierto (se rehace al abrirlo, invertirlo o
    /// cambiar la exageracion).
    pub encuadre_perfil: perfil::Encuadre,
    /// Lo que se calcula de todo lo de arriba (los puntos de diseño y los
    /// tomados), rehecho en cada cambio.
    cache_puntos: Vec<Punto>,
}

impl Estado {
    /// `texto`: el archivo leido (para leerlo otra vez si cambia el orden de
    /// los ejes). `ahora`: el reloj, en ms UTC.
    pub fn nuevo(
        texto: String,
        avance: Avance,
        aparato: &str,
        ahora: impl Fn() -> i64 + Send + 'static,
    ) -> Estado {
        let leido = puntos::leer(&texto, avance.ajustes.as_ref().and_then(|a| a.ejes));
        let mut e = Estado {
            texto,
            avance,
            leido,
            aparato: aparato.to_string(),
            ahora: Box::new(ahora),
            por_guardar: false,
            version: 0,
            filtro: Filtro::Todos,
            buscar: String::new(),
            elegido: None,
            malla: Some(0.0),
            trazando: None,
            editando: None,
            replanteo_de: None,
            altura_instrumento: String::new(),
            altura_prisma: String::new(),
            encuadre: Encuadre::default(),
            perfil: None,
            eligiendo: None,
            linea_elegida: None,
            encuadre_perfil: perfil::Encuadre::default(),
            cache_puntos: Vec::new(),
        };
        e.rehacer();
        e
    }

    fn ahora(&self) -> i64 {
        (self.ahora)()
    }

    fn rehacer(&mut self) {
        let mut v = self.leido.puntos.clone();
        v.extend(self.tomados());
        self.cache_puntos = v;
        self.version += 1;
    }

    fn cambiado(&mut self) {
        self.por_guardar = true;
        self.rehacer();
    }

    /// Los del archivo (el diseño).
    pub fn diseno(&self) -> &[Punto] {
        &self.leido.puntos
    }

    /// Los tomados en campo, como puntos, en el orden de toma.
    pub fn tomados(&self) -> Vec<Punto> {
        self.avance
            .vivos()
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.como_punto(i))
            .collect()
    }

    /// Todos: los del diseño y los tomados.
    pub fn puntos(&self) -> &[Punto] {
        &self.cache_puntos
    }

    /// El tomado vivo de nombre `nombre`.
    pub fn tomado(&self, nombre: &str) -> Option<&Tomado> {
        self.avance.vivos().into_iter().find(|t| t.nombre == nombre)
    }

    pub fn punto(&self, nombre: &str) -> Option<&Punto> {
        self.cache_puntos.iter().find(|p| p.nombre == nombre)
    }

    pub fn punto_elegido(&self) -> Option<&Punto> {
        self.elegido.as_deref().and_then(|n| self.punto(n))
    }

    /// La estacion: la elegida a mano o, si no, la que dice su descripcion.
    pub fn estacion(&self) -> Option<&Punto> {
        self.avance
            .ajustes
            .as_ref()
            .and_then(|a| a.estacion.as_deref())
            .and_then(|n| self.punto(n))
            .or_else(|| papel::estacion(&self.cache_puntos))
    }

    /// El punto atras: el elegido a mano (`-`: ninguno) o el que dice su
    /// descripcion.
    pub fn atras(&self) -> Option<&Punto> {
        let aj = self
            .avance
            .ajustes
            .as_ref()
            .and_then(|a| a.atras.as_deref());
        if aj == Some(NINGUNO) {
            return None;
        }
        aj.and_then(|n| self.punto(n))
            .or_else(|| papel::atras(&self.cache_puntos, self.estacion()))
    }

    /// Si `p` se replantea (la estacion, el punto atras y los tomados no).
    pub fn cuenta(&self, p: &Punto) -> bool {
        !p.tomado && Some(p) != self.estacion() && Some(p) != self.atras()
    }

    pub fn total(&self) -> usize {
        self.cache_puntos.iter().filter(|p| self.cuenta(p)).count()
    }

    pub fn hechos(&self) -> usize {
        self.cache_puntos
            .iter()
            .filter(|p| self.cuenta(p) && self.avance.hecho(&p.nombre))
            .count()
    }

    /// El sistema: el elegido (viaja con el avance) o el que dice el archivo.
    pub fn sistema(&self) -> Option<Sistema> {
        match self
            .avance
            .ajustes
            .as_ref()
            .and_then(|a| a.sistema.as_deref())
        {
            Some(NINGUNO) => None,
            Some(s) => Sistema::de_id(s, None).or(self.leido.sistema),
            None => self.leido.sistema,
        }
    }

    pub fn ejes(&self) -> Ejes {
        self.leido.formato.ejes
    }

    /// Los decimales del archivo, para lo calculado (como poco, 3).
    pub fn decimales(&self) -> usize {
        puntos::decimales(&self.cache_puntos).max(3)
    }

    /// Marca `nombre` hecho o pendiente (lo contrario de lo que este).
    pub fn alternar(&mut self, nombre: &str) {
        let h = self.avance.hecho(nombre);
        self.marcar(nombre, !h);
    }

    pub fn marcar(&mut self, nombre: &str, hecho: bool) {
        let ahora = self.ahora();
        let a = std::mem::take(&mut self.avance);
        self.avance = a.marcar(nombre, hecho, ahora, &self.aparato);
        self.cambiado();
    }

    fn ajustar(&mut self, cambio: impl FnOnce(Ajustes) -> Ajustes) {
        let antes = self.avance.ajustes.clone().unwrap_or_default();
        let mut nuevo = cambio(antes);
        nuevo.cuando = self.ahora();
        nuevo.aparato = self.aparato.clone();
        self.avance.ajustes = Some(nuevo);
        self.cambiado();
    }

    /// Cambia el orden de las coordenadas («N,E» ↔ «E,N») y relee el archivo.
    pub fn cambiar_ejes(&mut self) {
        let nuevos = self.ejes().otro();
        self.leido = puntos::leer(&self.texto, Some(nuevos));
        self.ajustar(|a| Ajustes {
            ejes: Some(nuevos),
            ..a
        });
        self.encuadre.listo = false;
    }

    /// Lo que llega de otro aparato (o del disco): se junta con lo de aqui.
    /// Devuelve si cambio algo.
    pub fn al_llegar(&mut self, otro: &Avance) -> bool {
        let junto = avance::juntar(&self.avance, otro);
        if junto == self.avance {
            return false;
        }
        self.avance = junto;
        if let Some(e) = self.avance.ajustes.as_ref().and_then(|a| a.ejes)
            && e != self.ejes()
        {
            self.leido = puntos::leer(&self.texto, Some(e));
            self.encuadre.listo = false;
        }
        self.rehacer();
        true
    }

    pub fn poner_estacion(&mut self, nombre: Option<String>) {
        self.ajustar(|a| Ajustes {
            estacion: nombre,
            ..a
        });
    }

    /// `nombre` `None`: ninguno a proposito; `automatico`: el de la
    /// descripcion.
    pub fn poner_atras(&mut self, nombre: Option<String>, automatico: bool) {
        self.ajustar(|a| Ajustes {
            atras: if automatico {
                None
            } else {
                Some(nombre.unwrap_or_else(|| NINGUNO.to_string()))
            },
            ..a
        });
    }

    pub fn poner_union(&mut self, u: Union) {
        self.ajustar(|a| Ajustes { union: u, ..a });
    }

    pub fn borrar_trazo(&mut self) {
        self.ajustar(|a| Ajustes {
            orden: Vec::new(),
            ..a
        });
    }

    pub fn poner_sistema(&mut self, s: Option<Sistema>) {
        self.ajustar(|a| Ajustes {
            sistema: Some(s.map(|s| s.id()).unwrap_or_else(|| NINGUNO.to_string())),
            ..a
        });
    }

    pub fn union(&self) -> Union {
        self.avance
            .ajustes
            .as_ref()
            .map(|a| a.union)
            .unwrap_or_default()
    }

    /// Los puntos unidos, en su orden: los del archivo (sin la estacion ni
    /// el punto atras) o los tocados.
    pub fn unidos(&self) -> Vec<Punto> {
        match self.union() {
            Union::Ninguna => Vec::new(),
            Union::Archivo => self
                .cache_puntos
                .iter()
                .filter(|p| self.cuenta(p))
                .cloned()
                .collect(),
            Union::Toques => self
                .avance
                .ajustes
                .as_ref()
                .map(|a| {
                    a.orden
                        .iter()
                        .filter_map(|n| self.punto(n).cloned())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// **Tocar un punto del plano**: se elige y, trazando una linea, se le
    /// añade; uniendo por toques, se añade al trazo (si no es el ultimo ya).
    pub fn tocar(&mut self, nombre: Option<&str>) {
        self.elegido = nombre.map(str::to_string);
        self.linea_elegida = None;
        // Eligiendo puntos para un perfil: se le añade (si no es el ultimo).
        if let (Some(n), Some(l)) = (nombre, self.eligiendo.as_mut()) {
            if l.last().map(String::as_str) != Some(n) {
                l.push(n.to_string());
            }
            self.version += 1;
            return;
        }
        if let Some(n) = nombre {
            if self.trazando.is_some() {
                let n = n.to_string();
                self.cambiar_linea(|l| {
                    (l.puntos.last() != Some(&n)).then(|| {
                        let mut l = l.clone();
                        l.puntos.push(n);
                        l
                    })
                });
                return;
            }
            if self.union() == Union::Toques {
                let orden = self
                    .avance
                    .ajustes
                    .as_ref()
                    .map(|a| a.orden.clone())
                    .unwrap_or_default();
                if orden.last().map(String::as_str) != Some(n) {
                    let mut nuevo = orden;
                    nuevo.push(n.to_string());
                    self.ajustar(|a| Ajustes { orden: nuevo, ..a });
                }
            }
        }
        self.version += 1;
    }

    /// Elige el siguiente que falta (el mas cercano al ultimo hecho) y lo
    /// centra. `None` si no falta ninguno.
    pub fn siguiente(&mut self) -> Option<String> {
        let ultimo = self.avance.ultimo_hecho().and_then(|n| self.punto(n));
        let s = cuentas::siguiente_que_falta(
            &self.cache_puntos,
            |p| self.avance.hecho(&p.nombre),
            ultimo,
            |p| self.cuenta(p),
        )
        .cloned();
        if let Some(p) = &s {
            self.elegido = Some(p.nombre.clone());
            self.encuadre.centrar_en(p);
        }
        self.version += 1;
        s.map(|p| p.nombre)
    }

    fn pasa(&self, p: &Punto, f: Filtro) -> bool {
        match f {
            Filtro::Todos => true,
            Filtro::Faltan => self.cuenta(p) && !self.avance.hecho(&p.nombre),
            Filtro::Hechos => self.avance.hecho(&p.nombre),
            Filtro::Tomados => p.tomado,
        }
    }

    /// Los de la lista, con el filtro y la busqueda (por nombre o
    /// descripcion, sin mayusculas).
    pub fn de_la_lista(&self) -> Vec<&Punto> {
        let t = self.buscar.trim().to_lowercase();
        self.cache_puntos
            .iter()
            .filter(|p| self.pasa(p, self.filtro))
            .filter(|p| {
                t.is_empty()
                    || p.nombre.to_lowercase().contains(&t)
                    || p.descripcion.to_lowercase().contains(&t)
            })
            .collect()
    }

    pub fn cuantos(&self, f: Filtro) -> usize {
        match f {
            Filtro::Tomados => self.avance.vivos().len(),
            _ => self.cache_puntos.iter().filter(|p| self.pasa(p, f)).count(),
        }
    }

    // ------------------------------------------------------- el levantamiento

    /// El nombre del siguiente punto tomado: el del ultimo mas uno (o L1).
    pub fn nombre_siguiente(&self) -> String {
        let usados: HashSet<String> = self.cache_puntos.iter().map(|p| p.nombre.clone()).collect();
        let vivos = self.avance.vivos();
        lev::siguiente_nombre(&usados, vivos.last().map(|t| t.nombre.as_str()))
    }

    /// Los codigos usados hace poco (los de los ultimos tomados primero,
    /// luego los del diseño), sin repetir.
    pub fn codigos_recientes(&self, cuantos: usize) -> Vec<String> {
        let mut vistos = HashSet::new();
        let vivos = self.avance.vivos();
        vivos
            .iter()
            .rev()
            .map(|t| t.codigo.clone())
            .chain(self.leido.puntos.iter().map(|p| p.descripcion.clone()))
            .filter(|c| !c.trim().is_empty())
            .filter(|c| vistos.insert(lev::clave_de_codigo(c)))
            .take(cuantos)
            .collect()
    }

    /// **Guarda un punto tomado**: nuevo (sin `id`) o cambiado. Si es el
    /// replanteo de un punto del diseño (`de`), ese punto se marca hecho.
    /// `None` si falta el nombre, las cifras no se leen o el nombre ya es de
    /// otro punto.
    #[allow(clippy::too_many_arguments)] // los campos del punto, como en el movil
    pub fn guardar_tomado(
        &mut self,
        nombre: &str,
        norte: &str,
        este: &str,
        cota: Option<&str>,
        codigo: &str,
        de: Option<&str>,
        id: Option<&str>,
    ) -> Option<Tomado> {
        let limpio = nombre.trim().to_string();
        if limpio.is_empty() {
            return None;
        }
        let n = puntos::numero(norte, true)?.1;
        let e = puntos::numero(este, true)?.1;
        let z = match cota.filter(|c| !c.trim().is_empty()) {
            Some(c) => Some(puntos::numero(c, true)?.1),
            None => None,
        };
        let antes = id.and_then(|i| self.avance.tomados.get(i)).cloned();
        if self.cache_puntos.iter().any(|p| p.nombre == limpio)
            && antes.as_ref().map(|a| a.nombre.as_str()) != Some(limpio.as_str())
        {
            return None;
        }
        let ahora = self.ahora();
        let t = Tomado {
            id: id.map(str::to_string).unwrap_or_else(lev::nuevo_id),
            nombre: limpio.clone(),
            norte: n,
            este: e,
            cota: z,
            codigo: codigo.trim().to_string(),
            de: de.filter(|d| !d.trim().is_empty()).map(str::to_string),
            cuando: ahora,
            aparato: self.aparato.clone(),
            borrado: false,
        };
        let mut a = std::mem::take(&mut self.avance).con_tomado(t.clone());
        if let Some(d) = &t.de
            && self.leido.puntos.iter().any(|p| &p.nombre == d)
            && !a.hecho(d)
        {
            a = a.marcar(d, true, ahora, &self.aparato);
        }
        // Renombrado: las lineas que lo usaban siguen con el.
        if let Some(antes) = antes.filter(|x| x.nombre != limpio) {
            let cambiar: Vec<Linea> = a
                .lineas_vivas()
                .into_iter()
                .filter(|l| l.puntos.contains(&antes.nombre))
                .cloned()
                .collect();
            for l in cambiar {
                a = a.con_linea(Linea {
                    puntos: l
                        .puntos
                        .iter()
                        .map(|p| {
                            if *p == antes.nombre {
                                limpio.clone()
                            } else {
                                p.clone()
                            }
                        })
                        .collect(),
                    cuando: ahora,
                    aparato: self.aparato.clone(),
                    ..l
                });
            }
        }
        self.avance = a;
        self.cambiado();
        Some(t)
    }

    /// Borra el tomado `nombre` (queda su marca de borrado, que viaja).
    pub fn borrar_tomado(&mut self, nombre: &str) {
        let Some(t) = self.tomado(nombre).cloned() else {
            return;
        };
        let ahora = self.ahora();
        let a = std::mem::take(&mut self.avance);
        self.avance = a.con_tomado(Tomado {
            borrado: true,
            cuando: ahora,
            aparato: self.aparato.clone(),
            ..t
        });
        if self.elegido.as_deref() == Some(nombre) {
            self.elegido = None;
        }
        self.cambiado();
    }

    /// Los tomados que son el replanteo de `p` (un punto del diseño).
    pub fn replanteos_de(&self, p: &Punto) -> Vec<Punto> {
        if p.tomado {
            return Vec::new();
        }
        self.tomados()
            .into_iter()
            .filter(|t| {
                self.tomado(&t.nombre).and_then(|x| x.de.as_deref()) == Some(p.nombre.as_str())
            })
            .collect()
    }

    /// Abre la ventana para meter un punto nuevo; con un punto del diseño
    /// elegido, como su replanteo.
    pub fn meter_punto(&mut self) {
        self.replanteo_de = self
            .punto_elegido()
            .filter(|p| self.cuenta(p))
            .map(|p| p.nombre.clone());
        self.editando = Some(Editando::Nuevo);
        self.version += 1;
    }

    /// Empieza una linea nueva: los puntos que se toquen se le añaden.
    pub fn empezar_linea(&mut self) {
        let l = Linea {
            id: lev::nuevo_id(),
            cuando: self.ahora(),
            aparato: self.aparato.clone(),
            ..Default::default()
        };
        self.trazando = Some(l.id.clone());
        let a = std::mem::take(&mut self.avance);
        self.avance = a.con_linea(l);
        self.rehacer();
    }

    pub fn linea_en_curso(&self) -> Option<&Linea> {
        self.trazando
            .as_ref()
            .and_then(|id| self.avance.lineas.get(id))
            .filter(|l| !l.borrada)
    }

    fn cambiar_linea(&mut self, cambio: impl FnOnce(&Linea) -> Option<Linea>) {
        let Some(l) = self.linea_en_curso() else {
            return;
        };
        let Some(mut nueva) = cambio(l) else {
            return;
        };
        nueva.cuando = self.ahora();
        nueva.aparato = self.aparato.clone();
        let a = std::mem::take(&mut self.avance);
        self.avance = a.con_linea(nueva);
        self.cambiado();
    }

    /// Quita el ultimo punto de la linea en curso.
    pub fn deshacer_en_linea(&mut self) {
        self.cambiar_linea(|l| {
            let mut l = l.clone();
            l.puntos.pop();
            Some(l)
        });
    }

    /// Termina la linea en curso (`cerrar`: cerrada). Una de menos de dos
    /// puntos se borra.
    pub fn terminar_linea(&mut self, cerrar: bool) {
        if let Some(l) = self.linea_en_curso().cloned() {
            let fin = if l.puntos.len() < 2 {
                Linea { borrada: true, ..l }
            } else {
                Linea {
                    cerrada: cerrar && l.puntos.len() > 2,
                    ..l
                }
            };
            let fin = Linea {
                cuando: self.ahora(),
                aparato: self.aparato.clone(),
                ..fin
            };
            let a = std::mem::take(&mut self.avance);
            self.avance = a.con_linea(fin);
            self.por_guardar = true;
        }
        self.trazando = None;
        self.rehacer();
    }

    pub fn borrar_linea(&mut self, id: &str) {
        let Some(l) = self.avance.lineas.get(id).cloned() else {
            return;
        };
        let fin = Linea {
            borrada: true,
            cuando: self.ahora(),
            aparato: self.aparato.clone(),
            ..l
        };
        let a = std::mem::take(&mut self.avance);
        self.avance = a.con_linea(fin);
        if self.trazando.as_deref() == Some(id) {
            self.trazando = None;
        }
        self.cambiado();
    }

    /// La union por codigo: `codigo` encendido o no, y si se cierra.
    pub fn poner_por_codigo(&mut self, codigo: &str, unir: bool, cerrada: bool) {
        let k = lev::clave_de_codigo(codigo);
        self.ajustar(|mut a| {
            if unir {
                a.por_codigo.insert(k, cerrada);
            } else {
                a.por_codigo.remove(&k);
            }
            a
        });
    }

    /// Todos los codigos que hay (diseño y tomados).
    pub fn codigos(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .cache_puntos
            .iter()
            .map(|p| lev::clave_de_codigo(&p.descripcion))
            .filter(|c| !c.is_empty())
            .collect();
        v.sort_by(|a, b| crate::json::comparar_como_kotlin(a, b));
        v.dedup();
        v
    }

    /// Las lineas a pintar y listar: las trazadas a mano (con sus puntos que
    /// existan) y las de la union por codigo.
    pub fn lineas(&self) -> Vec<Trazada> {
        let mut v: Vec<Trazada> = self
            .avance
            .lineas_vivas()
            .into_iter()
            .filter_map(|l| {
                let ps: Vec<Punto> = l
                    .puntos
                    .iter()
                    .filter_map(|n| self.punto(n).cloned())
                    .collect();
                (ps.len() >= 2 || self.trazando.as_ref() == Some(&l.id)).then(|| Trazada {
                    id: l.id.clone(),
                    puntos: ps,
                    cerrada: l.cerrada,
                    codigo: None,
                })
            })
            .collect();
        let con_hora: Vec<(Punto, i64)> = self
            .avance
            .vivos()
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.como_punto(i).map(|p| (p, t.cuando)))
            .collect();
        let codigos = self
            .avance
            .ajustes
            .as_ref()
            .map(|a| a.por_codigo.clone())
            .unwrap_or_default();
        v.extend(lev::por_codigo(&self.leido.puntos, &con_hora, &codigos));
        v
    }

    // ------------------------------------------------------------ el perfil

    /// La linea de codigo `id` (a mano o por codigo), con sus puntos.
    pub fn linea(&self, id: &str) -> Option<Trazada> {
        self.lineas().into_iter().find(|l| l.id == id)
    }

    /// Como se mira el perfil de `f`: lo guardado en su linea (a mano) o, si
    /// no es una, lo del archivo.
    pub fn guardado_de(&self, f: Option<&Fuente>) -> Guardado {
        let manual = match f {
            Some(Fuente::DeLinea(id)) => self.avance.lineas.get(id),
            _ => None,
        };
        match manual {
            Some(l) => l.perfil.unwrap_or_default(),
            None => self
                .avance
                .ajustes
                .as_ref()
                .and_then(|a| a.perfil)
                .unwrap_or_default(),
        }
    }

    pub fn guardado_del_perfil(&self) -> Guardado {
        self.guardado_de(self.perfil.as_ref())
    }

    /// El perfil de `f` en el sentido elegido; `None` si no quedan dos
    /// puntos.
    pub fn perfil_de(&self, f: Option<&Fuente>) -> Option<Perfil> {
        let (ps, cerrada) = match f? {
            Fuente::DeLinea(id) => {
                let l = self.linea(id)?;
                (l.puntos, l.cerrada)
            }
            Fuente::DePuntos(n) => (
                n.iter().filter_map(|x| self.punto(x).cloned()).collect(),
                false,
            ),
        };
        if ps.len() < 2 {
            return None;
        }
        let base = perfil::de(&ps, cerrada);
        Some(if self.guardado_de(f).invertido {
            base.invertido()
        } else {
            base
        })
    }

    pub fn perfil_actual(&self) -> Option<Perfil> {
        self.perfil_de(self.perfil.as_ref())
    }

    /// El nombre del perfil: el codigo de la linea o sus puntos
    /// («A1 – A2 – A3»).
    pub fn titulo_de(&self, f: Option<&Fuente>) -> String {
        let l = match f {
            Some(Fuente::DeLinea(id)) => self.linea(id),
            _ => None,
        };
        if let Some(c) = l.as_ref().and_then(|l| l.codigo.clone()) {
            return c;
        }
        let nombres: Vec<String> = match (&l, f) {
            (Some(l), _) => {
                let mut v: Vec<String> = l.puntos.iter().map(|p| p.nombre.clone()).collect();
                if l.cerrada && !v.is_empty() {
                    v.push(v[0].clone());
                }
                v
            }
            (None, Some(Fuente::DePuntos(n))) => n.clone(),
            _ => Vec::new(),
        };
        if nombres.len() <= 6 {
            nombres.join(" – ")
        } else {
            format!(
                "{} … {}",
                nombres[..3].join(" – "),
                nombres[nombres.len() - 2..].join(" – ")
            )
        }
    }

    /// Abre el perfil de `f` (debajo del plano).
    pub fn ver_perfil(&mut self, f: Fuente) {
        self.perfil = Some(f);
        self.eligiendo = None;
        self.linea_elegida = None;
        self.encuadre_perfil.listo = false;
        self.version += 1;
    }

    /// El perfil de la union punto a punto que se ve (la del archivo o la
    /// tocada).
    pub fn ver_perfil_de_la_union(&mut self) -> bool {
        let u = self.unidos();
        if u.len() < 2 {
            return false;
        }
        self.ver_perfil(Fuente::DePuntos(u.into_iter().map(|p| p.nombre).collect()));
        true
    }

    pub fn cerrar_perfil(&mut self) {
        self.perfil = None;
        self.version += 1;
    }

    /// Empieza a elegir puntos para un perfil: los que se toquen, en orden
    /// (sin guardar una linea).
    pub fn empezar_a_elegir(&mut self) {
        if self.trazando.is_some() {
            self.terminar_linea(false);
        }
        self.eligiendo = Some(Vec::new());
        self.perfil = None;
        self.linea_elegida = None;
        self.version += 1;
    }

    pub fn deshacer_elegido(&mut self) {
        if let Some(l) = self.eligiendo.as_mut() {
            l.pop();
        }
        self.version += 1;
    }

    pub fn cancelar_elegir(&mut self) {
        self.eligiendo = None;
        self.version += 1;
    }

    /// «Perfil de estos puntos»: el de los elegidos (de dos o mas).
    pub fn perfil_de_los_elegidos(&mut self) -> bool {
        match self.eligiendo.clone() {
            Some(l) if l.len() >= 2 => {
                self.ver_perfil(Fuente::DePuntos(l));
                true
            }
            _ => false,
        }
    }

    /// Toca la linea `id` del plano (`None`: ninguna): su ficha.
    pub fn elegir_linea(&mut self, id: Option<String>) {
        if id.is_some() {
            self.elegido = None;
        }
        self.linea_elegida = id;
        self.version += 1;
    }

    /// Cambia como se mira el perfil abierto: en su linea (a mano, viaja con
    /// ella) o en los ajustes del archivo.
    pub fn cambiar_perfil(&mut self, cambio: impl FnOnce(Guardado) -> Guardado) {
        let Some(f) = self.perfil.clone() else {
            return;
        };
        let nuevo = cambio(self.guardado_de(Some(&f)));
        self.encuadre_perfil.listo = false;
        let manual = match &f {
            Fuente::DeLinea(id) => self.avance.lineas.get(id).cloned(),
            Fuente::DePuntos(_) => None,
        };
        match manual {
            Some(l) => {
                let l = Linea {
                    perfil: Some(nuevo),
                    cuando: self.ahora(),
                    aparato: self.aparato.clone(),
                    ..l
                };
                let a = std::mem::take(&mut self.avance);
                self.avance = a.con_linea(l);
                self.cambiado();
            }
            None => self.ajustar(|a| Ajustes {
                perfil: Some(nuevo),
                ..a
            }),
        }
    }

    pub fn invertir_perfil(&mut self) {
        self.cambiar_perfil(|g| Guardado {
            invertido: !g.invertido,
            ..g
        });
    }

    pub fn poner_exageracion(&mut self, v: f64) {
        self.cambiar_perfil(|g| Guardado {
            exageracion: v,
            ..g
        });
    }

    pub fn poner_umbrales(&mut self, suave: f64, fuerte: f64) {
        self.cambiar_perfil(|g| Guardado { suave, fuerte, ..g });
    }

    /// Los perfiles para el DXF: los de cada linea (con su sentido y
    /// exageracion) y el abierto si es de unos puntos.
    pub fn perfiles_para_dxf(&self) -> Vec<avance::PerfilEnDxf> {
        let mut fuentes: Vec<Fuente> = self
            .lineas()
            .into_iter()
            .filter(|l| l.puntos.len() >= 2)
            .map(|l| Fuente::DeLinea(l.id))
            .collect();
        if let Some(f @ Fuente::DePuntos(_)) = &self.perfil {
            fuentes.push(f.clone());
        }
        fuentes
            .into_iter()
            .filter_map(|f| {
                let p = self
                    .perfil_de(Some(&f))
                    .filter(|p| p.con_cota().len() >= 2)?;
                let g = self.guardado_de(Some(&f)).exageracion;
                let rango = p.maxima()?.cota()? - p.minima()?.cota()?;
                let exageracion = if g == perfil::AUTO {
                    perfil::exageracion_auto(p.planta(), rango, 4.0, 1.0)
                } else {
                    g
                };
                Some(avance::PerfilEnDxf {
                    titulo: self.titulo_de(Some(&f)),
                    perfil: p,
                    exageracion,
                })
            })
            .collect()
    }

    /// El texto que se copia de un punto: «P1  N 1002.000  E 1003.000  Z 100.000».
    pub fn texto_para_copiar(p: &Punto) -> String {
        let mut s = format!("{}  N {}  E {}", p.nombre, p.texto_norte, p.texto_este);
        if let Some(z) = &p.texto_cota {
            s.push_str(&format!("  Z {z}"));
        }
        if !p.descripcion.is_empty() {
            s.push_str("  ");
            s.push_str(&p.descripcion);
        }
        s
    }

    /// Todos los puntos a la vista.
    pub fn encuadrar(&mut self, margen: f32) {
        let ps = std::mem::take(&mut self.cache_puntos);
        self.encuadre.encuadrar(&ps, margen);
        self.cache_puntos = ps;
        self.version += 1;
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    //! Lo de `ReplanteoEnPantallaTest.kt` que no es la pantalla: marcar, el
    //! contador, los filtros, el angulo desde la estacion, «siguiente que
    //! falta», lo que llega de otro aparato, «N,E» ↔ «E,N», meter puntos
    //! seguidos, unirlos, renombrar, borrar y el replanteo de un punto.
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicI64, Ordering};

    pub(crate) const PUNTOS: &str = "ST1,5000.000,3000.000,250.000,EST\nREF,5000.000,3020.000,250.500,BS\nA1,5010.000,3010.000,251.250,Replanteo\nA2,4990.000,3010.000,249.000,Replanteo\nA3,4990.000,2990.000,250.000,Replanteo\nA4,5010.000,2990.000,250.750,Replanteo\n";

    pub(crate) fn reloj() -> (Arc<AtomicI64>, impl Fn() -> i64 + Send + 'static) {
        let r = Arc::new(AtomicI64::new(1_000));
        let c = r.clone();
        (r, move || c.fetch_add(1, Ordering::SeqCst))
    }

    #[test]
    fn marcar_el_contador_los_filtros_y_lo_que_llega_de_otro_aparato() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        assert_eq!((e.hechos(), e.total()), (0, 4));
        assert_eq!(e.leido.formato.nombre(), "PNEZD");
        assert_eq!(e.estacion().unwrap().nombre, "ST1");
        assert_eq!(e.atras().unwrap().nombre, "REF");
        // Las coordenadas enteras, como vienen.
        let a1 = e.punto("A1").unwrap();
        assert_eq!(
            (a1.texto_norte.as_str(), a1.texto_cota.as_deref()),
            ("5010.000", Some("251.250"))
        );
        e.alternar("A1");
        assert_eq!(e.hechos(), 1);
        assert!(e.por_guardar);
        // Faltan: A1 ya no sale; la estacion tampoco.
        e.filtro = Filtro::Faltan;
        let nombres: Vec<&str> = e.de_la_lista().iter().map(|p| p.nombre.as_str()).collect();
        assert_eq!(nombres, ["A2", "A3", "A4"]);
        // Y se guarda donde viaja.
        let dir =
            std::env::temp_dir().join(format!("pindesk-replanteo-estado-{}", std::process::id()));
        let f = dir.join("anot-x.replanteo.json");
        avance::guardar(&f, &e.avance).unwrap();
        assert!(avance::leer(&f).hecho("A1"));

        // El angulo desde ST1 con REF a 0° (135° − 90°).
        let d =
            cuentas::desde_la_estacion(e.estacion().unwrap(), e.atras(), e.punto("A2").unwrap());
        assert_eq!(cuentas::dms(d.angulo.unwrap(), 0), "45°00'00\"");
        e.tocar(Some("A2"));
        e.marcar("A2", true);
        assert_eq!(e.hechos(), 2);

        // «Siguiente que falta»: el mas cercano al ultimo hecho (A2) es A3.
        assert_eq!(e.siguiente().as_deref(), Some("A3"));
        assert_eq!(e.elegido.as_deref(), Some("A3"));

        // Llega de otro aparato que A4 esta hecho.
        let llega = Avance::default().marcar("A4", true, 999_999, "tab");
        assert!(e.al_llegar(&llega));
        assert_eq!(e.hechos(), 3);
        assert!(!e.al_llegar(&llega), "lo mismo otra vez no cambia nada");

        // «N,E» ↔ «E,N»: se leen al reves y se recuerda.
        e.cambiar_ejes();
        assert_eq!(e.leido.formato.nombre(), "PENZD");
        assert_eq!(e.punto("A1").unwrap().norte, 3010.0);
        assert_eq!(e.avance.ajustes.as_ref().unwrap().ejes, Some(Ejes::EN));
        assert!(e.avance.hecho("A1"), "las marcas siguen");
        // Y al abrirlo otra vez, con el orden guardado.
        let otra = Estado::nuevo(PUNTOS.into(), e.avance.clone(), "pc1", || 0);
        assert_eq!(otra.ejes(), Ejes::EN);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unir_por_toques_y_la_estacion_a_mano() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        e.poner_union(Union::Archivo);
        assert_eq!(e.unidos().len(), 4, "sin la estacion ni el punto atras");
        e.poner_union(Union::Toques);
        for n in ["A1", "A1", "A3"] {
            e.tocar(Some(n));
        }
        let n: Vec<String> = e.unidos().into_iter().map(|p| p.nombre).collect();
        assert_eq!(n, ["A1", "A3"], "el mismo dos veces seguidas no se repite");
        e.borrar_trazo();
        assert!(e.unidos().is_empty());
        e.poner_estacion(Some("A4".into()));
        assert_eq!(e.estacion().unwrap().nombre, "A4");
        assert_eq!(e.total(), 4, "ST1 cuenta, A4 no");
        e.poner_atras(None, false);
        assert!(e.atras().is_none(), "ninguno a proposito");
        e.poner_atras(None, true);
        assert_eq!(e.atras().unwrap().nombre, "REF");
    }

    #[test]
    fn un_levantamiento_nuevo_meter_puntos_unirlos_y_medir_la_linea() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "pc1", ahora);
        assert!(e.puntos().is_empty());
        assert_eq!(e.nombre_siguiente(), "L1");
        let t = e
            .guardar_tomado(
                "L1",
                "1000.000",
                "2000.000",
                Some("10.5"),
                "BORDE",
                None,
                None,
            )
            .unwrap();
        assert_eq!(t.cota.as_deref(), Some("10.5"));
        assert_eq!(e.nombre_siguiente(), "L2");
        assert_eq!(e.codigos_recientes(8), ["BORDE"]);
        e.guardar_tomado("L2", "1000.000", "2010.000", Some(""), "BORDE", None, None)
            .unwrap();
        e.guardar_tomado("L3", "1005,000", "2010.000", None, "BORDE", None, None)
            .unwrap();
        assert!(
            e.guardar_tomado("L3", "1", "2", None, "", None, None)
                .is_none(),
            "ese nombre ya esta"
        );
        assert!(
            e.guardar_tomado("L4", "mal", "2", None, "", None, None)
                .is_none()
        );
        assert_eq!(
            e.tomados()
                .iter()
                .map(|p| p.nombre.as_str())
                .collect::<Vec<_>>(),
            ["L1", "L2", "L3"]
        );
        assert!(e.tomados().iter().all(|p| p.tomado));
        assert_eq!(e.cuantos(Filtro::Tomados), 3);
        assert_eq!(e.punto("L3").unwrap().texto_norte, "1005.000");

        // Una linea tocando L1, L2, L3, cerrada: 10 + 5 + √125 y 25 m².
        e.empezar_linea();
        for n in ["L1", "L2", "L3"] {
            e.tocar(Some(n));
        }
        e.terminar_linea(true);
        let l = e.lineas().into_iter().next().unwrap();
        assert!(l.cerrada);
        assert!((l.largo() - (15.0 + 125f64.sqrt())).abs() < 1e-9);
        assert!((l.area() - 25.0).abs() < 1e-9);
        // Unir por codigo da otra igual.
        e.poner_por_codigo("borde ", true, false);
        assert_eq!(e.lineas().len(), 2);
        assert_eq!(e.codigos(), ["BORDE"]);

        // Editar: renombrar L3 a L9, y la linea sigue con el.
        let id = e.tomado("L3").unwrap().id.clone();
        e.guardar_tomado("L9", "1005.000", "2010.000", None, "BORDE", None, Some(&id))
            .unwrap();
        assert!(e.tomado("L9").is_some() && e.tomado("L3").is_none());
        assert_eq!(e.avance.lineas_vivas()[0].puntos, ["L1", "L2", "L9"]);
        // Borrar: queda la marca, que viaja.
        e.elegido = Some("L9".into());
        e.borrar_tomado("L9");
        assert!(e.tomado("L9").is_none());
        assert!(e.elegido.is_none());
        assert!(
            e.avance
                .tomados
                .values()
                .any(|t| t.nombre == "L9" && t.borrado)
        );
        // Una linea de menos de dos puntos no se queda.
        e.empezar_linea();
        e.tocar(Some("L1"));
        e.terminar_linea(false);
        assert_eq!(e.avance.lineas_vivas().len(), 1);
    }

    #[test]
    fn la_ventana_sobre_el_plano_y_los_puntos_cercanos() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        e.encuadre.ancho = 800.0;
        e.encuadre.alto = 600.0;
        e.encuadrar(80.0);
        assert!(e.encuadre.listo);
        let (x, y) = e.encuadre.de_punto(e.punto("A2").unwrap());
        assert!((0.0..800.0).contains(&x) && (0.0..600.0).contains(&y));
        assert_eq!(
            e.encuadre
                .cercano(e.puntos(), x + 3.0, y, 20.0)
                .unwrap()
                .nombre,
            "A2"
        );
        assert!(
            e.encuadre
                .cercano(e.puntos(), x + 300.0, y + 300.0, 20.0)
                .is_none()
        );
        // Acercar deja quieto el sitio del raton.
        let antes = e.encuadre.a_terreno(100.0, 100.0);
        e.encuadre.acercar(2.0, (100.0, 100.0));
        let despues = e.encuadre.a_terreno(100.0, 100.0);
        assert!((antes.0 - despues.0).abs() < 1e-9 && (antes.1 - despues.1).abs() < 1e-9);
        assert_eq!(
            Estado::texto_para_copiar(e.punto("A1").unwrap()),
            "A1  N 5010.000  E 3010.000  Z 251.250  Replanteo"
        );
    }

    /// Lo de `ReplanteoEnPantallaTest.kt` (Android 0.239) que no es la
    /// pantalla: el perfil de una linea tocada en el plano y el de unos
    /// puntos elegidos, con sus pendientes, lo que se guarda y viaja.
    #[test]
    fn el_perfil_de_una_linea_tocada_y_el_de_unos_puntos_elegidos() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        e.encuadre.ancho = 800.0;
        e.encuadre.alto = 600.0;
        e.encuadrar(80.0);
        // Una linea A1 → A2 → A3: baja 2.25 m en 20 m (−11.25 %) y sube 1 m
        // en 20 m (+5 %).
        e.empezar_linea();
        for n in ["A1", "A2", "A3"] {
            e.tocar(Some(n));
        }
        e.terminar_linea(false);
        let l = e.lineas().into_iter().next().unwrap();
        e.elegido = None;
        // Tocar la linea en el plano (a media distancia entre A1 y A2, donde
        // no hay ningun punto): es ella.
        let (x1, y1) = e.encuadre.de_punto(e.punto("A1").unwrap());
        let (x2, y2) = e.encuadre.de_punto(e.punto("A2").unwrap());
        let medio = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        assert!(
            e.encuadre
                .cercano(e.puntos(), medio.0, medio.1, 14.0)
                .is_none()
        );
        let lineas = e.lineas();
        let tocada = e
            .encuadre
            .linea_cercana(&lineas, medio.0, medio.1, 22.0)
            .map(|l| l.id.clone());
        assert_eq!(tocada.as_deref(), Some(l.id.as_str()));
        // Caso negativo: lejos de toda linea, ninguna.
        assert!(e.encuadre.linea_cercana(&lineas, 5.0, 5.0, 22.0).is_none());
        e.elegir_linea(tocada);
        assert_eq!(e.linea_elegida.as_deref(), Some(l.id.as_str()));
        let tramos: Vec<String> = l
            .perfil()
            .tramos
            .iter()
            .map(|t| perfil::texto_de_tramo(t, 3, "sin Z", "vertical"))
            .collect();
        assert!(
            tramos[0].starts_with("A1 → A2 · 20.000 m · 180°00'00\"")
                && tramos[0].ends_with("-11.25 %"),
            "{tramos:?}"
        );
        assert!(tramos[1].starts_with("A2 → A3") && tramos[1].ends_with("+5.00 %"));

        // «Ver perfil»: con el sentido, la media y lo largo en planta.
        e.ver_perfil(Fuente::DeLinea(l.id.clone()));
        assert!(e.linea_elegida.is_none());
        let p = e.perfil_actual().unwrap();
        assert_eq!(perfil::sentido(&p), "A1 → A3");
        assert_eq!(
            perfil::texto_de_pendiente(p.media().unwrap(), 2),
            perfil::texto_de_pendiente(-1.25 / 40.0 * 100.0, 2)
        );
        assert_eq!(cuentas::metros(p.planta(), 3), "40.000");
        assert_eq!(e.guardado_del_perfil().exageracion, perfil::AUTO);

        // 5×: se guarda en la linea (y viaja).
        e.por_guardar = false;
        e.poner_exageracion(5.0);
        assert!(e.por_guardar);
        assert_eq!(e.avance.lineas[&l.id].perfil.unwrap().exageracion, 5.0);
        assert!(!e.encuadre_perfil.listo, "se rehace el encuadre");
        let viaja = avance::de_texto(&avance::a_texto(&e.avance, None)).unwrap();
        assert_eq!(viaja.lineas[&l.id].perfil.unwrap().exageracion, 5.0);

        // Invertir el sentido: de A3 a A1, y los signos al reves.
        e.invertir_perfil();
        let p = e.perfil_actual().unwrap();
        assert_eq!(perfil::sentido(&p), "A3 → A1");
        let ultimo = perfil::texto_de_tramo(&p.tramos[1], 3, "sin Z", "vertical");
        assert!(
            ultimo.starts_with("A2 → A1") && ultimo.ends_with("+11.25 %"),
            "{ultimo}"
        );
        assert!(e.avance.lineas[&l.id].perfil.unwrap().invertido);

        // Tocar un punto en el perfil lo elige.
        e.encuadre_perfil.ancho = 900.0;
        e.encuadre_perfil.alto = 300.0;
        let g = e.guardado_del_perfil();
        e.encuadre_perfil
            .encuadrar(&p, g.exageracion, [60.0, 40.0, 20.0, 30.0]);
        let a2 = p.vertices.iter().find(|v| v.punto.nombre == "A2").unwrap();
        let (sx, sy) = (
            e.encuadre_perfil.x(a2.progresiva),
            e.encuadre_perfil.y(a2.cota().unwrap()),
        );
        let n = e
            .encuadre_perfil
            .cercano(&p, sx, sy, 28.0)
            .map(|v| v.punto.nombre.clone());
        e.elegido = n;
        assert_eq!(e.elegido.as_deref(), Some("A2"));

        // Unos puntos elegidos en orden, sin guardar una linea: A4 → A1 → ST1.
        e.cerrar_perfil();
        assert!(e.perfil.is_none());
        e.empezar_a_elegir();
        for n in ["A4", "A1", "A1", "ST1"] {
            e.tocar(Some(n));
        }
        assert_eq!(e.eligiendo.as_deref().unwrap(), ["A4", "A1", "ST1"]);
        assert_eq!(
            e.titulo_de(Some(&Fuente::DePuntos(e.eligiendo.clone().unwrap()))),
            "A4 – A1 – ST1"
        );
        e.deshacer_elegido();
        assert_eq!(e.eligiendo.as_deref().unwrap(), ["A4", "A1"]);
        e.tocar(Some("ST1"));
        assert!(e.perfil_de_los_elegidos());
        assert!(e.eligiendo.is_none());
        assert_eq!(
            e.perfil,
            Some(Fuente::DePuntos(vec![
                "A4".into(),
                "A1".into(),
                "ST1".into()
            ]))
        );
        assert_eq!(e.avance.lineas_vivas().len(), 1, "ni una linea nueva");
        // A4 → A1: 20 m, +0.5 m (+2.50 %); A1 → ST1: √200 m, −1.25 m.
        let p = e.perfil_actual().unwrap();
        let t0 = perfil::texto_de_tramo(&p.tramos[0], 3, "sin Z", "vertical");
        assert!(
            t0.starts_with("A4 → A1 · 20.000 m") && t0.ends_with("+2.50 %"),
            "{t0}"
        );
        let t1 = perfil::texto_de_tramo(&p.tramos[1], 3, "sin Z", "vertical");
        assert!(
            t1.starts_with("A1 → ST1")
                && t1.ends_with(&perfil::texto_de_pendiente(
                    -1.25 / 200f64.sqrt() * 100.0,
                    2
                )),
            "{t1}"
        );
        // Lo de unos puntos se guarda en los ajustes del archivo.
        e.poner_umbrales(3.0, 8.0);
        let aj = e.avance.ajustes.as_ref().unwrap().perfil.unwrap();
        assert_eq!((aj.suave, aj.fuerte), (3.0, 8.0));
        assert!(e.avance.lineas[&l.id].perfil.unwrap().suave == perfil::SUAVE);

        // Los perfiles para el DXF: el de la linea y el de los puntos.
        let dxf = e.perfiles_para_dxf();
        assert_eq!(dxf.len(), 2);
        assert_eq!(dxf[0].titulo, "A1 – A2 – A3");
        assert_eq!(dxf[0].exageracion, 5.0);
        assert_eq!(dxf[1].titulo, "A4 – A1 – ST1");
        assert!(dxf[1].exageracion >= 1.0);

        // La union punto a punto tambien tiene su perfil.
        e.cancelar_elegir();
        e.poner_union(Union::Archivo);
        assert!(e.ver_perfil_de_la_union());
        assert_eq!(e.perfil_actual().unwrap().vertices.len(), 4);
        // Caso negativo: sin union, no.
        e.poner_union(Union::Ninguna);
        e.cerrar_perfil();
        assert!(!e.ver_perfil_de_la_union());
        assert!(e.perfil.is_none());
    }
}
