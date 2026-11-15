//! **Guias de alineacion al mover**: los bordes y el centro de lo que se
//! arrastra casan con los de las figuras de alrededor, y una linea lo dice.
//!
//! Es lo de Figma, Excalidraw o PowerPoint, y es lo que sustituye —bien— al
//! iman que habia al mover (`enganche::Faena`, la nota de `Moviendo`). Aquel
//! pegaba **el punto por donde se tenia cogida la figura** a un ancla ajena:
//! un punto cualquiera, que no significa nada, asi que la figura se clavaba
//! y saltaba sin que se viera por que. Esto ajusta **la caja de lo elegido**
//! —izquierda, centro, derecha; arriba, centro, abajo— a las mismas seis
//! rectas de un vecino, que es lo que uno quiere decir con «alinear», y lo
//! pinta siempre.
//!
//! # Las reglas
//!
//! - **Por ejes.** Se decide la X y la Y por separado. Si solo casa un eje,
//!   el otro sigue al cursor sin tocar: la figura resbala a lo largo de la
//!   guia en vez de quedarse pegada a un punto.
//! - **Umbral corto**, en pixeles de PANTALLA ([`AjustesGuias::umbral_px`],
//!   6 de fabrica): el cursor apunta igual de bien a cualquier aumento.
//! - **Con histeresis.** Se entra a menos del umbral y no se suelta hasta
//!   pasar de [`HISTERESIS`] veces el umbral. Sin ella, parado justo en el
//!   borde, el temblor de la mano encendia y apagaba la guia en cada aviso.
//!   Mientras se esta sujeto a una recta no se salta a otra aunque quede mas
//!   cerca: primero hay que soltarse.
//! - **Nada sin linea.** [`guias`] da la recta de cada coincidencia; quien
//!   pinta la ensena mientras dura. Un ajuste que no se ve es un fallo.
//!
//! Sin estado propio y sin escena: cajas dentro, desplazamiento fuera. El
//! estado ([`Estado`]) lo guarda quien lleva el gesto y lo devuelve en el
//! aviso siguiente; es lo que hace falta para la histeresis.

use serde::{Deserialize, Serialize};

use crate::elemento::{ColorRgba, EstiloTrazo};
use crate::pintado::Orden;
use crate::vector::Punto2;

/// `(x0, y0, x1, y1)`, como `Elemento::caja`.
pub type Caja = (f32, f32, f32, f32);

/// Lo que el usuario elige. Se guarda en `[guias]` del fichero de ajustes.
///
/// **De fabrica apagadas**: mover tiene que seguir al cursor sin que nada
/// tire de el, que es lo que se pidio al quitar el iman de mover. Quien las
/// quiere las enciende, y van aparte del interruptor del iman.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AjustesGuias {
    pub activo: bool,
    /// A cuantos pixeles de PANTALLA de la recta empieza a ajustar.
    pub umbral_px: f32,
}

impl Default for AjustesGuias {
    fn default() -> Self {
        Self {
            activo: false,
            umbral_px: 6.0,
        }
    }
}

/// Cuanto hay que alejarse para soltarse, en veces el umbral de entrada.
pub const HISTERESIS: f32 = 1.5;

/// Hasta donde se miran vecinos a cada lado de lo que se mueve, en pixeles
/// de pantalla: mas o menos lo que cabe en una ventana grande. Alinear con
/// algo que no se ve desconcierta mas de lo que ayuda.
pub const ALCANCE_PX: f32 = 1600.0;

/// Cuantas guias se pintan como mucho. Con muchas figuras en fila casan
/// decenas a la vez y la pantalla se llenaria de rayas.
pub const MAX_GUIAS: usize = 8;

/// En que eje ajusta una guia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eje {
    /// Casa una X: la guia es una recta **vertical**.
    X,
    /// Casa una Y: la guia es una recta **horizontal**.
    Y,
}

