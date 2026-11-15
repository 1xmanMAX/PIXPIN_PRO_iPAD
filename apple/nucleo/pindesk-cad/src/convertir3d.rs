//! **Un plano DWG o DXF en 3D**, para girarlo en [`crate::ventana3d`] (el
//! visor de los IFC y los Revit).
//!
//! - **Lo que tiene volumen** sale de `lector_cad::tres_d::modelo` (nov-2026):
//!   los solidos y superficies ACIS (3DSOLID, REGION, BODY, *SURFACE)
//!   teselados, los MESH suavizados, las mallas de caras y de M x N, las
//!   3DFACE y lo que tiene espesor (LINE, CIRCLE, ARC, polilineas, SOLID).
//!   Cada uno es un elemento con su clave estable (su handle, con los de los
//!   INSERT por los que se llega a el: `2A/1F`), su capa y su color (capa,
//!   *PorBloque* del INSERT o color verdadero) ya resueltos. Los bloques se
//!   cuecen: cada repeticion es una copia (el visor no dibuja ejemplares).
//! - **Lo que solo tiene cota** sigue como antes: curvas de nivel a su
//!   altura, polilineas 3D de un trazado, puntos de un levantamiento y el
//!   dibujo de reserva de los objetos de Civil 3D, como rayas y puntos.
//!
//! Las capas van como «niveles» del visor (su panel las muestra y oculta) y
//! los tipos como categorias. Las 3DFACE de una misma capa y color se juntan
//! en una malla: asi un terreno de miles de caras muestra solo sus aristas
//! vivas, no cada triangulo. Los textos y sombreados se quedan en la planta.

use std::collections::{BTreeMap, HashMap, HashSet};

use lector_cad::geom::Matriz;
use lector_cad::modelo::{Entidad, Forma, Geom3d, P3, TipoPolilinea};
use lector_cad::tres_d::{self, Bloque3d, Opciones3d};
use lector_cad::{Color, Dibujo};

use crate::convertir::{Afin, COLOR_7, de_color, ocs, polilinea_2d};
use crate::modelo3d::{Constructor3d, Modelo3d, Nivel};
use crate::teselar;

const PROFUNDIDAD_MAX: u32 = 32;
/// Mas puntos que esto se dibujan sin poder tocarlos uno a uno.
const PUNTOS_CON_NOMBRE: usize = 50_000;

/// **Los triangulos que caben en el visor**, ya con los bloques cocidos
/// (cada repeticion cuenta). Un modelo de IFC grande anda por ahi; con mas,
/// se baja el nivel de detalle y, si aun no cabe, se deja lo que sobra.
pub const TRIANGULOS_MAX: usize = 4_000_000;

/// Como se apunta en `Modelo::sin_dibujar` del plano (el 2D) que tiene 3D:
/// «3d: 3DSOLID» y cuantos. Lo lee el visor de planos para ofrecer el 3D.
pub const CON_3D: &str = "3d: ";

/// El gris del color 7 (blanco o negro segun el fondo) en las rayas.
const GRIS_RAYAS: [f32; 4] = [0.82, 0.83, 0.85, 1.0];
/// Y en las caras.
const GRIS_CARAS: [f32; 4] = [0.78, 0.78, 0.76, 1.0];

fn p3(m: &Afin, x: f64, y: f64, z: f64) -> [f64; 3] {
    [
        m.m[0][0] * x + m.m[0][1] * y + m.m[0][2] * z + m.m[0][3],
        m.m[1][0] * x + m.m[1][1] * y + m.m[1][2] * z + m.m[1][3],
        m.m[2][0] * x + m.m[2][1] * y + m.m[2][2] * z + m.m[2][3],
    ]
}

fn v3(m: &Afin, v: &P3) -> [f64; 3] {
    p3(m, v[0], v[1], v[2])
}

