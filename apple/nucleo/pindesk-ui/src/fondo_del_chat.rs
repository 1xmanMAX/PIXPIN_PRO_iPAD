//! **El fondo de cada chat**, como los de Telegram: un degradado suave de
//! hasta cuatro colores con un dibujo repetido encima (lapices, reglas,
//! libros, edificios…) en tinta muy tenue. Aqui va solo la aritmetica, sin
//! nada de pantalla, para probarla sin GPU:
//!
//! - El degradado de cuatro puntos ([`color_en`]): cada color tira desde su
//!   sitio y pesa menos cuanto mas lejos, asi que no hay bandas ni rayas,
//!   solo manchas que se funden. Con uno, liso; con dos, en diagonal.
//! - Los dibujos ([`Patron`]): **todos nuestros**, hechos a mano con rayas,
//!   arcos y poligonos en una caja de -1 a 1 ([`Glifo`]). Nada copiado de los
//!   de Telegram.
//! - Donde va cada dibujo en la tesela ([`colocar`]): una rejilla movida con
//!   suerte fija (siempre igual para el mismo dibujo), girados y de tamanos
//!   algo distintos, y la tesela se repite sin costuras.
//! - Pintarlo todo de una vez en pixeles ([`componer`]): quien lo pinta lo
//!   sube como un mapa y lo copia en cada fotograma. Nada se tesela de nuevo
//!   al desplazar: se rehace solo si cambia el tamano, el tema o el fondo.
//!
//! **De dia y de noche no se mezcla igual**: de dia el dibujo oscurece el
//! degradado (tinta sobre papel); de noche el papel es casi negro con un
//! poco del color, y el dibujo deja ver el color (luz que asoma), que es lo
//! que hace que un fondo de colores no deslumbre en el tema oscuro.

use std::f32::consts::PI;

/// Lo que mide la tesela del dibujo, en pixeles logicos (al 100 %).
pub const TESELA: f32 = 320.0;
/// El grosor de las rayas de los dibujos, en pixeles logicos.
pub const GROSOR: f32 = 1.6;
/// La intensidad de fabrica del dibujo (0-1).
pub const INTENSIDAD: f32 = 0.5;
/// Cuantos colores caben en un degradado.
pub const MAX_COLORES: usize = 4;

/// Un fondo ya leido: lo que hace falta para pintarlo.
#[derive(Debug, Clone, PartialEq)]
pub struct Fondo {
    /// De uno a cuatro, `0xRRGGBB`.
    pub colores: Vec<u32>,
    pub patron: Patron,
    /// Lo que se nota el dibujo, de 0 a 1.
    pub intensidad: f32,
}

impl Fondo {
    /// Un fondo con sus colores (los que sobren de cuatro se quitan; sin
    /// ninguno, gris) y la intensidad sujeta a 0-1.
    pub fn nuevo(colores: &[u32], patron: Patron, intensidad: f32) -> Fondo {
        let mut colores: Vec<u32> = colores
            .iter()
            .take(MAX_COLORES)
            .map(|c| c & 0x00ff_ffff)
            .collect();
        if colores.is_empty() {
            colores.push(0xaab4bb);
        }
        Fondo {
            colores,
            patron,
            intensidad: if intensidad.is_finite() {
                intensidad.clamp(0.0, 1.0)
            } else {
                INTENSIDAD
            },
        }
    }

    /// Una huella del fondo para saber si hay que rehacer lo pintado.
    pub fn huella(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mezclar = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        for c in &self.colores {
            mezclar(*c as u64);
        }
        mezclar(self.colores.len() as u64);
        mezclar(self.patron as u64 + 1000);
        mezclar((self.intensidad * 1000.0).round() as u64);
        h
    }
}

// --- Las muestras ------------------------------------------------------------

/// Un fondo de la tira de muestras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Muestra {
    /// Para reconocerla al volver a abrir la hoja; si coincide con un papel
    /// del movil (`FondosDelChat`: mar, arena…) es el mismo nombre.
    pub id: &'static str,
    pub colores: [u32; 4],
    pub patron: Patron,
}

/// Las muestras. Las seis primeras son los papeles de siempre (los del
/// movil) con un color mas a cada lado; las demas, de colores vivos.
pub const MUESTRAS: [Muestra; 12] = [
    Muestra {
        id: "mar",
        colores: [0x86bfb2, 0x8ab8d2, 0xa6cfc4, 0x7aa9c9],
        patron: Patron::Estudio,
    },
    Muestra {
        id: "arena",
        colores: [0xcdb893, 0xc9a98b, 0xdcc9a3, 0xbf9e86],
        patron: Patron::Cuaderno,
    },
    Muestra {
        id: "brezo",
        colores: [0xb3a7ce, 0xa9a2c9, 0xc6b6d8, 0x9c97c2],
        patron: Patron::Cielo,
    },
    Muestra {
        id: "bosque",
        colores: [0x93be93, 0x8fb9a4, 0xa9cc9a, 0x7fae9b],
        patron: Patron::Ciencia,
    },
    Muestra {
        id: "ocaso",
        colores: [0xd3a79b, 0xc79fa8, 0xe0b597, 0xb994a6],
        patron: Patron::Arquitectura,
    },
    Muestra {
        id: "pizarra",
        colores: [0xaab4bb, 0xa3adb6, 0xbcc4c8, 0x97a2ad],
        patron: Patron::Geometria,
    },
    Muestra {
        id: "menta",
        colores: [0xb9e8c9, 0x8fd3c1, 0xd6f0b2, 0x7cc6d6],
        patron: Patron::Cuaderno,
    },
    Muestra {
        id: "melocoton",
        colores: [0xf7c59f, 0xf4a6a6, 0xfbe1a6, 0xe9a3c4],
        patron: Patron::Estudio,
    },
    Muestra {
        id: "lavanda",
        colores: [0xc8b6f2, 0x9fb4f5, 0xe5c1f0, 0x8ec5f0],
        patron: Patron::Cielo,
    },
    Muestra {
        id: "cielo",
        colores: [0x9fd8f7, 0x7fb6f2, 0xc3ecf2, 0x8f9ff0],
        patron: Patron::Arquitectura,
    },
    Muestra {
        id: "limon",
        colores: [0xeef0a0, 0xc4e59a, 0xf7dc8f, 0xa6dcb4],
        patron: Patron::Geometria,
    },
    Muestra {
        id: "coral",
        colores: [0xf6a28c, 0xf28fa8, 0xf9c08a, 0xd796c9],
        patron: Patron::Ciencia,
    },
];

