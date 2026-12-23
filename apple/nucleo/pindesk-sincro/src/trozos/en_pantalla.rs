//! **Lo que llega por trozos, en pantalla** (Android 0.282,
//! `ImagenesEnLaSincro` y `CargadorDeImagenes.siFalta`, 10-dic-2026).
//!
//! Una pantalla (el chat, sus miniaturas) que quiere ensenar un archivo que
//! aun no esta en este aparato pregunta aqui:
//!
//! - [mirar]: la previa que vino en el manifiesto (si es una foto) y el
//!   [Hueco] de lo que ya llego, para pintar la previa y «Llegando (40 %)».
//! - [pedir]: lo mismo y, ademas, «pasala delante» ([super::urgencias]): la
//!   vuelta en marcha la trae antes que lo demas.
//! - [Esperas]: las que se estan esperando, para volver a mirarlas cada poco
//!   (sin repintar la ventana para nada) y saber cuando han llegado.
//!
//! Solo lee: nada de esto escribe en `sincro-trozos/`.

use std::path::Path;

use super::{Hueco, carpeta, hueco, previas, urgencias};
use crate::disco::PORTATIL;

/// **Si hay algo de la sincro por trozos en este aparato**: alguna previa
/// guardada o algun archivo a medias. Lo normal es que no; entonces una
/// pantalla ni pregunta por cada archivo que falta (dos listados de
/// carpeta, no uno por archivo).
pub fn hay_algo(raiz: &Path) -> bool {
    let base = carpeta(raiz);
    ["previas", "llegando"].iter().any(|d| {
        std::fs::read_dir(base.join(d))
            .map(|mut l| l.next().is_some())
            .unwrap_or(false)
    })
}

/// La ruta con que la sincronizacion nombra un archivo del chat (la de
/// [super::hueco], sin `pixpin:files/`), sacada de la ruta portatil de un
/// mensaje. `None` si no es portatil (un archivo de este equipo, que no
/// llega de ningun sitio) o si queda vacia.
pub fn rel_de_portatil(ruta: &str) -> Option<&str> {
    ruta.strip_prefix(PORTATIL)
        .map(|r| r.trim_start_matches('/'))
        .filter(|r| !r.is_empty())
}

/// Lo que se sabe de un archivo que aun no esta aqui.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Llegando {
    /// La previa JPEG que vino en su manifiesto (solo fotos).
    pub previa: Option<Vec<u8>>,
    /// Lo que ya llego, si hay algo a medias.
    pub hueco: Option<Hueco>,
}

impl Llegando {
    /// Cuanto ha llegado, de 0 a 1; `None` si aun no ha empezado.
    pub fn fraccion(&self) -> Option<f32> {
        self.hueco.as_ref().map(Hueco::fraccion)
    }

    /// Si hay algo que ensenar mientras: la previa o lo que va llegando.
    pub fn algo(&self) -> bool {
        self.previa.is_some() || self.hueco.is_some()
    }
}

/// La previa y el hueco de `rel`, sin pedir nada.
pub fn mirar(raiz: &Path, rel: &str) -> Llegando {
    Llegando {
        previa: previas::de(raiz, rel).filter(|b| !b.is_empty()),
        hueco: hueco(raiz, rel),
    }
}

/// **Alguien mira `rel` y no esta**: «pasala delante» y lo que se sabe.
pub fn pedir(raiz: &Path, rel: &str) -> Llegando {
    urgencias::pedir(rel);
    mirar(raiz, rel)
}

/// Una que se espera.
#[derive(Debug, Clone)]
struct Espera<K> {
    clave: K,
    rel: String,
    /// Cuando se apunto (para soltar las mas viejas y las caducadas).
    desde: i64,
    /// Cuando se miro por ultima vez.
    mirado: i64,
    /// Lo ultimo que se dijo: el porcentaje entero y si habia previa.
    dicho: (Option<u8>, bool),
}

/// **Las que se esperan**: archivos que una pantalla quiso ensenar y aun no
/// estaban. Quien las lleva (el hilo de las miniaturas) pregunta cuales
/// [tocan](Esperas::tocan) cada [Esperas::CADA] ms, mira si ya estan y, si
/// no, si cambio lo que se ensena ([Esperas::cambio]); asi la ventana solo
/// se despierta cuando hay algo nuevo que pintar.
///
/// Con tope ([Esperas::TOPE]: se suelta la mas vieja) y caducidad
/// ([Esperas::CADUCA]): una foto de una vuelta que no se acaba no se mira
/// para siempre. Las horas son milisegundos que pone quien llama.
#[derive(Debug, Clone)]
pub struct Esperas<K> {
    lista: Vec<Espera<K>>,
}