/// Una recta que se pinta: `x = en` (o `y = en`) entre `desde` y `hasta` del
/// otro eje, lo justo para unir lo que se mueve con el vecino con el que casa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guia {
    pub eje: Eje,
    pub en: f32,
    pub desde: f32,
    pub hasta: f32,
}

/// A que recta esta sujeto un eje: la coordenada del vecino y cual de las
/// tres rectas de lo elegido (0 principio, 1 centro, 2 final) se pego a ella.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sujecion {
    pub linea: f32,
    pub borde: u8,
}

/// Lo que hay que recordar de un aviso al siguiente.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Estado {
    pub x: Option<Sujecion>,
    pub y: Option<Sujecion>,
}

impl Estado {
    pub fn suelto(&self) -> bool {
        self.x.is_none() && self.y.is_none()
    }
}

/// Lo que decide [`alinear`]: cuanto correr lo elegido respecto a donde lo
/// llevaria el cursor, y a que queda sujeto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alineado {
    pub dx: f32,
    pub dy: f32,
    pub estado: Estado,
}

fn rectas_x(c: Caja) -> [f32; 3] {
    [c.0, (c.0 + c.2) / 2.0, c.2]
}

fn rectas_y(c: Caja) -> [f32; 3] {
    [c.1, (c.1 + c.3) / 2.0, c.3]
}

/// Un eje. `a` son las tres rectas de lo elegido donde lo pone el cursor.
fn ajustar_eje(
    a: [f32; 3],
    vecinos: impl Iterator<Item = [f32; 3]> + Clone,
    umbral: f32,
    previo: Option<Sujecion>,
) -> Option<(f32, Sujecion)> {
    // Ya sujeto: se queda mientras no pase de la histeresis y la recta siga
    // existiendo (el vecino puede haberse ido de alrededor).
    if let Some(s) = previo
        && let Some(&mia) = a.get(s.borde as usize)
    {
        let d = s.linea - mia;
        let sigue = vecinos.clone().any(|b| {
            b.iter()
                .any(|r| (r - s.linea).abs() <= f32::EPSILON * 64.0 * r.abs().max(1.0))
        });
        if sigue && d.abs() <= umbral * HISTERESIS {
            return Some((d, s));
        }
    }
    let mut mejor: Option<(f32, Sujecion, bool)> = None;
    for b in vecinos {
        for (j, &suya) in b.iter().enumerate() {
            for (i, &mia) in a.iter().enumerate() {
                let d = suya - mia;
                if d.abs() > umbral {
                    continue;
                }
                // A igual distancia, borde con borde y centro con centro:
                // es lo que se suele querer.
                let par = i == j;
                let gana = match mejor {
                    None => true,
                    Some((m, _, mpar)) => {
                        d.abs() < m.abs() - 1e-4
                            || ((d.abs() - m.abs()).abs() <= 1e-4 && par && !mpar)
                    }
                };
                if gana {
                    mejor = Some((
                        d,
                        Sujecion {
                            linea: suya,
                            borde: i as u8,
                        },
                        par,
                    ));
                }
            }
        }
    }
    mejor.map(|(d, s, _)| (d, s))
}

