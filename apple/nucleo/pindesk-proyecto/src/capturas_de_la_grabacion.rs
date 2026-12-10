//! **Las capturas de una clase o reunion: verlas sin saltar, la barra que
//! sale al irse y lo que entra de fuera** (8-dic-2026, el estudiante:
//! «poder ojear las imagenes anteriores mientras el audio sigue donde
//! estaba»; «que abra la interfaz completa y la barra flotante solo cuando
//! salgo de ella»; «mientras se graba, cualquier captura que haga, de
//! cualquier pantalla, que se adjunte sola con su minuto»).
//!
//! Lo que se decide, sin ventanas ni Windows, para probarlo en Linux:
//!
//! - **Tocar una captura** ([`toque`]): un clic la **ve** (el visor grande,
//!   con anterior y siguiente) y no mueve lo que suena; ir a su momento es
//!   el doble clic o el boton «Ir a este momento» ([`Toque::IrAlMomento`]).
//!   Lo que se ve en grande, con una fijada o sin ella:
//!   [`captura_a_la_vista`]; la anterior o la siguiente: [`vecina`].
//! - **La barra flotante** ([`barra_a_la_vista`]): solo mientras se graba y
//!   la ventana de grabar no esta delante (minimizada, tapada por otra o
//!   cerrada). Al volver a ella, se va.
//! - **Las capturas de fuera** (la tecla Imprimir pantalla, Win+Mayus+S,
//!   la captura de PinDesk): que fichero nuevo de la carpeta de capturas de
//!   Windows entra ([`CarpetaVigilada`]), si el portapapeles cambio
//!   ([`Portapapeles`]) y que la misma imagen llegada por dos caminos entre
//!   una vez ([`Huellas`], [`huella_rgb`]).

use std::collections::{BTreeMap, BTreeSet};

// --- Tocar una captura --------------------------------------------------------

/// Lo que hace tocar la captura `i` de la clase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toque {
    /// Verla en grande (con anterior y siguiente), sin mover lo que suena.
    Ver(usize),
    /// Llevar lo que suena a su milisegundo: el doble clic o «Ir a este
    /// momento».
    IrAlMomento(i64),
}

/// Lo que dura, como mucho, entre los dos clics de un doble clic (ms).
pub const DOBLE_CLIC_MS: u64 = 400;

/// **Que hace un clic en la captura `i`** (de las de `tiempos`, en ms de la
/// grabacion). `anterior`: el clic de antes en una captura (cual y cuando,
/// en ms de un reloj cualquiera) y `ahora_ms`, este, en el mismo reloj. Un
/// clic la ve; el segundo clic en la misma, a tiempo, va a su momento.
/// `None` si `i` no es de la lista.
pub fn toque(
    tiempos: &[i64],
    i: usize,
    anterior: Option<(usize, u64)>,
    ahora_ms: u64,
) -> Option<Toque> {
    let ms = *tiempos.get(i)?;
    let doble = anterior
        .is_some_and(|(j, cuando)| j == i && ahora_ms.saturating_sub(cuando) <= DOBLE_CLIC_MS);
    Some(if doble {
        Toque::IrAlMomento(ms)
    } else {
        Toque::Ver(i)
    })
}

/// **La captura que se ve en grande**: la fijada (la que se esta ojeando),
/// si aun existe; si no, la del minuto que suena (la ultima hecha antes, o
/// la primera). `None` sin capturas.
pub fn captura_a_la_vista(
    fijada: Option<usize>,
    tiempos: &[i64],
    posicion_ms: i64,
) -> Option<usize> {
    match fijada {
        Some(i) if i < tiempos.len() => Some(i),
        _ => crate::clase::ultimo_antes(tiempos, posicion_ms),
    }
}

/// **La anterior o la siguiente** de `actual` entre `n` capturas; `None`
/// en los extremos (no da la vuelta: ojeando, volver a la primera sin
/// querer despista).
pub fn vecina(actual: usize, n: usize, adelante: bool) -> Option<usize> {
    if adelante {
        (actual + 1 < n).then_some(actual + 1)
    } else {
        actual.checked_sub(1).filter(|i| *i < n)
    }
}

// --- La barra flotante --------------------------------------------------------

/// Como esta la ventana de grabar (la interfaz entera), para decidir si sale
/// la barra flotante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Interfaz {
    /// Se esta grabando (abriendo el sonido, grabando o en pausa).
    pub grabando: bool,
    /// La ventana se ve: no se cerro (cerrarla grabando solo la esconde).
    pub abierta: bool,
    pub minimizada: bool,
    /// Es la ventana de delante (la que tiene el teclado).
    pub delante: bool,
}

