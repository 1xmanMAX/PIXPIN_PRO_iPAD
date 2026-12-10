//! **La barra de abajo del timeline, con modos** (Android `8ca28c4c`,
//! 6-dic-2026): teclado, microfono (mantener pulsado y hablar), camara (foto,
//! o video mientras se mantiene) y estado de animo. Aqui lo que no depende
//! de ventanas: los modos y el que se recuerda, y los estados de animo con
//! los usados hace poco delante (`ModoDeEntrada.kt` y `Animos.kt` del
//! movil).

use std::path::Path;

/// Lo que hay encima de la fila de modos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modo {
    #[default]
    Teclado,
    Microfono,
    Camara,
    Animo,
}

impl Modo {
    pub const TODOS: [Modo; 4] = [Modo::Teclado, Modo::Microfono, Modo::Camara, Modo::Animo];

    /// La palabra que se guarda (la misma que en el movil).
    pub fn clave(self) -> &'static str {
        match self {
            Modo::Teclado => "teclado",
            Modo::Microfono => "microfono",
            Modo::Camara => "camara",
            Modo::Animo => "animo",
        }
    }

    /// El modo de una palabra guardada; lo que no se entiende, teclado.
    pub fn de(clave: &str) -> Modo {
        Modo::TODOS
            .into_iter()
            .find(|m| m.clave() == clave.trim())
            .unwrap_or_default()
    }

    /// El modo que se dejo la ultima vez (`<datos>/timeline/modo.txt`).
    pub fn recordado(raiz: &Path) -> Modo {
        std::fs::read_to_string(fichero_de_modo(raiz))
            .map(|t| Modo::de(&t))
            .unwrap_or_default()
    }

    /// Apunta este modo para la proxima vez. Un fallo no importa: solo se
    /// pierde el recuerdo.
    pub fn recordar(self, raiz: &Path) {
        let f = fichero_de_modo(raiz);
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(f, self.clave());
    }
}

/// Lo mas que se come la caja de escribir del alto de la ventana.
pub const PARTE_DE_LA_CAJA: f32 = 0.3;

/// **Lo mas alto que se hace la caja de escribir** (8-dic-2026, como
/// `PARTE_DEL_TECLADO` del `TimelineActivity.kt` de Android del 7-dic: «al
/// escribir la barra sube hasta arriba»): crece con lo escrito hasta
/// `maximo`, pero nunca mas de [`PARTE_DE_LA_CAJA`] de la ventana, para que
/// la lista siga a la vista con el ultimo momento debajo. En una ventana
/// muy baja (Win+flecha la parte en cuatro) se queda en `minimo`, que es un
/// renglon: escribir tiene que caber siempre.
pub fn tope_de_la_caja(alto_ventana: f32, minimo: f32, maximo: f32) -> f32 {
    (alto_ventana * PARTE_DE_LA_CAJA).clamp(minimo, maximo.max(minimo))
}

fn fichero_de_modo(raiz: &Path) -> std::path::PathBuf {
    raiz.join("timeline").join("modo.txt")
}

/// Un estado de animo: su clave (la que se guarda), su emoticono Unicode y
/// la clave de su nombre en el catalogo de textos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animo {
    pub clave: &'static str,
    pub emoji: &'static str,
    pub texto: &'static str,
}

const fn animo(clave: &'static str, emoji: &'static str, texto: &'static str) -> Animo {
    Animo {
        clave,
        emoji,
        texto,
    }
}

