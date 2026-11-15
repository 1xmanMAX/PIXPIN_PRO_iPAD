//! El **modelo 3D** de un plano: una malla por entidad (solidos ACIS, MESH,
//! mallas de caras, 3DFACE y las entidades planas con espesor), agrupadas en
//! bloques y colocadas con ejemplares (INSERT/MINSERT con su transformacion
//! 3D completa), con la capa y el color resueltos como en AutoCAD (capa 0 y
//! *PorBloque* heredan del INSERT).

// Aritmetica de vectores y matrices de tamano fijo.
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;

use super::superficie::{cruz, por, resta, suma};
use super::{brep, subd, Malla};
use crate::acis::unitario;
use crate::color::{aci_a_rgb, Color};
use crate::error::Resultado;
use crate::geom::{ocs, Matriz};
use crate::modelo::*;

/// Como sacar el modelo 3D.
#[derive(Debug, Clone)]
pub struct Opciones3d {
    /// Desvio maximo de las cuerdas respecto al tamano de cada solido.
    pub tolerancia_relativa: f64,
    /// Desvio maximo absoluto (en unidades del plano); 0 = solo el relativo.
    pub tolerancia: f64,
    /// Angulo maximo entre normales vecinas (radianes).
    pub angulo: f64,
    /// Incluir lo que esta en capas apagadas o congeladas.
    pub capas_ocultas: bool,
    /// Niveles de suavizado de los MESH (`None`: los que pide el plano).
    pub nivel_mesh: Option<u32>,
    /// Tope de triangulos de todo el modelo (las mallas de bloque cuentan
    /// una vez).
    pub max_triangulos: usize,
    /// Profundidad maxima de bloques anidados.
    pub max_profundidad: u8,
    /// Hilos para teselar los solidos ACIS de [`modelo`] a la vez (cada
    /// entidad, en uno): 0 = los que tenga la maquina (hasta 8), 1 = sin
    /// hilos. En Wasm siempre va en uno. El resultado es el mismo.
    pub hilos: usize,
}

impl Default for Opciones3d {
    fn default() -> Self {
        Opciones3d::nivel(2)
    }
}

impl Opciones3d {
    /// Niveles de detalle: 0 bajo (vistas previas), 1 medio, 2 alto (por
    /// defecto), 3 maximo.
    pub fn nivel(n: u8) -> Opciones3d {
        let (rel, ang, mesh) = match n {
            0 => (1e-2, 0.7, Some(0)),
            1 => (3e-3, 0.45, Some(1)),
            2 => (1e-3, 0.3, None),
            _ => (2e-4, 0.15, None),
        };
        Opciones3d {
            tolerancia_relativa: rel,
            tolerancia: 0.0,
            angulo: ang,
            capas_ocultas: false,
            nivel_mesh: mesh,
            max_triangulos: 20_000_000,
            max_profundidad: 16,
            hilos: 0,
        }
    }
}

/// Una malla colocada de una entidad.
#[derive(Debug, Clone, PartialEq)]
pub struct Parte {
    pub handle: u64,
    /// Nombre DXF de la entidad (`3DSOLID`, `MESH`, `LINE`...).
    pub tipo: String,
    /// Indice en [`Modelo3d::mallas`].
    pub malla: u32,
    /// Indice en [`Modelo3d::capas`]; `None` = capa 0 dentro de un bloque
    /// (toma la del INSERT).
    pub capa: Option<u32>,
    /// RGBA; `None` = *PorBloque* (el del INSERT).
    pub color: Option<[u8; 4]>,
}

/// Una referencia a un bloque (INSERT, o una celda de un MINSERT).
#[derive(Debug, Clone, PartialEq)]
pub struct Ejemplar {
    pub handle: u64,
    /// Indice en [`Modelo3d::bloques`].
    pub bloque: u32,
    /// Del sistema del bloque al del que lo contiene.
    pub matriz: Matriz,
    pub capa: Option<u32>,
    pub color: Option<[u8; 4]>,
}

/// Lo 3D de un bloque (o del espacio modelo).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bloque3d {
    pub nombre: String,
    pub partes: Vec<Parte>,
    pub ejemplares: Vec<Ejemplar>,
}

/// Una capa con su color y si se ve.
#[derive(Debug, Clone, PartialEq)]
pub struct Capa3d {
    pub nombre: String,
    pub color: [u8; 4],
    pub visible: bool,
}

/// Cuanto salio de cada cosa.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Informe3d {
    /// Entidades con malla, por tipo.
    pub por_tipo: Vec<(String, usize)>,
    /// Caras de solidos ACIS: exactas, aproximadas, fallidas.
    pub caras_exactas: usize,
    pub caras_aproximadas: usize,
    pub caras_fallidas: usize,
    /// Modelos ACIS que no se pudieron leer.
    pub acis_rotos: usize,
    /// Se paro por el tope de triangulos.
    pub truncado: bool,
}

