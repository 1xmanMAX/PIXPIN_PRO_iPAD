//! **Lo puro del dialogo de la contrasena de un archivo** (15-nov-2026): el
//! campo de la contrasena, el orden del foco, lo que hace cada tecla, donde
//! va cada cosa y las animaciones. Lo pinta y lo atiende la app
//! (`apps/pindesk/src/pedir_clave.rs`); aqui no se pinta nada, asi que todo
//! se prueba en Linux.
//!
//! # El campo y la seguridad
//!
//! [`Campo`] guarda la contrasena como letras (`char`) en un bufer de
//! [`MAXIMO`] letras reservado de una vez: nunca crece, asi que nunca deja
//! copias viejas en memoria al reasignarse. Se borra (a ceros) al vaciarlo y
//! al soltarlo. No tiene deshacer (seria otra copia), y copiar y cortar no
//! hacen nada: lo tapado no sale al portapapeles. Pegar si. Su `Debug` no
//! ensena lo escrito, solo cuantas letras hay. Lo que se prueba sale como un
//! [`Secreto`], que tambien se borra al soltarse.
//!
//! Las letras llegan ya compuestas (`WM_CHAR`, IME incluido): cualquier
//! letra de cualquier idioma vale, como en Android, que prueba varias
//! codificaciones con lo escrito.

use pindesk_geom::Rect;

use crate::dialogo::{self, Caja};

/// Cuantas letras caben en el campo como mucho.
pub const MAXIMO: usize = 256;

const VK_RETROCESO: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQUIERDA: u32 = 0x25;
const VK_DERECHA: u32 = 0x27;
const VK_INSERTAR: u32 = 0x2D;
const VK_SUPR: u32 = 0x2E;
const VK_A: u32 = 0x41;
const VK_C: u32 = 0x43;
const VK_V: u32 = 0x56;
const VK_X: u32 = 0x58;
const VK_Y: u32 = 0x59;
const VK_Z: u32 = 0x5A;

// ---------------------------------------------------------------------------
// El campo

/// **La contrasena que se esta escribiendo**, con su rayita y lo elegido.
/// Las posiciones cuentan letras, no bytes.
pub struct Campo {
    letras: Vec<char>,
    cursor: usize,
    ancla: Option<usize>,
}

impl std::fmt::Debug for Campo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Nunca lo escrito: ni en un `dbg!` ni en un registro.
        f.debug_struct("Campo")
            .field("letras", &self.letras.len())
            .field("cursor", &self.cursor)
            .finish()
    }
}

impl Default for Campo {
    fn default() -> Self {
        Self::nuevo()
    }
}

impl Drop for Campo {
    fn drop(&mut self) {
        self.vaciar();
    }
}

/// Que hizo el campo con una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    /// No es suya (Intro, Escape, Tab): la atiende el dialogo.
    NoEsMia,
    /// Era suya y el texto sigue igual (se movio la rayita, o era copiar,
    /// que aqui no hace nada).
    Movida,
    /// El texto cambio.
    Cambiada,
    /// Pegar: quien llama lee el portapapeles y lo da a [`Campo::pegar`]
    /// (asi el campo no toca el portapapeles de verdad).
    Pegar,
}

impl Campo {
    pub fn nuevo() -> Self {
        Campo {
            letras: Vec::with_capacity(MAXIMO),
            cursor: 0,
            ancla: None,
        }
    }

    pub fn len(&self) -> usize {
        self.letras.len()
    }

    pub fn is_empty(&self) -> bool {
        self.letras.is_empty()
    }

    /// Donde esta la rayita (en letras).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Lo elegido, de menor a mayor, si hay algo.
    pub fn eleccion(&self) -> Option<(usize, usize)> {
        let a = self.ancla?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }

    /// Las letras, para pintarlas una a una cuando se ensena la contrasena.
    pub fn letras(&self) -> &[char] {
        &self.letras
    }

    /// Cuanto se reservo (no cambia nunca: ver el modulo).
    pub fn capacidad(&self) -> usize {
        self.letras.capacity()
    }

    /// **Borra lo escrito a ceros** y deja el campo vacio.
    pub fn vaciar(&mut self) {
        self.letras.fill('\0');
        std::hint::black_box(&mut self.letras);
        self.letras.clear();
        self.cursor = 0;
        self.ancla = None;
    }

