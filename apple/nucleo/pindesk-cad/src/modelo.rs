//! **El plano listo para la tarjeta grafica**: todo se trocea **una vez** al
//! abrir y se sube a la GPU; mover y acercar solo cambia una matriz.
//!
//! Medido con los planos del usuario (8-oct-2026): en uno de obra de 7 MB
//! los sombreados eran 12 millones de vertices y los textos 7,6; las rayas,
//! dos. Por eso tres clases de cosas, cada una como menos pesa:
//!
//! - **Rayas y rellenos** (`vertices`, `lineas`, `triangulos`): lo de
//!   siempre.
//! - **Sombreados con patron** (`tramas`, `familias`): solo se guarda el
//!   contorno relleno; las rayas del patron las calcula la tarjeta pixel a
//!   pixel (la idea de OpenCADStudio). Pesan lo que su contorno.
//! - **Letras** (`malla_letras`, `glifos`, `letras`): cada letra distinta
//!   se rellena una vez; cada vez que sale en el plano es una instancia de
//!   32 bytes (donde, con que matriz, de que color).
//!
//! Para que vaya fluido se dibuja menos:
//!
//! - **Por tamano.** Cada cosa cae en un *nivel* (potencias de dos de su
//!   tamano). Lo que en pantalla mediria menos de un pixel no se dibuja.
//! - **Por sitio.** El plano se parte en una rejilla; de cada nivel solo se
//!   dibujan las celdas que caen en la ventana.
//! - **Con testigos** (10-nov-2026): de lo pequeno que se quitaria queda una
//!   pieza de cada sitio, para que un detalle no desaparezca del todo al
//!   alejarse o al mover el plano. Ver [`testigos`].
//!
//! Coordenadas en `f32` **respecto a un origen** en `f64` (el centro): un
//! plano en UTM se veria a saltos con `f32` a secas.

/// Un vertice de raya o relleno. Color RGBA; alfa 0 es «el color 7» (blanco
/// en fondo oscuro, negro en claro): lo decide el sombreador.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Vertice {
    pub x: f32,
    pub y: f32,
    pub color: u32,
}

/// Un vertice del contorno de un sombreado con patron, con su sombreado.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct VerticeTrama {
    pub x: f32,
    pub y: f32,
    pub color: u32,
    pub trama: u32,
}

/// Un sombreado con patron: como pasar del plano a su sistema (donde estan
/// definidas sus rayas) y que familias de rayas lleva.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Trama {
    /// Un punto del sombreado, respecto al origen del modelo.
    pub centro: [f32; 2],
    /// Del plano (respecto a `centro`) al sistema del patron: matriz 2x2.
    pub inversa: [f32; 4],
    /// Unidades del plano por unidad del patron.
    pub escala: f32,
    pub desde: u32,
    pub cuantas: u32,
}

/// Una familia de rayas paralelas de un patron, en su sistema y con el
/// origen ya traido cerca de `Trama::centro` (para no perder precision).
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Familia {
    pub base: [f32; 2],
    pub dir: [f32; 2],
    /// Distancia entre dos rayas (perpendicular).
    pub paso: f32,
    /// Cuanto se corre el trazo de una raya a la siguiente.
    pub corrimiento: f32,
    /// Largo del ciclo de trazos (0: raya continua).
    pub largo: f32,
    pub n: u32,
    /// Trazos (>0 raya, <0 hueco, 0 punto), hasta 8.
    pub trazos: [f32; 8],
}

/// Una letra puesta en el plano: posicion, matriz 2x2 (de em al plano),
/// color y que letra.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Letra {
    pub pos: [f32; 2],
    pub m: [f32; 4],
    pub color: u32,
    pub glifo: u32,
}

/// Un circulo o un arco continuo, que la tarjeta pinta exacto a cualquier
/// zoom (un cuadrado por arco; el sombreador mira la distancia al centro).
/// La idea es de OpenCADStudio (su arquitectura, no su codigo).
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Arco {
    pub centro: [f32; 2],
    pub radio: f32,
    /// Donde empieza (radianes, contra reloj) y cuanto barre (2π: entero).
    pub inicio: f32,
    pub barrido: f32,
    pub color: u32,
    pub relleno: [u32; 2],
}

/// En `glifos`: el bit alto del numero de vertices dice que la letra es de
/// rayas (una fuente SHX: pares de puntos, `LINELIST`) y no de triangulos.
pub const GLIFO_DE_RAYAS: u32 = 0x8000_0000;

/// El indice que corta una tira de lineas (`strip cut` de D3D11). En Metal
/// es el mismo: con indices de 32 bits, `0xFFFFFFFF` reinicia la tira.
pub const CORTE: u32 = u32::MAX;

// **Lo que va a la tarjeta, tal cual en memoria** (§4bis del plan de Apple,
// reglas 1 y 5): cada `Vec` de estos tipos es un bufer plano que D3D11 sube
// sin tocar y que en Mac, iPad e iPhone Metal puede usar sin copiarlo
// (`makeBuffer(bytesNoCopy:)` sobre su puntero, o una copia de una vez). Si
// cambia un tamano o un orden, cambian los sombreadores de los dos lados:
// por eso se comprueba al compilar.
const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(size_of::<Vertice>() == 12 && offset_of!(Vertice, color) == 8);
    assert!(size_of::<VerticeTrama>() == 16 && offset_of!(VerticeTrama, trama) == 12);
    assert!(size_of::<Trama>() == 36 && offset_of!(Trama, desde) == 28);
    assert!(size_of::<Familia>() == 64 && offset_of!(Familia, trazos) == 32);
    assert!(size_of::<Letra>() == 32 && offset_of!(Letra, glifo) == 28);
    assert!(size_of::<Arco>() == 32 && offset_of!(Arco, relleno) == 24);
};

/// Un trozo seguido que se dibuja de una vez.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tramo {
    pub desde: u32,
    pub cuantos: u32,
    /// La caja de lo que dibuja: `[x0, y0, x1, y1]`.
    pub caja: [f32; 4],
    /// El tamano de lo que lleva: si en pantalla queda por debajo de un
    /// pixel, el tramo no se dibuja.
    pub tamano: f32,
    /// En las letras: cuantos vertices tiene la mas grande del tramo (se
    /// dibujan todas con ese numero; las demas sobran y se descartan).
    pub clase: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Modelo {
    pub origen: [f64; 2],
    pub caja: [f32; 4],
    pub vertices: Vec<Vertice>,
    /// Tiras de lineas, separadas por [`CORTE`].
    pub lineas: Vec<u32>,
    pub triangulos: Vec<u32>,
    pub tramos_lineas: Vec<Tramo>,
    pub tramos_triangulos: Vec<Tramo>,
    pub vertices_trama: Vec<VerticeTrama>,
    pub triangulos_trama: Vec<u32>,
    pub tramos_trama: Vec<Tramo>,
    pub tramas: Vec<Trama>,
    pub familias: Vec<Familia>,
    /// Los triangulos de todas las letras distintas, en em.
    pub malla_letras: Vec<[f32; 2]>,
    /// De cada letra: desde donde y cuantos vertices de `malla_letras`.
    pub glifos: Vec<[u32; 2]>,
    pub letras: Vec<Letra>,
    pub tramos_letras: Vec<Tramo>,
    pub arcos: Vec<Arco>,
    pub tramos_arcos: Vec<Tramo>,
    /// Las unidades del plano (`$INSUNITS`: 4 mm, 5 cm, 6 m…; 0 sin decir).
    pub unidades: u32,
    /// Lo que no se pudo dibujar, por tipo (para decirlo, no para fallar).
    pub sin_dibujar: Vec<(String, u32)>,
    /// **Lo de Civil 3D** (el sistema de coordenadas, los puntos COGO y las
    /// IMAGE): no va en [`Modelo::a_bytes`] sino al lado del plano leido
    /// ([`crate::civil::ruta_al_lado`]); lo pone quien lo carga.
    pub civil: Option<crate::civil::LoCivil>,
    /// **Las presentaciones del plano** con algo dibujado, en el orden de sus
    /// pestañas (Android 0.237, [`crate::presentaciones`]). Tampoco va en
    /// [`Modelo::a_bytes`]: al lado del plano leido, en
    /// `<plano>.pxcad.presentaciones`; lo pone quien lo carga.
    pub presentaciones: Vec<String>,
}

