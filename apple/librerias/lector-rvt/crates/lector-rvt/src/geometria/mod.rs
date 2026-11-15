//! La geometria: el B-rep de Revit teselado a mallas de triangulos, con los
//! ejemplares de familia como referencias a la malla de su tipo (sin
//! duplicarla).
//!
//! Donde esta (medido; ver `docs/formato-rvt.md`, «Geometria»): el tercer
//! registro de cada elemento es su `GElement` (un `GRep`: `m_bBox`,
//! `m_elementId`, y un arbol de `GNode` en `m_subNodes`). Los nodos:
//!
//! - `GGroup` (y sus derivados, `GFilter`…): mas nodos en `m_subNodes`.
//! - `Geometry` (un `GBRep`): un solido o un conjunto de caras. Cada `Face`
//!   tiene su superficie (`m_pSurf`) y sus lazos (`m_pFirstLoop`, un
//!   `EdgeLoop` encadenado por `m_nextLoop`). Cada lazo es una lista circular
//!   de `Edge` por `m_next[lado]`, donde `lado` es la posicion de la cara en
//!   `m_pFace` de la arista. Las aristas no traen curva 3D: traen sus puntos
//!   (`m_firstAndLastEdgePnts` y, si es curva, `m_interiorEdgePnts`) en el
//!   espacio (u, v) de cada una de sus dos caras (`EdgePnt.uv[lado]`).
//! - `GInstance`: un ejemplar; `m_instanceInfo` (`InstInfoBase`) trae la
//!   matriz (`m_Trf`, `p' = M·p + o` con `m_3x3` por filas) y el tipo cuya
//!   geometria se dibuja (`m_symbolId`). La geometria del tipo es el
//!   `GElement` del propio tipo, salvo en las familias anidadas no
//!   compartidas, que la traen incrustada (`m_oEmbeddedSymbolGRep`).
//! - `GLine`, `GArc`…: lineas simbolicas (planta, alzado); no van a la malla.
//! - `GPolyMesh`: una malla guardada (`m_pFacetedTopology`).
//!
//! Se tesela en el espacio (u, v) de cada cara: el contorno y los agujeros
//! se triangulan alli ([`triangular`]) y cada punto se lleva a 3D con su
//! superficie ([`superficie`]). En las superficies curvas los tramos se
//! densifican en u segun el [`Detalle`]. Unidades: pies, como Revit.

pub mod buffer;
pub mod modelo;
pub mod superficie;
pub mod triangular;

pub use modelo::GeometriaModelo;

use crate::dispersion::{self, Mapa};
use crate::grafo::Acceso;
use crate::grafo::objeto::Valor;
use std::rc::Rc;
use superficie::{Superficie, V3};

/// El nivel de detalle de la teselacion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Detalle {
    /// Pocos triangulos (un telefono): tramos curvos de hasta 22,5° (por
    /// debajo de los 30° con los que un visor decide que hay arista: un
    /// cilindro no se llena de rayas).
    Bajo,
    /// Tramos curvos de hasta 15°.
    #[default]
    Medio,
    /// Tramos curvos de hasta 5°.
    Alto,
}

impl Detalle {
    /// Cuanto se puede separar la malla de una superficie de doble
    /// curvatura, en pies (3, 1 y 0,3 mm).
    fn flecha(self) -> f64 {
        match self {
            Detalle::Bajo => 3.0 / 304.8,
            Detalle::Medio => 1.0 / 304.8,
            Detalle::Alto => 0.3 / 304.8,
        }
    }

    /// El paso en `v` de una superficie de doble curvatura cuyo perfil es
    /// un arco de radio `r`: el del detalle, o mas largo si el arco es tan
    /// chico que la malla no se separa de el mas que la flecha (el cordon de
    /// un deposito, el canto redondeado de un mueble: con el paso fijo un
    /// toro de 1 cm se llevaba cientos de triangulos). Nunca mas de 90°.
    fn paso_en_v(self, r: f64) -> f64 {
        let por_flecha = if r > self.flecha() {
            2.0 * (1.0 - self.flecha() / r).acos()
        } else {
            std::f64::consts::FRAC_PI_2
        };
        por_flecha.clamp(self.paso(), std::f64::consts::FRAC_PI_2)
    }

    fn paso(self) -> f64 {
        match self {
            Detalle::Bajo => 22.5f64.to_radians(),
            Detalle::Medio => 15f64.to_radians(),
            Detalle::Alto => 5f64.to_radians(),
        }
    }
}

/// Triangulos seguidos con el mismo material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TramoMaterial {
    /// El id del material de Revit (el de [`crate::materiales::Material`]);
    /// 0 si la cara no trae (vale el de su estilo o el del elemento).
    pub material: u32,
    /// El estilo grafico del solido (el de [`crate::modelo::EstiloGrafico`]:
    /// su subcategoria, con su material); 0 si no trae.
    pub estilo: u32,
    /// Cuantos triangulos seguidos lo llevan.
    pub triangulos: u32,
}

/// Una malla de triangulos (pies). Los vertices se comparten entre las
/// caras del mismo solido (la malla de un solido cerrado es cerrada) y los
/// triangulos giran en sentido antihorario vistos desde fuera.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Malla {
    pub posiciones: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// El material de cada triangulo, por tramos en el orden de `indices`
    /// (el de la cara del B-rep: el vidrio de una ventana aparte del marco).
    pub materiales: Vec<TramoMaterial>,
}

impl Malla {
    pub fn triangulos(&self) -> usize {
        self.indices.len() / 3
    }
    pub fn vacia(&self) -> bool {
        self.indices.is_empty()
    }
    /// La caja `[xmin, ymin, zmin, xmax, ymax, zmax]`.
    pub fn caja(&self) -> Option<[f64; 6]> {
        let mut c = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
        for p in &self.posiciones {
            for k in 0..3 {
                c[k] = c[k].min(f64::from(p[k]));
                c[k + 3] = c[k + 3].max(f64::from(p[k]));
            }
        }
        (!self.posiciones.is_empty()).then_some(c)
    }
    /// Anota que los `n` triangulos que se acaban de agregar son de `material`.
    fn anotar_material(&mut self, material: u32, estilo: u32, n: u32) {
        if n == 0 {
            return;
        }
        match self.materiales.last_mut() {
            Some(t) if t.material == material && t.estilo == estilo => t.triangulos += n,
            _ => self.materiales.push(TramoMaterial {
                material,
                estilo,
                triangulos: n,
            }),
        }
    }
    /// Agrega otra malla transformada por `t` (matriz 3x3 por filas y
    /// origen). Si `t` es un espejo (un ejemplar volteado), los triangulos
    /// se dan la vuelta para que sigan mirando afuera.
    pub fn agregar(&mut self, otra: &Malla, t: Option<&[f64; 12]>) {
        let base = self.posiciones.len() as u32;
        for p in &otra.posiciones {
            let q = match t {
                Some(t) => aplicar(t, [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]),
                None => [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])],
            };
            self.posiciones
                .push([q[0] as f32, q[1] as f32, q[2] as f32]);
        }
        let espejo = t.is_some_and(|t| determinante(t) < 0.0);
        if espejo {
            self.indices.extend(
                otra.indices
                    .chunks_exact(3)
                    .flat_map(|c| [c[0] + base, c[2] + base, c[1] + base]),
            );
        } else {
            self.indices.extend(otra.indices.iter().map(|i| i + base));
        }
        // Los tramos de material, hasta donde lleguen los triangulos (una
        // malla armada a mano puede no traerlos: van sin material).
        let total = (otra.indices.len() / 3) as u32;
        let mut puestos = 0u32;
        for m in &otra.materiales {
            let n = m.triangulos.min(total - puestos);
            self.anotar_material(m.material, m.estilo, n);
            puestos += n;
        }
        self.anotar_material(0, 0, total - puestos);
    }
    /// Quita los triangulos que diga `fuera` (con sus tres puntos), dejando
    /// los tramos de material con su cuenta. Los puntos se quedan.
    pub fn quitar_triangulos(&mut self, mut fuera: impl FnMut([[f32; 3]; 3]) -> bool) {
        let cero = [0.0f32; 3];
        let mut indices = Vec::with_capacity(self.indices.len());
        let mut materiales: Vec<TramoMaterial> = Vec::with_capacity(self.materiales.len());
        let total = self.indices.len() / 3;
        let (mut tramo, mut hasta) = (0usize, 0usize);
        for k in 0..total {
            // El tramo de material de este triangulo (los que sobran, sin el).
            while tramo < self.materiales.len() && k >= hasta {
                hasta += self.materiales[tramo].triangulos as usize;
                tramo += 1;
            }
            let de = (k < hasta).then(|| self.materiales[tramo - 1]);
            let t = &self.indices[k * 3..k * 3 + 3];
            let p = |i: u32| self.posiciones.get(i as usize).copied().unwrap_or(cero);
            if fuera([p(t[0]), p(t[1]), p(t[2])]) {
                continue;
            }
            indices.extend_from_slice(t);
            let (material, estilo) = de.map_or((0, 0), |d| (d.material, d.estilo));
            match materiales.last_mut() {
                Some(u) if u.material == material && u.estilo == estilo => u.triangulos += 1,
                _ => materiales.push(TramoMaterial {
                    material,
                    estilo,
                    triangulos: 1,
                }),
            }
        }
        self.indices = indices;
        self.materiales = materiales;
    }

    /// Los triangulos agrupados por material: `(material, indices)`, en
    /// orden de material (0, sin material, primero). Lo que pide un visor:
    /// un color por grupo.
    pub fn por_material(&self) -> Vec<(u32, Vec<u32>)> {
        self.agrupar(|t| Some(t.material))
    }

    /// Como [`Malla::por_material`], pero el grupo de cada tramo lo decide
    /// `grupo` (con el material de la cara y el estilo del solido); `None`
    /// deja el tramo fuera.
    pub fn agrupar(&self, grupo: impl Fn(&TramoMaterial) -> Option<u32>) -> Vec<(u32, Vec<u32>)> {
        let mut g: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
        let mut k = 0usize;
        for t in &self.materiales {
            let fin = (k + t.triangulos as usize * 3).min(self.indices.len());
            if let Some(x) = grupo(t) {
                g.entry(x)
                    .or_default()
                    .extend_from_slice(&self.indices[k..fin]);
            }
            k = fin;
        }
        if k < self.indices.len() {
            let suelto = TramoMaterial {
                material: 0,
                estilo: 0,
                triangulos: 0,
            };
            if let Some(x) = grupo(&suelto) {
                g.entry(x)
                    .or_default()
                    .extend_from_slice(&self.indices[k..]);
            }
        }
        g.into_iter().filter(|(_, i)| !i.is_empty()).collect()
    }
}