/// El modelo 3D de un plano.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Modelo3d {
    pub mallas: Vec<Malla>,
    /// Los bloques que usan los ejemplares.
    pub bloques: Vec<Bloque3d>,
    /// El espacio modelo.
    pub modelo: Bloque3d,
    pub capas: Vec<Capa3d>,
    /// Caja del modelo entero en el sistema del mundo.
    pub caja: Option<(P3, P3)>,
    /// Metros por unidad del plano (de `$INSUNITS`; 1 si no la trae).
    pub metros_por_unidad: f64,
    pub informe: Informe3d,
}

/// Lo que recibe [`Modelo3d::recorrer`] por cada parte: la parte, su
/// matriz al mundo, su capa y su color ya resueltos.
pub type Visita<'a> = dyn FnMut(&Parte, &Matriz, u32, [u8; 4]) + 'a;

/// Una malla ya puesta en el mundo (con [`Modelo3d::aplanar`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MallaColocada {
    pub handle: u64,
    pub tipo: String,
    pub capa: u32,
    pub color: [u8; 4],
    pub malla: Malla,
}

impl Modelo3d {
    /// Triangulos de todas las mallas (sin contar las repeticiones).
    pub fn triangulos(&self) -> usize {
        self.mallas.iter().map(Malla::triangulos).sum()
    }

    /// Recorre las partes visibles ya en el mundo: `f(parte, matriz, capa,
    /// color)`.
    pub fn recorrer(&self, f: &mut Visita) {
        self.recorrer_bloque(&self.modelo, &Matriz::IDENTIDAD, 0, [255; 4], 0, f);
    }

    fn recorrer_bloque(
        &self,
        b: &Bloque3d,
        m: &Matriz,
        capa: u32,
        color: [u8; 4],
        prof: u8,
        f: &mut Visita,
    ) {
        if prof > 32 {
            return;
        }
        for p in &b.partes {
            let c = p.capa.unwrap_or(capa);
            let col = p.color.unwrap_or(color);
            f(p, m, c, col);
        }
        for e in &b.ejemplares {
            let Some(hijo) = self.bloques.get(e.bloque as usize) else {
                continue;
            };
            let c = e.capa.unwrap_or(capa);
            let col = e.color.unwrap_or(color);
            if self.capas.get(c as usize).is_some_and(|x| !x.visible) {
                continue;
            }
            self.recorrer_bloque(hijo, &m.por(&e.matriz), c, col, prof + 1, f);
        }
    }

    /// Todas las mallas en el mundo (sin ejemplares: cada repeticion es una
    /// copia), hasta `max_triangulos`.
    pub fn aplanar(&self, max_triangulos: usize) -> Vec<MallaColocada> {
        let mut r = Vec::new();
        let mut total = 0usize;
        self.recorrer(&mut |p, m, capa, color| {
            let Some(base) = self.mallas.get(p.malla as usize) else {
                return;
            };
            if total + base.triangulos() > max_triangulos {
                return;
            }
            total += base.triangulos();
            r.push(MallaColocada {
                handle: p.handle,
                tipo: p.tipo.clone(),
                capa,
                color,
                malla: transformar(base, m),
            });
        });
        r
    }
}

/// Una malla por una matriz (las normales con su parte lineal).
pub fn transformar(m: &Malla, t: &Matriz) -> Malla {
    if t.es_identidad() {
        return m.clone();
    }
    let mut r = m.clone();
    for p in &mut r.posiciones {
        *p = t.punto(*p);
    }
    for n in &mut r.normales {
        *n = unitario(t.vector(*n)).unwrap_or(*n);
    }
    if determinante(t) < 0.0 {
        for x in r.indices.chunks_exact_mut(3) {
            x.swap(1, 2);
        }
    }
    r
}

fn determinante(t: &Matriz) -> f64 {
    let a = &t.0;
    a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
}

/// Metros por unidad de `$INSUNITS`.
pub fn metros_por_unidad(insunits: i16) -> f64 {
    match insunits {
        1 => 0.0254,
        2 => 0.3048,
        3 => 1609.344,
        4 => 0.001,
        5 => 0.01,
        6 => 1.0,
        7 => 1000.0,
        8 => 0.0254e-6,
        9 => 0.0254e-3,
        10 => 0.9144,
        11 => 1e-10,
        12 => 1e-9,
        13 => 1e-6,
        14 => 0.1,
        15 => 10.0,
        16 => 100.0,
        17 => 1e9,
        18 => 1.495_978_707e11,
        19 => 9.460_730_472_580_8e15,
        20 => 3.085_677_581e16,
        // Pie topografico de EE. UU.
        21 => 1200.0 / 3937.0,
        _ => 1.0,
    }
}

