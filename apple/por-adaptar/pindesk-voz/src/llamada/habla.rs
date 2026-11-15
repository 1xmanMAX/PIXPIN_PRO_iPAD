//! **Como habla la llamada** (`HablaDeLaLlamada.kt`): en que trozos se pide
//! cada respuesta a la voz, que parte de una frase llego a oirse al cortarla
//! y que voz se usa.

/// Lo mas largo que se pide de una vez.
pub const MAXIMO: usize = 160;
/// Un trozo mas corto que esto («Si.») va con el siguiente.
pub const MINIMO: usize = 6;

/// **La parte ya dicha** de `frase` cuando ha sonado `fraccion` (0 a 1) de
/// su audio: tantas letras como esa parte, cortado en la ultima palabra
/// entera. Asi en la conversacion queda lo que el usuario oyo.
pub fn parte_dicha(frase: &str, fraccion: f64) -> String {
    let t = frase.trim();
    if fraccion >= 0.97 {
        return t.to_string();
    }
    if fraccion <= 0.0 {
        return String::new();
    }
    let letras: Vec<char> = t.chars().collect();
    let n = (letras.len() as f64 * fraccion) as usize;
    if n >= letras.len() {
        return t.to_string();
    }
    let corte = if letras[n].is_whitespace() {
        Some(n)
    } else {
        letras[..n].iter().rposition(|c| *c == ' ')
    };
    match corte {
        Some(c) if c > 0 => letras[..c]
            .iter()
            .collect::<String>()
            .trim_end_matches([',', ';', ':', ' '])
            .to_string(),
        _ => String::new(),
    }
}

/// Lo cortado, acabado en «…» (nada si no se oyo nada).
pub fn cortado(oido: &str) -> String {
    let t = oido.trim();
    if t.is_empty() {
        String::new()
    } else {
        format!("{t}…")
    }
}

/// **La voz que habla la llamada**, como se guarda en Ajustes
/// (`[llamada] voz`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VozElegida {
    /// La neuronal de Microsoft del idioma si hay red; la de Windows si no.
    Automatica,
    /// La de Windows (SAPI), sin red.
    Windows,
    /// Una de Microsoft por su nombre corto («es-ES-ElviraNeural»).
    Microsoft(String),
}

impl VozElegida {
    pub fn de(guardada: &str) -> VozElegida {
        match guardada.trim() {
            "" | "auto" => VozElegida::Automatica,
            "windows" => VozElegida::Windows,
            otra => VozElegida::Microsoft(otra.to_string()),
        }
    }

    pub fn guardar(&self) -> String {
        match self {
            VozElegida::Automatica => String::new(),
            VozElegida::Windows => "windows".into(),
            VozElegida::Microsoft(v) => v.clone(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_parte_dicha_de_una_frase() {
        assert_eq!(
            parte_dicha("Tienes que llamar al banco hoy.", 0.6),
            "Tienes que llamar"
        );
        assert_eq!(parte_dicha("Tienes que llamar al banco.", 0.1), "");
        assert_eq!(parte_dicha("Hola.", 0.99), "Hola.");
        assert_eq!(parte_dicha("Hola, ¿qué tal?", 0.0), "");
        assert_eq!(cortado(""), "");
        assert_eq!(cortado(" Hola "), "Hola…");
    }

    #[test]
    fn la_voz_elegida_va_y_vuelve() {
        for v in [
            VozElegida::Automatica,
            VozElegida::Windows,
            VozElegida::Microsoft("es-ES-ElviraNeural".into()),
        ] {
            assert_eq!(VozElegida::de(&v.guardar()), v);
        }
    }
}