/// El determinante de la parte 3x3 de una transformacion.
pub fn determinante(t: &[f64; 12]) -> f64 {
    t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6])
        + t[2] * (t[3] * t[7] - t[4] * t[6])
}

/// Aplica una transformacion `t`: la matriz 3x3 por filas (`m_3x3` de un
/// `Trf`) y el origen: `p' = M·p + o`. Medido: con esta convencion los
/// 11 591 montantes y paneles de muro cortina de Core Interior caen dentro
/// de la caja de su cabecera; con la traspuesta, solo 8624.
pub fn aplicar(t: &[f64; 12], p: V3) -> V3 {
    [
        t[0] * p[0] + t[1] * p[1] + t[2] * p[2] + t[9],
        t[3] * p[0] + t[4] * p[1] + t[5] * p[2] + t[10],
        t[6] * p[0] + t[7] * p[1] + t[8] * p[2] + t[11],
    ]
}

/// La composicion `a ∘ b` (primero `b`, luego `a`).
pub fn componer(a: &[f64; 12], b: &[f64; 12]) -> [f64; 12] {
    let mut r = [0.0; 12];
    for f in 0..3 {
        for c in 0..3 {
            r[f * 3 + c] = (0..3).map(|k| a[f * 3 + k] * b[k * 3 + c]).sum();
        }
    }
    let o = aplicar(a, [b[9], b[10], b[11]]);
    r[9..].copy_from_slice(&o);
    r
}

/// Un ejemplar de la geometria de un tipo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Ejemplar {
    /// El tipo (`FamilySymbol`) cuya geometria se dibuja.
    pub simbolo: u32,
    /// La matriz 3x3 por filas y el origen (pies).
    pub transformacion: [f64; 12],
}

/// La geometria de un `GElement`: su malla propia y sus ejemplares.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Geometria {
    pub malla: Malla,
    pub ejemplares: Vec<Ejemplar>,
    /// La caja del `GElement` (`m_bBox`).
    pub caja: Option<[f64; 6]>,
    /// La geometria incrustada en sus ejemplares (ya colocada): se usa si
    /// el tipo de un ejemplar no tiene geometria.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub incrustada: Malla,
    /// Lo que dibuja en 2D (rectas, arcos, textos): las lineas de detalle,
    /// el simbolo de una etiqueta o de un cajetin, lo que una familia dibuja
    /// solo en planta. Ver [`crate::dibujos`].
    pub dibujo: Option<Box<crate::dibujos::Dibujo>>,
    /// Caras teseladas y caras que no se pudieron (superficie desconocida).
    pub caras: usize,
    pub caras_fallidas: usize,
    /// Caras cuyos triangulos no suman el area de su contorno menos sus
    /// agujeros (mas del uno por mil): deberia ser cero; si no, el contorno
    /// venia mal (se pisa) o la triangulacion fallo.
    pub caras_descuadradas: usize,
}

const MAX_NODOS: usize = 2_000_000;
/// Cuantas curvas (y cuantos textos) se guardan de un grafico.
const MAX_CURVAS: usize = 200_000;

/// Un vector girado (y escalado) por la parte 3x3 de `t`, sin trasladar.
pub fn girar(t: &[f64; 12], v: V3) -> V3 {
    [
        t[0] * v[0] + t[1] * v[1] + t[2] * v[2],
        t[3] * v[0] + t[4] * v[1] + t[5] * v[2],
        t[6] * v[0] + t[7] * v[1] + t[8] * v[2],
    ]
}

/// Una curva colocada con `t` (los ejes de un arco quedan girados y
/// escalados: su radio es el mismo numero sobre ejes mas largos).
pub fn forma_colocada(f: &crate::dibujos::Forma, t: &[f64; 12]) -> crate::dibujos::Forma {
    use crate::dibujos::Forma;
    match f {
        Forma::Linea([p, q]) => Forma::Linea([aplicar(t, *p), aplicar(t, *q)]),
        Forma::Arco { c, x, y, r, t0, t1 } => Forma::Arco {
            c: aplicar(t, *c),
            x: girar(t, *x),
            y: girar(t, *y),
            r: *r,
            t0: *t0,
            t1: *t1,
        },
        Forma::Elipse {
            c,
            x,
            y,
            rx,
            ry,
            t0,
            t1,
        } => Forma::Elipse {
            c: aplicar(t, *c),
            x: girar(t, *x),
            y: girar(t, *y),
            rx: *rx,
            ry: *ry,
            t0: *t0,
            t1: *t1,
        },
        Forma::Poli(p) => Forma::Poli(p.iter().map(|q| aplicar(t, *q)).collect()),
    }
}
/// El bit de `GInfo.m_flags` de un grupo de caras de referencia.
const GRUPO_DE_REFERENCIA: i64 = 0x0200_0000;
const MAX_ARISTAS_LAZO: usize = 100_000;
const MAX_PUNTOS_CARA: usize = 200_000;

/// Un punto del contorno de una cara: su (u, v) en la cara y su punto 3D
/// (el mismo, bit a bit, para las dos caras de la arista).
#[derive(Debug, Clone, Copy)]
struct PuntoLazo {
    uv: [f64; 2],
    p: V3,
}

/// Un lazo de una cara, en el orden en que lo recorre.
#[derive(Debug, Clone)]
struct Lazo {
    pts: Vec<PuntoLazo>,
    /// Da la vuelta entera a una superficie periodica (el borde de un
    /// cilindro sin costura): su ultimo punto repite el primero con `u`
    /// corrido un periodo.
    vuelta: bool,
}

/// Una arista ya resuelta: sus puntos 3D, los guardados y los intermedios
/// de los tramos curvos, en el orden guardado.
#[derive(Debug)]
struct Arista {
    p: Vec<V3>,
    /// Por punto: el tramo guardado donde cae y cuanto ha avanzado en el.
    donde: Vec<(u32, f64)>,
    /// Los (u, v) guardados, por lado.
    uv: [Vec<Option<[f64; 2]>>; 2],
}

struct Teselador<'a, 'b> {
    a: &'a Acceso<'b>,
    detalle: Detalle,
    g: Geometria,
    /// Lo 2D que se va juntando ([`crate::dibujos`]).
    dib: crate::dibujos::Dibujo,
    /// Dentro de un `GFilter` que solo se ve mirando por un eje: ese eje.
    solo_por: Option<[f32; 3]>,
    nodos: usize,
    aristas: Mapa<u32, Option<Rc<Arista>>>,
    superficies: Mapa<u32, Option<Rc<Superficie>>>,
}

fn uv_de(a: &Acceso<'_>, pnt: &Valor, lado: usize) -> Option<[f64; 2]> {
    let Valor::Objeto(p) = pnt else { return None };
    let l = a.lista(*p, "uv");
    let par = l.get(lado)?.como_lista();
    match (par.first()?.como_real(), par.get(1)?.como_real()) {
        (Some(u), Some(v)) if u.is_finite() && v.is_finite() => Some([u, v]),
        _ => None,
    }
}

fn obj(v: Option<&Valor>) -> Option<u32> {
    match v? {
        Valor::Objeto(i) => Some(*i),
        _ => None,
    }
}

/// `u` llevado al periodo mas cercano a `referencia`.
fn cerca(u: f64, referencia: f64, periodo: f64) -> f64 {
    u + periodo * ((referencia - u) / periodo).round()
}

/// Encadena los tramos de un lazo: da la vuelta a los que haga falta para
/// que cada uno empiece donde termina el anterior.
///
/// El primero no tiene anterior, y de el depende el resto: se orienta con el
/// segundo, por el vertice que **comparten** (el par de extremos mas
/// cercano). Antes el segundo se orientaba contra un primero que podia venir
/// al reves, comparando solo cual de sus dos extremos quedaba mas cerca: en
/// una cara larga y angosta (el canto de una losa) ganaba el extremo
/// equivocado, y el lazo salia A, B, C, B, C, D en vez de A, B, C, D: cuñas
/// y abanicos atravesando la losa.
fn orientar_tramos(tramos: &mut [(Vec<PuntoLazo>, usize)]) {
    let extremos = |t: &Vec<PuntoLazo>| Some((t.first()?.p, t.last()?.p));
    if tramos.len() >= 2
        && let (Some((a0, a1)), Some((b0, b1))) = (extremos(&tramos[0].0), extremos(&tramos[1].0))
    {
        let por_el_final = dist2(a1, b0).min(dist2(a1, b1));
        let por_el_principio = dist2(a0, b0).min(dist2(a0, b1));
        if por_el_principio < por_el_final {
            tramos[0].0.reverse();
        }
    }
    for k in 1..tramos.len() {
        let (antes, resto) = tramos.split_at_mut(k);
        let t = &mut resto[0].0;
        if let (Some(ult), Some(pri), Some(fin)) = (antes[k - 1].0.last(), t.first(), t.last())
            && dist2(ult.p, fin.p) < dist2(ult.p, pri.p)
        {
            t.reverse();
        }
    }
}

