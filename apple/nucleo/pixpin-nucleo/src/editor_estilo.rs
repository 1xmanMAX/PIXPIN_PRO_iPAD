//! **El estilo de la barra** del editor de Swift: color del trazo, fondo,
//! como se rellena, grosor, linea continua o a trazos, temblor y opacidad.
//!
//! Es el panel lateral de Windows (`panel_dibujo::aplicar` con
//! `AccionPanel::Estilo`): el cambio queda SIEMPRE como el «actual» con el
//! que nace lo proximo (`Gesto::estilo`, y el grosor del lapiz en
//! `grosor_tinta`), y si hay algo elegido se le aplica en un paso de deshacer
//! (`estilo::aplicar_a`), solo a lo que admite ese mando
//! (`estilo::propiedades_de`, la tabla del movil).

use pindesk_motor2d::elemento::{ColorRgba, Elemento, EstiloTrazo};
use pindesk_motor2d::estilo::{self, CambioEstilo, NivelGrosor, Propiedad};
use pindesk_motor2d::relleno::EstiloRelleno;
use pindesk_motor2d::seleccion::Seleccion;

use crate::editor::EditorLienzo;

/// Un color con sus cuatro canales en `0..1`.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct ColorEstilo {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// Los tres grosores de Excalidraw (`strokeWidth` 1, 2 y 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GrosorEstilo {
    Fino,
    Medio,
    Grueso,
}

/// Continua, a trazos o de puntos (`strokeStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LineaEstilo {
    Continua,
    Discontinua,
    Punteada,
    /// Raya y punto, la de los ejes de los planos (Windows, 17-oct).
    RayaPunto,
}

/// Como se pinta el fondo (`fillStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RellenoEstilo {
    Solido,
    Rayado,
    Cruzado,
    Zigzag,
    /// El rayado limpio propio de PixPin (`lineaspixpin`).
    Lineas,
}

/// Lo que ensena la barra: el estilo de lo elegido (el primero) o, sin
/// nada elegido, el «actual» con el que nace lo proximo.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct EstiloLienzo {
    pub trazo: ColorEstilo,
    /// `None`: transparente.
    pub fondo: Option<ColorEstilo>,
    pub relleno: RellenoEstilo,
    pub grosor: GrosorEstilo,
    /// El de verdad, en la medida de las figuras (1 fino, 2 medio, 4
    /// grueso... de 0,2 a 40): el del deslizador.
    pub grosor_libre: f32,
    pub linea: LineaEstilo,
    /// 0 arquitecto, 1 artista, 2 caricaturista.
    pub rugosidad: f32,
    /// 0..1.
    pub opacidad: f32,
}

/// Un mando de la barra pulsado.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum CambioDeEstilo {
    Trazo { color: ColorEstilo },
    Fondo { color: Option<ColorEstilo> },
    Relleno { relleno: RellenoEstilo },
    Grosor { grosor: GrosorEstilo },
    /// Uno cualquiera (`EstiloLienzo::grosor_libre`).
    GrosorLibre { valor: f32 },
    Linea { linea: LineaEstilo },
    Rugosidad { valor: f32 },
    Opacidad { valor: f32 },
}

fn color_de(c: ColorEstilo) -> ColorRgba {
    let f = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    ColorRgba {
        r: f(c.r),
        g: f(c.g),
        b: f(c.b),
        a: f(c.a),
    }
}

