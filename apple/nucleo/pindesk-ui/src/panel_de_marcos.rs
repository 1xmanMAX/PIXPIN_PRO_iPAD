//! **La barra lateral de los marcos** (12-dic-2026, el dueno: «cuando pongo
//! un frame, se crea una barra lateral en la que se muestran los frames, como
//! imagenes o el mismo documento PDF, como en un contenedor, del que puedo
//! jalar y arrastrar facilmente»), como logica pura: donde va cada miniatura,
//! que hay bajo el raton y que pide cada gesto.
//!
//! Es la ventanita de los marcos del movil (Android 95fa49ba,
//! [`crate::lista_de_marcos`]) en grande y al lado: en cuanto el documento
//! tiene **al menos un marco** sale, pegada a un lado de la ventana, una
//! columna con **la miniatura de cada marco** (lo que recorta, pintado) y su
//! numero:
//!
//! - **un clic** en una miniatura va a ese marco;
//! - **pulsar y arrastrar dentro** la cambia de sitio (el numero es el sitio,
//!   y el orden es el de imprimir y exportar, el del `marcos.json` de
//!   siempre);
//! - **arrastrar fuera de la ventana** la suelta en otra aplicacion (el
//!   Explorador, un chat, el correo) como imagen o como PDF: eso lo hace el
//!   visor con el arrastre de Windows; aqui solo se dice cuando
//!   ([`Pedido::Sacar`]);
//! - **la cabecera** lleva el boton de plegarla; plegada queda una pestana
//!   con el numero de marcos que la vuelve a abrir.
//!
//! Todo en pixeles de la VENTANA (0,0 en su esquina, `y` hacia abajo), con
//! `e` los pixeles por pixel logico. Tambien lo puro de **pintar el recorte**
//! de un marco que cae en varias hojas ([`piezas`], [`componer`]).

pub use crate::lista_de_marcos::{Caja, UMBRAL_DE_ARRASTRE, mover, orden_al_arrastrar};

/// El ancho de la barra desplegada, en pixeles logicos.
pub const ANCHO: f32 = 176.0;
/// La pestana de la barra plegada.
pub const ANCHO_PLEGADO: f32 = 30.0;
pub const ALTO_PLEGADO: f32 = 64.0;
/// Lo que queda libre entre la barra y el borde de la ventana.
pub const MARGEN: f32 = 10.0;
/// Lo que se deja libre arriba (la pastilla del nombre) y abajo (las barras
/// de abajo del visor).
pub const ARRIBA: f32 = 60.0;
pub const ABAJO: f32 = 76.0;
/// La cabecera: «Marcos · n» y el boton de plegar.
pub const CABECERA: f32 = 34.0;
/// El relleno de los lados y entre miniaturas.
pub const RELLENO: f32 = 10.0;
pub const HUECO: f32 = 10.0;
/// Lo mas baja y lo mas alta que se hace una miniatura (un marco muy ancho o
/// muy alto no se queda en una raya ni se come la barra).
pub const ALTO_MINIMO: f32 = 44.0;
pub const ALTO_MAXIMO: f32 = 200.0;
/// Pixeles por muesca de la rueda.
pub const PASO_DE_RUEDA: f32 = 48.0;
/// **Con la bandeja temporal** (`pindesk_bandeja`, 12-dic-2026): la ficha
/// de «este archivo», el rotulo de cada seccion, cada fila de la bandeja y
/// el hueco de «suelta aqui» cuando esta vacia.
pub const ALTO_ARCHIVO: f32 = 44.0;
pub const ALTO_ROTULO: f32 = 24.0;
pub const ALTO_FILA: f32 = 50.0;
pub const HUECO_FILA: f32 = 4.0;
pub const ALTO_VACIA: f32 = 70.0;

/// A que lado de la ventana va la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lado {
    #[default]
    Derecha,
    Izquierda,
}

/// Que hay bajo el raton en la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    /// El boton de plegarla (en la cabecera).
    Plegar,
    /// La pestana de la barra plegada: abrirla.
    Desplegar,
    /// La miniatura del marco `i` (su sitio en la lista).
    Tarjeta(usize),
    /// El resto de la barra (la cabecera, los huecos): suyo, sin hacer nada.
    Fondo,
    /// La ficha de «este archivo» (con la bandeja): se arrastra el original.
    Archivo,
    /// La fila `k` de la bandeja (en el orden en que se ve).
    Fila(usize),
    /// El boton de la cabecera que abre la bandeja aparte, en su ventana.
    Aparte,
}

/// **Donde va cada cosa** de la barra con sus marcos.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Geometria {
    /// Toda la barra (o la pestana, plegada).
    pub panel: Caja,
    pub plegada: bool,
    /// La cabecera y su boton de plegar (vacios, plegada).
    pub cabecera: Caja,
    pub plegar: Caja,
    /// Donde se ven las miniaturas (lo que se recorta al pintar).
    pub contenido: Caja,
    /// La miniatura de cada sitio, ya desplazada (`tarjetas[k]` es el sitio
    /// `k`, de arriba abajo). Plegada, ninguna.
    pub tarjetas: Vec<Caja>,
    /// Lo que mide todo lo de dentro, para desplazar.
    pub alto_total: f32,
    /// **Con la bandeja** (si no, todo vacio): el boton de abrirla aparte,
    /// la ficha de «este archivo», los rotulos de los marcos (solo si hay)
    /// y de la bandeja, sus filas y, vacia, el hueco de soltar.
    pub aparte: Caja,
    pub archivo: Option<Caja>,
    pub rotulo_marcos: Option<Caja>,
    pub rotulo_bandeja: Option<Caja>,
    pub filas: Vec<Caja>,
    pub vacia: Option<Caja>,
}

/// El alto de una miniatura de `ancho` para un marco de `proporcion` (alto
/// entre ancho), entre [`ALTO_MINIMO`] y [`ALTO_MAXIMO`] (logicos, por `e`).
pub fn alto_de_miniatura(ancho: f32, proporcion: f32, e: f32) -> f32 {
    let p = if proporcion.is_finite() && proporcion > 0.0 {
        proporcion
    } else {
        1.0
    };
    (ancho * p).clamp(ALTO_MINIMO * e, ALTO_MAXIMO * e)
}

