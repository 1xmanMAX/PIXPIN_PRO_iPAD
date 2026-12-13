//! **El selector del papel del cuaderno** (11-dic-2026, puerto de
//! `motor/ElegirPapel.kt` de Android 0.214), las cuentas sin pintar nada. El
//! usuario: «en Android me deja elegir el tipo de hoja (A4, cuadriculada,
//! rayada, etc.); aca no me deja elegir».
//!
//! Sale al crear un «Cuaderno de hojas» (boton «Crear») y desde el papel de
//! una hoja o de todas (boton «Aplicar», y con varias hojas, «Solo esta hoja»
//! o «Todas las hojas»). A la izquierda, **las muestras de las 28 pautas** por
//! apartados (basicas, rayadas, caligrafia, China y Japon, geometricas,
//! musica y agenda), cada una la pauta de verdad de un trozo de 60 × 80 mm;
//! la columna se desplaza con la rueda si no cabe. A la derecha, el tamano
//! (A4, A5, carta), de pie o tumbada, el color del papel, a quien se aplica,
//! una vista de la hoja tal como va a salir y los botones.
//!
//! Adaptado al escritorio: un clic elige; **las flechas** recorren las
//! muestras (a los lados en su orden, arriba y abajo a la de encima o debajo),
//! Inicio y Fin van a la primera y la ultima, Intro acepta y Escape cancela.
//! Lo pinta `apps/pindesk/src/elegir_papel.rs`.

use pindesk_motor2d::cuaderno::{
    COLORES_DEL_PAPEL, PapelDelCuaderno, TAMANOS_DEL_SELECTOR, color_rgb,
};
use pindesk_motor2d::elemento::TamanoPapel;
use pindesk_motor2d::pautas_de_hoja::{GrupoPauta, TipoPauta};

use crate::dialogo::Caja;

/// El ancho y el alto de la tarjeta (pixeles logicos).
pub const ANCHO: f32 = 800.0;
pub const ALTO: f32 = 600.0;
/// El margen de dentro y el alto de la franja del titulo.
pub const MARGEN: f32 = 20.0;
pub const TITULO: f32 = 56.0;
/// La columna de la derecha y su hueco con las muestras.
pub const LADO: f32 = 228.0;
pub const HUECO_LADO: f32 = 20.0;
/// Una muestra: el trozo de hoja (60 × 80 mm a 1 px por mm) y su nombre.
pub const MUESTRA_ANCHO: f32 = 60.0;
pub const MUESTRA_ALTO: f32 = 80.0;
pub const CELDA: f32 = 76.0;
pub const ROTULO: f32 = 32.0;
pub const HUECO: f32 = 8.0;
/// El rotulo de cada apartado.
pub const CABECERA: f32 = 28.0;
/// Los chips del tamano y de la orientacion, los circulos del color y las
/// filas de a quien se aplica.
pub const CHIP: f32 = 32.0;
pub const CIRCULO: f32 = 30.0;
pub const FILA: f32 = 30.0;
pub const ROTULO_LADO: f32 = 22.0;
pub const BOTON: f32 = 40.0;

/// Los apartados, en el orden en que salen.
pub const GRUPOS: [GrupoPauta; 6] = [
    GrupoPauta::Basicas,
    GrupoPauta::Rayadas,
    GrupoPauta::Caligrafia,
    GrupoPauta::Oriental,
    GrupoPauta::Geometricas,
    GrupoPauta::Otras,
];

/// La clave del catalogo con el nombre de un apartado.
pub fn clave_del_grupo(g: GrupoPauta) -> &'static str {
    match g {
        GrupoPauta::Basicas => "cuaderno-papel-grupo-basicas",
        GrupoPauta::Rayadas => "cuaderno-papel-grupo-rayadas",
        GrupoPauta::Caligrafia => "cuaderno-papel-grupo-caligrafia",
        GrupoPauta::Oriental => "cuaderno-papel-grupo-oriental",
        GrupoPauta::Geometricas => "cuaderno-papel-grupo-geometricas",
        GrupoPauta::Otras => "cuaderno-papel-grupo-otras",
    }
}