impl Modelo {
    /// **La caja de lo que importa** para encuadrar: sin lo suelto muy lejos
    /// (una raya con una cota absurda, un objeto olvidado a kilometros) que
    /// deja el plano diminuto, como si no abriera (10-oct-2026, el usuario:
    /// «hay un dwg que no abre»). Desde Android 0.254, la zona donde se
    /// concentra el dibujo ([`pindesk_geom::encuadre`]) en lugar de los
    /// percentiles por eje, que fallaban cuando lo lejano pasaba del 0,5 % de
    /// los vertices; y un dibujo sin nada lejos se encuadra con su caja
    /// entera, exacta. Solo para encuadrar.
    ///
    /// Los puntos: los vertices de las rayas y los triangulos, las cajas de
    /// los arcos, las posiciones de las letras y los vertices de las tramas;
    /// salteados si pasan de [`pindesk_geom::encuadre::MAX_PUNTOS`].
    pub fn caja_util(&self) -> [f32; 4] {
        use pindesk_geom::encuadre;
        let total = self.vertices.len()
            + self.arcos.len() * 2
            + self.letras.len()
            + self.vertices_trama.len();
        let paso = encuadre::paso_de_muestreo(total);
        let mut p: Vec<[f64; 2]> = Vec::with_capacity(total / paso + 8);
        let f = |x: f32, y: f32| [x as f64, y as f64];
        p.extend(self.vertices.iter().step_by(paso).map(|v| f(v.x, v.y)));
        for a in self.arcos.iter().step_by(paso) {
            let [cx, cy] = a.centro;
            p.push(f(cx - a.radio, cy - a.radio));
            p.push(f(cx + a.radio, cy + a.radio));
        }
        p.extend(
            self.letras
                .iter()
                .step_by(paso)
                .map(|l| f(l.pos[0], l.pos[1])),
        );
        p.extend(
            self.vertices_trama
                .iter()
                .step_by(paso)
                .map(|v| f(v.x, v.y)),
        );
        let caja = self.caja.map(f64::from);
        let u = encuadre::zona_densa(&p, caja);
        if encuadre::es_la_entera(&u, &caja) {
            return self.caja;
        }
        [
            (u[0] as f32).max(self.caja[0]),
            (u[1] as f32).max(self.caja[1]),
            (u[2] as f32).min(self.caja[2]),
            (u[3] as f32).min(self.caja[3]),
        ]
    }

    /// Si hay algo lejos que [`Modelo::caja_util`] deja fuera (y entonces
    /// «ver todo» puede enseñar tambien la [`Modelo::caja`] entera).
    pub fn tiene_lo_lejano(&self) -> bool {
        self.caja_util() != self.caja
    }

    /// **Lo que pesa el plano** (como `ModeloCad.carga` de Android,
    /// 10-nov-2026): los vertices que pasarian por la tarjeta pintandolo
    /// entero, a ojo (un arco son seis; una letra, unos treinta).
    pub fn carga(&self) -> u64 {
        self.vertices.len() as u64
            + self.vertices_trama.len() as u64
            + 6 * self.arcos.len() as u64
            + 32 * self.letras.len() as u64
    }

    /// Un plano que pesa: al moverlo se empieza un nivel mas ligero (ver
    /// [`crate::calidad::Calidad::para_plano`]).
    pub fn pesado(&self) -> bool {
        self.carga() >= PESADO
    }

    pub fn vacio(&self) -> bool {
        self.lineas.is_empty()
            && self.triangulos.is_empty()
            && self.triangulos_trama.is_empty()
            && self.letras.is_empty()
            && self.arcos.is_empty()
    }

    /// Lo que ocupara en la tarjeta, en bytes (aproximado).
    pub fn bytes_gpu(&self) -> usize {
        self.vertices.len() * 12
            + (self.lineas.len() + self.triangulos.len() + self.triangulos_trama.len()) * 4
            + self.vertices_trama.len() * 16
            + self.tramas.len() * 36
            + self.familias.len() * 64
            + self.malla_letras.len() * 8
            + self.letras.len() * 32
            + self.arcos.len() * 32
    }
}

// ------------------------------------------------------------- construir

/// Una pieza antes de ordenar: sus indices (o instancias) en el monton.
#[derive(Clone, Copy)]
struct Pieza {
    desde: u32,
    cuantos: u32,
    caja: [f64; 4],
    nivel: i32,
    clase: u32,
}

/// Una familia tal como viene del plano (en el sistema del sombreado).
#[derive(Debug, Clone)]
pub struct FamiliaPlano {
    pub angulo: f64,
    pub base: [f64; 2],
    pub desplazamiento: [f64; 2],
    pub trazos: Vec<f64>,
}

/// Una trama a medias: su centro (aun en f64), su caja, su angulo y sus
/// tramos de puntos y triangulos.
type TramaPendiente = ([f64; 2], [f64; 4], f64, u32, u32);

/// Junta lo dibujado (en coordenadas del plano, `f64`) y al final lo ordena
/// en un [`Modelo`].
#[derive(Default)]
#[allow(clippy::type_complexity)]
pub struct Constructor {
    puntos: Vec<([f64; 2], u32)>,
    lineas: Vec<u32>,
    triangulos: Vec<u32>,
    piezas_l: Vec<Pieza>,
    piezas_t: Vec<Pieza>,
    puntos_trama: Vec<([f64; 2], u32, u32)>,
    triangulos_trama: Vec<u32>,
    piezas_tr: Vec<Pieza>,
    /// Tramas con su centro aun en f64.
    tramas: Vec<TramaPendiente>,
    familias: Vec<Familia>,
    malla_letras: Vec<[f32; 2]>,
    glifos: Vec<[u32; 2]>,
    glifo_de: std::collections::HashMap<(u32, char), u32>,
    letras: Vec<([f64; 2], [f32; 4], u32, u32)>,
    piezas_le: Vec<Pieza>,
    arcos: Vec<([f64; 2], f64, f64, f64, u32)>,
    piezas_ar: Vec<Pieza>,
    pub unidades: u32,
    caja: Option<[f64; 4]>,
    pub sin_dibujar: std::collections::BTreeMap<String, u32>,
    /// Tope de vertices, para no ahogar un portatil con un plano enorme.
    pub tope: usize,
    /// **El recorte de una ventana grafica** (Android 0.237, las
    /// presentaciones, [`crate::presentaciones`]): con el, lo que se pone se
    /// recorta antes de guardarse. Ver [`crate::recorte`].
    pub recorte: Option<Box<crate::recorte::Recorte>>,
}

fn nivel_de(tamano: f64) -> i32 {
    if tamano <= 0.0 || !tamano.is_finite() {
        return -1000;
    }
    tamano.log2().floor().clamp(-60.0, 60.0) as i32
}

/// Cuantos niveles sube el testigo de una celda: lo mismo que el visor sube
/// el tamano minimo mientras se mueve el plano (de 0,75 a 4 px: mas de dos
/// potencias de dos), para que el testigo se siga viendo en marcha hasta el
/// tamano en que quieto tambien se dejaria.
const SUBE_EL_TESTIGO: i32 = 2;

/// **Testigos: lo pequeno no desaparece, se entresaca.** El visor no dibuja
/// los tramos cuyo tamano en pantalla queda por debajo de un minimo (0,75 px
/// quieto; hasta 4 px mientras se mueve el plano, `CalidadDelPlano` de la
/// app). Con cada pieza en el nivel de su tamano, al arrastrar un plano se
/// iban de golpe todas las cosas de 1 a 4 px —los simbolos, las bisagras, los
/// circulos de los ejes— y una zona de mil cosas diminutas quedaba en blanco
/// (el usuario, 10-nov-2026: «los detalles desaparecen»). La libreria
/// (`Teselado::simplificado`) no quita lo pequeno: lo deja en dos puntos.
/// Aqui, sin cambiar el formato: de las piezas de un mismo nivel que caen en
/// la misma celda de 16 veces su tamano, **una sube dos niveles** (y una de
/// cada celda de 8 veces, un nivel), asi que se sigue dibujando cuando sus
/// vecinas ya no. En pantalla nunca hay mas de un testigo por nivel cada 4
/// minimos de lado (16 px en marcha): cuesta poco y el detalle sigue ahi.
///
/// La pieza no cambia, solo en que tramo va: quien dibuje todos los tramos
/// ve lo mismo que antes.
fn testigos(piezas: &mut [Pieza]) {
    // La clave: nivel (7 bits), celda grande en x e y (27 bits cada una) y en
    // cual de sus cuatro cuartos cae (2 bits). Ordenadas, las de una misma
    // celda van seguidas; a igual clave, primero la que se dibujo antes.
    const MEDIA: i64 = 1 << 26;
    let mut claves: Vec<(u64, u32)> = Vec::with_capacity(piezas.len());
    for (i, p) in piezas.iter().enumerate() {
        if !(-60..=60).contains(&p.nivel) {
            continue;
        }
        let lado = 2f64.powi(p.nivel + SUBE_EL_TESTIGO + 1);
        let cuarto = |a: f64, b: f64| -> Option<i64> {
            let c = ((a + b) * 0.5 / lado).floor();
            (c.is_finite() && c.abs() < (MEDIA * 2 - 2) as f64).then_some(c as i64)
        };
        let (Some(x), Some(y)) = (cuarto(p.caja[0], p.caja[2]), cuarto(p.caja[1], p.caja[3]))
        else {
            continue;
        };
        let (gx, gy) = ((x >> 1) + MEDIA, (y >> 1) + MEDIA);
        let clave = ((p.nivel + 64) as u64) << 56
            | (gx as u64) << 29
            | (gy as u64) << 2
            | ((x & 1) as u64) << 1
            | (y & 1) as u64;
        claves.push((clave, i as u32));
    }
    claves.sort_unstable();
    let mut anterior: Option<u64> = None;
    for &(clave, i) in &claves {
        let sube = match anterior {
            Some(a) if a == clave => 0,
            Some(a) if a >> 2 == clave >> 2 => 1,
            _ => SUBE_EL_TESTIGO,
        };
        anterior = Some(clave);
        if let Some(p) = piezas.get_mut(i as usize) {
            p.nivel += sube;
        }
    }
}

