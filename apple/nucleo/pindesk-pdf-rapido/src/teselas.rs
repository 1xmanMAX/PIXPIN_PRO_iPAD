//! **Las teselas de las hojas** (Android `bbbecf36` y `6ab71a2a`,
//! `pdf/TeselasDelPdf.kt`; el usuario: «al hacer zoom el texto se mueve un
//! poquito y se ve borroso en partes; que carguen rapido las partes nuevas»,
//! y luego «mucho lag al hacer zoom, y con anotaciones mas»).
//!
//! Sustituye al «trozo nitido» del lector (un mapa de bits de lo que se ve
//! y otro mayor alrededor, que habia que rehacer enteros al moverse o al
//! acercar, colocados con su tamano redondeado a pixeles enteros):
//!
//! - **Piramide de aumentos discretos**: el nivel `n` pinta la hoja a
//!   2^(n/2) veces el ancho de referencia de la hoja base (pasos de √2:
//!   como mucho se pinta un 41 % mas de lado del que se ve); el 0 es la hoja
//!   base. La formula es la de la libreria ([`pixpinpdf::dibujo::teselas`]).
//! - **Rejilla fija** de [`LADO`] pixeles por nivel: la tesela (x, y) del
//!   nivel n cubre, en pixeles de la hoja de referencia, exactamente
//!   `[x·LADO/f, (x+1)·LADO/f)` con f = 2^(n/2), y quien la muestra la pone
//!   **en ese rectangulo en coma flotante** ([`caja`]). Nada se redondea: lo
//!   nitido cae justo encima de la hoja base y el texto no salta al llegar.
//! - **El plan**, del centro de lo que se ve hacia fuera, luego un anillo
//!   alrededor (al moverse ya esta), el nivel de abajo (al alejar) y el
//!   centro del de arriba (al acercar) ([`plan`]).
//! - **Cache LRU con tope de memoria** segun el equipo ([`Cache`],
//!   [`tope_de_memoria`]), con un indice por hoja para dibujar sin recorrerla.
//! - **Los pintores** ([`Pintores`]): unos pocos hilos (los nucleos menos
//!   dos, [`cuantos_hilos`]) que piden lo que falta y **cancelan lo que deja
//!   de verse**, tambien a medio pintar ([`ColaDeTeselas`]).
//! - Mientras se acerca o aleja no se planea nada: se ve **lo mejor que ya
//!   habia** encima de la hoja base ([`a_dibujar`]) y el nivel tiene
//!   histeresis ([`nivel_con_histeresis`]).
//!
//! Todo es logica pura salvo [`Documento::pintar_tesela`] y los hilos de
//! [`Pintores`]: se prueba en Linux.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use pixpinpdf::dibujo::teselas as lib;

use crate::Documento;
use crate::dibujo::{AVISOS_PARA_WINDOWS, Imagen, NoDibuja};

/// El lado de una tesela, en pixeles (256 KB en RGBA): se pinta en
/// milisegundos y se cancela pronto. El del telefono.
pub const LADO: u32 = lib::LADO_POR_DEFECTO;

/// Lo que pesa una tesela en memoria.
pub const BYTES_POR_TESELA: usize = (LADO * LADO * 4) as usize;

/// Lo que se acepta estirar un nivel antes de pedir el siguiente (8 %: no
/// se nota y ahorra trabajo).
pub const TOLERANCIA: f64 = 1.08;

/// El nivel mas alto: ×64 sobre la hoja base (mas alla, el aumento maximo
/// del lector ya no llega).
pub const NIVEL_MAXIMO: i32 = 12;

/// El margen del anillo que se precarga, en veces lo que se ve, a cada lado.
pub const MARGEN: f64 = 0.5;

/// Cuanto amplia el nivel `n` sobre la hoja base: 2^(n/2).
pub fn factor(n: i32) -> f64 {
    lib::factor(n.max(0))
}

/// El nivel mas bajo que llega a `aumento` (con [`TOLERANCIA`]); 0 si basta
/// la hoja base. El de la libreria.
pub fn nivel_para(aumento: f64) -> i32 {
    lib::nivel_para(aumento, TOLERANCIA, NIVEL_MAXIMO)
}

/// **El nivel con histeresis** (Android `6ab71a2a`, «lag al hacer zoom»): al
/// alejar un escalon el nivel de ahora sigue sirviendo (sobra resolucion y
/// ya esta pintado), asi que se queda; solo al acercar hace falta subir, o
/// al alejar mas de un escalon. Un aumento que va y vuelve alrededor de una
/// frontera no tira ni vuelve a pedir un nivel entero. A su tamano (nivel
/// 0) basta la hoja base: nunca se queda un nivel de teselas.
pub fn nivel_con_histeresis(aumento: f64, actual: i32) -> i32 {
    let nuevo = nivel_para(aumento);
    if nuevo >= 1 && nuevo == actual - 1 {
        actual
    } else {
        nuevo
    }
}

/// Un rectangulo en pixeles de la hoja de referencia (la hoja base a su
/// ancho de referencia, sin aumento).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub l: f64,
    pub t: f64,
    pub r: f64,
    pub b: f64,
}

impl Caja {
    pub fn w(&self) -> f64 {
        self.r - self.l
    }

    pub fn h(&self) -> f64 {
        self.b - self.t
    }

    pub fn toca(&self, o: &Caja) -> bool {
        o.r > self.l && o.l < self.r && o.b > self.t && o.t < self.b
    }

    /// Con `m` veces su tamano de mas a cada lado, sin salir de la hoja.
    pub fn ensanchada(&self, m: f64, ancho: f64, alto: f64) -> Caja {
        let (w, h) = (self.w(), self.h());
        Caja {
            l: (self.l - w * m).max(0.0),
            t: (self.t - h * m).max(0.0),
            r: (self.r + w * m).min(ancho),
            b: (self.b + h * m).min(alto),
        }
    }

    /// Lo que tiene en comun con `o` (o `None`).
    pub fn cortada(&self, o: &Caja) -> Option<Caja> {
        let c = Caja {
            l: self.l.max(o.l),
            t: self.t.max(o.t),
            r: self.r.min(o.r),
            b: self.b.min(o.b),
        };
        (c.w() > 0.0 && c.h() > 0.0).then_some(c)
    }
}

/// **Una tesela**: de que hoja, a que nivel y donde en la rejilla, para una
/// hoja de referencia de `ancho` pixeles (si cambia, la rejilla es otra).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Clave {
    pub hoja: usize,
    pub nivel: i32,
    pub x: i64,
    pub y: i64,
    pub ancho: u32,
}

/// Donde va la tesela, en pixeles de la hoja de referencia: exacto, sin
/// redondear.
pub fn caja(nivel: i32, x: i64, y: i64) -> Caja {
    let p = LADO as f64 / factor(nivel);
    Caja {
        l: x as f64 * p,
        t: y as f64 * p,
        r: (x + 1) as f64 * p,
        b: (y + 1) as f64 * p,
    }
}

/// Columnas y filas de la rejilla del nivel para una hoja de `ancho` x
/// `alto` pixeles de referencia.
pub fn rejilla(ancho: f64, alto: f64, nivel: i32) -> (i64, i64) {
    let f = factor(nivel);
    let l = LADO as f64;
    (
        ((ancho * f / l).ceil() as i64).max(1),
        ((alto * f / l).ceil() as i64).max(1),
    )
}

