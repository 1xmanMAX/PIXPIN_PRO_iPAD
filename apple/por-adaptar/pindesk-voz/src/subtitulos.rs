//! **Subtitulos en vivo** (Android `d13bb292`, `guardados/Subtitulos.kt`):
//! lo que se dice, escrito en una franja de dos lineas, sin red. La frase
//! cerrada en tinta, lo que se va oyendo en gris, y una ficha con el idioma
//! que se oye.
//!
//! En el PC salen en la llamada con IA (lo que dice el usuario, bajo lo que
//! dice la IA) y en la pantalla completa de una grabacion con escucha en
//! vivo. Aqui, lo puro: el estado que pinta la franja ([`Pizarra`],
//! [`a_la_vista`]); quien pinta decide colores y sitio.

/// Una frase cerrada: su numero, su texto y si ya se afino (Qwen3-ASR o el
/// servidor la cambiaron en su sitio).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    pub n: u64,
    pub texto: String,
    pub afinada: bool,
}

/// Lo que se guarda de las frases cerradas: con dos a la vista basta, y una
/// mas para afinarla cuando llegue.
pub const GUARDADAS: usize = 3;
/// Lo que cabe en una linea de la franja, mas o menos.
pub const LETRAS_POR_LINEA: usize = 90;

/// **El estado de la franja.**
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pizarra {
    /// Las ultimas frases cerradas (las mas nuevas al final).
    pub cerradas: Vec<Linea>,
    /// Lo que se va oyendo de la frase de ahora.
    pub parcial: String,
    /// El idioma que se oye («es»), o `None` mientras no se sabe.
    pub idioma: Option<String>,
    ultimo: u64,
}

impl Pizarra {
    pub fn nueva() -> Pizarra {
        Pizarra::default()
    }

    /// Lo que se va oyendo.
    pub fn parcial(&mut self, texto: &str) {
        self.parcial = texto.trim().to_string();
    }

    /// **Una frase cerrada**: da su numero (para afinarla luego).
    pub fn frase(&mut self, texto: &str) -> Option<u64> {
        let t = texto.trim();
        if t.is_empty() {
            return None;
        }
        self.ultimo += 1;
        self.cerradas.push(Linea {
            n: self.ultimo,
            texto: t.to_string(),
            afinada: false,
        });
        let sobra = self.cerradas.len().saturating_sub(GUARDADAS);
        self.cerradas.drain(..sobra);
        self.parcial.clear();
        Some(self.ultimo)
    }

    /// Una frase cerrada que se reconocio mejor: se cambia en su sitio (si
    /// aun esta). Vacia, se queda la de antes.
    pub fn afinar(&mut self, n: u64, texto: &str) {
        let t = texto.trim();
        if t.is_empty() {
            return;
        }
        if let Some(l) = self.cerradas.iter_mut().find(|l| l.n == n) {
            l.texto = t.to_string();
            l.afinada = true;
        }
    }

    pub fn poner_idioma(&mut self, codigo: Option<&str>) {
        if let Some(c) = codigo.filter(|c| !c.trim().is_empty()) {
            self.idioma = Some(c.trim().to_lowercase());
        }
    }

    /// Volver a empezar (un salto en el audio).
    pub fn limpiar(&mut self) {
        self.cerradas.clear();
        self.parcial.clear();
    }

    /// Si no hay nada que ensenar.
    pub fn vacia(&self) -> bool {
        self.cerradas.is_empty() && self.parcial.is_empty()
    }
}

/// **Lo que se ve**: dos lineas como mucho, cada una con si es definitiva.
/// Con algo a medias, la ultima frase cerrada (en tinta) y lo que se va
/// oyendo (en gris); si no, las dos ultimas cerradas. Lo largo, por el final.
pub fn a_la_vista(p: &Pizarra) -> Vec<(String, bool)> {
    let parcial = p.parcial.trim();
    if !parcial.is_empty() {
        let mut v: Vec<(String, bool)> = p
            .cerradas
            .last()
            .map(|l| (cola(&l.texto, LETRAS_POR_LINEA), true))
            .into_iter()
            .collect();
        v.push((cola(parcial, LETRAS_POR_LINEA), false));
        v
    } else {
        let desde = p.cerradas.len().saturating_sub(2);
        p.cerradas[desde..]
            .iter()
            .map(|l| (cola(&l.texto, LETRAS_POR_LINEA), true))
            .collect()
    }
}

/// El final de `texto` que cabe en `max` letras, cortado por un blanco y con
/// «…» delante si se corto.
pub fn cola(texto: &str, max: usize) -> String {
    let t = texto.trim();
    let letras: Vec<char> = t.chars().collect();
    if letras.len() <= max {
        return t.to_string();
    }
    let desde = letras.len() - max;
    let blanco = (desde..letras.len() - 1)
        .find(|&i| letras[i] == ' ')
        .unwrap_or(desde);
    let resto: String = letras[blanco..].iter().collect();
    format!("…{}", resto.trim_start())
}

/// La ficha del idioma: el codigo en mayusculas («ES»).
pub fn ficha(idioma: Option<&str>) -> Option<String> {
    idioma
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| c.split(['-', '_']).next().unwrap_or(c).to_uppercase())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn con_algo_a_medias_la_ultima_cerrada_y_lo_que_se_oye() {
        let mut p = Pizarra::nueva();
        assert!(a_la_vista(&p).is_empty());
        p.parcial("hola");
        assert_eq!(a_la_vista(&p), [("hola".to_string(), false)]);
        let n = p.frase("Hola, ¿qué tal?").unwrap();
        assert!(p.parcial.is_empty(), "al cerrar se vacia lo de a medias");
        p.parcial("muy bien");
        assert_eq!(
            a_la_vista(&p),
            [
                ("Hola, ¿qué tal?".to_string(), true),
                ("muy bien".to_string(), false)
            ]
        );
        // Afinada en su sitio.
        p.afinar(n, "Hola, ¿qué tal estás?");
        assert!(p.cerradas[0].afinada);
        assert_eq!(p.cerradas[0].texto, "Hola, ¿qué tal estás?");
        // Vacio no cambia nada.
        p.afinar(n, "  ");
        assert_eq!(p.cerradas[0].texto, "Hola, ¿qué tal estás?");
    }

    #[test]
    fn sin_nada_a_medias_las_dos_ultimas_y_solo_tres_guardadas() {
        let mut p = Pizarra::nueva();
        for t in ["uno", "dos", "tres", "cuatro"] {
            p.frase(t);
        }
        assert!(p.frase("   ").is_none());
        assert_eq!(p.cerradas.len(), GUARDADAS);
        assert_eq!(
            a_la_vista(&p),
            [("tres".to_string(), true), ("cuatro".to_string(), true)]
        );
        // La que ya salio no se afina.
        p.afinar(1, "otra");
        assert!(p.cerradas.iter().all(|l| !l.afinada));
        p.limpiar();
        assert!(p.vacia());
    }

    #[test]
    fn lo_largo_por_el_final_y_por_un_blanco() {
        let largo = "palabra ".repeat(20);
        let c = cola(&largo, 20);
        assert!(c.starts_with('…'));
        assert!(c.chars().count() <= 21);
        assert!(!c.contains("  "));
        assert_eq!(cola("corto", 20), "corto");
        assert_eq!(ficha(Some("es-PE")).as_deref(), Some("ES"));
        assert_eq!(ficha(Some(" ")), None);
        let mut p = Pizarra::nueva();
        p.poner_idioma(Some("EN"));
        p.poner_idioma(None);
        assert_eq!(p.idioma.as_deref(), Some("en"));
    }
}
