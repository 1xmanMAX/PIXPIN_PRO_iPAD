//! **Geometria lista para pintar**: el plano pasado a polilineas (y
//! poligonos de relleno) en coordenadas del mundo, con los bloques
//! desplegados, los colores y capas resueltos, y las curvas troceadas con
//! una tolerancia (lo que se aparta la cuerda del arco, en unidades del
//! plano).
//!
//! Para que se mueva fluido aunque el plano sea enorme hay **niveles de
//! detalle**: [`Niveles`] guarda el teselado fino y versiones mas gruesas
//! (curvas con menos tramos, polilineas simplificadas, lo diminuto quitado),
//! y [`Detalle`] dice que se pinta segun el tamano en pixeles de cada cosa,
//! con un juego para cuando el plano esta quieto y otros para mientras se
//! arrastra, como la «calidad adaptativa mientras se mueve» de PinDesk
//! Android v0.186.

use crate::color::Color;
use crate::geom::{ocs, tramos_arco, Caja, Matriz};
use crate::modelo::*;

#[cfg(feature = "serde")]
use serde::Serialize;

/// El color 7 (blanco sobre fondo oscuro, negro sobre claro) se marca con
/// este bit en [`Trazo::color`].
pub const COLOR_7: u32 = 0x0100_0000;

/// Que clase de cosa es un trazo (para el nivel de detalle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Clase {
    /// Rectas y polilineas.
    Linea,
    /// Curvas troceadas (arcos, circulos, elipses, splines).
    Arco,
    /// Rellenos (sombreado solido, SOLID, polilinea ancha).
    Relleno,
    /// Las rayas del patron de un sombreado (o su contorno si no se raya).
    Trama,
    /// Un punto.
    Punto,
}

/// Como se pinta un trazo: lo comparten todos los de una misma capa, color
/// y grosor (ver [`Teselado::estilos`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Estilo {
    /// Indice en `Dibujo::capas` (la capa efectiva, ya heredada del INSERT).
    pub capa: u32,
    /// `0xRRGGBB`, o [`COLOR_7`] para el color que cambia con el fondo.
    pub color: u32,
    /// Grosor en centesimas de mm ([`GROSOR_NORMAL`] = el de por defecto).
    pub grosor: Grosor,
    /// Poligono a rellenar (regla par-impar entre los de un mismo grupo).
    pub relleno: bool,
}

/// Una polilinea (o poligono relleno) lista para pintar: sus puntos son
/// `Teselado::puntos[desde..desde + cuantos]` ([`Teselado::puntos_de`]) y
/// su capa, color y grosor, `Teselado::estilos[estilo]`
/// ([`Teselado::estilo_de`]). Sin un vector por trazo: un plano de un
/// millon de trazos son dos vectores.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trazo {
    pub caja: Caja,
    pub desde: u32,
    pub cuantos: u32,
    /// Indice en [`Teselado::estilos`].
    pub estilo: u32,
    /// Los rellenos con huecos (varios contornos de un HATCH) comparten grupo.
    pub grupo: u32,
    pub clase: Clase,
    pub cerrado: bool,
}

/// Un texto colocado (la libreria no dibuja letras: dice donde van).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct TextoColocado {
    pub capa: u32,
    pub color: u32,
    /// El texto sin codigos de formato (los `\P` del MTEXT son saltos).
    pub texto: String,
    /// Punto de insercion (esquina inferior izquierda de la primera linea).
    pub pos: P2,
    pub alto: f64,
    pub giro: f64,
    pub factor_ancho: f64,
    pub estilo: String,
    /// Caja aproximada (con un ancho medio de letra de 0,6 alto).
    pub caja: Caja,
}

/// El plano troceado.
#[derive(Debug, Clone, Default)]
pub struct Teselado {
    pub trazos: Vec<Trazo>,
    /// Los puntos de todos los trazos (y, en los [`Niveles`], los de todos
    /// los niveles: lo que no cambia de uno a otro no se copia).
    pub puntos: std::sync::Arc<Vec<P2>>,
    /// Los estilos de los trazos (compartidos por los niveles).
    pub estilos: std::sync::Arc<Vec<Estilo>>,
    pub textos: Vec<TextoColocado>,
    pub caja: Option<Caja>,
    pub tolerancia: f64,
    /// Lo que no se pudo dibujar (bloques que faltan, tipos desconocidos...).
    pub sin_dibujar: Vec<String>,
}

static ESTILO_VACIO: Estilo = Estilo {
    capa: 0,
    color: COLOR_7,
    grosor: GROSOR_NORMAL,
    relleno: false,
};

impl Teselado {
    /// Los puntos de un trazo.
    pub fn puntos_de(&self, t: &Trazo) -> &[P2] {
        let i = t.desde as usize;
        self.puntos.get(i..i + t.cuantos as usize).unwrap_or(&[])
    }

    /// La capa, el color, el grosor y si se rellena un trazo.
    pub fn estilo_de(&self, t: &Trazo) -> &Estilo {
        self.estilos.get(t.estilo as usize).unwrap_or(&ESTILO_VACIO)
    }

    /// Los trazos con su estilo y sus puntos.
    pub fn recorrer(&self) -> impl Iterator<Item = (&Trazo, &Estilo, &[P2])> + '_ {
        self.trazos
            .iter()
            .map(move |t| (t, self.estilo_de(t), self.puntos_de(t)))
    }
}

/// Dos teselados son iguales si pintan lo mismo (aunque sus puntos esten
/// en vectores distintos, como los de los [`Niveles`]).
impl PartialEq for Teselado {
    fn eq(&self, o: &Teselado) -> bool {
        self.trazos.len() == o.trazos.len()
            && self.trazos.iter().zip(&o.trazos).all(|(a, b)| {
                a.caja == b.caja
                    && a.grupo == b.grupo
                    && a.clase == b.clase
                    && a.cerrado == b.cerrado
                    && self.estilo_de(a) == o.estilo_de(b)
                    && self.puntos_de(a) == o.puntos_de(b)
            })
            && self.textos == o.textos
            && self.caja == o.caja
            && self.tolerancia == o.tolerancia
            && self.sin_dibujar == o.sin_dibujar
    }
}

/// En JSON, cada trazo con sus puntos, su capa, color, grosor y relleno
/// (como antes de compartir los vectores).
#[cfg(feature = "serde")]
impl Serialize for Teselado {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeSeq, SerializeStruct};
        struct UnTrazo<'a>(&'a Teselado, &'a Trazo);
        impl Serialize for UnTrazo<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let (t, x) = (self.0, self.1);
                let e = t.estilo_de(x);
                let mut z = s.serialize_struct("Trazo", 9)?;
                z.serialize_field("capa", &e.capa)?;
                z.serialize_field("color", &e.color)?;
                z.serialize_field("grosor", &e.grosor)?;
                z.serialize_field("clase", &x.clase)?;
                z.serialize_field("cerrado", &x.cerrado)?;
                z.serialize_field("relleno", &e.relleno)?;
                z.serialize_field("grupo", &x.grupo)?;
                z.serialize_field("caja", &x.caja)?;
                z.serialize_field("puntos", t.puntos_de(x))?;
                z.end()
            }
        }
        struct Trazos<'a>(&'a Teselado);
        impl Serialize for Trazos<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let mut q = s.serialize_seq(Some(self.0.trazos.len()))?;
                for x in &self.0.trazos {
                    q.serialize_element(&UnTrazo(self.0, x))?;
                }
                q.end()
            }
        }
        let mut z = s.serialize_struct("Teselado", 5)?;
        z.serialize_field("trazos", &Trazos(self))?;
        z.serialize_field("textos", &self.textos)?;
        z.serialize_field("caja", &self.caja)?;
        z.serialize_field("tolerancia", &self.tolerancia)?;
        z.serialize_field("sin_dibujar", &self.sin_dibujar)?;
        z.end()
    }
}

/// Como trocear.
#[derive(Debug, Clone)]
pub struct OpcionesTeselado {
    /// Tolerancia de la cuerda en unidades del plano; 0 = automatica (la
    /// diagonal de lo dibujado / 4000).
    pub tolerancia: f64,
    /// La presentacion a pintar (por nombre); `None` = el espacio modelo.
    pub presentacion: Option<String>,
    /// Incluir lo de las capas apagadas o congeladas.
    pub capas_ocultas: bool,
    /// Rayar los sombreados con su patron (si no, solo su contorno).
    pub rayar_patrones: bool,
    /// Tope de puntos en total (el resto se descarta y se avisa).
    pub max_puntos: usize,
    /// Tope de entidades visitadas al desplegar bloques.
    pub max_desplegadas: usize,
    pub max_profundidad: u8,
    /// Dibujar en alambre (sus aristas) los solidos y superficies ACIS y
    /// los MESH, que en planta no tienen otro dibujo.
    pub alambre_3d: bool,
    /// Flecha maxima de la cuerda de circulos, arcos, elipses y bultos como
    /// fraccion de su radio (0 = solo `tolerancia`). Con la tolerancia del
    /// plano entero un circulo pequeno saldria como un rombo al acercarse:
    /// con 0,005 (por defecto) todo circulo tiene al menos 32 lados.
    pub tolerancia_relativa: f64,
    /// Trocear rectas y curvas con el patron de su tipo de linea (de la
    /// entidad o de su capa, con `$LTSCALE` y la escala de la entidad). Si
    /// no, todo va continuo.
    pub tipos_de_linea: bool,
    /// Juntar en una sola polilinea los trazos seguidos que se tocan por un
    /// extremo y se pintan igual (curvas explotadas en rectas sueltas).
    pub unir_trazos: bool,
}

impl Default for OpcionesTeselado {
    fn default() -> Self {
        OpcionesTeselado {
            tolerancia: 0.0,
            presentacion: None,
            capas_ocultas: false,
            rayar_patrones: true,
            max_puntos: 50_000_000,
            max_desplegadas: 20_000_000,
            max_profundidad: 32,
            alambre_3d: true,
            tolerancia_relativa: 0.005,
            tipos_de_linea: false,
            unir_trazos: true,
        }
    }
}

// ------------------------------------------------------------- primitivas

/// Puntos de un arco (radianes, antihorario de `ini` a `fin`).
pub fn arco(c: P2, r: f64, ini: f64, fin: f64, tol: f64) -> Vec<P2> {
    let mut barrido = fin - ini;
    if !barrido.is_finite() || !r.is_finite() || !ini.is_finite() {
        return Vec::new();
    }
    // Sin bucles: con un angulo enorme sumar vueltas no terminaria nunca.
    barrido = barrido.rem_euclid(std::f64::consts::TAU);
    if barrido <= 0.0 {
        barrido = std::f64::consts::TAU;
    }
    let barrido = barrido.min(std::f64::consts::TAU);
    let n = tramos_arco(r, barrido, tol, 4096);
    let mut pts = Vec::with_capacity(n + 1);
    girando(ini, barrido / n as f64, n, |co, se| {
        pts.push([c[0] + r * co, c[1] + r * se]);
    });
    pts
}

/// El coseno y el seno de `ini + k·paso` para k = 0..=n, girando el
/// anterior (dos productos por punto) en vez de calcular cada uno; cada 64
/// se vuelve a calcular, para que el error no se acumule.
fn girando(ini: f64, paso: f64, n: usize, mut f: impl FnMut(f64, f64)) {
    let (sp, cp) = paso.sin_cos();
    let (mut s, mut c) = ini.sin_cos();
    for k in 0..=n {
        if k % 64 == 0 && k > 0 {
            (s, c) = (ini + paso * k as f64).sin_cos();
        }
        f(c, s);
        (c, s) = (c * cp - s * sp, s * cp + c * sp);
    }
}

/// La tolerancia de cuerda para una curva de radio `r`: la absoluta o, si
/// es menor, la fraccion `rel` del radio.
fn tol_de_radio(tol: f64, r: f64, rel: f64) -> f64 {
    let r = r.abs();
    if rel > 0.0 && r.is_finite() && r > 0.0 {
        tol.min(r * rel)
    } else {
        tol
    }
}

/// El arco entre dos vertices con bulto (sin el primer punto, con el ultimo).
pub fn tramo_bulto(a: P2, b: P2, bulto: f64, tol: f64, salida: &mut Vec<P2>) {
    tramo_bulto_rel(a, b, bulto, tol, 0.0, salida)
}

