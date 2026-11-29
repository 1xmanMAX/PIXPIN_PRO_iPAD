//! **Las teselas del mapa, en cuentas** (Android 0.256+, `planos/satelite/`;
//! el usuario: «ver cada coordenada con la vista del satelite de fondo»).
//!
//! Las fotos de satelite vienen en teselas de 256 × 256 de la rejilla de
//! siempre de la web (WebMercator, EPSG:3857, la `y` hacia abajo desde los
//! 85° norte). El plano va en UTM: cada tesela se reproyecta por sus
//! esquinas (tesela → latitud y longitud WGS84 → este y norte del sistema
//! del plano) y se pinta estirada entre ellas (una malla de 8 × 8 cuando la
//! tesela es tan grande que la curvatura se notaria). Asi encaja al metro
//! con el dibujo.
//!
//! Aqui: que teselas caen en una vista y a que nivel ([`plan`]), la malla
//! de cada una ([`malla`]), si unas coordenadas parecen UTM o son locales
//! ([`parece_utm`]), la fuente (Esri World Imagery, con su atribucion) y la
//! cache en disco con tope ([`CacheDeTeselas`]).

use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use super::sistema::{Datum, Sistema};

/// Los pixeles del lado de una tesela.
pub const LADO: u32 = 256;
/// El nivel mas fino que se pide (mas cerca, se estira: el sobremuestreo).
pub const ZOOM_MAXIMO: u32 = 19;
/// Las teselas que caben a la vez en una vista (si salen mas, un nivel menos).
pub const MAX_TESELAS: usize = 64;
/// Metros por pixel en el ecuador en el nivel 0 (2πR / 256).
pub const RESOLUCION_0: f64 = 2.0 * PI * 6378137.0 / LADO as f64;
/// Hasta donde llega la rejilla de la web (±85,0511°).
pub const LATITUD_MAXIMA: f64 = 85.051_128_779_806_59;

/// Una tesela de la rejilla: nivel, columna y fila (la 0, arriba).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tesela {
    pub z: u32,
    pub x: u32,
    pub y: u32,
}

impl Tesela {
    /// `z/x/y`.
    pub fn clave(&self) -> String {
        format!("{}/{}/{}", self.z, self.x, self.y)
    }

    /// La de un nivel menos que la contiene.
    pub fn padre(&self) -> Option<Tesela> {
        (self.z > 0).then(|| Tesela {
            z: self.z - 1,
            x: self.x >> 1,
            y: self.y >> 1,
        })
    }
}

/// Cuantos niveles se sube como mucho para estirar una tesela mas gruesa
/// donde falta la suya (a 256 px, 7 niveles dejan 2 px de la de arriba).
pub const SUBIDA_MAXIMA: u32 = 7;

/// **El recorte de arriba** para `t`: el primer antepasado (de uno a
/// [`SUBIDA_MAXIMA`] niveles mas arriba) cuya imagen `esta`, con el trozo
/// de ella que cubre `t` (`[x, y, ancho, alto]`, en fracciones de su lado).
/// Estirado, da foto borrosa en vez de un hueco: mientras llega la suya o
/// donde la fuente no la tiene a ese nivel.
pub fn recorte_de_arriba(t: &Tesela, esta: impl Fn(&Tesela) -> bool) -> Option<(Tesela, [f32; 4])> {
    let mut a = t.padre();
    let mut d = 1;
    while let Some(p) = a
        && d <= SUBIDA_MAXIMA
    {
        if esta(&p) {
            let lado = 1.0 / (1u32 << d) as f32;
            let ox = (t.x - (p.x << d)) as f32 * lado;
            let oy = (t.y - (p.y << d)) as f32 * lado;
            return Some((p, [ox, oy, lado, lado]));
        }
        a = p.padre();
        d += 1;
    }
    None
}

/// El primer antepasado de `t` (de uno a [`SUBIDA_MAXIMA`] niveles mas
/// arriba) que no se sabe `vacia`, para pedirlo cuando la fuente no tiene
/// `t`; `None` si alguno ya `esta` (su recorte basta) o se acaban los
/// niveles.
pub fn antepasado_que_pedir(
    t: &Tesela,
    esta: impl Fn(&Tesela) -> bool,
    vacia: impl Fn(&Tesela) -> bool,
) -> Option<Tesela> {
    let mut a = t.padre();
    let mut d = 1;
    while let Some(p) = a
        && d <= SUBIDA_MAXIMA
    {
        if esta(&p) {
            return None;
        }
        if !vacia(&p) {
            return Some(p);
        }
        a = p.padre();
        d += 1;
    }
    None
}

/// **Lo que hay que pedir** para las `teselas` de una vista, en su orden
/// (las del centro primero) y sin repetir: las que faltan (ni `esta`n, ni
/// son `vacia`s, ni hay que `saltar`las: ya pedidas o que fallaron hace
/// poco) y, por cada una que la fuente no tiene a ese nivel (Esri contesta
/// 404 con `blankTile=false`), el primer antepasado que pueda tenerla
/// ([`antepasado_que_pedir`]), para estirar su trozo
/// ([`recorte_de_arriba`]) y que al acercarse siga habiendo foto de guia.
pub fn que_pedir(
    teselas: &[Tesela],
    esta: impl Fn(&Tesela) -> bool,
    vacia: impl Fn(&Tesela) -> bool,
    saltar: impl Fn(&Tesela) -> bool,
) -> Vec<Tesela> {
    let mut cola: Vec<Tesela> = Vec::new();
    let mut poner = |t: Tesela| {
        if !esta(&t) && !vacia(&t) && !saltar(&t) && !cola.contains(&t) {
            cola.push(t);
        }
    };
    for t in teselas {
        poner(*t);
    }
    for t in teselas {
        if vacia(t)
            && let Some(a) = antepasado_que_pedir(t, &esta, &vacia)
        {
            poner(a);
        }
    }
    cola
}

