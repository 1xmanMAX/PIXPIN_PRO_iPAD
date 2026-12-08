//! **La ventanita de los marcos** (Android 95fa49ba, 4-dic-2026, el usuario:
//! «de la misma forma que los marcadores, para los frames: una pequena
//! ventanita con la misma interfaz, con todos los frames con sus numeros; le
//! doy clic y voy, y si no me gusta lo borro. Y tambien lo puedo ordenar ahi
//! mismo, mantenerlo presionado y moverlo, para luego exportarlo en PDF en
//! ese orden»), como logica pura: donde va cada cosa, que hay bajo el raton
//! y que pide cada gesto.
//!
//! Con el modo de los marcos puesto sale **encima de las fichas** (los
//! cuadritos 1, 2, 3… de abajo a la izquierda) una ventanita de cristal,
//! la misma de la lista de los marcadores, con una fila por marco:
//!
//! - **un clic en la fila** va a ese marco;
//! - **su papelera** lo quita al momento; arriba sale «Marco quitado ·
//!   Deshacer» unos segundos ([`SEGUNDOS_PARA_DESHACER`]);
//! - **pulsar una fila y arrastrarla** la cambia de sitio: las demas se
//!   apartan y los numeros se rehacen con el orden que quedaria; al soltar
//!   se guarda. **El numero de un marco es su sitio** en la lista, y la
//!   lista es el array del `marcos.json` de siempre, que es el orden de
//!   imprimir y de exportar a PDF: no hace falta nada nuevo para guardarlo
//!   y lo ya guardado vale tal cual.
//!
//! En el movil se arrastra tras mantener pulsado (el dedo tambien desplaza
//! la lista); con el raton basta con pulsar y mover unos pixeles.
//!
//! **Abajo, nada de mas** (Android e91d9387, 5-dic-2026, el usuario:
//! «quitalos todos: ya se hace desde la lista»): ni «Arrastra para otro» ni
//! «Ocultar lista», «Quitar el ultimo» o «Borrar». Sin marcos aun, solo la
//! pista de como poner el primero. **Al final de la fila, el ojito**
//! ([`Zona::Ojo`]) que ensena y esconde la lista, recordado en toda la
//! aplicacion ([`crate::listas_del_visor`]): si estorba para dibujar marcos
//! debajo, se aparta con el.
//!
//! Todo va en pixeles de la VENTANA (0,0 en su esquina, `y` hacia abajo),
//! con `e` los pixeles por pixel logico. Lo usan los visores de documentos
//! (`marcos_doc` de PinDesk), el lienzo y el plano (`pindesk-cad`).

/// El alto de una fila, en pixeles logicos: fijo, para saber bajo que fila
/// va el raton al arrastrar.
pub const ALTO_DE_FILA: f32 = 36.0;
/// El ancho de la ventanita (el movil: de 200 a 300 dp).
pub const ANCHO: f32 = 240.0;
/// Lo mas alta que se hace (el movil: 230 dp); con mas marcos se desplaza.
pub const ALTO_MAXIMO: f32 = 230.0;
/// Lo que ocupa la papelera de una fila (cuadrada).
pub const LADO_PAPELERA: f32 = 32.0;
/// El relleno de arriba y abajo de la ventanita.
pub const RELLENO: f32 = 4.0;
/// Cuanto hay que mover el raton con el boton pulsado para que sea arrastrar
/// y no un clic.
pub const UMBRAL_DE_ARRASTRE: f32 = 4.0;
/// Lo que dura el «Deshacer» (el del movil, `SEGUNDOS_PARA_DESHACER`).
pub const SEGUNDOS_PARA_DESHACER: u64 = 5;

/// Una caja en pixeles de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn contiene(&self, q: (f32, f32)) -> bool {
        q.0 >= self.x && q.0 <= self.x + self.ancho && q.1 >= self.y && q.1 <= self.y + self.alto
    }
    pub fn abajo(&self) -> f32 {
        self.y + self.alto
    }
    pub fn derecha(&self) -> f32 {
        self.x + self.ancho
    }
}

// ---------------------------------------------------------------------------
// Lo puro de la lista (`MarcosDelDocumento.movido`, `sinEl`, `conDeVuelta`)

/// **Lleva el de `de` al sitio `a`**: los demas se corren y todos se
/// renumeran solos. Fuera de rango o al mismo sitio no toca nada y devuelve
/// `false` (no hay que volver a guardar).
pub fn mover<T>(lista: &mut Vec<T>, de: usize, a: usize) -> bool {
    if de >= lista.len() || a >= lista.len() || de == a {
        return false;
    }
    let m = lista.remove(de);
    lista.insert(a, m);
    true
}

