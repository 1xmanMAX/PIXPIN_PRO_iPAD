//! **El lenguaje de los dialogos pintados** de PinDesk (15-nov-2026): las
//! medidas, los colores y los estados de los botones de un cuadro que pinta
//! la propia app con Direct2D en vez de con los controles grises de Windows.
//!
//! Nacio con el dialogo de la contrasena de un archivo (el usuario: «el
//! dialogo de la contrasena es malisimo») y esta aparte para que lo usen los
//! demas cuadros (la ventana de entrar con la cuenta, la hoja «Funcion Pro»)
//! y todos hablen igual:
//!
//! - **Rejilla de 4**: todo margen y hueco es multiplo de [`REJILLA`].
//! - **Radios**: la tarjeta [`RADIO_TARJETA`], los controles (campos y
//!   botones) [`RADIO_CONTROL`].
//! - **Botones** de [`BOTON_ALTO`]: el principal lleno del acento con su
//!   tinta encima; el secundario tonal (un velo de la tinta sobre la
//!   tarjeta) con su filete. Encima aclara, pulsado oscurece, apagado a
//!   [`OPACIDAD_APAGADO`]; el foco de teclado es un anillo del acento de
//!   [`FOCO_GROSOR`] separado [`FOCO_SEPARACION`] del control.
//! - **Colores** ([`Paleta`]): los del estilo Aurora de dia o de noche si
//!   esta puesto (`aurora`), y si no el oscuro de siempre de las ventanitas.
//!
//! Solo datos y cuentas: quien pinta (la app) lo lleva a `pindesk-render`.

use crate::aurora::{self, Aurora};

/// Una caja en pixeles con decimales (los de la ventana, ya escalados).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub const fn nueva(x: f32, y: f32, ancho: f32, alto: f32) -> Self {
        Caja { x, y, ancho, alto }
    }

    /// Si `p` cae dentro (bordes incluidos).
    pub fn contiene(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 <= self.x + self.ancho && p.1 >= self.y && p.1 <= self.y + self.alto
    }

    pub fn centro(&self) -> (f32, f32) {
        (self.x + self.ancho / 2.0, self.y + self.alto / 2.0)
    }

    /// La misma caja `d` mas grande por cada lado (negativo: mas pequena).
    pub fn crecer(&self, d: f32) -> Caja {
        Caja {
            x: self.x - d,
            y: self.y - d,
            ancho: (self.ancho + 2.0 * d).max(0.0),
            alto: (self.alto + 2.0 * d).max(0.0),
        }
    }

    /// Corrida `dx`, `dy`.
    pub fn mover(&self, dx: f32, dy: f32) -> Caja {
        Caja {
            x: self.x + dx,
            y: self.y + dy,
            ..*self
        }
    }

    pub fn derecha(&self) -> f32 {
        self.x + self.ancho
    }

    pub fn abajo(&self) -> f32 {
        self.y + self.alto
    }
}

/// El paso de la rejilla: margenes y huecos son multiplos suyos.
pub const REJILLA: f32 = 4.0;
/// El radio de la tarjeta del dialogo.
pub const RADIO_TARJETA: f32 = 14.0;
/// El de los controles: campos, botones, la ficha del archivo.
pub const RADIO_CONTROL: f32 = 10.0;
/// El margen de dentro de la tarjeta, a los lados.
pub const MARGEN: f32 = 28.0;
/// Lo que se deja alrededor de la tarjeta para su sombra (la ventana es la
/// tarjeta mas esto por cada lado; la sombra se pinta en ese hueco, que es
/// transparente).
pub const SOMBRA: f32 = 24.0;
/// Los botones del pie.
pub const BOTON_ALTO: f32 = 40.0;
pub const BOTON_HUECO: f32 = 12.0;
/// Un campo de escribir.
pub const CAMPO_ALTO: f32 = 44.0;
/// El anillo del foco de teclado.
pub const FOCO_GROSOR: f32 = 2.0;
pub const FOCO_SEPARACION: f32 = 2.0;
/// Lo que se ve un control apagado (mientras se espera).
pub const OPACIDAD_APAGADO: f32 = 0.45;

/// Los tamanos de letra (pixeles logicos).
pub const LETRA_TITULO: f32 = 18.0;
pub const LETRA_CUERPO: f32 = 13.5;
pub const LETRA_BOTON: f32 = 14.0;
pub const LETRA_CAMPO: f32 = 15.0;
pub const LETRA_NOTA: f32 = 12.5;

