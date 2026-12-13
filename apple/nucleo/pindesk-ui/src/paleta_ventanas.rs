//! **La paleta de las ventanas de las funciones** (11-dic-2026, el dueno:
//! «las ventanas de las demas funciones, ademas del chat —Tareas,
//! Timeline…— siempre me aparecen en modo noche. Si el chat esta en modo
//! dia, Tareas tambien tiene que estar en modo dia, y el Timeline igual, con
//! la misma UI y el mismo color de tema elegido»).
//!
//! Tareas (tablero y horario), Timeline, la galeria, Estudiar la clase,
//! Buscar todo, Grabar, Figuras, el menu rapido, Sincronizar… llevaban cada
//! una sus colores oscuros fijos (el sistema v2, `#1C1C1E`). Ahora todas
//! sacan los suyos de **un solo sitio**: esta paleta, hecha de
//!
//! - el **dia o la noche** de la app (el mismo `tema_claro` que el chat, con
//!   «Automatico» y «Sistema» siguiendo a Windows);
//! - el **juego de colores** del chat: el de Aurora o el del color del tema
//!   ([`crate::aurora::juego`]) si hay uno puesto, o el de siempre (grises
//!   neutros con el azul de siempre) si no.
//!
//! Solo datos y cuentas, sin pintar: la app los pasa a sus `Color` y los
//! cambia en vivo cuando cambia el aspecto. Los colores con significado
//! (rojo de borrar o de vencida, verde de hecho, ambar de aviso, amarillo de
//! marcado) son los mismos con cualquier color del tema; solo se oscurecen de
//! dia para que se lean sobre papel claro.
//!
//! Las pruebas recorren dia y noche × el de siempre, Aurora y cada color del
//! tema (tambien el negro puro) y piden **4,5:1** a todo texto sobre su
//! fondo y **3:1** a los iconos y bordes que tienen que verse.

use crate::aurora::Aurora;

/// Los colores de una ventana de funcion, como `0xRRGGBB` opacos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paleta {
    pub noche: bool,
    /// El papel de la ventana.
    pub fondo: u32,
    /// Un panel lateral o una cabecera, un paso por encima del papel.
    pub panel: u32,
    /// Una tarjeta en reposo, con el raton encima y ya hecha.
    pub tarjeta: u32,
    pub tarjeta_encima: u32,
    pub tarjeta_hecha: u32,
    /// Las cajas de texto y los botones normales, y con el raton encima.
    pub caja: u32,
    pub caja_encima: u32,
    /// Lo que flota: un menu, un dialogo, una ficha encima de todo.
    pub dialogo: u32,
    /// Las rayas que separan (suaves) y el contorno que tiene que verse.
    pub borde: u32,
    pub contorno: u32,
    /// Titulos y lo que se lee primero; el cuerpo de un texto largo; lo
    /// secundario (fechas, cuentas); lo apagado (pistas).
    pub texto: u32,
    pub cuerpo: u32,
    pub suave: u32,
    pub gris: u32,
    /// La tinta de los velos (pasar el raton, rayas translucidas): blanca de
    /// noche y oscura de dia. Se usa siempre con alfa.
    pub tinta: u32,
    /// El color del tema como letra, icono o anillo de foco sobre el papel.
    pub acento: u32,
    /// El color del tema lleno (la accion principal) y su letra.
    pub relleno: u32,
    pub sobre_relleno: u32,
    /// El color del tema aguado (lo elegido, una ficha puesta) y su letra.
    pub contenedor: u32,
    pub sobre_contenedor: u32,
    /// Un enlace sobre el papel.
    pub enlace: u32,
    /// Lo que se va (borrar, caducar, vencida): lleno y como letra.
    pub rojo: u32,
    pub rojo_texto: u32,
    /// Hecho, guardado: lleno y como letra.
    pub verde: u32,
    pub verde_texto: u32,
    /// Aviso, prisa: lleno y como letra.
    pub naranja: u32,
    pub naranja_texto: u32,
    /// Marcado, destacado: lleno (estrella, resalte) y como letra.
    pub amarillo: u32,
    pub amarillo_texto: u32,
}