fn tramo_bulto_rel(a: P2, b: P2, bulto: f64, tol: f64, rel: f64, salida: &mut Vec<P2>) {
    if bulto.abs() < 1e-12 || !bulto.is_finite() {
        salida.push(b);
        return;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let cuerda = dx.hypot(dy);
    if cuerda < 1e-15 {
        salida.push(b);
        return;
    }
    let ang = 4.0 * bulto.atan();
    let r = cuerda / (2.0 * (ang / 2.0).sin()).abs();
    // Centro: del medio de la cuerda, perpendicular.
    let s = (r * r - cuerda * cuerda / 4.0).max(0.0).sqrt();
    let (mx, my) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
    let (nx, ny) = (-dy / cuerda, dx / cuerda);
    // bulto > 0: antihorario; el centro a la izquierda si el arco < 180.
    let lado = if (bulto.abs() < 1.0) == (bulto > 0.0) {
        1.0
    } else {
        -1.0
    };
    let c = [mx + nx * s * lado, my + ny * s * lado];
    let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
    let n = tramos_arco(r, ang, tol_de_radio(tol, r, rel), 1024);
    let mut primero = true;
    girando(a0, ang / n as f64, n, |co, se| {
        if !std::mem::take(&mut primero) {
            salida.push([c[0] + r * co, c[1] + r * se]);
        }
    });
    if let Some(u) = salida.last_mut() {
        *u = b;
    }
}

/// Una polilinea 2D con bultos (en su plano).
pub fn polilinea_bultos(v: &[Vertice], cerrada: bool, tol: f64) -> Vec<P2> {
    polilinea_bultos_rel(&Vertices::from(v), cerrada, tol, 0.0)
}

fn polilinea_bultos_rel(v: &Vertices, cerrada: bool, tol: f64, rel: f64) -> Vec<P2> {
    let mut r = Vec::with_capacity(v.len() + 1);
    let Some(p0) = v.first() else {
        return r;
    };
    r.push([p0.p[0], p0.p[1]]);
    let n = v.len();
    let tramos = if cerrada { n } else { n - 1 };
    for i in 0..tramos {
        let (Some(a), Some(b)) = (v.get(i), v.get((i + 1) % n)) else {
            break;
        };
        tramo_bulto_rel(
            [a.p[0], a.p[1]],
            [b.p[0], b.p[1]],
            a.bulto,
            tol,
            rel,
            &mut r,
        );
    }
    r
}

/// Una elipse en WCS (centro, fin del eje mayor, razon, parametros).
#[allow(clippy::too_many_arguments)]
pub fn elipse(c: P3, eje: P3, normal: P3, razon: f64, ini: f64, fin: f64, tol: f64) -> Vec<P3> {
    let n = {
        let l = (normal[0].powi(2) + normal[1].powi(2) + normal[2].powi(2)).sqrt();
        if l > 1e-12 {
            [normal[0] / l, normal[1] / l, normal[2] / l]
        } else {
            Z
        }
    };
    let menor = crate::geom::cruz(n, eje);
    let r = (eje[0].powi(2) + eje[1].powi(2) + eje[2].powi(2)).sqrt();
    let mut barrido = fin - ini;
    if !barrido.is_finite() || !r.is_finite() {
        return Vec::new();
    }
    // Sin bucles: con un angulo enorme sumar vueltas no terminaria nunca.
    barrido = barrido.rem_euclid(std::f64::consts::TAU);
    if barrido <= 0.0 {
        barrido = std::f64::consts::TAU;
    }
    let barrido = barrido.min(std::f64::consts::TAU);
    let k = tramos_arco(r, barrido, tol, 4096);
    let mut pts = Vec::with_capacity(k + 1);
    girando(ini, barrido / k as f64, k, |co, s| {
        pts.push([
            c[0] + eje[0] * co + menor[0] * razon * s,
            c[1] + eje[1] * co + menor[1] * razon * s,
            c[2] + eje[2] * co + menor[2] * razon * s,
        ]);
    });
    pts
}

/// Un punto de una NURBS por De Boor (`p` grado, hasta 16; `u` en el
/// rango de los nudos). Los pesos vacios = no racional. Sin pedir memoria
/// (los puntos de trabajo en la pila) y buscando el tramo desde `k`, el de
/// la llamada anterior: los `u` de un troceado van creciendo.
fn de_boor_desde(
    p: usize,
    nudos: &[f64],
    ctrl: &[P3],
    pesos: &[f64],
    u: f64,
    k: &mut usize,
) -> Option<P3> {
    let n = ctrl.len();
    if n == 0 || nudos.len() < n + p + 1 || p > 16 {
        return None;
    }
    // El tramo: el mayor k con nudos[k] <= u < nudos[k+1], dentro de [p, n-1].
    if *k < p || *k > n - 1 || nudos.get(*k).is_some_and(|&t| t > u) {
        *k = p;
    }
    while *k < n - 1 && nudos.get(*k + 1).is_some_and(|&t| t <= u) {
        *k += 1;
    }
    let k = *k;
    let mut d = [[0.0f64; 4]; 17];
    for (j, x) in d.iter_mut().enumerate().take(p + 1) {
        let i = (k + j).saturating_sub(p).min(n - 1);
        let w = pesos.get(i).copied().filter(|w| *w > 0.0).unwrap_or(1.0);
        let c = ctrl.get(i).copied().unwrap_or([0.0; 3]);
        *x = [c[0] * w, c[1] * w, c[2] * w, w];
    }
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = k + j - p;
            let a0 = nudos.get(i).copied().unwrap_or(0.0);
            let a1 = nudos.get(i + p + 1 - r).copied().unwrap_or(0.0);
            let den = a1 - a0;
            let alfa = if den.abs() < 1e-300 {
                0.0
            } else {
                (u - a0) / den
            };
            let (Some(&q), Some(&prev)) = (d.get(j), d.get(j - 1)) else {
                return None;
            };
            if let Some(x) = d.get_mut(j) {
                for ((x, a), b) in x.iter_mut().zip(prev.iter()).zip(q.iter()) {
                    *x = (1.0 - alfa) * a + alfa * b;
                }
            }
        }
    }
    let r = d.get(p)?;
    if r[3].abs() < 1e-300 {
        return None;
    }
    Some([r[0] / r[3], r[1] / r[3], r[2] / r[3]])
}

/// La tolerancia de una curva de bloque redondeada hacia abajo a un cuarto
/// de octava (2^(k/4), nunca mayor que `tol`) y su escalon `k`: el mismo
/// bloque puesto a escalas parecidas comparte el troceado, que sale igual
/// o mas fino que con `tol` (hasta un 19 % mas de puntos).
fn escalon(tol: f64) -> Option<(i32, f64)> {
    if !(tol > 0.0) || !tol.is_finite() {
        return None;
    }
    let esc = (tol.log2() * 4.0).floor();
    if !(esc.abs() < 4096.0) {
        return None;
    }
    Some((esc as i32, (esc / 4.0).exp2().min(tol)))
}

/// Una spline troceada (o la polilinea de sus puntos de ajuste si no tiene
/// polos).
pub fn spline(
    grado: u32,
    nudos: &[f64],
    ctrl: &[P3],
    pesos: &[f64],
    ajuste: &[P3],
    tol: f64,
) -> Vec<P3> {
    let p = grado.clamp(1, 16) as usize;
    if ctrl.len() > p && nudos.len() > ctrl.len() + p {
        let (Some(&u0), Some(&u1)) = (nudos.get(p), nudos.get(ctrl.len())) else {
            return ctrl.to_vec();
        };
        if !(u1 > u0) {
            return ctrl.to_vec();
        }
        // Tramos segun lo que mide el poligono de control.
        let largo: f64 = ctrl
            .windows(2)
            .map(|w| match w {
                [a, b] => ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt(),
                _ => 0.0,
            })
            .sum();
        let por_tol = if tol > 0.0 && largo.is_finite() {
            (largo / tol).sqrt() * 2.0
        } else {
            64.0
        };
        // Al menos cuatro tramos por polo en las curvas (dos en las de
        // grado 1, que son rectas): una spline pequena no queda quebrada
        // al acercarse.
        let min = ctrl.len() * if p > 1 { 4 } else { 2 };
        let n = (por_tol as usize).clamp(min, 8192.max(min)).min(200_000);
        let mut r = Vec::with_capacity(n + 1);
        let mut k = p;
        for i in 0..=n {
            let u = if i == n {
                u1 - (u1 - u0) * 1e-12
            } else {
                u0 + (u1 - u0) * i as f64 / n as f64
            };
            if let Some(q) = de_boor_desde(p, nudos, ctrl, pesos, u, &mut k) {
                r.push(q);
            }
        }
        // El ultimo punto exacto (el ultimo polo si esta anclada).
        if let (Some(u), Some(c)) = (r.last_mut(), ctrl.last()) {
            if nudos
                .iter()
                .rev()
                .take(p + 1)
                .all(|&t| (t - u1).abs() < 1e-12)
            {
                *u = *c;
            }
        }
        return r;
    }
    if ajuste.len() >= 2 {
        return ajuste.to_vec();
    }
    ctrl.to_vec()
}

/// El texto de un MTEXT sin sus codigos de formato (ver [`crate::mtext`]).
pub fn texto_plano_mtext(t: &str) -> String {
    crate::mtext::lineas(t).join("\n")
}

/// Los codigos `%%` de un TEXT (`%%d` grados, `%%c` diametro, `%%p` mas
/// menos, `%%u`/`%%o` subrayado y sobrerrayado, que se quitan).
pub fn texto_plano(t: &str) -> String {
    if !t.contains("%%") {
        return t.to_string();
    }
    let mut r = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if c == '%' && it.peek() == Some(&'%') {
            it.next();
            match it.next() {
                Some('d' | 'D') => r.push('°'),
                Some('c' | 'C') => r.push('Ø'),
                Some('p' | 'P') => r.push('±'),
                Some('%') => r.push('%'),
                Some('u' | 'U' | 'o' | 'O' | 'k' | 'K') => {}
                Some(d) if d.is_ascii_digit() => {
                    let mut n = d.to_digit(10).unwrap_or(0);
                    for _ in 0..2 {
                        if let Some(e) = it.peek().and_then(|e| e.to_digit(10)) {
                            n = n * 10 + e;
                            it.next();
                        }
                    }
                    r.push(char::from_u32(n).unwrap_or('?'));
                }
                Some(o) => {
                    r.push('%');
                    r.push('%');
                    r.push(o);
                }
                None => r.push_str("%%"),
            }
        } else {
            r.push(c);
        }
    }
    r
}

// ----------------------------------------------------------- el recorrido

#[derive(Clone, Copy)]
struct Contexto {
    m: Matriz,
    /// La capa del INSERT (la que hereda lo de la capa 0).
    capa: Option<u32>,
    /// El color del INSERT (para lo «por bloque»).
    color: u32,
    grosor: Grosor,
    profundidad: u8,
}

struct Pintor<'d> {
    d: &'d Dibujo,
    o: &'d OpcionesTeselado,
    tol: f64,
    t: Teselado,
    /// Los puntos de los trazos (al acabar, `t.puntos`).
    pts: Vec<P2>,
    /// Los estilos (al acabar, `t.estilos`) y el indice de cada uno.
    estilos: Vec<Estilo>,
    estilo_ix: crate::hash::Mapa<Estilo, u32>,
    ultimo_estilo: Option<(Estilo, u32)>,
    puntos: usize,
    visitas: usize,
    avisado: bool,
    abiertos: crate::hash::Conjunto<usize>,
    ix: IndiceBloques,
    /// Las splines de los bloques ya troceadas (en el sistema del bloque),
    /// por entidad y escalon de tolerancia: un bloque puesto mil veces no
    /// trocea mil veces sus curvas (ver [`escalon`]).
    curvas: crate::hash::Mapa<(usize, i32), std::rc::Rc<Vec<P3>>>,
    grupo: u32,
    /// El patron (ya en unidades del dibujo pintado) del tipo de linea de
    /// la entidad que se esta pintando.
    patron: Option<Vec<f64>>,
}

/// Trocea el plano (el espacio modelo o la presentacion pedida).
pub fn teselar(d: &Dibujo, o: &OpcionesTeselado) -> Teselado {
    let bloque = match &o.presentacion {
        Some(n) => d
            .presentaciones
            .iter()
            .find(|p| p.nombre.eq_ignore_ascii_case(n))
            .and_then(|p| d.indice_bloque(&p.bloque))
            .or_else(|| d.indice_bloque(n)),
        None => d.indice_modelo(),
    };
    let caja_plano = bloque
        .map(|b| caja_de_bloque(d, b, o.max_profundidad))
        .unwrap_or(Caja::VACIA);
    let tol = if o.tolerancia > 0.0 {
        o.tolerancia
    } else {
        let diag = caja_plano.diagonal();
        if diag > 0.0 && diag.is_finite() {
            diag / 4000.0
        } else {
            0.01
        }
    };
    let mut p = Pintor {
        d,
        o,
        tol,
        t: Teselado {
            tolerancia: tol,
            ..Default::default()
        },
        pts: Vec::new(),
        estilos: Vec::new(),
        estilo_ix: Default::default(),
        ultimo_estilo: None,
        puntos: 0,
        visitas: 0,
        avisado: false,
        abiertos: Default::default(),
        ix: IndiceBloques::nuevo(d),
        curvas: Default::default(),
        grupo: 0,
        patron: None,
    };
    if let Some(b) = bloque {
        let cx = Contexto {
            m: Matriz::IDENTIDAD,
            capa: None,
            color: COLOR_7,
            grosor: GROSOR_NORMAL,
            profundidad: 0,
        };
        p.bloque(b, &cx);
        if d.bloques.get(b).is_some_and(|x| x.es_papel()) {
            p.ventanas(b);
        }
    }
    let mut caja = Caja::VACIA;
    for t in &p.t.trazos {
        caja.unir(&t.caja);
    }
    for t in &p.t.textos {
        caja.unir(&t.caja);
    }
    p.t.caja = caja.si_tiene();
    p.pts.shrink_to_fit();
    p.t.puntos = std::sync::Arc::new(p.pts);
    p.t.estilos = std::sync::Arc::new(p.estilos);
    p.t
}

/// La caja de todo un bloque: la de sus entidades si se leyo con
/// `Opciones::cajas`; si no, se calcula aqui (solo ese bloque y los que
/// inserta). Antes, sin cajas, la tolerancia automatica caia a 0,01
/// unidades fuera cual fuera el tamano del plano.
fn caja_de_bloque(d: &Dibujo, b: usize, max_profundidad: u8) -> Caja {
    let mut c = Caja::VACIA;
    let mut alguna = false;
    if let Some(b) = d.bloques.get(b) {
        for k in b.cajas.iter().flatten() {
            c.unir(k);
            alguna = true;
        }
    }
    if alguna {
        return c;
    }
    crate::caja::de_un_bloque(d, b, max_profundidad)
}

