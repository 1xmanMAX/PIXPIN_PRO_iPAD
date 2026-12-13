//! La ventana de ajustes (v2), como logica pura.
//!
//! Aqui esta donde cae cada cosa y que pasa al pulsarla. No sabe dibujar,
//! no sabe leer el fichero de ajustes y no conoce los textos traducidos:
//! recibe las filas ya hechas y devuelve golpes. Asi la parte en la que mas
//! facil es equivocarse —que un clic acierte el control que se ve, que la
//! lista no se pueda bajar mas alla del final, que el buscador encuentre
//! «Días» escribiendo «dias»— se comprueba en milisegundos y sin ventana.
//!
//! La forma es la de la maqueta `Ajustes2`: a la izquierda el buscador y las
//! secciones, con «Deshacer» y «Listo» abajo; a la derecha el titulo de la
//! seccion con «Restablecer…» y las opciones en tarjetas, cada una con su
//! explicacion debajo.
//!
//! Todas las medidas son pixeles LOGICOS. Multiplicarlas por la escala del
//! monitor es cosa de quien dibuja.

use pindesk_geom::Punto;

use crate::paso_de_rueda::PasoDeRueda;

/// Ancho de la columna de la izquierda (buscador y secciones).
pub const NAV_ANCHO: f32 = 248.0;
/// Margen interior de esa columna.
pub const NAV_MARGEN: f32 = 10.0;
/// Donde empieza el buscador, debajo del titulo «Ajustes».
pub const BUSCADOR_Y: f32 = 60.0;
pub const BUSCADOR_ALTO: f32 = 40.0;
/// Cada seccion de la columna: 40 de alto y 2 de aire.
pub const SECCION_ALTO: f32 = 40.0;
pub const SECCION_PASO: f32 = 42.0;
/// Los dos botones de abajo de la columna.
pub const PIE_BOTON_ALTO: f32 = 40.0;
/// Margen a los lados del contenido.
pub const CONTENIDO_MARGEN: f32 = 28.0;
/// Alto de la cabecera del contenido (titulo, subtitulo y «Restablecer»).
pub const CABECERA_ALTO: f32 = 96.0;
/// Una opcion: etiqueta y explicacion. Es el alto MINIMO: una fila cuya
/// explicacion ocupa varias lineas crece lo que haga falta (ver
/// [`Fila::alto_de_textos`]).
pub const FILA_ALTO: f32 = 60.0;
/// Aire de arriba y de abajo de los textos de una fila que crece.
pub const FILA_AIRE: f32 = 12.0;
/// El titulo de un grupo de opciones.
pub const GRUPO_ALTO: f32 = 38.0;
/// Relleno a los lados dentro de una tarjeta.
pub const TARJETA_RELLENO: f32 = 16.0;
/// Alto de los botones y cajas de dentro de una fila.
pub const CONTROL_ALTO: f32 = 36.0;
/// El interruptor.
pub const INTERRUPTOR_ANCHO: f32 = 44.0;
pub const INTERRUPTOR_ALTO: f32 = 26.0;
/// La caja de un atajo.
pub const ATAJO_ANCHO: f32 = 210.0;
/// El numero: «−», el valor y «+».
pub const NUMERO_BOTON: f32 = 36.0;
pub const NUMERO_VALOR: f32 = 84.0;
/// La caja para escribir (anadir un programa).
pub const ENTRADA_ANCHO: f32 = 220.0;
/// Aire entre controles de una misma fila.
pub const HUECO: f32 = 8.0;
/// **Una tarjeta grande** de [`Control::Tarjetas`] (Ajustes › Asistente,
/// Android 597ac3c5: Claude o DeepSeek en dos cuadrados grandes): su alto.
pub const TARJETAS_ALTO: f32 = 112.0;
/// El aire entre dos tarjetas.
pub const TARJETAS_HUECO: f32 = 12.0;
/// El logo de una tarjeta (Claude, DeepSeek) y el dibujo (el de «Tomar»).
pub const TARJETA_LOGO: f32 = 36.0;
pub const TARJETA_DIBUJO: f32 = 56.0;
/// La marca de la elegida, arriba a la derecha, y su margen.
pub const TARJETA_MARCA: f32 = 24.0;
pub const TARJETA_MARCA_MARGEN: f32 = 12.0;
/// El tamano del nombre con logo (negrita), del nombre bajo un dibujo y de
/// lo de debajo.
pub const TARJETA_TAM_TITULO: f32 = 17.0;
pub const TARJETA_TAM_NOMBRE: f32 = 14.0;
pub const TARJETA_TAM_DETALLE: f32 = 12.5;

/// Lo que lleva arriba una tarjeta grande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagenDeTarjeta {
    /// Un logo pequeno a la izquierda, con el nombre a su lado si cabe.
    Logo,
    /// Un dibujo grande centrado, con el nombre debajo.
    Dibujo,
}

/// **Donde cae cada cosa dentro de una tarjeta grande**, en logicos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PiezasDeTarjeta {
    pub imagen: Recta,
    /// El nombre, partido a su ancho.
    pub titulo: Recta,
    /// Lo de debajo (alto 0 si no hay).
    pub detalle: Recta,
    /// Lo que pide la tarjeta entera, de arriba abajo.
    pub alto: f32,
}

/// **Reparte una tarjeta grande** de `caja` (11-dic-2026, el dueno: los
/// nombres del dibujo de «Tomar» salian en columnas de una letra encima de
/// todo, porque iban a la DERECHA del dibujo con lo que sobraba, casi
/// nada, en un panel estrecho). Ahora:
///
/// - con [`ImagenDeTarjeta::Dibujo`], el dibujo centrado arriba y el nombre
///   debajo, partido en renglones a todo el ancho de la tarjeta;
/// - con [`ImagenDeTarjeta::Logo`], el nombre al lado del logo si cabe en
///   un renglon (sin pisar la marca de la elegida) y si no, debajo a todo
///   lo ancho.
///
/// Lo de debajo, siempre a todo lo ancho. `titulo` y `detalle` miden su
/// texto partido a un ancho (`ancho -> (ancho, alto)`, logicos). La tarjeta
/// pide el alto que necesite ([`PiezasDeTarjeta::alto`]); la fila crece.
pub fn piezas_de_tarjeta(
    caja: Recta,
    imagen: ImagenDeTarjeta,
    titulo: impl Fn(f32) -> (f32, f32),
    detalle: impl Fn(f32) -> (f32, f32),
) -> PiezasDeTarjeta {
    let r = TARJETA_RELLENO;
    let ancho = (caja.ancho - 2.0 * r).max(0.0);
    let (x, y) = (caja.x + r, caja.y + r);
    let (img, tit) = match imagen {
        ImagenDeTarjeta::Dibujo => {
            let lado = TARJETA_DIBUJO.min(ancho);
            let img = Recta {
                x: caja.x + (caja.ancho - lado) / 2.0,
                y,
                ancho: lado,
                alto: lado,
            };
            let (_, h) = titulo(ancho);
            let tit = Recta {
                x,
                y: y + lado + HUECO,
                ancho,
                alto: h,
            };
            (img, tit)
        }
        ImagenDeTarjeta::Logo => {
            let img = Recta {
                x,
                y,
                ancho: TARJETA_LOGO,
                alto: TARJETA_LOGO,
            };
            let al_lado_x = x + TARJETA_LOGO + 12.0;
            let al_lado =
                caja.x + caja.ancho - TARJETA_MARCA - TARJETA_MARCA_MARGEN - HUECO - al_lado_x;
            let (w, h) = titulo(f32::INFINITY);
            let tit = if w <= al_lado {
                Recta {
                    x: al_lado_x,
                    y: y + (TARJETA_LOGO - h) / 2.0,
                    ancho: al_lado,
                    alto: h,
                }
            } else {
                let (_, h) = titulo(ancho);
                Recta {
                    x,
                    y: y + TARJETA_LOGO + HUECO,
                    ancho,
                    alto: h,
                }
            };
            (img, tit)
        }
    };
    let arriba = (img.y + img.alto).max(tit.y + tit.alto);
    let (_, hd) = detalle(ancho);
    let detalle = Recta {
        x,
        y: arriba + if hd > 0.0 { 10.0 } else { 0.0 },
        ancho,
        alto: hd,
    };
    let abajo = detalle.y + detalle.alto;
    PiezasDeTarjeta {
        imagen: img,
        titulo: tit,
        detalle,
        alto: (abajo - caja.y + r).ceil(),
    }
}

/// **Las muestras de color** de [`Control::Muestras`] (Android 0.242, «¿Qué
/// color de tema quieres?»): su lado, el aire entre ellas y entre sus dos
/// filas, y la linea de debajo con el nombre de la que esta bajo el raton.
pub const MUESTRA: f32 = 32.0;
pub const MUESTRAS_HUECO: f32 = 12.0;
pub const MUESTRAS_NOMBRE: f32 = 22.0;
/// Lo que mide el control entero: dos filas y el nombre.
pub const MUESTRAS_ALTO: f32 = 2.0 * MUESTRA + MUESTRAS_HUECO + MUESTRAS_NOMBRE;

/// Una muestra de [`Control::Muestras`]: su relleno (`0xRRGGBB`), un anillo
/// dentro si lo lleva (el negro puro, con el acento que pintaria) y su
/// nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Muestra {
    pub relleno: u32,
    pub anillo: Option<u32>,
    pub nombre: String,
}

/// Una tarjeta de [`Control::Tarjetas`]: su nombre y de que va, en corto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tarjeta {
    pub titulo: String,
    pub detalle: String,
}

/// Lo que se puede tocar en una fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// **El titulo de un grupo**: no es una opcion, agrupa las que siguen
    /// en una tarjeta. Pulsarlo no hace nada.
    Grupo,
    /// Si o no.
    Interruptor(bool),
    /// Una de varias, excluyentes, en botones seguidos.
    Opcion {
        opciones: Vec<String>,
        elegida: usize,
    },
    /// **Una de pocas, en tarjetas grandes** que ocupan la fila entera (17-nov-2026,
    /// Android 597ac3c5: quien contesta, Claude o DeepSeek). Cada tarjeta es
    /// un [`Parte::Elegir`]; la etiqueta y la explicacion de la fila no se
    /// pintan (las dice el grupo de encima), pero el buscador las lee.
    Tarjetas {
        opciones: Vec<Tarjeta>,
        elegida: usize,
    },
    /// **Una de muchas, en muestras de color redondas** (Android 0.242, el
    /// color del tema): a lo ancho, en dos filas, con el nombre de la que
    /// esta bajo el raton (o la elegida) debajo. Como las tarjetas, la
    /// etiqueta de la fila no se pinta (la dice el grupo de encima), pero el
    /// buscador la lee.
    Muestras {
        muestras: Vec<Muestra>,
        elegida: usize,
    },
    /// Un numero con sus topes, que se cambia con «−» y «+». `texto` es como
    /// se ensena («7 días», «Nunca», «Auto»): lo pone quien sabe la unidad.
    Numero {
        valor: u32,
        minimo: u32,
        maximo: u32,
        paso: u32,
        texto: String,
    },
    /// Un atajo: el texto que se ensena y si choca con el de otro comando.
    Atajo { texto: String, choca: bool },
    /// Un boton que hace algo (abrir una carpeta, Configuracion…).
    Boton(String),
    /// Una caja para escribir y su boton («Añadir»). Lo escrito vive en
    /// [`Estado::entrada`], no aqui: la fila se rehace en cada vuelta.
    Entrada { marcador: String, boton: String },
    /// Nada a la derecha (una fila que solo se quita, como un programa de
    /// la lista).
    Nada,
}

/// Una linea de la ventana, con sus textos ya traducidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    pub etiqueta: String,
    /// La explicacion corta de debajo. Vacia: no hay.
    pub ayuda: String,
    pub control: Control,
    /// Distinta del valor de fabrica: lleva el punto azul y el boton de
    /// volver a el.
    pub cambiado: bool,
    /// Lleva boton de quitar (la fila es algo de una lista del usuario).
    pub quitar: bool,
    /// **Lo que miden de verdad la etiqueta y la explicacion juntas**, en
    /// pixeles logicos y redondeado hacia arriba. Lo pone quien sabe medir
    /// texto (la ventana, con DirectWrite) ANTES de pintar y de repartir los
    /// clics, y las dos cosas usan la misma fila: asi una explicacion de
    /// cinco lineas (el motor de OCR, el de voz con su descarga) hace la
    /// fila mas alta en el pintado Y en el acierto del raton, en vez de
    /// desbordarse sobre las de al lado con los clics donde no se ve nada.
    /// Cero: sin medir, la fila mide [`FILA_ALTO`]. En una
    /// [`Control::Tarjetas`] (que no pinta etiqueta ni explicacion) es lo
    /// que mide la tarjeta mas alta ([`Fila::alto_de_tarjeta`]).
    pub alto_de_textos: u32,
    /// **Lo que miden de verdad los rotulos del control**, en logicos y
    /// redondeado hacia arriba, en su orden: uno por opcion de una
    /// [`Control::Opcion`], el del boton de un [`Control::Boton`] o de una
    /// [`Control::Entrada`], el valor de un [`Control::Numero`]. Lo pone
    /// quien mide (junto con `alto_de_textos`) para que el control se
    /// reparta con lo que ocupa en japones o en aleman, no con una cuenta a
    /// ojo. Vacio: se calcula a ojo ([`ancho_estimado`]).
    pub anchos_de_control: Vec<u32>,
}

impl Fila {
    pub fn grupo(titulo: impl Into<String>) -> Self {
        Fila {
            etiqueta: titulo.into(),
            ayuda: String::new(),
            control: Control::Grupo,
            cambiado: false,
            quitar: false,
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        }
    }

    pub fn es_grupo(&self) -> bool {
        self.control == Control::Grupo
    }

    /// Lo que mide la fila con todo el ancho del mundo (el control al lado
    /// de los textos). La de verdad es [`Fila::alto_en`].
    pub fn alto(&self) -> f32 {
        self.alto_en(f32::INFINITY)
    }