fn color_hacia(c: ColorRgba) -> ColorEstilo {
    ColorEstilo {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn grosor_de(g: GrosorEstilo) -> NivelGrosor {
    match g {
        GrosorEstilo::Fino => NivelGrosor::Fino,
        GrosorEstilo::Medio => NivelGrosor::Medio,
        GrosorEstilo::Grueso => NivelGrosor::Grueso,
    }
}

fn grosor_hacia(g: NivelGrosor) -> GrosorEstilo {
    match g {
        NivelGrosor::Fino => GrosorEstilo::Fino,
        NivelGrosor::Medio => GrosorEstilo::Medio,
        NivelGrosor::Grueso => GrosorEstilo::Grueso,
    }
}

fn linea_de(l: LineaEstilo) -> EstiloTrazo {
    match l {
        LineaEstilo::Continua => EstiloTrazo::Solido,
        LineaEstilo::Discontinua => EstiloTrazo::Discontinuo,
        LineaEstilo::Punteada => EstiloTrazo::Punteado,
        LineaEstilo::RayaPunto => EstiloTrazo::RayaPunto,
    }
}

fn linea_hacia(l: EstiloTrazo) -> LineaEstilo {
    match l {
        EstiloTrazo::Solido => LineaEstilo::Continua,
        EstiloTrazo::Discontinuo => LineaEstilo::Discontinua,
        EstiloTrazo::Punteado => LineaEstilo::Punteada,
        EstiloTrazo::RayaPunto => LineaEstilo::RayaPunto,
    }
}

fn relleno_de(r: RellenoEstilo) -> EstiloRelleno {
    match r {
        RellenoEstilo::Solido => EstiloRelleno::Solido,
        RellenoEstilo::Rayado => EstiloRelleno::Rayado,
        RellenoEstilo::Cruzado => EstiloRelleno::Cruzado,
        RellenoEstilo::Zigzag => EstiloRelleno::Zigzag,
        RellenoEstilo::Lineas => EstiloRelleno::LineasPindesk,
    }
}

fn relleno_hacia(r: EstiloRelleno) -> RellenoEstilo {
    match r {
        EstiloRelleno::Solido => RellenoEstilo::Solido,
        EstiloRelleno::Rayado => RellenoEstilo::Rayado,
        EstiloRelleno::Cruzado => RellenoEstilo::Cruzado,
        EstiloRelleno::Zigzag => RellenoEstilo::Zigzag,
        EstiloRelleno::LineasPindesk => RellenoEstilo::Lineas,
    }
}

/// El cambio del motor y la propiedad de la tabla que lo admite.
fn al_motor(c: CambioDeEstilo) -> (CambioEstilo, Propiedad) {
    match c {
        CambioDeEstilo::Trazo { color } => (CambioEstilo::Trazo(color_de(color)), Propiedad::Trazo),
        CambioDeEstilo::Fondo { color } => {
            (CambioEstilo::Relleno(color.map(color_de)), Propiedad::Fondo)
        }
        CambioDeEstilo::Relleno { relleno } => (
            CambioEstilo::EstiloRelleno(relleno_de(relleno)),
            Propiedad::Relleno,
        ),
        CambioDeEstilo::Grosor { grosor } => {
            (CambioEstilo::Grosor(grosor_de(grosor)), Propiedad::Grosor)
        }
        CambioDeEstilo::GrosorLibre { valor } => {
            (CambioEstilo::GrosorLibre(valor), Propiedad::Grosor)
        }
        CambioDeEstilo::Linea { linea } => {
            (CambioEstilo::Estilo(linea_de(linea)), Propiedad::Linea)
        }
        CambioDeEstilo::Rugosidad { valor } => (
            CambioEstilo::Rugosidad(if valor.is_finite() { valor } else { 1.0 }),
            Propiedad::Rugosidad,
        ),
        CambioDeEstilo::Opacidad { valor } => (
            CambioEstilo::Opacidad(if valor.is_finite() { valor } else { 1.0 }),
            Propiedad::Opacidad,
        ),
    }
}

/// El estilo de un elemento como lo ensena la barra.
fn de_elemento(e: &Elemento) -> EstiloLienzo {
    EstiloLienzo {
        trazo: color_hacia(e.trazo),
        fondo: e.relleno.map(color_hacia),
        relleno: relleno_hacia(e.estilo_relleno),
        grosor: grosor_hacia(NivelGrosor::de_elemento(&e.figura, e.grosor)),
        grosor_libre: estilo::grosor_de_forma_de(e),
        linea: linea_hacia(e.estilo),
        rugosidad: e.rugosidad,
        opacidad: e.opacidad,
    }
}

#[uniffi::export]
impl EditorLienzo {
    /// **El estilo que ensena la barra**: el de lo elegido (el primero que
    /// siga vivo) o el «actual» con el que nace lo proximo.
    pub fn estilo(&self) -> EstiloLienzo {
        let st = self.tomar();
        if let Some(e) = st
            .gesto
            .seleccion
            .ids()
            .iter()
            .find_map(|id| st.escena.buscar(*id).filter(|e| !e.borrado))
        {
            return de_elemento(e);
        }
        let s = &st.gesto.estilo;
        EstiloLienzo {
            trazo: color_hacia(s.trazo),
            fondo: s.relleno.map(color_hacia),
            relleno: relleno_hacia(s.estilo_relleno),
            grosor: grosor_hacia(s.grosor),
            grosor_libre: s.grosor_de_forma(),
            linea: linea_hacia(s.estilo),
            rugosidad: s.rugosidad,
            opacidad: s.opacidad,
        }
    }

    /// **Un mando de la barra**: queda como el estilo de lo proximo y, si
    /// hay algo elegido que lo admite, se le aplica en un paso de deshacer.
    /// Devuelve si cambio el dibujo (entonces hay que guardar).
    pub fn cambiar_estilo(&self, cambio: CambioDeEstilo) -> bool {
        let hecho = self.cambiar_estilo_sin_escala(cambio);
        self.poner_a_escala() || hecho
    }

    fn cambiar_estilo_sin_escala(&self, cambio: CambioDeEstilo) -> bool {
        let (c, propiedad) = al_motor(cambio);
        let mut guarda = self.tomar();
        let st = &mut *guarda;
        st.gesto.estilo.aplicar(c);
        if matches!(c, CambioEstilo::Grosor(_) | CambioEstilo::GrosorLibre(_)) {
            st.gesto.grosor_tinta = st.gesto.estilo.grosor_de_tinta();
        }
        let destino = destino_de(st, propiedad);
        let pasos = st.escena.pasos_cerrados();
        if !destino.esta_vacia() && st.gesto.en_reposo() {
            estilo::aplicar_a(&mut st.escena, &destino, c);
        }
        let cambio_dibujo = st.escena.pasos_cerrados() != pasos;
        drop(guarda);
        if cambio_dibujo {
            self.subir_cambios();
        }
        self.subir_version();
        cambio_dibujo
    }
}

/// Lo elegido (y vivo) que admite el mando `propiedad`.
fn destino_de(st: &crate::editor::Estado, propiedad: Propiedad) -> Seleccion {
    let mut destino = Seleccion::nueva();
    destino.poner_todos(st.gesto.seleccion.ids().iter().copied().filter(|id| {
        st.escena
            .buscar(*id)
            .is_some_and(|e| estilo::propiedades_de(&e.figura).contains(&propiedad))
    }));
    destino
}

/// **Lo que se arrastra en el panel** (Windows 8b11e547, 19f0c8c9): la
/// opacidad, el cuadro del color y sus tiras cambian el estilo con cada
/// movimiento del raton, y todo el arrastre es UN solo paso de deshacer
/// (`estilo::aplicar_en_el_paso`). Se empieza al pulsar, se arrastra y se
/// termina al soltar.
#[uniffi::export]
impl EditorLienzo {
    /// Abre el paso del arrastre (si no hay un gesto a medias).
    pub fn empezar_arrastre_de_estilo(&self) {
        let mut guarda = self.tomar();
        let st = &mut *guarda;
        if st.arrastre_estilo || !st.gesto.en_reposo() {
            return;
        }
        st.escena.abrir_paso();
        st.arrastre_estilo = true;
    }

    /// **Un movimiento del arrastre**: queda como el estilo de lo proximo y
    /// se aplica a lo elegido dentro del paso abierto. Sin arrastre empezado
    /// es un cambio normal (su propio paso). Devuelve si cambio el dibujo.
    pub fn arrastrar_estilo(&self, cambio: CambioDeEstilo) -> bool {
        let (c, propiedad) = al_motor(cambio);
        let mut guarda = self.tomar();
        let st = &mut *guarda;
        if !st.arrastre_estilo {
            drop(guarda);
            return self.cambiar_estilo(cambio);
        }
        st.gesto.estilo.aplicar(c);
        if matches!(c, CambioEstilo::Grosor(_) | CambioEstilo::GrosorLibre(_)) {
            st.gesto.grosor_tinta = st.gesto.estilo.grosor_de_tinta();
        }
        let destino = destino_de(st, propiedad);
        let toca = !destino.esta_vacia();
        if toca {
            estilo::aplicar_en_el_paso(&mut st.escena, &destino, c);
        }
        drop(guarda);
        self.subir_version();
        toca
    }

    /// Cierra el paso del arrastre: un solo `⌘Z` para todo. Devuelve si
    /// cambio el dibujo (entonces hay que guardar).
    pub fn terminar_arrastre_de_estilo(&self) -> bool {
        let mut guarda = self.tomar();
        let st = &mut *guarda;
        if !st.arrastre_estilo {
            return false;
        }
        st.arrastre_estilo = false;
        let pasos = st.escena.pasos_cerrados();
        st.escena.cerrar_paso();
        let cambio_dibujo = st.escena.pasos_cerrados() != pasos;
        drop(guarda);
        if cambio_dibujo {
            self.subir_cambios();
        }
        self.subir_version();
        self.poner_a_escala() || cambio_dibujo
    }

    /// **El trazo a mano con que nace lo proximo** (Windows 19f0c8c9: «las
    /// figuras nacen a mano, o con el ultimo trazo a mano elegido»), sin
    /// tocar lo elegido: lo pone el Mac al abrir con lo que recuerda
    /// `Nucleo::lienzo_rugosidad`.
    pub fn poner_rugosidad_de_lo_nuevo(&self, valor: f32) {
        let v = if valor.is_finite() { valor.round().clamp(0.0, 2.0) } else { 1.0 };
        self.tomar().gesto.estilo.rugosidad = v;
        self.subir_version();
    }
}

// --- Lo propio de cada herramienta (Android `propiedadesPara`) -------------

/// Un mando del punto del estilo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MandoDelEstilo {
    Trazo,
    Grosor,
    Opacidad,
    Linea,
    Rugosidad,
    Fondo,
    Relleno,
    /// En pico o redondas.
    Esquinas,
    /// Recta, curva o de codos.
    TipoFlecha,
    /// La letra de un texto (y la de un numero, una cota...) y su tamano.
    Letra,
    Tamano,
    /// Negrita, cursiva y tachado.
    Cara,
    Alineacion,
    /// En que va metido un numero.
    FormaSerie,
}

/// Lo de una letra, una flecha o un numero que ensena el punto del estilo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FormaLienzo {
    /// El nombre de la letra (`LetraLienzo::nombre`).
    pub familia: String,
    pub tamano: f32,
    pub negrita: bool,
    pub cursiva: bool,
    pub tachado: bool,
    /// 0 izquierda, 1 centro, 2 derecha.
    pub alineacion: u8,
    pub redondo: bool,
    /// 0 recta, 1 curva, 2 de codos.
    pub tipo_flecha: u8,
    /// 0 circulo, 1 cuadrado, 2 rombo, 3 triangulo.
    pub forma_serie: u8,
}