/// RGBA empaquetado (rojo abajo) a `f32`; el color 7, gris claro.
fn a_f32(c: u32) -> [f32; 4] {
    if c == COLOR_7 {
        return GRIS_RAYAS;
    }
    [
        (c & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        ((c >> 16) & 255) as f32 / 255.0,
        1.0,
    ]
}

#[derive(Clone)]
struct Cx {
    m: Afin,
    /// La capa del INSERT (su indice), para lo de la capa «0».
    capa: Option<u32>,
    color: u32,
    profundidad: u32,
}

struct Conv<'d> {
    doc: &'d Dibujo,
    c: Constructor3d,
    abiertos: HashSet<usize>,
    /// Los bloques por nombre (AutoCAD no distingue mayusculas).
    bloques: crate::convertir::Bloques<'d>,
    /// El indice de la capa «0», la que hereda la del INSERT.
    capa_cero: Option<u32>,
    /// Un elemento por capa (al tocar algo, se nombra su capa).
    capas: HashMap<(&'static str, String), u32>,
    /// Las caras, juntas por capa y color hasta el final.
    caras: BTreeMap<(u32, u32), Vec<[f64; 3]>>,
    puntos: usize,
    /// Las entidades (su handle) que ya salen de `tres_d` con su malla: aqui
    /// no se dibujan otra vez (ni su dibujo de reserva).
    con_malla: HashSet<u64>,
    /// La capa de cada elemento, para ponerlos en su «nivel».
    capa_de: Vec<(u32, String)>,
    /// Las mallas de caras y de M x N (su handle): en DXF son POLYLINE como
    /// las polilineas con espesor, y se nombran distinto.
    mallas_de_caras: HashSet<u64>,
}

impl<'d> Conv<'d> {
    /// El elemento de las rayas (`Lineas`) o de las caras juntas (`Caras`)
    /// de una capa: uno de cada por capa, con `lineas:<capa>` o
    /// `caras:<capa>` de clave.
    fn elemento(&mut self, tipo: &'static str, capa: &str) -> u32 {
        if let Some(e) = self.capas.get(&(tipo, capa.to_string())) {
            return *e;
        }
        let e = self.c.elemento(tipo, capa);
        self.c
            .poner_clave(e, &format!("{}:{capa}", tipo.to_lowercase()));
        self.capas.insert((tipo, capa.to_string()), e);
        self.capa_de.push((e, capa.to_string()));
        e
    }

    /// La capa efectiva (su nombre y su indice) y el color de una entidad.
    fn estilo(&self, e: &Entidad, cx: &Cx) -> Option<(&'d str, u32, u32)> {
        if e.invisible {
            return None;
        }
        let capa = match cx.capa {
            Some(c) if Some(e.capa) == self.capa_cero => c,
            _ => e.capa,
        };
        let doc = self.doc;
        let l = doc.capas.get(capa as usize).or_else(|| doc.capas.first())?;
        if !l.visible() {
            return None;
        }
        let color = match &e.color {
            Color::PorBloque => cx.color,
            Color::PorCapa => de_color(&l.color).unwrap_or(COLOR_7),
            c => de_color(c).unwrap_or(COLOR_7),
        };
        Some((l.nombre.as_str(), capa, color))
    }

    fn raya(&mut self, capa: &str, pts: &[[f64; 3]], color: u32) {
        if pts.len() >= 2 && pts.iter().all(|p| p.iter().all(|v| v.is_finite())) {
            let e = self.elemento("Lineas", capa);
            self.c.linea(e, pts, a_f32(color));
        }
    }

    fn caras(&mut self, capa: &str, tri: &[[f64; 3]], color: u32) {
        if tri.iter().any(|p| p.iter().any(|v| !v.is_finite())) {
            return;
        }
        let e = self.elemento("Caras", capa);
        self.caras
            .entry((e, color))
            .or_default()
            .extend_from_slice(tri);
    }

    fn entidad(&mut self, e: &'d Entidad, cx: &Cx) {
        let Some((capa, indice_capa, color)) = self.estilo(e, cx) else {
            return;
        };
        if e.handle != 0 && self.con_malla.contains(&e.handle) {
            return;
        }
        let m = cx.m;
        match &e.forma {
            Forma::Linea { a, b } => self.raya(capa, &[v3(&m, a), v3(&m, b)], color),
            Forma::Punto { p, .. } => {
                let q = v3(&m, p);
                if !q.iter().all(|v| v.is_finite()) {
                    return;
                }
                self.puntos += 1;
                let el = if self.puntos <= PUNTOS_CON_NOMBRE {
                    let el = self.c.elemento("Punto", &format!("{capa} · Z {:.3}", q[2]));
                    self.capa_de.push((el, capa.to_string()));
                    el
                } else {
                    self.elemento("Lineas", capa)
                };
                let col = if color == COLOR_7 {
                    [1.0, 0.85, 0.15, 1.0]
                } else {
                    a_f32(color)
                };
                self.c.punto(el, q, col);
            }
            Forma::Circulo {
                centro,
                radio,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let pts: Vec<[f64; 3]> = teselar::circulo([centro[0], centro[1]], *radio)
                    .into_iter()
                    .map(|p| p3(&t, p[0], p[1], centro[2]))
                    .collect();
                self.raya(capa, &pts, color);
            }
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let pts: Vec<[f64; 3]> =
                    teselar::arco([centro[0], centro[1]], *radio, *inicio, *fin)
                        .into_iter()
                        .map(|p| p3(&t, p[0], p[1], centro[2]))
                        .collect();
                self.raya(capa, &pts, color);
            }
            Forma::Elipse(fv) => {
                let lector_cad::modelo::Elipse {
                    centro,
                    eje,
                    razon,
                    inicio,
                    fin,
                    normal,
                } = &**fv;
                let (n, a) = (normal, eje);
                let menor = [
                    n[1] * a[2] - n[2] * a[1],
                    n[2] * a[0] - n[0] * a[2],
                    n[0] * a[1] - n[1] * a[0],
                ];
                let r = *razon;
                // Mas trozos cuanto mas aplastada (como en la planta).
                let pts: Vec<[f64; 3]> = teselar::circulo_unidad(r, *inicio, *fin)
                    .into_iter()
                    .map(|p| {
                        let (k, s) = (p[0], p[1]);
                        p3(
                            &m,
                            centro[0] + a[0] * k + menor[0] * r * s,
                            centro[1] + a[1] * k + menor[1] * r * s,
                            centro[2] + a[2] * k + menor[2] * r * s,
                        )
                    })
                    .collect();
                self.raya(capa, &pts, color);
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::D3,
                vertices,
                cerrada,
                ..
            } => {
                let mut pts: Vec<[f64; 3]> = vertices.iter().map(|v| v3(&m, &v.p)).collect();
                if *cerrada && pts.len() > 2 {
                    pts.push(pts[0]);
                }
                self.raya(capa, &pts, color);
            }
            Forma::Polilinea {
                vertices,
                cerrada,
                elevacion,
                normal,
                ..
            } => {
                let t = m.por(&ocs(normal));
                let v: Vec<([f64; 2], f64)> = vertices
                    .iter()
                    .map(|v| ([v.p[0], v.p[1]], v.bulto))
                    .collect();
                let pts: Vec<[f64; 3]> = polilinea_2d(&v, *cerrada)
                    .into_iter()
                    .map(|q| p3(&t, q[0], q[1], *elevacion))
                    .collect();
                self.raya(capa, &pts, color);
            }
            Forma::Spline(fv) => {
                let lector_cad::modelo::Spline {
                    grado,
                    nudos,
                    control,
                    pesos,
                    ajuste,
                    ..
                } = &**fv;
                let z = if control.is_empty() {
                    ajuste.iter().map(|c| c[2]).sum::<f64>() / ajuste.len().max(1) as f64
                } else {
                    control.iter().map(|c| c[2]).sum::<f64>() / control.len() as f64
                };
                let pts = if control.len() >= 2 {
                    teselar::spline((*grado).max(1) as usize, nudos, control, pesos)
                } else {
                    teselar::por_puntos(&ajuste.iter().map(|c| [c[0], c[1]]).collect::<Vec<_>>())
                };
                let pts: Vec<[f64; 3]> = pts.into_iter().map(|q| p3(&m, q[0], q[1], z)).collect();
                self.raya(capa, &pts, color);
            }
            Forma::Solido(fv) => {
                let lector_cad::modelo::Solido { esquinas, normal } = &**fv;
                let t = m.por(&ocs(normal));
                let p = esquinas.map(|v| v3(&t, &v));
                self.caras(capa, &[p[0], p[1], p[2], p[1], p[3], p[2]], color);
            }
            // Las 3DFACE y las mallas de caras y de M x N salen de `tres_d`.
            Forma::Cara3d { .. } | Forma::Malla { .. } => {}
            Forma::Desconocida {
                grafico: Some(g), ..
            } => {
                if let Some(crate::proxy::Reserva::Dibujo(prims)) = crate::proxy::leer(g) {
                    for p in prims {
                        match p {
                            crate::proxy::Primitiva::Raya { puntos, color: c } => {
                                let pts: Vec<[f64; 3]> =
                                    puntos.iter().map(|q| p3(&m, q[0], q[1], q[2])).collect();
                                self.raya(capa, &pts, c.unwrap_or(color));
                            }
                            crate::proxy::Primitiva::Caras { puntos, color: c } => {
                                let pts: Vec<[f64; 3]> =
                                    puntos.iter().map(|q| p3(&m, q[0], q[1], q[2])).collect();
                                self.caras(capa, &pts, c.unwrap_or(color));
                            }
                            crate::proxy::Primitiva::Texto { .. } => {}
                        }
                    }
                }
            }
            Forma::Insercion(fv) => {
                let lector_cad::modelo::Insercion {
                    bloque,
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
                let Some(i) = self.bloques.get(bloque) else {
                    return;
                };
                if cx.profundidad >= PROFUNDIDAD_MAX || self.abiertos.contains(&i) {
                    return;
                }
                let doc = self.doc;
                let b = &doc.bloques[i];
                let base = b.base;
                let (filas, cols) = ((*filas).max(1) as usize, (*columnas).max(1) as usize);
                let comun = m
                    .por(&ocs(normal))
                    .por(&Afin::traslacion(pos[0], pos[1], pos[2]))
                    .por(&Afin::giro_z(*giro));
                let escala = Afin::escala(escala[0], escala[1], escala[2])
                    .por(&Afin::traslacion(-base[0], -base[1], -base[2]));
                self.abiertos.insert(i);
                for k in 0..(filas * cols).min(2000) {
                    let (f, c) = (k / cols, k % cols);
                    let hijo = Cx {
                        m: comun
                            .por(&Afin::traslacion(
                                c as f64 * esp_columnas,
                                f as f64 * esp_filas,
                                0.0,
                            ))
                            .por(&escala),
                        capa: Some(indice_capa),
                        color,
                        profundidad: cx.profundidad + 1,
                    };
                    for e in &b.entidades {
                        self.entidad(e, &hijo);
                    }
                }
                self.abiertos.remove(&i);
            }
            _ => {}
        }
    }
}

/// **El modelo 3D de `tres_d` que cabe en el visor**: con el nivel de
/// detalle de trabajo (2) y, si con los bloques cocidos pasa de
/// [`TRIANGULOS_MAX`], con el 1 y luego el 0. El visor no cambia de malla
/// mientras se mueve, asi que el nivel se elige aqui, una vez, por tamano.
pub fn modelo_que_cabe(doc: &Dibujo) -> (tres_d::Modelo3d, u8) {
    let mut ultimo = None;
    for nivel in [2u8, 1, 0] {
        let mut o = Opciones3d::nivel(nivel);
        o.max_triangulos = TRIANGULOS_MAX;
        let m = tres_d::modelo(doc, &o);
        if !m.informe.truncado && triangulos_cocidos(&m, TRIANGULOS_MAX) <= TRIANGULOS_MAX {
            return (m, nivel);
        }
        ultimo = Some((m, nivel));
    }
    ultimo.unwrap_or_default()
}

/// Los triangulos con cada repeticion de bloque contada (hasta pasar de `tope`).
fn triangulos_cocidos(m: &tres_d::Modelo3d, tope: usize) -> usize {
    let mut total = 0usize;
    m.recorrer(&mut |p, _, _, _| {
        if total <= tope {
            total += m.mallas.get(p.malla as usize).map_or(0, |x| x.triangulos());
        }
    });
    total
}

/// Lo que lleva la cuenta al poner las partes en el visor.
struct Colocar<'a> {
    m3: &'a tres_d::Modelo3d,
    /// Triangulos ya puestos (los que pasan de [`TRIANGULOS_MAX`] se dejan).
    puestos: usize,
    dejados: usize,
}

