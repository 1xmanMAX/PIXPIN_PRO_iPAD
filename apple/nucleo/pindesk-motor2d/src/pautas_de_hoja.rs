//! **Todas las pautas de hoja** (13-nov-2026, puerto de `motor/PautasDeHoja.kt`
//! y la pauta de cuaderno de `Cuaderno.kt` de Android 0.209–0.214). El
//! usuario, en el movil: «mas formatos de hoja: cuadriculada, de renglones
//! para caligrafia, de caligrafia china, octogonal, hexagonal… todos los
//! tipos de hoja posibles».
//!
//! ## Como se guarda
//!
//! En la hoja (`Extras::tipo_de_pauta`, la clave `tipoDePauta` del
//! `.excalidraw`) va **la clave** de [`TipoPauta`] —un texto— y en
//! `Extras::pauta` la mas parecida de las cuatro de siempre
//! ([`TipoPauta::compat`]). Un PinDesk de antes ignora la clave nueva y
//! pinta la de siempre mas parecida (un 田字格 sale a cuadros, una pauta de
//! caligrafia a rayas); uno de ahora que reciba una clave que no conoce hace
//! lo mismo. Con una de las cuatro de siempre, `tipoDePauta` no se escribe.
//!
//! ## Como se pinta
//!
//! Todo sale de aqui como rayas, puntos y circulos en coordenadas de escena
//! ([`Raya`]), medido en **milimetros de esa hoja** ([`milimetro_de`]): un
//! cuadro de 5 mm mide 5 mm en el PDF. La pantalla y el PDF pintan la misma
//! lista. De lejos se quitan las finas y, mas de lejos, todo
//! ([`nivel_de_detalle`]).

use std::collections::HashSet;
use std::f64::consts::PI;

use crate::elemento::{Elemento, PautaHoja, TamanoPapel};

/// Lo que mide de ancho una hoja A4 recien puesta (`marco::ANCHO_DE_LA_HOJA`).
pub const ANCHO_DEL_A4: f64 = 820.0;
/// Un milimetro de un A4 de [`ANCHO_DEL_A4`], en unidades de escena.
pub const MILIMETRO_DEL_CUADERNO: f64 = ANCHO_DEL_A4 / 210.0;
/// Por debajo de esto (px de pantalla) una raya fina ya no se ve: se quita.
pub const FINA_INVISIBLE_EN_PANTALLA: f64 = 4.0;
/// La raya roja del margen del papel de rayas, desde el canto izquierdo.
pub const MARGEN_DEL_RAYADO_MM: f64 = 25.0;
/// Los renglones en blanco arriba del papel de rayas: sitio para la fecha.
pub const RENGLONES_DE_CABECERA: u32 = 2;

/// En que apartado del selector sale cada pauta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrupoPauta {
    Basicas,
    Rayadas,
    Caligrafia,
    Oriental,
    Geometricas,
    Otras,
}

/// Que clase de raya es: se pintan con tinta distinta. `Media` es la de
/// cada 5 mm del milimetrado, `Guia` la de trazos (la media de la
/// caligrafia, la cruz del 田字格) y `Eje` los ejes de una hoja de graficas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClaseRaya {
    Fina,
    Media,
    Fuerte,
    Margen,
    Punto,
    Guia,
    Eje,
}

impl ClaseRaya {
    /// El color de la raya, `0xRRGGBB`, de dia o de noche (los del movil).
    pub fn color(self, noche: bool) -> u32 {
        match (self, noche) {
            (ClaseRaya::Fina, false) => 0xD2DCEA,
            (ClaseRaya::Fina, true) => 0x2E3848,
            (ClaseRaya::Media, false) => 0xBCCBE0,
            (ClaseRaya::Media, true) => 0x3B4860,
            (ClaseRaya::Fuerte, false) => 0xA9BCD8,
            (ClaseRaya::Fuerte, true) => 0x485A78,
            (ClaseRaya::Margen, false) => 0xEFA8A8,
            (ClaseRaya::Margen, true) => 0x7A3E48,
            (ClaseRaya::Punto, false) => 0x98A6BC,
            (ClaseRaya::Punto, true) => 0x5A6882,
            (ClaseRaya::Guia, false) => 0xB7C6DC,
            (ClaseRaya::Guia, true) => 0x3F4D66,
            (ClaseRaya::Eje, false) => 0x6F86AA,
            (ClaseRaya::Eje, true) => 0x7F93B5,
        }
    }

    /// Lo gruesa que se pinta, en px de pantalla (o unidades al exportar).
    pub fn grosor(self) -> f32 {
        match self {
            ClaseRaya::Fina | ClaseRaya::Guia => 0.8,
            ClaseRaya::Media => 1.0,
            ClaseRaya::Eje => 1.6,
            _ => 1.3,
        }
    }
}

/// Una raya de la pauta (o un punto, con `a == b`). Con `radio > 0` es un
/// circulo de centro `a` (el papel polar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Raya {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub clase: ClaseRaya,
    pub radio: f64,
}