/// Un cambio de lo de arriba.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum CambioDeForma {
    Familia { nombre: String },
    Tamano { valor: f32 },
    Negrita { si: bool },
    Cursiva { si: bool },
    Tachado { si: bool },
    Alineacion { cual: u8 },
    Redondo { si: bool },
    TipoFlecha { cual: u8 },
    FormaSerie { cual: u8 },
}

/// Una letra del lienzo: su nombre de familia y como se dice.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LetraLienzo {
    pub nombre: String,
    pub etiqueta: String,
}

/// **Las letras del lienzo**, en su orden.
#[uniffi::export]
pub fn letras_del_lienzo() -> Vec<LetraLienzo> {
    pindesk_motor2d::texto::FUENTES
        .iter()
        .map(|f| LetraLienzo {
            nombre: f.nombre.into(),
            etiqueta: f.etiqueta.into(),
        })
        .collect()
}

use pindesk_motor2d::elemento::Figura;
use pindesk_motor2d::estilo::{CambioForma, TipoFlecha};
use pindesk_motor2d::gesto::Herramienta;
use pindesk_motor2d::serie::FormaDeSerie;
use pindesk_motor2d::texto::AlineacionTexto;

fn alineacion_de(n: u8) -> AlineacionTexto {
    match n {
        1 => AlineacionTexto::Centro,
        2 => AlineacionTexto::Derecha,
        _ => AlineacionTexto::Izquierda,
    }
}

