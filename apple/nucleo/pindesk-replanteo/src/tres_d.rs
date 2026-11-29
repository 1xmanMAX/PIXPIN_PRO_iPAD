//! **Los puntos en 3D** (Android 0.256, `VistaEnTresD.kt`; el usuario:
//! «ver las alturas, que punto esta mas alto o mas bajo»): una camara de
//! orbita alrededor del centro de los puntos y una perspectiva suave, con
//! el norte arriba al mirar desde el cenit. Lo pinta la ventana con lineas
//! y circulos de Direct2D; aqui, solo las cuentas.
//!
//! - Las coordenadas van **relativas al centro** ([`Escena`]), y la cota
//!   por la exageracion vertical.
//! - [`Camara::giro`]: alrededor de la vertical (0: se mira al norte);
//!   [`Camara::inclinacion`]: 0 de canto, π/2 desde el cenit.
//! - La perspectiva es la de un ojo a [`DISTANCIA`] radios del centro.
//!
//! Y la rampa de colores de las cotas ([`color_de_cota`]): del azul (lo mas
//! bajo) al rojo (lo mas alto), como en un mapa de alturas.

use std::f64::consts::FRAC_PI_2;

use crate::cuentas;
use crate::puntos::Punto;

/// Lo lejos que esta el ojo, en radios de la escena.
pub const DISTANCIA: f64 = 3.2;
/// Lo que ocupa la escena con zoom 1: esta fraccion del lado menor.
pub const OCUPA: f64 = 0.42;
const GIRO_POR_PIXEL: f64 = 0.008;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camara {
    pub giro: f64,
    pub inclinacion: f64,
    pub zoom: f64,
    pub pan_x: f32,
    pub pan_y: f32,
}

impl Default for Camara {
    fn default() -> Self {
        Camara {
            giro: (-30f64).to_radians(),
            inclinacion: 35f64.to_radians(),
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        }
    }
}

impl Camara {
    /// Girada `dx`, `dy` pixeles al arrastrar.
    pub fn girada(&self, dx: f32, dy: f32) -> Camara {
        Camara {
            giro: self.giro - f64::from(dx) * GIRO_POR_PIXEL,
            inclinacion: (self.inclinacion + f64::from(dy) * GIRO_POR_PIXEL)
                .clamp(-0.15, FRAC_PI_2),
            ..*self
        }
    }

    pub fn acercada(&self, factor: f64) -> Camara {
        Camara {
            zoom: (self.zoom * factor).clamp(0.05, 200.0),
            ..*self
        }
    }

    pub fn movida(&self, dx: f32, dy: f32) -> Camara {
        Camara {
            pan_x: self.pan_x + dx,
            pan_y: self.pan_y + dy,
            ..*self
        }
    }
}

/// Un punto en la pantalla: donde, lo hondo que queda (mas, mas lejos) y su
/// escala por la perspectiva (1 en el centro).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnPantalla {
    pub x: f32,
    pub y: f32,
    pub hondo: f64,
    pub escala: f64,
}

/// **La escena**: el centro de los puntos y su caja. Los puntos sin cota
/// se ponen en la cota mas baja.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Escena {
    pub z_min: f64,
    pub z_max: f64,
    pub e0: f64,
    pub e1: f64,
    pub n0: f64,
    pub n1: f64,
}

impl Escena {
    pub fn de(puntos: &[Punto]) -> Escena {
        let cotas = puntos.iter().filter_map(|p| p.cota);
        let (z_min, z_max) = cotas.fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let (z_min, z_max) = if z_min > z_max {
            (0.0, 0.0)
        } else {
            (z_min, z_max)
        };
        let mut e = Escena {
            z_min,
            z_max,
            e0: 0.0,
            e1: 0.0,
            n0: 0.0,
            n1: 0.0,
        };
        if let Some(p) = puntos.first() {
            (e.e0, e.e1, e.n0, e.n1) = (p.este, p.este, p.norte, p.norte);
            for p in puntos {
                e.e0 = e.e0.min(p.este);
                e.e1 = e.e1.max(p.este);
                e.n0 = e.n0.min(p.norte);
                e.n1 = e.n1.max(p.norte);
            }
        }
        e
    }

