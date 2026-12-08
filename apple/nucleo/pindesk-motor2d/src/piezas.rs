//! **Las piezas de anotar** (Android 0.246, 22-nov-2026): la pegatina, la
//! nota adhesiva, la cabecera, la insignia numerada, el sello, el bocadillo,
//! el circulo y el subrayado a mano, el marcador sin borde, la flecha curva,
//! el membrete, las plantillas, el visto bueno y el kit de revision, en el
//! lienzo y en todos los visores.
//!
//! **Una pieza es un grupo de elementos normales de Excalidraw**
//! (`rectangle`, `ellipse`, `diamond`, `text`, `line`, `arrow`, `freedraw`),
//! todos con el mismo `groupIds: ["pieza-<id>"]`. No hay ningun tipo propio:
//! un `.excalidraw` con piezas se abre en la web tal cual, y en el movil y
//! aqui se pinta con lo de siempre. Lo unico propio es el `customData`
//! (`Extras::datos`):
//!
//! ```json
//! { "pindesk": "<tipo>", "rol": "<parte>", "pieza": { … } }
//! ```
//!
//! `pieza` (la receta) va solo en el elemento base, y con ella la pieza se
//! rehace al cambiarle el color, el texto o el numero. Los ids son estables:
//! `<grupo>-<rol>`. Es el contrato del movil, `docs/piezas-de-anotar.md` de
//! PinDesk Android; aqui se construyen igual (`construir`), se reconocen y
//! se rehacen (`en_escena`), se ponen con la mano (`mano`) y se ofrecen en
//! su panel (`catalogo`). La geometria a mano (el circulo, el subrayado, la
//! flecha curva, la colita del bocadillo, el visto) esta en `geometria`.
//!
//! Lo del panel que va sin pantalla (Android 0.250 y 0.251): la pieza de
//! muestra de la previsualizacion (`muestra`) y su lupa (`lupa`), la zona
//! del documento que el panel deja ver (`zona_visible`) y los favoritos de
//! la galeria, con su fichero que viaja (`favoritos`).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

pub mod catalogo;
pub mod construir;
pub mod en_escena;
pub mod favoritos;
pub mod geometria;
pub mod lupa;
pub mod mano;
pub mod muestra;
#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_del_panel;
pub mod zona_visible;

/// **La paleta fija**: seis colores, cada uno con su tono fuerte (bordes,
/// franjas, insignias) y su pastel (el papel), con la palabra que va en la
/// receta. Los mismos del movil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorDePieza {
    #[default]
    Amarillo,
    Menta,
    Cielo,
    Coral,
    Lila,
    Naranja,
}

impl ColorDePieza {
    pub const TODOS: [ColorDePieza; 6] = [
        ColorDePieza::Amarillo,
        ColorDePieza::Menta,
        ColorDePieza::Cielo,
        ColorDePieza::Coral,
        ColorDePieza::Lila,
        ColorDePieza::Naranja,
    ];

    pub fn palabra(self) -> &'static str {
        match self {
            ColorDePieza::Amarillo => "amarillo",
            ColorDePieza::Menta => "menta",
            ColorDePieza::Cielo => "cielo",
            ColorDePieza::Coral => "coral",
            ColorDePieza::Lila => "lila",
            ColorDePieza::Naranja => "naranja",
        }
    }

    pub fn fuerte(self) -> &'static str {
        match self {
            ColorDePieza::Amarillo => "#ffd43b",
            ColorDePieza::Menta => "#69db7c",
            ColorDePieza::Cielo => "#74c0fc",
            ColorDePieza::Coral => "#ff8787",
            ColorDePieza::Lila => "#b197fc",
            ColorDePieza::Naranja => "#ff922b",
        }
    }

    pub fn pastel(self) -> &'static str {
        match self {
            ColorDePieza::Amarillo => "#fff3bf",
            ColorDePieza::Menta => "#d3f9d8",
            ColorDePieza::Cielo => "#d0ebff",
            ColorDePieza::Coral => "#ffe3e3",
            ColorDePieza::Lila => "#e5dbff",
            ColorDePieza::Naranja => "#ffe8cc",
        }
    }

    /// El de esa palabra; amarillo si no es ninguna (como el movil).
    pub fn de(palabra: Option<&str>) -> ColorDePieza {
        ColorDePieza::TODOS
            .into_iter()
            .find(|c| Some(c.palabra()) == palabra)
            .unwrap_or_default()
    }

    /// Su sitio en la paleta (las barras de avance rotan desde aqui).
    pub fn indice(self) -> usize {
        self as usize
    }
}