    fn quitar_eleccion(&mut self) -> bool {
        let Some((a, b)) = self.eleccion() else {
            self.ancla = None;
            return false;
        };
        // Lo que se quita se pisa antes de correr el resto (`drain` deja la
        // cola movida, pero lo de detras de `len` no se vuelve a leer: se
        // pone a cero para que no quede).
        let n = self.letras.len();
        self.letras.copy_within(b..n, a);
        let nuevo = n - (b - a);
        self.letras[nuevo..n].fill('\0');
        self.letras.truncate(nuevo);
        self.cursor = a;
        self.ancla = None;
        true
    }

    /// Quita las letras de `a..b` (sin eleccion de por medio).
    fn quitar(&mut self, a: usize, b: usize) {
        self.ancla = Some(a);
        self.cursor = b;
        self.quitar_eleccion();
    }

    /// Retroceso o Supr: lo elegido si lo hay; si no, `a..b`.
    fn borrar(&mut self, a: usize, b: usize) -> Respuesta {
        if self.quitar_eleccion() {
            return Respuesta::Cambiada;
        }
        if a >= b {
            return Respuesta::Movida;
        }
        self.quitar(a, b);
        Respuesta::Cambiada
    }

    /// **Una letra escrita**. Los mandos (Intro, Tab, el 0x7F de
    /// Ctrl+Retroceso) no se escriben. `false` si no entro (lleno o mando).
    pub fn escribir(&mut self, c: char) -> bool {
        if c.is_control() {
            return false;
        }
        let quitado = self.quitar_eleccion();
        if self.letras.len() >= MAXIMO {
            return quitado;
        }
        self.letras.insert(self.cursor, c);
        self.cursor += 1;
        true
    }

    /// **Lo pegado**: en una sola linea (los saltos y tabuladores fuera) y
    /// hasta llenar. `true` si cambio algo.
    pub fn pegar(&mut self, s: &str) -> bool {
        let mut cambio = self.quitar_eleccion();
        for c in s.chars().filter(|c| !c.is_control()) {
            if self.letras.len() >= MAXIMO {
                break;
            }
            self.letras.insert(self.cursor, c);
            self.cursor += 1;
            cambio = true;
        }
        cambio
    }

    fn mover(&mut self, a: usize, elegir: bool) {
        if elegir {
            if self.ancla.is_none() {
                self.ancla = Some(self.cursor);
            }
        } else {
            self.ancla = None;
        }
        self.cursor = a.min(self.letras.len());
    }

    /// Pone la rayita en `i` (un clic); con `elegir`, alarga lo elegido
    /// (Mayus+clic o arrastrar).
    pub fn ir_a(&mut self, i: usize, elegir: bool) {
        self.mover(i, elegir);
    }

    /// Todo elegido (Ctrl+A, doble clic).
    pub fn elegir_todo(&mut self) {
        self.ancla = Some(0);
        self.cursor = self.letras.len();
    }

    /// **Una tecla** con sus modificadores. Las de saltar palabras
    /// (Ctrl+flecha, Ctrl+Retroceso) van al principio o al final: en una
    /// contrasena tapada, pararse en cada palabra diria donde hay espacios.
    pub fn tecla(&mut self, vk: u32, shift: bool, ctrl: bool) -> Respuesta {
        let n = self.letras.len();
        match vk {
            VK_RETROCESO => {
                let (a, b) = if ctrl {
                    (0, self.cursor)
                } else {
                    (self.cursor.saturating_sub(1), self.cursor)
                };
                self.borrar(a, b)
            }
            // Mayus+Supr es cortar: aqui no hace nada.
            VK_SUPR if shift => Respuesta::Movida,
            VK_SUPR => {
                let b = if ctrl { n } else { (self.cursor + 1).min(n) };
                self.borrar(self.cursor, b)
            }
            VK_IZQUIERDA => {
                let a = match self.eleccion() {
                    Some((a, _)) if !shift => a,
                    _ if ctrl => 0,
                    _ => self.cursor.saturating_sub(1),
                };
                self.mover(a, shift);
                Respuesta::Movida
            }
            VK_DERECHA => {
                let a = match self.eleccion() {
                    Some((_, b)) if !shift => b,
                    _ if ctrl => n,
                    _ => self.cursor + 1,
                };
                self.mover(a, shift);
                Respuesta::Movida
            }
            VK_INICIO => {
                self.mover(0, shift);
                Respuesta::Movida
            }
            VK_FIN => {
                self.mover(n, shift);
                Respuesta::Movida
            }
            VK_A if ctrl => {
                self.elegir_todo();
                Respuesta::Movida
            }
            VK_V if ctrl => Respuesta::Pegar,
            VK_INSERTAR if shift => Respuesta::Pegar,
            // Copiar, cortar, deshacer y rehacer: nada (ver el modulo).
            VK_C | VK_X | VK_Z | VK_Y if ctrl => Respuesta::Movida,
            VK_INSERTAR if ctrl => Respuesta::Movida,
            _ => Respuesta::NoEsMia,
        }
    }