macro_rules! pautas {
    ($( $v:ident, $clave:literal, $compat:ident, $grupo:ident, $fino:literal, $grueso:literal; )*) => {
        /// **Las pautas que puede traer una hoja** (28). Ver el modulo.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum TipoPauta { $( $v, )* }

        impl TipoPauta {
            pub const TODAS: &'static [TipoPauta] = &[ $( TipoPauta::$v, )* ];

            /// Lo que va en el archivo (`tipoDePauta`).
            pub fn clave(self) -> &'static str {
                match self { $( TipoPauta::$v => $clave, )* }
            }

            /// Lo que ve un PinDesk que no conoce la clave.
            pub fn compat(self) -> PautaHoja {
                match self { $( TipoPauta::$v => PautaHoja::$compat, )* }
            }

            pub fn grupo(self) -> GrupoPauta {
                match self { $( TipoPauta::$v => GrupoPauta::$grupo, )* }
            }

            /// El paso mas fino, en mm: desde que zoom se ven las finas.
            pub fn fino_mm(self) -> f64 {
                match self { $( TipoPauta::$v => $fino, )* }
            }

            /// El de las rayas que quedan de lejos, en mm.
            pub fn grueso_mm(self) -> f64 {
                match self { $( TipoPauta::$v => $grueso, )* }
            }
        }
    };
}

pautas! {
    Lisa, "lisa", Lisa, Basicas, 0.0, 0.0;
    Cuadros, "cuadros", Cuadros, Basicas, 5.0, 25.0;
    Cuadros1cm, "cuadros_1cm", Cuadros, Basicas, 10.0, 10.0;
    Milimetrado, "milimetrado", Cuadros, Basicas, 1.0, 10.0;
    Puntos, "puntos", Puntos, Basicas, 5.0, 5.0;
    Ejes, "ejes", Cuadros, Basicas, 5.0, 25.0;
    Rayada, "rayada", Rayada, Rayadas, 8.0, 8.0;
    RayadaEstrecha, "rayada_estrecha", Rayada, Rayadas, 7.1, 7.1;
    RayadaAncha, "rayada_ancha", Rayada, Rayadas, 8.7, 8.7;
    Tareas, "tareas", Rayada, Rayadas, 8.0, 8.0;
    Cornell, "cornell", Rayada, Rayadas, 7.1, 25.0;
    Caligrafia3, "caligrafia_3", Rayada, Caligrafia, 3.0, 18.0;
    Caligrafia4, "caligrafia_4", Rayada, Caligrafia, 4.0, 18.0;
    CaligrafiaInclinada, "caligrafia_inclinada", Rayada, Caligrafia, 4.0, 18.0;
    Tianzige, "tianzige", Cuadros, Oriental, 8.0, 16.0;
    Mizige, "mizige", Cuadros, Oriental, 8.0, 16.0;
    Jiugongge, "jiugongge", Cuadros, Oriental, 6.0, 18.0;
    Huigongge, "huigongge", Cuadros, Oriental, 6.0, 16.0;
    Genko, "genkoyoshi", Cuadros, Oriental, 8.0, 8.0;
    Isometrica, "isometrica", Cuadros, Geometricas, 5.0, 5.0;
    IsometricaPuntos, "isometrica_puntos", Puntos, Geometricas, 5.0, 5.0;
    Triangular, "triangular", Cuadros, Geometricas, 6.0, 6.0;
    Hexagonal, "hexagonal", Cuadros, Geometricas, 5.0, 5.0;
    Octogonal, "octogonal", Cuadros, Geometricas, 4.0, 4.0;
    Polar, "polar", Cuadros, Geometricas, 5.0, 50.0;
    Pentagrama, "pentagrama", Rayada, Otras, 2.0, 2.0;
    Semana, "semana", Lisa, Otras, 7.0, 40.0;
    Mes, "mes", Lisa, Otras, 25.0, 25.0;
}

impl TipoPauta {
    /// La de esa clave, o `None` si no se conoce (de un PinDesk mas nuevo).
    pub fn de_clave(clave: &str) -> Option<TipoPauta> {
        let c = clave.trim().to_lowercase();
        TipoPauta::TODAS.iter().copied().find(|t| t.clave() == c)
    }

    /// La de siempre que corresponde a una `PautaHoja`.
    pub fn de(p: PautaHoja) -> TipoPauta {
        match p {
            PautaHoja::Lisa => TipoPauta::Lisa,
            PautaHoja::Cuadros => TipoPauta::Cuadros,
            PautaHoja::Rayada => TipoPauta::Rayada,
            PautaHoja::Puntos => TipoPauta::Puntos,
        }
    }

    /// Si es una de las cuatro de siempre, que no llevan `tipoDePauta`.
    pub fn es_de_siempre(self) -> bool {
        matches!(
            self,
            TipoPauta::Lisa | TipoPauta::Cuadros | TipoPauta::Rayada | TipoPauta::Puntos
        )
    }
}

/// **La pauta de verdad de una hoja**: la fina si la trae y se conoce; si
/// no, la de siempre.
pub fn tipo_de(hoja: &Elemento) -> TipoPauta {
    hoja.extras
        .tipo_de_pauta
        .as_deref()
        .and_then(TipoPauta::de_clave)
        .unwrap_or_else(|| TipoPauta::de(hoja.extras.pauta))
}

/// **Pone otra pauta a la hoja**, escrita como la leen los de antes y los de
/// ahora.
pub fn poner(hoja: &mut Elemento, t: TipoPauta) {
    hoja.extras.pauta = t.compat();
    hoja.extras.tipo_de_pauta = (!t.es_de_siempre()).then(|| t.clave().to_string());
}

/// El ancho de verdad en milimetros de un papel (de pie).
pub fn ancho_en_mm(papel: Option<TamanoPapel>) -> f64 {
    match papel {
        Some(TamanoPapel::A5) => 148.0,
        Some(TamanoPapel::Carta) => 215.9,
        Some(TamanoPapel::Apaisada) => 297.0,
        _ => 210.0,
    }
}

