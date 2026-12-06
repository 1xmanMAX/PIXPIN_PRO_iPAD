//! **Las herramientas del taller de las figuras propias** (Android
//! `RecortesDeImagen.kt`, 4 y 5-dic-2026). El usuario: «añadir mis propias
//! figuras: un recorte de alguna imagen, un sticker con recorte de Android, o
//! a una imagen quitarle el fondo, o de un texto escrito a mano sacar solo
//! las lineas, en formato PNG».
//!
//! Todo es cuenta sobre pixeles ARGB **sin premultiplicar** (`0xAARRGGBB`,
//! como el `Int` de Android), sin Windows y sin aprendizaje automatico: se
//! prueba sin escritorio y corre en un hilo aparte. Las imagenes llegan ya
//! reducidas ([`medida_reducida`]), asi que cada pasada es lineal en unos
//! cientos de miles de pixeles: milisegundos.
//!
//! - [`recortar`]: el rectangulo elegido.
//! - [`quitar_fondo`]: **relleno desde los bordes por parecido de color**.
//!   Cada pixel del borde siembra su propio color de referencia y el relleno
//!   avanza mientras lo de al lado se le parezca dentro de la tolerancia. Se
//!   compara con la semilla y no con el vecino: comparando con el vecino, un
//!   degradado suave dejaria pasar el relleno hasta el sujeto. El canto queda
//!   suavizado.
//! - [`solo_lineas`]: **umbral adaptativo** para lo escrito a mano: cada
//!   pixel se compara con la media de su alrededor (imagen integral).
//! - [`mascara_de_lazo`]: «Rodear con el raton», el lazo a mano alzada con el
//!   canto suavizado; lo de fuera del lazo siembra fondo.
//! - [`pintar_trazo`] y [`aplicar_retoque`]: el pincel de borrar y devolver.
//! - [`procesar`]: todo junto, combinable, como lo pide el taller.

/// Una imagen en memoria: `px` de `ancho` x `alto`, fila a fila, ARGB sin
/// premultiplicar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapa {
    pub ancho: usize,
    pub alto: usize,
    pub px: Vec<u32>,
}

impl Mapa {
    /// `None` si las medidas no cuadran con los pixeles.
    pub fn nuevo(ancho: usize, alto: usize, px: Vec<u32>) -> Option<Mapa> {
        (ancho > 0 && alto > 0 && px.len() == ancho * alto).then_some(Mapa { ancho, alto, px })
    }

    /// Una imagen pintada pixel a pixel (las pruebas).
    pub fn de(ancho: usize, alto: usize, color: impl Fn(usize, usize) -> u32) -> Mapa {
        let px = (0..ancho * alto)
            .map(|i| color(i % ancho, i / ancho))
            .collect();
        Mapa { ancho, alto, px }
    }

