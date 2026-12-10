//! **Las cuentas del visor de fotos a pantalla completa** (8-dic-2026, el
//! porte de `VisorDeFotos.kt` / `GestosDelVisor` de Android del 7-dic: «hoy
//! sale una miniatura pequena con una fila de opciones debajo»). Lo usa la
//! galeria de capturas; sirve para cualquier lista de imagenes.
//!
//! En el escritorio los gestos del telefono son otros:
//!
//! - el **pellizco** es la **rueda**: amplia o reduce con el punto bajo el
//!   raton quieto bajo el ([`Vista::rueda`]); `+`, `-` y `0` lo mismo desde el
//!   centro;
//! - el **doble toque** es el **doble clic** ([`Vista::doble_clic`]);
//! - **deslizar a los lados** son las **flechas** ←/→ (e Inicio/Fin), y
//!   deslizar hacia abajo para cerrar es **Esc**;
//! - ampliada, se **arrastra** con el raton sin salirse de sus bordes
//!   ([`Vista::arrastrar`]).
//!
//! La imagen se pinta encajada y centrada ([`encajada`]); una captura mas
//! pequena que la ventana NO se agranda al abrir (se veria borrosa: en el
//! escritorio, al contrario que en el telefono, sobra pantalla), pero se
//! puede ampliar igual. Todo en pixeles de la ventana, sin GPU: se prueba
//! en Linux.

#![forbid(unsafe_code)]

/// Hasta cuanto se amplia, sobre lo encajado (como Android).
pub const ESCALA_MAXIMA: f32 = 8.0;
/// A cuanto amplia el doble clic.
pub const ESCALA_DOBLE_CLIC: f32 = 2.5;
/// Cuanto amplia cada muesca de la rueda (y cada `+`).
pub const PASO: f32 = 1.25;
/// Por debajo de esto se considera a tamano entero (encajada).
pub const ENTERA: f32 = 1.01;

/// Lo que ocupa una imagen de `img` encajada en `cont` (como
/// `ContentScale.Fit`), **sin agrandarla** si ya cabe.
pub fn encajada(cont: (f32, f32), img: (f32, f32)) -> (f32, f32) {
    if img.0 <= 0.0 || img.1 <= 0.0 || cont.0 <= 0.0 || cont.1 <= 0.0 {
        return cont;
    }
    let k = (cont.0 / img.0).min(cont.1 / img.1).min(1.0);
    (img.0 * k, img.1 * k)
}

/// Lo que se hace con una tecla en el visor. Lo decide [`tecla`] y lo hace
/// quien pinta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tecla {
    Anterior,
    Siguiente,
    Primera,
    Ultima,
    Ampliar,
    Reducir,
    /// Vuelve a encajada.
    Encajar,
    PantallaCompleta,
    Cerrar,
}

pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_INICIO: u32 = 0x24;
pub const VK_FIN: u32 = 0x23;
pub const VK_IZQUIERDA: u32 = 0x25;
pub const VK_DERECHA: u32 = 0x27;
pub const VK_RE_PAG: u32 = 0x21;
pub const VK_AV_PAG: u32 = 0x22;
pub const VK_F11: u32 = 0x7A;
pub const VK_MAS: u32 = 0xBB;
pub const VK_MENOS: u32 = 0xBD;
pub const VK_SUMAR: u32 = 0x6B;
pub const VK_RESTAR: u32 = 0x6D;
pub const VK_0: u32 = 0x30;
pub const VK_TECLADO_0: u32 = 0x60;

/// **Las teclas del visor**, como en el visor de fotos de Windows: ←/→ (y
/// RePag/AvPag) pasan de foto, Inicio/Fin a la primera y la ultima, `+`/`-`
/// (o Ctrl con ellas) amplian y reducen, `0` encaja, F11 pantalla completa y
/// Esc cierra. `None`: no es del visor (Intro, Supr, Ctrl+C las atiende la
/// galeria con la foto que se ve).
pub fn tecla(vk: u32) -> Option<Tecla> {
    Some(match vk {
        VK_IZQUIERDA | VK_RE_PAG => Tecla::Anterior,
        VK_DERECHA | VK_AV_PAG => Tecla::Siguiente,
        VK_INICIO => Tecla::Primera,
        VK_FIN => Tecla::Ultima,
        VK_MAS | VK_SUMAR => Tecla::Ampliar,
        VK_MENOS | VK_RESTAR => Tecla::Reducir,
        VK_0 | VK_TECLADO_0 => Tecla::Encajar,
        VK_F11 => Tecla::PantallaCompleta,
        VK_ESCAPE => Tecla::Cerrar,
        _ => return None,
    })
}

