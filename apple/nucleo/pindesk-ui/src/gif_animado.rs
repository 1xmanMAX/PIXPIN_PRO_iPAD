//! **Leer un GIF animado**, fotograma a fotograma (10-dic-2026, Android
//! 0.282 `DecodificadorGif`: «GIF animados en el chat y en el visor»).
//!
//! WIC (y `image` sin su `gif`) da el primer fotograma y ya: para que el GIF
//! se mueva hace falta componer cada uno sobre el anterior como dice el
//! formato. Escrito a mano, como el codificador de `pindesk_codec::gif`: un
//! GIF es una paleta y un LZW, y basta con `std` (por eso vive aqui, que se
//! prueba en cualquier maquina).
//!
//! - **Composicion de verdad**: subimagenes con su posicion, el color
//!   transparente, los metodos de descarte 0/1 (se queda), 2 (al fondo,
//!   transparente) y 3 (lo de antes), paletas locales y entrelazado.
//! - **Con tope** ([`Topes`]): de fotogramas y de bytes en total. Cada
//!   fotograma compuesto se reduce al lado pedido antes de guardarlo: un GIF
//!   de 600 fotogramas de 1080p no se queda en memoria entero.
//! - **El retardo** como los navegadores: menos de 2 centesimas (0 o 1, lo
//!   que ponen muchos GIF «lo mas rapido posible») cuenta como 10.
//! - **Un GIF roto** da lo que se pudo leer hasta el fallo; sin ningun
//!   fotograma entero, error.

/// Una imagen RGBA (sin premultiplicar), fila a fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagenRgba {
    pub ancho: u32,
    pub alto: u32,
    pub pixeles: Vec<u8>,
}

/// Un fotograma ya compuesto y cuanto se ve.
#[derive(Debug, Clone, PartialEq)]
pub struct Fotograma {
    pub imagen: ImagenRgba,
    pub ms: u32,
}

/// Lo leido de un GIF.
#[derive(Debug, Clone, PartialEq)]
pub struct Animacion {
    /// Lo que mide el lienzo del GIF (antes de reducir).
    pub ancho: u32,
    pub alto: u32,
    pub fotogramas: Vec<Fotograma>,
    /// Si se quedo sin leer alguno por los topes.
    pub recortada: bool,
}

impl Animacion {
    /// Lo que dura una vuelta, en ms.
    pub fn duracion(&self) -> u64 {
        self.fotogramas.iter().map(|f| f.ms as u64).sum()
    }

    /// **El fotograma que toca** a los `ms` de empezar (en bucle).
    pub fn indice_en(&self, ms: u64) -> usize {
        let total = self.duracion();
        if total == 0 || self.fotogramas.len() < 2 {
            return 0;
        }
        let mut t = ms % total;
        for (i, f) in self.fotogramas.iter().enumerate() {
            if t < f.ms as u64 {
                return i;
            }
            t -= f.ms as u64;
        }
        self.fotogramas.len() - 1
    }

    /// Cuantos ms faltan, a los `ms` de empezar, para el siguiente cambio
    /// de fotograma. `None` si no se mueve.
    pub fn ms_hasta_el_siguiente(&self, ms: u64) -> Option<u64> {
        let total = self.duracion();
        if total == 0 || self.fotogramas.len() < 2 {
            return None;
        }
        let mut t = ms % total;
        for f in &self.fotogramas {
            if t < f.ms as u64 {
                return Some(f.ms as u64 - t);
            }
            t -= f.ms as u64;
        }
        Some(1)
    }
}

/// Los topes de lo que se guarda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Topes {
    /// El lado mayor de cada fotograma guardado (se reduce si pasa).
    pub lado: u32,
    /// Cuantos fotogramas como mucho.
    pub fotogramas: usize,
    /// Cuantos bytes RGBA como mucho entre todos.
    pub bytes: usize,
}

impl Default for Topes {
    fn default() -> Self {
        Topes {
            lado: 520,
            fotogramas: 300,
            bytes: 32 * 1024 * 1024,
        }
    }
}

/// Por que no se pudo leer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorLectura {
    /// No empieza como un GIF.
    NoEsGif,
    /// Sin ningun fotograma que se pueda leer.
    SinFotogramas,
    /// Un lienzo mas grande de lo que se acepta.
    Enorme(u32, u32),
}