/// Todos, en el orden del movil. Para ampliar la rejilla basta con anadir
/// uno aqui y su texto `timeline-animo-*` en los catorce idiomas.
pub const ANIMOS: [Animo; 16] = [
    animo("feliz", "😄", "timeline-animo-feliz"),
    animo("motivado", "💪", "timeline-animo-motivado"),
    animo("concentrado", "🎯", "timeline-animo-concentrado"),
    animo("estudiando", "📚", "timeline-animo-estudiando"),
    animo("trabajando", "💼", "timeline-animo-trabajando"),
    animo("tranquilo", "😌", "timeline-animo-tranquilo"),
    animo("agradecido", "🙏", "timeline-animo-agradecido"),
    animo("cansado", "😴", "timeline-animo-cansado"),
    animo("estresado", "😫", "timeline-animo-estresado"),
    animo("ansioso", "😰", "timeline-animo-ansioso"),
    animo("aburrido", "🥱", "timeline-animo-aburrido"),
    animo("triste", "😢", "timeline-animo-triste"),
    animo("enojado", "😠", "timeline-animo-enojado"),
    animo("enfermo", "🤒", "timeline-animo-enfermo"),
    animo("ejercicio", "🏃", "timeline-animo-ejercicio"),
    animo("comiendo", "🍽️", "timeline-animo-comiendo"),
];

/// Cuantos usados se recuerdan.
pub const RECIENTES: usize = 6;

/// El estado de animo de esa clave.
pub fn animo_de(clave: &str) -> Option<Animo> {
    ANIMOS.iter().copied().find(|a| a.clave == clave)
}

/// Todos, con los de `recientes` (el mas reciente primero) delante y los
/// demas en su orden.
pub fn ordenados(recientes: &[String]) -> Vec<Animo> {
    let mut v: Vec<Animo> = Vec::new();
    for a in recientes.iter().filter_map(|c| animo_de(c)) {
        if !v.contains(&a) {
            v.push(a);
        }
    }
    let resto: Vec<Animo> = ANIMOS.iter().copied().filter(|a| !v.contains(a)).collect();
    v.extend(resto);
    v
}

/// Los recientes con `clave` como el ultimo usado, sin repetir y como mucho
/// [`RECIENTES`].
pub fn usado(recientes: &[String], clave: &str) -> Vec<String> {
    std::iter::once(clave.to_string())
        .chain(recientes.iter().filter(|c| *c != clave).cloned())
        .take(RECIENTES)
        .collect()
}

fn fichero_de_animos(raiz: &Path) -> std::path::PathBuf {
    raiz.join("timeline").join("animos-recientes.txt")
}