fn crecer(c: &mut Option<[f64; 4]>, p: [f64; 2]) {
    match c {
        None => *c = Some([p[0], p[1], p[0], p[1]]),
        Some(c) => {
            c[0] = c[0].min(p[0]);
            c[1] = c[1].min(p[1]);
            c[2] = c[2].max(p[0]);
            c[3] = c[3].max(p[1]);
        }
    }
}

fn valido(p: [f64; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite() && p[0].abs() < 1e12 && p[1].abs() < 1e12
}

fn lado(c: &[f64; 4]) -> f64 {
    (c[2] - c[0]).max(c[3] - c[1])
}

impl Constructor {
    /// **Lo que importa del plano**: del 0,5 % al 99,5 % de los puntos en
    /// cada eje (la caja entera si son pocos). Su centro es el origen de las
    /// coordenadas `f32` y en ella va la rejilla para dibujar solo lo que se
    /// ve.
    ///
    /// Un `f32` guarda unos 7 digitos: a 4 000 km del origen ya solo
    /// distingue medio metro. Con el centro de la caja, un objeto olvidado
    /// lejos (en el plano de señalizacion del usuario, un cuadradito de 10 cm
    /// al doble de sus coordenadas UTM) dejaba el plano entero a 4 000 km
    /// del origen: cada vertice caia a la rejilla de 0,5 m mas cercana, las
    /// letras de las placas salian partidas y a saltos y las franjas de un
    /// paso de cebra o una rampa, torcidas (12-oct-2026); y todo el plano en
    /// una sola celda de la rejilla. Con esta caja lo que se mira va preciso;
    /// lo suelto y lejano pierde decimales, no el plano.
    fn caja_util(&self, caja: [f64; 4]) -> [f64; 4] {
        let n = self.puntos.len() + self.puntos_trama.len() + self.letras.len() + self.arcos.len();
        if n < 200 {
            return caja;
        }
        let paso = (n / 40_000).max(1);
        let todos = self
            .puntos
            .iter()
            .map(|p| p.0)
            .chain(self.puntos_trama.iter().map(|p| p.0))
            .chain(self.letras.iter().map(|l| l.0))
            .chain(self.arcos.iter().map(|a| a.0))
            .step_by(paso);
        let (mut xs, mut ys): (Vec<f64>, Vec<f64>) = todos.map(|p| (p[0], p[1])).unzip();
        let mut out = caja;
        for (k, v) in [&mut xs, &mut ys].into_iter().enumerate() {
            v.sort_by(f64::total_cmp);
            out[k] = v[v.len() / 200];
            out[k + 2] = v[v.len() - 1 - v.len() / 200];
        }
        out
    }

    pub fn nuevo() -> Self {
        Self {
            tope: 30_000_000,
            ..Default::default()
        }
    }

    pub fn vertices(&self) -> usize {
        self.puntos.len() + self.puntos_trama.len() + self.letras.len() * 3 + self.arcos.len() * 3
    }

    pub fn lleno(&self) -> bool {
        self.vertices() >= self.tope
    }

    fn sumar_caja(&mut self, c: [f64; 4]) {
        crecer(&mut self.caja, [c[0], c[1]]);
        crecer(&mut self.caja, [c[2], c[3]]);
    }

    /// Una polilinea (abierta). `tamano` es lo que mide la cosa entera
    /// (`None`: el de su caja).
    pub fn polilinea(&mut self, puntos: &[[f64; 2]], color: u32, tamano: Option<f64>) {
        if puntos.len() < 2 || self.lleno() {
            return;
        }
        if let Some(r) = self.recorte.take() {
            for trozo in r.rayas(puntos) {
                self.polilinea(&trozo, color, tamano);
            }
            self.recorte = Some(r);
            return;
        }
        let mut caja = None;
        let desde = self.lineas.len() as u32;
        let mut n = 0;
        for p in puntos.iter().copied().filter(|p| valido(*p)) {
            crecer(&mut caja, p);
            self.lineas.push(self.puntos.len() as u32);
            self.puntos.push((p, color));
            n += 1;
        }
        if n < 2 {
            self.lineas.truncate(desde as usize);
            self.puntos.truncate(self.puntos.len() - n);
            return;
        }
        self.lineas.push(CORTE);
        let caja = caja.unwrap_or_default();
        let t = tamano.unwrap_or_else(|| lado(&caja));
        let t = if t <= 0.0 { 1e-9 } else { t };
        self.sumar_caja(caja);
        self.piezas_l.push(Pieza {
            desde,
            cuantos: self.lineas.len() as u32 - desde,
            caja,
            nivel: nivel_de(t),
            clase: 0,
        });
    }

    /// Triangulos sueltos (cada tres puntos, uno).
    pub fn triangulos(&mut self, puntos: &[[f64; 2]], color: u32, tamano: Option<f64>) {
        if puntos.len() < 3 || self.lleno() {
            return;
        }
        if let Some(r) = self.recorte.take() {
            let dentro = r.triangulos(puntos);
            self.triangulos(&dentro, color, tamano);
            self.recorte = Some(r);
            return;
        }
        let mut caja = None;
        let desde = self.triangulos.len() as u32;
        for tri in puntos.chunks_exact(3) {
            if !tri.iter().all(|p| valido(*p)) {
                continue;
            }
            for p in tri {
                crecer(&mut caja, *p);
                self.triangulos.push(self.puntos.len() as u32);
                self.puntos.push((*p, color));
            }
        }
        let Some(caja) = caja else { return };
        let t = tamano.unwrap_or_else(|| lado(&caja));
        self.sumar_caja(caja);
        self.piezas_t.push(Pieza {
            desde,
            cuantos: self.triangulos.len() as u32 - desde,
            caja,
            nivel: nivel_de(t),
            clase: 0,
        });
    }

    /// Una malla de triangulos con sus puntos compartidos (un relleno).
    pub fn malla(&mut self, puntos: &[[f64; 2]], indices: &[u32], color: u32, tamano: Option<f64>) {
        if indices.len() < 3 || self.lleno() || puntos.iter().any(|p| !valido(*p)) {
            return;
        }
        // Con recorte, triangulos sueltos (que [`Constructor::triangulos`] recorta).
        if self.recorte.is_some() {
            let sueltos = crate::recorte::de_indices(puntos, indices);
            self.triangulos(&sueltos, color, tamano);
            return;
        }
        let base = self.puntos.len() as u32;
        let mut caja = None;
        for p in puntos {
            crecer(&mut caja, *p);
            self.puntos.push((*p, color));
        }
        let desde = self.triangulos.len() as u32;
        for tri in indices.chunks_exact(3) {
            if tri.iter().all(|&i| (i as usize) < puntos.len()) {
                self.triangulos.extend(tri.iter().map(|&i| base + i));
            }
        }
        let Some(caja) = caja else { return };
        let t = tamano.unwrap_or_else(|| lado(&caja));
        self.sumar_caja(caja);
        self.piezas_t.push(Pieza {
            desde,
            cuantos: self.triangulos.len() as u32 - desde,
            caja,
            nivel: nivel_de(t),
            clase: 0,
        });
    }

    /// Un sombreado con patron: su contorno relleno (malla en el plano),
    /// la matriz del plano al sistema del sombreado (`al_plano`: 2x2 + punto,
    /// la que lleva del sistema del sombreado al plano) y sus familias.
    pub fn trama(
        &mut self,
        puntos: &[[f64; 2]],
        indices: &[u32],
        color: u32,
        al_plano: [f64; 6],
        familias: &[FamiliaPlano],
    ) {
        if indices.len() < 3
            || familias.is_empty()
            || self.lleno()
            || puntos.iter().any(|p| !valido(*p))
        {
            return;
        }
        // Con recorte: el contorno recortado (su patron lo pinta la tarjeta
        // dentro de el, asi que queda recortado tambien).
        if let Some(r) = self.recorte.take() {
            let dentro = r.triangulos(&crate::recorte::de_indices(puntos, indices));
            let seguidos: Vec<u32> = (0..dentro.len() as u32).collect();
            if !dentro.is_empty() {
                self.trama(&dentro, &seguidos, color, al_plano, familias);
            }
            self.recorte = Some(r);
            return;
        }
        let mut caja = None;
        for p in puntos {
            crecer(&mut caja, *p);
        }
        let Some(caja) = caja else { return };
        let centro = [(caja[0] + caja[2]) / 2.0, (caja[1] + caja[3]) / 2.0];
        // Inversa de la 2x2 [a b; c d] (columnas: ejes x e y del sombreado).
        let [a, b, c, d, tx, ty] = al_plano;
        let det = a * d - b * c;
        if det.abs() < 1e-300 || !det.is_finite() {
            return;
        }
        let inv = [d / det, -b / det, -c / det, a / det];
        // El centro en el sistema del sombreado.
        let (ux, uy) = (centro[0] - tx, centro[1] - ty);
        let centro_local = [inv[0] * ux + inv[1] * uy, inv[2] * ux + inv[3] * uy];
        let escala = det.abs().sqrt();
        let id = self.tramas.len() as u32;
        let desde_fam = self.familias.len() as u32;
        let mut paso_min = f64::MAX;
        for f in familias.iter().take(32) {
            let dir = [f.angulo.cos(), f.angulo.sin()];
            let n = [-dir[1], dir[0]];
            let paso = f.desplazamiento[0] * n[0] + f.desplazamiento[1] * n[1];
            if paso.abs() < 1e-12 || !paso.is_finite() {
                continue;
            }
            let corr = f.desplazamiento[0] * dir[0] + f.desplazamiento[1] * dir[1];
            // La base, llevada a la raya mas cercana al centro: asi lo que se
            // resta en la tarjeta son numeros pequenos.
            let (vx, vy) = (centro_local[0] - f.base[0], centro_local[1] - f.base[1]);
            let k = ((vx * n[0] + vy * n[1]) / paso).round();
            let base = [
                f.base[0] + k * f.desplazamiento[0] - centro_local[0],
                f.base[1] + k * f.desplazamiento[1] - centro_local[1],
            ];
            let mut trazos = [0f32; 8];
            let nt = f.trazos.len().min(8);
            for (i, t) in f.trazos.iter().take(8).enumerate() {
                trazos[i] = *t as f32;
            }
            let largo: f64 = f.trazos.iter().take(8).map(|t| t.abs()).sum();
            paso_min = paso_min.min(paso.abs() * escala);
            self.familias.push(Familia {
                base: [base[0] as f32, base[1] as f32],
                dir: [dir[0] as f32, dir[1] as f32],
                paso: paso as f32,
                corrimiento: corr as f32,
                largo: largo as f32,
                n: nt as u32,
                trazos,
            });
        }
        let cuantas = self.familias.len() as u32 - desde_fam;
        if cuantas == 0 {
            return;
        }
        self.tramas.push((centro, inv, escala, desde_fam, cuantas));
        let desde = self.triangulos_trama.len() as u32;
        let base = self.puntos_trama.len() as u32;
        for p in puntos {
            self.puntos_trama.push((*p, color, id));
        }
        for tri in indices.chunks_exact(3) {
            if tri.iter().all(|&i| (i as usize) < puntos.len()) {
                self.triangulos_trama.extend(tri.iter().map(|&i| base + i));
            }
        }
        self.sumar_caja(caja);
        let _ = paso_min;
        self.piezas_tr.push(Pieza {
            desde,
            cuantos: self.triangulos_trama.len() as u32 - desde,
            caja,
            nivel: nivel_de(lado(&caja)),
            clase: 0,
        });
    }

    /// Un circulo o un arco (ya en el plano): `barrido` de 2π es entero.
    pub fn arco(&mut self, centro: [f64; 2], radio: f64, inicio: f64, barrido: f64, color: u32) {
        if !valido(centro) || !(radio > 0.0) || !radio.is_finite() || self.lleno() {
            return;
        }
        // Con recorte, sigue exacto: partido por donde cruza el borde.
        if let Some(r) = self.recorte.take() {
            for (ini, barre) in r.arcos(centro, radio, inicio, barrido) {
                self.arco(centro, radio, ini, barre, color);
            }
            self.recorte = Some(r);
            return;
        }
        let caja = [
            centro[0] - radio,
            centro[1] - radio,
            centro[0] + radio,
            centro[1] + radio,
        ];
        self.sumar_caja(caja);
        let i = self.arcos.len() as u32;
        self.arcos.push((centro, radio, inicio, barrido, color));
        self.piezas_ar.push(Pieza {
            desde: i,
            cuantos: 1,
            caja,
            nivel: nivel_de(radio * 2.0),
            clase: 0,
        });
    }

    /// El numero de una letra distinta (fuente y caracter); la rellena con
    /// `malla` la primera vez. `rayas`: la malla son pares de puntos.
    pub fn glifo(
        &mut self,
        fuente: u32,
        ch: char,
        rayas: bool,
        malla: impl FnOnce() -> Vec<[f32; 2]>,
    ) -> u32 {
        if let Some(g) = self.glifo_de.get(&(fuente, ch)) {
            return *g;
        }
        let m = malla();
        let desde = self.malla_letras.len() as u32;
        self.malla_letras.extend_from_slice(&m);
        let g = self.glifos.len() as u32;
        self.glifos.push([
            desde,
            m.len() as u32 | if rayas { GLIFO_DE_RAYAS } else { 0 },
        ]);
        self.glifo_de.insert((fuente, ch), g);
        g
    }

    /// Una letra puesta: `pos` en el plano y `m` (2x2) de em al plano.
    /// `alto` es el del texto, para no dibujarla si de lejos no se ve.
    pub fn letra(&mut self, glifo: u32, pos: [f64; 2], m: [f64; 4], color: u32, alto: f64) {
        let Some(&[_, n]) = self.glifos.get(glifo as usize) else {
            return;
        };
        let rayas = n & GLIFO_DE_RAYAS;
        let n = n & !GLIFO_DE_RAYAS;
        if n == 0 || !valido(pos) || self.lleno() {
            return;
        }
        // Con recorte: entera dentro, se queda; fuera, se va; a caballo, su
        // malla pasa a rayas o rellenos recortados (ver
        // [`crate::recorte::Recorte::letra`]).
        if let Some(r) = self.recorte.take() {
            let que = r.letra(pos, m);
            if que == crate::recorte::Letra::Dentro {
                self.letra(glifo, pos, m, color, alto);
            } else if que == crate::recorte::Letra::ACaballo {
                let suya = self
                    .glifos
                    .get(glifo as usize)
                    .map(|g| g[0] as usize)
                    .and_then(|d| self.malla_letras.get(d..d + n as usize))
                    .map(<[_]>::to_vec);
                if let Some(malla) = suya {
                    let pts: Vec<[f64; 2]> = malla
                        .iter()
                        .map(|q| {
                            [
                                pos[0] + m[0] * q[0] as f64 + m[1] * q[1] as f64,
                                pos[1] + m[2] * q[0] as f64 + m[3] * q[1] as f64,
                            ]
                        })
                        .collect();
                    self.recorte = Some(r);
                    if rayas != 0 {
                        for par in pts.chunks_exact(2) {
                            self.polilinea(par, color, Some(alto));
                        }
                    } else {
                        self.triangulos(&pts, color, Some(alto));
                    }
                    return;
                }
            }
            self.recorte = Some(r);
            return;
        }
        // La caja de la letra: su em cuadrado llevado al plano.
        let mut caja = None;
        for (x, y) in [(0.0, -0.25), (1.0, -0.25), (0.0, 1.0), (1.0, 1.0)] {
            crecer(
                &mut caja,
                [pos[0] + m[0] * x + m[1] * y, pos[1] + m[2] * x + m[3] * y],
            );
        }
        let caja = caja.unwrap_or_default();
        self.sumar_caja(caja);
        let i = self.letras.len() as u32;
        self.letras.push((
            pos,
            [m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32],
            color,
            glifo,
        ));
        self.piezas_le.push(Pieza {
            desde: i,
            cuantos: 1,
            caja,
            nivel: nivel_de(alto),
            clase: clase_de(n) | rayas,
        });
    }

    pub fn no_dibujado(&mut self, tipo: &str) {
        *self.sin_dibujar.entry(tipo.to_string()).or_default() += 1;
    }

    /// Lo ordena todo y lo pasa a `f32` respecto al centro.
    pub fn terminar(mut self) -> Modelo {
        // Rayas, rellenos y arcos. Las letras no (una letra suelta de una
        // palabra no dice nada) ni los sombreados con patron.
        testigos(&mut self.piezas_l);
        testigos(&mut self.piezas_t);
        testigos(&mut self.piezas_ar);
        let Some(caja) = self.caja else {
            return Modelo {
                sin_dibujar: self.sin_dibujar.into_iter().collect(),
                ..Default::default()
            };
        };
        let util = self.caja_util(caja);
        let origen = [(util[0] + util[2]) / 2.0, (util[1] + util[3]) / 2.0];
        let rel = |c: [f64; 4]| -> [f32; 4] {
            [
                (c[0] - origen[0]) as f32,
                (c[1] - origen[1]) as f32,
                (c[2] - origen[0]) as f32,
                (c[3] - origen[1]) as f32,
            ]
        };
        // **Celdas cuadradas** (como Android ee72f73c, 10-nov-2026, el P40 del
        // usuario con una tira de secciones de 2,1 km x 75 m): con 24 x 24
        // sobre la caja, cada celda media 88 m x 3 m y una vista de 10 m de
        // ancho mandaba a la tarjeta lo de 90 a 180 m. Ahora unas [`CELDAS`]
        // del mismo lado, sea cual sea la forma del plano, en orden de Morton.
        let (ancho, alto) = ((util[2] - util[0]).max(1e-9), (util[3] - util[1]).max(1e-9));
        let lado = (ancho * alto / CELDAS)
            .sqrt()
            .max(ancho.max(alto) / LADO_MAX as f64);
        let (nx, ny) = (
            ((ancho / lado).ceil() as u32).clamp(1, LADO_MAX),
            ((alto / lado).ceil() as u32).clamp(1, LADO_MAX),
        );
        let celda = |c: &[f64; 4]| -> u32 {
            let cx = (((c[0] + c[2]) / 2.0 - util[0]) / ancho * nx as f64)
                .clamp(0.0, nx as f64 - 1.0) as u32;
            let cy = (((c[1] + c[3]) / 2.0 - util[1]) / alto * ny as f64)
                .clamp(0.0, ny as f64 - 1.0) as u32;
            morton(cx, cy)
        };
        // Ordena las piezas por (nivel de mayor a menor, clase, celda) y
        // devuelve el nuevo orden de sus trozos y los tramos. La clase antes
        // que la celda (como Android): asi las celdas vecinas de una misma
        // clase de letras van seguidas y se dibujan de una vez.
        let ordenar = |piezas: Vec<Pieza>| -> (Vec<(u32, u32)>, Vec<Tramo>) {
            // Una clave de 128 bits por pieza (nivel al reves, clase, celda y
            // su sitio, que deja las iguales en el orden en que llegaron):
            // se ordenan numeros, sin comparar tuplas ni mover piezas.
            let mut claves: Vec<u128> = piezas
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let nivel = u128::from(!((p.nivel as u32) ^ 0x8000_0000));
                    nivel << 96
                        | u128::from(p.clase) << 64
                        | u128::from(celda(&p.caja)) << 32
                        | i as u128
                })
                .collect();
            claves.sort_unstable();
            let piezas: Vec<(i32, u32, Pieza)> = claves
                .iter()
                .map(|&k| {
                    let p = piezas[(k as u32) as usize];
                    (p.nivel, celda(&p.caja), p)
                })
                .collect();
            let mut orden = Vec::with_capacity(piezas.len());
            let mut tramos: Vec<Tramo> = Vec::new();
            let mut actual: Option<(i32, u32, Tramo)> = None;
            let mut puesto = 0u32;
            for (nivel, c, p) in piezas {
                orden.push((p.desde, p.cuantos));
                let pc = rel(p.caja);
                match &mut actual {
                    Some((n, cc, t)) if *n == nivel && *cc == c && t.clase == p.clase => {
                        t.cuantos += p.cuantos;
                        t.caja = [
                            t.caja[0].min(pc[0]),
                            t.caja[1].min(pc[1]),
                            t.caja[2].max(pc[2]),
                            t.caja[3].max(pc[3]),
                        ];
                    }
                    _ => {
                        if let Some((_, _, t)) = actual.take() {
                            tramos.push(t);
                        }
                        actual = Some((
                            nivel,
                            c,
                            Tramo {
                                desde: puesto,
                                cuantos: p.cuantos,
                                caja: pc,
                                tamano: 2f32.powi(nivel.max(-126)),
                                clase: p.clase,
                            },
                        ));
                    }
                }
                puesto += p.cuantos;
            }
            if let Some((_, _, t)) = actual {
                tramos.push(t);
            }
            (orden, tramos)
        };
        let reordenar = |orden: &[(u32, u32)], fuente: &[u32]| -> Vec<u32> {
            let mut v = Vec::with_capacity(fuente.len());
            for &(d, n) in orden {
                v.extend_from_slice(&fuente[d as usize..(d + n) as usize]);
            }
            v
        };
        let (ol, tramos_lineas) = ordenar(self.piezas_l);
        let lineas = reordenar(&ol, &self.lineas);
        let (ot, tramos_triangulos) = ordenar(self.piezas_t);
        let triangulos = reordenar(&ot, &self.triangulos);
        let (otr, tramos_trama) = ordenar(self.piezas_tr);
        let triangulos_trama = reordenar(&otr, &self.triangulos_trama);
        let (ole, tramos_letras) = ordenar(self.piezas_le);
        let (oar, tramos_arcos) = ordenar(self.piezas_ar);
        let arcos = oar
            .iter()
            .map(|&(d, _)| {
                let (c, r, a0, b, color) = self.arcos[d as usize];
                Arco {
                    centro: [(c[0] - origen[0]) as f32, (c[1] - origen[1]) as f32],
                    radio: r as f32,
                    inicio: a0 as f32,
                    barrido: b as f32,
                    color,
                    relleno: [0; 2],
                }
            })
            .collect();
        let letras = ole
            .iter()
            .map(|&(d, _)| {
                let (p, m, color, glifo) = self.letras[d as usize];
                Letra {
                    pos: [(p[0] - origen[0]) as f32, (p[1] - origen[1]) as f32],
                    m,
                    color,
                    glifo,
                }
            })
            .collect();
        let vertices = self
            .puntos
            .iter()
            .map(|(p, c)| Vertice {
                x: (p[0] - origen[0]) as f32,
                y: (p[1] - origen[1]) as f32,
                color: *c,
            })
            .collect();
        let vertices_trama = self
            .puntos_trama
            .iter()
            .map(|(p, c, t)| VerticeTrama {
                x: (p[0] - origen[0]) as f32,
                y: (p[1] - origen[1]) as f32,
                color: *c,
                trama: *t,
            })
            .collect();
        let tramas = self
            .tramas
            .iter()
            .map(|(c, inv, e, d, n)| Trama {
                centro: [(c[0] - origen[0]) as f32, (c[1] - origen[1]) as f32],
                inversa: [inv[0] as f32, inv[1] as f32, inv[2] as f32, inv[3] as f32],
                escala: *e as f32,
                desde: *d,
                cuantas: *n,
            })
            .collect();
        Modelo {
            origen,
            caja: rel(caja),
            vertices,
            lineas,
            triangulos,
            tramos_lineas,
            tramos_triangulos,
            vertices_trama,
            triangulos_trama,
            tramos_trama,
            tramas,
            familias: self.familias,
            malla_letras: self.malla_letras,
            glifos: self.glifos,
            letras,
            tramos_letras,
            arcos,
            tramos_arcos,
            unidades: self.unidades,
            sin_dibujar: self.sin_dibujar.into_iter().collect(),
            civil: None,
            presentaciones: Vec::new(),
        }
    }
}