impl<K> Default for Esperas<K> {
    fn default() -> Self {
        Self { lista: Vec::new() }
    }
}

impl<K: PartialEq + Clone> Esperas<K> {
    /// Cada cuanto se vuelve a mirar una.
    pub const CADA: i64 = 1_500;
    /// Cuantas como mucho.
    pub const TOPE: usize = 48;
    /// Pasado esto sin llegar, se deja de mirar (si se vuelve a ver, se
    /// vuelve a apuntar).
    pub const CADUCA: i64 = 20 * 60 * 1000;

    pub fn nuevas() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.lista.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lista.is_empty()
    }

    /// Si `clave` se esta esperando.
    pub fn contiene(&self, clave: &K) -> bool {
        self.lista.iter().any(|e| &e.clave == clave)
    }

    /// Apunta `clave` (`rel` para la sincro) con lo que se acaba de decir de
    /// ella. Si ya estaba, se renueva. Pasado el tope, fuera la mas vieja.
    pub fn apuntar(&mut self, clave: K, rel: &str, l: &Llegando, ahora: i64) {
        let dicho = dicho_de(l);
        if let Some(e) = self.lista.iter_mut().find(|e| e.clave == clave) {
            e.rel = rel.to_string();
            e.desde = ahora;
            e.mirado = ahora;
            e.dicho = dicho;
            return;
        }
        self.lista.push(Espera {
            clave,
            rel: rel.to_string(),
            desde: ahora,
            mirado: ahora,
            dicho,
        });
        while self.lista.len() > Self::TOPE {
            if let Some(k) = self
                .lista
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.desde)
                .map(|(k, _)| k)
            {
                self.lista.remove(k);
            }
        }
    }

    /// Ya llego (o ya no interesa).
    pub fn quitar(&mut self, clave: &K) {
        self.lista.retain(|e| &e.clave != clave);
    }

    /// Cuantos ms faltan para que toque mirar alguna (0: ya); `None` si no
    /// se espera ninguna.
    pub fn proxima(&self, ahora: i64) -> Option<i64> {
        self.lista
            .iter()
            .map(|e| (e.mirado + Self::CADA - ahora).max(0))
            .min()
    }

    /// **Las que toca mirar ya**, con su `rel`, apuntadas como miradas. Las
    /// caducadas se sueltan sin devolverlas.
    pub fn tocan(&mut self, ahora: i64) -> Vec<(K, String)> {
        self.lista.retain(|e| ahora - e.desde < Self::CADUCA);
        self.lista
            .iter_mut()
            .filter(|e| ahora - e.mirado >= Self::CADA)
            .map(|e| {
                e.mirado = ahora;
                (e.clave.clone(), e.rel.clone())
            })
            .collect()
    }

    /// **Si lo que se ensena de `clave` cambio** desde lo ultimo dicho (otro
    /// punto entero del porcentaje, o la previa que no habia); lo apunta.
    /// Con `false` no hace falta despertar a nadie.
    pub fn cambio(&mut self, clave: &K, l: &Llegando) -> bool {
        let Some(e) = self.lista.iter_mut().find(|e| &e.clave == clave) else {
            return false;
        };
        let ahora = dicho_de(l);
        let cambio = ahora != e.dicho;
        e.dicho = ahora;
        cambio
    }
}

