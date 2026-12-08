//! **La tinta ya pintada en una imagen** (Android `41002daa` y `daafe173`,
//! `ui/TintaEnImagen.kt`; el usuario: «una raya hace ir a tirones al
//! desplazar»). Lo anotado de cada hoja del lector se mueve como **una
//! imagen del tamano de la tinta**, hecha una vez, en vez de volver a trazar
//! cada raya en cada fotograma mientras se desplaza, se lanza o se acerca.
//! Quieto (y anotando) se pinta en vectores, nitido.
//!
//! Aqui va la logica sin Direct2D, para probarla: que caja de la hoja cubre
//! la imagen ([`caja_de_la_imagen`]), a que escala se pinta ([`escala`],
//! con un tope de pixeles y de lado), si la que hay sirve para la escala de
//! ahora ([`sirve`]) y la cache con su tope de memoria que suelta lo menos
//! usado ([`TintaEnImagen`], con [`crate::cupo::Cupo`]). Que sigue siendo
//! de lo que hay lo dice la `huella` que da quien llama (las versiones de lo
//! dibujado y como se pinta): con otra, no vale.

use std::collections::HashMap;

use crate::cupo::Cupo;

/// Una caja `(x0, y0, x1, y1)` en unidades de la hoja.
pub type CajaHoja = (f32, f32, f32, f32);

/// Lo que se deja alrededor de la tinta (el grosor de las rayas, las
/// puntas de flecha), en unidades de la hoja.
pub const MARGEN: f32 = 24.0;

/// Lo mas que mide una imagen de lado (Direct2D admite 16384; mas, ni
/// hace falta ni cabe en las graficas integradas viejas).
pub const LADO_MAXIMO: u32 = 8192;

/// **La caja de la imagen**: la de la tinta (`tinta`, sin el grosor) mas
/// `margen`, dentro de la hoja con sus margenes de anotar (`hoja`). `None`
/// sin tinta o si no cae nada dentro.
pub fn caja_de_la_imagen(tinta: Option<CajaHoja>, hoja: CajaHoja, margen: f32) -> Option<CajaHoja> {
    let (a, b, c, d) = tinta?;
    if ![a, b, c, d, margen].iter().all(|v| v.is_finite()) {
        return None;
    }
    let caja = (
        (a - margen).max(hoja.0),
        (b - margen).max(hoja.1),
        (c + margen).min(hoja.2),
        (d + margen).min(hoja.3),
    );
    let valida = [caja.0, caja.1, caja.2, caja.3]
        .iter()
        .all(|v| v.is_finite());
    (valida && caja.2 > caja.0 && caja.3 > caja.1).then_some(caja)
}

/// **A que escala se pinta** una caja de `ancho` x `alto` unidades vista a
/// `s` pixeles por unidad: la de la pantalla, salvo que pase de
/// `tope_pixeles` o de [`LADO_MAXIMO`] de lado (entonces menos: al moverse
/// se ve algo mas blanda, y quieta vuelve en vectores). `None` si no hay
/// nada que pintar.
pub fn escala(ancho: f32, alto: f32, s: f32, tope_pixeles: u64) -> Option<f32> {
    if !(ancho.is_finite() && alto.is_finite() && s.is_finite())
        || ancho <= 0.0
        || alto <= 0.0
        || s <= 0.0
    {
        return None;
    }
    let lado = LADO_MAXIMO as f32;
    let por_pixeles = ((tope_pixeles as f64) / (ancho as f64 * alto as f64)).sqrt() as f32;
    let z = s.min(por_pixeles).min(lado / ancho).min(lado / alto);
    (z * ancho >= 1.0 && z * alto >= 1.0).then_some(z)
}

/// Los pixeles de la imagen de una caja de `ancho` x `alto` a la escala `z`.
pub fn tamano(ancho: f32, alto: f32, z: f32) -> (u32, u32) {
    let lado = LADO_MAXIMO as f32;
    (
        (ancho * z).ceil().clamp(1.0, lado) as u32,
        (alto * z).ceil().clamp(1.0, lado) as u32,
    )
}

/// **Si una imagen hecha a `hecha` sirve para la escala que se quiere**
/// ahora (`quiero`, la de [`escala`]): entre dos tercios y vez y media,
/// como las realizaciones de la tinta. Fuera de eso, se rehace al parar.
pub fn sirve(hecha: f32, quiero: f32) -> bool {
    quiero > 0.0 && (0.67..=1.5).contains(&(hecha / quiero))
}