/// Lo mas que se piden de una vez de un nivel (una ventana gigante a un
/// aumento enorme): mas es un error de quien llama.
const TOPE_POR_NIVEL: i64 = 20_000;

/// Las teselas del nivel que tocan `z` (dentro de la hoja), de la mas
/// cercana a `centro` a la mas lejana.
pub fn cubren(
    hoja: usize,
    nivel: i32,
    z: Caja,
    ancho: f64,
    alto: f64,
    centro: (f64, f64),
) -> Vec<Clave> {
    let validos = [z.l, z.t, z.r, z.b, ancho, alto]
        .iter()
        .all(|v| v.is_finite());
    if nivel <= 0 || !validos || z.w() <= 0.0 || z.h() <= 0.0 || ancho <= 0.0 || alto <= 0.0 {
        return Vec::new();
    }
    let f = factor(nivel);
    let l = LADO as f64;
    let (cols, filas) = rejilla(ancho, alto, nivel);
    let x0 = ((z.l * f / l).floor() as i64).clamp(0, cols - 1);
    let y0 = ((z.t * f / l).floor() as i64).clamp(0, filas - 1);
    let x1 = ((z.r * f / l).ceil() as i64 - 1).clamp(x0, cols - 1);
    let y1 = ((z.b * f / l).ceil() as i64 - 1).clamp(y0, filas - 1);
    if (x1 - x0 + 1).saturating_mul(y1 - y0 + 1) > TOPE_POR_NIVEL {
        return Vec::new();
    }
    let (cx, cy) = (centro.0 * f / l, centro.1 * f / l);
    let a = ancho.round().clamp(0.0, u32::MAX as f64) as u32;
    let mut v: Vec<Clave> = (y0..=y1)
        .flat_map(|y| {
            (x0..=x1).map(move |x| Clave {
                hoja,
                nivel,
                x,
                y,
                ancho: a,
            })
        })
        .collect();
    let d = |k: &Clave| (k.x as f64 + 0.5 - cx).powi(2) + (k.y as f64 + 0.5 - cy).powi(2);
    v.sort_by(|p, q| d(p).total_cmp(&d(q)).then(p.cmp(q)));
    v
}

/// **El plan**: que teselas se quieren para ver `visto` de una hoja de
/// `ancho` x `alto` pixeles de referencia al `nivel`, por orden.
/// 1. Lo que se ve, del centro afuera (entra siempre entero).
/// 2. Un anillo de [`MARGEN`] veces lo que se ve a cada lado (al moverse,
///    ya esta).
/// 3. Lo que se ve en el nivel de abajo (al alejar no hay hueco).
/// 4. El centro de lo que se ve en el de arriba (al acercar).
///
/// Sin pasar de `presupuesto` teselas.
pub fn plan(
    hoja: usize,
    nivel: i32,
    visto: Caja,
    ancho: f64,
    alto: f64,
    presupuesto: usize,
) -> Vec<Clave> {
    plan_con(hoja, nivel, visto, ancho, alto, presupuesto, MARGEN, true)
}

/// **El plan con el anillo y la precarga de arriba que diga el nivel de
/// optimizacion** (Android `2becaa6d`, [`crate::niveles`]): `margen` en
/// veces lo que se ve a cada lado (0: sin anillo) y `arriba`, si se
/// precarga el centro del nivel de arriba. Con [`MARGEN`] y `true`, el
/// [`plan`] de siempre.
#[allow(clippy::too_many_arguments)]
pub fn plan_con(
    hoja: usize,
    nivel: i32,
    visto: Caja,
    ancho: f64,
    alto: f64,
    presupuesto: usize,
    margen: f64,
    arriba: bool,
) -> Vec<Clave> {
    if nivel <= 0 {
        return Vec::new();
    }
    let centro = ((visto.l + visto.r) / 2.0, (visto.t + visto.b) / 2.0);
    let mut salida = cubren(hoja, nivel, visto, ancho, alto, centro);
    let mut ya: HashSet<Clave> = salida.iter().copied().collect();
    let mut mas = |v: Vec<Clave>, salida: &mut Vec<Clave>| {
        for k in v {
            if salida.len() >= presupuesto {
                return;
            }
            if ya.insert(k) {
                salida.push(k);
            }
        }
    };
    if margen > 0.0 {
        let anillo = visto.ensanchada(margen, ancho, alto);
        mas(
            cubren(hoja, nivel, anillo, ancho, alto, centro),
            &mut salida,
        );
    }
    if nivel > 1 {
        mas(
            cubren(hoja, nivel - 1, visto, ancho, alto, centro),
            &mut salida,
        );
    }
    if arriba && nivel < NIVEL_MAXIMO {
        let (mx, my) = (visto.w() / 4.0, visto.h() / 4.0);
        let medio = Caja {
            l: visto.l + mx,
            t: visto.t + my,
            r: visto.r - mx,
            b: visto.b - my,
        };
        mas(
            cubren(hoja, nivel + 1, medio, ancho, alto, centro),
            &mut salida,
        );
    }
    salida
}

/// Lo que se quiere de una hoja que se ve: hoja, nivel, lo que se ve y su
/// ancho y alto de referencia (ver [`plan`]).
pub type HojaQueSeVe = (usize, i32, Caja, f64, f64);

/// **El plan de varias hojas a la vez** (las que se ven, de la mas cercana
/// al centro a la mas lejana): primero lo que se ve de todas, luego el
/// resto del plan de cada una (anillo, niveles vecinos) por turnos, sin
/// pasar de `presupuesto` (lo que se ve entra siempre entero).
pub fn plan_de_hojas(hojas: &[HojaQueSeVe], presupuesto: usize) -> Vec<Clave> {
    plan_de_hojas_con(hojas, presupuesto, MARGEN, true)
}

/// [`plan_de_hojas`] con el anillo y la precarga de arriba del nivel de
/// optimizacion (ver [`plan_con`]).
pub fn plan_de_hojas_con(
    hojas: &[HojaQueSeVe],
    presupuesto: usize,
    margen: f64,
    arriba: bool,
) -> Vec<Clave> {
    let mut vistas = Vec::new();
    let mut restos = Vec::new();
    for &(hoja, nivel, visto, ancho, alto) in hojas {
        if nivel <= 0 {
            continue;
        }
        let centro = ((visto.l + visto.r) / 2.0, (visto.t + visto.b) / 2.0);
        let n = cubren(hoja, nivel, visto, ancho, alto, centro).len();
        let mut p = plan_con(hoja, nivel, visto, ancho, alto, presupuesto, margen, arriba);
        let resto = p.split_off(n.min(p.len()));
        vistas.extend(p);
        restos.push(resto.into_iter());
    }
    let mut salida = vistas;
    while salida.len() < presupuesto && !restos.is_empty() {
        restos.retain_mut(|r| match r.next() {
            Some(k) if salida.len() < presupuesto => {
                salida.push(k);
                true
            }
            _ => false,
        });
    }
    salida
}