impl Muestra {
    pub fn fondo(&self) -> Fondo {
        Fondo::nuevo(&self.colores, self.patron, INTENSIDAD)
    }

    /// La muestra con este `id`.
    pub fn por_id(id: &str) -> Option<&'static Muestra> {
        MUESTRAS.iter().find(|m| m.id == id)
    }

    /// La muestra cuyos colores son estos, si alguna lo es.
    pub fn de_colores(colores: &[u32]) -> Option<&'static Muestra> {
        MUESTRAS.iter().find(|m| m.colores[..] == *colores)
    }
}

// --- El degradado ------------------------------------------------------------

/// Donde tira cada color, de 0 a 1 en ancho y alto. Puestos a mano para que
/// ninguno caiga en el centro (alli se veria un circulo) y las cuatro
/// manchas cubran las cuatro esquinas sin ser las esquinas.
const SITIOS: [(f32, f32); 4] = [(0.18, 0.12), (0.86, 0.30), (0.72, 0.92), (0.10, 0.72)];

fn canales(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 0xff) as f32,
        ((c >> 8) & 0xff) as f32,
        (c & 0xff) as f32,
    ]
}

/// **El color del degradado en `(u, v)`** (0-1 en ancho y alto), en
/// canales de 0 a 255.
pub fn color_en(colores: &[u32], u: f32, v: f32) -> [f32; 3] {
    match colores.len() {
        0 => [170.0, 180.0, 187.0],
        1 => canales(colores[0]),
        2 => {
            // En diagonal, de arriba a la izquierda abajo a la derecha, con
            // los extremos suavizados.
            let t = ((u + v) * 0.5).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            let (a, b) = (canales(colores[0]), canales(colores[1]));
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        }
        n => {
            let n = n.min(MAX_COLORES);
            let mut suma = [0.0f32; 3];
            let mut pesos = 0.0f32;
            for (c, (x, y)) in colores.iter().zip(SITIOS).take(n) {
                let d2 = (u - x) * (u - x) + (v - y) * (v - y);
                // Una campana alrededor de su sitio: los pesos cambian sin
                // aristas, y entre dos manchas no queda una frontera.
                let w = (-6.0 * d2).exp();
                let k = canales(*c);
                for (s, k) in suma.iter_mut().zip(k) {
                    *s += k * w;
                }
                pesos += w;
            }
            [suma[0] / pesos, suma[1] / pesos, suma[2] / pesos]
        }
    }
}

/// El papel de noche: casi negro, con algo del color.
const NOCHE: [f32; 3] = [14.0, 19.0, 26.0];
/// Cuanto color le queda al papel de noche.
const COLOR_DE_NOCHE: f32 = 0.22;

/// El papel en un punto, ya en su tema.
fn papel(c: [f32; 3], oscuro: bool) -> [f32; 3] {
    if oscuro {
        [
            NOCHE[0] + (c[0] - NOCHE[0]) * COLOR_DE_NOCHE,
            NOCHE[1] + (c[1] - NOCHE[1]) * COLOR_DE_NOCHE,
            NOCHE[2] + (c[2] - NOCHE[2]) * COLOR_DE_NOCHE,
        ]
    } else {
        c
    }
}

/// **El color medio del fondo** en su tema, `0xRRGGBB`: para los velos que
/// funden lo que pasa por detras y para elegir la tinta de lo que va encima.
pub fn color_medio(f: &Fondo, oscuro: bool) -> u32 {
    let mut s = [0.0f32; 3];
    let n = 8;
    for j in 0..n {
        for i in 0..n {
            let c = color_en(
                &f.colores,
                (i as f32 + 0.5) / n as f32,
                (j as f32 + 0.5) / n as f32,
            );
            for (s, c) in s.iter_mut().zip(c) {
                *s += c;
            }
        }
    }
    let c = papel(s.map(|x| x / (n * n) as f32), oscuro);
    let b = |x: f32| x.round().clamp(0.0, 255.0) as u32;
    (b(c[0]) << 16) | (b(c[1]) << 8) | b(c[2])
}

/// El color del papel en `(u, v)` ya en su tema, `0xRRGGBB` (sin dibujo).
pub fn papel_en(f: &Fondo, u: f32, v: f32, oscuro: bool) -> u32 {
    let c = papel(color_en(&f.colores, u, v), oscuro);
    let b = |x: f32| x.round().clamp(0.0, 255.0) as u32;
    (b(c[0]) << 16) | (b(c[1]) << 8) | b(c[2])
}

// --- Los dibujos -------------------------------------------------------------