/// La clave del nombre de una pauta (`lienzo-pauta-<clave>`, las del menu
/// del papel de la hoja).
pub fn clave_de_la_pauta(t: TipoPauta) -> String {
    format!("lienzo-pauta-{}", t.clave().replace('_', "-"))
}

/// La clave del nombre de un color del papel.
pub fn clave_del_color(i: usize) -> String {
    format!(
        "cuaderno-papel-color-{}",
        COLORES_DEL_PAPEL.get(i).map_or("blanco", |c| c.0)
    )
}

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zona {
    Pauta(TipoPauta),
    Tamano(TamanoPapel),
    /// De pie (`false`) o tumbada (`true`).
    Orientacion(bool),
    /// Uno de [`COLORES_DEL_PAPEL`].
    Color(usize),
    /// Solo esta hoja (`true`) o todas (`false`).
    Alcance(bool),
    Cancelar,
    Aceptar,
}

/// **Donde va cada cosa**, en pixeles de la tarjeta (su esquina de arriba a
/// la izquierda es el 0, 0). Las muestras y los rotulos de los apartados van
/// en coordenadas **del contenido** de la rejilla: su `y` cuenta desde arriba
/// de la rejilla sin desplazar; quien pinta y quien busca el clic les restan
/// lo desplazado ([`Selector::corrido`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Disposicion {
    pub escala: f32,
    pub tarjeta: Caja,
    pub titulo: Caja,
    /// La ventana de las muestras: lo que asoma fuera no se pinta ni se pulsa.
    pub rejilla: Caja,
    /// El alto de todo lo de la rejilla.
    pub contenido: f32,
    pub grupos: Vec<(GrupoPauta, Caja)>,
    /// Cada muestra: su trozo de hoja y su nombre.
    pub muestras: Vec<(TipoPauta, Caja, Caja)>,
    pub rotulo_tamano: Caja,
    pub rotulo_color: Caja,
    /// Lo de la columna de la derecha que se pulsa (no se desplaza).
    pub fijas: Vec<(Zona, Caja)>,
    /// Donde se ensena la hoja como va a salir.
    pub vista_previa: Caja,
}

/// Cuantas muestras caben a lo ancho de la rejilla.
fn columnas() -> usize {
    let ancho = ANCHO - 2.0 * MARGEN - LADO - HUECO_LADO;
    (((ancho + HUECO) / (CELDA + HUECO)).floor() as usize).max(1)
}

