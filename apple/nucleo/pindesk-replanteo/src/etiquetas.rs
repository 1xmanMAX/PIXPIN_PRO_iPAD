//! **Donde va la etiqueta de cada punto sin pisarse con las otras**
//! (Android 0.255 y 0.256, `EtiquetasDelPlano.kt`; el usuario: «con sus
//! etiquetas, que se vea todo el conjunto»). Antes, con mas de 600 puntos a
//! la vista, no se escribia ninguna; y con menos se amontonaban.
//!
//! A cada punto se le prueban cuatro sitios alrededor (arriba a la derecha,
//! abajo a la derecha, arriba a la izquierda y abajo a la izquierda) y se
//! queda en el primero que no pisa una etiqueta ya puesta, el simbolo de
//! otro punto ni un obstaculo (la flecha del norte, la escala, la leyenda);
//! entre los libres, antes los que no cruzan una linea del dibujo (el eje,
//! los bordes, las fachadas). Van primero las de mas
//! [`Candidata::prioridad`] (el elegido, la estacion...) y, a igualdad, en
//! el orden del archivo; la que no cabe no se escribe (al acercar, como se
//! separan, salen todas).
//!
//! Es lineal: una rejilla de celdas de [`CELDA`] pixeles guarda lo ocupado.

use std::collections::{HashMap, HashSet};

/// El lado de las celdas de la rejilla, en pixeles.
pub const CELDA: f32 = 64.0;

/// Un punto en la pantalla y el tamaño de su etiqueta (sin tamaño, no se
/// escribe).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidata {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub prioridad: i32,
}

impl Candidata {
    pub fn nueva(x: f32, y: f32, ancho: f32, alto: f32) -> Candidata {
        Candidata {
            x,
            y,
            ancho,
            alto,
            prioridad: 0,
        }
    }
}

/// Los cuatro sitios, en el orden en que se prueban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    ArribaDerecha,
    AbajoDerecha,
    ArribaIzquierda,
    AbajoIzquierda,
}

impl Lado {
    pub const TODOS: [Lado; 4] = [
        Lado::ArribaDerecha,
        Lado::AbajoDerecha,
        Lado::ArribaIzquierda,
        Lado::AbajoIzquierda,
    ];
}

/// Una etiqueta puesta: su esquina de arriba a la izquierda y el lado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puesta {
    pub izquierda: f32,
    pub arriba: f32,
    pub lado: Lado,
}

/// **Coloca las etiquetas**: para cada candidata, su sitio o `None`.
/// `radio`: el medio lado del simbolo; `hueco`: lo que se separa del
/// simbolo. `obstaculos`: cajas `[x0, y0, x1, y1]` donde no puede ir
/// ninguna; `lineas`: tramos `[xa, ya, xb, yb]` que se prefiere no cruzar.
pub fn colocar(
    cs: &[Candidata],
    radio: f32,
    hueco: f32,
    obstaculos: &[[f32; 4]],
    lineas: &[[f32; 4]],
) -> Vec<Option<Puesta>> {
    let mut salida = vec![None; cs.len()];
    let mut ocupado = Rejilla::default();
    // Los simbolos de todos, antes que ninguna etiqueta.
    for (i, c) in cs.iter().enumerate() {
        ocupado.poner(
            [c.x - radio, c.y - radio, c.x + radio, c.y + radio],
            Dueno::Punto(i),
        );
    }
    for o in obstaculos {
        ocupado.poner(*o, Dueno::Obstaculo);
    }
    let rayas = Rayas::nuevas(lineas);
    let mut orden: Vec<usize> = (0..cs.len()).collect();
    orden.sort_by(|&a, &b| cs[b].prioridad.cmp(&cs[a].prioridad).then(a.cmp(&b)));
    let g = radio + hueco;
    for i in orden {
        let c = cs[i];
        if c.ancho <= 0.0 || c.alto <= 0.0 {
            continue;
        }
        let caja = |lado: Lado| {
            let izq = match lado {
                Lado::ArribaDerecha | Lado::AbajoDerecha => c.x + g,
                _ => c.x - g - c.ancho,
            };
            let arr = match lado {
                Lado::ArribaDerecha | Lado::ArribaIzquierda => c.y - g * 0.4 - c.alto,
                _ => c.y + g * 0.4,
            };
            [izq, arr, izq + c.ancho, arr + c.alto]
        };
        let libres: Vec<(Lado, [f32; 4])> = Lado::TODOS
            .iter()
            .map(|&l| (l, caja(l)))
            .filter(|(_, b)| ocupado.libre(*b, i))
            .collect();
        let Some(&(lado, b)) = libres
            .iter()
            .find(|(_, b)| !rayas.cruza(b))
            .or(libres.first())
        else {
            continue;
        };
        ocupado.poner(b, Dueno::Etiqueta);
        salida[i] = Some(Puesta {
            izquierda: b[0],
            arriba: b[1],
            lado,
        });
    }
    salida
}