impl Pintor<'_> {
    /// Si ya se paso del tope de puntos o de entidades desplegadas (un
    /// MINSERT de miles de filas y columnas, bloques muy anidados...).
    fn lleno(&mut self) -> bool {
        // (Los trazos dicen donde empiezan sus puntos con un u32.)
        let tope = self.o.max_puntos.min(4_000_000_000);
        let lleno = self.puntos >= tope || self.visitas >= self.o.max_desplegadas;
        if lleno && !self.avisado {
            self.avisado = true;
            self.t
                .sin_dibujar
                .push("tope de puntos o de entidades desplegadas".into());
        }
        lleno
    }

    fn bloque(&mut self, b: usize, cx: &Contexto) {
        if cx.profundidad > self.o.max_profundidad || self.lleno() || !self.abiertos.insert(b) {
            return;
        }
        if let Some(bl) = self.d.bloques.get(b) {
            for e in &bl.entidades {
                if self.lleno() {
                    break;
                }
                self.visitas += 1;
                self.entidad(e, cx);
            }
        }
        self.abiertos.remove(&b);
    }

    /// Capa efectiva y color de una entidad; `None` si no se ve.
    fn estilo(&self, e: &Entidad, cx: &Contexto) -> Option<(u32, u32, Grosor)> {
        if e.invisible {
            return None;
        }
        let capa = match cx.capa {
            Some(c)
                if e.capa == 0
                    || self
                        .d
                        .capas
                        .get(e.capa as usize)
                        .is_some_and(|k| k.nombre == "0") =>
            {
                c
            }
            _ => e.capa,
        };
        let k = self.d.capas.get(capa as usize);
        if !self.o.capas_ocultas && k.is_some_and(|k| !k.visible()) {
            return None;
        }
        let de_capa = |k: Option<&Capa>| k.map_or(COLOR_7, |k| rgb_de(k.color));
        let color = match e.color {
            Color::PorBloque => cx.color,
            Color::PorCapa => de_capa(k),
            c => rgb_de(c),
        };
        let grosor = match e.grosor {
            GROSOR_POR_BLOQUE => cx.grosor,
            GROSOR_POR_CAPA => k.map_or(GROSOR_NORMAL, |k| k.grosor),
            g => g,
        };
        Some((capa, color, grosor))
    }

    /// Agrega un trazo: sin puntos repetidos seguidos ni no finitos (una
    /// recta de largo cero queda como un punto), troceado con el patron del
    /// tipo de linea si toca.
    #[allow(clippy::too_many_arguments)]
    fn sumar(
        &mut self,
        capa: u32,
        color: u32,
        grosor: Grosor,
        clase: Clase,
        cerrado: bool,
        relleno: bool,
        mut puntos: Vec<P2>,
    ) {
        puntos.retain(|p| p[0].is_finite() && p[1].is_finite());
        puntos.dedup();
        if relleno {
            if puntos.len() > 1 && puntos.first() == puntos.last() {
                puntos.pop();
            }
            if puntos.len() < 3 {
                return;
            }
            return self.sumar_limpio(capa, color, grosor, clase, cerrado, true, puntos);
        }
        if puntos.is_empty() {
            return;
        }
        if puntos.len() == 1 {
            // Recta o arco de largo cero: AutoCAD pinta un punto. Los puntos
            // de una trama siguen siendo de la trama (para el detalle).
            let clase = if clase == Clase::Trama {
                clase
            } else {
                Clase::Punto
            };
            return self.sumar_limpio(capa, color, grosor, clase, false, false, puntos);
        }
        if matches!(clase, Clase::Linea | Clase::Arco) {
            if let Some(patron) = self.patron.take() {
                let rayas = trocear_con_patron(&puntos, cerrado, &patron, self.tol);
                self.patron = Some(patron);
                if let Some(rayas) = rayas {
                    for r in rayas {
                        let c = if r.len() == 1 { Clase::Punto } else { clase };
                        self.sumar_limpio(capa, color, grosor, c, false, false, r);
                    }
                    return;
                }
            }
        }
        self.sumar_limpio(capa, color, grosor, clase, cerrado, false, puntos);
    }

    /// El indice del estilo (se apunta si es nuevo).
    fn indice_estilo(&mut self, e: Estilo) -> u32 {
        // Casi siempre el de antes (las entidades de una capa van juntas).
        if let Some((u, i)) = self.ultimo_estilo {
            if u == e {
                return i;
            }
        }
        if let Some(&i) = self.estilo_ix.get(&e) {
            self.ultimo_estilo = Some((e, i));
            return i;
        }
        let i = self.estilos.len() as u32;
        self.estilos.push(e);
        self.estilo_ix.insert(e, i);
        self.ultimo_estilo = Some((e, i));
        i
    }

    #[allow(clippy::too_many_arguments)]
    fn sumar_limpio(
        &mut self,
        capa: u32,
        color: u32,
        grosor: Grosor,
        clase: Clase,
        cerrado: bool,
        relleno: bool,
        puntos: Vec<P2>,
    ) {
        if puntos.is_empty() {
            return;
        }
        let estilo = self.indice_estilo(Estilo {
            capa,
            color,
            grosor,
            relleno,
        });
        // Lo que sigue al trazo anterior y se pinta igual se le une: una
        // curva explotada en rectas sueltas queda como una polilinea (con
        // sus uniones, y sin desaparecer trozo a trozo al alejarse).
        if self.o.unir_trazos
            && !relleno
            && !cerrado
            && self.patron.is_none()
            && matches!(clase, Clase::Linea | Clase::Arco)
            && puntos.len() >= 2
        {
            if let Some(u) = self.t.trazos.last_mut() {
                let n = u.cuantos as usize;
                // Los del ultimo trazo son siempre los ultimos puntos.
                let up = self
                    .pts
                    .get(u.desde as usize..u.desde as usize + n)
                    .unwrap_or(&[]);
                if u.clase == clase
                    && !u.cerrado
                    && u.estilo == estilo
                    && n >= 2
                    && n + puntos.len() <= 2048
                    && up.last() == puntos.first()
                    // Sin volver sobre si mismo (dos rectas iguales).
                    && up.get(n - 2) != puntos.get(1)
                {
                    self.puntos += puntos.len() - 1;
                    for p in puntos.iter().skip(1) {
                        u.caja.sumar(*p);
                    }
                    self.pts.extend_from_slice(puntos.get(1..).unwrap_or(&[]));
                    u.cuantos += (puntos.len() - 1) as u32;
                    return;
                }
            }
        }
        let mut caja = Caja::VACIA;
        for p in &puntos {
            caja.sumar(*p);
        }
        if caja.vacia() {
            return;
        }
        self.puntos += puntos.len();
        let desde = self.pts.len() as u32;
        self.pts.extend_from_slice(&puntos);
        self.t.trazos.push(Trazo {
            caja,
            desde,
            cuantos: puntos.len() as u32,
            estilo,
            grupo: self.grupo,
            clase,
            cerrado,
        });
    }

    /// El patron del tipo de linea de una entidad (el suyo o el de su capa),
    /// en unidades de lo pintado; `None` si es continuo o no se trocea.
    fn patron_de(&self, e: &Entidad, capa: u32, m: &Matriz) -> Option<Vec<f64>> {
        if !self.o.tipos_de_linea {
            return None;
        }
        let nombre = match e.tipo_linea {
            RefTipoLinea::Nombre(_) => self.d.nombre_tipo_linea(e.tipo_linea)?,
            RefTipoLinea::PorCapa => self.d.capas.get(capa as usize)?.tipo_linea.as_str(),
            RefTipoLinea::PorBloque => return None,
        };
        if nombre.is_empty() || nombre.eq_ignore_ascii_case("CONTINUOUS") {
            return None;
        }
        let t = self
            .d
            .tipos_linea
            .iter()
            .find(|t| t.nombre.eq_ignore_ascii_case(nombre))?;
        let positivo = |x: f64| if x.is_finite() && x > 0.0 { x } else { 1.0 };
        let k =
            positivo(self.d.cabecera.ltscale) * positivo(e.escala_tipo_linea) * m.escala_media();
        let p: Vec<f64> = t.trazos.iter().map(|x| x * k).collect();
        let largo: f64 = p.iter().map(|x| x.abs()).sum();
        // Con huecos (si no, es continuo) y de un largo que se distinga.
        (p.len() >= 2 && p.iter().any(|x| *x < 0.0) && largo.is_finite() && largo > self.tol * 4.0)
            .then_some(p)
    }

    fn entidad(&mut self, e: &Entidad, cx: &Contexto) {
        let Some((capa, color, grosor)) = self.estilo(e, cx) else {
            return;
        };
        let m = &cx.m;
        let tol = self.tol / m.escala_media();
        let lin = |pts: Vec<P3>, m: &Matriz| -> Vec<P2> {
            pts.into_iter().map(|p| m.punto2(p)).collect()
        };
        self.grupo = self.grupo.wrapping_add(1);
        self.patron = self.patron_de(e, capa, m);
        let rel = self.o.tolerancia_relativa;
        match &e.forma {
            Forma::Linea { a, b } => self.sumar(
                capa,
                color,
                grosor,
                Clase::Linea,
                false,
                false,
                vec![m.punto2(*a), m.punto2(*b)],
            ),
            Forma::Punto { p, .. } => self.sumar(
                capa,
                color,
                grosor,
                Clase::Punto,
                false,
                false,
                vec![m.punto2(*p)],
            ),
            Forma::Circulo {
                centro,
                radio,
                normal,
            } => {
                let t = m.por(&ocs(*normal));
                let pts = arco(
                    [centro[0], centro[1]],
                    *radio,
                    0.0,
                    std::f64::consts::TAU,
                    tol_de_radio(tol, *radio, rel),
                );
                let pts = pts
                    .into_iter()
                    .map(|q| t.punto2([q[0], q[1], centro[2]]))
                    .collect();
                self.sumar(capa, color, grosor, Clase::Arco, true, false, pts)
            }
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            } => {
                let t = m.por(&ocs(*normal));
                let ta = tol_de_radio(tol, *radio, rel);
                let pts = arco([centro[0], centro[1]], *radio, *inicio, *fin, ta);
                let pts = pts
                    .into_iter()
                    .map(|q| t.punto2([q[0], q[1], centro[2]]))
                    .collect();
                self.sumar(capa, color, grosor, Clase::Arco, false, false, pts)
            }
            Forma::Elipse(fv) => {
                let Elipse {
                    centro,
                    eje,
                    razon,
                    inicio,
                    fin,
                    normal,
                } = &**fv;
                // La curvatura mayor de una elipse es la de las puntas del
                // eje mayor: radio b²/a.
                let a = (eje[0].powi(2) + eje[1].powi(2) + eje[2].powi(2)).sqrt();
                let te = tol_de_radio(tol, a * razon * razon.abs().min(1.0), rel);
                let pts = elipse(*centro, *eje, *normal, *razon, *inicio, *fin, te);
                let cerrada = (fin - inicio - std::f64::consts::TAU).abs() < 1e-9;
                self.sumar(
                    capa,
                    color,
                    grosor,
                    Clase::Arco,
                    cerrada,
                    false,
                    lin(pts, m),
                )
            }
            Forma::Polilinea {
                tipo,
                vertices,
                cerrada,
                elevacion,
                ancho_constante,
                normal,
            } => {
                if *tipo == TipoPolilinea::D3 {
                    let mut pts: Vec<P2> = vertices.iter().map(|v| m.punto2(v.p)).collect();
                    if *cerrada && pts.len() > 2 {
                        if let Some(&p0) = pts.first() {
                            pts.push(p0);
                        }
                    }
                    self.sumar(capa, color, grosor, Clase::Linea, *cerrada, false, pts);
                    return;
                }
                let t = m.por(&ocs(*normal));
                let curva = vertices.iter().any(|v| v.bulto != 0.0);
                let z = if *tipo == TipoPolilinea::D2 {
                    vertices.first().map_or(*elevacion, |v| {
                        if v.p[2] != 0.0 {
                            v.p[2]
                        } else {
                            *elevacion
                        }
                    })
                } else {
                    *elevacion
                };
                let clase = if curva { Clase::Arco } else { Clase::Linea };
                // Con ancho (constante o por vertice, tambien el que cambia
                // a lo largo de un tramo: las flechas): una banda rellena.
                let con_ancho = *ancho_constante > 0.0
                    || vertices
                        .iter()
                        .any(|v| v.ancho_ini > 0.0 || v.ancho_fin > 0.0);
                if con_ancho && vertices.len() >= 2 {
                    let k = t.escala_media() / 2.0;
                    let tramos = tramos_anchos(vertices, *cerrada, *ancho_constante, tol, rel);
                    let tramos: Vec<TramoAncho> = tramos
                        .into_iter()
                        .map(|x| TramoAncho {
                            pts: x.pts.iter().map(|q| t.punto2([q[0], q[1], z])).collect(),
                            w0: x.w0 * k,
                            w1: x.w1 * k,
                        })
                        .collect();
                    for pieza in bandas(&tramos, *cerrada) {
                        match pieza {
                            Pieza::Relleno(q) => {
                                // Cada pieza se rellena por su cuenta.
                                self.grupo = self.grupo.wrapping_add(1);
                                self.sumar(capa, color, grosor, Clase::Relleno, true, true, q)
                            }
                            Pieza::Raya(q) => {
                                self.sumar(capa, color, grosor, clase, false, false, q)
                            }
                        }
                    }
                    return;
                }
                let pts2 = polilinea_bultos_rel(vertices, *cerrada, tol, rel);
                let pts: Vec<P2> = pts2.iter().map(|q| t.punto2([q[0], q[1], z])).collect();
                let clase = if curva { Clase::Arco } else { Clase::Linea };
                self.sumar(capa, color, grosor, clase, *cerrada, false, pts)
            }
            Forma::Malla { vertices, caras } => {
                for c in caras {
                    let idx: Vec<i32> = c.iter().copied().filter(|&i| i != 0).collect();
                    for k in 0..idx.len() {
                        let (Some(&a), Some(&b)) = (idx.get(k), idx.get((k + 1) % idx.len()))
                        else {
                            continue;
                        };
                        if a < 0 {
                            continue;
                        }
                        let (Some(pa), Some(pb)) = (
                            vertices.get(a.unsigned_abs() as usize - 1),
                            vertices.get(b.unsigned_abs() as usize - 1),
                        ) else {
                            continue;
                        };
                        self.sumar(
                            capa,
                            color,
                            grosor,
                            Clase::Linea,
                            false,
                            false,
                            vec![m.punto2(*pa), m.punto2(*pb)],
                        );
                    }
                }
            }
            Forma::Spline(fv) => {
                let Spline {
                    grado,
                    nudos,
                    control,
                    pesos,
                    ajuste,
                    cerrada,
                    ..
                } = &**fv;
                let pts = match escalon(tol) {
                    // Dentro de un bloque: troceada una vez por escalon.
                    Some((esc, t)) if cx.profundidad > 0 => {
                        let clave = (std::ptr::from_ref(e) as usize, esc);
                        let c = match self.curvas.get(&clave) {
                            Some(c) => c.clone(),
                            None => {
                                let c = std::rc::Rc::new(spline(
                                    *grado, nudos, control, pesos, ajuste, t,
                                ));
                                self.curvas.insert(clave, c.clone());
                                c
                            }
                        };
                        c.iter().map(|p| m.punto2(*p)).collect()
                    }
                    _ => lin(spline(*grado, nudos, control, pesos, ajuste, tol), m),
                };
                self.sumar(capa, color, grosor, Clase::Arco, *cerrada, false, pts)
            }
            Forma::Texto(t) => self.texto(t, capa, color, m),
            Forma::TextoM(t) => self.texto_m(t, capa, color, m),
            Forma::Atributo(a) => {
                if !a.invisible {
                    match &a.mtext {
                        Some(mt) => self.texto_m(mt, capa, color, m),
                        None => self.texto(&a.texto, capa, color, m),
                    }
                }
            }
            Forma::DefAtributo(_) => {}
            Forma::Insercion(fv) => {
                let Insercion {
                    bloque,
                    pos,
                    escala,
                    giro,
                    normal,
                    columnas,
                    filas,
                    esp_columnas,
                    esp_filas,
                    atributos,
                } = &**fv;
                let Some(b) = self.ix.get(bloque) else {
                    self.t.sin_dibujar.push(format!("bloque {bloque}"));
                    return;
                };
                let base = self.d.bloques.get(b).map_or([0.0; 3], |b| b.base);
                let m_ins = m
                    .por(&ocs(*normal))
                    .por(&Matriz::traslacion(*pos))
                    .por(&Matriz::giro_z(*giro));
                let esc = Matriz::escala(*escala)
                    .por(&Matriz::traslacion([-base[0], -base[1], -base[2]]));
                let (nc, nf) = ((*columnas).clamp(1, 1000), (*filas).clamp(1, 1000));
                for f in 0..nf {
                    for c in 0..nc {
                        if self.lleno() {
                            break;
                        }
                        let celda = Matriz::traslacion([
                            c as f64 * esp_columnas,
                            f as f64 * esp_filas,
                            0.0,
                        ]);
                        let hijo = Contexto {
                            m: m_ins.por(&celda).por(&esc),
                            capa: Some(capa),
                            color,
                            grosor,
                            profundidad: cx.profundidad + 1,
                        };
                        self.bloque(b, &hijo);
                    }
                }
                for a in atributos {
                    self.entidad(a, cx);
                }
            }
            Forma::Cota(c) => {
                if let Some(b) = self.ix.get(&c.bloque) {
                    let hijo = Contexto {
                        capa: Some(capa),
                        color,
                        grosor,
                        profundidad: cx.profundidad + 1,
                        ..*cx
                    };
                    self.bloque(b, &hijo);
                }
            }
            Forma::Sombreado(s) => self.sombreado(s, capa, color, grosor, m),
            Forma::Solido(fv) => {
                let Solido { esquinas, normal } = &**fv;
                let t = m.por(&ocs(*normal));
                let [a, b, c, d] = esquinas;
                // El orden de un SOLID es 1-2-4-3.
                let mut pts = vec![t.punto2(*a), t.punto2(*b), t.punto2(*d), t.punto2(*c)];
                pts.dedup();
                self.sumar(capa, color, grosor, Clase::Relleno, true, true, pts)
            }
            Forma::Cara3d(fv) => {
                let Cara3d {
                    esquinas,
                    invisibles,
                } = &**fv;
                for k in 0..4usize {
                    if invisibles & (1 << k) != 0 {
                        continue;
                    }
                    let (Some(a), Some(b)) = (esquinas.get(k), esquinas.get((k + 1) % 4)) else {
                        continue;
                    };
                    if a != b {
                        self.sumar(
                            capa,
                            color,
                            grosor,
                            Clase::Linea,
                            false,
                            false,
                            vec![m.punto2(*a), m.punto2(*b)],
                        );
                    }
                }
            }
            Forma::Lider { vertices, .. } => self.sumar(
                capa,
                color,
                grosor,
                Clase::Linea,
                false,
                false,
                lin(vertices.clone(), m),
            ),
            Forma::LiderM(l) => {
                for v in &l.lineas {
                    self.sumar(
                        capa,
                        color,
                        grosor,
                        Clase::Linea,
                        false,
                        false,
                        lin(v.clone(), m),
                    );
                }
                if let Some(t) = &l.texto {
                    let tm = TextoM {
                        texto: t.clone(),
                        pos: l.pos_texto,
                        alto: l.alto_texto,
                        adjunto: 1,
                        normal: Z,
                        ..Default::default()
                    };
                    self.texto_m(&tm, capa, color, m);
                }
                if let Some(b) = l.bloque.as_ref().and_then(|n| self.ix.get(n)) {
                    let hijo = Contexto {
                        m: m.por(&Matriz::traslacion(l.pos_bloque)),
                        capa: Some(capa),
                        color,
                        grosor,
                        profundidad: cx.profundidad + 1,
                    };
                    self.bloque(b, &hijo);
                }
            }
            Forma::Ventana(v) => {
                let (w, h) = (v.ancho / 2.0, v.alto / 2.0);
                let c = v.centro;
                let pts = vec![
                    m.punto2([c[0] - w, c[1] - h, c[2]]),
                    m.punto2([c[0] + w, c[1] - h, c[2]]),
                    m.punto2([c[0] + w, c[1] + h, c[2]]),
                    m.punto2([c[0] - w, c[1] + h, c[2]]),
                ];
                if v.id != 1 {
                    self.sumar(capa, color, grosor, Clase::Linea, true, false, pts);
                }
            }
            Forma::Imagen(fv) => {
                let Imagen {
                    pos, u, v, tamano, ..
                } = &**fv;
                let q = |a: f64, b: f64| {
                    m.punto2([
                        pos[0] + u[0] * a + v[0] * b,
                        pos[1] + u[1] * a + v[1] * b,
                        pos[2] + u[2] * a + v[2] * b,
                    ])
                };
                let pts = vec![
                    q(0.0, 0.0),
                    q(tamano[0], 0.0),
                    q(tamano[0], tamano[1]),
                    q(0.0, tamano[1]),
                ];
                self.sumar(capa, color, grosor, Clase::Linea, true, false, pts)
            }
            Forma::Rayo { .. } | Forma::LineaX { .. } => {}
            Forma::Desconocida { tipo, .. } => {
                // Solidos, superficies y MESH: en planta, en alambre (sus
                // aristas). Lo demas no se sabe dibujar.
                let aristas = if self.o.alambre_3d {
                    crate::tres_d::aristas_de_entidad(e, tol)
                } else {
                    Vec::new()
                };
                if aristas.is_empty() {
                    self.t.sin_dibujar.push(tipo.clone());
                }
                for a in aristas {
                    self.sumar(capa, color, grosor, Clase::Linea, false, false, lin(a, m));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn colocar(
        &mut self,
        texto: String,
        pos: P3,
        alto: f64,
        giro: f64,
        ancho: f64,
        estilo: &str,
        capa: u32,
        color: u32,
        m: &Matriz,
    ) {
        if texto.trim().is_empty() || !(alto > 0.0) {
            return;
        }
        let p = m.punto2(pos);
        let dir = m.vector([giro.cos(), giro.sin(), 0.0]);
        let giro_m = dir[1].atan2(dir[0]);
        let alto_m = alto * m.escala_media();
        let lineas = texto.lines().count().max(1) as f64;
        let largo = texto.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        let w = largo * alto_m * 0.6 * ancho.max(0.01);
        let h = alto_m * (1.0 + (lineas - 1.0) * 1.66);
        let (s, c) = giro_m.sin_cos();
        let mut caja = Caja::VACIA;
        for (x, y) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)] {
            caja.sumar([p[0] + x * c - y * s, p[1] + x * s + y * c]);
        }
        self.t.textos.push(TextoColocado {
            capa,
            color,
            texto,
            pos: p,
            alto: alto_m,
            giro: giro_m,
            factor_ancho: ancho,
            estilo: estilo.to_string(),
            caja,
        });
    }

    fn texto(&mut self, t: &Texto, capa: u32, color: u32, m: &Matriz) {
        let o = m.por(&ocs(t.normal));
        let pos = match t.alineado {
            Some(a) if t.alin_h != 0 || t.alin_v != 0 => a,
            _ => t.pos,
        };
        self.colocar(
            texto_plano(&t.texto),
            pos,
            t.alto,
            t.giro,
            t.factor_ancho,
            &t.estilo,
            capa,
            color,
            &o,
        );
    }

    fn texto_m(&mut self, t: &TextoM, capa: u32, color: u32, m: &Matriz) {
        let giro = match t.direccion {
            Some(d) if d[0] != 0.0 || d[1] != 0.0 => d[1].atan2(d[0]),
            _ => t.giro,
        };
        self.colocar(
            texto_plano_mtext(&t.texto),
            t.pos,
            t.alto,
            giro,
            1.0,
            &t.estilo,
            capa,
            color,
            m,
        );
    }

    fn sombreado(&mut self, s: &Sombreado, capa: u32, color: u32, grosor: Grosor, m: &Matriz) {
        let t = m.por(&ocs(s.normal));
        let tol = self.tol / t.escala_media();
        let mut contornos: Vec<Vec<P2>> = Vec::new();
        for c in &s.contornos {
            let mut pts: Vec<P2> = Vec::new();
            for b in &c.bordes {
                let mut nuevo = borde(b, tol);
                if let (Some(u), Some(p)) = (pts.last(), nuevo.first()) {
                    if (u[0] - p[0]).abs() < 1e-12 && (u[1] - p[1]).abs() < 1e-12 {
                        nuevo.remove(0);
                    }
                }
                pts.append(&mut nuevo);
            }
            if pts.len() >= 2 {
                contornos.push(pts);
            }
        }
        let a_mundo = |pts: &[P2]| -> Vec<P2> {
            pts.iter()
                .map(|q| t.punto2([q[0], q[1], s.elevacion]))
                .collect()
        };
        if s.solido || s.degradado.is_some() {
            for c in &contornos {
                self.sumar(capa, color, grosor, Clase::Relleno, true, true, a_mundo(c));
            }
            return;
        }
        if self.o.rayar_patrones && !s.lineas.is_empty() {
            let rayas = rayar(&contornos, &s.lineas, 200_000);
            if !rayas.is_empty() {
                for r in rayas {
                    self.sumar(capa, color, grosor, Clase::Trama, false, false, a_mundo(&r));
                }
                return;
            }
        }
        for c in &contornos {
            self.sumar(capa, color, grosor, Clase::Trama, true, false, a_mundo(c));
        }
    }

    /// En una presentacion, lo del modelo que se ve por cada ventana
    /// (vista en planta, recortado al marco).
    fn ventanas(&mut self, b: usize) {
        let Some(modelo) = self.d.indice_modelo() else {
            return;
        };
        let Some(bl) = self.d.bloques.get(b) else {
            return;
        };
        let ventanas: Vec<Ventana> = bl
            .entidades
            .iter()
            .filter_map(|e| match &e.forma {
                Forma::Ventana(v)
                    if v.id != 1
                        && v.estado & 0x20000 == 0
                        && v.alto_vista > 0.0
                        && v.alto > 0.0 =>
                {
                    Some((**v).clone())
                }
                _ => None,
            })
            .collect();
        for v in ventanas {
            let esc = v.alto / v.alto_vista;
            let objetivo = [
                v.objetivo[0] + v.centro_vista[0],
                v.objetivo[1] + v.centro_vista[1],
                0.0,
            ];
            let m = Matriz::traslacion(v.centro)
                .por(&Matriz::escala([esc, esc, esc]))
                .por(&Matriz::giro_z(-v.giro))
                .por(&Matriz::traslacion([-objetivo[0], -objetivo[1], 0.0]));
            let marco = Caja {
                min: [v.centro[0] - v.ancho / 2.0, v.centro[1] - v.alto / 2.0],
                max: [v.centro[0] + v.ancho / 2.0, v.centro[1] + v.alto / 2.0],
            };
            let antes = self.t.trazos.len();
            let antes_t = self.t.textos.len();
            let cx = Contexto {
                m,
                capa: None,
                color: COLOR_7,
                grosor: GROSOR_NORMAL,
                profundidad: 0,
            };
            self.bloque(modelo, &cx);
            let nuevos: Vec<Trazo> = self.t.trazos.drain(antes..).collect();
            // Sus puntos son los ultimos: se sacan y se ponen los recortados.
            let ini = nuevos.first().map_or(self.pts.len(), |t| t.desde as usize);
            let cola = self.pts.split_off(ini.min(self.pts.len()));
            for t in nuevos {
                let i = (t.desde as usize).saturating_sub(ini);
                let suyos = cola.get(i..i + t.cuantos as usize).unwrap_or(&[]);
                let relleno = self
                    .estilos
                    .get(t.estilo as usize)
                    .is_some_and(|e| e.relleno);
                for (puntos, caja, cerrado) in recortar(&t, relleno, suyos, &marco) {
                    let desde = self.pts.len() as u32;
                    self.pts.extend_from_slice(&puntos);
                    self.t.trazos.push(Trazo {
                        caja,
                        desde,
                        cuantos: puntos.len() as u32,
                        cerrado,
                        ..t
                    });
                }
            }
            let textos: Vec<TextoColocado> = self
                .t
                .textos
                .drain(antes_t..)
                .filter(|t| marco.toca(&t.caja))
                .collect();
            self.t.textos.extend(textos);
        }
    }
}