/// **Los milimetros de un papel, de pie**: ancho por alto (`milimetrosDelPapel`
/// de Android). `None` si no es un papel con medida (cuadrada, de pantalla).
pub fn milimetros_del_papel(papel: Option<TamanoPapel>) -> Option<(f64, f64)> {
    match papel {
        Some(TamanoPapel::A4) => Some((210.0, 297.0)),
        Some(TamanoPapel::A5) => Some((148.0, 210.0)),
        Some(TamanoPapel::Carta) => Some((215.9, 279.4)),
        _ => None,
    }
}

/// El ancho de verdad en milimetros de un papel, de pie o tumbado
/// (`horizontal`). Sin medida, el de [`ancho_en_mm`].
pub fn ancho_en_mm_de(papel: Option<TamanoPapel>, horizontal: bool) -> f64 {
    match milimetros_del_papel(papel) {
        Some((w, h)) => {
            if horizontal {
                h
            } else {
                w
            }
        }
        None => ancho_en_mm(papel),
    }
}

/// Si la hoja esta tumbada (`orientacion: "horizontal"`).
pub fn es_horizontal(hoja: &Elemento) -> bool {
    hoja.extras.orientacion.as_deref() == Some(crate::cuaderno::ORIENTACION_HORIZONTAL)
}

/// Lo que mide un milimetro en esta hoja, en unidades de escena: su ancho
/// entre el ancho de su papel, de pie o tumbado.
pub fn milimetro_de(hoja: &Elemento) -> f64 {
    let ancho = hoja.ancho.abs() as f64;
    if ancho > 0.0 {
        ancho / ancho_en_mm_de(hoja.extras.papel, es_horizontal(hoja))
    } else {
        MILIMETRO_DEL_CUADERNO
    }
}

/// **Lo que se ve de una pauta a un aumento**: 2 todo, 1 solo las fuertes,
/// 0 nada. Sin aumento (`f64::INFINITY`: al exportar), todo.
pub fn nivel_de_detalle(tipo: TipoPauta, mm: f64, zoom: f64) -> u8 {
    if zoom.is_infinite() {
        return 2;
    }
    let z = if zoom.is_nan() || zoom <= 0.0 {
        1.0
    } else {
        zoom
    };
    if tipo.fino_mm() * mm * z >= FINA_INVISIBLE_EN_PANTALLA {
        2
    } else if tipo.grueso_mm() * mm * z >= FINA_INVISIBLE_EN_PANTALLA {
        1
    } else {
        0
    }
}

/// La pauta reducida a un nivel de detalle: de lejos quedan las fuertes, el
/// margen y los ejes.
pub fn al_nivel(completa: Vec<Raya>, nivel: u8) -> Vec<Raya> {
    match nivel {
        2.. => completa,
        0 => Vec::new(),
        _ => completa
            .into_iter()
            .filter(|r| {
                matches!(
                    r.clase,
                    ClaseRaya::Fuerte | ClaseRaya::Margen | ClaseRaya::Eje
                )
            })
            .collect(),
    }
}

/// **La pauta de una hoja** al aumento `zoom` (`f64::INFINITY` al
/// exportar), en coordenadas de escena.
pub fn pauta_de_la_hoja(hoja: &Elemento, zoom: f64) -> Vec<Raya> {
    let tipo = tipo_de(hoja);
    let mm = milimetro_de(hoja);
    let nivel = nivel_de_detalle(tipo, mm, zoom);
    if nivel == 0 {
        return Vec::new();
    }
    let (x1, y1, x2, y2) = hoja.caja();
    al_nivel(
        pauta_completa(tipo, (x1 as f64, y1 as f64, x2 as f64, y2 as f64), mm),
        nivel,
    )
}

/// **La pauta entera de una hoja**, con todo el detalle. `caja`: la de la
/// hoja (x1, y1, x2, y2); `mm`: lo que mide un milimetro en ella.
pub fn pauta_completa(tipo: TipoPauta, caja: (f64, f64, f64, f64), mm: f64) -> Vec<Raya> {
    let w = (caja.2 - caja.0) / mm;
    let h = (caja.3 - caja.1) / mm;
    if mm <= 0.0 || !w.is_finite() || !h.is_finite() || w < 10.0 || h < 10.0 {
        return Vec::new();
    }
    let mut t = Trazador {
        x0: caja.0,
        y0: caja.1,
        mm,
        w,
        h,
        salida: Vec::new(),
        vistas: HashSet::new(),
    };
    use TipoPauta as T;
    match tipo {
        T::Lisa => {}
        T::Cuadros => t.cuadricula(5.0, 5, 0),
        T::Cuadros1cm => t.cuadricula(10.0, 0, 0),
        T::Milimetrado => t.cuadricula(1.0, 10, 5),
        T::Puntos => t.puntos(5.0),
        T::Ejes => t.ejes(),
        T::Rayada => t.renglones(8.0, MARGEN_DEL_RAYADO_MM),
        T::RayadaEstrecha => t.renglones(7.1, 32.0),
        T::RayadaAncha => t.renglones(8.7, 32.0),
        T::Tareas => t.tareas(),
        T::Cornell => t.cornell(),
        T::Caligrafia3 => t.caligrafia(true, false),
        T::Caligrafia4 => t.caligrafia(false, false),
        T::CaligrafiaInclinada => t.caligrafia(false, true),
        T::Tianzige | T::Mizige | T::Jiugongge | T::Huigongge => t.casillas_chinas(tipo),
        T::Genko => t.genko(),
        T::Isometrica => t.isometrica(),
        T::IsometricaPuntos => t.puntos_isometricos(5.0),
        T::Triangular => t.triangular(6.0),
        T::Hexagonal => t.hexagonos(5.0),
        T::Octogonal => t.octogonos(4.0),
        T::Polar => t.polar(),
        T::Pentagrama => t.pentagramas(),
        T::Semana => t.semana(),
        T::Mes => t.mes(),
    }
    t.salida
}

