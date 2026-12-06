//! **Cuando una vista se copia de su mapa y cuando se pinta** (9-nov-2026).
//!
//! La regla de `pindesk_render::mapa_de_vista`, sin Direct2D, para probarla
//! en Linux: cada vista previa de un dibujo (sus trazos, sus rellenos, su
//! grafito) se pinta UNA vez a un mapa de bits del tamano exacto al que se ve
//! y despues solo se copia, que es lo que hace Telegram con cada imagen.
//!
//! - **La llave** ([`ClaveMapa`]) es lo pintado (`contenido`, que da quien
//!   pinta: su mensaje, la version de su vista, el tema), el tamano de la
//!   caja y la fraccion de pixel en que cae. Desplazar la conversacion un
//!   numero entero de pixeles no cambia la llave; cambiar el ancho, la escala
//!   de la pantalla o medio pixel, si.
//! - **El mapa se hace la segunda vez que se ve la misma llave**, en otro
//!   fotograma: lo que cambia en cada uno (arrastrar el borde de la ventana,
//!   una animacion, el dibujo que se esta trazando) se pinta como antes y
//!   no llena la memoria de video de mapas que no se vuelven a usar.
//! - Como mucho [`MapasDeVista::nueva`]`(.., por_fotograma)` mapas nuevos por
//!   fotograma; los demas, ese fotograma como antes y su mapa en otro.
//! - **Tope de peso** con [`crate::LruPorPeso`]: se suelta lo que hace mas
//!   que no se ve, nunca lo de este fotograma.
//! - Un mapa que no se pudo hacer (sin memoria de video) no se vuelve a
//!   intentar con esa llave.

use std::collections::HashMap;

use crate::LruPorPeso;

/// Lo que hace distinto el mapa de una vista.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaveMapa {
    /// Lo pintado, segun quien pinta.
    pub contenido: u64,
    /// El ancho y el alto de la caja (bits del `f32`).
    pub caja: (u32, u32),
    /// La fraccion de pixel de su esquina en el destino (bits del `f32`).
    pub fraccion: (u32, u32),
}

/// **Donde cae el mapa en el destino**: la esquina en un pixel entero y el
/// tamano en pixeles que cubre la caja entera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sitio {
    pub x: f32,
    pub y: f32,
    pub ancho: u32,
    pub alto: u32,
}

impl Sitio {
    /// El sitio de una caja que en el destino empieza en `(x, y)` y mide
    /// `ancho` x `alto` pixeles. `None` si no tiene tamano, o si pasa del
    /// lado maximo de un bitmap o de `max_pixeles`: entonces se pinta como
    /// antes.
    pub fn de(
        x: f32,
        y: f32,
        ancho: f32,
        alto: f32,
        lado_maximo: u32,
        max_pixeles: u64,
    ) -> Option<Sitio> {
        if !(x.is_finite() && y.is_finite() && ancho > 0.0 && alto > 0.0) {
            return None;
        }
        let (x0, y0) = (x.floor(), y.floor());
        let (x1, y1) = ((x + ancho).ceil(), (y + alto).ceil());
        if !(x1.is_finite() && y1.is_finite()) {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        if w < 1.0 || h < 1.0 || w > lado_maximo as f32 || h > lado_maximo as f32 {
            return None;
        }
        let (w, h) = (w as u32, h as u32);
        if w as u64 * h as u64 > max_pixeles {
            return None;
        }
        Some(Sitio {
            x: x0,
            y: y0,
            ancho: w,
            alto: h,
        })
    }

    /// Lo que pesa su mapa (BGRA, cuatro bytes por pixel).
    pub fn bytes(&self) -> usize {
        self.ancho as usize * self.alto as usize * 4
    }
}

impl ClaveMapa {
    /// La llave de `contenido` pintado en una caja que en el destino
    /// empieza en `(x, y)` y mide `ancho` x `alto`.
    pub fn de(contenido: u64, x: f32, y: f32, ancho: f32, alto: f32) -> ClaveMapa {
        ClaveMapa {
            contenido,
            caja: (ancho.to_bits(), alto.to_bits()),
            fraccion: ((x - x.floor()).to_bits(), (y - y.floor()).to_bits()),
        }
    }
}

/// Que hacer con una vista en este fotograma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Toca<V> {
    /// Copiar su mapa, que ya esta.
    Copiar(V),
    /// Pintarla a un mapa nuevo (y copiarlo).
    Hacer,
    /// Pintarla como antes.
    Pintar,
}

/// Fotograma que nunca llega: lo que no se pudo hacer.
const NUNCA: u64 = u64::MAX;
/// Cuantas llaves vistas sin mapa se recuerdan antes de olvidar las viejas.
const MAX_VISTAS: usize = 4096;

/// Los mapas de las vistas y las llaves vistas que aun no tienen.
#[derive(Debug)]
pub struct MapasDeVista<V> {
    mapas: LruPorPeso<ClaveMapa, V>,
    /// La llave y el fotograma en que se vio sin mapa (o [`NUNCA`]).
    vistas: HashMap<ClaveMapa, u64>,
    por_fotograma: u32,
    /// El fotograma de `hechos` y cuantos mapas se hicieron en el.
    fotograma: u64,
    hechos: u32,
}

