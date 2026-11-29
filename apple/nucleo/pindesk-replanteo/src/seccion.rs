//! **El perfil de los puntos por una seccion vertical** (Android 0.256,
//! `SeccionDelPerfil.kt`; el usuario: «ver las cotas: que punto esta mas
//! alto o mas bajo y cuanto»).
//!
//! La seccion es un plano vertical que pasa por un centro (este, norte) con
//! un azimut (0..360, desde el norte en el sentido de las agujas): o un
//! tramo de largo fijo, trazado en la planta con dos clics o arrastrando
//! ([`entre`]), o un plano que gira alrededor del centro, sin largo, para
//! ver el perfil desde cualquier direccion. Cada punto con cota se proyecta
//! en ella: su **distancia** a lo largo (desde el principio del tramo o,
//! sin largo, desde el primero) y su **desplazamiento** a un lado (+ a la
//! derecha). Con una banda solo entran los que quedan a menos de su mitad.

use crate::cuentas;
use crate::puntos::Punto;

/// Una seccion: su centro, su azimut en grados y, si es un tramo, su largo
/// en metros (`None`: sin fin, el plano que gira).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seccion {
    pub centro_e: f64,
    pub centro_n: f64,
    pub azimut: f64,
    pub largo: Option<f64>,
}

impl Seccion {
    pub fn nueva(centro_e: f64, centro_n: f64, azimut: f64) -> Seccion {
        Seccion {
            centro_e,
            centro_n,
            azimut,
            largo: None,
        }
    }

    /// La direccion (este, norte).
    pub fn dir(&self) -> (f64, f64) {
        let r = self.azimut.to_radians();
        (r.sin(), r.cos())
    }

    /// La misma girada a `azimut` grados alrededor de su centro.
    pub fn girada(&self, azimut: f64) -> Seccion {
        Seccion {
            azimut: cuentas::normal(azimut),
            ..*self
        }
    }

    /// Los dos extremos en la planta: los del tramo o, sin largo, a `mitad`
    /// metros del centro. `[e0, n0, e1, n1]`.
    pub fn extremos(&self, mitad: f64) -> [f64; 4] {
        let m = self.largo.map_or(mitad, |l| l / 2.0);
        let (de, dn) = self.dir();
        [
            self.centro_e - de * m,
            self.centro_n - dn * m,
            self.centro_e + de * m,
            self.centro_n + dn * m,
        ]
    }
}

/// Un punto en la seccion.
#[derive(Debug, Clone, PartialEq)]
pub struct Proyectado {
    pub punto: Punto,
    pub distancia: f64,
    pub desplazamiento: f64,
}

impl Proyectado {
    pub fn cota(&self) -> f64 {
        self.punto.cota.unwrap_or(0.0)
    }
}

/// La estacion (a lo largo, desde el centro) y el desplazamiento (+ a la
/// derecha) de (`este`, `norte`) en `s`.
pub fn en_la_seccion(este: f64, norte: f64, s: &Seccion) -> (f64, f64) {
    let (de, dn) = (este - s.centro_e, norte - s.centro_n);
    let (ue, un) = s.dir();
    (de * ue + dn * un, de * un - dn * ue)
}

/// **Los puntos con cota proyectados en `s`**, por distancia. `banda`: el
/// ancho total en metros (`None`: todos).
pub fn proyectar(puntos: &[Punto], s: &Seccion, banda: Option<f64>) -> Vec<Proyectado> {
    let mitad_banda = banda.map(|b| b / 2.0);
    let mitad_largo = s.largo.map(|l| l / 2.0);
    let mut dentro = Vec::new();
    for p in puntos.iter().filter(|p| p.cota.is_some()) {
        let (a, d) = en_la_seccion(p.este, p.norte, s);
        if mitad_banda.is_some_and(|m| d.abs() > m + 1e-9) {
            continue;
        }
        if mitad_largo.is_some_and(|m| a.abs() > m + 1e-9) {
            continue;
        }
        dentro.push((p, a, d));
    }
    let origen = match mitad_largo {
        Some(m) => -m,
        None => dentro.iter().map(|x| x.1).fold(f64::INFINITY, f64::min),
    };
    let origen = if origen.is_finite() { origen } else { 0.0 };
    let mut v: Vec<Proyectado> = dentro
        .into_iter()
        .map(|(p, a, d)| Proyectado {
            punto: p.clone(),
            distancia: a - origen,
            desplazamiento: d,
        })
        .collect();
    v.sort_by(|a, b| a.distancia.total_cmp(&b.distancia));
    v
}