/// Lo que se pide para una vista: el nivel, las teselas (las del centro
/// primero) y si se estira el nivel maximo.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub z: u32,
    pub teselas: Vec<Tesela>,
    pub sobremuestreo: bool,
}

fn n(z: u32) -> f64 {
    (1u64 << z) as f64
}

/// La longitud del borde izquierdo de la columna `x` (o de una fraccion).
pub fn lon(x: f64, z: u32) -> f64 {
    x / n(z) * 360.0 - 180.0
}

/// La latitud del borde de arriba de la fila `y` (o de una fraccion).
pub fn lat(y: f64, z: u32) -> f64 {
    (PI * (1.0 - 2.0 * y / n(z))).sinh().atan().to_degrees()
}

/// La columna (con decimales) de una longitud.
pub fn x(lon: f64, z: u32) -> f64 {
    (lon + 180.0) / 360.0 * n(z)
}

/// La fila (con decimales) de una latitud.
pub fn y(lat: f64, z: u32) -> f64 {
    let r = lat.clamp(-LATITUD_MAXIMA, LATITUD_MAXIMA).to_radians();
    (1.0 - (r.tan() + 1.0 / r.cos()).ln() / PI) / 2.0 * n(z)
}

/// **El nivel para una escala**: con `metros_por_pixel` en la pantalla a la
/// latitud `lat`, el nivel en que un pixel de la tesela ocupa entre uno y
/// dos de la pantalla. Mas alla de `maximo` se queda en el (y se estira).
pub fn zoom_para(metros_por_pixel: f64, lat: f64, maximo: u32) -> u32 {
    let r = RESOLUCION_0
        * lat
            .clamp(-LATITUD_MAXIMA, LATITUD_MAXIMA)
            .to_radians()
            .cos()
        / metros_por_pixel;
    if !r.is_finite() || r <= 0.0 {
        return 0;
    }
    (r.log2().floor().max(0.0) as u32).min(maximo)
}

/// Si con `metros_por_pixel` se pide mas detalle del que da `maximo`.
pub fn sobremuestreo(metros_por_pixel: f64, lat: f64, maximo: u32) -> bool {
    let r = RESOLUCION_0 * lat.to_radians().cos() / metros_por_pixel;
    r.is_finite() && r.log2() >= f64::from(maximo + 1)
}

/// **Las teselas de una vista** de `ancho` × `alto` pixeles; `a_geo` da la
/// latitud y longitud de un pixel. Se miran 7 × 7 sitios de la pantalla
/// (la rejilla de la web no va paralela a la UTM). Si salen mas de
/// `max_teselas`, un nivel menos. Las del centro primero.
pub fn plan(
    ancho: u32,
    alto: u32,
    metros_por_pixel: f64,
    a_geo: &dyn Fn(f64, f64) -> Option<[f64; 2]>,
    maximo: u32,
    max_teselas: usize,
) -> Option<Plan> {
    if ancho == 0 || alto == 0 || metros_por_pixel.is_nan() || metros_por_pixel <= 0.0 {
        return None;
    }
    let pasos = 6;
    let mut geo = Vec::new();
    for i in 0..=pasos {
        for j in 0..=pasos {
            let Some(g) = a_geo(
                f64::from(ancho) * f64::from(i) / f64::from(pasos),
                f64::from(alto) * f64::from(j) / f64::from(pasos),
            ) else {
                continue;
            };
            if g[0].is_finite() && g[1].is_finite() && (-90.0..=90.0).contains(&g[0]) {
                geo.push(g);
            }
        }
    }
    if geo.is_empty() {
        return None;
    }
    let centro = a_geo(f64::from(ancho) / 2.0, f64::from(alto) / 2.0)
        .filter(|g| g.iter().all(|v| v.is_finite()))
        .unwrap_or(geo[geo.len() / 2]);
    let mut z = zoom_para(metros_por_pixel, centro[0], maximo);
    loop {
        let lado = (1u64 << z) as f64;
        let cl = |v: f64| v.floor().clamp(0.0, lado - 1.0) as u32;
        let xs: Vec<f64> = geo.iter().map(|g| x(g[1], z)).collect();
        let ys: Vec<f64> = geo.iter().map(|g| y(g[0], z)).collect();
        let mn = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let mx = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        let (x0, x1, y0, y1) = (cl(mn(&xs)), cl(mx(&xs)), cl(mn(&ys)), cl(mx(&ys)));
        let cuantas = (x1 - x0 + 1) as usize * (y1 - y0 + 1) as usize;
        if cuantas > max_teselas && z > 0 {
            z -= 1;
            continue;
        }
        let (cx, cy) = (x(centro[1], z), y(centro[0], z));
        let mut lista = Vec::with_capacity(cuantas);
        for tx in x0..=x1 {
            for ty in y0..=y1 {
                lista.push(Tesela { z, x: tx, y: ty });
            }
        }
        let d = |t: &Tesela| (f64::from(t.x) + 0.5 - cx).hypot(f64::from(t.y) + 0.5 - cy);
        lista.sort_by(|a, b| d(a).total_cmp(&d(b)));
        return Some(Plan {
            z,
            teselas: lista,
            sobremuestreo: sobremuestreo(metros_por_pixel, centro[0], maximo),
        });
    }
}

/// En cuantos trozos por lado se parte una tesela para que la curvatura no
/// se note: del nivel 10 en adelante (menos de 40 km), ninguno.
pub fn divisiones(z: u32) -> usize {
    if z >= 10 { 1 } else { 8 }
}