fn dist2(a: V3, b: V3) -> f64 {
    let d = superficie::restar(a, b);
    superficie::punto(d, d)
}

/// La malla de un solido mientras se arma: los vertices iguales se
/// comparten (las caras vecinas dan los mismos puntos en sus aristas).
#[derive(Default)]
struct Armador {
    m: Malla,
    vertices: Mapa<[u32; 3], u32>,
    /// El estilo grafico del solido (`GInfo.m_categoryId`).
    estilo: u32,
}

impl Armador {
    fn vertice(&mut self, p: V3) -> u32 {
        let q = [p[0] as f32, p[1] as f32, p[2] as f32];
        let k = q.map(|x| (x + 0.0).to_bits());
        let n = self.m.posiciones.len() as u32;
        *self.vertices.entry(k).or_insert_with(|| {
            self.m.posiciones.push(q);
            n
        })
    }

    fn triangulo(&mut self, a: V3, b: V3, c: V3, material: u32) {
        let (i, j, k) = (self.vertice(a), self.vertice(b), self.vertice(c));
        if i == j || j == k || i == k {
            return;
        }
        self.m.indices.extend([i, j, k]);
        self.m.anotar_material(material, self.estilo, 1);
    }
}

impl Teselador<'_, '_> {
    /// La superficie de una cara, si se sabe evaluar (memorizada).
    fn superficie(&mut self, cara: u32) -> Option<Rc<Superficie>> {
        if let Some(s) = self.superficies.get(&cara) {
            return s.clone();
        }
        let s = self
            .a
            .sub(cara, "m_pSurf")
            .and_then(|s| superficie::de_objeto(self.a, s, 0))
            .map(Rc::new);
        self.superficies.insert(cara, s.clone());
        s
    }

    /// Una arista resuelta (memorizada): sus puntos 3D salen de **una** de
    /// sus dos caras (la curva si hay una; si no, la primera que se sepa
    /// evaluar), y las dos caras usan esos mismos puntos. Asi el solido
    /// queda cerrado: sin eso cada cara calculaba los suyos, que diferian en
    /// el ultimo decimal, y los tramos curvos se partian en una cara y no en
    /// la vecina.
    fn arista(&mut self, e: u32) -> Option<Rc<Arista>> {
        if let Some(x) = self.aristas.get(&e) {
            return x.clone();
        }
        let r = self.resolver_arista(e).map(Rc::new);
        self.aristas.insert(e, r.clone());
        r
    }

    fn resolver_arista(&mut self, e: u32) -> Option<Arista> {
        let a = self.a;
        let fl = a.lista(e, "m_firstAndLastEdgePnts");
        let int = a.lista(e, "m_interiorEdgePnts");
        if int.len() > MAX_PUNTOS_CARA {
            return None;
        }
        let mut todos: Vec<&Valor> = Vec::with_capacity(int.len() + 2);
        if let Some(p) = fl.first() {
            todos.push(p);
        }
        todos.extend(int.iter());
        if let Some(p) = fl.get(1) {
            todos.push(p);
        }
        if todos.len() < 2 {
            return None;
        }
        let uv: [Vec<Option<[f64; 2]>>; 2] =
            [0, 1].map(|l| todos.iter().map(|p| uv_de(a, p, l)).collect());
        let caras = a.lista(e, "m_pFace");
        let sup: [Option<Rc<Superficie>>; 2] =
            [0, 1].map(|l| obj(caras.get(l)).and_then(|c| self.superficie(c)));
        let vale = |l: usize| sup[l].is_some() && uv[l].iter().all(Option::is_some);
        let curva = |l: usize| vale(l) && sup[l].as_ref().is_some_and(|s| s.curva_en_u());
        let lado = if curva(0) {
            0
        } else if curva(1) {
            1
        } else if vale(0) {
            0
        } else if vale(1) {
            1
        } else {
            return None;
        };
        let s = sup[lado].clone()?;
        let periodo = s.periodo_u();
        let paso = self.detalle.paso();
        let mut ant: Option<[f64; 2]> = None;
        let mut p = Vec::with_capacity(todos.len());
        let mut donde = Vec::with_capacity(todos.len());
        for (k, x) in uv[lado].iter().enumerate() {
            let mut x = (*x)?;
            if let (Some(per), Some(a0)) = (periodo, ant) {
                x[0] = cerca(x[0], a0[0], per);
            }
            if let Some(a0) = ant {
                let en_u = (x[0] - a0[0]).abs() * s.giro_por_u() / paso;
                let en_v = s
                    .radio_en_v()
                    .map_or(0.0, |r| (x[1] - a0[1]).abs() / self.detalle.paso_en_v(r));
                let partes = en_u.max(en_v);
                let n = if partes.is_finite() {
                    partes.ceil().clamp(1.0, 256.0) as usize
                } else {
                    1
                };
                for j in 1..n {
                    let t = j as f64 / n as f64;
                    p.push(s.eval(a0[0] + (x[0] - a0[0]) * t, a0[1] + (x[1] - a0[1]) * t));
                    donde.push((k as u32 - 1, t));
                }
            }
            p.push(s.eval(x[0], x[1]));
            donde.push((k as u32, 0.0));
            ant = Some(x);
        }
        if !p.iter().all(|q| q.iter().all(|x| x.is_finite())) {
            return None;
        }
        Some(Arista { p, donde, uv })
    }

    /// Los puntos de una arista para una de sus caras, en el orden guardado:
    /// el (u, v) propio (interpolado en los intermedios) y el punto 3D comun.
    fn tramo(ar: &Arista, lado: usize, periodo: Option<f64>) -> Vec<PuntoLazo> {
        let uv = &ar.uv[lado];
        ar.p.iter()
            .zip(&ar.donde)
            .map(|(p, (k, t))| {
                let k = *k as usize;
                let a0 = uv.get(k).copied().flatten().unwrap_or([0.0; 2]);
                let x = if *t > 0.0 {
                    let mut b = uv.get(k + 1).copied().flatten().unwrap_or(a0);
                    if let Some(per) = periodo {
                        b[0] = cerca(b[0], a0[0], per);
                    }
                    [a0[0] + (b[0] - a0[0]) * t, a0[1] + (b[1] - a0[1]) * t]
                } else {
                    a0
                };
                PuntoLazo { uv: x, p: *p }
            })
            .collect()
    }

    /// Los lazos de una cara, cada uno en el sentido en que lo recorre la
    /// cara (`m_next[lado]`): ese sentido es el que dice hacia donde mira.
    fn lazos(&mut self, cara: u32, periodo: Option<f64>) -> Vec<Lazo> {
        let a = self.a;
        let mut out = Vec::new();
        let mut lazo = a.sub(cara, "m_pFirstLoop");
        let mut vistos = 0;
        while let Some(l) = lazo {
            vistos += 1;
            if vistos > 10_000 {
                break;
            }
            // Las aristas del lazo, con el lado de esta cara en cada una.
            // Una costura (las dos caras de la arista son esta) sale dos
            // veces: primero por un lado y luego por el otro.
            let mut aristas: Vec<(u32, usize)> = Vec::new();
            let mut e = a.sub(l, "m_next");
            while let Some(ei) = e {
                if ei == l || aristas.len() > MAX_ARISTAS_LAZO || a.clase(ei) != Some("Edge") {
                    break;
                }
                let caras = a.lista(ei, "m_pFace");
                let (c0, c1) = (obj(caras.first()), obj(caras.get(1)));
                let lado = if c0 == Some(cara) && c1 == Some(cara) {
                    usize::from(aristas.contains(&(ei, 0)))
                } else if c0 == Some(cara) {
                    0
                } else {
                    1
                };
                if aristas.contains(&(ei, lado)) {
                    break;
                }
                aristas.push((ei, lado));
                e = obj(a.lista(ei, "m_next").get(lado));
            }
            let mut tramos: Vec<(Vec<PuntoLazo>, usize)> = Vec::with_capacity(aristas.len());
            let mut roto = false;
            for (ei, lado) in &aristas {
                match self.arista(*ei) {
                    Some(ar) => tramos.push((Self::tramo(&ar, *lado, periodo), *lado)),
                    None => {
                        roto = true;
                        break;
                    }
                }
            }
            lazo = a.sub(l, "m_nextLoop");
            if roto || tramos.is_empty() {
                continue;
            }
            // El sentido de cada tramo: los puntos se guardan en el sentido
            // del lado 0; el lado 1 los recorre al reves. Eso no siempre se
            // cumple, asi que manda la cadena: cada tramo empieza donde
            // termino el anterior.
            for (t, lado) in &mut tramos {
                if *lado == 1 {
                    t.reverse();
                }
            }
            orientar_tramos(&mut tramos);
            let mut pts: Vec<PuntoLazo> = Vec::new();
            for (t, _) in tramos {
                for mut p in t {
                    if let Some(q) = pts.last() {
                        if let Some(per) = periodo {
                            p.uv[0] = cerca(p.uv[0], q.uv[0], per);
                        }
                        if dist2(q.p, p.p) < 1e-18
                            && (q.uv[0] - p.uv[0]).abs() < 1e-7
                            && (q.uv[1] - p.uv[1]).abs() < 1e-7
                        {
                            continue;
                        }
                    }
                    if pts.len() < MAX_PUNTOS_CARA {
                        pts.push(p);
                    }
                }
            }
            let mut vuelta = false;
            if pts.len() > 1 {
                let (p0, pn) = (pts[0], pts[pts.len() - 1]);
                if dist2(p0.p, pn.p) < 1e-18 {
                    match periodo {
                        Some(per) if (p0.uv[0] - pn.uv[0]).abs() > per * 0.5 => vuelta = true,
                        _ => {
                            pts.pop();
                        }
                    }
                }
            }
            if pts.len() >= 3 {
                out.push(Lazo { pts, vuelta });
            }
        }
        out
    }

