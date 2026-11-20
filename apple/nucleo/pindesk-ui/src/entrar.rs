//! **La ventana de entrar y la hoja «Función Pro», como logica pura**
//! (15-nov-2026). El dueno la vio y dijo que «luce pesimo»: botones en filas
//! de tres, el correo y el codigo en cajas de Windows aparte y nada que
//! dijera que se estaba esperando. Ahora es una pantalla de entrar de las de
//! hoy, la misma del movil (`CuentaActivity`): el logo, un titulo y una linea
//! amable, **una accion principal** («Continuar con Google», con su «G») y
//! las demas como secundarias, todas a lo ancho y apiladas; el correo y los
//! seis cuadros del codigo **dentro de la misma ventana**; un circulo que
//! gira mientras se espera; y abajo la politica de privacidad y «Salir de
//! PinDesk» como texto discreto.
//!
//! Aqui va lo que no pinta: las medidas (rejilla de 8 px), los colores de
//! cada estilo (el de siempre y Aurora de dia y de noche, con su contraste
//! medido), los estados de un boton, los seis cuadros del codigo (escribir,
//! borrar, moverse y pegar), el orden del tabulador, el partir un texto en
//! renglones centrados y el giro del circulo. Lo pinta
//! `apps/pindesk/src/hoja_pro.rs`; la maqueta HTML que ve el dueno sale de
//! estas mismas medidas.

use crate::aurora::{self, Aurora};

// ------------------------------------------------------------------ medidas

/// El ancho de la ventana, en pixeles logicos.
pub const ANCHO: u32 = 440;
/// El alto de la ventana: cabe la hoja Pro con su explicacion y el codigo.
pub const ALTO: u32 = 640;
/// El margen de los lados: el contenido va en `ANCHO - 2 * MARGEN` (360).
pub const MARGEN: f32 = 40.0;
/// Lo de arriba del todo (y lo de abajo del pie).
pub const ARRIBA: f32 = 32.0;
/// El lado del logo en la pantalla de entrar.
pub const LOGO: f32 = 64.0;
/// El logo en los pasos del correo, mas pequeno.
pub const LOGO_PASO: f32 = 48.0;
/// El alto de un boton y de la caja del correo.
pub const ALTO_BOTON: f32 = 48.0;
/// Entre botones apilados.
pub const HUECO_BOTONES: f32 = 16.0;
/// Las esquinas de botones y cajas.
pub const RADIO: f32 = 12.0;
/// Las esquinas de la ventana (las que pinta Windows 11 y el borde propio).
pub const RADIO_VENTANA: f32 = 8.0;
/// Un cuadro del codigo.
pub const CUADRO: (f32, f32) = (48.0, 56.0);
/// Entre cuadros del codigo.
pub const HUECO_CUADROS: f32 = 8.0;
/// El grosor del anillo de foco y lo que se separa de lo enfocado.
pub const ANILLO: f32 = 2.0;
pub const SEPARA_ANILLO: f32 = 2.0;
/// La franja de arriba por donde se arrastra la ventana.
pub const FRANJA_ARRASTRE: f32 = 32.0;

/// Tamanos de letra.
pub const LETRA_TITULO: f32 = 22.0;
pub const LETRA_TEXTO: f32 = 14.0;
pub const LETRA_BOTON: f32 = 15.0;
pub const LETRA_PEQUENA: f32 = 12.0;
pub const LETRA_CIFRA: f32 = 24.0;
pub const LETRA_ETIQUETA: f32 = 13.0;

/// Una caja en pixeles (fisicos o logicos, segun quien la pida).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub const fn nueva(x: f32, y: f32, ancho: f32, alto: f32) -> Self {
        Caja { x, y, ancho, alto }
    }

    pub fn contiene(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.ancho && p.1 >= self.y && p.1 < self.y + self.alto
    }

    /// La caja crecida `d` por cada lado (el anillo de foco).
    pub fn crecida(&self, d: f32) -> Self {
        Caja::nueva(
            self.x - d,
            self.y - d,
            self.ancho + 2.0 * d,
            self.alto + 2.0 * d,
        )
    }
}

/// **Los botones apilados a lo ancho**: `n` cajas de `alto` desde `y`, con
/// `hueco` entre ellas.
pub fn apilados(x: f32, y: f32, ancho: f32, n: usize, alto: f32, hueco: f32) -> Vec<Caja> {
    (0..n)
        .map(|i| Caja::nueva(x, y + i as f32 * (alto + hueco), ancho, alto))
        .collect()
}