/// La posicion a la que se pasa desde `pos` de `cuantas`: sin dar la vuelta
/// (como la galeria del telefono: en la ultima, «siguiente» no hace nada).
/// `None` si no se mueve.
pub fn pasar(pos: usize, cuantas: usize, t: Tecla) -> Option<usize> {
    if cuantas == 0 {
        return None;
    }
    let pos = pos.min(cuantas - 1);
    let nueva = match t {
        Tecla::Anterior => pos.checked_sub(1)?,
        Tecla::Siguiente => pos + 1,
        Tecla::Primera => 0,
        Tecla::Ultima => cuantas - 1,
        _ => return None,
    };
    (nueva < cuantas && nueva != pos).then_some(nueva)
}

/// **Como se ve la foto ahora**: la ampliacion sobre lo encajado y el
/// desplazamiento de su centro respecto al centro de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vista {
    pub escala: f32,
    pub t: (f32, f32),
}

impl Default for Vista {
    fn default() -> Self {
        Vista {
            escala: 1.0,
            t: (0.0, 0.0),
        }
    }
}

impl Vista {
    /// Si esta ampliada (se arrastra en vez de pasar de foto).
    pub fn ampliada(&self) -> bool {
        self.escala > ENTERA
    }

    /// El desplazamiento, sin dejar ver fondo por un lado mientras la foto
    /// ampliada lo tape (centrada por donde no lo tapa).
    fn limitar(t: (f32, f32), escala: f32, cont: (f32, f32), img: (f32, f32)) -> (f32, f32) {
        let e = encajada(cont, img);
        let mx = ((e.0 * escala - cont.0) / 2.0).max(0.0);
        let my = ((e.1 * escala - cont.1) / 2.0).max(0.0);
        (t.0.clamp(-mx, mx), t.1.clamp(-my, my))
    }

    /// **Amplia por `factor` con `punto` (de la ventana) quieto**: lo que
    /// estaba bajo el raton sigue bajo el. Por debajo de entera vuelve a
    /// encajada y centrada; no pasa de [`ESCALA_MAXIMA`].
    pub fn ampliar_en(
        self,
        punto: (f32, f32),
        factor: f32,
        cont: (f32, f32),
        img: (f32, f32),
    ) -> Vista {
        if !factor.is_finite() || factor <= 0.0 {
            return self;
        }
        let nueva = (self.escala * factor).clamp(1.0, ESCALA_MAXIMA);
        if nueva <= ENTERA {
            return Vista::default();
        }
        let c = (cont.0 / 2.0, cont.1 / 2.0);
        let k = nueva / self.escala;
        // p = c + q*s + t  =>  con q fijo, t' = p - c - (p - c - t) * k.
        let t = (
            punto.0 - c.0 - (punto.0 - c.0 - self.t.0) * k,
            punto.1 - c.1 - (punto.1 - c.1 - self.t.1) * k,
        );
        Vista {
            escala: nueva,
            t: Self::limitar(t, nueva, cont, img),
        }
    }

    /// **La rueda**: `muescas` positivas (hacia arriba) amplian bajo el
    /// raton, negativas reducen. Admite trozos de muesca (panel tactil).
    pub fn rueda(
        self,
        punto: (f32, f32),
        muescas: f32,
        cont: (f32, f32),
        img: (f32, f32),
    ) -> Vista {
        self.ampliar_en(punto, PASO.powf(muescas), cont, img)
    }

