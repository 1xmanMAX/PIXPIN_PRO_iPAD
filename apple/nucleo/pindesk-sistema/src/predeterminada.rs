//! **«¿Abrir todos tus archivos con PinDesk?»**: lo puro (el dueño,
//! 7-dic-2026: «como cuando abres el navegador y te dice “ponga este
//! navegador como predeterminado”… y se pongan automaticamente, en vez de
//! cambiarlos uno por uno»).
//!
//! Desde Windows 8 un programa **no puede** ponerse predeterminado solo: la
//! eleccion (`UserChoice`) va firmada con un hash y Windows deshace (y
//! avisa de) la que escriba otro que no sea el usuario. Lo que si se puede
//! es llevarle a la pagina de la app en Configuracion:
//!
//! - **Windows 11** (build 22000 en adelante):
//!   `ms-settings:defaultapps?registeredAppUser=<nombre>` abre directamente
//!   la pagina de PinDesk; en las versiones al dia (desde 2024) arriba hay
//!   un boton «Establecer predeterminado» que le da de una vez todos los
//!   tipos que declara (`Capabilities\FileAssociations`). En las de antes,
//!   la misma pagina lista los tipos y se cambian uno a uno.
//! - **Windows 10**: no hay pagina directa (el parametro no existe); se
//!   abre `ms-settings:defaultapps` y desde ahi «Establecer valores
//!   predeterminados por aplicacion» → PinDesk → «Administrar», tipo a tipo.
//!
//! Aqui: la direccion, cuando volver a preguntar y si un tipo es de PinDesk.
//! Lo de Windows (leer la eleccion, abrir la pagina, la notificacion) va en
//! `pindesk_shell::asociaciones` y en la app.

/// Los formatos que se miran para saber si PinDesk ya es «la de abrir»:
/// uno de documentos y dos de fotos, los que mas se abren con doble clic.
pub const EXTENSIONES_PRINCIPALES: [&str; 4] = ["pdf", "png", "jpg", "mp4"];

/// Cuanto se espera, en segundos, entre una pregunta y la siguiente si se
/// contesto «Ahora no» (o no se contesto): dos semanas.
pub const ENTRE_PREGUNTAS: u64 = 14 * 24 * 60 * 60;

/// **La pagina de Configuracion** donde se hace predeterminada: la de
/// PinDesk en Windows 11, la general en Windows 10.
pub fn uri_de_configuracion(nombre: &str, windows_11: bool) -> String {
    if windows_11 {
        format!(
            "ms-settings:defaultapps?registeredAppUser={}",
            codificar(nombre)
        )
    } else {
        "ms-settings:defaultapps".to_string()
    }
}

/// Windows 11 por el numero de build (`CurrentBuildNumber`): 22000 o mas.
pub fn es_windows_11(build: u32) -> bool {
    build >= 22_000
}

/// El nombre tal cual va en la direccion: lo que no es letra, cifra o
/// `-_.~`, en `%XX` (un espacio es `%20`).
fn codificar(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Si el tipo (ProgID) que Windows abre por defecto es de PinDesk: los de
/// cada formato (`PinDesk.pdf`) y los de antes por familia
/// (`PinDesk.Imagen`).
pub fn es_de_pindesk(progid: &str) -> bool {
    progid
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("PinDesk."))
}

/// **Si es uno de los tipos de antes, por familia** (`PinDesk.Imagen`,
/// `PinDesk.Video`, `PinDesk.Audio`, `PinDesk.Lienzo`): abren con PinDesk,
/// pero con el logo de la app y no el de su extension (el dueno, 8-dic-2026:
/// «que los formatos de video, imagenes… aparezcan con un logo de su
/// extension»). Con uno de esos se vuelve a ofrecer la predeterminada, que
/// pone los de cada formato.
pub fn es_de_antes(progid: &str) -> bool {
    [
        "PinDesk.Imagen",
        "PinDesk.Video",
        "PinDesk.Audio",
        "PinDesk.Lienzo",
    ]
    .iter()
    .any(|t| t.eq_ignore_ascii_case(progid))
}