    /// **Lo que mide la fila a `ancho` logicos**: si su control no cabe al
    /// lado de los textos ([`control_debajo`]), va debajo y la fila crece
    /// lo que el.
    pub fn alto_en(&self, ancho: f32) -> f32 {
        if self.es_grupo() {
            GRUPO_ALTO
        } else if matches!(self.control, Control::Tarjetas { .. }) {
            self.alto_de_tarjeta() + 2.0 * FILA_AIRE
        } else if matches!(self.control, Control::Muestras { .. }) {
            MUESTRAS_ALTO + 2.0 * FILA_AIRE
        } else if control_debajo(self, ancho) {
            self.alto_de_los_textos() + DEBAJO_HUECO + alto_de_debajo(self, ancho) + 2.0 * FILA_AIRE
        } else {
            FILA_ALTO.max(self.alto_de_textos as f32 + 2.0 * FILA_AIRE)
        }
    }

    /// **Lo que mide cada tarjeta** de una [`Control::Tarjetas`]: lo que
    /// pida la mas alta con sus textos partidos a su ancho (lo mide quien
    /// sabe medir con [`piezas_de_tarjeta`] y lo deja en `alto_de_textos`),
    /// y nunca menos de [`TARJETAS_ALTO`].
    pub fn alto_de_tarjeta(&self) -> f32 {
        TARJETAS_ALTO.max(self.alto_de_textos as f32)
    }

    /// Lo que miden la etiqueta y la explicacion (un renglon si no se han
    /// medido).
    fn alto_de_los_textos(&self) -> f32 {
        if self.alto_de_textos == 0 {
            FILA_ALTO - 2.0 * FILA_AIRE
        } else {
            self.alto_de_textos as f32
        }
    }

    /// El ancho del rotulo `k` del control: el medido o, sin medir, a ojo.
    fn ancho_de_rotulo(&self, k: usize, texto: &str, tam: f32) -> f32 {
        self.anchos_de_control
            .get(k)
            .map_or_else(|| ancho_estimado(texto, tam), |w| *w as f32)
    }
}

/// La parte de una fila que se ha tocado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parte {
    Alternar,
    Elegir(usize),
    Menos,
    Mas,
    /// Empezar a grabar el atajo.
    Capturar,
    /// El boton de un `Control::Boton` o el de una `Control::Entrada`.
    Pulsar,
    /// La caja de escribir de una `Control::Entrada`.
    Escribir,
    /// Volver al valor de fabrica (solo si `cambiado`).
    Restablecer,
    /// Quitar la fila de su lista (solo si `quitar`).
    Quitar,
}

/// Lo que el usuario acaba de tocar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Golpe {
    /// Una seccion de la columna.
    Seccion(usize),
    /// La caja del buscador.
    Buscador,
    /// La «×» que vacia el buscador.
    BorrarBusqueda,
    /// Una parte de una fila.
    Fila(usize, Parte),
    /// «Restablecer <seccion>».
    RestablecerSeccion,
    Deshacer,
    /// El boton azul de abajo: cerrar (todo se guarda al cerrar).
    Listo,
}

/// Donde va lo que se escribe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Foco {
    #[default]
    Nada,
    Buscador,
    /// La caja de escribir de la fila `n`.
    Entrada(usize),
}

/// Estado de la ventana entre un evento y el siguiente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estado {
    pub seccion: usize,
    /// Cuanto se ha bajado la lista, en pixeles logicos.
    pub desplazamiento: i32,
    /// La fila cuyo atajo se esta grabando. Mientras tiene valor, las teclas
    /// son lo que se graba, no atajos de la ventana.
    pub capturando: Option<usize>,
    pub foco: Foco,
    /// Lo escrito en el buscador. Con algo, la lista ensena los resultados
    /// de TODAS las secciones en vez de la elegida.
    pub busqueda: String,
    /// Lo escrito en la caja de anadir.
    pub entrada: String,
    /// **La seccion con «Opciones avanzadas» desplegadas** (su indice), si
    /// hay una: al ir a otra se ven plegadas sin tener que acordarse de
    /// cerrarlas ([`repartir_avanzadas`]).
    pub avanzado: Option<usize>,
}

impl Estado {
    pub fn buscando(&self) -> bool {
        !self.busqueda.trim().is_empty()
    }

    /// Si la seccion de ahora tiene sus opciones avanzadas a la vista.
    pub fn avanzado_abierto(&self) -> bool {
        self.avanzado == Some(self.seccion)
    }
}

/// Un rectangulo en coordenadas logicas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recta {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Recta {
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.ancho && y >= self.y && y < self.y + self.alto
    }
}

// --- La columna de la izquierda -------------------------------------------

pub fn buscador() -> Recta {
    Recta {
        x: NAV_MARGEN,
        y: BUSCADOR_Y,
        ancho: NAV_ANCHO - 2.0 * NAV_MARGEN,
        alto: BUSCADOR_ALTO,
    }
}

/// La «×» que vacia el buscador, en su extremo derecho (donde, vacio, va la
/// chapita «Ctrl F»).
pub fn borrar_busqueda() -> Recta {
    let b = buscador();
    Recta {
        x: b.x + b.ancho - 40.0,
        y: b.y,
        ancho: 40.0,
        alto: b.alto,
    }
}

pub fn rect_de_seccion(i: usize) -> Recta {
    let b = buscador();
    Recta {
        x: NAV_MARGEN,
        y: b.y + b.alto + 12.0 + i as f32 * SECCION_PASO,
        ancho: NAV_ANCHO - 2.0 * NAV_MARGEN,
        alto: SECCION_ALTO,
    }
}

/// «Deshacer» y «Listo», abajo de la columna, en ese orden de arriba abajo.
/// «Listo» va SIEMPRE en el mismo sitio: la esquina de abajo.
pub fn botones_del_pie(alto: f32) -> (Recta, Recta) {
    let listo = Recta {
        x: NAV_MARGEN,
        y: alto - 16.0 - PIE_BOTON_ALTO,
        ancho: NAV_ANCHO - 2.0 * NAV_MARGEN,
        alto: PIE_BOTON_ALTO,
    };
    let deshacer = Recta {
        y: listo.y - PIE_BOTON_ALTO - 6.0,
        ..listo
    };
    (deshacer, listo)
}

// --- El contenido ---------------------------------------------------------

/// La zona donde corre la lista de opciones.
pub fn contenido(ancho: f32, alto: f32) -> Recta {
    Recta {
        x: NAV_ANCHO + CONTENIDO_MARGEN,
        y: CABECERA_ALTO,
        ancho: (ancho - NAV_ANCHO - 2.0 * CONTENIDO_MARGEN).max(0.0),
        alto: (alto - CABECERA_ALTO - 12.0).max(0.0),
    }
}

/// Un ancho para un texto sin medirlo: lo justo para que la logica pura
/// sepa donde cae cada boton. Quien dibuja centra el texto dentro.
pub fn ancho_estimado(texto: &str, tam: f32) -> f32 {
    texto.chars().count() as f32 * tam * 0.55
}

/// El boton «Restablecer <seccion>», arriba a la derecha.
pub fn boton_restablecer_seccion(ancho: f32, rotulo: &str) -> Recta {
    let w = (ancho_estimado(rotulo, 13.0) + 56.0).clamp(140.0, 300.0);
    Recta {
        x: ancho - CONTENIDO_MARGEN - w,
        y: 26.0,
        ancho: w,
        alto: 40.0,
    }
}

/// **Por donde se arrastra la ventana** (como por la barra de titulo de
/// cualquier otra): la franja del titulo «Ajustes», encima del buscador, y
/// la cabecera de la seccion, sin su boton «Restablecer». Devuelve las
/// zonas y los botones que hay dentro; nada de eso es un golpe de
/// [`golpe_en`], asi que no se le quita ningun clic a nadie.
pub fn zonas_de_arrastre(
    ancho: f32,
    restablecer_seccion: Option<Recta>,
) -> (Vec<Recta>, Vec<Recta>) {
    let zonas = vec![
        Recta {
            x: 0.0,
            y: 0.0,
            ancho: NAV_ANCHO,
            alto: BUSCADOR_Y,
        },
        // Los 14 de la derecha son de la barra de desplazamiento.
        Recta {
            x: NAV_ANCHO,
            y: 0.0,
            ancho: (ancho - NAV_ANCHO - 14.0).max(0.0),
            alto: CABECERA_ALTO,
        },
    ];
    (zonas, restablecer_seccion.into_iter().collect())
}

/// Lo que mide la lista entera a `ancho` logicos.
pub fn alto_total(filas: &[Fila], ancho: f32) -> f32 {
    filas.iter().map(|f| f.alto_en(ancho)).sum()
}

/// Lo maximo que se puede bajar la lista sin dejar hueco al final. Cero
/// cuando todo cabe.
pub fn desplazamiento_maximo(filas: &[Fila], zona: Recta) -> i32 {
    (alto_total(filas, zona.ancho) - zona.alto).max(0.0) as i32
}

pub fn limitar_desplazamiento(valor: i32, filas: &[Fila], zona: Recta) -> i32 {
    valor.clamp(0, desplazamiento_maximo(filas, zona))
}

/// Lo que corre la lista por cada muesca de una rueda, en logicos.
pub const PASO_RUEDA: i32 = 60;

/// **La lista tras un giro de rueda** (`delta`, el de Windows: 120 por
/// muesca, positivo hacia arriba), ya sujeta.
///
/// Es el mismo paso que el chat ([`PasoDeRueda`]): una rueda con muescas
/// corre [`PASO_RUEDA`] por muesca y un panel tactil de precision, que
/// manda trocitos de 5 a 30 sin parar mientras el dedo se mueve, corre en
/// proporcion a cada trocito, sin perder los decimales entre uno y otro.
/// Antes se hacia `delta / 120` en enteros: cada trocito daba 0 y la lista
/// solo se movia con un empujon de 120 de golpe (el dueno, 11-dic-2026: «no
/// sigue al dedo, avanza a golpes»). `rapido` es Ctrl mantenido.
pub fn desplazamiento_tras_rueda(
    desplazamiento: i32,
    rueda: &mut PasoDeRueda,
    delta: i32,
    rapido: bool,
    filas: &[Fila],
    zona: Recta,
) -> i32 {
    let px = rueda
        .girar(delta, PASO_RUEDA, zona.alto as i32, rapido)
        .px();
    limitar_desplazamiento(desplazamiento - px, filas, zona)
}

/// Donde cae la fila `i`, ya descontado el desplazamiento. Puede quedar
/// fuera de la zona: quien dibuja decide si la pinta. El acierto del raton
/// y el pintado usan la misma cuenta.
pub fn rect_de_fila(filas: &[Fila], i: usize, desplazamiento: i32, zona: Recta) -> Recta {
    let arriba: f32 = filas[..i].iter().map(|f| f.alto_en(zona.ancho)).sum();
    Recta {
        x: zona.x,
        y: zona.y + arriba - desplazamiento as f32,
        ancho: zona.ancho,
        alto: filas[i].alto_en(zona.ancho),
    }
}

/// **La fila que hay debajo de `(x, y)`** (logicos), con el desplazamiento
/// ya contado y solo dentro de la zona de la lista. Es la misma cuenta que
/// [`rect_de_fila`], fila a fila, asi que lo que se ve y lo que se pulsa no
/// pueden discrepar.
pub fn fila_en(x: f32, y: f32, filas: &[Fila], desplazamiento: i32, zona: Recta) -> Option<usize> {
    if !zona.contiene(x, y) {
        return None;
    }
    let mut arriba = zona.y - desplazamiento as f32;
    for (i, fila) in filas.iter().enumerate() {
        let alto = fila.alto_en(zona.ancho);
        if y >= arriba && y < arriba + alto {
            return Some(i);
        }
        arriba += alto;
    }
    None
}

/// **De un punto de la pantalla (fisicos) a la ventana (logicos)**: se
/// resta el origen de la ventana y se divide por la escala del monitor.
/// Hacia abajo (`floor`), como los pixeles: el fisico 299 a escala 2 es el
/// logico 149, no el 150, y con origen negativo (la ventana asomando por
/// arriba del monitor) no se redondea hacia el cero.
pub fn punto_logico(fisico: Punto, origen: Punto, escala: f32) -> Punto {
    let e = if escala > 0.0 { escala } else { 1.0 };
    Punto {
        x: ((fisico.x - origen.x) as f32 / e).floor() as i32,
        y: ((fisico.y - origen.y) as f32 / e).floor() as i32,
    }
}

/// El ancho del boton `k` de una eleccion: su rotulo (la elegida va en
/// seminegrita, un poco mas ancha) y su aire.
fn ancho_de_opcion(fila: &Fila, k: usize, texto: &str) -> f32 {
    (fila.ancho_de_rotulo(k, texto, 13.0) * 1.08 + 26.0).clamp(48.0, 260.0)
}

/// El ancho del boton de un [`Control::Boton`].
fn ancho_de_boton(fila: &Fila, rotulo: &str) -> f32 {
    (fila.ancho_de_rotulo(0, rotulo, 13.0) + 48.0).clamp(80.0, 340.0)
}

/// El ancho del boton de una [`Control::Entrada`].
fn ancho_del_boton_de_entrada(fila: &Fila, boton: &str) -> f32 {
    (fila.ancho_de_rotulo(0, boton, 13.0) + 32.0).clamp(80.0, 200.0)
}

/// El ancho del valor de un [`Control::Numero`]: se ensancha si el texto no
/// cabe (el idioma se elige asi y «Bahasa Indonesia» no cabe en 84).
fn ancho_del_numero(fila: &Fila, texto: &str) -> f32 {
    NUMERO_VALOR.max(fila.ancho_de_rotulo(0, texto, 14.0) * 1.08 + 16.0)
}

/// Un rectangulo de `ancho` x `alto` centrado en la fila, acabando en `derecha`.
fn caja(fila: Recta, derecha: f32, ancho: f32, alto: f32) -> Recta {
    Recta {
        x: derecha - ancho,
        y: fila.y + (fila.alto - alto) / 2.0,
        ancho,
        alto,
    }
}

/// **Lo menos que se deja a la etiqueta y su explicacion al lado del
/// control.** Con menos, el control baja debajo de los textos, como en los
/// ajustes de Android o de Telegram: si no, las palabras se parten letra a
/// letra («Animacio / nes») y el control acaba encima de la explicacion.
pub const TEXTOS_MINIMO: f32 = 240.0;
/// Aire entre los textos y el control que va debajo de ellos.
pub const DEBAJO_HUECO: f32 = 10.0;
/// Alto de un boton de una eleccion; entre dos renglones de botones, 2.
const OPCION_ALTO: f32 = 32.0;
/// El fondo de una eleccion sobresale 3 de sus botones por cada lado.
const OPCION_FONDO: f32 = 3.0;

