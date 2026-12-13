//! **La barrita de marcar texto** de los lectores (1-nov-2026), como logica
//! pura: donde va y que boton hay bajo el raton.
//!
//! El usuario: «en los pines, con la T reconozco el texto y luego puedo
//! seleccionar y subrayar, tachar, resaltar u ocultar; quiero la MISMA
//! herramienta en el visor de PDF». En el pin los botones van en su barra de
//! arriba (la que aparece y desaparece); un lector no tiene esa barra, asi
//! que aqui flotan **encima de lo elegido** (debajo si arriba no cabe), con
//! los mismos botones que en el pin, en dos filas (4-dic-2026, como en
//! Android): arriba los cinco colores y copiar, abajo las seis marcas (con
//! rodear, 12-dic-2026) y el circulo tachado de quitar.
//!
//! Todo en pixeles de la ventana. Las marcas y los colores son los de
//! `pindesk_motor2d::marcas_texto`.

use pindesk_motor2d::marcas_texto::{COLORES, MARCAS, Marca};

/// Un boton de la barrita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotonMarcar {
    /// Lo elegido al portapapeles (Ctrl+C).
    Copiar,
    /// El color `k` de `marcas_texto::COLORES`.
    Color(u8),
    Marcar(Marca),
    /// Quitar las marcas que caen en lo elegido.
    Quitar,
    /// Lo elegido en Lectura Veloz (8-nov-2026), detras de copiar: solo
    /// con su integracion encendida ([`disponer_con`]).
    LecturaVeloz,
}

/// Un rectangulo en pixeles de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn dentro(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.ancho && y >= self.y && y < self.y + self.alto
    }
}

/// Las medidas, en pixeles logicos (los botones, los del pin:
/// `pindesk_pin::barra`).
const ALTO_FILA: f32 = 40.0;
/// Arriba y abajo de las dos filas, y a los lados de la mas ancha.
const RELLENO: f32 = 4.0;
const HUECO: f32 = 2.0;
const BOTON: f32 = 34.0;
/// Lo que se separa de lo elegido.
const SEPARACION: f32 = 10.0;
/// Lo que se separa del borde de la ventana.
const MARGEN: f32 = 8.0;
/// El hueco entre los colores y copiar (una raya).
const RAYA: f32 = 9.0;

/// La barrita ya dispuesta.
#[derive(Debug, Clone, PartialEq)]
pub struct Barrita {
    pub caja: Caja,
    pub botones: Vec<(Caja, BotonMarcar)>,
    /// La raya que separa los colores de copiar, en la fila de arriba.
    pub raya: Caja,
    /// La raya que separa las dos filas.
    pub division: Caja,
}

impl Barrita {
    /// El boton bajo el punto, si hay.
    pub fn boton_en(&self, p: (f32, f32)) -> Option<BotonMarcar> {
        self.botones
            .iter()
            .find(|(c, _)| c.dentro(p))
            .map(|(_, b)| *b)
    }

    /// Si el punto cae en la barrita (aunque sea entre dos botones o en la
    /// raya de en medio): un clic ahi no es del documento.
    pub fn encima(&self, p: (f32, f32)) -> bool {
        self.caja.dentro(p)
    }
}

/// **Dispone la barrita** junto a lo elegido: `eleccion` es la caja que
/// abarca lo elegido que se ve (`[x0, y0, x1, y1]` en pixeles de la
/// ventana), `ventana` lo que mide la ventana y `e` la escala de la
/// pantalla. Va centrada encima; si arriba no cabe, debajo; si tampoco,
/// pegada arriba de la ventana. Nunca se sale por los lados.
pub fn disponer(eleccion: [f32; 4], ventana: (f32, f32), e: f32) -> Barrita {
    disponer_con(eleccion, ventana, e, false)
}