/// **Los colores de un dialogo**, `0xRRGGBB` opacos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paleta {
    /// Si va oscura (la sombra pesa mas y el velo de pasar el raton es blanco).
    pub noche: bool,
    /// La tarjeta y su filete.
    pub tarjeta: u32,
    pub filete: u32,
    /// La tinta y la tenue (subtitulos, el nombre del archivo).
    pub texto: u32,
    pub tenue: u32,
    /// El texto de invitacion de un campo vacio.
    pub invitacion: u32,
    /// El fondo de un campo y su borde en reposo.
    pub campo: u32,
    pub campo_borde: u32,
    /// El fondo de una ficha (el nombre del archivo).
    pub chip: u32,
    /// El acento lleno (el boton principal, el foco, el interruptor puesto)
    /// y su tinta encima.
    pub acento: u32,
    pub sobre_acento: u32,
    /// **El foco**: el anillo de teclado, el borde del campo con el foco y la
    /// pista del interruptor puesto (su perilla es del color de la tarjeta).
    /// Es el acento salvo de noche con Aurora, donde el acento lleno no se
    /// distingue lo bastante del papel y va el `primary` claro.
    pub foco: u32,
    /// El circulo suave de detras del icono de la cabecera y el icono.
    pub halo: u32,
    pub sobre_halo: u32,
    /// Lo que fallo y lo que avisa (Bloq Mayus).
    pub error: u32,
    pub aviso: u32,
    /// Lo elegido dentro de un campo.
    pub seleccion: u32,
    /// La pista del interruptor apagado.
    pub interruptor_apagado: u32,
}

impl Paleta {
    /// **El oscuro de siempre** (el de las ventanitas de PinDesk), para
    /// cuando no esta puesto Aurora.
    pub const CLASICA: Paleta = Paleta {
        noche: true,
        tarjeta: 0x1C1D22,
        filete: 0x34353D,
        texto: 0xE4E2E6,
        tenue: 0xA3A3AB,
        invitacion: 0x8A8A93,
        campo: 0x141518,
        campo_borde: 0x6E6F7A,
        chip: 0x26272D,
        acento: 0x1A73E8,
        sobre_acento: 0xFFFFFF,
        foco: 0x4C8DF6,
        halo: 0x1D3354,
        sobre_halo: 0x8AB4F8,
        error: 0xF28B82,
        aviso: 0xE8C06A,
        seleccion: 0x264F78,
        interruptor_apagado: 0x6A6B75,
    };

    /// La de Aurora de dia o de noche.
    pub const fn de_aurora(a: &Aurora) -> Paleta {
        let e = &a.esquema;
        let c = &a.colores;
        if a.noche {
            Paleta {
                noche: true,
                tarjeta: e.surface_container,
                filete: e.outline_variant,
                texto: e.on_surface,
                tenue: e.on_surface_variant,
                invitacion: e.outline,
                campo: e.surface_container_low,
                campo_borde: e.outline,
                chip: e.surface_container_high,
                acento: aurora::ACENTO_NOCHE,
                sobre_acento: 0xFFFFFF,
                foco: e.primary,
                halo: e.primary_container,
                sobre_halo: e.primary,
                error: e.error,
                aviso: c.aviso,
                seleccion: c.seleccion,
                interruptor_apagado: e.outline,
            }
        } else {
            Paleta {
                noche: false,
                tarjeta: e.surface_container_lowest,
                filete: c.separador,
                texto: e.on_surface,
                tenue: e.on_surface_variant,
                invitacion: e.outline,
                campo: e.surface_bright,
                campo_borde: e.outline,
                chip: e.surface_container_low,
                acento: e.primary,
                sobre_acento: e.on_primary,
                foco: e.primary,
                halo: e.primary_container,
                sobre_halo: e.primary,
                error: e.error,
                aviso: c.aviso,
                seleccion: c.seleccion,
                interruptor_apagado: e.outline,
            }
        }
    }

    /// **La de ahora**: Aurora (dia o noche segun Windows) si esta puesto; si
    /// no, la clasica.
    pub fn actual() -> Paleta {
        match aurora::actual() {
            Some(a) => Paleta::de_aurora(a),
            None => Paleta::CLASICA,
        }
    }

    /// Cuanto pesa la sombra de la tarjeta (alfa de la capa mas oscura).
    pub fn sombra(&self) -> f32 {
        if self.noche { 0.42 } else { 0.16 }
    }
}

/// El estado de un control para pintarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Normal,
    Encima,
    Pulsado,
    Apagado,
}