/// Lo que ocupa el control de una fila puesto a su derecha, con el boton
/// de quitar y el de volver a fabrica (cero si no tiene).
fn ancho_de_controles(fila: &Fila) -> f32 {
    let control = match &fila.control {
        Control::Grupo | Control::Nada | Control::Tarjetas { .. } | Control::Muestras { .. } => 0.0,
        Control::Interruptor(_) => INTERRUPTOR_ANCHO,
        Control::Opcion { opciones, .. } => {
            let botones: f32 = opciones
                .iter()
                .enumerate()
                .map(|(k, o)| ancho_de_opcion(fila, k, o))
                .sum();
            botones + 2.0 * opciones.len().saturating_sub(1) as f32 + 2.0 * OPCION_FONDO
        }
        Control::Numero { texto, .. } => 2.0 * NUMERO_BOTON + ancho_del_numero(fila, texto),
        Control::Atajo { .. } => ATAJO_ANCHO,
        Control::Boton(rotulo) => ancho_de_boton(fila, rotulo),
        Control::Entrada { boton, .. } => {
            ENTRADA_ANCHO + HUECO + ancho_del_boton_de_entrada(fila, boton)
        }
    };
    let mut total = control;
    if fila.quitar {
        total += CONTROL_ALTO + HUECO;
    }
    if fila.cambiado {
        total += CONTROL_ALTO + HUECO;
    }
    total
}

/// **Si el control de la fila va debajo de sus textos** a `ancho` logicos
/// de fila: cuando al lado le dejaria a la etiqueta y su explicacion menos
/// de [`TEXTOS_MINIMO`] o menos de la mitad de la fila. Solo depende del
/// ancho (no de lo que midan los textos), asi que medir y repartir no se
/// persiguen. El interruptor, que es pequeno, va siempre al lado.
pub fn control_debajo(fila: &Fila, ancho: f32) -> bool {
    if !matches!(
        fila.control,
        Control::Opcion { .. }
            | Control::Numero { .. }
            | Control::Atajo { .. }
            | Control::Boton(_)
            | Control::Entrada { .. }
    ) || !ancho.is_finite()
    {
        return false;
    }
    let dentro = ancho - 2.0 * TARJETA_RELLENO;
    let al_lado = dentro - 12.0 - ancho_de_controles(fila);
    al_lado < TEXTOS_MINIMO.max(dentro / 2.0)
}

/// Los renglones de una eleccion puesta debajo, en `ancho` logicos: tantos
/// botones por renglon como quepan (a lo menos uno), cada renglon a todo lo
/// ancho. Devuelve cuantos botones lleva cada renglon.
fn renglones_de_opciones(fila: &Fila, ancho: f32) -> Vec<usize> {
    let Control::Opcion { opciones, .. } = &fila.control else {
        return Vec::new();
    };
    let cabe = ancho - 2.0 * OPCION_FONDO;
    let mut renglones = Vec::new();
    let (mut n, mut usado) = (0usize, 0.0f32);
    for (k, o) in opciones.iter().enumerate() {
        let w = ancho_de_opcion(fila, k, o);
        let con = if n == 0 { w } else { usado + 2.0 + w };
        if n > 0 && con > cabe {
            renglones.push(n);
            n = 1;
            usado = w;
        } else {
            n += 1;
            usado = con;
        }
    }
    if n > 0 {
        renglones.push(n);
    }
    renglones
}

/// Donde empieza y acaba (en x) lo que va debajo de los textos, quitando
/// los botones pequenos de la derecha (quitar y volver a fabrica).
fn izquierda_y_derecha_de_debajo(fila: &Fila, r: Recta) -> (f32, f32) {
    let mut derecha = r.x + r.ancho - TARJETA_RELLENO;
    if fila.quitar {
        derecha -= CONTROL_ALTO + HUECO;
    }
    if fila.cambiado {
        derecha -= CONTROL_ALTO + HUECO;
    }
    (r.x + TARJETA_RELLENO, derecha)
}

/// Lo que mide el control puesto debajo de los textos en una fila de
/// `ancho` logicos (una eleccion puede ir en varios renglones).
fn alto_de_debajo(fila: &Fila, ancho: f32) -> f32 {
    match &fila.control {
        Control::Opcion { .. } => {
            let r = Recta {
                x: 0.0,
                y: 0.0,
                ancho,
                alto: 0.0,
            };
            let (izquierda, derecha) = izquierda_y_derecha_de_debajo(fila, r);
            let n = renglones_de_opciones(fila, derecha - izquierda)
                .len()
                .max(1) as f32;
            n * (OPCION_ALTO + 2.0) - 2.0 + 2.0 * OPCION_FONDO
        }
        _ => CONTROL_ALTO,
    }
}

/// **Donde van la etiqueta y su explicacion** en la fila `r`: a la
/// izquierda del control y centradas en el alto de la fila o, si el control
/// va debajo, a todo lo ancho y arriba. Quien pinta las centra en vertical
/// dentro de esta caja.
pub fn zona_de_textos(fila: &Fila, r: Recta) -> Recta {
    let x = r.x + TARJETA_RELLENO;
    if control_debajo(fila, r.ancho) {
        Recta {
            x,
            y: r.y + FILA_AIRE,
            ancho: ancho_de_textos(fila, r),
            alto: fila.alto_de_los_textos(),
        }
    } else {
        Recta {
            x,
            y: r.y,
            ancho: ancho_de_textos(fila, r),
            alto: r.alto,
        }
    }
}

/// **Lo que mide la tarjeta mas alta** de una [`Control::Tarjetas`] en la
/// fila `r` (solo cuentan su x y su ancho), con sus textos partidos a su
/// ancho: lo que va en `alto_de_textos` ([`Fila::alto_de_tarjeta`]). Cero
/// si la fila no es de tarjetas.
pub fn alto_de_tarjetas(
    fila: &Fila,
    r: Recta,
    imagen: ImagenDeTarjeta,
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
) -> u32 {
    let Control::Tarjetas { opciones, .. } = &fila.control else {
        return 0;
    };
    let tam = match imagen {
        ImagenDeTarjeta::Logo => TARJETA_TAM_TITULO,
        ImagenDeTarjeta::Dibujo => TARJETA_TAM_NOMBRE,
    };
    partes_de_fila(fila, r)
        .iter()
        .filter_map(|(parte, caja)| match parte {
            Parte::Elegir(k) => opciones.get(*k).map(|t| {
                piezas_de_tarjeta(
                    *caja,
                    imagen,
                    |w| medir(&t.titulo, tam, w),
                    |w| medir(&t.detalle, TARJETA_TAM_DETALLE, w),
                )
                .alto
            }),
            _ => None,
        })
        .fold(0.0, f32::max)
        .ceil() as u32
}

/// Lo menos que se deja a un texto partido en renglones: con menos, una
/// palabra cae letra a letra en columna. Un texto mas corto que esto, en
/// un renglon, basta con que quepa.
pub const TEXTO_ANCHO_MINIMO: f32 = 40.0;

/// Un hueco donde se pinta un texto ([`huecos_de_texto`]), en logicos.
#[derive(Debug, Clone, PartialEq)]
pub struct HuecoDeTexto {
    pub texto: String,
    pub tam: f32,
    pub caja: Recta,
    /// Se parte en renglones a su ancho; si no, va en uno (un rotulo) y
    /// tiene que caber entero.
    pub partido: bool,
}

impl HuecoDeTexto {
    fn partido(texto: &str, tam: f32, caja: Recta) -> Self {
        HuecoDeTexto {
            texto: texto.to_string(),
            tam,
            caja,
            partido: true,
        }
    }

    fn renglon(texto: &str, tam: f32, caja: Recta) -> Self {
        HuecoDeTexto {
            partido: false,
            ..Self::partido(texto, tam, caja)
        }
    }

    /// **Si el texto no tiene sitio** (`natural`, lo que mide en un
    /// renglon): partido, con un hueco de menos de [`TEXTO_ANCHO_MINIMO`]
    /// que no le basta (cae letra a letra en columna); en un renglon, si no
    /// cabe entero.
    pub fn sin_sitio(&self, natural: f32) -> bool {
        let cabe = self.caja.ancho + 0.5 >= natural;
        if self.partido {
            self.caja.ancho < TEXTO_ANCHO_MINIMO && !cabe
        } else {
            !cabe
        }
    }
}

/// **Cada hueco donde se pinta un texto de una fila**, con su texto y su
/// tamano: la etiqueta y su explicacion, los rotulos del control (cada
/// opcion, el boton, el atajo, el numero, la caja de escribir) y lo de
/// dentro de cada tarjeta grande ([`piezas_de_tarjeta`], con `imagen`).
/// Es la misma cuenta con la que se pinta, para que una prueba pueda mirar
/// que ningun texto se queda con un ancho de nada ([`TEXTO_ANCHO_MINIMO`]).
pub fn huecos_de_texto(
    fila: &Fila,
    r: Recta,
    imagen: ImagenDeTarjeta,
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
) -> Vec<HuecoDeTexto> {
    let mut v = Vec::new();
    if fila.es_grupo() {
        return v;
    }
    let partes = partes_de_fila(fila, r);
    match &fila.control {
        Control::Tarjetas { opciones, .. } => {
            let tam = match imagen {
                ImagenDeTarjeta::Logo => TARJETA_TAM_TITULO,
                ImagenDeTarjeta::Dibujo => TARJETA_TAM_NOMBRE,
            };
            for (parte, caja) in &partes {
                let Parte::Elegir(k) = parte else { continue };
                let Some(t) = opciones.get(*k) else { continue };
                let p = piezas_de_tarjeta(
                    *caja,
                    imagen,
                    |w| medir(&t.titulo, tam, w),
                    |w| medir(&t.detalle, TARJETA_TAM_DETALLE, w),
                );
                v.push(HuecoDeTexto::partido(&t.titulo, tam, p.titulo));
                if !t.detalle.is_empty() {
                    v.push(HuecoDeTexto::partido(
                        &t.detalle,
                        TARJETA_TAM_DETALLE,
                        p.detalle,
                    ));
                }
            }
            return v;
        }
        Control::Muestras { muestras, elegida } => {
            if let Some(m) = muestras.get(*elegida) {
                v.push(HuecoDeTexto::renglon(
                    &m.nombre,
                    13.0,
                    Recta {
                        x: r.x + TARJETA_RELLENO,
                        ancho: r.ancho - 2.0 * TARJETA_RELLENO,
                        ..r
                    },
                ));
            }
            return v;
        }
        _ => {}
    }
    let zona = zona_de_textos(fila, r);
    if !fila.etiqueta.is_empty() {
        v.push(HuecoDeTexto::partido(&fila.etiqueta, 14.0, zona));
    }
    if !fila.ayuda.is_empty() {
        v.push(HuecoDeTexto::partido(&fila.ayuda, 12.0, zona));
    }
    let menos = partes.iter().find(|(p, _)| *p == Parte::Menos);
    let mas = partes.iter().find(|(p, _)| *p == Parte::Mas);
    for (parte, c) in &partes {
        match (parte, &fila.control) {
            (Parte::Elegir(k), Control::Opcion { opciones, .. }) => {
                if let Some(o) = opciones.get(*k) {
                    v.push(HuecoDeTexto::renglon(o, 13.0, *c));
                }
            }
            (Parte::Pulsar, Control::Boton(b)) => v.push(HuecoDeTexto::renglon(b, 13.0, *c)),
            (Parte::Pulsar, Control::Entrada { boton, .. }) => {
                v.push(HuecoDeTexto::renglon(boton, 13.0, *c))
            }
            // Lo escrito corre dentro de su caja: basta con que no sea nada.
            (Parte::Escribir, Control::Entrada { marcador, .. }) => v.push(HuecoDeTexto::partido(
                marcador,
                13.0,
                Recta {
                    x: c.x + 10.0,
                    ancho: c.ancho - 20.0,
                    ..*c
                },
            )),
            (Parte::Capturar, Control::Atajo { texto, .. }) => {
                v.push(HuecoDeTexto::renglon(texto, 13.0, *c))
            }
            _ => {}
        }
    }
    if let (Some((_, a)), Some((_, b)), Control::Numero { texto, .. }) = (menos, mas, &fila.control)
    {
        v.push(HuecoDeTexto::renglon(
            texto,
            14.0,
            Recta {
                x: a.x + a.ancho,
                ancho: b.x - a.x - a.ancho,
                ..*a
            },
        ));
    }
    v
}

/// El ancho mas grande de una miniatura de [`sitios_de_la_maqueta`].
pub const MAQUETA_ANCHO: f32 = 132.0;
/// Lo menos que mide: con menos no se distingue nada y no se pinta.
pub const MAQUETA_MINIMO: f32 = 84.0;

/// **Donde van las dos miniaturas** (de dia y de noche, Android
/// `MaquetaDelTema`) de una fila de [`Control::Muestras`]: a la derecha de
/// las muestras, en el hueco que dejan, del alto de las dos filas y el
/// nombre, sin pisar el boton de volver a fabrica. No se tocan (no son una
/// [`Parte`]). `None` si la fila no es de muestras o no caben.
pub fn sitios_de_la_maqueta(fila: &Fila, r: Recta) -> Option<[Recta; 2]> {
    let Control::Muestras { muestras, .. } = &fila.control else {
        return None;
    };
    let por_fila = muestras.len().div_ceil(2).max(1) as f32;
    let izquierda = r.x + TARJETA_RELLENO + por_fila * (MUESTRA + MUESTRAS_HUECO) + TARJETAS_HUECO;
    let mut derecha = r.x + r.ancho - TARJETA_RELLENO;
    if fila.cambiado {
        derecha -= CONTROL_ALTO + HUECO;
    }
    let ancho = ((derecha - izquierda - TARJETAS_HUECO) / 2.0).min(MAQUETA_ANCHO);
    if ancho < MAQUETA_MINIMO {
        return None;
    }
    let y = r.y + FILA_AIRE;
    let noche = Recta {
        x: derecha - ancho,
        y,
        ancho,
        alto: MUESTRAS_ALTO,
    };
    let dia = Recta {
        x: noche.x - TARJETAS_HUECO - ancho,
        ..noche
    };
    Some([dia, noche])
}