/// **Reparte la tarjeta** a la escala `e` (1 a 100 %). `con_alcance`: si
/// salen «Solo esta hoja» y «Todas las hojas».
pub fn disponer(con_alcance: bool, e: f32) -> Disposicion {
    let m = MARGEN * e;
    let tarjeta = Caja::nueva(0.0, 0.0, ANCHO * e, ALTO * e);
    let titulo = Caja::nueva(m, 0.0, tarjeta.ancho - 2.0 * m, TITULO * e);
    let lado_x = tarjeta.ancho - m - LADO * e;
    let rejilla = Caja::nueva(
        m,
        titulo.abajo(),
        lado_x - HUECO_LADO * e - m,
        tarjeta.alto - titulo.abajo() - m,
    );
    // Las muestras por apartados, en el orden de `TipoPauta::TODAS`.
    let cols = columnas();
    let mut grupos = Vec::new();
    let mut muestras = Vec::new();
    let mut y = 0.0;
    for g in GRUPOS {
        grupos.push((g, Caja::nueva(rejilla.x, y, rejilla.ancho, CABECERA * e)));
        y += CABECERA * e;
        let de_aqui: Vec<TipoPauta> = TipoPauta::TODAS
            .iter()
            .copied()
            .filter(|t| t.grupo() == g)
            .collect();
        for (i, t) in de_aqui.iter().enumerate() {
            let (f, c) = (i / cols, i % cols);
            let x = rejilla.x + c as f32 * (CELDA + HUECO) * e;
            let arriba = y + f as f32 * (MUESTRA_ALTO + ROTULO + HUECO) * e;
            let hoja = Caja::nueva(
                x + (CELDA - MUESTRA_ANCHO) / 2.0 * e,
                arriba,
                MUESTRA_ANCHO * e,
                MUESTRA_ALTO * e,
            );
            let rotulo = Caja::nueva(x, hoja.abajo(), CELDA * e, ROTULO * e);
            muestras.push((*t, hoja, rotulo));
        }
        let filas = de_aqui.len().div_ceil(cols) as f32;
        y += filas * (MUESTRA_ALTO + ROTULO + HUECO) * e + HUECO * e;
    }
    let contenido = y;
    // La columna de la derecha, de arriba abajo.
    let ancho_lado = LADO * e;
    let hueco = HUECO * e;
    let mut fijas = Vec::new();
    let mut y = titulo.abajo();
    let rotulo_tamano = Caja::nueva(lado_x, y, ancho_lado, ROTULO_LADO * e);
    y = rotulo_tamano.abajo();
    let n = TAMANOS_DEL_SELECTOR.len() as f32;
    let chip = (ancho_lado - hueco * (n - 1.0)) / n;
    for (i, t) in TAMANOS_DEL_SELECTOR.iter().enumerate() {
        let x = lado_x + i as f32 * (chip + hueco);
        fijas.push((Zona::Tamano(*t), Caja::nueva(x, y, chip, CHIP * e)));
    }
    y += (CHIP + HUECO) * e;
    let medio = (ancho_lado - hueco) / 2.0;
    for (i, tumbada) in [false, true].into_iter().enumerate() {
        let x = lado_x + i as f32 * (medio + hueco);
        fijas.push((
            Zona::Orientacion(tumbada),
            Caja::nueva(x, y, medio, CHIP * e),
        ));
    }
    y += (CHIP + 2.0 * HUECO) * e;
    let rotulo_color = Caja::nueva(lado_x, y, ancho_lado, ROTULO_LADO * e);
    y = rotulo_color.abajo();
    let n = COLORES_DEL_PAPEL.len() as f32;
    let celda = ancho_lado / n;
    for i in 0..COLORES_DEL_PAPEL.len() {
        // El circulo y su nombre debajo: se pulsa todo.
        let x = lado_x + i as f32 * celda;
        fijas.push((
            Zona::Color(i),
            Caja::nueva(x, y, celda, (CIRCULO + 18.0) * e),
        ));
    }
    y += (CIRCULO + 18.0 + 2.0 * HUECO) * e;
    if con_alcance {
        for solo in [true, false] {
            fijas.push((
                Zona::Alcance(solo),
                Caja::nueva(lado_x, y, ancho_lado, FILA * e),
            ));
            y += FILA * e;
        }
        y += HUECO * e;
    }
    // Los botones abajo del todo; entre medias, la vista de la hoja.
    let abajo = tarjeta.alto - m;
    let boton = Caja::nueva(lado_x, abajo - BOTON * e, medio, BOTON * e);
    fijas.push((Zona::Cancelar, boton));
    fijas.push((Zona::Aceptar, boton.mover(medio + hueco, 0.0)));
    let vista_previa = Caja::nueva(lado_x, y, ancho_lado, (boton.y - hueco * 2.0 - y).max(0.0));
    Disposicion {
        escala: e,
        tarjeta,
        titulo,
        rejilla,
        contenido,
        grupos,
        muestras,
        rotulo_tamano,
        rotulo_color,
        fijas,
        vista_previa,
    }
}

/// Como termina el selector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fin {
    /// El papel y si es solo para la hoja desde la que se abrio.
    Elegido(PapelDelCuaderno, bool),
    Cancelado,
}

/// Lo que contesta el selector a una tecla.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Respuesta {
    /// No es suya.
    Nada,
    /// Cambio algo: repintar.
    Cambio,
    Fin(Fin),
}

const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_RE_PAG: u32 = 0x21;
const VK_AV_PAG: u32 = 0x22;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQUIERDA: u32 = 0x25;
const VK_ARRIBA: u32 = 0x26;
const VK_DERECHA: u32 = 0x27;
const VK_ABAJO: u32 = 0x28;