/// **Cuanto correr lo elegido para alinearlo.**
///
/// `libre` es la caja de lo elegido **donde la llevaria el cursor**, sin
/// ningun ajuste (ni el de ahora ni el del aviso anterior: quien llama la
/// lleva aparte). `vecinos`, las cajas de las figuras de alrededor que no se
/// mueven. `zoom`, pixeles de pantalla por unidad del mundo. `previo`, el
/// [`Estado`] que devolvio la llamada anterior de este arrastre.
///
/// Apagadas ([`AjustesGuias::activo`]) devuelve cero y suelto.
pub fn alinear(
    libre: Caja,
    vecinos: &[Caja],
    zoom: f32,
    ajustes: &AjustesGuias,
    previo: Estado,
) -> Alineado {
    let nada = Alineado {
        dx: 0.0,
        dy: 0.0,
        estado: Estado::default(),
    };
    if !ajustes.activo || vecinos.is_empty() {
        return nada;
    }
    let umbral = ajustes.umbral_px.max(0.0) / zoom.max(0.0001);
    let x = ajustar_eje(
        rectas_x(libre),
        vecinos.iter().map(|v| rectas_x(*v)),
        umbral,
        previo.x,
    );
    let y = ajustar_eje(
        rectas_y(libre),
        vecinos.iter().map(|v| rectas_y(*v)),
        umbral,
        previo.y,
    );
    Alineado {
        dx: x.map_or(0.0, |(d, _)| d),
        dy: y.map_or(0.0, |(d, _)| d),
        estado: Estado {
            x: x.map(|(_, s)| s),
            y: y.map(|(_, s)| s),
        },
    }
}

/// **Las rectas que hay que pintar** con lo elegido ya en `caja` (la libre
/// mas el ajuste de [`alinear`]): una por cada coordenada de un vecino que
/// casa con una de las tres rectas de lo elegido en un eje sujeto, tan larga
/// como para unir los dos. Varias coincidencias en la misma recta se funden
/// en una que las abarca. Solo en los ejes sujetos: una coincidencia de
/// casualidad en un eje libre no se pinta, porque ahi nada ajusto.
pub fn guias(caja: Caja, vecinos: &[Caja], estado: &Estado, zoom: f32) -> Vec<Guia> {
    let mut salida: Vec<Guia> = Vec::new();
    if estado.suelto() {
        return salida;
    }
    // Medio pixel de pantalla: lo que se ve como «la misma recta».
    let eps = 0.5 / zoom.max(0.0001);
    let mut anadir = |eje: Eje, en: f32, desde: f32, hasta: f32| {
        if let Some(g) = salida
            .iter_mut()
            .find(|g| g.eje == eje && (g.en - en).abs() <= eps)
        {
            g.desde = g.desde.min(desde);
            g.hasta = g.hasta.max(hasta);
        } else if salida.len() < MAX_GUIAS {
            salida.push(Guia {
                eje,
                en,
                desde,
                hasta,
            });
        }
    };
    for v in vecinos {
        if estado.x.is_some() {
            for suya in rectas_x(*v) {
                if rectas_x(caja).iter().any(|mia| (mia - suya).abs() <= eps) {
                    anadir(Eje::X, suya, caja.1.min(v.1), caja.3.max(v.3));
                }
            }
        }
        if estado.y.is_some() {
            for suya in rectas_y(*v) {
                if rectas_y(caja).iter().any(|mia| (mia - suya).abs() <= eps) {
                    anadir(Eje::Y, suya, caja.0.min(v.0), caja.2.max(v.2));
                }
            }
        }
    }
    salida
}

/// El color de las guias: el magenta de las guias de cualquier programa de
/// dibujo. No se parece a nada del lienzo ni a la pista del iman.
pub const COLOR_GUIA: ColorRgba = ColorRgba {
    r: 0.93,
    g: 0.16,
    b: 0.55,
    a: 0.95,
};

/// Cuanto asoma la guia por cada punta, en pixeles de pantalla.
const ASOMA_PX: f32 = 6.0;

/// Las guias como ordenes de pintar: una raya de un pixel de pantalla, sea
/// cual sea el aumento.
pub fn ordenes(guias: &[Guia], zoom: f32) -> Vec<Orden> {
    let z = zoom.max(0.0001);
    guias
        .iter()
        .map(|g| {
            let (a, b) = (g.desde - ASOMA_PX / z, g.hasta + ASOMA_PX / z);
            let puntos = match g.eje {
                Eje::X => vec![Punto2::nuevo(g.en, a), Punto2::nuevo(g.en, b)],
                Eje::Y => vec![Punto2::nuevo(a, g.en), Punto2::nuevo(b, g.en)],
            };
            Orden::Polilinea {
                puntos,
                color: COLOR_GUIA,
                grosor: 1.0 / z,
                estilo: EstiloTrazo::Solido,
            }
        })
        .collect()
}

