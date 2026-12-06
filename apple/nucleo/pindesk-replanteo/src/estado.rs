//! **Lo que pasa en la ventana de replanteo, sin la ventana** (Android
//! 0.238, `EstadoDelReplanteo.kt`): los puntos leidos, el avance (hecho o
//! pendiente, la estacion, la union...), el punto elegido, la lista y su
//! filtro, la malla, el encuadre del plano y el levantamiento. Cada cambio
//! del avance hecho aqui deja [`Estado::por_guardar`] puesto: la ventana lo
//! guarda (y asi viaja).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use pindesk_geom::civil::Sistema;

use crate::avance::{self, Ajustes, Avance, NINGUNO, Union};
use crate::conjunto;
use crate::cuentas;
use crate::filtro::{self, Categorias};
use crate::levantamiento::{self as lev, Linea, Tomado, Trazada};
use crate::leyenda::{self, Leyenda};
use crate::medida::{self, Medida};
use crate::papel;
use crate::perfil::{self, Guardado, Perfil};
use crate::puntos::{self, Ejes, Leido, Punto};
use crate::reglas::{self, Estilo, Juego, Tipo};
use crate::seccion::{self, Proyectado, Seccion};
use crate::tres_d::Camara;
use crate::vereda::{self, Parametros, Resultado};

/// **Lo que se ve** (Android 0.256): la planta (2D), los puntos en 3D o el
/// perfil por una seccion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vista {
    Plano,
    TresD,
    Perfil,
}

/// Las etiquetas del plano: el nombre, con el codigo, con el codigo y la
/// cota, o ninguna (Android 0.255).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotulo {
    Nombre,
    Codigo,
    Todo,
    Ninguna,
}

impl Rotulo {
    pub fn siguiente(self) -> Rotulo {
        match self {
            Rotulo::Nombre => Rotulo::Codigo,
            Rotulo::Codigo => Rotulo::Todo,
            Rotulo::Todo => Rotulo::Ninguna,
            Rotulo::Ninguna => Rotulo::Nombre,
        }
    }
}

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

    /// Todos los puntos a la vista, con `margen` pixeles alrededor; sin los
    /// pocos que queden sueltos muy lejos, que dejarian el resto diminuto en
    /// un rincon (Android 0.255, [`conjunto`]).
    pub fn encuadrar(&mut self, puntos: &[Punto], margen: f32) {
        if puntos.is_empty() || self.ancho <= 0.0 || self.alto <= 0.0 {
            return;
        }
        let Some([e0, n0, e1, n1]) = conjunto::caja(puntos, false) else {
            return;
        };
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
        self.cercano_si(puntos, x, y, radio, |_| true)
    }

    /// Como [`Encuadre::cercano`], solo entre los que `vale` (los que se
    /// ven con el filtro por categoria).
    pub fn cercano_si<'a>(
        &self,
        puntos: &'a [Punto],
        x: f32,
        y: f32,
        radio: f32,
        vale: impl Fn(&Punto) -> bool,
    ) -> Option<&'a Punto> {
        let mut mejor: Option<(&Punto, f32)> = None;
        for p in puntos.iter().filter(|p| vale(p)) {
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

/// Cuantos pasos se pueden deshacer como mucho.
const PASOS: usize = 50;

/// Lo que paso al añadir puntos de golpe: cuantos entraron, cuantos ya
/// estaban igual y cuantos cambiaron de nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Anadidos {
    pub nuevos: usize,
    pub repetidos: usize,
    pub renombrados: usize,
}

/// Una seccion, su banda y los puntos proyectados en ella.
type Proyeccion = (Seccion, Option<f64>, Vec<Proyectado>);

/// **Lo que se calcula de los puntos y el avance, para no repetirlo**
/// (nov-2026, el dueño: «el visor de los puntos del levantamiento se ve muy
/// lagueado»; Android efc91b27). El plano pregunta en cada fotograma, y por
/// cada punto, por la estacion, el punto atras, la leyenda, el estilo, las
/// cotas extremas y las lineas, y cada pregunta recorria todos los puntos
/// (la estacion, partiendo y limpiando la descripcion de cada uno): O(n²)
/// por fotograma, 2,4 s con 1000 puntos y casi un minuto con 5000. Aqui se
/// rehace en cada cambio ([`Estado::rehacer`], que es por donde pasa todo
/// cambio de los puntos o del avance) y las preguntas son O(1). Lo mismo que
/// antes lo fijan las pruebas de `rendimiento` frente a lo calculado de
/// nuevo.
#[derive(Default)]
struct Derivados {
    /// El primero con cada nombre (lo que daba `find` por el nombre).
    por_nombre: HashMap<String, usize>,
    estacion: Option<usize>,
    atras: Option<usize>,
    rango_de_cotas: Option<(f64, f64)>,
    /// La caja de lo que se encuadra (`conjunto::caja` sin todo).
    caja: Option<[f64; 4]>,
    /// Los del archivo que repiten nombre (`Leido::repetidos`).
    repetidos: usize,
    /// De cada punto, su entrada de la leyenda y su estilo por las reglas.
    entradas: Vec<Option<usize>>,
    estilos: Vec<Estilo>,
    lineas: Vec<Trazada>,
    /// Cuantos pasan cada [`Filtro`] (en el orden de [`Filtro::TODOS`]), y
    /// el total y los hechos del contador.
    cuantos: [usize; 4],
    total: usize,
    hechos: usize,
    /// Los proyectados de la ultima seccion y banda que se pidieron.
    proyectados: RefCell<Option<Proyeccion>>,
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
    /// La linea del archivo del elegido: dos puntos pueden llamarse igual
    /// (una estacion observada dos veces) y la ficha es la del tocado.
    pub elegido_en_linea: Option<i64>,
    /// La malla: `None`, sin malla; `Some(0.0)`, automatica; si no, el paso.
    pub malla: Option<f64>,
    /// La linea que se esta trazando (su codigo).
    pub trazando: Option<String>,
    pub editando: Option<Editando>,
    /// Lo que se puede deshacer de los tomados (Android 0.257): cada paso,
    /// los que cambio (su codigo y como estaban antes; `None`, no estaban).
    pasos: Vec<Vec<(String, Option<Tomado>)>>,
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