/// Quien va echando rayas en milimetros de la hoja y las deja en escena,
/// recortadas a ella.
struct Trazador {
    x0: f64,
    y0: f64,
    mm: f64,
    w: f64,
    h: f64,
    salida: Vec<Raya>,
    vistas: HashSet<(i64, i64, i64, i64)>,
}

impl Trazador {
    fn pt(&self, x: f64, y: f64) -> (f64, f64) {
        (self.x0 + x * self.mm, self.y0 + y * self.mm)
    }

    /// Una raya en mm, recortada a la hoja (Liang–Barsky).
    fn raya(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, clase: ClaseRaya) {
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let (dx, dy) = (x2 - x1, y2 - y1);
        let p = [-dx, dx, -dy, dy];
        let q = [x1, self.w - x1, y1, self.h - y1];
        for i in 0..4 {
            if p[i].abs() < 1e-12 {
                if q[i] < 0.0 {
                    return;
                }
            } else {
                let r = q[i] / p[i];
                if p[i] < 0.0 {
                    if r > t1 {
                        return;
                    }
                    t0 = t0.max(r);
                } else {
                    if r < t0 {
                        return;
                    }
                    t1 = t1.min(r);
                }
            }
        }
        if t1 - t0 < 1e-9 {
            return;
        }
        let a = self.pt(x1 + t0 * dx, y1 + t0 * dy);
        let b = self.pt(x1 + t1 * dx, y1 + t1 * dy);
        self.salida.push(Raya {
            a,
            b,
            clase,
            radio: 0.0,
        });
    }

    fn punto(&mut self, x: f64, y: f64) {
        if x < 0.0 || y < 0.0 || x > self.w || y > self.h {
            return;
        }
        let p = self.pt(x, y);
        self.salida.push(Raya {
            a: p,
            b: p,
            clase: ClaseRaya::Punto,
            radio: 0.0,
        });
    }

    fn circulo(&mut self, cx: f64, cy: f64, r: f64, clase: ClaseRaya) {
        let c = self.pt(cx, cy);
        self.salida.push(Raya {
            a: c,
            b: c,
            clase,
            radio: r * self.mm,
        });
    }

    fn rectangulo(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, clase: ClaseRaya) {
        self.raya(x1, y1, x2, y1, clase);
        self.raya(x2, y1, x2, y2, clase);
        self.raya(x2, y2, x1, y2, clase);
        self.raya(x1, y2, x1, y1, clase);
    }

    /// Las rayas a `paso` desde el canto, sin las que caen a menos de un
    /// cuarto de el.
    fn posiciones(largo: f64, paso: f64) -> Vec<(u32, f64)> {
        let mut v = Vec::new();
        let mut i = 1u32;
        while (i as f64) * paso < largo - paso / 4.0 && i < 2000 {
            v.push((i, i as f64 * paso));
            i += 1;
        }
        v
    }

    /// Cuadricula de `paso` mm, fuerte cada `fuerte` y media cada `media`
    /// (0, ninguna).
    fn cuadricula(&mut self, paso: f64, fuerte: u32, media: u32) {
        let clase = |i: u32| {
            if fuerte > 0 && i % fuerte == 0 {
                ClaseRaya::Fuerte
            } else if media > 0 && i % media == 0 {
                ClaseRaya::Media
            } else {
                ClaseRaya::Fina
            }
        };
        let (w, h) = (self.w, self.h);
        for (i, x) in Self::posiciones(w, paso) {
            self.raya(x, 0.0, x, h, clase(i));
        }
        for (i, y) in Self::posiciones(h, paso) {
            self.raya(0.0, y, w, y, clase(i));
        }
    }

    fn puntos(&mut self, paso: f64) {
        for (_, y) in Self::posiciones(self.h, paso) {
            for (_, x) in Self::posiciones(self.w, paso) {
                self.punto(x, y);
            }
        }
    }

    /// Cuadros de 5 mm y los dos ejes por el centro, sobre una raya fuerte.
    fn ejes(&mut self) {
        self.cuadricula(5.0, 5, 0);
        let (w, h) = (self.w, self.h);
        let cx = (w / 2.0 / 5.0).round() * 5.0;
        let cy = (h / 2.0 / 5.0).round() * 5.0;
        self.raya(0.0, cy, w, cy, ClaseRaya::Eje);
        self.raya(cx, 0.0, cx, h, ClaseRaya::Eje);
        let mut x = cx % 10.0;
        while x < w {
            self.raya(x, cy - 1.2, x, cy + 1.2, ClaseRaya::Eje);
            x += 10.0;
        }
        let mut y = cy % 10.0;
        while y < h {
            self.raya(cx - 1.2, y, cx + 1.2, y, ClaseRaya::Eje);
            y += 10.0;
        }
    }

    /// Renglones de `paso` mm con dos libres arriba y el margen a `margen`.
    fn renglones(&mut self, paso: f64, margen: f64) {
        let (w, h) = (self.w, self.h);
        let mut y = paso * (RENGLONES_DE_CABECERA + 1) as f64;
        while y < h - paso / 2.0 {
            self.raya(0.0, y, w, y, ClaseRaya::Fina);
            y += paso;
        }
        if (0.0..=w).contains(&margen) {
            self.raya(margen, 0.0, margen, h, ClaseRaya::Margen);
        }
    }