/// Quita el de `i` (la papelera de su fila) y lo devuelve; fuera de rango,
/// nada.
pub fn quitar<T>(lista: &mut Vec<T>, i: usize) -> Option<T> {
    (i < lista.len()).then(|| lista.remove(i))
}

/// «Deshacer» de [`quitar`]: `m` vuelve a su sitio `i` (o al final, si la
/// lista ya es mas corta).
pub fn devolver<T>(lista: &mut Vec<T>, i: usize, m: T) {
    let i = i.min(lista.len());
    lista.insert(i, m);
}

/// **Donde caeria la fila `origen` arrastrada `desplazado` px** (filas de
/// `alto` px, `cuantos` en total): a partir de media fila ya pasa a la de al
/// lado. `None` sin filas.
pub fn sitio_al_arrastrar(
    origen: usize,
    desplazado: f32,
    alto: f32,
    cuantos: usize,
) -> Option<usize> {
    if cuantos == 0 {
        return None;
    }
    let s = origen as f32 + (desplazado / alto.max(1.0)).round();
    Some(s.clamp(0.0, (cuantos - 1) as f32) as usize)
}

/// El orden en que se ven las filas mientras se arrastra la de `origen`
/// hasta `destino`: el indice del marco que va en cada sitio. Sin arrastre,
/// `0..cuantos`.
pub fn orden_al_arrastrar(cuantos: usize, arrastre: Option<(usize, usize)>) -> Vec<usize> {
    let mut v: Vec<usize> = (0..cuantos).collect();
    if let Some((de, a)) = arrastre {
        mover(&mut v, de, a);
    }
    v
}

// ---------------------------------------------------------------------------
// Donde va cada cosa

/// Lo que miden los textos que lleva la ventanita, en pixeles (los mide
/// quien pinta, con su letra).
#[derive(Debug, Clone, Copy, Default)]
pub struct Medidas {
    /// La pista del primer marco (solo sin marcos; 0, sin pista).
    pub pista: f32,
    /// «Marco quitado».
    pub aviso: f32,
    /// «Deshacer».
    pub deshacer: f32,
}

/// Lo que hay bajo un punto de la ventanita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    /// La fila del marco `i` (el indice en la lista): ir a el, o arrastrarlo.
    Fila(usize),
    /// La papelera del marco `i`.
    Papelera(usize),
    /// El ojito del final de la fila: ensena o esconde la lista.
    Ojo,
    /// El «Deshacer» del aviso.
    Deshacer,
    /// La ventanita fuera de las filas (el relleno, el aviso): es suya, pero
    /// no hace nada.
    Fondo,
}

/// Una fila tal como se pinta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fila {
    /// El marco que lleva (su indice en la lista guardada).
    pub indice: usize,
    /// El numero que se ve: su sitio + 1 (el que tendria al soltar).
    pub numero: usize,
    pub caja: Caja,
    pub papelera: Caja,
    /// La que se esta arrastrando: va con el raton, por encima de las demas.
    pub elegida: bool,
}

/// Donde va cada cosa de la ventanita, con `n` marcos en una ventana de
/// `alto` px.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Geometria {
    /// Las fichas de abajo (las de siempre: 28 px, 6 de aire, a 12 del borde
    /// izquierdo y centradas a ~30 del de abajo).
    pub fichas: Vec<Caja>,
    /// La pista del primer marco (sin marcos aun), donde irian las fichas.
    pub pista: Option<Caja>,
    /// El ojito de la lista, fijo al final de la fila: tras las fichas (o
    /// tras la pista).
    pub ojo: Option<Caja>,
    /// La ventanita (sin marcos u oculta, no hay).
    pub lista: Option<Caja>,
    /// Las filas que caben, en el sitio en que se ven (sin el arrastre).
    pub filas: Vec<(usize, Caja, Caja)>,
    /// El aviso «Marco quitado · Deshacer» y su boton.
    pub aviso: Option<Caja>,
    pub deshacer: Option<Caja>,
    /// El alto de una fila en pixeles.
    pub alto_de_fila: f32,
}

/// **Las fichas de `n` marcos** abajo a la izquierda de una ventana de
/// `alto`: las de todos los visores, tambien el plano.
pub fn fichas(n: usize, alto: f32, e: f32) -> Vec<Caja> {
    let lado = 28.0 * e;
    (0..n)
        .map(|i| Caja {
            x: 12.0 * e + i as f32 * (lado + 6.0 * e),
            y: alto - 34.0 * e - lado / 2.0 + 4.0 * e,
            ancho: lado,
            alto: lado,
        })
        .collect()
}