/// Lo que ocupan `n` botones apilados.
pub fn alto_de_apilados(n: usize, alto: f32, hueco: f32) -> f32 {
    if n == 0 {
        0.0
    } else {
        n as f32 * alto + (n - 1) as f32 * hueco
    }
}

/// **Una columna centrada en alto**: `piezas` son `(alto, hueco antes)`;
/// devuelve la `y` de cada una, con el bloque centrado entre `arriba` y
/// `abajo`. Si no cabe, empieza en `arriba` (nunca se sube por encima).
pub fn columna(arriba: f32, abajo: f32, piezas: &[(f32, f32)]) -> Vec<f32> {
    let total: f32 = piezas
        .iter()
        .enumerate()
        .map(|(i, (alto, hueco))| alto + if i == 0 { 0.0 } else { *hueco })
        .sum();
    let mut y = arriba + ((abajo - arriba - total) / 2.0).max(0.0);
    piezas
        .iter()
        .enumerate()
        .map(|(i, (alto, hueco))| {
            if i > 0 {
                y += hueco;
            }
            let aqui = y;
            y += alto;
            aqui
        })
        .collect()
}

/// **Los seis cuadros del codigo**, centrados en `centro_x`, desde `y`, a
/// escala `e`.
pub fn cuadros(centro_x: f32, y: f32, e: f32) -> [Caja; 6] {
    let (w, h) = (CUADRO.0 * e, CUADRO.1 * e);
    let hueco = HUECO_CUADROS * e;
    let total = 6.0 * w + 5.0 * hueco;
    let x0 = centro_x - total / 2.0;
    std::array::from_fn(|i| Caja::nueva(x0 + i as f32 * (w + hueco), y, w, h))
}

/// Lo ancho que son los seis cuadros (cabe en los 360 del contenido).
pub fn ancho_de_cuadros() -> f32 {
    6.0 * CUADRO.0 + 5.0 * HUECO_CUADROS
}

// ------------------------------------------------------------------ colores

/// **Los colores de la ventana**, `0xRRGGBB` opacos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tema {
    pub noche: bool,
    /// El fondo de la ventana.
    pub fondo: u32,
    /// Cajas, cuadros del codigo y botones secundarios.
    pub campo: u32,
    pub campo_encima: u32,
    pub campo_pulsado: u32,
    pub borde: u32,
    pub borde_encima: u32,
    pub texto: u32,
    pub tenue: u32,
    /// El boton principal.
    pub acento: u32,
    pub acento_encima: u32,
    pub acento_pulsado: u32,
    pub sobre_acento: u32,
    pub error: u32,
    pub exito: u32,
    /// «Función Pro».
    pub dorado: u32,
    pub enlace: u32,
    /// El anillo de foco y la caja enfocada.
    pub foco: u32,
}

/// Material: encima del color, la tinta al 8 %; pulsado, al 12 %.
const ENCIMA: f32 = 0.08;
const PULSADO: f32 = 0.12;

