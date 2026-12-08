//! **El riel de marcadores del lienzo** (F5), como logica pura: donde va cada
//! cosa y que hay bajo el raton. Puerto de `ui/RielDeMarcas.kt` del movil.
//!
//! En el movil el riel es comun a los tres sitios (lienzo, PDF y libros) y
//! va **siempre a la derecha**: a la izquierda esta el panel de estilo y
//! debajo la barra. En el PC es igual: el panel lateral del editor va a la
//! izquierda y la barra arriba en el centro, asi que la derecha esta libre.
//!
//! Tres piezas:
//!
//! - **La isla de botones**, arriba a la derecha: poner una marca y sacar la
//!   hojita (F6). Es lo que en el movil son el boton «Marcador aqui» y el
//!   gesto de tres dedos; aqui hacen falta botones porque sin ellos solo lo
//!   encontraria quien se sepa los atajos.
//! - **Los puntos**, uno por marca y en el orden del dibujo (de arriba
//!   abajo), debajo de la isla. En reposo pequenos; el que tiene el raton
//!   encima crece y **se adelanta hacia dentro de la pantalla**, que es lo que
//!   hace el movil con el dedo («debajo del dedo no se veia cual era»).
//! - **La tira de emoticonos**, cuando se esta poniendo una marca: justo
//!   debajo de la barra de herramientas. En el movil salian detras de la
//!   barra y no se podian tocar (v0.81.2); aqui se colocan contra ella y no
//!   debajo de nada.
//! - **La lista de los marcadores que hay**, debajo de la tira (Android
//!   v0.200, `ElegirEmojiDeMarca`): una fila por marcador, que lleva a el, y
//!   su papelera, que lo quita de un clic. Antes solo se quitaban con el
//!   derecho sobre su punto, y eso no lo encontraba nadie.
//! - **Sin la X al final de la tira** (Android e91d9387, el usuario: «para
//!   cerrar se toca el mismo boton del marcador»): en su sitio, fijo, **el
//!   ojito** que ensena y esconde la lista, el mismo que el de los marcos y
//!   recordado en toda la aplicacion (`crate::listas_del_visor`). Con la
//!   lista escondida, [`Riel::con_lista`] la quita.
//! - **«Tomar», la cuarta opcion de la isla** (Android 18c99979, el usuario:
//!   «que este en la barra lateral como una cuarta opcion»): solo donde se
//!   puede tomar, el lector de PDF y el de Word o PowerPoint maquetado
//!   ([`Riel::colocar_con_tomar`]); los demas visores se quedan con sus tres.
//!
//! Todo va en pixeles de la VENTANA (0,0 en su esquina), no del escritorio:
//! quien llama resta el origen de la ventana al punto del raton.

use pindesk_geom::{Punto, Rect};

/// Lado de un boton de la isla, en pixeles logicos: el de la barra.
const LADO_BOTON: u32 = 36;
/// Aire entre el borde de la ventana y la isla.
const BORDE: u32 = 16;
/// Relleno de la isla alrededor de sus botones.
const RELLENO: u32 = 4;
/// Lo que ocupa cada punto a lo alto. Menos que en el movil (38 dp): un
/// raton apunta mejor que un dedo, y asi caben las 24 en un portatil.
const PASO: u32 = 30;
/// Diametro de un punto en reposo, con el raton en el riel y el elegido.
pub const PUNTO_REPOSO: u32 = 20;
pub const PUNTO_CERCA: u32 = 26;
pub const PUNTO_ELEGIDO: u32 = 44;
/// Cuanto se adelanta el elegido hacia dentro de la pantalla.
pub const SALTO: u32 = 40;
/// Una celda de la tira de emoticonos.
const CELDA_TIRA: u32 = 40;
/// El alto de una fila de la lista de marcadores, y su ancho minimo.
pub const FILA_LISTA: u32 = 34;
const ANCHO_LISTA: u32 = 300;