    pub fn centro(&self) -> (f64, f64, f64) {
        (
            (self.e0 + self.e1) / 2.0,
            (self.n0 + self.n1) / 2.0,
            (self.z_min + self.z_max) / 2.0,
        )
    }

    /// El radio con la exageracion: lo que se encuadra.
    pub fn radio(&self, exageracion: f64) -> f64 {
        ((self.e1 - self.e0).hypot(self.n1 - self.n0) / 2.0)
            .max((self.z_max - self.z_min) * exageracion / 2.0)
            .max(1e-3)
    }

    /// (este, norte, cota) relativos al centro, con la cota exagerada.
    pub fn relativo(&self, este: f64, norte: f64, cota: Option<f64>, exageracion: f64) -> [f64; 3] {
        let (ce, cn, cz) = self.centro();
        [
            este - ce,
            norte - cn,
            (cota.unwrap_or(self.z_min) - cz) * exageracion,
        ]
    }

    pub fn relativo_de(&self, p: &Punto, exageracion: f64) -> [f64; 3] {
        self.relativo(p.este, p.norte, p.cota, exageracion)
    }
}

/// **Proyecta** (x este, y norte, z cota), relativos al centro, con la
/// camara `c` en un lienzo de `ancho` × `alto` y una escena de `radio`.
pub fn proyectar(v: [f64; 3], c: &Camara, ancho: f32, alto: f32, radio: f64) -> EnPantalla {
    let [x, y, z] = v;
    let (sg, cg) = c.giro.sin_cos();
    let (si, ci) = c.inclinacion.sin_cos();
    let xr = x * cg - y * sg;
    let yr = x * sg + y * cg;
    let sube = z * ci + yr * si;
    let hondo = yr * ci - z * si;
    let ojo = DISTANCIA * radio;
    let f = ojo / (ojo + hondo.max(-0.8 * ojo));
    let base = f64::from(ancho.min(alto)) * OCUPA / radio * c.zoom;
    EnPantalla {
        x: ancho / 2.0 + c.pan_x + (xr * base * f) as f32,
        y: alto / 2.0 + c.pan_y - (sube * base * f) as f32,
        hondo,
        escala: f,
    }
}

/// **La malla del suelo**: el paso y las lineas (`[x0, y0, x1, y1]`,
/// relativas al centro) de una cuadricula que cubre la planta, con unas
/// `lineas` por lado.
pub fn malla_del_suelo(e: &Escena, lineas: usize) -> (f64, Vec<[f64; 4]>) {
    let lado = (e.e1 - e.e0).max(e.n1 - e.n0).max(1e-3);
    let paso = cuentas::paso_de_malla(lado / lineas.max(1) as f64);
    let (ce, cn, _) = e.centro();
    let x0 = ((e.e0 - ce) / paso).floor() * paso;
    let x1 = ((e.e1 - ce) / paso).ceil() * paso;
    let y0 = ((e.n0 - cn) / paso).floor() * paso;
    let y1 = ((e.n1 - cn) / paso).ceil() * paso;
    let mut salida = Vec::new();
    let mut x = x0;
    while x <= x1 + 1e-9 && salida.len() < 400 {
        salida.push([x, y0, x, y1]);
        x += paso;
    }
    let mut y = y0;
    while y <= y1 + 1e-9 && salida.len() < 800 {
        salida.push([x0, y, x1, y]);
        y += paso;
    }
    (paso, salida)
}

const PARADAS: [u32; 5] = [0x2C7BB6, 0x00A6CA, 0x7BC77E, 0xF9D057, 0xD7191C];

/// Donde cae `z` entre `z_min` y `z_max` (0..1; sin rango, el medio).
pub fn t_de_cota(z: f64, z_min: f64, z_max: f64) -> f64 {
    if z_max - z_min < 1e-12 {
        0.5
    } else {
        ((z - z_min) / (z_max - z_min)).clamp(0.0, 1.0)
    }
}

/// El color RGB de `t` (0..1) en la rampa.
pub fn color_de_rampa(t: f64) -> u32 {
    let u = t.clamp(0.0, 1.0) * (PARADAS.len() - 1) as f64;
    let i = (u as usize).min(PARADAS.len() - 2);
    let f = u - i as f64;
    let (a, b) = (PARADAS[i], PARADAS[i + 1]);
    let canal = |s: u32| {
        let va = f64::from((a >> s) & 0xFF);
        let vb = f64::from((b >> s) & 0xFF);
        ((va * (1.0 - f) + vb * f) as u32).min(255) << s
    };
    canal(16) | canal(8) | canal(0)
}

