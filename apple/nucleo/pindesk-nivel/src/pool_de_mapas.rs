//! **Mapas de bits para volver a usar** (3-dic-2026, Android
//! `PoolDeMapasDeBits`, `d7baa9b0`).
//!
//! Recorrer un chat con muchas fotos sube a la GPU una vista previa por foto
//! y suelta las que dejan de verse ([`crate::LruPorPeso`] y el cupo de las
//! miniaturas): crear y destruir texturas de Direct2D sin parar, que la guia
//! de Direct2D dice que es caro. Las fotos de un movil salen casi todas con
//! la misma medida (4:3 a lo ancho o a lo alto), asi que la que se suelta
//! sirve tal cual para la siguiente: se le copian los pixeles nuevos encima
//! (`CopyFromMemory`) en vez de crear otra (el `inBitmap` de Android).
//!
//! Un pool pequeno por medida, con tope de bytes: lo que no cabe se suelta
//! de verdad. Sin saber que guarda, para probarlo en Linux.

/// Un mapa guardado y lo que mide.
#[derive(Debug)]
struct Guardado<T> {
    ancho: u32,
    alto: u32,
    mapa: T,
}

/// Los mapas libres, del mas viejo al mas nuevo.
#[derive(Debug)]
pub struct PoolDeMapas<T> {
    libres: Vec<Guardado<T>>,
    bytes: usize,
    tope: usize,
    /// Cuantas veces [`PoolDeMapas::tomar`] encontro uno (registro y pruebas).
    aciertos: u64,
    fallos: u64,
}

/// Lo que pesa un mapa de `ancho` x `alto` (cuatro bytes por pixel).
pub fn bytes_de(ancho: u32, alto: u32) -> usize {
    ancho as usize * alto as usize * 4
}

impl<T> PoolDeMapas<T> {
    /// Un pool de hasta `tope` bytes.
    pub fn nuevo(tope: usize) -> Self {
        Self {
            libres: Vec::new(),
            bytes: 0,
            tope,
            aciertos: 0,
            fallos: 0,
        }
    }

    /// **Uno libre de esta medida**, si lo hay (el ultimo que se solto: es
    /// el que mas probablemente siga en la memoria de la GPU sin moverse).
    pub fn tomar(&mut self, ancho: u32, alto: u32) -> Option<T> {
        let Some(i) = self
            .libres
            .iter()
            .rposition(|g| g.ancho == ancho && g.alto == alto)
        else {
            self.fallos += 1;
            return None;
        };
        let g = self.libres.remove(i);
        self.bytes -= bytes_de(g.ancho, g.alto);
        self.aciertos += 1;
        Some(g.mapa)
    }

    /// **Lo guarda para la siguiente**. Si con el se pasa del tope, se suelta
    /// lo mas viejo; uno que solo ya no cabe no se guarda. Devuelve si se
    /// guardo.
    pub fn soltar(&mut self, ancho: u32, alto: u32, mapa: T) -> bool {
        let peso = bytes_de(ancho, alto);
        if peso == 0 || peso > self.tope {
            return false;
        }
        while self.bytes + peso > self.tope && !self.libres.is_empty() {
            let g = self.libres.remove(0);
            self.bytes -= bytes_de(g.ancho, g.alto);
        }
        self.bytes += peso;
        self.libres.push(Guardado { ancho, alto, mapa });
        true
    }

    /// Todo fuera (falta mucha memoria, o el dispositivo se perdio y los
    /// mapas ya no valen).
    pub fn vaciar(&mut self) {
        self.libres.clear();
        self.bytes = 0;
    }

    /// A la mitad: se van los mas viejos.
    pub fn a_la_mitad(&mut self) {
        let objetivo = self.bytes / 2;
        while self.bytes > objetivo && !self.libres.is_empty() {
            let g = self.libres.remove(0);
            self.bytes -= bytes_de(g.ancho, g.alto);
        }
    }

    /// Lo que pesan los guardados.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn cuantos(&self) -> usize {
        self.libres.len()
    }

    /// Cuantas veces se encontro uno y cuantas no.
    pub fn cuentas(&self) -> (u64, u64) {
        (self.aciertos, self.fallos)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_toma_uno_de_la_misma_medida_y_no_de_otra() {
        let mut p = PoolDeMapas::nuevo(10_000);
        assert!(p.soltar(10, 20, "a"));
        assert!(p.soltar(20, 10, "b"));
        assert_eq!(p.bytes(), 1_600);
        assert_eq!(p.tomar(30, 30), None, "de otra medida no hay");
        assert_eq!(p.tomar(20, 10), Some("b"));
        assert_eq!(p.tomar(20, 10), None, "ya se tomo");
        assert_eq!(p.tomar(10, 20), Some("a"));
        assert_eq!(p.bytes(), 0);
        assert_eq!(p.cuentas(), (2, 2));
    }

    #[test]
    fn de_la_misma_medida_sale_la_ultima_soltada() {
        let mut p = PoolDeMapas::nuevo(10_000);
        p.soltar(10, 10, 1);
        p.soltar(10, 10, 2);
        assert_eq!(p.tomar(10, 10), Some(2));
    }

    #[test]
    fn pasado_el_tope_se_va_lo_mas_viejo_y_lo_enorme_no_entra() {
        // Caben dos de 10x10 (400 bytes cada uno).
        let mut p = PoolDeMapas::nuevo(800);
        p.soltar(10, 10, 1);
        p.soltar(10, 10, 2);
        p.soltar(10, 10, 3);
        assert_eq!(p.cuantos(), 2);
        assert!(p.bytes() <= 800);
        assert_eq!(p.tomar(10, 10), Some(3));
        assert_eq!(p.tomar(10, 10), Some(2), "la 1, la mas vieja, se fue");
        // Caso negativo: uno mas grande que el tope no se guarda ni vacia
        // lo que hay.
        p.soltar(10, 10, 4);
        assert!(!p.soltar(100, 100, 5));
        assert_eq!(p.cuantos(), 1);
        assert!(!p.soltar(0, 10, 6), "vacio no se guarda");
    }

    #[test]
    fn a_la_mitad_y_vaciar() {
        let mut p = PoolDeMapas::nuevo(10_000);
        for i in 0..4 {
            p.soltar(10, 10, i);
        }
        p.a_la_mitad();
        assert_eq!(p.cuantos(), 2);
        assert_eq!(p.tomar(10, 10), Some(3), "se quedan las nuevas");
        p.vaciar();
        assert_eq!((p.cuantos(), p.bytes()), (0, 0));
        // A la mitad de nada es nada.
        p.a_la_mitad();
        assert_eq!(p.cuantos(), 0);
    }
}