/// Las tintas que no son de la paleta: el texto, lo apagado y las de los
/// sellos y vistos.
pub mod tintas {
    pub const TEXTO: &str = "#1e1e1e";
    pub const APAGADA: &str = "#495057";
    pub const ROTULO: &str = "#868e96";
    pub const BLANCO: &str = "#ffffff";
    pub const RAYA: &str = "#ced4da";
    pub const VERDE: &str = "#2f9e44";
    pub const ROJO: &str = "#e03131";
    pub const NARANJA: &str = "#e8590c";
    pub const AZUL: &str = "#1971c2";
    pub const MORADO: &str = "#6741d9";
}

/// Las tres letras de las piezas, con los numeros del fichero.
pub mod letras {
    /// Lilita One: los titulos y los sellos.
    pub const TITULO: u8 = crate::texto::FUENTE_LILITA_ONE;
    /// Excalifont: la letra a mano.
    pub const A_MANO: u8 = crate::texto::FUENTE_EXCALIFONT;
    /// Nunito: el texto limpio.
    pub const LIMPIA: u8 = crate::texto::FUENTE_NUNITO;
}

/// **A cuantas unidades de su capa va un pixel de diseno** (`EscalaDePiezas`
/// del movil). Las piezas se disenan en pixeles CSS a 100 %.
pub mod escala {
    /// El ancho, en pixeles CSS, de la hoja para la que estan pensadas.
    pub const ANCHO_DE_REFERENCIA: f64 = 800.0;
    pub const LIENZO: f64 = 1.0;
    pub const HTML: f64 = 1.0;

    /// Una hoja de `ancho_pt` puntos pintada a `ancho_de_la_hoja` unidades.
    pub fn pdf(ancho_de_la_hoja: f64, ancho_pt: f64) -> f64 {
        if !(ancho_de_la_hoja > 0.0 && ancho_pt > 0.0) {
            return 1.0;
        }
        ancho_de_la_hoja / (ancho_pt * 96.0 / 72.0)
    }

    /// El plano a ese aumento (pixeles de pantalla por unidad de dibujo).
    pub fn plano(zoom: f64) -> f64 {
        if zoom.is_finite() && zoom > 0.0 {
            1.0 / zoom
        } else {
            1.0
        }
    }

    /// Una imagen de `ancho_px` pixeles: nunca mas pequena que en una hoja.
    pub fn imagen(ancho_px: f64) -> f64 {
        if ancho_px.is_finite() && ancho_px > 0.0 {
            (ancho_px / ANCHO_DE_REFERENCIA).max(1.0)
        } else {
            1.0
        }
    }

    /// **La de un lienzo, por lo que tiene al fondo**: si es una foto
    /// bloqueada (la que se anota), la de sus pixeles; si no, la del lienzo.
    pub fn de_la_escena(escena: &crate::Escena) -> f64 {
        escena
            .visibles()
            .find(|e| e.bloqueado && matches!(e.figura, crate::Figura::Imagen { .. }))
            .map_or(LIENZO, |foto| imagen(foto.ancho.abs() as f64))
    }
}

/// Los tipos de pieza, con la palabra de `customData.pindesk` y el rol de su
/// elemento base (el que lleva la receta y al que se atan las flechas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoDePieza {
    Emoji,
    Nota,
    Banner,
    Insignia,
    Sello,
    Bocadillo,
    Circulo,
    Subrayado,
    Marcador,
    Flecha,
    Membrete,
    Avance,
    Flujo,
    Firma,
    Tarjeta,
    Seccion,
    Visto,
    /// La nota-acta del kit de revision: lista los puntos 1…n.
    Acta,
}