/// **Lo que se ve, en tandas** (como `ModeloCad.Tramos.tandas` de Android,
/// 10-nov-2026): como `gpu::visibles`, pero solo junta los tramos seguidos de
/// la misma clase (las letras de una clase se dibujan con el mismo numero de
/// vertices). Da `(desde, cuantos, clase)`.
pub fn tandas(tramos: &[Tramo], caja: &[f32; 4], minimo: f32) -> Vec<(u32, u32, u32)> {
    let mut out: Vec<(u32, u32, u32)> = Vec::new();
    let corta =
        |a: &[f32; 4]| a[0] <= caja[2] && a[2] >= caja[0] && a[1] <= caja[3] && a[3] >= caja[1];
    for t in tramos {
        if t.tamano < minimo || !corta(&t.caja) {
            continue;
        }
        match out.last_mut() {
            Some((d, n, c)) if *c == t.clase && *d + *n == t.desde => *n += t.cuantos,
            _ => out.push((t.desde, t.cuantos, t.clase)),
        }
    }
    out
}

/// Desde cuanta [`Modelo::carga`] un plano es [`Modelo::pesado`] (la de
/// Android: la mitad de la del plano de secciones del P40 del usuario).
pub const PESADO: u64 = 3_000_000;

/// Cuantas celdas tiene la rejilla de lo que se ve (cuadradas: ver
/// `terminar`).
const CELDAS: f64 = 1024.0;
/// Las celdas de un lado como mucho (la clave de Morton cabe en 24 bits).
const LADO_MAX: u32 = 4096;

