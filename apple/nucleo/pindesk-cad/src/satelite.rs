//! **El fondo de satelite bajo el plano** (Android 0.256+, `PintorDePlano` y
//! `planos/satelite/MandosDelSatelite.kt`; el usuario: «ver cada coordenada
//! con la vista del satelite de fondo, apagable»).
//!
//! Lo comun con el visor de puntos de la app:
//!
//! - las cuentas (que teselas, a que nivel, su malla en la UTM del plano):
//!   `pindesk_geom::civil::teselas`;
//! - las descargas y la cache: las da la app con [`Teselas`] (la suya,
//!   `satelite::Capa`, con WinHTTP y la cache del disco), que devuelve las
//!   [`Pieza`]s de cada vista.
//!
//! Lo de aqui: el boton, el estado (puesto, el velo; en los ajustes del
//! plano, que viajan con el), el sistema (como Android: el del GEODATA o el
//! elegido en el menu y, si no hay ninguno, UTM 19S WGS84; ninguno si se
//! quito a proposito), el aviso de unas coordenadas locales y el pie con el
//! sistema, el velo, el aviso sin red y **siempre la atribucion** de la
//! fuente. Las teselas van en la tarjeta con el plano
//! ([`crate::gpu_orto::Satelite`]), en triangulos como en Android: sin
//! rendijas entre ellas.

use std::sync::Arc;
use std::time::{Duration, Instant};

use pindesk_codec::imagen::ImagenRgba;
use pindesk_geom::civil::Sistema;
use pindesk_geom::civil::sistema::metros_por_unidad;
use pindesk_geom::civil::teselas::{self, Motivo};
use serde_json::{Value, json};

use crate::convertir::rgba;
use crate::modelo::{Constructor, Modelo};
use crate::texto::Textos;
use crate::ventana_civil::EstadoCivil;

/// Cuanto oscurece el velo (encima de la foto, debajo del dibujo).
pub const VELO: f32 = 0.38;
/// La clave en los ajustes del plano.
pub(crate) const CLAVE: &str = "satelite";
/// Cada cuanto se vuelve a probar sin red.
pub(crate) const REINTENTO: Duration = Duration::from_secs(15);

/// **Lo que se ve de una vista**: `ancho` × `alto` pixeles con
/// `metros_por_pixel`; `a_geo` da la latitud y longitud de un pixel y
/// `a_plano` las coordenadas del plano de una latitud y longitud; `clave`
/// cambia si cambia el sistema (las mallas se rehacen).
pub struct Vista<'a> {
    pub ancho: u32,
    pub alto: u32,
    pub metros_por_pixel: f64,
    pub clave: String,
    pub a_geo: &'a dyn Fn(f64, f64) -> Option<[f64; 2]>,
    pub a_plano: &'a dyn Fn(f64, f64) -> Option<[f64; 2]>,
}

/// **Una tesela para pintar**: su malla de `(n+1)²` puntos en coordenadas
/// del plano (por filas, desde arriba a la izquierda) y la imagen que va en
/// ella: la suya o, mientras llega, la de un nivel mas grueso (`de`, su
/// clave), recortada a `fuente` (x, y, ancho, alto, en fraccion de la
/// imagen).
#[derive(Clone)]
pub struct Pieza {
    pub clave: String,
    pub de: String,
    pub imagen: Arc<ImagenRgba>,
    pub n: usize,
    pub malla: Vec<[f64; 2]>,
    pub fuente: [f32; 4],
}

/// **Las teselas de una vista**, las da la app (las descargas, la cache).
pub trait Teselas {
    /// Las piezas que hay para `v` (pide las que faltan, las del centro
    /// primero, y deja de pedir las que ya no se ven).
    fn piezas(&mut self, v: &Vista) -> Vec<Pieza>;
    /// Si la ultima descarga fallo por la red.
    fn sin_red(&self) -> bool;
    /// Si quedan descargas.
    fn pendientes(&self) -> bool;
    /// Fuera lo pedido (al apagar el fondo).
    fn cancelar(&mut self);
    /// Cuantas teselas han llegado: si cambia, se vuelve a pintar.
    fn llegadas(&self) -> u64;
}

/// Los textos del satelite, ya traducidos.
#[derive(Debug, Clone, Default)]
pub struct TextosSatelite {
    /// «Vista de satélite» (con su tecla, para el menu y el globo).
    pub boton: String,
    pub locales: String,
    pub sin_red: String,
    pub velo: String,
    pub sin_sistema: String,
}