    fn tareas(&mut self) {
        let (w, h) = (self.w, self.h);
        let paso = 8.0;
        let mut y = paso * (RENGLONES_DE_CABECERA + 1) as f64;
        while y < h - paso / 2.0 {
            self.raya(0.0, y, w, y, ClaseRaya::Fina);
            self.rectangulo(12.0, y - 6.0, 16.5, y - 1.5, ClaseRaya::Fuerte);
            y += paso;
        }
        self.raya(22.0, 0.0, 22.0, h, ClaseRaya::Margen);
    }

    fn cornell(&mut self) {
        let (w, h) = (self.w, self.h);
        let cabecera = 25.0;
        let resumen = h - h / 6.0;
        let claves = w * 0.3;
        self.raya(0.0, cabecera, w, cabecera, ClaseRaya::Fuerte);
        self.raya(0.0, resumen, w, resumen, ClaseRaya::Fuerte);
        self.raya(claves, cabecera, claves, resumen, ClaseRaya::Margen);
        let mut y = cabecera + 7.1;
        while y < resumen - 3.5 {
            self.raya(claves, y, w, y, ClaseRaya::Fina);
            y += 7.1;
        }
    }

    /// Caligrafia: tres lineas (alto, media a trazos y base) o cuatro
    /// (ascendentes, altura de la x, base y descendentes); con `inclinada`,
    /// guias a 55 grados cada 6 mm dentro de cada renglon.
    fn caligrafia(&mut self, tres: bool, inclinada: bool) {
        let (w, h) = (self.w, self.h);
        let margen = 12.0;
        let alto = if tres { 12.0 } else { 13.0 };
        let hueco = if tres { 6.0 } else { 5.0 };
        let mut y = 15.0;
        while y + alto <= h - margen {
            if tres {
                self.raya(margen, y, w - margen, y, ClaseRaya::Fina);
                self.raya(
                    margen,
                    y + alto / 2.0,
                    w - margen,
                    y + alto / 2.0,
                    ClaseRaya::Guia,
                );
                self.raya(margen, y + alto, w - margen, y + alto, ClaseRaya::Fuerte);
            } else {
                self.raya(margen, y, w - margen, y, ClaseRaya::Guia);
                self.raya(margen, y + 4.0, w - margen, y + 4.0, ClaseRaya::Fina);
                self.raya(margen, y + 9.0, w - margen, y + 9.0, ClaseRaya::Fuerte);
                self.raya(margen, y + alto, w - margen, y + alto, ClaseRaya::Guia);
            }
            if inclinada {
                let corre = alto / (55.0f64.to_radians()).tan();
                let mut x = margen;
                while x + corre <= w - margen {
                    self.raya(x, y + alto, x + corre, y, ClaseRaya::Fina);
                    x += 6.0;
                }
            }
            y += alto + hueco;
        }
    }

    /// 田字格, 米字格, 九宫格 y 回宫格: casillas de 16 o 18 mm, centradas.
    fn casillas_chinas(&mut self, tipo: TipoPauta) {
        let (w, h) = (self.w, self.h);
        let lado = if tipo == TipoPauta::Jiugongge {
            18.0
        } else {
            16.0
        };
        let margen = 10.0;
        let cols = ((w - 2.0 * margen) / lado).floor() as i32;
        let filas = ((h - 2.0 * margen) / lado).floor() as i32;
        if cols <= 0 || filas <= 0 {
            return;
        }
        let x0 = (w - cols as f64 * lado) / 2.0;
        let y0 = (h - filas as f64 * lado) / 2.0;
        let (ancho, alto) = (cols as f64 * lado, filas as f64 * lado);
        for i in 0..=cols {
            let x = x0 + i as f64 * lado;
            self.raya(x, y0, x, y0 + alto, ClaseRaya::Fuerte);
        }
        for j in 0..=filas {
            let y = y0 + j as f64 * lado;
            self.raya(x0, y, x0 + ancho, y, ClaseRaya::Fuerte);
        }
        for i in 0..cols {
            for j in 0..filas {
                let x = x0 + i as f64 * lado;
                let y = y0 + j as f64 * lado;
                match tipo {
                    TipoPauta::Tianzige | TipoPauta::Mizige => {
                        self.raya(x + lado / 2.0, y, x + lado / 2.0, y + lado, ClaseRaya::Guia);
                        self.raya(x, y + lado / 2.0, x + lado, y + lado / 2.0, ClaseRaya::Guia);
                        if tipo == TipoPauta::Mizige {
                            self.raya(x, y, x + lado, y + lado, ClaseRaya::Guia);
                            self.raya(x + lado, y, x, y + lado, ClaseRaya::Guia);
                        }
                    }
                    TipoPauta::Jiugongge => {
                        for k in 1..=2 {
                            let d = k as f64 * lado / 3.0;
                            self.raya(x + d, y, x + d, y + lado, ClaseRaya::Guia);
                            self.raya(x, y + d, x + lado, y + d, ClaseRaya::Guia);
                        }
                    }
                    _ => {
                        let d = lado * 0.2;
                        self.rectangulo(x + d, y + d, x + lado - d, y + lado - d, ClaseRaya::Guia);
                    }
                }
            }
        }
    }