/// **Donde se pone la tesela `k`** de una hoja de referencia de `k.ancho` x
/// `alto` pixeles: lo de su caja que cae dentro de la hoja (lo de fuera es
/// papel de mas, que no debe tapar el margen ni la hoja de al lado) y de
/// que pixeles de la tesela sale. Todo en coma flotante. `None` si no cae
/// nada dentro.
pub fn recortada(k: &Clave, alto: f64) -> Option<(Caja, Caja)> {
    let c = caja(k.nivel, k.x, k.y);
    let hoja = Caja {
        l: 0.0,
        t: 0.0,
        r: k.ancho as f64,
        b: alto,
    };
    let d = c.cortada(&hoja)?;
    let f = factor(k.nivel);
    let fuente = Caja {
        l: (d.l - c.l) * f,
        t: (d.t - c.t) * f,
        r: (d.r - c.l) * f,
        b: (d.b - c.t) * f,
    };
    Some((d, fuente))
}

/// Cuantas teselas del `nivel` hacen falta para cubrir `z` (ya dentro de la
/// hoja).
pub fn cuantas_cubren(nivel: i32, z: Caja) -> i64 {
    let f = factor(nivel);
    let l = LADO as f64;
    let x0 = (z.l * f / l).floor() as i64;
    let y0 = (z.t * f / l).floor() as i64;
    let x1 = (z.r * f / l).ceil() as i64 - 1;
    let y1 = (z.b * f / l).ceil() as i64 - 1;
    (x1 - x0 + 1).max(1) * (y1 - y0 + 1).max(1)
}

/// **Lo que se dibuja de una hoja**, por orden (lo de debajo primero): de
/// las teselas guardadas de la hoja que tocan `visto`, las de los niveles
/// **mas lejanos** al `nivel` primero y las mas cercanas encima (a igual
/// distancia, la mas fina encima). Asi, mientras llegan las del nivel
/// nuevo, se ve lo mejor que ya habia y nunca un hueco. Las de mas de 4
/// niveles por encima no (reducirlas tanto da granos). **Lo tapado no se
/// dibuja**: si un nivel ya cubre entero lo que se ve, los que irian debajo
/// no se verian (Android `6ab71a2a`: la mitad de las teselas de cada
/// dibujo).
pub fn a_dibujar<T>(
    guardadas: Vec<(Clave, T)>,
    nivel: i32,
    visto: Option<Caja>,
) -> Vec<(Clave, T)> {
    let mut candidatas: Vec<(Clave, T)> = guardadas
        .into_iter()
        .filter(|(k, _)| {
            k.nivel <= nivel + 4 && visto.is_none_or(|v| caja(k.nivel, k.x, k.y).toca(&v))
        })
        .collect();
    let orden = |a: &(Clave, T), b: &(Clave, T)| {
        (b.0.nivel - nivel)
            .abs()
            .cmp(&(a.0.nivel - nivel).abs())
            .then(a.0.nivel.cmp(&b.0.nivel))
            .then(a.0.cmp(&b.0))
    };
    let Some(v) = visto.filter(|v| v.w() > 0.0 && v.h() > 0.0) else {
        candidatas.sort_by(orden);
        return candidatas;
    };
    if candidatas.len() < 2 {
        return candidatas;
    }
    let mut por_nivel: HashMap<i32, i64> = HashMap::new();
    for (k, _) in &candidatas {
        *por_nivel.entry(k.nivel).or_default() += 1;
    }
    let mut preferencia: Vec<i32> = por_nivel.keys().copied().collect();
    preferencia.sort_by(|a, b| (a - nivel).abs().cmp(&(b - nivel).abs()).then(b.cmp(a)));
    if let Some(i) = preferencia
        .iter()
        .position(|l| por_nivel.get(l).copied().unwrap_or(0) >= cuantas_cubren(*l, v))
    {
        let quedan: HashSet<i32> = preferencia[..=i].iter().copied().collect();
        candidatas.retain(|(k, _)| quedan.contains(&k.nivel));
    }
    candidatas.sort_by(orden);
    candidatas
}

/// **El tope de memoria de las teselas** con la memoria del equipo: 1/24,
/// entre 32 y 256 MB (Android). En un equipo justo (`cuidadoso`: 4 GB o
/// menos, o nivel Ligero; ver `pindesk_render::memoria`), 1/32 y entre 24 y
/// 64 MB: con graficos integrados cada mapa de bits de Direct2D vive
/// tambien en la RAM. Sin saber la memoria, como un equipo de 8 GB.
pub fn tope_de_memoria(memoria_total: u64, cuidadoso: bool) -> usize {
    let total = if memoria_total == 0 {
        8 << 30
    } else {
        memoria_total
    };
    let tope = if cuidadoso {
        (total / 32).clamp(24 << 20, 64 << 20)
    } else {
        (total / 24).clamp(32 << 20, 256 << 20)
    };
    tope as usize
}

/// Cuantas teselas puede pedir un plan: el 60 % de lo que cabe (lo demas,
/// lo ya visto que se queda).
pub fn presupuesto(tope: usize) -> usize {
    (tope * 6 / 10 / BYTES_POR_TESELA).max(24)
}

/// **Cuantos hilos de teselas**: los que pide el lector (segun la memoria,
/// [`crate::hilos_para`]), entre 1 y 4, y **dejando siempre dos nucleos
/// libres** (la ventana y la composicion de Windows): cuatro hilos pintando
/// a la vez competian con el hilo de la ventana, y un fotograma que llegaba
/// tarde era un tiron (Android `6ab71a2a`).
pub fn cuantos_hilos(del_lector: usize, nucleos: usize) -> usize {
    del_lector.clamp(1, 4).min(nucleos.saturating_sub(2).max(1))
}

/// **Cuantos hilos de teselas segun el perfil del procesador** (Android
/// `89a36405`, `PerfilDelProcesador`: «hilos = nucleos grandes»).
/// `clases` es la clase de eficiencia de cada nucleo fisico (la que da
/// Windows en `PROCESSOR_RELATIONSHIP::EfficiencyClass`: mas alta, mas
/// rapido). En un procesador hibrido (Intel de 12.ª generacion en adelante,
/// Snapdragon X) los nucleos de la clase mas alta son los grandes, y los
/// hilos de teselas no pasan de cuantos son: un hilo de mas acaba en un
/// nucleo pequeno, que tarda el doble o mas en su tesela, y es la que falta
/// al final. Con todos de la misma clase (o sin saberlo), lo de
/// [`cuantos_hilos`].
pub fn hilos_del_perfil(del_lector: usize, nucleos: usize, clases: &[u8]) -> usize {
    let hilos = cuantos_hilos(del_lector, nucleos);
    match nucleos_grandes(clases) {
        Some(grandes) => hilos.min(grandes.max(1)),
        None => hilos,
    }
}

/// Cuantos nucleos grandes hay, si el procesador es hibrido (mas de una
/// clase de eficiencia); `None` si todos son iguales o no se sabe.
pub fn nucleos_grandes(clases: &[u8]) -> Option<usize> {
    let mayor = *clases.iter().max()?;
    let grandes = clases.iter().filter(|&&c| c == mayor).count();
    (grandes < clases.len()).then_some(grandes)
}