/// La celda (x, y) en orden de Morton: las celdas vecinas quedan cerca en
/// el orden, y lo que se ve de un trozo del plano sale en pocos tramos
/// seguidos (pocos dibujos), sea el plano alto o apaisado.
fn morton(x: u32, y: u32) -> u32 {
    let separar = |mut v: u32| {
        v &= 0xffff;
        v = (v | v << 8) & 0x00ff_00ff;
        v = (v | v << 4) & 0x0f0f_0f0f;
        v = (v | v << 2) & 0x3333_3333;
        (v | v << 1) & 0x5555_5555
    };
    separar(x) | separar(y) << 1
}

/// Las letras se dibujan todas con el mismo numero de vertices dentro de un
/// tramo: se agrupan por el que necesitan, redondeado a potencias de dos o a
/// vez y media una (como Android ee72f73c: 24, 32, 48, 64, 96…). Con solo
/// potencias de dos la tarjeta hacia de media 1,45 veces los vertices de
/// verdad (las TrueType de un plano de secciones: unos 90 por letra, y se
/// pedian 128).
fn clase_de(n: u32) -> u32 {
    let n = n.max(24);
    let p = n.next_power_of_two();
    if n <= p / 4 * 3 { p / 4 * 3 } else { p }
}

// ------------------------------------------------------------- guardar

/// 7: el origen va en el centro de lo que importa, no en el de la caja.
const MAGIA: &[u8; 8] = b"PXCAD\0\0\x07";