/// Los colores con significado: rojo, verde, naranja y amarillo, de dia o
/// de noche. No cambian con el color del tema.
#[derive(Clone, Copy)]
struct Significado {
    rojo: u32,
    rojo_texto: u32,
    verde: u32,
    verde_texto: u32,
    naranja: u32,
    naranja_texto: u32,
    amarillo: u32,
    amarillo_texto: u32,
}

/// Los del sistema v2 de siempre (los de Apple de noche).
const SIGNIFICADO_NOCHE: Significado = Significado {
    rojo: 0xFF453A,
    rojo_texto: 0xFF8A80,
    verde: 0x30D158,
    verde_texto: 0x30D158,
    naranja: 0xFF9F0A,
    naranja_texto: 0xFFB340,
    amarillo: 0xFFD60A,
    amarillo_texto: 0xFFD60A,
};

/// Los mismos tintes, mas hondos, para leerse sobre papel claro.
const SIGNIFICADO_DIA: Significado = Significado {
    rojo: 0xD70015,
    rojo_texto: 0xB3000F,
    verde: 0x248A3D,
    verde_texto: 0x1B6E31,
    naranja: 0xC93400,
    naranja_texto: 0x9A3F00,
    amarillo: 0xD9A300,
    amarillo_texto: 0x7A5600,
};

const fn con_significado(mut p: Paleta, s: Significado) -> Paleta {
    p.rojo = s.rojo;
    p.rojo_texto = s.rojo_texto;
    p.verde = s.verde;
    p.verde_texto = s.verde_texto;
    p.naranja = s.naranja;
    p.naranja_texto = s.naranja_texto;
    p.amarillo = s.amarillo;
    p.amarillo_texto = s.amarillo_texto;
    p
}

/// **La de siempre de noche**: el sistema v2 tal cual (los grises de la
/// galeria, las tareas y el timeline, con el azul de siempre).
pub const CLASICA_NOCHE: Paleta = con_significado(
    Paleta {
        noche: true,
        fondo: 0x1C1C1E,
        panel: 0x232326,
        tarjeta: 0x2A2A2D,
        tarjeta_encima: 0x313134,
        tarjeta_hecha: 0x222225,
        caja: 0x2C2C2E,
        caja_encima: 0x3A3A3C,
        dialogo: 0x2C2C2E,
        borde: 0x3A3A3D,
        contorno: 0x8E8E93,
        texto: 0xF5F5F7,
        cuerpo: 0xD1D1D6,
        suave: 0xC7C7CC,
        gris: 0x98989D,
        tinta: 0xFFFFFF,
        acento: 0x0A84FF,
        relleno: 0x0060DF,
        sobre_relleno: 0xFFFFFF,
        contenedor: 0x1D3A5C,
        sobre_contenedor: 0xCDE4FF,
        enlace: 0x64D2FF,
        rojo: 0,
        rojo_texto: 0,
        verde: 0,
        verde_texto: 0,
        naranja: 0,
        naranja_texto: 0,
        amarillo: 0,
        amarillo_texto: 0,
    },
    SIGNIFICADO_NOCHE,
);

/// **La de siempre de dia**: los mismos papeles en claro (los grises claros
/// de Apple que ya usaba Buscar todo de dia), el azul un poco mas hondo para
/// leerse como letra.
pub const CLASICA_DIA: Paleta = con_significado(
    Paleta {
        noche: false,
        fondo: 0xF2F2F7,
        panel: 0xFFFFFF,
        tarjeta: 0xFFFFFF,
        tarjeta_encima: 0xEBEBF0,
        tarjeta_hecha: 0xE9E9EE,
        caja: 0xE5E5EA,
        caja_encima: 0xD8D8DD,
        dialogo: 0xFFFFFF,
        borde: 0xC7C7CC,
        contorno: 0x7C7C80,
        texto: 0x1C1C1E,
        cuerpo: 0x2C2C2E,
        suave: 0x48484A,
        gris: 0x5F5F64,
        tinta: 0x000000,
        acento: 0x0062CC,
        relleno: 0x0060DF,
        sobre_relleno: 0xFFFFFF,
        contenedor: 0xD6E8FF,
        sobre_contenedor: 0x003A80,
        enlace: 0x0062CC,
        rojo: 0,
        rojo_texto: 0,
        verde: 0,
        verde_texto: 0,
        naranja: 0,
        naranja_texto: 0,
        amarillo: 0,
        amarillo_texto: 0,
    },
    SIGNIFICADO_DIA,
);