    /// Tesela una cara y la agrega a `malla`.
    fn cara(&mut self, cara: u32, malla: &mut Armador) {
        let s = self.superficie(cara);
        let periodo = s.as_ref().and_then(|s| s.periodo_u());
        let mut lazos = self.lazos(cara, periodo);
        if lazos.is_empty() {
            return;
        }
        let material = self
            .a
            .id(cara, "m_renderStyleId")
            .and_then(|x| u32::try_from(x).ok())
            .unwrap_or(0);
        if s.is_none() {
            // Sin superficie conocida: los puntos 3D salen de las caras
            // vecinas y se triangula en el plano medio (normal de Newell).
            let mut n = [0.0; 3];
            for l in &lazos {
                for k in 0..l.pts.len() {
                    let (a, b) = (l.pts[k].p, l.pts[(k + 1) % l.pts.len()].p);
                    n[0] += (a[1] - b[1]) * (a[2] + b[2]);
                    n[1] += (a[2] - b[2]) * (a[0] + b[0]);
                    n[2] += (a[0] - b[0]) * (a[1] + b[1]);
                }
            }
            let n = superficie::normalizar(n);
            let x = superficie::normalizar(if n[0].abs() < 0.9 {
                superficie::cruz(n, [1.0, 0.0, 0.0])
            } else {
                superficie::cruz(n, [0.0, 1.0, 0.0])
            });
            let y = superficie::cruz(n, x);
            for l in &mut lazos {
                l.vuelta = false;
                for p in &mut l.pts {
                    p.uv = [superficie::punto(p.p, x), superficie::punto(p.p, y)];
                }
            }
        }
        if self.teselar(lazos, s.as_deref(), material, malla) {
            self.g.caras += 1;
        } else {
            self.g.caras_fallidas += 1;
        }
    }