/// **Si toca preguntar** al arrancar.
///
/// - `ahora` y `ultima` (la ultima vez que se pregunto), en segundos.
/// - `nunca`: se pulso «No volver a preguntar».
/// - `de_quien`: el tipo que Windows abre hoy para cada formato principal;
///   `None` si no se pudo saber.
///
/// Se pregunta si alguno de los que se saben no es de PinDesk y han pasado
/// [`ENTRE_PREGUNTAS`] desde la ultima (o el reloj fue hacia atras). Si no
/// se sabe ninguno, no: mejor callar que preguntar a ciegas.
pub fn toca_preguntar(
    ahora: u64,
    ultima: Option<u64>,
    nunca: bool,
    de_quien: &[Option<String>],
) -> bool {
    if nunca {
        return false;
    }
    let sabidos: Vec<&str> = de_quien.iter().flatten().map(String::as_str).collect();
    if sabidos.is_empty() || sabidos.iter().all(|p| es_de_pindesk(p) && !es_de_antes(p)) {
        return false;
    }
    match ultima {
        None => true,
        Some(u) => ahora < u || ahora - u >= ENTRE_PREGUNTAS,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(v: &[&str]) -> Vec<Option<String>> {
        v.iter().map(|s| Some(s.to_string())).collect()
    }

    #[test]
    fn en_windows_11_va_a_la_pagina_de_pindesk_y_en_10_a_la_general() {
        assert_eq!(
            uri_de_configuracion("PinDesk", true),
            "ms-settings:defaultapps?registeredAppUser=PinDesk"
        );
        // Con espacios y acentos, codificado (el nombre viejo era asi).
        assert_eq!(
            uri_de_configuracion("PixPin Max", true),
            "ms-settings:defaultapps?registeredAppUser=PixPin%20Max"
        );
        assert_eq!(
            uri_de_configuracion("PinDesk", false),
            "ms-settings:defaultapps"
        );
        assert!(es_windows_11(22_000) && es_windows_11(26_100));
        // Caso negativo: Windows 10 22H2 es la 19045.
        assert!(!es_windows_11(19_045));
    }

    #[test]
    fn los_tipos_de_pindesk_se_reconocen_por_el_prefijo() {
        assert!(es_de_pindesk("PinDesk.pdf"));
        assert!(es_de_pindesk("PinDesk.Imagen"));
        assert!(es_de_pindesk("pindesk.png"));
        assert!(!es_de_pindesk("AcroExch.Document.DC"));
        assert!(!es_de_pindesk("AppX43hnxtbyyps62jhe9sqpdzxn1790zetc"));
        assert!(!es_de_pindesk("PinDesk"));
        assert!(!es_de_pindesk(""));
    }

    #[test]
    fn pregunta_mientras_no_es_la_de_abrir_y_cada_dos_semanas() {
        let otros = de(&["MSEdgePDF", "PinDesk.png", "PinDesk.jpg"]);
        let t = 1_000_000_000;
        assert!(toca_preguntar(t, None, false, &otros));
        // «Ahora no» hace un dia: todavia no.
        assert!(!toca_preguntar(t + 86_400, Some(t), false, &otros));
        assert!(toca_preguntar(t + ENTRE_PREGUNTAS, Some(t), false, &otros));
        // El reloj fue hacia atras: se pregunta (no se queda callado anos).
        assert!(toca_preguntar(t - 10, Some(t), false, &otros));
    }

    #[test]
    fn no_pregunta_si_ya_lo_es_si_dijo_nunca_o_si_no_se_sabe() {
        let t = 1_000_000_000;
        let suyos = de(&["PinDesk.pdf", "PinDesk.png", "PinDesk.jpg"]);
        assert!(!toca_preguntar(t, None, false, &suyos));
        // Con un tipo de antes (logo de la app, no de su extension): si.
        let de_antes = de(&["PinDesk.pdf", "PinDesk.Imagen", "PinDesk.jpg"]);
        assert!(toca_preguntar(t, None, false, &de_antes));
        assert!(es_de_antes("pindesk.video") && !es_de_antes("PinDesk.mp4"));
        let otros = de(&["MSEdgePDF", "PhotosApp", "PhotosApp"]);
        assert!(!toca_preguntar(t, None, true, &otros));
        assert!(!toca_preguntar(t, None, false, &[None, None, None]));
        assert!(!toca_preguntar(t, None, false, &[]));
        // Uno sin saber y otro de otra app: si.
        assert!(toca_preguntar(
            t,
            None,
            false,
            &[None, Some("PhotosApp".into())]
        ));
    }
}
