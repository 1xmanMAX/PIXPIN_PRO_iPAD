//! **La edicion y las funciones del catalogo** (Windows 7-nov-2026,
//! `docs/ramas.md` y `docs/licencias.md`; Android `cuenta/Disponible.kt`).
//!
//! Dos ramas, como pidio el dueno: la de todo (`completa`, donde entra todo
//! lo nuevo) y la `restringida` (la que se vende), que solo cambia
//! `apple/edicion.txt`. En la completa todo se ve y se usa. En la
//! restringida manda el catalogo: cada funcion, por su id (los mismos de
//! Windows y Android), es oculta, gratis o de Pro. Mientras el Mac no hable
//! con el servidor de PinDesk, vale el catalogo de fabrica, el mismo que
//! Windows y Android sin servidor (su revision 3): visores, tareas y
//! cuenta, gratis; lo demas, oculto. Nunca se borra nada del usuario: lo
//! oculto solo deja de ofrecerse.

use pindesk_licencia::{Disponible, Edicion};

/// La edicion de `apple/edicion.txt` (build.rs).
pub fn edicion() -> Edicion {
    Edicion::de_texto(env!("PINDESK_EDICION")).unwrap_or_default()
}

/// Lo disponible ahora: con la licencia y el catalogo firmados de la
/// cuenta ([`crate::cuenta`]), o el catalogo de fabrica.
fn con_disponible<R>(f: impl FnOnce(&Disponible) -> R) -> R {
    crate::cuenta::con_disponible(f)
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `"completa"` o `"restringida"`.
#[uniffi::export]
pub fn edicion_de_pindesk() -> String {
    edicion().texto().to_string()
}

/// **Si la funcion `id` se ve** (sale en el menu, su atajo se registra y lo
/// suyo arranca de fondo). En la completa, siempre.
#[uniffi::export]
pub fn funcion_se_ve(id: String) -> bool {
    con_disponible(|d| d.todo_abierto() || d.ve(&id, ahora_ms()))
}

/// **Si la funcion `id` se puede usar ya** (una de Pro sin Pro se ve, pero
/// no se usa). En la completa, siempre.
#[uniffi::export]
pub fn funcion_se_puede(id: String) -> bool {
    con_disponible(|d| d.todo_abierto() || d.puede(&id, ahora_ms()))
}

/// El estado de `id`: `"oculta"`, `"gratis"` o `"pro"`. En la completa,
/// `"gratis"`.
#[uniffi::export]
pub fn estado_de_funcion(id: String) -> String {
    con_disponible(|d| {
        if d.todo_abierto() {
            "gratis".into()
        } else {
            d.estado(&id).texto().to_string()
        }
    })
}

/// **Si una nota del chat es una cuenta ya hecha** (`= …` con su `→ …`,
/// Windows 0fa4d9ab): no es una pregunta para el asistente.
#[uniffi::export]
pub fn es_nota_de_calculo(texto: String) -> bool {
    pindesk_calculadora::es_nota_de_calculo(&texto)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_licencia::funciones as ids;

    #[test]
    fn la_edicion_es_la_del_fichero() {
        let f = include_str!("../../../edicion.txt");
        // Salvo si se forzo al compilar con `PINDESK_EDICION`.
        if std::env::var("PINDESK_EDICION").is_ok_and(|v| !v.trim().is_empty()) {
            return;
        }
        assert_eq!(Edicion::de_texto(f), Some(edicion()));
    }

    #[test]
    fn en_la_completa_todo_se_ve_y_en_la_restringida_el_catalogo_de_fabrica() {
        if edicion() == Edicion::Completa {
            for id in [ids::CHATS, ids::GRABAR, ids::TAREAS, "planos.cad"] {
                assert!(
                    funcion_se_ve(id.into()) && funcion_se_puede(id.into()),
                    "{id}"
                );
                assert_eq!(estado_de_funcion(id.into()), "gratis");
            }
        } else {
            assert!(funcion_se_ve(ids::TAREAS.into()));
            assert!(funcion_se_ve(ids::VISORES.into()));
            // Caso negativo: lo que no esta en el de fabrica, oculto.
            assert!(!funcion_se_ve(ids::CHATS.into()));
            assert_eq!(estado_de_funcion(ids::GRABAR.into()), "oculta");
        }
    }

    #[test]
    fn una_cuenta_del_chat_sale_con_su_resultado() {
        let n = pindesk_calculadora::nota_de_calculo("= 2x+3=7").unwrap();
        assert!(n.starts_with("= 2x+3=7\n→ "), "{n}");
        assert!(n.contains("x = 2"), "{n}");
        assert!(es_nota_de_calculo(n));
        // Casos negativos: lo que no es una cuenta sale como se escribio.
        assert!(pindesk_calculadora::nota_de_calculo("= hola").is_none());
        assert!(pindesk_calculadora::nota_de_calculo("2+2").is_none());
        assert!(!es_nota_de_calculo("= 2+2".into()));
    }

    #[test]
    fn la_restringida_sin_servidor_solo_ensena_lo_de_fabrica() {
        let d = Disponible::nuevo(Edicion::Restringida);
        let t = ahora_ms();
        // La revision 3 del catalogo de fabrica (Windows y Android): visores,
        // tareas y cuenta.
        for id in [ids::VISORES, ids::TAREAS, ids::CUENTA] {
            assert!(d.ve(id, t) && d.puede(id, t), "{id}");
        }
        for id in [
            ids::ASISTENTE,
            ids::PINES,
            ids::CHATS,
            ids::CAPTURAS,
            ids::SINCRONIZAR,
            ids::GRABAR,
            "planos.cad",
        ] {
            assert!(!d.ve(id, t), "{id}");
        }
        assert!(Disponible::nuevo(Edicion::Completa).todo_abierto());
    }
}

// ------------------------------------------------- el buscador de los ajustes

/// **Los puntos de un ajuste** para lo buscado (Windows 1d1106a6, Android
/// 2dcc3d7f; `pindesk_ui::buscador_ajustes`): cada palabra casa entera, sin
/// tildes ni mayusculas, en singular o plural, por su principio, por un
/// sinonimo de los catorce idiomas o, si no hay otra cosa, con una errata.
/// El titulo pesa el triple, el grupo y la seccion (`resto`) el doble y la
/// explicacion solo si casa de verdad. `None`: no casa.
#[uniffi::export]
pub fn puntuar_ajuste(
    consulta: String,
    titulo: String,
    resto: String,
    ayuda: String,
) -> Option<u32> {
    pindesk_ui::buscador_ajustes::puntuar(&consulta, &titulo, &resto, &ayuda)
}

/// Cuantas palabras cuentan en lo buscado (sin las vacias: «de», «la»...),
/// para quedarse con lo bueno (las erratas solo si no hay nada mejor).
#[uniffi::export]
pub fn palabras_buscadas(consulta: String) -> u32 {
    pindesk_ui::buscador_ajustes::buscadas(&consulta).len() as u32
}

#[cfg(test)]
mod pruebas_del_buscador {
    use super::*;

    #[test]
    fn sin_tildes_en_plural_y_con_erratas() {
        assert!(
            puntuar_ajuste(
                "idioma".into(),
                "Idioma".into(),
                "General".into(),
                String::new()
            )
            .is_some()
        );
        assert!(
            puntuar_ajuste(
                "atajos".into(),
                "Atajo de teclado".into(),
                String::new(),
                String::new()
            )
            .is_some()
        );
        assert!(
            puntuar_ajuste(
                "idiomma".into(),
                "Idioma".into(),
                String::new(),
                String::new()
            )
            .is_some()
        );
        // El titulo justo puntua mas que lo que lo menciona de pasada.
        let justo = puntuar_ajuste(
            "idioma".into(),
            "Idioma".into(),
            String::new(),
            String::new(),
        )
        .unwrap();
        let de_pasada = puntuar_ajuste(
            "idioma".into(),
            "Voz".into(),
            "Idioma y región".into(),
            String::new(),
        )
        .unwrap();
        assert!(justo > de_pasada);
        // Caso negativo: lo que no casa no sale.
        assert!(
            puntuar_ajuste(
                "bicicleta".into(),
                "Idioma".into(),
                String::new(),
                String::new()
            )
            .is_none()
        );
        assert_eq!(palabras_buscadas("calidad de las respuestas".into()), 2);
    }
}

// --------------------------------------------- el video como TikTok (clase)

/// **Que gesto es un arrastre** sobre el video a pantalla entera (Windows
/// af8766df, Android df349190; `pindesk_ui::gestos_del_video`): `salto` a
/// los lados, `brillo` arriba o abajo en la mitad izquierda, `volumen` en la
/// derecha; vacio si aun puede ser un clic.
#[uniffi::export]
pub fn gesto_del_video(x0: f32, dx: f32, dy: f32, ancho: f32, margen: f32) -> String {
    use pindesk_ui::gestos_del_video::{Gesto, clasificar};
    match clasificar(x0, dx, dy, ancho, margen) {
        Some(Gesto::Salto) => "salto",
        Some(Gesto::Brillo) => "brillo",
        Some(Gesto::Volumen) => "volumen",
        None => "",
    }
    .into()
}

/// A donde lleva el salto (ms) de arrastrar `dx` desde `inicio_ms`.
#[uniffi::export]
pub fn destino_del_salto(inicio_ms: i64, dx: f32, ancho: f32, duracion_ms: i64) -> i64 {
    pindesk_ui::gestos_del_video::destino_ms(inicio_ms, dx, ancho, duracion_ms)
}

/// El nivel (brillo o volumen, de 0 a 1) tras arrastrar `dy`.
#[uniffi::export]
pub fn nivel_tras_arrastrar(inicio: f32, dy: f32, alto: f32) -> f32 {
    pindesk_ui::gestos_del_video::tras(inicio, dy, alto)
}

/// Lo que se oscurece la imagen para un brillo (el velo negro encima).
#[uniffi::export]
pub fn velo_del_brillo(brillo: f32) -> f32 {
    pindesk_ui::gestos_del_video::velo(brillo)
}

/// El rotulo del salto («+12 s» y «1:23 / 4:56»).
#[uniffi::export]
pub fn rotulo_del_salto(desde_ms: i64, a_ms: i64, duracion_ms: i64) -> String {
    use pindesk_ui::gestos_del_video::{con_signo, marca};
    format!(
        "{}\n{} / {}",
        con_signo(a_ms - desde_ms),
        marca(a_ms),
        marca(duracion_ms)
    )
}

// ------------------------------------------------ el estilo de color Aurora

/// **Los colores de Aurora** de dia o de noche (Windows 1dd16971, Android
/// 0.220; `pindesk_ui::aurora`, los tokens del movil tal cual), `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct PaletaAurora {
    pub fondo: u32,
    pub superficie: u32,
    pub superficie_baja: u32,
    pub superficie_alta: u32,
    pub texto: u32,
    pub apagado: u32,
    pub acento: u32,
    pub sobre_acento: u32,
    pub acento_suave: u32,
    pub separador: u32,
    pub burbuja_mia: u32,
    pub tinta_mia: u32,
    pub burbuja_ajena: u32,
    pub tinta_ajena: u32,
    pub burbuja_asistente: u32,
    pub tinta_asistente: u32,
    pub papel_a: u32,
    pub papel_b: u32,
    pub seleccion: u32,
    pub enlace: u32,
    pub cromo: u32,
    pub cromo_tinta: u32,
    pub cromo_elegido: u32,
    pub pildora_arriba: u32,
    pub pildora_abajo: u32,
    pub pildora_tinta: u32,
}