/// **La malla de una tesela** en coordenadas del plano: `(n+1)²` puntos
/// (x, y) por filas, desde arriba a la izquierda; `a_plano` pasa de latitud
/// y longitud al plano. `None` si alguna esquina no se puede pasar.
pub fn malla(
    t: &Tesela,
    n: usize,
    a_plano: &dyn Fn(f64, f64) -> Option<[f64; 2]>,
) -> Option<Vec<[f64; 2]>> {
    let mut r = Vec::with_capacity((n + 1) * (n + 1));
    for j in 0..=n {
        let la = lat(f64::from(t.y) + j as f64 / n as f64, t.z);
        for i in 0..=n {
            let p = a_plano(la, lon(f64::from(t.x) + i as f64 / n as f64, t.z))?;
            if !p[0].is_finite() || !p[1].is_finite() {
                return None;
            }
            r.push(p);
        }
    }
    Some(r)
}

/// **¿Son UTM?** Un este de UTM va de unos 100 000 a 900 000 m y un norte,
/// en el sur, de 1 000 000 a 10 000 000 m; en el norte, de 0 a 9 400 000.
/// Unas coordenadas locales (un levantamiento con su origen en 1000, 5000)
/// caen fuera: no se pueden poner en el mapa.
pub fn parece_utm(este: f64, norte: f64, sur: bool) -> bool {
    if !este.is_finite() || !norte.is_finite() || !(100_000.0..=900_000.0).contains(&este) {
        return false;
    }
    if sur {
        (1_000_000.0..=10_000_000.0).contains(&norte)
    } else {
        (0.0..=9_400_000.0).contains(&norte)
    }
}

/// El sistema de partida si el plano no trae el suyo: UTM 19S en WGS84.
pub const SISTEMA_POR_DEFECTO: Sistema = Sistema {
    datum: Datum::Wgs84,
    zona: 19,
    sur: true,
};

/// Por que no se puede poner el fondo con estas coordenadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Locales,
    SinSistema,
}

/// Si el centro (`este`, `norte`, en metros) de lo dibujado se puede poner
/// en el mapa con `s`: `None` si si; si no, por que.
pub fn motivo(este: f64, norte: f64, s: Option<&Sistema>) -> Option<Motivo> {
    match s {
        None => Some(Motivo::SinSistema),
        Some(s) if !parece_utm(este, norte, s.sur) => Some(Motivo::Locales),
        Some(_) => None,
    }
}

// ------------------------------------------------------------ las afines

/// Lo que se monta una celda sobre la de al lado, en pixeles de la
/// pantalla: tapa el borde suavizado de la vecina (sin rendijas).
pub const SOLAPE: f32 = 0.75;
/// Lo que puede torcerse una celda (en pixeles) antes de partirla en cuatro.
pub const TORCIDO: f32 = 0.35;
/// Las veces que se parte una celda como mucho (64 trozos).
pub const PARTICIONES: u32 = 3;

/// **Un trozo de imagen estirado por una afin** (lo que pinta Direct2D, que
/// no tiene mallas): `fuente`, en pixeles de la imagen (x, y, ancho, alto),
/// cae en el paralelogramo de esquinas `esquinas` (arriba a la izquierda,
/// arriba a la derecha y abajo a la izquierda, en la pantalla).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Afin {
    pub fuente: [f32; 4],
    pub esquinas: [[f32; 2]; 3],
}

/// **Una celda de la malla en afines, sin rendijas ni cuñas.** Con una
/// afin solo se ponen tres esquinas: la cuarta cae donde quiera y, entre
/// celdas vecinas, abre una cuña (la UTM no deja la tesela en
/// paralelogramo). Aqui:
///
/// - si la celda se tuerce mas de [`TORCIDO`] pixeles, se parte en cuatro
///   (por sus puntos medios, hasta [`PARTICIONES`] veces);
/// - cada trozo va con la afin que mejor encaja sus cuatro esquinas (el
///   error, repartido entre las cuatro);
/// - y crece [`SOLAPE`] pixeles por cada lado, **con su imagen** (la
///   fuente crece lo mismo, hasta el borde de la imagen de `lado`), para
///   tapar el borde suavizado de la vecina sin estirar la foto.
///
/// `fuente`, en pixeles de la imagen; `esquinas`: arriba a la izquierda,
/// arriba a la derecha, abajo a la derecha y abajo a la izquierda, en la
/// pantalla.
pub fn afines(fuente: [f32; 4], esquinas: [[f32; 2]; 4], lado: [f32; 2]) -> Vec<Afin> {
    let mut v = Vec::new();
    partir(fuente, esquinas, lado, 0, &mut v);
    v
}