/// **La de un juego de Aurora** o de un color del tema: los papeles de su
/// esquema (los mismos que el chat), su primario como acento y los colores
/// con significado de siempre.
pub fn de_aurora(a: &Aurora) -> Paleta {
    let e = &a.esquema;
    let base = if a.noche {
        Paleta {
            noche: true,
            fondo: e.surface,
            panel: e.surface_container_low,
            tarjeta: e.surface_container_high,
            tarjeta_encima: e.surface_container_highest,
            tarjeta_hecha: e.surface_container,
            caja: e.surface_container_highest,
            caja_encima: e.surface_bright,
            dialogo: e.surface_container_high,
            borde: e.outline_variant,
            contorno: e.outline,
            texto: e.on_surface,
            cuerpo: e.on_surface,
            suave: e.on_surface_variant,
            gris: e.on_surface_variant,
            tinta: 0xFFFFFF,
            acento: e.primary,
            relleno: a.acento_noche,
            sobre_relleno: 0xFFFFFF,
            contenedor: e.primary_container,
            sobre_contenedor: e.on_primary_container,
            enlace: a.colores.enlace,
            ..CLASICA_NOCHE
        }
    } else {
        Paleta {
            noche: false,
            fondo: e.surface,
            panel: e.surface_container_lowest,
            tarjeta: e.surface_container_lowest,
            tarjeta_encima: e.surface_container_low,
            tarjeta_hecha: e.surface_container,
            caja: e.surface_container_high,
            caja_encima: e.surface_container_highest,
            dialogo: e.surface_container_lowest,
            borde: e.outline_variant,
            contorno: e.outline,
            texto: e.on_surface,
            cuerpo: e.on_surface,
            suave: e.on_surface_variant,
            gris: e.on_surface_variant,
            tinta: 0x000000,
            acento: e.primary,
            relleno: e.primary,
            sobre_relleno: e.on_primary,
            contenedor: e.primary_container,
            sobre_contenedor: e.on_primary_container,
            enlace: a.colores.enlace,
            ..CLASICA_DIA
        }
    };
    con_significado(
        base,
        if a.noche {
            SIGNIFICADO_NOCHE
        } else {
            SIGNIFICADO_DIA
        },
    )
}

/// **La paleta de ahora**: la del juego puesto (Aurora o el color del tema)
/// o la de siempre, de dia o de noche.
pub fn de(juego: Option<&Aurora>, noche: bool) -> Paleta {
    match juego {
        Some(a) => de_aurora(a),
        None if noche => CLASICA_NOCHE,
        None => CLASICA_DIA,
    }
}