const fn rgb_de(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

/// **El estilo de siempre** (oscuro, el de Ajustes: `#1C1C1E` y el azul).
pub fn clasico() -> Tema {
    let fondo = rgb_de(0x1C, 0x1C, 0x1E);
    let campo = rgb_de(0x2C, 0x2C, 0x2E);
    let texto = rgb_de(0xF5, 0xF5, 0xF7);
    let acento = rgb_de(0x1A, 0x73, 0xE8);
    let blanco = 0xFFFFFF;
    Tema {
        noche: true,
        fondo,
        campo,
        campo_encima: aurora::mezclar(texto, ENCIMA, campo),
        campo_pulsado: aurora::mezclar(texto, PULSADO, campo),
        borde: rgb_de(0x3A, 0x3A, 0x3C),
        borde_encima: rgb_de(0x54, 0x54, 0x58),
        texto,
        tenue: rgb_de(0xA1, 0xA1, 0xA6),
        acento,
        // La letra es blanca: encima y pulsado oscurecen (aclarar le quitaria
        // contraste).
        acento_encima: aurora::mezclar(0x000000, ENCIMA, acento),
        acento_pulsado: aurora::mezclar(0x000000, 2.0 * PULSADO, acento),
        sobre_acento: blanco,
        error: rgb_de(0xFF, 0x69, 0x61),
        exito: rgb_de(0x30, 0xD1, 0x58),
        dorado: rgb_de(0xE8, 0xC0, 0x6A),
        enlace: rgb_de(0x64, 0xD2, 0xFF),
        foco: rgb_de(0x4C, 0x9A, 0xFF),
    }
}

/// **Aurora**, con los tokens de Material del movil.
pub fn de_aurora(a: &Aurora) -> Tema {
    let (e, c) = (&a.esquema, &a.colores);
    let (campo, campo_encima, campo_pulsado) = if a.noche {
        (
            e.surface_container,
            e.surface_container_high,
            e.surface_container_highest,
        )
    } else {
        (
            e.surface_container_lowest,
            aurora::mezclar(e.on_surface, ENCIMA, e.surface_container_lowest),
            aurora::mezclar(e.on_surface, PULSADO, e.surface_container_lowest),
        )
    };
    Tema {
        noche: a.noche,
        fondo: e.surface,
        campo,
        campo_encima,
        campo_pulsado,
        borde: e.outline_variant,
        borde_encima: e.outline,
        texto: e.on_surface,
        tenue: e.on_surface_variant,
        acento: e.primary,
        acento_encima: aurora::mezclar(e.on_primary, ENCIMA, e.primary),
        acento_pulsado: aurora::mezclar(e.on_primary, PULSADO, e.primary),
        sobre_acento: e.on_primary,
        error: e.error,
        exito: c.exito,
        dorado: c.aviso,
        enlace: c.enlace,
        foco: e.primary,
    }
}

/// El tema de ahora: Aurora si esta puesto (`aurora::actual()`), si no el de
/// siempre.
pub fn tema(a: Option<&Aurora>) -> Tema {
    a.map_or_else(clasico, de_aurora)
}

// ------------------------------------------------------------------ botones

/// La clase de boton, de mas a menos importante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    /// Lleno del acento: la accion principal (una por pantalla).
    Principal,
    /// Con borde: las demas acciones.
    Secundario,
    /// Solo texto: «Salir de PinDesk», «Cerrar», «Volver».
    Texto,
    /// Un enlace: «Reenviar», «Otro correo», la politica.
    Enlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Normal,
    Encima,
    Pulsado,
    Apagado,
}

/// El estado de un boton: apagado gana; pulsado solo con el raton encima
/// (si se arrastra fuera, ya no se ve pulsado ni se activa al soltar).
pub fn estado(apagado: bool, encima: bool, pulsado: bool) -> Estado {
    match (apagado, encima, pulsado) {
        (true, _, _) => Estado::Apagado,
        (_, true, true) => Estado::Pulsado,
        (_, true, false) => Estado::Encima,
        _ => Estado::Normal,
    }
}

/// Como se pinta un boton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pinta {
    pub fondo: Option<u32>,
    pub borde: Option<u32>,
    pub texto: u32,
    /// Subrayado (un enlace con el raton encima).
    pub subrayado: bool,
}

/// **Los colores de un boton** de `tipo` en `estado`.
pub fn pinta(t: &Tema, tipo: Tipo, estado: Estado) -> Pinta {
    // Apagado, como Material: el contenedor con la tinta al 12 % y la letra
    // al 38 %.
    let apagado_fondo = aurora::mezclar(t.texto, 0.12, t.fondo);
    let apagado_texto = aurora::mezclar(t.texto, 0.38, t.fondo);
    match (tipo, estado) {
        (Tipo::Principal, Estado::Apagado) => Pinta {
            fondo: Some(apagado_fondo),
            borde: None,
            texto: apagado_texto,
            subrayado: false,
        },
        (Tipo::Principal, e) => Pinta {
            fondo: Some(match e {
                Estado::Encima => t.acento_encima,
                Estado::Pulsado => t.acento_pulsado,
                _ => t.acento,
            }),
            borde: None,
            texto: t.sobre_acento,
            subrayado: false,
        },
        (Tipo::Secundario, Estado::Apagado) => Pinta {
            fondo: Some(t.fondo),
            borde: Some(apagado_fondo),
            texto: apagado_texto,
            subrayado: false,
        },
        (Tipo::Secundario, e) => Pinta {
            fondo: Some(match e {
                Estado::Encima => t.campo_encima,
                Estado::Pulsado => t.campo_pulsado,
                _ => t.campo,
            }),
            borde: Some(if e == Estado::Normal {
                t.borde
            } else {
                t.borde_encima
            }),
            texto: t.texto,
            subrayado: false,
        },
        (Tipo::Texto, e) => Pinta {
            fondo: match e {
                Estado::Encima => Some(aurora::mezclar(t.texto, ENCIMA, t.fondo)),
                Estado::Pulsado => Some(aurora::mezclar(t.texto, PULSADO, t.fondo)),
                _ => None,
            },
            borde: None,
            texto: match e {
                Estado::Apagado => apagado_texto,
                Estado::Normal => t.tenue,
                _ => t.texto,
            },
            subrayado: false,
        },
        (Tipo::Enlace, e) => Pinta {
            fondo: None,
            borde: None,
            texto: if e == Estado::Apagado {
                t.tenue
            } else {
                t.enlace
            },
            subrayado: matches!(e, Estado::Encima | Estado::Pulsado),
        },
    }
}