impl Geometria {
    /// Coloca la ventanita de `n` marcos sobre las fichas: `visible` si su
    /// ojito no la escondio ([`crate::listas_del_visor`]), `primera` la
    /// primera fila que se ve (desplazada) y `con_aviso` si hay algo que
    /// deshacer.
    pub fn colocar(
        n: usize,
        alto: f32,
        e: f32,
        medidas: Medidas,
        visible: bool,
        primera: usize,
        con_aviso: bool,
    ) -> Geometria {
        let fichas = fichas(n, alto, e);
        let alto_de_fila = ALTO_DE_FILA * e;
        let lado = 28.0 * e;
        let y_fila = alto - 34.0 * e - lado / 2.0 + 4.0 * e;
        // Sin marcos, solo la pista del primero (si la hay); con alguno,
        // nada de texto: las fichas.
        let pista = (n == 0 && medidas.pista > 0.0).then_some(Caja {
            x: 12.0 * e,
            y: y_fila,
            ancho: medidas.pista + 24.0 * e,
            alto: lado,
        });
        let tras = fichas
            .last()
            .copied()
            .or(pista)
            .map_or(12.0 * e, |r| r.derecha() + 6.0 * e);
        let ojo = Some(Caja {
            x: tras,
            y: y_fila,
            ancho: lado,
            alto: lado,
        });
        // Arriba de las fichas, con 8 px de aire.
        let suelo = fichas
            .first()
            .map_or(alto - 52.0 * e, |f| f.y)
            .min(alto - 52.0 * e)
            - 8.0 * e;
        let mut g = Geometria {
            fichas,
            pista,
            ojo,
            alto_de_fila,
            ..Geometria::default()
        };
        let mut techo = suelo;
        if visible && n > 0 {
            // Cabe lo que deje la ventana (con aire arriba y sitio para el
            // aviso), como mucho [`ALTO_MAXIMO`] y al menos una fila.
            let libre = (suelo - 60.0 * e - 44.0 * e).max(alto_de_fila);
            let maximo = (ALTO_MAXIMO * e).min(libre);
            let caben = (((maximo - 2.0 * RELLENO * e) / alto_de_fila).floor() as usize).max(1);
            let se_ven = n.min(caben);
            let primera = primera.min(n - se_ven);
            let alto_lista = se_ven as f32 * alto_de_fila + 2.0 * RELLENO * e;
            let lista = Caja {
                x: 12.0 * e,
                y: suelo - alto_lista,
                ancho: ANCHO * e,
                alto: alto_lista,
            };
            g.filas = (primera..primera + se_ven)
                .enumerate()
                .map(|(k, i)| {
                    let fila = Caja {
                        x: lista.x,
                        y: lista.y + RELLENO * e + k as f32 * alto_de_fila,
                        ancho: lista.ancho,
                        alto: alto_de_fila,
                    };
                    let lado = LADO_PAPELERA * e;
                    let papelera = Caja {
                        x: fila.derecha() - lado - 4.0 * e,
                        y: fila.y + (fila.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    };
                    (i, fila, papelera)
                })
                .collect();
            g.lista = Some(lista);
            techo = lista.y;
        }
        if con_aviso {
            let alto_aviso = 32.0 * e;
            let boton = Caja {
                x: 12.0 * e + 16.0 * e + medidas.aviso + 8.0 * e,
                y: techo - 8.0 * e - alto_aviso + 2.0 * e,
                ancho: medidas.deshacer + 20.0 * e,
                alto: alto_aviso - 4.0 * e,
            };
            g.aviso = Some(Caja {
                x: 12.0 * e,
                y: techo - 8.0 * e - alto_aviso,
                ancho: boton.derecha() + 4.0 * e - 12.0 * e,
                alto: alto_aviso,
            });
            g.deshacer = Some(boton);
        }
        g
    }

    /// Lo que hay bajo `q`, o `None` si no es de la ventanita (ni de su
    /// boton ni de su aviso).
    pub fn zona(&self, q: (f32, f32)) -> Option<Zona> {
        if self.ojo.is_some_and(|c| c.contiene(q)) {
            return Some(Zona::Ojo);
        }
        if self.deshacer.is_some_and(|c| c.contiene(q)) {
            return Some(Zona::Deshacer);
        }
        if self.aviso.is_some_and(|c| c.contiene(q)) {
            return Some(Zona::Fondo);
        }
        for (i, fila, papelera) in &self.filas {
            if papelera.contiene(q) {
                return Some(Zona::Papelera(*i));
            }
            if fila.contiene(q) {
                return Some(Zona::Fila(*i));
            }
        }
        self.lista
            .is_some_and(|c| c.contiene(q))
            .then_some(Zona::Fondo)
    }

    /// La ficha bajo `q`: el marco (desde cero) al que ir.
    pub fn ficha_en(&self, q: (f32, f32)) -> Option<usize> {
        self.fichas.iter().position(|r| r.contiene(q))
    }
}

// ---------------------------------------------------------------------------
// El estado y los gestos

/// Lo que pide al visor un gesto en la ventanita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    /// Nada que hacer con los marcos (quiza repintar).
    Nada,
    /// Ir al marco `i`.
    Ir(usize),
    /// Llevar el marco `de` al sitio `a` y guardar.
    Mover { de: usize, a: usize },
    /// Quitar el marco `i` (y darle a la ventanita con que devolverlo,
    /// [`Ventanita::recordar_quitado`]).
    Quitar(usize),
    /// Devolver lo ultimo quitado ([`Ventanita::deshacer`]).
    Deshacer,
    /// El ojito: ensenar o esconder la lista en toda la aplicacion
    /// ([`crate::listas_del_visor::alternar`]).
    Ojo,
}