/// Si el tramo de `a` a `b` toca la caja `[x0, y0, x1, y1]` (Liang–Barsky).
pub fn cruza(a: (f32, f32), b: (f32, f32), caja: &[f32; 4]) -> bool {
    let (mut t0, mut t1) = (0f32, 1f32);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let p = [-dx, dx, -dy, dy];
    let q = [a.0 - caja[0], caja[2] - a.0, a.1 - caja[1], caja[3] - a.1];
    for k in 0..4 {
        if p[k] == 0.0 {
            if q[k] < 0.0 {
                return false;
            }
            continue;
        }
        let r = q[k] / p[k];
        if p[k] < 0.0 {
            if r > t1 {
                return false;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return false;
            }
            t1 = t1.min(r);
        }
    }
    true
}

fn celda(v: f32) -> i32 {
    (v / CELDA).floor() as i32
}

/// Los tramos de las lineas, por las celdas que recorren.
struct Rayas<'a> {
    tramos: &'a [[f32; 4]],
    celdas: HashMap<(i32, i32), Vec<usize>>,
}

impl<'a> Rayas<'a> {
    fn nuevas(tramos: &'a [[f32; 4]]) -> Rayas<'a> {
        let mut celdas: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (i, t) in tramos.iter().enumerate() {
            let largo = (t[2] - t[0]).hypot(t[3] - t[1]);
            let pasos = ((largo / (CELDA / 2.0)) as i32).clamp(1, 4000);
            let mut vistas = HashSet::new();
            for k in 0..=pasos {
                let f = k as f32 / pasos as f32;
                let cl = (
                    celda(t[0] + (t[2] - t[0]) * f),
                    celda(t[1] + (t[3] - t[1]) * f),
                );
                if vistas.insert(cl) {
                    celdas.entry(cl).or_default().push(i);
                }
            }
        }
        Rayas { tramos, celdas }
    }

    fn cruza(&self, b: &[f32; 4]) -> bool {
        for cx in celda(b[0]) - 1..=celda(b[2]) + 1 {
            for cy in celda(b[1]) - 1..=celda(b[3]) + 1 {
                let Some(l) = self.celdas.get(&(cx, cy)) else {
                    continue;
                };
                if l.iter().any(|&i| {
                    let t = self.tramos[i];
                    cruza((t[0], t[1]), (t[2], t[3]), b)
                }) {
                    return true;
                }
            }
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dueno {
    Punto(usize),
    Etiqueta,
    Obstaculo,
}

/// Lo ocupado, por celdas: cada caja con su dueño.
#[derive(Default)]
struct Rejilla {
    cajas: Vec<([f32; 4], Dueno)>,
    celdas: HashMap<(i32, i32), Vec<usize>>,
}

impl Rejilla {
    fn poner(&mut self, b: [f32; 4], dueno: Dueno) {
        let k = self.cajas.len();
        self.cajas.push((b, dueno));
        // Un obstaculo enorme (toda la pantalla) no llena miles de celdas.
        let (cx0, cx1) = (celda(b[0]), celda(b[2]).min(celda(b[0]) + 512));
        let (cy0, cy1) = (celda(b[1]), celda(b[3]).min(celda(b[1]) + 512));
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                self.celdas.entry((cx, cy)).or_default().push(k);
            }
        }
    }

    /// Si la caja no pisa nada (el simbolo de `yo` no cuenta).
    fn libre(&self, b: [f32; 4], yo: usize) -> bool {
        for cx in celda(b[0])..=celda(b[2]) {
            for cy in celda(b[1])..=celda(b[3]) {
                let Some(l) = self.celdas.get(&(cx, cy)) else {
                    continue;
                };
                for &k in l {
                    let (o, d) = self.cajas[k];
                    if d == Dueno::Punto(yo) {
                        continue;
                    }
                    if b[0] < o[2] && b[2] > o[0] && b[1] < o[3] && b[3] > o[1] {
                        return false;
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod pruebas {
    //! `PlanoDeLosPuntosTest.kt` y `VisorDePuntosCuentasTest.kt` (las
    //! etiquetas).
    use super::*;

    fn c(x: f32, y: f32, w: f32, h: f32) -> Candidata {
        Candidata::nueva(x, y, w, h)
    }

    fn se_solapan(a: &Puesta, ca: &Candidata, b: &Puesta, cb: &Candidata) -> bool {
        a.izquierda < b.izquierda + cb.ancho
            && a.izquierda + ca.ancho > b.izquierda
            && a.arriba < b.arriba + cb.alto
            && a.arriba + ca.alto > b.arriba
    }

    #[test]
    fn separadas_todas_a_su_primer_sitio() {
        let cs = [
            c(100.0, 100.0, 40.0, 16.0),
            c(300.0, 100.0, 40.0, 16.0),
            c(100.0, 300.0, 40.0, 16.0),
        ];
        let r = colocar(&cs, 6.0, 3.0, &[], &[]);
        assert!(r.iter().all(|p| p.unwrap().lado == Lado::ArribaDerecha));
        assert_eq!(r[0].unwrap().izquierda, 109.0);
        assert!(r[0].unwrap().arriba + 16.0 <= 100.0);
    }

    #[test]
    fn juntas_una_se_va_a_otro_lado_y_ninguna_se_pisa() {
        let cs = [c(100.0, 100.0, 60.0, 16.0), c(130.0, 100.0, 60.0, 16.0)];
        let r = colocar(&cs, 6.0, 3.0, &[], &[]);
        let (a, b) = (r[0].unwrap(), r[1].unwrap());
        assert_eq!(a.lado, Lado::ArribaIzquierda);
        assert!(!se_solapan(&a, &cs[0], &b, &cs[1]));
    }

    #[test]
    fn amontonadas_se_esconden_las_que_no_caben_y_al_acercar_salen_todas() {
        let lejos: Vec<Candidata> = (0..200)
            .map(|i| {
                c(
                    100.0 + (i % 20) as f32 * 5.0,
                    100.0 + (i / 20) as f32 * 5.0,
                    40.0,
                    16.0,
                )
            })
            .collect();
        let r = colocar(&lejos, 6.0, 3.0, &[], &[]);
        let puestas: Vec<usize> = (0..r.len()).filter(|&i| r[i].is_some()).collect();
        assert!((1..200).contains(&puestas.len()), "{}", puestas.len());
        for &a in &puestas {
            for &b in &puestas {
                if a < b {
                    assert!(
                        !se_solapan(&r[a].unwrap(), &lejos[a], &r[b].unwrap(), &lejos[b]),
                        "{a} y {b}"
                    );
                }
            }
        }
        let cerca: Vec<Candidata> = (0..200)
            .map(|i| {
                c(
                    100.0 + (i % 20) as f32 * 150.0,
                    100.0 + (i / 20) as f32 * 150.0,
                    40.0,
                    16.0,
                )
            })
            .collect();
        assert!(
            colocar(&cerca, 6.0, 3.0, &[], &[])
                .iter()
                .all(Option::is_some)
        );
    }

    #[test]
    fn la_de_mas_prioridad_gana_el_sitio() {
        let mut otra = c(100.0, 100.0, 60.0, 16.0);
        otra.prioridad = 3;
        let r = colocar(&[c(100.0, 100.0, 60.0, 16.0), otra], 6.0, 3.0, &[], &[]);
        assert_eq!(r[1].unwrap().lado, Lado::ArribaDerecha);
        let cinco = [c(100.0, 100.0, 60.0, 16.0); 5];
        assert_eq!(
            colocar(&cinco, 6.0, 3.0, &[], &[])
                .iter()
                .filter(|p| p.is_some())
                .count(),
            4
        );
        assert!(colocar(&[c(0.0, 0.0, 0.0, 0.0)], 6.0, 3.0, &[], &[])[0].is_none());
    }

    #[test]
    fn una_etiqueta_no_tapa_el_simbolo_de_otro_punto() {
        let r = colocar(
            &[c(100.0, 100.0, 60.0, 16.0), c(130.0, 92.0, 10.0, 10.0)],
            6.0,
            3.0,
            &[],
            &[],
        );
        assert_ne!(r[0].unwrap().lado, Lado::ArribaDerecha);
    }

    #[test]
    fn evitan_los_obstaculos_y_prefieren_no_cruzar_lineas() {
        let p = c(100.0, 100.0, 40.0, 12.0);
        assert_eq!(
            colocar(&[p], 5.0, 2.0, &[], &[])[0].unwrap().lado,
            Lado::ArribaDerecha
        );
        let norte = [100.0, 60.0, 160.0, 100.0];
        let con_norte = colocar(&[p], 5.0, 2.0, &[norte], &[])[0].unwrap();
        assert!(
            (con_norte.lado != Lado::ArribaDerecha && con_norte.lado != Lado::ArribaIzquierda)
                || con_norte.izquierda + 40.0 <= 100.0
        );
        let raya = [0.0, 95.0, 300.0, 95.0];
        let con_raya = colocar(&[p], 5.0, 2.0, &[], &[raya])[0].unwrap();
        assert!(matches!(
            con_raya.lado,
            Lado::AbajoDerecha | Lado::AbajoIzquierda
        ));
        let dos = [raya, [0.0, 108.0, 300.0, 108.0]];
        assert!(colocar(&[p], 5.0, 2.0, &[], &dos)[0].is_some());
        assert!(colocar(&[p], 5.0, 2.0, &[[0.0, 0.0, 300.0, 300.0]], &[])[0].is_none());
        assert!(cruza((0.0, 0.0), (10.0, 10.0), &[4.0, 4.0, 6.0, 6.0]));
        assert!(!cruza((0.0, 0.0), (10.0, 0.0), &[4.0, 4.0, 6.0, 6.0]));
    }
}