/// La matriz de un INSERT (celda `i`, `j` si es un MINSERT): del bloque al
/// que lo contiene. El punto de insercion va en el OCS de su normal.
pub fn matriz_insercion(
    pos: P3,
    escala: P3,
    giro: f64,
    normal: P3,
    base: P3,
    celda: (f64, f64),
) -> Matriz {
    ocs(normal)
        .por(&Matriz::traslacion(pos))
        .por(&Matriz::giro_z(giro))
        .por(&Matriz::traslacion([celda.0, celda.1, 0.0]))
        .por(&Matriz::escala(escala))
        .por(&Matriz::traslacion([-base[0], -base[1], -base[2]]))
}

struct Constructor<'a> {
    d: &'a Dibujo,
    o: &'a Opciones3d,
    m: Modelo3d,
    /// Bloque del plano -> bloque 3D (`None`: vacio en 3D).
    hechos: HashMap<usize, Option<u32>>,
    en_curso: Vec<usize>,
    triangulos: usize,
    tipos: HashMap<String, usize>,
    /// Los solidos ACIS ya teselados (en hilos), por la direccion de su
    /// entidad.
    previas: HashMap<usize, Resultado<Option<MallaEntidad>>>,
    ix: crate::modelo::IndiceBloques,
}

fn rgba(c: u32, transparencia: Option<u8>) -> [u8; 4] {
    [
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        255 - transparencia.unwrap_or(0),
    ]
}

/// El modelo 3D del espacio modelo de un plano.
pub fn modelo(d: &Dibujo, o: &Opciones3d) -> Modelo3d {
    let mut c = Constructor {
        d,
        o,
        m: Modelo3d {
            metros_por_unidad: metros_por_unidad(d.cabecera.insunits),
            capas: d
                .capas
                .iter()
                .map(|x| Capa3d {
                    nombre: x.nombre.clone(),
                    color: rgba(x.color.rgb().unwrap_or(0xffffff), None),
                    visible: x.visible(),
                })
                .collect(),
            ..Default::default()
        },
        hechos: HashMap::new(),
        ix: crate::modelo::IndiceBloques::nuevo(d),
        en_curso: Vec::new(),
        triangulos: 0,
        tipos: HashMap::new(),
        previas: teselar_en_hilos(d, o),
    };
    if let Some(i) = d.indice_modelo() {
        c.en_curso.push(i);
        let b = c.bloque3d(i, true, 0);
        c.m.modelo = b;
    }
    let mut por_tipo: Vec<(String, usize)> = c.tipos.into_iter().collect();
    por_tipo.sort();
    c.m.informe.por_tipo = por_tipo;
    let mut m = c.m;
    m.caja = caja(&m);
    m
}

/// La caja del modelo: las esquinas de la caja de cada malla puestas en el
/// mundo.
fn caja(m: &Modelo3d) -> Option<(P3, P3)> {
    let cajas: Vec<Option<(P3, P3)>> = m.mallas.iter().map(Malla::caja).collect();
    let mut a = [f64::INFINITY; 3];
    let mut b = [f64::NEG_INFINITY; 3];
    m.recorrer(&mut |p, t, _, _| {
        let Some(Some((lo, hi))) = cajas.get(p.malla as usize) else {
            return;
        };
        for k in 0..8 {
            let q = [
                if k & 1 == 0 { lo[0] } else { hi[0] },
                if k & 2 == 0 { lo[1] } else { hi[1] },
                if k & 4 == 0 { lo[2] } else { hi[2] },
            ];
            let w = t.punto(q);
            for j in 0..3 {
                a[j] = a[j].min(w[j]);
                b[j] = b[j].max(w[j]);
            }
        }
    });
    (a[0] <= b[0]).then_some((a, b))
}