    /// **El doble clic**: amplia donde se hizo, o vuelve a encajada si ya
    /// estaba ampliada.
    pub fn doble_clic(self, punto: (f32, f32), cont: (f32, f32), img: (f32, f32)) -> Vista {
        if self.ampliada() {
            return Vista::default();
        }
        Vista::default().ampliar_en(punto, ESCALA_DOBLE_CLIC, cont, img)
    }

    /// **Arrastrar** la foto ampliada `delta` pixeles, sin salirse.
    pub fn arrastrar(self, delta: (f32, f32), cont: (f32, f32), img: (f32, f32)) -> Vista {
        Vista {
            escala: self.escala,
            t: Self::limitar(
                (self.t.0 + delta.0, self.t.1 + delta.1),
                self.escala,
                cont,
                img,
            ),
        }
    }

    /// Lo mismo tras cambiar el tamano de la ventana (F11, otro monitor):
    /// el desplazamiento se recorta al nuevo.
    pub fn reajustar(self, cont: (f32, f32), img: (f32, f32)) -> Vista {
        self.arrastrar((0.0, 0.0), cont, img)
    }

    /// **Donde se pinta la imagen**: `(x, y, ancho, alto)` dentro de la
    /// ventana de `cont`.
    pub fn destino(&self, cont: (f32, f32), img: (f32, f32)) -> (f32, f32, f32, f32) {
        let e = encajada(cont, img);
        let (w, h) = (e.0 * self.escala, e.1 * self.escala);
        (
            (cont.0 - w) / 2.0 + self.t.0,
            (cont.1 - h) / 2.0 + self.t.1,
            w,
            h,
        )
    }

