//! **Un modelo 3D (BIM) listo para la tarjeta**: triangulos con su normal,
//! su color y el elemento del que salen, mas las aristas vivas (las que
//! marcan la forma) para dibujarlas encima como rayas finas. Lo llena
//! `pindesk-bim` al leer un IFC (o un Revit) y lo dibuja `ventana3d` (D3D11, en
//! Windows) o Metal desde Swift (Mac, iPad e iPhone).
//!
//! Los puntos van relativos a [`Modelo3d::origen`]: un modelo
//! georreferenciado esta a cientos de kilometros del cero y en `f32` sus
//! milimetros se perderian.

use std::collections::HashMap;

/// Un vertice: 24 bytes, tal cual se sube.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct V3 {
    pub pos: [f32; 3],
    /// La normal en 3 bytes con signo (x, y, z) y uno libre.
    pub normal: u32,
    /// RGBA, rojo en el byte bajo.
    pub color: u32,
    /// El indice del elemento en [`Modelo3d::elementos`].
    pub elemento: u32,
}

// El vertice tal cual lo leen el sombreador de D3D11 y, en Apple, el
// `MTLVertexDescriptor` de Metal (§4bis, reglas 1 y 5): 24 bytes, la
// posicion en 0, la normal en 12, el color en 16 y el elemento en 20.
// `Modelo3d::vertices` se pasa entero, sin copiar ni reordenar.
const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(size_of::<V3>() == 24);
    assert!(
        offset_of!(V3, normal) == 12
            && offset_of!(V3, color) == 16
            && offset_of!(V3, elemento) == 20
    );
};

/// **Los indices de lo que se ve**: los de [`Modelo3d`] quitando los
/// elementos ocultos (niveles, categorias, aislar uno). Los vertices no
/// cambian: solo se rehacen estos cinco buferes de indices, en el mismo
/// orden y con el mismo paso (3, 3, 2, 2 y 6). Lo usan D3D11 en Windows y
/// Metal en Apple.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Visibles {
    pub opacos: Vec<u32>,
    pub transparentes: Vec<u32>,
    pub aristas: Vec<u32>,
    pub lineas: Vec<u32>,
    pub puntos: Vec<u32>,
}

/// De que es cada parte: para nombrarla al tocarla.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Elemento {
    /// La clase IFC tal cual (`IfcWall`).
    pub tipo: String,
    pub nombre: String,
    /// En que nivel esta (indice en [`Modelo3d::niveles`]).
    pub nivel: Option<u32>,
    /// **Su clave estable** (20-oct-2026): la que no cambia aunque el
    /// modelo se lea en otro orden, con otra version del lector o en
    /// Android. En un IFC (y un Revit, que se pasa a IFC), su `GlobalId`;
    /// vacia si el formato no trae ninguna (ver
    /// [`crate::marcadores::Claves`], que entonces usa tipo, nombre y orden).
    pub clave: String,
    /// Lo que mide, sacado de sus triangulos (en unidades del modelo).
    pub medidas: Medidas,
}

/// Lo que mide un elemento, de su malla.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Medidas {
    /// El volumen encerrado (si la malla no es cerrada, aproximado).
    pub volumen: f32,
    /// El area en planta: lo que mira arriba, proyectado.
    pub planta: f32,
    /// El area de una cara en alzado: lo vertical, entre dos.
    pub alzado: f32,
    /// Toda la superficie.
    pub superficie: f32,
    /// Si la malla es cerrada (cada arista la comparten dos triangulos):
    /// solo entonces el volumen es exacto.
    pub cerrado: bool,
}

/// Un nivel (planta) del edificio: el `IfcBuildingStorey` o el Level de Revit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nivel {
    pub nombre: String,
    /// La cota, en metros.
    pub cota: f64,
    /// Su clave estable: el `GlobalId` del `IfcBuildingStorey`; vacia si
    /// no la hay (entonces cuentan el nombre y la cota).
    pub clave: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Modelo3d {
    pub origen: [f64; 3],
    /// Minimo y maximo (x, y, z), relativos al origen. Z es arriba.
    pub caja: [f32; 6],
    pub vertices: Vec<V3>,
    /// Triangulos opacos y, aparte, los transparentes (vidrios): estos van
    /// despues y sin escribir la profundidad.
    pub opacos: Vec<u32>,
    pub transparentes: Vec<u32>,
    /// Pares de indices: las aristas vivas.
    pub aristas: Vec<u32>,
    /// Pares de indices: rayas sueltas (ejes, curvas de nivel, tuberias).
    pub lineas: Vec<u32>,
    /// Puntos: cada uno, 4 vertices en el mismo sitio (la esquina va en el
    /// byte alto de la normal) y 6 indices; se ven de un tamaño fijo en
    /// pantalla.
    pub puntos: Vec<u32>,
    pub elementos: Vec<Elemento>,
    /// Los niveles, de abajo arriba (vacio si el modelo no los tiene).
    pub niveles: Vec<Nivel>,
    /// 1 si las medidas estan en metros (lo normal en IFC tras leerlo).
    pub metros: f32,
}

pub fn normal_a_u32(n: [f32; 3]) -> u32 {
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-20);
    let c = |v: f32| ((v / l).clamp(-1.0, 1.0) * 127.0).round() as i8 as u8 as u32;
    c(n[0]) | c(n[1]) << 8 | c(n[2]) << 16
}

pub fn color_a_u32(c: [f32; 4]) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    b(c[0]) | b(c[1]) << 8 | b(c[2]) << 16 | b(c[3]) << 24
}

/// Para ir llenando el modelo malla a malla, en coordenadas del mundo.
pub struct Constructor3d {
    m: Modelo3d,
    /// Las mallas van sin sus aristas (ver [`Constructor3d::malla_de_elemento`]).
    sin_aristas: bool,
    origen: Option<[f64; 3]>,
    min: [f64; 3],
    max: [f64; 3],
}

impl Default for Constructor3d {
    fn default() -> Self {
        Self::nuevo()
    }
}

impl Constructor3d {
    pub fn nuevo() -> Constructor3d {
        Constructor3d {
            m: Modelo3d {
                metros: 1.0,
                ..Default::default()
            },
            sin_aristas: false,
            origen: None,
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        }
    }

    pub fn elemento(&mut self, tipo: &str, nombre: &str) -> u32 {
        self.m.elementos.push(Elemento {
            tipo: tipo.to_string(),
            nombre: nombre.to_string(),
            ..Default::default()
        });
        (self.m.elementos.len() - 1) as u32
    }

    /// La clave estable de un elemento ya creado (su `GlobalId`).
    pub fn poner_clave(&mut self, elemento: u32, clave: &str) {
        if let Some(el) = self.m.elementos.get_mut(elemento as usize) {
            el.clave = clave.to_string();
        }
    }