/// **Si se ensena la barra flotante**: solo grabando, y solo cuando el
/// usuario salio de la ventana de grabar (la minimizo, se fue a otra o la
/// cerro). Con la ventana delante, la barra sobra: lo tiene todo.
pub fn barra_a_la_vista(i: Interfaz) -> bool {
    i.grabando && (!i.abierta || i.minimizada || !i.delante)
}

/// Lo que hace cerrar la ventana de grabar (✕ o Alt+F4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlCerrar {
    /// Grabando: se esconde y la grabacion sigue en la barra.
    Esconder,
    /// Sin grabar: se cierra (lo grabado ya se guardo o se esta guardando).
    Cerrar,
}

/// [`AlCerrar`] segun se grabe o no.
pub fn al_cerrar(grabando: bool) -> AlCerrar {
    if grabando {
        AlCerrar::Esconder
    } else {
        AlCerrar::Cerrar
    }
}

// --- Las capturas de fuera ----------------------------------------------------

/// Un fichero de la carpeta de capturas de Windows, como se ve al mirarla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fichero {
    pub nombre: String,
    /// Su ultima escritura, en ms desde 1970 (UTC).
    pub modificado_ms: i64,
    pub tamano: u64,
}

/// Si el nombre es de una captura que se adjunta: un PNG (lo que dejan
/// Imprimir pantalla con Win, Recortes y Win+Mayus+S al guardarse solas).
pub fn es_captura(nombre: &str) -> bool {
    std::path::Path::new(nombre)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}

/// Lo que se tolera de reloj entre el disco y el de la grabacion (ms): un
/// fichero escrito justo al empezar puede llevar una hora un pelo anterior.
pub const HOLGURA_MS: i64 = 2_000;

/// **La carpeta de capturas, vigilada durante la grabacion**: entra lo que
/// aparece despues de empezar (lo que ya estaba no), una vez, y solo cuando
/// ya termino de escribirse (el mismo tamano en dos miradas seguidas).
#[derive(Debug, Clone, Default)]
pub struct CarpetaVigilada {
    desde_ms: i64,
    /// Lo que ya estaba al empezar o ya entro.
    vistos: BTreeSet<String>,
    /// Lo nuevo que aun se escribia: su tamano en la mirada anterior.
    escribiendose: BTreeMap<String, u64>,
}

impl CarpetaVigilada {
    /// Empieza a vigilar en `desde_ms` (UTC), con lo que ya habia.
    pub fn nueva(ya_estaban: &[Fichero], desde_ms: i64) -> CarpetaVigilada {
        CarpetaVigilada {
            desde_ms,
            vistos: ya_estaban.iter().map(|f| f.nombre.clone()).collect(),
            escribiendose: BTreeMap::new(),
        }
    }

    /// **Una mirada a la carpeta**: los nombres que entran ahora, en el
    /// orden en que se escribieron.
    pub fn mirar(&mut self, ahora: &[Fichero]) -> Vec<String> {
        let mut entran: Vec<&Fichero> = Vec::new();
        for f in ahora {
            if self.vistos.contains(&f.nombre) || !es_captura(&f.nombre) {
                continue;
            }
            if f.modificado_ms < self.desde_ms - HOLGURA_MS {
                // Copiada a la carpeta con su fecha de antes: no es de esta
                // reunion.
                self.vistos.insert(f.nombre.clone());
                continue;
            }
            match self.escribiendose.get(&f.nombre) {
                Some(antes) if *antes == f.tamano && f.tamano > 0 => entran.push(f),
                _ => {
                    self.escribiendose.insert(f.nombre.clone(), f.tamano);
                }
            }
        }
        entran.sort_by(|a, b| {
            a.modificado_ms
                .cmp(&b.modificado_ms)
                .then_with(|| a.nombre.cmp(&b.nombre))
        });
        entran
            .into_iter()
            .map(|f| {
                self.escribiendose.remove(&f.nombre);
                self.vistos.insert(f.nombre.clone());
                f.nombre.clone()
            })
            .collect()
    }
}

/// **El portapapeles durante la grabacion**: cuenta solo lo copiado despues
/// de empezar (su numero de cambios, `GetClipboardSequenceNumber`, distinto
/// del de la mirada anterior).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Portapapeles {
    ultima: u32,
}

impl Portapapeles {
    /// Con el numero de cambios de cuando se empezo.
    pub fn desde(secuencia: u32) -> Portapapeles {
        Portapapeles { ultima: secuencia }
    }

    /// Si cambio desde la mirada anterior (y se apunta).
    pub fn cambio(&mut self, secuencia: u32) -> bool {
        let si = secuencia != self.ultima;
        self.ultima = secuencia;
        si
    }
}