impl Constructor<'_> {
    /// La capa de una entidad: `None` si es la 0 dentro de un bloque.
    fn capa(&self, e: &Entidad, es_modelo: bool) -> Option<u32> {
        let c = self.d.capa_de(e);
        if !es_modelo && c.nombre == "0" {
            None
        } else {
            Some(e.capa)
        }
    }

    fn color(&self, e: &Entidad, capa: Option<u32>) -> Option<[u8; 4]> {
        match e.color {
            Color::PorBloque => None,
            Color::PorCapa => {
                let c = capa?;
                let rgb = self
                    .d
                    .capas
                    .get(c as usize)
                    .and_then(|x| x.color.rgb())
                    .unwrap_or(0xffffff);
                Some(rgba(rgb, e.transparencia))
            }
            Color::Indice(i) => Some(rgba(aci_a_rgb(i), e.transparencia)),
            Color::Rgb(x) => Some(rgba(x, e.transparencia)),
        }
    }

    fn oculta(&self, e: &Entidad) -> bool {
        e.invisible || (!self.o.capas_ocultas && !self.d.capa_de(e).visible())
    }

    fn bloque3d(&mut self, i: usize, es_modelo: bool, prof: u8) -> Bloque3d {
        let mut b = Bloque3d {
            nombre: self
                .d
                .bloques
                .get(i)
                .map(|b| b.nombre.clone())
                .unwrap_or_default(),
            ..Default::default()
        };
        let Some(bloque) = self.d.bloques.get(i) else {
            return b;
        };
        for e in &bloque.entidades {
            if self.oculta(e) && (es_modelo || self.d.capa_de(e).nombre != "0") {
                continue;
            }
            let capa = self.capa(e, es_modelo);
            let color = self.color(e, capa);
            if let Forma::Insercion(fv) = &e.forma {
                let Insercion {
                    bloque: nombre,
                    pos,
                    escala,
                    giro,
                    normal,
                    columnas,
                    filas,
                    esp_columnas,
                    esp_filas,
                    ..
                } = &**fv;
                let Some(k) = self.ix.get(nombre) else {
                    continue;
                };
                let Some(hijo) = self.bloque_hecho(k, prof + 1) else {
                    continue;
                };
                let base = self.d.bloques.get(k).map_or([0.0; 3], |x| x.base);
                let (nc, nf) = ((*columnas).clamp(1, 1000), (*filas).clamp(1, 1000));
                for fi in 0..nf {
                    for co in 0..nc {
                        b.ejemplares.push(Ejemplar {
                            handle: e.handle,
                            bloque: hijo,
                            matriz: matriz_insercion(
                                *pos,
                                *escala,
                                *giro,
                                *normal,
                                base,
                                (co as f64 * esp_columnas, fi as f64 * esp_filas),
                            ),
                            capa,
                            color,
                        });
                    }
                }
                continue;
            }
            if self.triangulos >= self.o.max_triangulos {
                self.m.informe.truncado = true;
                continue;
            }
            let Some(malla) = self.malla_de(e) else {
                continue;
            };
            if malla.vacia() {
                continue;
            }
            self.triangulos += malla.triangulos();
            *self.tipos.entry(e.tipo().to_string()).or_default() += 1;
            b.partes.push(Parte {
                handle: e.handle,
                tipo: e.tipo().to_string(),
                malla: self.m.mallas.len() as u32,
                capa,
                color,
            });
            self.m.mallas.push(malla);
        }
        b
    }

    /// El bloque 3D de un bloque del plano (`None` si no tiene nada 3D o
    /// es un ciclo).
    fn bloque_hecho(&mut self, i: usize, prof: u8) -> Option<u32> {
        if let Some(x) = self.hechos.get(&i) {
            return *x;
        }
        if prof > self.o.max_profundidad || self.en_curso.contains(&i) {
            return None;
        }
        self.en_curso.push(i);
        let b = self.bloque3d(i, false, prof);
        self.en_curso.pop();
        let r = if b.partes.is_empty() && b.ejemplares.is_empty() {
            None
        } else {
            self.m.bloques.push(b);
            Some((self.m.bloques.len() - 1) as u32)
        };
        self.hechos.insert(i, r);
        r
    }

    fn malla_de(&mut self, e: &Entidad) -> Option<Malla> {
        let max = self.o.max_triangulos.saturating_sub(self.triangulos);
        let r = match self.previas.remove(&direccion(e)) {
            // Teselada antes con todo el tope: si ya no cabe, se deja.
            Some(Ok(Some(x))) if x.malla.triangulos() > max => {
                self.m.informe.truncado = true;
                return None;
            }
            Some(r) => r,
            None => malla_con_tope(e, self.o, max),
        };
        match r {
            Ok(Some(x)) => {
                self.m.informe.caras_exactas += x.informe.exactas;
                self.m.informe.caras_aproximadas += x.informe.aproximadas;
                self.m.informe.caras_fallidas += x.informe.fallidas;
                Some(x.malla)
            }
            Ok(None) => None,
            Err(_) => {
                self.m.informe.acis_rotos += 1;
                None
            }
        }
    }
}

fn direccion(e: &Entidad) -> usize {
    std::ptr::from_ref(e) as usize
}

/// Los solidos ACIS que [`modelo`] va a teselar: los visibles del espacio
/// modelo y de los bloques que inserta (cada bloque, una vez).
fn acis_alcanzables<'a>(d: &'a Dibujo, o: &Opciones3d) -> Vec<&'a Entidad> {
    struct Busca<'a, 'o> {
        d: &'a Dibujo,
        o: &'o Opciones3d,
        ix: crate::modelo::IndiceBloques,
        vistos: std::collections::HashSet<usize>,
        r: Vec<&'a Entidad>,
    }
    impl<'a> Busca<'a, '_> {
        fn bloque(&mut self, i: usize, es_modelo: bool, prof: u8) {
            if prof > self.o.max_profundidad.saturating_add(1) || !self.vistos.insert(i) {
                return;
            }
            let d = self.d;
            let Some(b) = d.bloques.get(i) else { return };
            for e in &b.entidades {
                let capa = d.capa_de(e);
                let oculta = e.invisible || (!self.o.capas_ocultas && !capa.visible());
                if oculta && (es_modelo || capa.nombre != "0") {
                    continue;
                }
                match (&e.forma, e.tres_d.as_deref()) {
                    (Forma::Insercion(ins), _) => {
                        if let Some(k) = self.ix.get(&ins.bloque) {
                            self.bloque(k, false, prof + 1);
                        }
                    }
                    (_, Some(Geom3d::Acis(_))) => self.r.push(e),
                    _ => {}
                }
            }
        }
    }
    let Some(i) = d.indice_modelo() else {
        return Vec::new();
    };
    let mut b = Busca {
        d,
        o,
        ix: crate::modelo::IndiceBloques::nuevo(d),
        vistos: std::collections::HashSet::new(),
        r: Vec::new(),
    };
    b.bloque(i, true, 0);
    b.r
}