#[uniffi::export]
pub fn paleta_aurora(noche: bool) -> PaletaAurora {
    use pindesk_ui::aurora::{COLORES_DIA, COLORES_NOCHE, ESQUEMA_DIA, ESQUEMA_NOCHE};
    let (e, c) = if noche {
        (ESQUEMA_NOCHE, COLORES_NOCHE)
    } else {
        (ESQUEMA_DIA, COLORES_DIA)
    };
    paleta_de(e, c)
}

/// **La paleta del color del tema** (Windows e4601bde, Android 0.242): la
/// de Aurora teñida con `semilla` (`0xRRGGBB`), de dia o de noche; `negro`,
/// de noche los fondos a `#000000` (`pindesk_ui::tema_de_semilla::juego`).
#[uniffi::export]
pub fn paleta_de_semilla(semilla: u32, noche: bool, negro: bool) -> PaletaAurora {
    let j = pindesk_ui::tema_de_semilla::juego(semilla & 0xFF_FFFF, noche, negro);
    paleta_de(j.esquema, j.colores)
}

/// Un color del tema para Ajustes › Apariencia: su nombre guardado, la
/// clave de su texto y su semilla (`None`: de siempre, negro o del sistema).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ColorDelTema {
    pub nombre: String,
    pub clave: String,
    pub semilla: Option<u32>,
}