/// El boton pulsado sobre la ventanita.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pulsado {
    zona: Zona,
    y0: f32,
    /// Arrastrando una fila: `(origen, destino)`.
    arrastre: Option<(usize, usize)>,
    desplazado: f32,
}

/// Lo quitado que aun puede volver.
#[derive(Debug, Clone, PartialEq)]
struct Quitado<T> {
    sitio: usize,
    cosa: T,
    desde_ms: u64,
}

/// **La ventanita de un visor**: cuanto esta desplazada, el gesto a medias
/// y lo quitado que aun puede volver. Si se ve lo dice su ojito, el mismo en
/// todos los visores ([`crate::listas_del_visor`]). `T` es el marco de cada
/// visor.
#[derive(Debug, Clone)]
pub struct Ventanita<T> {
    /// La primera fila que se ve.
    pub primera: usize,
    pulsado: Option<Pulsado>,
    quitado: Option<Quitado<T>>,
}

impl<T> Default for Ventanita<T> {
    fn default() -> Self {
        Ventanita {
            primera: 0,
            pulsado: None,
            quitado: None,
        }
    }
}

impl<T> Ventanita<T> {
    /// Si hay un «Deshacer» puesto.
    pub fn con_aviso(&self) -> bool {
        self.quitado.is_some()
    }

    /// Si el boton se pulso en la ventanita y aun no se ha soltado: los
    /// movimientos y el soltar son suyos.
    pub fn pulsada(&self) -> bool {
        self.pulsado.is_some()
    }

    /// El arrastre en marcha: `(origen, destino, desplazado en px)`.
    pub fn arrastre(&self) -> Option<(usize, usize, f32)> {
        let p = self.pulsado?;
        p.arrastre.map(|(o, d)| (o, d, p.desplazado))
    }

    /// **Pulsar** en `q`: `true` si es de la ventanita (y entonces el gesto
    /// sigue con [`Ventanita::mover`] y [`Ventanita::soltar`]).
    pub fn pulsar(&mut self, g: &Geometria, q: (f32, f32)) -> bool {
        let Some(zona) = g.zona(q) else {
            return false;
        };
        self.pulsado = Some(Pulsado {
            zona,
            y0: q.1,
            arrastre: None,
            desplazado: 0.0,
        });
        true
    }

    /// **Mover con el boton pulsado**: pasados unos pixeles, la fila
    /// pulsada se arrastra. `true` si hay que repintar.
    pub fn mover(&mut self, g: &Geometria, q: (f32, f32), e: f32, cuantos: usize) -> bool {
        let Some(p) = &mut self.pulsado else {
            return false;
        };
        let Zona::Fila(origen) = p.zona else {
            return false;
        };
        let desplazado = q.1 - p.y0;
        if p.arrastre.is_none() && desplazado.abs() < UMBRAL_DE_ARRASTRE * e {
            return false;
        }
        let destino =
            sitio_al_arrastrar(origen, desplazado, g.alto_de_fila, cuantos).unwrap_or(origen);
        p.arrastre = Some((origen, destino));
        p.desplazado = desplazado;
        true
    }

    /// **Soltar** en `q`: lo que pide el gesto. Un clic cuenta si se suelta
    /// donde se pulso; soltar tras arrastrar no es ir ni quitar.
    pub fn soltar(&mut self, g: &Geometria, q: (f32, f32)) -> Pedido {
        let Some(p) = self.pulsado.take() else {
            return Pedido::Nada;
        };
        if let Some((de, a)) = p.arrastre {
            return if de != a {
                Pedido::Mover { de, a }
            } else {
                Pedido::Nada
            };
        }
        if g.zona(q) != Some(p.zona) {
            return Pedido::Nada;
        }
        match p.zona {
            Zona::Fila(i) => Pedido::Ir(i),
            Zona::Papelera(i) => Pedido::Quitar(i),
            Zona::Ojo => Pedido::Ojo,
            Zona::Deshacer if self.quitado.is_some() => Pedido::Deshacer,
            Zona::Deshacer | Zona::Fondo => Pedido::Nada,
        }
    }