impl TipoDePieza {
    pub const TODOS: [TipoDePieza; 18] = [
        TipoDePieza::Emoji,
        TipoDePieza::Nota,
        TipoDePieza::Banner,
        TipoDePieza::Insignia,
        TipoDePieza::Sello,
        TipoDePieza::Bocadillo,
        TipoDePieza::Circulo,
        TipoDePieza::Subrayado,
        TipoDePieza::Marcador,
        TipoDePieza::Flecha,
        TipoDePieza::Membrete,
        TipoDePieza::Avance,
        TipoDePieza::Flujo,
        TipoDePieza::Firma,
        TipoDePieza::Tarjeta,
        TipoDePieza::Seccion,
        TipoDePieza::Visto,
        TipoDePieza::Acta,
    ];

    pub fn palabra(self) -> &'static str {
        match self {
            TipoDePieza::Emoji => "emoji",
            TipoDePieza::Nota => "nota",
            TipoDePieza::Banner => "banner",
            TipoDePieza::Insignia => "insignia",
            TipoDePieza::Sello => "sello",
            TipoDePieza::Bocadillo => "bocadillo",
            TipoDePieza::Circulo => "circulo",
            TipoDePieza::Subrayado => "subrayado",
            TipoDePieza::Marcador => "marcador",
            TipoDePieza::Flecha => "flecha",
            TipoDePieza::Membrete => "membrete",
            TipoDePieza::Avance => "avance",
            TipoDePieza::Flujo => "flujo",
            TipoDePieza::Firma => "firma",
            TipoDePieza::Tarjeta => "tarjeta",
            TipoDePieza::Seccion => "seccion",
            TipoDePieza::Visto => "visto",
            TipoDePieza::Acta => "acta",
        }
    }

    /// El rol del elemento que lleva la receta.
    pub fn base(self) -> &'static str {
        match self {
            TipoDePieza::Emoji => "emoji",
            TipoDePieza::Nota | TipoDePieza::Acta => "papel",
            TipoDePieza::Banner => "barra",
            TipoDePieza::Insignia => "circulo",
            TipoDePieza::Sello | TipoDePieza::Membrete => "marco",
            TipoDePieza::Bocadillo => "caja",
            TipoDePieza::Circulo | TipoDePieza::Subrayado | TipoDePieza::Visto => "trazo",
            TipoDePieza::Marcador => "marca",
            TipoDePieza::Flecha => "flecha",
            TipoDePieza::Avance | TipoDePieza::Tarjeta => "panel",
            TipoDePieza::Flujo => "hecho",
            TipoDePieza::Firma => "raya",
            TipoDePieza::Seccion => "terreno",
        }
    }

    pub fn de(palabra: &str) -> Option<TipoDePieza> {
        TipoDePieza::TODOS
            .into_iter()
            .find(|t| t.palabra() == palabra)
    }
}

/// **La receta de una pieza**: con que se hizo. Va en el `customData` de su
/// elemento base (`pieza: {…}`): pares planos, cadenas para los textos y
/// numeros para las medidas, y siempre `color` y `escala`.
///
/// Las medidas de diseno van en pixeles CSS y se multiplican por `escala`;
/// las que dependen de donde se puso (el tamano de un circulo, a donde
/// apunta un bocadillo: `w`, `h`, `dx`, `dy`, `tamano` del visto, `cajas`)
/// van ya en unidades de la capa.
#[derive(Debug, Clone, PartialEq)]
pub struct Receta {
    pub tipo: TipoDePieza,
    pub color: ColorDePieza,
    pub escala: f64,
    pub textos: BTreeMap<String, String>,
    pub numeros: BTreeMap<String, f64>,
}

impl Receta {
    /// **Su huella**: igual para dos recetas iguales, distinta (casi
    /// siempre) si cambia algo. Es la llave de las miniaturas ya pintadas de
    /// la galeria (Android `5fa2739a` y `df496feb`: «sin vectores en el hilo
    /// principal»): mientras no cambie, no se vuelve a construir ni a pintar.
    pub fn huella(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.tipo.hash(&mut h);
        self.color.hash(&mut h);
        self.escala.to_bits().hash(&mut h);
        self.textos.hash(&mut h);
        for (k, v) in &self.numeros {
            k.hash(&mut h);
            v.to_bits().hash(&mut h);
        }
        h.finish()
    }

    pub fn nueva(tipo: TipoDePieza, color: ColorDePieza) -> Receta {
        Receta {
            tipo,
            color,
            escala: 1.0,
            textos: BTreeMap::new(),
            numeros: BTreeMap::new(),
        }
    }