fn partir(f: [f32; 4], q: [[f32; 2]; 4], lado: [f32; 2], hondo: u32, v: &mut Vec<Afin>) {
    let [p00, p10, p11, p01] = q;
    if q.iter().flatten().any(|c| !c.is_finite()) || f[2] <= 0.0 || f[3] <= 0.0 {
        return;
    }
    // Lo que se aparta de un paralelogramo (la cuarta esquina).
    let torcido = [
        p00[0] - p10[0] - p01[0] + p11[0],
        p00[1] - p10[1] - p01[1] + p11[1],
    ];
    if torcido[0].hypot(torcido[1]) > TORCIDO && hondo < PARTICIONES {
        let medio = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let (arriba, abajo) = (medio(p00, p10), medio(p01, p11));
        let (izq, der) = (medio(p00, p01), medio(p10, p11));
        let centro = medio(arriba, abajo);
        let (w, h) = (f[2] / 2.0, f[3] / 2.0);
        for (fx, fy, c) in [
            (f[0], f[1], [p00, arriba, centro, izq]),
            (f[0] + w, f[1], [arriba, p10, der, centro]),
            (f[0] + w, f[1] + h, [centro, der, p11, abajo]),
            (f[0], f[1] + h, [izq, centro, abajo, p01]),
        ] {
            partir([fx, fy, w, h], c, lado, hondo + 1, v);
        }
        return;
    }
    // La afin que mejor encaja las cuatro (minimos cuadrados).
    let o = [
        (3.0 * p00[0] + p10[0] + p01[0] - p11[0]) / 4.0,
        (3.0 * p00[1] + p10[1] + p01[1] - p11[1]) / 4.0,
    ];
    let u = [
        (p10[0] - p00[0] + p11[0] - p01[0]) / 2.0,
        (p10[1] - p00[1] + p11[1] - p01[1]) / 2.0,
    ];
    let w = [
        (p01[0] - p00[0] + p11[0] - p10[0]) / 2.0,
        (p01[1] - p00[1] + p11[1] - p10[1]) / 2.0,
    ];
    let (lu, lw) = (u[0].hypot(u[1]), w[0].hypot(w[1]));
    if lu <= 1e-4 || lw <= 1e-4 {
        return;
    }
    // El solape, en fraccion de la celda, y la fuente que crece con el.
    let (du, dw) = ((SOLAPE / lu).min(0.25), (SOLAPE / lw).min(0.25));
    let x0 = (f[0] - du * f[2]).max(0.0).min(f[0]);
    let x1 = (f[0] + f[2] * (1.0 + du)).min(lado[0]).max(f[0] + f[2]);
    let y0 = (f[1] - dw * f[3]).max(0.0).min(f[1]);
    let y1 = (f[1] + f[3] * (1.0 + dw)).min(lado[1]).max(f[1] + f[3]);
    // Donde la imagen se acaba (el borde de la tesela) el trozo crece igual
    // y la foto se estira menos de un pixel: si no, la rendija seguiria.
    let p = |s: f32, t: f32| [o[0] + s * u[0] + t * w[0], o[1] + s * u[1] + t * w[1]];
    v.push(Afin {
        fuente: [x0, y0, x1 - x0, y1 - y0],
        esquinas: [p(-du, -dw), p(1.0 + du, -dw), p(-du, 1.0 + dw)],
    });
}

// ------------------------------------------------------------ la fuente

/// **Esri World Imagery**: las fotos de satelite del mundo de Esri, en la
/// rejilla de la web (`tile/{z}/{y}/{x}`, la fila antes que la columna).
pub mod esri {
    use super::Tesela;

    /// El nombre de la fuente.
    pub const ID: &str = "esri-world-imagery";
    /// Su carpeta en la cache. Con `-v2` desde que se pide con
    /// `blankTile=false`: lo de antes puede ser la imagen de relleno «Map data
    /// not yet available», y asi no se vuelve a usar.
    pub const EN_DISCO: &str = "esri-world-imagery-v2";
    /// La atribucion que pide su servicio (`copyrightText`) con el «Powered
    /// by Esri» de sus normas; se enseña siempre mientras se ve el fondo.
    pub const ATRIBUCION: &str =
        "Powered by Esri · Source: Esri, Vantor, Earthstar Geographics, and the GIS User Community";
    /// Esri tiene z20 en muchas ciudades (y hasta z23 en algunas). Donde
    /// no hay, `blankTile=false` hace que conteste 404 en vez de la imagen
    /// «Map data not yet available», y la capa estira la del nivel de arriba
    /// (`super::que_pedir`).
    pub const ZOOM_MAXIMO: u32 = 20;

    pub fn url(t: &Tesela) -> String {
        format!(
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{}/{}/{}?blankTile=false",
            t.z, t.y, t.x
        )
    }
}

// ------------------------------------------------------------ la cache

/// **Las teselas guardadas en el disco**: una por archivo, con un tope de
/// tamaño (200 MB de partida). Al pasarse se borran las que hace mas que no
/// se usan (LRU): leer una la pone la ultima. El indice se arma la primera
/// vez con la fecha de cada archivo. No es de varios hilos: quien la
/// comparta la mete en un `Mutex`.
pub struct CacheDeTeselas {
    pub carpeta: PathBuf,
    pub tope: u64,
    /// Clave → (bytes, orden de uso).
    indice: HashMap<String, (u64, u64)>,
    reloj: u64,
    total: u64,
    cargado: bool,
}

/// El tope de partida: 200 MB.
pub const TOPE: u64 = 200 * 1024 * 1024;

impl CacheDeTeselas {
    pub fn nueva(carpeta: PathBuf, tope: u64) -> CacheDeTeselas {
        CacheDeTeselas {
            carpeta,
            tope,
            indice: HashMap::new(),
            reloj: 0,
            total: 0,
            cargado: false,
        }
    }

    /// Lo guardado ahora (bytes).
    pub fn ocupado(&mut self) -> u64 {
        self.cargar();
        self.total
    }

    pub fn cuantas(&mut self) -> usize {
        self.cargar();
        self.indice.len()
    }

    /// Si una clave vale (`fuente/z/x/y`: letras, cifras, guiones y barras).
    pub fn clave_valida(clave: &str) -> bool {
        !clave.is_empty()
            && !clave.contains("..")
            && !clave.starts_with('/')
            && clave
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_'))
    }

    /// El archivo de una clave.
    pub fn archivo(&self, clave: &str) -> Option<PathBuf> {
        Self::clave_valida(clave).then(|| {
            let mut p = self.carpeta.clone();
            for trozo in clave.split('/') {
                p.push(trozo);
            }
            p.set_extension("img");
            p
        })
    }