/// **Las partes que se pueden tocar de una fila**: quitar (si hay), el
/// control, y volver al de fabrica (si cambio). A su derecha y centradas en
/// el alto de la fila o, si no caben al lado de los textos
/// ([`control_debajo`]), en una franja debajo de ellos: la eleccion a todo
/// lo ancho (en varios renglones si hace falta) y lo demas a la derecha.
///
/// Es lo que usan a la vez el pintado y el acierto del raton, para que no
/// puedan discrepar.
pub fn partes_de_fila(fila: &Fila, r: Recta) -> Vec<(Parte, Recta)> {
    let mut v = Vec::new();
    if fila.es_grupo() {
        return v;
    }
    if control_debajo(fila, r.ancho) {
        return partes_debajo(fila, r);
    }
    let mut derecha = r.x + r.ancho - TARJETA_RELLENO;
    if fila.quitar {
        let q = caja(r, derecha, CONTROL_ALTO, CONTROL_ALTO);
        derecha = q.x - HUECO;
        v.push((Parte::Quitar, q));
    }
    match &fila.control {
        Control::Grupo | Control::Nada => {}
        Control::Tarjetas { opciones, .. } => {
            // A todo lo ancho; si cambio, el boton de volver a fabrica a la
            // derecha, centrado.
            if fila.cambiado {
                let c = caja(r, derecha, CONTROL_ALTO, CONTROL_ALTO);
                derecha = c.x - HUECO;
                v.push((Parte::Restablecer, c));
            }
            let izquierda = r.x + TARJETA_RELLENO;
            let n = opciones.len().max(1) as f32;
            let ancho = ((derecha - izquierda - TARJETAS_HUECO * (n - 1.0)) / n).max(40.0);
            for i in 0..opciones.len() {
                v.push((
                    Parte::Elegir(i),
                    Recta {
                        x: izquierda + i as f32 * (ancho + TARJETAS_HUECO),
                        y: r.y + (r.alto - fila.alto_de_tarjeta()) / 2.0,
                        ancho,
                        alto: fila.alto_de_tarjeta(),
                    },
                ));
            }
            return v;
        }
        Control::Muestras { muestras, .. } => {
            // Dos filas desde la izquierda; si cambio, volver a fabrica a la
            // derecha, centrado en las muestras.
            if fila.cambiado {
                let c = Recta {
                    x: derecha - CONTROL_ALTO,
                    y: r.y + FILA_AIRE + (2.0 * MUESTRA + MUESTRAS_HUECO - CONTROL_ALTO) / 2.0,
                    ancho: CONTROL_ALTO,
                    alto: CONTROL_ALTO,
                };
                v.push((Parte::Restablecer, c));
            }
            let por_fila = muestras.len().div_ceil(2).max(1);
            let izquierda = r.x + TARJETA_RELLENO;
            for i in 0..muestras.len() {
                let (f, k) = (i / por_fila, i % por_fila);
                v.push((
                    Parte::Elegir(i),
                    Recta {
                        x: izquierda + k as f32 * (MUESTRA + MUESTRAS_HUECO),
                        y: r.y + FILA_AIRE + f as f32 * (MUESTRA + MUESTRAS_HUECO),
                        ancho: MUESTRA,
                        alto: MUESTRA,
                    },
                ));
            }
            return v;
        }
        Control::Interruptor(_) => {
            let c = caja(r, derecha, INTERRUPTOR_ANCHO, INTERRUPTOR_ALTO);
            derecha = c.x - HUECO;
            v.push((Parte::Alternar, c));
        }
        Control::Opcion { opciones, .. } => {
            // Fondo de 3 px alrededor, como el segmentado de la maqueta.
            let anchos: Vec<f32> = opciones
                .iter()
                .enumerate()
                .map(|(k, o)| ancho_de_opcion(fila, k, o))
                .collect();
            let total: f32 =
                anchos.iter().sum::<f32>() + 2.0 * opciones.len().saturating_sub(1) as f32;
            let mut x = derecha - OPCION_FONDO - total;
            for (i, w) in anchos.iter().enumerate() {
                let c = Recta {
                    x,
                    y: r.y + (r.alto - OPCION_ALTO) / 2.0,
                    ancho: *w,
                    alto: OPCION_ALTO,
                };
                v.push((Parte::Elegir(i), c));
                x += w + 2.0;
            }
            derecha -= total + 2.0 * OPCION_FONDO + HUECO;
        }
        Control::Numero { texto, .. } => {
            let valor = ancho_del_numero(fila, texto);
            let mas = caja(r, derecha, NUMERO_BOTON, CONTROL_ALTO);
            let menos = caja(r, mas.x - valor, NUMERO_BOTON, CONTROL_ALTO);
            derecha = menos.x - HUECO;
            v.push((Parte::Menos, menos));
            v.push((Parte::Mas, mas));
        }
        Control::Atajo { .. } => {
            let c = caja(r, derecha, ATAJO_ANCHO, CONTROL_ALTO);
            derecha = c.x - HUECO;
            v.push((Parte::Capturar, c));
        }
        Control::Boton(rotulo) => {
            let c = caja(r, derecha, ancho_de_boton(fila, rotulo), CONTROL_ALTO);
            derecha = c.x - HUECO;
            v.push((Parte::Pulsar, c));
        }
        Control::Entrada { boton, .. } => {
            let w = ancho_del_boton_de_entrada(fila, boton);
            let b = caja(r, derecha, w, CONTROL_ALTO);
            let e = caja(r, b.x - HUECO, ENTRADA_ANCHO, CONTROL_ALTO);
            derecha = e.x - HUECO;
            v.push((Parte::Escribir, e));
            v.push((Parte::Pulsar, b));
        }
    }
    if fila.cambiado {
        v.push((
            Parte::Restablecer,
            caja(r, derecha, CONTROL_ALTO, CONTROL_ALTO),
        ));
    }
    v
}

/// [`partes_de_fila`] con el control debajo de los textos: una franja a
/// todo lo ancho de la fila, con quitar y volver a fabrica a su derecha y
/// el control en lo que queda, sin pasarse nunca por la izquierda.
fn partes_debajo(fila: &Fila, r: Recta) -> Vec<(Parte, Recta)> {
    let mut v = Vec::new();
    let franja = Recta {
        x: r.x,
        y: r.y + FILA_AIRE + fila.alto_de_los_textos() + DEBAJO_HUECO,
        ancho: r.ancho,
        alto: alto_de_debajo(fila, r.ancho),
    };
    let (izquierda, hasta) = izquierda_y_derecha_de_debajo(fila, r);
    // Los botones pequenos, arriba a la derecha de la franja.
    let pequeno = |derecha: f32| Recta {
        x: derecha - CONTROL_ALTO,
        y: franja.y + (franja.alto.min(CONTROL_ALTO + 2.0) - CONTROL_ALTO) / 2.0,
        ancho: CONTROL_ALTO,
        alto: CONTROL_ALTO,
    };
    let mut derecha = r.x + r.ancho - TARJETA_RELLENO;
    if fila.quitar {
        let q = pequeno(derecha);
        derecha = q.x - HUECO;
        v.push((Parte::Quitar, q));
    }
    let restablecer = fila.cambiado.then(|| pequeno(derecha));
    let derecha = hasta;
    let cabe = (derecha - izquierda).max(0.0);
    let centrada = |x: f32, ancho: f32, alto: f32| Recta {
        x,
        y: franja.y + (CONTROL_ALTO - alto) / 2.0,
        ancho,
        alto,
    };
    match &fila.control {
        Control::Opcion { opciones, .. } => {
            // A todo lo ancho, como el segmentado de Android, en tantos
            // renglones como haga falta; cada renglon se reparte su ancho.
            let ancho_util = cabe - 2.0 * OPCION_FONDO;
            let mut k = 0;
            for (fila_n, n) in renglones_de_opciones(fila, cabe).into_iter().enumerate() {
                let propios: Vec<f32> = (k..k + n)
                    .map(|i| ancho_de_opcion(fila, i, &opciones[i]))
                    .collect();
                let suma: f32 = propios.iter().sum::<f32>() + 2.0 * (n - 1) as f32;
                let sobra = ((ancho_util - suma) / n as f32).max(0.0);
                let escala = if suma > ancho_util {
                    ancho_util / suma
                } else {
                    1.0
                };
                let mut x = izquierda + OPCION_FONDO;
                let y = franja.y + OPCION_FONDO + fila_n as f32 * (OPCION_ALTO + 2.0);
                for (j, w) in propios.iter().enumerate() {
                    let ancho = if j + 1 == n {
                        // El ultimo acaba justo en el borde (sin restos de
                        // redondeo).
                        izquierda + cabe - OPCION_FONDO - x
                    } else {
                        w * escala + sobra
                    };
                    v.push((
                        Parte::Elegir(k + j),
                        Recta {
                            x,
                            y,
                            ancho,
                            alto: OPCION_ALTO,
                        },
                    ));
                    x += ancho + 2.0;
                }
                k += n;
            }
        }
        Control::Numero { texto, .. } => {
            let valor = ancho_del_numero(fila, texto).min((cabe - 2.0 * NUMERO_BOTON).max(0.0));
            let mas = centrada(derecha - NUMERO_BOTON, NUMERO_BOTON, CONTROL_ALTO);
            let menos = centrada(mas.x - valor - NUMERO_BOTON, NUMERO_BOTON, CONTROL_ALTO);
            v.push((Parte::Menos, menos));
            v.push((Parte::Mas, mas));
        }
        Control::Atajo { .. } => {
            let w = ATAJO_ANCHO.min(cabe);
            v.push((Parte::Capturar, centrada(derecha - w, w, CONTROL_ALTO)));
        }
        Control::Boton(rotulo) => {
            let w = ancho_de_boton(fila, rotulo).min(cabe);
            v.push((Parte::Pulsar, centrada(derecha - w, w, CONTROL_ALTO)));
        }
        Control::Entrada { boton, .. } => {
            // La caja se estira hasta la izquierda; el boton, a su derecha.
            let w = ancho_del_boton_de_entrada(fila, boton).min(cabe / 2.0);
            let b = centrada(derecha - w, w, CONTROL_ALTO);
            let e = centrada(izquierda, (b.x - HUECO - izquierda).max(0.0), CONTROL_ALTO);
            v.push((Parte::Escribir, e));
            v.push((Parte::Pulsar, b));
        }
        _ => {}
    }
    if let Some(c) = restablecer {
        v.push((Parte::Restablecer, c));
    }
    v
}

/// Lo que queda para la etiqueta y la explicacion: a la izquierda de los
/// controles o, si van debajo, todo el ancho (menos el sitio del punto azul
/// de «cambiado», detras de la etiqueta).
pub fn ancho_de_textos(fila: &Fila, r: Recta) -> f32 {
    let izquierda = r.x + TARJETA_RELLENO;
    if control_debajo(fila, r.ancho) {
        return (r.ancho - 2.0 * TARJETA_RELLENO - 16.0).max(60.0);
    }
    let tope = partes_de_fila(fila, r)
        .iter()
        .map(|(_, c)| c.x)
        .fold(r.x + r.ancho - TARJETA_RELLENO, f32::min);
    // La opcion entera tiene 3 px de fondo por fuera.
    (tope - 12.0 - izquierda).max(60.0)
}
/// Que se ha tocado al pulsar en `punto`, en coordenadas logicas.
///
/// Primero la columna y la cabecera, que estan SIEMPRE encima; la lista
/// solo dentro de su zona: una fila bajada por debajo de la cabecera no
/// roba los clics del boton de restablecer.
#[allow(clippy::too_many_arguments)] // la ventana entera: medidas, filas y estado
pub fn golpe_en(
    punto: Punto,
    ancho: f32,
    alto: f32,
    cuantas_secciones: usize,
    filas: &[Fila],
    estado: &Estado,
    hay_deshacer: bool,
    restablecer_seccion: Option<Recta>,
) -> Option<Golpe> {
    let (x, y) = (punto.x as f32, punto.y as f32);
    if x < NAV_ANCHO {
        if estado.buscando() && borrar_busqueda().contiene(x, y) {
            return Some(Golpe::BorrarBusqueda);
        }
        if buscador().contiene(x, y) {
            return Some(Golpe::Buscador);
        }
        let (deshacer, listo) = botones_del_pie(alto);
        if listo.contiene(x, y) {
            return Some(Golpe::Listo);
        }
        if hay_deshacer && deshacer.contiene(x, y) {
            return Some(Golpe::Deshacer);
        }
        return (0..cuantas_secciones)
            .find(|&i| {
                let r = rect_de_seccion(i);
                r.contiene(x, y) && r.y + r.alto <= deshacer.y
            })
            .map(Golpe::Seccion);
    }
    if let Some(r) = restablecer_seccion
        && r.contiene(x, y)
    {
        return Some(Golpe::RestablecerSeccion);
    }
    golpe_en_la_lista(x, y, filas, estado, contenido(ancho, alto))
}

/// Lo que se toca en la lista de opciones, que corre en `zona`.
fn golpe_en_la_lista(
    x: f32,
    y: f32,
    filas: &[Fila],
    estado: &Estado,
    zona: Recta,
) -> Option<Golpe> {
    if !zona.contiene(x, y) {
        return None;
    }
    let i = fila_en(x, y, filas, estado.desplazamiento, zona)?;
    let fila = &filas[i];
    let r = rect_de_fila(filas, i, estado.desplazamiento, zona);
    if let Some((parte, _)) = partes_de_fila(fila, r)
        .into_iter()
        .find(|(_, c)| c.contiene(x, y))
    {
        return Some(Golpe::Fila(i, parte));
    }
    // Un interruptor tambien se cambia pulsando su fila entera, como en
    // Windows y en el movil: el objetivo pequeno se queda corto.
    if matches!(fila.control, Control::Interruptor(_)) {
        return Some(Golpe::Fila(i, Parte::Alternar));
    }
    None
}

// --- Dentro de la ventana del chat -----------------------------------------
//
// **Los ajustes dentro del chat** (9-dic-2026, el dueno: «quiero que TODAS
// las configuraciones se abran dentro de la misma ventana de PinDesk [...]
// como en Telegram»). La seccion se pinta con las mismas cuentas de siempre
// (la «ventana» de `ancho` x `alto` logicos), pero sin la columna de la
// izquierda: quien la hospeda la corre `NAV_ANCHO` a la izquierda y recorta.
// Lo que hacia la columna lo hacen dos botones de la cabecera: «←» (volver
// a la lista, lo que era «Listo») y «Deshacer».

/// Lo que se corre a la derecha el titulo de la seccion: el sitio de «←».
pub const CORRIMIENTO_DENTRO: f32 = 52.0;