// ---------------------------------------------------------------------------
// La cache

/// **La cache de teselas**, LRU con tope de bytes y un indice por hoja
/// (dibujar una hoja va directo a las suyas: no recorre la cache entera en
/// cada fotograma). Vive en el hilo de la ventana (sus valores son mapas de
/// bits de Direct2D).
#[derive(Debug)]
pub struct Cache<T> {
    tope: usize,
    bytes: usize,
    reloj: u64,
    mapa: HashMap<Clave, (T, u64, usize)>,
    orden: BTreeMap<u64, Clave>,
    por_hoja: HashMap<(usize, u32), HashSet<Clave>>,
    version: u64,
}

impl<T> Cache<T> {
    pub fn nueva(tope: usize) -> Self {
        Self {
            tope,
            bytes: 0,
            reloj: 0,
            mapa: HashMap::new(),
            orden: BTreeMap::new(),
            por_hoja: HashMap::new(),
            version: 0,
        }
    }

    pub fn tope(&self) -> usize {
        self.tope
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn cuantas(&self) -> usize {
        self.mapa.len()
    }

    /// Sube con cada cambio: lo que se dibuja de una hoja vale mientras no
    /// cambie.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn contiene(&self, k: &Clave) -> bool {
        self.mapa.contains_key(k)
    }

    pub fn obtener(&self, k: &Clave) -> Option<&T> {
        self.mapa.get(k).map(|(v, _, _)| v)
    }

    fn usar(&mut self, k: &Clave) {
        self.reloj += 1;
        let reloj = self.reloj;
        if let Some((_, uso, _)) = self.mapa.get_mut(k) {
            self.orden.remove(uso);
            *uso = reloj;
            self.orden.insert(reloj, *k);
        }
    }

    /// Guarda `v` (que pesa `bytes`) y saca lo menos usado si se pasa.
    pub fn poner(&mut self, k: Clave, v: T, bytes: usize) {
        self.quitar(&k);
        self.reloj += 1;
        self.mapa.insert(k, (v, self.reloj, bytes));
        self.orden.insert(self.reloj, k);
        self.por_hoja
            .entry((k.hoja, k.ancho))
            .or_default()
            .insert(k);
        self.bytes += bytes;
        self.version += 1;
        self.recortar(self.tope);
    }

    fn quitar(&mut self, k: &Clave) -> bool {
        let Some((_, uso, bytes)) = self.mapa.remove(k) else {
            return false;
        };
        self.orden.remove(&uso);
        self.bytes -= bytes;
        let h = (k.hoja, k.ancho);
        if let Some(s) = self.por_hoja.get_mut(&h) {
            s.remove(k);
            if s.is_empty() {
                self.por_hoja.remove(&h);
            }
        }
        self.version += 1;
        true
    }

    /// Marca como recien usadas estas (de la mas a la menos importante): las
    /// del plan no son las primeras en irse.
    pub fn tocar(&mut self, ks: &[Clave]) {
        for k in ks.iter().rev() {
            self.usar(k);
        }
    }

    /// Fuera lo menos usado hasta quedar en `hasta` bytes.
    pub fn recortar(&mut self, hasta: usize) {
        while self.bytes > hasta {
            let Some((_, k)) = self.orden.iter().next().map(|(u, k)| (*u, *k)) else {
                break;
            };
            self.quitar(&k);
        }
    }

    /// Con la memoria justa: la mitad.
    pub fn a_la_mitad(&mut self) {
        self.recortar(self.bytes / 2);
    }

    /// Cambia el tope (y recorta si hace falta).
    pub fn poner_tope(&mut self, tope: usize) {
        self.tope = tope;
        self.recortar(tope);
    }

    pub fn vaciar(&mut self) {
        self.mapa.clear();
        self.orden.clear();
        self.por_hoja.clear();
        self.bytes = 0;
        self.version += 1;
    }