/// La seccion del tramo de (e0, n0) a (e1, n1).
pub fn entre(e0: f64, n0: f64, e1: f64, n1: f64) -> Seccion {
    Seccion {
        centro_e: (e0 + e1) / 2.0,
        centro_n: (n0 + n1) / 2.0,
        azimut: cuentas::azimut(n1 - n0, e1 - e0),
        largo: Some((e1 - e0).hypot(n1 - n0)),
    }
}

/// El azimut (el norte arriba) de un clic en (`dx`, `dy`) pixeles desde el
/// centro de la rueda.
pub fn azimut_de_la_rueda(dx: f32, dy: f32) -> f64 {
    cuentas::azimut(-f64::from(dy), f64::from(dx))
}

/// Las bandas que se pueden elegir (metros; `None`: todos los puntos).
pub const BANDAS: [Option<f64>; 7] = [
    None,
    Some(1.0),
    Some(2.0),
    Some(5.0),
    Some(10.0),
    Some(20.0),
    Some(50.0),
];

/// Las exageraciones verticales del 3D y del perfil.
pub const EXAGERACIONES: [f64; 4] = [1.0, 2.0, 5.0, 10.0];

/// La exageracion que sigue a `v` (la ficha «×5» pasa a la siguiente).
pub fn siguiente_exageracion(v: f64) -> f64 {
    EXAGERACIONES
        .iter()
        .copied()
        .find(|&e| e > v + 1e-9)
        .unwrap_or(EXAGERACIONES[0])
}

/// **El encuadre del dibujo del perfil**: la distancia en horizontal y la
/// cota en vertical, con la exageracion. Los margenes dejan sitio a los
/// ejes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encuadre {
    pub ancho: f32,
    pub alto: f32,
    pub izquierda: f32,
    pub derecha: f32,
    pub arriba: f32,
    pub abajo: f32,
    /// Pixeles por metro en horizontal.
    pub escala: f64,
    pub exageracion: f64,
    pub d0: f64,
    pub z0: f64,
}

impl Default for Encuadre {
    fn default() -> Self {
        Encuadre {
            ancho: 0.0,
            alto: 0.0,
            izquierda: 56.0,
            derecha: 16.0,
            arriba: 16.0,
            abajo: 28.0,
            escala: 1.0,
            exageracion: 1.0,
            d0: 0.0,
            z0: 0.0,
        }
    }
}

impl Encuadre {
    pub fn x(&self, distancia: f64) -> f32 {
        (f64::from(self.izquierda) + (distancia - self.d0) * self.escala) as f32
    }

    pub fn y(&self, cota: f64) -> f32 {
        (f64::from(self.alto - self.abajo) - (cota - self.z0) * self.escala * self.exageracion)
            as f32
    }

    pub fn distancia_de(&self, x: f32) -> f64 {
        self.d0 + f64::from(x - self.izquierda) / self.escala
    }

    pub fn cota_de(&self, y: f32) -> f64 {
        self.z0 + f64::from(self.alto - self.abajo - y) / (self.escala * self.exageracion)
    }

    /// Todo `ps` a la vista, centrado, con algo de aire.
    pub fn encuadrar(&mut self, ps: &[Proyectado], exageracion: f64) {
        self.exageracion = exageracion;
        if ps.is_empty() || self.ancho <= 0.0 || self.alto <= 0.0 {
            return;
        }
        let d_min = ps.iter().map(|p| p.distancia).fold(f64::MAX, f64::min);
        let d_max = ps.iter().map(|p| p.distancia).fold(f64::MIN, f64::max);
        let z_min = ps.iter().map(Proyectado::cota).fold(f64::MAX, f64::min);
        let z_max = ps.iter().map(Proyectado::cota).fold(f64::MIN, f64::max);
        let util_w = f64::from(self.ancho - self.izquierda - self.derecha);
        let util_h = f64::from(self.alto - self.arriba - self.abajo);
        let w = util_w.max(20.0) * 0.92;
        let h = util_h.max(20.0) * 0.86;
        let dd = (d_max - d_min).max(1e-3);
        let dz = (z_max - z_min).max(1e-3);
        self.escala = (w / dd).min(h / (dz * exageracion)).max(1e-6);
        self.d0 = (d_min + d_max) / 2.0 - util_w / 2.0 / self.escala;
        self.z0 = (z_min + z_max) / 2.0 - util_h / 2.0 / (self.escala * exageracion);
    }

    /// Acerca `factor` veces dejando quieto el sitio (`fx`, `fy`).
    pub fn acercar(&mut self, factor: f32, fx: f32, fy: f32) {
        let (d, z) = (self.distancia_de(fx), self.cota_de(fy));
        self.escala = (self.escala * f64::from(factor)).clamp(1e-6, 1e6);
        self.d0 += d - self.distancia_de(fx);
        self.z0 += z - self.cota_de(fy);
    }