    /// Triangula los lazos de una cara en su (u, v). El contorno de fuera
    /// es el lazo de mayor area; los que giran como el son otros contornos
    /// (una cara puede ser varias islas: las cuatro tapas de las patas de
    /// una mesa) y los que giran al reves, agujeros del contorno que los
    /// contiene. Los triangulos salen en el sentido del contorno: es lo que
    /// dice hacia donde mira la cara.
    fn teselar(
        &mut self,
        mut lazos: Vec<Lazo>,
        sup: Option<&Superficie>,
        material: u32,
        malla: &mut Armador,
    ) -> bool {
        let periodo = sup.and_then(|s| s.periodo_u());
        let curva = sup.is_some_and(|s| s.curva_en_u());
        let paso = self.detalle.paso();
        // Dos lazos que dan la vuelta (un cilindro sin costura): un solo
        // contorno, cortado por donde empieza el primero.
        let vueltas: Vec<usize> = (0..lazos.len()).filter(|k| lazos[*k].vuelta).collect();
        if let (Some(per), [i, j]) = (periodo, vueltas.as_slice()) {
            let mut b = lazos.remove(*j).pts;
            let a = &mut lazos[*i];
            let sentido = |p: &[PuntoLazo]| p[p.len() - 1].uv[0] - p[0].uv[0];
            if sentido(&a.pts) * sentido(&b) > 0.0 {
                b.reverse();
            }
            let fin = a.pts[a.pts.len() - 1].uv[0];
            let corr = cerca(b[0].uv[0], fin, per) - b[0].uv[0];
            a.pts.extend(b.into_iter().map(|mut p| {
                p.uv[0] += corr;
                p
            }));
            a.vuelta = false;
        }
        lazos.retain(|l| !l.vuelta);
        let poli = |l: &Lazo| -> Vec<[f64; 2]> { l.pts.iter().map(|p| p.uv).collect() };
        let areas: Vec<f64> = lazos.iter().map(|l| triangular::area(&poli(l))).collect();
        let Some(mayor) =
            (0..lazos.len()).max_by(|x, y| areas[*x].abs().total_cmp(&areas[*y].abs()))
        else {
            return false;
        };
        // (Un NaN tampoco pasa.)
        if areas[mayor].abs().partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return false;
        }
        let al_reves = areas[mayor] < 0.0;
        let es_contorno = |k: usize| (areas[k] < 0.0) == al_reves && areas[k] != 0.0;
        // Cada agujero, al contorno mas chico que lo contiene.
        let mut agujeros: Vec<Vec<usize>> = vec![Vec::new(); lazos.len()];
        for h in 0..lazos.len() {
            if es_contorno(h) || areas[h] == 0.0 {
                continue;
            }
            let q = lazos[h].pts[0].uv;
            let mut mejor: Option<usize> = None;
            for c in 0..lazos.len() {
                if !es_contorno(c) || areas[c].abs() < areas[h].abs() {
                    continue;
                }
                let pc = poli(&lazos[c]);
                let dentro = triangular::dentro_de(&pc, q)
                    || periodo.is_some_and(|per| {
                        triangular::dentro_de(&pc, [q[0] + per, q[1]])
                            || triangular::dentro_de(&pc, [q[0] - per, q[1]])
                    });
                if dentro && mejor.is_none_or(|m| areas[c].abs() < areas[m].abs()) {
                    mejor = Some(c);
                }
            }
            if let Some(c) = mejor {
                agujeros[c].push(h);
            }
        }
        let mut alguno = false;
        for c in 0..lazos.len() {
            if !es_contorno(c) {
                continue;
            }
            let mut pts: Vec<[f64; 2]> = Vec::new();
            let mut p3: Vec<V3> = Vec::new();
            let mut idx: Vec<Vec<usize>> = Vec::new();
            for &k in std::iter::once(&c).chain(&agujeros[c]) {
                let ini = pts.len();
                // Un agujero corrido un periodo respecto de su contorno.
                let corr = match (periodo, k != c) {
                    (Some(per), true) => {
                        let q = lazos[k].pts[0].uv;
                        let pc = poli(&lazos[c]);
                        if triangular::dentro_de(&pc, q) {
                            0.0
                        } else if triangular::dentro_de(&pc, [q[0] + per, q[1]]) {
                            per
                        } else {
                            -per
                        }
                    }
                    _ => 0.0,
                };
                for p in &lazos[k].pts {
                    pts.push([p.uv[0] + corr, p.uv[1]]);
                    p3.push(p.p);
                }
                idx.push((ini..pts.len()).collect());
            }
            let mut tris = if curva {
                triangular::triangular_curva(&pts, &idx)
            } else {
                triangular::triangular(&pts, &idx)
            };
            // La cuenta de control: los triangulos cubren el contorno menos
            // sus agujeros, ni mas (cuñas encima) ni menos (trozos sin cara).
            let de_los_triangulos: f64 = tris
                .iter()
                .map(|t| triangular::area(&[pts[t[0]], pts[t[1]], pts[t[2]]]).abs())
                .sum();
            let de_los_lazos: f64 = idx
                .iter()
                .enumerate()
                .map(|(k, l)| {
                    let a = triangular::area(&l.iter().map(|i| pts[*i]).collect::<Vec<_>>()).abs();
                    if k == 0 { a } else { -a }
                })
                .sum();
            if (de_los_triangulos - de_los_lazos).abs() > 1e-3 * de_los_lazos.abs() + 1e-9 {
                self.g.caras_descuadradas += 1;
            }
            if curva {
                triangular::afinar_en_u(&pts, &mut tris);
            }
            // De doble curvatura: puntos por dentro, sobre la superficie.
            if let Some((s, r)) = sup.and_then(|s| Some((s, s.radio_en_v()?))) {
                let antes = pts.len();
                triangular::refinar(
                    &mut pts,
                    &mut tris,
                    [
                        s.giro_por_u() / (paso * 1.5),
                        1.0 / (self.detalle.paso_en_v(r) * 1.25),
                    ],
                    1.0,
                    4_000,
                );
                p3.extend(pts[antes..].iter().map(|q| s.eval(q[0], q[1])));
            }
            for t in tris {
                alguno = true;
                if al_reves {
                    malla.triangulo(p3[t[0]], p3[t[2]], p3[t[1]], material);
                } else {
                    malla.triangulo(p3[t[0]], p3[t[1]], p3[t[2]], material);
                }
            }
        }
        alguno
    }

    /// Las aristas de la cara `cara` (una region 2D de una familia) como
    /// curvas del dibujo, cada una con su estilo (`GInfo` de la arista).
    fn bordes_de_region(&mut self, cara: u32, t: Option<&[f64; 12]>) {
        let a = self.a;
        let mut lazo = a.sub(cara, "m_pFirstLoop");
        let mut vistas: Vec<u32> = Vec::new();
        let mut lazos = 0;
        while let Some(l) = lazo {
            lazos += 1;
            if lazos > 1_000 {
                break;
            }
            let mut e = a.sub(l, "m_next");
            while let Some(ei) = e {
                if ei == l
                    || vistas.len() > MAX_ARISTAS_LAZO
                    || a.clase(ei) != Some("Edge")
                    || vistas.contains(&ei)
                {
                    break;
                }
                vistas.push(ei);
                let caras = a.lista(ei, "m_pFace");
                let lado = usize::from(obj(caras.first()) != Some(cara));
                if self.dib.curvas.len() < MAX_CURVAS
                    && let Some(ar) = self.arista(ei)
                    && ar.p.len() >= 2
                {
                    let p: Vec<V3> =
                        ar.p.iter()
                            .map(|q| t.map_or(*q, |t| aplicar(t, *q)))
                            .collect();
                    let forma = if p.len() == 2 {
                        crate::dibujos::Forma::Linea([p[0], p[1]])
                    } else {
                        crate::dibujos::Forma::Poli(p)
                    };
                    self.dib.curvas.push(crate::dibujos::Curva {
                        forma,
                        estilo: crate::dibujos::estilo_de(a, ei),
                        solo_por: self.solo_por,
                    });
                }
                e = obj(a.lista(ei, "m_next").get(lado));
            }
            lazo = a.sub(l, "m_nextLoop");
        }
    }

    /// Recorre un nodo; `t` es la transformacion acumulada (de un ejemplar
    /// con su geometria incrustada).
    fn nodo(&mut self, o: u32, prof: usize, t: Option<[f64; 12]>) {
        self.nodos += 1;
        if self.nodos > MAX_NODOS || prof > 64 {
            return;
        }
        let a = self.a;
        let Some(clase) = a.clase(o) else { return };
        match clase {
            "Geometry" => {
                let mut m = Armador {
                    estilo: a
                        .sub(o, "m_GInfo")
                        .and_then(|g| a.id(g, "m_categoryId"))
                        .and_then(|x| u32::try_from(x).ok())
                        .unwrap_or(0),
                    ..Armador::default()
                };
                // Las caras 2D de una familia (sus regiones) traen con que se
                // rellenan: las solidas van ademas al dibujo (en un simbolo se
                // ven siempre, como los puntos de las barras), y las mascaras
                // no se pintan como relleno (en Revit solo tapan).
                // Solo en lo plano: todas sus caras en un mismo plano (una
                // region de un simbolo), no las de un solido, que pueden traer
                // relleno de superficie (el de arquitectura pasaba de 265 a 325
                // MB de pico con sus contornos).
                let region = caras_en_un_plano(a, a.lista(o, "m_pFaces"));
                let mut macizo = Armador::default();
                for f in a.lista(o, "m_pFaces") {
                    if let Valor::Objeto(c) = f {
                        let r = if region {
                            crate::dibujos::relleno_de(a, *c)
                        } else {
                            crate::dibujos::Relleno::Ninguno
                        };
                        if r != crate::dibujos::Relleno::Ninguno && self.solo_por.is_none() {
                            // El contorno de una region (rellena, con trama o de
                            // mascara) de un simbolo son sus aristas, con el estilo
                            // de cada una: en Revit se ven (la zapata, el pilar de
                            // canto del detalle «Drilled Pier»), salvo las
                            // invisibles. No las de lo que una familia del modelo
                            // dibuja en planta (condicionado a un eje): son miles
                            // de mascaras repetidas (el DACH pasaba de 8 a 52 MB de
                            // vistas).
                            self.bordes_de_region(*c, t.as_ref());
                        }
                        if self.solo_por.is_some() && r == crate::dibujos::Relleno::Mascara {
                            continue;
                        }
                        self.cara(*c, &mut m);
                        if self.solo_por.is_none() && r == crate::dibujos::Relleno::Solido {
                            // Otra vez, sin contarla dos veces.
                            let (n, f) = (self.g.caras, self.g.caras_fallidas);
                            self.cara(*c, &mut macizo);
                            (self.g.caras, self.g.caras_fallidas) = (n, f);
                        }
                    }
                }
                if !macizo.m.vacia() {
                    self.dib.macizo.agregar(&macizo.m, t.as_ref());
                }
                let mut m = m.m;
                if self.solo_por.is_some() {
                    // Una cara que solo se ve en planta (el relleno de un
                    // simbolo): al dibujo, no al solido.
                    self.dib.relleno.agregar(&m, t.as_ref());
                    return;
                }
                cerrar_juntas(&mut m);
                orientar(&mut m);
                self.g.malla.agregar(&m, t.as_ref());
                return;
            }
            "GPolyMesh" => {
                // Una malla guardada (una superficie topografica de las de
                // antes, un DirectShape): `m_pFacetedTopology` trae sus
                // puntos (`m_pointsArr`) y sus caras (`m_facetsArr`, cada
                // una con los indices de sus vertices: un abanico).
                let Some(ft) = a.sub(o, "m_pFacetedTopology") else {
                    return;
                };
                let puntos: Vec<V3> = a
                    .lista(ft, "m_pointsArr")
                    .iter()
                    .map(|v| {
                        let c: Vec<f64> =
                            v.como_lista().iter().filter_map(Valor::como_real).collect();
                        if c.len() == 3 && c.iter().all(|x| x.is_finite()) {
                            [c[0], c[1], c[2]]
                        } else {
                            [f64::NAN; 3]
                        }
                    })
                    .collect();
                if puntos.is_empty() || puntos.len() > MAX_PUNTOS_CARA * 10 {
                    return;
                }
                let material = a
                    .id(o, "m_materialID")
                    .and_then(|x| u32::try_from(x).ok())
                    .unwrap_or(0);
                let mut m = Armador {
                    estilo: a
                        .sub(o, "m_GInfo")
                        .and_then(|g| a.id(g, "m_categoryId"))
                        .and_then(|x| u32::try_from(x).ok())
                        .unwrap_or(0),
                    ..Armador::default()
                };
                for f in a.lista(ft, "m_facetsArr") {
                    let i: Vec<usize> = f
                        .como_lista()
                        .iter()
                        .filter_map(|x| x.como_entero())
                        .filter_map(|x| usize::try_from(x).ok())
                        .collect();
                    if i.len() < 3
                        || i.iter()
                            .any(|k| puntos.get(*k).is_none_or(|p| p[0].is_nan()))
                    {
                        continue;
                    }
                    for k in 1..i.len() - 1 {
                        m.triangulo(puntos[i[0]], puntos[i[k]], puntos[i[k + 1]], material);
                    }
                }
                self.g.caras += 1;
                if self.solo_por.is_some() {
                    self.dib.relleno.agregar(&m.m, t.as_ref());
                } else {
                    self.g.malla.agregar(&m.m, t.as_ref());
                }
                return;
            }
            "GLine" | "GArc" | "GEllipse" | "GHermiteSpline" | "GNurbSpline" | "GPolyLine" => {
                if self.dib.curvas.len() < MAX_CURVAS
                    && let Some(mut c) = crate::dibujos::curva_de(a, o, self.solo_por)
                {
                    if let Some(t) = t.as_ref() {
                        c.forma = forma_colocada(&c.forma, t);
                    }
                    self.dib.curvas.push(c);
                }
                return;
            }
            "GRichText" => {
                if self.dib.textos.len() < MAX_CURVAS
                    && let Some(mut x) = crate::dibujos::texto_de(a, o, self.solo_por)
                {
                    if let Some(t) = t.as_ref() {
                        x.origen = aplicar(t, x.origen);
                        x.x = girar(t, x.x);
                        x.y = girar(t, x.y);
                    }
                    self.dib.textos.push(x);
                }
                return;
            }
            "GInstance" => {
                let Some(info) = a.sub(o, "m_instanceInfo") else {
                    return;
                };
                let Some(trf) = a.sub(info, "m_Trf").and_then(|x| trf_de(a, x)) else {
                    return;
                };
                let tt = match t {
                    Some(t) => componer(&t, &trf),
                    None => trf,
                };
                let sim = a
                    .id(info, "m_symbolId")
                    .filter(|x| *x > 0)
                    .and_then(|x| u32::try_from(x).ok());
                if let (Some(s), Some(eje)) = (sim, self.solo_por) {
                    // Una familia de detalle anidada en lo que solo se ve
                    // en planta: al dibujo.
                    self.dib.anidados.push(crate::dibujos::Anidado {
                        simbolo: s,
                        transformacion: tt,
                        solo_por: Some(eje),
                    });
                    return;
                }
                if let Some(s) = sim {
                    self.g.ejemplares.push(Ejemplar {
                        simbolo: s,
                        transformacion: tt,
                    });
                }
                // Algunos ejemplares traen tambien una geometria incrustada
                // (`m_oEmbeddedSymbolGRep`): se guarda aparte, para cuando el
                // tipo no tenga geometria propia.
                if let Some(g) = a.sub(o, "m_oEmbeddedSymbolGRep") {
                    let antes = std::mem::take(&mut self.g.malla);
                    self.nodo(g, prof + 1, Some(tt));
                    let inc = std::mem::replace(&mut self.g.malla, antes);
                    self.g.incrustada.agregar(&inc, None);
                }
                return;
            }
            _ => {}
        }
        // Un grupo de referencia (el bit 25 de `GInfo.m_flags`): las caras
        // sueltas que Revit guarda junto al solido de un muro o un suelo
        // para acotar y unir (su cara de fuera, la de dentro, el eje). No se
        // ven en Revit; dibujadas, se montan sobre las del solido. Medido:
        // en las muestras todo lo que cuelga de un grupo asi es una sola
        // cara plana.
        if prof > 0
            && a.sub(o, "m_GInfo")
                .and_then(|g| a.entero(g, "m_flags"))
                .is_some_and(|f| f & GRUPO_DE_REFERENCIA != 0)
        {
            return;
        }
        if clase == "GFilter" && !self.se_ve(o) {
            // No se ve en 3D: si es por mirar por un eje (lo que una
            // familia dibuja en planta o en alzado), sus curvas y textos se
            // guardan con ese eje.
            let Some(eje) = self.solo_mirando(o) else {
                return;
            };
            let antes = self.solo_por.replace(self.solo_por.unwrap_or(eje));
            for v in a.lista(o, "m_subNodes") {
                if let Valor::Objeto(h) = v {
                    self.nodo(*h, prof + 1, t);
                }
            }
            self.solo_por = antes;
            return;
        }
        for v in a.lista(o, "m_subNodes") {
            if let Valor::Objeto(h) = v {
                self.nodo(*h, prof + 1, t);
            }
        }
    }

    /// El eje de un `GFilter` que solo se ve mirando por el (su primer
    /// `GConditionDir` sin negar), si lo demas que pide se cumple (el nivel
    /// de detalle fino). Dentro de uno asi, los `GConditionDir` de mas
    /// adentro (los de `m_comp` 10: cada lado del marco de una puerta) no
    /// esconden nada. `None`: lo que solo se ve cortado, o con otro detalle.
    fn solo_mirando(&self, filtro: u32) -> Option<[f32; 3]> {
        const FINO: i64 = 3;
        let a = self.a;
        let mut nivel: Option<bool> = None;
        let mut eje: Option<[f32; 3]> = None;
        for c in a
            .lista(filtro, "m_oConditions")
            .iter()
            .filter_map(|v| obj(Some(v)))
        {
            match a.clase(c) {
                Some("GConditionDir") => {
                    let d = a.reales(c, "m_dir");
                    if d.len() == 3 && eje.is_none() {
                        eje = Some([d[0] as f32, d[1] as f32, d[2] as f32]);
                    }
                }
                Some("GConditionCut") => {
                    if !matches!(a.campo(c, "m_negateDirCondition"), Some(Valor::Bool(true))) {
                        return None;
                    }
                }
                Some("GConditionInt") if a.entero(c, "m_param") == Some(3) => {
                    let Some(valor) = a.entero(c, "m_value") else {
                        continue;
                    };
                    let cumple = match a.entero(c, "m_comp") {
                        Some(3) => valor == FINO,
                        Some(0) => valor != FINO,
                        _ => true,
                    };
                    nivel = Some(nivel.unwrap_or(false) || cumple);
                }
                _ => {}
            }
        }
        if !nivel.unwrap_or(true) {
            return None;
        }
        eje
    }

    /// Si lo que cuelga de un `GFilter` se ve en una vista 3D con detalle
    /// fino, que es lo que se dibuja. Sus condiciones (`m_oConditions`),
    /// medidas en las muestras:
    ///
    /// - `GConditionDir` y `GConditionCut` (mirando por un eje, o cortado
    ///   por el plano de la vista): es lo que una familia dibuja solo en
    ///   planta o en alzado (el abatimiento de una puerta, el simbolo de un
    ///   aparato). En 3D no se cumplen; negadas (`m_negateDirCondition`),
    ///   si: «todo menos en planta» es la forma 3D.
    /// - `GConditionInt` con `m_param` 3: el nivel de detalle de la vista
    ///   (1 bajo, 2 medio, 3 fino); `m_comp` 3 es «igual» y 0 «distinto».
    ///   Varias seguidas valen con que se cumpla una («bajo o medio»: el
    ///   eje de una tuberia, que en fino es el tubo). Sin esto una viga
    ///   salia dos veces, con su forma media y con la fina, una encima de
    ///   la otra.
    ///
    /// Las demas condiciones no se conocen y no esconden nada.
    fn se_ve(&self, filtro: u32) -> bool {
        const FINO: i64 = 3;
        let a = self.a;
        let mut nivel: Option<bool> = None;
        for c in a
            .lista(filtro, "m_oConditions")
            .iter()
            .filter_map(|v| obj(Some(v)))
        {
            match a.clase(c) {
                Some("GConditionDir") | Some("GConditionCut") => {
                    let negada =
                        matches!(a.campo(c, "m_negateDirCondition"), Some(Valor::Bool(true)));
                    if !negada {
                        return false;
                    }
                }
                Some("GConditionInt") if a.entero(c, "m_param") == Some(3) => {
                    let Some(valor) = a.entero(c, "m_value") else {
                        continue;
                    };
                    let cumple = match a.entero(c, "m_comp") {
                        Some(3) => valor == FINO,
                        Some(0) => valor != FINO,
                        _ => true,
                    };
                    nivel = Some(nivel.unwrap_or(false) || cumple);
                }
                _ => {}
            }
        }
        nivel.unwrap_or(true)
    }
}