    fn tocar(&mut self, clave: &str, bytes: u64) {
        self.reloj += 1;
        if let Some((b, _)) = self.indice.insert(clave.to_string(), (bytes, self.reloj)) {
            self.total -= b;
        }
        self.total += bytes;
    }

    /// Los bytes de `clave`, si estan (y la pone la ultima).
    pub fn leer(&mut self, clave: &str) -> Option<Vec<u8>> {
        self.cargar();
        let f = self.archivo(clave)?;
        match std::fs::read(&f) {
            Ok(b) => {
                self.tocar(clave, b.len() as u64);
                Some(b)
            }
            Err(_) => {
                if let Some((b, _)) = self.indice.remove(clave) {
                    self.total -= b;
                }
                None
            }
        }
    }

    /// Guarda `bytes` en `clave` (por un `.tmp`, para no dejar una a
    /// medias) y recorta si se pasa del tope. Devuelve donde quedo.
    pub fn guardar(&mut self, clave: &str, bytes: &[u8]) -> Option<PathBuf> {
        self.cargar();
        if bytes.len() as u64 > self.tope {
            return None;
        }
        let f = self.archivo(clave)?;
        std::fs::create_dir_all(f.parent()?).ok()?;
        let tmp = f.with_extension("img.tmp");
        if std::fs::write(&tmp, bytes).is_err() || std::fs::rename(&tmp, &f).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
        self.tocar(clave, bytes.len() as u64);
        self.recortar();
        Some(f)
    }

    /// Todo fuera.
    pub fn vaciar(&mut self) {
        let _ = std::fs::remove_dir_all(&self.carpeta);
        self.indice.clear();
        self.total = 0;
    }

    fn recortar(&mut self) {
        if self.total <= self.tope {
            return;
        }
        let mut orden: Vec<(String, u64, u64)> = self
            .indice
            .iter()
            .map(|(k, (b, u))| (k.clone(), *b, *u))
            .collect();
        orden.sort_by_key(|x| x.2);
        for (k, b, _) in orden {
            if self.total <= self.tope {
                break;
            }
            if let Some(f) = self.archivo(&k) {
                let _ = std::fs::remove_file(f);
            }
            self.indice.remove(&k);
            self.total -= b;
        }
    }

    fn cargar(&mut self) {
        if self.cargado {
            return;
        }
        self.cargado = true;
        let mut archivos = Vec::new();
        recorrer(&self.carpeta, &self.carpeta, &mut archivos);
        archivos.sort_by_key(|a| a.2);
        for (clave, bytes, _) in archivos {
            self.tocar(&clave, bytes);
        }
        self.recortar();
    }
}

/// Los `.img` de `dir` (clave, bytes, fecha); las `.tmp` de una escritura
/// cortada, fuera.
fn recorrer(base: &Path, dir: &Path, salida: &mut Vec<(String, u64, std::time::SystemTime)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            recorrer(base, &p, salida);
        } else if p.extension().is_some_and(|x| x == "tmp") {
            let _ = std::fs::remove_file(&p);
        } else if p.extension().is_some_and(|x| x == "img")
            && let Ok(rel) = p.with_extension("").strip_prefix(base)
        {
            let clave = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let fecha = m.modified().unwrap_or(std::time::UNIX_EPOCH);
            salida.push((clave, m.len(), fecha));
        }
    }
}

#[cfg(test)]
mod pruebas {
    //! `TeselasDelMapaTest.kt` y `CacheDeTeselasTest.kt`. El sitio de
    //! prueba es la Plaza de Armas de Santiago (de los mapas publicos).
    use super::*;

    fn lat_plaza() -> f64 {
        -(33.0 + 26.0 / 60.0 + 16.0 / 3600.0)
    }
    fn lon_plaza() -> f64 {
        -(70.0 + 39.0 / 60.0 + 2.0 / 3600.0)
    }
    fn plaza() -> [f64; 2] {
        SISTEMA_POR_DEFECTO.de_geograficas(lat_plaza(), lon_plaza())
    }

    #[test]
    fn la_plaza_de_armas_en_utm_19s() {
        let p = plaza();
        assert!((345_000.0..=348_500.0).contains(&p[0]), "{p:?}");
        assert!((6_298_000.0..=6_301_000.0).contains(&p[1]), "{p:?}");
        let g = SISTEMA_POR_DEFECTO.a_geograficas(p[0], p[1]);
        assert!((g[0] - lat_plaza()).abs() < 1e-8 && (g[1] - lon_plaza()).abs() < 1e-8);
        assert!(parece_utm(p[0], p[1], true));
    }

    #[test]
    fn la_rejilla_de_la_web() {
        assert!((lat(0.0, 0) - LATITUD_MAXIMA).abs() < 1e-9);
        assert!(lat(1.0, 1).abs() < 1e-12);
        assert_eq!(lon(0.0, 3), -180.0);
        assert_eq!(lon(4.0, 3), 0.0);
        for z in [0, 5, 12, 19] {
            assert!((lon(x(lon_plaza(), z), z) - lon_plaza()).abs() < 1e-9);
            assert!((lat(y(lat_plaza(), z), z) - lat_plaza()).abs() < 1e-9);
        }
        let t = Tesela {
            z: 17,
            x: x(lon_plaza(), 17).floor() as u32,
            y: y(lat_plaza(), 17).floor() as u32,
        };
        assert!(t.x < 65_536 && t.y > 65_536);
        assert_eq!(
            t.padre(),
            Some(Tesela {
                z: 16,
                x: t.x / 2,
                y: t.y / 2
            })
        );
        assert_eq!(t.clave(), format!("17/{}/{}", t.x, t.y));
    }