/// Los usados hace poco, el ultimo el primero.
pub fn recientes(raiz: &Path) -> Vec<String> {
    std::fs::read_to_string(fichero_de_animos(raiz))
        .map(|t| {
            t.split(',')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Apunta `clave` como el ultimo usado.
pub fn apuntar_usado(raiz: &Path, clave: &str) {
    let l = usado(&recientes(raiz), clave);
    let f = fichero_de_animos(raiz);
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, l.join(","));
}

/// Menos que esto entre pulsar y soltar el microfono es un toque sin
/// querer: no crea nada (como en el movil).
pub const TOQUE_MS: u64 = 400;

/// Lo que se hace al soltar el boton de mantener: enviar, o nada si fue un
/// toque sin querer o si se solto fuera del boton (deslizar para cancelar).
pub fn al_soltar(ms_mantenido: u64, dentro_del_boton: bool) -> bool {
    dentro_del_boton && ms_mantenido >= TOQUE_MS
}

/// **El video ligero de la camara** (`CompresionDeVideo.kt`): 720p como
/// mucho, 30 fps como mucho y un ritmo bajo pero suficiente para una escena
/// cotidiana. De los modos de la camara (`(ancho, alto, fps)`), el mas
/// grande que no pase de eso; si ninguno cabe, `None` (va el de la camara).
pub fn modo_de_video_ligero(modos: &[(u32, u32, u32)]) -> Option<usize> {
    modos
        .iter()
        .enumerate()
        .filter(|(_, (w, h, fps))| {
            *w > 0
                && *h > 0
                && (*w).min(*h) <= LADO_CORTO
                && (*w).max(*h) <= LADO_LARGO
                && *fps <= FPS
        })
        .max_by_key(|(i, (w, h, fps))| (w * h, *fps, std::cmp::Reverse(*i)))
        .map(|(i, _)| i)
}

const LADO_CORTO: u32 = 720;
const LADO_LARGO: u32 = 1280;
const FPS: u32 = 30;

/// Los bits por segundo de la imagen: 0,9 Mbps en HEVC, 1,2 en H.264 (los
/// del movil de gama alta, que es lo que es un ordenador).
pub fn bits_de_video(hevc: bool) -> u32 {
    if hevc { 900_000 } else { 1_200_000 }
}

/// Los del sonido (AAC).
pub const BITS_DE_SONIDO: u32 = 64_000;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_caja_de_escribir_no_se_come_la_lista() {
        // Una ventana alta: el tope de siempre.
        assert_eq!(tope_de_la_caja(900.0, 52.0, 150.0), 150.0);
        // Baja (400): como mucho el 30 %, 120.
        assert!((tope_de_la_caja(400.0, 52.0, 150.0) - 120.0).abs() < 0.01);
        // Caso negativo: muy baja, nunca menos de un renglon.
        assert_eq!(tope_de_la_caja(100.0, 52.0, 150.0), 52.0);
        assert_eq!(tope_de_la_caja(0.0, 52.0, 40.0), 52.0, "sin medidas");
    }

    #[test]
    fn el_modo_va_y_vuelve_por_su_palabra_y_se_recuerda() {
        for m in Modo::TODOS {
            assert_eq!(Modo::de(m.clave()), m);
        }
        assert_eq!(Modo::de("lo que sea"), Modo::Teclado, "lo raro es teclado");
        let raiz = std::env::temp_dir().join(format!("pindesk-tl-modo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(Modo::recordado(&raiz), Modo::Teclado, "sin nada, teclado");
        Modo::Camara.recordar(&raiz);
        assert_eq!(Modo::recordado(&raiz), Modo::Camara);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn los_usados_hace_poco_salen_primero() {
        let r = vec![
            "cansado".to_string(),
            "feliz".to_string(),
            "no-existe".to_string(),
        ];
        let o = ordenados(&r);
        assert_eq!(o.len(), ANIMOS.len(), "ni se pierde ninguno ni se repite");
        assert_eq!(o[0].clave, "cansado");
        assert_eq!(o[1].clave, "feliz");
        assert_eq!(o[2].clave, "motivado", "los demas en su orden");
        assert_eq!(ordenados(&[])[0].clave, "feliz");
    }

    #[test]
    fn usar_uno_lo_pone_delante_sin_repetir_y_con_tope() {
        let mut r: Vec<String> = Vec::new();
        for c in ["feliz", "triste", "feliz", "a", "b", "c", "d", "e"] {
            r = usado(&r, c);
        }
        assert_eq!(r, ["e", "d", "c", "b", "a", "feliz"]);
        let raiz = std::env::temp_dir().join(format!("pindesk-tl-animos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        apuntar_usado(&raiz, "tranquilo");
        apuntar_usado(&raiz, "comiendo");
        assert_eq!(recientes(&raiz), ["comiendo", "tranquilo"]);
        assert_eq!(ordenados(&recientes(&raiz))[0].clave, "comiendo");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn soltar_envia_solo_si_se_mantuvo_y_dentro() {
        assert!(al_soltar(1_200, true));
        assert!(!al_soltar(150, true), "un toque sin querer no crea nada");
        assert!(!al_soltar(5_000, false), "soltar fuera cancela");
    }

    #[test]
    fn cada_animo_tiene_su_emoticono_y_su_texto() {
        for a in ANIMOS {
            assert!(!a.emoji.is_empty() && a.texto.starts_with("timeline-animo-"));
            assert_eq!(animo_de(a.clave), Some(a));
        }
        assert_eq!(animo_de("x"), None);
    }

    #[test]
    fn el_video_ligero_no_pasa_de_720p_a_30() {
        let modos = [
            (1920, 1080, 30),
            (1280, 720, 60),
            (640, 480, 30),
            (1280, 720, 30),
            (0, 0, 30),
        ];
        assert_eq!(modo_de_video_ligero(&modos), Some(3));
        assert_eq!(
            modo_de_video_ligero(&[(720, 1280, 30)]),
            Some(0),
            "en vertical tambien"
        );
        assert_eq!(modo_de_video_ligero(&[(3840, 2160, 30)]), None);
        assert!(bits_de_video(true) < bits_de_video(false));
    }
}
