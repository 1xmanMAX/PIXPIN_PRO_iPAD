//! **Grabar reunion, de un vistazo** (Android `fc573ad9`, `e500a8d1` y
//! `b7be4d16`, 7/8-dic-2026; el usuario: «hoy hay un texto grande
//! explicando, luego 2 botones, luego un desplegable…: confuso»). Lo puro de
//! la barra de «Grabar clase», de su pantalla completa y del menu de la
//! bandeja mientras se graba, para que hablen igual y se prueben sin
//! ventana:
//!
//! - **La fase** ([`Fase`], [`fase_de`]): lista → grabando → en pausa →
//!   guardando → guardada, con **su color** ([`color`]: rojo grabando, ambar
//!   en pausa, verde lista o guardada), **su signo** ([`signo`]) y **su
//!   nombre** ([`clave`], la clave del catalogo de idiomas).
//! - **★ Marcar el momento** ([`con_las_marcas`]): las banderitas que se
//!   ponen mientras se graba van, al guardar, a las `marcas` de la nota
//!   (las mismas del movil y de «Estudiar la clase»), sin repetir y en orden.
//! - **Lo que se le pide a la barra desde fuera** ([`Mando`]): el menu de la
//!   bandeja (el «Live Update» del movil en el PC) y el atajo o el boton
//!   «Grabar» de la bandeja (el mosaico de los ajustes rapidos del movil)
//!   piden **traerla delante**, **marcar** o **terminar**. Viaja como un
//!   numero ([`Mando::numero`]) por un atomico.
//!
//! El «Silenciar» del movil (el timbre en vibracion) es, en el PC, que los
//! avisos de PinDesk suenen como con «No molestar» mientras dure la
//! grabacion: `pindesk_frase::avisos::con_la_grabacion_silenciada`.

/// **La fase de la grabacion**, tal como se le ensena al usuario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Preparando: aun no se graba nada.
    Lista,
    Grabando,
    EnPausa,
    /// Cerrando la nota (y el video) y pasandola a texto.
    Guardando,
    Guardada,
}

/// Lo que hace falta saber para decir la fase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cruda {
    /// El audio ya se abrio o se esta abriendo (la barra esta fuera).
    pub en_marcha: bool,
    pub en_pausa: bool,
    /// Parando o pasando a texto.
    pub terminando: bool,
    /// La nota ya esta en el chat.
    pub guardada: bool,
}

/// **En que fase esta** (Android `PantallaDeGrabar.faseDe`): con la nota
/// guardada, guardada; terminando, guardando; sin grabacion en marcha,
/// lista; si no, grabando o en pausa.
pub fn fase_de(c: Cruda) -> Fase {
    if c.guardada {
        Fase::Guardada
    } else if c.terminando {
        Fase::Guardando
    } else if !c.en_marcha {
        Fase::Lista
    } else if c.en_pausa {
        Fase::EnPausa
    } else {
        Fase::Grabando
    }
}

/// El rojo de grabar, el ambar de la pausa y el verde de lo listo, en
/// `0xRRGGBB` (los de Android).
pub const ROJO: u32 = 0xE5_39_35;
pub const AMBAR: u32 = 0xFF_B3_00;
pub const VERDE: u32 = 0x43_A0_47;

/// **El color de cada fase**: rojo grabando, ambar en pausa, verde lista,
/// guardando o guardada.
pub fn color(f: Fase) -> u32 {
    match f {
        Fase::Grabando => ROJO,
        Fase::EnPausa => AMBAR,
        Fase::Lista | Fase::Guardando | Fase::Guardada => VERDE,
    }
}

/// **El signo de la pastilla**: el punto, la pausa, los puntos suspensivos o
/// la marca de hecho.
pub fn signo(f: Fase) -> &'static str {
    match f {
        Fase::Lista | Fase::Grabando => "●",
        Fase::EnPausa => "❚❚",
        Fase::Guardando => "…",
        Fase::Guardada => "✓",
    }
}

/// **El nombre de la fase**: su clave en el catalogo de idiomas.
pub fn clave(f: Fase) -> &'static str {
    match f {
        Fase::Lista => "clase-fase-lista",
        Fase::Grabando => "clase-fase-grabando",
        Fase::EnPausa => "clase-fase-pausa",
        Fase::Guardando => "clase-fase-guardando",
        Fase::Guardada => "clase-fase-guardada",
    }
}