    #[test]
    fn el_nivel_segun_la_escala() {
        assert_eq!(zoom_para(0.5, lat_plaza(), ZOOM_MAXIMO), 17);
        for m in [0.3, 1.0, 7.0, 120.0] {
            let z = zoom_para(m, lat_plaza(), ZOOM_MAXIMO);
            let pixel = RESOLUCION_0 * lat_plaza().to_radians().cos() / n(z) / m;
            assert!((1.0..2.0).contains(&pixel), "{m} → z{z} ({pixel})");
        }
        assert_eq!(zoom_para(0.02, lat_plaza(), ZOOM_MAXIMO), 19);
        assert!(sobremuestreo(0.02, lat_plaza(), ZOOM_MAXIMO));
        assert!(!sobremuestreo(0.5, lat_plaza(), ZOOM_MAXIMO));
        assert_eq!(zoom_para(1e9, lat_plaza(), ZOOM_MAXIMO), 0);
        assert!((RESOLUCION_0 - 156_543.033928).abs() < 1e-3);
    }

    fn a_geo(w: u32, h: u32, m: f64) -> impl Fn(f64, f64) -> Option<[f64; 2]> {
        let p = plaza();
        move |px, py| {
            Some(SISTEMA_POR_DEFECTO.a_geograficas(
                p[0] + (px - f64::from(w) / 2.0) * m,
                p[1] - (py - f64::from(h) / 2.0) * m,
            ))
        }
    }

    #[test]
    fn las_teselas_de_una_vista() {
        let (w, h) = (1080, 2340);
        let g = a_geo(w, h, 0.5);
        let pl = plan(w, h, 0.5, &g, ZOOM_MAXIMO, MAX_TESELAS).unwrap();
        assert!(pl.teselas.len() <= MAX_TESELAS);
        assert!((15..=17).contains(&pl.z));
        assert_eq!(pl.teselas[0].x, x(lon_plaza(), pl.z).floor() as u32);
        assert_eq!(pl.teselas[0].y, y(lat_plaza(), pl.z).floor() as u32);
        for (px, py) in [
            (0.0, 0.0),
            (w as f64, 0.0),
            (0.0, h as f64),
            (w as f64, h as f64),
        ] {
            let gg = g(px, py).unwrap();
            let t = Tesela {
                z: pl.z,
                x: x(gg[1], pl.z).floor() as u32,
                y: y(gg[0], pl.z).floor() as u32,
            };
            assert!(pl.teselas.contains(&t), "esquina {px},{py}");
        }
        let mut sin_rep = pl.teselas.clone();
        sin_rep.sort_by_key(|t| (t.x, t.y));
        sin_rep.dedup();
        assert_eq!(sin_rep.len(), pl.teselas.len());
        let corto = plan(w, h, 0.5, &g, ZOOM_MAXIMO, 6).unwrap();
        assert!(corto.z < pl.z && corto.teselas.len() <= 6);
        assert!(plan(w, h, 0.5, &|_, _| None, ZOOM_MAXIMO, MAX_TESELAS).is_none());
    }

    /// `CapaSinFotoCercanaTest.kt`: donde la fuente no tiene foto cercana
    /// (Esri contesta 404 con `blankTile=false`), al acercarse se sigue
    /// viendo la del nivel de arriba estirada, como guia, en vez de un hueco
    /// o del «Map data not yet available».
    #[test]
    fn sin_foto_a_z20_se_estira_la_de_z18_y_no_se_queda_en_blanco() {
        use std::collections::HashSet;
        let (w, h, m) = (1080, 1920, 0.05);
        let pl = plan(w, h, m, &a_geo(w, h, m), esri::ZOOM_MAXIMO, MAX_TESELAS).unwrap();
        assert_eq!(pl.z, 20, "muy cerca: pide z20");
        // La fuente solo tiene hasta z18; mas cerca, el 404.
        let hasta = 18;
        let (mut listas, mut vacias) = (HashSet::new(), HashSet::new());
        let mut pedidas = Vec::new();
        for _ in 0..20 {
            let cola = que_pedir(
                &pl.teselas,
                |t| listas.contains(t),
                |t| vacias.contains(t),
                |_| false,
            );
            if cola.is_empty() {
                break;
            }
            for t in cola {
                pedidas.push(t);
                if t.z > hasta {
                    vacias.insert(t);
                } else {
                    listas.insert(t);
                }
            }
        }
        for t in &pl.teselas {
            assert!(!listas.contains(t));
            let (de, f) = recorte_de_arriba(t, |p| listas.contains(p))
                .expect("debe haber foto estirada de guia");
            assert_eq!(de.z, 18, "un recorte de dos niveles arriba");
            assert_eq!(f[2], 0.25);
            assert!(f[0] < 1.0 && f[1] < 1.0);
        }
        assert!(pedidas.iter().any(|t| t.z == 20), "se pidio z20");
        assert!(pedidas.iter().any(|t| t.z == 19), "se pidio z19");
        assert!(pedidas.iter().any(|t| t.z == 18), "se llego a z18");
        assert!(!pedidas.iter().any(|t| t.z < 18), "no hace falta subir mas");
        let mut sin_rep = pedidas.clone();
        sin_rep.sort_by_key(|t| (t.z, t.x, t.y));
        sin_rep.dedup();
        assert_eq!(sin_rep.len(), pedidas.len(), "nada se pide dos veces");
    }