impl Estado {
    /// El de un control segun lo que pasa con el: apagado gana a pulsado, y
    /// pulsado a encima.
    pub fn de(apagado: bool, pulsado: bool, encima: bool) -> Estado {
        if apagado {
            Estado::Apagado
        } else if pulsado {
            Estado::Pulsado
        } else if encima {
            Estado::Encima
        } else {
            Estado::Normal
        }
    }
}

/// Con que se pinta un boton.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pintura {
    pub fondo: u32,
    /// El filete (los secundarios); `None` sin filete.
    pub borde: Option<u32>,
    pub tinta: u32,
    /// Lo que se ve todo el boton (1 salvo apagado).
    pub opacidad: f32,
}

/// **Los colores de un boton**: el principal (`primario`) o el secundario,
/// en su estado.
pub fn boton(pal: &Paleta, primario: bool, estado: Estado) -> Pintura {
    let opacidad = if estado == Estado::Apagado {
        OPACIDAD_APAGADO
    } else {
        1.0
    };
    if primario {
        let fondo = match estado {
            Estado::Encima => aurora::mezclar(0xFFFFFF, 0.12, pal.acento),
            Estado::Pulsado => aurora::mezclar(0x000000, 0.14, pal.acento),
            Estado::Normal | Estado::Apagado => pal.acento,
        };
        Pintura {
            fondo,
            borde: None,
            tinta: pal.sobre_acento,
            opacidad,
        }
    } else {
        let velo = match estado {
            Estado::Encima => 0.10,
            Estado::Pulsado => 0.16,
            Estado::Normal | Estado::Apagado => 0.05,
        };
        Pintura {
            fondo: aurora::mezclar(pal.texto, velo, pal.tarjeta),
            borde: Some(pal.filete),
            tinta: pal.texto,
            opacidad,
        }
    }
}

/// El velo de pasar el raton por un boton pequeno sin fondo (el ojo de un
/// campo): la tinta sobre el campo.
pub fn velo_de_icono(pal: &Paleta, estado: Estado) -> Option<u32> {
    let alfa = match estado {
        Estado::Encima => 0.08,
        Estado::Pulsado => 0.14,
        Estado::Normal | Estado::Apagado => return None,
    };
    Some(aurora::mezclar(pal.texto, alfa, pal.campo))
}

/// **Las capas de la sombra** de una tarjeta, de fuera a dentro: cuanto
/// crece cada una sobre la tarjeta (pixeles), cuanto baja y su alfa. Es una
/// sombra suave hecha de rectangulos redondeados translucidos apilados, que
/// se acerca a un desenfoque sin pedirle uno a Direct2D. `hueco` es el sitio
/// que hay alrededor (ya escalado): ninguna capa se sale de el.
pub fn capas_de_sombra(hueco: f32, fuerza: f32) -> Vec<(f32, f32, f32)> {
    const CAPAS: usize = 10;
    let alcance = (hueco * 0.75).max(1.0);
    let bajada = hueco * 0.25;
    (0..CAPAS)
        .map(|i| {
            // De fuera (i = 0) a dentro: cada capa suma un poco; el total,
            // pegado a la tarjeta, se acerca a `fuerza`.
            let t = (i as f32 + 1.0) / CAPAS as f32;
            let crece = alcance * (1.0 - t);
            let alfa = fuerza / CAPAS as f32 * (0.4 + 1.2 * t);
            (crece, bajada * (1.0 - 0.5 * t), alfa)
        })
        .collect()
}

/// **La perilla de un interruptor** en su pista: centro y radio. `t` va de 0
/// (apagado, a la izquierda) a 1 (puesto, a la derecha), para animarlo.
pub fn perilla(pista: Caja, t: f32) -> ((f32, f32), f32) {
    let t = t.clamp(0.0, 1.0);
    let aire = pista.alto * 0.18;
    // Apagada la perilla es algo mas pequena, como en Windows 11.
    let radio = pista.alto / 2.0 - aire - (1.0 - t) * pista.alto * 0.06;
    let izquierda = pista.x + pista.alto / 2.0;
    let derecha = pista.derecha() - pista.alto / 2.0;
    let x = izquierda + (derecha - izquierda) * t;
    ((x, pista.y + pista.alto / 2.0), radio)
}