/// **Los colores del tema**, en el orden de las muestras de Windows.
#[uniffi::export]
pub fn colores_del_tema() -> Vec<ColorDelTema> {
    pindesk_store::ajustes::ColorTema::TODOS
        .into_iter()
        .map(|c| ColorDelTema {
            nombre: c.nombre().into(),
            clave: c.clave().into(),
            semilla: c.semilla(),
        })
        .collect()
}

/// **La semilla con que se pinta** `color` (con el negro, la del `ultimo` o
/// grafito; «del sistema», `del_sistema`, el color de enfasis del Mac).
#[uniffi::export]
pub fn semilla_del_tema(color: String, ultimo: Option<String>, del_sistema: Option<u32>) -> Option<u32> {
    use pindesk_store::ajustes::ColorTema;
    ColorTema::from(color).semilla_con(ultimo.map(ColorTema::from), del_sistema)
}

fn paleta_de(e: pindesk_ui::aurora::Esquema, c: pindesk_ui::aurora::Colores) -> PaletaAurora {
    PaletaAurora {
        fondo: e.background,
        superficie: e.surface,
        superficie_baja: e.surface_container_low,
        superficie_alta: e.surface_container_high,
        texto: e.on_surface,
        apagado: e.on_surface_variant,
        acento: e.primary,
        sobre_acento: e.on_primary,
        acento_suave: e.primary_container,
        separador: c.separador,
        burbuja_mia: c.burbuja_mia,
        tinta_mia: c.tinta_mia,
        burbuja_ajena: c.burbuja_ajena,
        tinta_ajena: c.tinta_ajena,
        burbuja_asistente: c.burbuja_asistente,
        tinta_asistente: c.tinta_asistente,
        papel_a: c.papel_chat_a,
        papel_b: c.papel_chat_b,
        seleccion: c.seleccion,
        enlace: c.enlace,
        cromo: c.cromo,
        cromo_tinta: c.cromo_tinta,
        cromo_elegido: c.cromo_elegido,
        pildora_arriba: c.pildora_arriba,
        pildora_abajo: c.pildora_abajo,
        pildora_tinta: c.pildora_tinta,
    }
}