fn rgb_de(c: Color) -> u32 {
    match c {
        Color::Indice(7) => COLOR_7,
        c => c.rgb().unwrap_or(COLOR_7),
    }
}

/// Un borde de sombreado troceado (en el OCS del sombreado).
fn borde(b: &Borde, tol: f64) -> Vec<P2> {
    match b {
        Borde::Linea { a, b } => vec![*a, *b],
        Borde::Arco {
            centro,
            radio,
            inicio,
            fin,
            antihorario,
        } => {
            let pts = arco(*centro, *radio, *inicio, *fin, tol);
            if *antihorario {
                pts
            } else {
                // En sentido horario los angulos van reflejados: el angulo
                // `a` es el punto de angulo `-a`.
                pts.into_iter()
                    .map(|p| [p[0], 2.0 * centro[1] - p[1]])
                    .collect()
            }
        }
        Borde::Elipse {
            centro,
            eje,
            razon,
            inicio,
            fin,
            antihorario,
        } => {
            let mut pts: Vec<P2> = elipse(
                [centro[0], centro[1], 0.0],
                [eje[0], eje[1], 0.0],
                Z,
                *razon,
                *inicio,
                *fin,
                tol,
            )
            .into_iter()
            .map(|p| [p[0], p[1]])
            .collect();
            if !*antihorario {
                // Reflejar sobre el eje mayor.
                let l = eje[0].hypot(eje[1]).max(1e-300);
                let (ux, uy) = (eje[0] / l, eje[1] / l);
                for p in &mut pts {
                    let (dx, dy) = (p[0] - centro[0], p[1] - centro[1]);
                    let a = dx * ux + dy * uy;
                    let b = -dx * uy + dy * ux;
                    *p = [centro[0] + a * ux + b * uy, centro[1] + a * uy - b * ux];
                }
            }
            pts
        }
        Borde::Spline {
            grado,
            nudos,
            control,
            pesos,
        } => {
            let c3: Vec<P3> = control.iter().map(|p| [p[0], p[1], 0.0]).collect();
            spline(*grado, nudos, &c3, pesos, &[], tol)
                .into_iter()
                .map(|p| [p[0], p[1]])
                .collect()
        }
        Borde::Polilinea { vertices, cerrada } => {
            let v: Vec<Vertice> = vertices
                .iter()
                .map(|q| Vertice {
                    p: [q[0], q[1], 0.0],
                    bulto: q[2],
                    ..Default::default()
                })
                .collect();
            polilinea_bultos(&v, *cerrada, tol)
        }
    }
}