fn alineacion_hacia(a: AlineacionTexto) -> u8 {
    match a {
        AlineacionTexto::Izquierda => 0,
        AlineacionTexto::Centro => 1,
        AlineacionTexto::Derecha => 2,
    }
}

fn flecha_hacia(t: TipoFlecha) -> u8 {
    match t {
        TipoFlecha::Afilada => 0,
        TipoFlecha::Curva => 1,
        TipoFlecha::Codos => 2,
    }
}

fn serie_hacia(f: FormaDeSerie) -> u8 {
    FormaDeSerie::TODAS.iter().position(|x| *x == f).unwrap_or(0) as u8
}

/// Los mandos que tienen sentido en una figura, en el orden del panel.
fn mandos_de_figura(f: &Figura) -> Vec<MandoDelEstilo> {
    use MandoDelEstilo as M;
    let p = estilo::propiedades_de(f);
    let si = |x: Propiedad| p.contains(&x);
    let mut v = Vec::new();
    let mut pon = |m: M, cuando: bool| {
        if cuando {
            v.push(m);
        }
    };
    pon(M::Trazo, si(Propiedad::Trazo));
    pon(M::FormaSerie, matches!(f, Figura::Serie { .. }));
    pon(M::Letra, estilo::lleva_letra(f));
    pon(M::Tamano, matches!(f, Figura::Texto { .. } | Figura::Serie { .. }));
    pon(M::Cara, matches!(f, Figura::Texto { .. }));
    pon(M::Alineacion, matches!(f, Figura::Texto { .. }));
    pon(M::Grosor, si(Propiedad::Grosor));
    pon(M::Opacidad, si(Propiedad::Opacidad));
    pon(M::TipoFlecha, matches!(f, Figura::Flecha { .. }));
    pon(M::Linea, si(Propiedad::Linea));
    // A mano no hay pulso que elegir: es el de la mano.
    let a_mano = matches!(f, Figura::Lapiz { .. } | Figura::Resaltador { .. });
    pon(M::Rugosidad, si(Propiedad::Rugosidad) && !a_mano);
    pon(M::Fondo, si(Propiedad::Fondo));
    pon(M::Relleno, si(Propiedad::Relleno));
    pon(M::Esquinas, matches!(f, Figura::Rectangulo | Figura::Rombo));
    v
}