/// Un trazo de un dibujo, en una caja de -1 a 1 (y hacia abajo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trazo {
    /// Una raya quebrada abierta.
    Linea(&'static [(f32, f32)]),
    /// Una raya quebrada que se cierra.
    Cerrada(&'static [(f32, f32)]),
    /// Un trozo de circulo: centro, radio y de que angulo a cual (grados,
    /// 0 a la derecha y creciendo hacia abajo).
    Arco(f32, f32, f32, f32, f32),
    /// Una elipse: centro, radios y giro en grados.
    Elipse(f32, f32, f32, f32, f32),
    /// Una estrella: centro, puntas, radio de fuera y de dentro.
    Estrella(f32, f32, u8, f32, f32),
    /// Un poligono regular: centro, lados y radio (con una punta arriba).
    Poligono(f32, f32, u8, f32),
}

/// Un dibujo: sus trazos.
pub type Glifo = &'static [Trazo];

const LAPIZ: Glifo = &[
    Trazo::Cerrada(&[
        (-0.2, -0.95),
        (0.2, -0.95),
        (0.2, 0.45),
        (0.0, 0.95),
        (-0.2, 0.45),
    ]),
    Trazo::Linea(&[(-0.2, 0.45), (0.2, 0.45)]),
    Trazo::Linea(&[(-0.2, -0.68), (0.2, -0.68)]),
    Trazo::Linea(&[(-0.08, 0.74), (0.08, 0.74)]),
];

const REGLA: Glifo = &[
    Trazo::Cerrada(&[(-0.95, -0.28), (0.95, -0.28), (0.95, 0.28), (-0.95, 0.28)]),
    Trazo::Linea(&[(-0.7, -0.28), (-0.7, 0.0)]),
    Trazo::Linea(&[(-0.45, -0.28), (-0.45, -0.1)]),
    Trazo::Linea(&[(-0.2, -0.28), (-0.2, 0.0)]),
    Trazo::Linea(&[(0.05, -0.28), (0.05, -0.1)]),
    Trazo::Linea(&[(0.3, -0.28), (0.3, 0.0)]),
    Trazo::Linea(&[(0.55, -0.28), (0.55, -0.1)]),
    Trazo::Linea(&[(0.8, -0.28), (0.8, 0.0)]),
];

const LIBRO: Glifo = &[
    Trazo::Cerrada(&[
        (0.0, -0.5),
        (-0.92, -0.7),
        (-0.92, 0.55),
        (0.0, 0.72),
        (0.92, 0.55),
        (0.92, -0.7),
    ]),
    Trazo::Linea(&[(0.0, -0.5), (0.0, 0.72)]),
    Trazo::Linea(&[(-0.72, -0.36), (-0.2, -0.26)]),
    Trazo::Linea(&[(-0.72, -0.08), (-0.2, 0.02)]),
    Trazo::Linea(&[(-0.72, 0.2), (-0.2, 0.3)]),
    Trazo::Linea(&[(0.2, -0.26), (0.72, -0.36)]),
    Trazo::Linea(&[(0.2, 0.02), (0.72, -0.08)]),
];

const BIRRETE: Glifo = &[
    Trazo::Cerrada(&[(0.0, -0.62), (0.95, -0.2), (0.0, 0.22), (-0.95, -0.2)]),
    Trazo::Linea(&[
        (-0.55, 0.0),
        (-0.55, 0.45),
        (0.0, 0.7),
        (0.55, 0.45),
        (0.55, 0.0),
    ]),
    Trazo::Linea(&[(0.8, -0.13), (0.8, 0.5)]),
    circulo(0.8, 0.58, 0.08),
];

const NOTA: Glifo = &[
    Trazo::Cerrada(&[
        (-0.75, -0.8),
        (0.75, -0.8),
        (0.75, 0.4),
        (0.35, 0.8),
        (-0.75, 0.8),
    ]),
    Trazo::Linea(&[(0.35, 0.8), (0.35, 0.4), (0.75, 0.4)]),
    Trazo::Linea(&[(-0.5, -0.45), (0.5, -0.45)]),
    Trazo::Linea(&[(-0.5, -0.15), (0.5, -0.15)]),
    Trazo::Linea(&[(-0.5, 0.15), (0.15, 0.15)]),
];

const ESTRELLA: Glifo = &[Trazo::Estrella(0.0, 0.05, 5, 0.95, 0.42)];

const CHISPA: Glifo = &[
    Trazo::Estrella(-0.15, 0.1, 4, 0.8, 0.22),
    Trazo::Estrella(0.62, -0.6, 4, 0.3, 0.09),
];

const EDIFICIO: Glifo = &[
    Trazo::Cerrada(&[(-0.6, -0.95), (0.6, -0.95), (0.6, 0.95), (-0.6, 0.95)]),
    Trazo::Cerrada(&[(-0.4, -0.75), (-0.15, -0.75), (-0.15, -0.5), (-0.4, -0.5)]),
    Trazo::Cerrada(&[(0.15, -0.75), (0.4, -0.75), (0.4, -0.5), (0.15, -0.5)]),
    Trazo::Cerrada(&[(-0.4, -0.3), (-0.15, -0.3), (-0.15, -0.05), (-0.4, -0.05)]),
    Trazo::Cerrada(&[(0.15, -0.3), (0.4, -0.3), (0.4, -0.05), (0.15, -0.05)]),
    Trazo::Linea(&[(-0.18, 0.95), (-0.18, 0.45), (0.18, 0.45), (0.18, 0.95)]),
];

const COMPAS: Glifo = &[
    circulo(0.0, -0.78, 0.14),
    Trazo::Linea(&[(-0.08, -0.65), (-0.55, 0.95)]),
    Trazo::Linea(&[(0.08, -0.65), (0.5, 0.75), (0.52, 0.95)]),
    Trazo::Arco(0.0, -0.7, 1.05, 60.0, 120.0),
];

const ESCUADRA: Glifo = &[
    Trazo::Cerrada(&[(-0.85, -0.9), (-0.85, 0.85), (0.9, 0.85)]),
    Trazo::Cerrada(&[(-0.55, -0.2), (-0.55, 0.55), (0.2, 0.55)]),
];

const ARCO: Glifo = &[
    Trazo::Linea(&[(-0.85, 0.95), (-0.85, -0.1)]),
    Trazo::Linea(&[(0.85, 0.95), (0.85, -0.1)]),
    Trazo::Arco(0.0, -0.1, 0.85, 180.0, 360.0),
    Trazo::Linea(&[(-0.45, 0.95), (-0.45, -0.1)]),
    Trazo::Linea(&[(0.45, 0.95), (0.45, -0.1)]),
    Trazo::Arco(0.0, -0.1, 0.45, 180.0, 360.0),
    Trazo::Linea(&[(-1.0, 0.95), (1.0, 0.95)]),
];

const CASA: Glifo = &[
    Trazo::Cerrada(&[
        (-0.7, -0.1),
        (0.0, -0.8),
        (0.7, -0.1),
        (0.7, 0.9),
        (-0.7, 0.9),
    ]),
    Trazo::Linea(&[(-0.2, 0.9), (-0.2, 0.35), (0.2, 0.35), (0.2, 0.9)]),
    Trazo::Linea(&[(0.4, -0.4), (0.4, -0.75), (0.55, -0.75), (0.55, -0.25)]),
];

const CUBO: Glifo = &[
    Trazo::Poligono(0.0, 0.0, 6, 0.95),
    Trazo::Linea(&[(0.0, 0.0), (0.0, 0.95)]),
    Trazo::Linea(&[(0.0, 0.0), (-0.82, -0.475)]),
    Trazo::Linea(&[(0.0, 0.0), (0.82, -0.475)]),
];

const PIRAMIDE: Glifo = &[
    Trazo::Cerrada(&[(0.0, -0.9), (0.9, 0.6), (0.15, 0.9), (-0.9, 0.55)]),
    Trazo::Linea(&[(0.0, -0.9), (0.15, 0.9)]),
];

const ESFERA: Glifo = &[
    circulo(0.0, 0.0, 0.85),
    Trazo::Elipse(0.0, 0.0, 0.85, 0.28, 0.0),
    Trazo::Elipse(0.0, 0.0, 0.3, 0.85, 0.0),
];

const HEXAGONO: Glifo = &[
    Trazo::Poligono(0.0, 0.0, 6, 0.9),
    Trazo::Poligono(0.0, 0.0, 6, 0.5),
];

const ATOMO: Glifo = &[
    Trazo::Elipse(0.0, 0.0, 0.95, 0.32, 0.0),
    Trazo::Elipse(0.0, 0.0, 0.95, 0.32, 60.0),
    Trazo::Elipse(0.0, 0.0, 0.95, 0.32, 120.0),
    circulo(0.0, 0.0, 0.1),
];

const MATRAZ: Glifo = &[
    Trazo::Linea(&[
        (-0.2, -0.9),
        (-0.2, -0.3),
        (-0.75, 0.75),
        (-0.65, 0.9),
        (0.65, 0.9),
        (0.75, 0.75),
        (0.2, -0.3),
        (0.2, -0.9),
    ]),
    Trazo::Linea(&[(-0.32, -0.9), (0.32, -0.9)]),
    Trazo::Linea(&[(-0.48, 0.3), (0.48, 0.3)]),
    circulo(0.1, 0.58, 0.08),
];

const BOMBILLA: Glifo = &[
    Trazo::Arco(0.0, -0.28, 0.62, 140.0, 400.0),
    Trazo::Linea(&[(-0.47, 0.12), (-0.28, 0.45), (0.28, 0.45), (0.47, 0.12)]),
    Trazo::Linea(&[(-0.26, 0.62), (0.26, 0.62)]),
    Trazo::Linea(&[(-0.18, 0.8), (0.18, 0.8)]),
    Trazo::Linea(&[(-0.15, 0.2), (0.0, -0.1), (0.15, 0.2)]),
];

const LUPA: Glifo = &[
    circulo(-0.2, -0.2, 0.6),
    Trazo::Linea(&[(0.23, 0.23), (0.85, 0.85)]),
    Trazo::Arco(-0.2, -0.2, 0.4, 200.0, 260.0),
];

const LUNA: Glifo = &[
    Trazo::Arco(0.0, 0.0, 0.85, 60.0, 300.0),
    Trazo::Arco(0.42, -0.1, 0.72, 105.0, 255.0),
];

const NUBE: Glifo = &[
    Trazo::Arco(-0.45, 0.15, 0.38, 90.0, 260.0),
    Trazo::Arco(0.05, -0.12, 0.5, 190.0, 335.0),
    Trazo::Arco(0.55, 0.2, 0.33, 275.0, 450.0),
    Trazo::Linea(&[(-0.45, 0.53), (0.55, 0.53)]),
];

const CLIP: Glifo = &[
    Trazo::Linea(&[(0.5, -0.5), (0.5, 0.45)]),
    Trazo::Arco(0.05, 0.45, 0.45, 0.0, 180.0),
    Trazo::Linea(&[(-0.4, 0.45), (-0.4, -0.6)]),
    Trazo::Arco(-0.05, -0.6, 0.35, 180.0, 360.0),
    Trazo::Linea(&[(0.3, -0.6), (0.3, 0.35)]),
    Trazo::Arco(0.05, 0.35, 0.25, 0.0, 180.0),
    Trazo::Linea(&[(-0.2, 0.35), (-0.2, -0.3)]),
];

const CHINCHETA: Glifo = &[
    circulo(0.0, -0.45, 0.45),
    circulo(0.0, -0.45, 0.18),
    Trazo::Linea(&[(0.0, 0.0), (0.0, 0.95)]),
];

const PLANETA: Glifo = &[
    circulo(0.0, 0.0, 0.5),
    Trazo::Elipse(0.0, 0.0, 0.95, 0.25, -18.0),
];

/// Un circulo entero (atajo de [`Trazo::Arco`] de 0 a 360).
const fn circulo(cx: f32, cy: f32, r: f32) -> Trazo {
    Trazo::Arco(cx, cy, r, 0.0, 360.0)
}

/// Los dibujos que se pueden poner. El orden es el de la rejilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Patron {
    Ninguno = 0,
    Estudio,
    Arquitectura,
    Cuaderno,
    Geometria,
    Ciencia,
    Cielo,
}