    /// Una malla: `puntos` del mundo, `normales` (pueden faltar: se calculan
    /// por cara), `indices` de a tres y su color RGBA (0..1).
    #[allow(clippy::needless_range_loop)]
    pub fn malla(
        &mut self,
        elemento: u32,
        puntos: &[[f64; 3]],
        normales: Option<&[[f32; 3]]>,
        indices: &[u32],
        color: [f32; 4],
    ) {
        if puntos.is_empty() || indices.len() < 3 {
            return;
        }
        let o = *self.origen.get_or_insert(puntos[0]);
        let base = self.m.vertices.len() as u32;
        let _ = &o;
        let col = color_a_u32(color);
        let normales = normales.filter(|n| n.len() == puntos.len());
        // Sin normales: un vertice por esquina de cada triangulo (caras planas).
        let (mut pts_locales, mut idx): (Vec<[f32; 3]>, Vec<u32>) = (Vec::new(), Vec::new());
        let mut norms: Vec<[f32; 3]> = Vec::new();
        match normales {
            Some(n) => {
                pts_locales = puntos
                    .iter()
                    .map(|p| {
                        [
                            (p[0] - o[0]) as f32,
                            (p[1] - o[1]) as f32,
                            (p[2] - o[2]) as f32,
                        ]
                    })
                    .collect();
                norms = n.to_vec();
                idx = indices
                    .iter()
                    .copied()
                    .filter(|&i| (i as usize) < puntos.len())
                    .collect();
                idx.truncate(idx.len() / 3 * 3);
            }
            None => {
                for t in indices.chunks_exact(3) {
                    if t.iter().any(|&i| i as usize >= puntos.len()) {
                        continue;
                    }
                    let p: Vec<[f32; 3]> = t
                        .iter()
                        .map(|&i| puntos[i as usize])
                        .map(|p| {
                            [
                                (p[0] - o[0]) as f32,
                                (p[1] - o[1]) as f32,
                                (p[2] - o[2]) as f32,
                            ]
                        })
                        .collect();
                    let n = cruz(resta(p[1], p[0]), resta(p[2], p[0]));
                    for q in p {
                        idx.push(pts_locales.len() as u32);
                        pts_locales.push(q);
                        norms.push(n);
                    }
                }
            }
        }
        for p in puntos {
            self.ampliar_caja(*p);
        }
        for (p, n) in pts_locales.iter().zip(&norms) {
            self.m.vertices.push(V3 {
                pos: *p,
                normal: normal_a_u32(*n),
                color: col,
                elemento,
            });
        }
        let destino = if color[3] < 0.98 {
            &mut self.m.transparentes
        } else {
            &mut self.m.opacos
        };
        destino.extend(idx.iter().map(|i| i + base));
        if color[3] >= 0.98 && !self.sin_aristas {
            let aristas = aristas_vivas(&pts_locales, &idx, 30.0);
            self.m.aristas.extend(aristas.iter().map(|i| i + base));
        }
    }

    /// Cuantos vertices van: lo que hay que apuntar antes de poner las mallas
    /// de un elemento para darle despues sus aristas ([`Constructor3d::aristas`]).
    pub fn marca(&self) -> usize {
        self.m.vertices.len()
    }

    /// Una malla **sin calcularle aristas** (las del elemento entero se dan
    /// despues con [`Constructor3d::aristas`]): `normales` como en
    /// [`Constructor3d::malla`].
    pub fn malla_de_elemento(
        &mut self,
        elemento: u32,
        puntos: &[[f64; 3]],
        normales: Option<&[[f32; 3]]>,
        indices: &[u32],
        color: [f32; 4],
    ) {
        let antes = std::mem::replace(&mut self.sin_aristas, true);
        self.malla(elemento, puntos, normales, indices, color);
        self.sin_aristas = antes;
    }

    /// Una malla que no trae normales (las piezas de Revit), **lisa donde
    /// dobla poco**: cada punto lleva la normal media de las caras que lo
    /// tocan y doblan menos de `grados` entre si; donde doblan mas (el canto
    /// de un muro) el punto se repite, una vez por cada lado. Sin esto habia
    /// que repetir cada punto en cada triangulo (72 bytes por triangulo: un
    /// Revit de 400 000 son 29 MB) y un tubo se veia a facetas. Sin aristas:
    /// se dan con [`Constructor3d::aristas`].
    pub fn malla_lisa(
        &mut self,
        elemento: u32,
        puntos: &[[f64; 3]],
        indices: &[u32],
        color: [f32; 4],
        grados: f32,
    ) {
        let n = puntos.len();
        let tri: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .filter(|t| t.iter().all(|&i| (i as usize) < n))
            .map(|t| [t[0], t[1], t[2]])
            .collect();
        if tri.is_empty() {
            return;
        }
        // La normal de cada cara, con su area por largo (pesa mas la cara grande).
        let d = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let caras: Vec<[f64; 3]> = tri
            .iter()
            .map(|t| {
                let (u, v) = (
                    d(puntos[t[1] as usize], puntos[t[0] as usize]),
                    d(puntos[t[2] as usize], puntos[t[0] as usize]),
                );
                [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ]
            })
            .collect();
        let largo = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let umbral = (grados as f64).to_radians().cos();
        // De cada punto, sus grupos de caras que doblan poco: (la normal de la
        // primera, la suma de todas, el vertice nuevo).
        type Grupo = ([f64; 3], [f64; 3], u32);
        let mut grupos: Vec<Vec<Grupo>> = vec![Vec::new(); n];
        let mut nuevos: Vec<u32> = Vec::new();
        let mut idx: Vec<u32> = Vec::with_capacity(tri.len() * 3);
        for (t, c) in tri.iter().zip(&caras) {
            let l = largo(*c);
            if !(l > 0.0) || !l.is_finite() {
                continue;
            }
            let u = [c[0] / l, c[1] / l, c[2] / l];
            for &i in t {
                let g = &mut grupos[i as usize];
                let k = match g
                    .iter()
                    .position(|(r, ..)| r[0] * u[0] + r[1] * u[1] + r[2] * u[2] >= umbral)
                {
                    Some(k) => k,
                    None => {
                        g.push((u, [0.0; 3], nuevos.len() as u32));
                        nuevos.push(i);
                        g.len() - 1
                    }
                };
                for (s, v) in g[k].1.iter_mut().zip(c) {
                    *s += v;
                }
                idx.push(g[k].2);
            }
        }
        if idx.is_empty() {
            return;
        }
        let mut normales = vec![[0f32, 0.0, 1.0]; nuevos.len()];
        for g in grupos.iter().flatten() {
            let l = largo(g.1);
            if l > 0.0 && l.is_finite() {
                normales[g.2 as usize] = [
                    (g.1[0] / l) as f32,
                    (g.1[1] / l) as f32,
                    (g.1[2] / l) as f32,
                ];
            }
        }
        let pts: Vec<[f64; 3]> = nuevos.iter().map(|&i| puntos[i as usize]).collect();
        self.malla_de_elemento(elemento, &pts, Some(&normales), &idx, color);
    }

    /// **Las aristas de un elemento, ya calculadas por quien lo leyo** (pares
    /// de puntos del mundo; `GeometriaElemento::aristas` de lector-ifc y
    /// `ElementoEscena::aristas` de lector-rvt): sobre el elemento entero y
    /// sin repetir. Calculadas aqui malla a malla, la arista donde se tocan
    /// dos mallas del mismo elemento (el marco y el vidrio, las capas de un
    /// muro) salia dos veces, casi en el mismo sitio, y en pantalla las dos
    /// rayas se pisaban a trozos: «filas de cuadraditos» (el usuario,
    /// 10-nov-2026). `desde` es la [`Constructor3d::marca`] de antes de poner
    /// sus mallas: cada extremo usa el vertice del elemento que esta en ese
    /// punto (no ocupa mas); si no lo hay, se anade.
    pub fn aristas(&mut self, elemento: u32, desde: usize, pares: &[[[f64; 3]; 2]]) {
        if pares.is_empty() {
            return;
        }
        let Some(o) = self.origen else { return };
        let bits = |p: [f32; 3]| p.map(|v| (v + 0.0).to_bits());
        let mut por_sitio: HashMap<[u32; 3], u32> =
            HashMap::with_capacity(self.m.vertices.len().saturating_sub(desde));
        for (i, v) in self.m.vertices.iter().enumerate().skip(desde) {
            por_sitio.entry(bits(v.pos)).or_insert(i as u32);
        }
        let color = self.m.vertices.get(desde).map_or(0xff80_8080, |v| v.color);
        // Sin repetir tampoco aqui (la misma arista en los dos sentidos).
        let mut puestas: std::collections::HashSet<(u32, u32)> =
            std::collections::HashSet::with_capacity(pares.len());
        for par in pares {
            if par.iter().flatten().any(|v| !v.is_finite()) {
                continue;
            }
            let [a, b] = par.map(|p| {
                let pos = [
                    (p[0] - o[0]) as f32,
                    (p[1] - o[1]) as f32,
                    (p[2] - o[2]) as f32,
                ];
                *por_sitio.entry(bits(pos)).or_insert_with(|| {
                    self.m.vertices.push(V3 {
                        pos,
                        normal: 0,
                        color,
                        elemento,
                    });
                    (self.m.vertices.len() - 1) as u32
                })
            });
            if a != b && puestas.insert((a.min(b), a.max(b))) {
                self.m.aristas.extend([a, b]);
            }
        }
    }