/// Las rayas de un patron dentro de unos contornos (regla par-impar).
fn rayar(contornos: &[Vec<P2>], lineas: &[LineaPatron], max: usize) -> Vec<Vec<P2>> {
    let mut caja = Caja::VACIA;
    for c in contornos {
        for p in c {
            caja.sumar(*p);
        }
    }
    if caja.vacia() {
        return Vec::new();
    }
    let mut r = Vec::new();
    for l in lineas {
        let (s, c) = l.angulo.sin_cos();
        // El desplazamiento entre rayas, perpendicular a la raya.
        let paso = -l.desplazamiento[0] * s + l.desplazamiento[1] * c;
        if !(paso.abs() > 1e-12) || !paso.is_finite() {
            continue;
        }
        // En el sistema de la raya (u a lo largo, v de lado).
        let a_local = |p: &P2| {
            let (x, y) = (p[0] - l.base[0], p[1] - l.base[1]);
            [x * c + y * s, -x * s + y * c]
        };
        let mut vmin = f64::INFINITY;
        let mut vmax = f64::NEG_INFINITY;
        for cn in contornos {
            for p in cn {
                let q = a_local(p);
                vmin = vmin.min(q[1]);
                vmax = vmax.max(q[1]);
            }
        }
        let paso = paso.abs();
        let n = ((vmax - vmin) / paso).ceil();
        if !(n.is_finite()) || n as usize > max {
            return Vec::new();
        }
        let k0 = (vmin / paso).floor() as i64;
        let k1 = (vmax / paso).ceil() as i64;
        let deslizar = l.desplazamiento[0] * c + l.desplazamiento[1] * s;
        for k in k0..=k1 {
            let v = k as f64 * paso;
            let mut cortes: Vec<f64> = Vec::new();
            for cn in contornos {
                let m = cn.len();
                for i in 0..m {
                    let (Some(a), Some(b)) = (cn.get(i), cn.get((i + 1) % m)) else {
                        continue;
                    };
                    let (qa, qb) = (a_local(a), a_local(b));
                    if (qa[1] > v) != (qb[1] > v) {
                        let t = (v - qa[1]) / (qb[1] - qa[1]);
                        cortes.push(qa[0] + t * (qb[0] - qa[0]));
                    }
                }
            }
            cortes.sort_by(|a, b| a.total_cmp(b));
            let desfase = k as f64 * deslizar;
            for par in cortes.chunks_exact(2) {
                if let [u0, u1] = par {
                    for (ua, ub) in trazos(*u0, *u1, &l.trazos, desfase) {
                        let p = |u: f64| [l.base[0] + u * c - v * s, l.base[1] + u * s + v * c];
                        r.push(vec![p(ua), p(ub)]);
                        if r.len() > max {
                            return Vec::new();
                        }
                    }
                }
            }
        }
    }
    r
}

/// Los trozos de raya entre `u0` y `u1` con un patron de trazos.
fn trazos(u0: f64, u1: f64, patron: &[f64], desfase: f64) -> Vec<(f64, f64)> {
    let largo: f64 = patron.iter().map(|d| d.abs()).sum();
    if patron.is_empty() || !(largo > 1e-12) || (u1 - u0) / largo > 10_000.0 {
        return vec![(u0, u1)];
    }
    let mut r = Vec::new();
    let mut u = ((u0 - desfase) / largo).floor() * largo + desfase;
    while u < u1 {
        for d in patron {
            let fin = u + d.abs();
            if *d >= 0.0 {
                let (a, b) = (u.max(u0), fin.min(u1));
                if b > a || (*d == 0.0 && u >= u0 && u <= u1) {
                    r.push((a, b.max(a)));
                }
            }
            u = fin;
            if u >= u1 {
                break;
            }
        }
    }
    r
}

/// Recorta un trazo (con sus puntos) a un rectangulo (segmentos por
/// Liang-Barsky; los rellenos por Sutherland-Hodgman): los trozos que
/// quedan, cada uno con sus puntos, su caja y si va cerrado.
fn recortar(t: &Trazo, relleno: bool, puntos: &[P2], c: &Caja) -> Vec<(Vec<P2>, Caja, bool)> {
    if !t.caja.toca(c) {
        return Vec::new();
    }
    if t.caja.min[0] >= c.min[0]
        && t.caja.max[0] <= c.max[0]
        && t.caja.min[1] >= c.min[1]
        && t.caja.max[1] <= c.max[1]
    {
        return vec![(puntos.to_vec(), t.caja, t.cerrado)];
    }
    let hacer = |puntos: Vec<P2>, cerrado: bool| {
        let mut caja = Caja::VACIA;
        for p in &puntos {
            caja.sumar(*p);
        }
        (puntos, caja, cerrado)
    };
    if relleno {
        let mut p = puntos.to_vec();
        for borde in 0..4 {
            let dentro = |q: &P2| match borde {
                0 => q[0] >= c.min[0],
                1 => q[0] <= c.max[0],
                2 => q[1] >= c.min[1],
                _ => q[1] <= c.max[1],
            };
            let corte = |a: &P2, b: &P2| {
                let (v, ia, ib) = match borde {
                    0 => (c.min[0], a[0], b[0]),
                    1 => (c.max[0], a[0], b[0]),
                    2 => (c.min[1], a[1], b[1]),
                    _ => (c.max[1], a[1], b[1]),
                };
                let t = if (ib - ia).abs() < 1e-300 {
                    0.0
                } else {
                    (v - ia) / (ib - ia)
                };
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            };
            let mut s = Vec::with_capacity(p.len());
            let n = p.len();
            for i in 0..n {
                let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else {
                    continue;
                };
                match (dentro(a), dentro(b)) {
                    (true, true) => s.push(*b),
                    (true, false) => s.push(corte(a, b)),
                    (false, true) => {
                        s.push(corte(a, b));
                        s.push(*b);
                    }
                    _ => {}
                }
            }
            p = s;
        }
        return if p.len() >= 3 {
            vec![hacer(p, true)]
        } else {
            Vec::new()
        };
    }
    let mut pts = puntos.to_vec();
    if t.cerrado {
        if let Some(&p0) = pts.first() {
            pts.push(p0);
        }
    }
    let mut r = Vec::new();
    let mut actual: Vec<P2> = Vec::new();
    for s in pts.windows(2) {
        let [a, b] = s else { continue };
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let mut t0 = 0.0f64;
        let mut t1 = 1.0f64;
        let mut ok = true;
        for (p, q) in [
            (-dx, a[0] - c.min[0]),
            (dx, c.max[0] - a[0]),
            (-dy, a[1] - c.min[1]),
            (dy, c.max[1] - a[1]),
        ] {
            if p.abs() < 1e-300 {
                if q < 0.0 {
                    ok = false;
                }
            } else {
                let t = q / p;
                if p < 0.0 {
                    t0 = t0.max(t);
                } else {
                    t1 = t1.min(t);
                }
            }
        }
        if !ok || t0 > t1 {
            if actual.len() >= 2 {
                r.push(hacer(std::mem::take(&mut actual), false));
            }
            actual.clear();
            continue;
        }
        let pa = [a[0] + dx * t0, a[1] + dy * t0];
        let pb = [a[0] + dx * t1, a[1] + dy * t1];
        if actual.last() != Some(&pa) {
            if actual.len() >= 2 {
                r.push(hacer(std::mem::take(&mut actual), false));
            }
            actual = vec![pa];
        }
        actual.push(pb);
        if t1 < 1.0 {
            r.push(hacer(std::mem::take(&mut actual), false));
        }
    }
    if actual.len() >= 2 {
        r.push(hacer(actual, false));
    }
    r
}

// ------------------------------------------------ anchos y tipos de linea

/// Un tramo de una polilinea con ancho (de un vertice al siguiente, con su
/// arco ya troceado) y la mitad de su ancho en cada punta.
struct TramoAncho {
    pts: Vec<P2>,
    w0: f64,
    w1: f64,
}

/// Una pieza de una polilinea ancha.
enum Pieza {
    Relleno(Vec<P2>),
    /// Un tramo sin ancho entre otros con ancho.
    Raya(Vec<P2>),
}

/// Los tramos de una polilinea 2D (en su plano) con el ancho de cada uno
/// (aqui el ancho entero: la mitad la pone quien llama con su escala).
fn tramos_anchos(
    v: &Vertices,
    cerrada: bool,
    ancho_constante: f64,
    tol: f64,
    rel: f64,
) -> Vec<TramoAncho> {
    let n = v.len();
    let cuantos = if cerrada { n } else { n.saturating_sub(1) };
    let mut r = Vec::with_capacity(cuantos);
    let ancho = |x: f64| if x.is_finite() && x > 0.0 { x } else { 0.0 };
    for i in 0..cuantos {
        let (Some(a), Some(b)) = (v.get(i), v.get((i + 1) % n)) else {
            break;
        };
        let mut pts = vec![[a.p[0], a.p[1]]];
        tramo_bulto_rel(
            [a.p[0], a.p[1]],
            [b.p[0], b.p[1]],
            a.bulto,
            tol,
            rel,
            &mut pts,
        );
        pts.retain(|p| p[0].is_finite() && p[1].is_finite());
        pts.dedup();
        if pts.len() < 2 {
            continue;
        }
        let (w0, w1) = if ancho_constante > 0.0 {
            (ancho_constante, ancho_constante)
        } else {
            (ancho(a.ancho_ini), ancho(a.ancho_fin))
        };
        r.push(TramoAncho { pts, w0, w1 });
    }
    r
}

fn unidad(a: P2, b: P2) -> Option<P2> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy);
    (l > 1e-300 && l.is_finite()).then(|| [dx / l, dy / l])
}

/// El desplazamiento a la izquierda en la union de dos direcciones con la
/// misma mitad de ancho `w`: el inglete, si no se alarga mas de tres veces
/// el ancho (un angulo de menos de unos 39 grados); si no, `None`.
fn inglete(d0: P2, d1: P2, w: f64) -> Option<P2> {
    let (n0, n1) = ([-d0[1], d0[0]], [-d1[1], d1[0]]);
    let c = n0[0] * n1[0] + n0[1] * n1[1];
    // razon = sqrt(2 / (1 + c)) <= 3
    (1.0 + c > 2.0 / 9.0).then(|| {
        let k = w / (1.0 + c);
        [(n0[0] + n1[0]) * k, (n0[1] + n1[1]) * k]
    })
}