fn dicho_de(l: &Llegando) -> (Option<u8>, bool) {
    (
        l.fraccion().map(|f| (f * 100.0).floor() as u8),
        l.previa.is_some(),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::trozos::{Parcial, TROZO, manifiesto};

    fn dir(etiqueta: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("en-pantalla-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn la_ruta_portatil_da_la_de_la_sincro_y_la_local_no() {
        assert_eq!(
            rel_de_portatil("pixpin:files/guardados/1_a.jpg"),
            Some("guardados/1_a.jpg")
        );
        // Caso negativo: un archivo de este equipo no llega de ningun sitio.
        assert_eq!(rel_de_portatil("archivos/1_a.jpg"), None);
        assert_eq!(rel_de_portatil("pixpin:files/"), None);
    }

    #[test]
    fn sin_nada_a_medias_no_hay_nada_y_con_previa_si() {
        let raiz = dir("previa");
        assert!(!hay_algo(&raiz));
        let l = mirar(&raiz, "guardados/f.jpg");
        assert!(!l.algo());
        assert_eq!(l.fraccion(), None);
        previas::guardar(&raiz, "guardados/f.jpg", Some(b"jpeg"));
        assert!(hay_algo(&raiz));
        let l = mirar(&raiz, "guardados/f.jpg");
        assert_eq!(l.previa.as_deref(), Some(&b"jpeg"[..]));
        assert!(l.algo());
        // Caso negativo: la previa de una no vale para otra.
        assert!(!mirar(&raiz, "guardados/g.jpg").algo());
    }

    #[test]
    fn a_medias_dice_cuanto_llego() {
        let raiz = dir("hueco");
        let origen = raiz.join("origen.bin");
        let datos: Vec<u8> = (0..(TROZO as usize * 2 + 100))
            .map(|i| (i % 251) as u8)
            .collect();
        std::fs::write(&origen, &datos).unwrap();
        let m = manifiesto(&origen, TROZO).unwrap();
        let mut p = Parcial::abrir(&raiz, "guardados/v.mp4", &m).unwrap();
        assert_eq!(mirar(&raiz, "guardados/v.mp4").fraccion(), Some(0.0));
        p.poner(&[(0, &datos[..TROZO as usize])]).1.unwrap();
        let f = mirar(&raiz, "guardados/v.mp4").fraccion().unwrap();
        assert!((f - 0.4998).abs() < 0.01, "{f}");
        assert!(hay_algo(&raiz));
    }

    #[test]
    fn pedir_la_pasa_delante() {
        let raiz = dir("pedir");
        pedir(&raiz, "guardados/en-pantalla-urgente.jpg");
        let rels = ["guardados/en-pantalla-urgente.jpg".to_string()];
        assert_eq!(urgencias::pedidos_de(rels.iter()), vec![rels[0].clone()]);
        urgencias::olvidar(&rels[0]);
    }

    fn con(f: Option<f32>, previa: bool) -> Llegando {
        Llegando {
            previa: previa.then(|| vec![1]),
            hueco: f.map(|f| Hueco {
                rel: String::new(),
                bytes: 1000,
                resumen: String::new(),
                confirmados: 0,
                trozos: 1,
                llegados: (f * 1000.0) as i64,
                seguidos: 0,
            }),
        }
    }

    #[test]
    fn las_esperas_se_miran_cada_poco_y_solo_avisan_si_cambia() {
        let mut e: Esperas<u32> = Esperas::nuevas();
        assert_eq!(e.proxima(0), None);
        e.apuntar(1, "a", &con(Some(0.1), false), 0);
        assert_eq!(e.proxima(0), Some(Esperas::<u32>::CADA));
        // Aun no toca.
        assert!(e.tocan(100).is_empty());
        assert_eq!(e.tocan(Esperas::<u32>::CADA), vec![(1, "a".to_string())]);
        // Recien mirada: no vuelve a tocar enseguida.
        assert!(e.tocan(Esperas::<u32>::CADA + 10).is_empty());
        // Lo mismo no despierta a nadie; otro punto o la previa, si.
        assert!(!e.cambio(&1, &con(Some(0.105), false)));
        assert!(e.cambio(&1, &con(Some(0.4), false)));
        assert!(e.cambio(&1, &con(Some(0.4), true)));
        assert!(!e.cambio(&1, &con(Some(0.4), true)));
        // Caso negativo: una que no se espera no cambia.
        assert!(!e.cambio(&9, &con(Some(0.9), true)));
        e.quitar(&1);
        assert!(e.is_empty());
    }

    #[test]
    fn las_esperas_tienen_tope_y_caducan() {
        let mut e: Esperas<usize> = Esperas::nuevas();
        let tope = Esperas::<usize>::TOPE;
        for k in 0..tope + 3 {
            e.apuntar(k, "x", &Llegando::default(), k as i64);
        }
        assert_eq!(e.len(), tope);
        // Fuera las mas viejas.
        assert!(!e.contiene(&0) && !e.contiene(&2) && e.contiene(&3));
        // Volver a apuntarla la renueva, sin duplicarla.
        e.apuntar(3, "x", &Llegando::default(), 1_000);
        assert_eq!(e.len(), tope);
        let tarde = Esperas::<usize>::CADUCA + 500;
        let tocan = e.tocan(tarde);
        assert_eq!(tocan.len(), 1, "solo la renovada sigue: {tocan:?}");
        assert_eq!(tocan[0].0, 3);
    }
}