impl Patron {
    pub const TODOS: [Patron; 7] = [
        Patron::Ninguno,
        Patron::Estudio,
        Patron::Arquitectura,
        Patron::Cuaderno,
        Patron::Geometria,
        Patron::Ciencia,
        Patron::Cielo,
    ];

    /// Como se guarda.
    pub fn id(self) -> &'static str {
        match self {
            Patron::Ninguno => "ninguno",
            Patron::Estudio => "estudio",
            Patron::Arquitectura => "arquitectura",
            Patron::Cuaderno => "cuaderno",
            Patron::Geometria => "geometria",
            Patron::Ciencia => "ciencia",
            Patron::Cielo => "cielo",
        }
    }

    /// El de un `id` guardado. Uno que no se conoce (de una version mas
    /// nueva) es «ninguno»: se ve el degradado, que es lo que si se sabe.
    pub fn de_id(id: &str) -> Patron {
        Patron::TODOS
            .into_iter()
            .find(|p| p.id() == id)
            .unwrap_or(Patron::Ninguno)
    }

    /// La clave de su nombre en los catalogos.
    pub fn clave(self) -> &'static str {
        match self {
            Patron::Ninguno => "fondo-chat-dibujo-ninguno",
            Patron::Estudio => "fondo-chat-dibujo-estudio",
            Patron::Arquitectura => "fondo-chat-dibujo-arquitectura",
            Patron::Cuaderno => "fondo-chat-dibujo-cuaderno",
            Patron::Geometria => "fondo-chat-dibujo-geometria",
            Patron::Ciencia => "fondo-chat-dibujo-ciencia",
            Patron::Cielo => "fondo-chat-dibujo-cielo",
        }
    }

    /// Sus dibujos, por orden.
    pub fn glifos(self) -> &'static [Glifo] {
        match self {
            Patron::Ninguno => &[],
            Patron::Estudio => &[LAPIZ, REGLA, LIBRO, BIRRETE, NOTA, ESTRELLA],
            Patron::Arquitectura => &[EDIFICIO, COMPAS, ESCUADRA, ARCO, CASA, REGLA],
            Patron::Cuaderno => &[NOTA, CLIP, CHINCHETA, LAPIZ, CHISPA, LIBRO],
            Patron::Geometria => &[CUBO, PIRAMIDE, ESFERA, HEXAGONO, ESCUADRA, COMPAS],
            Patron::Ciencia => &[ATOMO, MATRAZ, BOMBILLA, LUPA, HEXAGONO, CHISPA],
            Patron::Cielo => &[ESTRELLA, LUNA, NUBE, CHISPA, PLANETA, ESTRELLA],
        }
    }
}