/// Las piezas de una polilinea ancha: un poligono por tramo (su arco
/// entero), unidos en inglete con sus vecinos (comparten el lado, sin
/// huecos ni solapes) o, si el angulo es muy cerrado o el ancho cambia de
/// golpe, cortados a escuadra con una cuna que tapa el hueco de fuera.
fn bandas(t: &[TramoAncho], cerrada: bool) -> Vec<Pieza> {
    let n = t.len();
    let mut r = Vec::new();
    let dir_ini = |x: &TramoAncho| match x.pts.as_slice() {
        [a, b, ..] => unidad(*a, *b),
        _ => None,
    };
    let dir_fin = |x: &TramoAncho| match x.pts.as_slice() {
        [.., a, b] => unidad(*a, *b),
        _ => None,
    };
    // La union al final del tramo i con el siguiente: el inglete (si lo
    // hay) que comparten los dos.
    let union = |i: usize| -> Option<P2> {
        let j = if i + 1 < n {
            i + 1
        } else if cerrada && n > 1 {
            0
        } else {
            return None;
        };
        let (a, b) = (t.get(i)?, t.get(j)?);
        if a.pts.last() != b.pts.first() {
            return None;
        }
        let igual = (a.w1 - b.w0).abs() <= 1e-9 * a.w1.max(b.w0);
        if !igual || !(a.w1 > 0.0) {
            return None;
        }
        inglete(dir_fin(a)?, dir_ini(b)?, a.w1)
    };
    let uniones: Vec<Option<P2>> = (0..n).map(union).collect();
    for (i, x) in t.iter().enumerate() {
        let m = x.pts.len();
        if !(x.w0 > 0.0) && !(x.w1 > 0.0) {
            r.push(Pieza::Raya(x.pts.clone()));
            continue;
        }
        // Lo recorrido hasta cada punto, para repartir el ancho.
        let mut largo = vec![0.0f64; m];
        for k in 1..m {
            if let (Some(a), Some(b)) = (x.pts.get(k - 1), x.pts.get(k)) {
                let l = largo.get(k - 1).copied().unwrap_or(0.0) + (b[0] - a[0]).hypot(b[1] - a[1]);
                if let Some(q) = largo.get_mut(k) {
                    *q = l;
                }
            }
        }
        let total = largo.last().copied().unwrap_or(0.0).max(1e-300);
        let previa = if i > 0 {
            uniones.get(i - 1).copied().flatten()
        } else if cerrada && n > 1 {
            uniones.last().copied().flatten()
        } else {
            None
        };
        let mut izq: Vec<P2> = Vec::with_capacity(m);
        let mut der: Vec<P2> = Vec::with_capacity(m);
        for k in 0..m {
            let Some(p) = x.pts.get(k).copied() else {
                continue;
            };
            let w = x.w0 + (x.w1 - x.w0) * largo.get(k).copied().unwrap_or(0.0) / total;
            let antes = k.checked_sub(1).and_then(|a| unidad(*x.pts.get(a)?, p));
            let despues = x.pts.get(k + 1).and_then(|b| unidad(p, *b));
            let escuadra = |d: P2| [-d[1] * w, d[0] * w];
            let v = match (antes, despues) {
                (None, Some(d)) => previa.unwrap_or_else(|| escuadra(d)),
                (Some(d), None) => uniones
                    .get(i)
                    .copied()
                    .flatten()
                    .unwrap_or_else(|| escuadra(d)),
                (Some(a), Some(d)) => inglete(a, d, w).unwrap_or_else(|| escuadra(d)),
                (None, None) => continue,
            };
            izq.push([p[0] + v[0], p[1] + v[1]]);
            der.push([p[0] - v[0], p[1] - v[1]]);
        }
        der.reverse();
        izq.extend(der);
        r.push(Pieza::Relleno(izq));
        // Sin inglete con el siguiente: la cuna del lado de fuera.
        if uniones.get(i).copied().flatten().is_none() {
            let j = if i + 1 < n {
                Some(i + 1)
            } else if cerrada && n > 1 {
                Some(0)
            } else {
                None
            };
            if let Some(b) = j.and_then(|j| t.get(j)) {
                if let (Some(p), Some(d0), Some(d1)) =
                    (x.pts.last().copied(), dir_fin(x), dir_ini(b))
                {
                    let w = x.w1.min(b.w0);
                    let giro = d0[0] * d1[1] - d0[1] * d1[0];
                    let recto = d0[0] * d1[0] + d0[1] * d1[1];
                    if w > 0.0
                        && x.pts.last() == b.pts.first()
                        && giro.abs() > 1e-9
                        && recto > -1.0 + 1e-9
                    {
                        // Girando a la izquierda el hueco queda a la derecha.
                        let s = if giro > 0.0 { -w } else { w };
                        let (n0, n1) = ([-d0[1] * s, d0[0] * s], [-d1[1] * s, d1[0] * s]);
                        r.push(Pieza::Relleno(vec![
                            p,
                            [p[0] + n0[0], p[1] + n0[1]],
                            [p[0] + n1[0], p[1] + n1[1]],
                        ]));
                    }
                }
            }
        }
    }
    r
}

/// Trocea una polilinea con un patron de tipo de linea (rayas positivas,
/// huecos negativos, 0 = punto), siguiendo el patron de un lado al otro.
/// `None` si no conviene (demasiadas rayas): se pinta continua.
fn trocear_con_patron(pts: &[P2], cerrado: bool, patron: &[f64], tol: f64) -> Option<Vec<Vec<P2>>> {
    let largo_patron: f64 = patron.iter().map(|x| x.abs()).sum();
    let mut p: Vec<P2> = pts.to_vec();
    if cerrado && p.first() != p.last() {
        if let Some(a) = p.first().copied() {
            p.push(a);
        }
    }
    let total: f64 = p
        .windows(2)
        .map(|w| match w {
            [a, b] => (b[0] - a[0]).hypot(b[1] - a[1]),
            _ => 0.0,
        })
        .sum();
    if !(largo_patron > tol) || !total.is_finite() || total / largo_patron > 4000.0 {
        return None;
    }
    // Menos de un patron: continua, como hace AutoCAD.
    if total < largo_patron {
        return None;
    }
    // El patron centrado: empieza y acaba con media primera raya.
    let primera = patron.first().copied().unwrap_or(0.0).abs();
    let resto = total - (total / largo_patron).floor() * largo_patron;
    let mut desde = (primera - resto) / 2.0;
    if desde < 0.0 {
        desde += largo_patron;
    }
    let mut r: Vec<Vec<P2>> = Vec::new();
    let mut k = 0usize; // elemento del patron
    let mut queda = patron.first().copied().unwrap_or(0.0).abs(); // de ese elemento
                                                                  // La recta empieza `desde` dentro del patron.
    let mut saltar = desde;
    while saltar > 0.0 {
        if queda > saltar {
            queda -= saltar;
            break;
        }
        saltar -= queda;
        k = (k + 1) % patron.len();
        queda = patron.get(k).copied().unwrap_or(0.0).abs();
        if queda == 0.0 && saltar <= 0.0 {
            break;
        }
    }
    let mut actual: Vec<P2> = Vec::new();
    let es_raya = |k: usize| patron.get(k).copied().unwrap_or(0.0) >= 0.0;
    if es_raya(k) {
        if let Some(a) = p.first() {
            actual.push(*a);
        }
    }
    for w in p.windows(2) {
        let [a, b] = w else { continue };
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        if !(l > 0.0) {
            continue;
        }
        let mut s = 0.0;
        loop {
            if queda > l - s {
                queda -= l - s;
                if es_raya(k) {
                    actual.push(*b);
                }
                break;
            }
            s += queda;
            let q = [a[0] + (b[0] - a[0]) * s / l, a[1] + (b[1] - a[1]) * s / l];
            if es_raya(k) {
                actual.push(q);
                actual.dedup();
                if !actual.is_empty() {
                    r.push(std::mem::take(&mut actual));
                }
            }
            k = (k + 1) % patron.len();
            queda = patron.get(k).copied().unwrap_or(0.0).abs();
            if es_raya(k) {
                actual.push(q);
                if queda == 0.0 {
                    // Un punto.
                    r.push(std::mem::take(&mut actual));
                    k = (k + 1) % patron.len();
                    queda = patron.get(k).copied().unwrap_or(0.0).abs();
                    if es_raya(k) {
                        actual.push(q);
                    }
                }
            }
            if r.len() > 20_000 {
                return None;
            }
        }
    }
    actual.dedup();
    if !actual.is_empty() {
        r.push(actual);
    }
    Some(r)
}

// --------------------------------------------------------- nivel de detalle

/// Quita puntos de una polilinea que se apartan menos de `tol` de la recta
/// (Douglas-Peucker sin recursion). Siempre deja el primero y el ultimo.
pub fn simplificar_puntos(p: &[P2], tol: f64) -> Vec<P2> {
    if p.len() <= 2 || !(tol > 0.0) {
        return p.to_vec();
    }
    let n = p.len();
    let mut guardar = vec![false; n];
    if let Some(g) = guardar.first_mut() {
        *g = true;
    }
    if let Some(g) = guardar.last_mut() {
        *g = true;
    }
    let mut pila = vec![(0usize, n - 1)];
    let tol2 = tol * tol;
    while let Some((i, j)) = pila.pop() {
        if j <= i + 1 {
            continue;
        }
        let (Some(a), Some(b)) = (p.get(i), p.get(j)) else {
            continue;
        };
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let mut peor = (0.0f64, i);
        for (k, q) in p.iter().enumerate().take(j).skip(i + 1) {
            let d2 = if l2 < 1e-300 {
                (q[0] - a[0]).powi(2) + (q[1] - a[1]).powi(2)
            } else {
                let c = (q[0] - a[0]) * dy - (q[1] - a[1]) * dx;
                c * c / l2
            };
            if d2 > peor.0 {
                peor = (d2, k);
            }
        }
        if peor.0 > tol2 {
            if let Some(g) = guardar.get_mut(peor.1) {
                *g = true;
            }
            pila.push((i, peor.1));
            pila.push((peor.1, j));
        }
    }
    p.iter()
        .zip(guardar)
        .filter_map(|(q, g)| if g { Some(*q) } else { None })
        .collect()
}

/// Como queda un trazo al simplificar.
enum Simple {
    Fuera,
    /// Los mismos puntos (y si va cerrado).
    Igual(bool),
    Nuevos(Vec<P2>, bool),
}

/// Las reglas de [`Teselado::simplificado`] para un trazo.
fn simplificar_trazo(t: &Trazo, relleno: bool, p: &[P2], tol: f64) -> Simple {
    let d = t.caja.diagonal();
    if !(d >= tol || t.clase != Clase::Trama) {
        return Simple::Fuera;
    }
    if d < tol && t.clase != Clase::Punto {
        let (a, b) = (t.caja.min, t.caja.max);
        // Nunca con mas puntos que el original.
        return if relleno && p.len() > 4 {
            Simple::Nuevos(vec![a, [b[0], a[1]], b, [a[0], b[1]]], relleno)
        } else if relleno || p.len() <= 2 {
            Simple::Igual(relleno)
        } else {
            Simple::Nuevos(vec![a, b], relleno)
        };
    }
    if relleno || p.len() <= 2 {
        if relleno && p.len() > 8 {
            let s = simplificar_puntos(p, tol);
            // Solo quita puntos: con los mismos, es el mismo.
            if s.len() >= 3 && s.len() < p.len() {
                return Simple::Nuevos(s, t.cerrado);
            }
        }
        return Simple::Igual(t.cerrado);
    }
    let s = simplificar_puntos(p, tol);
    if s.len() == p.len() {
        Simple::Igual(t.cerrado)
    } else {
        Simple::Nuevos(s, t.cerrado)
    }
}

/// Simplifica `trazos` a `tol` poniendo los puntos nuevos en `pts`. Con
/// `fuente`, sus puntos estan ahi y los que no cambian se copian; sin ella
/// estan en `pts` mismo y se comparten (los [`Niveles`]).
fn simplificar_trazos(
    trazos: &[Trazo],
    estilos: &[Estilo],
    fuente: Option<&[P2]>,
    pts: &mut Vec<P2>,
    tol: f64,
) -> Vec<Trazo> {
    let mut r = Vec::with_capacity(trazos.len());
    // Lo nuevo va aparte y se junta al final con lo justo (si se comparte,
    // `pts` es grande y crecer doblando costaria otro tanto).
    let base = pts.len();
    let mut nuevos: Vec<P2> = Vec::new();
    {
        let origen: &[P2] = fuente.unwrap_or(pts);
        for t in trazos {
            let relleno = estilos.get(t.estilo as usize).is_some_and(|e| e.relleno);
            let (ini, n) = (t.desde as usize, t.cuantos as usize);
            let suyos = origen.get(ini..ini + n).unwrap_or(&[]);
            match simplificar_trazo(t, relleno, suyos, tol) {
                Simple::Fuera => {}
                Simple::Igual(cerrado) if fuente.is_none() => r.push(Trazo { cerrado, ..*t }),
                Simple::Igual(cerrado) => {
                    let desde = (base + nuevos.len()) as u32;
                    nuevos.extend_from_slice(suyos);
                    r.push(Trazo {
                        desde,
                        cerrado,
                        ..*t
                    });
                }
                Simple::Nuevos(p, cerrado) => {
                    let desde = (base + nuevos.len()) as u32;
                    nuevos.extend_from_slice(&p);
                    r.push(Trazo {
                        desde,
                        cuantos: p.len() as u32,
                        cerrado,
                        ..*t
                    });
                }
            }
        }
    }
    pts.reserve_exact(nuevos.len());
    pts.extend_from_slice(&nuevos);
    r
}

impl Teselado {
    /// Una version mas ligera: polilineas simplificadas a `tol`. Lo que mide
    /// menos que `tol` no se quita (mil cosas pequenas juntas se ven, y
    /// quitarlas dejaba el plano vacio al alejarse o al moverlo): queda en
    /// la diagonal de su caja (dos puntos) o, si es un relleno, en su caja.
    /// Solo se van las rayas sueltas de las tramas, que de lejos son un tono.
    pub fn simplificado(&self, tol: f64) -> Teselado {
        let mut pts = Vec::new();
        let trazos = simplificar_trazos(
            &self.trazos,
            &self.estilos,
            Some(&self.puntos),
            &mut pts,
            tol,
        );
        self.con_trazos(trazos, std::sync::Arc::new(pts), tol)
    }

    /// Lo de un nivel mas ligero, con sus trazos y puntos.
    fn con_trazos(
        &self,
        trazos: Vec<Trazo>,
        puntos: std::sync::Arc<Vec<P2>>,
        tol: f64,
    ) -> Teselado {
        Teselado {
            trazos,
            puntos,
            estilos: self.estilos.clone(),
            textos: self
                .textos
                .iter()
                .filter(|t| t.alto >= tol)
                .cloned()
                .collect(),
            caja: self.caja,
            tolerancia: self.tolerancia.max(tol),
            sin_dibujar: self.sin_dibujar.clone(),
        }
    }