/// **El selector abierto**: lo elegido y cuanto se desplazo la rejilla.
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    pub papel: PapelDelCuaderno,
    /// Solo para la hoja desde la que se abrio (con `con_alcance`).
    pub solo_esta: bool,
    pub con_alcance: bool,
    /// Al crear un cuaderno: el boton dice «Crear».
    pub crear: bool,
    /// Lo desplazada que va la rejilla de muestras, en pixeles.
    pub corrido: f32,
}

impl Selector {
    /// Abre con `inicial` puesto. Un tamano que el selector no ofrece
    /// (cuadrada, de pantalla) pasa a A4, como en Android; sin color, el
    /// blanco.
    pub fn nuevo(inicial: PapelDelCuaderno, con_alcance: bool, crear: bool) -> Selector {
        let mut papel = inicial;
        if !TAMANOS_DEL_SELECTOR.contains(&papel.tamano) {
            papel.tamano = TamanoPapel::A4;
        }
        Selector {
            papel,
            solo_esta: false,
            con_alcance,
            crear,
            corrido: 0.0,
        }
    }

    /// El color puesto, como indice de [`COLORES_DEL_PAPEL`] (el mas parecido;
    /// sin color, el blanco).
    pub fn color_puesto(&self) -> usize {
        let Some(c) = self.papel.color else {
            return 0;
        };
        let d = |rgb: u32| {
            let o = color_rgb(rgb);
            (o.r - c.r).powi(2) + (o.g - c.g).powi(2) + (o.b - c.b).powi(2)
        };
        (0..COLORES_DEL_PAPEL.len())
            .min_by(|a, b| d(COLORES_DEL_PAPEL[*a].1).total_cmp(&d(COLORES_DEL_PAPEL[*b].1)))
            .unwrap_or(0)
    }

    /// Si `z` es lo elegido ahora (para pintarlo marcado).
    pub fn esta_puesto(&self, z: Zona) -> bool {
        match z {
            Zona::Pauta(t) => self.papel.tipo == t,
            Zona::Tamano(t) => self.papel.tamano == t,
            Zona::Orientacion(h) => self.papel.horizontal == h,
            Zona::Color(i) => self.color_puesto() == i,
            Zona::Alcance(solo) => self.solo_esta == solo,
            Zona::Cancelar | Zona::Aceptar => false,
        }
    }

    /// Lo que se puede desplazar la rejilla como mucho.
    pub fn corrido_maximo(d: &Disposicion) -> f32 {
        (d.contenido - d.rejilla.alto).max(0.0)
    }

    /// **Lo que hay bajo `p`** (pixeles de la tarjeta). Una muestra solo si
    /// asoma por la ventana de la rejilla.
    pub fn zona_en(&self, d: &Disposicion, p: (f32, f32)) -> Option<Zona> {
        if d.rejilla.contiene(p) {
            let q = (p.0, p.1 - d.rejilla.y + self.corrido);
            return d
                .muestras
                .iter()
                .find(|(_, hoja, rotulo)| hoja.contiene(q) || rotulo.contiene(q))
                .map(|(t, _, _)| Zona::Pauta(*t));
        }
        d.fijas
            .iter()
            .filter(|(z, _)| self.con_alcance || !matches!(z, Zona::Alcance(_)))
            .find(|(_, c)| c.contiene(p))
            .map(|(z, _)| *z)
    }

    /// **Lo que hace un clic** en `z`.
    pub fn pulsar(&mut self, z: Zona) -> Option<Fin> {
        match z {
            Zona::Pauta(t) => self.papel.tipo = t,
            Zona::Tamano(t) => self.papel.tamano = t,
            Zona::Orientacion(h) => self.papel.horizontal = h,
            Zona::Color(i) => {
                self.papel.color = COLORES_DEL_PAPEL.get(i).map(|c| color_rgb(c.1));
            }
            Zona::Alcance(solo) => self.solo_esta = solo && self.con_alcance,
            Zona::Cancelar => return Some(Fin::Cancelado),
            Zona::Aceptar => return Some(self.aceptar()),
        }
        None
    }

    /// Lo elegido, como sale.
    pub fn aceptar(&self) -> Fin {
        Fin::Elegido(self.papel, self.con_alcance && self.solo_esta)
    }