    /// Desde RGBA en bytes (sin premultiplicar), como los da el decodificador.
    pub fn de_rgba(ancho: usize, alto: usize, rgba: &[u8]) -> Option<Mapa> {
        if rgba.len() != ancho * alto * 4 {
            return None;
        }
        let px = rgba
            .chunks_exact(4)
            .map(|c| (c[3] as u32) << 24 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
            .collect();
        Mapa::nuevo(ancho, alto, px)
    }

    /// A RGBA en bytes, sin premultiplicar.
    pub fn a_rgba(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.px.len() * 4);
        for &p in &self.px {
            v.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
        v
    }

    pub fn en(&self, x: usize, y: usize) -> u32 {
        self.px[y * self.ancho + x]
    }

    /// Si algun pixel no es opaco (un PNG ya recortado, como el sticker).
    pub fn con_transparencia(&self) -> bool {
        self.px.iter().any(|p| (p >> 24) < 255)
    }
}

/// El lado mas largo que se guarda: de sobra para una pegatina y rapido.
pub const LADO_MAXIMO: usize = 1024;

/// `Math.round` de Kotlin: la mitad, hacia arriba.
fn redondear(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

fn acotar<T: PartialOrd>(v: T, min: T, max: T) -> T {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// **La medida reducida**: el lado mayor a `lado` como mucho, en
/// proporcion. Nunca agranda.
pub fn medida_reducida(ancho: usize, alto: usize, lado: usize) -> (usize, usize) {
    if ancho == 0 || alto == 0 {
        return (1, 1);
    }
    let mayor = ancho.max(alto);
    if mayor <= lado {
        return (ancho, alto);
    }
    let k = lado as f64 / mayor as f64;
    (
        (redondear(ancho as f64 * k) as usize).max(1),
        (redondear(alto as f64 * k) as usize).max(1),
    )
}

/// **El submuestreo** (potencia de dos) para leer una imagen sin pasarse de
/// 2 x `lado`.
pub fn submuestreo(ancho: usize, alto: usize, lado: usize) -> usize {
    let mut n = 1;
    while ancho.max(alto) / (n * 2) >= lado {
        n *= 2;
    }
    n
}

/// **Reduce** `m` a `ancho` x `alto` (mas pequeno) con la media de cada caja
/// de pixeles, pesando el color por su alfa para que el canto de un sticker
/// no se oscurezca.
pub fn reducir(m: &Mapa, ancho: usize, alto: usize) -> Mapa {
    if ancho >= m.ancho && alto >= m.alto {
        return m.clone();
    }
    let (ancho, alto) = (ancho.max(1), alto.max(1));
    let mut px = vec![0u32; ancho * alto];
    for y in 0..alto {
        let y1 = y * m.alto / alto;
        let y2 = ((y + 1) * m.alto / alto).max(y1 + 1);
        for x in 0..ancho {
            let x1 = x * m.ancho / ancho;
            let x2 = ((x + 1) * m.ancho / ancho).max(x1 + 1);
            let (mut a, mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for yy in y1..y2 {
                for xx in x1..x2 {
                    let p = m.px[yy * m.ancho + xx];
                    let pa = (p >> 24) as u64;
                    a += pa;
                    r += ((p >> 16) & 0xFF) as u64 * pa;
                    g += ((p >> 8) & 0xFF) as u64 * pa;
                    b += (p & 0xFF) as u64 * pa;
                    n += 1;
                }
            }
            px[y * ancho + x] = if a == 0 {
                0
            } else {
                let aa = ((a + n / 2) / n) as u32;
                let c = |s: u64| ((s + a / 2) / a) as u32;
                aa << 24 | c(r) << 16 | c(g) << 8 | c(b)
            };
        }
    }
    Mapa { ancho, alto, px }
}

/// **El rectangulo** de (`x1`, `y1`) a (`x2`, `y2`) en pixeles, dentro de la
/// imagen y con un pixel como minimo.
pub fn recortar(m: &Mapa, x1: i64, y1: i64, x2: i64, y2: i64) -> Mapa {
    let [a, b, c, d] = rectangulo_acotado(m, x1, y1, x2, y2);
    let w = c - a;
    let h = d - b;
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let i = (b + y) * m.ancho + a;
        px.extend_from_slice(&m.px[i..i + w]);
    }
    Mapa {
        ancho: w,
        alto: h,
        px,
    }
}

fn rectangulo_acotado(m: &Mapa, x1: i64, y1: i64, x2: i64, y2: i64) -> [usize; 4] {
    let a = acotar(x1.min(x2), 0, m.ancho as i64 - 1);
    let b = acotar(y1.min(y2), 0, m.alto as i64 - 1);
    let c = acotar(x1.max(x2), a + 1, m.ancho as i64);
    let d = acotar(y1.max(y2), b + 1, m.alto as i64);
    [a as usize, b as usize, c as usize, d as usize]
}

/// **El recorte en fracciones** (0..1) de la imagen, como lo marca el raton.
pub fn recortar_en_fracciones(m: &Mapa, fx1: f64, fy1: f64, fx2: f64, fy2: f64) -> Mapa {
    let (w, h) = (m.ancho as f64, m.alto as f64);
    recortar(
        m,
        redondear(fx1 * w),
        redondear(fy1 * h),
        redondear(fx2 * w),
        redondear(fy2 * h),
    )
}

/// Quita el margen transparente (alfa <= `umbral`). Sin nada que se vea,
/// devuelve la imagen tal cual.
pub fn recortar_al_contenido(m: &Mapa, umbral: u32) -> Mapa {
    match limites_del_contenido(m, umbral) {
        Some([0, 0, c, d]) if c == m.ancho && d == m.alto => m.clone(),
        Some([a, b, c, d]) => recortar(m, a as i64, b as i64, c as i64, d as i64),
        None => m.clone(),
    }
}

/// El rectangulo `[x1, y1, x2, y2)` de lo que se ve (alfa > `umbral`);
/// `None` si no se ve nada.
pub fn limites_del_contenido(m: &Mapa, umbral: u32) -> Option<[usize; 4]> {
    let (mut x1, mut y1, mut x2, mut y2) = (m.ancho, m.alto, 0usize, 0usize);
    let mut alguno = false;
    for y in 0..m.alto {
        for x in 0..m.ancho {
            if (m.px[y * m.ancho + x] >> 24) > umbral {
                alguno = true;
                x1 = x1.min(x);
                x2 = x2.max(x);
                y1 = y1.min(y);
                y2 = y2.max(y);
            }
        }
    }
    alguno.then_some([x1, y1, x2 + 1, y2 + 1])
}

// ------------------------------------------------- rodear y retocar

/// **La mascara de un lazo a mano alzada**: el poligono de `puntos` (x, y en
/// pixeles de la imagen, se cierra solo) relleno por la regla par-impar en el
/// centro de cada pixel, con el canto suavizado `suave` pixeles (desenfoque
/// de caja en las dos direcciones). Devuelve el alfa de cada pixel (0..255);
/// `None` si el lazo no encierra nada.
pub fn mascara_de_lazo(
    ancho: usize,
    alto: usize,
    puntos: &[(f64, f64)],
    suave: usize,
) -> Option<Vec<u8>> {
    if ancho == 0 || alto == 0 || puntos.len() < 3 {
        return None;
    }
    let n = puntos.len();
    let mut dentro = vec![0u8; ancho * alto];
    let mut cortes: Vec<f64> = Vec::with_capacity(n);
    let mut alguno = false;
    for y in 0..alto {
        let yc = y as f64 + 0.5;
        cortes.clear();
        for i in 0..n {
            let (xa, ya) = puntos[i];
            let (xb, yb) = puntos[(i + 1) % n];
            if (ya <= yc && yc < yb) || (yb <= yc && yc < ya) {
                cortes.push(xa + (yc - ya) / (yb - ya) * (xb - xa));
            }
        }
        if cortes.len() < 2 {
            continue;
        }
        cortes.sort_by(|a, b| a.total_cmp(b));
        let mut j = 0;
        while j + 1 < cortes.len() {
            // Los pixeles cuyo centro cae entre los dos cortes.
            let desde = ((cortes[j] - 0.5).ceil() as i64).max(0);
            let hasta = ((cortes[j + 1] - 0.5).ceil() as i64 - 1).min(ancho as i64 - 1);
            for x in desde..=hasta {
                dentro[y * ancho + x as usize] = 255;
                alguno = true;
            }
            j += 2;
        }
    }
    if !alguno {
        return None;
    }
    if suave == 0 {
        return Some(dentro);
    }
    let h = desenfocar(&dentro, ancho, alto, suave, true);
    Some(desenfocar(&h, ancho, alto, suave, false))
}

/// Lo que se suaviza el canto del lazo: unos 2 px en una imagen de 1024.
pub fn suavizado_del_lazo(ancho: usize, alto: usize) -> usize {
    acotar(ancho.max(alto) / 400, 1, 4)
}

/// El desenfoque de caja de radio `r` en una direccion (media movil).
fn desenfocar(v: &[u8], w: usize, h: usize, r: usize, horizontal: bool) -> Vec<u8> {
    let mut salida = vec![0u8; v.len()];
    let (largo, lineas) = if horizontal { (w, h) } else { (h, w) };
    let ventana = (2 * r + 1) as u32;
    let r = r as i64;
    for l in 0..lineas {
        let en = |i: i64| -> u32 {
            let c = acotar(i, 0, largo as i64 - 1) as usize;
            (if horizontal {
                v[l * w + c]
            } else {
                v[c * w + l]
            }) as u32
        };
        let mut suma: u32 = (-r..=r).map(en).sum();
        for i in 0..largo {
            let k = if horizontal { l * w + i } else { i * w + l };
            salida[k] = ((suma + ventana / 2) / ventana) as u8;
            suma = suma + en(i as i64 + r + 1) - en(i as i64 - r);
        }
    }
    salida
}

/// El alfa de `m` multiplicado por `mascara` (0..255 por pixel).
pub fn aplicar_mascara(m: &Mapa, mascara: &[u8]) -> Mapa {
    assert_eq!(mascara.len(), m.px.len(), "mascara de otra medida");
    let px =
        m.px.iter()
            .zip(mascara)
            .map(|(&p, &k)| {
                let a = ((p >> 24) * k as u32 + 127) / 255;
                a << 24 | (p & 0xFF_FFFF)
            })
            .collect();
    Mapa {
        ancho: m.ancho,
        alto: m.alto,
        px,
    }
}

/// Lo que deja el pincel de retoque en cada pixel.
pub const SIN_RETOQUE: u8 = 0;
pub const BORRADO: u8 = 1;
pub const RESTAURADO: u8 = 2;

/// **Un trazo del pincel de retoque** sobre `estado`: circulos de `radio` px
/// a lo largo de `puntos` (en pixeles de la imagen), muy juntos para que no
/// queden huecos; cada pixel tocado queda con `valor`. El ultimo trazo manda.
pub fn pintar_trazo(
    estado: &mut [u8],
    ancho: usize,
    alto: usize,
    puntos: &[(f64, f64)],
    radio: f64,
    valor: u8,
) {
    if puntos.is_empty() || radio.is_nan() || radio <= 0.0 {
        return;
    }
    let r2 = radio * radio;
    let mut sello = |cx: f64, cy: f64| {
        let x1 = ((cx - radio).floor() as i64).max(0);
        let x2 = ((cx + radio).ceil() as i64).min(ancho as i64 - 1);
        let y1 = ((cy - radio).floor() as i64).max(0);
        let y2 = ((cy + radio).ceil() as i64).min(alto as i64 - 1);
        for y in y1..=y2 {
            for x in x1..=x2 {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                if dx * dx + dy * dy <= r2 {
                    estado[y as usize * ancho + x as usize] = valor;
                }
            }
        }
    };
    let paso = (radio / 3.0).max(0.5);
    let (mut px, mut py) = puntos[0];
    sello(px, py);
    for &(qx, qy) in &puntos[1..] {
        let pasos = ((qx - px).hypot(qy - py) / paso).ceil() as i64;
        for s in 1..=pasos {
            let t = s as f64 / pasos as f64;
            sello(px + (qx - px) * t, py + (qy - py) * t);
        }
        px = qx;
        py = qy;
    }
}

/// Lo retocado: lo borrado, transparente; lo restaurado, como en `original`
/// (lo de antes del lazo y del fondo).
pub fn aplicar_retoque(hecha: &Mapa, original: &Mapa, estado: &[u8]) -> Mapa {
    let px = (0..hecha.px.len())
        .map(|i| match estado[i] {
            BORRADO => 0,
            RESTAURADO => original.px[i],
            _ => hecha.px[i],
        })
        .collect();
    Mapa {
        ancho: hecha.ancho,
        alto: hecha.alto,
        px,
    }
}

fn trozo<T: Copy>(v: &[T], ancho: usize, r: [usize; 4]) -> Vec<T> {
    let w = r[2] - r[0];
    let mut salida = Vec::with_capacity(w * (r[3] - r[1]));
    for y in r[1]..r[3] {
        salida.extend_from_slice(&v[y * ancho + r[0]..y * ancho + r[0] + w]);
    }
    salida
}

/// El rectangulo en pixeles `[x1, y1, x2, y2)` de un recorte en fracciones.
pub fn rectangulo_de(m: &Mapa, r: RecorteEnFracciones) -> [usize; 4] {
    let (w, h) = (m.ancho as f64, m.alto as f64);
    rectangulo_acotado(
        m,
        redondear(r.x1 * w),
        redondear(r.y1 * h),
        redondear(r.x2 * w),
        redondear(r.y2 * h),
    )
}

/// Lo que sale de la figura y donde cae su esquina en la imagen de partida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resultado {
    pub mapa: Mapa,
    pub x: usize,
    pub y: usize,
}

/// **Lo que sale de `original` con `a`**, todo combinable: el recuadro, el
/// lazo, quitar el fondo (lo de fuera del lazo tambien siembra fondo) o solo
/// las lineas, y el pincel; al final, sin el margen transparente.
pub fn procesar(original: &Mapa, a: &AjustesDeFigura) -> Resultado {
    let (w, h) = (original.ancho, original.alto);
    let lazo = a.lazo.as_ref().and_then(|l| {
        let puntos: Vec<(f64, f64)> = l
            .iter()
            .map(|&(fx, fy)| (fx * w as f64, fy * h as f64))
            .collect();
        mascara_de_lazo(w, h, &puntos, suavizado_del_lazo(w, h))
    });
    let retoque = (!a.trazos.is_empty()).then(|| {
        let mut e = vec![SIN_RETOQUE; w * h];
        let lado = w.max(h) as f64;
        for t in &a.trazos {
            let puntos: Vec<(f64, f64)> = t
                .puntos
                .iter()
                .map(|&(fx, fy)| (fx * w as f64, fy * h as f64))
                .collect();
            let valor = if t.restaurar { RESTAURADO } else { BORRADO };
            pintar_trazo(&mut e, w, h, &puntos, t.radio * lado, valor);
        }
        e
    });
    let r = if a.recorte.entero() {
        [0, 0, w, h]
    } else {
        rectangulo_de(original, a.recorte)
    };
    let entera = r == [0, 0, w, h];
    let base = if entera {
        original.clone()
    } else {
        recortar(original, r[0] as i64, r[1] as i64, r[2] as i64, r[3] as i64)
    };
    let lazo_aqui = lazo.map(|m| if entera { m } else { trozo(&m, w, r) });
    let retoque_aqui = retoque.map(|m| if entera { m } else { trozo(&m, w, r) });
    let mut hecha = match a.efecto {
        EfectoDeFigura::QuitarFondo => {
            let semillas: Option<Vec<bool>> = lazo_aqui
                .as_ref()
                .map(|m| m.iter().map(|&k| k < 128).collect());
            quitar_fondo(&base, a.tolerancia, semillas.as_deref())
        }
        EfectoDeFigura::SoloLineas => solo_lineas(&base, a.fuerza, a.color_de_linea),
        EfectoDeFigura::Ninguno => base.clone(),
    };
    if let Some(m) = &lazo_aqui {
        hecha = aplicar_mascara(&hecha, m);
    }
    if let Some(e) = &retoque_aqui {
        hecha = aplicar_retoque(&hecha, &base, e);
    }
    let recortable = a.efecto != EfectoDeFigura::Ninguno
        || lazo_aqui.is_some()
        || retoque_aqui.is_some()
        || hecha.con_transparencia();
    let l = if recortable {
        limites_del_contenido(&hecha, 8)
    } else {
        None
    };
    match l {
        Some(l) if l != [0, 0, hecha.ancho, hecha.alto] => Resultado {
            mapa: recortar(&hecha, l[0] as i64, l[1] as i64, l[2] as i64, l[3] as i64),
            x: r[0] + l[0],
            y: r[1] + l[1],
        },
        _ => Resultado {
            mapa: hecha,
            x: r[0],
            y: r[1],
        },
    }
}

/// Distancia de color entre dos pixeles (RGB, 0..441).
pub fn distancia(a: u32, b: u32) -> f64 {
    let c = |p: u32, s: u32| ((p >> s) & 0xFF) as i32;
    let dr = c(a, 16) - c(b, 16);
    let dg = c(a, 8) - c(b, 8);
    let db = c(a, 0) - c(b, 0);
    ((dr * dr + dg * dg + db * db) as f64).sqrt()
}

/// La distancia de color que acepta una tolerancia de 0 a 100.
pub fn umbral_de_tolerancia(tolerancia: u32) -> f64 {
    6.0 + tolerancia.min(100) as f64 * 1.9
}

/// **Quita el fondo**: lo que se parece (dentro de `tolerancia`, 0..100) a
/// lo que hay en los bordes y esta unido a ellos queda transparente. Lo que
/// ya era transparente tambien propaga el relleno. El sujeto, aunque tenga
/// el color del fondo por dentro, se queda si no toca el borde.
///
/// `semillas`: **mas fondo seguro**, lo que quedo fuera del lazo. Cada una
/// siembra su propio color, como los bordes.
pub fn quitar_fondo(m: &Mapa, tolerancia: u32, semillas: Option<&[bool]>) -> Mapa {
    let (w, h) = (m.ancho, m.alto);
    let n = w * h;
    let t = umbral_de_tolerancia(tolerancia);
    let mut fuera = vec![false; n];
    let mut referencia = vec![0u32; n];
    let mut cola: Vec<usize> = Vec::with_capacity(n);
    let mut sembrar = |i: usize, fuera: &mut Vec<bool>, cola: &mut Vec<usize>| {
        if !fuera[i] {
            fuera[i] = true;
            referencia[i] = m.px[i];
            cola.push(i);
        }
    };
    for x in 0..w {
        sembrar(x, &mut fuera, &mut cola);
        sembrar((h - 1) * w + x, &mut fuera, &mut cola);
    }
    for y in 0..h {
        sembrar(y * w, &mut fuera, &mut cola);
        sembrar(y * w + w - 1, &mut fuera, &mut cola);
    }
    if let Some(s) = semillas.filter(|s| s.len() == n) {
        for (i, &si) in s.iter().enumerate() {
            if si {
                sembrar(i, &mut fuera, &mut cola);
            }
        }
    }
    let mut cabeza = 0;
    while cabeza < cola.len() {
        let i = cola[cabeza];
        cabeza += 1;
        let r = referencia[i];
        let (x, y) = (i % w, i / w);
        let vecinos = [
            (x > 0).then(|| i - 1),
            (x < w - 1).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y < h - 1).then(|| i + w),
        ];
        for j in vecinos.into_iter().flatten() {
            if fuera[j] {
                continue;
            }
            let p = m.px[j];
            if (p >> 24) < 16 || distancia(p, r) <= t {
                fuera[j] = true;
                referencia[j] = r;
                cola.push(j);
            }
        }
    }
    // El canto: lo que queda junto al fondo quitado y aun se le parece algo,
    // medio transparente.
    let mut salida = vec![0u32; n];
    let suave = t * 0.6 + 1.0;
    for i in 0..n {
        if fuera[i] {
            continue;
        }
        let p = m.px[i];
        let (x, y) = (i % w, i / w);
        let junto = if x > 0 && fuera[i - 1] {
            Some(referencia[i - 1])
        } else if x < w - 1 && fuera[i + 1] {
            Some(referencia[i + 1])
        } else if y > 0 && fuera[i - w] {
            Some(referencia[i - w])
        } else if y < h - 1 && fuera[i + w] {
            Some(referencia[i + w])
        } else {
            None
        };
        salida[i] = match junto {
            None => p,
            Some(r) => {
                let f = acotar((distancia(p, r) - t) / suave, 0.35, 1.0);
                let a = acotar(redondear((p >> 24) as f64 * f), 0, 255) as u32;
                a << 24 | (p & 0xFF_FFFF)
            }
        };
    }
    Mapa {
        ancho: w,
        alto: h,
        px: salida,
    }
}

/// La luz de un pixel (0..255), sobre blanco si es transparente.
pub fn luz(p: u32) -> u32 {
    let a = (p >> 24) as f64 / 255.0;
    let c = |s: u32| ((p >> s) & 0xFF) as f64 * a + 255.0 * (1.0 - a);
    acotar(
        redondear(0.299 * c(16) + 0.587 * c(8) + 0.114 * c(0)),
        0,
        255,
    ) as u32
}

/// El radio de la media de alrededor para una imagen de `ancho` x `alto`.
pub fn radio_de_la_media(ancho: usize, alto: usize) -> usize {
    acotar(ancho.min(alto) / 16, 6, 48)
}

/// **Solo las lineas** de algo escrito o dibujado a mano: lo que es mas
/// oscuro que su alrededor por encima del umbral (que baja con `fuerza`,
/// 0..100) queda opaco, y el papel transparente. La tinta conserva su color
/// (despegado del papel en los cantos) o, con `color_fijo` (`0xRRGGBB`),
/// toda de ese color.
pub fn solo_lineas(m: &Mapa, fuerza: u32, color_fijo: Option<u32>) -> Mapa {
    let (w, h) = (m.ancho, m.alto);
    let luces: Vec<u32> = m.px.iter().map(|&p| luz(p)).collect();
    // La imagen integral: la suma de luces del rectangulo de (0,0) a (x,y)
    // excluidos.
    let mut integral = vec![0i64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut fila = 0i64;
        for x in 0..w {
            fila += luces[y * w + x] as i64;
            integral[(y + 1) * (w + 1) + x + 1] = integral[y * (w + 1) + x + 1] + fila;
        }
    }
    let r = radio_de_la_media(w, h);
    let umbral = 0.03 + (1.0 - fuerza.min(100) as f64 / 100.0) * 0.22;
    let rampa = 0.10;
    let mut salida = vec![0u32; w * h];
    for y in 0..h {
        let y1 = y.saturating_sub(r);
        let y2 = h.min(y + r + 1);
        for x in 0..w {
            let x1 = x.saturating_sub(r);
            let x2 = w.min(x + r + 1);
            let suma = integral[y2 * (w + 1) + x2]
                - integral[y1 * (w + 1) + x2]
                - integral[y2 * (w + 1) + x1]
                + integral[y1 * (w + 1) + x1];
            let media = suma as f64 / ((x2 - x1) * (y2 - y1)) as f64;
            let l = luces[y * w + x] as f64;
            let oscuro = (media - l) / media.max(1.0);
            // Lo muy oscuro es tinta aunque su alrededor tambien lo sea.
            let por_absoluto = acotar((70.0 - l) / 40.0, 0.0, 1.0);
            let f = acotar((oscuro - umbral) / rampa, 0.0, 1.0).max(por_absoluto);
            if f <= 0.0 {
                continue;
            }
            let alfa = acotar(redondear(255.0 * f * f * (3.0 - 2.0 * f)), 0, 255) as u32;
            if alfa == 0 {
                continue;
            }
            let p = m.px[y * w + x];
            let rgb = match color_fijo {
                Some(c) => c & 0xFF_FFFF,
                None => despegar(p, media, alfa as f64 / 255.0),
            };
            salida[y * w + x] = alfa << 24 | rgb;
        }
    }
    Mapa {
        ancho: w,
        alto: h,
        px: salida,
    }
}

/// El color de la tinta de `p` sin el papel (de luz `papel`) que se mezcla
/// en los cantos.
fn despegar(p: u32, papel: f64, alfa: f64) -> u32 {
    let a = alfa.max(0.3);
    let canal = |c: u32| acotar(redondear((c as f64 - (1.0 - a) * papel) / a), 0, 255) as u32;
    canal((p >> 16) & 0xFF) << 16 | canal((p >> 8) & 0xFF) << 8 | canal(p & 0xFF)
}

/// Lo que se le hace a toda la imagen (ademas del lazo, el recuadro y el
/// pincel, que se combinan con esto).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EfectoDeFigura {
    #[default]
    Ninguno,
    QuitarFondo,
    SoloLineas,
}