    /// Cuantos puntos tiene en total.
    pub fn puntos(&self) -> usize {
        self.trazos.iter().map(|t| t.cuantos as usize).sum()
    }

    /// Lo que se pinta en una vista: lo que toca `vista` y no es mas pequeno
    /// que lo que pide `detalle` (en pixeles, con `px_por_unidad`).
    pub fn visibles<'s>(
        &'s self,
        vista: &'s Caja,
        px_por_unidad: f64,
        detalle: &'s Detalle,
    ) -> impl Iterator<Item = &'s Trazo> + 's {
        self.trazos
            .iter()
            .filter(move |t| visible(t, vista, px_por_unidad, detalle))
    }

    /// Los textos que se pintan en una vista.
    pub fn textos_visibles<'s>(
        &'s self,
        vista: &'s Caja,
        px_por_unidad: f64,
        detalle: &'s Detalle,
    ) -> impl Iterator<Item = &'s TextoColocado> + 's {
        self.textos
            .iter()
            .filter(move |t| t.caja.toca(vista) && t.alto * px_por_unidad >= detalle.min_letras)
    }
}

/// Si un trazo se pinta en `vista` con ese detalle.
pub fn visible(t: &Trazo, vista: &Caja, px_por_unidad: f64, detalle: &Detalle) -> bool {
    if !t.caja.toca(vista) {
        return false;
    }
    // Los puntos de una trama (patrones de puntos) no tienen tamano: se
    // pintan quieto y con el primer nivel moviendose, no con los demas.
    if t.clase == Clase::Trama && t.cuantos == 1 {
        return detalle.min_tramas <= Detalle::QUIETO.min_tramas;
    }
    let px = t.caja.diagonal() * px_por_unidad;
    let min = match t.clase {
        Clase::Linea => detalle.min_lineas,
        Clase::Arco => detalle.min_arcos,
        Clase::Relleno => detalle.min_rellenos,
        Clase::Trama => detalle.min_tramas,
        Clase::Punto => 0.0,
    };
    px >= min
}

/// Lo que se pinta segun el tamano en pixeles de pantalla (como
/// `CalidadDelPlano` de Android): por debajo de esos tamanos se deja.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Detalle {
    pub min_lineas: f64,
    pub min_rellenos: f64,
    pub min_tramas: f64,
    pub min_arcos: f64,
    pub min_letras: f64,
}

impl Detalle {
    /// Quieto: todo, nitido.
    pub const QUIETO: Detalle = Detalle {
        min_lineas: 0.75,
        min_rellenos: 1.0,
        min_tramas: 2.0,
        min_arcos: 0.75,
        min_letras: 3.0,
    };
    /// Mientras se mueve, de 0 (casi todo) a 3 (lo minimo).
    pub const MOVIENDO: [Detalle; 4] = [
        Detalle::QUIETO,
        Detalle {
            min_lineas: 1.5,
            min_rellenos: 1.2,
            min_tramas: 4.0,
            min_arcos: 1.5,
            min_letras: 5.0,
        },
        Detalle {
            min_lineas: 2.5,
            min_rellenos: 2.0,
            min_tramas: 10.0,
            min_arcos: 2.5,
            min_letras: 8.0,
        },
        Detalle {
            min_lineas: 4.0,
            min_rellenos: 3.0,
            min_tramas: f64::MAX,
            min_arcos: 4.0,
            min_letras: 12.0,
        },
    ];

    /// El detalle de un nivel (quieto o moviendose).
    pub fn de(moviendose: bool, nivel: usize) -> Detalle {
        if moviendose {
            Detalle::MOVIENDO
                .get(nivel)
                .copied()
                .unwrap_or(Detalle::MOVIENDO[3])
        } else {
            Detalle::QUIETO
        }
    }
}

/// El teselado fino y versiones cada vez mas gruesas (tolerancia x4 cada
/// una), para pintar mientras se mueve sin recorrer todos los puntos.
#[derive(Debug, Clone)]
pub struct Niveles {
    /// `niveles[0]` es el fino.
    pub niveles: Vec<Teselado>,
}

impl Niveles {
    /// Hace `n` niveles (1 = solo el fino). Todos comparten un vector de
    /// puntos y los estilos: lo que no cambia de un nivel al siguiente (los
    /// rellenos pequenos, las rayas de dos puntos...) no se copia.
    pub fn nuevo(mut fino: Teselado, n: usize) -> Niveles {
        let mut pts: Vec<P2> = std::sync::Arc::try_unwrap(std::mem::take(&mut fino.puntos))
            .unwrap_or_else(|a| (*a).clone());
        let mut tol = fino.tolerancia;
        let mut niveles = vec![fino];
        for _ in 1..n.max(1) {
            tol *= 4.0;
            let Some(ultimo) = niveles.last() else { break };
            let trazos = simplificar_trazos(&ultimo.trazos, &ultimo.estilos, None, &mut pts, tol);
            let s = ultimo.con_trazos(trazos, Default::default(), tol);
            niveles.push(s);
        }
        let pts = std::sync::Arc::new(pts);
        for x in &mut niveles {
            x.puntos = pts.clone();
        }
        Niveles { niveles }
    }

    /// El nivel para pintar con `px_por_unidad` pixeles por unidad del plano:
    /// el mas grueso cuya tolerancia queda por debajo de medio pixel (de un
    /// pixel y medio mientras se mueve).
    pub fn para(&self, px_por_unidad: f64, moviendose: bool) -> &Teselado {
        let limite_px = if moviendose { 1.5 } else { 0.5 };
        let mut elegido = 0;
        for (i, t) in self.niveles.iter().enumerate() {
            if t.tolerancia * px_por_unidad <= limite_px {
                elegido = i;
            }
        }
        self.niveles
            .get(elegido)
            .or_else(|| self.niveles.first())
            .unwrap_or(&*VACIO)
    }
}

static VACIO: std::sync::LazyLock<Teselado> = std::sync::LazyLock::new(Teselado::default);

/// Los puntos (en el sistema del bloque) de una forma sin desplegar
/// bloques, para su caja. `tol` relativa al tamano.
pub(crate) fn puntos_de(f: &Forma, tol: f64) -> Vec<P2> {
    let id = Matriz::IDENTIDAD;
    let a2 = |p: &P3| [p[0], p[1]];
    match f {
        Forma::Linea { a, b } => vec![a2(a), a2(b)],
        Forma::Punto { p, .. } => vec![a2(p)],
        Forma::Circulo {
            centro,
            radio,
            normal,
        } => {
            if crate::geom::normal_z(*normal) {
                vec![
                    [centro[0] - radio, centro[1] - radio],
                    [centro[0] + radio, centro[1] + radio],
                ]
            } else {
                let t = ocs(*normal);
                arco(
                    [centro[0], centro[1]],
                    *radio,
                    0.0,
                    std::f64::consts::TAU,
                    radio * tol,
                )
                .into_iter()
                .map(|q| t.punto2([q[0], q[1], centro[2]]))
                .collect()
            }
        }
        Forma::Arco {
            centro,
            radio,
            inicio,
            fin,
            normal,
        } => {
            let t = ocs(*normal);
            arco([centro[0], centro[1]], *radio, *inicio, *fin, radio * tol)
                .into_iter()
                .map(|q| t.punto2([q[0], q[1], centro[2]]))
                .collect()
        }
        Forma::Elipse(fv) => {
            let Elipse {
                centro,
                eje,
                razon,
                inicio,
                fin,
                normal,
            } = &**fv;
            let r = (eje[0].powi(2) + eje[1].powi(2) + eje[2].powi(2)).sqrt();
            elipse(*centro, *eje, *normal, *razon, *inicio, *fin, r * tol)
                .iter()
                .map(a2)
                .collect()
        }
        Forma::Polilinea {
            tipo,
            vertices,
            cerrada,
            elevacion,
            normal,
            ..
        } => {
            if *tipo == TipoPolilinea::D3 {
                return vertices.iter().map(|v| a2(&v.p)).collect();
            }
            let t = ocs(*normal);
            let mut caja = Caja::VACIA;
            for v in vertices.iter() {
                caja.sumar([v.p[0], v.p[1]]);
            }
            let pts = if vertices.iter().any(|v| v.bulto != 0.0) {
                polilinea_bultos_rel(vertices, *cerrada, caja.diagonal() * tol, 0.0)
            } else {
                vertices.iter().map(|v| [v.p[0], v.p[1]]).collect()
            };
            let ancho = vertices
                .iter()
                .map(|v| v.ancho_ini.max(v.ancho_fin))
                .fold(0.0, f64::max)
                / 2.0;
            let mut r: Vec<P2> = pts
                .into_iter()
                .map(|q| t.punto2([q[0], q[1], *elevacion]))
                .collect();
            if ancho > 0.0 {
                let mut c = Caja::VACIA;
                for p in &r {
                    c.sumar(*p);
                }
                let c = c.agrandada(ancho);
                r = vec![c.min, c.max];
            }
            r
        }
        Forma::Malla { vertices, .. } => vertices.iter().map(a2).collect(),
        Forma::Spline(fv) => {
            let Spline {
                control, ajuste, ..
            } = &**fv;
            // El poligono de control envuelve la curva (pesos positivos).
            control.iter().chain(ajuste.iter()).map(a2).collect()
        }
        Forma::Solido(fv) => {
            let Solido { esquinas, normal } = &**fv;
            let t = ocs(*normal);
            esquinas.iter().map(|p| t.punto2(*p)).collect()
        }
        Forma::Cara3d(c) => c.esquinas.iter().map(a2).collect(),
        Forma::Lider { vertices, .. } => vertices.iter().map(a2).collect(),
        Forma::LiderM(l) => {
            let mut v: Vec<P2> = l.lineas.iter().flatten().map(a2).collect();
            if l.texto.is_some() {
                v.push(a2(&l.pos_texto));
            }
            v
        }
        Forma::Ventana(v) => vec![
            [v.centro[0] - v.ancho / 2.0, v.centro[1] - v.alto / 2.0],
            [v.centro[0] + v.ancho / 2.0, v.centro[1] + v.alto / 2.0],
        ],
        Forma::Imagen(fv) => {
            let Imagen {
                pos, u, v, tamano, ..
            } = &**fv;
            let q = |a: f64, b: f64| [pos[0] + u[0] * a + v[0] * b, pos[1] + u[1] * a + v[1] * b];
            vec![
                q(0.0, 0.0),
                q(tamano[0], 0.0),
                q(tamano[0], tamano[1]),
                q(0.0, tamano[1]),
            ]
        }
        Forma::Sombreado(s) => {
            let t = ocs(s.normal);
            let mut v = Vec::new();
            for c in &s.contornos {
                for b in &c.bordes {
                    let mut caja = Caja::VACIA;
                    let pts = borde(b, 0.0);
                    for p in &pts {
                        caja.sumar(*p);
                    }
                    let pts = if pts.len() > 64 {
                        borde(b, caja.diagonal() * tol)
                    } else {
                        pts
                    };
                    v.extend(pts.into_iter().map(|q| t.punto2([q[0], q[1], s.elevacion])));
                }
            }
            v
        }
        Forma::Texto(_) | Forma::TextoM(_) | Forma::Atributo(_) | Forma::DefAtributo(_) => {
            let mut p = Pintor {
                d: &DIBUJO_VACIO,
                o: &OPCIONES_CAJA,
                tol: 1.0,
                t: Teselado::default(),
                pts: Vec::new(),
                estilos: Vec::new(),
                estilo_ix: Default::default(),
                ultimo_estilo: None,
                puntos: 0,
                visitas: 0,
                avisado: false,
                abiertos: Default::default(),
                ix: IndiceBloques::nuevo(&DIBUJO_VACIO),
                curvas: Default::default(),
                grupo: 0,
                patron: None,
            };
            match f {
                Forma::Texto(t) => p.texto(t, 0, 0, &id),
                Forma::TextoM(t) => p.texto_m(t, 0, 0, &id),
                Forma::Atributo(a) if !a.invisible => p.texto(&a.texto, 0, 0, &id),
                _ => {}
            }
            p.t.textos
                .iter()
                .flat_map(|t| [t.caja.min, t.caja.max])
                .collect()
        }
        Forma::Insercion { .. }
        | Forma::Cota(_)
        | Forma::Rayo { .. }
        | Forma::LineaX { .. }
        | Forma::Desconocida { .. } => Vec::new(),
    }
}

static DIBUJO_VACIO: Dibujo = Dibujo {
    nombres_tipo_linea: Vec::new(),
    geo: None,
    puntos_cogo: Vec::new(),
    formato: Formato::Dwg,
    version: Version::R2018,
    cabecera: Cabecera {
        insunits: 0,
        lunits: 2,
        medicion: None,
        ext_min: None,
        ext_max: None,
        pext_min: None,
        pext_max: None,
        lim_min: [0.0, 0.0],
        lim_max: [0.0, 0.0],
        base: [0.0; 3],
        ltscale: 1.0,
        textsize: 1.0,
        dimscale: 1.0,
        dimasz: 0.18,
        angbase: 0.0,
        angdir: 0,
        pdmode: 0,
        pdsize: 0.0,
        codepage: String::new(),
        capa_actual: String::new(),
        tilemode: 1,
    },
    capas: Vec::new(),
    tipos_linea: Vec::new(),
    estilos_texto: Vec::new(),
    bloques: Vec::new(),
    presentaciones: Vec::new(),
    avisos: Vec::new(),
};