/// El lado mayor de un lienzo de GIF que se acepta (como el de un JPEG).
const LADO_MAXIMO: u32 = 16_384;

/// **Si `bytes` es un GIF con mas de un fotograma** (sin componer nada:
/// recorre los bloques). Para no animar lo que no se mueve.
pub fn es_animado(bytes: &[u8]) -> bool {
    let mut l = match Lector::nuevo(bytes) {
        Ok(l) => l,
        Err(_) => return false,
    };
    let mut n = 0;
    while let Some(b) = l.siguiente_bloque() {
        if let Bloque::Imagen(d) = b {
            n += 1;
            if n >= 2 {
                return true;
            }
            if l.saltar_datos(&d).is_none() {
                return false;
            }
        }
    }
    false
}

/// **Lee la animacion de `bytes`**, compuesta y reducida segun `topes`.
pub fn leer(bytes: &[u8], topes: Topes) -> Result<Animacion, ErrorLectura> {
    let mut l = Lector::nuevo(bytes)?;
    let (ancho, alto) = (l.ancho, l.alto);
    let mut lienzo = vec![0u8; ancho as usize * alto as usize * 4];
    let mut fotogramas: Vec<Fotograma> = Vec::new();
    let mut bytes_usados = 0usize;
    let mut recortada = false;
    let mut control = Control::default();
    while let Some(b) = l.siguiente_bloque() {
        match b {
            Bloque::Control(c) => control = c,
            Bloque::Imagen(d) => {
                if fotogramas.len() >= topes.fotogramas || bytes_usados >= topes.bytes {
                    recortada = true;
                    break;
                }
                let Some(indices) = l.leer_datos(&d) else {
                    break;
                };
                let antes = (control.descarte == 3).then(|| lienzo.clone());
                componer(&mut lienzo, ancho, &d, &indices, &control, l.paleta_de(&d));
                let imagen = reducir(
                    ImagenRgba {
                        ancho,
                        alto,
                        pixeles: lienzo.clone(),
                    },
                    topes.lado,
                );
                bytes_usados += imagen.pixeles.len();
                fotogramas.push(Fotograma {
                    imagen,
                    ms: if control.centesimas < 2 {
                        100
                    } else {
                        control.centesimas as u32 * 10
                    },
                });
                // Lo que pide el descarte, para el siguiente.
                match control.descarte {
                    2 => vaciar(&mut lienzo, ancho, alto, &d),
                    3 => {
                        if let Some(a) = antes {
                            lienzo = a;
                        }
                    }
                    _ => {}
                }
                control = Control::default();
            }
        }
    }
    if fotogramas.is_empty() {
        return Err(ErrorLectura::SinFotogramas);
    }
    Ok(Animacion {
        ancho,
        alto,
        fotogramas,
        recortada,
    })
}

/// El fotograma reducido a `lado` de lado mayor, sin deformarlo (nunca se
/// agranda), con la media de cada caja (lo transparente pesa nada).
fn reducir(imagen: ImagenRgba, lado: u32) -> ImagenRgba {
    let mayor = imagen.ancho.max(imagen.alto);
    if lado == 0 || mayor <= lado {
        return imagen;
    }
    let k = lado as f64 / mayor as f64;
    let w = ((imagen.ancho as f64 * k).round() as u32).clamp(1, lado);
    let h = ((imagen.alto as f64 * k).round() as u32).clamp(1, lado);
    let (aw, ah) = (imagen.ancho as u64, imagen.alto as u64);
    let mut pixeles = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as u64 {
        let (y0, y1) = (
            y * ah / h as u64,
            ((y + 1) * ah / h as u64).max(y * ah / h as u64 + 1),
        );
        for x in 0..w as u64 {
            let (x0, x1) = (
                x * aw / w as u64,
                ((x + 1) * aw / w as u64).max(x * aw / w as u64 + 1),
            );
            let mut s = [0u64; 4];
            for yy in y0..y1.min(ah) {
                for xx in x0..x1.min(aw) {
                    let i = ((yy * aw + xx) * 4) as usize;
                    let a = imagen.pixeles[i + 3] as u64;
                    s[0] += imagen.pixeles[i] as u64 * a;
                    s[1] += imagen.pixeles[i + 1] as u64 * a;
                    s[2] += imagen.pixeles[i + 2] as u64 * a;
                    s[3] += a;
                }
            }
            let n = ((y1.min(ah) - y0) * (x1.min(aw) - x0)).max(1);
            let media = |c: u64| (c + s[3] / 2).checked_div(s[3]).unwrap_or(0) as u8;
            if s[3] == 0 {
                pixeles.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                pixeles.extend_from_slice(&[
                    media(s[0]),
                    media(s[1]),
                    media(s[2]),
                    ((s[3] + n / 2) / n) as u8,
                ]);
            }
        }
    }
    ImagenRgba {
        ancho: w,
        alto: h,
        pixeles,
    }
}

