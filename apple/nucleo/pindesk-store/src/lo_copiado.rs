//! **«Pinear lo copiado»**: que se hace con lo que hay en el portapapeles
//! (el dueno, 6-dic-2026: «para lo del pin de texto, que no sea uno
//! especifico para el texto sino que sea uno para todo elemento copiado en
//! el portapapeles y lo quiera hacer pin»).
//!
//! Un solo comando (`pinear-portapapeles`) para todo:
//!
//! - **una imagen** (una captura, lo copiado de un navegador) sale como pin
//!   de imagen;
//! - **archivos** copiados en el Explorador salen uno a uno como al
//!   abrirlos con doble clic: una foto como foto, un PDF o un video en su
//!   visor flotante, lo demas como ficha;
//! - **texto** (tambien el de un HTML o un RTF copiado sin texto plano) sale
//!   como nota, salvo que sea una palabra magica sola («timer 5m», «crono»,
//!   «todo»), un color o una tabla: entonces su herramienta, su muestra o su
//!   tabla;
//! - **nada que pinear** (vacio, un formato ajeno, texto en blanco) abre la
//!   cajita de escribir (la del antiguo «Pin de texto…», con las palabras
//!   magicas y el «Se abrira: …»), para escribir alli lo que se quiere
//!   dejar flotando.
//!
//! Aqui esta solo la decision, sin Windows, para poder probarla; leer el
//! portapapeles y sacar el pin es de la aplicacion.

/// Lo que hay en el portapapeles, en lo que importa para decidir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copiado<'a> {
    /// Vacio o con un formato que PinDesk no lee.
    Nada,
    Imagen {
        ancho: u32,
        alto: u32,
    },
    /// Cuantas rutas trae (`CF_HDROP`).
    Rutas(usize),
    /// El texto plano, o el de un HTML o un RTF.
    Texto(&'a str),
}

/// Lo que hay que hacer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueHacer {
    PinearImagen,
    /// Cada ruta como al abrirla con doble clic.
    PinearRutas,
    /// Nota, o la herramienta de su palabra magica, su color o su tabla.
    PinearTexto,
    /// No hay nada que pinear: la cajita para escribirlo.
    AbrirCaja,
}

/// **Que hacer con lo copiado.**
pub fn que_hacer(c: Copiado<'_>) -> QueHacer {
    match c {
        Copiado::Imagen { ancho, alto } if ancho > 0 && alto > 0 => QueHacer::PinearImagen,
        Copiado::Rutas(n) if n > 0 => QueHacer::PinearRutas,
        Copiado::Texto(t) if !t.trim().is_empty() => QueHacer::PinearTexto,
        _ => QueHacer::AbrirCaja,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_cosa_copiada_sale_como_lo_suyo() {
        assert_eq!(
            que_hacer(Copiado::Imagen {
                ancho: 800,
                alto: 600
            }),
            QueHacer::PinearImagen
        );
        assert_eq!(que_hacer(Copiado::Rutas(3)), QueHacer::PinearRutas);
        assert_eq!(
            que_hacer(Copiado::Texto("Comprar acero")),
            QueHacer::PinearTexto
        );
        // Las palabras magicas tambien son texto: su herramienta la elige
        // quien lo pinea (`magia::clasificar`).
        assert_eq!(que_hacer(Copiado::Texto("timer 5m")), QueHacer::PinearTexto);
        assert_eq!(que_hacer(Copiado::Texto("#FF8800")), QueHacer::PinearTexto);
    }

    #[test]
    fn sin_nada_que_pinear_se_abre_la_cajita() {
        assert_eq!(que_hacer(Copiado::Nada), QueHacer::AbrirCaja);
        // Casos negativos: lo que parece algo pero no se puede pinear.
        assert_eq!(que_hacer(Copiado::Texto("")), QueHacer::AbrirCaja);
        assert_eq!(que_hacer(Copiado::Texto(" \r\n\t ")), QueHacer::AbrirCaja);
        assert_eq!(que_hacer(Copiado::Rutas(0)), QueHacer::AbrirCaja);
        assert_eq!(
            que_hacer(Copiado::Imagen { ancho: 0, alto: 40 }),
            QueHacer::AbrirCaja
        );
    }
}
