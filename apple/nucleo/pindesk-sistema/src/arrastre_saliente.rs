//! **`Ctrl` + arrastrar el fichero original fuera de un visor** (6-dic-2026,
//! el dueño: «tengo un PDF abierto en la visualización rápida y quiero
//! enviarlo a alguien: mantengo Control, doy clic al PDF y lo arrastro y sale
//! su archivo original; si lo quiero con sus anotaciones, el botón de
//! compartir. Que funcione con todos los formatos»).
//!
//! La parte que no habla con Windows, con sus pruebas: cuando un clic con
//! `Ctrl` pasa a ser un arrastre y que fichero se lleva. El gesto de verdad
//! (la ventana, `DoDragDrop`) esta en `pindesk_shell::arrastrar_original`.

use std::path::{Path, PathBuf};

/// Si el raton ya se fue lo bastante lejos de donde se pulso para que sea un
/// arrastre y no un clic. `umbral` es el de Windows (`SM_CXDRAG`,
/// `SM_CYDRAG`): los pixeles que se puede mover a cada lado sin que cuente.
pub fn pasa_el_umbral(desde: (i32, i32), ahora: (i32, i32), umbral: (i32, i32)) -> bool {
    let (ux, uy) = (umbral.0.max(1), umbral.1.max(1));
    (ahora.0 - desde.0).abs() > ux || (ahora.1 - desde.1).abs() > uy
}

/// **Si un arrastre hacia fuera puede empezar AHORA** (9-dic-2026, el
/// cuelgue del registro del dueno: una pulsacion larga con un temblor en
/// el chat y la interfaz entera colgada).
///
/// `DoDragDrop` es modal y solo sale cuando OLE ve soltar el boton (o
/// Escape). Si se entra con el boton YA suelto (la soltada se perdio, se
/// atiende un movimiento viejo de la cola, la captura se fue a otra
/// ventana), OLE suelta el fichero donde este el cursor o espera un
/// mensaje del raton que no llega. Por eso las dos cosas, a la vez:
///
/// - el boton principal **sigue abajo** de verdad (`GetAsyncKeyState`, no
///   lo que dijo un mensaje de hace un rato);
/// - el raton **paso el umbral de Windows** (`SM_CXDRAG`, `SM_CYDRAG`)
///   desde donde se pulso: el temblor de un doble clic no es un arrastre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arranque {
    /// Boton abajo y aun dentro del umbral: ni clic ni arrastre todavia.
    Esperar,
    /// Boton abajo y fuera del umbral: que empiece.
    Arrastrar,
    /// El boton ya no esta abajo: la soltada se perdio. Se abandona el
    /// gesto (y se suelta la captura), nunca se arrastra.
    Abandonar,
}

/// Ver [`Arranque`].
pub fn decidir_arranque(
    boton_abajo: bool,
    desde: (i32, i32),
    ahora: (i32, i32),
    umbral: (i32, i32),
) -> Arranque {
    if !boton_abajo {
        Arranque::Abandonar
    } else if pasa_el_umbral(desde, ahora, umbral) {
        Arranque::Arrastrar
    } else {
        Arranque::Esperar
    }
}

/// Lo que toca hacer con un clic que empezo con `Ctrl` pulsado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    /// Aun dentro del umbral: ni clic ni arrastre todavia.
    Esperar,
    /// Paso el umbral: sale el fichero.
    Arrastrar,
    /// Se solto sin moverse: era un `Ctrl` + clic de los de siempre, y el
    /// visor lo recibe entero (pulsar y soltar), como si nada.
    DevolverClic,
}

/// Un clic con `Ctrl` a la espera de saber si es un arrastre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClicConCtrl {
    pub desde: (i32, i32),
}

impl ClicConCtrl {
    /// El raton se movio a `p` con el boton aun pulsado.
    pub fn mover(&self, p: (i32, i32), umbral: (i32, i32)) -> Paso {
        if pasa_el_umbral(self.desde, p, umbral) {
            Paso::Arrastrar
        } else {
            Paso::Esperar
        }
    }

    /// Se solto el boton sin pasar el umbral.
    pub fn soltar(&self) -> Paso {
        Paso::DevolverClic
    }
}

/// **Que fichero se lleva**: el original del usuario si sigue ahi (lo abierto
/// con el espacio, «Abrir con» o desde un chat: la ruta que el visor recibio,
/// nunca lo que PinDesk guarda aparte, como lo de `cache/de-paso`); si no,
/// lo que el visor ensena (una pagina hecha a partir del original). Una ruta
/// relativa no vale para el Explorador, y lo que ya no existe no se ofrece:
/// mejor que el gesto no haga nada a que suelte un fichero roto.
pub fn ruta_a_arrastrar(
    original: Option<&Path>,
    mostrada: Option<&Path>,
    existe: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    [original, mostrada]
        .into_iter()
        .flatten()
        .find(|r| r.is_absolute() && existe(r))
        .map(Path::to_path_buf)
}