/// El color RGB de una cota en la rampa.
pub fn color_de_cota(z: f64, z_min: f64, z_max: f64) -> u32 {
    color_de_rampa(t_de_cota(z, z_min, z_max))
}

#[cfg(test)]
mod pruebas {
    //! `VisorDePuntosCuentasTest.kt` (el 3D).
    use super::*;
    use crate::reglas::pruebas::p;
    use std::f64::consts::PI;

    fn cam(giro: f64, inclinacion: f64) -> Camara {
        Camara {
            giro,
            inclinacion,
            ..Camara::default()
        }
    }

    #[test]
    fn desde_el_cenit_el_norte_va_arriba_y_el_este_a_la_derecha() {
        let c = cam(0.0, PI / 2.0);
        let centro = proyectar([0.0, 0.0, 0.0], &c, 1000.0, 1000.0, 10.0);
        let norte = proyectar([0.0, 5.0, 0.0], &c, 1000.0, 1000.0, 10.0);
        let este = proyectar([5.0, 0.0, 0.0], &c, 1000.0, 1000.0, 10.0);
        assert!((centro.x - 500.0).abs() < 1e-3 && (centro.y - 500.0).abs() < 1e-3);
        assert!(norte.y < centro.y, "el norte, arriba");
        assert!((norte.x - centro.x).abs() < 1e-3);
        assert!(este.x > centro.x, "el este, a la derecha");
        let alto = proyectar([0.0, 0.0, 3.0], &c, 1000.0, 1000.0, 10.0);
        assert!(alto.hondo < centro.hondo && alto.escala > centro.escala);
    }

    #[test]
    fn de_canto_lo_alto_sube_y_lo_del_norte_queda_detras() {
        let c = cam(0.0, 0.0);
        let o = proyectar([0.0, 0.0, 0.0], &c, 800.0, 600.0, 10.0);
        let arriba = proyectar([0.0, 0.0, 4.0], &c, 800.0, 600.0, 10.0);
        let norte = proyectar([0.0, 4.0, 0.0], &c, 800.0, 600.0, 10.0);
        let sur = proyectar([0.0, -4.0, 0.0], &c, 800.0, 600.0, 10.0);
        assert!(arriba.y < o.y);
        assert!((o.y - norte.y).abs() < 1e-3);
        assert!(norte.hondo > sur.hondo);
        assert!(norte.escala < sur.escala, "lo lejano, mas pequeño");
    }

    #[test]
    fn girar_un_cuarto_de_vuelta_lleva_el_este_a_donde_estaba_el_norte() {
        let este = proyectar(
            [5.0, 0.0, 0.0],
            &cam(PI / 2.0, PI / 2.0),
            1000.0,
            1000.0,
            10.0,
        );
        let c0 = cam(0.0, PI / 2.0);
        let norte = proyectar([0.0, 5.0, 0.0], &c0, 1000.0, 1000.0, 10.0);
        assert!((norte.x - este.x).abs() < 1e-2 && (norte.y - este.y).abs() < 1e-2);
        assert!((c0.girada(0.0, 5000.0).inclinacion - PI / 2.0).abs() < 1e-12);
    }

    #[test]
    fn la_escena_va_relativa_al_centro_con_la_cota_exagerada_y_su_malla_cubre_la_planta() {
        let ps = [
            p("1", 500000.0, 8000000.0, Some(100.0), ""),
            p("2", 500010.0, 8000010.0, Some(102.0), ""),
        ];
        let e = Escena::de(&ps);
        let r = e.relativo_de(&ps[1], 5.0);
        assert!(
            (r[0] - 5.0).abs() < 1e-9 && (r[1] - 5.0).abs() < 1e-9 && (r[2] - 5.0).abs() < 1e-9
        );
        let (paso, lineas) = malla_del_suelo(&e, 8);
        assert!(paso > 0.0 && lineas.len() >= 4);
        assert_eq!(color_de_cota(100.0, 100.0, 102.0), 0x2C7BB6);
        assert_eq!(color_de_cota(102.0, 100.0, 102.0), 0xD7191C);
    }
}