    /// Las de una hoja para una referencia de `ancho` px (sin tocar su orden
    /// de uso: es para dibujar).
    pub fn de_la_hoja(&self, hoja: usize, ancho: u32) -> Vec<(Clave, T)>
    where
        T: Clone,
    {
        self.por_hoja
            .get(&(hoja, ancho))
            .map(|s| {
                s.iter()
                    .filter_map(|k| self.mapa.get(k).map(|(v, _, _)| (*k, v.clone())))
                    .collect()
            })
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// La cola y los pintores

/// **Lo que hay que pintar**, para los hilos de las teselas: lo pendiente
/// por orden y lo que se esta pintando, cada cosa con su bandera de
/// cancelar (la libreria la mira a medio pintar). Una lista nueva
/// sustituye a la anterior: lo que estaba en curso y ya no se quiere se
/// **cancela**, lo que sigue queriendose sigue (no se tira trabajo hecho a
/// medias al moverse un poco) y no se repite.
#[derive(Debug, Default)]
pub struct ColaDeTeselas {
    pendientes: VecDeque<Clave>,
    en_curso: HashMap<Clave, Arc<AtomicBool>>,
    cerrada: bool,
    /// Medidas: teselas pedidas, canceladas a medio pintar y planes.
    pub pedidas: u64,
    pub canceladas: u64,
    pub planes: u64,
}

impl ColaDeTeselas {
    /// **Una lista nueva** (el plan, por orden): `ya_hay` dice lo que ya esta
    /// guardado.
    pub fn pedir(&mut self, plan: &[Clave], ya_hay: impl Fn(&Clave) -> bool) {
        let quiero: HashSet<&Clave> = plan.iter().collect();
        let mut canceladas = 0;
        self.en_curso.retain(|k, c| {
            let sigue = quiero.contains(k);
            if !sigue {
                c.store(true, Ordering::Relaxed);
                canceladas += 1;
            }
            sigue
        });
        self.canceladas += canceladas;
        let antes: HashSet<Clave> = self.pendientes.drain(..).collect();
        let mut vistas = HashSet::with_capacity(plan.len());
        for k in plan {
            if !vistas.insert(*k) || self.en_curso.contains_key(k) || ya_hay(k) {
                continue;
            }
            if !antes.contains(k) {
                self.pedidas += 1;
            }
            self.pendientes.push_back(*k);
        }
        if !plan.is_empty() {
            self.planes += 1;
        }
    }

    /// Lo siguiente que pintar, con su bandera de cancelar.
    pub fn tomar(&mut self) -> Option<(Clave, Arc<AtomicBool>)> {
        if self.cerrada {
            return None;
        }
        let k = self.pendientes.pop_front()?;
        let c = Arc::new(AtomicBool::new(false));
        self.en_curso.insert(k, c.clone());
        Some((k, c))
    }

    /// Acabo `k` (con su bandera: si otra lista la volvio a pedir, es otra).
    pub fn acabar(&mut self, k: &Clave, c: &Arc<AtomicBool>) {
        if self.en_curso.get(k).is_some_and(|e| Arc::ptr_eq(e, c)) {
            self.en_curso.remove(k);
        }
    }

    pub fn en_curso(&self) -> usize {
        self.en_curso.len()
    }

    pub fn pendientes(&self) -> usize {
        self.pendientes.len()
    }

    /// Todo fuera, y ya no da nada mas.
    pub fn cerrar(&mut self) {
        for c in self.en_curso.values() {
            c.store(true, Ordering::Relaxed);
        }
        self.canceladas += self.en_curso.len() as u64;
        self.en_curso.clear();
        self.pendientes.clear();
        self.cerrada = true;
    }

    pub fn cerrada(&self) -> bool {
        self.cerrada
    }
}

type Compartido = Arc<(Mutex<ColaDeTeselas>, Condvar)>;

fn candado(m: &Mutex<ColaDeTeselas>) -> std::sync::MutexGuard<'_, ColaDeTeselas> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// **Los hilos que pintan teselas** de una ventana: toman de la
/// [`ColaDeTeselas`] y entregan lo pintado con `entregar` (lo cancelado no
/// se entrega). Al soltarlos se cancela todo y los hilos acaban solos (no
/// se les espera: una tesela a medias se para enseguida).
pub struct Pintores {
    compartido: Compartido,
    hilos: usize,
}

impl Pintores {
    /// `hilos` hilos (ver [`cuantos_hilos`]); `al_empezar` corre al principio
    /// de cada uno (la app baja ahi su prioridad); `pintar` pinta una tesela
    /// mirando su bandera (o `None` si no hay nada que entregar).
    pub fn nuevo<R: Send + 'static>(
        hilos: usize,
        al_empezar: fn(),
        pintar: impl Fn(&Clave, &AtomicBool) -> Option<R> + Send + Sync + 'static,
        entregar: impl Fn(Clave, R) + Send + Sync + 'static,
    ) -> Pintores {
        let compartido: Compartido =
            Arc::new((Mutex::new(ColaDeTeselas::default()), Condvar::new()));
        let pintar = Arc::new(pintar);
        let entregar = Arc::new(entregar);
        let mut lanzados = 0;
        for n in 0..hilos.max(1) {
            let compartido = compartido.clone();
            let pintar = pintar.clone();
            let entregar = entregar.clone();
            let hilo = std::thread::Builder::new()
                .name(format!("pdf-teselas-{}", n + 1))
                .spawn(move || {
                    al_empezar();
                    trabajar(&compartido, &*pintar, &*entregar);
                });
            if hilo.is_ok() {
                lanzados += 1;
            }
        }
        Pintores {
            compartido,
            hilos: lanzados,
        }
    }

    /// Cuantos hilos se lanzaron.
    pub fn hilos(&self) -> usize {
        self.hilos
    }

    /// **Pide un plan** (ver [`ColaDeTeselas::pedir`]).
    pub fn pedir(&self, plan: &[Clave], ya_hay: impl Fn(&Clave) -> bool) {
        let (m, cv) = &*self.compartido;
        candado(m).pedir(plan, ya_hay);
        cv.notify_all();
    }

    /// Las medidas de la cola: (pedidas, canceladas, planes, en curso).
    pub fn medidas(&self) -> (u64, u64, u64, usize) {
        let c = candado(&self.compartido.0);
        (
            c.pedidas,
            c.canceladas,
            c.planes,
            c.en_curso() + c.pendientes(),
        )
    }
}

impl Drop for Pintores {
    fn drop(&mut self) {
        let (m, cv) = &*self.compartido;
        candado(m).cerrar();
        cv.notify_all();
    }
}

fn trabajar<R>(
    compartido: &Compartido,
    pintar: &(dyn Fn(&Clave, &AtomicBool) -> Option<R> + Send + Sync),
    entregar: &(dyn Fn(Clave, R) + Send + Sync),
) {
    let (m, cv) = &**compartido;
    loop {
        let (k, c) = {
            let mut g = candado(m);
            loop {
                if g.cerrada() {
                    return;
                }
                if let Some(t) = g.tomar() {
                    break t;
                }
                g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
            }
        };
        let hecho = catch_unwind(AssertUnwindSafe(|| pintar(&k, &c)))
            .ok()
            .flatten();
        candado(m).acabar(&k, &c);
        if !c.load(Ordering::Relaxed)
            && let Some(r) = hecho
        {
            entregar(k, r);
        }
    }
}

// ---------------------------------------------------------------------------
// Pintar una

impl Documento {
    /// Alto entre ancho de la hoja `i` (lo que se ve, ya girada).
    pub fn proporcion(&self, i: usize) -> Option<f64> {
        self.tamano_pt(i)
            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
            .map(|(w, h)| h / w)
    }

    /// **Pinta la tesela `k`** (papel blanco, RGBA de [`LADO`] x [`LADO`])
    /// con el motor propio, mirando `cancelar` a medio pintar: la escala es
    /// `factor(nivel) · ancho / ancho_pt` pixeles por punto. Si la hoja no
    /// es del motor propio (la politica, sus avisos), por que no.
    pub fn pintar_tesela(
        &self,
        k: &Clave,
        cancelar: Option<&AtomicBool>,
    ) -> Result<Imagen, NoDibuja> {
        self.usar_propio(k.hoja)?;
        let (pw, _) = self.tamano_pt(k.hoja).ok_or(NoDibuja::Fallo)?;
        if k.ancho == 0 || pw <= 0.0 || k.nivel > NIVEL_MAXIMO || k.x < 0 || k.y < 0 {
            return Err(NoDibuja::Tamano);
        }
        let escala = factor(k.nivel) * k.ancho as f64 / pw;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(BYTES_POR_TESELA)
            .map_err(|_| NoDibuja::Tamano)?;
        rgba.resize(BYTES_POR_TESELA, 0);
        let t = lib::Tesela { x: k.x, y: k.y };
        let r = crate::seguro(|| {
            Some(lib::pintar_tesela(
                &self.d,
                k.hoja,
                escala,
                LADO,
                t,
                &mut rgba,
                Some([255, 255, 255, 255]),
                cancelar,
            ))
        })
        .ok_or(NoDibuja::Fallo)
        .inspect_err(|e| self.si_falla(k.hoja, *e))?;
        let avisos = match r {
            Ok(inf) if inf.cancelado => return Err(NoDibuja::Cancelado),
            Ok(inf) => inf.avisos,
            Err(pixpinpdf::Error::Cancelado) => return Err(NoDibuja::Cancelado),
            Err(pixpinpdf::Error::Clave) => return Err(NoDibuja::Clave),
            Err(_) => {
                self.si_falla(k.hoja, NoDibuja::Fallo);
                return Err(NoDibuja::Fallo);
            }
        };
        if avisos & AVISOS_PARA_WINDOWS != 0 {
            self.no_puede(k.hoja);
            return Err(NoDibuja::NoCubre(avisos));
        }
        Ok(Imagen {
            ancho: LADO,
            alto: LADO,
            rgba,
        })
    }
}

// Las de `TeselasDelPdfTest` de Android (`bbbecf36`, `6ab71a2a`), mas las de
// la cola y la cache de aqui.
#[cfg(test)]
mod pruebas {
    use super::*;

    fn k(hoja: usize, nivel: i32, x: i64, y: i64) -> Clave {
        Clave {
            hoja,
            nivel,
            x,
            y,
            ancho: 2048,
        }
    }