/// Escribe y lee todo como palabras de 4 bytes (lo que tambien se sube a la
/// tarjeta tal cual).
trait Palabras: Sized {
    const N: usize;
    fn poner(&self, v: &mut Vec<u32>);
    fn tomar(p: &[u32]) -> Self;
}

fn f(x: f32) -> u32 {
    x.to_bits()
}
fn g(x: u32) -> f32 {
    f32::from_bits(x)
}

impl Palabras for Vertice {
    const N: usize = 3;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([f(self.x), f(self.y), self.color]);
    }
    fn tomar(p: &[u32]) -> Self {
        Vertice {
            x: g(p[0]),
            y: g(p[1]),
            color: p[2],
        }
    }
}
impl Palabras for VerticeTrama {
    const N: usize = 4;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([f(self.x), f(self.y), self.color, self.trama]);
    }
    fn tomar(p: &[u32]) -> Self {
        VerticeTrama {
            x: g(p[0]),
            y: g(p[1]),
            color: p[2],
            trama: p[3],
        }
    }
}
impl Palabras for Trama {
    const N: usize = 9;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([f(self.centro[0]), f(self.centro[1])]);
        v.extend(self.inversa.map(f));
        v.extend([f(self.escala), self.desde, self.cuantas]);
    }
    fn tomar(p: &[u32]) -> Self {
        Trama {
            centro: [g(p[0]), g(p[1])],
            inversa: [g(p[2]), g(p[3]), g(p[4]), g(p[5])],
            escala: g(p[6]),
            desde: p[7],
            cuantas: p[8],
        }
    }
}
impl Palabras for Familia {
    const N: usize = 16;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([
            f(self.base[0]),
            f(self.base[1]),
            f(self.dir[0]),
            f(self.dir[1]),
            f(self.paso),
            f(self.corrimiento),
            f(self.largo),
            self.n,
        ]);
        v.extend(self.trazos.map(f));
    }
    fn tomar(p: &[u32]) -> Self {
        let mut trazos = [0f32; 8];
        for i in 0..8 {
            trazos[i] = g(p[8 + i]);
        }
        Familia {
            base: [g(p[0]), g(p[1])],
            dir: [g(p[2]), g(p[3])],
            paso: g(p[4]),
            corrimiento: g(p[5]),
            largo: g(p[6]),
            n: p[7],
            trazos,
        }
    }
}
impl Palabras for Letra {
    const N: usize = 8;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([f(self.pos[0]), f(self.pos[1])]);
        v.extend(self.m.map(f));
        v.extend([self.color, self.glifo]);
    }
    fn tomar(p: &[u32]) -> Self {
        Letra {
            pos: [g(p[0]), g(p[1])],
            m: [g(p[2]), g(p[3]), g(p[4]), g(p[5])],
            color: p[6],
            glifo: p[7],
        }
    }
}
impl Palabras for Arco {
    const N: usize = 8;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([
            f(self.centro[0]),
            f(self.centro[1]),
            f(self.radio),
            f(self.inicio),
            f(self.barrido),
            self.color,
            0,
            0,
        ]);
    }
    fn tomar(p: &[u32]) -> Self {
        Arco {
            centro: [g(p[0]), g(p[1])],
            radio: g(p[2]),
            inicio: g(p[3]),
            barrido: g(p[4]),
            color: p[5],
            relleno: [0; 2],
        }
    }
}
impl Palabras for Tramo {
    const N: usize = 8;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend([self.desde, self.cuantos]);
        v.extend(self.caja.map(f));
        v.extend([f(self.tamano), self.clase]);
    }
    fn tomar(p: &[u32]) -> Self {
        Tramo {
            desde: p[0],
            cuantos: p[1],
            caja: [g(p[2]), g(p[3]), g(p[4]), g(p[5])],
            tamano: g(p[6]),
            clase: p[7],
        }
    }
}
impl Palabras for u32 {
    const N: usize = 1;
    fn poner(&self, v: &mut Vec<u32>) {
        v.push(*self);
    }
    fn tomar(p: &[u32]) -> Self {
        p[0]
    }
}
impl Palabras for [f32; 2] {
    const N: usize = 2;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend(self.map(f));
    }
    fn tomar(p: &[u32]) -> Self {
        [g(p[0]), g(p[1])]
    }
}
impl Palabras for [u32; 2] {
    const N: usize = 2;
    fn poner(&self, v: &mut Vec<u32>) {
        v.extend(*self);
    }
    fn tomar(p: &[u32]) -> Self {
        [p[0], p[1]]
    }
}

fn poner_lista<T: Palabras>(v: &mut Vec<u32>, l: &[T]) {
    v.push(l.len() as u32);
    for x in l {
        x.poner(v);
    }
}

struct Lector<'a> {
    p: &'a [u32],
    i: usize,
}

impl Lector<'_> {
    fn uno(&mut self) -> Option<u32> {
        let x = *self.p.get(self.i)?;
        self.i += 1;
        Some(x)
    }
    fn lista<T: Palabras>(&mut self) -> Option<Vec<T>> {
        let n = self.uno()? as usize;
        let fin = self.i.checked_add(n.checked_mul(T::N)?)?;
        let trozo = self.p.get(self.i..fin)?;
        self.i = fin;
        Some(trozo.chunks_exact(T::N).map(T::tomar).collect())
    }
}

