//! **Un corte no tumba la vuelta** (27-dic-2026).
//!
//! El usuario: «la sincronización con Android sigue fallando». El iPhone
//! decia «failed to fill whole buffer»: el otro aparato cerro la conexion a
//! mitad. Un Android que no puede leer o escribir **un** archivo (o al que
//! se le atraganta un chat) cierra sin decir nada, y como la vuelta siempre
//! va en el mismo orden, siempre moria en el mismo sitio: ni ese archivo ni
//! nada de lo de detras llegaba nunca.
//!
//! Ahora quien dirige recuerda **que estaba pidiendo** ([`EnCurso`]) y, tras
//! un corte, vuelve a conectar y sigue (lo ya acordado no se repite). Si se
//! corta otra vez en lo mismo, eso se aparta ([`Cortes`]) y se pasa todo lo
//! demas, diciendo que quedo fuera. Lo apartado se vuelve a intentar en la
//! vuelta siguiente: aqui no se guarda nada.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Lo que se le estaba pidiendo al otro.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct EnCurso {
    pub t: String,
    pub chat: Option<String>,
    pub ruta: Option<String>,
}

/// Lo que esta vuelta no toca.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apartado {
    pub chats: BTreeSet<String>,
    /// Rutas de archivo, como viajan.
    pub archivos: BTreeSet<String>,
    /// `galeria`, `figuras`, `compartidos`.
    pub partes: BTreeSet<String>,
}

impl Apartado {
    pub fn vacio(&self) -> bool {
        self.chats.is_empty() && self.archivos.is_empty() && self.partes.is_empty()
    }
}

/// A que se le echa la culpa.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Culpable {
    Archivo(String),
    Chat(String),
    Parte(&'static str),
}

/// Las partes del final de la vuelta, que se pueden dejar enteras.
const PARTES: [(&str, &str); 6] = [
    ("galeria", "galeria"),
    ("galeriajunta", "galeria"),
    ("damecaptura", "galeria"),
    ("poncaptura", "galeria"),
    ("compartidos", "compartidos"),
    ("figuras", "figuras"),
];

fn culpable(e: &EnCurso) -> Option<Culpable> {
    if let Some((_, p)) = PARTES.iter().find(|(t, _)| *t == e.t) {
        return Some(Culpable::Parte(p));
    }
    if let Some(r) = &e.ruta {
        return Some(Culpable::Archivo(r.clone()));
    }
    // Borrar o levantar un chat no es de los que se pueden saltar.
    if matches!(e.t.as_str(), "borrarchat" | "levantar") {
        return None;
    }
    e.chat.clone().map(Culpable::Chat)
}

/// Cortes que se aguantan en una vuelta.
const TOPE: u32 = 8;
/// Cortes en lo mismo antes de apartarlo: uno pudo ser la Wi-Fi.
const EN_LO_MISMO: u32 = 2;

/// Los cortes de una vuelta.
#[derive(Debug, Default)]
pub struct Cortes {
    total: u32,
    /// Seguidos sin saber a que echarle la culpa.
    sin_culpable: u32,
    cuenta: BTreeMap<Culpable, u32>,
    pub apartado: Apartado,
    /// **Lo que ya quedo igual en los dos y aun no esta en lo acordado**
    /// (Android 744455ab): `m:<chat>:<codigo>` o `f:<chat>:<ruta>` → su
    /// resumen. Vive aqui y no en la conexion: si se corta antes de cerrar un
    /// chat y alguien toca algo que acababa de pasar, la conexion siguiente
    /// sabe quien lo toco. Pasa de `Sesion::pasados` a la siguiente.
    pub pasados: HashMap<String, String>,
}

impl Cortes {
    /// Se corto pidiendo `e`. Devuelve si vale la pena conectar otra vez.
    pub fn apuntar(&mut self, e: &EnCurso) -> bool {
        self.total += 1;
        if self.total >= TOPE {
            return false;
        }
        let Some(c) = culpable(e) else {
            self.sin_culpable += 1;
            return self.sin_culpable < EN_LO_MISMO;
        };
        let n = self.cuenta.entry(c.clone()).or_insert(0);
        *n += 1;
        // Ya hay algo apartado: no es la red, es el otro; a la primera.
        if *n >= EN_LO_MISMO || !self.apartado.vacio() {
            match c {
                Culpable::Archivo(r) => self.apartado.archivos.insert(r),
                Culpable::Chat(c) => self.apartado.chats.insert(c),
                Culpable::Parte(p) => self.apartado.partes.insert(p.into()),
            };
        }
        true
    }