/// Lo heredado al bajar por un ejemplar: la matriz al mundo, la capa y el
/// color del INSERT y el camino de handles hasta aqui.
struct Arriba<'a> {
    t: Matriz,
    capa: u32,
    color: [u8; 4],
    camino: &'a str,
    prof: u32,
}

impl Conv<'_> {
    /// Las partes de un bloque de `tres_d` (y las de sus ejemplares) en el
    /// mundo, cada una un elemento con su clave: el camino de handles.
    fn colocar(&mut self, k: &mut Colocar, b: &Bloque3d, a: &Arriba) {
        if a.prof > PROFUNDIDAD_MAX {
            return;
        }
        for p in &b.partes {
            let c = p.capa.unwrap_or(a.capa);
            let col = p.color.unwrap_or(a.color);
            let Some(malla) = k.m3.mallas.get(p.malla as usize) else {
                continue;
            };
            if k.puestos + malla.triangulos() > TRIANGULOS_MAX {
                k.dejados += 1;
                continue;
            }
            k.puestos += malla.triangulos();
            let clave = if p.handle == 0 {
                String::new()
            } else if a.camino.is_empty() {
                format!("{:X}", p.handle)
            } else {
                format!("{}/{:X}", a.camino, p.handle)
            };
            let puesta = tres_d::transformar(malla, &a.t);
            self.parte(&p.tipo, &puesta, k.m3, c, col, &clave);
        }
        // Las celdas de un MINSERT comparten handle: `#1`, `#2`... detras.
        let mut vistos: HashMap<u64, u32> = HashMap::new();
        for e in &b.ejemplares {
            let n = vistos.entry(e.handle).or_default();
            let tramo = if *n == 0 {
                format!("{:X}", e.handle)
            } else {
                format!("{:X}#{n}", e.handle)
            };
            *n += 1;
            let Some(hijo) = k.m3.bloques.get(e.bloque as usize) else {
                continue;
            };
            let capa = e.capa.unwrap_or(a.capa);
            if k.m3.capas.get(capa as usize).is_some_and(|x| !x.visible) {
                continue;
            }
            let camino = if a.camino.is_empty() {
                tramo
            } else {
                format!("{}/{tramo}", a.camino)
            };
            let abajo = Arriba {
                t: a.t.por(&e.matriz),
                capa,
                color: e.color.unwrap_or(a.color),
                camino: &camino,
                prof: a.prof + 1,
            };
            self.colocar(k, hijo, &abajo);
        }
    }

    /// Una malla ya en el mundo: las 3DFACE, juntas por capa y color; lo
    /// demas, un elemento con su tipo, el nombre de su capa y su clave.
    fn parte(
        &mut self,
        tipo: &str,
        malla: &tres_d::Malla,
        m3: &tres_d::Modelo3d,
        capa: u32,
        color: [u8; 4],
        clave: &str,
    ) {
        if malla.vacia()
            || malla
                .posiciones
                .iter()
                .any(|p| p.iter().any(|v| !v.is_finite()))
        {
            return;
        }
        let nombre_capa = m3
            .capas
            .get(capa as usize)
            .map_or("0", |c| c.nombre.as_str());
        // El color 7 llega como blanco: en el visor, gris (se ve en los dos fondos).
        let blanco = color[..3] == [255, 255, 255];
        if tipo == "3DFACE" {
            let pts: Vec<[f64; 3]> = malla
                .indices
                .iter()
                .filter_map(|&i| malla.posiciones.get(i as usize).copied())
                .collect();
            let col = if blanco {
                COLOR_7
            } else {
                crate::convertir::rgba(color[0], color[1], color[2])
            };
            self.caras(nombre_capa, &pts, col);
            return;
        }
        let col = if blanco {
            [
                GRIS_CARAS[0],
                GRIS_CARAS[1],
                GRIS_CARAS[2],
                color[3] as f32 / 255.0,
            ]
        } else {
            color.map(|v| v as f32 / 255.0)
        };
        let normales: Vec<[f32; 3]> = malla
            .normales
            .iter()
            .map(|n| [n[0] as f32, n[1] as f32, n[2] as f32])
            .collect();
        let handle = u64::from_str_radix(clave.rsplit('/').next().unwrap_or(""), 16).ok();
        let tipo = match handle {
            Some(h) if tipo == "POLYLINE" && self.mallas_de_caras.contains(&h) => "POLYFACE",
            _ => tipo,
        };
        let el = self.c.elemento(tipo, nombre_capa);
        if !clave.is_empty() {
            self.c.poner_clave(el, clave);
        }
        self.capa_de.push((el, nombre_capa.to_string()));
        self.c
            .malla(el, &malla.posiciones, Some(&normales), &malla.indices, col);
    }
}