    #[test]
    fn el_recorte_de_arriba_sube_hasta_siete_niveles() {
        let t = Tesela {
            z: 20,
            x: 1000,
            y: 3001,
        };
        let mut a = t;
        for _ in 0..SUBIDA_MAXIMA {
            a = a.padre().unwrap();
        }
        let (de, f) = recorte_de_arriba(&t, |p| *p == a).unwrap();
        assert_eq!(de.z, 20 - SUBIDA_MAXIMA);
        assert_eq!(f[2], 1.0 / 128.0);
        let mas = a.padre().unwrap();
        assert!(recorte_de_arriba(&t, |p| *p == mas).is_none());
        // Con la de arriba ya en memoria no se pide nada mas arriba.
        let padre = t.padre().unwrap();
        assert_eq!(antepasado_que_pedir(&t, |p| *p == padre, |_| false), None);
        assert_eq!(antepasado_que_pedir(&t, |_| false, |_| false), Some(padre));
        assert_eq!(antepasado_que_pedir(&t, |_| false, |_| true), None);
    }

    /// El punto (fx, fy) de la tesela por su malla, en dos triangulos.
    fn estirar(m: &[[f64; 2]], n: usize, fx: f64, fy: f64) -> [f64; 2] {
        let co = ((fx * n as f64) as usize).min(n - 1);
        let fi = ((fy * n as f64) as usize).min(n - 1);
        let (u, v) = (fx * n as f64 - co as f64, fy * n as f64 - fi as f64);
        let p = |f: usize, c: usize| m[f * (n + 1) + c];
        let (a, b, c, d) = (p(fi, co), p(fi, co + 1), p(fi + 1, co + 1), p(fi + 1, co));
        if u >= v {
            [
                a[0] + u * (b[0] - a[0]) + v * (c[0] - b[0]),
                a[1] + u * (b[1] - a[1]) + v * (c[1] - b[1]),
            ]
        } else {
            [
                a[0] + v * (d[0] - a[0]) + u * (c[0] - d[0]),
                a[1] + v * (d[1] - a[1]) + u * (c[1] - d[1]),
            ]
        }
    }

    #[test]
    fn las_esquinas_de_una_tesela_a_utm_y_vuelta_encajan_al_metro() {
        let s = SISTEMA_POR_DEFECTO;
        let a_plano = |la: f64, lo: f64| Some(s.de_geograficas(la, lo));
        for z in [19, 17, 15, 12, 10, 6] {
            let t = Tesela {
                z,
                x: x(lon_plaza(), z).floor() as u32,
                y: y(lat_plaza(), z).floor() as u32,
            };
            let nd = divisiones(z);
            let m = malla(&t, nd, &a_plano).unwrap();
            assert_eq!(m.len(), (nd + 1) * (nd + 1));
            let g = s.a_geograficas(m[0][0], m[0][1]);
            assert!((g[0] - lat(f64::from(t.y), z)).abs() < 1e-7);
            assert!((g[1] - lon(f64::from(t.x), z)).abs() < 1e-7);
            let fx = x(lon_plaza(), z) - f64::from(t.x);
            let fy = y(lat_plaza(), z) - f64::from(t.y);
            let p = estirar(&m, nd, fx, fy);
            let error = (p[0] - plaza()[0]).hypot(p[1] - plaza()[1]);
            let pixel = RESOLUCION_0 * lat_plaza().to_radians().cos() / n(z);
            assert!(error < pixel / 4.0, "z{z}: {error} m");
            if z >= 15 {
                assert!(error < 0.1, "z{z}: {error} m");
            }
        }
        assert!(divisiones(6) > 1);
        let t = Tesela { z: 6, x: 1, y: 1 };
        assert!(malla(&t, 8, &|_, _| None).is_none());
    }

    #[test]
    fn con_otro_datum_la_tesela_se_corre_lo_que_toca() {
        let psad = Sistema {
            datum: Datum::Psad56,
            zona: 19,
            sur: true,
        };
        let t = Tesela {
            z: 17,
            x: x(lon_plaza(), 17).floor() as u32,
            y: y(lat_plaza(), 17).floor() as u32,
        };
        let a = malla(&t, 1, &|la, lo| {
            Some(SISTEMA_POR_DEFECTO.de_geograficas(la, lo))
        })
        .unwrap();
        let b = malla(&t, 1, &|la, lo| Some(psad.de_geograficas(la, lo))).unwrap();
        let d = (a[0][0] - b[0][0]).hypot(a[0][1] - b[0][1]);
        assert!((100.0..=800.0).contains(&d), "{d} m");
    }

    #[test]
    fn las_coordenadas_locales_no_parecen_utm() {
        assert!(!parece_utm(1000.0, 5000.0, true));
        assert!(!parece_utm(10.0, 20.0, false));
        assert!(!parece_utm(500_000.0, 300.0, true));
        assert!(!parece_utm(950_000.0, 6_300_000.0, true));
        assert!(!parece_utm(f64::NAN, 6_300_000.0, true));
        assert!(parece_utm(346_000.0, 6_300_000.0, true));
        assert!(parece_utm(630_084.0, 4_833_438.0, false));
        assert!(!parece_utm(630_084.0, 9_833_438.0, false));
        let s = SISTEMA_POR_DEFECTO;
        assert_eq!(motivo(1000.0, 5000.0, Some(&s)), Some(Motivo::Locales));
        assert_eq!(
            motivo(plaza()[0], plaza()[1], None),
            Some(Motivo::SinSistema)
        );
        assert_eq!(motivo(plaza()[0], plaza()[1], Some(&s)), None);
        assert!(
            esri::ATRIBUCION.contains("Esri") && esri::ATRIBUCION.contains("Earthstar Geographics")
        );
        assert_eq!(
            esri::url(&Tesela { z: 17, x: 5, y: 9 }),
            "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/17/9/5?blankTile=false"
        );
    }