/// **Un arco** como polilinea: `pasos + 1` puntos desde el angulo `desde`
/// barriendo `barrido` (radianes, en el sentido de las agujas del reloj en
/// pantalla). Para el circulito de «Abriendo…».
pub fn arco(
    centro: (f32, f32),
    radio: f32,
    desde: f32,
    barrido: f32,
    pasos: usize,
) -> Vec<(f32, f32)> {
    let pasos = pasos.max(1);
    (0..=pasos)
        .map(|i| {
            let a = desde + barrido * i as f32 / pasos as f32;
            (centro.0 + radio * a.cos(), centro.1 + radio * a.sin())
        })
        .collect()
}

/// **El contorno de un rectangulo redondeado** como polilinea cerrada (el
/// ultimo punto repite el primero): para trazar un anillo de foco o un
/// borde encima de lo que haya, que `pindesk-render` solo rellena los
/// redondeados. `pasos` por esquina.
pub fn contorno_redondeado(c: Caja, radio: f32, pasos: usize) -> Vec<(f32, f32)> {
    use std::f32::consts::{FRAC_PI_2, PI};
    let r = radio.clamp(0.0, c.ancho.min(c.alto) / 2.0);
    let pasos = pasos.max(1);
    // Las cuatro esquinas, en el sentido de las agujas del reloj desde la
    // de arriba a la derecha.
    let esquinas = [
        ((c.derecha() - r, c.y + r), -FRAC_PI_2),
        ((c.derecha() - r, c.abajo() - r), 0.0),
        ((c.x + r, c.abajo() - r), FRAC_PI_2),
        ((c.x + r, c.y + r), PI),
    ];
    let mut v = Vec::with_capacity(4 * (pasos + 1) + 1);
    for (centro, desde) in esquinas {
        v.extend(arco(centro, r, desde, FRAC_PI_2, pasos));
    }
    if let Some(&primero) = v.first() {
        v.push(primero);
    }
    v
}

/// **El giro del circulito de espera** a los `ms` de empezar: donde empieza
/// el arco y cuanto barre (crece y mengua mientras gira, como el de
/// Windows 11).
///
/// Sin animaciones ([`crate::giro::quieto`]) se pinta quieto: tres cuartos de
/// anillo desde arriba, como el `CircularProgressIndicator(progress = 0.75)`
/// del movil.
pub fn giro_de_espera_con(ms: u128, quieto: bool) -> (f32, f32) {
    if quieto {
        use std::f32::consts::{FRAC_PI_2, TAU};
        return (-FRAC_PI_2, TAU * 0.75);
    }
    giro_de_espera(ms)
}