/// La figura que hace cada herramienta, para saber sus mandos.
fn figura_de(h: Herramienta) -> Option<Figura> {
    let flecha = |codos| Figura::Flecha {
        puntos: Vec::new(),
        punta_inicio: pindesk_motor2d::formas::TipoPunta::Ninguna,
        punta_fin: pindesk_motor2d::formas::TipoPunta::Flecha,
        codos,
    };
    Some(match h {
        Herramienta::Resaltador => Figura::Resaltador { puntos: Vec::new() },
        Herramienta::Rectangulo => Figura::Rectangulo,
        Herramienta::Rombo => Figura::Rombo,
        Herramienta::Elipse => Figura::Elipse,
        Herramienta::Arco => Figura::Arco {
            inicio: 0.0,
            barrido: None,
        },
        Herramienta::Linea => Figura::Linea { puntos: Vec::new() },
        Herramienta::Flecha | Herramienta::FlechaLibre => flecha(false),
        Herramienta::FlechaCodos => flecha(true),
        Herramienta::Texto => Figura::Texto {
            texto: String::new(),
            tam: 20.0,
            familia: String::new(),
        },
        Herramienta::Serie => Figura::Serie { numero: 1 },
        Herramienta::Punto => Figura::Punto {
            letra: String::new(),
            angulo: 0.0,
            radio: 1.0,
        },
        Herramienta::Cota => Figura::Cota { puntos: Vec::new() },
        Herramienta::EscalaGrafica => Figura::EscalaGrafica,
        Herramienta::Mosaico => Figura::Mosaico { desenfoque: false },
        _ => return None,
    })
}

