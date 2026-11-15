//! **Lo que se arrastra va con el cursor, pixel a pixel, haya lo que haya
//! alrededor.** Es el banco con el que se encontro el fallo (11-nov-2026),
//! puesto de puerta.
//!
//! La queja: «con una docena de cuadros y un poco de texto, lo que muevo va
//! por detras del raton». No era coste —un aviso son microsegundos—: el
//! iman pegaba el punto de agarre a las anclas de los vecinos y la figura se
//! quedaba clavada hasta 21 px y luego saltaba. Medido con el iman de
//! fabrica del editor, en una ventana de 1200x700 a zoom 1:
//!
//! | figuras | avisos a mas de 3 px del cursor | avisos sin moverse | salto mayor |
//! |--------:|--------------------------------:|-------------------:|------------:|
//! |       3 |                            7,0 % |              5,1 % |     28,5 px |
//! |      12 |                           21,3 % |             15,6 % |     42,4 px |
//! |      30 |                           40,7 % |             32,4 % |     41,8 px |
//! |      50 |                           49,6 % |             43,0 % |     41,5 px |
//!
//! Ahora tiene que ser cero en todas las filas, con el iman encendido y con
//! el fino del editor (cruces, cantos y tangentes) tambien.

use pindesk_motor2d::elemento::{ColorRgba, Elemento, Figura};
use pindesk_motor2d::enganche::{Ajustes, AjustesFinos};
use pindesk_motor2d::gesto::{EventoGesto, Gesto, Herramienta};
use pindesk_motor2d::{Escena, Punto2};

fn el(x: f32, y: f32, ancho: f32, alto: f32) -> Elemento {
    Elemento {
        figura: Figura::Rectangulo,
        x,
        y,
        ancho,
        alto,
        trazo: ColorRgba::opaco(0.0, 0.0, 0.0),
        grosor: 2.0,
        rugosidad: 1.0,
        opacidad: 1.0,
        semilla: 7,
        ..Default::default()
    }
}

/// `n` cuadros y textos al azar en lo que se ve de una ventana de 1200x700,
/// y arriba a la izquierda la figura que se va a arrastrar.
fn escena(n: usize, zoom: f32, semilla: u64) -> (Escena, u64) {
    let mut e = Escena::nueva();
    let mut s: u64 = semilla;
    let mut azar = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 11) as f32 / (1u64 << 53) as f32
    };
    let (w, h) = (1200.0 / zoom, 700.0 / zoom);
    for i in 0..n {
        let x = 0.12 * w + azar() * 0.72 * w;
        let y = 0.15 * h + azar() * 0.65 * h;
        let mut q = el(x, y, 140.0, 90.0);
        if i % 3 == 2 {
            q.figura = Figura::Texto {
                texto: "un poco de texto".into(),
                tam: 20.0,
                familia: "Excalifont".into(),
            };
            q.ancho = 160.0;
            q.alto = 25.0;
        }
        e.anadir(q);
    }
    let mut m = el(5.0 / zoom, 5.0 / zoom, 100.0, 70.0);
    m.relleno = Some(ColorRgba::opaco(1.0, 0.9, 0.5));
    let id = e.anadir(m);
    (e, id)
}

#[derive(Default)]
struct Suma {
    avisos: usize,
    parados: usize,
    err_max: f32,
}

/// Tres recorridos —diagonal, horizontal por el medio y vertical— de 1100
/// avisos de un pixel de pantalla, midiendo cuanto se separa la figura.
fn arrastrar(n: usize, zoom: f32, iman: Ajustes, finos: AjustesFinos, semilla: u64, s: &mut Suma) {
    for camino in 0..3 {
        let (mut esc, id) = escena(n, zoom, semilla);
        let mut g = Gesto::nuevo();
        g.enganche = iman;
        g.finos = finos;
        g.tomar_herramienta(Herramienta::Mano);
        let p0 = Punto2::nuevo(50.0 / zoom, 35.0 / zoom);
        let escala = 1.0 / zoom;
        g.evento(
            EventoGesto::Pulsar {
                p: p0,
                shift: false,
                alt: false,
                presion: None,
            },
            &mut esc,
            escala,
        );
        assert!(g.moviendo(), "no se cogio la figura");
        let (x0, y0) = {
            let e = esc.buscar(id).unwrap();
            (e.x, e.y)
        };
        let mut antes = (x0, y0);
        for i in 1..=1100usize {
            let i = i as f32;
            let (sx, sy) = match camino {
                0 => (i, i * 0.58),
                1 => (i, 300.0f32.min(i)),
                _ => ((i * 0.5).min(550.0), i.min(640.0)),
            };
            let p = Punto2::nuevo(p0.x + sx / zoom, p0.y + sy / zoom);
            g.evento(
                EventoGesto::Mover {
                    p,
                    shift: false,
                    alt: false,
                    presion: None,
                },
                &mut esc,
                escala,
            );
            let e = esc.buscar(id).unwrap();
            let err = ((e.x - x0) * zoom - sx).hypot((e.y - y0) * zoom - sy);
            s.avisos += 1;
            s.err_max = s.err_max.max(err);
            // El cursor se mueve en todos los avisos menos al final del
            // tercer recorrido, que se queda quieto a proposito.
            let se_movio_el_cursor = camino != 2 || i <= 640.0;
            if se_movio_el_cursor && (e.x, e.y) == antes {
                s.parados += 1;
            }
            antes = (e.x, e.y);
        }
    }
}

#[test]
fn con_el_iman_encendido_lo_que_se_mueve_no_se_separa_del_cursor_ni_se_para() {
    let imanes = [
        (
            "de fabrica, con el fino del editor",
            Ajustes::default(),
            AjustesFinos::default(),
        ),
        (
            "de fabrica, sin el fino",
            Ajustes::default(),
            AjustesFinos::NINGUNO,
        ),
        (
            "con el radio al maximo de los ajustes",
            Ajustes {
                radio_px: 40.0,
                ..Ajustes::default()
            },
            AjustesFinos::default(),
        ),
    ];
    for zoom in [1.0f32, 0.5] {
        for n in [0usize, 3, 6, 12, 20, 30, 50] {
            for (nombre, iman, finos) in imanes {
                let mut s = Suma::default();
                for k in 0..4u64 {
                    let semilla = 0x9E37_79B9_7F4A_7C15 ^ (k * 0x000A_BCDE_F123_4567);
                    arrastrar(n, zoom, iman, finos, semilla, &mut s);
                }
                assert!(s.avisos > 0);
                assert_eq!(
                    s.parados, 0,
                    "{n} figuras, zoom {zoom}, iman {nombre}: {} de {} avisos sin moverse",
                    s.parados, s.avisos
                );
                // Centesimas de pixel: lo que da de si un `f32` sumando 1100
                // pasos; nada que ver con los 21 px de antes.
                assert!(
                    s.err_max < 0.05,
                    "{n} figuras, zoom {zoom}, iman {nombre}: se separa {} px del cursor",
                    s.err_max
                );
            }
        }
    }
}