    /// **La rueda** sobre la rejilla: `dy` pixeles (positivo, hacia abajo).
    /// `true` si se movio.
    pub fn rodar(&mut self, d: &Disposicion, dy: f32) -> bool {
        let antes = self.corrido;
        self.corrido = (self.corrido + dy).clamp(0.0, Self::corrido_maximo(d));
        self.corrido != antes
    }

    /// Desplaza lo justo para que se vea entera la muestra elegida.
    pub fn asegurar_visible(&mut self, d: &Disposicion) {
        let Some((_, hoja, rotulo)) = d.muestras.iter().find(|m| m.0 == self.papel.tipo) else {
            return;
        };
        // Con el rotulo de su apartado si es de la primera fila.
        let cabecera = d
            .grupos
            .iter()
            .find(|(g, _)| *g == self.papel.tipo.grupo())
            .filter(|(_, c)| hoja.y - c.abajo() < 1.0)
            .map_or(hoja.y, |(_, c)| c.y);
        let (arriba, abajo) = (cabecera, rotulo.abajo());
        if arriba < self.corrido {
            self.corrido = arriba;
        } else if abajo > self.corrido + d.rejilla.alto {
            self.corrido = abajo - d.rejilla.alto;
        }
        self.corrido = self.corrido.clamp(0.0, Self::corrido_maximo(d));
    }

    /// **Una tecla** (codigo virtual de Windows).
    pub fn tecla(&mut self, d: &Disposicion, vk: u32) -> Respuesta {
        let todas = TipoPauta::TODAS;
        let i = todas
            .iter()
            .position(|t| *t == self.papel.tipo)
            .unwrap_or(0);
        let nueva = match vk {
            VK_ENTRAR => return Respuesta::Fin(self.aceptar()),
            VK_ESCAPE => return Respuesta::Fin(Fin::Cancelado),
            VK_IZQUIERDA => i.saturating_sub(1),
            VK_DERECHA => (i + 1).min(todas.len() - 1),
            VK_INICIO => 0,
            VK_FIN => todas.len() - 1,
            VK_ARRIBA | VK_ABAJO => vecina(d, self.papel.tipo, vk == VK_ABAJO).unwrap_or(i),
            VK_RE_PAG | VK_AV_PAG => {
                let paso = d.rejilla.alto * 0.9 * if vk == VK_AV_PAG { 1.0 } else { -1.0 };
                return if self.rodar(d, paso) {
                    Respuesta::Cambio
                } else {
                    Respuesta::Nada
                };
            }
            _ => return Respuesta::Nada,
        };
        self.papel.tipo = todas[nueva];
        self.asegurar_visible(d);
        Respuesta::Cambio
    }
}

