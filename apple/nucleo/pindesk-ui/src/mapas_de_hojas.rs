//! **Las hojas de un Word o un PowerPoint, pintadas una vez a un mapa de
//! bits** (9-nov-2026). El lector de PDF pintaba las hojas de Office en
//! vectores en cada fotograma: por cada trozo de texto, buscar sus glifos y
//! un `DrawGlyphRun`; en un i3 de tercera generacion, desplazar una hoja
//! llena de texto costaba mas que un fotograma. Ahora cada hoja que se ve se
//! pinta una vez al aumento de ahora, como las de un PDF, y al desplazar
//! solo se copia su mapa.
//!
//! Aqui va la logica sin Direct2D, para probarla: con que se pinto cada mapa
//! ([`ClaveMapa`]), si sirve para pintar ahora ([`como_pintar`]) y la cache
//! con su presupuesto en bytes que suelta lo menos usado ([`MapasDeHojas`]).
//!
//! - **Acercando o alejando**, el mapa de antes se estira (un momento algo
//!   borroso, como las hojas de un PDF); al quedarse quieto el aumento se
//!   pinta otra vez en vectores al aumento nuevo.
//! - **Lo que cambia lo de dentro** invalida el mapa: el modo oscuro (que en
//!   Office recolorea el texto, no es una matriz de color) y el numero de
//!   hojas (los campos `NUMPAGES`). Lo que va encima de la hoja (lo elegido,
//!   lo encontrado, las marcas, la tinta, el negativo) no esta en el mapa:
//!   se pinta encima en cada fotograma, como siempre.
//! - **Demasiado grande** (muy de cerca): sin mapa, en vectores como antes.

use std::collections::HashMap;

use crate::cupo::Cupo;

/// **Con que se pinto el mapa de una hoja**: si algo de esto cambia, lo de
/// dentro ya no es lo que hay que ver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClaveMapa {
    /// Pixeles del mapa.
    pub ancho: u32,
    pub alto: u32,
    /// Pintado en modo oscuro.
    pub oscuro: bool,
    /// El numero de hojas con que se pinto (los campos `NUMPAGES`).
    pub total: u32,
}

impl ClaveMapa {
    /// Si `self` y `otra` tienen lo mismo dentro y solo cambia el tamano: el
    /// de antes se puede estirar mientras se acerca o se aleja.
    pub fn mismo_dentro(&self, otra: &ClaveMapa) -> bool {
        self.oscuro == otra.oscuro && self.total == otra.total
    }

    /// Lo que pesa en memoria (BGRA).
    pub fn bytes(&self) -> usize {
        self.ancho as usize * self.alto as usize * 4
    }
}

/// **Los pixeles del mapa de una hoja** de `ancho` x `alto` unidades a `s`
/// pixeles por unidad, redondeados hacia arriba (la hoja entera cabe).
/// `None` si no hay nada que pintar o si pasaria de `tope_pixeles` o del
/// lado mas grande que admite la GPU: entonces se pinta en vectores.
pub fn medidas_del_mapa(
    ancho: f32,
    alto: f32,
    s: f32,
    tope_pixeles: u64,
    lado_max: u32,
) -> Option<(u32, u32)> {
    let (w, h) = (ancho * s, alto * s);
    if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0) {
        return None;
    }
    let (w, h) = (w.ceil() as u64, h.ceil() as u64);
    if w * h > tope_pixeles || w > u64::from(lado_max) || h > u64::from(lado_max) {
        return None;
    }
    Some((w as u32, h as u32))
}

/// Como pintar una hoja en este fotograma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComoPintar {
    /// Copiar su mapa, que es justo el de ahora.
    Mapa,
    /// Estirar el mapa de antes (se esta acercando o alejando).
    Estirado,
    /// Pintarla otra vez a un mapa nuevo y copiarlo.
    Rehacer,
    /// En vectores, sin mapa (muy de cerca, o mientras cambia el aumento sin
    /// un mapa que estirar).
    Vectores,
}