/// **La huella de una imagen**, por su tamano y su color (sin la
/// transparencia, que el portapapeles de Windows no siempre guarda): la misma
/// captura llegada por el portapapeles y por la carpeta da la misma.
/// `rgba`: los pixeles, cuatro bytes cada uno.
pub fn huella_rgb(ancho: u32, alto: u32, rgba: &[u8]) -> u64 {
    // FNV-1a: estable entre ejecuciones y sin dependencias.
    const BASE: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIMO: u64 = 0x0000_0100_0000_01b3;
    let mut h = BASE;
    let mut mezclar = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(PRIMO);
    };
    for b in ancho.to_le_bytes().into_iter().chain(alto.to_le_bytes()) {
        mezclar(b);
    }
    for p in rgba.chunks_exact(4) {
        mezclar(p[0]);
        mezclar(p[1]);
        mezclar(p[2]);
    }
    h
}

/// Lo que se recuerda una huella (ms): lo que tardan en llegar los dos
/// caminos de una misma captura, con margen.
pub const HUELLA_DURA_MS: i64 = 15_000;

/// **Las huellas de lo que ya entro**, para no adjuntar dos veces la misma
/// captura (Win+Mayus+S la deja en el portapapeles y en la carpeta; la de
/// PinDesk con «Copiar», en la grabacion y en el portapapeles).
#[derive(Debug, Clone, Default)]
pub struct Huellas {
    recientes: Vec<(u64, i64)>,
}

impl Huellas {
    /// Si `huella` es nueva en `ahora_ms` (y se apunta). La misma, pasado
    /// [`HUELLA_DURA_MS`], vuelve a entrar: es otra captura de lo mismo.
    pub fn nueva(&mut self, huella: u64, ahora_ms: i64) -> bool {
        self.recientes
            .retain(|(_, cuando)| ahora_ms.saturating_sub(*cuando) <= HUELLA_DURA_MS);
        if self.recientes.iter().any(|(h, _)| *h == huella) {
            return false;
        }
        self.recientes.push((huella, ahora_ms));
        true
    }
}