impl Geometria {
    /// **Coloca la barra** en una ventana de `ancho` x `alto` con los marcos
    /// de `proporciones` (alto entre ancho de cada uno, en el orden de los
    /// sitios), desplazada `desplazado` px hacia abajo. Sin marcos, `None`:
    /// la barra no sale.
    pub fn colocar(
        lado: Lado,
        ventana: (f32, f32),
        e: f32,
        plegada: bool,
        proporciones: &[f32],
        desplazado: f32,
    ) -> Option<Geometria> {
        Self::colocar_con(lado, ventana, e, plegada, proporciones, desplazado, None)
    }

    /// **Coloca la barra con la bandeja temporal** de `bandeja` filas
    /// (`None`: solo los marcos, como [`Geometria::colocar`]). Con la
    /// bandeja, la barra sale aunque no haya marcos: arriba «este archivo»,
    /// luego los marcos (con su rotulo, si los hay) y debajo la bandeja,
    /// todo en la misma columna que se desplaza.
    pub fn colocar_con(
        lado: Lado,
        (ancho, alto): (f32, f32),
        e: f32,
        plegada: bool,
        proporciones: &[f32],
        desplazado: f32,
        bandeja: Option<usize>,
    ) -> Option<Geometria> {
        if proporciones.is_empty() && bandeja.is_none() {
            return None;
        }
        let margen = MARGEN * e;
        if plegada {
            let (w, h) = (ANCHO_PLEGADO * e, ALTO_PLEGADO * e);
            let x = match lado {
                Lado::Derecha => ancho - margen - w,
                Lado::Izquierda => margen,
            };
            let y = ((alto - h) / 2.0).max(0.0);
            return Some(Geometria {
                panel: Caja {
                    x,
                    y,
                    ancho: w,
                    alto: h,
                },
                plegada: true,
                ..Geometria::default()
            });
        }
        // En una ventana estrecha, como mucho un tercio de ella.
        let w = (ANCHO * e).min((ancho / 3.0).max(ANCHO_PLEGADO * e * 2.0));
        let x = match lado {
            Lado::Derecha => ancho - margen - w,
            Lado::Izquierda => margen,
        };
        let arriba = (ARRIBA * e).min(alto * 0.2);
        let abajo = (ABAJO * e).min(alto * 0.2);
        let relleno = RELLENO * e;
        let hueco = HUECO * e;
        let interior = (w - 2.0 * relleno).max(1.0);
        let altos: Vec<f32> = proporciones
            .iter()
            .map(|p| alto_de_miniatura(interior, *p, e))
            .collect();
        // Lo de dentro, de arriba abajo, sin desplazar (desde 0).
        let mut y = relleno;
        let mut archivo = None;
        let mut rotulo_marcos = None;
        let mut rotulo_bandeja = None;
        let mut filas = Vec::new();
        let mut vacia = None;
        let caja = |y: f32, h: f32| Caja {
            x: x + relleno,
            y,
            ancho: interior,
            alto: h,
        };
        if bandeja.is_some() {
            archivo = Some(caja(y, ALTO_ARCHIVO * e));
            y += ALTO_ARCHIVO * e + hueco;
            if !altos.is_empty() {
                rotulo_marcos = Some(caja(y, ALTO_ROTULO * e));
                y += ALTO_ROTULO * e;
            }
        }
        let mut tarjetas: Vec<Caja> = Vec::with_capacity(altos.len());
        for h in &altos {
            tarjetas.push(caja(y, *h));
            y += h + hueco;
        }
        if let Some(n) = bandeja {
            rotulo_bandeja = Some(caja(y, ALTO_ROTULO * e));
            y += ALTO_ROTULO * e;
            if n == 0 {
                vacia = Some(caja(y, ALTO_VACIA * e));
                y += ALTO_VACIA * e + hueco;
            } else {
                for _ in 0..n {
                    filas.push(caja(y, ALTO_FILA * e));
                    y += (ALTO_FILA + HUECO_FILA) * e;
                }
                y += hueco - HUECO_FILA * e;
            }
        }
        // El ultimo hueco sobra: en su lugar, el relleno de abajo.
        let alto_total = y - hueco + relleno;
        let cabecera_alto = CABECERA * e;
        let disponible = (alto - arriba - abajo).max(cabecera_alto + 40.0 * e);
        let panel_alto = (cabecera_alto + alto_total).min(disponible);
        let panel = Caja {
            x,
            y: arriba,
            ancho: w,
            alto: panel_alto,
        };
        let cabecera = Caja {
            x,
            y: arriba,
            ancho: w,
            alto: cabecera_alto,
        };
        let lado_boton = 26.0 * e;
        let plegar = Caja {
            x: x + w - lado_boton - 4.0 * e,
            y: arriba + (cabecera_alto - lado_boton) / 2.0,
            ancho: lado_boton,
            alto: lado_boton,
        };
        let aparte = if bandeja.is_some() {
            Caja {
                x: plegar.x - lado_boton - 2.0 * e,
                ..plegar
            }
        } else {
            Caja::default()
        };
        let contenido = Caja {
            x,
            y: arriba + cabecera_alto,
            ancho: w,
            alto: panel_alto - cabecera_alto,
        };
        let desplazado = desplazado.clamp(0.0, (alto_total - contenido.alto).max(0.0));
        let dy = contenido.y - desplazado;
        let bajar = |c: Caja| Caja { y: c.y + dy, ..c };
        Some(Geometria {
            panel,
            plegada: false,
            cabecera,
            plegar,
            contenido,
            tarjetas: tarjetas.into_iter().map(bajar).collect(),
            alto_total,
            aparte,
            archivo: archivo.map(bajar),
            rotulo_marcos: rotulo_marcos.map(bajar),
            rotulo_bandeja: rotulo_bandeja.map(bajar),
            filas: filas.into_iter().map(bajar).collect(),
            vacia: vacia.map(bajar),
        })
    }