    /// Ya hubo alguno: que cada peticion espere su respuesta, para saber con
    /// cual se corta (`Sesion::de_uno_en_uno`).
    pub fn hubo(&self) -> bool {
        self.total > 0
    }

    /// Lo que se le dice al usuario de lo que quedo fuera.
    pub fn aviso(&self, otro: &str, nombre_del_chat: &dyn Fn(&str) -> String) -> Option<String> {
        if self.apartado.vacio() {
            return None;
        }
        let corto = |r: &String| format!("«{}»", r.rsplit('/').next().unwrap_or(r));
        let v: Vec<String> = self
            .apartado
            .archivos
            .iter()
            .map(corto)
            .chain(self.apartado.chats.iter().map(|c| format!("el chat «{}»", nombre_del_chat(c))))
            .chain(self.apartado.partes.iter().map(|p| parte(p).to_string()))
            .collect();
        Some(format!(
            "{otro} cortaba la conexión con {}: se dejó para otra vez y se pasó lo demás.",
            v.join(", ")
        ))
    }
}

fn parte(p: &str) -> &'static str {
    match p {
        "galeria" => "la galería de capturas",
        "figuras" => "tus figuras",
        _ => "las listas de los chats compartidos",
    }
}

/// El fallo de un corte, en palabras: en vez de «failed to fill whole
/// buffer», donde se quedo.
pub fn en_palabras(e: &EnCurso, otro: &str, nombre_del_chat: &dyn Fn(&str) -> String) -> String {
    let donde = match culpable(e) {
        Some(Culpable::Archivo(r)) => format!(" al pasar «{}»", r.rsplit('/').next().unwrap_or(&r)),
        Some(Culpable::Chat(c)) => format!(" en el chat «{}»", nombre_del_chat(&c)),
        Some(Culpable::Parte(p)) => format!(" con {}", parte(p)),
        None => String::new(),
    };
    format!("{otro} cortó la conexión{donde}. Se vuelve a intentar solo.")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(t: &str, chat: &str, ruta: Option<&str>) -> EnCurso {
        EnCurso {
            t: t.into(),
            chat: Some(chat.into()),
            ruta: ruta.map(Into::into),
        }
    }

    #[test]
    fn el_primero_se_repite_y_el_segundo_en_lo_mismo_se_aparta() {
        let mut c = Cortes::default();
        let f = de("dame", "a", Some("adjuntos/foto.jpg"));
        assert!(c.apuntar(&f));
        assert!(c.apartado.vacio(), "uno pudo ser la Wi-Fi");
        assert!(c.apuntar(&f));
        assert!(c.apartado.archivos.contains("adjuntos/foto.jpg"));
        // Ya se sabe que es el otro: lo siguiente, a la primera.
        assert!(c.apuntar(&de("inventario", "b", None)));
        assert!(c.apartado.chats.contains("b"));
        assert!(c.apuntar(&EnCurso { t: "galeria".into(), ..Default::default() }));
        let a = c.aviso("Pixel", &|c| c.to_uppercase()).unwrap();
        assert!(a.contains("«foto.jpg», el chat «B», la galería"), "{a}");
    }

    #[test]
    fn no_se_insiste_para_siempre() {
        let mut c = Cortes::default();
        let vueltas = (0..100)
            .take_while(|i| c.apuntar(&de("dame", "a", Some(&format!("f{i}")))))
            .count();
        assert_eq!(vueltas as u32, TOPE - 1);
        let mut c = Cortes::default();
        let catalogo = EnCurso { t: "catalogo".into(), ..Default::default() };
        assert!(c.apuntar(&catalogo));
        assert!(!c.apuntar(&catalogo));
    }
}