/// **Los pares que tienen que leerse**: el nombre, la tinta, el fondo y el
/// minimo (4,5 un texto, 3 un icono, un anillo o un borde fuerte).
pub fn pares(p: &Paleta) -> Vec<(&'static str, u32, u32, f64)> {
    let mut v = Vec::new();
    for f in [
        p.fondo,
        p.panel,
        p.tarjeta,
        p.tarjeta_encima,
        p.tarjeta_hecha,
        p.caja,
        p.dialogo,
    ] {
        v.push(("texto", p.texto, f, 4.5));
        v.push(("cuerpo", p.cuerpo, f, 4.5));
        v.push(("suave", p.suave, f, 4.5));
        v.push(("gris", p.gris, f, 4.5));
    }
    for f in [p.fondo, p.tarjeta] {
        v.push(("enlace", p.enlace, f, 4.5));
        v.push(("rojo_texto", p.rojo_texto, f, 4.5));
        v.push(("verde_texto", p.verde_texto, f, 4.5));
        v.push(("naranja_texto", p.naranja_texto, f, 4.5));
        v.push(("amarillo_texto", p.amarillo_texto, f, 4.5));
        v.push(("acento", p.acento, f, 3.0));
        v.push(("contorno", p.contorno, f, 3.0));
    }
    v.push(("sobre_relleno", p.sobre_relleno, p.relleno, 4.5));
    v.push(("sobre_contenedor", p.sobre_contenedor, p.contenedor, 4.5));
    v.push(("texto_contenedor", p.texto, p.contenedor, 4.5));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::aurora::{self, contraste};
    use crate::tema_de_semilla;

    /// Los doce colores del tema de Ajustes (`ColorTema::semilla`) y el
    /// gris de un Windows con enfasis gris.
    const SEMILLAS: [u32; 13] = [
        0x1A73E8, 0x3F51B5, 0x7E57C2, 0xD81B60, 0xD32F2F, 0xF4511E, 0xFFB300, 0x2E7D32, 0x00897B,
        0x00ACC1, 0x5F6368, 0xC2A878, 0x808080,
    ];

    fn todas() -> Vec<(String, Paleta)> {
        let mut v = vec![
            ("de siempre, dia".to_string(), de(None, false)),
            ("de siempre, noche".to_string(), de(None, true)),
            ("aurora, dia".to_string(), de(Some(&aurora::DIA), false)),
            ("aurora, noche".to_string(), de(Some(&aurora::NOCHE), true)),
        ];
        for s in SEMILLAS {
            for (noche, negro) in [(false, false), (true, false), (true, true)] {
                let j = tema_de_semilla::juego(s, noche, negro);
                v.push((
                    format!("#{s:06X} noche={noche} negro={negro}"),
                    de_aurora(&j),
                ));
            }
        }
        v
    }

    #[test]
    fn todo_texto_se_lee_de_dia_y_de_noche_con_cualquier_color() {
        let mut fallos = Vec::new();
        for (nombre, p) in todas() {
            for (que, tinta, fondo, minimo) in pares(&p) {
                let c = contraste(tinta, fondo);
                if c < minimo {
                    fallos.push(format!(
                        "{nombre}: {que} #{tinta:06X} sobre #{fondo:06X} da {c:.2} (< {minimo})"
                    ));
                }
            }
        }
        assert!(fallos.is_empty(), "{}", fallos.join("\n"));
    }

    #[test]
    fn de_dia_el_papel_es_claro_y_la_letra_oscura_y_de_noche_al_reves() {
        for (nombre, p) in todas() {
            let (lf, lt) = (aurora::luminancia(p.fondo), aurora::luminancia(p.texto));
            if p.noche {
                assert!(lf < lt, "{nombre}: de noche el papel va oscuro");
                assert!(lf < 0.05, "{nombre}: papel de noche #{:06X}", p.fondo);
            } else {
                assert!(lf > lt, "{nombre}: de dia el papel va claro");
                assert!(lf > 0.75, "{nombre}: papel de dia #{:06X}", p.fondo);
                // La tinta de los velos tiene que oscurecer, no aclarar.
                assert!(aurora::luminancia(p.tinta) < 0.05);
            }
            // Las rayas se ven: algo de diferencia con el papel y la tarjeta.
            assert!(
                contraste(p.borde, p.fondo) >= 1.25,
                "{nombre}: borde #{:06X} sobre #{:06X}",
                p.borde,
                p.fondo
            );
        }
    }

    #[test]
    fn el_color_del_tema_llega_al_acento_y_el_significado_no_cambia() {
        let verde = de_aurora(&tema_de_semilla::juego(0x2E7D32, false, false));
        let rosa = de_aurora(&tema_de_semilla::juego(0xD81B60, false, false));
        assert_ne!(verde.acento, rosa.acento, "cada color, su acento");
        assert_ne!(verde.fondo, rosa.fondo, "y su papel tenido");
        // El verde elegido tira a verde: mas G que R y que B.
        let (r, g, b) = (
            verde.acento >> 16,
            (verde.acento >> 8) & 0xFF,
            verde.acento & 0xFF,
        );
        assert!(g > r && g > b, "acento verde #{:06X}", verde.acento);
        // Caso negativo: el rojo de vencida es el mismo con cualquier color.
        assert_eq!(verde.rojo, rosa.rojo);
        assert_eq!(verde.rojo_texto, CLASICA_DIA.rojo_texto);
        assert_eq!(de(None, true), CLASICA_NOCHE);
        assert_eq!(de(None, false), CLASICA_DIA);
    }
}