/// Las capas como los «niveles» del visor (`capa:<nombre>` de clave, por
/// orden alfabetico): su panel las muestra y oculta como las plantas de un IFC.
fn capas_como_niveles(c: &mut Constructor3d, capa_de: &[(u32, String)]) {
    let mut nombres: Vec<&str> = capa_de.iter().map(|(_, n)| n.as_str()).collect();
    nombres.sort_unstable();
    nombres.dedup();
    let niveles: Vec<Nivel> = nombres
        .iter()
        .enumerate()
        .map(|(i, n)| Nivel {
            nombre: n.to_string(),
            cota: i as f64,
            clave: format!("capa:{n}"),
        })
        .collect();
    let de: Vec<(u32, u32)> = capa_de
        .iter()
        .filter_map(|(e, n)| Some((*e, nombres.binary_search(&n.as_str()).ok()? as u32)))
        .collect();
    c.niveles(niveles, &de);
}

/// El plano en 3D (el espacio modelo).
pub fn convertir3d(doc: &Dibujo) -> Modelo3d {
    let t = std::time::Instant::now();
    let (m3, nivel) = modelo_que_cabe(doc);
    let ms_teselar = t.elapsed().as_millis() as u64;
    let mut con_malla = HashSet::new();
    m3.recorrer(&mut |p, _, _, _| {
        if p.handle != 0 {
            con_malla.insert(p.handle);
        }
    });
    let mut cv = Conv {
        doc,
        c: Constructor3d::nuevo(),
        abiertos: HashSet::new(),
        bloques: crate::convertir::Bloques::nuevo(doc),
        capa_cero: doc
            .capas
            .iter()
            .position(|c| c.nombre == "0")
            .map(|i| i as u32),
        capas: HashMap::new(),
        caras: BTreeMap::new(),
        puntos: 0,
        con_malla,
        capa_de: Vec::new(),
        mallas_de_caras: doc
            .bloques
            .iter()
            .flat_map(|b| &b.entidades)
            .filter(|e| e.handle != 0 && matches!(e.forma, Forma::Malla { .. }))
            .map(|e| e.handle)
            .collect(),
    };
    // Lo que tiene volumen, de `tres_d`.
    let mut k = Colocar {
        m3: &m3,
        puestos: 0,
        dejados: 0,
    };
    let raiz3 = Arriba {
        t: Matriz::IDENTIDAD,
        capa: 0,
        color: [255; 4],
        camino: "",
        prof: 0,
    };
    cv.colocar(&mut k, &m3.modelo, &raiz3);
    let (puestos, dejados) = (k.puestos, k.dejados);
    // Lo que solo tiene cota.
    let raiz = Cx {
        m: Afin::IDENTIDAD,
        capa: None,
        color: COLOR_7,
        profundidad: 0,
    };
    for e in doc.modelo() {
        cv.entidad(e, &raiz);
    }
    let caras = std::mem::take(&mut cv.caras);
    for ((e, color), pts) in caras {
        let idx: Vec<u32> = (0..pts.len() as u32).collect();
        let col = if color == COLOR_7 {
            GRIS_CARAS
        } else {
            a_f32(color)
        };
        cv.c.malla(e, &pts, None, &idx, col);
    }
    let capa_de = std::mem::take(&mut cv.capa_de);
    capas_como_niveles(&mut cv.c, &capa_de);
    let mut m = cv.c.terminar();
    // En que mide: de `$INSUNITS`; si no lo dice, nada (no se pone unidad).
    m.metros = if doc.cabecera.insunits > 0 {
        m3.metros_por_unidad as f32
    } else {
        0.0
    };
    let inf = &m3.informe;
    tracing::info!(
        nivel,
        ms_teselar,
        triangulos = puestos,
        dejados,
        truncado = inf.truncado,
        caras_exactas = inf.caras_exactas,
        caras_aproximadas = inf.caras_aproximadas,
        caras_fallidas = inf.caras_fallidas,
        acis_rotos = inf.acis_rotos,
        por_tipo = ?inf.por_tipo,
        "plano en 3D"
    );
    m
}