/// El recorte elegido, en fracciones de la imagen (0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecorteEnFracciones {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Default for RecorteEnFracciones {
    fn default() -> Self {
        RecorteEnFracciones {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        }
    }
}

impl RecorteEnFracciones {
    pub fn entero(&self) -> bool {
        self.x1 <= 1e-4 && self.y1 <= 1e-4 && self.x2 >= 1.0 - 1e-4 && self.y2 >= 1.0 - 1e-4
    }

    /// Movido o estirado: dentro de la imagen y con un lado minimo.
    pub fn con(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> RecorteEnFracciones {
        let m = 0.04;
        let a = acotar(x1, 0.0, 1.0 - m);
        let b = acotar(y1, 0.0, 1.0 - m);
        RecorteEnFracciones {
            x1: a,
            y1: b,
            x2: acotar(x2, a + m, 1.0),
            y2: acotar(y2, b + m, 1.0),
        }
    }
}

/// Un trazo del pincel de retoque: `puntos` en fracciones de la imagen,
/// `radio` en fraccion de su lado mayor, y si devuelve lo que habia.
#[derive(Debug, Clone, PartialEq)]
pub struct TrazoDeRetoque {
    pub puntos: Vec<(f64, f64)>,
    pub radio: f64,
    pub restaurar: bool,
}

/// **Todo lo elegido en el taller de la figura**, combinable.
#[derive(Debug, Clone, PartialEq)]
pub struct AjustesDeFigura {
    /// El lazo a mano alzada, en fracciones de la imagen; `None` sin lazo.
    pub lazo: Option<Vec<(f64, f64)>>,
    pub recorte: RecorteEnFracciones,
    pub efecto: EfectoDeFigura,
    pub tolerancia: u32,
    pub fuerza: u32,
    pub color_de_linea: Option<u32>,
    pub trazos: Vec<TrazoDeRetoque>,
}

impl Default for AjustesDeFigura {
    fn default() -> Self {
        AjustesDeFigura {
            lazo: None,
            recorte: RecorteEnFracciones::default(),
            efecto: EfectoDeFigura::Ninguno,
            tolerancia: 30,
            fuerza: 50,
            color_de_linea: None,
            trazos: Vec::new(),
        }
    }
}

impl AjustesDeFigura {
    /// Nada tocado: se guarda lo que llego tal cual.
    pub fn sin_cambios(&self) -> bool {
        self.lazo.is_none()
            && self.recorte.entero()
            && self.efecto == EfectoDeFigura::Ninguno
            && self.trazos.is_empty()
    }
}