    /// La caja del modelo, para que quepa `p`.
    fn ampliar_caja(&mut self, p: [f64; 3]) {
        for ((min, max), v) in self.min.iter_mut().zip(self.max.iter_mut()).zip(p) {
            *min = min.min(v);
            *max = max.max(v);
        }
    }

    fn local(&mut self, p: [f64; 3]) -> [f32; 3] {
        let o = *self.origen.get_or_insert(p);
        self.ampliar_caja(p);
        [
            (p[0] - o[0]) as f32,
            (p[1] - o[1]) as f32,
            (p[2] - o[2]) as f32,
        ]
    }

    /// Una polilinea del mundo.
    pub fn linea(&mut self, elemento: u32, puntos: &[[f64; 3]], color: [f32; 4]) {
        if puntos.len() < 2 {
            return;
        }
        let col = color_a_u32(color);
        let base = self.m.vertices.len() as u32;
        for p in puntos {
            let pos = self.local(*p);
            self.m.vertices.push(V3 {
                pos,
                normal: 0,
                color: col,
                elemento,
            });
        }
        for i in 0..puntos.len() as u32 - 1 {
            self.m.lineas.extend([base + i, base + i + 1]);
        }
    }
    /// Segmentos sueltos: `puntos` de dos en dos.
    pub fn segmentos(&mut self, elemento: u32, puntos: &[[f64; 3]], color: [f32; 4]) {
        let col = color_a_u32(color);
        for par in puntos.chunks_exact(2) {
            let base = self.m.vertices.len() as u32;
            for p in par {
                let pos = self.local(*p);
                self.m.vertices.push(V3 {
                    pos,
                    normal: 0,
                    color: col,
                    elemento,
                });
            }
            self.m.lineas.extend([base, base + 1]);
        }
    }

    /// Una malla sin aristas vivas (un terreno: sus pliegues no son aristas).
    pub fn malla_sin_aristas(
        &mut self,
        elemento: u32,
        puntos: &[[f64; 3]],
        indices: &[u32],
        color: [f32; 4],
    ) {
        let antes = self.m.aristas.len();
        self.malla(elemento, puntos, None, indices, color);
        self.m.aristas.truncate(antes);
    }

    /// Un punto del mundo.
    pub fn punto(&mut self, elemento: u32, p: [f64; 3], color: [f32; 4]) {
        let col = color_a_u32(color);
        let pos = self.local(p);
        let base = self.m.vertices.len() as u32;
        for k in 0..4u32 {
            self.m.vertices.push(V3 {
                pos,
                normal: (0x80 | k) << 24,
                color: col,
                elemento,
            });
        }
        self.m
            .puntos
            .extend([base, base + 1, base + 2, base + 1, base + 3, base + 2]);
    }

    /// Los niveles del modelo y en cual esta cada elemento
    /// (`(elemento, nivel)`). Se ordenan por cota.
    pub fn niveles(&mut self, niveles: Vec<Nivel>, de: &[(u32, u32)]) {
        let mut orden: Vec<usize> = (0..niveles.len()).collect();
        orden.sort_by(|a, b| niveles[*a].cota.total_cmp(&niveles[*b].cota));
        let mut nuevo = vec![0u32; niveles.len()];
        for (i, k) in orden.iter().enumerate() {
            nuevo[*k] = i as u32;
        }
        self.m.niveles = orden.iter().map(|k| niveles[*k].clone()).collect();
        for (e, n) in de {
            if let (Some(el), Some(n)) = (
                self.m.elementos.get_mut(*e as usize),
                nuevo.get(*n as usize),
            ) {
                el.nivel = Some(*n);
            }
        }
    }

    pub fn terminar(mut self) -> Modelo3d {
        let o = self.origen.unwrap_or([0.0; 3]);
        self.m.origen = o;
        if self.min[0].is_finite() {
            self.m.caja = [
                (self.min[0] - o[0]) as f32,
                (self.min[1] - o[1]) as f32,
                (self.min[2] - o[2]) as f32,
                (self.max[0] - o[0]) as f32,
                (self.max[1] - o[1]) as f32,
                (self.max[2] - o[2]) as f32,
            ];
        }
        medir(&mut self.m);
        self.m
    }
}

/// **Las medidas de cada elemento**, de sus triangulos: el volumen por el
/// teorema de la divergencia (la suma de los tetraedros con el origen), las
/// areas por la normal de cada triangulo, y si la malla es cerrada (cada
/// arista, por su posicion, la comparten un numero par de triangulos).
pub fn medir(m: &mut Modelo3d) {
    let n = m.elementos.len();
    if n == 0 {
        return;
    }
    let mut vol = vec![0f64; n];
    let mut me = vec![Medidas::default(); n];
    // La rejilla para juntar vertices repetidos (uno por cara): una
    // millonesima del modelo.
    let lado = (m.caja[3] - m.caja[0])
        .max(m.caja[4] - m.caja[1])
        .max(m.caja[5] - m.caja[2])
        .max(1e-6) as f64;
    let q = |p: [f32; 3]| -> u64 {
        let k = |v: f32| ((v as f64 / lado * 1.0e6).round() as i64 & 0x1f_ffff) as u64;
        k(p[0]) | k(p[1]) << 21 | k(p[2]) << 42
    };
    // Las aristas de cada elemento, para saber si su malla es cerrada (como
    // Android, 41bfed7d). Las listas vienen por elemento (el constructor las
    // llena de a uno): se cuentan las de un elemento cada vez. Antes se
    // guardaban las de todo el modelo a la vez para ordenarlas: 24 bytes
    // por arista, 72 por triangulo (35 MB con medio millon, y el doble
    // mientras crecia), justo en el pico de leer un modelo. Si alguna lista
    // no viene en orden, todas juntas, como antes.
    let de = |t: &[u32]| m.vertices[t[0] as usize].elemento;
    let por_elemento = [&m.opacos, &m.transparentes]
        .iter()
        .all(|l| l.chunks_exact(3).map(de).is_sorted());
    let mut abierto = vec![false; n];
    let mut aristas: Vec<(u32, u64, u64)> = Vec::new();
    // Cuenta las de `aristas` (todas de los elementos que lleve) y la vacia.
    let cerrar = |aristas: &mut Vec<(u32, u64, u64)>, abierto: &mut [bool]| {
        aristas.sort_unstable();
        let mut i = 0;
        while i < aristas.len() {
            let mut j = i + 1;
            while j < aristas.len() && aristas[j] == aristas[i] {
                j += 1;
            }
            if (j - i) % 2 == 1 {
                abierto[aristas[i].0 as usize] = true;
            }
            i = j;
        }
        aristas.clear();
    };
    // Con las listas por elemento: las dos a la vez, del elemento menor al
    // mayor (un elemento puede tener triangulos en las dos).
    let listas = [&m.opacos, &m.transparentes];
    let mut cursor = [0usize; 2];
    loop {
        let siguiente = |k: usize| listas[k].get(cursor[k]..cursor[k] + 3).map(de);
        let Some(actual) = [siguiente(0), siguiente(1)].into_iter().flatten().min() else {
            break;
        };
        for k in 0..2 {
            let lista = listas[k];
            let desde = cursor[k];
            let mut hasta = desde;
            if por_elemento {
                while lista.get(hasta..hasta + 3).map(de) == Some(actual) {
                    hasta += 3;
                }
            } else {
                hasta = lista.len() - lista.len() % 3;
            }
            cursor[k] = hasta;
            for t in lista[desde..hasta].chunks_exact(3) {
                let (a, b, c) = (
                    m.vertices[t[0] as usize],
                    m.vertices[t[1] as usize],
                    m.vertices[t[2] as usize],
                );
                let e = a.elemento as usize;
                if e >= n {
                    continue;
                }
                let (p0, p1, p2) = (a.pos, b.pos, c.pos);
                let d = |u: [f32; 3]| [u[0] as f64, u[1] as f64, u[2] as f64];
                let (p0, p1, p2) = (d(p0), d(p1), d(p2));
                let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
                let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
                let c3 = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let area = 0.5 * (c3[0] * c3[0] + c3[1] * c3[1] + c3[2] * c3[2]).sqrt();
                if area <= 0.0 {
                    continue;
                }
                // p0 · (p1 × p2) / 6
                let x = [
                    p1[1] * p2[2] - p1[2] * p2[1],
                    p1[2] * p2[0] - p1[0] * p2[2],
                    p1[0] * p2[1] - p1[1] * p2[0],
                ];
                vol[e] += (p0[0] * x[0] + p0[1] * x[1] + p0[2] * x[2]) / 6.0;
                let nz = c3[2] / (2.0 * area);
                let mm = &mut me[e];
                mm.superficie += area as f32;
                if nz > 0.0 {
                    mm.planta += (area * nz) as f32;
                }
                if nz.abs() < 0.3 {
                    mm.alzado += (area / 2.0) as f32;
                }
                let (k0, k1, k2) = (q(a.pos), q(b.pos), q(c.pos));
                for (x, y) in [(k0, k1), (k1, k2), (k2, k0)] {
                    if x != y {
                        aristas.push((e as u32, x.min(y), x.max(y)));
                    }
                }
            }
        }
        if por_elemento {
            cerrar(&mut aristas, &mut abierto);
        }
    }
    cerrar(&mut aristas, &mut abierto);
    for (k, el) in m.elementos.iter_mut().enumerate() {
        let mut mm = me[k];
        mm.volumen = vol[k].abs() as f32;
        mm.cerrado = mm.superficie > 0.0 && !abierto[k];
        el.medidas = mm;
    }
}