    /// Se solto el raton fuera de la ventana o se perdio: sin gesto.
    pub fn cancelar(&mut self) {
        self.pulsado = None;
    }

    /// **La rueda** sobre la lista (`muescas` positivas, hacia arriba):
    /// `true` si se desplazo.
    pub fn rueda(&mut self, g: &Geometria, q: (f32, f32), muescas: f32, cuantos: usize) -> bool {
        if !g.lista.is_some_and(|c| c.contiene(q)) {
            return false;
        }
        let se_ven = g.filas.len();
        let tope = cuantos.saturating_sub(se_ven);
        let antes = self.primera.min(tope);
        let paso = muescas.round() as i64;
        let ahora = (antes as i64 - paso).clamp(0, tope as i64) as usize;
        self.primera = ahora;
        ahora != antes
    }

    /// Lo quitado con la papelera, para el «Deshacer»: lo de antes ya no
    /// vuelve.
    pub fn recordar_quitado(&mut self, sitio: usize, cosa: T, ahora_ms: u64) {
        self.quitado = Some(Quitado {
            sitio,
            cosa,
            desde_ms: ahora_ms,
        });
    }

    /// «Deshacer»: el sitio y lo quitado, para [`devolver`].
    pub fn deshacer(&mut self) -> Option<(usize, T)> {
        self.quitado.take().map(|q| (q.sitio, q.cosa))
    }

    /// Pasados [`SEGUNDOS_PARA_DESHACER`], lo quitado ya no vuelve: `true`
    /// si se quito el aviso (repintar).
    pub fn caducar(&mut self, ahora_ms: u64) -> bool {
        if self
            .quitado
            .as_ref()
            .is_some_and(|q| ahora_ms.saturating_sub(q.desde_ms) >= SEGUNDOS_PARA_DESHACER * 1000)
        {
            self.quitado = None;
            return true;
        }
        false
    }

    /// Al salir del modo: sin gesto ni aviso (lo quitado ya no vuelve).
    pub fn olvidar(&mut self) {
        self.pulsado = None;
        self.quitado = None;
    }