/// **Que se lleva un pin**: un pin que viene de un fichero (una foto, un
/// video, una ficha) se lleva ese fichero tal cual, aunque tenga algo
/// anotado (lo anotado sale con «Compartir»); uno sin fichero (una captura),
/// su imagen en PNG, como siempre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargaDelPin {
    Original(PathBuf),
    LaDeSiempre,
}

pub fn carga_del_pin(ruta: Option<&Path>, existe: impl Fn(&Path) -> bool) -> CargaDelPin {
    match ruta_a_arrastrar(ruta, None, existe) {
        Some(r) => CargaDelPin::Original(r),
        None => CargaDelPin::LaDeSiempre,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_umbral_es_el_de_windows_a_cada_lado() {
        let u = (4, 4);
        assert!(!pasa_el_umbral((10, 10), (10, 10), u));
        assert!(!pasa_el_umbral((10, 10), (14, 6), u));
        assert!(pasa_el_umbral((10, 10), (15, 10), u));
        assert!(pasa_el_umbral((10, 10), (10, 5), u));
        // Un umbral de cero (un sistema raro) no hace arrastre de un temblor.
        assert!(!pasa_el_umbral((0, 0), (1, 1), (0, 0)));
    }

    #[test]
    fn sin_el_boton_abajo_nunca_empieza_un_arrastre() {
        let u = (4, 4);
        // El caso del cuelgue: un movimiento que llega con el boton ya
        // suelto, aunque este lejos de la pulsacion.
        assert_eq!(
            decidir_arranque(false, (100, 100), (300, 100), u),
            Arranque::Abandonar
        );
        assert_eq!(
            decidir_arranque(false, (100, 100), (100, 100), u),
            Arranque::Abandonar
        );
        // Con el boton abajo, el umbral manda.
        assert_eq!(
            decidir_arranque(true, (100, 100), (300, 100), u),
            Arranque::Arrastrar
        );
    }

    #[test]
    fn el_temblor_de_un_doble_clic_no_arranca_un_arrastre() {
        // Doble clic «moviendo un poco el raton»: 1 a 4 pixeles en cada
        // eje entre pulsar y soltar, con el boton abajo.
        let u = (4, 4);
        for (dx, dy) in [(1, 0), (2, -1), (-3, 2), (4, 4), (-4, -4)] {
            assert_eq!(
                decidir_arranque(true, (500, 400), (500 + dx, 400 + dy), u),
                Arranque::Esperar,
                "temblor ({dx}, {dy})"
            );
        }
        // Un pixel mas alla del umbral si es arrastrar.
        assert_eq!(
            decidir_arranque(true, (500, 400), (505, 400), u),
            Arranque::Arrastrar
        );
        // Con un umbral mayor (pantallas de alta densidad lo suben), igual.
        assert_eq!(
            decidir_arranque(true, (500, 400), (507, 400), (8, 8)),
            Arranque::Esperar
        );
    }

    #[test]
    fn un_clic_quieto_vuelve_al_visor_y_uno_que_se_mueve_arrastra() {
        let c = ClicConCtrl { desde: (100, 100) };
        assert_eq!(c.mover((102, 101), (4, 4)), Paso::Esperar);
        assert_eq!(c.mover((120, 100), (4, 4)), Paso::Arrastrar);
        assert_eq!(c.soltar(), Paso::DevolverClic);
    }

    fn abs(s: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(format!("C:\\{s}"))
        } else {
            PathBuf::from(format!("/{s}"))
        }
    }

    #[test]
    fn se_lleva_el_original_y_si_no_esta_lo_que_se_ve() {
        let original = abs("Documentos/plano.xer");
        let pagina = abs("datos/cache/obra/plano.html");
        let todo = |_: &Path| true;
        assert_eq!(
            ruta_a_arrastrar(Some(&original), Some(&pagina), todo),
            Some(original.clone())
        );
        let sin_original = |r: &Path| r != original;
        assert_eq!(
            ruta_a_arrastrar(Some(&original), Some(&pagina), sin_original),
            Some(pagina.clone())
        );
        assert_eq!(ruta_a_arrastrar(None, None, todo), None);
        assert_eq!(ruta_a_arrastrar(Some(&original), None, |_| false), None);
    }

    #[test]
    fn una_ruta_relativa_no_se_arrastra() {
        let rel = PathBuf::from("plano.pdf");
        assert_eq!(ruta_a_arrastrar(Some(&rel), None, |_| true), None);
    }

    #[test]
    fn un_pin_de_fichero_lleva_el_fichero_y_una_captura_su_imagen() {
        let foto = abs("Fotos/obra.jpg");
        assert_eq!(
            carga_del_pin(Some(&foto), |_| true),
            CargaDelPin::Original(foto.clone())
        );
        // La foto se borro o se movio: la imagen del pin, como antes.
        assert_eq!(
            carga_del_pin(Some(&foto), |_| false),
            CargaDelPin::LaDeSiempre
        );
        assert_eq!(carga_del_pin(None, |_| true), CargaDelPin::LaDeSiempre);
    }
}