fn resta(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cruz(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unitario(a: [f32; 3]) -> Option<[f32; 3]> {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    (l > 1e-12).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

/// Las aristas que marcan la forma: entre dos caras que doblan mas de
/// `grados`, o el borde de una cara suelta. Los puntos repetidos (la misma
/// esquina en dos caras) se juntan por posicion.
#[allow(clippy::type_complexity)]
pub fn aristas_vivas(puntos: &[[f32; 3]], indices: &[u32], grados: f32) -> Vec<u32> {
    let mut lado = 0f32;
    for p in puntos {
        for v in p {
            lado = lado.max(v.abs());
        }
    }
    let celda = (lado * 1e-6).max(1e-6);
    let mut por_sitio: HashMap<[i64; 3], u32> = HashMap::new();
    let soldado: Vec<u32> = puntos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let k = [
                (p[0] / celda).round() as i64,
                (p[1] / celda).round() as i64,
                (p[2] / celda).round() as i64,
            ];
            *por_sitio.entry(k).or_insert(i as u32)
        })
        .collect();
    // Cada arista (sus dos extremos soldados) con las normales de sus caras.
    // Las normales de sus dos caras, cuantas caras y los indices originales.
    type Caras = (Option<[f32; 3]>, Option<[f32; 3]>, u8, (u32, u32));
    let mut aristas: HashMap<(u32, u32), Caras> = HashMap::new();
    for t in indices.chunks_exact(3) {
        let p = [
            puntos[t[0] as usize],
            puntos[t[1] as usize],
            puntos[t[2] as usize],
        ];
        let n = unitario(cruz(resta(p[1], p[0]), resta(p[2], p[0])));
        if n.is_none() {
            continue;
        }
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (sa, sb) = (soldado[a as usize], soldado[b as usize]);
            if sa == sb {
                continue;
            }
            let k = (sa.min(sb), sa.max(sb));
            let e = aristas.entry(k).or_insert((None, None, 0, (a, b)));
            if e.2 == 0 {
                e.0 = n;
            } else if e.2 == 1 {
                e.1 = n;
            }
            e.2 = e.2.saturating_add(1);
        }
    }
    let umbral = grados.to_radians().cos();
    let mut out = Vec::new();
    for (_, (n0, n1, veces, (a, b))) in aristas {
        let viva = match (veces, n0, n1) {
            (1, ..) => true,
            (2, Some(x), Some(y)) => x[0] * y[0] + x[1] * y[1] + x[2] * y[2] < umbral,
            _ => false,
        };
        if viva {
            out.extend([a, b]);
        }
    }
    out
}

// La 4 (20-oct-2026) trae la clave estable de cada elemento y nivel: la
// cache de antes no se entiende y se vuelve a leer el modelo.
const MAGIA: &[u8; 8] = b"PX3D\0\0\0\x04";