// ------------------------------------------------------------------ pasos

/// **Por donde va la ventana**: los botones, el correo o el codigo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Inicio,
    Correo,
    Codigo,
}

/// Lo que hace Escape: del codigo al correo, del correo al principio; al
/// principio, nada aqui (quien llama decide si cierra).
pub fn atras(p: Paso) -> Option<Paso> {
    match p {
        Paso::Codigo => Some(Paso::Correo),
        Paso::Correo => Some(Paso::Inicio),
        Paso::Inicio => None,
    }
}

/// **El tabulador**: el siguiente de `n` enfocables (o el anterior con
/// Mayusculas), dando la vuelta. Sin nada enfocado, el primero (o el
/// ultimo).
pub fn foco_siguiente(n: usize, actual: Option<usize>, atras: bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    Some(match (actual.filter(|i| *i < n), atras) {
        (None, false) => 0,
        (None, true) => n - 1,
        (Some(i), false) => (i + 1) % n,
        (Some(i), true) => (i + n - 1) % n,
    })
}

// ------------------------------------------------------------------ codigo

/// **Los seis cuadros del codigo**: las cifras escritas (seguidas, sin
/// huecos) y el cuadro donde va la siguiente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Codigo {
    cifras: String,
    pos: usize,
}

impl Codigo {
    pub const LARGO: usize = 6;

    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn texto(&self) -> &str {
        &self.cifras
    }

    /// La cifra del cuadro `i`, si tiene.
    pub fn cifra(&self, i: usize) -> Option<char> {
        self.cifras.chars().nth(i)
    }

    /// El cuadro con la rayita: donde cae la siguiente cifra (el ultimo si
    /// ya estan las seis).
    pub fn activo(&self) -> usize {
        self.pos.min(Self::LARGO - 1)
    }

    /// Las seis, listas para mandar.
    pub fn completo(&self) -> Option<&str> {
        (self.cifras.len() == Self::LARGO).then_some(self.cifras.as_str())
    }

    pub fn vaciar(&mut self) {
        self.cifras.clear();
        self.pos = 0;
    }

    /// Una tecla de letra: una cifra se escribe en el cuadro activo (encima
    /// de la que hubiera) y la rayita salta al siguiente. Devuelve si cambio.
    pub fn escribir(&mut self, c: char) -> bool {
        if !c.is_ascii_digit() {
            return false;
        }
        if self.pos < self.cifras.len() {
            self.cifras
                .replace_range(self.pos..self.pos + 1, c.encode_utf8(&mut [0; 4]));
            self.pos += 1;
            return true;
        }
        if self.cifras.len() >= Self::LARGO {
            return false;
        }
        self.cifras.push(c);
        self.pos = self.cifras.len();
        true
    }

    /// Retroceso: borra la cifra de antes de la rayita (si la rayita esta en
    /// un cuadro lleno al final, esa).
    pub fn borrar_atras(&mut self) -> bool {
        if self.pos == 0 {
            return false;
        }
        self.cifras.remove(self.pos - 1);
        self.pos -= 1;
        true
    }

    /// Supr: borra la del cuadro activo.
    pub fn borrar_delante(&mut self) -> bool {
        if self.pos >= self.cifras.len() {
            return false;
        }
        self.cifras.remove(self.pos);
        true
    }