/// Una fila de botones de `lado`, de izquierda a derecha desde `x = 0`, con
/// `raya` de hueco antes del boton `raya_antes` (si lo hay). Devuelve los
/// botones (con `y = 0`), su ancho y la x de en medio del hueco de la raya.
fn fila(
    botones: &[BotonMarcar],
    lado: f32,
    hueco: f32,
    raya: f32,
    raya_antes: Option<usize>,
) -> (Vec<(Caja, BotonMarcar)>, f32, f32) {
    let mut x = 0.0;
    let mut en_medio = 0.0;
    let mut v = Vec::with_capacity(botones.len());
    for (i, b) in botones.iter().enumerate() {
        if raya_antes == Some(i) {
            en_medio = x - hueco / 2.0 + raya / 2.0;
            x += raya;
        }
        v.push((
            Caja {
                x,
                y: 0.0,
                ancho: lado,
                alto: lado,
            },
            *b,
        ));
        x += lado + hueco;
    }
    (v, (x - hueco).max(0.0), en_medio)
}

/// [`disponer`], y con `lectura_veloz` el boton
/// [`BotonMarcar::LecturaVeloz`] detras de copiar (los dos sacan lo
/// elegido, no lo marcan).
///
/// **En dos filas** (Android 360e562d, 4-dic-2026, el usuario: «como esta
/// en una sola fila algunas opciones se esconden; quiero dos filas: arriba
/// el color, abajo la funcion»): arriba los cinco colores y, tras una raya,
/// copiar; abajo las seis marcas y el circulo tachado. Cada fila va
/// centrada en la barrita, que asi mide poco mas de la mitad de ancho que
/// la de una fila y cabe entera en una ventana estrecha.
pub fn disponer_con(
    eleccion: [f32; 4],
    ventana: (f32, f32),
    e: f32,
    lectura_veloz: bool,
) -> Barrita {
    let e = e.max(0.5);
    let (lado, hueco) = (BOTON * e, HUECO * e);
    let relleno = RELLENO * e;
    let alto_fila = ALTO_FILA * e;

    let mut arriba: Vec<BotonMarcar> = (0..COLORES.len() as u8).map(BotonMarcar::Color).collect();
    arriba.push(BotonMarcar::Copiar);
    if lectura_veloz {
        arriba.push(BotonMarcar::LecturaVeloz);
    }
    let mut abajo: Vec<BotonMarcar> = MARCAS.into_iter().map(BotonMarcar::Marcar).collect();
    abajo.push(BotonMarcar::Quitar);

    let (de_arriba, ancho_arriba, raya_x) =
        fila(&arriba, lado, hueco, RAYA * e, Some(COLORES.len()));
    let (de_abajo, ancho_abajo, _) = fila(&abajo, lado, hueco, 0.0, None);
    let ancho = ancho_arriba.max(ancho_abajo) + 2.0 * relleno;
    let alto = 2.0 * alto_fila + 2.0 * relleno;

    let (vw, vh) = ventana;
    let margen = MARGEN * e;
    let centro = (eleccion[0] + eleccion[2]) / 2.0;
    let bx = (centro - ancho / 2.0).clamp(margen, (vw - ancho - margen).max(margen));
    let encima = eleccion[1] - SEPARACION * e - alto;
    let debajo = eleccion[3] + SEPARACION * e;
    let by = if encima >= margen {
        encima
    } else if debajo + alto <= vh - margen {
        debajo
    } else {
        margen
    };

    // Cada fila, centrada a lo ancho y con sus botones en medio de su alto.
    let x_arriba = bx + (ancho - ancho_arriba) / 2.0;
    let x_abajo = bx + (ancho - ancho_abajo) / 2.0;
    let y_arriba = by + relleno + (alto_fila - lado) / 2.0;
    let y_abajo = y_arriba + alto_fila;
    let mover = |v: Vec<(Caja, BotonMarcar)>, dx: f32, dy: f32| {
        v.into_iter().map(move |(c, b)| {
            (
                Caja {
                    x: c.x + dx,
                    y: c.y + dy,
                    ..c
                },
                b,
            )
        })
    };
    let botones = mover(de_arriba, x_arriba, y_arriba)
        .chain(mover(de_abajo, x_abajo, y_abajo))
        .collect();
    let linea = 1.0 * e;
    Barrita {
        caja: Caja {
            x: bx,
            y: by,
            ancho,
            alto,
        },
        botones,
        raya: Caja {
            x: x_arriba + raya_x - linea / 2.0,
            y: y_arriba + lado * 0.2,
            ancho: linea,
            alto: lado * 0.6,
        },
        division: Caja {
            x: bx + 10.0 * e,
            y: by + relleno + alto_fila - linea / 2.0,
            ancho: ancho - 20.0 * e,
            alto: linea,
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(b: &Barrita) -> Vec<BotonMarcar> {
        b.botones.iter().map(|(_, b)| *b).collect()
    }

    /// Los botones que no se pisan, de izquierda a derecha en cada fila.
    fn sin_pisarse(b: &Barrita) {
        for (i, (c, _)) in b.botones.iter().enumerate() {
            assert!(c.x >= b.caja.x && c.x + c.ancho <= b.caja.x + b.caja.ancho + 0.01);
            assert!(c.y >= b.caja.y && c.y + c.alto <= b.caja.y + b.caja.alto + 0.01);
            for (d, _) in &b.botones[i + 1..] {
                let separados = c.x + c.ancho <= d.x + 0.01
                    || d.x + d.ancho <= c.x + 0.01
                    || c.y + c.alto <= d.y + 0.01
                    || d.y + d.alto <= c.y + 0.01;
                assert!(separados, "{c:?} pisa {d:?}");
            }
        }
    }

    #[test]
    fn en_dos_filas_arriba_los_colores_y_abajo_las_marcas() {
        let b = disponer([400.0, 300.0, 600.0, 320.0], (1200.0, 800.0), 1.0);
        let v = de(&b);
        assert_eq!(v.len(), 5 + 1 + 6 + 1);
        assert_eq!(v[0], BotonMarcar::Color(0));
        assert_eq!(v[4], BotonMarcar::Color(4));
        assert_eq!(v[5], BotonMarcar::Copiar);
        assert_eq!(v[6], BotonMarcar::Marcar(Marca::Resaltar));
        assert_eq!(v[10], BotonMarcar::Marcar(Marca::Tapar));
        assert_eq!(v[11], BotonMarcar::Marcar(Marca::Rodear));
        assert_eq!(v[12], BotonMarcar::Quitar);
        let y_colores = b.botones[0].0.y;
        let y_marcas = b.botones[6].0.y;
        assert!(y_marcas > y_colores + b.botones[0].0.alto, "abajo");
        for (c, boton) in &b.botones {
            let arriba = matches!(boton, BotonMarcar::Color(_) | BotonMarcar::Copiar);
            assert_eq!(c.y, if arriba { y_colores } else { y_marcas }, "{boton:?}");
        }
        sin_pisarse(&b);
        // La raya de copiar va entre el ultimo color y copiar, en la fila de
        // arriba; la que separa las filas, entre las dos.
        assert!(b.raya.x >= b.botones[4].0.x + b.botones[4].0.ancho);
        assert!(b.raya.x + b.raya.ancho <= b.botones[5].0.x);
        assert!(b.raya.y >= y_colores && b.raya.y < y_marcas);
        assert!(b.division.y > y_colores + b.botones[0].0.alto && b.division.y < y_marcas);
    }

    #[test]
    fn cada_fila_va_centrada_y_la_barrita_es_estrecha() {
        let b = disponer([400.0, 300.0, 600.0, 320.0], (1200.0, 800.0), 1.0);
        let centro = b.caja.x + b.caja.ancho / 2.0;
        for (de, a) in [(0, 5), (6, 12)] {
            let x0 = b.botones[de].0.x;
            let x1 = b.botones[a].0.x + b.botones[a].0.ancho;
            assert!(((x0 + x1) / 2.0 - centro).abs() < 0.5, "fila {de}..={a}");
        }
        // Las seis marcas y quitar a lo ancho (lo que manda): menos de 270
        // px, donde la de una fila pasaba de 380.
        assert!(b.caja.ancho < 270.0, "{}", b.caja.ancho);
        // Cabe entera en una ventana estrecha, sin salirse por los lados.
        let b = disponer([10.0, 300.0, 250.0, 320.0], (280.0, 600.0), 1.0);
        assert!(b.caja.x >= 8.0 && b.caja.x + b.caja.ancho <= 272.0 + 0.01);
    }

    #[test]
    fn lectura_veloz_va_detras_de_copiar_solo_si_se_pide() {
        let sin = disponer([300.0, 300.0, 500.0, 320.0], (1200.0, 800.0), 1.0);
        let con = disponer_con([300.0, 300.0, 500.0, 320.0], (1200.0, 800.0), 1.0, true);
        assert!(!de(&sin).contains(&BotonMarcar::LecturaVeloz));
        assert_eq!(con.botones[6].1, BotonMarcar::LecturaVeloz);
        assert_eq!(
            con.botones[6].0.y, con.botones[5].0.y,
            "en la fila de arriba"
        );
        assert_eq!(con.botones.len(), sin.botones.len() + 1);
        sin_pisarse(&con);
        let c = con.botones[6].0;
        assert_eq!(
            con.boton_en((c.x + c.ancho / 2.0, c.y + c.alto / 2.0)),
            Some(BotonMarcar::LecturaVeloz)
        );
    }

    #[test]
    fn va_encima_de_lo_elegido_y_debajo_si_arriba_no_cabe() {
        let b = disponer([400.0, 300.0, 600.0, 320.0], (1200.0, 800.0), 1.0);
        assert!(b.caja.y + b.caja.alto <= 300.0, "encima");
        let centro = b.caja.x + b.caja.ancho / 2.0;
        assert!((centro - 500.0).abs() < 1.0, "centrada");
        let b = disponer([400.0, 20.0, 600.0, 40.0], (1200.0, 800.0), 1.0);
        assert!(b.caja.y >= 40.0, "debajo");
        // Lo elegido ocupa toda la ventana: arriba del todo, sin salirse.
        let b = disponer([0.0, 5.0, 1200.0, 795.0], (1200.0, 800.0), 1.0);
        assert!(b.caja.y >= 0.0 && b.caja.y < 20.0);
    }

    #[test]
    fn no_se_sale_por_los_lados_y_crece_con_la_escala() {
        let b = disponer([0.0, 300.0, 10.0, 320.0], (1200.0, 800.0), 1.0);
        assert!(b.caja.x >= 8.0);
        let b = disponer([1190.0, 300.0, 1200.0, 320.0], (1200.0, 800.0), 1.0);
        assert!(b.caja.x + b.caja.ancho <= 1192.0 + 0.01);
        let doble = disponer([400.0, 300.0, 600.0, 320.0], (2400.0, 1600.0), 2.0);
        let uno = disponer([400.0, 300.0, 600.0, 320.0], (2400.0, 1600.0), 1.0);
        assert!((doble.caja.ancho - 2.0 * uno.caja.ancho).abs() < 0.1);
        assert!((doble.caja.alto - 2.0 * uno.caja.alto).abs() < 0.1);
    }

    #[test]
    fn el_raton_encuentra_su_boton_y_la_raya_es_de_la_barrita() {
        let b = disponer([400.0, 300.0, 600.0, 320.0], (1200.0, 800.0), 1.0);
        for (c, boton) in &b.botones {
            assert_eq!(
                b.boton_en((c.x + c.ancho / 2.0, c.y + c.alto / 2.0)),
                Some(*boton)
            );
        }
        // Entre las dos filas no hay boton, pero el clic es de la barrita
        // (no llega al documento).
        let entre = (b.division.x + b.division.ancho / 2.0, b.division.y);
        assert_eq!(b.boton_en(entre), None);
        assert!(b.encima(entre));
        // Caso negativo: fuera no hay boton ni barrita.
        assert_eq!(b.boton_en((5.0, 5.0)), None);
        assert!(!b.encima((5.0, 5.0)));
    }
}