impl Modelo3d {
    /// **Lo que separa las aristas de cada elemento** (como
    /// `SeparacionDeAristas` de Android, 6f0951e6): la superficie del
    /// elemento entre lo que suman sus aristas, en unidades del modelo. En un
    /// balaustre de 2 cm sale unos 2 cm; en un muro, metro y pico. Cuando esa
    /// medida, vista en pantalla, baja de unos pixeles, las aristas del
    /// elemento caen varias en el mismo pixel y centellean a puntos al girar:
    /// el visor las atenua (`vs_arista` de `gpu3d`). Uno por elemento; 0 si no
    /// se sabe (sin aristas o sin caras), y entonces van enteras.
    pub fn separacion_de_aristas(&self) -> Vec<f32> {
        let n = self.elementos.len();
        let (mut area, mut largo) = (vec![0f64; n], vec![0f64; n]);
        let v = &self.vertices;
        let p = |i: u32| v.get(i as usize).map(|q| q.pos.map(f64::from));
        let resta = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let largo_de = |u: [f64; 3]| (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        for t in self
            .opacos
            .chunks_exact(3)
            .chain(self.transparentes.chunks_exact(3))
        {
            let (Some(a), Some(b), Some(c)) = (p(t[0]), p(t[1]), p(t[2])) else {
                continue;
            };
            let Some(e) = v
                .get(t[0] as usize)
                .map(|q| q.elemento as usize)
                .filter(|e| *e < n)
            else {
                continue;
            };
            let (u, w) = (resta(b, a), resta(c, a));
            let x = [
                u[1] * w[2] - u[2] * w[1],
                u[2] * w[0] - u[0] * w[2],
                u[0] * w[1] - u[1] * w[0],
            ];
            let s = largo_de(x) * 0.5;
            if s.is_finite() {
                area[e] += s;
            }
        }
        for par in self.aristas.chunks_exact(2) {
            let (Some(a), Some(b)) = (p(par[0]), p(par[1])) else {
                continue;
            };
            let Some(e) = v
                .get(par[0] as usize)
                .map(|q| q.elemento as usize)
                .filter(|e| *e < n)
            else {
                continue;
            };
            let l = largo_de(resta(b, a));
            if l.is_finite() {
                largo[e] += l;
            }
        }
        area.iter()
            .zip(&largo)
            .map(|(a, l)| {
                if *a > 0.0 && *l > 0.0 {
                    (a / l) as f32
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// **La clave estable del elemento `el`** (la que guardan los
    /// marcadores, 20-oct-2026): su `GlobalId` si lo trae; si no,
    /// `~<tipo>|<nombre>|<k>`, con `k` el orden entre los de su mismo tipo y
    /// nombre (lo que mas aguanta que se lea en otro orden).
    pub fn clave_de_elemento(&self, el: u32) -> Option<String> {
        let e = self.elementos.get(el as usize)?;
        if !e.clave.is_empty() {
            return Some(e.clave.clone());
        }
        let k = self.elementos[..el as usize]
            .iter()
            .filter(|o| o.clave.is_empty() && o.tipo == e.tipo && o.nombre == e.nombre)
            .count();
        Some(format!("~{}|{}|{k}", e.tipo, e.nombre))
    }

    /// Y al reves: el elemento de esa clave en este modelo.
    pub fn elemento_de_clave(&self, clave: &str) -> Option<u32> {
        if !clave.starts_with('~') {
            return self
                .elementos
                .iter()
                .position(|e| e.clave == clave)
                .map(|i| i as u32);
        }
        (0..self.elementos.len() as u32)
            .find(|&i| self.clave_de_elemento(i).as_deref() == Some(clave))
    }

    /// **La clave estable del nivel `k`**: su `GlobalId`; si no, el nombre y
    /// la cota en milimetros (`<nombre>@<mm>`).
    pub fn clave_de_nivel(&self, k: u32) -> Option<String> {
        let n = self.niveles.get(k as usize)?;
        Some(if n.clave.is_empty() {
            format!("{}@{}", n.nombre, (n.cota * 1000.0).round() as i64)
        } else {
            n.clave.clone()
        })
    }

    /// Y al reves: el nivel de esa clave en este modelo.
    pub fn nivel_de_clave(&self, clave: &str) -> Option<u32> {
        (0..self.niveles.len() as u32).find(|&k| self.clave_de_nivel(k).as_deref() == Some(clave))
    }

    /// Lo que se ve: solo los elementos para los que `ver` dice que si
    /// (ver [`Visibles`]).
    pub fn visibles(&self, ver: &dyn Fn(u32) -> bool) -> Visibles {
        let f = |l: &[u32], paso: usize| -> Vec<u32> {
            l.chunks_exact(paso)
                .filter(|t| {
                    self.vertices
                        .get(t[0] as usize)
                        .is_some_and(|v| ver(v.elemento))
                })
                .flatten()
                .copied()
                .collect()
        };
        Visibles {
            opacos: f(&self.opacos, 3),
            transparentes: f(&self.transparentes, 3),
            aristas: f(&self.aristas, 2),
            lineas: f(&self.lineas, 2),
            puntos: f(&self.puntos, 6),
        }
    }

    /// La caja de lo que importa: sin los pocos puntos sueltos muy lejos
    /// (una raya con una cota absurda en un plano) que harian ver el resto
    /// diminuto. Del 0,5 % al 99,5 % en cada eje, con un margen.
    pub fn caja_util(&self) -> [f32; 6] {
        let n = self.vertices.len();
        if n < 200 {
            return self.caja;
        }
        let paso = (n / 20_000).max(1);
        let mut out = self.caja;
        for k in 0..3 {
            let mut v: Vec<f32> = self
                .vertices
                .iter()
                .step_by(paso)
                .map(|p| p.pos[k])
                .filter(|x| x.is_finite())
                .collect();
            if v.len() < 100 {
                continue;
            }
            v.sort_by(f32::total_cmp);
            let (a, b) = (v[v.len() / 200], v[v.len() - 1 - v.len() / 200]);
            let margen = (b - a) * 0.05;
            out[k] = (a - margen).max(self.caja[k]);
            out[k + 3] = (b + margen).min(self.caja[k + 3]);
        }
        out
    }

    pub fn vacio(&self) -> bool {
        self.opacos.is_empty()
            && self.transparentes.is_empty()
            && self.lineas.is_empty()
            && self.puntos.is_empty()
    }

    pub fn a_bytes(&self) -> Vec<u8> {
        let indices = self.opacos.len()
            + self.transparentes.len()
            + self.aristas.len()
            + self.lineas.len()
            + self.puntos.len();
        let mut b: Vec<u8> = Vec::with_capacity(self.vertices.len() * 24 + indices * 4 + 1024);
        // Escribir en un `Vec` no falla.
        let _ = self.escribir(&mut b);
        b
    }

    /// Lo mismo que [`Modelo3d::a_bytes`], escrito de a poco en `w` (un
    /// archivo con su `BufWriter`): sin tener el modelo dos veces en memoria,
    /// que con un Revit de medio millon de triangulos son decenas de MB de
    /// mas justo en el pico (como Android, 41bfed7d). Byte a byte lo mismo.
    pub fn escribir(&self, w: &mut impl std::io::Write) -> std::io::Result<()> {
        w.write_all(MAGIA)?;
        for v in self.origen {
            w.write_all(&v.to_le_bytes())?;
        }
        for v in self.caja {
            w.write_all(&v.to_le_bytes())?;
        }
        w.write_all(&self.metros.to_le_bytes())?;
        w.write_all(&(self.vertices.len() as u32).to_le_bytes())?;
        for v in &self.vertices {
            let mut b = [0u8; 24];
            for (k, x) in v.pos.iter().enumerate() {
                b[k * 4..k * 4 + 4].copy_from_slice(&x.to_le_bytes());
            }
            for (k, x) in [v.normal, v.color, v.elemento].iter().enumerate() {
                b[12 + k * 4..16 + k * 4].copy_from_slice(&x.to_le_bytes());
            }
            w.write_all(&b)?;
        }
        for l in [
            &self.opacos,
            &self.transparentes,
            &self.aristas,
            &self.lineas,
            &self.puntos,
        ] {
            w.write_all(&(l.len() as u32).to_le_bytes())?;
            for x in l.iter() {
                w.write_all(&x.to_le_bytes())?;
            }
        }
        w.write_all(&(self.elementos.len() as u32).to_le_bytes())?;
        for e in &self.elementos {
            for s in [&e.tipo, &e.nombre, &e.clave] {
                w.write_all(&(s.len() as u32).to_le_bytes())?;
                w.write_all(s.as_bytes())?;
            }
            w.write_all(&e.nivel.unwrap_or(u32::MAX).to_le_bytes())?;
            let md = e.medidas;
            for x in [md.volumen, md.planta, md.alzado, md.superficie] {
                w.write_all(&x.to_le_bytes())?;
            }
            w.write_all(&[md.cerrado as u8])?;
        }
        w.write_all(&(self.niveles.len() as u32).to_le_bytes())?;
        for nv in &self.niveles {
            w.write_all(&(nv.nombre.len() as u32).to_le_bytes())?;
            w.write_all(nv.nombre.as_bytes())?;
            w.write_all(&nv.cota.to_le_bytes())?;
            w.write_all(&(nv.clave.len() as u32).to_le_bytes())?;
            w.write_all(nv.clave.as_bytes())?;
        }
        Ok(())
    }

    /// [`Modelo3d::escribir`] en un archivo: primero a `<ruta>.tmp` y luego se
    /// renombra, para que un corte a medias no deje un PX3D roto en la cache.
    pub fn guardar(&self, ruta: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        let temporal = ruta.with_extension("tmp");
        let mut w = std::io::BufWriter::with_capacity(1 << 16, std::fs::File::create(&temporal)?);
        self.escribir(&mut w)?;
        w.flush()?;
        drop(w);
        std::fs::rename(&temporal, ruta)
    }

    pub fn de_bytes(b: &[u8]) -> Option<Modelo3d> {
        let mut r = Lector { b, i: 0 };
        if r.tomar(8)? != MAGIA {
            return None;
        }
        let mut m = Modelo3d::default();
        for k in 0..3 {
            m.origen[k] = f64::from_le_bytes(r.tomar(8)?.try_into().ok()?);
        }
        for k in 0..6 {
            m.caja[k] = r.f()?;
        }
        m.metros = r.f()?;
        let n = r.u()? as usize;
        if n > b.len() / 24 {
            return None;
        }
        m.vertices.reserve(n);
        for _ in 0..n {
            m.vertices.push(V3 {
                pos: [r.f()?, r.f()?, r.f()?],
                normal: r.u()?,
                color: r.u()?,
                elemento: r.u()?,
            });
        }
        for l in [
            &mut m.opacos,
            &mut m.transparentes,
            &mut m.aristas,
            &mut m.lineas,
            &mut m.puntos,
        ] {
            let n = r.u()? as usize;
            if n > b.len() / 4 {
                return None;
            }
            l.reserve(n);
            for _ in 0..n {
                let i = r.u()?;
                if i as usize >= m.vertices.len() {
                    return None;
                }
                l.push(i);
            }
        }
        let n = r.u()? as usize;
        if n > b.len() {
            return None;
        }
        for _ in 0..n {
            let tipo = r.texto()?;
            let nombre = r.texto()?;
            let clave = r.texto()?;
            let nivel = Some(r.u()?).filter(|n| *n != u32::MAX);
            let medidas = Medidas {
                volumen: r.f()?,
                planta: r.f()?,
                alzado: r.f()?,
                superficie: r.f()?,
                cerrado: r.tomar(1)?[0] != 0,
            };
            m.elementos.push(Elemento {
                tipo,
                nombre,
                nivel,
                clave,
                medidas,
            });
        }
        let n = r.u()? as usize;
        if n > b.len() {
            return None;
        }
        for _ in 0..n {
            let nombre = r.texto()?;
            let cota = f64::from_le_bytes(r.tomar(8)?.try_into().ok()?);
            let clave = r.texto()?;
            m.niveles.push(Nivel {
                nombre,
                cota,
                clave,
            });
        }
        if m.elementos
            .iter()
            .any(|e| e.nivel.is_some_and(|k| k as usize >= m.niveles.len()))
        {
            return None;
        }
        Some(m)
    }
}

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lector<'_> {
    fn tomar(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.tomar(4)?.try_into().ok()?))
    }
    fn f(&mut self) -> Option<f32> {
        Some(f32::from_bits(self.u()?))
    }
    fn texto(&mut self) -> Option<String> {
        let n = self.u()? as usize;
        Some(String::from_utf8_lossy(self.tomar(n)?).into_owned())
    }
}

/// El nombre en español de las clases IFC mas comunes.
pub fn tipo_legible(tipo: &str) -> String {
    let t = tipo.strip_suffix("StandardCase").unwrap_or(tipo);
    let t = t.strip_suffix("ElementedCase").unwrap_or(t);
    let es = match t.to_ascii_lowercase().as_str() {
        "ifcwall" => "Muro",
        "ifccurtainwall" => "Muro cortina",
        "ifcslab" => "Losa",
        "ifcroof" => "Techo",
        "ifccolumn" => "Columna",
        "ifcbeam" => "Viga",
        "ifcmember" => "Elemento estructural",
        "ifcplate" => "Placa",
        "ifcdoor" => "Puerta",
        "ifcwindow" => "Ventana",
        "ifcstair" => "Escalera",
        "ifcstairflight" => "Tramo de escalera",
        "ifcramp" => "Rampa",
        "ifcrampflight" => "Tramo de rampa",
        "ifcrailing" => "Baranda",
        "ifccovering" => "Revestimiento",
        "ifcfooting" => "Zapata",
        "ifcpile" => "Pilote",
        "ifcfurnishingelement" | "ifcfurniture" => "Mobiliario",
        "ifcbuildingelementproxy" => "Elemento",
        "ifcspace" => "Espacio",
        "ifcopeningelement" => "Vano",
        "ifcreinforcingbar" => "Acero de refuerzo",
        "ifcreinforcingmesh" => "Malla de refuerzo",
        "ifcpipesegment" => "Tuberia",
        "ifcpipefitting" => "Accesorio de tuberia",
        "ifcductsegment" => "Ducto",
        "ifcductfitting" => "Accesorio de ducto",
        "ifcflowterminal" | "ifcsanitaryterminal" => "Aparato",
        "ifccablecarriersegment" => "Bandeja de cables",
        "ifclightfixture" => "Luminaria",
        "ifcsite" => "Terreno",
        "ifcgeographicelement" => "Elemento del terreno",
        "ifcearthworksfill" | "ifcearthworkscut" => "Movimiento de tierras",
        "ifcbearing" => "Apoyo",
        "ifctendon" => "Cable de postensado",
        "ifccourse" => "Capa",
        "ifcpavement" => "Pavimento",
        "ifcbridge" | "ifcbridgepart" => "Puente",
        "ifcbuildingelementpart" | "ifcelementassembly" => "Conjunto",
        "ifcchimney" => "Chimenea",
        "ifcshadingdevice" => "Parasol",
        // Lo de un plano DWG o DXF en 3D (`convertir3d`): su tipo DXF.
        "3dsolid" => "Sólido 3D",
        "region" => "Región",
        "body" => "Cuerpo",
        "planesurface" | "extrudedsurface" | "loftedsurface" | "revolvedsurface"
        | "sweptsurface" | "nurbsurface" | "surface" => "Superficie",
        "mesh" => "Malla",
        "polyface" => "Malla de caras",
        "3dface" => "Cara 3D",
        "line" => "Línea con espesor",
        "circle" => "Círculo con espesor",
        "arc" => "Arco con espesor",
        "lwpolyline" | "polyline" => "Polilínea con espesor",
        "solid" | "trace" => "Sólido 2D con espesor",
        "lineas" => "Líneas",
        "caras" => "Caras",
        _ => "",
    };
    if es.is_empty() {
        tipo.strip_prefix("Ifc").unwrap_or(tipo).to_string()
    } else {
        es.to_string()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cubo(c: &mut Constructor3d, e: u32, color: [f32; 4]) {
        let p: Vec<[f64; 3]> = (0..8)
            .map(|i| {
                [
                    (i & 1) as f64,
                    ((i >> 1) & 1) as f64,
                    ((i >> 2) & 1) as f64 + 1000.0,
                ]
            })
            .collect();
        let caras = [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ];
        let mut idx = Vec::new();
        for f in caras {
            idx.extend([f[0], f[1], f[2], f[0], f[2], f[3]]);
        }
        c.malla(e, &p, None, &idx, color);
    }

    #[test]
    fn las_medidas_no_dependen_del_orden_de_los_triangulos() {
        // Cinco elementos: cerrados, uno abierto (sin tapa) y uno con una
        // parte de vidrio (triangulos en las dos listas).
        let mut c = Constructor3d::nuevo();
        for k in 0..5u32 {
            let e = c.elemento("IfcWall", "");
            let p: Vec<[f64; 3]> = (0..8)
                .map(|i| {
                    [
                        (i & 1) as f64 + 3.0 * k as f64,
                        ((i >> 1) & 1) as f64,
                        ((i >> 2) & 1) as f64,
                    ]
                })
                .collect();
            let caras: &[[u32; 4]] = &[
                [4, 6, 7, 5],
                [0, 1, 3, 2],
                [0, 4, 5, 1],
                [2, 3, 7, 6],
                [0, 2, 6, 4],
                [1, 5, 7, 3],
            ];
            let (opacas, vidrio) = match k {
                2 => (&caras[1..], &caras[..0]),
                3 => (&caras[..3], &caras[3..]),
                _ => (caras, &caras[..0]),
            };
            for (lista, color) in [
                (opacas, [0.8, 0.8, 0.8, 1.0]),
                (vidrio, [0.5, 0.7, 0.9, 0.3]),
            ] {
                let idx: Vec<u32> = lista
                    .iter()
                    .flat_map(|f| [f[0], f[1], f[2], f[0], f[2], f[3]])
                    .collect();
                if !idx.is_empty() {
                    c.malla(e, &p, None, &idx, color);
                }
            }
        }
        let m = c.terminar();
        assert!(!m.transparentes.is_empty());
        let cerrados: Vec<bool> = m.elementos.iter().map(|e| e.medidas.cerrado).collect();
        assert_eq!(cerrados, [true, true, false, true, true]);
        assert!(
            m.elementos
                .iter()
                .filter(|e| e.medidas.cerrado)
                .all(|e| (e.medidas.volumen - 1.0).abs() < 1e-4)
        );
        // Con los triangulos barajados (ya no van por elemento), lo mismo.
        let mut barajado = m.clone();
        for lista in [&mut barajado.opacos, &mut barajado.transparentes] {
            let mut t: Vec<[u32; 3]> = lista.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
            let n = t.len();
            for k in 0..n {
                t.swap(k, (k * 7 + 3) % n);
            }
            *lista = t.into_iter().flatten().collect();
        }
        assert!(
            !barajado
                .opacos
                .chunks_exact(3)
                .map(|t| barajado.vertices[t[0] as usize].elemento)
                .is_sorted()
        );
        medir(&mut barajado);
        for (a, b) in m.elementos.iter().zip(&barajado.elementos) {
            assert_eq!(a.medidas.cerrado, b.medidas.cerrado);
            assert!((a.medidas.volumen - b.medidas.volumen).abs() < 1e-5);
            assert!((a.medidas.superficie - b.medidas.superficie).abs() < 1e-5);
        }
        // Y lo escrito de a poco es lo mismo que `a_bytes`, tambien en un
        // archivo (y se vuelve a leer igual).
        let mut escrito = Vec::new();
        m.escribir(&mut escrito).unwrap();
        assert_eq!(escrito, m.a_bytes());
        let ruta = std::env::temp_dir().join(format!("pindesk-px3d-{}.px3d", std::process::id()));
        m.guardar(&ruta).unwrap();
        let leido = std::fs::read(&ruta).unwrap();
        let _ = std::fs::remove_file(&ruta);
        assert_eq!(leido, escrito);
        assert_eq!(Modelo3d::de_bytes(&leido).as_ref(), Some(&m));
    }

    #[test]
    fn un_cubo_tiene_doce_aristas_vivas_y_no_las_diagonales() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWall", "Muro 1");
        cubo(&mut c, e, [0.8, 0.8, 0.8, 1.0]);
        let m = c.terminar();
        assert_eq!(m.opacos.len(), 36);
        assert_eq!(m.aristas.len(), 24);
        // Relativo al origen: nada a mil metros.
        assert!(m.caja[5] <= 1.0 + 1e-6 && m.caja[2] >= -1e-6);
        assert_eq!(m.origen[2], 1000.0);
    }

    #[test]
    fn las_aristas_del_elemento_no_se_repiten_donde_se_tocan_dos_mallas() {
        // Dos medios cubos pegados (dos mallas del mismo elemento, como el
        // marco y el vidrio): calculadas malla a malla, las cuatro aristas
        // de la cara comun salian dos veces.
        let mitad = |c: &mut Constructor3d, e: u32, x0: f64, con: bool| {
            let p: Vec<[f64; 3]> = (0..8)
                .map(|i| {
                    [
                        x0 + (i & 1) as f64 * 0.5,
                        ((i >> 1) & 1) as f64,
                        ((i >> 2) & 1) as f64,
                    ]
                })
                .collect();
            let caras = [
                [0, 1, 3, 2],
                [4, 6, 7, 5],
                [0, 4, 5, 1],
                [2, 3, 7, 6],
                [0, 2, 6, 4],
                [1, 5, 7, 3],
            ];
            let idx: Vec<u32> = caras
                .iter()
                .flat_map(|f| [f[0], f[1], f[2], f[0], f[2], f[3]])
                .collect();
            if con {
                c.malla(e, &p, None, &idx, [0.8; 4].map(|v: f32| v.max(1.0)))
            } else {
                c.malla_de_elemento(e, &p, None, &idx, [1.0; 4])
            }
        };
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWindow", "");
        mitad(&mut c, e, 0.0, true);
        mitad(&mut c, e, 0.5, true);
        assert_eq!(
            c.terminar().aristas.len(),
            2 * 24,
            "malla a malla: 24 aristas, 4 de ellas dos veces"
        );
        // Con las del elemento entero (las doce de la caja, cada una con su
        // punto medio: 20 trozos, dadas dos veces y en los dos sentidos).
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWindow", "");
        let marca = c.marca();
        mitad(&mut c, e, 0.0, false);
        mitad(&mut c, e, 0.5, false);
        let antes = c.marca();
        let mut pares: Vec<[[f64; 3]; 2]> = Vec::new();
        for (y, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            pares.extend([[[0.0, y, z], [0.5, y, z]], [[0.5, y, z], [1.0, y, z]]]);
        }
        for x in [0.0, 1.0] {
            pares.extend([
                [[x, 0.0, 0.0], [x, 1.0, 0.0]],
                [[x, 0.0, 1.0], [x, 1.0, 1.0]],
                [[x, 0.0, 0.0], [x, 0.0, 1.0]],
                [[x, 1.0, 0.0], [x, 1.0, 1.0]],
            ]);
        }
        let n = pares.len();
        pares.extend(pares.clone().iter().map(|p| [p[1], p[0]]));
        c.aristas(e, marca, &pares);
        // Ningun vertice de mas: cada extremo es uno del elemento.
        assert_eq!(c.marca(), antes);
        // Caso negativo: un extremo que no es de la malla se anade; lo que no es un numero, no.
        c.aristas(
            e,
            marca,
            &[
                [[0.25, 0.25, 0.25], [0.0, 0.0, 0.0]],
                [[f64::NAN, 0.0, 0.0], [1.0, 1.0, 1.0]],
            ],
        );
        assert_eq!(c.marca(), antes + 1);
        let m = c.terminar();
        assert_eq!(m.aristas.len(), 2 * (n + 1));
        assert!(m.aristas.iter().all(|i| (*i as usize) < m.vertices.len()));
    }

    #[test]
    fn la_malla_lisa_comparte_los_puntos_y_parte_los_cantos() {
        // Un cubo con sus 8 puntos compartidos: cada punto queda tres veces
        // (una por cara que lo toca), no seis (una por triangulo), y cada
        // normal es la de su cara.
        let p: Vec<[f64; 3]> = (0..8)
            .map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64])
            .collect();
        let caras = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let idx: Vec<u32> = caras
            .iter()
            .flat_map(|f| [f[0], f[1], f[2], f[0], f[2], f[3]])
            .collect();
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcColumn", "");
        c.malla_lisa(e, &p, &idx, [1.0; 4], 30.0);
        let m = c.terminar();
        assert_eq!(
            (m.vertices.len(), m.opacos.len(), m.aristas.len()),
            (24, 36, 0)
        );
        for t in m.opacos.chunks_exact(3) {
            let v = [
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            ];
            let n = cruz(resta(v[1].pos, v[0].pos), resta(v[2].pos, v[0].pos));
            assert!(v.iter().all(|q| q.normal == normal_a_u32(n)), "{n:?}");
        }
        assert!(
            (m.elementos[0].medidas.volumen - 1.0).abs() < 1e-5 && m.elementos[0].medidas.cerrado
        );
        // Un tubo de 16 lados (22,5° entre caras): liso, un punto por esquina.
        let n = 16;
        let mut p = Vec::new();
        for k in 0..n {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            p.extend([[a.cos(), a.sin(), 0.0], [a.cos(), a.sin(), 3.0]]);
        }
        let idx: Vec<u32> = (0..n as u32)
            .flat_map(|k| {
                let (a, b) = (2 * k, 2 * ((k + 1) % n as u32));
                [a, b, b + 1, a, b + 1, a + 1]
            })
            .collect();
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcPipeSegment", "");
        c.malla_lisa(e, &p, &idx, [1.0; 4], 30.0);
        assert_eq!(c.terminar().vertices.len(), 2 * n);
        // Caso negativo: indices que se salen no entran, y no hay panico.
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("x", "");
        c.malla_lisa(e, &p, &[0, 1, 999], [1.0; 4], 30.0);
        assert!(c.terminar().vacio());
    }