/// La Graphic Control Extension: lo que vale para la imagen que sigue.
#[derive(Debug, Clone, Copy, Default)]
struct Control {
    descarte: u8,
    centesimas: u16,
    transparente: Option<u8>,
}

/// Un Image Descriptor, con donde empiezan sus datos.
#[derive(Debug, Clone)]
struct Descriptor {
    izquierda: u32,
    arriba: u32,
    ancho: u32,
    alto: u32,
    entrelazada: bool,
    /// La paleta local, si la trae (RGB).
    paleta: Option<Vec<[u8; 3]>>,
    /// El tamano minimo de codigo del LZW.
    minimo: u8,
    /// Donde empiezan sus sub-bloques de datos.
    datos: usize,
}

enum Bloque {
    Control(Control),
    Imagen(Descriptor),
}

struct Lector<'a> {
    b: &'a [u8],
    pos: usize,
    ancho: u32,
    alto: u32,
    global: Option<Vec<[u8; 3]>>,
}

fn paleta(b: &[u8], pos: usize, bits: u8) -> Option<Vec<[u8; 3]>> {
    let n = 1usize << (bits + 1);
    let t = b.get(pos..pos + n * 3)?;
    Some(t.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect())
}

impl<'a> Lector<'a> {
    fn nuevo(b: &'a [u8]) -> Result<Self, ErrorLectura> {
        if b.len() < 13 || !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
            return Err(ErrorLectura::NoEsGif);
        }
        let ancho = u16::from_le_bytes([b[6], b[7]]) as u32;
        let alto = u16::from_le_bytes([b[8], b[9]]) as u32;
        if ancho == 0 || alto == 0 {
            return Err(ErrorLectura::SinFotogramas);
        }
        if ancho > LADO_MAXIMO || alto > LADO_MAXIMO {
            return Err(ErrorLectura::Enorme(ancho, alto));
        }
        let banderas = b[10];
        let mut pos = 13;
        let global = if banderas & 0x80 != 0 {
            let bits = banderas & 0x07;
            let p = paleta(b, pos, bits).ok_or(ErrorLectura::NoEsGif)?;
            pos += p.len() * 3;
            Some(p)
        } else {
            None
        };
        Ok(Lector {
            b,
            pos,
            ancho,
            alto,
            global,
        })
    }

    fn paleta_de<'p>(&'p self, d: &'p Descriptor) -> &'p [[u8; 3]] {
        d.paleta
            .as_deref()
            .or(self.global.as_deref())
            .unwrap_or(&[])
    }

    /// Salta sub-bloques desde `pos`; devuelve donde acaban.
    fn tras_subbloques(&self, mut pos: usize) -> Option<usize> {
        loop {
            let n = *self.b.get(pos)? as usize;
            pos += 1;
            if n == 0 {
                return Some(pos);
            }
            pos += n;
            if pos > self.b.len() {
                return None;
            }
        }
    }

    /// El siguiente bloque que importa (controles e imagenes); `None` al
    /// final o si esta roto. Tras una imagen hay que leer o saltar sus
    /// datos antes de pedir otro.
    fn siguiente_bloque(&mut self) -> Option<Bloque> {
        loop {
            let t = *self.b.get(self.pos)?;
            self.pos += 1;
            match t {
                0x3B => return None,
                0x21 => {
                    let etiqueta = *self.b.get(self.pos)?;
                    self.pos += 1;
                    if etiqueta == 0xF9 {
                        let n = *self.b.get(self.pos)? as usize;
                        let c = self.b.get(self.pos + 1..self.pos + 1 + n.max(4))?;
                        let control = Control {
                            descarte: (c[0] >> 2) & 0x07,
                            centesimas: u16::from_le_bytes([c[1], c[2]]),
                            transparente: (c[0] & 1 != 0).then_some(c[3]),
                        };
                        self.pos = self.tras_subbloques(self.pos)?;
                        return Some(Bloque::Control(control));
                    }
                    self.pos = self.tras_subbloques(self.pos)?;
                }
                0x2C => {
                    let d = self.b.get(self.pos..self.pos + 9)?;
                    let izquierda = u16::from_le_bytes([d[0], d[1]]) as u32;
                    let arriba = u16::from_le_bytes([d[2], d[3]]) as u32;
                    let ancho = u16::from_le_bytes([d[4], d[5]]) as u32;
                    let alto = u16::from_le_bytes([d[6], d[7]]) as u32;
                    let banderas = d[8];
                    self.pos += 9;
                    let paleta_local = if banderas & 0x80 != 0 {
                        let p = paleta(self.b, self.pos, banderas & 0x07)?;
                        self.pos += p.len() * 3;
                        Some(p)
                    } else {
                        None
                    };
                    let minimo = *self.b.get(self.pos)?;
                    self.pos += 1;
                    return Some(Bloque::Imagen(Descriptor {
                        izquierda,
                        arriba,
                        ancho,
                        alto,
                        entrelazada: banderas & 0x40 != 0,
                        paleta: paleta_local,
                        minimo,
                        datos: self.pos,
                    }));
                }
                // Algo que no es un bloque: se acaba aqui.
                _ => return None,
            }
        }
    }

    fn saltar_datos(&mut self, d: &Descriptor) -> Option<()> {
        self.pos = self.tras_subbloques(d.datos)?;
        Some(())
    }

    /// Los indices de la imagen `d`, ya en orden de filas (sin entrelazar).
    /// `None` si los datos estan rotos del todo.
    fn leer_datos(&mut self, d: &Descriptor) -> Option<Vec<u8>> {
        let mut comprimido = Vec::new();
        let mut pos = d.datos;
        loop {
            let n = *self.b.get(pos)? as usize;
            pos += 1;
            if n == 0 {
                break;
            }
            comprimido.extend_from_slice(self.b.get(pos..pos + n)?);
            pos += n;
        }
        self.pos = pos;
        if !(1..=11).contains(&d.minimo) {
            return None;
        }
        let total = d.ancho as usize * d.alto as usize;
        let mut indices = lzw(&comprimido, d.minimo, total);
        // Lo que falte (un GIF cortado) queda como el primer color.
        indices.resize(total, 0);
        if d.entrelazada {
            indices = desentrelazar(&indices, d.ancho as usize, d.alto as usize);
        }
        Some(indices)
    }
}