    /// 原稿用紙: 20 columnas de 20 casillas, con un pasillo entre columnas y
    /// el marco fuerte.
    fn genko(&mut self) {
        let (w, h) = (self.w, self.h);
        let (cols, filas) = (20, 20);
        let margen = 12.0;
        let lado = ((w - 2.0 * margen) / (cols as f64 + (cols - 1) as f64 * 0.25))
            .min((h - 2.0 * margen) / filas as f64);
        if lado <= 1.0 {
            return;
        }
        let pasillo = lado * 0.25;
        let ancho_total = cols as f64 * lado + (cols - 1) as f64 * pasillo;
        let x0 = (w - ancho_total) / 2.0;
        let y0 = (h - filas as f64 * lado) / 2.0;
        let alto = filas as f64 * lado;
        for c in 0..cols {
            let x = x0 + c as f64 * (lado + pasillo);
            self.raya(x, y0, x, y0 + alto, ClaseRaya::Fina);
            self.raya(x + lado, y0, x + lado, y0 + alto, ClaseRaya::Fina);
            for f in 0..=filas {
                let y = y0 + f as f64 * lado;
                self.raya(x, y, x + lado, y, ClaseRaya::Fina);
            }
        }
        self.rectangulo(
            x0 - pasillo,
            y0 - pasillo,
            x0 + ancho_total + pasillo,
            y0 + alto + pasillo,
            ClaseRaya::Fuerte,
        );
    }