    #[test]
    fn la_separacion_de_las_aristas_es_la_superficie_entre_lo_que_miden() {
        // Un cubo de 1 con sus 12 aristas: 6 de superficie entre 12 de largo.
        let p: Vec<[f64; 3]> = (0..8)
            .map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64])
            .collect();
        let caras = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let idx: Vec<u32> = caras
            .iter()
            .flat_map(|f| [f[0], f[1], f[2], f[0], f[2], f[3]])
            .collect();
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcColumn", "");
        c.malla(e, &p, None, &idx, [1.0; 4]);
        // Uno sin aristas (una raya suelta): 0, sus aristas irian enteras.
        let r = c.elemento("Lineas", "");
        c.linea(r, &[[0.0; 3], [5.0, 0.0, 0.0]], [1.0; 4]);
        let m = c.terminar();
        let s = m.separacion_de_aristas();
        assert_eq!(s.len(), 2);
        assert!((s[0] - 0.5).abs() < 1e-5, "{s:?}");
        assert_eq!(s[1], 0.0);
        // Caso negativo: un modelo vacio no da nada (ni un panico).
        assert!(Modelo3d::default().separacion_de_aristas().is_empty());
    }

    #[test]
    fn un_vidrio_va_aparte_y_sin_aristas() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWindow", "");
        cubo(&mut c, e, [0.5, 0.7, 0.9, 0.3]);
        let m = c.terminar();
        assert!(m.opacos.is_empty() && m.transparentes.len() == 36 && m.aristas.is_empty());
    }

    #[test]
    fn un_cubo_de_un_metro_mide_lo_suyo() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWall", "");
        cubo(&mut c, e, [0.8, 0.8, 0.8, 1.0]);
        let md = c.terminar().elementos[0].medidas;
        assert!((md.volumen - 1.0).abs() < 1e-4, "{md:?}");
        assert!(
            (md.planta - 1.0).abs() < 1e-4
                && (md.alzado - 2.0).abs() < 1e-4
                && (md.superficie - 6.0).abs() < 1e-4
        );
        assert!(md.cerrado);
        // Caso negativo: sin la tapa de arriba, abierto.
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWall", "");
        let p: Vec<[f64; 3]> = (0..8)
            .map(|i| [(i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64])
            .collect();
        let mut idx = Vec::new();
        for f in [
            [0, 1, 3, 2],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ] {
            idx.extend([f[0], f[1], f[2], f[0], f[2], f[3]]);
        }
        c.malla(e, &p, None, &idx, [0.8, 0.8, 0.8, 1.0]);
        assert!(!c.terminar().elementos[0].medidas.cerrado);
    }

    #[test]
    fn los_niveles_se_ordenan_por_cota() {
        let mut c = Constructor3d::nuevo();
        let a = c.elemento("IfcWall", "");
        let b = c.elemento("IfcSlab", "");
        let _sin = c.elemento("IfcBeam", "");
        c.niveles(
            vec![
                Nivel {
                    nombre: "2DO PISO".into(),
                    cota: 6.65,
                    clave: "2gRXFgjRn2HPE$YoDLX3FV".into(),
                },
                Nivel {
                    nombre: "1ER PISO".into(),
                    cota: 3.4,
                    ..Default::default()
                },
            ],
            &[(a, 0), (b, 1)],
        );
        c.poner_clave(a, "0K7w7JxVz4MRkRhRWvQ$a9");
        cubo(&mut c, a, [0.8, 0.8, 0.8, 1.0]);
        let m = c.terminar();
        assert_eq!(m.niveles[0].nombre, "1ER PISO");
        assert_eq!(m.elementos[0].nivel, Some(1));
        assert_eq!(m.elementos[1].nivel, Some(0));
        assert_eq!(m.elementos[2].nivel, None);
        // Las claves estables van con lo suyo al ordenar y por los bytes.
        assert_eq!(m.niveles[1].clave, "2gRXFgjRn2HPE$YoDLX3FV");
        assert_eq!(m.elementos[0].clave, "0K7w7JxVz4MRkRhRWvQ$a9");
        assert_eq!(Modelo3d::de_bytes(&m.a_bytes()).as_ref(), Some(&m));
        // Caso negativo: la cache de la version de antes no se entiende.
        let mut vieja = m.a_bytes();
        vieja[7] = 3;
        assert!(Modelo3d::de_bytes(&vieja).is_none());
    }

    #[test]
    fn ida_y_vuelta_por_bytes() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcSlab", "Losa ñ");
        cubo(&mut c, e, [0.8, 0.8, 0.8, 1.0]);
        let m = c.terminar();
        let b = m.a_bytes();
        assert_eq!(Modelo3d::de_bytes(&b).as_ref(), Some(&m));
        // Caso negativo: cortado o con otra marca, nada.
        assert!(Modelo3d::de_bytes(&b[..b.len() - 3]).is_none());
        assert!(Modelo3d::de_bytes(b"PXCAD\0\0\x04").is_none());
    }

    #[test]
    fn los_tipos_se_leen_en_espanol() {
        assert_eq!(tipo_legible("IfcWallStandardCase"), "Muro");
        assert_eq!(tipo_legible("IfcDoor"), "Puerta");
        // Caso negativo: lo desconocido, sin el «Ifc».
        assert_eq!(tipo_legible("IfcAlgoRaro"), "AlgoRaro");
    }
}