/// **Si sirve el mapa guardado** (`guardada`) para lo que se quiere ver
/// ahora (`quiero`; `None` si seria demasiado grande). `zoom_quieto`: el
/// aumento lleva un rato sin cambiar (mientras cambia no se rehace nada: se
/// pintaria a cada muesca de la rueda para tirarlo en la siguiente).
pub fn como_pintar(
    guardada: Option<ClaveMapa>,
    quiero: Option<ClaveMapa>,
    zoom_quieto: bool,
) -> ComoPintar {
    match (guardada, quiero) {
        (Some(g), Some(q)) if g == q => ComoPintar::Mapa,
        // Acercando, aunque al final no vaya a caber: lo de antes estirado
        // hasta que se quede quieto.
        (Some(g), q) if !zoom_quieto && q.is_none_or(|q| g.mismo_dentro(&q)) => {
            ComoPintar::Estirado
        }
        (_, Some(_)) if zoom_quieto => ComoPintar::Rehacer,
        _ => ComoPintar::Vectores,
    }
}

/// Un mapa guardado: con que se pinto, a cuantos pixeles por unidad y el
/// mapa en si.
struct Guardado<B> {
    clave: ClaveMapa,
    escala: f32,
    mapa: B,
}

/// **La cache de los mapas de las hojas**, por numero de hoja, con un
/// presupuesto en bytes ([`Cupo`]): lo usado en el fotograma en curso no se
/// suelta nunca; lo demas, de lo menos usado a lo mas.
pub struct MapasDeHojas<B> {
    mapas: HashMap<usize, Guardado<B>>,
    cupo: Cupo<usize>,
}

impl<B> MapasDeHojas<B> {
    /// Una cache de `tope` bytes.
    pub fn nueva(tope: usize) -> Self {
        Self {
            mapas: HashMap::new(),
            cupo: Cupo::nuevo(tope),
        }
    }

    /// Empieza otro fotograma: lo usado hasta ahora ya se puede soltar.
    pub fn nuevo_fotograma(&mut self) {
        self.cupo.nuevo_fotograma();
    }

    /// Con que se pinto el mapa de la hoja `i`, si lo hay.
    pub fn clave(&self, i: usize) -> Option<ClaveMapa> {
        self.mapas.get(&i).map(|g| g.clave)
    }

    /// El mapa de la hoja `i`, su clave y a cuantos pixeles por unidad se
    /// pinto; lo apunta como usado en este fotograma.
    pub fn usar(&mut self, i: usize) -> Option<(ClaveMapa, f32, &B)> {
        let g = self.mapas.get(&i)?;
        self.cupo.usar(&i);
        Some((g.clave, g.escala, &g.mapa))
    }

    /// Guarda el mapa de la hoja `i` (sustituye al que hubiera) y suelta lo
    /// que no quepa. Devuelve las hojas cuyo mapa se solto.
    pub fn guardar(&mut self, i: usize, clave: ClaveMapa, escala: f32, mapa: B) -> Vec<usize> {
        self.mapas.insert(
            i,
            Guardado {
                clave,
                escala,
                mapa,
            },
        );
        let fuera = self.cupo.meter(i, clave.bytes());
        for k in &fuera {
            self.mapas.remove(k);
        }
        fuera
    }

    /// Suelta el mapa de la hoja `i`.
    pub fn quitar(&mut self, i: usize) {
        self.mapas.remove(&i);
        self.cupo.quitar(&i);
    }

    /// Suelta todos.
    pub fn vaciar(&mut self) {
        let todas: Vec<usize> = self.mapas.keys().copied().collect();
        for i in todas {
            self.quitar(i);
        }
    }

    /// Cuantos mapas hay y lo que pesan.
    pub fn cuantos(&self) -> usize {
        self.mapas.len()
    }