    // ---- el visor de puntos v2 (Android 0.255 y 0.256)
    /// Que significa cada codigo (las de vereda para este archivo).
    pub juego: Juego,
    /// La leyenda de los codigos de todos los puntos.
    pub leyenda: Leyenda,
    /// Los parametros de diseño de la revision.
    pub parametros: Parametros,
    /// La revision con las reglas de vereda (se rehace si cambian los
    /// puntos o los parametros).
    pub analisis: Resultado,
    pub vista: Vista,
    pub rotulo: Rotulo,
    /// Si se ve la leyenda (`None`: plegada de partida).
    pub leyenda_visible: Option<bool>,
    /// Las etiquetas que no caben a este zoom (las cuenta el plano).
    pub etiquetas_ocultas: usize,
    /// Midiendo: cada clic se añade a la cadena `medidos`.
    pub midiendo: bool,
    pub medidos: Vec<Punto>,
    /// En la planta, los puntos del color de su cota.
    pub color_por_cota: bool,
    pub camara: Camara,
    pub exageracion_3d: f64,
    pub exageracion_perfil: f64,
    /// La seccion del perfil (`None`: de oeste a este por el centro).
    pub seccion: Option<Seccion>,
    /// El ancho de la banda del perfil (`None`: todos).
    pub banda: Option<f64>,
    pub encuadre_corte: seccion::Encuadre,
    pub corte_listo: bool,
    /// Trazando la seccion en la planta: el primer clic (este, norte).
    pub trazando_seccion: bool,
    pub inicio_de_seccion: Option<(f64, f64)>,
    /// **El filtro por categoria** (Android 0.260, [`filtro`]): las claves
    /// de la leyenda que se ven; `None`, sin filtro. Se recuerda por archivo.
    pub filtro_categorias: Categorias,
    /// Si el filtro cambio y hay que recordarlo (lo guarda la ventana).
    pub filtro_por_guardar: bool,
    /// Lo calculado de todo lo de arriba ([`Derivados`]).
    hecho: Derivados,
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
            pasos: Vec::new(),
            encuadre: Encuadre::default(),
            perfil: None,
            eligiendo: None,
            linea_elegida: None,
            encuadre_perfil: perfil::Encuadre::default(),
            cache_puntos: Vec::new(),
            elegido_en_linea: None,
            juego: reglas::predeterminadas(),
            leyenda: leyenda::predeterminada(&[]),
            parametros: Parametros::default(),
            analisis: Resultado::default(),
            vista: Vista::Plano,
            rotulo: Rotulo::Nombre,
            leyenda_visible: None,
            etiquetas_ocultas: 0,
            midiendo: false,
            medidos: Vec::new(),
            color_por_cota: false,
            camara: Camara::default(),
            exageracion_3d: 2.0,
            exageracion_perfil: 2.0,
            seccion: None,
            banda: None,
            encuadre_corte: seccion::Encuadre::default(),
            corte_listo: false,
            trazando_seccion: false,
            inicio_de_seccion: None,
            filtro_categorias: None,
            filtro_por_guardar: false,
            hecho: Derivados::default(),
        };
        e.rehacer_reglas();
        e.rehacer();
        e
    }

    fn ahora(&self) -> i64 {
        (self.ahora)()
    }

    fn rehacer(&mut self) {
        let mut v = self.leido.puntos.clone();
        v.extend(self.tomados());
        let iguales = v == self.cache_puntos;
        self.cache_puntos = v;
        self.version += 1;
        // Las reglas, la leyenda y la revision solo si cambiaron los puntos
        // (marcar uno hecho no las toca).
        if !iguales {
            self.rehacer_de_los_puntos();
            self.rehacer_reglas();
        }
        // La estacion, el punto atras y las lineas dependen tambien del
        // avance (los ajustes, las lineas a mano, la que se traza).
        self.rehacer_papeles();
        self.rehacer_lineas();
        self.rehacer_cuentas();
        self.hecho.proyectados.replace(None);
    }

    /// Lo que solo sale de los puntos: por nombre, las cotas y la caja.
    fn rehacer_de_los_puntos(&mut self) {
        let mut por_nombre = HashMap::with_capacity(self.cache_puntos.len());
        for (i, p) in self.cache_puntos.iter().enumerate() {
            por_nombre.entry(p.nombre.clone()).or_insert(i);
        }
        self.hecho.por_nombre = por_nombre;
        self.hecho.rango_de_cotas = self.rango_de_cotas_sin_recordar();
        self.hecho.caja = conjunto::caja(&self.cache_puntos, false);
        self.hecho.repetidos = self.leido.repetidos();
    }

    /// Cuantos del archivo repiten nombre (`Leido::repetidos`), recordado: el
    /// pie lo dice en cada fotograma.
    pub fn repetidos(&self) -> usize {
        self.hecho.repetidos
    }

    /// Las reglas del archivo, la leyenda y la revision, de nuevo.
    fn rehacer_reglas(&mut self) {
        self.juego = reglas::para_archivo(&self.leido.puntos);
        self.leyenda = leyenda::de(&self.cache_puntos, &self.juego);
        // La entrada y el estilo de cada punto (sus reglas dependen de la
        // clave y del punto, no del avance).
        let (entradas, estilos) = self
            .cache_puntos
            .iter()
            .map(|p| {
                let k = leyenda::clave(&p.descripcion);
                (self.leyenda.posicion(&k), self.juego.estilo(&k, p))
            })
            .unzip();
        self.hecho.entradas = entradas;
        self.hecho.estilos = estilos;
        self.rehacer_analisis();
    }

    fn rehacer_analisis(&mut self) {
        self.analisis = vereda::analizar(
            &self.cache_puntos,
            &self.juego,
            &self.parametros,
            self.decimales(),
        );
        self.corte_listo = false;
        // Los bordes de la revision son lineas.
        self.rehacer_lineas();
    }

    /// La estacion y el punto atras (los ajustes o lo que dicen los puntos).
    fn rehacer_papeles(&mut self) {
        self.hecho.estacion = self.estacion_sin_recordar().and_then(|p| self.indice(p));
        self.hecho.atras = self.atras_sin_recordar().and_then(|p| self.indice(p));
    }

    fn rehacer_lineas(&mut self) {
        self.hecho.lineas = self.lineas_sin_recordar();
    }

    /// El contador y lo que pasa cada filtro de la lista.
    fn rehacer_cuentas(&mut self) {
        let mut cuantos = [0; 4];
        for (k, f) in Filtro::TODOS.into_iter().enumerate() {
            cuantos[k] = self.cuantos_sin_recordar(f);
        }
        self.hecho.cuantos = cuantos;
        self.hecho.total = self.cache_puntos.iter().filter(|p| self.cuenta(p)).count();
        self.hecho.hechos = self
            .cache_puntos
            .iter()
            .filter(|p| self.cuenta(p) && self.avance.hecho(&p.nombre))
            .count();
    }

    /// **Que lo recordado es lo que se calcularia de nuevo** (las pruebas de
    /// `rendimiento`, tras cada cambio): la estacion, el punto atras, las
    /// cuentas, las lineas, las cotas, y de cada punto el filtro, el estilo,
    /// el color y su nombre.
    #[cfg(test)]
    pub(crate) fn comprobar_lo_recordado(&self) {
        assert_eq!(self.estacion(), self.estacion_sin_recordar());
        assert_eq!(self.atras(), self.atras_sin_recordar());
        assert_eq!(self.lineas(), self.lineas_sin_recordar().as_slice());
        assert_eq!(self.rango_de_cotas(), self.rango_de_cotas_sin_recordar());
        assert_eq!(self.repetidos(), self.leido.repetidos());
        assert_eq!(
            self.caja_de_los_puntos(),
            conjunto::caja(&self.cache_puntos, false)
        );
        for f in Filtro::TODOS {
            assert_eq!(self.cuantos(f), self.cuantos_sin_recordar(f));
        }
        let cuenta = |p: &Punto| {
            !p.tomado
                && Some(p) != self.estacion_sin_recordar()
                && Some(p) != self.atras_sin_recordar()
        };
        assert_eq!(
            self.total(),
            self.cache_puntos.iter().filter(|p| cuenta(p)).count()
        );
        assert_eq!(
            self.hechos(),
            self.cache_puntos
                .iter()
                .filter(|p| cuenta(p) && self.avance.hecho(&p.nombre))
                .count()
        );
        for p in &self.cache_puntos {
            let copia = p.clone();
            assert_eq!(self.se_ve(p), filtro::dentro(&self.filtro_categorias, p));
            assert_eq!(
                self.se_ve(&copia),
                filtro::dentro(&self.filtro_categorias, p)
            );
            assert_eq!(self.estilo(p), self.leyenda.estilo(p));
            assert_eq!(self.estilo(&copia), self.leyenda.estilo(p));
            assert_eq!(self.color_de_paleta(p), self.leyenda.color(p));
            assert_eq!(
                self.punto(&p.nombre),
                self.cache_puntos.iter().find(|x| x.nombre == p.nombre)
            );
        }
        assert_eq!(
            self.seccion_por_defecto(),
            match conjunto::caja(&self.cache_puntos, false) {
                Some(c) => Seccion::nueva((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0, 90.0),
                None => Seccion::nueva(0.0, 0.0, 90.0),
            }
        );
        assert_eq!(
            self.proyectados(),
            seccion::proyectar(&self.cache_puntos, &self.seccion_actual(), self.banda)
        );
    }

    /// Donde esta `p` en [`Estado::puntos`], si es uno de ellos (el mismo,
    /// no una copia): es lo que deja mirar lo recordado de un punto sin
    /// buscarlo.
    fn indice(&self, p: &Punto) -> Option<usize> {
        let base = self.cache_puntos.as_ptr() as usize;
        let tam = std::mem::size_of::<Punto>().max(1);
        let i = (std::ptr::from_ref(p) as usize).checked_sub(base)? / tam;
        (i < self.cache_puntos.len() && std::ptr::eq(&self.cache_puntos[i], p)).then_some(i)
    }

    /// Pone los parametros de diseño y rehace la revision.
    pub fn poner_parametros(&mut self, p: Parametros) {
        self.parametros = p;
        self.rehacer_analisis();
        self.version += 1;
    }

    /// El tipo de `p` por las reglas.
    pub fn tipo(&self, p: &Punto) -> Option<Tipo> {
        self.juego.tipo(p)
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

    /// El primero que se llama `nombre`.
    pub fn punto(&self, nombre: &str) -> Option<&Punto> {
        self.hecho
            .por_nombre
            .get(nombre)
            .map(|&i| &self.cache_puntos[i])
    }

    /// El elegido: el de su linea si se toco uno concreto; si no, el
    /// primero con su nombre.
    pub fn punto_elegido(&self) -> Option<&Punto> {
        let n = self.elegido.as_deref()?;
        self.elegido_en_linea
            .and_then(|l| {
                self.cache_puntos
                    .iter()
                    .find(|p| p.nombre == n && p.linea == l)
            })
            .or_else(|| self.punto(n))
    }

    /// Cuantos puntos se llaman como `p` (el incluido).
    pub fn con_su_nombre(&self, p: &Punto) -> usize {
        self.cache_puntos
            .iter()
            .filter(|x| x.nombre == p.nombre)
            .count()
    }

    /// **Tocar un punto concreto** (con su linea): como [`Estado::tocar`],
    /// y la ficha es la suya aunque otro se llame igual.
    pub fn tocar_punto(&mut self, p: Option<&Punto>) {
        let linea = p.map(|p| p.linea);
        let nombre = p.map(|p| p.nombre.clone());
        self.tocar(nombre.as_deref());
        self.elegido_en_linea = linea;
    }

    /// La estacion: la elegida a mano o, si no, la que dice su descripcion.
    pub fn estacion(&self) -> Option<&Punto> {
        self.hecho.estacion.map(|i| &self.cache_puntos[i])
    }

    fn estacion_sin_recordar(&self) -> Option<&Punto> {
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
        self.hecho.atras.map(|i| &self.cache_puntos[i])
    }

    fn atras_sin_recordar(&self) -> Option<&Punto> {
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
        self.hecho.total
    }

    pub fn hechos(&self) -> usize {
        self.hecho.hechos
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

    /// El sistema elegido para este archivo (`Some(None)`: «sin sistema» a
    /// proposito; `None`: no se eligio, y se puede deducir:
    /// [`crate::zona`]).
    pub fn sistema_elegido(&self) -> Option<Option<Sistema>> {
        let s = self.avance.ajustes.as_ref()?.sistema.as_deref()?;
        Some(match s {
            NINGUNO => None,
            s => Sistema::de_id(s, None).or(self.leido.sistema),
        })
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
        self.elegido_en_linea = None;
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
        Filtro::TODOS
            .iter()
            .position(|x| *x == f)
            .map_or_else(|| self.cuantos_sin_recordar(f), |k| self.hecho.cuantos[k])
    }

    fn cuantos_sin_recordar(&self, f: Filtro) -> usize {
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
        // Como estaba, para deshacer (`None`: es nuevo).
        let para_deshacer = antes.clone();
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
        self.recordar(vec![(t.id.clone(), para_deshacer)]);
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
        self.recordar(vec![(t.id.clone(), Some(t.clone()))]);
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

    // ---------------------------- añadir de golpe y deshacer (Android 0.257)

    fn recordar(&mut self, cambios: Vec<(String, Option<Tomado>)>) {
        if cambios.is_empty() {
            return;
        }
        self.pasos.push(cambios);
        if self.pasos.len() > PASOS {
            self.pasos.remove(0);
        }
    }

    /// Cuantos pasos se pueden deshacer.
    pub fn deshacibles(&self) -> usize {
        self.pasos.len()
    }

    /// **Añade `ps` como puntos tomados**, de una vez (un solo paso de
    /// deshacer), en su orden (el de un archivo de la estacion total,
    /// [`crate::estacion_total`]). Un nombre que ya esta con las mismas
    /// cifras no se repite; con otras, se le pone `-2`, `-3`...
    pub fn anadir_tomados(&mut self, ps: &[Punto]) -> Anadidos {
        let mut usados: std::collections::HashMap<String, Punto> = self
            .cache_puntos
            .iter()
            .map(|p| (p.nombre.clone(), p.clone()))
            .collect();
        // Todos a la misma hora y con codigos que se ordenan como el
        // archivo: asi salen en su orden ([`Avance::vivos`]).
        let t0 = self.ahora();
        let prefijo: String = lev::nuevo_id().chars().take(6).collect();
        let mut nuevos: Vec<Tomado> = Vec::new();
        let mut r = Anadidos::default();
        for p in ps {
            let igual = usados.get(&p.nombre);
            if igual.is_some_and(|i| {
                i.texto_norte == p.texto_norte
                    && i.texto_este == p.texto_este
                    && i.texto_cota == p.texto_cota
            }) {
                r.repetidos += 1;
                continue;
            }
            let mut nombre = p.nombre.clone();
            if igual.is_some() {
                let mut k = 2;
                while usados.contains_key(&format!("{nombre}-{k}")) {
                    k += 1;
                }
                nombre = format!("{nombre}-{k}");
                r.renombrados += 1;
            }
            nuevos.push(Tomado {
                id: format!("{prefijo}{:06x}", nuevos.len()),
                nombre: nombre.clone(),
                norte: p.texto_norte.clone(),
                este: p.texto_este.clone(),
                cota: p.texto_cota.clone(),
                codigo: p.descripcion.trim().to_string(),
                de: None,
                cuando: t0,
                aparato: self.aparato.clone(),
                borrado: false,
            });
            usados.insert(
                nombre.clone(),
                Punto {
                    nombre,
                    ..p.clone()
                },
            );
        }
        r.nuevos = nuevos.len();
        if !nuevos.is_empty() {
            self.recordar(nuevos.iter().map(|t| (t.id.clone(), None)).collect());
            for t in nuevos {
                self.avance.tomados.insert(t.id.clone(), t);
            }
            self.cambiado();
        }
        r
    }

    /// **Deshace** el ultimo cambio de los tomados (añadir, editar, borrar o
    /// importar). `false` si no hay nada.
    pub fn deshacer(&mut self) -> bool {
        let Some(paso) = self.pasos.pop() else {
            return false;
        };
        let t = self.ahora();
        for (id, antes) in paso {
            let Some(ahora_es) = self.avance.tomados.get(&id).cloned() else {
                continue;
            };
            let vuelto = match antes {
                None => Tomado {
                    borrado: true,
                    cuando: t,
                    aparato: self.aparato.clone(),
                    ..ahora_es
                },
                Some(a) => Tomado {
                    cuando: t,
                    aparato: self.aparato.clone(),
                    ..a
                },
            };
            self.avance.tomados.insert(id, vuelto);
        }
        self.cambiado();
        if self
            .elegido
            .as_deref()
            .is_some_and(|n| self.punto(n).is_none())
        {
            self.elegido = None;
        }
        true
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

    /// Abre la ventana para meter un punto nuevo (Android `meterPunto`):
    /// el nombre, el este, el norte, la cota y la categoria.
    pub fn meter_punto(&mut self) {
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
    pub fn lineas(&self) -> &[Trazada] {
        &self.hecho.lineas
    }

    fn lineas_sin_recordar(&self) -> Vec<Trazada> {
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
        // Las que piden las reglas de los codigos (fachadas, muros, lotes,
        // el eje) y los bordes de cada lado (Android 0.256).
        for l in reglas::lineas(&self.leido.puntos, &self.juego) {
            let puntos: Vec<Punto> = l
                .indices
                .iter()
                .map(|&i| self.leido.puntos[i].clone())
                .collect();
            let codigo = Some(leyenda::clave(&puntos[0].descripcion));
            v.push(Trazada {
                id: format!("regla-{}", l.clave),
                puntos,
                cerrada: l.cerrada,
                codigo,
            });
        }
        // Los bordes, solo con eje (ordenados por su progresiva); sin eje
        // serian los BC en el orden del archivo, como «unir por codigo».
        for (lado, ps) in &self.analisis.bordes {
            if ps.len() >= 2 && !self.analisis.eje.is_empty() {
                v.push(Trazada {
                    id: format!("borde-{lado:?}"),
                    codigo: Some(leyenda::clave(&ps[0].descripcion)),
                    puntos: ps.clone(),
                    cerrada: false,
                });
            }
        }
        v
    }

    // ------------------------------------------------------------ el perfil

    /// La linea de codigo `id` (a mano o por codigo), con sus puntos.
    pub fn linea(&self, id: &str) -> Option<Trazada> {
        self.lineas().iter().find(|l| l.id == id).cloned()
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
            .iter()
            .filter(|l| l.puntos.len() >= 2)
            .map(|l| Fuente::DeLinea(l.id.clone()))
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

    // ------------------------------------------------------------ medir, 3D y perfil

    /// Las medidas de la cadena: A→B, B→C...
    pub fn medidas(&self) -> Vec<Medida> {
        medida::cadena(&self.medidos)
    }

    /// Añade `p` a la cadena de medir (si no es el ultimo ya).
    pub fn medir_en(&mut self, p: &Punto) {
        if self.medidos.last() == Some(p) {
            return;
        }
        self.medidos.push(p.clone());
        self.elegido = Some(p.nombre.clone());
        self.elegido_en_linea = Some(p.linea);
        self.version += 1;
    }

    pub fn borrar_medidas(&mut self) {
        self.medidos.clear();
        self.version += 1;
    }

    /// Empieza o deja de medir (lo medido se sigue viendo hasta borrarlo).
    pub fn alternar_medir(&mut self) {
        self.midiendo = !self.midiendo;
        if self.midiendo {
            self.trazando_seccion = false;
            self.inicio_de_seccion = None;
        }
        self.version += 1;
    }

    /// La cota mas baja y la mas alta de los puntos que la tienen.
    pub fn rango_de_cotas(&self) -> Option<(f64, f64)> {
        self.hecho.rango_de_cotas
    }

    fn rango_de_cotas_sin_recordar(&self) -> Option<(f64, f64)> {
        let mut it = self.cache_puntos.iter().filter_map(|p| p.cota);
        let primera = it.next()?;
        Some(it.fold((primera, primera), |(a, b), z| (a.min(z), b.max(z))))
    }

    pub fn seccion_actual(&self) -> Seccion {
        self.seccion.unwrap_or_else(|| self.seccion_por_defecto())
    }

    /// Por el centro de lo que se encuadra, de oeste a este, sin fin.
    pub fn seccion_por_defecto(&self) -> Seccion {
        match self.hecho.caja {
            Some(c) => Seccion::nueva((c[0] + c[2]) / 2.0, (c[1] + c[3]) / 2.0, 90.0),
            None => Seccion::nueva(0.0, 0.0, 90.0),
        }
    }

    /// Los puntos con cota en la seccion y la banda de ahora.
    pub fn proyectados(&self) -> Vec<Proyectado> {
        let s = self.seccion_actual();
        let mut hechos = self.hecho.proyectados.borrow_mut();
        if let Some((s0, b0, v)) = hechos.as_ref()
            && *s0 == s
            && *b0 == self.banda
        {
            return v.clone();
        }
        let v = seccion::proyectar(&self.cache_puntos, &s, self.banda);
        *hechos = Some((s, self.banda, v.clone()));
        v
    }

    /// **La caja de lo que se encuadra** de todos los puntos
    /// (`conjunto::caja` sin todo), recordada: el plano pequeño del perfil la
    /// pide en cada fotograma.
    pub fn caja_de_los_puntos(&self) -> Option<[f64; 4]> {
        self.hecho.caja
    }

    /// Gira la seccion a `azimut` grados alrededor de su centro.
    pub fn girar_seccion(&mut self, azimut: f64) {
        self.seccion = Some(self.seccion_actual().girada(azimut));
        self.corte_listo = false;
        self.version += 1;
    }

    pub fn poner_banda(&mut self, b: Option<f64>) {
        self.banda = b;
        self.corte_listo = false;
        self.version += 1;
    }

    pub fn poner_exageracion_perfil(&mut self, v: f64) {
        self.exageracion_perfil = v;
        self.corte_listo = false;
        self.version += 1;
    }

    /// A la planta, a trazar la seccion (dos clics o arrastrando).
    pub fn empezar_seccion(&mut self) {
        self.trazando_seccion = true;
        self.inicio_de_seccion = None;
        self.midiendo = false;
        self.vista = Vista::Plano;
        self.version += 1;
    }

    pub fn cancelar_seccion(&mut self) {
        self.trazando_seccion = false;
        self.inicio_de_seccion = None;
        self.version += 1;
    }

    /// Un clic trazando la seccion: el primero es el principio; el segundo,
    /// el final (y se pasa al perfil). Si quedo puesta.
    pub fn tocar_seccion(&mut self, este: f64, norte: f64) -> bool {
        match self.inicio_de_seccion {
            None => {
                self.inicio_de_seccion = Some((este, norte));
                self.version += 1;
                false
            }
            Some((e0, n0)) => self.poner_seccion(e0, n0, este, norte),
        }
    }

    /// La seccion de (e0, n0) a (e1, n1), y al perfil. Falso si los dos
    /// extremos son el mismo sitio.
    pub fn poner_seccion(&mut self, e0: f64, n0: f64, e1: f64, n1: f64) -> bool {
        if (e1 - e0).hypot(n1 - n0) < 1e-6 {
            return false;
        }
        self.seccion = Some(seccion::entre(e0, n0, e1, n1));
        self.inicio_de_seccion = None;
        self.trazando_seccion = false;
        self.corte_listo = false;
        self.vista = Vista::Perfil;
        self.version += 1;
        true
    }

    /// Cambia de vista; trazar la seccion solo se hace en la planta.
    pub fn poner_vista(&mut self, v: Vista) {
        if v != Vista::Plano {
            self.trazando_seccion = false;
            self.inicio_de_seccion = None;
        }
        if v == Vista::Perfil {
            self.corte_listo = false;
        }
        self.vista = v;
        self.version += 1;
    }

    /// Todos los puntos a la vista; con filtro, los que se ven (si queda
    /// alguno).
    pub fn encuadrar(&mut self, margen: f32) {
        let ps = std::mem::take(&mut self.cache_puntos);
        let vistos: Vec<Punto> = filtro::filtrar(&self.filtro_categorias, &ps)
            .into_iter()
            .cloned()
            .collect();
        if vistos.is_empty() || vistos.len() == ps.len() {
            self.encuadre.encuadrar(&ps, margen);
        } else {
            self.encuadre.encuadrar(&vistos, margen);
        }
        self.cache_puntos = ps;
        self.version += 1;
    }

    // ------------------------------------------------------------ el filtro por categoria

    /// Las categorias que hay: las de la leyenda, en su orden.
    pub fn categorias(&self) -> Vec<String> {
        self.leyenda
            .entradas
            .iter()
            .map(|e| e.clave.clone())
            .collect()
    }

    pub fn filtro_activo(&self) -> bool {
        self.filtro_categorias.is_some()
    }

    /// Si `p` se ve normal (esta en el filtro, o no hay filtro); si no, se
    /// pinta atenuado y no se puede tocar ni medir.
    pub fn se_ve(&self, p: &Punto) -> bool {
        let Some(f) = &self.filtro_categorias else {
            return true;
        };
        // Lo mismo que `filtro::dentro`, con la clave recordada.
        match self.entrada(p) {
            Some(k) => f.contains(&self.leyenda.entradas[k].clave),
            None => filtro::dentro(&self.filtro_categorias, p),
        }
    }

    /// La entrada de la leyenda de `p` (su posicion), recordada si es uno de
    /// [`Estado::puntos`].
    fn entrada(&self, p: &Punto) -> Option<usize> {
        match self.indice(p) {
            Some(i) => self.hecho.entradas.get(i).copied().flatten(),
            None => self.leyenda.posicion(&leyenda::clave(&p.descripcion)),
        }
    }

    /// **El estilo de `p`** por las reglas (`Leyenda::estilo`), recordado
    /// si es uno de [`Estado::puntos`].
    pub fn estilo(&self, p: &Punto) -> Estilo {
        match self.indice(p).and_then(|i| self.hecho.estilos.get(i)) {
            Some(e) => *e,
            None => self.leyenda.estilo(p),
        }
    }

    /// El color de la paleta de `p` (`Leyenda::color`), recordado.
    pub fn color_de_paleta(&self, p: &Punto) -> usize {
        self.entrada(p)
            .map_or(0, |k| self.leyenda.entradas[k].color)
    }

    pub fn se_ve_linea(&self, l: &Trazada) -> bool {
        filtro::linea_dentro(&self.filtro_categorias, l)
    }

    /// El punto que se ve mas cercano a `(x, y)` del plano, a menos de
    /// `radio` pixeles (lo atenuado por el filtro no se toca).
    pub fn cercano_que_se_ve(&self, x: f32, y: f32, radio: f32) -> Option<&Punto> {
        self.encuadre
            .cercano_si(&self.cache_puntos, x, y, radio, |p| self.se_ve(p))
    }

    /// Pone el filtro (el que no filtra nada queda en `None`); lo elegido
    /// que queda fuera deja de estarlo. `avisar`: si hay que recordarlo (al
    /// abrir, el guardado se pone sin avisar).
    pub fn poner_filtro(&mut self, f: Categorias, avisar: bool) {
        self.filtro_categorias = filtro::normalizar(f, &self.categorias());
        if self.punto_elegido().is_some_and(|p| !self.se_ve(p)) {
            self.elegido = None;
            self.elegido_en_linea = None;
        }
        if let Some(id) = self.linea_elegida.clone()
            && self.linea(&id).is_some_and(|l| !self.se_ve_linea(&l))
        {
            self.linea_elegida = None;
        }
        if avisar {
            self.filtro_por_guardar = true;
        }
        self.corte_listo = false;
        self.version += 1;
    }

    /// La casilla de `clave`: se ve o deja de verse.
    pub fn alternar_categoria(&mut self, clave: &str) {
        let f = filtro::alternar(&self.filtro_categorias, clave, &self.categorias());
        self.poner_filtro(f, true);
    }

    /// «Solo esta».
    pub fn solo_categoria(&mut self, clave: &str) {
        let f = filtro::solo(clave, &self.categorias());
        self.poner_filtro(f, true);
    }

    /// «Ninguno»: todo atenuado, para ir marcando las que se quieren ver.
    pub fn ninguna_categoria(&mut self) {
        self.poner_filtro(Some(Default::default()), true);
    }

    /// «Todos» o «Quitar»: sin filtro.
    pub fn quitar_filtro(&mut self) {
        self.poner_filtro(None, true);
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
        let l = e.lineas()[0].clone();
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
        let l = e.lineas()[0].clone();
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
        let lineas = e.lineas().to_vec();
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

    // ---- `PlanoDeLosPuntosTest.kt` y `VisorDePuntosCuentasTest.kt` (el
    // estado del visor v2).

    #[test]
    fn el_encuadre_del_estado_usa_la_zona_densa() {
        let (_, ahora) = reloj();
        let mut t = String::new();
        let mut n = 1;
        for i in 0..10 {
            for j in 0..10 {
                t.push_str(&format!(
                    "{n},M6,{:.3},{:.3},100.000\n",
                    450000.0 + f64::from(i) * 2.0,
                    4600000.0 + f64::from(j) * 2.0
                ));
                n += 1;
            }
        }
        t.push_str("999,M6,0.000,0.000,0.000\n");
        let mut e = Estado::nuevo(t, Avance::default(), "pc1", ahora);
        e.encuadre.ancho = 1000.0;
        e.encuadre.alto = 1000.0;
        e.encuadrar(50.0);
        assert!(e.encuadre.escala > 40.0, "{}", e.encuadre.escala);
        assert!((e.encuadre.centro_e - 450_009.0).abs() < 1.0);
    }

    #[test]
    fn tocar_el_segundo_de_dos_con_el_mismo_nombre_elige_ese() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(
            "01,EST,0.000,0.000,0.000\n02,EST,0.000,5.000,0.000\n01,EST,0.010,0.020,0.000\n".into(),
            Avance::default(),
            "pc1",
            ahora,
        );
        let segundo = e.puntos()[2].clone();
        e.tocar_punto(Some(&segundo));
        assert_eq!(e.punto_elegido(), Some(&segundo));
        assert_eq!(e.con_su_nombre(&segundo), 2);
        let primero = e.puntos()[0].clone();
        e.tocar_punto(Some(&primero));
        assert_eq!(e.punto_elegido().unwrap().linea, 1);
    }

    #[test]
    fn las_reglas_la_leyenda_la_revision_medir_y_la_seccion() {
        let (_, ahora) = reloj();
        let t = "E1,EJ,0.000,0.000,100.000\nE2,EJ,20.000,0.000,100.000\nB1,BC,0.000,3.000,99.950\nB2,BC,20.000,3.000,99.950\nC1,CA1,0.000,4.000,100.200\nC2,CA1,10.000,4.000,100.200\n";
        let mut e = Estado::nuevo(t.into(), Avance::default(), "pc1", ahora);
        assert_eq!(e.tipo(&e.puntos()[0].clone()), Some(Tipo::Eje));
        assert!(e.leyenda.entradas.iter().any(|x| x.clave == "CA"));
        assert!(
            e.analisis
                .hallazgos
                .iter()
                .any(|h| h.clase == vereda::Clase::VeredaEstrecha)
        );
        // La fachada, el eje y el borde, como lineas.
        let ids: Vec<String> = e.lineas().iter().map(|l| l.id.clone()).collect();
        assert!(
            ids.iter().any(|i| i.starts_with("regla-FACHADA")),
            "{ids:?}"
        );
        assert!(ids.iter().any(|i| i.starts_with("borde-")), "{ids:?}");
        // Con una vereda minima de 0.5 m ya no es estrecha.
        e.poner_parametros(Parametros {
            vereda_minima: 0.5,
            vereda_recomendada: 0.6,
            ..Parametros::default()
        });
        assert!(
            e.analisis
                .hallazgos
                .iter()
                .all(|h| h.clase != vereda::Clase::VeredaEstrecha)
        );
        // Medir: encadenado, sin repetir el ultimo.
        let (a, b) = (e.puntos()[0].clone(), e.puntos()[1].clone());
        e.alternar_medir();
        e.medir_en(&a);
        e.medir_en(&a);
        e.medir_en(&b);
        assert_eq!(e.medidas().len(), 1);
        assert!((e.medidas()[0].horizontal - 20.0).abs() < 1e-9);
        // La seccion: dos clics y al perfil.
        e.empezar_seccion();
        assert!(!e.midiendo);
        assert!(!e.tocar_seccion(0.0, 1.0));
        assert!(e.tocar_seccion(20.0, 1.0));
        assert_eq!(e.vista, Vista::Perfil);
        assert_eq!(e.proyectados().len(), 6, "sin banda, todos los del tramo");
        e.poner_banda(Some(2.2));
        assert_eq!(e.proyectados().len(), 2, "en la banda, el eje");
        assert_eq!(e.rango_de_cotas(), Some((99.95, 100.2)));
        assert_eq!(Rotulo::Ninguna.siguiente(), Rotulo::Nombre);
    }
}

#[cfg(test)]
mod pruebas_del_filtro {
    //! `FiltroDeCategoriasTest.kt`: que queda dentro y fuera, «Sin codigo»,
    //! las lineas, el toque y el encuadre, y como se guarda. Con una calle
    //! inventada.
    use super::pruebas::reloj;
    use super::*;

    const CALLE: &str = "E1,EJ,0.000,0.000,100.000\nE2,EJ,20.000,0.000,100.000\n\
        B1,BC,0.000,3.000,99.950\nB2,BC,20.000,3.000,99.950\n\
        C1,CA1,0.000,6.000,100.200\nC2,CA1,20.000,6.000,100.200\n\
        C3,CA2,0.000,9.000,100.200\nC4,CA2,20.000,9.000,100.200\n\
        PO1,PO,15.000,2.000,100.000\nX1,,10.000,30.000,100.000\n";

    fn estado() -> Estado {
        let (_, ahora) = reloj();
        Estado::nuevo(CALLE.into(), Avance::default(), "pc1", ahora)
    }

    fn nombres(e: &Estado) -> Vec<String> {
        e.puntos()
            .iter()
            .filter(|p| e.se_ve(p))
            .map(|p| p.nombre.clone())
            .collect()
    }

    #[test]
    fn las_categorias_son_las_de_la_leyenda_y_sin_codigo_es_la_clave_vacia() {
        let e = estado();
        let cats: HashSet<String> = e.categorias().into_iter().collect();
        let esperadas: HashSet<String> = ["EJ", "BC", "CA", "PO", ""]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(cats, esperadas);
        assert_eq!(filtro::categoria(e.punto("X1").unwrap()), "");
        assert_eq!(filtro::categoria(e.punto("C3").unwrap()), "CA");
    }

    #[test]
    fn con_filtro_solo_se_ven_los_de_sus_categorias() {
        let mut e = estado();
        assert!(e.puntos().iter().all(|p| e.se_ve(p)));
        e.solo_categoria("CA");
        assert_eq!(
            e.filtro_categorias,
            Some(["CA".to_string()].into_iter().collect())
        );
        assert_eq!(nombres(&e), ["C1", "C2", "C3", "C4"]);
        // Las lineas de las fachadas (CA1 y CA2) se ven; la del eje, no.
        let lineas = e.lineas();
        let vistas: Vec<Option<String>> = lineas
            .iter()
            .filter(|l| e.se_ve_linea(l))
            .map(|l| l.codigo.clone())
            .collect();
        assert!(
            !vistas.is_empty() && vistas.iter().all(|c| c.as_deref() == Some("CA")),
            "{vistas:?}"
        );
        assert!(lineas.iter().any(|l| !e.se_ve_linea(l)));
        // «Sin codigo» tambien es una categoria.
        e.alternar_categoria("");
        assert!(e.se_ve(e.punto("X1").unwrap()));
        assert!(!e.se_ve(e.punto("PO1").unwrap()));
    }

    #[test]
    fn ninguna_y_quitar() {
        let mut e = estado();
        e.ninguna_categoria();
        assert!(e.filtro_activo());
        assert!(e.puntos().iter().all(|p| !e.se_ve(p)));
        e.quitar_filtro();
        assert!(!e.filtro_activo());
    }

    #[test]
    fn lo_de_fuera_no_se_toca_y_lo_elegido_fuera_se_suelta() {
        let mut e = estado();
        e.encuadre.ancho = 1000.0;
        e.encuadre.alto = 1000.0;
        e.encuadrar(50.0);
        let po = e.punto("PO1").unwrap().clone();
        let (sx, sy) = e.encuadre.de_punto(&po);
        assert_eq!(
            e.cercano_que_se_ve(sx, sy, 20.0).map(|p| p.nombre.as_str()),
            Some("PO1")
        );
        e.tocar_punto(Some(&po));
        e.solo_categoria("BC");
        assert_eq!(e.elegido, None, "elegido fuera del filtro");
        let cerca = e.cercano_que_se_ve(sx, sy, 20.0);
        assert!(cerca.is_none_or(|p| p.nombre.starts_with('B')));
        let (xx, xy) = e.encuadre.de_punto(e.punto("X1").unwrap());
        assert!(e.cercano_que_se_ve(xx, xy, 5.0).is_none());
        // Encuadrar lo filtrado: los bordes, no el punto suelto del norte.
        e.encuadrar(50.0);
        let (b1, b2) = (e.punto("B1").unwrap(), e.punto("B2").unwrap());
        assert!((e.encuadre.centro_n - (b1.norte + b2.norte) / 2.0).abs() < 1e-6);
        assert!((e.encuadre.centro_e - (b1.este + b2.este) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn al_abrir_el_guardado_se_pone_sin_avisar() {
        let mut e = estado();
        let guardado = filtro::escribir(&Some(
            ["PO".to_string(), String::new()].into_iter().collect(),
        ));
        e.poner_filtro(filtro::leer(guardado.as_deref()), false);
        assert!(!e.filtro_por_guardar);
        assert_eq!(nombres(&e), ["PO1", "X1"]);
        e.alternar_categoria("PO");
        assert!(e.filtro_por_guardar);
        // Un filtro con todas no filtra.
        let todas = e.categorias().into_iter().collect();
        e.poner_filtro(Some(todas), true);
        assert_eq!(e.filtro_categorias, None);
    }
}