/// Lo que hay bajo un punto de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinoRiel {
    /// El boton de poner una marca.
    PonerMarca,
    /// El boton de la hojita.
    Hojita,
    /// El marco para imprimir (`marco_imprimir` de la app).
    Imprimir,
    /// «Tomar» del documento, debajo del marco (solo en los riels que lo
    /// llevan, [`Riel::colocar_con_tomar`]).
    Tomar,
    /// El punto de la marca `i` (en el orden del riel).
    Marca(usize),
    /// El emoticono `i` de la tira.
    Emoji(usize),
    /// El ojito del final de la tira: ensenar o esconder la lista de los
    /// marcadores.
    OjoDeLaLista,
    /// La fila `i` de la lista de marcadores: ir a esa marca.
    IrAMarca(usize),
    /// La papelera de la fila `i`: quitar esa marca.
    QuitarMarca(usize),
    /// Dentro del riel o de la tira pero fuera de todo boton: no es del
    /// lienzo (un clic ahi no puede dejar un punto de tinta), pero no hace
    /// nada.
    Hueco,
    /// Fuera: le toca al lienzo.
    Fuera,
}

/// El riel ya colocado para una ventana, una escala y un numero de marcas.
#[derive(Debug, Clone, PartialEq)]
pub struct Riel {
    /// La isla de los tres botones.
    pub isla: Rect,
    pub poner_marca: Rect,
    pub hojita: Rect,
    /// El marco para imprimir, debajo del lapiz.
    pub imprimir: Rect,
    /// «Tomar», debajo del marco, en los visores donde se puede tomar.
    pub tomar: Option<Rect>,
    /// La columna de los puntos (vacia sin marcas).
    pub columna: Rect,
    /// El centro de cada punto, en el orden del riel.
    pub puntos: Vec<Punto>,
    /// La tira de emoticonos, si esta abierta: su marco, cada celda y el
    /// ojito del final.
    pub tira: Option<Tira>,
    pub escala_por_cien: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tira {
    pub marco: Rect,
    pub celdas: Vec<Rect>,
    /// El ojito de la lista, fijo al final de la tira.
    pub ojo: Rect,
    /// La lista de los marcadores que hay (vacia sin marcas): su marco y,
    /// de cada fila (en el orden del riel), la fila y su papelera. Si no
    /// caben todas, las primeras.
    pub lista: Option<Rect>,
    pub filas: Vec<(Rect, Rect)>,
}

fn e(v: u32, escala_por_cien: u32) -> u32 {
    (v * escala_por_cien.max(1) / 100).max(1)
}

/// **Lo que la isla del riel ocupa arriba a la derecha** de una ventana, en
/// pixeles fisicos: el ancho desde el borde derecho (con su aire y 8 mas de
/// hueco) y hasta donde baja desde arriba. Lo que va arriba —la barra de
/// herramientas (`CajaHerramientas::barra_superior_junto_al_riel`)— lo deja
/// libre para no pisarla.
pub fn reserva_de_la_isla(escala_por_cien: u32) -> (u32, u32) {
    let px = |v: u32| e(v, escala_por_cien);
    let ancho_isla = px(LADO_BOTON) + 2 * px(RELLENO);
    let alto_isla = 3 * px(LADO_BOTON) + 2 * px(RELLENO);
    (px(BORDE) + ancho_isla + px(8), px(BORDE) + alto_isla)
}

impl Riel {
    /// Coloca el riel en una ventana de `ancho` x `alto`. `bajo_la_barra` es
    /// la y (de ventana) del borde de abajo de la barra de herramientas: la
    /// tira de emoticonos se pone ahi. `emojis` es cuantos lleva la tira.
    pub fn colocar(
        ancho: u32,
        alto: u32,
        escala_por_cien: u32,
        cuantas: usize,
        tira_abierta: bool,
        emojis: usize,
        bajo_la_barra: i32,
    ) -> Riel {
        Self::colocar_con(
            ancho,
            alto,
            escala_por_cien,
            (cuantas, emojis),
            tira_abierta,
            bajo_la_barra,
            false,
        )
    }

    /// Como [`Riel::colocar`], con **«Tomar» como cuarto boton** de la isla,
    /// debajo del marco (Android `RielDelVisor` con `onTomar`): los puntos
    /// de las marcas bajan con ella.
    pub fn colocar_con_tomar(
        ancho: u32,
        alto: u32,
        escala_por_cien: u32,
        cuantas: usize,
        tira_abierta: bool,
        emojis: usize,
        bajo_la_barra: i32,
    ) -> Riel {
        Self::colocar_con(
            ancho,
            alto,
            escala_por_cien,
            (cuantas, emojis),
            tira_abierta,
            bajo_la_barra,
            true,
        )
    }