/// Lo que da quien abre el visor para el satelite.
pub struct SateliteDelVisor {
    /// La capa de teselas, para la ventana que se le da (la despierta al
    /// llegar una).
    pub capa: Box<dyn Fn(isize) -> Box<dyn Teselas>>,
    /// La atribucion de la fuente: se enseña siempre que el fondo esta.
    pub atribucion: String,
    pub textos: TextosSatelite,
}

/// Lo que se toca en el pie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mando {
    Sistema,
    Velo,
}

/// El estado del satelite en la ventana.
pub(crate) struct EstadoSatelite {
    pub encendido: bool,
    pub velo: bool,
    pub capa: Option<Box<dyn Teselas>>,
    /// Ponerlo en cuanto se elija un sistema.
    pub al_elegir: bool,
    /// Las llegadas ya pintadas.
    pub llegadas: u64,
    /// Cuando se pidio por ultima vez (para volver a probar sin red).
    pub pedido: Option<Instant>,
    /// Los mandos del pie, en pixeles de la ventana.
    pub mandos: Vec<([f64; 4], Mando)>,
}

impl EstadoSatelite {
    /// Apagado y con el velo, como Android de partida.
    pub fn nuevo() -> EstadoSatelite {
        EstadoSatelite {
            encendido: false,
            velo: true,
            capa: None,
            al_elegir: false,
            llegadas: 0,
            pedido: None,
            mandos: Vec::new(),
        }
    }

    pub fn leer_ajustes(&mut self, v: Option<&Value>) {
        let Some(o) = v.and_then(Value::as_object) else {
            return;
        };
        if let Some(b) = o.get("encendido").and_then(Value::as_bool) {
            self.encendido = b;
        }
        if let Some(b) = o.get("velo").and_then(Value::as_bool) {
            self.velo = b;
        }
    }

    pub fn ajustes(&self) -> Value {
        json!({ "encendido": self.encendido, "velo": self.velo })
    }

    /// **El boton**: apaga si estaba puesto; si no, lo pone salvo que
    /// `porque_no` diga por que no se puede (y eso se devuelve, para
    /// avisarlo).
    pub fn alternar(&mut self, porque_no: Option<Motivo>) -> Option<Motivo> {
        if self.encendido {
            self.apagar();
            return None;
        }
        if porque_no.is_none() {
            self.encendido = true;
        }
        porque_no
    }

    pub fn apagar(&mut self) {
        self.encendido = false;
        self.mandos.clear();
        if let Some(c) = self.capa.as_mut() {
            c.cancelar();
        }
    }

    /// Lo que tocar en (`x`, `y`) del pie, si algo.
    pub fn mando_en(&self, x: i32, y: i32) -> Option<Mando> {
        let (x, y) = (x as f64, y as f64);
        self.mandos
            .iter()
            .find(|(c, _)| x >= c[0] && x < c[2] && y >= c[1] && y < c[3])
            .map(|(_, m)| *m)
    }

    /// Si hay que pintar otra vez: llego una tesela o, sin red, toca probar.
    pub fn toca_pintar(&mut self) -> bool {
        if !self.encendido {
            return false;
        }
        let Some(c) = &self.capa else { return false };
        let n = c.llegadas();
        if n != self.llegadas {
            self.llegadas = n;
            return true;
        }
        c.sin_red() && self.pedido.is_some_and(|t| t.elapsed() >= REINTENTO)
    }

    /// Lo que se puede esperar sin mirar (ms): poco con descargas en
    /// marcha (por si el aviso se pierde), el reintento sin red.
    pub fn espera(&self) -> Option<u32> {
        let c = self.capa.as_ref().filter(|_| self.encendido)?;
        if c.pendientes() {
            Some(500)
        } else if c.sin_red() {
            Some(REINTENTO.as_millis() as u32)
        } else {
            None
        }
    }

