//! **Lo que se suelta de la memoria porque se puede volver a leer**
//! (9-nov-2026).
//!
//! Un pin de imagen guardaba sus pixeles ademas del bitmap de la GPU, por si
//! habia que rehacerlo (un filtro, el dispositivo perdido) o llevarselo
//! (copiar, arrastrar, hornear lo anotado). En un equipo con graficos
//! integrados la GPU es la misma RAM: eran dos copias todo el rato de algo
//! que ya estaba en el disco, en el PNG del almacen.
//!
//! [`Releible`] es esa regla, sin saber de imagenes ni de ficheros (asi se
//! prueba en Linux): guarda un valor que **solo se suelta si se puede volver
//! a leer** y que, leido otra vez, se queda un rato por si se vuelve a pedir
//! enseguida (hornear lo anotado pide la imagen dos veces seguidas: una para
//! asegurar la resolucion y otra para pintar).

use std::time::{Duration, Instant};

/// Un valor que se puede soltar y volver a leer de donde salio.
///
/// Mientras no se sepa de donde volver a leerlo (una captura que aun no esta
/// en el disco, una referencia del editor que no vive en el almacen), no se
/// suelta nunca: [`Releible::soltar`] no hace nada.
#[derive(Debug)]
pub struct Releible<T> {
    valor: Option<T>,
    /// Hay de donde volver a leerlo.
    releible: bool,
    /// La ultima vez que alguien lo pidio (`obtener`), para soltarlo solo
    /// cuando lleve un rato quieto. `None` es «nadie lo ha pedido desde que
    /// llego», y eso se puede soltar ya.
    pedido: Option<Instant>,
}

impl<T> Releible<T> {
    /// Con el valor en memoria y sin saber aun de donde volver a leerlo.
    pub fn nuevo(valor: T) -> Self {
        Self {
            valor: Some(valor),
            releible: false,
            pedido: None,
        }
    }

    /// Dice si hay (o deja de haber) de donde volver a leerlo. Sin eso, el
    /// valor se queda en memoria; si no estaba, se queda sin el y el
    /// siguiente `obtener` lo leera igual.
    pub fn poner_releible(&mut self, releible: bool) {
        self.releible = releible;
    }

    /// Si se puede soltar porque hay de donde volver a leerlo.
    pub fn es_releible(&self) -> bool {
        self.releible
    }

    /// Cambia el valor por otro (la misma imagen leida mejor, o una nueva ya
    /// guardada). Cuenta como recien llegado: se puede soltar ya.
    pub fn poner(&mut self, valor: T) {
        self.valor = Some(valor);
        self.pedido = None;
    }

    /// El valor si esta en memoria, sin leer nada.
    pub fn en_memoria(&self) -> Option<&T> {
        self.valor.as_ref()
    }

    /// **El valor, leyendolo con `leer` si se habia soltado.** Lo deja en
    /// memoria y apunta la hora: [`Releible::soltar_si_quieto`] no lo suelta
    /// hasta que pase el plazo. Si `leer` falla no cambia nada.
    pub fn obtener<E>(
        &mut self,
        ahora: Instant,
        leer: impl FnOnce() -> Result<T, E>,
    ) -> Result<&T, E> {
        let valor = match self.valor.take() {
            Some(v) => v,
            None => leer()?,
        };
        self.pedido = Some(ahora);
        Ok(self.valor.insert(valor))
    }

    /// Lo suelta si se puede volver a leer. Devuelve si lo solto.
    pub fn soltar(&mut self) -> bool {
        if !self.releible || self.valor.is_none() {
            return false;
        }
        self.valor = None;
        self.pedido = None;
        true
    }