/// [`giro_de_espera_con`] girando.
pub fn giro_de_espera(ms: u128) -> (f32, f32) {
    use std::f32::consts::TAU;
    let vuelta = (ms % 900) as f32 / 900.0;
    let latido = (ms % 1800) as f32 / 1800.0;
    let barrido = TAU * (0.18 + 0.52 * (0.5 - 0.5 * (latido * TAU).cos()));
    (vuelta * TAU, barrido)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn todas() -> [(&'static str, Paleta); 3] {
        [
            ("clasica", Paleta::CLASICA),
            ("aurora dia", Paleta::de_aurora(&aurora::DIA)),
            ("aurora noche", Paleta::de_aurora(&aurora::NOCHE)),
        ]
    }

    #[test]
    fn todo_texto_se_lee_y_todo_borde_se_ve_en_las_tres_paletas() {
        for (nombre, p) in todas() {
            let par = |que: &str, a: u32, b: u32, min: f64| {
                let c = aurora::contraste(a, b);
                assert!(c >= min, "{nombre}: {que} da {c:.2}:1 (minimo {min})");
            };
            par("texto/tarjeta", p.texto, p.tarjeta, 4.5);
            par("tenue/tarjeta", p.tenue, p.tarjeta, 4.5);
            par("texto/campo", p.texto, p.campo, 4.5);
            par("invitacion/campo", p.invitacion, p.campo, 4.5);
            par("tenue/ficha", p.tenue, p.chip, 4.5);
            par("tinta/acento", p.sobre_acento, p.acento, 4.5);
            par("error/tarjeta", p.error, p.tarjeta, 4.5);
            par("aviso/tarjeta", p.aviso, p.tarjeta, 4.5);
            par("borde del campo", p.campo_borde, p.campo, 3.0);
            par("foco/tarjeta", p.foco, p.tarjeta, 3.0);
            par("foco/campo", p.foco, p.campo, 3.0);
            par("perilla/pista puesta", p.tarjeta, p.foco, 3.0);
            par("icono/halo", p.sobre_halo, p.halo, 3.0);
            par("interruptor apagado", p.interruptor_apagado, p.tarjeta, 3.0);
        }
    }

    #[test]
    fn los_estados_del_boton_se_distinguen_y_apagado_se_atenua() {
        for (_, p) in todas() {
            for primario in [true, false] {
                let n = boton(&p, primario, Estado::Normal);
                let e = boton(&p, primario, Estado::Encima);
                let x = boton(&p, primario, Estado::Pulsado);
                let a = boton(&p, primario, Estado::Apagado);
                assert_ne!(n.fondo, e.fondo);
                assert_ne!(e.fondo, x.fondo);
                assert_ne!(n.fondo, x.fondo);
                assert_eq!(n.opacidad, 1.0);
                assert!(a.opacidad < 0.5);
                assert_eq!(primario, n.borde.is_none());
            }
        }
        assert_eq!(Estado::de(true, true, true), Estado::Apagado);
        assert_eq!(Estado::de(false, true, true), Estado::Pulsado);
        assert_eq!(Estado::de(false, false, true), Estado::Encima);
        assert_eq!(Estado::de(false, false, false), Estado::Normal);
    }

    #[test]
    fn la_sombra_no_se_sale_de_su_hueco_y_pesa_mas_pegada() {
        let capas = capas_de_sombra(24.0, 0.4);
        assert_eq!(capas.len(), 10);
        for (crece, baja, alfa) in &capas {
            assert!(crece + baja <= 24.0 + 1e-3);
            assert!(*alfa > 0.0);
        }
        assert!(capas.first().unwrap().0 > capas.last().unwrap().0);
        assert!(capas.first().unwrap().2 < capas.last().unwrap().2);
    }

    #[test]
    fn la_perilla_va_de_un_lado_al_otro_sin_salirse_de_la_pista() {
        let pista = Caja::nueva(10.0, 0.0, 40.0, 20.0);
        let ((x0, y0), r0) = perilla(pista, 0.0);
        let ((x1, _), r1) = perilla(pista, 1.0);
        assert_eq!(y0, 10.0);
        assert!(x0 < x1);
        assert!(r1 > r0);
        assert!(x0 - r0 >= pista.x && x1 + r1 <= pista.derecha());
        assert_eq!(perilla(pista, 7.0), perilla(pista, 1.0));
    }

    #[test]
    fn el_arco_tiene_sus_puntos_en_el_radio() {
        let v = arco((5.0, 5.0), 10.0, 0.0, std::f32::consts::PI, 8);
        assert_eq!(v.len(), 9);
        assert!((v[0].0 - 15.0).abs() < 1e-4);
        assert!((v[8].0 + 5.0).abs() < 1e-3);
        for (x, y) in v {
            assert!((((x - 5.0).powi(2) + (y - 5.0).powi(2)).sqrt() - 10.0).abs() < 1e-3);
        }
        // Sin animaciones, quieto: el mismo arco a cualquier hora.
        assert_eq!(giro_de_espera_con(0, true), giro_de_espera_con(450, true));
        assert_eq!(giro_de_espera_con(450, false), giro_de_espera(450));
        let (_, b) = giro_de_espera(0);
        let (_, b2) = giro_de_espera(900);
        assert!(b > 0.0 && b2 > b, "el arco crece y mengua");
    }

    #[test]
    fn el_contorno_redondeado_se_cierra_y_no_se_sale() {
        let c = Caja::nueva(0.0, 0.0, 100.0, 40.0);
        let v = contorno_redondeado(c, 10.0, 6);
        assert_eq!(v.len(), 4 * 7 + 1);
        assert_eq!(v.first(), v.last());
        for (x, y) in &v {
            assert!(*x >= -1e-3 && *x <= 100.001 && *y >= -1e-3 && *y <= 40.001);
        }
        // Un radio de mas se queda en la mitad del lado corto.
        let v = contorno_redondeado(c, 99.0, 4);
        assert!(v.iter().all(|(x, _)| *x >= -1e-3));
    }

    #[test]
    fn la_caja_crece_y_contiene() {
        let c = Caja::nueva(10.0, 10.0, 20.0, 10.0);
        assert!(c.contiene((10.0, 20.0)));
        assert!(!c.contiene((31.0, 15.0)));
        assert_eq!(c.crecer(2.0), Caja::nueva(8.0, 8.0, 24.0, 14.0));
        assert_eq!(c.centro(), (20.0, 15.0));
        assert_eq!(c.mover(1.0, -1.0).x, 11.0);
    }
}