/// **El LZW del GIF**: codigos de ancho variable, primero el bit menos
/// significativo, con limpieza y fin. Para en `tope` indices.
fn lzw(datos: &[u8], minimo: u8, tope: usize) -> Vec<u8> {
    let limpiar = 1usize << minimo;
    let fin = limpiar + 1;
    let mut prefijo = vec![0u16; 4096];
    let mut sufijo = vec![0u8; 4096];
    let mut largo = vec![0u16; 4096];
    for i in 0..limpiar {
        sufijo[i] = i as u8;
        largo[i] = 1;
    }
    let mut siguiente = limpiar + 2;
    let mut ancho = minimo as usize + 1;
    let mut anterior: Option<usize> = None;
    let mut salida: Vec<u8> = Vec::with_capacity(tope);
    let (mut acum, mut bits, mut pos) = (0u32, 0usize, 0usize);
    let mut pila: Vec<u8> = Vec::with_capacity(4096);
    // El primer caracter de la cadena de `c`.
    let primero = |c: usize, prefijo: &[u16], largo: &[u16]| {
        let mut c = c;
        for _ in 1..largo[c] {
            c = prefijo[c] as usize;
        }
        c
    };
    while salida.len() < tope {
        while bits < ancho {
            let Some(&b) = datos.get(pos) else {
                return salida;
            };
            acum |= (b as u32) << bits;
            bits += 8;
            pos += 1;
        }
        let codigo = (acum & ((1 << ancho) - 1)) as usize;
        acum >>= ancho;
        bits -= ancho;
        if codigo == limpiar {
            siguiente = limpiar + 2;
            ancho = minimo as usize + 1;
            anterior = None;
            continue;
        }
        if codigo == fin {
            break;
        }
        let Some(prev) = anterior else {
            if codigo >= limpiar {
                break;
            }
            salida.push(codigo as u8);
            anterior = Some(codigo);
            continue;
        };
        let (cadena, nuevo_primero) = if codigo < siguiente {
            (codigo, sufijo[primero(codigo, &prefijo, &largo)])
        } else if codigo == siguiente && siguiente < 4096 {
            (prev, sufijo[primero(prev, &prefijo, &largo)])
        } else {
            break;
        };
        // La cadena, al reves desde su final.
        pila.clear();
        let mut c = cadena;
        loop {
            pila.push(sufijo[c]);
            if largo[c] <= 1 {
                break;
            }
            c = prefijo[c] as usize;
        }
        salida.extend(pila.iter().rev());
        if codigo == siguiente {
            salida.push(nuevo_primero);
        }
        if siguiente < 4096 {
            prefijo[siguiente] = prev as u16;
            sufijo[siguiente] = nuevo_primero;
            largo[siguiente] = largo[prev].saturating_add(1);
            siguiente += 1;
            if siguiente == 1 << ancho && ancho < 12 {
                ancho += 1;
            }
        }
        anterior = Some(codigo);
    }
    salida.truncate(tope);
    salida
}