#[uniffi::export]
impl EditorLienzo {
    /// **Los mandos de lo elegido** (los comunes a todo) o, sin nada, los de
    /// la herramienta: con la letra no sale el grosor de una linea.
    pub fn mandos_del_estilo(&self) -> Vec<MandoDelEstilo> {
        use MandoDelEstilo as M;
        let st = self.tomar();
        let vivos: Vec<&Elemento> = st
            .gesto
            .seleccion
            .ids()
            .iter()
            .filter_map(|id| st.escena.buscar(*id).filter(|e| !e.borrado))
            .collect();
        if let Some((primero, resto)) = vivos.split_first() {
            let mut v = mandos_de_figura(&primero.figura);
            for e in resto {
                let suyos = mandos_de_figura(&e.figura);
                v.retain(|m| suyos.contains(m));
            }
            return v;
        }
        match st.gesto.herramienta {
            Herramienta::Lapiz | Herramienta::Grafito | Herramienta::Resaltador => {
                vec![M::Trazo, M::Grosor, M::Opacidad]
            }
            Herramienta::Relleno => vec![M::Trazo, M::Relleno, M::Opacidad],
            Herramienta::Angulo => vec![M::Trazo, M::Letra, M::Grosor, M::Opacidad, M::Linea],
            // El tipo lo dice la herramienta.
            h @ (Herramienta::FlechaLibre | Herramienta::FlechaCodos) => {
                let mut v = figura_de(h).map(|f| mandos_de_figura(&f)).unwrap_or_default();
                v.retain(|m| *m != M::TipoFlecha);
                v
            }
            h => figura_de(h).map(|f| mandos_de_figura(&f)).unwrap_or_default(),
        }
    }

    /// Lo de la letra, la flecha y el numero: de lo elegido o de lo proximo.
    pub fn forma(&self) -> FormaLienzo {
        let st = self.tomar();
        let s = &st.gesto.estilo;
        let mut f = FormaLienzo {
            familia: pindesk_motor2d::texto::nombre_de_familia(s.familia).into(),
            tamano: if s.tamano_letra > 0.0 {
                s.tamano_letra
            } else {
                pindesk_motor2d::texto::TAM_POR_DEFECTO
            },
            negrita: s.negrita,
            cursiva: s.cursiva,
            tachado: s.tachado,
            alineacion: alineacion_hacia(s.alineacion),
            redondo: s.redondo,
            tipo_flecha: if s.codos {
                2
            } else {
                u8::from(s.curva)
            },
            forma_serie: serie_hacia(s.forma_serie),
        };
        let elegido = st
            .gesto
            .seleccion
            .ids()
            .iter()
            .find_map(|id| st.escena.buscar(*id).filter(|e| !e.borrado));
        if let Some(e) = elegido {
            f.redondo = e.redondo;
            if let Some(t) = TipoFlecha::de(e) {
                f.tipo_flecha = flecha_hacia(t);
            }
            match &e.figura {
                Figura::Texto { tam, familia, .. } => {
                    f.familia.clone_from(familia);
                    f.tamano = *tam;
                    f.negrita = e.extras.negrita;
                    f.cursiva = e.extras.cursiva;
                    f.tachado = e.extras.tachado;
                    f.alineacion = alineacion_hacia(e.extras.alineacion.unwrap_or_default());
                }
                Figura::Serie { .. } => {
                    f.tamano = e.ancho.min(e.alto) / 2.0 / pindesk_motor2d::serie::RADIO_POR_LETRA;
                    f.forma_serie = serie_hacia(e.extras.forma_serie);
                    f.familia = e.extras.familia.clone().unwrap_or_default();
                }
                _ => {
                    if let Some(n) = &e.extras.familia {
                        f.familia.clone_from(n);
                    }
                }
            }
        }
        f
    }