    /// Donde cae en la pantalla el pixel (`x`, `y`) de la imagen con `a`.
    fn en_pantalla(a: &Afin, x: f32, y: f32) -> [f32; 2] {
        let [o, b, d] = a.esquinas;
        let s = (x - a.fuente[0]) / a.fuente[2];
        let t = (y - a.fuente[1]) / a.fuente[3];
        [
            o[0] + s * (b[0] - o[0]) + t * (d[0] - o[0]),
            o[1] + s * (b[1] - o[1]) + t * (d[1] - o[1]),
        ]
    }

    #[test]
    fn una_celda_recta_va_en_una_afin_que_solapa_sin_estirar_la_foto() {
        // La celda de en medio de una tesela de 256: la fuente crece con ella.
        let q = [[100.0, 50.0], [164.0, 50.0], [164.0, 114.0], [100.0, 114.0]];
        let v = afines([64.0, 64.0, 32.0, 32.0], q, [256.0, 256.0]);
        assert_eq!(v.len(), 1);
        let a = v[0];
        // Las esquinas de la celda caen donde deben (la foto no se mueve).
        for (x, y, p) in [(64.0, 64.0, q[0]), (96.0, 64.0, q[1]), (96.0, 96.0, q[2])] {
            let r = en_pantalla(&a, x, y);
            assert!(
                (r[0] - p[0]).abs() < 1e-3 && (r[1] - p[1]).abs() < 1e-3,
                "{r:?}"
            );
        }
        // Y el trozo pasa el borde SOLAPE pixeles por cada lado.
        assert!((a.esquinas[0][0] - (100.0 - SOLAPE)).abs() < 1e-3);
        assert!((a.esquinas[1][0] - (164.0 + SOLAPE)).abs() < 1e-3);
        assert!((a.esquinas[2][1] - (114.0 + SOLAPE)).abs() < 1e-3);
        assert!(a.fuente[0] < 64.0 && a.fuente[0] + a.fuente[2] > 96.0);
    }

    #[test]
    fn en_el_borde_de_la_tesela_tambien_solapa() {
        // Sin imagen mas alla del borde: el trozo crece igual (la foto se
        // estira menos de un pixel) y la fuente no se sale.
        let q = [[0.0, 0.0], [256.0, 0.0], [256.0, 256.0], [0.0, 256.0]];
        let v = afines([0.0, 0.0, 256.0, 256.0], q, [256.0, 256.0]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].fuente, [0.0, 0.0, 256.0, 256.0]);
        assert!((v[0].esquinas[0][0] + SOLAPE).abs() < 1e-3);
        assert!((v[0].esquinas[1][0] - 256.0 - SOLAPE).abs() < 1e-3);
    }

    #[test]
    fn una_celda_torcida_se_parte_y_sus_esquinas_no_abren_cunas() {
        // Un cuadrilatero que no es paralelogramo: la cuarta esquina, 6 px
        // fuera de su sitio. Con una sola afin quedaria a 6 px.
        let q = [[0.0, 0.0], [300.0, 10.0], [306.0, 306.0], [-5.0, 300.0]];
        let v = afines([256.0, 256.0, 256.0, 256.0], q, [1024.0, 1024.0]);
        assert!(v.len() > 1);
        let cerca = |x: f32, y: f32, p: [f32; 2]| {
            v.iter().any(|a| {
                let r = en_pantalla(a, x, y);
                (r[0] - p[0]).hypot(r[1] - p[1]) <= TORCIDO / 2.0
            })
        };
        assert!(cerca(256.0, 256.0, q[0]));
        assert!(cerca(512.0, 256.0, q[1]));
        assert!(cerca(512.0, 512.0, q[2]));
        assert!(cerca(256.0, 512.0, q[3]));
        // Una celda rota (sin tamaño o con un NaN), nada.
        assert!(afines([0.0, 0.0, 0.0, 4.0], q, [8.0, 8.0]).is_empty());
        let mut roto = q;
        roto[2][0] = f32::NAN;
        assert!(afines([0.0, 0.0, 4.0, 4.0], roto, [8.0, 8.0]).is_empty());
    }

    #[test]
    fn la_cache_guarda_lee_y_recorta_las_que_hace_mas_que_no_se_usan() {
        let dir = std::env::temp_dir().join(format!("pindesk-teselas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut c = CacheDeTeselas::nueva(dir.clone(), 250);
        assert!(c.guardar("esri/17/1/1", &[1; 100]).is_some());
        assert!(c.guardar("esri/17/1/2", &[2; 100]).is_some());
        // Leer la primera la pone la ultima: al pasarse, sale la segunda.
        assert_eq!(c.leer("esri/17/1/1").map(|b| b.len()), Some(100));
        assert!(c.guardar("esri/17/1/3", &[3; 100]).is_some());
        assert_eq!(c.ocupado(), 200);
        assert!(c.leer("esri/17/1/2").is_none());
        assert!(c.leer("esri/17/1/1").is_some());
        // Mas grande que el tope: no se guarda.
        assert!(c.guardar("esri/17/1/4", &[4; 300]).is_none());
        // Las claves raras, no.
        assert!(c.archivo("../fuera").is_none() && c.archivo("a/b.c").is_none());
        // Otra cache sobre la misma carpeta arma su indice del disco.
        let _ = std::fs::write(dir.join("esri").join("x.img.tmp"), b"a medias");
        let mut otra = CacheDeTeselas::nueva(dir.clone(), 250);
        assert_eq!(otra.cuantas(), 2);
        assert!(!dir.join("esri").join("x.img.tmp").exists());
        otra.vaciar();
        assert_eq!(otra.ocupado(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