    fn colocar_con(
        ancho: u32,
        alto: u32,
        escala_por_cien: u32,
        (cuantas, emojis): (usize, usize),
        tira_abierta: bool,
        bajo_la_barra: i32,
        con_tomar: bool,
    ) -> Riel {
        let px = |v: u32| e(v, escala_por_cien);
        let lado = px(LADO_BOTON);
        let relleno = px(RELLENO);
        let ancho_isla = lado + 2 * relleno;
        let botones = if con_tomar { 4 } else { 3 };
        let isla = Rect {
            x: ancho as i32 - (px(BORDE) + ancho_isla) as i32,
            y: px(BORDE) as i32,
            ancho: ancho_isla,
            alto: botones * lado + 2 * relleno,
        };
        let poner_marca = Rect {
            x: isla.x + relleno as i32,
            y: isla.y + relleno as i32,
            ancho: lado,
            alto: lado,
        };
        let hojita = Rect {
            y: poner_marca.abajo(),
            ..poner_marca
        };
        let imprimir = Rect {
            y: hojita.abajo(),
            ..poner_marca
        };
        let tomar = con_tomar.then_some(Rect {
            y: imprimir.abajo(),
            ..poner_marca
        });
        // Los puntos, debajo de la isla. Si no caben al paso de siempre se
        // aprietan: las 24 tienen que verse enteras, porque una marca que no
        // se ve en el riel es una marca que no existe.
        let arriba = isla.abajo() + px(12) as i32;
        let hueco = (alto as i32 - arriba - px(BORDE) as i32).max(0) as u32;
        let paso = if cuantas == 0 {
            px(PASO)
        } else {
            px(PASO).min(hueco / cuantas as u32).max(1)
        };
        let centro_x = isla.x + (ancho_isla / 2) as i32;
        let puntos: Vec<Punto> = (0..cuantas)
            .map(|i| Punto {
                x: centro_x,
                y: arriba + (paso * i as u32 + paso / 2) as i32,
            })
            .collect();
        let columna = if cuantas == 0 {
            Rect {
                x: isla.x,
                y: arriba,
                ancho: 0,
                alto: 0,
            }
        } else {
            Rect {
                x: isla.x,
                y: arriba,
                ancho: ancho_isla,
                alto: paso * cuantas as u32,
            }
        };
        let tira = tira_abierta.then(|| {
            let celda = px(CELDA_TIRA);
            let n = emojis as u32 + 1;
            let ancho_tira = n * celda + 2 * relleno;
            let marco = Rect {
                x: (ancho as i32 - ancho_tira as i32) / 2,
                y: bajo_la_barra + px(8) as i32,
                ancho: ancho_tira,
                alto: celda + 2 * relleno,
            };
            let celda_en = |i: u32| Rect {
                x: marco.x + (relleno + i * celda) as i32,
                y: marco.y + relleno as i32,
                ancho: celda,
                alto: celda,
            };
            // La lista, debajo de la tira y centrada con ella.
            let fila = px(FILA_LISTA);
            let ancho_lista = ancho_tira
                .max(px(ANCHO_LISTA))
                .min(ancho.saturating_sub(2 * px(BORDE)));
            let arriba_lista = marco.abajo() + px(6) as i32;
            let caben = ((alto as i32 - arriba_lista - px(BORDE) as i32 - 2 * relleno as i32).max(0)
                as u32
                / fila) as usize;
            let n = cuantas.min(caben);
            let lista = (n > 0).then(|| Rect {
                x: (ancho as i32 - ancho_lista as i32) / 2,
                y: arriba_lista,
                ancho: ancho_lista,
                alto: n as u32 * fila + 2 * relleno,
            });
            let filas = lista
                .map(|l| {
                    (0..n as u32)
                        .map(|i| {
                            let f = Rect {
                                x: l.x + relleno as i32,
                                y: l.y + (relleno + i * fila) as i32,
                                ancho: l.ancho - 2 * relleno,
                                alto: fila,
                            };
                            let quitar = Rect {
                                x: f.derecha() - fila as i32,
                                ancho: fila,
                                ..f
                            };
                            (f, quitar)
                        })
                        .collect()
                })
                .unwrap_or_default();
            Tira {
                marco,
                celdas: (0..emojis as u32).map(celda_en).collect(),
                ojo: celda_en(emojis as u32),
                lista,
                filas,
            }
        });
        Riel {
            isla,
            poner_marca,
            hojita,
            imprimir,
            tomar,
            columna,
            puntos,
            tira,
            escala_por_cien,
        }
    }