/// **El milisegundo de la grabacion de una captura de fuera**: el de ahora
/// menos lo que tardo en llegar (leerla, comprobarla), sin bajar de cero.
pub fn ms_de_la_captura(llevado_ms: i64, tardo_ms: i64) -> i64 {
    llevado_ms.saturating_sub(tardo_ms.max(0)).max(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_clic_ve_y_no_salta() {
        let t = [1_000, 5_000, 9_000];
        assert_eq!(toque(&t, 1, None, 10_000), Some(Toque::Ver(1)));
        // Otra captura justo despues: tambien se ve, no salta.
        assert_eq!(toque(&t, 2, Some((1, 10_000)), 10_100), Some(Toque::Ver(2)));
    }

    #[test]
    fn el_doble_clic_va_al_momento() {
        let t = [1_000, 5_000];
        assert_eq!(
            toque(&t, 1, Some((1, 10_000)), 10_000 + DOBLE_CLIC_MS),
            Some(Toque::IrAlMomento(5_000))
        );
        // Tarde: es otro clic, se ve.
        assert_eq!(
            toque(&t, 1, Some((1, 10_000)), 10_001 + DOBLE_CLIC_MS),
            Some(Toque::Ver(1))
        );
        assert_eq!(toque(&t, 7, None, 0), None);
    }

    #[test]
    fn la_fijada_manda_sobre_lo_que_suena() {
        let t = [0, 10_000, 20_000];
        // Suena el minuto de la tercera, pero se ojea la primera.
        assert_eq!(captura_a_la_vista(Some(0), &t, 25_000), Some(0));
        assert_eq!(captura_a_la_vista(None, &t, 25_000), Some(2));
        assert_eq!(captura_a_la_vista(None, &t, 12_000), Some(1));
        // Una fijada que ya no existe (se borro): la del minuto.
        assert_eq!(captura_a_la_vista(Some(9), &t, 12_000), Some(1));
        assert_eq!(captura_a_la_vista(Some(0), &[], 0), None);
    }

    #[test]
    fn anterior_y_siguiente_sin_dar_la_vuelta() {
        assert_eq!(vecina(0, 3, true), Some(1));
        assert_eq!(vecina(2, 3, true), None);
        assert_eq!(vecina(0, 3, false), None);
        assert_eq!(vecina(2, 3, false), Some(1));
        assert_eq!(vecina(0, 0, true), None);
    }

    #[test]
    fn la_barra_solo_al_salir_de_la_ventana() {
        let delante = Interfaz {
            grabando: true,
            abierta: true,
            minimizada: false,
            delante: true,
        };
        assert!(!barra_a_la_vista(delante));
        assert!(barra_a_la_vista(Interfaz {
            minimizada: true,
            ..delante
        }));
        assert!(barra_a_la_vista(Interfaz {
            delante: false,
            ..delante
        }));
        assert!(barra_a_la_vista(Interfaz {
            abierta: false,
            delante: false,
            ..delante
        }));
        // Sin grabar (preparando, guardando) nunca hay barra.
        assert!(!barra_a_la_vista(Interfaz {
            grabando: false,
            delante: false,
            ..delante
        }));
    }

    #[test]
    fn cerrar_grabando_esconde() {
        assert_eq!(al_cerrar(true), AlCerrar::Esconder);
        assert_eq!(al_cerrar(false), AlCerrar::Cerrar);
    }

    fn f(nombre: &str, ms: i64, tamano: u64) -> Fichero {
        Fichero {
            nombre: nombre.into(),
            modificado_ms: ms,
            tamano,
        }
    }

    #[test]
    fn la_carpeta_solo_da_lo_nuevo_y_ya_escrito() {
        let antes = [f("Captura 1.png", 100, 50)];
        let mut c = CarpetaVigilada::nueva(&antes, 10_000);
        // Lo de antes no entra; lo nuevo, a medio escribir, aun no.
        let mirada = [f("Captura 1.png", 100, 50), f("Captura 2.png", 11_000, 10)];
        assert!(c.mirar(&mirada).is_empty());
        // Sigue creciendo: aun no.
        let mirada = [f("Captura 2.png", 11_000, 20)];
        assert!(c.mirar(&mirada).is_empty());
        // Ya no cambia: entra, una vez.
        assert_eq!(c.mirar(&mirada), vec!["Captura 2.png".to_string()]);
        assert!(c.mirar(&mirada).is_empty());
    }

    #[test]
    fn la_carpeta_deja_lo_viejo_y_lo_que_no_es_png() {
        let mut c = CarpetaVigilada::nueva(&[], 100_000);
        let mirada = [
            // Copiada con su fecha de hace una hora.
            f("vieja.png", 100_000 - HOLGURA_MS - 1, 5),
            // Justo al empezar, con el reloj del disco un pelo atrasado.
            f("al empezar.PNG", 100_000 - HOLGURA_MS, 5),
            f("notas.txt", 100_500, 5),
            f("vacia.png", 100_500, 0),
        ];
        assert!(c.mirar(&mirada).is_empty());
        assert_eq!(c.mirar(&mirada), vec!["al empezar.PNG".to_string()]);
    }

    #[test]
    fn la_carpeta_las_da_en_orden_de_escritura() {
        let mut c = CarpetaVigilada::nueva(&[], 0);
        let mirada = [
            f("b.png", 3_000, 5),
            f("a.png", 2_000, 5),
            f("c.png", 2_000, 5),
        ];
        c.mirar(&mirada);
        assert_eq!(c.mirar(&mirada), vec!["a.png", "c.png", "b.png"]);
    }

    #[test]
    fn el_portapapeles_cuenta_lo_copiado_despues() {
        let mut p = Portapapeles::desde(41);
        assert!(!p.cambio(41));
        assert!(p.cambio(42));
        assert!(!p.cambio(42));
        // El numero da la vuelta (o Windows lo reinicia): tambien cambio.
        assert!(p.cambio(0));
    }

    #[test]
    fn la_huella_ignora_la_transparencia() {
        let opaca = [10, 20, 30, 255, 1, 2, 3, 255];
        let sin_alfa = [10, 20, 30, 0, 1, 2, 3, 7];
        assert_eq!(huella_rgb(2, 1, &opaca), huella_rgb(2, 1, &sin_alfa));
        // Otro color u otra forma, otra huella.
        assert_ne!(huella_rgb(2, 1, &opaca), huella_rgb(1, 2, &opaca));
        let otro = [10, 20, 31, 255, 1, 2, 3, 255];
        assert_ne!(huella_rgb(2, 1, &opaca), huella_rgb(2, 1, &otro));
    }

    #[test]
    fn la_misma_captura_por_dos_caminos_entra_una_vez() {
        let mut h = Huellas::default();
        assert!(h.nueva(7, 1_000));
        assert!(!h.nueva(7, 3_000));
        assert!(h.nueva(8, 3_000));
        // Mucho despues, la misma imagen es otra captura.
        assert!(h.nueva(7, 3_001 + HUELLA_DURA_MS));
    }

    #[test]
    fn el_minuto_de_una_captura_de_fuera() {
        assert_eq!(ms_de_la_captura(60_000, 400), 59_600);
        assert_eq!(ms_de_la_captura(100, 400), 0);
        assert_eq!(ms_de_la_captura(5_000, -3), 5_000);
    }
}