    /// Las filas como se pintan: en el orden que quedaria con el arrastre,
    /// cada una con su numero nuevo, y la arrastrada con el raton.
    pub fn filas(&self, g: &Geometria, cuantos: usize) -> Vec<Fila> {
        let arrastre = self.arrastre();
        let orden = orden_al_arrastrar(cuantos, arrastre.map(|(o, d, _)| (o, d)));
        let mut v: Vec<Fila> = g
            .filas
            .iter()
            .filter_map(|&(sitio, caja, papelera)| {
                let indice = *orden.get(sitio)?;
                Some(Fila {
                    indice,
                    numero: sitio + 1,
                    caja,
                    papelera,
                    elegida: false,
                })
            })
            .collect();
        if let Some((origen, destino, desplazado)) = arrastre {
            // La arrastrada no se queda en su hueco: va con el raton, desde
            // donde estaba su fila.
            let base = g.filas.first().map(|f| f.1.y).unwrap_or(0.0);
            let primera = g.filas.first().map_or(0, |f| f.0);
            // Sin salirse de la ventanita (el plano no recorta lo que pinta).
            let tope = g.filas.last().map_or(base, |f| f.1.y);
            let y = (base + (origen as f32 - primera as f32) * g.alto_de_fila + desplazado)
                .clamp(base, tope.max(base));
            for f in &mut v {
                if f.indice == origen {
                    let dy = y - f.caja.y;
                    f.caja.y += dy;
                    f.papelera.y += dy;
                    f.elegida = true;
                    f.numero = destino + 1;
                }
            }
            // Si su sitio nuevo no se ve (desplazada), tambien se pinta.
            if !v.iter().any(|f| f.elegida)
                && let Some(&(_, caja, papelera)) = g.filas.first()
            {
                let dy = y - caja.y;
                v.push(Fila {
                    indice: origen,
                    numero: destino + 1,
                    caja: Caja {
                        y: caja.y + dy,
                        ..caja
                    },
                    papelera: Caja {
                        y: papelera.y + dy,
                        ..papelera
                    },
                    elegida: true,
                });
            }
            // La elegida, la ultima: se pinta encima.
            v.sort_by_key(|f| f.elegida);
        }
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MEDIDAS: Medidas = Medidas {
        pista: 160.0,
        aviso: 90.0,
        deshacer: 50.0,
    };

    fn geo(n: usize, v: &Ventanita<char>) -> Geometria {
        geo_vista(n, v, true)
    }

    fn geo_vista(n: usize, v: &Ventanita<char>, visible: bool) -> Geometria {
        Geometria::colocar(n, 800.0, 1.0, MEDIDAS, visible, v.primera, v.con_aviso())
    }

    // ---- Lo puro (ListaDeMarcosTest) ----

    #[test]
    fn mover_lleva_uno_a_otro_sitio_y_los_demas_se_corren() {
        let l = vec!['a', 'b', 'c', 'd'];
        let mut m = l.clone();
        assert!(mover(&mut m, 2, 0));
        assert_eq!(m, ['c', 'a', 'b', 'd']);
        let mut m = l.clone();
        assert!(mover(&mut m, 0, 2));
        assert_eq!(m, ['b', 'c', 'a', 'd']);
        let mut m = l.clone();
        assert!(mover(&mut m, 3, 2));
        assert_eq!(m, ['a', 'b', 'd', 'c']);
        // Fuera de rango o al mismo sitio: la misma lista (no se vuelve a
        // guardar).
        let mut m = l.clone();
        assert!(!mover(&mut m, 1, 1));
        assert!(!mover(&mut m, 0, 4));
        assert!(!mover(&mut m, 9, 0));
        assert_eq!(m, l);
    }

    #[test]
    fn quitar_uno_y_devolverlo_a_su_sitio() {
        let l = vec!['a', 'b', 'c'];
        let mut m = l.clone();
        assert_eq!(quitar(&mut m, 1), Some('b'));
        assert_eq!(m, ['a', 'c']);
        devolver(&mut m, 1, 'b');
        assert_eq!(m, l);
        // Si entre tanto la lista se acorto, vuelve al final.
        let mut corta = vec!['a'];
        devolver(&mut corta, 5, 'b');
        assert_eq!(corta, ['a', 'b']);
        let mut m = l.clone();
        assert_eq!(quitar(&mut m, 7), None);
        assert_eq!(m, l);
    }

    #[test]
    fn el_raton_pasa_a_la_fila_de_al_lado_a_media_fila() {
        assert_eq!(sitio_al_arrastrar(1, 20.0, 44.0, 4), Some(1));
        assert_eq!(sitio_al_arrastrar(1, 23.0, 44.0, 4), Some(2));
        assert_eq!(sitio_al_arrastrar(1, -30.0, 44.0, 4), Some(0));
        assert_eq!(sitio_al_arrastrar(1, 900.0, 44.0, 4), Some(3));
        assert_eq!(sitio_al_arrastrar(1, -900.0, 44.0, 4), Some(0));
        assert_eq!(sitio_al_arrastrar(0, 10.0, 44.0, 0), None);
    }

    #[test]
    fn mientras_se_arrastra_los_numeros_se_rehacen() {
        assert_eq!(orden_al_arrastrar(4, None), [0, 1, 2, 3]);
        assert_eq!(orden_al_arrastrar(4, Some((0, 2))), [1, 2, 0, 3]);
    }

    // ---- Donde va cada cosa ----

    #[test]
    fn la_ventanita_va_encima_de_las_fichas_con_una_fila_por_marco() {
        let v = Ventanita::<char>::default();
        let g = geo(3, &v);
        let l = g.lista.unwrap();
        assert!(l.abajo() <= g.fichas[0].y, "encima de las fichas");
        assert_eq!(g.filas.len(), 3);
        assert_eq!(
            g.zona((l.x + 20.0, g.filas[1].1.y + 5.0)),
            Some(Zona::Fila(1))
        );
        let p = g.filas[2].2;
        assert_eq!(g.zona((p.x + 5.0, p.y + 5.0)), Some(Zona::Papelera(2)));
        let a = g.ojo.unwrap();
        assert!(a.x >= g.fichas[2].derecha(), "el ojito, tras las fichas");
        assert!(g.pista.is_none(), "con marcos, sin pista");
        assert_eq!(g.zona((a.x + 3.0, a.y + 3.0)), Some(Zona::Ojo));
        assert_eq!(
            g.ficha_en((g.fichas[1].x + 2.0, g.fichas[1].y + 2.0)),
            Some(1)
        );
        // Casos negativos: fuera de todo no es suya; sin marcos no hay
        // lista ni fichas.
        assert_eq!(g.zona((600.0, 100.0)), None);
        let vacia = geo(0, &v);
        assert!(vacia.lista.is_none() && vacia.fichas.is_empty());
    }

    /// `losMarcosYaNoTienenLaPistaNiQuitarNiBorrar`: sin marcos, solo la
    /// pista del primero (y el ojito tras ella); con alguno, solo las
    /// fichas y el ojito.
    #[test]
    fn sin_marcos_solo_la_pista_del_primero() {
        let v = Ventanita::<char>::default();
        let g = geo(0, &v);
        let p = g.pista.expect("la pista del primero");
        assert_eq!(p.ancho, MEDIDAS.pista + 24.0);
        let o = g.ojo.unwrap();
        assert!(o.x >= p.derecha(), "el ojito, tras la pista");
        // La pista es del visor: un clic ahi pone un marco.
        assert_eq!(g.zona((p.x + 5.0, p.y + 5.0)), None);
        // Sin texto de pista, nada mas que el ojito.
        let sin = Geometria::colocar(0, 800.0, 1.0, Medidas::default(), true, 0, false);
        assert!(sin.pista.is_none() && sin.ojo.is_some());
        // Con marcos, ni pista ni botones de texto.
        for n in 1..4 {
            assert!(geo(n, &v).pista.is_none());
        }
    }

    /// `conMuchosNumerosElOjitoSeQuedaFijoAlFinal`: las fichas nunca pisan el
    /// ojito, que va justo detras de la ultima.
    #[test]
    fn el_ojito_va_al_final_de_la_fila_sin_pisar_las_fichas() {
        let v = Ventanita::<char>::default();
        for n in [1, 5, 20] {
            let g = geo(n, &v);
            let o = g.ojo.unwrap();
            assert!(g.fichas.iter().all(|f| f.derecha() <= o.x), "{n}");
            assert!((o.y - g.fichas[0].y).abs() < 0.5, "en la misma fila");
        }
    }

    #[test]
    fn con_muchos_marcos_la_lista_no_pasa_de_su_alto_y_se_desplaza() {
        let mut v = Ventanita::<char>::default();
        let g = geo(40, &v);
        assert!(g.lista.unwrap().alto <= ALTO_MAXIMO + 0.5);
        let se_ven = g.filas.len();
        assert!((5..40).contains(&se_ven), "{se_ven}");
        let dentro = (g.filas[0].1.x + 10.0, g.filas[0].1.y + 5.0);
        assert!(!v.rueda(&g, dentro, 1.0, 40), "arriba del todo no sube");
        assert!(v.rueda(&g, dentro, -3.0, 40));
        assert_eq!(v.primera, 3);
        let g = geo(40, &v);
        assert_eq!(g.filas[0].0, 3, "la primera que se ve es la cuarta");
        assert!(
            !v.rueda(&g, (700.0, 10.0), -1.0, 40),
            "fuera de la lista no"
        );
        assert!(v.rueda(&g, dentro, -100.0, 40));
        assert_eq!(v.primera, 40 - se_ven);
    }

    /// `elOjitoDeLosMarcosEnseñaYEscondeLaListaYSeRecuerda`: el ojito pide
    /// cambiarla; escondida no hay lista, pero el ojito sigue para volver a
    /// verla.
    #[test]
    fn el_ojito_esconde_la_lista_y_sigue_para_volver_a_verla() {
        let mut v = Ventanita::<char>::default();
        let g = geo(1, &v);
        let a = g.ojo.unwrap();
        let q = (a.x + 4.0, a.y + 4.0);
        assert!(v.pulsar(&g, q));
        assert_eq!(v.soltar(&g, q), Pedido::Ojo);
        let g = geo_vista(1, &v, false);
        assert!(g.lista.is_none() && g.filas.is_empty(), "escondida");
        assert_eq!(g.ojo, Some(a), "el ojito no se mueve");
        assert!(v.pulsar(&g, q));
        assert_eq!(v.soltar(&g, q), Pedido::Ojo);
        assert!(geo(1, &v).lista.is_some());
    }

    // ---- Los gestos ----

    #[test]
    fn un_clic_en_la_fila_va_y_la_papelera_quita_con_deshacer() {
        let mut lista = vec!['a', 'b', 'c'];
        let mut v = Ventanita::<char>::default();
        let g = geo(3, &v);
        let fila = (g.filas[1].1.x + 30.0, g.filas[1].1.y + 10.0);
        assert!(v.pulsar(&g, fila));
        assert!(
            !v.mover(&g, (fila.0 + 1.0, fila.1 + 2.0), 1.0, 3),
            "temblar no es arrastrar"
        );
        assert_eq!(v.soltar(&g, fila), Pedido::Ir(1));
        // La papelera de la primera.
        let p = g.filas[0].2;
        let q = (p.x + 4.0, p.y + 4.0);
        assert!(v.pulsar(&g, q));
        let Pedido::Quitar(i) = v.soltar(&g, q) else {
            panic!("la papelera quita")
        };
        let m = quitar(&mut lista, i).unwrap();
        v.recordar_quitado(i, m, 1_000);
        assert_eq!(lista, ['b', 'c']);
        // Sale el aviso con su «Deshacer», que lo devuelve a su sitio.
        let g = geo(lista.len(), &v);
        let d = g.deshacer.expect("el aviso de deshacer");
        assert!(
            g.aviso.unwrap().abajo() <= g.lista.unwrap().y,
            "encima de la lista"
        );
        let q = (d.x + 3.0, d.y + 3.0);
        assert!(v.pulsar(&g, q));
        assert_eq!(v.soltar(&g, q), Pedido::Deshacer);
        let (i, m) = v.deshacer().unwrap();
        devolver(&mut lista, i, m);
        assert_eq!(lista, ['a', 'b', 'c']);
        assert!(!v.con_aviso());
        // Pulsar en un sitio y soltar en otro no es un clic.
        let g = geo(3, &v);
        assert!(v.pulsar(&g, (g.filas[0].2.x + 3.0, g.filas[0].2.y + 3.0)));
        assert_eq!(v.soltar(&g, (700.0, 10.0)), Pedido::Nada);
    }

    #[test]
    fn el_deshacer_caduca_a_los_cinco_segundos_o_al_quitar_otro() {
        let mut v = Ventanita::<char>::default();
        v.recordar_quitado(0, 'a', 10_000);
        assert!(!v.caducar(14_999));
        assert!(v.con_aviso());
        v.recordar_quitado(2, 'c', 14_999);
        assert_eq!(v.deshacer(), Some((2, 'c')), "solo vuelve el ultimo");
        v.recordar_quitado(0, 'a', 20_000);
        assert!(v.caducar(25_000));
        assert!(v.deshacer().is_none());
        v.recordar_quitado(0, 'a', 0);
        v.olvidar();
        assert!(!v.con_aviso(), "al salir del modo ya no vuelve");
    }

    #[test]
    fn pulsar_y_arrastrar_una_fila_la_ordena() {
        let mut lista = vec!['a', 'b', 'c', 'd'];
        let mut v = Ventanita::<char>::default();
        let g = geo(4, &v);
        let a = g.alto_de_fila;
        let y0 = g.filas[0].1.y + a / 2.0;
        let x = g.filas[0].1.x + 40.0;
        assert!(v.pulsar(&g, (x, y0)));
        for k in 1..=10 {
            v.mover(&g, (x, y0 + 2.0 * a * k as f32 / 10.0), 1.0, 4);
        }
        assert_eq!(v.arrastre().map(|(o, d, _)| (o, d)), Some((0, 2)));
        // Mientras se arrastra, las demas se apartan y se renumeran.
        let filas = v.filas(&g, 4);
        let numero = |i: usize| filas.iter().find(|f| f.indice == i).unwrap().numero;
        assert_eq!((numero(1), numero(2), numero(0), numero(3)), (1, 2, 3, 4));
        let elegida = filas.last().unwrap();
        assert!(
            elegida.elegida && elegida.indice == 0,
            "la arrastrada, encima"
        );
        assert!(
            (elegida.caja.y - (g.filas[0].1.y + 2.0 * a)).abs() < 0.5,
            "va con el raton"
        );
        let Pedido::Mover { de, a: hasta } = v.soltar(&g, (x, y0 + 2.0 * a)) else {
            panic!("soltar tras arrastrar ordena")
        };
        assert!(mover(&mut lista, de, hasta));
        assert_eq!(lista, ['b', 'c', 'a', 'd'], "el 1 pasa al sitio 3");
        assert!(!v.pulsada());
        // Arrastrar y volver a su sitio no cambia nada (ni va al marco).
        assert!(v.pulsar(&g, (x, y0)));
        v.mover(&g, (x, y0 + a), 1.0, 4);
        v.mover(&g, (x, y0), 1.0, 4);
        assert_eq!(v.soltar(&g, (x, y0)), Pedido::Nada);
    }

    #[test]
    fn la_papelera_no_arrastra() {
        let mut v = Ventanita::<char>::default();
        let g = geo(3, &v);
        let p = g.filas[0].2;
        assert!(v.pulsar(&g, (p.x + 3.0, p.y + 3.0)));
        assert!(!v.mover(&g, (p.x + 3.0, p.y + 80.0), 1.0, 3));
        assert!(v.arrastre().is_none());
    }

    #[test]
    fn a_doble_escala_todo_mide_el_doble() {
        let v = Ventanita::<char>::default();
        let g1 = Geometria::colocar(2, 1600.0, 1.0, MEDIDAS, true, 0, false);
        let g2 = Geometria::colocar(2, 1600.0, 2.0, MEDIDAS, true, 0, false);
        assert_eq!(v.primera, 0);
        assert_eq!(g2.lista.unwrap().ancho, 2.0 * g1.lista.unwrap().ancho);
        assert_eq!(g2.alto_de_fila, 2.0 * g1.alto_de_fila);
    }
}