#[cfg(test)]
mod pruebas_lineas {
    use super::*;

    #[test]
    fn lineas_y_puntos_van_aparte_y_cuentan_en_la_caja() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("Alineamiento", "Eje 1");
        c.linea(
            e,
            &[
                [100.0, 200.0, 10.0],
                [110.0, 200.0, 11.0],
                [120.0, 205.0, 12.0],
            ],
            [1.0, 0.0, 0.0, 1.0],
        );
        let p = c.elemento("Punto", "15");
        c.punto(p, [105.0, 190.0, 9.0], [1.0, 1.0, 0.0, 1.0]);
        let m = c.terminar();
        assert_eq!(m.lineas, vec![0, 1, 1, 2]);
        assert_eq!(m.puntos.len(), 6);
        assert!(!m.vacio());
        assert!((m.caja[1] - (-10.0)).abs() < 1e-4 && (m.caja[5] - 2.0).abs() < 1e-4);
        let b = m.a_bytes();
        assert_eq!(Modelo3d::de_bytes(&b).as_ref(), Some(&m));
        // Caso negativo: una linea de un solo punto no dibuja nada.
        let mut c = Constructor3d::nuevo();
        c.linea(0, &[[0.0; 3]], [1.0; 4]);
        assert!(c.terminar().vacio());
    }
}