impl<V: Clone> MapasDeVista<V> {
    pub fn nueva(tope_bytes: usize, por_fotograma: u32) -> Self {
        Self {
            mapas: LruPorPeso::nueva(tope_bytes),
            vistas: HashMap::new(),
            por_fotograma,
            fotograma: 0,
            hechos: 0,
        }
    }

    /// **Que toca con `clave` en el fotograma `ahora`** (ver el modulo).
    /// Un [`Toca::Hacer`] cuenta para el tope del fotograma: quien lo recibe
    /// lo guarda con [`Self::guardar`] o avisa con [`Self::no_se_pudo`].
    pub fn que_toca(&mut self, clave: ClaveMapa, ahora: u64) -> Toca<V> {
        if let Some(v) = self.mapas.usar(&clave, ahora) {
            return Toca::Copiar(v.clone());
        }
        if self.fotograma != ahora {
            self.fotograma = ahora;
            self.hechos = 0;
        }
        match self.vistas.get(&clave) {
            Some(&visto) if visto < ahora => {
                if self.hechos >= self.por_fotograma {
                    return Toca::Pintar;
                }
                self.hechos += 1;
                Toca::Hacer
            }
            Some(_) => Toca::Pintar,
            None => {
                if self.vistas.len() >= MAX_VISTAS {
                    // Las que hace mas que no se ven; las que no se pudieron
                    // hacer se quedan apuntadas.
                    self.vistas
                        .retain(|_, v| *v == NUNCA || v.saturating_add(120) >= ahora);
                    if self.vistas.len() >= MAX_VISTAS {
                        self.vistas.clear();
                    }
                }
                self.vistas.insert(clave, ahora);
                Toca::Pintar
            }
        }
    }

    /// Guarda el mapa hecho para `clave`, que pesa `peso`.
    pub fn guardar(&mut self, clave: ClaveMapa, mapa: V, peso: usize, ahora: u64) {
        self.vistas.remove(&clave);
        self.mapas.meter(clave, mapa, peso, ahora);
    }

    /// El mapa de `clave` no se pudo hacer: no se vuelve a intentar.
    pub fn no_se_pudo(&mut self, clave: ClaveMapa) {
        self.vistas.insert(clave, NUNCA);
    }

    /// Todo fuera: el dispositivo se perdio y los mapas ya no valen.
    pub fn vaciar(&mut self) {
        self.mapas.vaciar();
        self.vistas.clear();
    }

    /// Falta memoria ([`crate::presion`]): fuera los mapas que no se ven
    /// (los de `ahora` y el anterior se quedan) y las llaves apuntadas.
    pub fn aligerar(&mut self, ahora: u64) -> usize {
        self.vistas.retain(|_, v| *v == NUNCA);
        self.mapas.aligerar(ahora)
    }

    /// Falta memoria con PinDesk delante ([`crate::presion::Recorte::Mitad`]):
    /// los mapas, a la mitad (se van los que hace mas que no se ven).
    pub fn a_la_mitad(&mut self, ahora: u64) -> usize {
        self.mapas.a_la_mitad(ahora)
    }

    /// Lo que pesan los mapas guardados.
    pub fn peso(&self) -> usize {
        self.mapas.peso()
    }