    /// **La seccion de la bandeja** (su rotulo, sus filas o el hueco de
    /// soltar), recortada a lo que se ve: donde un marco arrastrado se
    /// guarda en vez de ordenarse.
    pub fn zona_de_la_bandeja(&self) -> Option<Caja> {
        let r = self.rotulo_bandeja?;
        let abajo = self
            .vacia
            .or(self.filas.last().copied())
            .map_or(r.abajo(), |c| c.abajo());
        let y0 = r.y.max(self.contenido.y);
        let y1 = abajo.min(self.contenido.abajo());
        (y1 > y0).then_some(Caja {
            x: self.contenido.x,
            y: y0,
            ancho: self.contenido.ancho,
            alto: y1 - y0,
        })
    }

    /// Lo mas que se puede desplazar.
    pub fn desplazado_maximo(&self) -> f32 {
        (self.alto_total - self.contenido.alto).max(0.0)
    }

    /// Que hay en `q`; `None`: fuera de la barra (es del documento).
    pub fn zona(&self, q: (f32, f32)) -> Option<Zona> {
        if !self.panel.contiene(q) {
            return None;
        }
        if self.plegada {
            return Some(Zona::Desplegar);
        }
        if self.plegar.contiene(q) {
            return Some(Zona::Plegar);
        }
        if self.aparte.contiene(q) {
            return Some(Zona::Aparte);
        }
        if self.contenido.contiene(q) {
            if let Some(i) = self.tarjetas.iter().position(|c| c.contiene(q)) {
                return Some(Zona::Tarjeta(i));
            }
            if self.archivo.is_some_and(|c| c.contiene(q)) {
                return Some(Zona::Archivo);
            }
            if let Some(k) = self.filas.iter().position(|c| c.contiene(q)) {
                return Some(Zona::Fila(k));
            }
        }
        Some(Zona::Fondo)
    }
}

/// **Donde caeria la miniatura `de` arrastrada `dy` px**: el numero de las
/// demas cuyo centro queda por encima del suyo (las miniaturas miden cada
/// una lo suyo, asi que no vale contar filas). Fuera de rango, `de`.
pub fn sitio_al_arrastrar(tarjetas: &[Caja], de: usize, dy: f32) -> usize {
    let Some(c) = tarjetas.get(de) else {
        return de;
    };
    let centro = c.y + c.alto / 2.0 + dy;
    tarjetas
        .iter()
        .enumerate()
        .filter(|(j, t)| *j != de && t.y + t.alto / 2.0 < centro)
        .count()
}

/// Lo que pide un gesto en la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    Nada,
    /// Ir al marco `i`.
    Ir(usize),
    /// Llevar el marco `de` al sitio `a` (guardar: es el orden de imprimir).
    Mover {
        de: usize,
        a: usize,
    },
    /// El raton salio de la ventana arrastrando el marco `i`: soltarlo en
    /// otra aplicacion (el arrastre de Windows, que es modal).
    Sacar(usize),
    Plegar,
    Desplegar,
    /// Arrastrando «este archivo» (pasado el umbral): sacar el original con
    /// el arrastre de Windows.
    SacarArchivo,
    /// Arrastrando la fila `k` de la bandeja: sacarla.
    SacarFila(usize),
    /// Un clic en la fila `k`: el visor decide (13-dic-2026: copiarla, o
    /// elegirla con Ctrl o Mayus, y con el segundo clic abrirla como pin;
    /// `crate::lista_de_la_bandeja::Seleccion`).
    ClicFila(usize),
    /// Abrir la bandeja aparte.
    Aparte,
    /// El marco `i` arrastrado y soltado en la seccion de la bandeja:
    /// guardarlo alli (no se ordena).
    GuardarMarco(usize),
}

/// El gesto en marcha: la miniatura pulsada, donde y por donde va.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gesto {
    zona: Zona,
    desde: (f32, f32),
    ahora: (f32, f32),
    arrastrando: bool,
}

/// **La barra de un visor**: plegada o no, lo desplazada y el gesto en
/// marcha.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub lado: Lado,
    pub plegada: bool,
    pub desplazado: f32,
    /// Las filas de la bandeja temporal que lleva la barra (`None`: sin
    /// bandeja, solo los marcos). Lo pone el visor antes de cada gesto.
    pub bandeja: Option<usize>,
    gesto: Option<Gesto>,
    /// Donde caeria lo arrastrado (`(de, a)`), apuntado al mover.
    destino: Option<(usize, usize)>,
}

impl Panel {
    /// La geometria con los marcos de `proporciones` (en su orden de la
    /// lista; mientras se arrastra, las miniaturas se ven ya en el orden que
    /// quedaria: ver [`Panel::orden`]).
    pub fn geometria(
        &self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
    ) -> Option<Geometria> {
        let orden = self.orden(proporciones.len());
        let en_orden: Vec<f32> = orden.iter().map(|i| proporciones[*i]).collect();
        Geometria::colocar_con(
            self.lado,
            ventana,
            e,
            self.plegada,
            &en_orden,
            self.desplazado,
            self.bandeja,
        )
    }

    /// La geometria sin reordenar (la de antes de empezar a arrastrar): con
    /// ella se calcula donde caeria lo arrastrado.
    fn base(&self, ventana: (f32, f32), e: f32, proporciones: &[f32]) -> Option<Geometria> {
        Geometria::colocar_con(
            self.lado,
            ventana,
            e,
            self.plegada,
            proporciones,
            self.desplazado,
            self.bandeja,
        )
    }

    /// Si hay un gesto de la barra en marcha (mover y soltar son suyos).
    pub fn pulsada(&self) -> bool {
        self.gesto.is_some()
    }