/// **El tope de memoria de las imagenes de la tinta** con la memoria del
/// equipo: 1/64, entre 16 y 96 MB; en un equipo justo (`cuidadoso`), 1/96 y
/// entre 12 y 32 MB. Sin saber la memoria, como uno de 8 GB.
pub fn tope_de_memoria(memoria_total: u64, cuidadoso: bool) -> usize {
    let total = if memoria_total == 0 {
        8 << 30
    } else {
        memoria_total
    };
    let tope = if cuidadoso {
        (total / 96).clamp(12 << 20, 32 << 20)
    } else {
        (total / 64).clamp(16 << 20, 96 << 20)
    };
    tope as usize
}

/// Lo mas que mide una imagen: la cuarta parte del tope (caben varias
/// hojas), y nunca mas de 4K x 2.
pub fn tope_de_pixeles(tope_de_memoria: usize) -> u64 {
    ((tope_de_memoria / 4 / 4) as u64).min(3840 * 2160 * 2)
}

struct Hecha<B> {
    huella: u64,
    escala: f32,
    caja: CajaHoja,
    mapa: B,
}

/// **Las imagenes de la tinta de cada hoja**, con su tope de memoria (lo
/// usado en el fotograma en curso no se suelta).
pub struct TintaEnImagen<B> {
    hechas: HashMap<usize, Hecha<B>>,
    cupo: Cupo<usize>,
    tope: usize,
}

impl<B> TintaEnImagen<B> {
    pub fn nueva(tope: usize) -> Self {
        Self {
            hechas: HashMap::new(),
            cupo: Cupo::nuevo(tope),
            tope,
        }
    }

    pub fn tope_de_pixeles(&self) -> u64 {
        tope_de_pixeles(self.tope)
    }

    pub fn nuevo_fotograma(&mut self) {
        self.cupo.nuevo_fotograma();
    }

    /// **La imagen de la hoja `i` para ponerla**, si es de lo que hay
    /// (`huella`): el mapa, su caja en la hoja y su escala.
    pub fn para_poner(&mut self, i: usize, huella: u64) -> Option<(&B, CajaHoja, f32)> {
        let h = self.hechas.get(&i).filter(|h| h.huella == huella)?;
        self.cupo.usar(&i);
        Some((&h.mapa, h.caja, h.escala))
    }

    /// Si hay imagen de la hoja `i` de lo que hay (`huella`), a la escala
    /// que sea: moviendose basta (se estira); se rehace al parar.
    pub fn tiene(&self, i: usize, huella: u64) -> bool {
        self.hechas.get(&i).is_some_and(|h| h.huella == huella)
    }

    /// **Si hay que (re)hacer la de la hoja `i`**: no hay, es de otra
    /// huella, o su escala ya no sirve para `quiero`.
    pub fn falta(&self, i: usize, huella: u64, quiero: f32) -> bool {
        self.hechas
            .get(&i)
            .is_none_or(|h| h.huella != huella || !sirve(h.escala, quiero))
    }

    /// Guarda la imagen de la hoja `i`. Devuelve las hojas que se soltaron
    /// por el tope.
    pub fn guardar(
        &mut self,
        i: usize,
        huella: u64,
        escala: f32,
        caja: CajaHoja,
        mapa: B,
        bytes: usize,
    ) -> Vec<usize> {
        self.hechas.insert(
            i,
            Hecha {
                huella,
                escala,
                caja,
                mapa,
            },
        );
        let fuera = self.cupo.meter(i, bytes);
        for k in &fuera {
            self.hechas.remove(k);
        }
        fuera
    }

    pub fn quitar(&mut self, i: usize) {
        self.hechas.remove(&i);
        self.cupo.quitar(&i);
    }

    /// A la mitad (poca memoria): se va lo menos usado.
    pub fn a_la_mitad(&mut self) {
        for k in self.cupo.a_la_mitad() {
            self.hechas.remove(&k);
        }
    }

    pub fn vaciar(&mut self) {
        let todas: Vec<usize> = self.hechas.keys().copied().collect();
        for i in todas {
            self.quitar(i);
        }
    }

    pub fn cuantas(&self) -> usize {
        self.hechas.len()
    }