/// **Si el plano tiene algo en 3D** (solidos, superficies, MESH, 3DFACE,
/// mallas de caras o espesor) en lo que se ve del espacio modelo, tambien
/// dentro de sus bloques: cuantos de cada tipo. Sin teselar nada: es mirar
/// que trae cada entidad, al leer el 2D.
pub fn lo_que_tiene_3d(doc: &Dibujo) -> Vec<(String, u32)> {
    fn es_3d(e: &Entidad) -> bool {
        match (e.tres_d.as_deref(), &e.forma) {
            (Some(Geom3d::Acis(_) | Geom3d::Subd(_)), _) => true,
            (Some(Geom3d::Espesor { espesor, .. }), _) => *espesor != 0.0 && espesor.is_finite(),
            (_, Forma::Cara3d { .. } | Forma::Malla { .. }) => true,
            _ => false,
        }
    }
    let bloques = crate::convertir::Bloques::nuevo(doc);
    let mut cuenta: BTreeMap<String, u32> = BTreeMap::new();
    let mut vistos: HashSet<usize> = HashSet::new();
    let mut pendientes: Vec<(&Entidad, bool)> = doc.modelo().iter().map(|e| (e, true)).collect();
    while let Some((e, en_modelo)) = pendientes.pop() {
        if e.invisible || (en_modelo && !doc.capa_de(e).visible()) {
            continue;
        }
        if let Forma::Insercion(fv) = &e.forma {
            let lector_cad::modelo::Insercion { bloque, .. } = &**fv;
            if let Some(i) = bloques.get(bloque)
                && vistos.insert(i)
                && let Some(b) = doc.bloques.get(i)
            {
                pendientes.extend(b.entidades.iter().map(|e| (e, false)));
            }
            continue;
        }
        if es_3d(e) {
            *cuenta.entry(e.tipo().to_string()).or_default() += 1;
        }
    }
    cuenta.into_iter().collect()
}