    pub fn cuantos(&self) -> usize {
        self.mapas.cuantos()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const LADO: u32 = 16384;

    #[test]
    fn el_sitio_cubre_la_caja_entera_desde_un_pixel_entero() {
        let s = Sitio::de(10.25, 20.5, 100.0, 50.0, LADO, u64::MAX).expect("cabe");
        assert_eq!((s.x, s.y), (10.0, 20.0));
        // De 10,25 a 110,25: once pixeles mas de cien.
        assert_eq!((s.ancho, s.alto), (101, 51));
        assert_eq!(s.bytes(), 101 * 51 * 4);
        // En pixeles enteros, justo la caja.
        let s = Sitio::de(4.0, 8.0, 30.0, 20.0, LADO, u64::MAX).expect("cabe");
        assert_eq!((s.x, s.y, s.ancho, s.alto), (4.0, 8.0, 30, 20));
        // Negativo (encima del borde de la ventana): igual.
        let s = Sitio::de(-3.5, -0.5, 10.0, 10.0, LADO, u64::MAX).expect("cabe");
        assert_eq!((s.x, s.y, s.ancho, s.alto), (-4.0, -1.0, 11, 11));
    }

    #[test]
    fn lo_que_no_cabe_o_no_mide_nada_se_pinta_como_antes() {
        assert!(Sitio::de(0.0, 0.0, 0.0, 10.0, LADO, u64::MAX).is_none());
        assert!(Sitio::de(0.0, 0.0, 10.0, -1.0, LADO, u64::MAX).is_none());
        assert!(Sitio::de(f32::NAN, 0.0, 10.0, 10.0, LADO, u64::MAX).is_none());
        assert!(Sitio::de(0.0, 0.0, 5000.0, 10.0, 4096, u64::MAX).is_none());
        assert!(Sitio::de(0.0, 0.0, 2000.0, 2001.0, LADO, 4_000_000).is_none());
        assert!(Sitio::de(0.0, 0.0, 2000.0, 2000.0, LADO, 4_000_000).is_some());
    }

    #[test]
    fn la_llave_no_cambia_al_desplazar_pixeles_enteros() {
        let a = ClaveMapa::de(7, 10.5, 100.0, 260.0, 180.0);
        // La conversacion bajo 37 pixeles: el mismo mapa.
        assert_eq!(a, ClaveMapa::de(7, 10.5, 137.0, 260.0, 180.0));
        assert_eq!(a, ClaveMapa::de(7, 10.5, -63.0, 260.0, 180.0));
        // Medio pixel, otro tamano u otro contenido: otro.
        assert_ne!(a, ClaveMapa::de(7, 10.5, 100.5, 260.0, 180.0));
        assert_ne!(a, ClaveMapa::de(7, 10.5, 100.0, 261.0, 180.0));
        assert_ne!(a, ClaveMapa::de(7, 10.5, 100.0, 260.0, 180.5));
        assert_ne!(a, ClaveMapa::de(8, 10.5, 100.0, 260.0, 180.0));
    }

    #[test]
    fn el_mapa_se_hace_la_segunda_vez_que_se_ve_en_otro_fotograma() {
        let mut m: MapasDeVista<&str> = MapasDeVista::nueva(1 << 20, 4);
        let k = ClaveMapa::de(1, 0.0, 0.0, 10.0, 10.0);
        assert_eq!(m.que_toca(k, 1), Toca::Pintar, "la primera, como antes");
        assert_eq!(m.que_toca(k, 1), Toca::Pintar, "el mismo fotograma tampoco");
        assert_eq!(m.que_toca(k, 2), Toca::Hacer);
        m.guardar(k, "mapa", 400, 2);
        assert_eq!(m.que_toca(k, 3), Toca::Copiar("mapa"));
        assert_eq!(m.cuantos(), 1);
        assert_eq!(m.peso(), 400);
    }

    #[test]
    fn lo_que_cambia_en_cada_fotograma_nunca_hace_mapa() {
        // Redimensionando: cada fotograma su ancho.
        let mut m: MapasDeVista<()> = MapasDeVista::nueva(1 << 20, 4);
        for f in 1..50u64 {
            let k = ClaveMapa::de(1, 0.0, 0.0, 100.0 + f as f32, 10.0);
            assert_eq!(m.que_toca(k, f), Toca::Pintar);
        }
        assert_eq!(m.cuantos(), 0);
    }

    #[test]
    fn como_mucho_unos_pocos_mapas_por_fotograma() {
        let mut m: MapasDeVista<()> = MapasDeVista::nueva(1 << 20, 2);
        let k = |i: u64| ClaveMapa::de(i, 0.0, 0.0, 10.0, 10.0);
        for i in 0..5 {
            m.que_toca(k(i), 1);
        }
        let toca: Vec<Toca<()>> = (0..5).map(|i| m.que_toca(k(i), 2)).collect();
        assert_eq!(
            toca,
            vec![
                Toca::Hacer,
                Toca::Hacer,
                Toca::Pintar,
                Toca::Pintar,
                Toca::Pintar
            ]
        );
        // Los que faltaron, en el siguiente.
        assert_eq!(m.que_toca(k(2), 3), Toca::Hacer);
    }

    #[test]
    fn lo_que_no_se_pudo_hacer_no_se_reintenta() {
        let mut m: MapasDeVista<()> = MapasDeVista::nueva(1 << 20, 4);
        let k = ClaveMapa::de(3, 0.0, 0.0, 10.0, 10.0);
        m.que_toca(k, 1);
        assert_eq!(m.que_toca(k, 2), Toca::Hacer);
        m.no_se_pudo(k);
        for f in 3..10 {
            assert_eq!(m.que_toca(k, f), Toca::Pintar);
        }
    }

    #[test]
    fn pasado_el_tope_se_suelta_el_mapa_que_hace_mas_que_no_se_ve() {
        let mut m: MapasDeVista<u64> = MapasDeVista::nueva(1000, 8);
        let k = |i: u64| ClaveMapa::de(i, 0.0, 0.0, 10.0, 10.0);
        for i in 0..3u64 {
            m.guardar(k(i), i, 400, i);
        }
        // El 0 se fue para hacer sitio al 2; el 1 es del fotograma de antes
        // y se queda.
        assert_eq!(m.cuantos(), 2, "{m:?}");
        assert_eq!(m.que_toca(k(1), 3), Toca::Copiar(1));
        assert_eq!(m.que_toca(k(2), 3), Toca::Copiar(2));
        m.vaciar();
        assert_eq!((m.cuantos(), m.peso()), (0, 0));
    }
}