/// Cierra las juntas en T de un solido: un lado suelto de un triangulo con
/// vertices de otros lados sueltos justo encima (el B-rep de Revit a veces
/// parte una arista en una cara y no en la vecina). El triangulo se parte
/// en esos vertices; no se mueve ni se inventa ninguno. Con tope: una malla
/// con demasiados bordes sueltos se deja como esta.
fn cerrar_juntas(m: &mut Malla) {
    const MAX_SUELTOS: usize = 50_000;
    const MAX_PRUEBAS: usize = 8_000_000;
    let n = m.indices.len() / 3;
    if n == 0 {
        return;
    }
    let mut cuenta: Mapa<(u32, u32), u8> = dispersion::mapa(n * 3 / 2);
    for t in m.indices.chunks_exact(3) {
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            let e = cuenta.entry((a.min(b), a.max(b))).or_insert(0);
            *e = e.saturating_add(1);
        }
    }
    let suelto = |a: u32, b: u32| cuenta.get(&(a.min(b), a.max(b))) == Some(&1);
    let mut sueltos: Vec<u32> = Vec::new();
    for t in m.indices.chunks_exact(3) {
        for j in 0..3 {
            if suelto(t[j], t[(j + 1) % 3]) {
                sueltos.extend([t[j], t[(j + 1) % 3]]);
            }
        }
    }
    if sueltos.is_empty() || sueltos.len() > MAX_SUELTOS * 2 {
        return;
    }
    sueltos.sort_unstable();
    sueltos.dedup();
    let p = |i: u32| -> V3 {
        let q = m.posiciones.get(i as usize).copied().unwrap_or([0.0; 3]);
        [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])]
    };
    // Ordenados por el eje mas largo, para mirar solo los que caen en el
    // tramo de cada lado.
    let mut caja = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    let mut grande = 0f64;
    for &v in &sueltos {
        let q = p(v);
        for k in 0..3 {
            caja[k] = caja[k].min(q[k]);
            caja[k + 3] = caja[k + 3].max(q[k]);
            grande = grande.max(q[k].abs());
        }
    }
    let eje = (0..3)
        .max_by(|a, b| (caja[a + 3] - caja[*a]).total_cmp(&(caja[b + 3] - caja[*b])))
        .unwrap_or(0);
    sueltos.sort_by(|a, b| p(*a)[eje].total_cmp(&p(*b)[eje]));
    let coord: Vec<f64> = sueltos.iter().map(|v| p(*v)[eje]).collect();
    let diag = dist2([caja[0], caja[1], caja[2]], [caja[3], caja[4], caja[5]]).sqrt();
    // Los puntos son f32: lo que se toma por «encima del lado» tiene que
    // pasar de su redondeo.
    let tol = (diag * 1e-6).max(grande * 4e-7).max(1e-7);
    let mut pruebas = 0usize;
    let mut nuevos: Vec<u32> = Vec::with_capacity(m.indices.len() + 64);
    let mut materiales: Vec<TramoMaterial> = Vec::with_capacity(m.materiales.len());
    let anotar = |v: &mut Vec<TramoMaterial>, material: (u32, u32), k: u32| match v.last_mut() {
        Some(t) if (t.material, t.estilo) == material => t.triangulos += k,
        _ => v.push(TramoMaterial {
            material: material.0,
            estilo: material.1,
            triangulos: k,
        }),
    };
    let mut tramo = 0usize;
    let mut quedan = m.materiales.first().map_or(u32::MAX, |t| t.triangulos);
    let mut cambio = false;
    let mut en_medio: Vec<(f64, u32)> = Vec::new();
    let mut centros: Vec<[f32; 3]> = Vec::new();
    for t in m.indices.chunks_exact(3) {
        while quedan == 0 && tramo + 1 < m.materiales.len() {
            tramo += 1;
            quedan = m.materiales[tramo].triangulos;
        }
        let material = m
            .materiales
            .get(tramo)
            .map_or((0, 0), |x| (x.material, x.estilo));
        quedan = quedan.saturating_sub(1);
        // El contorno del triangulo con los vertices que caen en sus lados.
        let mut contorno: Vec<u32> = Vec::with_capacity(3);
        let mut partido: Option<usize> = None;
        let mut partidos = 0;
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            contorno.push(a);
            if !suelto(a, b) || pruebas > MAX_PRUEBAS {
                continue;
            }
            let (pa, pb) = (p(a), p(b));
            let ab = superficie::restar(pb, pa);
            let l2 = superficie::punto(ab, ab);
            if l2.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
                continue;
            }
            let (lo, hi) = (pa[eje].min(pb[eje]) - tol, pa[eje].max(pb[eje]) + tol);
            let ini = coord.partition_point(|x| *x < lo);
            en_medio.clear();
            for k in ini..sueltos.len() {
                if coord[k] > hi {
                    break;
                }
                pruebas += 1;
                let v = sueltos[k];
                if v == a || v == b {
                    continue;
                }
                let av = superficie::restar(p(v), pa);
                let s = superficie::punto(av, ab) / l2;
                if !(s > 0.0 && s < 1.0) {
                    continue;
                }
                let fuera = superficie::restar(av, superficie::escalar(ab, s));
                let d = superficie::punto(fuera, fuera).sqrt();
                let l = l2.sqrt();
                if d <= tol && s * l > tol && (1.0 - s) * l > tol {
                    en_medio.push((s, v));
                }
            }
            if !en_medio.is_empty() {
                en_medio.sort_by(|x, y| x.0.total_cmp(&y.0));
                contorno.extend(en_medio.iter().map(|x| x.1));
                partido = Some(j);
                partidos += 1;
            }
        }
        match (partidos, partido) {
            (1, Some(j)) => {
                // Abanico desde el vertice de enfrente del lado partido.
                let apice = t[(j + 2) % 3];
                let ini = contorno.iter().position(|v| *v == t[j]).unwrap_or(0);
                let l = contorno.len();
                let mut k = 0u32;
                for q in 0..l - 2 {
                    let (x, y) = (contorno[(ini + q) % l], contorno[(ini + q + 1) % l]);
                    if y == apice {
                        break;
                    }
                    nuevos.extend([x, y, apice]);
                    k += 1;
                }
                anotar(&mut materiales, material, k);
                cambio = true;
            }
            (0, _) => {
                nuevos.extend_from_slice(t);
                anotar(&mut materiales, material, 1);
            }
            _ => {
                // Dos o tres lados partidos: abanico desde un vertice nuevo
                // en el centro.
                let l = contorno.len();
                let c = contorno
                    .iter()
                    .fold([0.0; 3], |s, v| superficie::sumar(s, p(*v)));
                let c = superficie::escalar(c, 1.0 / l as f64);
                let ic = (m.posiciones.len() + centros.len()) as u32;
                centros.push([c[0] as f32, c[1] as f32, c[2] as f32]);
                for q in 0..l {
                    nuevos.extend([contorno[q], contorno[(q + 1) % l], ic]);
                }
                anotar(&mut materiales, material, l as u32);
                cambio = true;
            }
        }
    }
    if cambio {
        m.indices = nuevos;
        m.materiales = materiales;
        m.posiciones.extend(centros);
    }
}