    pub fn bytes(&self) -> usize {
        self.cupo.usado()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn clave(ancho: u32, oscuro: bool, total: u32) -> ClaveMapa {
        ClaveMapa {
            ancho,
            alto: ancho * 3 / 2,
            oscuro,
            total,
        }
    }

    #[test]
    fn las_medidas_se_redondean_hacia_arriba_y_tienen_tope() {
        assert_eq!(
            medidas_del_mapa(1000.0, 1414.2, 0.8, 16_000_000, 16384),
            Some((800, 1132))
        );
        // Casos negativos: demasiados pixeles, un lado que la GPU no admite,
        // nada que pintar.
        assert_eq!(
            medidas_del_mapa(1000.0, 1414.0, 4.0, 16_000_000, 16384),
            None
        );
        assert_eq!(medidas_del_mapa(1000.0, 10.0, 9.0, 16_000_000, 8192), None);
        assert_eq!(
            medidas_del_mapa(1000.0, 1414.0, 0.0, 16_000_000, 16384),
            None
        );
        assert_eq!(
            medidas_del_mapa(f32::NAN, 1414.0, 1.0, 16_000_000, 16384),
            None
        );
    }

    #[test]
    fn el_mismo_mapa_se_copia() {
        let c = clave(800, false, 12);
        assert_eq!(como_pintar(Some(c), Some(c), true), ComoPintar::Mapa);
        // Tambien mientras cambia el aumento: es justo el que toca.
        assert_eq!(como_pintar(Some(c), Some(c), false), ComoPintar::Mapa);
    }

    #[test]
    fn acercando_se_estira_y_quieto_se_rehace() {
        let antes = clave(800, false, 12);
        let ahora = clave(960, false, 12);
        assert_eq!(
            como_pintar(Some(antes), Some(ahora), false),
            ComoPintar::Estirado
        );
        assert_eq!(
            como_pintar(Some(antes), Some(ahora), true),
            ComoPintar::Rehacer
        );
        // Acercando hasta que no cabe: estirado hasta pararse; parado, en
        // vectores (como antes de los mapas).
        assert_eq!(como_pintar(Some(antes), None, false), ComoPintar::Estirado);
        assert_eq!(como_pintar(Some(antes), None, true), ComoPintar::Vectores);
    }

    #[test]
    fn el_oscuro_o_el_numero_de_hojas_invalidan_el_mapa() {
        // Caso negativo: lo de dentro cambio, estirar ensenaria lo de antes.
        let antes = clave(800, false, 12);
        for ahora in [
            clave(800, true, 12),
            clave(800, false, 13),
            clave(960, true, 12),
        ] {
            assert_eq!(
                como_pintar(Some(antes), Some(ahora), true),
                ComoPintar::Rehacer
            );
            assert_eq!(
                como_pintar(Some(antes), Some(ahora), false),
                ComoPintar::Vectores
            );
        }
    }

    #[test]
    fn sin_mapa_se_pinta_quieto_y_no_mientras_cambia_el_aumento() {
        let c = clave(800, false, 12);
        assert_eq!(como_pintar(None, Some(c), true), ComoPintar::Rehacer);
        assert_eq!(como_pintar(None, Some(c), false), ComoPintar::Vectores);
        assert_eq!(como_pintar(None, None, true), ComoPintar::Vectores);
    }

    #[test]
    fn la_cache_suelta_lo_menos_usado_y_nunca_lo_que_se_ve() {
        let c = clave(100, false, 3); // 60 000 bytes
        let mut m: MapasDeHojas<u32> = MapasDeHojas::nueva(130_000);
        m.nuevo_fotograma();
        assert!(m.guardar(0, c, 1.0, 10).is_empty());
        m.nuevo_fotograma();
        assert!(m.guardar(1, c, 1.0, 11).is_empty());
        m.nuevo_fotograma();
        // Se vuelve a ver la 0: la menos usada pasa a ser la 1.
        assert!(m.usar(0).is_some());
        m.nuevo_fotograma();
        assert!(m.usar(0).is_some());
        assert_eq!(m.guardar(2, c, 1.0, 12), vec![1]);
        assert_eq!(m.clave(1), None);
        assert_eq!(m.cuantos(), 2);
        assert_eq!(m.bytes(), 120_000);
        // Caso negativo: lo del fotograma en curso no se suelta aunque no
        // quepa.
        assert!(m.guardar(3, c, 1.0, 13).is_empty());
        assert_eq!(m.cuantos(), 3);
    }

    #[test]
    fn guardar_otra_vez_sustituye_y_quitar_lleva_la_cuenta() {
        let mut m: MapasDeHojas<u32> = MapasDeHojas::nueva(1 << 30);
        m.guardar(4, clave(100, false, 3), 1.0, 1);
        m.guardar(4, clave(200, true, 3), 2.0, 2);
        assert_eq!(m.cuantos(), 1);
        assert_eq!(m.bytes(), clave(200, true, 3).bytes());
        let (k, s, b) = m.usar(4).unwrap();
        assert_eq!((k, s, *b), (clave(200, true, 3), 2.0, 2));
        m.quitar(4);
        assert_eq!((m.cuantos(), m.bytes()), (0, 0));
        m.guardar(1, clave(10, false, 1), 1.0, 1);
        m.guardar(2, clave(10, false, 1), 1.0, 2);
        m.vaciar();
        assert_eq!((m.cuantos(), m.bytes()), (0, 0));
    }
}