    /// El arrastre dentro de la barra: `(de, a, dy)`, el marco que se
    /// arrastra, el sitio donde caeria y cuanto se movio en vertical.
    pub fn arrastre(
        &self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
    ) -> Option<(usize, usize, f32)> {
        let g = self.gesto?;
        let Zona::Tarjeta(de) = g.zona else {
            return None;
        };
        if !g.arrastrando {
            return None;
        }
        let dy = g.ahora.1 - g.desde.1;
        let base = self.base(ventana, e, proporciones)?;
        Some((de, sitio_al_arrastrar(&base.tarjetas, de, dy), dy))
    }

    /// El marco que va en cada sitio ahora mismo (con el arrastre en marcha,
    /// el orden que quedaria al soltar).
    pub fn orden(&self, cuantos: usize) -> Vec<usize> {
        // Sin las medidas no se sabe el destino: lo apunta `mover`.
        orden_al_arrastrar(
            cuantos,
            self.destino.filter(|(de, a)| *de < cuantos && *a < cuantos),
        )
    }

    /// Pulsar en `q`: `true` si es de la barra (y se queda con el gesto
    /// hasta soltar).
    pub fn pulsar(
        &mut self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
        q: (f32, f32),
    ) -> bool {
        let Some(g) = self.geometria(ventana, e, proporciones) else {
            return false;
        };
        let Some(zona) = g.zona(q) else {
            return false;
        };
        self.gesto = Some(Gesto {
            zona,
            desde: q,
            ahora: q,
            arrastrando: false,
        });
        self.destino = None;
        true
    }

    /// Mover con el boton pulsado. Si arrastrando una miniatura el raton
    /// sale de la ventana, el gesto acaba aqui y pide [`Pedido::Sacar`];
    /// si no, [`Pedido::Nada`] (repintar).
    pub fn mover(
        &mut self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
        q: (f32, f32),
    ) -> Pedido {
        let Some(mut g) = self.gesto else {
            return Pedido::Nada;
        };
        g.ahora = q;
        // «Este archivo» y las filas de la bandeja no se ordenan: en cuanto
        // pasan el umbral salen con el arrastre de Windows (como la Salida).
        if matches!(g.zona, Zona::Archivo | Zona::Fila(_)) {
            let (dx, dy) = (q.0 - g.desde.0, q.1 - g.desde.1);
            if (dx * dx + dy * dy).sqrt() > UMBRAL_DE_ARRASTRE * e {
                self.cancelar();
                return match g.zona {
                    Zona::Fila(k) => Pedido::SacarFila(k),
                    _ => Pedido::SacarArchivo,
                };
            }
            self.gesto = Some(g);
            return Pedido::Nada;
        }
        let Zona::Tarjeta(i) = g.zona else {
            self.gesto = Some(g);
            return Pedido::Nada;
        };
        if !g.arrastrando {
            let (dx, dy) = (q.0 - g.desde.0, q.1 - g.desde.1);
            g.arrastrando = (dx * dx + dy * dy).sqrt() > UMBRAL_DE_ARRASTRE * e;
        }
        self.gesto = Some(g);
        if g.arrastrando && fuera_de_la_ventana(ventana, q) {
            self.cancelar();
            return Pedido::Sacar(i);
        }
        let destino = self
            .arrastre(ventana, e, proporciones)
            .map(|(de, a, _)| (de, a));
        self.destino = destino;
        Pedido::Nada
    }

    /// Soltar: lo que pide el gesto.
    pub fn soltar(
        &mut self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
        q: (f32, f32),
    ) -> Pedido {
        let Some(g) = self.gesto else {
            return Pedido::Nada;
        };
        let arrastre = self.arrastre(ventana, e, proporciones);
        let geo = self.geometria(ventana, e, proporciones);
        self.cancelar();
        let en_la_bandeja = geo
            .as_ref()
            .and_then(Geometria::zona_de_la_bandeja)
            .is_some_and(|c| c.contiene(q));
        let encima = geo.and_then(|g| g.zona(q));
        match g.zona {
            Zona::Tarjeta(de) if g.arrastrando && en_la_bandeja => Pedido::GuardarMarco(de),
            Zona::Tarjeta(de) if g.arrastrando => match arrastre {
                Some((_, a, _)) if a != de => Pedido::Mover { de, a },
                _ => Pedido::Nada,
            },
            Zona::Tarjeta(i) if encima == Some(Zona::Tarjeta(i)) => Pedido::Ir(i),
            Zona::Plegar if encima == Some(Zona::Plegar) => {
                self.plegada = true;
                Pedido::Plegar
            }
            Zona::Desplegar if encima == Some(Zona::Desplegar) => {
                self.plegada = false;
                Pedido::Desplegar
            }
            Zona::Fila(k) if encima == Some(Zona::Fila(k)) => Pedido::ClicFila(k),
            Zona::Aparte if encima == Some(Zona::Aparte) => Pedido::Aparte,
            _ => Pedido::Nada,
        }
    }

    /// Sin gesto (salir del arrastre, perder el raton).
    pub fn cancelar(&mut self) {
        self.gesto = None;
        self.destino = None;
    }

    /// La rueda en `q` (`muescas` positivas, hacia arriba): `true` si es de
    /// la barra (se desplace o no).
    pub fn rueda(
        &mut self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
        q: (f32, f32),
        muescas: f32,
    ) -> bool {
        let Some(g) = self.geometria(ventana, e, proporciones) else {
            return false;
        };
        if g.zona(q).is_none() {
            return false;
        }
        self.desplazado =
            (self.desplazado - muescas * PASO_DE_RUEDA * e).clamp(0.0, g.desplazado_maximo());
        true
    }

    /// La miniatura que se arrastra, pintada bajo el raton: el marco y su
    /// caja en la ventana.
    pub fn arrastrada(
        &self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
    ) -> Option<(usize, Caja)> {
        let (de, _, dy) = self.arrastre(ventana, e, proporciones)?;
        let base = self.base(ventana, e, proporciones)?;
        let c = *base.tarjetas.get(de)?;
        Some((de, Caja { y: c.y + dy, ..c }))
    }