/// Las filas de una imagen entrelazada, en su orden (8, 8+4, 4+2, 2+1).
fn desentrelazar(indices: &[u8], ancho: usize, alto: usize) -> Vec<u8> {
    let mut salida = vec![0u8; indices.len()];
    let mut fila_leida = 0;
    for (inicio, paso) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
        let mut y = inicio;
        while y < alto {
            let de = fila_leida * ancho;
            let a = y * ancho;
            if de + ancho <= indices.len() {
                salida[a..a + ancho].copy_from_slice(&indices[de..de + ancho]);
            }
            fila_leida += 1;
            y += paso;
        }
    }
    salida
}

/// Pone la imagen `d` encima del lienzo (lo transparente deja ver lo de
/// debajo; lo que cae fuera del lienzo, fuera).
fn componer(
    lienzo: &mut [u8],
    ancho_lienzo: u32,
    d: &Descriptor,
    indices: &[u8],
    control: &Control,
    paleta: &[[u8; 3]],
) {
    let alto_lienzo = (lienzo.len() / 4) as u32 / ancho_lienzo.max(1);
    for y in 0..d.alto {
        let ly = d.arriba + y;
        if ly >= alto_lienzo {
            break;
        }
        for x in 0..d.ancho {
            let lx = d.izquierda + x;
            if lx >= ancho_lienzo {
                break;
            }
            let k = indices[(y * d.ancho + x) as usize];
            if control.transparente == Some(k) {
                continue;
            }
            let Some(c) = paleta.get(k as usize) else {
                continue;
            };
            let i = ((ly * ancho_lienzo + lx) * 4) as usize;
            lienzo[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
}

/// El descarte 2: el rectangulo de `d`, transparente.
fn vaciar(lienzo: &mut [u8], ancho: u32, alto: u32, d: &Descriptor) {
    for y in d.arriba..(d.arriba + d.alto).min(alto) {
        for x in d.izquierda..(d.izquierda + d.ancho).min(ancho) {
            let i = ((y * ancho + x) * 4) as usize;
            lienzo[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const PALETA: [[u8; 3]; 4] = [[0, 0, 0], [248, 0, 0], [0, 248, 0], [0, 0, 248]];

    /// Codigos `(valor, bits)` empaquetados como el GIF (bit bajo primero).
    fn empaquetar(codigos: &[(u32, u32)]) -> Vec<u8> {
        let (mut acum, mut bits, mut v) = (0u64, 0u32, Vec::new());
        for &(c, n) in codigos {
            acum |= (c as u64) << bits;
            bits += n;
            while bits >= 8 {
                v.push(acum as u8);
                acum >>= 8;
                bits -= 8;
            }
        }
        if bits > 0 {
            v.push(acum as u8);
        }
        v
    }

    /// Los indices con un LZW de verdad (con su diccionario), minimo 2:
    /// asi se prueban las cadenas largas, el «codigo que aun no existe» y
    /// el ensanche de los codigos.
    fn lzw_de(indices: &[u8]) -> Vec<u8> {
        use std::collections::HashMap;
        let (limpiar, fin) = (4u32, 5u32);
        let mut dic: HashMap<Vec<u8>, u32> = HashMap::new();
        let mut siguiente = 6u32;
        let mut ancho = 3u32;
        let mut codigos = vec![(limpiar, ancho)];
        let mut w: Vec<u8> = Vec::new();
        let codigo_de = |w: &[u8], dic: &HashMap<Vec<u8>, u32>| {
            if w.len() == 1 { w[0] as u32 } else { dic[w] }
        };
        for &k in indices {
            let mut wk = w.clone();
            wk.push(k);
            if wk.len() == 1 || dic.contains_key(&wk) {
                w = wk;
                continue;
            }
            codigos.push((codigo_de(&w, &dic), ancho));
            if siguiente < 4096 {
                dic.insert(wk, siguiente);
                siguiente += 1;
                // El lector ensancha al llegar a 2^ancho con un codigo de
                // retraso respecto a quien escribe.
                if siguiente == (1 << ancho) + 1 && ancho < 12 {
                    ancho += 1;
                }
            }
            w = vec![k];
        }
        if !w.is_empty() {
            codigos.push((codigo_de(&w, &dic), ancho));
        }
        codigos.push((fin, ancho));
        empaquetar(&codigos)
    }

    fn subbloques(g: &mut Vec<u8>, datos: &[u8]) {
        for t in datos.chunks(255) {
            g.push(t.len() as u8);
            g.extend_from_slice(t);
        }
        g.push(0);
    }

    struct Pieza {
        rect: (u16, u16, u16, u16),
        indices: Vec<u8>,
        descarte: u8,
        centesimas: u16,
        transparente: Option<u8>,
        entrelazada: bool,
    }

    /// Un GIF de `w`x`h` con la paleta de cuatro y estas piezas.
    fn gif(w: u16, h: u16, piezas: &[Pieza]) -> Vec<u8> {
        let mut g: Vec<u8> = b"GIF89a".to_vec();
        g.extend_from_slice(&w.to_le_bytes());
        g.extend_from_slice(&h.to_le_bytes());
        g.extend_from_slice(&[0x81, 0, 0]);
        for c in PALETA {
            g.extend_from_slice(&c);
        }
        for p in piezas {
            let banderas = (p.descarte << 2) | u8::from(p.transparente.is_some());
            let [c0, c1] = p.centesimas.to_le_bytes();
            g.extend_from_slice(&[
                0x21,
                0xF9,
                4,
                banderas,
                c0,
                c1,
                p.transparente.unwrap_or(0),
                0,
            ]);
            g.push(0x2C);
            for v in [p.rect.0, p.rect.1, p.rect.2, p.rect.3] {
                g.extend_from_slice(&v.to_le_bytes());
            }
            g.push(if p.entrelazada { 0x40 } else { 0 });
            g.push(2);
            let mut orden = p.indices.clone();
            if p.entrelazada {
                let (ancho, alto) = (p.rect.2 as usize, p.rect.3 as usize);
                orden.clear();
                for (inicio, paso) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
                    for y in (inicio..alto).step_by(paso) {
                        orden.extend_from_slice(&p.indices[y * ancho..(y + 1) * ancho]);
                    }
                }
            }
            subbloques(&mut g, &lzw_de(&orden));
        }
        g.push(0x3B);
        g
    }

    fn rgba(indices: &[u8]) -> Vec<u8> {
        indices
            .iter()
            .flat_map(|&k| {
                let c = PALETA[k as usize];
                [c[0], c[1], c[2], 255]
            })
            .collect()
    }

    fn patron(w: usize, h: usize, s: usize) -> Vec<u8> {
        (0..w * h)
            .map(|i| ((i % w / 3 + i / w / 2 + s) % 4) as u8)
            .collect()
    }

    fn entera(w: u16, h: u16, s: usize) -> Pieza {
        Pieza {
            rect: (0, 0, w, h),
            indices: patron(w as usize, h as usize, s),
            descarte: 1,
            centesimas: 7,
            transparente: None,
            entrelazada: false,
        }
    }

    #[test]
    fn fotogramas_enteros_se_leen_igual() {
        let piezas: Vec<Pieza> = (0..4).map(|s| entera(37, 21, s)).collect();
        let g = gif(37, 21, &piezas);
        assert!(es_animado(&g));
        let a = leer(&g, Topes::default()).unwrap();
        assert_eq!((a.ancho, a.alto), (37, 21));
        assert_eq!(a.fotogramas.len(), 4);
        for (k, (f, p)) in a.fotogramas.iter().zip(&piezas).enumerate() {
            assert_eq!(f.imagen.pixeles, rgba(&p.indices), "fotograma {k}");
            assert_eq!(f.ms, 70);
        }
        assert!(!a.recortada);
        assert_eq!(a.duracion(), 280);
    }

    #[test]
    fn una_imagen_larga_y_repetida_pasa_por_todo_el_diccionario() {
        // 120x90 de un patron que se repite: cadenas largas, el codigo que
        // aun no existe (KwKwK) y codigos de hasta 12 bits.
        let mut p = entera(120, 90, 0);
        p.indices = (0..120 * 90).map(|i| ((i / 7) % 3) as u8).collect();
        let g = gif(120, 90, &[p]);
        let a = leer(&g, Topes::default()).unwrap();
        let esperado: Vec<u8> = (0..120 * 90).map(|i| ((i / 7) % 3) as u8).collect();
        assert_eq!(a.fotogramas[0].imagen.pixeles, rgba(&esperado));
        assert!(!es_animado(&g), "uno solo no se mueve");
    }

    #[test]
    fn una_subimagen_con_transparente_se_compone_encima() {
        let primera = entera(10, 8, 0);
        let mut nueva = vec![3u8; 4 * 3];
        nueva[5] = 1;
        let segunda = Pieza {
            rect: (2, 3, 4, 3),
            indices: nueva.clone(),
            descarte: 1,
            centesimas: 10,
            transparente: Some(3),
            entrelazada: false,
        };
        let a = leer(&gif(10, 8, &[primera, segunda]), Topes::default()).unwrap();
        let mut esperado = patron(10, 8, 0);
        // Solo el pixel no transparente de la subimagen: (2+1, 3+1).
        esperado[4 * 10 + 3] = 1;
        assert_eq!(a.fotogramas[1].imagen.pixeles, rgba(&esperado));
    }

    #[test]
    fn el_entrelazado_vuelve_a_su_orden() {
        let mut p = entera(5, 11, 2);
        p.entrelazada = true;
        let esperado = rgba(&p.indices);
        let a = leer(&gif(5, 11, &[p]), Topes::default()).unwrap();
        assert_eq!(a.fotogramas[0].imagen.pixeles, esperado);
    }

    #[test]
    fn el_descarte_al_fondo_lo_de_antes_y_el_retardo_cero() {
        let mut primera = entera(4, 4, 1);
        primera.descarte = 2;
        primera.centesimas = 0;
        let mut segunda = Pieza {
            rect: (1, 1, 1, 1),
            indices: vec![2],
            descarte: 3,
            centesimas: 5,
            transparente: None,
            entrelazada: false,
        };
        let tercera = Pieza {
            rect: (0, 0, 1, 1),
            indices: vec![1],
            descarte: 1,
            centesimas: 1,
            transparente: None,
            entrelazada: false,
        };
        segunda.descarte = 3;
        let a = leer(&gif(4, 4, &[primera, segunda, tercera]), Topes::default()).unwrap();
        assert_eq!(a.fotogramas.len(), 3);
        assert_eq!(a.fotogramas[0].ms, 100, "0 centesimas cuentan como 10");
        assert_eq!(a.fotogramas[1].ms, 50);
        assert_eq!(a.fotogramas[2].ms, 100, "1 centesima tambien");
        // Tras el descarte al fondo, solo su pixel verde en (1,1).
        let mut v = vec![0u8; 16 * 4];
        v[5 * 4..5 * 4 + 4].copy_from_slice(&[0, 248, 0, 255]);
        assert_eq!(a.fotogramas[1].imagen.pixeles, v);
        // Con «lo de antes», el verde se va: solo el rojo en (0,0).
        let mut v = vec![0u8; 16 * 4];
        v[..4].copy_from_slice(&[248, 0, 0, 255]);
        assert_eq!(a.fotogramas[2].imagen.pixeles, v);
    }

    #[test]
    fn lo_que_no_es_gif_o_no_tiene_fotogramas_es_error() {
        assert!(!es_animado(b"\x89PNG\r\n"));
        assert_eq!(leer(b"no", Topes::default()), Err(ErrorLectura::NoEsGif));
        assert_eq!(
            leer(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;", Topes::default()),
            Err(ErrorLectura::SinFotogramas)
        );
        assert_eq!(
            leer(b"GIF89a\x00\x50\x01\x00\x00\x00\x00;", Topes::default()),
            Err(ErrorLectura::Enorme(20480, 1))
        );
    }

    #[test]
    fn los_topes_recortan_y_reducen() {
        let piezas: Vec<Pieza> = (0..6).map(|s| entera(40, 20, s)).collect();
        let g = gif(40, 20, &piezas);
        let a = leer(
            &g,
            Topes {
                lado: 20,
                fotogramas: 3,
                bytes: usize::MAX,
            },
        )
        .unwrap();
        assert_eq!(a.fotogramas.len(), 3);
        assert!(a.recortada);
        let f = &a.fotogramas[0].imagen;
        assert_eq!((f.ancho, f.alto), (20, 10));
        assert_eq!(f.pixeles.len(), 20 * 10 * 4);
        // Por bytes: cada uno reducido son 800.
        let a = leer(
            &g,
            Topes {
                lado: 20,
                fotogramas: 100,
                bytes: 1_000,
            },
        )
        .unwrap();
        assert_eq!(a.fotogramas.len(), 2);
    }

    #[test]
    fn reducir_hace_la_media_y_lo_transparente_no_tine() {
        let img = ImagenRgba {
            ancho: 2,
            alto: 1,
            pixeles: vec![200, 100, 0, 255, 0, 0, 0, 0],
        };
        let r = reducir(img, 1);
        // El color del opaco, con la mitad de alfa.
        assert_eq!(r.pixeles, vec![200, 100, 0, 128]);
    }

    #[test]
    fn el_fotograma_que_toca_va_por_el_reloj_y_da_la_vuelta() {
        let f = |ms| Fotograma {
            imagen: ImagenRgba {
                ancho: 1,
                alto: 1,
                pixeles: vec![0; 4],
            },
            ms,
        };
        let a = Animacion {
            ancho: 1,
            alto: 1,
            fotogramas: vec![f(100), f(50), f(200)],
            recortada: false,
        };
        assert_eq!(a.indice_en(0), 0);
        assert_eq!(a.indice_en(99), 0);
        assert_eq!(a.indice_en(100), 1);
        assert_eq!(a.indice_en(149), 1);
        assert_eq!(a.indice_en(150), 2);
        assert_eq!(a.indice_en(350), 0, "da la vuelta");
        assert_eq!(a.ms_hasta_el_siguiente(0), Some(100));
        assert_eq!(a.ms_hasta_el_siguiente(120), Some(30));
        // Caso negativo: uno solo no se mueve.
        let quieto = Animacion {
            fotogramas: vec![f(100)],
            ..a
        };
        assert_eq!(quieto.ms_hasta_el_siguiente(10), None);
        assert_eq!(quieto.indice_en(1000), 0);
    }

    #[test]
    fn un_gif_cortado_da_lo_que_se_pudo_leer() {
        let piezas: Vec<Pieza> = (0..3).map(|s| entera(16, 16, s)).collect();
        let g = gif(16, 16, &piezas);
        let a = leer(&g[..g.len() * 3 / 4], Topes::default()).unwrap();
        assert!(!a.fotogramas.is_empty());
        assert_eq!(a.fotogramas[0].imagen.pixeles, rgba(&piezas[0].indices));
    }
}