    #[test]
    fn los_niveles_son_los_de_la_libreria_en_pasos_de_raiz_de_dos() {
        assert_eq!(factor(0), 1.0);
        assert!((factor(1) - std::f64::consts::SQRT_2).abs() < 1e-12);
        assert_eq!(factor(2), 2.0);
        assert_eq!(factor(-3), 1.0, "no hay niveles por debajo de la hoja");
        // Hasta un 8 % estirado basta la hoja base.
        assert_eq!(nivel_para(1.0), 0);
        assert_eq!(nivel_para(1.07), 0);
        assert_eq!(nivel_para(1.2), 1);
        assert_eq!(nivel_para(2.0), 2);
        assert_eq!(nivel_para(2.1), 2);
        assert_eq!(nivel_para(2.3), 3);
        // Cada nivel llega a su aumento: nunca se ve blando.
        for a in [1.1, 1.5, 3.0, 7.7, 20.0, 47.0] {
            let n = nivel_para(a);
            assert!(factor(n) * TOLERANCIA >= a - 1e-9, "{a} -> {n}");
            assert!(
                n == 0 || factor(n - 1) * TOLERANCIA < a,
                "{a} -> {n}: sobra"
            );
        }
        assert_eq!(nivel_para(1e9), NIVEL_MAXIMO);
        // Casos negativos: un aumento que no vale es la hoja base.
        assert_eq!(nivel_para(f64::NAN), 0);
        assert_eq!(nivel_para(-2.0), 0);
    }

    #[test]
    fn la_histeresis_no_tira_un_nivel_al_alejar_un_escalon() {
        let a3 = factor(3);
        assert_eq!(nivel_con_histeresis(a3, 0), 3);
        // Alejar un escalon: se queda el 3 (ya pintado y con resolucion de sobra).
        assert_eq!(nivel_con_histeresis(factor(2), 3), 3);
        // Volver a acercar: sigue en el 3, nada que pedir.
        assert_eq!(nivel_con_histeresis(a3, 3), 3);
        // Alejar dos escalones si baja.
        assert_eq!(nivel_con_histeresis(factor(1), 3), 1);
        // Acercar siempre sube.
        assert_eq!(nivel_con_histeresis(factor(4), 3), 4);
        // A su tamano, la hoja base sola: nunca se queda el nivel 1.
        assert_eq!(nivel_con_histeresis(1.0, 1), 0);
    }

    #[test]
    fn las_teselas_de_un_nivel_encajan_sin_costuras_y_sin_redondeos() {
        for n in 1..=NIVEL_MAXIMO {
            let a = caja(n, 3, 5);
            let derecha = caja(n, 4, 5);
            let abajo = caja(n, 3, 6);
            assert_eq!(a.r, derecha.l);
            assert_eq!(a.b, abajo.t);
            assert!((a.w() * factor(n) - LADO as f64).abs() < 1e-9);
        }
        // En coma flotante de verdad: en el nivel 1 una tesela mide 181,02 px
        // de la hoja de referencia, no 181.
        let c = caja(1, 1, 0);
        assert!((c.l - 256.0 / std::f64::consts::SQRT_2).abs() < 1e-9);
        assert!(c.l.fract() > 0.0);
        // La rejilla cubre la hoja entera y no mas de una tesela de sobra.
        let (cols, filas) = rejilla(2048.0, 2896.3, 3);
        assert!(caja(3, cols - 1, 0).r >= 2048.0 && caja(3, cols - 2, 0).r < 2048.0);
        assert!(caja(3, 0, filas - 1).b >= 2896.3 && caja(3, 0, filas - 2).b < 2896.3);
    }

    #[test]
    fn cubren_lo_que_se_ve_del_centro_hacia_fuera_y_sin_salir_de_la_hoja() {
        let visto = Caja {
            l: 500.0,
            t: 700.0,
            r: 900.0,
            b: 1000.0,
        };
        let v = cubren(0, 4, visto, 2048.0, 2896.0, (700.0, 850.0));
        assert!(!v.is_empty());
        // Todo lo que se ve esta cubierto.
        for (x, y) in [(500.5, 700.5), (899.0, 999.0), (700.0, 850.0)] {
            assert!(v.iter().any(|k| {
                let c = caja(k.nivel, k.x, k.y);
                c.l <= x && x < c.r && c.t <= y && y < c.b
            }));
        }
        // La primera es la del centro.
        let c0 = caja(4, v[0].x, v[0].y);
        assert!(c0.l <= 700.0 && 700.0 < c0.r && c0.t <= 850.0 && 850.0 < c0.b);
        // Y van de mas cerca a mas lejos.
        let d = |k: &Clave| {
            let c = caja(k.nivel, k.x, k.y);
            ((c.l + c.r) / 2.0 - 700.0).powi(2) + ((c.t + c.b) / 2.0 - 850.0).powi(2)
        };
        assert!(v.windows(2).all(|w| d(&w[0]) <= d(&w[1]) + 1e-6));
        // En el borde de la hoja no se sale de la rejilla.
        let (cols, filas) = rejilla(2048.0, 2896.0, 4);
        let borde = Caja {
            l: 1900.0,
            t: 2800.0,
            r: 2100.0,
            b: 3000.0,
        };
        let v = cubren(0, 4, borde, 2048.0, 2896.0, (2000.0, 2900.0));
        assert!(
            v.iter()
                .all(|k| k.x < cols && k.y < filas && k.x >= 0 && k.y >= 0)
        );
        // Casos negativos: el nivel 0 es la hoja base; nada que ver, nada.
        assert!(cubren(0, 0, visto, 2048.0, 2896.0, (0.0, 0.0)).is_empty());
        let vacia = Caja {
            l: 5.0,
            t: 5.0,
            r: 5.0,
            b: 9.0,
        };
        assert!(cubren(0, 3, vacia, 2048.0, 2896.0, (0.0, 0.0)).is_empty());
    }

    /// Lo que se ve de una hoja de referencia de 2048 px con una ventana de
    /// 1920 x 1080 a `aumento` (pixeles de pantalla por pixel de referencia),
    /// con la esquina en (`x`, `y`).
    fn ventana(aumento: f64, x: f64, y: f64) -> Caja {
        Caja {
            l: x,
            t: y,
            r: x + 1920.0 / aumento,
            b: y + 1080.0 / aumento,
        }
    }