    /// Lo suelta si se puede volver a leer y nadie lo ha pedido en los
    /// ultimos `plazo`. Devuelve si lo solto.
    pub fn soltar_si_quieto(&mut self, ahora: Instant, plazo: Duration) -> bool {
        let quieto = self
            .pedido
            .is_none_or(|p| ahora.saturating_duration_since(p) >= plazo);
        quieto && self.soltar()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const PLAZO: Duration = Duration::from_secs(10);

    #[test]
    fn sin_de_donde_volver_a_leerlo_no_se_suelta() {
        // Una captura que aun no esta en el disco: soltarla seria perderla.
        let mut r = Releible::nuevo(vec![1u8, 2, 3]);
        assert!(!r.soltar());
        assert!(!r.soltar_si_quieto(Instant::now() + PLAZO * 2, PLAZO));
        assert_eq!(r.en_memoria(), Some(&vec![1, 2, 3]));
    }

    #[test]
    fn con_de_donde_se_suelta_y_se_vuelve_a_leer_igual() {
        let mut r = Releible::nuevo(vec![7u8; 4]);
        r.poner_releible(true);
        assert!(r.soltar());
        assert!(r.en_memoria().is_none());
        // Soltar lo ya suelto no hace nada.
        assert!(!r.soltar());

        let mut lecturas = 0;
        let ahora = Instant::now();
        let v = r
            .obtener(ahora, || {
                lecturas += 1;
                Ok::<_, ()>(vec![7u8; 4])
            })
            .unwrap();
        assert_eq!(v, &vec![7u8; 4]);
        // En memoria, pedirlo otra vez no lee.
        r.obtener(ahora, || {
            lecturas += 1;
            Ok::<_, ()>(vec![0u8; 4])
        })
        .unwrap();
        assert_eq!(lecturas, 1);
        assert_eq!(r.en_memoria(), Some(&vec![7u8; 4]));
    }

    #[test]
    fn lo_releido_se_queda_un_rato_y_despues_se_va() {
        let mut r = Releible::nuevo(1u32);
        r.poner_releible(true);
        assert!(r.soltar());
        let t0 = Instant::now();
        r.obtener(t0, || Ok::<_, ()>(1)).unwrap();
        // Recien pedido: se queda.
        assert!(!r.soltar_si_quieto(t0 + PLAZO / 2, PLAZO));
        assert!(r.en_memoria().is_some());
        // Pedido otra vez, el plazo cuenta desde ahi.
        r.obtener(t0 + PLAZO / 2, || Ok::<_, ()>(2)).unwrap();
        assert!(!r.soltar_si_quieto(t0 + PLAZO, PLAZO));
        // Pasado el plazo, fuera.
        assert!(r.soltar_si_quieto(t0 + PLAZO / 2 + PLAZO, PLAZO));
        assert!(r.en_memoria().is_none());
    }

    #[test]
    fn lo_recien_llegado_se_puede_soltar_ya() {
        // `poner` (la imagen leida mejor) no la «pide» nadie: tras subirla a
        // la GPU se suelta en la primera ocasion.
        let mut r = Releible::nuevo(1u32);
        r.poner_releible(true);
        r.poner(2);
        assert!(r.soltar_si_quieto(Instant::now(), PLAZO));
    }

    #[test]
    fn si_no_se_puede_leer_no_cambia_nada() {
        let mut r = Releible::nuevo(1u32);
        r.poner_releible(true);
        r.soltar();
        let e = r.obtener(Instant::now(), || Err::<u32, _>("no esta"));
        assert_eq!(e, Err("no esta"));
        assert!(r.en_memoria().is_none());
        // Y lo siguiente que se lea vale.
        assert_eq!(r.obtener(Instant::now(), || Ok::<_, ()>(5)), Ok(&5));
    }

    #[test]
    fn dejar_de_ser_releible_lo_ata_a_la_memoria() {
        // La imagen cambio por una que no esta en el disco: ya no se puede
        // soltar la nueva.
        let mut r = Releible::nuevo(1u32);
        r.poner_releible(true);
        r.poner(9);
        r.poner_releible(false);
        assert!(!r.es_releible());
        assert!(!r.soltar());
        assert_eq!(r.en_memoria(), Some(&9));
    }
}