    /// Si se esta arrastrando un marco por encima de la seccion de la
    /// bandeja (para resaltarla: soltarlo ahi lo guarda).
    pub fn marco_sobre_la_bandeja(
        &self,
        ventana: (f32, f32),
        e: f32,
        proporciones: &[f32],
    ) -> bool {
        let Some(g) = self.gesto else {
            return false;
        };
        matches!(g.zona, Zona::Tarjeta(_))
            && g.arrastrando
            && self
                .base(ventana, e, proporciones)
                .and_then(|b| b.zona_de_la_bandeja())
                .is_some_and(|c| c.contiene(g.ahora))
    }

    /// La zona pulsada, si hay gesto (para pintarla apretada).
    pub fn zona_pulsada(&self) -> Option<Zona> {
        self.gesto.map(|g| g.zona)
    }
}

/// Si `q` cae fuera de una ventana de `ventana` (ancho y alto).
pub fn fuera_de_la_ventana(ventana: (f32, f32), q: (f32, f32)) -> bool {
    q.0 < 0.0 || q.1 < 0.0 || q.0 >= ventana.0 || q.1 >= ventana.1
}

// ---------------------------------------------------------------------------
// El recorte de un marco, pintado

/// Un trozo de hoja de lo que recorta un marco: la hoja, la parte de ella en
/// fracciones (x, y, ancho, alto, de 0 a 1) y donde va en la imagen del
/// recorte (x, y, ancho, alto en pixeles).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pieza {
    pub hoja: usize,
    pub fraccion: [f32; 4],
    pub destino: [u32; 4],
}