    /// **Lo escrito, para probarlo**: un [`Secreto`] que se borra al
    /// soltarse.
    pub fn secreto(&self) -> Secreto {
        let bytes: usize = self.letras.iter().map(|c| c.len_utf8()).sum();
        let mut s = String::with_capacity(bytes);
        s.extend(self.letras.iter());
        Secreto(s)
    }
}

/// **Una contrasena en claro** que se borra a ceros al soltarse. Se lee
/// como un `&str`; su `Debug` no la ensena.
pub struct Secreto(String);

impl std::ops::Deref for Secreto {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secreto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secreto(…)")
    }
}

impl Drop for Secreto {
    fn drop(&mut self) {
        // `into_bytes` se queda con el mismo bufer: se pisa ese.
        let mut b = std::mem::take(&mut self.0).into_bytes();
        b.fill(0);
        std::hint::black_box(&mut b);
    }
}

/// **Que letra cae bajo `x`**: el hueco mas cercano entre letras, con los
/// anchos de cada una desde el principio del texto (ya corrido).
pub fn indice_en_x(anchos: &[f32], x: f32) -> usize {
    let mut borde = 0.0;
    for (i, w) in anchos.iter().enumerate() {
        if x < borde + w / 2.0 {
            return i;
        }
        borde += w;
    }
    anchos.len()
}

/// **Cuanto se corre el texto** a la izquierda para que se vea la rayita:
/// lo minimo desde como estaba (`antes`), y nunca dejando hueco al final si
/// el texto cabe entero.
pub fn corrido(rayita_x: f32, total: f32, visible: f32, antes: f32) -> f32 {
    if total <= visible {
        return 0.0;
    }
    let mut c = antes.clamp(0.0, total - visible);
    if rayita_x - c > visible {
        c = rayita_x - visible;
    }
    if rayita_x < c {
        c = rayita_x;
    }
    c.clamp(0.0, total - visible)
}

/// **La rayita del campo**: si se ve a los `ms` de la ultima tecla, y dentro
/// de cuanto cambia (`None`: ya no, se queda encendida a los cinco segundos,
/// como en Windows, para no despertar la ventana).
pub fn rayita(ms: u128) -> (bool, Option<u32>) {
    const MEDIO: u128 = 530;
    if ms >= 5_000 {
        return (true, None);
    }
    ((ms / MEDIO) % 2 == 0, Some((MEDIO - ms % MEDIO) as u32 + 1))
}

/// **La sacudida del campo** al decir que la contrasena es mala, a los `ms`
/// de empezar: cuanto se corre (pixeles logicos, con signo). Unas pocas
/// idas y vueltas que se apagan; cero al acabar ([`SACUDIDA_MS`]).
pub fn sacudida(ms: u128) -> f32 {
    if ms >= SACUDIDA_MS {
        return 0.0;
    }
    let t = ms as f32 / SACUDIDA_MS as f32;
    let amplitud = 7.0 * (1.0 - t) * (1.0 - t);
    amplitud * (t * std::f32::consts::TAU * 3.5).sin()
}

/// Lo que dura la sacudida.
pub const SACUDIDA_MS: u128 = 420;

/// **El nombre del archivo, recortado por en medio** si no cabe en `max`
/// (lo mide `mide`): se quedan el principio y el final del nombre y su
/// extension, con «…» entre los dos («Presupuesto_obra_…_v3.pdf»).
pub fn elipsis_en_medio(nombre: &str, max: f32, mide: impl Fn(&str) -> f32) -> String {
    if mide(nombre) <= max {
        return nombre.to_string();
    }
    let letras: Vec<char> = nombre.chars().collect();
    // La extension (corta) va siempre entera.
    let punto = letras.iter().rposition(|c| *c == '.');
    let (tronco, ext) = match punto {
        Some(p) if p > 0 && letras.len() - p <= 8 => (&letras[..p], &letras[p..]),
        _ => (&letras[..], &letras[..0]),
    };
    let armar = |k: usize| -> String {
        let cabeza = k.div_ceil(2) + k / 6;
        let cabeza = cabeza.min(k);
        let cola = k - cabeza;
        let mut s: String = tronco[..cabeza].iter().collect();
        s.push('…');
        s.extend(&tronco[tronco.len() - cola..]);
        s.extend(ext);
        s
    };
    // Las mas letras del tronco que caben (busqueda binaria).
    let (mut bajo, mut alto) = (0usize, tronco.len().saturating_sub(1));
    while bajo < alto {
        let k = (bajo + alto).div_ceil(2);
        if mide(&armar(k)) <= max {
            bajo = k;
        } else {
            alto = k - 1;
        }
    }
    armar(bajo)
}