static OPCIONES_CAJA: OpcionesTeselado = OpcionesTeselado {
    tolerancia: 1.0,
    presentacion: None,
    capas_ocultas: true,
    rayar_patrones: false,
    max_puntos: usize::MAX,
    max_desplegadas: usize::MAX,
    max_profundidad: 0,
    alambre_3d: false,
    tolerancia_relativa: 0.0,
    tipos_de_linea: false,
    unir_trazos: false,
};

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas {
    use super::*;

    #[test]
    fn bulto_de_media_vuelta() {
        // Semicirculo de (0,0) a (2,0) con bulto 1: pasa por (1,-1).
        let mut r = vec![[0.0, 0.0]];
        tramo_bulto([0.0, 0.0], [2.0, 0.0], 1.0, 0.001, &mut r);
        let abajo = r
            .iter()
            .any(|p| (p[0] - 1.0).abs() < 0.01 && (p[1] + 1.0).abs() < 0.01);
        assert!(abajo, "{r:?}");
        assert_eq!(r.last(), Some(&[2.0, 0.0]));
    }

    #[test]
    fn simplifica_una_recta() {
        let p: Vec<P2> = (0..100).map(|i| [i as f64, 0.0]).collect();
        assert_eq!(simplificar_puntos(&p, 0.01), vec![[0.0, 0.0], [99.0, 0.0]]);
    }

    #[test]
    fn spline_anclada_pasa_por_los_extremos() {
        let ctrl = [
            [0.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [3.0, 2.0, 0.0],
            [4.0, 0.0, 0.0],
        ];
        let nudos = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let p = spline(3, &nudos, &ctrl, &[], &[], 0.01);
        assert_eq!(p.first(), Some(&[0.0, 0.0, 0.0]));
        assert_eq!(p.last(), Some(&[4.0, 0.0, 0.0]));
        assert!(p.len() > 8);
    }

    #[test]
    fn de_boor_seguido_da_lo_mismo_que_desde_el_principio() {
        let ctrl: Vec<P3> = (0..12)
            .map(|i| [i as f64, ((i * 7) % 5) as f64, 0.0])
            .collect();
        let pesos: Vec<f64> = (0..12).map(|i| 1.0 + (i % 3) as f64 * 0.5).collect();
        // Con nudos repetidos por medio.
        let nudos = [
            0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 3.0, 4.0, 5.0, 5.0, 5.0, 6.0, 6.0, 6.0, 6.0,
        ];
        let mut k = 3;
        for i in 0..=600 {
            let u = 6.0 * i as f64 / 600.0;
            let mut nuevo = 3;
            assert_eq!(
                de_boor_desde(3, &nudos, &ctrl, &pesos, u, &mut k),
                de_boor_desde(3, &nudos, &ctrl, &pesos, u, &mut nuevo),
                "{u}"
            );
            assert_eq!(k, nuevo);
        }
    }

    #[test]
    fn las_splines_de_un_bloque_se_trocean_una_vez_y_no_mas_gruesas() {
        let ctrl: Vec<P3> = (0..6)
            .map(|i| [i as f64 * 100.0, if i % 2 == 0 { 0.0 } else { 80.0 }, 0.0])
            .collect();
        let nudos = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
        let sp = Entidad::nueva(Forma::Spline(Box::new(Spline {
            grado: 3,
            nudos: nudos.clone(),
            control: ctrl.clone(),
            pesos: Vec::new(),
            ajuste: Vec::new(),
            cerrada: false,
            normal: Z,
        })));
        let ins = |x: f64, k: f64| {
            Entidad::nueva(Forma::Insercion(Box::new(Insercion {
                bloque: "S".into(),
                pos: [x, 0.0, 0.0],
                escala: [k, k, 1.0],
                giro: 0.0,
                normal: Z,
                columnas: 1,
                filas: 1,
                esp_columnas: 0.0,
                esp_filas: 0.0,
                atributos: Vec::new(),
            })))
        };
        let mut d = con(vec![ins(0.0, 1.0), ins(1000.0, 1.0), ins(2000.0, 1.05)]);
        d.bloques.push(Bloque {
            nombre: "S".into(),
            entidades: vec![sp],
            ..Default::default()
        });
        let o = OpcionesTeselado {
            tolerancia: 0.003,
            unir_trazos: false,
            ..Default::default()
        };
        let t = teselar(&d, &o);
        assert_eq!(t.trazos.len(), 3);
        let directo = spline(3, &nudos, &ctrl, &[], &[], 0.003);
        let (a, b) = (t.puntos_de(&t.trazos[0]), t.puntos_de(&t.trazos[1]));
        // Las dos iguales (la misma curva movida) y nunca mas gruesa.
        assert_eq!(a.len(), b.len());
        assert!(a
            .iter()
            .zip(b)
            .all(|(p, q)| p[0] + 1000.0 == q[0] && p[1] == q[1]));
        assert!(a.len() >= directo.len(), "{} {}", a.len(), directo.len());
        assert!(a.len() as f64 <= directo.len() as f64 * 1.2 + 2.0);
        // La de escala 1,05 cae en el mismo escalon: tambien la misma curva.
        assert_eq!(t.puntos_de(&t.trazos[2]).len(), a.len());
    }

    #[test]
    fn los_niveles_comparten_los_puntos_y_dan_lo_mismo_que_simplificar() {
        let mut v = Vec::new();
        for i in 0..40 {
            let x = i as f64;
            v.push(Entidad::nueva(Forma::Circulo {
                centro: [x * 3.0, 0.0, 0.0],
                radio: 0.2 + x * 0.1,
                normal: Z,
            }));
            v.push(Entidad::nueva(Forma::Linea {
                a: [x, 5.0, 0.0],
                b: [x + 0.01, 5.0, 0.0],
            }));
        }
        let fino = teselar(&con(v), &opciones());
        let niveles = Niveles::nuevo(fino.clone(), 4);
        let mut uno = fino.clone();
        let mut tol = fino.tolerancia;
        assert_eq!(niveles.niveles[0], fino);
        for k in 1..4 {
            tol *= 4.0;
            uno = uno.simplificado(tol);
            assert_eq!(niveles.niveles[k], uno, "nivel {k}");
            // Un solo vector de puntos para todos.
            assert!(std::sync::Arc::ptr_eq(
                &niveles.niveles[k].puntos,
                &niveles.niveles[0].puntos
            ));
        }
        assert!(niveles.niveles[3].puntos() < fino.puntos());
    }

    #[test]
    fn textos_planos() {
        assert_eq!(texto_plano("45%%d %%c10 %%p1"), "45° Ø10 ±1");
        assert_eq!(
            texto_plano_mtext("{\\fArial|b1;Hola}\\PMundo \\S1^2;"),
            "Hola\nMundo 1/2"
        );
    }

    fn opciones() -> OpcionesTeselado {
        OpcionesTeselado {
            tolerancia: 0.5,
            ..Default::default()
        }
    }

    fn con(entidades: Vec<Entidad>) -> Dibujo {
        let mut d = Dibujo::default();
        d.capas.push(Capa::cero());
        d.bloques.push(Bloque {
            nombre: "*Model_Space".into(),
            entidades,
            ..Default::default()
        });
        d
    }

    #[test]
    fn un_circulo_pequeno_sigue_redondo() {
        // Con la tolerancia del plano (0,5) un circulo de radio 0,1 saldria
        // con cuatro lados.
        let d = con(vec![Entidad::nueva(Forma::Circulo {
            centro: [0.0; 3],
            radio: 0.1,
            normal: Z,
        })]);
        let t = teselar(&d, &opciones());
        assert!(
            t.puntos_de(&t.trazos[0]).len() >= 32,
            "{}",
            t.puntos_de(&t.trazos[0]).len()
        );
        let mut o = opciones();
        o.tolerancia_relativa = 0.0;
        assert!(teselar(&d, &o).trazos[0].cuantos <= 5);
    }

    #[test]
    fn recta_de_largo_cero_es_un_punto_y_las_seguidas_se_unen() {
        let l = |a: [f64; 2], b: [f64; 2]| {
            Entidad::nueva(Forma::Linea {
                a: [a[0], a[1], 0.0],
                b: [b[0], b[1], 0.0],
            })
        };
        let d = con(vec![
            l([5.0, 5.0], [5.0, 5.0]),
            l([0.0, 0.0], [1.0, 0.0]),
            l([1.0, 0.0], [2.0, 1.0]),
            l([2.0, 1.0], [3.0, 1.0]),
            l([f64::NAN, 0.0], [1.0, 1.0]),
        ]);
        let t = teselar(&d, &opciones());
        assert_eq!(t.trazos.len(), 3);
        assert_eq!(t.trazos[0].clase, Clase::Punto);
        assert_eq!(t.puntos_de(&t.trazos[0]).len(), 1);
        assert_eq!(t.puntos_de(&t.trazos[1]).len(), 4);
        // La que traia un NaN queda en su punto bueno.
        assert_eq!(t.trazos[2].clase, Clase::Punto);
        let mut o = opciones();
        o.unir_trazos = false;
        assert_eq!(teselar(&d, &o).trazos.len(), 5);
    }

    fn area(p: &[P2]) -> f64 {
        let mut a = 0.0;
        for i in 0..p.len() {
            let (q, r) = (p[i], p[(i + 1) % p.len()]);
            a += q[0] * r[1] - r[0] * q[1];
        }
        a.abs() / 2.0
    }

    #[test]
    fn polilinea_ancha_en_inglete_sin_huecos_y_con_flecha() {
        let v = |x: f64, y: f64, a: f64, b: f64| Vertice {
            p: [x, y, 0.0],
            ancho_ini: a,
            ancho_fin: b,
            ..Default::default()
        };
        // Una L de ancho 2: dos trapecios que comparten el inglete.
        let d = con(vec![Entidad::nueva(Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vec![
                v(0.0, 0.0, 2.0, 2.0),
                v(10.0, 0.0, 2.0, 2.0),
                v(10.0, 10.0, 2.0, 2.0),
            ]
            .into(),
            cerrada: false,
            elevacion: 0.0,
            ancho_constante: 0.0,
            normal: Z,
        })]);
        let t = teselar(&d, &opciones());
        assert_eq!(t.trazos.len(), 2);
        assert!(t
            .recorrer()
            .all(|(x, e, _)| e.relleno && x.clase == Clase::Relleno));
        // El area de la L entera: 2 x (10 x 2) (los ingletes se compensan).
        let total: f64 = t.recorrer().map(|(_, _, p)| area(p)).sum();
        assert!((total - 40.0).abs() < 1e-9, "{total}");
        // Comparten el lado del inglete: (9, 1) y (11, -1).
        for q in [[9.0, 1.0], [11.0, -1.0]] {
            assert!(t.recorrer().all(|(_, _, p)| p
                .iter()
                .any(|p| (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9)));
        }
        assert_ne!(t.trazos[0].grupo, t.trazos[1].grupo);
        // Una flecha: de ancho 0 a 3 y despues un palo sin ancho.
        let d = con(vec![Entidad::nueva(Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vec![
                v(0.0, 0.0, 0.0, 3.0),
                v(6.0, 0.0, 0.0, 0.0),
                v(20.0, 0.0, 0.0, 0.0),
            ]
            .into(),
            cerrada: false,
            elevacion: 0.0,
            ancho_constante: 0.0,
            normal: Z,
        })]);
        let t = teselar(&d, &opciones());
        assert_eq!(t.trazos.len(), 2);
        assert!(t.estilo_de(&t.trazos[0]).relleno);
        assert!((area(t.puntos_de(&t.trazos[0])) - 9.0).abs() < 1e-9);
        assert!(!t.estilo_de(&t.trazos[1]).relleno);
    }

    #[test]
    fn dona_rellena_sin_agujero_en_el_medio() {
        // Dos medios arcos de radio 1 y ancho 2: un disco de radio 2.
        let v = |x: f64| Vertice {
            p: [x, 0.0, 0.0],
            bulto: 1.0,
            ancho_ini: 2.0,
            ancho_fin: 2.0,
        };
        let d = con(vec![Entidad::nueva(Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: vec![v(-1.0), v(1.0)].into(),
            cerrada: true,
            elevacion: 0.0,
            ancho_constante: 0.0,
            normal: Z,
        })]);
        let mut o = opciones();
        o.tolerancia = 0.001;
        let t = teselar(&d, &o);
        assert_eq!(t.trazos.len(), 2);
        let total: f64 = t.recorrer().map(|(_, _, p)| area(p)).sum();
        let disco = std::f64::consts::PI * 4.0;
        assert!((total - disco).abs() / disco < 0.01, "{total}");
    }

    #[test]
    fn tipo_de_linea_a_rayas() {
        let mut d = con(vec![Entidad::nueva(Forma::Linea {
            a: [0.0; 3],
            b: [100.0, 0.0, 0.0],
        })]);
        d.tipos_linea.push(TipoLinea {
            nombre: "DASHED".into(),
            largo: 15.0,
            trazos: vec![10.0, -5.0],
            ..Default::default()
        });
        d.bloques[0].entidades[0].tipo_linea = d.ref_tipo_linea("dashed");
        let mut o = opciones();
        // Sin pedirlo, continua.
        assert_eq!(teselar(&d, &o).trazos.len(), 1);
        o.tipos_de_linea = true;
        let t = teselar(&d, &o);
        // 100 = 6 patrones y 10 de resto: siete rayas, las de las puntas iguales.
        assert_eq!(
            t.trazos.len(),
            7,
            "{:?}",
            t.recorrer().map(|(_, _, p)| p.to_vec()).collect::<Vec<_>>()
        );
        let l = |x: &Trazo| t.puntos_de(x)[1][0] - t.puntos_de(x)[0][0];
        assert!((l(&t.trazos[0]) - l(&t.trazos[6])).abs() < 1e-9);
        let pintado: f64 = t.trazos.iter().map(l).sum();
        assert!((pintado - 70.0).abs() < 1e-9, "{pintado}");
        assert_eq!(t.puntos_de(&t.trazos[0])[0], [0.0, 0.0]);
        assert_eq!(t.puntos_de(&t.trazos[6])[1], [100.0, 0.0]);
        // Con puntos: «raya punto».
        d.tipos_linea[0].trazos = vec![10.0, -2.5, 0.0, -2.5];
        let t = teselar(&d, &o);
        assert!(t.trazos.iter().any(|x| x.clase == Clase::Punto));
    }
}