/// Deja las caras de un solido mirando afuera. El sentido de cada cara sale
/// del de su contorno, que casi siempre acierta; aqui se termina de
/// asegurar: dos triangulos que comparten un lado tienen que recorrerlo en
/// sentidos opuestos (se propaga de vecino en vecino), y cada pieza cerrada
/// tiene que tener volumen positivo. Una pieza abierta (una lamina) se queda
/// como venia la mayoria de sus triangulos, por area.
fn orientar(m: &mut Malla) {
    let n = m.indices.len() / 3;
    if n == 0 {
        return;
    }
    let tri = |k: usize| [m.indices[k * 3], m.indices[k * 3 + 1], m.indices[k * 3 + 2]];
    let mut lados: Mapa<(u32, u32), [u32; 2]> = dispersion::mapa(n * 3 / 2);
    const NADA: u32 = u32::MAX;
    const MUCHOS: u32 = u32::MAX - 1;
    for k in 0..n {
        let t = tri(k);
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            let e = lados.entry((a.min(b), a.max(b))).or_insert([NADA; 2]);
            if e[0] == NADA {
                e[0] = k as u32;
            } else if e[1] == NADA {
                e[1] = k as u32;
            } else {
                e[0] = MUCHOS;
            }
        }
    }
    let p = |i: u32| -> V3 {
        let q = m.posiciones.get(i as usize).copied().unwrap_or([0.0; 3]);
        [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])]
    };
    let mut girar = vec![false; n];
    let mut visto = vec![false; n];
    let mut pila: Vec<usize> = Vec::new();
    let mut pieza: Vec<usize> = Vec::new();
    for ini in 0..n {
        if visto[ini] {
            continue;
        }
        visto[ini] = true;
        pila.clear();
        pieza.clear();
        pila.push(ini);
        let mut cerrada = true;
        while let Some(k) = pila.pop() {
            pieza.push(k);
            let t = tri(k);
            for j in 0..3 {
                let (mut a, mut b) = (t[j], t[(j + 1) % 3]);
                if girar[k] {
                    std::mem::swap(&mut a, &mut b);
                }
                let Some(&[t0, t1]) = lados.get(&(a.min(b), a.max(b))) else {
                    continue;
                };
                if t0 == MUCHOS || t1 == NADA {
                    cerrada = false;
                    continue;
                }
                let o = if t0 as usize == k { t1 } else { t0 } as usize;
                if visto[o] {
                    continue;
                }
                visto[o] = true;
                // El vecino tiene que ir de b a a.
                let to = tri(o);
                girar[o] = (0..3).any(|j| to[j] == a && to[(j + 1) % 3] == b);
                pila.push(o);
            }
        }
        let invertir = if cerrada {
            let o = p(tri(pieza[0])[0]);
            let vol: f64 = pieza
                .iter()
                .map(|&k| {
                    let t = tri(k);
                    let (a, b, c) = (
                        superficie::restar(p(t[0]), o),
                        superficie::restar(p(t[1]), o),
                        superficie::restar(p(t[2]), o),
                    );
                    let v = superficie::punto(a, superficie::cruz(b, c));
                    if girar[k] { -v } else { v }
                })
                .sum();
            vol < 0.0
        } else {
            let (mut giradas, mut quietas) = (0.0, 0.0);
            for &k in &pieza {
                let t = tri(k);
                let s = superficie::cruz(
                    superficie::restar(p(t[1]), p(t[0])),
                    superficie::restar(p(t[2]), p(t[0])),
                );
                let s = superficie::punto(s, s).sqrt();
                if girar[k] {
                    giradas += s;
                } else {
                    quietas += s;
                }
            }
            giradas > quietas
        };
        if invertir {
            for &k in &pieza {
                girar[k] = !girar[k];
            }
        }
    }
    for (k, g) in girar.iter().enumerate() {
        if *g {
            m.indices.swap(k * 3 + 1, k * 3 + 2);
        }
    }
}

/// La matriz de un `Trf` (`m_3x3` por filas y `m_or`).
pub fn trf_de(a: &Acceso<'_>, t: u32) -> Option<[f64; 12]> {
    let filas = a.lista(t, "m_3x3");
    let or = a.reales(t, "m_or");
    if filas.len() != 3 || or.len() != 3 {
        return None;
    }
    let mut m = [0.0; 12];
    for (i, f) in filas.iter().enumerate() {
        let f: Vec<f64> = f.como_lista().iter().filter_map(Valor::como_real).collect();
        if f.len() != 3 {
            return None;
        }
        m[i * 3..i * 3 + 3].copy_from_slice(&f);
    }
    m[9..].copy_from_slice(&or);
    m.iter().all(|x| x.is_finite()).then_some(m)
}

/// Si las caras `caras` estan todas en un mismo plano (`Plane` con la misma
/// normal, o la contraria, y a la misma distancia del origen): una region 2D.
fn caras_en_un_plano(a: &Acceso<'_>, caras: &[Valor]) -> bool {
    let mut plano: Option<(V3, f64)> = None;
    let mut alguna = false;
    for f in caras {
        let Valor::Objeto(c) = f else { return false };
        let Some(sp) = a.sub(*c, "m_pSurf") else {
            return false;
        };
        if a.clase(sp) != Some("Plane") {
            return false;
        }
        let v = |n: &str| {
            let x = a.reales(sp, n);
            (x.len() == 3 && x.iter().all(|k| k.is_finite())).then(|| [x[0], x[1], x[2]])
        };
        let (Some(o), Some(x), Some(y)) = (v("m_origin"), v("m_xVec"), v("m_yVec")) else {
            return false;
        };
        let n = superficie::normalizar(superficie::cruz(x, y));
        let d = n[0] * o[0] + n[1] * o[1] + n[2] * o[2];
        match plano {
            None => plano = Some((n, d)),
            Some((n0, d0)) => {
                let k = n[0] * n0[0] + n[1] * n0[1] + n[2] * n0[2];
                if k.abs() < 1.0 - 1e-9 || (d - d0 * k.signum()).abs() > 1e-6 {
                    return false;
                }
            }
        }
        alguna = true;
    }
    alguna
}