    /// **Las piezas de la vista de ahora** (la capa nace la primera vez).
    #[allow(clippy::too_many_arguments)]
    pub fn piezas(
        &mut self,
        hwnd: isize,
        sv: &SateliteDelVisor,
        m: &Modelo,
        civil: &EstadoCivil,
        cam: &crate::ventana::Camara,
        w: u32,
        h: u32,
    ) -> Vec<Pieza> {
        let Some(s) = sistema(civil) else {
            return Vec::new();
        };
        let mpu = metros_del_dibujo(civil.civil.unidades, m.unidades);
        let o = m.origen;
        let a_geo = |x: f64, y: f64| {
            let p = cam.plano(x, y, w, h);
            let g = s.a_geograficas((p[0] + o[0]) * mpu, (p[1] + o[1]) * mpu);
            (g.iter().all(|v| v.is_finite()) && g[0].abs() <= 90.0).then_some(g)
        };
        let a_plano = |la: f64, lo: f64| {
            let q = s.de_geograficas(la, lo);
            Some([q[0] / mpu, q[1] / mpu])
        };
        let v = Vista {
            ancho: w,
            alto: h,
            metros_por_pixel: cam.px * mpu,
            clave: format!("{}|{}|{}|{mpu}", s.id(), o[0], o[1]),
            a_geo: &a_geo,
            a_plano: &a_plano,
        };
        let capa = self.capa.get_or_insert_with(|| (sv.capa)(hwnd));
        self.pedido = Some(Instant::now());
        self.llegadas = capa.llegadas();
        capa.piezas(&v)
    }

    /// **El pie**, abajo a la derecha (encima de `abajo`, en pixeles de la
    /// ventana): el sistema y el velo (para tocarlos), el aviso sin red y la
    /// atribucion, que siempre esta.
    #[allow(clippy::too_many_arguments)]
    pub fn pie(
        &mut self,
        textos: &mut Textos,
        sv: &SateliteDelVisor,
        sistema: Option<Sistema>,
        w: u32,
        abajo: f64,
        e: f64,
    ) -> Modelo {
        let mut c = Constructor::nuevo();
        let fondo = 0xC018_1410u32;
        let blanco = rgba(0xFF, 0xFF, 0xFF);
        let x1 = w as f64 - 12.0 * e;
        let ancho_max = (w as f64 - 24.0 * e).max(60.0 * e);
        let mut y = abajo;
        // La atribucion (obligatoria), abajo del todo.
        let tam = 9.5 * e;
        y = pildora(
            textos,
            &mut c,
            &sv.atribucion,
            x1,
            y,
            tam,
            ancho_max,
            fondo,
            blanco,
        )[1] - 4.0 * e;
        // Sin red, un aviso pequeño.
        let sin_red = self.capa.as_ref().is_some_and(|c| c.sin_red());
        if sin_red {
            y = pildora(
                textos,
                &mut c,
                &sv.textos.sin_red,
                x1,
                y,
                10.0 * e,
                ancho_max,
                fondo,
                rgba(0xFF, 0xC4, 0x6B),
            )[1] - 4.0 * e;
        }
        // Las fichas: el velo y, a su izquierda, el sistema (tocar: elegirlo).
        self.mandos.clear();
        let tam = 11.5 * e;
        let ambar = 0xFF4D_B7FFu32;
        let caja = pildora(
            textos,
            &mut c,
            &sv.textos.velo,
            x1,
            y,
            tam,
            ancho_max,
            if self.velo { ambar } else { fondo },
            if self.velo {
                rgba(0x1B, 0x13, 0x00)
            } else {
                blanco
            },
        );
        self.mandos.push((caja, Mando::Velo));
        if let Some(s) = sistema {
            let caja = pildora(
                textos,
                &mut c,
                &corto(&s),
                caja[0] - 6.0 * e,
                y,
                tam,
                ancho_max,
                fondo,
                blanco,
            );
            self.mandos.push((caja, Mando::Sistema));
        }
        c.terminar()
    }
}

/// Una pastilla con `t` que acaba en `x1` y se apoya en `y1`; devuelve su
/// caja `[x0, y0, x1, y1]`.
#[allow(clippy::too_many_arguments)]
fn pildora(
    textos: &mut Textos,
    c: &mut Constructor,
    t: &str,
    x1: f64,
    y1: f64,
    tam: f64,
    ancho_max: f64,
    fondo: u32,
    letra: u32,
) -> [f64; 4] {
    let aire = tam * 0.8;
    let ancho = (textos.medir_pantalla(t, tam) + 2.0 * aire).min(ancho_max);
    let alto = tam * 1.75;
    let (x0, y0) = (x1 - ancho, y1 - alto);
    crate::ventana::redondeado_en(
        c,
        x0,
        y0,
        x1,
        y1,
        alto / 2.0,
        fondo,
        crate::ventana::CAPA_ENCIMA,
    );
    textos.en_pantalla(
        c,
        t,
        x0 + aire,
        y0 + alto / 2.0 + 0.36 * tam,
        tam,
        letra,
        x1 - aire * 0.5,
    );
    [x0, y0, x1, y1]
}