    #[test]
    fn el_plan_va_por_orden_con_anillo_y_niveles_vecinos_y_respeta_el_presupuesto() {
        let (ancho, alto) = (2048.0, 2896.0);
        let n = 4;
        let visto = ventana(factor(n), 600.0, 900.0);
        let p = plan(2, n, visto, ancho, alto, 400);
        let vistas = cubren(2, n, visto, ancho, alto, (0.0, 0.0)).len();
        // 1. Lo que se ve, primero y entero.
        assert!(
            p[..vistas]
                .iter()
                .all(|k| k.nivel == n && caja(n, k.x, k.y).toca(&visto))
        );
        // 2. El anillo, del mismo nivel, despues.
        let anillo = p
            .iter()
            .filter(|k| k.nivel == n && !caja(n, k.x, k.y).toca(&visto))
            .count();
        assert!(anillo > 0);
        let ultima_del_nivel = p.iter().rposition(|k| k.nivel == n).unwrap();
        // 3 y 4. El de abajo y el de arriba, al final.
        let abajo = p.iter().position(|k| k.nivel == n - 1).unwrap();
        let arriba = p.iter().position(|k| k.nivel == n + 1).unwrap();
        assert!(ultima_del_nivel < abajo && abajo < arriba);
        // Sin repetidos.
        let unicas: HashSet<_> = p.iter().collect();
        assert_eq!(unicas.len(), p.len());
        // El presupuesto corta el anillo y los vecinos, nunca lo que se ve.
        let corto = plan(2, n, visto, ancho, alto, vistas + 3);
        assert_eq!(corto.len(), vistas + 3);
        let minimo = plan(2, n, visto, ancho, alto, 1);
        assert_eq!(minimo.len(), vistas, "lo que se ve entra siempre entero");
        // Casos negativos: a nivel 0 no hay teselas; en el nivel 1 no hay
        // nivel de abajo.
        assert!(plan(2, 0, visto, ancho, alto, 400).is_empty());
        assert!(
            plan(2, 1, ventana(1.3, 0.0, 0.0), ancho, alto, 400)
                .iter()
                .all(|k| k.nivel >= 1)
        );
    }

    #[test]
    fn un_plan_de_pantalla_grande_al_maximo_cabe_y_es_rapido() {
        // Una ventana 4K a lo mas cerca: lo que se ve son unas 130 teselas.
        let (ancho, alto) = (2048.0, 2896.0);
        let n = NIVEL_MAXIMO;
        let visto = Caja {
            l: 1000.0,
            t: 1400.0,
            r: 1000.0 + 3840.0 / factor(n),
            b: 1400.0 + 2160.0 / factor(n),
        };
        let presupuesto = presupuesto(tope_de_memoria(16 << 30, false));
        let t = std::time::Instant::now();
        for _ in 0..100 {
            let p = plan(0, n, visto, ancho, alto, presupuesto);
            assert!(p.len() <= presupuesto.max(200));
        }
        let ms = t.elapsed().as_secs_f64() * 10.0;
        assert!(ms < 20.0, "un plan tarda {ms:.2} ms");
    }

    #[test]
    fn se_dibuja_lo_mejor_que_hay_y_no_lo_tapado() {
        let visto = Caja {
            l: 0.0,
            t: 0.0,
            r: 300.0,
            b: 200.0,
        };
        // Del nivel 2 (128 px por tesela) hacen falta 3x2 para cubrir.
        assert_eq!(cuantas_cubren(2, visto), 6);
        let nivel2: Vec<(Clave, u32)> = (0..2)
            .flat_map(|y| (0..3).map(move |x| (k(0, 2, x, y), 2)))
            .collect();
        let una_del_3 = (k(0, 3, 0, 0), 3);
        let una_del_1 = (k(0, 1, 0, 0), 1);
        let lejana = (k(0, 9, 0, 0), 9);
        // Con el nivel 2 completo, el 1 (debajo) no hace falta; el 3 (mas
        // cerca del 4 que se quiere) va encima; el 9 se pasa de 4 niveles.
        let mut todas = nivel2.clone();
        todas.extend([una_del_3, una_del_1, lejana]);
        let d = a_dibujar(todas, 4, Some(visto));
        let niveles: Vec<i32> = d.iter().map(|(c, _)| c.nivel).collect();
        assert!(!niveles.contains(&1), "{niveles:?}");
        assert!(!niveles.contains(&9), "{niveles:?}");
        assert_eq!(*niveles.last().unwrap(), 3, "lo mas cercano, encima");
        assert_eq!(niveles.iter().filter(|n| **n == 2).count(), 6);
        // Sin el nivel 2 completo, el 1 hace de fondo (mas lejos, debajo).
        let mut incompleto: Vec<(Clave, u32)> = nivel2[..3].to_vec();
        incompleto.extend([una_del_3, una_del_1]);
        let d = a_dibujar(incompleto, 4, Some(visto));
        let niveles: Vec<i32> = d.iter().map(|(c, _)| c.nivel).collect();
        assert_eq!(niveles.first(), Some(&1));
        assert_eq!(niveles.last(), Some(&3));
        // A igual distancia, la mas fina encima.
        let d = a_dibujar(vec![(k(0, 5, 0, 0), 5), (k(0, 3, 0, 0), 3)], 4, None);
        assert_eq!(
            d.iter().map(|(c, _)| c.nivel).collect::<Vec<_>>(),
            vec![3, 5]
        );
        // Caso negativo: lo que no toca lo que se ve no se dibuja.
        let fuera = Caja {
            l: 5000.0,
            t: 5000.0,
            r: 5100.0,
            b: 5100.0,
        };
        assert!(a_dibujar(nivel2, 4, Some(fuera)).is_empty());
    }

    #[test]
    fn las_hojas_que_se_ven_van_antes_que_los_anillos() {
        let (ancho, alto) = (2048.0, 2896.0);
        let arriba = ventana(factor(3), 800.0, 2600.0);
        let abajo = ventana(factor(3), 800.0, 0.0);
        let hojas = [(4, 3, arriba, ancho, alto), (5, 3, abajo, ancho, alto)];
        let p = plan_de_hojas(&hojas, 1000);
        let v4 = cubren(4, 3, arriba, ancho, alto, (0.0, 0.0)).len();
        let v5 = cubren(5, 3, abajo, ancho, alto, (0.0, 0.0)).len();
        // Lo que se ve de las dos, primero (la mas cercana delante).
        assert!(p[..v4].iter().all(|k| k.hoja == 4 && k.nivel == 3));
        assert!(p[v4..v4 + v5].iter().all(|k| k.hoja == 5 && k.nivel == 3));
        // Luego los restos, por turnos.
        assert_eq!(p[v4 + v5].hoja, 4);
        assert_eq!(p[v4 + v5 + 1].hoja, 5);
        // El presupuesto no corta lo que se ve.
        assert_eq!(plan_de_hojas(&hojas, 3).len(), v4 + v5);
        // Una hoja a nivel 0 no pide nada.
        assert!(plan_de_hojas(&[(1, 0, arriba, ancho, alto)], 100).is_empty());
    }

    #[test]
    fn una_tesela_del_borde_se_pone_solo_dentro_de_la_hoja() {
        // Hoja de 400 x 200 de referencia, nivel 2: 800 x 400 px, la ultima
        // columna (768..1024) solo tiene 32 px de hoja.
        let t = Clave {
            hoja: 0,
            nivel: 2,
            x: 3,
            y: 1,
            ancho: 400,
        };
        let (d, f) = recortada(&t, 200.0).unwrap();
        assert_eq!((d.l, d.t, d.r, d.b), (384.0, 128.0, 400.0, 200.0));
        assert_eq!((f.l, f.t, f.r, f.b), (0.0, 0.0, 32.0, 144.0));
        // Una de dentro, entera y en coma flotante.
        let t = Clave {
            nivel: 1,
            x: 1,
            y: 0,
            ..t
        };
        let (d, f) = recortada(&t, 2000.0).unwrap();
        assert!((d.l - 256.0 / std::f64::consts::SQRT_2).abs() < 1e-9);
        assert!((f.r - 256.0).abs() < 1e-9 && f.l == 0.0);
        // Caso negativo: una tesela fuera de la hoja no se pone.
        let fuera = Clave { x: 50, ..t };
        assert!(recortada(&fuera, 200.0).is_none());
    }