/// Tesela los solidos ACIS del plano repartidos en hilos (cada entidad es
/// independiente de las demas). Sin hilos (uno solo, Wasm, o un solo
/// solido) no hace nada: se teselan al recorrer.
fn teselar_en_hilos(d: &Dibujo, o: &Opciones3d) -> HashMap<usize, Resultado<Option<MallaEntidad>>> {
    let mut r = HashMap::new();
    #[cfg(not(target_family = "wasm"))]
    {
        let hilos = match o.hilos {
            0 => std::thread::available_parallelism()
                .map_or(1, |n| n.get())
                .min(8),
            n => n.min(64),
        };
        if hilos < 2 {
            return r;
        }
        let entidades = acis_alcanzables(d, o);
        let hilos = hilos.min(entidades.len());
        if hilos < 2 {
            return r;
        }
        let siguiente = std::sync::atomic::AtomicUsize::new(0);
        let hechas: Vec<Vec<(usize, Resultado<Option<MallaEntidad>>)>> = std::thread::scope(|s| {
            let trabajo = || {
                let mut v = Vec::new();
                loop {
                    let i = siguiente.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(e) = entidades.get(i) else { break };
                    v.push((direccion(e), malla_con_tope(e, o, o.max_triangulos)));
                }
                v
            };
            let lanzados: Vec<_> = (0..hilos)
                .filter_map(|_| {
                    std::thread::Builder::new()
                        .stack_size(16 << 20)
                        .spawn_scoped(s, trabajo)
                        .ok()
                })
                .collect();
            // Un hilo que no arranca o que se cae deja sus entidades para
            // el recorrido, que las tesela como siempre.
            lanzados.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (k, x) in hechas.into_iter().flatten() {
            r.insert(k, x);
        }
    }
    #[cfg(target_family = "wasm")]
    {
        let _ = (d, o);
    }
    r
}

/// La malla de una entidad sola, con lo que paso al teselarla.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MallaEntidad {
    /// En el sistema de la entidad (el de su bloque): sin la matriz de
    /// ningun INSERT.
    pub malla: Malla,
    /// Caras ACIS exactas, aproximadas y fallidas (ceros si no es ACIS).
    pub informe: brep::Informe,
}

/// Si una entidad tiene algo que ensenar en 3D por si misma (un INSERT no:
/// lo tiene su bloque).
pub fn es_3d(e: &Entidad) -> bool {
    match (e.tres_d.as_deref(), &e.forma) {
        (Some(Geom3d::Acis(_) | Geom3d::Subd(_)), _) => true,
        (_, Forma::Cara3d { .. } | Forma::Malla { .. }) => true,
        (
            esp,
            Forma::Linea { .. }
            | Forma::Punto { .. }
            | Forma::Circulo { .. }
            | Forma::Arco { .. }
            | Forma::Solido { .. }
            | Forma::Polilinea {
                tipo: TipoPolilinea::Ligera | TipoPolilinea::D2,
                ..
            },
        ) => espesor(esp).is_some(),
        _ => false,
    }
}

/// **La malla 3D de una entidad**, en las coordenadas de la entidad (las de
/// su bloque): no despliega bloques ni aplica la matriz de ningun INSERT,
/// que pone quien llama (con [`matriz_insercion`] y [`transformar`], o con
/// la suya). Para quien recorre el plano por su cuenta, como el visor de
/// Android; [`modelo`] hace lo mismo para todo el plano.
///
/// - `Ok(Some(..))`: solidos y superficies ACIS, MESH (con `o.nivel_mesh`),
///   mallas de caras, 3DFACE y lo que tiene espesor.
/// - `Ok(None)`: la entidad no tiene nada 3D (tambien un INSERT).
/// - `Err(..)`: su modelo ACIS no se pudo leer.
///
/// Usa de `o` las tolerancias, el angulo, `nivel_mesh` y `max_triangulos`
/// (aqui, el tope de esta entidad); las capas ocultas las decide quien
/// llama.
pub fn malla_de_entidad(e: &Entidad, o: &Opciones3d) -> Resultado<Option<MallaEntidad>> {
    malla_con_tope(e, o, o.max_triangulos)
}

fn malla_con_tope(e: &Entidad, o: &Opciones3d, max: usize) -> Resultado<Option<MallaEntidad>> {
    let simple = |m: Option<Malla>| {
        Ok(m.map(|malla| MallaEntidad {
            malla,
            informe: brep::Informe::default(),
        }))
    };
    simple(match (e.tres_d.as_deref(), &e.forma) {
        (Some(Geom3d::Acis(a)), _) => {
            let modelo = crate::acis::leer(a, &crate::acis::LimitesAcis::default())?;
            let mut malla = Malla::default();
            let tam = brep::tamano(&modelo);
            let mut tol = tam * o.tolerancia_relativa;
            if o.tolerancia > 0.0 {
                tol = tol.min(o.tolerancia);
            }
            let c = brep::Calidad {
                tolerancia: tol,
                angulo: o.angulo,
                max_triangulos: max,
            };
            let informe = brep::teselar(&modelo, &c, &mut malla);
            return Ok(Some(MallaEntidad { malla, informe }));
        }
        (Some(Geom3d::Subd(s)), _) => Some(subd::malla(s, o.nivel_mesh, max)),
        (esp, Forma::Linea { a, b }) => espesor(esp).map(|(h, n)| {
            let mut m = Malla::default();
            pared(&mut m, &[*a, *b], por(n, h));
            m
        }),
        // Un punto con espesor es una raya a lo largo de su extrusion: una
        // pared sin ancho no se ve, asi que va como una aguja fina.
        (esp, Forma::Punto { p, .. }) => espesor(esp).map(|(h, n)| aguja(*p, por(n, h))),
        (
            esp,
            Forma::Circulo {
                centro,
                radio,
                normal,
            },
        ) => espesor(esp).map(|(h, _)| {
            let pts = arco_ocs(*centro, *radio, 0.0, std::f64::consts::TAU, o, true);
            cilindro_ocs(&pts, *normal, h)
        }),
        (
            esp,
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            },
        ) => espesor(esp).map(|(h, _)| {
            let mut f = *fin;
            while f <= *inicio {
                f += std::f64::consts::TAU;
            }
            let pts = arco_ocs(*centro, *radio, *inicio, f, o, false);
            muros_ocs(&pts, *normal, h, false)
        }),
        (
            esp,
            Forma::Polilinea {
                tipo: TipoPolilinea::Ligera | TipoPolilinea::D2,
                vertices,
                cerrada,
                elevacion,
                normal,
                ..
            },
        ) => espesor(esp).map(|(h, _)| {
            let pts = polilinea_ocs(vertices, *cerrada, *elevacion, o);
            muros_ocs(&pts, *normal, h, false)
        }),
        (esp, Forma::Solido(s)) => espesor(esp).map(|(h, _)| {
            let (esquinas, normal) = (&s.esquinas, &s.normal);
            let t = ocs(*normal);
            let base: Vec<P3> = [esquinas[0], esquinas[1], esquinas[3], esquinas[2]]
                .iter()
                .map(|p| t.punto(*p))
                .collect();
            prisma(&base, por(unitario(*normal).unwrap_or(Z), h))
        }),
        (_, Forma::Cara3d(c)) => {
            let mut m = Malla::default();
            poligono(&mut m, &c.esquinas);
            m.dos_caras = true;
            Some(m)
        }
        (_, Forma::Malla { vertices, caras }) => {
            let mut m = Malla::default();
            for c in caras {
                let pts: Vec<P3> = c
                    .iter()
                    .filter(|&&i| i != 0)
                    .filter_map(|&i| {
                        vertices
                            .get((i.unsigned_abs() as usize).checked_sub(1)?)
                            .copied()
                    })
                    .collect();
                if pts.len() >= 3 {
                    poligono(&mut m, &pts);
                }
            }
            m.dos_caras = true;
            Some(m)
        }
        _ => None,
    })
}