/// **Las marcas de la nota con las de esta grabacion** (Android
/// `conLasMarcas`): las de antes y las nuevas, sin repetir, en orden y sin
/// negativos (un reloj que se fue atras marca el principio).
pub fn con_las_marcas(antes: &[i64], nuevas: &[i64]) -> Vec<i64> {
    let mut v: Vec<i64> = antes.iter().chain(nuevas).map(|ms| (*ms).max(0)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// **Lo que se le pide a la barra desde fuera de ella** (la bandeja, un
/// atajo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mando {
    /// Traerla delante (y, si estaba plegada, abierta): lo que hace el
    /// mosaico del movil si ya se graba.
    Delante,
    /// ★ en el minuto de ahora.
    Marcar,
    /// Terminar y guardar (pasando a texto como siempre).
    Terminar,
}

impl Mando {
    /// El numero con que viaja (0 es «nada»).
    pub fn numero(self) -> u8 {
        match self {
            Mando::Delante => 1,
            Mando::Marcar => 2,
            Mando::Terminar => 3,
        }
    }

    pub fn de_numero(n: u8) -> Option<Mando> {
        match n {
            1 => Some(Mando::Delante),
            2 => Some(Mando::Marcar),
            3 => Some(Mando::Terminar),
            _ => None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_momento_de_la_grabacion_tiene_su_fase() {
        let c = |en_marcha, en_pausa, terminando, guardada| Cruda {
            en_marcha,
            en_pausa,
            terminando,
            guardada,
        };
        assert_eq!(fase_de(c(false, false, false, false)), Fase::Lista);
        assert_eq!(fase_de(c(true, false, false, false)), Fase::Grabando);
        assert_eq!(fase_de(c(true, true, false, false)), Fase::EnPausa);
        assert_eq!(fase_de(c(true, false, true, false)), Fase::Guardando);
        // Lo guardado manda sobre todo lo demas, y terminar sobre la pausa.
        assert_eq!(fase_de(c(true, true, true, true)), Fase::Guardada);
        assert_eq!(fase_de(c(true, true, true, false)), Fase::Guardando);
        // Caso negativo: una pausa sin grabacion en marcha no es una pausa.
        assert_eq!(fase_de(c(false, true, false, false)), Fase::Lista);
    }

    #[test]
    fn los_colores_dicen_lo_que_pasa() {
        assert_eq!(color(Fase::Grabando), ROJO);
        assert_eq!(color(Fase::EnPausa), AMBAR);
        for f in [Fase::Lista, Fase::Guardando, Fase::Guardada] {
            assert_eq!(color(f), VERDE, "{f:?}");
        }
        // Cada fase con su nombre propio y su signo.
        let todas = [
            Fase::Lista,
            Fase::Grabando,
            Fase::EnPausa,
            Fase::Guardando,
            Fase::Guardada,
        ];
        let claves: std::collections::BTreeSet<_> = todas.iter().map(|f| clave(*f)).collect();
        assert_eq!(claves.len(), todas.len());
        assert_eq!(signo(Fase::EnPausa), "❚❚");
        assert_eq!(signo(Fase::Guardada), "✓");
    }

    #[test]
    fn las_marcas_se_juntan_sin_repetir_y_en_orden() {
        assert_eq!(
            con_las_marcas(&[5_000, 1_000], &[3_000, 5_000]),
            vec![1_000, 3_000, 5_000]
        );
        assert_eq!(con_las_marcas(&[], &[]), Vec::<i64>::new());
        // Caso negativo: un minuto negativo no queda negativo.
        assert_eq!(con_las_marcas(&[], &[-20, 0]), vec![0]);
    }

    #[test]
    fn los_mandos_van_y_vuelven_por_su_numero() {
        for m in [Mando::Delante, Mando::Marcar, Mando::Terminar] {
            assert_eq!(Mando::de_numero(m.numero()), Some(m));
            assert_ne!(m.numero(), 0);
        }
        // Caso negativo: el cero (nada pedido) y lo desconocido no son nada.
        assert_eq!(Mando::de_numero(0), None);
        assert_eq!(Mando::de_numero(9), None);
    }
}