/// **«←»**, delante del titulo de la seccion: de vuelta a la lista de los
/// ajustes. Es el [`Golpe::Listo`] de la ventana (todo se guarda al salir).
pub fn atras_dentro() -> Recta {
    Recta {
        x: NAV_ANCHO + 14.0,
        y: 18.0,
        ancho: 40.0,
        alto: 40.0,
    }
}

/// **La cabecera de una seccion dentro del chat**, ya repartida: donde
/// van el titulo, la explicacion, «Restablecer <seccion>» y «Deshacer», y
/// lo que mide entera. La lista empieza debajo ([`contenido_dentro`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cabecera {
    pub alto: f32,
    /// El titulo, partido a su ancho si no cabe en un renglon (nunca se
    /// corta).
    pub titulo: Recta,
    /// La explicacion, partida a su ancho y con su alto reservado.
    pub subtitulo: Recta,
    /// «Restablecer <seccion>» (no esta buscando).
    pub restablecer: Option<Recta>,
    /// Si lleva su rotulo o es solo el icono (con su globo al pasar), cuando
    /// el titulo no cabe al lado de la pastilla entera.
    pub restablecer_con_rotulo: bool,
    /// «Deshacer», redondo, a la izquierda de «Restablecer» (o en la esquina
    /// si no esta). Su sitio se guarda siempre, haya o no que deshacer: asi
    /// la cabecera no se mueve al cambiar el primer ajuste.
    pub deshacer: Recta,
}

/// Arriba de los botones de la cabecera y su alto.
const CABECERA_BOTONES_Y: f32 = 26.0;
const CABECERA_BOTON: f32 = 40.0;
/// Donde empieza el titulo (su primer renglon, a la altura de «←»).
const CABECERA_TITULO_Y: f32 = 22.0;

/// **Reparte la cabecera** de una seccion dentro del chat en una «ventana»
/// de `ancho` logicos. `titulo` y `subtitulo` miden su texto partido a un
/// ancho maximo (logicos, `(ancho, alto)`); `delante_del_titulo` es lo que
/// ocupa lo que va delante del titulo (el logo de Cuenta y su aire), y
/// `rotulo_restablecer` lo que mide el rotulo de «Restablecer <seccion>»
/// (`None` buscando: no hay).
///
/// Por orden: la pastilla entera si el titulo cabe a su lado; si no, solo
/// el icono; y si ni asi, el titulo se parte en renglones. La explicacion
/// va al lado de los botones si cabe en un renglon y, si no, debajo de
/// ellos a todo lo ancho. Nada se pinta encima de nada a ningun ancho: la
/// cabecera mide lo que lo de dentro.
pub fn cabecera_dentro(
    ancho: f32,
    delante_del_titulo: f32,
    titulo: impl Fn(f32) -> (f32, f32),
    subtitulo: impl Fn(f32) -> (f32, f32),
    rotulo_restablecer: Option<f32>,
) -> Cabecera {
    let x0 = NAV_ANCHO + CORRIMIENTO_DENTRO + 8.0;
    let derecha = (ancho - CONTENIDO_MARGEN).max(x0 + 2.0 * (CABECERA_BOTON + HUECO) + 40.0);
    let x_titulo = x0 + delante_del_titulo;
    let (natural, _) = titulo(f32::INFINITY);
    // Lo que deja al titulo una fila de botones de `ancho_botones`.
    let deja = |ancho_botones: f32| derecha - ancho_botones - HUECO - x_titulo;
    let pastilla = rotulo_restablecer.map(|w| (w + 58.0).max(120.0));
    let redondos = match pastilla {
        Some(_) => 2.0 * CABECERA_BOTON + HUECO,
        None => CABECERA_BOTON,
    };
    // Por orden: la pastilla entera al lado del titulo; solo el icono; y si
    // el titulo no cabe ni asi, los botones bajan a su propio renglon y el
    // titulo se queda todo el ancho.
    let (con_rotulo, botones_abajo) = match pastilla {
        Some(p) if natural <= deja(p + HUECO + CABECERA_BOTON) => (true, false),
        _ => (false, natural > deja(redondos)),
    };
    let ancho_titulo = if botones_abajo {
        derecha - x_titulo
    } else if con_rotulo {
        deja(pastilla.unwrap_or(0.0) + HUECO + CABECERA_BOTON)
    } else {
        deja(redondos)
    }
    .max(40.0);
    let (_, alto_titulo) = titulo(ancho_titulo);
    let titulo = Recta {
        x: x_titulo,
        y: CABECERA_TITULO_Y,
        ancho: ancho_titulo,
        alto: alto_titulo,
    };
    let abajo_del_titulo = titulo.y + titulo.alto + 4.0;
    let botones_y = if botones_abajo {
        abajo_del_titulo + 2.0
    } else {
        CABECERA_BOTONES_Y
    };
    let boton = |x: f32, ancho: f32| Recta {
        x,
        y: botones_y,
        ancho,
        alto: CABECERA_BOTON,
    };
    let restablecer = pastilla.map(|p| {
        let w = if con_rotulo { p } else { CABECERA_BOTON };
        boton(derecha - w, w)
    });
    let deshacer = boton(
        restablecer.map_or(derecha, |r| r.x - HUECO) - CABECERA_BOTON,
        CABECERA_BOTON,
    );
    let abajo_de_los_botones = botones_y + CABECERA_BOTON;
    // La explicacion: al lado de los botones si cabe en un renglon; si no,
    // debajo de todo, a lo ancho.
    let al_lado = deshacer.x - HUECO - x0;
    let (largo, renglon) = subtitulo(f32::INFINITY);
    let subtitulo = if largo <= al_lado {
        Recta {
            x: x0,
            y: abajo_del_titulo,
            ancho: al_lado,
            alto: renglon,
        }
    } else {
        let ancho_sub = derecha - x0;
        Recta {
            x: x0,
            y: abajo_del_titulo.max(abajo_de_los_botones + 6.0),
            ancho: ancho_sub,
            alto: subtitulo(ancho_sub).1,
        }
    };
    let alto = CABECERA_ALTO
        .max(subtitulo.y + subtitulo.alto + 16.0)
        .max(abajo_de_los_botones + 16.0)
        .ceil();
    Cabecera {
        alto,
        titulo,
        subtitulo,
        restablecer,
        restablecer_con_rotulo: con_rotulo,
        deshacer,
    }
}

/// La zona donde corre la lista de opciones dentro del chat: debajo de la
/// cabecera, mida lo que mida.
pub fn contenido_dentro(ancho: f32, alto: f32, cabecera: &Cabecera) -> Recta {
    Recta {
        y: cabecera.alto,
        alto: (alto - cabecera.alto - 12.0).max(0.0),
        ..contenido(ancho, alto)
    }
}

/// **Que se ha tocado dentro del chat**: «←», «Deshacer» (si hay que
/// deshacer), «Restablecer» y la lista, debajo de la cabecera. Lo de la
/// columna de la ventana no existe: no se ve.
pub fn golpe_dentro(
    punto: Punto,
    ancho: f32,
    alto: f32,
    filas: &[Fila],
    estado: &Estado,
    hay_deshacer: bool,
    cabecera: &Cabecera,
) -> Option<Golpe> {
    let (x, y) = (punto.x as f32, punto.y as f32);
    if atras_dentro().contiene(x, y) {
        return Some(Golpe::Listo);
    }
    if hay_deshacer && cabecera.deshacer.contiene(x, y) {
        return Some(Golpe::Deshacer);
    }
    if x < NAV_ANCHO {
        return None;
    }
    if let Some(r) = cabecera.restablecer
        && r.contiene(x, y)
    {
        return Some(Golpe::RestablecerSeccion);
    }
    golpe_en_la_lista(x, y, filas, estado, contenido_dentro(ancho, alto, cabecera))
}

/// El numero que resulta de pulsar «−» o «+», sin salirse de sus topes. Se
/// para en el tope en vez de dar la vuelta.
pub fn numero_tras(control: &Control, subir: bool) -> Option<u32> {
    let Control::Numero {
        valor,
        minimo,
        maximo,
        paso,
        ..
    } = control
    else {
        return None;
    };
    let nuevo = if subir {
        valor.saturating_add(*paso)
    } else {
        valor.saturating_sub(*paso)
    };
    Some(nuevo.clamp(*minimo, *maximo))
}

// --- El buscador ----------------------------------------------------------

/// Un texto en minusculas y sin tildes, para que «dias» encuentre «Días».
pub fn normalizar(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            otro => otro,
        })
        .collect()
}

/// Si una fila sale al buscar `aguja`: TODAS las palabras tienen que casar
/// con la etiqueta o la explicacion (asi «gif fotogramas» afina en vez de
/// ensanchar), sin tildes, en plural, con erratas y con sinonimos
/// ([`crate::buscador_ajustes`]). Los titulos de grupo no salen solos.
pub fn coincide(aguja: &str, fila: &Fila) -> bool {
    puntos(aguja, fila, "").is_some()
}

/// **Los puntos de una fila** al buscar `aguja`, con `donde` (su grupo y su
/// seccion), para ordenar lo hallado (`crate::buscador_ajustes::puntuar`).
/// `None`: no sale. Los titulos de grupo no salen solos.
pub fn puntos(aguja: &str, fila: &Fila, donde: &str) -> Option<u32> {
    if fila.es_grupo() {
        return None;
    }
    // Lo que se elige tambien cuenta (Android `Parte` del catalogo): «oscuro»
    // encuentra el «Aspecto» y «azul» el color del tema, aunque su titulo no
    // lo diga.
    let opciones: Vec<&str> = match &fila.control {
        Control::Opcion { opciones, .. } => opciones.iter().map(String::as_str).collect(),
        Control::Tarjetas { opciones, .. } => opciones.iter().map(|t| t.titulo.as_str()).collect(),
        Control::Muestras { muestras, .. } => muestras.iter().map(|m| m.nombre.as_str()).collect(),
        _ => Vec::new(),
    };
    if opciones.is_empty() {
        return crate::buscador_ajustes::puntuar(aguja, &fila.etiqueta, donde, &fila.ayuda);
    }
    let resto = format!("{donde} {}", opciones.join(" "));
    crate::buscador_ajustes::puntuar(aguja, &fila.etiqueta, &resto, &fila.ayuda)
}

/// Lo que se escribe en una caja: un caracter mas. Los de control (los que
/// manda Windows con Ctrl+F, Intro o Retroceso) no son texto.
pub fn escribir(texto: &mut String, c: char) -> bool {
    if c.is_control() || texto.chars().count() >= 120 {
        return false;
    }
    texto.push(c);
    true
}

/// Unas filas con lo que hay detras de cada una (la clave de quien las hace).
pub type FilasCon<C> = Vec<(C, Fila)>;