/// Tesela el registro grafico (`GElement`, raiz 0) de un elemento.
pub fn de_grafico(a: &Acceso<'_>, detalle: Detalle) -> Geometria {
    let mut t = Teselador {
        a,
        detalle,
        g: Geometria::default(),
        dib: crate::dibujos::Dibujo::default(),
        solo_por: None,
        nodos: 0,
        aristas: dispersion::mapa(0),
        superficies: dispersion::mapa(0),
    };
    let bb = a.lista(0, "m_bBox");
    if bb.len() == 2 {
        let p: Vec<f64> = bb
            .iter()
            .flat_map(|x| x.como_lista().iter().filter_map(Valor::como_real))
            .collect();
        if p.len() == 6 && p.iter().all(|x| x.is_finite()) {
            t.g.caja = Some([p[0], p[1], p[2], p[3], p[4], p[5]]);
        }
    }
    t.nodo(0, 0, None);
    if !t.dib.vacio() {
        t.g.dibujo = Some(Box::new(t.dib));
    }
    t.g
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un cubo de lado 1 con los vertices compartidos, mirando afuera.
    fn cubo() -> Malla {
        let p = |x: f32, y: f32, z: f32| [x, y, z];
        Malla {
            posiciones: vec![
                p(0., 0., 0.),
                p(1., 0., 0.),
                p(1., 1., 0.),
                p(0., 1., 0.),
                p(0., 0., 1.),
                p(1., 0., 1.),
                p(1., 1., 1.),
                p(0., 1., 1.),
            ],
            indices: vec![
                0, 2, 1, 0, 3, 2, // abajo
                4, 5, 6, 4, 6, 7, // arriba
                0, 1, 5, 0, 5, 4, // y = 0
                1, 2, 6, 1, 6, 5, // x = 1
                2, 3, 7, 2, 7, 6, // y = 1
                3, 0, 4, 3, 4, 7, // x = 0
            ],
            materiales: vec![TramoMaterial {
                material: 7,
                estilo: 0,
                triangulos: 12,
            }],
        }
    }

    fn volumen(m: &Malla) -> f64 {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let p = |i: u32| m.posiciones[i as usize].map(f64::from);
                superficie::punto(p(t[0]), superficie::cruz(p(t[1]), p(t[2]))) / 6.0
            })
            .sum()
    }

    fn lados_sueltos(m: &Malla) -> usize {
        let mut n: Mapa<(u32, u32), u32> = dispersion::mapa(0);
        for t in m.indices.chunks_exact(3) {
            for j in 0..3 {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                *n.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        n.values().filter(|v| **v != 2).count()
    }

    #[test]
    fn un_cubo_con_caras_al_reves_queda_mirando_afuera() {
        let mut m = cubo();
        assert!((volumen(&m) - 1.0).abs() < 1e-9);
        // Dos triangulos sueltos al reves, y luego el cubo entero.
        m.indices.swap(1, 2);
        m.indices.swap(19, 20);
        orientar(&mut m);
        assert!((volumen(&m) - 1.0).abs() < 1e-9);
        for t in m.indices.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
        assert!((volumen(&m) + 1.0).abs() < 1e-9);
        orientar(&mut m);
        assert!((volumen(&m) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn una_lamina_abierta_se_queda_como_venia() {
        let mut m = Malla {
            posiciones: vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
            indices: vec![0, 1, 2, 0, 2, 3],
            materiales: Vec::new(),
        };
        let antes = m.indices.clone();
        orientar(&mut m);
        assert_eq!(m.indices, antes);
    }

    #[test]
    fn una_junta_en_t_se_cierra_y_conserva_los_materiales() {
        // La cara de arriba, partida en dos por el punto medio de un lado
        // (el vertice 8) que la cara vecina (y = 0) no tiene.
        let mut m = cubo();
        m.posiciones.push([0.5, 0.0, 1.0]);
        m.indices.splice(6..12, [4, 8, 7, 8, 5, 6, 8, 6, 7]);
        m.materiales = vec![
            TramoMaterial {
                material: 7,
                estilo: 0,
                triangulos: 2,
            },
            TramoMaterial {
                material: 9,
                estilo: 3,
                triangulos: 3,
            },
            TramoMaterial {
                material: 7,
                estilo: 0,
                triangulos: 8,
            },
        ];
        assert!(lados_sueltos(&m) > 0);
        cerrar_juntas(&mut m);
        assert_eq!(lados_sueltos(&m), 0);
        assert!((volumen(&m) - 1.0).abs() < 1e-9);
        let total: u32 = m.materiales.iter().map(|t| t.triangulos).sum();
        assert_eq!(total as usize, m.triangulos());
        let g = m.por_material();
        assert_eq!(g.len(), 2);
        assert_eq!(g[1].0, 9);
        assert_eq!(g[1].1.len(), 9);
    }

    #[test]
    fn un_ejemplar_en_espejo_da_la_vuelta_a_los_triangulos() {
        let c = cubo();
        let mut m = Malla::default();
        // Espejo en x.
        let t = [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0];
        assert!(determinante(&t) < 0.0);
        m.agregar(&c, Some(&t));
        assert!((volumen(&m) - 1.0).abs() < 1e-6);
        assert_eq!(m.materiales, c.materiales);
        // Un tramo oculto no entra en los grupos.
        let g = m.agrupar(|t| (t.material != 7).then_some(t.material));
        assert!(g.is_empty());
    }

    /// El canto de una losa: largo y angosto, con el primer tramo guardado
    /// al reves. El segundo tiene sus dos extremos casi igual de lejos del
    /// final (equivocado) del primero; antes se le daba la vuelta y el lazo
    /// salia A, B, C, B, C, D, E.
    #[test]
    fn los_tramos_de_una_cara_angosta_se_encadenan_por_el_vertice_comun() {
        let p = |x: f64, y: f64| PuntoLazo {
            uv: [x, y],
            p: [x, y, 0.0],
        };
        let (a, b, c, d, e) = (
            p(-1.5, 0.0),
            p(30.19, 0.0),
            p(29.99, 3.0),
            p(1.5, 3.0),
            p(-1.5, 3.0),
        );
        // Todas las maneras de venir guardados (cada tramo al derecho o al
        // reves): siempre sale el pentagono.
        for mascara in 0..32u32 {
            let lados = [[a, b], [b, c], [c, d], [d, e], [e, a]];
            let mut tramos: Vec<(Vec<PuntoLazo>, usize)> = lados
                .iter()
                .enumerate()
                .map(|(k, l)| {
                    let mut t = l.to_vec();
                    if mascara >> k & 1 == 1 {
                        t.reverse();
                    }
                    (t, 0)
                })
                .collect();
            orientar_tramos(&mut tramos);
            // O todos al derecho o (si el primero y el segundo venian al
            // reves) el mismo lazo recorrido en orden: cada tramo empieza
            // donde termina el anterior.
            for k in 0..tramos.len() {
                let (fin, ini) = (tramos[k].0[1].p, tramos[(k + 1) % 5].0[0].p);
                assert!(
                    dist2(fin, ini) < 1e-18,
                    "mascara {mascara}: el tramo {k} no casa"
                );
            }
        }
    }

    #[test]
    fn quitar_triangulos_conserva_los_tramos_de_material() {
        let mut m = cubo();
        m.materiales = vec![
            TramoMaterial {
                material: 7,
                estilo: 0,
                triangulos: 4,
            },
            TramoMaterial {
                material: 9,
                estilo: 2,
                triangulos: 6,
            },
        ];
        let antes = m.triangulos();
        // Fuera los que tienen los tres puntos abajo (z = 0): la tapa de abajo.
        m.quitar_triangulos(|t| t.iter().all(|p| p[2] == 0.0));
        assert_eq!(m.triangulos(), antes - 2);
        let cuenta: u32 = m.materiales.iter().map(|t| t.triangulos).sum();
        assert_eq!(cuenta as usize, m.triangulos());
        assert!(m.materiales.iter().any(|t| t.material == 7));
        assert!(
            m.materiales
                .iter()
                .any(|t| t.material == 9 && t.estilo == 2)
        );
        // Lo que no tenia tramo sale sin material.
        assert!(m.materiales.iter().any(|t| t.material == 0));
        m.quitar_triangulos(|_| true);
        assert!(m.vacia() && m.materiales.is_empty());
    }

    #[test]
    fn el_cono_mide_por_la_generatriz() {
        // Medio angulo de 45 grados: a distancia v del vertice, el radio y
        // la altura son v / raiz(2).
        let s = Superficie::Cono {
            c: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
            sen: std::f64::consts::FRAC_1_SQRT_2,
            cos: std::f64::consts::FRAC_1_SQRT_2,
        };
        let p = s.eval(0.0, 2.0);
        assert!((p[0] - 2f64.sqrt()).abs() < 1e-12 && (p[2] - 2f64.sqrt()).abs() < 1e-12);
        assert_eq!(s.periodo_u(), Some(std::f64::consts::TAU));
    }

    #[test]
    fn la_reglada_recorre_el_tramo_de_sus_perfiles() {
        use superficie::Curva;
        let arco = Curva::Arco {
            centro: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            radio: 2.0,
            t0: 0.0,
            t1: std::f64::consts::FRAC_PI_2,
        };
        let s = Superficie::Reglada {
            c1: Some(arco),
            c2: None,
            p1: [0.0; 3],
            p2: [0.0, 0.0, 5.0],
        };
        // u = 1 es el final del arco (90 grados), no un radian.
        let p = s.eval(1.0, 0.0);
        assert!(p[0].abs() < 1e-12 && (p[1] - 2.0).abs() < 1e-12);
        assert_eq!(s.eval(0.3, 1.0), [0.0, 0.0, 5.0]);
        assert!((s.giro_por_u() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert_eq!(s.periodo_u(), None);
    }

    /// La rampa de un garaje: una reglada entre dos arcos de elipse (donde
    /// el plano en pendiente corta a los cilindros de dentro y de fuera).
    /// Antes la elipse no se evaluaba y esas caras no salian.
    #[test]
    fn la_reglada_entre_dos_elipses_es_la_rampa() {
        // Un plano con pendiente del 20 % en x corta al cilindro de radio r:
        // z = 0,2·x. La elipse tiene semiejes r·√(1,04) (por la pendiente) y r.
        let elipse = |r: f64| superficie::Curva::Elipse {
            centro: [0.0; 3],
            x: superficie::normalizar([1.0, 0.0, 0.2]),
            y: [0.0, 1.0, 0.0],
            rx: r * 1.04f64.sqrt(),
            ry: r,
            t0: 0.0,
            t1: std::f64::consts::FRAC_PI_2,
        };
        let s = Superficie::Reglada {
            c1: Some(elipse(3.0)),
            c2: Some(elipse(5.0)),
            p1: [0.0; 3],
            p2: [0.0; 3],
        };
        assert!(s.curva_en_u());
        assert!((s.giro_por_u() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        for (u, v) in [(0.0, 0.0), (0.3, 0.5), (1.0, 1.0), (0.7, 0.2)] {
            let p = s.eval(u, v);
            // Sobre el plano en pendiente y a su radio en planta.
            assert!((p[2] - 0.2 * p[0]).abs() < 1e-12, "{p:?}");
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
            assert!((r - (3.0 + 2.0 * v)).abs() < 1e-12, "{p:?}");
        }
    }

    /// La rampa que sube girando: una reglada entre dos helices, que Revit
    /// guarda como splines de Hermite (nudos con punto y tangente). Entre
    /// los nudos, la cubica se aparta de la helice menos de un milimetro.
    #[test]
    fn la_reglada_entre_dos_splines_es_la_rampa_en_helice() {
        let helice = |r: f64, t: f64| -> V3 { [r * t.cos(), r * t.sin(), 0.5 * t] };
        let spline = |r: f64| {
            let nudos: Vec<superficie::Nudo> = (0..=8)
                .map(|k| {
                    let t = k as f64 * 0.2;
                    superficie::Nudo {
                        t,
                        p: helice(r, t),
                        tangente: [-r * t.sin(), r * t.cos(), 0.5],
                    }
                })
                .collect();
            superficie::Curva::Hermite {
                nudos: nudos.into(),
                t0: 0.2,
                t1: 1.6,
            }
        };
        let s = Superficie::Reglada {
            c1: Some(spline(3.0)),
            c2: Some(spline(5.0)),
            p1: [0.0; 3],
            p2: [0.0; 3],
        };
        assert!(s.curva_en_u());
        // Gira lo que la helice entre sus extremos (visto en planta, algo menos
        // por la subida).
        assert!(
            s.giro_por_u() > 1.0 && s.giro_por_u() < 1.8,
            "{}",
            s.giro_por_u()
        );
        for k in 0..=20 {
            let u = k as f64 / 20.0;
            for v in [0.0, 0.5, 1.0] {
                let (p, q) = (s.eval(u, v), helice(3.0 + 2.0 * v, 0.2 + 1.4 * u));
                assert!(dist2(p, q).sqrt() < 1e-3, "u {u} v {v}: {p:?} y {q:?}");
            }
        }
    }
}