    pub fn bytes(&self) -> usize {
        self.cupo.usado()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_caja_es_la_de_la_tinta_con_margen_dentro_de_la_hoja() {
        let hoja = (-200.0, 0.0, 1200.0, 1414.0);
        assert_eq!(
            caja_de_la_imagen(Some((100.0, 100.0, 300.0, 200.0)), hoja, 24.0),
            Some((76.0, 76.0, 324.0, 224.0))
        );
        // Pegada al borde: no se sale de la hoja ni de sus margenes.
        assert_eq!(
            caja_de_la_imagen(Some((-210.0, 0.0, 10.0, 1500.0)), hoja, 24.0),
            Some((-200.0, 0.0, 34.0, 1414.0))
        );
        // Sin tinta, o toda fuera: nada.
        assert_eq!(caja_de_la_imagen(None, hoja, 24.0), None);
        assert_eq!(
            caja_de_la_imagen(Some((2000.0, 0.0, 2100.0, 10.0)), hoja, 24.0),
            None
        );
        assert_eq!(
            caja_de_la_imagen(Some((f32::NAN, 0.0, 1.0, 1.0)), hoja, 24.0),
            None
        );
    }

    #[test]
    fn la_escala_es_la_de_la_pantalla_con_tope() {
        // Una raya pequena: a la escala de la pantalla, tal cual.
        assert_eq!(escala(200.0, 100.0, 3.0, 8_000_000), Some(3.0));
        // Toda una hoja A3 muy de cerca: cabe en el tope de pixeles.
        let z = escala(1000.0, 1414.0, 8.0, 8_000_000).unwrap();
        assert!(z < 8.0);
        let (w, h) = tamano(1000.0, 1414.0, z);
        assert!(u64::from(w) * u64::from(h) <= 8_010_000, "{w}x{h}");
        // Y de lado: una tira muy larga no pasa de LADO_MAXIMO.
        let z = escala(10.0, 5000.0, 4.0, u64::MAX).unwrap();
        assert!(tamano(10.0, 5000.0, z).1 <= LADO_MAXIMO);
        // Nada que pintar.
        assert_eq!(escala(0.0, 10.0, 1.0, 1000), None);
        assert_eq!(escala(10.0, 10.0, f32::NAN, 1000), None);
    }

    #[test]
    fn sirve_entre_dos_tercios_y_vez_y_media() {
        assert!(sirve(2.0, 2.0));
        assert!(sirve(1.4, 2.0));
        assert!(sirve(2.9, 2.0));
        assert!(!sirve(1.0, 2.0), "acercado el doble: borrosa, se rehace");
        assert!(!sirve(4.0, 2.0), "alejado a la mitad: de sobra, se rehace");
        assert!(!sirve(1.0, 0.0));
    }

    #[test]
    fn el_tope_va_con_la_memoria() {
        assert_eq!(tope_de_memoria(16 << 30, false), 96 << 20);
        assert_eq!(tope_de_memoria(4 << 30, false), 64 << 20);
        assert_eq!(tope_de_memoria(4 << 30, true), 32 << 20);
        assert_eq!(tope_de_memoria(2 << 30, true), (2usize << 30) / 96);
        assert_eq!(tope_de_memoria(0, false), 96 << 20, "como uno de 8 GB");
        assert!(tope_de_pixeles(64 << 20) <= 3840 * 2160 * 2);
    }

    #[test]
    fn la_cache_vale_con_su_huella_y_suelta_lo_menos_usado() {
        let mut t: TintaEnImagen<&str> = TintaEnImagen::nueva(1000);
        assert!(t.falta(0, 7, 2.0));
        t.guardar(0, 7, 2.0, (0.0, 0.0, 10.0, 10.0), "hoja 0", 600);
        assert!(!t.falta(0, 7, 2.0));
        assert!(!t.falta(0, 7, 2.5), "algo acercada sirve");
        assert!(t.falta(0, 8, 2.0), "otra huella: lo anotado cambio");
        assert!(t.falta(0, 7, 4.0), "el doble de cerca: se rehace");
        assert!(t.tiene(0, 7), "pero moviendose basta, estirada");
        assert!(!t.tiene(0, 8));
        assert!(!t.tiene(1, 7));
        assert_eq!(
            t.para_poner(0, 7).map(|(m, _, z)| (*m, z)),
            Some(("hoja 0", 2.0))
        );
        assert!(t.para_poner(0, 8).is_none());
        // Otra hoja en otro fotograma: no cabe y se va la de antes.
        t.nuevo_fotograma();
        let fuera = t.guardar(1, 3, 1.0, (0.0, 0.0, 5.0, 5.0), "hoja 1", 600);
        assert_eq!(fuera, vec![0]);
        assert_eq!(t.cuantas(), 1);
        assert_eq!(t.bytes(), 600);
        t.vaciar();
        assert_eq!((t.cuantas(), t.bytes()), (0, 0));
    }
}
