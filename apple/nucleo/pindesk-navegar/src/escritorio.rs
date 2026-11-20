//! **El sitio de escritorio** (Android 61be6565, 17-nov-2026; el dueño:
//! «añade el modo desktop en el navegador»). En el movil hay que pedirlo; en
//! el PC el WebView2 ya se presenta como el Edge de Windows, asi que aqui
//! solo se comprueba: si su agente de usuario dijera que es un movil (un
//! WebView2 con la emulacion de movil puesta, una politica de empresa), se
//! cambia por el de escritorio para que el servidor mande la version de PC.
//!
//! Sin ventanas: se prueba con texto.

/// **Si el agente de usuario es de un movil o una tableta**: lo que miran
/// los servidores para mandar la version movil.
pub fn es_de_movil(agente: &str) -> bool {
    let a = agente.to_ascii_lowercase();
    ["mobile", "android", "iphone", "ipad", "ipod", "; wv)"]
        .iter()
        .any(|m| a.contains(m))
}

/// **El agente de usuario de escritorio** a partir de `agente`: el «(…)» de
/// la plataforma pasa a ser el de Windows de 64 bits y se quitan «Mobile»,
/// la marca de WebView de Android («; wv») y «Version/4.0». Conserva las
/// versiones de Chrome, Edge y WebKit, para que las paginas no lo traten
/// como un navegador viejo. Uno que ya es de escritorio queda igual.
pub fn agente_de_escritorio(agente: &str) -> String {
    if !es_de_movil(agente) {
        return agente.trim().to_string();
    }
    let mut s = agente.to_string();
    if let Some(abre) = s.find('(')
        && let Some(cierra) = s[abre..].find(')').map(|c| abre + c)
    {
        s.replace_range(abre..=cierra, "(Windows NT 10.0; Win64; x64)");
    }
    for quitar in [" Mobile/", " Mobile ", "Version/4.0 "] {
        while let Some(i) = s.find(quitar) {
            // «Mobile/15E148» (Safari): fuera con su numero.
            let fin = if quitar == " Mobile/" {
                s[i + 1..].find(' ').map_or(s.len(), |f| i + 1 + f)
            } else {
                i + quitar.len() - 1
            };
            s.replace_range(i..fin, "");
        }
    }
    if let Some(sin) = s.strip_suffix(" Mobile") {
        s = sin.to_string();
    }
    s = s.replace("; wv", "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El de WebView2 en Windows, tal cual: ya es de escritorio.
    const EDGE: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";

    #[test]
    fn el_de_webview2_ya_es_de_escritorio_y_no_se_toca() {
        assert!(!es_de_movil(EDGE));
        assert_eq!(agente_de_escritorio(EDGE), EDGE);
    }

    #[test]
    fn uno_de_movil_pasa_a_ser_de_escritorio_con_sus_versiones() {
        let movil = "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.39 Mobile Safari/537.36";
        assert!(es_de_movil(movil));
        let pc = agente_de_escritorio(movil);
        assert_eq!(
            pc,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.6778.39 Safari/537.36"
        );
        assert!(!es_de_movil(&pc));
        // Safari del iPhone: fuera tambien «Mobile/15E148».
        let iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
        let pc = agente_de_escritorio(iphone);
        assert!(!es_de_movil(&pc), "{pc}");
        assert!(pc.contains("Version/17.0 Safari/604.1"), "{pc}");
    }
}