    /// El texto de ese campo, o `si_no`.
    pub fn t<'a>(&'a self, campo: &str, si_no: &'a str) -> &'a str {
        self.textos.get(campo).map_or(si_no, String::as_str)
    }

    /// El numero de ese campo (si es finito), o `si_no`.
    pub fn n(&self, campo: &str, si_no: f64) -> f64 {
        self.numeros
            .get(campo)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(si_no)
    }

    /// Con ese texto.
    pub fn con(mut self, campo: &str, valor: impl Into<String>) -> Receta {
        self.textos.insert(campo.into(), valor.into());
        self
    }

    /// Con ese numero.
    pub fn con_n(mut self, campo: &str, valor: f64) -> Receta {
        self.numeros.insert(campo.into(), valor);
        self
    }

    pub fn con_escala(mut self, escala: f64) -> Receta {
        self.escala = escala;
        self
    }

    pub fn con_color(mut self, color: ColorDePieza) -> Receta {
        self.color = color;
        self
    }

    /// El `pieza: {…}` del `customData`.
    pub fn a_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("color".into(), Value::String(self.color.palabra().into()));
        m.insert("escala".into(), numero(self.escala));
        for (c, v) in &self.textos {
            m.insert(c.clone(), Value::String(v.clone()));
        }
        for (c, v) in &self.numeros {
            m.insert(c.clone(), numero(*v));
        }
        Value::Object(m)
    }

    /// Y al reves (`Receta.deJson` del movil): lo que no es cadena ni
    /// numero se ignora.
    pub fn de_json(tipo: TipoDePieza, o: &Map<String, Value>) -> Receta {
        let mut r = Receta::nueva(tipo, ColorDePieza::default());
        for (c, v) in o {
            match (c.as_str(), v) {
                ("color", v) => r.color = ColorDePieza::de(v.as_str()),
                ("escala", v) => {
                    r.escala = v
                        .as_f64()
                        .filter(|e| e.is_finite() && *e > 0.0)
                        .unwrap_or(1.0)
                }
                (_, Value::String(s)) => {
                    r.textos.insert(c.clone(), s.clone());
                }
                (_, v) => {
                    if let Some(n) = v.as_f64() {
                        r.numeros.insert(c.clone(), n);
                    }
                }
            }
        }
        r
    }
}

/// Un numero del JSON como lo escribe el movil (`JsonPrimitive(Double)`):
/// siempre con decimales, `1.0` y no `1`.
pub(crate) fn numero(v: f64) -> Value {
    serde_json::Number::from_f64(if v.is_finite() { v } else { 0.0 })
        .map_or(Value::from(0.0), Value::Number)
}

/// **El `hashCode` de una cadena de Java**, que es de donde el movil saca
/// las semillas y el azar de los trazos a mano: con la misma cuenta, un
/// circulo rehecho aqui sale con el mismo temblor que alli.
pub fn hash_de_java(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// **El `java.util.Random` del movil**, el mismo generador lineal: con la
/// misma semilla da los mismos numeros, y asi un trazo a mano que se rehace
/// aqui es el mismo que se hizo alli.
#[derive(Debug, Clone)]
pub struct AzarDeJava {
    semilla: i64,
}

impl AzarDeJava {
    const MULTIPLICADOR: i64 = 0x5_DEEC_E66D;
    const MASCARA: i64 = (1 << 48) - 1;

    pub fn nuevo(semilla: i64) -> AzarDeJava {
        AzarDeJava {
            semilla: (semilla ^ Self::MULTIPLICADOR) & Self::MASCARA,
        }
    }

    /// El de una pieza: `Random(grupo.hashCode().toLong())`.
    pub fn del_grupo(grupo: &str) -> AzarDeJava {
        AzarDeJava::nuevo(hash_de_java(grupo) as i64)
    }

    fn siguiente(&mut self, bits: u32) -> i32 {
        self.semilla = (self
            .semilla
            .wrapping_mul(Self::MULTIPLICADOR)
            .wrapping_add(0xB))
            & Self::MASCARA;
        (self.semilla as u64 >> (48 - bits)) as i32
    }

    /// Entre 0 y 1, como `nextDouble`.
    pub fn doble(&mut self) -> f64 {
        let alto = (self.siguiente(26) as i64) << 27;
        let bajo = self.siguiente(27) as i64;
        (alto + bajo) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}