/// Cuantos objetos en 3D apunto el plano (el 2D) en su `sin_dibujar`
/// (con [`CON_3D`] delante).
pub fn cuantos_3d(sin_dibujar: &[(String, u32)]) -> u32 {
    sin_dibujar
        .iter()
        .filter(|(t, _)| t.starts_with(CON_3D))
        .map(|(_, n)| *n)
        .sum()
}

pub fn convertir3d_fichero(ruta: &std::path::Path) -> Result<Modelo3d, String> {
    let doc = crate::leer::leer(ruta)?;
    Ok(convertir3d(&doc))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un poste (LINE con espesor, PorBloque) en un bloque `P`; `Q` lo
    /// inserta otra vez dentro; en el modelo, un MINSERT de `P` de 2 x 1 y
    /// un INSERT de `Q` verde.
    const BLOQUES: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1018\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nContinuous\n\
0\nLAYER\n2\nPOSTES\n70\n0\n62\n1\n6\nContinuous\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n\
0\nBLOCK\n8\n0\n2\nP\n70\n0\n10\n0\n20\n0\n30\n0\n\
0\nLINE\n5\nA0\n8\n0\n62\n0\n10\n0\n20\n0\n30\n0\n11\n1\n21\n0\n31\n0\n39\n3\n0\nENDBLK\n8\n0\n\
0\nBLOCK\n8\n0\n2\nQ\n70\n0\n10\n0\n20\n0\n30\n0\n\
0\nINSERT\n5\nC0\n8\n0\n62\n0\n2\nP\n10\n0\n20\n10\n30\n0\n0\nENDBLK\n8\n0\n\
0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nINSERT\n5\nB0\n8\nPOSTES\n2\nP\n10\n0\n20\n0\n30\n0\n70\n2\n71\n1\n44\n5\n45\n0\n\
0\nINSERT\n5\nD0\n8\nPOSTES\n62\n3\n2\nQ\n10\n100\n20\n0\n30\n0\n\
0\nENDSEC\n0\nEOF\n";

    #[test]
    fn cada_repeticion_de_un_bloque_tiene_su_clave_estable() {
        let d = crate::leer::leer_bytes(BLOQUES.as_bytes()).unwrap();
        let m = convertir3d(&d);
        let mut claves: Vec<&str> = m
            .elementos
            .iter()
            .filter(|e| e.tipo == "LINE")
            .map(|e| e.clave.as_str())
            .collect();
        claves.sort_unstable();
        // Las dos celdas del MINSERT y el poste de Q dentro de D0.
        assert_eq!(claves, ["B0#1/A0", "B0/A0", "D0/C0/A0"]);
        // Cada repeticion, en su sitio: la segunda celda, 5 a la derecha.
        let xs = |clave: &str| {
            let el = m.elemento_de_clave(clave).unwrap();
            let xs: Vec<f64> = m
                .vertices
                .iter()
                .filter(|v| v.elemento == el)
                .map(|v| m.origen[0] + v.pos[0] as f64)
                .collect();
            (
                xs.iter().copied().fold(f64::MAX, f64::min),
                xs.iter().copied().fold(f64::MIN, f64::max),
            )
        };
        assert_eq!(xs("B0/A0"), (0.0, 1.0));
        assert_eq!(xs("B0#1/A0"), (5.0, 6.0));
        assert_eq!(xs("D0/C0/A0"), (100.0, 101.0));
        // PorBloque: rojo (la capa del MINSERT) y verde (el color del INSERT).
        let color = |clave: &str| {
            let el = m.elemento_de_clave(clave).unwrap();
            m.vertices.iter().find(|v| v.elemento == el).unwrap().color
        };
        assert_eq!(color("B0/A0"), 0xff00_00ff);
        assert_eq!(color("D0/C0/A0"), 0xff00_ff00);
        // Sin $INSUNITS no se sabe en que mide: sin unidad.
        assert_eq!(m.metros, 0.0);
        // Caso negativo: una clave que no es de ninguna repeticion.
        assert!(m.elemento_de_clave("B0#2/A0").is_none());
    }

    #[test]
    fn un_plano_pequeno_va_con_el_detalle_de_trabajo() {
        let d = crate::leer::leer_bytes(BLOQUES.as_bytes()).unwrap();
        let (m, nivel) = modelo_que_cabe(&d);
        assert_eq!(nivel, 2);
        assert!(!m.informe.truncado);
        // Cocidos: tres postes de dos triangulos.
        assert_eq!(triangulos_cocidos(&m, usize::MAX), 6);
    }

    #[test]
    fn lo_3d_apuntado_en_el_2d_se_cuenta() {
        let v = vec![
            (format!("{CON_3D}3DSOLID"), 3),
            ("sin dibujo: AeccDbSurfaceTin".to_string(), 1),
            (format!("{CON_3D}MESH"), 2),
        ];
        assert_eq!(cuantos_3d(&v), 5);
        // Caso negativo: nada 3D apuntado.
        assert_eq!(cuantos_3d(&v[1..2]), 0);
    }
}