impl Modelo {
    /// En bytes, para la cache (`<raiz>/cache/cad/`): abrir otra vez el
    /// mismo plano es leer esto, sin volver a pasar por el DWG.
    pub fn a_bytes(&self) -> Vec<u8> {
        let mut w: Vec<u32> = Vec::with_capacity(self.bytes_gpu() / 4 + 64);
        w.extend([
            self.origen[0].to_bits() as u32,
            (self.origen[0].to_bits() >> 32) as u32,
        ]);
        w.extend([
            self.origen[1].to_bits() as u32,
            (self.origen[1].to_bits() >> 32) as u32,
        ]);
        w.extend(self.caja.map(f));
        poner_lista(&mut w, &self.vertices);
        poner_lista(&mut w, &self.lineas);
        poner_lista(&mut w, &self.triangulos);
        poner_lista(&mut w, &self.tramos_lineas);
        poner_lista(&mut w, &self.tramos_triangulos);
        poner_lista(&mut w, &self.vertices_trama);
        poner_lista(&mut w, &self.triangulos_trama);
        poner_lista(&mut w, &self.tramos_trama);
        poner_lista(&mut w, &self.tramas);
        poner_lista(&mut w, &self.familias);
        poner_lista(&mut w, &self.malla_letras);
        poner_lista(&mut w, &self.glifos);
        poner_lista(&mut w, &self.letras);
        poner_lista(&mut w, &self.tramos_letras);
        poner_lista(&mut w, &self.arcos);
        poner_lista(&mut w, &self.tramos_arcos);
        w.push(self.unidades);
        w.push(self.sin_dibujar.len() as u32);
        for (t, n) in &self.sin_dibujar {
            let b = t.as_bytes();
            w.push(b.len() as u32);
            for trozo in b.chunks(4) {
                let mut x = [0u8; 4];
                x[..trozo.len()].copy_from_slice(trozo);
                w.push(u32::from_le_bytes(x));
            }
            w.push(*n);
        }
        let mut b = Vec::with_capacity(8 + w.len() * 4);
        b.extend_from_slice(MAGIA);
        for x in w {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b
    }

    pub fn de_bytes(b: &[u8]) -> Option<Modelo> {
        if b.len() < 8 || &b[..8] != MAGIA || (b.len() - 8) % 4 != 0 {
            return None;
        }
        let w: Vec<u32> = b[8..]
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        let mut r = Lector { p: &w, i: 0 };
        let o0 = f64::from_bits(r.uno()? as u64 | (r.uno()? as u64) << 32);
        let o1 = f64::from_bits(r.uno()? as u64 | (r.uno()? as u64) << 32);
        let caja = [g(r.uno()?), g(r.uno()?), g(r.uno()?), g(r.uno()?)];
        let m = Modelo {
            origen: [o0, o1],
            caja,
            vertices: r.lista()?,
            lineas: r.lista()?,
            triangulos: r.lista()?,
            tramos_lineas: r.lista()?,
            tramos_triangulos: r.lista()?,
            vertices_trama: r.lista()?,
            triangulos_trama: r.lista()?,
            tramos_trama: r.lista()?,
            tramas: r.lista()?,
            familias: r.lista()?,
            malla_letras: r.lista()?,
            glifos: r.lista()?,
            letras: r.lista()?,
            tramos_letras: r.lista()?,
            arcos: r.lista()?,
            tramos_arcos: r.lista()?,
            unidades: r.uno()?,
            sin_dibujar: {
                let n = r.uno()? as usize;
                let mut v = Vec::new();
                for _ in 0..n.min(10_000) {
                    let largo = r.uno()? as usize;
                    let mut bytes = Vec::new();
                    for _ in 0..largo.div_ceil(4) {
                        bytes.extend_from_slice(&r.uno()?.to_le_bytes());
                    }
                    bytes.truncate(largo);
                    v.push((String::from_utf8_lossy(&bytes).into_owned(), r.uno()?));
                }
                v
            },
            civil: None,
            presentaciones: Vec::new(),
        };
        m.valido().then_some(m)
    }

    /// Que ningun indice se salga: una cache rota no tumba la tarjeta.
    pub fn valido(&self) -> bool {
        let nv = self.vertices.len() as u32;
        let nt = self.vertices_trama.len() as u32;
        let ok_tramos = |t: &[Tramo], n: usize| {
            t.iter()
                .all(|t| (t.desde as usize + t.cuantos as usize) <= n)
        };
        self.lineas.iter().all(|&i| i == CORTE || i < nv)
            && self.triangulos.iter().all(|&i| i < nv)
            && self.triangulos_trama.iter().all(|&i| i < nt)
            && self
                .vertices_trama
                .iter()
                .all(|v| (v.trama as usize) < self.tramas.len())
            && self
                .tramas
                .iter()
                .all(|t| (t.desde as usize + t.cuantas as usize) <= self.familias.len())
            && self.glifos.iter().all(|g| {
                (g[0] as usize + (g[1] & !GLIFO_DE_RAYAS) as usize) <= self.malla_letras.len()
            })
            && self
                .letras
                .iter()
                .all(|l| (l.glifo as usize) < self.glifos.len())
            && ok_tramos(&self.tramos_lineas, self.lineas.len())
            && ok_tramos(&self.tramos_triangulos, self.triangulos.len())
            && ok_tramos(&self.tramos_trama, self.triangulos_trama.len())
            && ok_tramos(&self.tramos_letras, self.letras.len())
            && ok_tramos(&self.tramos_arcos, self.arcos.len())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_una_tira_larga_las_celdas_son_cuadradas_y_una_vista_pequena_ve_poco() {
        // Las secciones del P40 del usuario (10-nov-2026): 2 km de largo y 20 m
        // de alto, una raya de 1 m cada medio metro. Con la rejilla de 24 x 24
        // cada celda media 83 m de largo.
        let mut c = Constructor::nuevo();
        for i in 0..4000 {
            let x = i as f64 * 0.5;
            for k in 0..4 {
                c.polilinea(
                    &[[x, k as f64 * 5.0], [x + 0.4, k as f64 * 5.0 + 0.6]],
                    0xff00_00ff,
                    None,
                );
            }
        }
        let m = c.terminar();
        let lado = (2000.0f32 * 15.6 / CELDAS as f32).sqrt();
        // (Las de los extremos no: lo que cae fuera de la caja util va a la
        // celda del borde.)
        let anchas = m
            .tramos_lineas
            .iter()
            .filter(|t| t.caja[2] - t.caja[0] > lado + 1.0)
            .count();
        assert!(
            anchas * 50 < m.tramos_lineas.len(),
            "{anchas} de {}",
            m.tramos_lineas.len()
        );
        // Una vista de 10 x 20 m: lo que llega a ella es poco mas que lo que
        // cae dentro.
        let v = [-5.0f32, -10.0, 5.0, 10.0];
        let vistas: usize = m
            .tramos_lineas
            .iter()
            .filter(|t| {
                !(t.caja[0] > v[2] || t.caja[2] < v[0] || t.caja[1] > v[3] || t.caja[3] < v[1])
            })
            .map(|t| t.cuantos as usize)
            .sum();
        let total = m.lineas.len();
        assert!(vistas * 50 < total, "{vistas} de {total}");
        // Caso negativo: las celdas no se cuentan a millones en un plano que
        // es casi una raya.
        let mut c = Constructor::nuevo();
        for i in 0..300 {
            c.polilinea(&[[i as f64, 0.0], [i as f64 + 0.5, 0.0]], 0xff00_00ff, None);
        }
        assert!(c.terminar().tramos_lineas.len() <= 300);
    }

    #[test]
    fn las_clases_de_letras_van_de_potencia_en_vez_y_media() {
        let v: Vec<u32> = [1, 24, 25, 33, 48, 49, 90, 96, 97, 129]
            .iter()
            .map(|&n| clase_de(n))
            .collect();
        assert_eq!(v, [24, 24, 32, 48, 48, 64, 96, 96, 128, 192]);
        // Nunca menos vertices de los que tiene la letra.
        assert!((1..2000).all(|n| clase_de(n) >= n));
    }

    #[test]
    fn el_orden_de_morton_deja_juntas_las_celdas_vecinas() {
        assert_eq!(
            (
                morton(0, 0),
                morton(1, 0),
                morton(0, 1),
                morton(1, 1),
                morton(2, 0)
            ),
            (0, 1, 2, 3, 4)
        );
        assert!(morton(4095, 4095) < 1 << 24);
    }

    #[test]
    fn las_letras_seguidas_de_una_clase_van_en_una_tanda() {
        let t = |desde, cuantos, clase, x: f32| Tramo {
            desde,
            cuantos,
            caja: [x, 0.0, x + 1.0, 1.0],
            tamano: 10.0,
            clase,
        };
        let tramos = [
            t(0, 4, 32, 0.0),
            t(4, 2, 32, 1.0),
            t(6, 3, 48, 2.0),
            t(9, 1, 48, 50.0),
            t(10, 5, 48, 3.0),
        ];
        let v = tandas(&tramos, &[0.0, 0.0, 10.0, 10.0], 1.0);
        // El de fuera corta la tanda (no son seguidos en el monton).
        assert_eq!(v, vec![(0, 6, 32), (6, 3, 48), (10, 5, 48)]);
        // Caso negativo: lo pequeno no se dibuja.
        assert!(tandas(&tramos, &[0.0, 0.0, 10.0, 10.0], 20.0).is_empty());
    }

    #[test]
    fn un_objeto_suelto_a_kilometros_no_cuenta_para_encuadrar() {
        // El plano de demolicion del usuario: todo en una esquina de 1,5 km
        // y dos cositas a 340 km, en la otra.
        let mut c = Constructor::nuevo();
        for i in 0..400 {
            let x = -170_000.0 + (i % 20) as f64 * 70.0;
            let y = -35_000.0 + (i / 20) as f64 * 40.0;
            c.polilinea(&[[x, y], [x + 50.0, y + 20.0]], 0xff00_00ff, None);
        }
        c.polilinea(
            &[[170_600.0, 35_000.0], [170_700.0, 35_200.0]],
            0xff00_00ff,
            None,
        );
        let m = c.terminar();
        let u = m.caja_util();
        assert!(
            u[2] - u[0] < 3_000.0 && u[3] - u[1] < 3_000.0,
            "{u:?} de {:?}",
            m.caja
        );
        // Caso negativo: un plano normal (pocos puntos) se encuadra entero.
        let mut c = Constructor::nuevo();
        c.polilinea(&[[0.0, 0.0], [100.0, 50.0]], 0xff00_00ff, None);
        let m = c.terminar();
        assert_eq!(m.caja_util(), m.caja);
    }

    #[test]
    fn un_bloque_entero_lejos_tampoco_cuenta_y_se_sabe_que_hay_algo_lejos() {
        // Android 0.254: lo que los percentiles no quitaban, un 5 % de las
        // rayas juntas a 500 km.
        let mut c = Constructor::nuevo();
        for i in 0..400 {
            let x = (i % 20) as f64 * 10.0;
            let y = (i / 20) as f64 * 5.0;
            c.polilinea(&[[x, y], [x + 8.0, y + 3.0]], 0xff00_00ff, None);
        }
        for i in 0..20 {
            let x = 500_000.0 + i as f64 * 0.1;
            c.polilinea(&[[x, 500_000.0], [x, 500_002.0]], 0xff00_00ff, None);
        }
        let m = c.terminar();
        let u = m.caja_util();
        assert!(m.tiene_lo_lejano());
        assert!(u[2] - u[0] < 300.0 && u[3] - u[1] < 300.0, "{u:?}");
        assert!(m.caja[2] - m.caja[0] > 400_000.0);
        // Y un plano normal, sin nada lejos.
        let mut c = Constructor::nuevo();
        for i in 0..400 {
            let x = (i % 20) as f64 * 10.0;
            c.polilinea(&[[x, 0.0], [x + 8.0, 30.0]], 0xff00_00ff, None);
        }
        let m = c.terminar();
        assert!(!m.tiene_lo_lejano());
        assert!(!Modelo::default().tiene_lo_lejano());
    }

    #[test]
    fn un_objeto_suelto_lejos_no_quita_precision_al_plano() {
        // El plano de señalizacion del usuario (12-oct-2026): calles en UTM
        // (378 900, 8 285 000) y un cuadradito de 10 cm al doble de eso.
        let (x0, y0) = (378_900.123_4, 8_285_000.371_9);
        let mut puntos = Vec::new();
        let mut c = Constructor::nuevo();
        for i in 0..300 {
            let p = [x0 + (i % 20) as f64 * 3.17, y0 + (i / 20) as f64 * 0.659];
            let q = [p[0] + 0.413, p[1] + 0.251];
            c.polilinea(&[p, q], 0xff00_00ff, None);
            puntos.extend([p, q]);
        }
        let g = c.glifo(0, 'J', false, || vec![[0.0, 0.0], [0.5, 0.7], [0.1, 0.0]]);
        let letra = [378_979.965_3, 8_285_059.720_7];
        c.letra(g, letra, [0.92, 0.016, -0.016, 0.92], 0xffff_ffff, 0.66);
        let suelto = [
            [758_222.917, 16_570_059.798],
            [758_223.025, 16_570_059.798],
            [758_223.025, 16_570_059.690],
        ];
        c.polilinea(&suelto, 0xff00_00ff, None);
        let m = c.terminar();
        // La causa: con el origen en el centro de la caja, un f32 solo
        // distingue medio metro en el plano.
        let medio = [(x0 + suelto[0][0]) / 2.0, (y0 + suelto[0][1]) / 2.0];
        let viejo = puntos
            .iter()
            .map(|p| (((p[1] - medio[1]) as f32) as f64 + medio[1] - p[1]).abs())
            .fold(0.0, f64::max);
        assert!(viejo > 0.1, "{viejo}");
        // Con el origen en lo que importa, cada vertice vuelve a su sitio.
        let mut peor = 0.0f64;
        for (v, p) in m.vertices.iter().zip(puntos.iter()) {
            peor = peor
                .max((v.x as f64 + m.origen[0] - p[0]).abs())
                .max((v.y as f64 + m.origen[1] - p[1]).abs());
        }
        assert!(peor < 1e-3, "error de {peor} m");
        let l = m.letras[0];
        assert!(
            (l.pos[0] as f64 + m.origen[0] - letra[0]).abs() < 1e-3
                && (l.pos[1] as f64 + m.origen[1] - letra[1]).abs() < 1e-3
        );
        // Caso negativo: lo suelto no se pierde (solo va menos fino) y la
        // caja lo sigue contando.
        assert_eq!(m.vertices.len(), puntos.len() + suelto.len());
        let s = m.vertices[puntos.len()];
        assert!(
            (s.x as f64 + m.origen[0] - suelto[0][0]).abs() < 1.0
                && (s.y as f64 + m.origen[1] - suelto[0][1]).abs() < 1.0
        );
        assert!(m.caja[3] as f64 + m.origen[1] > 16_000_000.0);
        // Y la rejilla reparte el plano en celdas (con la caja entera, todo
        // caia en una y se dibujaba siempre entero).
        assert!(m.tramos_lineas.len() >= 4, "{}", m.tramos_lineas.len());
    }

    /// Lo que dibuja el visor con un tamano minimo: los vertices de las rayas
    /// de los tramos que llegan a el (como `Tramos.visibles` de la app).
    fn dibujadas(m: &Modelo, minimo: f32) -> usize {
        m.tramos_lineas
            .iter()
            .filter(|t| t.tamano >= minimo)
            .map(|t| {
                m.lineas[t.desde as usize..(t.desde + t.cuantos) as usize]
                    .iter()
                    .filter(|i| **i == CORTE)
                    .count()
            })
            .sum()
    }

    #[test]
    fn de_lo_pequeno_queda_un_testigo_en_cada_sitio() {
        // Mil rayitas de 1,5 (nivel 0: de 1 a 2) apretadas en 80 x 80, y diez
        // rayas grandes. Al mover el plano el visor sube el minimo: con 4
        // unidades por minimo, antes se iban las mil.
        let mut c = Constructor::nuevo();
        for i in 0..1000 {
            let (x, y) = ((i % 40) as f64 * 2.0, (i / 40) as f64 * 3.2);
            c.polilinea(&[[x, y], [x + 1.5, y]], 0xff00_00ff, None);
        }
        for i in 0..10 {
            c.polilinea(
                &[[0.0, i as f64 * 8.0], [80.0, i as f64 * 8.0]],
                0xff00_00ff,
                None,
            );
        }
        let m = c.terminar();
        assert!(m.valido());
        // Todo sigue ahi: las mismas rayas y vertices, solo en otros tramos.
        assert_eq!((m.vertices.len(), dibujadas(&m, 0.0)), (2020, 1010));
        // Quieto y de cerca (minimo 1): todas.
        assert_eq!(dibujadas(&m, 1.0), 1010);
        // En marcha (minimo 4): las grandes y un testigo por celda de 16 x 16
        // (5 x 5 celdas): 25, no ninguna.
        assert_eq!(dibujadas(&m, 4.0), 10 + 25);
        // Con minimo 2, ademas uno por cada uno de los otros tres cuartos de celda.
        assert_eq!(dibujadas(&m, 2.0), 10 + 25 + 75);
        // Caso negativo: mas lejos todavia (minimo 8) ya no queda ninguna
        // pequena: nunca se dibuja mas de un testigo por cada 4 minimos de lado.
        assert_eq!(dibujadas(&m, 8.0), 10);
        // Y una pieza sola en su sitio es su propio testigo.
        let mut c = Constructor::nuevo();
        c.polilinea(&[[0.0, 0.0], [1000.0, 0.0]], 0, None);
        c.arco([500.0, 300.0], 0.75, 0.0, 1.0, 0);
        let m = c.terminar();
        assert_eq!(m.tramos_arcos[0].tamano, 4.0);
    }

    fn de_prueba() -> Modelo {
        let mut c = Constructor::nuevo();
        c.polilinea(&[[0.0, 0.0], [1000.0, 0.0]], 0xff0000ff, None);
        c.polilinea(&[[10.0, 10.0], [10.5, 10.0]], 0xff00ff00, None);
        c.triangulos(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], 0xffffffff, None);
        c.trama(
            &[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]],
            &[0, 1, 2],
            0xff00ffff,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            &[FamiliaPlano {
                angulo: 0.0,
                base: [0.0, 0.0],
                desplazamiento: [0.0, 1.0],
                trazos: vec![],
            }],
        );
        let g = c.glifo(0, 'A', false, || vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]);
        assert_eq!(c.glifo(0, 'A', false, || panic!("ya estaba")), g);
        let r = c.glifo(1, 'L', true, || {
            vec![[0.0, 1.0], [0.0, 0.0], [0.0, 0.0], [0.5, 0.0]]
        });
        c.letra(r, [6.0, 5.0], [2.0, 0.0, 0.0, 2.0], 0xffffffff, 2.0);
        c.arco([3.0, 3.0], 2.0, 0.0, std::f64::consts::TAU, 0xff0000ff);
        c.unidades = 6;
        c.letra(g, [5.0, 5.0], [2.0, 0.0, 0.0, 2.0], 0xffffffff, 2.0);
        c.no_dibujado("SOLID3D");
        c.terminar()
    }

    #[test]
    fn lo_grande_va_antes_y_cada_tramo_sabe_su_caja() {
        let m = de_prueba();
        assert_eq!(m.origen, [500.0, 5.0]);
        assert_eq!(m.tramos_lineas.len(), 2);
        assert!(m.tramos_lineas[0].tamano > m.tramos_lineas[1].tamano);
        assert_eq!(m.tramos_lineas[0].caja, [-500.0, -5.0, 500.0, -5.0]);
        assert_eq!(m.lineas.iter().filter(|i| **i == CORTE).count(), 2);
        assert_eq!(m.triangulos.len(), 3);
        assert_eq!(
            (m.tramas.len(), m.familias.len(), m.triangulos_trama.len()),
            (1, 1, 3)
        );
        assert_eq!((m.glifos.len(), m.letras.len()), (2, 2));
        assert!(
            m.tramos_letras
                .iter()
                .any(|t| t.clase & GLIFO_DE_RAYAS != 0)
        );
        assert!(
            m.tramos_letras
                .iter()
                .any(|t| t.clase & GLIFO_DE_RAYAS == 0)
        );
        assert_eq!((m.arcos.len(), m.unidades), (1, 6));
        assert!(m.valido());
        // Casos negativos: lo que no es un numero no entra, y una linea de
        // un solo punto tampoco.
        let mut c = Constructor::nuevo();
        c.polilinea(&[[f64::NAN, 0.0], [1.0, 1.0]], 0, None);
        assert!(c.terminar().vacio());
    }

    #[test]
    fn la_base_del_patron_se_trae_cerca_del_centro() {
        let mut c = Constructor::nuevo();
        // Un sombreado lejos de su base (UTM): la base queda a menos de un paso.
        c.trama(
            &[[8_000_000.0, 0.0], [8_000_010.0, 0.0], [8_000_000.0, 10.0]],
            &[0, 1, 2],
            0,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            &[FamiliaPlano {
                angulo: 0.0,
                base: [0.0, 0.3],
                desplazamiento: [0.0, 1.0],
                trazos: vec![1.0, -1.0],
            }],
        );
        let m = c.terminar();
        assert!(
            m.familias[0].base[1].abs() <= 0.5 + 1e-6,
            "{:?}",
            m.familias[0]
        );
        assert_eq!(m.familias[0].largo, 2.0);
    }

    #[test]
    fn la_cache_vuelve_igual_y_rechaza_lo_roto() {
        let m = de_prueba();
        let b = m.a_bytes();
        assert_eq!(Modelo::de_bytes(&b), Some(m));
        assert_eq!(Modelo::de_bytes(&b[..b.len() - 4]), None);
        assert_eq!(Modelo::de_bytes(b"basura"), None);
    }
}