/// Las rayas de un trazo, como quebradas de puntos en la caja de -1 a 1.
pub fn quebradas(t: &Trazo) -> Vec<Vec<(f32, f32)>> {
    let arco = |cx: f32, cy: f32, rx: f32, ry: f32, giro: f32, a0: f32, a1: f32| {
        let pasos = (((a1 - a0).abs() / 360.0) * 40.0).ceil().max(4.0) as usize;
        let (s, c) = (giro.to_radians().sin(), giro.to_radians().cos());
        (0..=pasos)
            .map(|i| {
                let a = (a0 + (a1 - a0) * i as f32 / pasos as f32).to_radians();
                let (x, y) = (rx * a.cos(), ry * a.sin());
                (cx + x * c - y * s, cy + x * s + y * c)
            })
            .collect::<Vec<_>>()
    };
    match *t {
        Trazo::Linea(p) => vec![p.to_vec()],
        Trazo::Cerrada(p) => {
            let mut v = p.to_vec();
            if let Some(&a) = p.first() {
                v.push(a);
            }
            vec![v]
        }
        Trazo::Arco(cx, cy, r, a0, a1) => vec![arco(cx, cy, r, r, 0.0, a0, a1)],
        Trazo::Elipse(cx, cy, rx, ry, g) => vec![arco(cx, cy, rx, ry, g, 0.0, 360.0)],
        Trazo::Estrella(cx, cy, n, fuera, dentro) => {
            let n = n.max(2) as usize;
            let mut v: Vec<(f32, f32)> = (0..2 * n)
                .map(|i| {
                    let r = if i % 2 == 0 { fuera } else { dentro };
                    let a = -PI / 2.0 + PI * i as f32 / n as f32;
                    (cx + r * a.cos(), cy + r * a.sin())
                })
                .collect();
            v.push(v[0]);
            vec![v]
        }
        Trazo::Poligono(cx, cy, n, r) => {
            let n = n.max(3) as usize;
            let mut v: Vec<(f32, f32)> = (0..n)
                .map(|i| {
                    let a = -PI / 2.0 + 2.0 * PI * i as f32 / n as f32;
                    (cx + r * a.cos(), cy + r * a.sin())
                })
                .collect();
            v.push(v[0]);
            vec![v]
        }
    }
}

// --- Donde va cada dibujo ----------------------------------------------------

/// Un dibujo puesto en la tesela, en pixeles logicos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colocado {
    pub glifo: usize,
    pub x: f32,
    pub y: f32,
    /// Medio lado: el dibujo va de `-radio` a `radio`.
    pub radio: f32,
    /// En radianes.
    pub giro: f32,
}

/// Cuantas celdas por lado tiene la rejilla de la tesela.
const CELDAS: usize = 6;