    pub fn izquierda(&mut self) -> bool {
        let antes = self.pos;
        self.pos = self.pos.saturating_sub(1);
        antes != self.pos
    }

    pub fn derecha(&mut self) -> bool {
        let antes = self.pos;
        self.pos = (self.pos + 1).min(self.cifras.len());
        antes != self.pos
    }

    pub fn inicio(&mut self) {
        self.pos = 0;
    }

    pub fn fin(&mut self) {
        self.pos = self.cifras.len();
    }

    /// Un clic en el cuadro `i`: la rayita ahi (o tras la ultima cifra, si
    /// el cuadro esta vacio: no quedan huecos).
    pub fn ir_a(&mut self, i: usize) {
        self.pos = i.min(self.cifras.len());
    }

    /// **Pegar**: `limpio` es el codigo que se saco de lo pegado (el correo
    /// entero vale: `correo::limpiar_codigo`), o vacio. Si son seis cifras,
    /// ocupan los seis cuadros; si no, se pegan las cifras de `texto` donde
    /// esta la rayita, las que quepan.
    pub fn pegar(&mut self, texto: &str, limpio: &str) -> bool {
        if limpio.len() == Self::LARGO && limpio.bytes().all(|b| b.is_ascii_digit()) {
            self.cifras = limpio.to_string();
            self.pos = Self::LARGO;
            return true;
        }
        let mut cambio = false;
        for c in texto.chars().filter(char::is_ascii_digit) {
            if self.cifras.len() >= Self::LARGO && self.pos >= self.cifras.len() {
                break;
            }
            cambio |= self.escribir(c);
        }
        cambio
    }
}

// ------------------------------------------------------------------ textos

/// **Un texto partido en renglones de `ancho`**, para pintarlos centrados:
/// por palabras, y la palabra que no cabe sola (o un texto sin espacios,
/// como el chino o el japones), por letras. `medir` da lo ancho de un trozo.
/// Respeta los saltos de renglon del texto.
pub fn renglones(texto: &str, ancho: f32, medir: impl Fn(&str) -> f32) -> Vec<String> {
    let mut fuera = Vec::new();
    for parrafo in texto.split('\n') {
        let mut linea = String::new();
        for palabra in parrafo.split(' ').filter(|p| !p.is_empty()) {
            let probada = if linea.is_empty() {
                palabra.to_string()
            } else {
                format!("{linea} {palabra}")
            };
            if medir(&probada) <= ancho {
                linea = probada;
                continue;
            }
            if !linea.is_empty() {
                fuera.push(std::mem::take(&mut linea));
            }
            if medir(palabra) <= ancho {
                linea = palabra.to_string();
                continue;
            }
            // Por letras.
            for c in palabra.chars() {
                let mut probada = linea.clone();
                probada.push(c);
                if medir(&probada) > ancho && !linea.is_empty() {
                    fuera.push(std::mem::take(&mut linea));
                    linea.push(c);
                } else {
                    linea = probada;
                }
            }
        }
        fuera.push(linea);
    }
    // Un parrafo vacio en medio es un renglon en blanco; al final no.
    while fuera.last().is_some_and(String::is_empty) {
        fuera.pop();
    }
    fuera
}