/// La caja 3D de una entidad ACIS o MESH sin teselarla (en sus
/// coordenadas); `None` si no es ninguna de las dos o no se puede leer.
pub fn caja_de_entidad(e: &Entidad) -> Option<(P3, P3)> {
    match e.tres_d.as_deref()? {
        Geom3d::Acis(a) => {
            let m = crate::acis::leer(a, &crate::acis::LimitesAcis::default()).ok()?;
            brep::caja(&m)
        }
        Geom3d::Subd(s) => {
            let mut lo = [f64::INFINITY; 3];
            let mut hi = [f64::NEG_INFINITY; 3];
            for p in s
                .vertices
                .iter()
                .filter(|p| p.iter().all(|x| x.is_finite()))
            {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            (lo[0] <= hi[0]).then_some((lo, hi))
        }
        Geom3d::Espesor { .. } => None,
    }
}

/// Las aristas de una entidad 3D como polilineas (para verla en alambre,
/// por ejemplo en planta): las de un cuerpo ACIS troceadas con `tolerancia`
/// (0 = la milesima de su tamano) y las de la caja de control de un MESH.
/// En las coordenadas de la entidad, como [`malla_de_entidad`].
pub fn aristas_de_entidad(e: &Entidad, tolerancia: f64) -> Vec<Vec<P3>> {
    match e.tres_d.as_deref() {
        Some(Geom3d::Acis(a)) => {
            let Ok(m) = crate::acis::leer(a, &crate::acis::LimitesAcis::default()) else {
                return Vec::new();
            };
            brep::aristas(&m, tolerancia, 0.3)
        }
        Some(Geom3d::Subd(s)) => {
            let mut vistas = std::collections::HashSet::new();
            let mut r = Vec::new();
            for c in &s.caras {
                for k in 0..c.len() {
                    let (Some(&a), Some(&b)) = (c.get(k), c.get((k + 1) % c.len())) else {
                        continue;
                    };
                    if a == b || !vistas.insert((a.min(b), a.max(b))) {
                        continue;
                    }
                    if let (Some(&p), Some(&q)) =
                        (s.vertices.get(a as usize), s.vertices.get(b as usize))
                    {
                        r.push(vec![p, q]);
                    }
                }
            }
            r
        }
        _ => Vec::new(),
    }
}

fn espesor(e: Option<&Geom3d>) -> Option<(f64, P3)> {
    match e? {
        Geom3d::Espesor { espesor, extrusion } if *espesor != 0.0 => {
            Some((*espesor, unitario(*extrusion).unwrap_or(Z)))
        }
        _ => None,
    }
}

/// Puntos (en OCS) de un arco.
fn arco_ocs(c: P3, r: f64, a0: f64, a1: f64, o: &Opciones3d, cerrado: bool) -> Vec<P3> {
    let tol = (r.abs() * o.tolerancia_relativa * 2.0).max(1e-12);
    let n = crate::geom::tramos_arco(r, a1 - a0, tol, 1024)
        .max(((a1 - a0).abs() / o.angulo.max(1e-3)).ceil() as usize)
        .clamp(if cerrado { 8 } else { 1 }, 1024);
    (0..=n)
        .map(|i| {
            let t = a0 + (a1 - a0) * i as f64 / n as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin(), c[2]]
        })
        .collect()
}