    /// Cuantos pixeles de pantalla mide cada pixel de la imagen: a partir de
    /// 2 se pintan tal cual (nitidos, como una captura al 400 %), por debajo
    /// suavizados.
    pub fn aumento_real(&self, cont: (f32, f32), img: (f32, f32)) -> f32 {
        if img.0 <= 0.0 {
            return 1.0;
        }
        encajada(cont, img).0 * self.escala / img.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un portatil y una captura de un monitor mayor: encajada ocupa todo el
    /// ancho y un trozo del alto.
    const VENTANA: (f32, f32) = (1280.0, 800.0);
    const CAPTURA: (f32, f32) = (2560.0, 1080.0);

    fn cerca(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.5
    }

    #[test]
    fn la_foto_se_encaja_entera_y_una_pequena_no_se_agranda() {
        let e = encajada(VENTANA, CAPTURA);
        assert!(cerca(e.0, 1280.0) && cerca(e.1, 540.0), "{e:?}");
        assert_eq!(
            encajada(VENTANA, (300.0, 200.0)),
            (300.0, 200.0),
            "una pequena, a su tamano"
        );
        // Caso negativo: sin medidas aun, la ventana entera (no NaN).
        assert_eq!(encajada(VENTANA, (0.0, 0.0)), VENTANA);
    }

    #[test]
    fn la_rueda_amplia_con_el_punto_del_raton_quieto() {
        let raton = (1000.0, 300.0);
        let v = Vista::default().rueda(raton, 3.0, VENTANA, CAPTURA);
        assert!(cerca(v.escala, PASO.powi(3)));
        // El punto de la imagen bajo el raton antes y despues es el mismo.
        let antes = Vista::default().destino(VENTANA, CAPTURA);
        let despues = v.destino(VENTANA, CAPTURA);
        let q0 = ((raton.0 - antes.0) / antes.2, (raton.1 - antes.1) / antes.3);
        let q1 = (
            (raton.0 - despues.0) / despues.2,
            (raton.1 - despues.1) / despues.3,
        );
        assert!((q0.0 - q1.0).abs() < 0.001 && (q0.1 - q1.1).abs() < 0.001);
        // Y hacia abajo vuelve a encajada y centrada, no mas pequena.
        let w = v.rueda(raton, -10.0, VENTANA, CAPTURA);
        assert_eq!(w, Vista::default());
        // No pasa del maximo.
        let m = Vista::default().rueda(raton, 50.0, VENTANA, CAPTURA);
        assert!(cerca(m.escala, ESCALA_MAXIMA));
    }

    #[test]
    fn ampliada_no_deja_ver_el_fondo_y_a_tamano_entero_no_se_mueve() {
        let quieta = Vista::default().arrastrar((300.0, 300.0), VENTANA, CAPTURA);
        assert_eq!(quieta, Vista::default());
        let v = Vista {
            escala: 2.0,
            t: (0.0, 0.0),
        }
        .arrastrar((900.0, 400.0), VENTANA, CAPTURA);
        // x2: 2560 de ancho, se corre 640 a cada lado; de alto 1080 > 800,
        // 140 arriba y abajo.
        assert!(cerca(v.t.0, 640.0) && cerca(v.t.1, 140.0), "{v:?}");
        let (x, y, _, _) = v.destino(VENTANA, CAPTURA);
        assert!(x <= 0.0 && y <= 0.0, "el borde de la foto no entra");
    }

    #[test]
    fn el_doble_clic_amplia_donde_se_hace_y_otra_vez_vuelve() {
        let v = Vista::default().doble_clic((1200.0, 400.0), VENTANA, CAPTURA);
        assert!(cerca(v.escala, ESCALA_DOBLE_CLIC));
        assert!(v.t.0 < 0.0, "se corre hacia donde se hizo (la derecha)");
        assert_eq!(
            v.doble_clic((10.0, 10.0), VENTANA, CAPTURA),
            Vista::default()
        );
    }

    #[test]
    fn las_flechas_pasan_de_foto_sin_dar_la_vuelta() {
        assert_eq!(pasar(0, 5, Tecla::Siguiente), Some(1));
        assert_eq!(pasar(4, 5, Tecla::Siguiente), None, "en la ultima, nada");
        assert_eq!(pasar(0, 5, Tecla::Anterior), None, "en la primera, nada");
        assert_eq!(pasar(3, 5, Tecla::Primera), Some(0));
        assert_eq!(pasar(3, 5, Tecla::Ultima), Some(4));
        assert_eq!(pasar(0, 0, Tecla::Siguiente), None, "sin fotos");
        // Una posicion que se quedo fuera (se borro la ultima) se corrige.
        assert_eq!(pasar(9, 3, Tecla::Anterior), Some(1));
        assert_eq!(pasar(1, 3, Tecla::Ampliar), None);
    }

    #[test]
    fn las_teclas_son_las_del_visor_de_windows() {
        assert_eq!(tecla(VK_IZQUIERDA), Some(Tecla::Anterior));
        assert_eq!(tecla(VK_DERECHA), Some(Tecla::Siguiente));
        assert_eq!(tecla(VK_ESCAPE), Some(Tecla::Cerrar));
        assert_eq!(tecla(VK_F11), Some(Tecla::PantallaCompleta));
        assert_eq!(tecla(VK_SUMAR), Some(Tecla::Ampliar));
        assert_eq!(tecla(VK_0), Some(Tecla::Encajar));
        // Intro y Supr son de la galeria (pinear, a la papelera).
        assert_eq!(tecla(0x0D), None);
        assert_eq!(tecla(0x2E), None);
    }

    #[test]
    fn al_cambiar_la_ventana_el_desplazamiento_se_recorta() {
        let v = Vista {
            escala: 2.0,
            t: (640.0, 0.0),
        };
        // A pantalla completa en 1920 de ancho: encajada 1920, x2 = 3840,
        // se corre 960; 640 cabe. En una ventana mas estrecha, menos.
        let ancha = v.reajustar((1920.0, 1080.0), CAPTURA);
        assert!(cerca(ancha.t.0, 640.0));
        let estrecha = v.reajustar((800.0, 600.0), CAPTURA);
        assert!(cerca(estrecha.t.0, 400.0), "{estrecha:?}");
    }

    #[test]
    fn el_aumento_real_dice_cuando_pintar_los_pixeles_nitidos() {
        let v = Vista::default();
        assert!(cerca(v.aumento_real(VENTANA, CAPTURA) * 100.0, 50.0));
        let mucho = Vista {
            escala: 8.0,
            t: (0.0, 0.0),
        };
        assert!(mucho.aumento_real(VENTANA, CAPTURA) >= 2.0);
    }
}