/// **Donde se abre la ventana** (`ancho` x `alto`, pixeles fisicos): centrada
/// sobre la ventana que lo pidio (`padre`) si la hay y se ve, o en el area
/// de trabajo del monitor, un poco por encima del centro; sin salirse nunca
/// de `trabajo`.
pub fn colocar(padre: Option<Rect>, trabajo: Rect, ancho: u32, alto: u32) -> (i32, i32) {
    let (w, h) = (ancho as i32, alto as i32);
    let (cx, cy) = match padre.filter(|p| p.ancho >= 160 && p.alto >= 120) {
        Some(p) => (p.x + p.ancho as i32 / 2, p.y + p.alto as i32 / 2),
        None => (
            trabajo.x + trabajo.ancho as i32 / 2,
            trabajo.y + trabajo.alto as i32 * 9 / 20,
        ),
    };
    let ajustar = |c: i32, lado: i32, desde: i32, largo: u32| -> i32 {
        let max = desde + largo as i32 - lado;
        (c - lado / 2).min(max).max(desde)
    };
    (
        ajustar(cx, w, trabajo.x, trabajo.ancho),
        ajustar(cy, h, trabajo.y, trabajo.alto),
    )
}

// ---------------------------------------------------------------------------
// El foco y las teclas

/// **Lo que tiene el foco de teclado**, en el orden de Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Campo,
    /// El ojo de ver u ocultar, dentro del campo.
    Ojo,
    Recordar,
    Abrir,
    Cancelar,
}

const ORDEN: [Foco; 5] = [
    Foco::Campo,
    Foco::Ojo,
    Foco::Recordar,
    Foco::Abrir,
    Foco::Cancelar,
];

impl Foco {
    /// El siguiente con Tab (o el anterior con Mayus+Tab), dando la vuelta.
    pub fn siguiente(self, atras: bool) -> Foco {
        let i = ORDEN.iter().position(|f| *f == self).unwrap_or(0);
        let n = ORDEN.len();
        ORDEN[if atras { (i + n - 1) % n } else { (i + 1) % n }]
    }
}

/// Lo que pide una tecla al dialogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Abrir,
    Cancelar,
    AlternarOjo,
    AlternarRecordar,
    Enfocar(Foco),
    /// Es del campo: que la atienda [`Campo::tecla`].
    AlCampo,
}