    /// **Con la lista de los marcadores a la vista o escondida** (su ojito,
    /// `crate::listas_del_visor`): escondida, la tira se queda sin lista.
    pub fn con_lista(mut self, a_la_vista: bool) -> Riel {
        if !a_la_vista && let Some(t) = &mut self.tira {
            t.lista = None;
            t.filas.clear();
        }
        self
    }

    /// Que hay bajo `p` (pixeles de ventana).
    pub fn destino(&self, p: Punto) -> DestinoRiel {
        if let Some(t) = &self.tira {
            if let Some(i) = t.celdas.iter().position(|c| c.contiene(p)) {
                return DestinoRiel::Emoji(i);
            }
            if t.ojo.contiene(p) {
                return DestinoRiel::OjoDeLaLista;
            }
            for (i, (fila, quitar)) in t.filas.iter().enumerate() {
                if quitar.contiene(p) {
                    return DestinoRiel::QuitarMarca(i);
                }
                if fila.contiene(p) {
                    return DestinoRiel::IrAMarca(i);
                }
            }
            if t.lista.is_some_and(|l| l.contiene(p)) {
                return DestinoRiel::Hueco;
            }
            if t.marco.contiene(p) {
                return DestinoRiel::Hueco;
            }
        }
        if self.poner_marca.contiene(p) {
            return DestinoRiel::PonerMarca;
        }
        if self.hojita.contiene(p) {
            return DestinoRiel::Hojita;
        }
        if self.imprimir.contiene(p) {
            return DestinoRiel::Imprimir;
        }
        if self.tomar.is_some_and(|t| t.contiene(p)) {
            return DestinoRiel::Tomar;
        }
        if self.isla.contiene(p) {
            return DestinoRiel::Hueco;
        }
        if let Some(i) = self.marca_en(p) {
            return DestinoRiel::Marca(i);
        }
        DestinoRiel::Fuera
    }

    /// El punto de la columna a esa altura, como `Lectura.puntoBajoElDedo`
    /// del movil: dentro de la columna, el mas cercano. Se reparte la altura
    /// entera y no solo el redondel, porque apuntar a un punto de 20 px con
    /// el raton en marcha es mas dificil de lo que parece.
    pub fn marca_en(&self, p: Punto) -> Option<usize> {
        if self.puntos.is_empty() || !self.columna.contiene(p) {
            return None;
        }
        self.puntos
            .iter()
            .enumerate()
            .min_by_key(|(_, c)| (c.y - p.y).abs())
            .map(|(i, _)| i)
    }