/// Puntos (en OCS) de una polilinea 2D con bultos.
fn polilinea_ocs(v: &Vertices, cerrada: bool, elev: f64, o: &Opciones3d) -> Vec<P3> {
    let mut r: Vec<P3> = Vec::new();
    let n = v.len();
    let Some(v0) = v.first() else {
        return r;
    };
    let tam = v
        .iter()
        .fold(0.0f64, |m, x| m.max(x.p[0].abs()).max(x.p[1].abs()));
    let tol = (tam * o.tolerancia_relativa * 0.1).max(1e-9);
    let z = if v0.p[2] != 0.0 { v0.p[2] } else { elev };
    r.push([v0.p[0], v0.p[1], z]);
    let tramos = if cerrada { n } else { n - 1 };
    for i in 0..tramos {
        let (Some(a), Some(b)) = (v.get(i), v.get((i + 1) % n)) else {
            break;
        };
        let mut s = Vec::new();
        crate::teselar::tramo_bulto([a.p[0], a.p[1]], [b.p[0], b.p[1]], a.bulto, tol, &mut s);
        r.extend(s.into_iter().map(|q| [q[0], q[1], z]));
    }
    r
}

/// Un muro: cada tramo de `pts` extruido por `ext` (dos caras).
fn pared(m: &mut Malla, pts: &[P3], ext: P3) {
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = unitario(cruz(resta(b, a), ext)).unwrap_or(Z);
        let base = m.posiciones.len() as u32;
        m.posiciones
            .extend_from_slice(&[a, b, suma(b, ext), suma(a, ext)]);
        m.normales.extend_from_slice(&[n; 4]);
        m.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    m.dos_caras = true;
}

/// Puntos en OCS extruidos por la normal (los de un CIRCLE, ARC o polilinea
/// con espesor): sin tapas, como los dibuja AutoCAD.
fn muros_ocs(pts: &[P3], normal: P3, h: f64, cerrado: bool) -> Malla {
    let t = ocs(normal);
    let mut w: Vec<P3> = pts.iter().map(|p| t.punto(*p)).collect();
    if cerrado && w.first() != w.last() {
        if let Some(p) = w.first().copied() {
            w.push(p);
        }
    }
    let mut m = Malla::default();
    pared(&mut m, &w, por(unitario(normal).unwrap_or(Z), h));
    m
}

/// Un CIRCLE con espesor: el lateral y las dos tapas (AutoCAD lo sombrea
/// como un cilindro macizo; los ARC y las polilineas van sin tapas).
fn cilindro_ocs(pts: &[P3], normal: P3, h: f64) -> Malla {
    let t = ocs(normal);
    let mut base: Vec<P3> = pts.iter().map(|p| t.punto(*p)).collect();
    if base.len() > 1 && base.first() == base.last() {
        base.pop();
    }
    prisma_suave(&base, por(unitario(normal).unwrap_or(Z), h))
}