/// **Las filas de una seccion, separadas en las de siempre y las avanzadas**
/// (19-dic-2026, el dueño: «lo avanzado o poco usado, plegado al final de
/// cada seccion», como Android). `avanzada` dice que opcion es de las poco
/// usadas; `neutra`, que fila no es una opcion sino informacion del grupo
/// (va con el, sin pesar en el reparto).
///
/// - Un grupo con todas sus opciones avanzadas se va entero, con su titulo
///   y su informacion.
/// - Si solo algunas lo son, se van esas, debajo del titulo del grupo
///   repetido (para que se sepa de donde son); el grupo se queda con el
///   resto.
/// - Las filas de antes del primer grupo se reparten igual, sin titulo.
///
/// Devuelve `(de_siempre, avanzadas)`, cada una en el orden de entrada.
pub fn repartir_avanzadas<C: Clone>(
    filas: Vec<(C, Fila)>,
    avanzada: impl Fn(&C) -> bool,
    neutra: impl Fn(&C) -> bool,
) -> (FilasCon<C>, FilasCon<C>) {
    // Por tandas: cada una empieza en un titulo de grupo (o al principio).
    let mut tandas: Vec<Vec<(C, Fila)>> = vec![Vec::new()];
    for (c, f) in filas {
        if f.es_grupo() && !tandas.last().is_some_and(|t| t.is_empty()) {
            tandas.push(Vec::new());
        }
        tandas.last_mut().expect("siempre hay una").push((c, f));
    }
    let mut siempre = Vec::new();
    let mut avanzadas = Vec::new();
    for tanda in tandas {
        let opciones = tanda
            .iter()
            .filter(|(c, f)| !f.es_grupo() && !neutra(c))
            .count();
        let de_mas = tanda
            .iter()
            .filter(|(c, f)| !f.es_grupo() && !neutra(c) && avanzada(c))
            .count();
        if de_mas == 0 {
            siempre.extend(tanda);
        } else if de_mas == opciones {
            avanzadas.extend(tanda);
        } else {
            for (c, f) in tanda {
                if f.es_grupo() {
                    avanzadas.push((c.clone(), f.clone()));
                    siempre.push((c, f));
                } else if !neutra(&c) && avanzada(&c) {
                    avanzadas.push((c, f));
                } else {
                    siempre.push((c, f));
                }
            }
        }
    }
    (siempre, avanzadas)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ANCHO: f32 = 1000.0;
    const ALTO: f32 = 680.0;

    /// Una fila de opcion cualquiera, para las pruebas del reparto.
    fn opcion(nombre: &str) -> Fila {
        Fila {
            etiqueta: nombre.into(),
            ayuda: String::new(),
            control: Control::Interruptor(false),
            cambiado: false,
            quitar: false,
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        }
    }

    #[test]
    fn lo_avanzado_se_pliega_sin_perder_ninguna_opcion() {
        // 0 = titulo, 1 = informacion, el resto opciones; avanzadas las >= 100.
        let filas = vec![
            (2, opcion("suelta")),
            (101, opcion("suelta avanzada")),
            (0, Fila::grupo("A")),
            (3, opcion("a1")),
            (102, opcion("a2 avanzada")),
            (0, Fila::grupo("B")),
            (1, opcion("info de B")),
            (103, opcion("b1 avanzada")),
            (104, opcion("b2 avanzada")),
            (0, Fila::grupo("C")),
            (4, opcion("c1")),
        ];
        let (siempre, avanzadas) = repartir_avanzadas(filas.clone(), |c| *c >= 100, |c| *c == 1);
        let nombres = |v: &[(i32, Fila)]| -> Vec<String> {
            v.iter().map(|(_, f)| f.etiqueta.clone()).collect()
        };
        assert_eq!(nombres(&siempre), ["suelta", "A", "a1", "C", "c1"]);
        assert_eq!(
            nombres(&avanzadas),
            [
                "suelta avanzada",
                "A",
                "a2 avanzada",
                "B",
                "info de B",
                "b1 avanzada",
                "b2 avanzada"
            ]
        );
        // Ninguna opcion se pierde ni se repite: solo se esconde.
        let mut todas: Vec<i32> = siempre
            .iter()
            .chain(&avanzadas)
            .map(|(c, _)| *c)
            .filter(|c| *c > 1)
            .collect();
        todas.sort();
        assert_eq!(todas, [2, 3, 4, 101, 102, 103, 104]);
        // Sin avanzadas, todo se queda.
        let (siempre, avanzadas) = repartir_avanzadas(filas.clone(), |_| false, |c| *c == 1);
        assert_eq!(siempre, filas);
        assert!(avanzadas.is_empty());
    }

    /// Lo que mide un texto a ojo, partido a `ancho`: 0.55 del tamano por
    /// letra y renglones de 1.33 del tamano, como DirectWrite mas o menos.
    fn medir_a_ojo(texto: &str, tam: f32, ancho: f32) -> (f32, f32) {
        let natural = ancho_estimado(texto, tam);
        if natural <= ancho {
            return (natural, (tam * 1.33).ceil());
        }
        // Por palabras, como quien parte renglones.
        let mut renglones = 1;
        let mut usado = 0.0;
        for palabra in texto.split(' ') {
            let w = ancho_estimado(palabra, tam);
            let con = if usado == 0.0 {
                w
            } else {
                usado + ancho_estimado(" ", tam) + w
            };
            if usado > 0.0 && con > ancho {
                renglones += 1;
                usado = w;
            } else {
                usado = con;
            }
        }
        (ancho, (renglones as f32 * tam * 1.33).ceil())
    }

    fn cabecera_de(ancho: f32, titulo: &str, sub: &str, restablecer: Option<&str>) -> Cabecera {
        cabecera_dentro(
            ancho,
            0.0,
            |a| medir_a_ojo(titulo, 24.0, a),
            |a| medir_a_ojo(sub, 13.0, a),
            restablecer.map(|r| ancho_estimado(r, 13.0)),
        )
    }

    fn se_cruzan(a: Recta, b: Recta) -> bool {
        a.x < b.x + b.ancho && b.x < a.x + a.ancho && a.y < b.y + b.alto && b.y < a.y + a.alto
    }

    #[test]
    fn dentro_del_chat_atras_cierra_deshacer_deshace_y_la_columna_no_existe() {
        let filas = filas();
        let estado = Estado::default();
        let cab = cabecera_de(
            ANCHO,
            "Captura",
            "Lo que hace al capturar.",
            Some("Restablecer Captura"),
        );
        let restablecer = cab.restablecer.unwrap();
        let golpe = |r: Recta, hay: bool| {
            golpe_dentro(punto_en(r), ANCHO, ALTO, &filas, &estado, hay, &cab)
        };
        assert_eq!(golpe(atras_dentro(), false), Some(Golpe::Listo));
        let deshacer = cab.deshacer;
        assert_eq!(golpe(deshacer, true), Some(Golpe::Deshacer));
        // Caso negativo: sin nada que deshacer, no es nada.
        assert_eq!(golpe(deshacer, false), None);
        // Ni se pisan entre si ni con «Restablecer» ni con el titulo.
        assert!(deshacer.x + deshacer.ancho <= restablecer.x);
        assert!(atras_dentro().x + atras_dentro().ancho <= NAV_ANCHO + CORRIMIENTO_DENTRO + 6.0);
        assert_eq!(golpe(restablecer, true), Some(Golpe::RestablecerSeccion));
        // Lo que en la ventana era la columna (secciones, «Listo») no se ve
        // y no se pulsa.
        assert_eq!(golpe(rect_de_seccion(1), true), None);
        let (_, listo) = botones_del_pie(ALTO);
        assert_eq!(golpe(listo, true), None);
        assert_eq!(golpe(buscador(), true), None);
        // Las filas, como en la ventana, debajo de la cabecera.
        let zona = contenido_dentro(ANCHO, ALTO, &cab);
        let r = rect_de_fila(&filas, 1, 0, zona);
        let (parte, c) = partes_de_fila(&filas[1], r)[0];
        assert_eq!(golpe(c, true), Some(Golpe::Fila(1, parte)));
        // Buscando no hay «Restablecer»: «Deshacer» va a la esquina.
        let buscando = cabecera_de(ANCHO, "Resultados", "3 ajustes", None);
        let d = buscando.deshacer;
        assert_eq!(d.x + d.ancho, ANCHO - CONTENIDO_MARGEN);
    }

    /// **La cabecera, a cualquier ancho** (9-dic-2026, el dueno con el panel
    /// estrecho: «Genera» cortado, la explicacion en una columna derramada
    /// sobre las opciones y «Restablecer General» quitandole el sitio): el
    /// titulo entero, la explicacion con su alto dentro de la cabecera, y
    /// nada encima de nada.
    #[test]
    fn la_cabecera_no_corta_el_titulo_ni_pisa_nada_a_ningun_ancho() {
        let sub = "Cómo arranca PinDesk y qué hace con los PDF del chat.";
        for visible in [300.0, 360.0, 420.0, 500.0, 650.0, 700.0, 860.0] {
            let ancho = NAV_ANCHO + visible;
            for (titulo, rotulo) in [
                ("General", Some("Restablecer General")),
                ("Integraciones", Some("Restablecer Integraciones")),
                ("Resultados para «gif»", None),
            ] {
                let c = cabecera_de(ancho, titulo, sub, rotulo);
                let (natural, renglon) = medir_a_ojo(titulo, 24.0, f32::INFINITY);
                // Entero: o cabe en su renglon, o se parte (y mide mas).
                assert!(
                    c.titulo.ancho >= natural || c.titulo.alto > renglon,
                    "{visible}: «{titulo}» cortado"
                );
                let derecha = ancho - CONTENIDO_MARGEN;
                let mut cosas = vec![
                    ("titulo", c.titulo),
                    ("sub", c.subtitulo),
                    ("deshacer", c.deshacer),
                ];
                if let Some(r) = c.restablecer {
                    cosas.push(("restablecer", r));
                }
                for (n, r) in &cosas {
                    assert!(r.x + r.ancho <= derecha + 0.5, "{visible}: {n} se sale");
                    assert!(r.y + r.alto <= c.alto, "{visible}: {n} baja de la cabecera");
                    assert!(!se_cruzan(*r, atras_dentro()), "{visible}: {n} pisa «←»");
                }
                for (i, (na, a)) in cosas.iter().enumerate() {
                    for (nb, b) in &cosas[i + 1..] {
                        assert!(!se_cruzan(*a, *b), "{visible} «{titulo}»: {na} pisa {nb}");
                    }
                }
                // La lista empieza debajo.
                assert!(contenido_dentro(ancho, 700.0, &c).y >= c.alto);
            }
        }
        // Ancho: la pastilla entera y la explicacion en su renglon, como
        // siempre (96 de alto).
        let ancha = cabecera_de(
            NAV_ANCHO + 860.0,
            "General",
            sub,
            Some("Restablecer General"),
        );
        assert!(ancha.restablecer_con_rotulo);
        assert_eq!(ancha.alto, CABECERA_ALTO);
        // Estrecho: solo el icono, y la explicacion debajo, a lo ancho.
        let estrecha = cabecera_de(
            NAV_ANCHO + 360.0,
            "General",
            sub,
            Some("Restablecer General"),
        );
        assert!(!estrecha.restablecer_con_rotulo);
        assert_eq!(estrecha.restablecer.unwrap().ancho, 40.0);
        assert!(estrecha.subtitulo.y >= estrecha.deshacer.y + estrecha.deshacer.alto);
    }

    /// **Una fila a cualquier ancho** (9-dic-2026, «Animaciones reducidas»
    /// con la eleccion encima de su explicacion): el control va al lado si
    /// deja sitio a los textos y, si no, debajo, a todo lo ancho; nunca
    /// encima de los textos, nunca fuera de la fila ni encima de otro.
    #[test]
    fn el_control_baja_debajo_de_los_textos_cuando_no_cabe_y_nada_se_pisa() {
        let ayuda = "Lo que se mueve solo (la rayita, el globo, los fundidos) va a paso lento o quieto. En automático, aquí: desactivada";
        let mut todas = filas();
        todas.push(Fila {
            cambiado: true,
            ..fila(
                "Animaciones reducidas",
                Control::Opcion {
                    opciones: vec!["Automática".into(), "Activada".into(), "Desactivada".into()],
                    elegida: 0,
                },
            )
        });
        todas.push(fila(
            "Esquina",
            Control::Opcion {
                opciones: (1..=9).map(|i| format!("Opción {i}")).collect(),
                elegida: 2,
            },
        ));
        todas.push(fila(
            "Atajo",
            Control::Atajo {
                texto: "Ctrl+Mayús+A".into(),
                choca: false,
            },
        ));
        todas.push(Fila {
            cambiado: true,
            ..fila(
                "Carpeta",
                Control::Boton("Abrir la carpeta de capturas".into()),
            )
        });
        todas.push(Fila {
            quitar: true,
            cambiado: true,
            ..fila(
                "Clave",
                Control::Entrada {
                    marcador: "sk-…".into(),
                    boton: "Probar".into(),
                },
            )
        });
        for f in &mut todas {
            if !f.es_grupo() {
                f.ayuda = ayuda.into();
            }
        }
        for visible in [300.0, 360.0, 500.0, 650.0, 700.0, 1000.0] {
            let ancho = NAV_ANCHO + visible;
            let zona = contenido(ancho, 4000.0);
            // Medidas como las de la ventana: los textos, a su ancho.
            let mut medidas = todas.clone();
            for f in medidas.iter_mut().filter(|f| !f.es_grupo()) {
                let r = Recta {
                    alto: FILA_ALTO,
                    ..zona
                };
                let w = ancho_de_textos(f, r);
                let alto =
                    medir_a_ojo(&f.etiqueta, 14.0, w).1 + 2.0 + medir_a_ojo(&f.ayuda, 12.0, w).1;
                f.alto_de_textos = alto.ceil() as u32;
            }
            for i in 0..medidas.len() {
                let f = &medidas[i];
                if f.es_grupo() {
                    continue;
                }
                let r = rect_de_fila(&medidas, i, 0, zona);
                let textos = zona_de_textos(f, r);
                let partes = partes_de_fila(f, r);
                // Sin partir palabras: lo menos para los textos (el
                // interruptor, que es pequeno, se queda al lado y deja
                // menos, pero de sobra para una palabra larga).
                let minimo = if matches!(f.control, Control::Interruptor(_) | Control::Nada) {
                    140.0
                } else {
                    TEXTOS_MINIMO
                };
                assert!(
                    textos.ancho >= minimo.min(r.ancho - 2.0 * TARJETA_RELLENO - 16.0),
                    "{visible}: «{}» deja {} a los textos",
                    f.etiqueta,
                    textos.ancho
                );
                // Los textos caben en su caja y su caja en la fila.
                assert!(textos.alto >= f.alto_de_textos as f32 || !control_debajo(f, r.ancho));
                assert!(textos.y >= r.y && textos.y + textos.alto <= r.y + r.alto + 0.5);
                for (k, (pa, c)) in partes.iter().enumerate() {
                    let etiqueta = &f.etiqueta;
                    // Dentro de la fila (con su relleno)...
                    assert!(
                        c.x >= r.x + TARJETA_RELLENO - 0.5,
                        "{visible}: {etiqueta} {pa:?} se sale por la izquierda"
                    );
                    assert!(
                        c.x + c.ancho <= r.x + r.ancho - TARJETA_RELLENO + 0.5,
                        "{visible}: {etiqueta} {pa:?} se sale por la derecha"
                    );
                    assert!(
                        c.y >= r.y && c.y + c.alto <= r.y + r.alto + 0.5,
                        "{visible}: {etiqueta} {pa:?} se sale de la fila {c:?} {r:?} {}",
                        f.alto_de_textos
                    );
                    // ...sin pisar los textos...
                    let textos_de_verdad = Recta {
                        alto: f.alto_de_textos as f32,
                        y: textos.y + (textos.alto - f.alto_de_textos as f32) / 2.0,
                        ..textos
                    };
                    assert!(
                        !se_cruzan(*c, textos_de_verdad),
                        "{visible}: {etiqueta} {pa:?} pisa los textos"
                    );
                    // ...ni otra parte.
                    for (pb, d) in &partes[k + 1..] {
                        assert!(
                            !se_cruzan(*c, *d),
                            "{visible}: {etiqueta} {pa:?} pisa {pb:?}"
                        );
                    }
                }
                // Cada parte se acierta.
                let e = Estado::default();
                for (pa, c) in &partes {
                    let p = punto_en(*c);
                    let golpe = golpe_en_la_lista(p.x as f32, p.y as f32, &medidas, &e, zona);
                    assert_eq!(
                        golpe,
                        Some(Golpe::Fila(i, *pa)),
                        "{visible}: {}",
                        f.etiqueta
                    );
                }
            }
            let animaciones = medidas
                .iter()
                .position(|f| f.etiqueta == "Animaciones reducidas")
                .unwrap();
            let debajo = control_debajo(&medidas[animaciones], zona.ancho);
            assert_eq!(
                debajo,
                visible < 900.0,
                "{visible}: la eleccion de tres va debajo en estrecho"
            );
        }
    }

    fn punto_en(r: Recta) -> Punto {
        Punto {
            x: (r.x + r.ancho / 2.0) as i32,
            y: (r.y + r.alto / 2.0) as i32,
        }
    }

    fn fila(etiqueta: &str, control: Control) -> Fila {
        Fila {
            etiqueta: etiqueta.into(),
            ayuda: format!("ayuda de {etiqueta}"),
            control,
            cambiado: false,
            quitar: false,
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        }
    }

    fn filas() -> Vec<Fila> {
        vec![
            Fila::grupo("Al capturar"),
            fila(
                "Temporizador",
                Control::Numero {
                    valor: 3,
                    minimo: 0,
                    maximo: 30,
                    paso: 1,
                    texto: "3 s".into(),
                },
            ),
            fila(
                "Formato del color",
                Control::Opcion {
                    opciones: vec!["HEX".into(), "RGB".into(), "HSL".into()],
                    elegida: 0,
                },
            ),
            fila("Apilar en la esquina", Control::Interruptor(true)),
            Fila::grupo("Programas ignorados"),
            Fila {
                quitar: true,
                ..fila("keepassxc.exe", Control::Nada)
            },
            fila(
                "Añadir",
                Control::Entrada {
                    marcador: "programa.exe".into(),
                    boton: "Añadir".into(),
                },
            ),
        ]
    }

    fn golpe(p: Punto, f: &[Fila], e: &Estado) -> Option<Golpe> {
        golpe_en(
            p,
            ANCHO,
            ALTO,
            9,
            f,
            e,
            true,
            Some(boton_restablecer_seccion(ANCHO, "Restablecer Captura")),
        )
    }

    #[test]
    fn la_cabecera_vacia_arrastra_y_no_le_quita_el_clic_a_nada() {
        let mut e = Estado::default();
        let boton = boton_restablecer_seccion(ANCHO, "Restablecer Captura");
        for buscando in [false, true] {
            if buscando {
                e.busqueda = "gif".into();
            }
            let (zonas, botones) = zonas_de_arrastre(ANCHO, Some(boton));
            assert_eq!(botones, vec![boton]);
            for z in &zonas {
                let mut y = z.y;
                while y < z.y + z.alto {
                    let mut x = z.x;
                    while x < z.x + z.ancho {
                        let en_boton = botones.iter().any(|b| b.contiene(x, y));
                        let p = Punto {
                            x: x as i32,
                            y: y as i32,
                        };
                        if !en_boton {
                            assert_eq!(golpe(p, &filas(), &e), None, "({x}, {y})");
                        }
                        x += 4.0;
                    }
                    y += 4.0;
                }
            }
        }
        // El boton de la cabecera sigue siendo boton.
        assert_eq!(
            golpe(punto_en(boton), &filas(), &Estado::default()),
            Some(Golpe::RestablecerSeccion)
        );
    }

    #[test]
    fn cada_seccion_de_la_columna_se_acierta_y_mide_al_menos_40() {
        let e = Estado::default();
        for i in 0..9 {
            let r = rect_de_seccion(i);
            assert!(r.alto >= 40.0);
            assert_eq!(golpe(punto_en(r), &filas(), &e), Some(Golpe::Seccion(i)));
        }
        // Caso negativo: el titulo «Ajustes», encima del buscador, no es nada.
        assert_eq!(golpe(Punto { x: 40, y: 20 }, &filas(), &e), None);
    }

    #[test]
    fn el_buscador_se_acierta_y_su_equis_solo_existe_buscando() {
        let mut e = Estado::default();
        let x = punto_en(borrar_busqueda());
        // Caso negativo: vacio, la equis es parte de la caja.
        assert_eq!(golpe(x, &filas(), &e), Some(Golpe::Buscador));
        e.busqueda = "gif".into();
        assert_eq!(golpe(x, &filas(), &e), Some(Golpe::BorrarBusqueda));
        let izquierda = Punto {
            x: 40,
            y: (BUSCADOR_Y + 20.0) as i32,
        };
        assert_eq!(golpe(izquierda, &filas(), &e), Some(Golpe::Buscador));
    }

    #[test]
    fn listo_va_abajo_y_deshacer_solo_cuando_hay_algo() {
        let e = Estado::default();
        let (deshacer, listo) = botones_del_pie(ALTO);
        assert!(listo.y + listo.alto <= ALTO && listo.y > deshacer.y);
        assert_eq!(golpe(punto_en(listo), &filas(), &e), Some(Golpe::Listo));
        assert_eq!(
            golpe(punto_en(deshacer), &filas(), &e),
            Some(Golpe::Deshacer)
        );
        // Caso negativo: sin nada que deshacer, ese hueco no hace nada.
        let sin = golpe_en(
            punto_en(deshacer),
            ANCHO,
            ALTO,
            9,
            &filas(),
            &e,
            false,
            None,
        );
        assert_eq!(sin, None);
    }

    /// **Las tarjetas grandes** (Ajustes › Asistente): las dos del mismo
    /// ancho, a todo lo ancho de la fila, sin pisarse; un clic en cada una
    /// la elige; y con «volver a fabrica», su boton no pisa ninguna.
    #[test]
    fn las_tarjetas_grandes_se_reparten_la_fila_y_cada_una_se_elige() {
        let muestras = Fila {
            etiqueta: "Color".into(),
            ayuda: String::new(),
            control: Control::Muestras {
                muestras: (0..15)
                    .map(|i| Muestra {
                        relleno: i,
                        anillo: None,
                        nombre: format!("{i}"),
                    })
                    .collect(),
                elegida: 0,
            },
            cambiado: false,
            quitar: false,
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        };
        assert_eq!(muestras.alto(), MUESTRAS_ALTO + 2.0 * FILA_AIRE);
        let r = Recta {
            x: 0.0,
            y: 0.0,
            ancho: 600.0,
            alto: muestras.alto(),
        };
        let p = partes_de_fila(&muestras, r);
        assert_eq!(p.len(), 15, "una por muestra");
        // Ocho arriba y siete abajo, sin pisarse ni salirse.
        assert_eq!(p[8].1.y, p[0].1.y + MUESTRA + MUESTRAS_HUECO);
        assert_eq!(p[8].1.x, p[0].1.x);
        assert!(
            p.iter()
                .all(|(_, c)| c.x + c.ancho <= r.ancho && c.y + c.alto <= r.alto)
        );
        assert_eq!(p[3].0, Parte::Elegir(3));
        // Las miniaturas del tema, a la derecha de las muestras: sin
        // pisarlas, sin salirse y, con «volver a fabrica», sin pisar su boton.
        let [dia, noche] = sitios_de_la_maqueta(&muestras, r).expect("caben en 600");
        let ultima = p.iter().map(|(_, c)| c.x + c.ancho).fold(0.0, f32::max);
        assert!(dia.x > ultima, "pisa las muestras");
        assert!(dia.x + dia.ancho < noche.x);
        assert!(noche.x + noche.ancho <= r.ancho - TARJETA_RELLENO);
        assert!(noche.y + noche.alto <= r.alto);
        let mut cambiada = muestras.clone();
        cambiada.cambiado = true;
        let ancha = Recta { ancho: 700.0, ..r };
        let boton = partes_de_fila(&cambiada, ancha)
            .into_iter()
            .find(|(pa, _)| *pa == Parte::Restablecer)
            .unwrap()
            .1;
        let [_, n2] = sitios_de_la_maqueta(&cambiada, ancha).unwrap();
        assert!(n2.x + n2.ancho <= boton.x, "pisa volver a fabrica");
        // El buscador encuentra una fila por lo que se elige en ella.
        let aspecto = fila(
            "Aspecto",
            Control::Opcion {
                opciones: vec!["Claro".into(), "Oscuro".into()],
                elegida: 0,
            },
        );
        assert!(puntos("oscuro", &aspecto, "Tema Apariencia").is_some());
        assert!(puntos("violeta", &aspecto, "Tema Apariencia").is_none());
        // Caso negativo: en una fila estrecha, o que no es de muestras, nada.
        let estrecha = Recta { ancho: 420.0, ..r };
        assert!(sitios_de_la_maqueta(&muestras, estrecha).is_none());
        assert!(sitios_de_la_maqueta(&fila("x", Control::Interruptor(true)), r).is_none());
        let tarjetas = Control::Tarjetas {
            opciones: vec![
                Tarjeta {
                    titulo: "Claude".into(),
                    detalle: "a".into(),
                },
                Tarjeta {
                    titulo: "DeepSeek".into(),
                    detalle: "b".into(),
                },
            ],
            elegida: 0,
        };
        let f = vec![Fila::grupo("Quién contesta"), fila("Motor", tarjetas)];
        assert_eq!(f[1].alto(), TARJETAS_ALTO + 2.0 * FILA_AIRE);
        let zona = contenido(1000.0, 680.0);
        let r = rect_de_fila(&f, 1, 0, zona);
        let partes = partes_de_fila(&f[1], r);
        assert_eq!(partes.len(), 2);
        let (a, b) = (partes[0].1, partes[1].1);
        assert!((a.ancho - b.ancho).abs() < 0.01);
        assert!(a.ancho > 200.0, "{}", a.ancho);
        assert!(a.x + a.ancho <= b.x, "se pisan");
        assert_eq!(a.alto, TARJETAS_ALTO);
        let e = Estado::default();
        assert_eq!(
            golpe(punto_en(a), &f, &e),
            Some(Golpe::Fila(1, Parte::Elegir(0)))
        );
        assert_eq!(
            golpe(punto_en(b), &f, &e),
            Some(Golpe::Fila(1, Parte::Elegir(1)))
        );
        // Cambiada: el boton de fabrica, a la derecha y sin pisar.
        let cambiada = Fila {
            cambiado: true,
            ..f[1].clone()
        };
        let partes = partes_de_fila(&cambiada, r);
        let (_, rest) = partes
            .iter()
            .find(|(p, _)| *p == Parte::Restablecer)
            .unwrap();
        for (p, c) in &partes {
            if *p != Parte::Restablecer {
                assert!(c.x + c.ancho <= rest.x, "{p:?}");
            }
        }
        // Negativo: el titulo del grupo no se elige.
        assert!(partes_de_fila(&f[0], rect_de_fila(&f, 0, 0, zona)).is_empty());
    }

    #[test]
    fn el_numero_tiene_menos_y_mas_por_separado() {
        let f = filas();
        let zona = contenido(ANCHO, ALTO);
        let r = rect_de_fila(&f, 1, 0, zona);
        let partes = partes_de_fila(&f[1], r);
        let menos = partes.iter().find(|(p, _)| *p == Parte::Menos).unwrap().1;
        let mas = partes.iter().find(|(p, _)| *p == Parte::Mas).unwrap().1;
        assert!(menos.x + menos.ancho < mas.x, "el valor va entre los dos");
        let e = Estado::default();
        assert_eq!(
            golpe(punto_en(menos), &f, &e),
            Some(Golpe::Fila(1, Parte::Menos))
        );
        assert_eq!(
            golpe(punto_en(mas), &f, &e),
            Some(Golpe::Fila(1, Parte::Mas))
        );
        // Caso negativo: entre los dos (donde se lee el valor) no se pulsa nada.
        let entre = Punto {
            x: ((menos.x + menos.ancho + mas.x) / 2.0) as i32,
            y: (r.y + r.alto / 2.0) as i32,
        };
        assert_eq!(golpe(entre, &f, &e), None);
    }

    #[test]
    fn cada_opcion_tiene_su_sitio_y_no_se_pisan() {
        let f = filas();
        let zona = contenido(ANCHO, ALTO);
        let r = rect_de_fila(&f, 2, 0, zona);
        let partes = partes_de_fila(&f[2], r);
        assert_eq!(partes.len(), 3);
        for w in partes.windows(2) {
            assert!(w[0].1.x + w[0].1.ancho <= w[1].1.x);
        }
        let e = Estado::default();
        for (i, (_, c)) in partes.iter().enumerate() {
            assert!(c.ancho >= 44.0);
            assert_eq!(
                golpe(punto_en(*c), &f, &e),
                Some(Golpe::Fila(2, Parte::Elegir(i)))
            );
        }
    }

    #[test]
    fn un_interruptor_se_cambia_tambien_desde_su_etiqueta() {
        let f = filas();
        let zona = contenido(ANCHO, ALTO);
        let r = rect_de_fila(&f, 3, 0, zona);
        let e = Estado::default();
        let etiqueta = Punto {
            x: (r.x + 40.0) as i32,
            y: (r.y + 20.0) as i32,
        };
        assert_eq!(
            golpe(etiqueta, &f, &e),
            Some(Golpe::Fila(3, Parte::Alternar))
        );
        // Caso negativo: la etiqueta de un numero no hace nada.
        let r1 = rect_de_fila(&f, 1, 0, zona);
        let etiqueta1 = Punto {
            x: (r1.x + 40.0) as i32,
            y: (r1.y + 20.0) as i32,
        };
        assert_eq!(golpe(etiqueta1, &f, &e), None);
    }

    #[test]
    fn el_boton_de_volver_al_de_fabrica_sale_solo_si_cambio() {
        let mut f = filas();
        let zona = contenido(ANCHO, ALTO);
        let r = rect_de_fila(&f, 1, 0, zona);
        // Caso negativo: de fabrica no hay boton.
        assert!(
            !partes_de_fila(&f[1], r)
                .iter()
                .any(|(p, _)| *p == Parte::Restablecer)
        );
        f[1].cambiado = true;
        let partes = partes_de_fila(&f[1], r);
        let (_, vuelta) = partes
            .iter()
            .find(|(p, _)| *p == Parte::Restablecer)
            .unwrap();
        let menos = partes.iter().find(|(p, _)| *p == Parte::Menos).unwrap().1;
        assert!(
            vuelta.x + vuelta.ancho <= menos.x,
            "a la izquierda del control"
        );
        assert!(vuelta.ancho >= 36.0);
        assert_eq!(
            golpe(punto_en(*vuelta), &f, &Estado::default()),
            Some(Golpe::Fila(1, Parte::Restablecer))
        );
    }

    #[test]
    fn un_programa_de_la_lista_se_quita_y_la_caja_de_anadir_se_escribe() {
        let f = filas();
        let zona = contenido(ANCHO, ALTO);
        let e = Estado::default();
        let r = rect_de_fila(&f, 5, 0, zona);
        let (_, q) = partes_de_fila(&f[5], r)[0];
        assert_eq!(
            golpe(punto_en(q), &f, &e),
            Some(Golpe::Fila(5, Parte::Quitar))
        );
        let r = rect_de_fila(&f, 6, 0, zona);
        let partes = partes_de_fila(&f[6], r);
        assert_eq!(partes[0].0, Parte::Escribir);
        assert_eq!(partes[1].0, Parte::Pulsar);
        assert_eq!(
            golpe(punto_en(partes[0].1), &f, &e),
            Some(Golpe::Fila(6, Parte::Escribir))
        );
        assert_eq!(
            golpe(punto_en(partes[1].1), &f, &e),
            Some(Golpe::Fila(6, Parte::Pulsar))
        );
        // Caso negativo: un titulo de grupo no tiene partes ni se pulsa.
        assert!(partes_de_fila(&f[4], rect_de_fila(&f, 4, 0, zona)).is_empty());
        assert_eq!(golpe(punto_en(rect_de_fila(&f, 4, 0, zona)), &f, &e), None);
    }

    #[test]
    fn la_lista_se_baja_justo_hasta_el_final_y_no_tapa_la_cabecera() {
        let zona = contenido(ANCHO, ALTO);
        let pocas = filas();
        assert_eq!(desplazamiento_maximo(&pocas, zona), 0);
        let mut muchas = Vec::new();
        for _ in 0..10 {
            muchas.extend(filas());
        }
        let tope = desplazamiento_maximo(&muchas, zona);
        assert_eq!(tope, (alto_total(&muchas, zona.ancho) - zona.alto) as i32);
        assert_eq!(limitar_desplazamiento(99_999, &muchas, zona), tope);
        assert_eq!(limitar_desplazamiento(-5, &muchas, zona), 0);
        // Bajada, una fila pasa por debajo del boton de restablecer: el
        // clic es del boton, no de la fila.
        let e = Estado {
            desplazamiento: 200,
            ..Estado::default()
        };
        let b = boton_restablecer_seccion(ANCHO, "Restablecer Captura");
        assert_eq!(
            golpe(punto_en(b), &muchas, &e),
            Some(Golpe::RestablecerSeccion)
        );
        // Caso negativo: sin boton (buscando) ese sitio no hace nada.
        let sin = golpe_en(punto_en(b), ANCHO, ALTO, 9, &muchas, &e, true, None);
        assert_eq!(sin, None);
    }

    /// El centro de cada fila, pulsado en la pantalla (fisicos) a escala
    /// `e` con la ventana en `origen`, cae en esa misma fila: lo que comprueba
    /// tambien la ventana con TODAS sus secciones.
    fn cada_centro_cae_en_su_fila(f: &[Fila], e: f32, origen: Punto, desplazamiento: i32) {
        let zona = contenido(ANCHO, ALTO);
        let estado = Estado {
            desplazamiento,
            ..Estado::default()
        };
        for i in 0..f.len() {
            let r = rect_de_fila(f, i, desplazamiento, zona);
            let (cx, cy) = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
            if !zona.contiene(cx, cy) {
                continue;
            }
            let fisico = Punto {
                x: origen.x + (cx * e).round() as i32,
                y: origen.y + (cy * e).round() as i32,
            };
            let l = punto_logico(fisico, origen, e);
            assert_eq!(
                fila_en(l.x as f32, l.y as f32, f, desplazamiento, zona),
                Some(i),
                "fila {i} ({}) a escala {e} bajada {desplazamiento}",
                f[i].etiqueta
            );
            match golpe(l, f, &estado) {
                None | Some(Golpe::Fila(_, _)) => {}
                otro => panic!("fila {i}: {otro:?}"),
            }
            if let Some(Golpe::Fila(j, _)) = golpe(l, f, &estado) {
                assert_eq!(j, i, "el golpe de la fila {i} a escala {e}");
            }
        }
    }

    #[test]
    fn una_explicacion_larga_hace_la_fila_mas_alta_al_pintar_y_al_pulsar() {
        let mut f = Vec::new();
        for _ in 0..4 {
            f.extend(filas());
        }
        // Explicaciones de una, tres y siete lineas (el motor de OCR con su
        // licencia, el de voz con su descarga).
        f[1].alto_de_textos = 36;
        f[2].alto_de_textos = 70;
        f[9].alto_de_textos = 130;
        assert_eq!(f[1].alto(), FILA_ALTO, "cabe en el minimo");
        assert_eq!(f[2].alto(), 70.0 + 2.0 * FILA_AIRE);
        assert_eq!(f[9].alto(), 130.0 + 2.0 * FILA_AIRE);
        // La fila de despues empieza donde acaba la alta, no 60 mas abajo.
        let zona = contenido(ANCHO, ALTO);
        let r2 = rect_de_fila(&f, 2, 0, zona);
        assert_eq!(rect_de_fila(&f, 3, 0, zona).y, r2.y + r2.alto);
        // Caso negativo: un titulo de grupo no crece aunque se le ponga.
        let mut g = Fila::grupo("Ventanas");
        g.alto_de_textos = 200;
        assert_eq!(g.alto(), GRUPO_ALTO);

        let tope = desplazamiento_maximo(&f, zona);
        assert!(tope > 0, "hay que poder bajar");
        for e in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            for origen in [
                Punto { x: 0, y: 0 },
                Punto { x: 312, y: 207 },
                Punto { x: -40, y: -90 },
            ] {
                for des in [0, 1, 37, 59, 60, 61, tope / 2, tope - 1, tope] {
                    cada_centro_cae_en_su_fila(&f, e, origen, des);
                }
            }
        }
    }

    #[test]
    fn el_punto_logico_redondea_hacia_abajo_tambien_con_origen_negativo() {
        let o = Punto { x: 100, y: -50 };
        assert_eq!(
            punto_logico(Punto { x: 399, y: 249 }, o, 2.0),
            Punto { x: 149, y: 149 }
        );
        assert_eq!(
            punto_logico(Punto { x: 250, y: 100 }, o, 1.5),
            Punto { x: 100, y: 100 }
        );
        // Por encima del origen es negativo, no cero.
        assert_eq!(
            punto_logico(Punto { x: 99, y: -51 }, o, 2.0),
            Punto { x: -1, y: -1 }
        );
        // Caso negativo: una escala imposible no divide por cero.
        assert_eq!(
            punto_logico(Punto { x: 110, y: -40 }, o, 0.0),
            Punto { x: 10, y: 10 }
        );
    }

    #[test]
    fn fuera_de_la_lista_no_hay_fila() {
        let f = filas();
        let zona = contenido(ANCHO, ALTO);
        assert_eq!(fila_en(zona.x + 10.0, zona.y - 1.0, &f, 0, zona), None);
        assert_eq!(fila_en(zona.x - 1.0, zona.y + 10.0, &f, 0, zona), None);
        // Debajo de la ultima fila, dentro de la zona, tampoco.
        let total = alto_total(&f, zona.ancho);
        assert!(total < zona.alto);
        assert_eq!(
            fila_en(zona.x + 10.0, zona.y + total + 1.0, &f, 0, zona),
            None
        );
        assert_eq!(fila_en(zona.x + 10.0, zona.y + 1.0, &f, 0, zona), Some(0));
    }

    #[test]
    fn los_numeros_se_paran_en_sus_topes() {
        let c = |valor| Control::Numero {
            valor,
            minimo: 0,
            maximo: 30,
            paso: 5,
            texto: String::new(),
        };
        assert_eq!(numero_tras(&c(10), true), Some(15));
        assert_eq!(numero_tras(&c(30), true), Some(30));
        assert_eq!(numero_tras(&c(3), false), Some(0));
        // Caso negativo: lo que no es un numero no da numero.
        assert_eq!(numero_tras(&Control::Interruptor(true), true), None);
    }

    #[test]
    fn el_buscador_no_distingue_tildes_ni_mayusculas_y_pide_todas_las_palabras() {
        let f = fila("Días hasta borrar", Control::Nada);
        assert!(coincide("dias", &f));
        assert!(coincide("DÍAS borrar", &f));
        assert!(coincide("ayuda", &f), "tambien busca en la explicacion");
        // Casos negativos: una palabra que no esta, vacio, y los grupos.
        assert!(!coincide("dias gif", &f));
        assert!(!coincide("   ", &f));
        assert!(!coincide("capturar", &Fila::grupo("Al capturar")));
    }

    #[test]
    fn escribir_ignora_los_caracteres_de_control() {
        let mut t = String::new();
        assert!(escribir(&mut t, 'k'));
        assert!(escribir(&mut t, 'é'));
        // Caso negativo: Ctrl+F (0x06), Intro y Retroceso no son texto.
        assert!(!escribir(&mut t, '\u{6}'));
        assert!(!escribir(&mut t, '\r'));
        assert!(!escribir(&mut t, '\u{8}'));
        assert_eq!(t, "ké");
    }

    /// **El panel tactil mueve la lista pegada al dedo** (el dueno,
    /// 11-dic-2026): una rafaga de trocitos de 10 a 30, sin soltar, corre en
    /// proporcion a lo girado desde el primer trocito, hacia abajo y hacia
    /// arriba; y una rueda con muescas sigue corriendo su paso por muesca.
    #[test]
    fn la_rueda_de_un_panel_tactil_mueve_la_lista_al_pixel() {
        // Muchas filas, para que haya por donde bajar.
        let filas: Vec<Fila> = (0..60)
            .map(|i| fila(&format!("Opcion {i}"), Control::Interruptor(false)))
            .collect();
        let zona = contenido(ANCHO, ALTO);
        let mut rueda = PasoDeRueda::default();
        let trocitos = [12, 17, 23, 30, 10, 26, 19, 14, 28, 21, 11, 25];
        let mut d = 0;
        let mut girado = 0;
        for t in trocitos {
            let antes = d;
            // Hacia abajo: delta negativo.
            d = desplazamiento_tras_rueda(d, &mut rueda, -t, false, &filas, zona);
            girado += t;
            // Cada trocito ya mueve (antes, 0 hasta juntar 120 de golpe).
            assert!(
                d > antes,
                "el trocito {t} no movio la lista ({antes} -> {d})"
            );
            // Y lo movido va con lo girado, sin perder ni sumar pixeles.
            let esperado = girado * PASO_RUEDA / 120;
            assert!((d - esperado).abs() <= 1, "{d} frente a {esperado}");
        }
        let abajo = d;
        // Hacia arriba, igual de pegado, hasta volver al principio.
        for t in trocitos {
            let antes = d;
            d = desplazamiento_tras_rueda(d, &mut rueda, t, false, &filas, zona);
            assert!(d < antes, "el trocito {t} no subio la lista");
        }
        assert!(d.abs() <= 1, "volvio a {d} desde {abajo}");
        // Una muesca de una rueda de verdad: su paso entero.
        let mut rueda = PasoDeRueda::default();
        assert_eq!(
            desplazamiento_tras_rueda(0, &mut rueda, -120, false, &filas, zona),
            PASO_RUEDA
        );
        // Y nunca por encima del principio ni mas alla del final.
        assert_eq!(
            desplazamiento_tras_rueda(0, &mut rueda, 30, false, &filas, zona),
            0
        );
        let tope = desplazamiento_maximo(&filas, zona);
        assert_eq!(
            desplazamiento_tras_rueda(tope, &mut rueda, -30, false, &filas, zona),
            tope
        );
    }

    /// **Los nombres de las tarjetas con dibujo van debajo, partidos a su
    /// ancho** (11-dic-2026, el icono de «Tomar»: salian en columnas de una
    /// letra), la fila crece lo que pidan, y en ninguna fila de ejemplo
    /// queda un texto sin sitio, del panel mas estrecho al mas ancho.
    #[test]
    fn ningun_texto_se_queda_sin_ancho_y_las_tarjetas_crecen() {
        let nombres = [
            "Ladrón con cizalla",
            "Cirujano con bisturí",
            "Estudiante con libro y tijeras",
        ];
        let tomar = Fila {
            etiqueta: "Icono de «Tomar»".into(),
            ..fila(
                "Icono de «Tomar»",
                Control::Tarjetas {
                    opciones: nombres
                        .iter()
                        .map(|n| Tarjeta {
                            titulo: (*n).into(),
                            detalle: String::new(),
                        })
                        .collect(),
                    elegida: 0,
                },
            )
        };
        let motor = fila(
            "Quien contesta",
            Control::Tarjetas {
                opciones: vec![
                    Tarjeta {
                        titulo: "Claude".into(),
                        detalle: "De Anthropic. Escribe y razona con cuidado.".into(),
                    },
                    Tarjeta {
                        titulo: "DeepSeek".into(),
                        detalle: "Barato y rapido para lo de todos los dias.".into(),
                    },
                ],
                elegida: 1,
            },
        );
        for ancho in [300.0f32, 360.0, 480.0, 650.0, 860.0] {
            let r = Recta {
                x: 0.0,
                y: 0.0,
                ancho,
                alto: FILA_ALTO,
            };
            let mut todas = filas();
            todas.push(tomar.clone());
            todas.push(motor.clone());
            for (i, f) in todas.iter_mut().enumerate() {
                let imagen = if i == todas_len_tomar() {
                    ImagenDeTarjeta::Dibujo
                } else {
                    ImagenDeTarjeta::Logo
                };
                if matches!(f.control, Control::Tarjetas { .. }) {
                    f.alto_de_textos = alto_de_tarjetas(f, r, imagen, &medir_a_ojo);
                }
            }
            for (i, f) in todas.iter().enumerate() {
                let imagen = if i == todas_len_tomar() {
                    ImagenDeTarjeta::Dibujo
                } else {
                    ImagenDeTarjeta::Logo
                };
                let fr = Recta {
                    alto: f.alto_en(ancho),
                    ..r
                };
                for h in huecos_de_texto(f, fr, imagen, &medir_a_ojo) {
                    let natural = medir_a_ojo(&h.texto, h.tam, f32::INFINITY).0;
                    assert!(
                        !h.sin_sitio(natural),
                        "a {ancho}: «{}» en {:?} (mide {natural})",
                        h.texto,
                        h.caja
                    );
                    // Y todo lo de dentro, dentro de su fila.
                    assert!(
                        h.caja.y + h.caja.alto <= fr.y + fr.alto + 0.5 || !h.partido,
                        "a {ancho}: «{}» se sale de su fila",
                        h.texto
                    );
                }
            }
            // Las del dibujo: el nombre debajo del dibujo, a todo lo ancho
            // de la tarjeta, y la tarjeta crece lo que el.
            let t = &todas[todas_len_tomar()];
            let fr = Recta {
                alto: t.alto_en(ancho),
                ..r
            };
            for (parte, caja) in partes_de_fila(t, fr) {
                let Parte::Elegir(k) = parte else { continue };
                let p = piezas_de_tarjeta(
                    caja,
                    ImagenDeTarjeta::Dibujo,
                    |w| medir_a_ojo(nombres[k], TARJETA_TAM_NOMBRE, w),
                    |_| (0.0, 0.0),
                );
                assert!(p.titulo.y >= p.imagen.y + p.imagen.alto, "debajo");
                assert_eq!(p.titulo.ancho, caja.ancho - 2.0 * TARJETA_RELLENO);
                assert!(p.alto <= caja.alto + 0.5, "{} > {}", p.alto, caja.alto);
            }
        }
    }

    /// El indice de la fila del dibujo de «Tomar» en la prueba de arriba.
    fn todas_len_tomar() -> usize {
        filas().len()
    }
}