/// **Las medidas de la imagen de un recorte** de `ancho` x `alto` (en lo que
/// sea) con su lado mayor de `lado` pixeles. Nunca cero.
pub fn medidas_del_recorte(ancho: f64, alto: f64, lado: u32) -> (u32, u32) {
    let (a, h) = (ancho.max(1e-9), alto.max(1e-9));
    let k = lado.max(1) as f64 / a.max(h);
    (
        ((a * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    )
}

/// **Que hojas pinta un marco** de `caja` (`[x0, y0, x1, y1]` en unidades del
/// documento: `x` sobre una hoja de `ancho_hoja`, `y` de todas las hojas
/// seguidas, la hoja `i` desde `arriba[i]` y de `altos[i]`) en una imagen de
/// `salida` pixeles: un trozo por hoja que toca, recortado a la hoja. Lo de
/// fuera de las hojas (los huecos entre ellas, los margenes) no lleva pieza.
pub fn piezas(
    caja: [f64; 4],
    ancho_hoja: f32,
    arriba: &[f32],
    altos: &[f32],
    salida: (u32, u32),
) -> Vec<Pieza> {
    let (cw, ch) = (caja[2] - caja[0], caja[3] - caja[1]);
    if !(cw > 0.0 && ch > 0.0) || ancho_hoja <= 0.0 {
        return Vec::new();
    }
    let (sx, sy) = (salida.0 as f64 / cw, salida.1 as f64 / ch);
    let x0 = caja[0].max(0.0);
    let x1 = caja[2].min(ancho_hoja as f64);
    if x1 <= x0 {
        return Vec::new();
    }
    let mut v = Vec::new();
    for (i, (a, h)) in arriba.iter().zip(altos).enumerate() {
        let (a, h) = (*a as f64, *h as f64);
        if h <= 0.0 {
            continue;
        }
        let y0 = caja[1].max(a);
        let y1 = caja[3].min(a + h);
        if y1 <= y0 {
            continue;
        }
        let dx = ((x0 - caja[0]) * sx).round();
        let dy = ((y0 - caja[1]) * sy).round();
        let dw = ((x1 - caja[0]) * sx).round() - dx;
        let dh = ((y1 - caja[1]) * sy).round() - dy;
        if dw < 1.0 || dh < 1.0 {
            continue;
        }
        v.push(Pieza {
            hoja: i,
            fraccion: [
                (x0 / ancho_hoja as f64) as f32,
                ((y0 - a) / h) as f32,
                ((x1 - x0) / ancho_hoja as f64) as f32,
                ((y1 - y0) / h) as f32,
            ],
            destino: [dx as u32, dy as u32, dw as u32, dh as u32],
        });
    }
    v
}

/// **Junta los trozos pintados** en la imagen del recorte (RGBA, `ancho` x
/// `alto`, con `fondo` donde no hay hoja): cada trozo (`destino` y su imagen
/// RGBA de `w` x `h`) se estira a su sitio al pixel mas cercano, porque el
/// pintor da «mas o menos» lo pedido. Lo que se salga, recortado.
pub fn componer(
    ancho: u32,
    alto: u32,
    fondo: [u8; 4],
    trozos: &[([u32; 4], u32, u32, &[u8])],
) -> Vec<u8> {
    let (aw, ah) = (ancho as usize, alto as usize);
    let mut px = fondo.repeat(aw * ah);
    for (d, w, h, rgba) in trozos {
        let (w, h) = (*w as usize, *h as usize);
        if w == 0 || h == 0 || rgba.len() < w * h * 4 || d[2] == 0 || d[3] == 0 {
            continue;
        }
        let (dx, dy, dw, dh) = (d[0] as usize, d[1] as usize, d[2] as usize, d[3] as usize);
        for y in 0..dh {
            let ty = dy + y;
            if ty >= ah {
                break;
            }
            let sy = (y * h / dh).min(h - 1);
            for x in 0..dw {
                let tx = dx + x;
                if tx >= aw {
                    break;
                }
                let sx = (x * w / dw).min(w - 1);
                let o = (sy * w + sx) * 4;
                let t = (ty * aw + tx) * 4;
                px[t..t + 4].copy_from_slice(&rgba[o..o + 4]);
            }
        }
    }
    px
}

/// **Una clave para la miniatura de un marco**: cambia si cambia su caja o
/// su parte, no si cambia de sitio en la lista (al ordenar no se repinta).
pub fn clave(caja: [f64; 4], parte: u32) -> u64 {
    // FNV-1a sobre los bits: estable entre ejecuciones (no como el hash de
    // la biblioteca), y sin dependencias.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mezclar = |b: u64| {
        for k in 0..8 {
            h ^= (b >> (k * 8)) & 0xff;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for c in caja {
        mezclar(c.to_bits());
    }
    mezclar(parte as u64);
    h
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const V: (f32, f32) = (1000.0, 800.0);

    #[test]
    fn sin_marcos_no_hay_barra_y_con_uno_si() {
        assert!(Geometria::colocar(Lado::Derecha, V, 1.0, false, &[], 0.0).is_none());
        let g = Geometria::colocar(Lado::Derecha, V, 1.0, false, &[0.5], 0.0).unwrap();
        assert_eq!(g.tarjetas.len(), 1);
        // Pegada a la derecha, con su margen.
        assert!((g.panel.derecha() - (1000.0 - MARGEN)).abs() < 0.01);
        let i = Geometria::colocar(Lado::Izquierda, V, 1.0, false, &[0.5], 0.0).unwrap();
        assert!((i.panel.x - MARGEN).abs() < 0.01);
    }

    #[test]
    fn la_miniatura_lleva_la_forma_del_marco_entre_un_minimo_y_un_maximo() {
        let g = Geometria::colocar(Lado::Derecha, V, 1.0, false, &[0.5, 0.01, 10.0], 0.0).unwrap();
        let ancho = ANCHO - 2.0 * RELLENO;
        assert!((g.tarjetas[0].alto - ancho * 0.5).abs() < 0.01);
        assert!((g.tarjetas[1].alto - ALTO_MINIMO).abs() < 0.01);
        assert!((g.tarjetas[2].alto - ALTO_MAXIMO).abs() < 0.01);
        // Una debajo de otra, con su hueco.
        assert!((g.tarjetas[1].y - (g.tarjetas[0].abajo() + HUECO)).abs() < 0.01);
        // Con escala, todo al doble; en una ventana estrecha, un tercio.
        let g2 =
            Geometria::colocar(Lado::Derecha, (2000.0, 1600.0), 2.0, false, &[0.5], 0.0).unwrap();
        assert!((g2.panel.ancho - 2.0 * ANCHO).abs() < 0.01);
        let g3 = Geometria::colocar(Lado::Derecha, V, 2.0, false, &[0.5], 0.0).unwrap();
        assert!((g3.panel.ancho - 1000.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn plegada_queda_la_pestana_y_al_pulsarla_se_abre() {
        let mut p = Panel {
            plegada: true,
            ..Panel::default()
        };
        let g = p.geometria(V, 1.0, &[1.0]).unwrap();
        assert!(g.tarjetas.is_empty());
        assert!((g.panel.ancho - ANCHO_PLEGADO).abs() < 0.01);
        let c = (g.panel.x + 5.0, g.panel.y + 5.0);
        assert_eq!(g.zona(c), Some(Zona::Desplegar));
        assert!(p.pulsar(V, 1.0, &[1.0], c));
        assert_eq!(p.soltar(V, 1.0, &[1.0], c), Pedido::Desplegar);
        assert!(!p.plegada);
        // Y el boton de la cabecera la vuelve a plegar.
        let g = p.geometria(V, 1.0, &[1.0]).unwrap();
        let b = (g.plegar.x + 3.0, g.plegar.y + 3.0);
        assert!(p.pulsar(V, 1.0, &[1.0], b));
        assert_eq!(p.soltar(V, 1.0, &[1.0], b), Pedido::Plegar);
        assert!(p.plegada);
    }

    #[test]
    fn un_clic_en_la_miniatura_va_al_marco_y_fuera_no_es_suyo() {
        let mut p = Panel::default();
        let pr = [0.5, 0.5, 0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let c = g.tarjetas[1];
        let q = (c.x + 10.0, c.y + 10.0);
        assert!(p.pulsar(V, 1.0, &pr, q));
        assert_eq!(p.mover(V, 1.0, &pr, (q.0 + 1.0, q.1 + 1.0)), Pedido::Nada);
        assert_eq!(p.soltar(V, 1.0, &pr, (q.0 + 1.0, q.1 + 1.0)), Pedido::Ir(1));
        assert!(!p.pulsada());
        // En el documento, no es de la barra.
        assert!(!p.pulsar(V, 1.0, &pr, (100.0, 400.0)));
        assert!(!p.pulsada());
    }

    #[test]
    fn arrastrar_dentro_la_cambia_de_sitio() {
        let mut p = Panel::default();
        let pr = [0.5, 0.5, 0.5, 0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let (c0, c2) = (g.tarjetas[0], g.tarjetas[2]);
        let q = (c0.x + 20.0, c0.y + c0.alto / 2.0);
        assert!(p.pulsar(V, 1.0, &pr, q));
        // A la altura de la tercera, un poco por debajo de su centro.
        let dy = c2.y + c2.alto / 2.0 + 5.0 - q.1;
        p.mover(V, 1.0, &pr, (q.0, q.1 + dy));
        assert_eq!(
            p.arrastre(V, 1.0, &pr).map(|(d, a, _)| (d, a)),
            Some((0, 2))
        );
        // Mientras, ya se ven en el orden que quedaria.
        assert_eq!(p.orden(4), vec![1, 2, 0, 3]);
        let (i, caja) = p.arrastrada(V, 1.0, &pr).unwrap();
        assert_eq!(i, 0);
        assert!((caja.y - (c0.y + dy)).abs() < 0.01);
        assert_eq!(
            p.soltar(V, 1.0, &pr, (q.0, q.1 + dy)),
            Pedido::Mover { de: 0, a: 2 }
        );
        assert_eq!(p.orden(4), vec![0, 1, 2, 3]);
    }

    #[test]
    fn arrastrar_y_volver_al_mismo_sitio_no_cambia_nada_ni_va() {
        let mut p = Panel::default();
        let pr = [0.5, 0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let c = g.tarjetas[0];
        let q = (c.x + 20.0, c.y + 20.0);
        p.pulsar(V, 1.0, &pr, q);
        p.mover(V, 1.0, &pr, (q.0 - 30.0, q.1));
        assert_eq!(p.soltar(V, 1.0, &pr, q), Pedido::Nada);
    }

    #[test]
    fn arrastrar_fuera_de_la_ventana_la_saca() {
        let mut p = Panel::default();
        let pr = [0.5, 0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let c = g.tarjetas[1];
        let q = (c.x + 20.0, c.y + 20.0);
        p.pulsar(V, 1.0, &pr, q);
        // Dentro de la ventana, aun no.
        assert_eq!(p.mover(V, 1.0, &pr, (q.0 + 15.0, q.1)), Pedido::Nada);
        // Por la derecha (la barra esta pegada a ese borde): fuera.
        assert_eq!(p.mover(V, 1.0, &pr, (V.0 + 3.0, q.1)), Pedido::Sacar(1));
        assert!(!p.pulsada(), "el gesto acaba: lo lleva Windows");
        // Sin pasar el umbral no se saca (un clic que se va de la ventana
        // de golpe no cuenta).
        let mut p = Panel::default();
        p.pulsar(V, 1.0, &pr, q);
        assert_eq!(p.mover(V, 1.0, &pr, (q.0 + 1.0, q.1)), Pedido::Nada);
        assert!(fuera_de_la_ventana(V, (-1.0, 10.0)));
        assert!(fuera_de_la_ventana(V, (10.0, 800.0)));
        assert!(!fuera_de_la_ventana(V, (0.0, 0.0)));
    }

    #[test]
    fn la_rueda_desplaza_dentro_de_lo_que_hay() {
        let mut p = Panel::default();
        let pr = [1.0; 12];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let max = g.desplazado_maximo();
        assert!(max > 0.0, "doce miniaturas no caben");
        let q = (g.contenido.x + 5.0, g.contenido.y + 5.0);
        assert!(p.rueda(V, 1.0, &pr, q, -1.0));
        assert!((p.desplazado - PASO_DE_RUEDA).abs() < 0.01);
        p.rueda(V, 1.0, &pr, q, -1000.0);
        assert!((p.desplazado - max).abs() < 0.01);
        p.rueda(V, 1.0, &pr, q, 1000.0);
        assert_eq!(p.desplazado, 0.0);
        // Fuera de la barra la rueda es del documento.
        assert!(!p.rueda(V, 1.0, &pr, (50.0, 50.0), -1.0));
    }

    #[test]
    fn sitio_entre_miniaturas_de_distinto_alto() {
        let t = [
            Caja {
                x: 0.0,
                y: 0.0,
                ancho: 10.0,
                alto: 100.0,
            },
            Caja {
                x: 0.0,
                y: 110.0,
                ancho: 10.0,
                alto: 20.0,
            },
            Caja {
                x: 0.0,
                y: 140.0,
                ancho: 10.0,
                alto: 60.0,
            },
        ];
        assert_eq!(sitio_al_arrastrar(&t, 0, 0.0), 0);
        // El centro de la primera (50) pasa del de la segunda (120).
        assert_eq!(sitio_al_arrastrar(&t, 0, 75.0), 1);
        assert_eq!(sitio_al_arrastrar(&t, 0, 500.0), 2);
        assert_eq!(sitio_al_arrastrar(&t, 2, -500.0), 0);
        assert_eq!(sitio_al_arrastrar(&t, 9, 0.0), 9);
    }

    #[test]
    fn el_recorte_de_un_marco_que_pasa_de_una_hoja_a_otra() {
        // Dos hojas de 100 x 200 con 10 de hueco entre ellas.
        let arriba = [0.0, 210.0];
        let altos = [200.0, 200.0];
        // El marco va de la mitad de abajo de la primera a la de arriba de la
        // segunda y se sale 20 por la izquierda.
        let caja = [-20.0, 100.0, 80.0, 310.0];
        let salida = medidas_del_recorte(100.0, 210.0, 420);
        assert_eq!(salida, (200, 420));
        let v = piezas(caja, 100.0, &arriba, &altos, salida);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].hoja, 0);
        assert_eq!(v[0].fraccion, [0.0, 0.5, 0.8, 0.5]);
        assert_eq!(v[0].destino, [40, 0, 160, 200]);
        assert_eq!(v[1].hoja, 1);
        assert_eq!(v[1].fraccion, [0.0, 0.0, 0.8, 0.5]);
        assert_eq!(v[1].destino, [40, 220, 160, 200]);
        // Fuera de toda hoja, nada.
        assert!(piezas([200.0, 0.0, 300.0, 50.0], 100.0, &arriba, &altos, (10, 10)).is_empty());
    }

    #[test]
    fn componer_estira_cada_trozo_a_su_sitio_sobre_el_fondo() {
        let rojo = [255u8, 0, 0, 255].repeat(4); // 2 x 2
        let px = componer(4, 2, [0, 0, 0, 0], &[([2, 0, 2, 2], 2, 2, &rojo)]);
        assert_eq!(px.len(), 4 * 2 * 4);
        assert_eq!(&px[0..4], &[0, 0, 0, 0]);
        assert_eq!(&px[8..12], &[255, 0, 0, 255]);
        // Un trozo mas grande que lo pedido se reduce; uno que se sale, se
        // recorta.
        let azul = [0u8, 0, 255, 255].repeat(16); // 4 x 4
        let px = componer(2, 2, [9, 9, 9, 9], &[([1, 1, 4, 4], 4, 4, &azul)]);
        assert_eq!(&px[0..4], &[9, 9, 9, 9]);
        assert_eq!(&px[12..16], &[0, 0, 255, 255]);
        // Uno roto (menos bytes de los que dice), fuera.
        let px = componer(1, 1, [1, 2, 3, 4], &[([0, 0, 1, 1], 5, 5, &[0u8; 4])]);
        assert_eq!(px, vec![1, 2, 3, 4]);
    }

    #[test]
    fn con_la_bandeja_sale_sin_marcos_con_el_archivo_y_sus_filas() {
        let g = Geometria::colocar_con(Lado::Derecha, V, 1.0, false, &[], 0.0, Some(2)).unwrap();
        let a = g.archivo.unwrap();
        assert!(g.tarjetas.is_empty() && g.rotulo_marcos.is_none());
        let r = g.rotulo_bandeja.unwrap();
        assert!(r.y >= a.abajo());
        assert_eq!(g.filas.len(), 2);
        assert!((g.filas[0].y - r.abajo()).abs() < 0.01);
        assert!((g.filas[1].y - (g.filas[0].abajo() + HUECO_FILA)).abs() < 0.01);
        assert!(g.vacia.is_none());
        assert!(g.aparte.ancho > 0.0 && g.aparte.derecha() <= g.plegar.x);
        // Que hay bajo el raton.
        let centro = |c: Caja| (c.x + c.ancho / 2.0, c.y + c.alto / 2.0);
        assert_eq!(g.zona(centro(a)), Some(Zona::Archivo));
        assert_eq!(g.zona(centro(g.filas[1])), Some(Zona::Fila(1)));
        assert_eq!(g.zona(centro(g.aparte)), Some(Zona::Aparte));
        // Vacia: el hueco de soltar.
        let v = Geometria::colocar_con(Lado::Derecha, V, 1.0, false, &[], 0.0, Some(0)).unwrap();
        assert!(v.filas.is_empty() && v.vacia.is_some());
        // Con marcos: su rotulo, las miniaturas y la bandeja debajo.
        let m = Geometria::colocar_con(Lado::Derecha, V, 1.0, false, &[0.5], 0.0, Some(1)).unwrap();
        let rm = m.rotulo_marcos.unwrap();
        assert!(m.tarjetas[0].y >= rm.abajo());
        assert!(m.rotulo_bandeja.unwrap().y > m.tarjetas[0].abajo());
        // Caso negativo: sin bandeja, lo de siempre (sin archivo ni filas).
        let s = Geometria::colocar(Lado::Derecha, V, 1.0, false, &[0.5], 0.0).unwrap();
        assert!(s.archivo.is_none() && s.filas.is_empty() && s.aparte.ancho == 0.0);
    }

    #[test]
    fn las_filas_y_el_archivo_salen_al_arrastrar_y_un_clic_abre_la_fila() {
        let mut p = Panel {
            bandeja: Some(3),
            ..Panel::default()
        };
        let pr = [0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let f = g.filas[2];
        let q = (f.x + 10.0, f.y + 10.0);
        assert!(p.pulsar(V, 1.0, &pr, q));
        assert_eq!(p.soltar(V, 1.0, &pr, q), Pedido::ClicFila(2));
        // Arrastrada, sale en cuanto pasa el umbral (sin salir de la
        // ventana).
        assert!(p.pulsar(V, 1.0, &pr, q));
        assert_eq!(p.mover(V, 1.0, &pr, (q.0 + 1.0, q.1)), Pedido::Nada);
        assert_eq!(
            p.mover(V, 1.0, &pr, (q.0 - 30.0, q.1)),
            Pedido::SacarFila(2)
        );
        assert!(!p.pulsada());
        let a = g.archivo.unwrap();
        let qa = (a.x + 10.0, a.y + 10.0);
        assert!(p.pulsar(V, 1.0, &pr, qa));
        assert_eq!(
            p.mover(V, 1.0, &pr, (qa.0, qa.1 + 40.0)),
            Pedido::SacarArchivo
        );
        // El boton de aparte.
        let b = (g.aparte.x + 3.0, g.aparte.y + 3.0);
        assert!(p.pulsar(V, 1.0, &pr, b));
        assert_eq!(p.soltar(V, 1.0, &pr, b), Pedido::Aparte);
        // Caso negativo: pulsar una fila y soltar en otra no abre nada.
        let otra = g.filas[0];
        assert!(p.pulsar(V, 1.0, &pr, q));
        assert_eq!(
            p.soltar(V, 1.0, &pr, (otra.x + 5.0, otra.y + 5.0)),
            Pedido::Nada
        );
    }

    #[test]
    fn un_marco_soltado_en_la_bandeja_se_guarda_y_no_se_ordena() {
        let mut p = Panel {
            bandeja: Some(1),
            ..Panel::default()
        };
        let pr = [0.5, 0.5];
        let g = p.geometria(V, 1.0, &pr).unwrap();
        let zona = g.zona_de_la_bandeja().unwrap();
        let c = g.tarjetas[0];
        let q = (c.x + 20.0, c.y + 20.0);
        assert!(p.pulsar(V, 1.0, &pr, q));
        let destino = (q.0, zona.y + zona.alto / 2.0);
        p.mover(V, 1.0, &pr, destino);
        assert!(p.marco_sobre_la_bandeja(V, 1.0, &pr));
        assert_eq!(p.soltar(V, 1.0, &pr, destino), Pedido::GuardarMarco(0));
        // Caso negativo: sin bandeja no hay zona y se ordena como siempre.
        let mut s = Panel::default();
        let gs = s.geometria(V, 1.0, &pr).unwrap();
        assert!(gs.zona_de_la_bandeja().is_none());
        let q = (gs.tarjetas[0].x + 20.0, gs.tarjetas[0].y + 20.0);
        assert!(s.pulsar(V, 1.0, &pr, q));
        let abajo = (q.0, gs.tarjetas[1].y + gs.tarjetas[1].alto / 2.0 + 5.0);
        s.mover(V, 1.0, &pr, abajo);
        assert!(!s.marco_sobre_la_bandeja(V, 1.0, &pr));
        assert_eq!(s.soltar(V, 1.0, &pr, abajo), Pedido::Mover { de: 0, a: 1 });
    }

    #[test]
    fn la_clave_no_cambia_al_ordenar_pero_si_al_mover_la_caja() {
        let a = clave([0.0, 0.0, 10.0, 10.0], 0);
        assert_eq!(a, clave([0.0, 0.0, 10.0, 10.0], 0));
        assert_ne!(a, clave([0.0, 0.0, 10.0, 11.0], 0));
        assert_ne!(a, clave([0.0, 0.0, 10.0, 10.0], 1));
    }
}