/// **El sistema para el satelite** (como Android): el del plano (el
/// elegido, el del GEODATA o el de la ortofoto) y, si no tiene, UTM 19S
/// WGS84; ninguno si se quito a proposito.
pub(crate) fn sistema(c: &EstadoCivil) -> Option<Sistema> {
    if c.sin_sistema {
        None
    } else {
        c.sistema().or(Some(teselas::SISTEMA_POR_DEFECTO))
    }
}

/// Los metros de una unidad del dibujo: las de lo civil si las trae; si no,
/// las del plano.
pub fn metros_del_dibujo(civil: i32, plano: u32) -> f64 {
    metros_por_unidad(if civil > 0 { civil } else { plano as i32 })
}

/// Por que no se puede poner el satelite con este plano (coordenadas
/// locales, sin sistema), o `None` si se puede: se mira el centro de lo
/// dibujado (`caja`, la de lo que importa: [`Modelo::caja_util`], que se
/// mira una vez al llegar el plano).
pub(crate) fn motivo(caja: [f32; 4], m: &Modelo, c: &EstadoCivil) -> Option<Motivo> {
    let mpu = metros_del_dibujo(c.civil.unidades, m.unidades);
    let x = ((caja[0] + caja[2]) as f64 / 2.0 + m.origen[0]) * mpu;
    let y = ((caja[1] + caja[3]) as f64 / 2.0 + m.origen[1]) * mpu;
    teselas::motivo(x, y, sistema(c).as_ref())
}

/// El sistema en corto, para la ficha: «WGS84 · 19S» (como Android).
pub fn corto(s: &Sistema) -> String {
    format!(
        "{} · {}{}",
        s.datum.id(),
        s.zona,
        if s.sur { "S" } else { "N" }
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct DeMentira(u64, bool);
    impl Teselas for DeMentira {
        fn piezas(&mut self, _: &Vista) -> Vec<Pieza> {
            Vec::new()
        }
        fn sin_red(&self) -> bool {
            self.1
        }
        fn pendientes(&self) -> bool {
            false
        }
        fn cancelar(&mut self) {}
        fn llegadas(&self) -> u64 {
            self.0
        }
    }

    #[test]
    fn el_boton_pone_quita_y_avisa_sin_poner() {
        let mut s = EstadoSatelite::nuevo();
        assert!(!s.encendido && s.velo);
        assert_eq!(s.alternar(Some(Motivo::Locales)), Some(Motivo::Locales));
        assert!(!s.encendido);
        assert_eq!(s.alternar(None), None);
        assert!(s.encendido);
        // Apagar no mira el motivo.
        assert_eq!(s.alternar(Some(Motivo::SinSistema)), None);
        assert!(!s.encendido);
        // Va y vuelve en los ajustes del plano.
        s.encendido = true;
        s.velo = false;
        let mut otro = EstadoSatelite::nuevo();
        otro.leer_ajustes(Some(&s.ajustes()));
        assert!(otro.encendido && !otro.velo);
    }

    #[test]
    fn se_pinta_otra_vez_al_llegar_una_tesela() {
        let mut s = EstadoSatelite::nuevo();
        s.encendido = true;
        s.capa = Some(Box::new(DeMentira(3, false)));
        assert!(s.toca_pintar());
        assert!(!s.toca_pintar());
        s.apagar();
        assert!(!s.toca_pintar());
    }

    #[test]
    fn el_sistema_del_plano_o_el_de_partida() {
        let mut c = EstadoCivil::nuevo();
        assert_eq!(sistema(&c), Some(teselas::SISTEMA_POR_DEFECTO));
        c.civil.sistema = Some("UTM84-18S".into());
        assert_eq!(sistema(&c).map(|s| s.zona), Some(18));
        c.sin_sistema = true;
        assert_eq!(sistema(&c), None);
        assert_eq!(corto(&teselas::SISTEMA_POR_DEFECTO), "WGS84 · 19S");
        assert_eq!(metros_del_dibujo(0, 4), 0.001);
        assert_eq!(metros_del_dibujo(6, 4), 1.0);
    }
}