    pub fn mover(&mut self, dx: f32, dy: f32) {
        self.d0 -= f64::from(dx) / self.escala;
        self.z0 += f64::from(dy) / (self.escala * self.exageracion);
    }

    /// El de `ps` mas cercano a (`px`, `py`), a menos de `radio` pixeles.
    pub fn cercano<'a>(
        &self,
        ps: &'a [Proyectado],
        px: f32,
        py: f32,
        radio: f32,
    ) -> Option<&'a Proyectado> {
        let d = |p: &Proyectado| (self.x(p.distancia) - px).hypot(self.y(p.cota()) - py);
        ps.iter()
            .min_by(|a, b| d(a).total_cmp(&d(b)))
            .filter(|p| d(p) <= radio)
    }
}

#[cfg(test)]
mod pruebas {
    //! `VisorDePuntosCuentasTest.kt` (el perfil).
    use super::*;
    use crate::reglas::pruebas::p;

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn la_distancia_y_el_desplazamiento_por_un_azimut_desde_un_centro() {
        let s = Seccion::nueva(100.0, 200.0, 90.0);
        let a = en_la_seccion(103.0, 200.0, &s);
        assert!(cerca(a.0, 3.0) && cerca(a.1, 0.0));
        let b = en_la_seccion(100.0, 202.0, &s);
        assert!(cerca(b.0, 0.0) && cerca(b.1, -2.0));
        assert!(cerca(en_la_seccion(100.0, 202.0, &s.girada(0.0)).0, 2.0));
        let d = en_la_seccion(101.0, 201.0, &s.girada(45.0));
        assert!(cerca(d.0, 2f64.sqrt()) && cerca(d.1, 0.0));
        assert!(cerca(azimut_de_la_rueda(10.0, 0.0), 90.0));
        assert!(cerca(azimut_de_la_rueda(0.0, 10.0), 180.0));
    }

    #[test]
    fn la_banda_filtra_y_la_distancia_cuenta_desde_el_primero_o_el_principio() {
        let ps = [
            p("A", 0.0, 0.0, Some(10.0), ""),
            p("B", 5.0, 0.4, Some(11.0), ""),
            p("C", 10.0, -3.0, Some(12.0), ""),
            p("SinZ", 7.0, 0.0, None, ""),
            p("D", -4.0, 0.1, Some(9.0), ""),
        ];
        let nombres =
            |v: &[Proyectado]| v.iter().map(|x| x.punto.nombre.clone()).collect::<Vec<_>>();
        let s = Seccion::nueva(0.0, 0.0, 90.0);
        let todos = proyectar(&ps, &s, None);
        assert_eq!(nombres(&todos), ["D", "A", "B", "C"]);
        assert!(cerca(todos[0].distancia, 0.0) && cerca(todos[3].distancia, 14.0));
        assert_eq!(nombres(&proyectar(&ps, &s, Some(1.0))), ["D", "A", "B"]);
        let tramo = entre(0.0, 0.0, 10.0, 0.0);
        assert!(cerca(tramo.azimut, 90.0) && cerca(tramo.largo.unwrap(), 10.0));
        let en = proyectar(&ps, &tramo, Some(1.0));
        assert_eq!(nombres(&en), ["A", "B"]);
        assert!(cerca(en[1].distancia, 5.0));
        assert_eq!(siguiente_exageracion(2.0), 5.0);
        assert_eq!(siguiente_exageracion(10.0), 1.0);
    }

    #[test]
    fn el_encuadre_del_perfil_aplica_la_exageracion_y_vuelve_de_la_pantalla() {
        let mut enc = Encuadre {
            ancho: 1000.0,
            alto: 600.0,
            ..Encuadre::default()
        };
        let ps = proyectar(
            &[
                p("A", 0.0, 0.0, Some(10.0), ""),
                p("B", 100.0, 0.0, Some(12.0), ""),
            ],
            &Seccion::nueva(0.0, 0.0, 90.0),
            None,
        );
        enc.encuadrar(&ps, 5.0);
        assert_eq!(enc.exageracion, 5.0);
        let (y0, y1) = (enc.y(10.0), enc.y(12.0));
        let (x0, x1) = (enc.x(0.0), enc.x(100.0));
        assert!(((x1 - x0) / 100.0 * 2.0 * 5.0 - (y0 - y1)).abs() < 1e-2);
        assert!((enc.distancia_de(enc.x(50.0)) - 50.0).abs() < 1e-6);
        assert!((enc.cota_de(enc.y(11.0)) - 11.0).abs() < 1e-6);
        assert_eq!(
            enc.cercano(&ps, x1 + 3.0, y1 - 3.0, 10.0)
                .map(|p| p.punto.nombre.as_str()),
            Some("B")
        );
    }
}