    /// Lo que ocupa todo lo que pinta el riel: sirve para saber que hay que
    /// repintar la interfaz al cambiar lo que tiene el raton encima.
    pub fn contiene(&self, p: Punto) -> bool {
        !matches!(self.destino(p), DestinoRiel::Fuera)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn riel(cuantas: usize, tira: bool) -> Riel {
        Riel::colocar(1600, 900, 100, cuantas, tira, 12, 60)
    }

    #[test]
    fn la_reserva_cubre_la_isla_entera_a_cualquier_escala() {
        for escala in [100, 125, 150, 200, 300] {
            let r = Riel::colocar(1000, 700, escala, 0, false, 12, 60);
            let (ancho, abajo) = reserva_de_la_isla(escala);
            assert!(1000 - ancho as i32 <= r.isla.x, "{escala}: {r:?}");
            assert_eq!(abajo as i32, r.isla.abajo(), "{escala}");
        }
    }

    #[test]
    fn la_lista_de_la_tira_lleva_a_cada_marca_y_la_quita() {
        let r = riel(3, true);
        let t = r.tira.as_ref().unwrap();
        let l = t.lista.unwrap();
        assert!(l.y >= t.marco.abajo(), "debajo de la tira");
        assert_eq!(t.filas.len(), 3);
        let centro = |c: Rect| Punto {
            x: c.x + c.ancho as i32 / 2,
            y: c.y + c.alto as i32 / 2,
        };
        for (i, (fila, quitar)) in t.filas.iter().enumerate() {
            assert_eq!(
                r.destino(Punto {
                    x: fila.x + 10,
                    y: centro(*fila).y
                }),
                DestinoRiel::IrAMarca(i)
            );
            assert_eq!(r.destino(centro(*quitar)), DestinoRiel::QuitarMarca(i));
            assert!(quitar.derecha() <= fila.derecha() && l.contiene(centro(*quitar)));
        }
        // Casos negativos: sin marcas no hay lista; con la tira cerrada, tampoco.
        assert!(riel(0, true).tira.unwrap().lista.is_none());
        assert!(riel(3, false).tira.is_none());
        // En una ventana baja, las que caben y sin salirse.
        let bajo = Riel::colocar(1600, 260, 100, 24, true, 12, 60);
        let t = bajo.tira.unwrap();
        assert!(!t.filas.is_empty() && t.filas.len() < 24);
        assert!(t.lista.unwrap().abajo() <= 260);
    }

    #[test]
    fn el_riel_va_a_la_derecha_y_no_se_sale_de_la_ventana() {
        let r = riel(3, false);
        assert!(r.isla.derecha() <= 1600);
        assert!(
            r.isla.x > 1600 - 100,
            "pegado al borde derecho: {:?}",
            r.isla
        );
        for p in &r.puntos {
            assert!(p.x > 1500 && p.y < 900);
        }
    }

    #[test]
    fn cada_boton_y_cada_punto_dicen_lo_que_son() {
        let r = riel(3, false);
        let centro = |c: Rect| Punto {
            x: c.x + c.ancho as i32 / 2,
            y: c.y + c.alto as i32 / 2,
        };
        assert_eq!(r.destino(centro(r.poner_marca)), DestinoRiel::PonerMarca);
        assert_eq!(r.destino(centro(r.hojita)), DestinoRiel::Hojita);
        assert_eq!(r.destino(centro(r.imprimir)), DestinoRiel::Imprimir);
        for (i, p) in r.puntos.iter().enumerate() {
            assert_eq!(r.destino(*p), DestinoRiel::Marca(i));
        }
    }

    #[test]
    fn el_lienzo_sigue_siendo_del_lienzo() {
        let r = riel(3, false);
        assert_eq!(r.destino(Punto { x: 800, y: 450 }), DestinoRiel::Fuera);
        // Debajo de la ultima marca ya no hay riel.
        let ultima = *r.puntos.last().unwrap();
        assert_eq!(
            r.destino(Punto {
                x: ultima.x,
                y: ultima.y + 200
            }),
            DestinoRiel::Fuera
        );
        // Sin marcas, la columna no coge nada.
        let vacio = riel(0, false);
        assert!(vacio.puntos.is_empty());
        assert_eq!(
            vacio.destino(Punto {
                x: vacio.isla.x + 10,
                y: vacio.isla.abajo() + 30
            }),
            DestinoRiel::Fuera
        );
    }

    #[test]
    fn las_veinticuatro_caben_en_una_ventana_baja() {
        let r = Riel::colocar(1366, 500, 100, 24, false, 12, 60);
        assert_eq!(r.puntos.len(), 24);
        assert!(r.puntos.last().unwrap().y < 500);
        // Y cada una sigue siendo alcanzable por separado.
        for (i, p) in r.puntos.iter().enumerate() {
            assert_eq!(r.marca_en(*p), Some(i));
        }
    }

    #[test]
    fn la_tira_sale_debajo_de_la_barra_y_no_detras() {
        let r = riel(0, true);
        let t = r.tira.as_ref().unwrap();
        assert!(
            t.marco.y >= 60,
            "la barra acaba en 60 y la tira empieza en {}",
            t.marco.y
        );
        assert_eq!(t.celdas.len(), 12);
        let c = t.celdas[4];
        assert_eq!(
            r.destino(Punto {
                x: c.x + 5,
                y: c.y + 5
            }),
            DestinoRiel::Emoji(4)
        );
        assert_eq!(
            r.destino(Punto {
                x: t.ojo.x + 5,
                y: t.ojo.y + 5
            }),
            DestinoRiel::OjoDeLaLista
        );
        // El ojito, al final de la tira y dentro de ella.
        assert!(t.celdas.iter().all(|c| c.derecha() <= t.ojo.x));
        assert!(t.ojo.derecha() <= t.marco.derecha());
        // Cerrada, ahi vuelve a estar el lienzo.
        let cerrada = riel(0, false);
        assert_eq!(
            cerrada.destino(Punto {
                x: c.x + 5,
                y: c.y + 5
            }),
            DestinoRiel::Fuera
        );
    }

    /// `losEmoticonosDeLosMarcadoresNoTienenX` y
    /// `elOjitoDeLosMarcadoresEsElMismoYQuedaFijoAlFinal`: con la lista
    /// escondida no hay filas, y el ojito sigue en su sitio.
    #[test]
    fn el_ojito_esconde_la_lista_de_los_marcadores_sin_moverse() {
        let con = riel(5, true);
        let sin = riel(5, true).con_lista(false);
        let (t, u) = (con.tira.as_ref().unwrap(), sin.tira.as_ref().unwrap());
        assert_eq!(t.filas.len(), 5);
        assert!(u.lista.is_none() && u.filas.is_empty());
        assert_eq!(t.ojo, u.ojo, "el ojito no se mueve");
        assert_eq!(t.celdas, u.celdas);
        // Donde estaba la primera fila ya es del documento.
        let f = t.filas[0].0;
        assert_eq!(
            sin.destino(Punto {
                x: f.x + 10,
                y: f.y + 5
            }),
            DestinoRiel::Fuera
        );
        // A la vista, igual que sin pedir nada.
        assert_eq!(riel(5, true).con_lista(true), con);
    }

    /// Android `InterfazUnificadaDeLosVisoresTest`, «Tomar» en el riel: la
    /// cuarta opcion, debajo del marco, solo donde se puede tomar.
    #[test]
    fn tomar_es_la_cuarta_opcion_del_riel_solo_donde_se_puede_tomar() {
        let tres = riel(3, false);
        let cuatro = Riel::colocar_con_tomar(1600, 900, 100, 3, false, 12, 60);
        let t = cuatro.tomar.expect("el boton de Tomar");
        let centro = |c: Rect| Punto {
            x: c.x + c.ancho as i32 / 2,
            y: c.y + c.alto as i32 / 2,
        };
        // Debajo del marco, del mismo tamano, dentro de la isla.
        assert_eq!(t.y, cuatro.imprimir.abajo());
        assert_eq!(
            (t.x, t.ancho, t.alto),
            (
                cuatro.imprimir.x,
                cuatro.imprimir.ancho,
                cuatro.imprimir.alto
            )
        );
        assert!(t.abajo() <= cuatro.isla.abajo());
        assert_eq!(cuatro.destino(centro(t)), DestinoRiel::Tomar);
        // Los otros tres, donde estaban.
        assert_eq!(
            (cuatro.poner_marca, cuatro.hojita, cuatro.imprimir),
            (tres.poner_marca, tres.hojita, tres.imprimir)
        );
        assert_eq!(
            cuatro.destino(centro(cuatro.imprimir)),
            DestinoRiel::Imprimir
        );
        // Los puntos de las marcas bajan con la isla y siguen siendo suyos.
        assert!(cuatro.columna.y >= cuatro.isla.abajo());
        for (i, p) in cuatro.puntos.iter().enumerate() {
            assert!(p.y > t.abajo());
            assert_eq!(cuatro.destino(*p), DestinoRiel::Marca(i));
        }
        // Caso negativo: en los demas visores no hay cuarto boton, y ahi es
        // ya lo de debajo de la isla.
        assert!(tres.tomar.is_none());
        assert_ne!(tres.destino(centro(t)), DestinoRiel::Tomar);
        // Las veinticuatro siguen cabiendo en una ventana baja.
        let bajo = Riel::colocar_con_tomar(1366, 500, 100, 24, false, 12, 60);
        assert_eq!(bajo.puntos.len(), 24);
        assert!(bajo.puntos.last().unwrap().y < 500);
    }

    #[test]
    fn a_doble_escala_todo_mide_el_doble() {
        let uno = Riel::colocar(3000, 2000, 100, 2, false, 12, 60);
        let dos = Riel::colocar(3000, 2000, 200, 2, false, 12, 60);
        assert_eq!(dos.poner_marca.ancho, uno.poner_marca.ancho * 2);
    }
}