/// Como [`prisma`], con las normales del lateral suavizadas (un cilindro).
fn prisma_suave(base: &[P3], ext: P3) -> Malla {
    let mut m = Malla::default();
    let n = base.len();
    if n < 3 {
        return m;
    }
    let mut b: Vec<P3> = base.to_vec();
    let mut nn = [0.0; 3];
    for i in 1..n - 1 {
        nn = suma(nn, cruz(resta(b[i], b[0]), resta(b[i + 1], b[0])));
    }
    // La base, horaria vista desde la extrusion (su normal hacia fuera).
    if super::superficie::punto(nn, ext) > 0.0 {
        b.reverse();
    }
    poligono(&mut m, &b);
    let tapa: Vec<P3> = b.iter().rev().map(|p| suma(*p, ext)).collect();
    poligono(&mut m, &tapa);
    let centro = por(b.iter().fold([0.0; 3], |s, p| suma(s, *p)), 1.0 / n as f64);
    let k = m.posiciones.len() as u32;
    for p in &b {
        // Radial: lo que queda de (p - centro) quitando la parte del eje.
        let r = resta(*p, centro);
        let e = unitario(ext).unwrap_or(Z);
        let r = resta(r, por(e, super::superficie::punto(r, e)));
        let nr = unitario(r).unwrap_or(Z);
        m.posiciones.extend_from_slice(&[*p, suma(*p, ext)]);
        m.normales.extend_from_slice(&[nr, nr]);
    }
    let n = n as u32;
    for i in 0..n {
        let (a, c) = (k + 2 * i, k + 2 * ((i + 1) % n));
        // La base va horaria vista desde arriba: (c, a) mira hacia fuera.
        m.indices.extend_from_slice(&[c, a, a + 1, c, a + 1, c + 1]);
    }
    m
}

/// Un POINT con espesor: una aguja de tres caras a lo largo de `ext`.
fn aguja(p: P3, ext: P3) -> Malla {
    let l = super::superficie::largo(ext);
    let Some(e) = unitario(ext) else {
        return Malla::default();
    };
    let x = crate::acis::perpendicular(e);
    let y = cruz(e, x);
    let r = l * 2e-3;
    let base: Vec<P3> = (0..3)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 3.0;
            suma(p, suma(por(x, r * a.cos()), por(y, r * a.sin())))
        })
        .collect();
    prisma(&base, ext)
}

/// Un poligono plano (convexo o casi: 3DFACE, caras de polyface) en
/// triangulos en abanico, con su normal.
fn poligono(m: &mut Malla, p: &[P3]) {
    let mut v: Vec<P3> = Vec::with_capacity(p.len());
    for x in p {
        if v.last() != Some(x) {
            v.push(*x);
        }
    }
    if v.len() > 1 && v.first() == v.last() {
        v.pop();
    }
    if v.len() < 3 {
        return;
    }
    let mut n = [0.0; 3];
    for i in 1..v.len() - 1 {
        n = suma(n, cruz(resta(v[i], v[0]), resta(v[i + 1], v[0])));
    }
    let Some(n) = unitario(n) else { return };
    let base = m.posiciones.len() as u32;
    m.posiciones.extend_from_slice(&v);
    m.normales.extend(std::iter::repeat(n).take(v.len()));
    for i in 1..v.len() as u32 - 1 {
        m.indices.extend_from_slice(&[base, base + i, base + i + 1]);
    }
}

/// Un prisma cerrado (SOLID/TRACE con espesor): la base, la tapa y los lados.
fn prisma(base: &[P3], ext: P3) -> Malla {
    let mut m = Malla::default();
    let mut b: Vec<P3> = Vec::new();
    for x in base {
        if b.last() != Some(x) {
            b.push(*x);
        }
    }
    if b.len() > 1 && b.first() == b.last() {
        b.pop();
    }
    if b.len() < 3 {
        return m;
    }
    // Que la base vaya antihoraria vista desde la extrusion.
    let mut n = [0.0; 3];
    for i in 1..b.len() - 1 {
        n = suma(n, cruz(resta(b[i], b[0]), resta(b[i + 1], b[0])));
    }
    if super::superficie::punto(n, ext) > 0.0 {
        b.reverse();
    }
    poligono(&mut m, &b);
    let tapa: Vec<P3> = b.iter().rev().map(|p| suma(*p, ext)).collect();
    poligono(&mut m, &tapa);
    let mut lados = b.clone();
    if let Some(p) = b.first() {
        lados.push(*p);
    }
    // Lados: hacia fuera (la base va horaria vista desde arriba).
    for w in lados.windows(2) {
        let (a, c) = (w[1], w[0]);
        let nn = unitario(cruz(resta(c, a), ext)).unwrap_or(Z);
        let k = m.posiciones.len() as u32;
        m.posiciones
            .extend_from_slice(&[a, c, suma(c, ext), suma(a, ext)]);
        m.normales.extend_from_slice(&[nn; 4]);
        m.indices
            .extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    m
}