/// La muestra de la fila de encima (o de debajo) mas cerca a lo ancho de la
/// de `t`, en el indice de `TipoPauta::TODAS`.
fn vecina(d: &Disposicion, t: TipoPauta, abajo: bool) -> Option<usize> {
    let (_, aqui, _) = d.muestras.iter().find(|m| m.0 == t)?;
    let cx = aqui.centro().0;
    let candidatas = d.muestras.iter().filter(|(_, c, _)| {
        if abajo {
            c.y > aqui.y + 1.0
        } else {
            c.y < aqui.y - 1.0
        }
    });
    // La fila mas cercana y, en ella, la mas cerca a lo ancho.
    let fila = candidatas
        .clone()
        .map(|(_, c, _)| c.y)
        .min_by(|a, b| (a - aqui.y).abs().total_cmp(&(b - aqui.y).abs()))?;
    let (elegida, _, _) = candidatas
        .filter(|(_, c, _)| (c.y - fila).abs() < 1.0)
        .min_by(|a, b| {
            (a.1.centro().0 - cx)
                .abs()
                .total_cmp(&(b.1.centro().0 - cx).abs())
        })?;
    TipoPauta::TODAS.iter().position(|x| x == elegida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn centro(c: Caja) -> (f32, f32) {
        c.centro()
    }

    #[test]
    fn salen_las_28_pautas_por_apartados_sin_pisarse_y_lo_de_la_derecha_dentro() {
        let d = disponer(true, 1.0);
        assert_eq!(d.muestras.len(), TipoPauta::TODAS.len());
        assert_eq!(d.grupos.len(), 6);
        // En el orden de Android: las de cada apartado juntas.
        let orden: Vec<TipoPauta> = d.muestras.iter().map(|m| m.0).collect();
        for g in GRUPOS {
            let pos: Vec<usize> = orden
                .iter()
                .enumerate()
                .filter(|(_, t)| t.grupo() == g)
                .map(|(i, _)| i)
                .collect();
            assert!(pos.windows(2).all(|w| w[1] == w[0] + 1), "{g:?} juntas");
        }
        for (i, (_, a, ra)) in d.muestras.iter().enumerate() {
            assert!(a.x >= d.rejilla.x && ra.derecha() <= d.rejilla.derecha() + 0.01);
            for (_, b, _) in &d.muestras[i + 1..] {
                let pisa =
                    a.x < b.derecha() && b.x < a.derecha() && a.y < b.abajo() && b.y < a.abajo();
                assert!(!pisa, "{a:?} pisa {b:?}");
            }
        }
        for (z, c) in &d.fijas {
            assert!(c.x >= d.rejilla.derecha(), "{z:?} a la derecha");
            assert!(c.abajo() <= d.tarjeta.abajo(), "{z:?} dentro");
        }
        // No cabe todo: la rejilla se desplaza.
        assert!(d.contenido > d.rejilla.alto);
        assert!(d.vista_previa.alto > 100.0, "sitio para ver la hoja");
        assert_eq!(columnas(), 6);
    }

    #[test]
    fn sin_alcance_no_salen_solo_esta_ni_todas() {
        let d = disponer(false, 1.0);
        assert!(!d.fijas.iter().any(|(z, _)| matches!(z, Zona::Alcance(_))));
        let con = disponer(true, 1.0);
        let (_, c) = con
            .fijas
            .iter()
            .find(|(z, _)| *z == Zona::Alcance(true))
            .unwrap();
        // Caso negativo: un selector sin alcance no lo atiende.
        let s = Selector::nuevo(PapelDelCuaderno::default(), false, true);
        assert_ne!(s.zona_en(&con, centro(*c)), Some(Zona::Alcance(true)));
    }

    #[test]
    fn un_clic_elige_pauta_tamano_orientacion_y_color_y_crear_lo_devuelve() {
        let d = disponer(false, 1.0);
        let mut s = Selector::nuevo(PapelDelCuaderno::default(), false, true);
        let rayada = d
            .muestras
            .iter()
            .find(|m| m.0 == TipoPauta::Rayada)
            .unwrap();
        let p = (rayada.1.centro().0, rayada.1.centro().1 + d.rejilla.y);
        assert_eq!(s.zona_en(&d, p), Some(Zona::Pauta(TipoPauta::Rayada)));
        let fija = |z: Zona| centro(d.fijas.iter().find(|(x, _)| *x == z).unwrap().1);
        for z in [
            Zona::Pauta(TipoPauta::Rayada),
            Zona::Tamano(TamanoPapel::A5),
            Zona::Orientacion(true),
            Zona::Color(1),
        ] {
            assert_eq!(s.pulsar(z), None);
        }
        assert!(s.esta_puesto(Zona::Color(1)));
        assert_eq!(s.zona_en(&d, fija(Zona::Aceptar)), Some(Zona::Aceptar));
        let Some(Fin::Elegido(papel, solo)) = s.pulsar(Zona::Aceptar) else {
            panic!("tenia que elegir");
        };
        assert!(!solo);
        assert_eq!(papel.tipo, TipoPauta::Rayada);
        assert_eq!(papel.tamano, TamanoPapel::A5);
        assert!(papel.horizontal);
        assert_eq!(papel.color, Some(color_rgb(0xFDF6E3)));
        assert_eq!(s.pulsar(Zona::Cancelar), Some(Fin::Cancelado));
    }

    #[test]
    fn la_rueda_desplaza_las_muestras_y_lo_tapado_no_se_pulsa() {
        let d = disponer(true, 1.0);
        let mut s = Selector::nuevo(PapelDelCuaderno::default(), true, false);
        let ultima = d.muestras.last().unwrap();
        let en_pantalla = |s: &Selector| {
            (
                ultima.1.centro().0,
                ultima.1.centro().1 + d.rejilla.y - s.corrido,
            )
        };
        // Al principio la ultima esta por debajo de la ventana.
        assert_eq!(s.zona_en(&d, en_pantalla(&s)), None);
        assert!(s.rodar(&d, 10_000.0));
        assert_eq!(s.corrido, Selector::corrido_maximo(&d));
        assert_eq!(s.zona_en(&d, en_pantalla(&s)), Some(Zona::Pauta(ultima.0)));
        assert!(!s.rodar(&d, 50.0), "ya esta abajo del todo");
        assert!(s.rodar(&d, -10_000.0));
        assert_eq!(s.corrido, 0.0);
    }

    #[test]
    fn las_flechas_recorren_las_muestras_y_las_traen_a_la_vista() {
        let d = disponer(false, 1.0);
        let mut s = Selector::nuevo(PapelDelCuaderno::default(), false, true);
        assert_eq!(s.papel.tipo, TipoPauta::Cuadros);
        assert_eq!(s.tecla(&d, VK_DERECHA), Respuesta::Cambio);
        assert_eq!(s.papel.tipo, TipoPauta::Cuadros1cm);
        // Abajo: a la fila de debajo (las rayadas), en su columna.
        s.tecla(&d, VK_ABAJO);
        assert_eq!(s.papel.tipo.grupo(), GrupoPauta::Rayadas);
        assert_eq!(s.papel.tipo, TipoPauta::RayadaAncha);
        s.tecla(&d, VK_ARRIBA);
        assert_eq!(s.papel.tipo, TipoPauta::Cuadros1cm);
        s.tecla(&d, VK_FIN);
        assert_eq!(s.papel.tipo, TipoPauta::Mes);
        assert!(s.corrido > 0.0, "bajo hasta la ultima");
        s.tecla(&d, VK_INICIO);
        assert_eq!(s.papel.tipo, TipoPauta::Lisa);
        assert_eq!(s.corrido, 0.0, "y sube con el rotulo de su apartado");
        assert_eq!(s.tecla(&d, VK_IZQUIERDA), Respuesta::Cambio);
        assert_eq!(s.papel.tipo, TipoPauta::Lisa, "no da la vuelta");
        assert_eq!(
            s.tecla(&d, VK_ENTRAR),
            Respuesta::Fin(Fin::Elegido(s.papel, false))
        );
        assert_eq!(s.tecla(&d, VK_ESCAPE), Respuesta::Fin(Fin::Cancelado));
        // Caso negativo: una letra no es suya.
        assert_eq!(s.tecla(&d, 0x41), Respuesta::Nada);
    }

    #[test]
    fn abre_con_el_papel_de_la_hoja_y_un_tamano_raro_pasa_a_a4() {
        let raro = PapelDelCuaderno {
            tamano: TamanoPapel::Cuadrada,
            color: Some(color_rgb(0x131313)),
            ..PapelDelCuaderno::default()
        };
        let s = Selector::nuevo(raro, true, false);
        assert_eq!(s.papel.tamano, TamanoPapel::A4);
        assert_eq!(s.color_puesto(), 3, "casi negro: el oscuro");
        assert!(!s.esta_puesto(Zona::Alcance(true)), "de entrada, todas");
        let mut s = s;
        s.pulsar(Zona::Alcance(true));
        assert_eq!(s.aceptar(), Fin::Elegido(s.papel, true));
    }

    #[test]
    fn todas_las_claves_tienen_su_forma() {
        for g in GRUPOS {
            assert!(clave_del_grupo(g).starts_with("cuaderno-papel-grupo-"));
        }
        assert_eq!(
            clave_de_la_pauta(TipoPauta::Cuadros1cm),
            "lienzo-pauta-cuadros-1cm"
        );
        assert_eq!(clave_del_color(2), "cuaderno-papel-color-gris");
    }
}