    /// **Cambia lo de la letra, la flecha o el numero**: para lo proximo y
    /// para lo elegido (tambien el texto que se esta escribiendo), en un paso
    /// de deshacer. Devuelve si cambio el dibujo.
    pub fn cambiar_forma(&self, cambio: CambioDeForma) -> bool {
        let c = match cambio {
            CambioDeForma::Familia { nombre } => {
                CambioForma::Familia(pindesk_motor2d::texto::numero_de_familia(&nombre))
            }
            CambioDeForma::Tamano { valor } => {
                CambioForma::TamanoLetra(if valor.is_finite() { valor.clamp(4.0, 400.0) } else { 20.0 })
            }
            CambioDeForma::Negrita { si } => CambioForma::Negrita(si),
            CambioDeForma::Cursiva { si } => CambioForma::Cursiva(si),
            CambioDeForma::Tachado { si } => CambioForma::Tachado(si),
            CambioDeForma::Alineacion { cual } => CambioForma::Alineacion(alineacion_de(cual)),
            CambioDeForma::Redondo { si } => CambioForma::Bordes { redondo: si },
            CambioDeForma::TipoFlecha { cual } => CambioForma::TipoFlecha(match cual {
                1 => TipoFlecha::Curva,
                2 => TipoFlecha::Codos,
                _ => TipoFlecha::Afilada,
            }),
            CambioDeForma::FormaSerie { cual } => CambioForma::FormaSerie(
                FormaDeSerie::TODAS.get(cual as usize).copied().unwrap_or_default(),
            ),
        };
        let mut guarda = self.tomar();
        let st = &mut *guarda;
        st.gesto.estilo.aplicar_forma(c);
        let destino = st.gesto.seleccion.clone();
        let hecho = !destino.esta_vacia()
            && st.gesto.en_reposo()
            && estilo::aplicar_forma(&mut st.escena, &destino, c);
        drop(guarda);
        if hecho {
            self.subir_cambios();
        }
        self.subir_version();
        hecho
    }
}

// --- El punto del estilo (Windows fc686a43, Android 0.241) ----------------

/// Un sitio del abanico del punto del estilo, respecto de su centro.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct SitioDelAbanico {
    pub x: f32,
    pub y: f32,
}

/// **Los colores del abanico**: los recientes y la paleta corta, sin
/// repetir y con tope (`pindesk_ui::punto_de_estilo::colores_del_abanico`).
#[uniffi::export]
pub fn abanico_de_estilo(recientes: Vec<ColorEstilo>) -> Vec<ColorEstilo> {
    let r: Vec<ColorRgba> = recientes.into_iter().map(color_de).collect();
    pindesk_ui::punto_de_estilo::colores_del_abanico(&r).into_iter().map(color_hacia).collect()
}

/// **Donde cae cada uno de los `n` del abanico** del rincon de arriba a la
/// izquierda (hacia el lienzo), en puntos.
#[uniffi::export]
pub fn sitios_del_abanico_de_estilo(n: u32) -> Vec<SitioDelAbanico> {
    pindesk_ui::punto_de_estilo::sitios_del_rincon(n as usize, 1.0)
        .into_iter()
        .map(|(x, y)| SitioDelAbanico { x, y })
        .collect()
}

/// **El del abanico bajo el raton** (`x`, `y` respecto del centro del
/// punto) de `n`, o `None`.
#[uniffi::export]
pub fn cual_del_abanico_de_estilo(x: f32, y: f32, n: u32) -> Option<u32> {
    let s = pindesk_ui::punto_de_estilo::sitios_del_rincon(n as usize, 1.0);
    pindesk_ui::punto_de_estilo::cual_del_abanico((x, y), &s, pindesk_ui::punto_de_estilo::BOLA_DEL_ABANICO)
        .map(|i| i as u32)
}

/// **Lo que mide el punto de dentro** para el grosor elegido (el mismo para
/// el lapiz y las figuras, «un solo grosor» de Windows 00f50359).
#[uniffi::export]
pub fn lado_del_punto_de_estilo(grosor: GrosorEstilo) -> f32 {
    pindesk_ui::punto_de_estilo::lado_de_dentro(grosor_de(grosor).de_forma() * 2.0)
}