    #[test]
    fn la_cache_saca_lo_menos_usado_y_guarda_lo_del_plan() {
        let b = BYTES_POR_TESELA;
        let mut c: Cache<u32> = Cache::nueva(3 * b);
        for x in 0..3 {
            c.poner(k(0, 2, x, 0), x as u32, b);
        }
        assert_eq!((c.cuantas(), c.bytes()), (3, 3 * b));
        // El plan toca la 0: la que se va al entrar otra es la 1.
        c.tocar(&[k(0, 2, 0, 0)]);
        let v = c.version();
        c.poner(k(0, 2, 9, 0), 9, b);
        assert!(c.version() > v);
        assert!(c.contiene(&k(0, 2, 0, 0)));
        assert!(!c.contiene(&k(0, 2, 1, 0)));
        assert_eq!(c.bytes(), 3 * b);
        // El indice por hoja: solo las suyas y de su ancho.
        c.poner(
            Clave {
                ancho: 1024,
                ..k(0, 2, 0, 0)
            },
            7,
            0,
        );
        c.poner(k(5, 2, 0, 0), 5, 0);
        let mut de0: Vec<u32> = c.de_la_hoja(0, 2048).into_iter().map(|(_, v)| v).collect();
        de0.sort();
        assert_eq!(de0, vec![0, 2, 9]);
        assert_eq!(c.de_la_hoja(5, 2048).len(), 1);
        assert!(c.de_la_hoja(7, 2048).is_empty());
        // Con poca memoria: a la mitad, y luego todo.
        c.a_la_mitad();
        assert!(c.bytes() <= 3 * b / 2);
        c.vaciar();
        assert_eq!((c.cuantas(), c.bytes()), (0, 0));
        assert!(c.de_la_hoja(0, 2048).is_empty());
        // Un tope menor recorta al momento.
        let mut c: Cache<u8> = Cache::nueva(10 * b);
        for x in 0..10 {
            c.poner(k(1, 3, x, 0), 0, b);
        }
        c.poner_tope(4 * b);
        assert_eq!(c.cuantas(), 4);
        assert!(c.contiene(&k(1, 3, 9, 0)), "se quedan las ultimas");
    }

    #[test]
    fn los_hilos_del_perfil_no_pasan_de_los_nucleos_grandes() {
        // Intel de 12.ª: 6 grandes (clase 1) y 8 pequenos (clase 0), 20
        // logicos. Cuatro hilos caben en los grandes.
        let alder: Vec<u8> = [1u8; 6].into_iter().chain([0u8; 8]).collect();
        assert_eq!(nucleos_grandes(&alder), Some(6));
        assert_eq!(hilos_del_perfil(4, 20, &alder), 4);
        // Un portatil de 2 grandes y 8 pequenos: dos hilos, no cuatro.
        let u: Vec<u8> = [1u8; 2].into_iter().chain([0u8; 8]).collect();
        assert_eq!(hilos_del_perfil(4, 12, &u), 2);
        // Todos iguales, o sin saberlo: lo de siempre.
        assert_eq!(nucleos_grandes(&[0; 8]), None);
        assert_eq!(hilos_del_perfil(4, 16, &[0; 8]), cuantos_hilos(4, 16));
        assert_eq!(hilos_del_perfil(4, 4, &[]), cuantos_hilos(4, 4));
        // Nunca menos de uno, ni mas de lo que deja la memoria.
        assert_eq!(hilos_del_perfil(1, 20, &alder), 1);
        assert_eq!(hilos_del_perfil(0, 2, &u), 1);
    }

    #[test]
    fn el_tope_segun_la_memoria_y_los_hilos_dejan_dos_nucleos() {
        assert_eq!(tope_de_memoria(4 << 30, false), (4usize << 30) / 24);
        assert_eq!(tope_de_memoria(16 << 30, false), 256 << 20);
        assert_eq!(tope_de_memoria(64 << 30, false), 256 << 20);
        assert_eq!(tope_de_memoria(512 << 20, false), 32 << 20);
        assert_eq!(tope_de_memoria(4 << 30, true), 64 << 20);
        assert_eq!(tope_de_memoria(1 << 30, true), 32 << 20);
        assert_eq!(tope_de_memoria(0, false), 256 << 20);
        // Lo que se ve de una 4K entra: 130 teselas son 34 MB.
        assert!(presupuesto(tope_de_memoria(4 << 30, true)) >= 130);
        assert_eq!(presupuesto(0), 24);
        assert_eq!(cuantos_hilos(4, 16), 4);
        assert_eq!(cuantos_hilos(4, 4), 2);
        assert_eq!(cuantos_hilos(4, 2), 1);
        assert_eq!(cuantos_hilos(0, 8), 1);
        assert_eq!(cuantos_hilos(9, 64), 4);
    }

    #[test]
    fn la_cola_cancela_lo_que_deja_de_verse_y_no_repite_lo_que_sigue() {
        let mut c = ColaDeTeselas::default();
        let plan1: Vec<Clave> = (0..5).map(|x| k(0, 3, x, 0)).collect();
        c.pedir(&plan1, |_| false);
        let (a, ca) = c.tomar().unwrap();
        let (b, cb) = c.tomar().unwrap();
        assert_eq!((a, b), (plan1[0], plan1[1]));
        assert_eq!(c.en_curso(), 2);
        // Al moverse: la 0 sigue queriendose, la 1 no; la 3 ya esta guardada.
        let plan2 = vec![plan1[0], plan1[3], plan1[4], k(0, 3, 7, 0), plan1[4]];
        c.pedir(&plan2, |k| *k == plan1[3]);
        assert!(!ca.load(Ordering::Relaxed), "la que sigue no se cancela");
        assert!(cb.load(Ordering::Relaxed), "la que dejo de verse, si");
        assert_eq!(c.canceladas, 1);
        // Lo pendiente: sin la en curso, sin la guardada, sin repetidas.
        let resto: Vec<Clave> = std::iter::from_fn(|| c.tomar().map(|(k, _)| k)).collect();
        assert_eq!(resto, vec![plan1[4], k(0, 3, 7, 0)]);
        assert_eq!(c.pedidas, 6, "cinco del primero y una nueva");
        // Acabar con una bandera vieja no quita la nueva.
        c.acabar(&b, &cb);
        c.acabar(&a, &Arc::new(AtomicBool::new(false)));
        assert_eq!(c.en_curso(), 3);
        c.acabar(&a, &ca);
        assert_eq!(c.en_curso(), 2);
        // Cerrada: todo cancelado y nada mas que tomar.
        c.pedir(&plan1, |_| false);
        c.cerrar();
        assert!(c.tomar().is_none());
        assert_eq!(c.en_curso(), 0);
        // Caso negativo: una lista vacia lo cancela todo.
        let mut c = ColaDeTeselas::default();
        c.pedir(&plan1, |_| false);
        let (_, f) = c.tomar().unwrap();
        c.pedir(&[], |_| false);
        assert!(f.load(Ordering::Relaxed));
        assert!(c.tomar().is_none());
    }
}