    /// Una familia de rectas paralelas a `angulo` grados, separadas `paso`
    /// mm, que cubre la hoja.
    fn familia(&mut self, angulo: f64, paso: f64, clase: ClaseRaya) {
        let (w, h) = (self.w, self.h);
        let a = angulo.to_radians();
        let (dx, dy) = (a.cos(), a.sin());
        let (nx, ny) = (-dy, dx);
        let esquinas = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| x * nx + y * ny);
        let min = esquinas.iter().copied().fold(f64::INFINITY, f64::min);
        let max = esquinas.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let k_min = ((min + paso / 4.0) / paso).ceil() as i64;
        let k_max = ((max - paso / 4.0) / paso).floor() as i64;
        let largo = w.hypot(h);
        for k in k_min..=k_max {
            let d = k as f64 * paso;
            let (px, py) = (nx * d, ny * d);
            self.raya(
                px - dx * largo * 2.0,
                py - dy * largo * 2.0,
                px + dx * largo * 2.0,
                py + dy * largo * 2.0,
                clase,
            );
        }
    }

    fn isometrica(&mut self) {
        self.familia(90.0, 5.0, ClaseRaya::Fina);
        self.familia(30.0, 5.0, ClaseRaya::Fina);
        self.familia(150.0, 5.0, ClaseRaya::Fina);
    }

    fn triangular(&mut self, lado: f64) {
        let paso = lado * 3f64.sqrt() / 2.0;
        self.familia(0.0, paso, ClaseRaya::Fina);
        self.familia(60.0, paso, ClaseRaya::Fina);
        self.familia(120.0, paso, ClaseRaya::Fina);
    }

    /// Los nodos de la rejilla isometrica: columnas cada lado·√3/2 y en cada
    /// una un punto cada lado, media vuelta desplazado en las impares.
    fn puntos_isometricos(&mut self, lado: f64) {
        let (w, h) = (self.w, self.h);
        let dx = lado * 3f64.sqrt() / 2.0;
        let mut c = 1u32;
        while c as f64 * dx < w {
            let desfase = if c % 2 == 0 { 0.0 } else { lado / 2.0 };
            let mut y = desfase + lado;
            while y < h - lado / 4.0 {
                self.punto(c as f64 * dx, y);
                y += lado;
            }
            c += 1;
        }
    }

    /// Una arista de un poligono que comparte aristas, una sola vez.
    fn arista_unica(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let k = |v: f64| (v * 100.0).round() as i64;
        let (a, b) = ((k(x1), k(y1)), (k(x2), k(y2)));
        let clave = if a < b {
            (a.0, a.1, b.0, b.1)
        } else {
            (b.0, b.1, a.0, a.1)
        };
        if self.vistas.insert(clave) {
            self.raya(x1, y1, x2, y2, ClaseRaya::Fina);
        }
    }

    fn poligono(&mut self, v: &[(f64, f64)]) {
        for i in 0..v.len() {
            let (x1, y1) = v[i];
            let (x2, y2) = v[(i + 1) % v.len()];
            self.arista_unica(x1, y1, x2, y2);
        }
    }

    /// Hexagonos de lado `a` mm, con punta arriba.
    fn hexagonos(&mut self, a: f64) {
        let (w, h) = (self.w, self.h);
        let ancho = a * 3f64.sqrt();
        let paso = a * 1.5;
        let mut fila = -1i32;
        while (fila - 1) as f64 * paso < h {
            let desfase = if fila % 2 == 0 { 0.0 } else { ancho / 2.0 };
            let mut col = -1i32;
            while (col - 1) as f64 * ancho < w {
                let cx = col as f64 * ancho + desfase;
                let cy = fila as f64 * paso;
                let v: Vec<(f64, f64)> = (0..6)
                    .map(|i| {
                        let ang = (60.0 * i as f64 + 30.0).to_radians();
                        (cx + a * ang.cos(), cy + a * ang.sin())
                    })
                    .collect();
                self.poligono(&v);
                col += 1;
            }
            fila += 1;
        }
    }

    /// Octogonos y cuadrados de lado `a` mm (cuadrados truncados).
    fn octogonos(&mut self, a: f64) {
        let (w, h) = (self.w, self.h);
        let ancho = a * (1.0 + 2f64.sqrt());
        let (m, n) = (a / 2.0, ancho / 2.0);
        let mut j = -1i32;
        while (j - 1) as f64 * ancho < h {
            let mut i = -1i32;
            while (i - 1) as f64 * ancho < w {
                let (cx, cy) = (i as f64 * ancho, j as f64 * ancho);
                self.poligono(&[
                    (cx - m, cy - n),
                    (cx + m, cy - n),
                    (cx + n, cy - m),
                    (cx + n, cy + m),
                    (cx + m, cy + n),
                    (cx - m, cy + n),
                    (cx - n, cy + m),
                    (cx - n, cy - m),
                ]);
                i += 1;
            }
            j += 1;
        }
    }

    /// Circulos cada 5 mm (fuerte cada 5) desde el centro y radios cada 15.
    fn polar(&mut self) {
        let (w, h) = (self.w, self.h);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let hasta = (w / 2.0).hypot(h / 2.0);
        let mut r = 5.0;
        let mut i = 1u32;
        while r <= hasta {
            let clase = if i % 5 == 0 {
                ClaseRaya::Fuerte
            } else {
                ClaseRaya::Fina
            };
            self.circulo(cx, cy, r, clase);
            r += 5.0;
            i += 1;
        }
        for g in 0..24u32 {
            let a = (g as f64 * 15.0) * PI / 180.0;
            let clase = if g % 6 == 0 {
                ClaseRaya::Fuerte
            } else {
                ClaseRaya::Fina
            };
            self.raya(
                cx,
                cy,
                cx + a.cos() * hasta * 1.1,
                cy + a.sin() * hasta * 1.1,
                clase,
            );
        }
    }

    /// Pentagramas: cinco lineas a 2 mm, uno cada 18 mm, margen de 15 mm.
    fn pentagramas(&mut self) {
        let (w, h) = (self.w, self.h);
        let margen = 15.0;
        let mut y = 20.0;
        while y + 8.0 <= h - margen {
            for k in 0..=4 {
                let yk = y + k as f64 * 2.0;
                self.raya(margen, yk, w - margen, yk, ClaseRaya::Fina);
            }
            self.raya(margen, y, margen, y + 8.0, ClaseRaya::Fuerte);
            self.raya(w - margen, y, w - margen, y + 8.0, ClaseRaya::Fuerte);
            y += 18.0;
        }
    }

    /// Agenda: cabecera y ocho cajas (los siete dias y notas).
    fn semana(&mut self) {
        let (w, h) = (self.w, self.h);
        let margen = 12.0;
        let cabecera = 22.0;
        let cols = if w > h { 4 } else { 2 };
        let filas = 8 / cols;
        let hueco = 4.0;
        let ancho_caja = (w - 2.0 * margen - (cols - 1) as f64 * hueco) / cols as f64;
        let alto_caja = (h - cabecera - margen - (filas - 1) as f64 * hueco) / filas as f64;
        self.raya(
            margen,
            cabecera - 6.0,
            w - margen,
            cabecera - 6.0,
            ClaseRaya::Fuerte,
        );
        for f in 0..filas {
            for c in 0..cols {
                let x = margen + c as f64 * (ancho_caja + hueco);
                let y = cabecera + f as f64 * (alto_caja + hueco);
                self.rectangulo(x, y, x + ancho_caja, y + alto_caja, ClaseRaya::Fuerte);
                let mut ry = y + 9.0;
                while ry < y + alto_caja - 3.0 {
                    self.raya(x + 2.0, ry, x + ancho_caja - 2.0, ry, ClaseRaya::Fina);
                    ry += 7.0;
                }
            }
        }
    }

    /// Un mes: cabecera, la fila de los dias y seis semanas de siete.
    fn mes(&mut self) {
        let (w, h) = (self.w, self.h);
        let margen = 12.0;
        let arriba = 30.0;
        let dias = 8.0;
        let ancho = (w - 2.0 * margen) / 7.0;
        let alto = (h - arriba - dias - margen) / 6.0;
        self.raya(
            margen,
            arriba - 8.0,
            w - margen,
            arriba - 8.0,
            ClaseRaya::Fuerte,
        );
        self.rectangulo(margen, arriba, w - margen, h - margen, ClaseRaya::Fuerte);
        self.raya(
            margen,
            arriba + dias,
            w - margen,
            arriba + dias,
            ClaseRaya::Fuerte,
        );
        for c in 1..7 {
            let x = margen + c as f64 * ancho;
            self.raya(x, arriba, x, h - margen, ClaseRaya::Fina);
        }
        for f in 1..6 {
            let y = arriba + dias + f as f64 * alto;
            self.raya(margen, y, w - margen, y, ClaseRaya::Fina);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un A4 de 820 de ancho en el origen.
    fn a4() -> (f64, f64, f64, f64) {
        (0.0, 0.0, 820.0, 820.0 * 297.0 / 210.0)
    }

    #[test]
    fn son_veintiocho_con_clave_unica_y_se_leen_de_vuelta() {
        assert_eq!(TipoPauta::TODAS.len(), 28);
        let claves: HashSet<&str> = TipoPauta::TODAS.iter().map(|t| t.clave()).collect();
        assert_eq!(claves.len(), 28);
        for t in TipoPauta::TODAS {
            assert_eq!(TipoPauta::de_clave(t.clave()), Some(*t));
            // La de siempre de cada una es de las cuatro, y se lee igual.
            assert!(TipoPauta::de(t.compat()).es_de_siempre());
        }
        assert_eq!(TipoPauta::de_clave(" MIZIGE "), Some(TipoPauta::Mizige));
        // Caso negativo: una clave de un PinDesk mas nuevo no se conoce.
        assert_eq!(TipoPauta::de_clave("espiral"), None);
    }

    #[test]
    fn cada_pauta_no_lisa_tiene_rayas_y_no_se_sale_de_la_hoja() {
        let c = a4();
        for t in TipoPauta::TODAS {
            let r = pauta_completa(*t, c, MILIMETRO_DEL_CUADERNO);
            if *t == TipoPauta::Lisa {
                assert!(r.is_empty());
                continue;
            }
            assert!(!r.is_empty(), "{t:?} sin rayas");
            for raya in r.iter().filter(|r| r.radio == 0.0) {
                for (x, y) in [raya.a, raya.b] {
                    assert!(
                        x >= c.0 - 1e-6 && x <= c.2 + 1e-6 && y >= c.1 - 1e-6 && y <= c.3 + 1e-6,
                        "{t:?} se sale: {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn los_cuadros_son_de_5_mm_con_una_fuerte_cada_cinco() {
        let r = pauta_completa(TipoPauta::Cuadros, a4(), MILIMETRO_DEL_CUADERNO);
        let verticales: Vec<&Raya> = r.iter().filter(|r| r.a.0 == r.b.0).collect();
        // 210 mm / 5 = 42, sin la del canto: 41.
        assert_eq!(verticales.len(), 41);
        assert!((verticales[0].a.0 - 5.0 * MILIMETRO_DEL_CUADERNO).abs() < 1e-6);
        assert_eq!(verticales[4].clase, ClaseRaya::Fuerte);
        assert_eq!(verticales[3].clase, ClaseRaya::Fina);
    }

    #[test]
    fn el_rayado_deja_dos_renglones_arriba_y_su_margen() {
        let r = pauta_completa(TipoPauta::Rayada, a4(), MILIMETRO_DEL_CUADERNO);
        let margen: Vec<&Raya> = r.iter().filter(|r| r.clase == ClaseRaya::Margen).collect();
        assert_eq!(margen.len(), 1);
        assert!((margen[0].a.0 - 25.0 * MILIMETRO_DEL_CUADERNO).abs() < 1e-6);
        let primera = r.iter().find(|r| r.clase == ClaseRaya::Fina).unwrap();
        assert!((primera.a.1 - 24.0 * MILIMETRO_DEL_CUADERNO).abs() < 1e-6);
    }

    #[test]
    fn las_aristas_compartidas_de_los_hexagonos_van_una_vez() {
        let r = pauta_completa(TipoPauta::Hexagonal, a4(), MILIMETRO_DEL_CUADERNO);
        let mut vistas = HashSet::new();
        for raya in &r {
            let k = |p: (f64, f64)| ((p.0 * 10.0).round() as i64, (p.1 * 10.0).round() as i64);
            let (a, b) = (k(raya.a), k(raya.b));
            let clave = if a < b { (a, b) } else { (b, a) };
            assert!(vistas.insert(clave), "arista repetida");
        }
    }

    #[test]
    fn de_lejos_quedan_las_fuertes_y_mas_de_lejos_nada() {
        let mm = MILIMETRO_DEL_CUADERNO;
        assert_eq!(nivel_de_detalle(TipoPauta::Cuadros, mm, 1.0), 2);
        // 5 mm a 0,15: menos de 4 px; 25 mm, mas.
        assert_eq!(nivel_de_detalle(TipoPauta::Cuadros, mm, 0.15), 1);
        assert_eq!(nivel_de_detalle(TipoPauta::Cuadros, mm, 0.02), 0);
        assert_eq!(nivel_de_detalle(TipoPauta::Cuadros, mm, f64::INFINITY), 2);
        let completa = pauta_completa(TipoPauta::Cuadros, a4(), mm);
        let lejos = al_nivel(completa.clone(), 1);
        assert!(!lejos.is_empty() && lejos.len() < completa.len());
        assert!(lejos.iter().all(|r| r.clase == ClaseRaya::Fuerte));
        assert!(al_nivel(completa, 0).is_empty());
    }

    #[test]
    fn poner_una_pauta_la_escribe_para_los_de_antes_y_los_de_ahora() {
        let mut e = Elemento {
            figura: crate::elemento::Figura::Marco {
                nombre: String::new(),
            },
            ancho: 820.0,
            alto: 1160.0,
            ..Elemento::default()
        };
        poner(&mut e, TipoPauta::Mizige);
        assert_eq!(e.extras.pauta, PautaHoja::Cuadros);
        assert_eq!(e.extras.tipo_de_pauta.as_deref(), Some("mizige"));
        assert_eq!(tipo_de(&e), TipoPauta::Mizige);
        poner(&mut e, TipoPauta::Rayada);
        assert_eq!(e.extras.tipo_de_pauta, None, "las de siempre no la llevan");
        assert_eq!(tipo_de(&e), TipoPauta::Rayada);
        // Una clave que no se conoce: la de siempre.
        e.extras.tipo_de_pauta = Some("espiral".into());
        assert_eq!(tipo_de(&e), TipoPauta::Rayada);
    }

    #[test]
    fn los_colores_de_noche_son_oscuros_y_los_de_dia_claros() {
        let luz = |c: u32| ((c >> 16) & 0xFF) + ((c >> 8) & 0xFF) + (c & 0xFF);
        for clase in [ClaseRaya::Fina, ClaseRaya::Fuerte, ClaseRaya::Margen] {
            assert!(luz(clase.color(true)) < luz(clase.color(false)));
        }
    }
}