/// Lo que se mueve el raton antes de que el clic del punto sea un arrastre.
#[uniffi::export]
pub fn umbral_del_punto_de_estilo() -> f32 {
    pindesk_ui::punto_de_estilo::UMBRAL_DE_ARRASTRE
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cada herramienta con lo suyo: escribiendo no sale el grosor de una
    /// linea; y el grosor es uno cualquiera, no tres.
    #[test]
    fn cada_herramienta_ensena_lo_suyo() {
        use MandoDelEstilo as M;
        let dir = std::env::temp_dir().join(format!("pindesk-estilo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let e = EditorLienzo::de_fichero(dir.join("a.excalidraw").display().to_string(), true).unwrap();
        e.herramienta("texto".into()).unwrap();
        let v = e.mandos_del_estilo();
        assert!(v.contains(&M::Letra) && v.contains(&M::Tamano) && v.contains(&M::Cara), "{v:?}");
        assert!(!v.contains(&M::Grosor) && !v.contains(&M::Linea) && !v.contains(&M::Fondo), "{v:?}");
        e.herramienta("lapiz".into()).unwrap();
        assert_eq!(e.mandos_del_estilo(), [M::Trazo, M::Grosor, M::Opacidad]);
        e.herramienta("serie".into()).unwrap();
        assert!(e.mandos_del_estilo().contains(&M::FormaSerie));
        e.herramienta("seleccion".into()).unwrap();
        assert!(e.mandos_del_estilo().is_empty());
        e.cambiar_estilo(CambioDeEstilo::GrosorLibre { valor: 7.5 });
        assert_eq!(e.estilo().grosor_libre, 7.5);
        assert_eq!(e.tomar().gesto.grosor_tinta, 3.75);
        e.cambiar_estilo(CambioDeEstilo::Grosor { grosor: GrosorEstilo::Fino });
        assert_eq!(e.estilo().grosor_libre, 1.0);
        e.cambiar_forma(CambioDeForma::Familia { nombre: "Caveat".into() });
        e.cambiar_forma(CambioDeForma::Negrita { si: true });
        e.cambiar_forma(CambioDeForma::FormaSerie { cual: 2 });
        let f = e.forma();
        assert_eq!((f.familia.as_str(), f.negrita, f.forma_serie), ("Caveat", true, 2));
        assert_eq!(letras_del_lienzo().len(), 8);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn las_conversiones_van_y_vuelven() {
        for g in [
            GrosorEstilo::Fino,
            GrosorEstilo::Medio,
            GrosorEstilo::Grueso,
        ] {
            assert_eq!(grosor_hacia(grosor_de(g)), g);
        }
        for l in [
            LineaEstilo::Continua,
            LineaEstilo::Discontinua,
            LineaEstilo::Punteada,
            LineaEstilo::RayaPunto,
        ] {
            assert_eq!(linea_hacia(linea_de(l)), l);
        }
        for r in [
            RellenoEstilo::Solido,
            RellenoEstilo::Rayado,
            RellenoEstilo::Cruzado,
            RellenoEstilo::Zigzag,
            RellenoEstilo::Lineas,
        ] {
            assert_eq!(relleno_hacia(relleno_de(r)), r);
        }
    }

    #[test]
    fn un_color_fuera_de_rango_se_recorta() {
        let c = color_de(ColorEstilo {
            r: 2.0,
            g: -1.0,
            b: f32::NAN,
            a: 0.5,
        });
        assert_eq!((c.r, c.g, c.b, c.a), (1.0, 0.0, 0.0, 0.5));
    }
}

/// **Claro u oscuro** (Windows 36e192f9, Android 0.286): el boton de la
/// barra de arriba del lienzo, siempre a la vista.
#[uniffi::export]
impl EditorLienzo {
    /// Si el papel es de noche (la regla unica del motor,
    /// `escena::es_papel_de_noche`): el boton ensena el sol o la luna.
    pub fn papel_de_noche(&self) -> bool {
        pindesk_motor2d::escena::es_papel_de_noche(self.tomar().escena.fondo)
    }

    /// Del papel de noche al blanco y de cualquier otro al de noche, en un
    /// paso de deshacer. `false` a mitad de un gesto o si no cambio nada.
    pub fn alternar_dia_noche(&self) -> bool {
        let mut st = self.tomar();
        if !st.gesto.en_reposo() {
            return false;
        }
        st.escena.abrir_paso();
        let si = st.escena.alternar_dia_noche();
        st.escena.cerrar_paso();
        drop(st);
        if si {
            self.subir_cambios();
            self.subir_version();
        }
        si
    }
}

#[cfg(test)]
mod pruebas_dia_noche {
    use crate::editor::EditorLienzo;

    #[test]
    fn claro_u_oscuro_con_su_deshacer() {
        let dir = std::env::temp_dir().join(format!("pixpin-dia-noche-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ed = EditorLienzo::de_fichero(dir.join("l.excalidraw").display().to_string(), true).unwrap();
        let antes = ed.papel_de_noche();
        assert!(ed.alternar_dia_noche());
        assert_ne!(ed.papel_de_noche(), antes);
        assert!(ed.deshacer());
        assert_eq!(ed.papel_de_noche(), antes);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