/// Una suerte fija: siempre la misma para la misma semilla.
fn suerte(semilla: u32) -> f32 {
    let mut x = semilla.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// **Donde va cada dibujo** en una tesela de [`TESELA`] de lado: una
/// rejilla de 6 × 6 con cada uno movido dentro de su celda, girado hasta
/// unos 30° y de tamanos algo distintos. Las filas van corridas media celda
/// unas de otras (como los ladrillos) para que no se lean columnas.
pub fn colocar(patron: Patron) -> Vec<Colocado> {
    let n = patron.glifos().len();
    if n == 0 {
        return Vec::new();
    }
    let celda = TESELA / CELDAS as f32;
    let mut v = Vec::with_capacity(CELDAS * CELDAS);
    for fila in 0..CELDAS {
        for col in 0..CELDAS {
            let i = fila * CELDAS + col;
            let s = patron as u32 * 1000 + i as u32 * 7;
            let corrido = if fila % 2 == 1 { 0.5 } else { 0.0 };
            let radio = celda * (0.24 + 0.06 * suerte(s + 1));
            // Lo que se puede mover sin salirse de su celda.
            let holgura = (celda / 2.0 - radio * std::f32::consts::SQRT_2).max(0.0);
            let x = (col as f32 + 0.5 + corrido) * celda + (suerte(s + 2) * 2.0 - 1.0) * holgura;
            let y = (fila as f32 + 0.5) * celda + (suerte(s + 3) * 2.0 - 1.0) * holgura;
            v.push(Colocado {
                // Ni dos iguales seguidos en la fila ni en la columna.
                glifo: (col + fila * 2 + (fila / 2)) % n,
                x: x.rem_euclid(TESELA),
                y,
                radio,
                giro: (suerte(s + 4) * 2.0 - 1.0) * 0.52,
            });
        }
    }
    v
}

// --- Pintar en pixeles -------------------------------------------------------

/// Pone en `mascara` (de `lado` × `lado`, repetida) una raya de `a` a `b`
/// de medio grosor `mg`, con su borde suavizado. Donde ya habia tinta se
/// queda la mayor: dos rayas que se cruzan no oscurecen el cruce.
fn raya(mascara: &mut [u8], lado: usize, a: (f32, f32), b: (f32, f32), mg: f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo2 = (dx * dx + dy * dy).max(1e-6);
    let x0 = (a.0.min(b.0) - mg - 1.0).floor() as i32;
    let x1 = (a.0.max(b.0) + mg + 1.0).ceil() as i32;
    let y0 = (a.1.min(b.1) - mg - 1.0).floor() as i32;
    let y1 = (a.1.max(b.1) + mg + 1.0).ceil() as i32;
    for py in y0..=y1 {
        let fy = py as f32 + 0.5;
        let fila = (py.rem_euclid(lado as i32)) as usize * lado;
        for px in x0..=x1 {
            let fx = px as f32 + 0.5;
            let t = (((fx - a.0) * dx + (fy - a.1) * dy) / largo2).clamp(0.0, 1.0);
            let (qx, qy) = (a.0 + dx * t - fx, a.1 + dy * t - fy);
            let d = (qx * qx + qy * qy).sqrt();
            let cubre = (mg + 0.5 - d).clamp(0.0, 1.0);
            if cubre <= 0.0 {
                continue;
            }
            let i = fila + (px.rem_euclid(lado as i32)) as usize;
            let v = (cubre * 255.0).round() as u8;
            if v > mascara[i] {
                mascara[i] = v;
            }
        }
    }
}

/// **La tesela del dibujo**, como mascara de tinta (0-255) de `lado` ×
/// `lado` pixeles, que se repite sin costuras. `escala` es la de la
/// pantalla (1,0 al 100 %): el lado logico es [`TESELA`].
pub fn tesela(patron: Patron, escala: f32) -> (usize, Vec<u8>) {
    let escala = if escala.is_finite() {
        escala.clamp(0.5, 4.0)
    } else {
        1.0
    };
    let lado = (TESELA * escala).round().max(1.0) as usize;
    let mut m = vec![0u8; lado * lado];
    let k = lado as f32 / TESELA;
    let mg = (GROSOR * escala / 2.0).max(0.5);
    let glifos = patron.glifos();
    for c in colocar(patron) {
        let (s, co) = c.giro.sin_cos();
        let poner = |(x, y): (f32, f32)| {
            let (x, y) = (x * c.radio, y * c.radio);
            ((c.x + x * co - y * s) * k, (c.y + x * s + y * co) * k)
        };
        for t in glifos[c.glifo] {
            for q in quebradas(t) {
                for par in q.windows(2) {
                    raya(&mut m, lado, poner(par[0]), poner(par[1]), mg);
                }
            }
        }
    }
    (lado, m)
}

/// Lo oscura que llega a ser la tinta de dia con la intensidad entera.
const TINTA_DE_DIA: f32 = 0.42;
/// Lo que asoma el color de noche con la intensidad entera.
const LUZ_DE_NOCHE: f32 = 0.85;

/// **El fondo entero en pixeles** RGBA (opacos), de `ancho` × `alto`. El
/// degradado ocupa todo el rectangulo; el dibujo se repite desde la esquina
/// de arriba a la izquierda. Se reparte por filas entre los nucleos que
/// haya (hasta cuatro): a pantalla completa son unos milisegundos.
pub fn componer(f: &Fondo, ancho: u32, alto: u32, escala: f32, oscuro: bool) -> Vec<u8> {
    let (w, h) = (ancho.max(1) as usize, alto.max(1) as usize);
    let mut px = vec![0u8; w * h * 4];
    let con_dibujo = f.patron != Patron::Ninguno && f.intensidad > 0.0;
    let (lado, mascara) = if con_dibujo {
        tesela(f.patron, escala)
    } else {
        (1, vec![0u8])
    };
    let hilos = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 4)
        .min(h);
    let filas_por_hilo = h.div_ceil(hilos);
    let fila = |y: usize, salida: &mut [u8]| {
        let v = (y as f32 + 0.5) / h as f32;
        let m = &mascara[(y % lado) * lado..(y % lado) * lado + lado];
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let base = color_en(&f.colores, u, v);
            let fondo = papel(base, oscuro);
            let a = if con_dibujo {
                m[x % lado] as f32 / 255.0 * f.intensidad
            } else {
                0.0
            };
            let c = if a <= 0.0 {
                fondo
            } else if oscuro {
                // La luz del color asoma por la raya.
                let luz = a * LUZ_DE_NOCHE;
                [
                    fondo[0] + (base[0] - fondo[0]) * luz,
                    fondo[1] + (base[1] - fondo[1]) * luz,
                    fondo[2] + (base[2] - fondo[2]) * luz,
                ]
            } else {
                // Tinta del mismo tono, mas honda.
                let k = 1.0 - a * TINTA_DE_DIA;
                [fondo[0] * k, fondo[1] * k, fondo[2] * k]
            };
            // Un poco de ruido ordenado: sin el, un degradado suave en una
            // pantalla grande se ve a escalones.
            let ruido = (((x & 3) * 4 + (y & 3)) as f32 / 16.0 - 0.47) * 0.9;
            let i = x * 4;
            for (o, c) in salida[i..i + 3].iter_mut().zip(c) {
                *o = (c + ruido).round().clamp(0.0, 255.0) as u8;
            }
            salida[i + 3] = 255;
        }
    };
    std::thread::scope(|s| {
        for (n, trozo) in px.chunks_mut(filas_por_hilo * w * 4).enumerate() {
            let fila = &fila;
            s.spawn(move || {
                for (j, salida) in trozo.chunks_mut(w * 4).enumerate() {
                    fila(n * filas_por_hilo + j, salida);
                }
            });
        }
    });
    px
}