/// La caja del mundo que ocupa una guia pintada, con su asomo y su grosor:
/// lo que hay que repintar para ponerla o quitarla.
pub fn caja_de(g: &Guia, zoom: f32) -> Caja {
    let z = zoom.max(0.0001);
    let (m, a) = (2.0 / z, (ASOMA_PX + 1.0) / z);
    match g.eje {
        Eje::X => (g.en - m, g.desde - a, g.en + m, g.hasta + a),
        Eje::Y => (g.desde - a, g.en - m, g.hasta + a, g.en + m),
    }
}

/// Las dos franjas —una a lo ancho y otra a lo alto— donde puede haber un
/// vecino con el que alinear `caja`: lo que se le pregunta al indice
/// espacial (`indice::Rejilla::candidatos`) en vez de recorrer la escena.
pub fn franjas(caja: Caja, zoom: f32, ajustes: &AjustesGuias) -> [Caja; 2] {
    let z = zoom.max(0.0001);
    let u = ajustes.umbral_px.max(0.0) * HISTERESIS / z;
    let lejos = ALCANCE_PX / z;
    [
        (caja.0 - lejos, caja.1 - u, caja.2 + lejos, caja.3 + u),
        (caja.0 - u, caja.1 - lejos, caja.2 + u, caja.3 + lejos),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn encendidas() -> AjustesGuias {
        AjustesGuias {
            activo: true,
            ..AjustesGuias::default()
        }
    }

    /// Un vecino de 100x60 en (200,300): rectas X 200/250/300, Y 300/330/360.
    const VECINO: Caja = (200.0, 300.0, 300.0, 360.0);

    #[test]
    fn de_fabrica_estan_apagadas_y_apagadas_no_tocan_nada() {
        let a = AjustesGuias::default();
        assert!(!a.activo, "mover no ajusta a nada si no se pide");
        assert_eq!(a.umbral_px, 6.0);
        // Lo elegido con su izquierda a 2 de la del vecino: encendidas casaria.
        let libre = (202.0, 0.0, 262.0, 40.0);
        let r = alinear(libre, &[VECINO], 1.0, &a, Estado::default());
        assert_eq!((r.dx, r.dy), (0.0, 0.0));
        assert!(r.estado.suelto());
        assert!(guias(libre, &[VECINO], &r.estado, 1.0).is_empty());
    }

    #[test]
    fn solo_se_ajusta_el_eje_que_casa_y_el_otro_sigue_al_cursor() {
        // Izquierda a 4 de la del vecino; en Y, lejisimos de todo.
        let libre = (204.0, 20.0, 264.0, 60.0);
        let r = alinear(libre, &[VECINO], 1.0, &encendidas(), Estado::default());
        assert_eq!(r.dx, -4.0, "la izquierda va a 200");
        assert_eq!(r.dy, 0.0, "la Y no se toca");
        assert_eq!(
            r.estado.x,
            Some(Sujecion {
                linea: 200.0,
                borde: 0
            })
        );
        assert_eq!(r.estado.y, None);
        // Bajando 37 con la X sujeta, la Y hace exactamente lo que el cursor.
        let libre = (205.0, 57.0, 265.0, 97.0);
        let r2 = alinear(libre, &[VECINO], 1.0, &encendidas(), r.estado);
        assert_eq!((r2.dx, r2.dy), (-5.0, 0.0));
    }

    #[test]
    fn casan_las_seis_rectas_bordes_y_centros() {
        let g = encendidas();
        // (cual de lo mio, a que recta del vecino, caja libre)
        // Centro X (230+60/2... se construye para que el centro quede a 3).
        let centro = (223.0, 0.0, 283.0, 40.0); // centro X = 253 -> 250
        let r = alinear(centro, &[VECINO], 1.0, &g, Estado::default());
        assert_eq!(r.dx, -3.0);
        assert_eq!(r.estado.x.map(|s| s.borde), Some(1));
        // Derecha con derecha: x1 = 297 -> 300.
        let derecha = (237.0, 0.0, 297.0, 40.0);
        let r = alinear(derecha, &[VECINO], 1.0, &g, Estado::default());
        assert_eq!(r.dx, 3.0);
        assert_eq!(r.estado.x.map(|s| (s.linea, s.borde)), Some((300.0, 2)));
        // Mi derecha con SU izquierda (ponerse justo al lado): x1 = 198 -> 200.
        let al_lado = (138.0, 0.0, 198.0, 40.0);
        let r = alinear(al_lado, &[VECINO], 1.0, &g, Estado::default());
        assert_eq!(r.dx, 2.0);
        assert_eq!(r.estado.x.map(|s| (s.linea, s.borde)), Some((200.0, 2)));
        // Arriba, centro Y y abajo.
        let arriba = (0.0, 302.0, 60.0, 322.0);
        assert_eq!(
            alinear(arriba, &[VECINO], 1.0, &g, Estado::default()).dy,
            -2.0
        );
        let medio = (0.0, 318.0, 60.0, 338.0); // centro Y = 328 -> 330
        assert_eq!(
            alinear(medio, &[VECINO], 1.0, &g, Estado::default()).dy,
            2.0
        );
        let abajo = (0.0, 335.0, 60.0, 364.0); // y1 = 364 -> 360
        let r = alinear(abajo, &[VECINO], 1.0, &g, Estado::default());
        assert_eq!(r.dy, -4.0);
        assert_eq!(r.estado.y.map(|s| (s.linea, s.borde)), Some((360.0, 2)));
    }

    #[test]
    fn fuera_del_umbral_no_ajusta_y_el_umbral_va_en_pixeles_de_pantalla() {
        let g = encendidas();
        // A 7 de la recta: fuera de los 6 px a zoom 1.
        let libre = (207.0, 0.0, 267.0, 40.0);
        assert_eq!(
            alinear(libre, &[VECINO], 1.0, &g, Estado::default()).dx,
            0.0
        );
        // A zoom 0,5 esos 7 del mundo son 3,5 px de pantalla: dentro.
        assert_eq!(
            alinear(libre, &[VECINO], 0.5, &g, Estado::default()).dx,
            -7.0
        );
        // Y a zoom 4, 2 del mundo son 8 px: fuera, aunque a zoom 1 entraria.
        let cerca = (202.0, 0.0, 262.0, 40.0);
        assert_eq!(
            alinear(cerca, &[VECINO], 4.0, &g, Estado::default()).dx,
            0.0
        );
        assert_eq!(
            alinear(cerca, &[VECINO], 1.0, &g, Estado::default()).dx,
            -2.0
        );
    }

    #[test]
    fn la_histeresis_evita_que_la_guia_parpadee_en_el_borde() {
        let g = encendidas();
        let en = |x: f32| (x, 0.0, x + 60.0, 40.0);
        // Acercandose: a 7 nada, a 6 engancha.
        let r = alinear(en(207.0), &[VECINO], 1.0, &g, Estado::default());
        assert!(r.estado.suelto());
        let r = alinear(en(206.0), &[VECINO], 1.0, &g, r.estado);
        assert_eq!(r.dx, -6.0);
        // El temblor: 7, 6, 8, 5, 9... Sin histeresis soltaria en cada 7.
        let mut estado = r.estado;
        for x in [207.0, 206.0, 208.0, 205.0, 209.0, 207.5] {
            let r = alinear(en(x), &[VECINO], 1.0, &g, estado);
            assert_eq!(r.dx, 200.0 - x, "a {x} sigue sujeta a la recta de 200");
            estado = r.estado;
        }
        // Mas alla de 6 x 1,5 = 9 se suelta de verdad...
        let r = alinear(en(209.5), &[VECINO], 1.0, &g, estado);
        assert_eq!(r.dx, 0.0);
        assert!(r.estado.suelto());
        // ...y para volver hay que entrar otra vez por debajo de 6.
        let r = alinear(en(208.0), &[VECINO], 1.0, &g, r.estado);
        assert!(r.estado.suelto(), "a 8, suelta, no reengancha");
    }

    #[test]
    fn sujeta_a_una_recta_no_salta_a_otra_mas_cercana_hasta_soltarse() {
        let g = encendidas();
        // Dos vecinos con la izquierda a 200 y a 208.
        let otro: Caja = (208.0, 600.0, 400.0, 700.0);
        let en = |x: f32| (x, 0.0, x + 60.0, 40.0);
        let r = alinear(en(201.0), &[VECINO, otro], 1.0, &g, Estado::default());
        assert_eq!(r.estado.x.map(|s| s.linea), Some(200.0));
        // A 207 la de 208 esta a 1 y la de 200 a 7: sigue en la de 200.
        let r = alinear(en(207.0), &[VECINO, otro], 1.0, &g, r.estado);
        assert_eq!(r.dx, -7.0);
        // Pasados los 9 se suelta y coge la que tenga a mano.
        let r = alinear(en(210.0), &[VECINO, otro], 1.0, &g, r.estado);
        assert_eq!(r.estado.x.map(|s| s.linea), Some(208.0));
        assert_eq!(r.dx, -2.0);
    }

    #[test]
    fn si_el_vecino_desaparece_de_alrededor_se_suelta() {
        let g = encendidas();
        let libre = (203.0, 0.0, 263.0, 40.0);
        let r = alinear(libre, &[VECINO], 1.0, &g, Estado::default());
        assert!(r.estado.x.is_some());
        let lejos: Caja = (900.0, 900.0, 950.0, 950.0);
        let r = alinear(libre, &[lejos], 1.0, &g, r.estado);
        assert!(r.estado.suelto());
        assert_eq!(r.dx, 0.0);
    }

    #[test]
    fn a_igual_distancia_gana_borde_con_borde() {
        let g = encendidas();
        // Lo elegido mide 100 de ancho, como el vecino: con la izquierda a 3
        // de la suya, las tres rectas casan a la misma distancia.
        let libre = (203.0, 0.0, 303.0, 40.0);
        let r = alinear(libre, &[VECINO], 1.0, &g, Estado::default());
        assert_eq!(r.dx, -3.0);
        assert_eq!(r.estado.x.map(|s| (s.linea, s.borde)), Some((200.0, 0)));
    }

    #[test]
    fn la_guia_une_lo_elegido_con_el_vecino_y_las_que_coinciden_se_funden() {
        let g = encendidas();
        let libre = (203.0, 0.0, 303.0, 40.0);
        let r = alinear(libre, &[VECINO], 1.0, &g, Estado::default());
        let caja = (
            libre.0 + r.dx,
            libre.1 + r.dy,
            libre.2 + r.dx,
            libre.3 + r.dy,
        );
        let gs = guias(caja, &[VECINO], &r.estado, 1.0);
        // Mismo ancho: casan izquierda, centro y derecha. Tres rectas
        // verticales, cada una de lo alto de los dos juntos (0 a 360).
        assert_eq!(gs.len(), 3, "{gs:?}");
        for (g, x) in gs.iter().zip([200.0, 250.0, 300.0]) {
            assert_eq!(g.eje, Eje::X);
            assert_eq!(g.en, x);
            assert_eq!((g.desde, g.hasta), (0.0, 360.0));
        }
        // Otro vecino mas abajo en la misma izquierda: la recta de 200 se
        // alarga hasta el, no sale una segunda encima.
        let otro: Caja = (200.0, 500.0, 240.0, 560.0);
        let gs = guias(caja, &[VECINO, otro], &r.estado, 1.0);
        let de_200: Vec<_> = gs.iter().filter(|g| g.en == 200.0).collect();
        assert_eq!(de_200.len(), 1);
        assert_eq!((de_200[0].desde, de_200[0].hasta), (0.0, 560.0));
        // Suelta en Y: aunque algo coincidiera de casualidad, no hay
        // ninguna guia horizontal.
        assert!(gs.iter().all(|g| g.eje == Eje::X));
    }

    #[test]
    fn nunca_se_pintan_mas_guias_de_la_cuenta() {
        let g = encendidas();
        // Veinte vecinos en escalera: cada uno aporta rectas distintas en Y
        // y todos la misma izquierda.
        let vecinos: Vec<Caja> = (0..20)
            .map(|i| {
                (
                    200.0,
                    100.0 + i as f32 * 70.0,
                    260.0,
                    140.0 + i as f32 * 70.0,
                )
            })
            .collect();
        let libre = (201.0, 99.0, 261.0, 139.0);
        let r = alinear(libre, &vecinos, 1.0, &g, Estado::default());
        let caja = (
            libre.0 + r.dx,
            libre.1 + r.dy,
            libre.2 + r.dx,
            libre.3 + r.dy,
        );
        let gs = guias(caja, &vecinos, &r.estado, 1.0);
        assert!(!gs.is_empty() && gs.len() <= MAX_GUIAS, "{}", gs.len());
    }

    #[test]
    fn las_guias_se_pintan_de_un_pixel_a_cualquier_aumento_y_su_caja_las_cubre() {
        let g = Guia {
            eje: Eje::X,
            en: 200.0,
            desde: 0.0,
            hasta: 360.0,
        };
        for zoom in [0.25f32, 1.0, 8.0] {
            let o = ordenes(&[g], zoom);
            let Orden::Polilinea { puntos, grosor, .. } = &o[0] else {
                panic!("la guia es una raya");
            };
            assert!((grosor * zoom - 1.0).abs() < 1e-4, "un pixel de pantalla");
            assert_eq!(puntos.len(), 2);
            assert_eq!(puntos[0].x, 200.0);
            let c = caja_de(&g, zoom);
            for p in puntos {
                assert!(
                    c.0 < p.x && p.x < c.2 && c.1 < p.y && p.y < c.3,
                    "{c:?} {p:?}"
                );
            }
        }
        let h = Guia { eje: Eje::Y, ..g };
        let Orden::Polilinea { puntos, .. } = &ordenes(&[h], 1.0)[0] else {
            panic!()
        };
        assert_eq!(puntos[0].y, 200.0);
        assert_eq!(puntos[1].y, 200.0);
    }

    #[test]
    fn las_franjas_cubren_a_lo_ancho_y_a_lo_alto_sin_ser_la_escena_entera() {
        let caja = (1000.0, 1000.0, 1100.0, 1060.0);
        let [h, v] = franjas(caja, 1.0, &encendidas());
        // La de lo ancho: del alto de lo elegido mas el umbral, y lejos a los lados.
        assert_eq!((h.1, h.3), (991.0, 1069.0));
        assert_eq!((h.0, h.2), (1000.0 - ALCANCE_PX, 1100.0 + ALCANCE_PX));
        assert_eq!((v.0, v.2), (991.0, 1109.0));
        assert_eq!((v.1, v.3), (1000.0 - ALCANCE_PX, 1060.0 + ALCANCE_PX));
        // Alejado, el alcance crece en el mundo: sigue siendo «lo que se ve».
        let [h2, _] = franjas(caja, 0.5, &encendidas());
        assert_eq!(h2.0, 1000.0 - 2.0 * ALCANCE_PX);
    }
}