/// **Lo que hace una tecla** con el foco en `foco`. Mientras se prueba la
/// contrasena (`ocupado`) no hace nada. Intro abre (salvo sobre Cancelar),
/// Escape cancela, Tab mueve el foco, Espacio pulsa lo enfocado.
pub fn tecla(foco: Foco, vk: u32, shift: bool, ctrl: bool, ocupado: bool) -> Option<Accion> {
    if ocupado {
        return None;
    }
    match vk {
        VK_ESCAPE => Some(Accion::Cancelar),
        VK_TAB if !ctrl => Some(Accion::Enfocar(foco.siguiente(shift))),
        VK_ENTRAR => Some(if foco == Foco::Cancelar {
            Accion::Cancelar
        } else {
            Accion::Abrir
        }),
        VK_ESPACIO if !ctrl => match foco {
            Foco::Campo => Some(Accion::AlCampo),
            Foco::Ojo => Some(Accion::AlternarOjo),
            Foco::Recordar => Some(Accion::AlternarRecordar),
            Foco::Abrir => Some(Accion::Abrir),
            Foco::Cancelar => Some(Accion::Cancelar),
        },
        _ if foco == Foco::Campo => Some(Accion::AlCampo),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Donde va cada cosa

/// El ancho de la tarjeta (logico).
pub const ANCHO: f32 = 400.0;

/// **Las cajas del dialogo** en pixeles de la ventana, ya escalados. La
/// ventana es la tarjeta mas su sombra ([`dialogo::SOMBRA`]) alrededor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disposicion {
    pub escala: f32,
    pub ventana: (f32, f32),
    pub tarjeta: Caja,
    /// El circulo del candado.
    pub candado: Caja,
    pub titulo_y: f32,
    pub subtitulo_y: f32,
    /// La ficha del archivo: su fila (la ficha se centra y se ajusta a lo
    /// que mida el nombre, como mucho `ficha.ancho`).
    pub ficha: Caja,
    pub campo: Caja,
    /// Dentro del campo: el ojo y, a su izquierda, el aviso de Bloq Mayus.
    pub ojo: Caja,
    pub mayus: Caja,
    /// Donde va el texto dentro del campo.
    pub texto: Caja,
    /// La linea de debajo del campo (lo que fallo, o Bloq Mayus).
    pub mensaje_y: f32,
    pub recordar: Caja,
    pub interruptor: Caja,
    pub abrir: Caja,
    pub cancelar: Caja,
    /// Por donde se arrastra la ventana (la cabecera, sin nada que pulsar).
    pub arrastre: Caja,
}

/// **El dialogo a `escala`** (1 = 100 %).
pub fn disponer(escala: f32) -> Disposicion {
    let e = |v: f32| v * escala;
    let s = dialogo::SOMBRA;
    let m = dialogo::MARGEN;
    let alto_tarjeta = 412.0;
    let caja = |x: f32, y: f32, w: f32, h: f32| Caja::nueva(e(s + x), e(s + y), e(w), e(h));
    let dentro = ANCHO - 2.0 * m;
    let campo = caja(m, 216.0, dentro, dialogo::CAMPO_ALTO);
    let ojo = Caja::nueva(
        campo.derecha() - e(6.0 + 32.0),
        campo.y + (campo.alto - e(32.0)) / 2.0,
        e(32.0),
        e(32.0),
    );
    let mayus = Caja::nueva(
        ojo.x - e(4.0 + 24.0),
        campo.y + (campo.alto - e(24.0)) / 2.0,
        e(24.0),
        e(24.0),
    );
    let texto = Caja::nueva(
        campo.x + e(14.0),
        campo.y,
        ojo.x - e(6.0) - (campo.x + e(14.0)),
        campo.alto,
    );
    let boton = (dentro - dialogo::BOTON_HUECO) / 2.0;
    Disposicion {
        escala,
        ventana: (e(ANCHO + 2.0 * s), e(alto_tarjeta + 2.0 * s)),
        tarjeta: caja(0.0, 0.0, ANCHO, alto_tarjeta),
        candado: caja(ANCHO / 2.0 - 28.0, 28.0, 56.0, 56.0),
        titulo_y: e(s + 100.0),
        subtitulo_y: e(s + 128.0),
        ficha: caja(m, 160.0, dentro, 36.0),
        campo,
        ojo,
        mayus,
        texto,
        mensaje_y: e(s + 268.0),
        recordar: caja(m - 4.0, 296.0, dentro + 8.0, 28.0),
        interruptor: caja(m, 299.0, 40.0, 22.0),
        abrir: caja(m, 348.0, boton, dialogo::BOTON_ALTO),
        cancelar: caja(
            m + boton + dialogo::BOTON_HUECO,
            348.0,
            boton,
            dialogo::BOTON_ALTO,
        ),
        arrastre: caja(0.0, 0.0, ANCHO, 156.0),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn escrito(c: &Campo) -> String {
        c.letras().iter().collect()
    }

    fn con(t: &str) -> Campo {
        let mut c = Campo::nuevo();
        for l in t.chars() {
            c.escribir(l);
        }
        c
    }

    #[test]
    fn se_escribe_cualquier_letra_y_los_mandos_no() {
        let mut c = Campo::nuevo();
        for l in "contraseña 日本語 🔑 مرور".chars() {
            c.escribir(l);
        }
        for l in ['\r', '\t', '\u{8}', '\u{7f}', '\u{1b}', '\u{16}'] {
            assert!(!c.escribir(l));
        }
        assert_eq!(escrito(&c), "contraseña 日本語 🔑 مرور");
        assert_eq!(&*c.secreto(), "contraseña 日本語 🔑 مرور");
    }

    #[test]
    fn el_bufer_no_crece_nunca_ni_lleno() {
        let mut c = Campo::nuevo();
        let cap = c.capacidad();
        assert!(cap >= MAXIMO);
        for _ in 0..MAXIMO + 20 {
            c.escribir('x');
        }
        assert_eq!(c.len(), MAXIMO);
        c.tecla(VK_INICIO, false, false);
        c.pegar("mucho mas de lo que cabe");
        assert_eq!(c.len(), MAXIMO);
        assert_eq!(c.capacidad(), cap, "sin reasignar: sin copias viejas");
    }

    #[test]
    fn vaciar_lo_pone_a_cero_y_debug_no_lo_ensena() {
        let mut c = con("secreta");
        let d = format!("{c:?} {:?}", c.secreto());
        assert!(!d.contains("secreta"), "{d}");
        c.vaciar();
        assert!(c.is_empty());
        assert_eq!(c.cursor(), 0);
        assert_eq!(c.capacidad(), MAXIMO);
    }

    #[test]
    fn borrar_mover_y_elegir_como_en_una_caja_de_windows() {
        let mut c = con("abcdef");
        assert_eq!(c.tecla(VK_RETROCESO, false, false), Respuesta::Cambiada);
        assert_eq!(escrito(&c), "abcde");
        c.tecla(VK_IZQUIERDA, false, false);
        c.tecla(VK_IZQUIERDA, false, false);
        assert_eq!(c.cursor(), 3);
        c.tecla(VK_SUPR, false, false);
        assert_eq!(escrito(&c), "abce");
        // Mayus+Inicio elige hasta el principio y una letra lo sustituye.
        c.tecla(VK_INICIO, true, false);
        assert_eq!(c.eleccion(), Some((0, 3)));
        c.escribir('Z');
        assert_eq!(escrito(&c), "Ze");
        // Ctrl+Retroceso borra todo lo de delante (no por palabras).
        let mut c = con("dos palabras");
        c.tecla(VK_RETROCESO, false, true);
        assert!(c.is_empty());
        let mut c = con("dos palabras");
        c.tecla(VK_INICIO, false, false);
        c.tecla(VK_SUPR, false, true);
        assert!(c.is_empty());
        // Ctrl+flecha va al extremo.
        let mut c = con("uno dos");
        c.tecla(VK_IZQUIERDA, false, true);
        assert_eq!(c.cursor(), 0);
        c.tecla(VK_DERECHA, false, true);
        assert_eq!(c.cursor(), 7);
        // Con algo elegido, la flecha lo cierra por su lado.
        c.elegir_todo();
        c.tecla(VK_IZQUIERDA, false, false);
        assert_eq!((c.cursor(), c.eleccion()), (0, None));
        // Retroceso al principio no cambia nada.
        assert_eq!(c.tecla(VK_RETROCESO, false, false), Respuesta::Movida);
    }

    #[test]
    fn copiar_y_cortar_no_hacen_nada_y_pegar_lo_pide_fuera() {
        let mut c = con("clave");
        c.elegir_todo();
        for (vk, shift, ctrl) in [
            (VK_C, false, true),
            (VK_X, false, true),
            (VK_INSERTAR, false, true),
            (VK_SUPR, true, false),
            (VK_Z, false, true),
        ] {
            assert_eq!(c.tecla(vk, shift, ctrl), Respuesta::Movida);
            assert_eq!(escrito(&c), "clave", "{vk:#x} no toca lo escrito");
        }
        assert_eq!(c.tecla(VK_V, false, true), Respuesta::Pegar);
        assert_eq!(c.tecla(VK_INSERTAR, true, false), Respuesta::Pegar);
        // Lo pegado sustituye lo elegido, en una linea.
        assert!(c.pegar("otra\r\nclave\t2"));
        assert_eq!(escrito(&c), "otraclave2");
        assert_eq!(c.tecla(VK_ENTRAR, false, false), Respuesta::NoEsMia);
    }

    #[test]
    fn el_secreto_es_lo_escrito_y_se_suelta() {
        let c = con("ñandú");
        let s = c.secreto();
        assert_eq!(&*s, "ñandú");
        drop(s);
    }

    #[test]
    fn el_clic_cae_en_el_hueco_mas_cercano() {
        let anchos = [10.0, 10.0, 10.0];
        assert_eq!(indice_en_x(&anchos, -5.0), 0);
        assert_eq!(indice_en_x(&anchos, 4.0), 0);
        assert_eq!(indice_en_x(&anchos, 6.0), 1);
        assert_eq!(indice_en_x(&anchos, 26.0), 3);
        assert_eq!(indice_en_x(&anchos, 99.0), 3);
        assert_eq!(indice_en_x(&[], 9.0), 0);
    }

    #[test]
    fn el_texto_se_corre_lo_justo_para_ver_la_rayita() {
        assert_eq!(corrido(50.0, 80.0, 100.0, 30.0), 0.0, "cabe entero");
        assert_eq!(corrido(150.0, 200.0, 100.0, 0.0), 50.0);
        assert_eq!(corrido(120.0, 200.0, 100.0, 50.0), 50.0, "se queda");
        assert_eq!(corrido(10.0, 200.0, 100.0, 50.0), 10.0);
        assert_eq!(corrido(200.0, 200.0, 100.0, 0.0), 100.0);
    }

    #[test]
    fn la_rayita_parpadea_y_se_queda_quieta() {
        assert_eq!(rayita(0), (true, Some(531)));
        assert!(!rayita(600).0);
        assert_eq!(rayita(6_000), (true, None));
    }

    #[test]
    fn la_sacudida_va_y_viene_y_acaba_quieta() {
        assert_eq!(sacudida(0), 0.0);
        assert_eq!(sacudida(SACUDIDA_MS), 0.0);
        let v: Vec<f32> = (0..SACUDIDA_MS).step_by(10).map(sacudida).collect();
        assert!(v.iter().any(|x| *x > 2.0) && v.iter().any(|x| *x < -2.0));
        assert!(v.iter().all(|x| x.abs() <= 7.0));
        assert!(sacudida(380).abs() < 1.0, "se apaga al final");
    }

    #[test]
    fn el_nombre_largo_se_recorta_por_en_medio_y_guarda_la_extension() {
        let mide = |s: &str| s.chars().count() as f32 * 7.0;
        assert_eq!(elipsis_en_medio("Corto.pdf", 200.0, mide), "Corto.pdf");
        let largo = "Presupuesto de la obra de la calle Mayor revisado v3.xlsx";
        let r = elipsis_en_medio(largo, 210.0, mide);
        assert!(mide(&r) <= 210.0, "{r}");
        assert!(r.contains('…') && r.ends_with(".xlsx"), "{r}");
        assert!(r.starts_with("Presupuesto"), "{r}");
        assert!(r.chars().count() >= 28, "aprovecha el sitio: {r}");
        // Sin extension, o con una que no lo es, tambien.
        let r = elipsis_en_medio(&"x".repeat(80), 70.0, mide);
        assert!(r.contains('…') && mide(&r) <= 70.0);
        let r = elipsis_en_medio("informe.version.definitiva.final", 100.0, mide);
        assert!(r.contains('…') && mide(&r) <= 100.0, "{r}");
        // Letras de varios bytes no se parten.
        let r = elipsis_en_medio("日本語のとても長いファイル名です.docx", 70.0, mide);
        assert!(r.ends_with(".docx"));
    }

    #[test]
    fn se_centra_sobre_quien_lo_pidio_sin_salirse_del_monitor() {
        let trabajo = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        };
        let padre = Rect {
            x: 100,
            y: 100,
            ancho: 800,
            alto: 600,
        };
        assert_eq!(colocar(Some(padre), trabajo, 400, 300), (300, 250));
        // Sin padre (o uno diminuto): en el monitor, algo por encima del centro.
        let (x, y) = colocar(None, trabajo, 400, 300);
        assert_eq!(x, 760);
        assert!(y < (1040 - 300) / 2);
        let enano = Rect {
            ancho: 50,
            alto: 20,
            ..padre
        };
        assert_eq!(colocar(Some(enano), trabajo, 400, 300), (x, y));
        // Pegado al borde: se queda dentro.
        let esquina = Rect {
            x: 1700,
            y: 900,
            ancho: 400,
            alto: 300,
        };
        assert_eq!(colocar(Some(esquina), trabajo, 400, 300), (1520, 740));
        // En un segundo monitor a la izquierda.
        let otro = Rect {
            x: -1280,
            y: 0,
            ancho: 1280,
            alto: 984,
        };
        let (x, _) = colocar(None, otro, 400, 300);
        assert_eq!(x, -1280 + 440);
    }

    #[test]
    fn tab_recorre_todo_en_orden_y_da_la_vuelta() {
        let mut f = Foco::Campo;
        let mut vistos = vec![f];
        for _ in 0..5 {
            f = f.siguiente(false);
            vistos.push(f);
        }
        assert_eq!(
            vistos,
            [
                Foco::Campo,
                Foco::Ojo,
                Foco::Recordar,
                Foco::Abrir,
                Foco::Cancelar,
                Foco::Campo
            ]
        );
        assert_eq!(Foco::Campo.siguiente(true), Foco::Cancelar);
    }

    #[test]
    fn intro_abre_escape_cancela_y_espacio_pulsa_lo_enfocado() {
        use Accion::*;
        assert_eq!(
            tecla(Foco::Campo, VK_ENTRAR, false, false, false),
            Some(Abrir)
        );
        assert_eq!(
            tecla(Foco::Recordar, VK_ENTRAR, false, false, false),
            Some(Abrir)
        );
        assert_eq!(
            tecla(Foco::Cancelar, VK_ENTRAR, false, false, false),
            Some(Cancelar)
        );
        assert_eq!(
            tecla(Foco::Ojo, VK_ESCAPE, false, false, false),
            Some(Cancelar)
        );
        assert_eq!(
            tecla(Foco::Ojo, VK_ESPACIO, false, false, false),
            Some(AlternarOjo)
        );
        assert_eq!(
            tecla(Foco::Recordar, VK_ESPACIO, false, false, false),
            Some(AlternarRecordar)
        );
        assert_eq!(
            tecla(Foco::Campo, VK_ESPACIO, false, false, false),
            Some(AlCampo)
        );
        assert_eq!(
            tecla(Foco::Campo, VK_TAB, true, false, false),
            Some(Enfocar(Foco::Cancelar))
        );
        assert_eq!(tecla(Foco::Campo, VK_A, false, true, false), Some(AlCampo));
        assert_eq!(tecla(Foco::Abrir, VK_A, false, true, false), None);
        // Mientras se prueba, nada (ni Escape: no se puede parar a medias).
        assert_eq!(tecla(Foco::Campo, VK_ESCAPE, false, false, true), None);
        assert_eq!(tecla(Foco::Campo, VK_ENTRAR, false, false, true), None);
    }

    #[test]
    fn la_disposicion_cabe_en_la_tarjeta_y_no_se_pisa() {
        for escala in [1.0, 1.25, 1.5, 2.0] {
            let d = disponer(escala);
            let t = d.tarjeta;
            let dentro = |c: &Caja| {
                c.x >= t.x - 0.01
                    && c.y >= t.y - 0.01
                    && c.derecha() <= t.derecha() + 0.01
                    && c.abajo() <= t.abajo() + 0.01
            };
            for c in [
                d.candado,
                d.ficha,
                d.campo,
                d.ojo,
                d.mayus,
                d.recordar,
                d.interruptor,
                d.abrir,
                d.cancelar,
            ] {
                assert!(dentro(&c), "{c:?} a {escala}");
            }
            assert!(d.ventana.0 > t.derecha() && d.ventana.1 > t.abajo());
            // De arriba abajo, sin pisarse.
            assert!(d.candado.abajo() <= d.titulo_y);
            assert!(d.subtitulo_y + 18.0 * escala <= d.ficha.y);
            assert!(d.ficha.abajo() <= d.campo.y);
            assert!(d.campo.abajo() <= d.mensaje_y);
            assert!(d.mensaje_y + 18.0 * escala <= d.recordar.y);
            assert!(d.recordar.abajo() <= d.abrir.y);
            assert!(d.abrir.derecha() < d.cancelar.x);
            assert_eq!(d.abrir.ancho, d.cancelar.ancho);
            // El ojo y el aviso, dentro del campo y a la derecha del texto.
            assert!(d.ojo.derecha() <= d.campo.derecha() && d.mayus.derecha() <= d.ojo.x);
            assert!(d.texto.derecha() <= d.ojo.x);
            // Lo que se arrastra no tapa nada que se pulse.
            assert!(d.arrastre.abajo() <= d.ficha.abajo() && d.arrastre.abajo() <= d.campo.y);
            // En la rejilla de 4 (a 100 %).
            if escala == 1.0 {
                for v in [
                    d.candado.y,
                    d.titulo_y,
                    d.subtitulo_y,
                    d.ficha.y,
                    d.campo.y,
                    d.mensaje_y,
                    d.recordar.y,
                    d.abrir.y,
                    d.tarjeta.abajo(),
                ] {
                    assert_eq!((v - dialogo::SOMBRA) % dialogo::REJILLA, 0.0, "{v}");
                }
            }
        }
    }
}