/// **El lado del mapa que se guarda** para una zona de `n` pixeles:
/// redondeado hacia arriba a 128, para que agrandar la ventana unos pocos
/// pixeles no obligue a rehacerlo (se copia el trozo que se ve).
pub fn lado_guardado(n: u32) -> u32 {
    n.max(1).div_ceil(128) * 128
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_degradado_es_cada_color_en_su_sitio_y_mezcla_entre_ellos() {
        let cs = [0xff0000, 0x00ff00, 0x0000ff, 0xffff00];
        for (i, (x, y)) in SITIOS.iter().enumerate() {
            let c = color_en(&cs, *x, *y);
            let k = canales(cs[i]);
            for (a, b) in c.iter().zip(k) {
                assert!((a - b).abs() < 60.0, "{i}: {c:?} lejos de {k:?}");
            }
        }
        // En medio no es ninguno: es mezcla.
        let m = color_en(&cs, 0.5, 0.5);
        assert!(m.iter().filter(|v| **v > 30.0).count() >= 2, "{m:?}");
        // Uno solo es liso, y dos van de una esquina a la otra.
        assert_eq!(color_en(&[0x102030], 0.3, 0.9), [16.0, 32.0, 48.0]);
        let dos = [0x000000, 0xffffff];
        assert_eq!(color_en(&dos, 0.0, 0.0), [0.0; 3]);
        assert_eq!(color_en(&dos, 1.0, 1.0), [255.0; 3]);
    }

    #[test]
    fn el_degradado_no_tiene_saltos() {
        let cs = MUESTRAS[7].colores;
        let n = 200;
        for j in 0..n {
            for i in 1..n {
                let a = color_en(&cs, (i - 1) as f32 / n as f32, j as f32 / n as f32);
                let b = color_en(&cs, i as f32 / n as f32, j as f32 / n as f32);
                for (x, y) in a.iter().zip(b) {
                    assert!((x - y).abs() < 4.0, "salto en {i},{j}");
                }
            }
        }
    }

    #[test]
    fn los_dibujos_se_guardan_por_su_nombre_y_uno_raro_es_ninguno() {
        for p in Patron::TODOS {
            assert_eq!(Patron::de_id(p.id()), p);
        }
        assert_eq!(Patron::de_id("espiral-de-2030"), Patron::Ninguno);
        // Al menos seis dibujos ademas de «ninguno», y todos con glifos.
        assert!(Patron::TODOS.len() >= 7);
        for p in &Patron::TODOS[1..] {
            assert!(p.glifos().len() >= 4, "{p:?}");
        }
    }

    #[test]
    fn todos_los_trazos_caben_en_su_caja() {
        for p in Patron::TODOS {
            for g in p.glifos() {
                for t in *g {
                    for q in quebradas(t) {
                        assert!(q.len() >= 2, "{t:?}");
                        for (x, y) in q {
                            assert!(x.abs() <= 1.01 && y.abs() <= 1.01, "{p:?} {t:?}: {x},{y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn la_colocacion_es_fija_y_los_dibujos_no_se_pisan() {
        for p in &Patron::TODOS[1..] {
            let a = colocar(*p);
            assert_eq!(a, colocar(*p), "siempre la misma");
            assert_eq!(a.len(), CELDAS * CELDAS);
            for (i, x) in a.iter().enumerate() {
                assert!(x.x >= 0.0 && x.x < TESELA);
                for y in &a[i + 1..] {
                    // La distancia mas corta contando la repeticion.
                    let dx = (x.x - y.x).abs();
                    let dx = dx.min(TESELA - dx);
                    let dy = (x.y - y.y).abs();
                    let dy = dy.min(TESELA - dy);
                    let d = (dx * dx + dy * dy).sqrt();
                    assert!(
                        d >= (x.radio + y.radio) * 0.95,
                        "{p:?}: se pisan ({d} < {})",
                        x.radio + y.radio
                    );
                }
            }
            // Ni dos iguales seguidos en una fila.
            for fila in a.chunks(CELDAS) {
                for par in fila.windows(2) {
                    assert_ne!(par[0].glifo, par[1].glifo);
                }
            }
        }
        assert!(colocar(Patron::Ninguno).is_empty());
    }

    #[test]
    fn la_tesela_tiene_tinta_y_empalma_sin_costura() {
        let (lado, m) = tesela(Patron::Estudio, 1.0);
        assert_eq!(lado, TESELA as usize);
        let tinta = m.iter().filter(|v| **v > 128).count();
        // Tinta, pero poca: es un dibujo de rayas, no una mancha.
        assert!(tinta > lado * lado / 100, "{tinta}");
        assert!(tinta < lado * lado / 4, "{tinta}");
        // Al 200 % el doble de lado y mas o menos la misma proporcion.
        let (lado2, m2) = tesela(Patron::Estudio, 2.0);
        assert_eq!(lado2, 2 * lado);
        let tinta2 = m2.iter().filter(|v| **v > 128).count();
        let (p1, p2) = (
            tinta as f32 / (lado * lado) as f32,
            tinta2 as f32 / (lado2 * lado2) as f32,
        );
        assert!((p1 - p2).abs() < p1 * 0.35, "{p1} {p2}");
        // Sin costura: lo que se sale por un borde entra por el otro, asi
        // que hay tinta en los bordes de la tesela de la fila corrida.
        let borde: u32 = (0..lado).map(|y| m[y * lado] as u32).sum();
        let borde_otro: u32 = (0..lado).map(|y| m[y * lado + lado - 1] as u32).sum();
        assert!(borde + borde_otro > 0);
    }

    #[test]
    fn de_dia_el_dibujo_oscurece_y_de_noche_alumbra() {
        let f = Fondo::nuevo(&[0x80c0a0], Patron::Geometria, 1.0);
        let (w, h) = (160, 160);
        let dia = componer(&f, w, h, 1.0, false);
        let noche = componer(&f, w, h, 1.0, true);
        let (lado, m) = tesela(Patron::Geometria, 1.0);
        let lum = |p: &[u8], i: usize| p[i * 4] as u32 + p[i * 4 + 1] as u32 + p[i * 4 + 2] as u32;
        // Un pixel con tinta llena y otro sin ninguna.
        let mut con = None;
        let mut sin = None;
        for y in 0..h as usize {
            for x in 0..w as usize {
                let v = m[(y % lado) * lado + x % lado];
                if v == 255 && con.is_none() {
                    con = Some(y * w as usize + x);
                }
                if v == 0 && sin.is_none() {
                    sin = Some(y * w as usize + x);
                }
            }
        }
        let (con, sin) = (con.unwrap(), sin.unwrap());
        assert!(lum(&dia, con) + 60 < lum(&dia, sin), "de dia, tinta");
        assert!(lum(&noche, con) > lum(&noche, sin) + 60, "de noche, luz");
        // Y el papel de noche es oscuro aunque el color sea claro.
        assert!(lum(&noche, sin) < 3 * 60);
        // Todo opaco.
        assert!(dia.chunks(4).all(|p| p[3] == 255));
        // Caso negativo: sin dibujo o sin intensidad, solo el degradado.
        for g in [
            Fondo::nuevo(&[0x80c0a0], Patron::Ninguno, 1.0),
            Fondo::nuevo(&[0x80c0a0], Patron::Geometria, 0.0),
        ] {
            let p = componer(&g, 40, 40, 1.0, false);
            assert!(p.chunks(4).all(|c| (c[0] as i32 - 0x80).abs() <= 1));
        }
    }

    #[test]
    fn la_composicion_repartida_entre_hilos_sale_igual_que_entera() {
        let f = MUESTRAS[0].fondo();
        // Un alto que no reparte justo entre los hilos.
        let p = componer(&f, 37, 23, 1.0, false);
        assert_eq!(p.len(), 37 * 23 * 4);
        let una_fila = componer(&f, 37, 1, 1.0, false);
        assert_eq!(una_fila.len(), 37 * 4);
        // La ultima fila tiene su color, no ceros sin escribir.
        assert!(p[p.len() - 4..].iter().all(|v| *v > 0));
    }

    #[test]
    fn el_fondo_se_sujeta_y_su_huella_cambia_con_el() {
        let f = Fondo::nuevo(&[1, 2, 3, 4, 5, 6], Patron::Cielo, 7.0);
        assert_eq!(f.colores.len(), MAX_COLORES);
        assert_eq!(f.intensidad, 1.0);
        assert_eq!(Fondo::nuevo(&[], Patron::Cielo, f32::NAN).colores.len(), 1);
        let g = Fondo {
            intensidad: 0.3,
            ..f.clone()
        };
        assert_ne!(f.huella(), g.huella());
        assert_eq!(f.huella(), f.clone().huella());
        let h = Fondo {
            patron: Patron::Ciencia,
            ..f.clone()
        };
        assert_ne!(f.huella(), h.huella());
    }

    #[test]
    fn las_muestras_tienen_id_unico_y_las_del_movil_estan() {
        for (i, m) in MUESTRAS.iter().enumerate() {
            assert!(MUESTRAS[i + 1..].iter().all(|o| o.id != m.id));
            assert_eq!(Muestra::por_id(m.id), Some(m));
            assert_eq!(Muestra::de_colores(&m.colores), Some(m));
        }
        for id in ["mar", "arena", "brezo", "bosque", "ocaso", "pizarra"] {
            assert!(Muestra::por_id(id).is_some(), "{id}");
        }
        assert!(Muestra::de_colores(&[1, 2]).is_none());
    }

    #[test]
    fn el_color_medio_de_noche_es_oscuro_y_de_dia_el_suyo() {
        let f = Fondo::nuevo(&[0xc0c0c0], Patron::Ninguno, 0.5);
        assert_eq!(color_medio(&f, false), 0xc0c0c0);
        let n = color_medio(&f, true);
        assert!(((n >> 16) & 0xff) < 0x40, "{n:06x}");
        assert_eq!(papel_en(&f, 0.2, 0.7, false), 0xc0c0c0);
    }

    /// Deja en `target/muestras-fondo-del-chat` cada dibujo de dia y de
    /// noche (PPM), para mirarlos:
    ///
    /// ```text
    /// cargo test -p pindesk-ui muestra_de_los_fondos -- --ignored
    /// ```
    #[test]
    #[ignore]
    fn muestra_de_los_fondos() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/muestras-fondo-del-chat");
        std::fs::create_dir_all(&dir).unwrap();
        for (i, p) in Patron::TODOS.iter().enumerate() {
            let m = MUESTRAS[i % MUESTRAS.len()];
            let f = Fondo::nuevo(&m.colores, *p, 0.6);
            for oscuro in [false, true] {
                let (w, h) = (640u32, 480u32);
                // Lo que tarda a pantalla completa (en `--release` es lo
                // que importa).
                let t = std::time::Instant::now();
                let _ = componer(&f, 1920, 1080, 1.5, oscuro);
                eprintln!("{} {oscuro}: 1920x1080 en {:?}", p.id(), t.elapsed());
                let px = componer(&f, w, h, 1.5, oscuro);
                let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
                for c in px.chunks(4) {
                    ppm.extend_from_slice(&c[..3]);
                }
                let nombre = format!("{}-{}.ppm", p.id(), if oscuro { "noche" } else { "dia" });
                std::fs::write(dir.join(nombre), ppm).unwrap();
            }
        }
    }

    #[test]
    fn el_lado_guardado_redondea_a_128() {
        assert_eq!(lado_guardado(0), 128);
        assert_eq!(lado_guardado(128), 128);
        assert_eq!(lado_guardado(129), 256);
        assert_eq!(lado_guardado(1000), 1024);
    }
}