/// **«0:42»**: la cuenta atras de «Reenviar» como un reloj (m:ss, y h:mm:ss
/// desde una hora).
pub fn reloj(segundos: u32) -> String {
    let (h, m, s) = (segundos / 3600, (segundos / 60) % 60, segundos % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Donde cae `trozo` dentro de `texto`, en unidades UTF-16 (`inicio`,
/// `largo`): lo que piden DirectWrite y `cajas_de_trozo` para el enlace.
pub fn trozo_utf16(texto: &str, trozo: &str) -> Option<(u32, u32)> {
    if trozo.is_empty() {
        return None;
    }
    let i = texto.find(trozo)?;
    let inicio = texto[..i].encode_utf16().count() as u32;
    Some((inicio, trozo.encode_utf16().count() as u32))
}

// ------------------------------------------------------------------ circulo

/// Una vuelta del circulo que gira, en milisegundos.
pub const VUELTA_MS: u64 = 1400;

/// **El circulo de espera** a los `ms`: el angulo donde empieza el arco y lo
/// que abarca (en radianes). Gira siempre, y el arco crece y mengua entre un
/// cuarto y tres cuartos de vuelta, como el de Material.
pub fn giro(ms: u64) -> (f32, f32) {
    use std::f32::consts::TAU;
    let fase = (ms % VUELTA_MS) as f32 / VUELTA_MS as f32;
    // Crece la primera mitad y mengua la segunda, suave.
    let ola = 0.5 - 0.5 * (fase * TAU).cos();
    let barrido = TAU * (0.25 + 0.5 * ola);
    let base = (ms % (VUELTA_MS * 3)) as f32 / (VUELTA_MS * 3) as f32 * TAU * 2.0;
    // Mientras mengua, el principio corre para alcanzar al final.
    let empuje = TAU
        * 0.5
        * if fase > 0.5 {
            ola.mul_add(-1.0, 1.0)
        } else {
            0.0
        };
    ((base + empuje) % TAU, barrido)
}

/// Los puntos de un arco (para la polilinea del circulo).
pub fn puntos_del_arco(
    centro: (f32, f32),
    radio: f32,
    inicio: f32,
    barrido: f32,
    tramos: usize,
) -> Vec<(f32, f32)> {
    let n = tramos.max(2);
    (0..=n)
        .map(|i| {
            let a = inicio + barrido * i as f32 / n as f32;
            (centro.0 + radio * a.cos(), centro.1 + radio * a.sin())
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_medidas_caen_en_la_rejilla_y_caben() {
        for v in [
            MARGEN,
            ARRIBA,
            LOGO,
            LOGO_PASO,
            ALTO_BOTON,
            HUECO_BOTONES,
            CUADRO.0,
            CUADRO.1,
            HUECO_CUADROS,
            FRANJA_ARRASTRE,
            RADIO_VENTANA,
        ] {
            assert_eq!(v % 8.0, 0.0, "{v} no es de la rejilla de 8");
        }
        assert_eq!(ANCHO % 8, 0);
        assert_eq!(ALTO % 8, 0);
        let contenido = ANCHO as f32 - 2.0 * MARGEN;
        assert_eq!(contenido, 360.0);
        assert!(ancho_de_cuadros() <= contenido, "los cuadros caben");
    }

    #[test]
    fn los_botones_se_apilan_a_lo_ancho() {
        let b = apilados(40.0, 100.0, 360.0, 3, 48.0, 16.0);
        assert_eq!(b.len(), 3);
        assert_eq!(b[0], Caja::nueva(40.0, 100.0, 360.0, 48.0));
        assert_eq!(b[2].y, 100.0 + 2.0 * 64.0);
        assert!(b.iter().all(|c| c.ancho == 360.0));
        assert_eq!(alto_de_apilados(3, 48.0, 16.0), 176.0);
        assert_eq!(alto_de_apilados(0, 48.0, 16.0), 0.0);
        assert!(b[1].contiene((200.0, 170.0)));
        assert!(!b[1].contiene((200.0, 160.0)), "el hueco no es de nadie");
    }

    #[test]
    fn la_columna_se_centra_y_si_no_cabe_empieza_arriba() {
        let ys = columna(0.0, 100.0, &[(20.0, 0.0), (20.0, 10.0)]);
        // 50 de bloque en 100: empieza en 25.
        assert_eq!(ys, vec![25.0, 55.0]);
        let ys = columna(10.0, 30.0, &[(50.0, 0.0), (50.0, 8.0)]);
        assert_eq!(ys, vec![10.0, 68.0]);
    }

    #[test]
    fn los_seis_cuadros_quedan_centrados() {
        let c = cuadros(220.0, 50.0, 1.0);
        let izq = c[0].x;
        let der = c[5].x + c[5].ancho;
        assert!((220.0 - izq - (der - 220.0)).abs() < 1e-3);
        assert_eq!(der - izq, ancho_de_cuadros());
        assert_eq!(c[1].x - c[0].x, CUADRO.0 + HUECO_CUADROS);
        // Al 150 %, todo a escala.
        let g = cuadros(330.0, 75.0, 1.5);
        assert_eq!(g[0].ancho, 72.0);
        assert_eq!(g[0].alto, 84.0);
    }

    #[test]
    fn el_tabulador_da_la_vuelta() {
        assert_eq!(foco_siguiente(3, None, false), Some(0));
        assert_eq!(foco_siguiente(3, None, true), Some(2));
        assert_eq!(foco_siguiente(3, Some(2), false), Some(0));
        assert_eq!(foco_siguiente(3, Some(0), true), Some(2));
        assert_eq!(foco_siguiente(3, Some(1), false), Some(2));
        assert_eq!(foco_siguiente(0, Some(1), false), None);
        assert_eq!(
            foco_siguiente(2, Some(7), false),
            Some(0),
            "fuera: al primero"
        );
    }

    #[test]
    fn escape_va_hacia_atras() {
        assert_eq!(atras(Paso::Codigo), Some(Paso::Correo));
        assert_eq!(atras(Paso::Correo), Some(Paso::Inicio));
        assert_eq!(atras(Paso::Inicio), None);
    }

    #[test]
    fn el_codigo_avanza_solo_y_se_completa() {
        let mut c = Codigo::nuevo();
        assert_eq!(c.activo(), 0);
        for (i, d) in "12345".chars().enumerate() {
            assert!(c.escribir(d));
            assert_eq!(c.activo(), i + 1, "salta al siguiente cuadro");
        }
        assert!(c.completo().is_none());
        assert!(!c.escribir('x'), "solo cifras");
        assert!(c.escribir('6'));
        assert_eq!(c.completo(), Some("123456"));
        assert_eq!(c.activo(), 5, "lleno: el ultimo");
        assert!(!c.escribir('7'), "no caben mas");
        assert_eq!(c.texto(), "123456");
    }

    #[test]
    fn el_codigo_se_borra_y_se_corrige() {
        let mut c = Codigo::nuevo();
        for d in "1234".chars() {
            c.escribir(d);
        }
        assert!(c.borrar_atras());
        assert_eq!(c.texto(), "123");
        assert_eq!(c.activo(), 3);
        // A la izquierda y se escribe encima.
        assert!(c.izquierda());
        assert!(c.izquierda());
        assert!(c.escribir('9'));
        assert_eq!(c.texto(), "193");
        assert_eq!(c.activo(), 2);
        assert!(c.borrar_delante());
        assert_eq!(c.texto(), "19");
        c.inicio();
        assert!(!c.izquierda());
        assert!(!c.borrar_atras());
        c.fin();
        assert!(!c.derecha());
        // Un clic en un cuadro vacio lleva tras la ultima cifra.
        c.ir_a(5);
        assert_eq!(c.activo(), 2);
        c.ir_a(0);
        assert_eq!(c.activo(), 0);
        c.vaciar();
        assert_eq!(c, Codigo::nuevo());
    }

    #[test]
    fn pegar_el_codigo_entero_o_trozos() {
        let mut c = Codigo::nuevo();
        c.escribir('5');
        // El correo entero: el codigo que se saco ocupa los seis.
        assert!(c.pegar("Tu codigo es 123 456. Caduca en 10 minutos", "123456"));
        assert_eq!(c.completo(), Some("123456"));
        // Unas cifras sueltas: donde esta la rayita, las que quepan.
        let mut c = Codigo::nuevo();
        c.escribir('1');
        assert!(c.pegar("23", ""));
        assert_eq!(c.texto(), "123");
        assert!(c.pegar("4-5-6-7-8", ""));
        assert_eq!(c.texto(), "123456");
        let mut c = Codigo::nuevo();
        assert!(!c.pegar("hola", ""));
    }

    #[test]
    fn los_renglones_parten_por_palabras_y_si_no_por_letras() {
        // Cada letra mide 1.
        let medir = |s: &str| s.chars().count() as f32;
        assert_eq!(
            renglones("uno dos tres cuatro", 8.0, medir),
            vec!["uno dos", "tres", "cuatro"]
        );
        assert_eq!(
            renglones("abcdefghij", 4.0, medir),
            vec!["abcd", "efgh", "ij"]
        );
        assert_eq!(renglones("a\n\nb", 10.0, medir), vec!["a", "", "b"]);
        assert_eq!(renglones("", 10.0, medir), Vec::<String>::new());
        assert_eq!(renglones("hola  mundo", 20.0, medir), vec!["hola mundo"]);
    }

    #[test]
    fn el_reloj_de_reenviar() {
        assert_eq!(reloj(42), "0:42");
        assert_eq!(reloj(60), "1:00");
        assert_eq!(reloj(605), "10:05");
        assert_eq!(reloj(3725), "1:02:05");
        assert_eq!(reloj(0), "0:00");
    }

    #[test]
    fn el_enlace_se_encuentra_en_utf16() {
        let t = "Al continuar aceptas la Política de privacidad.";
        assert_eq!(trozo_utf16(t, "Política de privacidad"), Some((24, 22)));
        // Con letras de dos unidades (un emoji) delante.
        assert_eq!(trozo_utf16("😀 ab", "ab"), Some((3, 2)));
        assert_eq!(trozo_utf16(t, "nada"), None);
        assert_eq!(trozo_utf16(t, ""), None);
    }

    #[test]
    fn el_circulo_gira_y_su_arco_respira() {
        use std::f32::consts::TAU;
        let mut minimo = f32::MAX;
        let mut maximo = 0.0_f32;
        for ms in (0..VUELTA_MS * 3).step_by(20) {
            let (inicio, barrido) = giro(ms);
            assert!((0.0..TAU).contains(&inicio), "{ms}: {inicio}");
            minimo = minimo.min(barrido);
            maximo = maximo.max(barrido);
        }
        assert!((minimo - TAU * 0.25).abs() < 0.05, "{minimo}");
        assert!((maximo - TAU * 0.75).abs() < 0.05, "{maximo}");
        let p = puntos_del_arco((0.0, 0.0), 10.0, 0.0, TAU / 4.0, 8);
        assert_eq!(p.len(), 9);
        assert!((p[0].0 - 10.0).abs() < 1e-4);
        assert!((p[8].1 - 10.0).abs() < 1e-4);
    }

    #[test]
    fn el_estado_de_un_boton() {
        assert_eq!(estado(true, true, true), Estado::Apagado);
        assert_eq!(estado(false, true, true), Estado::Pulsado);
        assert_eq!(
            estado(false, false, true),
            Estado::Normal,
            "arrastrado fuera"
        );
        assert_eq!(estado(false, true, false), Estado::Encima);
        assert_eq!(estado(false, false, false), Estado::Normal);
    }

    /// Todo texto sobre su fondo pasa de 4,5:1 (WCAG AA), y el anillo de
    /// foco de 3:1, en los tres estilos.
    #[test]
    fn se_lee_bien_en_los_tres_estilos() {
        use aurora::contraste;
        for (nombre, t) in [
            ("clasico", clasico()),
            ("aurora dia", de_aurora(&aurora::DIA)),
            ("aurora noche", de_aurora(&aurora::NOCHE)),
        ] {
            let pares = [
                ("texto", t.texto, t.fondo, 4.5),
                ("tenue", t.tenue, t.fondo, 4.5),
                ("texto en caja", t.texto, t.campo, 4.5),
                ("tenue en caja", t.tenue, t.campo, 4.5),
                ("sobre acento", t.sobre_acento, t.acento, 4.5),
                ("sobre acento encima", t.sobre_acento, t.acento_encima, 4.5),
                (
                    "sobre acento pulsado",
                    t.sobre_acento,
                    t.acento_pulsado,
                    4.5,
                ),
                ("error", t.error, t.fondo, 4.5),
                ("exito", t.exito, t.fondo, 3.0),
                ("dorado", t.dorado, t.fondo, 4.5),
                ("enlace", t.enlace, t.fondo, 4.5),
                ("foco", t.foco, t.fondo, 3.0),
            ];
            for (que, a, b, minimo) in pares {
                let c = contraste(a, b);
                assert!(c >= minimo, "{nombre}: {que} {a:06X}/{b:06X} = {c:.2}");
            }
            // Cada estado de un boton se distingue del normal.
            for tipo in [Tipo::Principal, Tipo::Secundario, Tipo::Texto] {
                let normal = pinta(&t, tipo, Estado::Normal);
                for e in [Estado::Encima, Estado::Pulsado, Estado::Apagado] {
                    assert_ne!(pinta(&t, tipo, e), normal, "{nombre}: {tipo:?} {e:?}");
                }
            }
        }
    }

    #[test]
    fn el_tema_sigue_a_aurora() {
        assert_eq!(tema(None), clasico());
        assert_eq!(tema(Some(&aurora::DIA)).fondo, aurora::ESQUEMA_DIA.surface);
        assert_eq!(
            tema(Some(&aurora::NOCHE)).acento,
            aurora::ESQUEMA_NOCHE.primary
        );
        assert!(!tema(Some(&aurora::DIA)).noche);
    }
}
