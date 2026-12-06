//! **La lista del panel lateral del chat**, sin ventana: donde cae cada cosa
//! del cajon de dentro de la ventana (`pindesk_ui::cajon_lateral`): la
//! cabecera con su boton de cerrar, el buscador, las acciones del chat (lo
//! que era el menu de los tres puntos) y, por secciones, Cuadernos, Clases
//! grabadas y Reuniones, con las secciones vacias y su fila que lo dice
//! ([`Opciones`]); que hay bajo el raton, la rueda y la entrada
//! deslizandose (y la salida, reversible a medias).
//!
//! Nacio como la barra de soltar que salia del borde de la pantalla al
//! arrastrar algo del chat (22-nov-2026). **Esa barra ya no existe**
//! (29-nov-2026, el dueno: «cuando arrastro un archivo no debe aparecer;
//! arrastro para mandarlo a otra aplicacion, no para ordenarlo dentro de
//! PinDesk»): arrastrar una burbuja fuera de la ventana es el arrastre de
//! siempre a otro programa, y el unico panel lateral es el cajon.
//!
//! Quien pinta es la app (`ventana_chat::lista_lateral`); aqui solo
//! cuentas, para probarlas sin ventana. Todo en pixeles de la ventana del
//! panel.

use pindesk_geom::{Punto, Rect};

/// Lo ancho del panel, en pixeles logicos (como un panel de Telegram).
pub const ANCHO_LOGICO: u32 = 300;
/// Lo que se deja al lado de dentro para la sombra (transparente).
pub const SOMBRA_LOGICA: u32 = 22;
/// El margen de dentro del panel.
const MARGEN: u32 = 10;
/// La cabecera: el titulo y el boton de cerrar.
const CABEZA: u32 = 44;
/// El titulo de una seccion.
const SECCION: u32 = 30;
/// Una fila de cuaderno o clase: el sello, el nombre y lo que lleva.
const FILA: u32 = 60;
/// Lo que separa dos filas.
const HUECO: u32 = 4;
/// Una accion del chat en el panel (lo del menu de los tres puntos de
/// antes): una fila como las de un menu.
const FILA_ACCION: u32 = 40;
/// La caja de buscar del panel abierto a mano.
const BUSCADOR: u32 = 40;
/// La fila que dice que una seccion esta vacia.
const FILA_VACIA: u32 = 36;
/// Un boton de la cabecera (cerrar, fijar).
const BOTON: u32 = 34;
/// Lo que baja la lista cada muesca de la rueda (120 de Windows).
const PASO_RUEDA: i32 = 72;
/// Lo que separa lo fijo de la lista.
const SEPARACION: u32 = 10;
/// Lo que tarda en entrar y en irse, entera.
pub const ENTRAR_MS: u64 = 220;
pub const SALIR_MS: u64 = 170;

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien / 100
}

/// De que lado de la pantalla sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// Lo que es cada caja de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puesto {
    /// El titulo de la seccion `n` (de las que se pasaron, vacias incluidas).
    Seccion(usize),
    /// El destino `k`, numerado como los paso quien llama: los de cada
    /// seccion, en orden.
    Destino(usize),
    /// La fila que dice que la seccion `n` no tiene nada (solo con
    /// [`Opciones::vacias`]).
    Vacia(usize),
    /// El titulo de las acciones del chat (solo con [`Opciones::acciones`]).
    Acciones,
    /// La accion `n` del chat, numerada aparte de los destinos.
    Accion(usize),
    /// La fila que dice que no hay nada que ensenar (solo con
    /// [`Opciones::nada`] y sin ningun destino en las secciones).
    Nada,
}

/// **Como se arma** el panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Opciones {
    /// La caja de buscar, bajo la cabecera.
    pub buscador: bool,
    /// Cuantos botones lleva la cabecera, de fuera hacia dentro (cerrar,
    /// fijar).
    pub botones: usize,
    /// Las secciones vacias salen: su titulo y una fila que lo dice.
    pub vacias: bool,
    /// Cuantas acciones del chat van arriba de la lista, con su titulo
    /// (ninguna: ni el titulo).
    pub acciones: usize,
    /// Sin ningun destino en las secciones, una fila lo dice
    /// ([`Puesto::Nada`]): el panel dentro de un chat que aun no tiene
    /// cuadernos, clases ni reuniones (Android afb3ef4d).
    pub nada: bool,
}

/// **Donde cae cada cosa** en el panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disposicion {
    pub lado: Lado,
    /// El panel, sin la sombra.
    pub panel: Rect,
    /// La cabecera con el titulo (sin sus botones).
    pub cabeza: Rect,
    /// Los botones de la cabecera, del borde de fuera hacia dentro.
    pub botones: Vec<Rect>,
    /// La caja de buscar, si la lleva.
    pub buscador: Option<Rect>,
    /// La parte que se desplaza.
    pub lista: Rect,
    /// Lo de la lista, con `y` desde lo alto del contenido (sin desplazar).
    pub contenido: Vec<(Rect, Puesto)>,
    pub alto_contenido: i32,
    escala: u32,
}

impl Disposicion {
    /// Para un panel de `ancho`×`alto` (con el sitio de su sombra) con sus
    /// [`Opciones`] y `secciones[n]` destinos en la seccion `n`.
    pub fn con(
        ancho: u32,
        alto: u32,
        lado: Lado,
        escala_por_cien: u32,
        opciones: Opciones,
        secciones: &[usize],
    ) -> Disposicion {
        let s = |v: u32| e(v, escala_por_cien);
        let sombra = s(SOMBRA_LOGICA).min(ancho);
        let panel = Rect {
            x: match lado {
                Lado::Derecha => sombra as i32,
                Lado::Izquierda => 0,
            },
            y: 0,
            ancho: ancho - sombra,
            alto,
        };
        let margen = s(MARGEN) as i32;
        let x = panel.x + margen;
        let w = panel.ancho.saturating_sub(2 * s(MARGEN));
        let mut cabeza = Rect {
            x,
            y: margen,
            ancho: w,
            alto: s(CABEZA),
        };
        // Los botones, del borde de fuera hacia dentro: el de cerrar,
        // lo mas a mano del borde de fuera.
        let lado_boton = s(BOTON).min(cabeza.alto);
        let botones: Vec<Rect> = (0..opciones.botones)
            .map(|k| {
                let k = k as i32 + 1;
                let bx = match lado {
                    Lado::Derecha => cabeza.derecha() - k * lado_boton as i32,
                    Lado::Izquierda => cabeza.x + (k - 1) * lado_boton as i32,
                };
                Rect {
                    x: bx,
                    y: cabeza.y + (cabeza.alto as i32 - lado_boton as i32) / 2,
                    ancho: lado_boton,
                    alto: lado_boton,
                }
            })
            .collect();
        let ocupado = (lado_boton * opciones.botones as u32).min(cabeza.ancho);
        cabeza.ancho -= ocupado;
        if lado == Lado::Izquierda {
            cabeza.x += ocupado as i32;
        }
        let mut y = cabeza.abajo();
        let buscador = opciones.buscador.then(|| {
            let r = Rect {
                x,
                y,
                ancho: w,
                alto: s(BUSCADOR),
            };
            y += (s(BUSCADOR) + s(SEPARACION)) as i32;
            r
        });
        y += s(SEPARACION) as i32;
        let lista = Rect {
            x,
            y,
            ancho: w,
            alto: (alto as i32 - margen - y).max(0) as u32,
        };
        let mut contenido = Vec::new();
        let mut k = 0;
        let mut cy = 0i32;
        if opciones.acciones > 0 {
            contenido.push((
                Rect {
                    x,
                    y: cy,
                    ancho: w,
                    alto: s(SECCION),
                },
                Puesto::Acciones,
            ));
            cy += s(SECCION) as i32;
            for n in 0..opciones.acciones {
                contenido.push((
                    Rect {
                        x,
                        y: cy,
                        ancho: w,
                        alto: s(FILA_ACCION),
                    },
                    Puesto::Accion(n),
                ));
                cy += (s(FILA_ACCION) + s(HUECO)) as i32;
            }
            cy += s(HUECO) as i32;
        }
        if opciones.nada && secciones.iter().all(|&n| n == 0) {
            contenido.push((
                Rect {
                    x,
                    y: cy,
                    ancho: w,
                    alto: s(FILA_VACIA),
                },
                Puesto::Nada,
            ));
            cy += (s(FILA_VACIA) + s(HUECO)) as i32;
        }
        for (n, &cuantos) in secciones.iter().enumerate() {
            if cuantos == 0 && !opciones.vacias {
                continue;
            }
            contenido.push((
                Rect {
                    x,
                    y: cy,
                    ancho: w,
                    alto: s(SECCION),
                },
                Puesto::Seccion(n),
            ));
            cy += s(SECCION) as i32;
            if cuantos == 0 {
                contenido.push((
                    Rect {
                        x,
                        y: cy,
                        ancho: w,
                        alto: s(FILA_VACIA),
                    },
                    Puesto::Vacia(n),
                ));
                cy += (s(FILA_VACIA) + s(HUECO)) as i32;
            }
            for _ in 0..cuantos {
                contenido.push((
                    Rect {
                        x,
                        y: cy,
                        ancho: w,
                        alto: s(FILA),
                    },
                    Puesto::Destino(k),
                ));
                k += 1;
                cy += (s(FILA) + s(HUECO)) as i32;
            }
            cy += s(HUECO) as i32;
        }
        Disposicion {
            lado,
            panel,
            cabeza,
            botones,
            buscador,
            lista,
            contenido,
            alto_contenido: cy,
            escala: escala_por_cien,
        }
    }

    /// El boton de la cabecera bajo `p` (su numero en [`Self::botones`]).
    pub fn boton_en(&self, p: Punto) -> Option<usize> {
        self.botones.iter().position(|r| r.contiene(p))
    }

    /// Si `p` cae en la caja de buscar.
    pub fn en_el_buscador(&self, p: Punto) -> bool {
        self.buscador.is_some_and(|r| r.contiene(p))
    }

    /// **La lista tras una vuelta de la rueda** (`delta`, 120 por muesca
    /// y positivo hacia arriba), sin salirse.
    pub fn con_rueda(&self, scroll: i32, delta: i32) -> i32 {
        let paso = PASO_RUEDA * self.escala as i32 / 100;
        (scroll - delta * paso / 120).clamp(0, self.scroll_maximo())
    }

    /// Lo mas que se puede bajar la lista.
    pub fn scroll_maximo(&self) -> i32 {
        (self.alto_contenido - self.lista.alto as i32).max(0)
    }

    /// Una caja del contenido donde se ve en la ventana con `scroll`.
    pub fn a_la_ventana(&self, caja: Rect, scroll: i32) -> Rect {
        Rect {
            y: caja.y + self.lista.y - scroll,
            ..caja
        }
    }

    /// **El destino bajo `p`** (en la ventana): una fila de la lista que se
    /// ve (lo tapado por el borde de la lista no cuenta). Un titulo de
    /// seccion o el hueco entre dos no es ninguno.
    pub fn destino_en(&self, p: Punto, scroll: i32) -> Option<usize> {
        if !self.lista.contiene(p) {
            return None;
        }
        self.contenido.iter().find_map(|(r, que)| match que {
            Puesto::Destino(k) if self.a_la_ventana(*r, scroll).contiene(p) => Some(*k),
            _ => None,
        })
    }

    /// **La accion del chat bajo `p`** (en la ventana), si se ve: lo tapado
    /// por el borde de la lista no cuenta.
    pub fn accion_en(&self, p: Punto, scroll: i32) -> Option<usize> {
        if !self.lista.contiene(p) {
            return None;
        }
        self.contenido.iter().find_map(|(r, que)| match que {
            Puesto::Accion(n) if self.a_la_ventana(*r, scroll).contiene(p) => Some(*n),
            _ => None,
        })
    }

    /// Las cajas de la lista que se ven con `scroll`, ya en la ventana.
    pub fn a_la_vista(&self, scroll: i32) -> impl Iterator<Item = (Rect, Puesto)> + '_ {
        self.contenido.iter().filter_map(move |(r, que)| {
            let v = self.a_la_ventana(*r, scroll);
            (v.abajo() > self.lista.y && v.y < self.lista.abajo()).then_some((v, *que))
        })
    }
}

/// **La entrada y la salida deslizandose** desde el borde: reversible a
/// medias (soltar enseguida la devuelve desde donde iba, sin saltos).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Deslizamiento {
    entrando: bool,
    /// Lo que iba (0 fuera, 1 dentro, lineal) cuando se cambio de sentido.
    partida: f32,
    desde_ms: u64,
}

impl Deslizamiento {
    fn lineal(&self, ahora_ms: u64) -> f32 {
        let pasado = ahora_ms.saturating_sub(self.desde_ms) as f32;
        if self.entrando {
            (self.partida + pasado / ENTRAR_MS as f32).min(1.0)
        } else {
            (self.partida - pasado / SALIR_MS as f32).max(0.0)
        }
    }

    /// Que entre (si no lo estaba haciendo). Sin `animar` (las animaciones
    /// de Windows quitadas), del todo y ya.
    pub fn entrar(&mut self, ahora_ms: u64, animar: bool) {
        if self.entrando {
            return;
        }
        let p = if animar { self.lineal(ahora_ms) } else { 1.0 };
        *self = Deslizamiento {
            entrando: true,
            partida: p,
            desde_ms: ahora_ms,
        };
    }

    /// Que se vaya.
    pub fn salir(&mut self, ahora_ms: u64, animar: bool) {
        if !self.entrando {
            return;
        }
        let p = if animar { self.lineal(ahora_ms) } else { 0.0 };
        *self = Deslizamiento {
            entrando: false,
            partida: p,
            desde_ms: ahora_ms,
        };
    }

    pub fn entrando(&self) -> bool {
        self.entrando
    }

    /// Lo que se ve de ella, de 0 a 1, ya con su curva (sale rapido y
    /// frena al llegar; al irse, arranca suave y acelera).
    pub fn progreso(&self, ahora_ms: u64) -> f32 {
        let t = self.lineal(ahora_ms);
        1.0 - (1.0 - t).powi(3)
    }

    /// Si ya llego a donde iba (dentro del todo o fuera del todo).
    pub fn quieto(&self, ahora_ms: u64) -> bool {
        let t = self.lineal(ahora_ms);
        if self.entrando { t >= 1.0 } else { t <= 0.0 }
    }

    /// Si hay algo que ensenar (entrando, o yendose todavia).
    pub fn se_ve(&self, ahora_ms: u64) -> bool {
        self.entrando || self.lineal(ahora_ms) > 0.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// 20 cuadernos, ninguna clase y 3 reuniones, sin nada mas.
    fn disposicion() -> Disposicion {
        Disposicion::con(
            ANCHO_LOGICO + SOMBRA_LOGICA,
            800,
            Lado::Derecha,
            100,
            Opciones::default(),
            &[20, 0, 3],
        )
    }

    #[test]
    fn las_secciones_vacias_no_salen_sin_pedirlo() {
        let d = disposicion();
        // La sombra queda al lado de dentro (a la izquierda).
        assert_eq!(d.panel.x, SOMBRA_LOGICA as i32);
        assert!(d.lista.y > d.cabeza.abajo());
        let secciones: Vec<_> = d
            .contenido
            .iter()
            .filter_map(|(_, p)| match p {
                Puesto::Seccion(n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(secciones, vec![0, 2]);
        let destinos: Vec<_> = d
            .contenido
            .iter()
            .filter_map(|(_, p)| match p {
                Puesto::Destino(k) => Some(*k),
                _ => None,
            })
            .collect();
        // Numerados en su orden.
        assert_eq!(destinos, (0..23).collect::<Vec<_>>());
        assert!(d.scroll_maximo() > 0);
        // A la izquierda, la sombra va a la derecha.
        let i = Disposicion::con(322, 800, Lado::Izquierda, 100, Opciones::default(), &[1]);
        assert_eq!(i.panel.x, 0);
        assert_eq!(i.panel.ancho, 300);
    }

    #[test]
    fn el_destino_bajo_el_cursor_con_y_sin_desplazar() {
        let d = disposicion();
        let centro = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        // El titulo de la seccion no es un destino; la primera fila, si.
        let (titulo, _) = d.contenido[0];
        assert_eq!(d.destino_en(centro(d.a_la_ventana(titulo, 0)), 0), None);
        let (fila, que) = d.contenido[1];
        assert_eq!(que, Puesto::Destino(0));
        assert_eq!(d.destino_en(centro(d.a_la_ventana(fila, 0)), 0), Some(0));
        // Desplazada una fila entera, en el mismo sitio esta la siguiente.
        let paso = (FILA + HUECO) as i32;
        assert_eq!(d.destino_en(centro(d.a_la_ventana(fila, 0)), paso), Some(1));
        // Una fila tapada por la cabecera (desplazada hacia arriba) no cuenta.
        let tapado = Punto {
            x: d.lista.x + 5,
            y: d.lista.y - 2,
        };
        assert_eq!(d.destino_en(tapado, 600), None);
        // Fuera del panel (en la sombra), nada.
        assert_eq!(d.destino_en(Punto { x: 3, y: 400 }, 0), None);
        // Lo que se ve: nada por encima ni por debajo de la lista.
        assert!(
            d.a_la_vista(200)
                .all(|(r, _)| r.abajo() > d.lista.y && r.y < d.lista.abajo())
        );
    }

    /// El panel: cuatro secciones (3, vacia, 2 y vacia), con el buscador y
    /// dos botones.
    fn panel(lado: Lado) -> Disposicion {
        Disposicion::con(
            ANCHO_LOGICO + SOMBRA_LOGICA,
            800,
            lado,
            100,
            Opciones {
                buscador: true,
                botones: 2,
                vacias: true,
                acciones: 0,
                nada: false,
            },
            &[3, 0, 2, 0],
        )
    }

    #[test]
    fn el_panel_lleva_el_buscador_y_sus_botones_en_la_cabecera() {
        let d = panel(Lado::Derecha);
        let b = d.buscador.expect("con buscador");
        assert!(b.y >= d.cabeza.abajo() && d.lista.y > b.abajo());
        assert!(d.en_el_buscador(Punto {
            x: b.x + 5,
            y: b.y + 5
        }));
        assert!(!d.en_el_buscador(Punto {
            x: b.x + 5,
            y: d.lista.y + 5
        }));
        // Los botones, en la fila de la cabecera, el de cerrar al borde de
        // la pantalla; el titulo no se monta encima.
        assert_eq!(d.botones.len(), 2);
        assert!(d.botones[0].x > d.botones[1].x);
        assert_eq!(
            d.botones[0].derecha(),
            d.panel.x + d.panel.ancho as i32 - MARGEN as i32
        );
        assert!(d.cabeza.derecha() <= d.botones[1].x);
        let centro = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        assert_eq!(d.boton_en(centro(d.botones[0])), Some(0));
        assert_eq!(d.boton_en(centro(d.botones[1])), Some(1));
        assert_eq!(d.boton_en(centro(d.cabeza)), None);
        // A la izquierda, al reves: el de cerrar a la izquierda.
        let i = panel(Lado::Izquierda);
        assert!(i.botones[0].x < i.botones[1].x);
        assert!(i.cabeza.x >= i.botones[1].derecha());
        // Sin pedirlos, sin nada de eso.
        let s = disposicion();
        assert!(s.buscador.is_none() && s.botones.is_empty());
    }

    #[test]
    fn en_el_panel_las_secciones_vacias_dicen_que_no_hay() {
        let d = panel(Lado::Derecha);
        let puestos: Vec<Puesto> = d.contenido.iter().map(|(_, p)| *p).collect();
        assert_eq!(
            puestos,
            vec![
                Puesto::Seccion(0),
                Puesto::Destino(0),
                Puesto::Destino(1),
                Puesto::Destino(2),
                Puesto::Seccion(1),
                Puesto::Vacia(1),
                Puesto::Seccion(2),
                Puesto::Destino(3),
                Puesto::Destino(4),
                Puesto::Seccion(3),
                Puesto::Vacia(3),
            ]
        );
        // La fila de «no hay» no es un destino.
        let (vacia, _) = d.contenido[5];
        let centro = d.a_la_ventana(vacia, 0);
        let p = Punto {
            x: centro.x + 10,
            y: centro.y + centro.alto as i32 / 2,
        };
        assert_eq!(d.destino_en(p, 0), None);
        // Y la primera clase, el destino 3 (tras los tres chats).
        let (clase, _) = d.contenido[7];
        let c = d.a_la_ventana(clase, 0);
        assert_eq!(
            d.destino_en(
                Punto {
                    x: c.x + 10,
                    y: c.y + 10
                },
                0
            ),
            Some(3)
        );
    }

    #[test]
    fn las_acciones_del_chat_van_arriba_y_no_son_destinos() {
        let d = Disposicion::con(
            ANCHO_LOGICO + SOMBRA_LOGICA,
            800,
            Lado::Derecha,
            100,
            Opciones {
                buscador: true,
                botones: 1,
                vacias: true,
                acciones: 2,
                nada: false,
            },
            &[1, 0],
        );
        let puestos: Vec<Puesto> = d.contenido.iter().map(|(_, p)| *p).collect();
        assert_eq!(
            puestos,
            vec![
                Puesto::Acciones,
                Puesto::Accion(0),
                Puesto::Accion(1),
                Puesto::Seccion(0),
                Puesto::Destino(0),
                Puesto::Seccion(1),
                Puesto::Vacia(1),
            ]
        );
        let dentro = |r: Rect| Punto {
            x: r.x + 10,
            y: r.y + r.alto as i32 / 2,
        };
        let segunda = d.a_la_ventana(d.contenido[2].0, 0);
        assert_eq!(segunda.alto, FILA_ACCION);
        assert_eq!(d.accion_en(dentro(segunda), 0), Some(1));
        // Una accion no es un destino, ni un destino una accion.
        assert_eq!(d.destino_en(dentro(segunda), 0), None);
        let destino = d.a_la_ventana(d.contenido[4].0, 0);
        assert_eq!(d.destino_en(dentro(destino), 0), Some(0));
        assert_eq!(d.accion_en(dentro(destino), 0), None);
        // El titulo de las acciones tampoco es nada.
        let titulo = d.a_la_ventana(d.contenido[0].0, 0);
        assert_eq!(d.accion_en(dentro(titulo), 0), None);
        // Desplazada hasta taparla, ya no se pulsa.
        let tapada = d.a_la_ventana(d.contenido[1].0, 0);
        assert_eq!(d.accion_en(dentro(tapada), 500), None);
        // Sin acciones, ni su titulo.
        assert!(
            !disposicion()
                .contenido
                .iter()
                .any(|(_, p)| matches!(p, Puesto::Acciones | Puesto::Accion(_)))
        );
    }

    #[test]
    fn la_rueda_mueve_la_lista_sin_salirse() {
        let d = disposicion();
        let max = d.scroll_maximo();
        assert_eq!(d.con_rueda(0, -120), PASO_RUEDA);
        assert_eq!(d.con_rueda(PASO_RUEDA, 120), 0);
        assert_eq!(d.con_rueda(0, 120), 0);
        assert_eq!(d.con_rueda(max, -1200), max);
        // Sin nada que desplazar, quieta.
        let corta = Disposicion::con(322, 800, Lado::Derecha, 100, Opciones::default(), &[2]);
        assert_eq!(corta.con_rueda(0, -120), 0);
    }

    #[test]
    fn entra_deslizandose_y_vuelve_desde_donde_iba() {
        let mut d = Deslizamiento::default();
        assert!(!d.se_ve(0));
        d.entrar(1000, true);
        assert!(d.se_ve(1000));
        assert_eq!(d.progreso(1000), 0.0);
        let medio = d.progreso(1000 + ENTRAR_MS / 2);
        assert!(medio > 0.5 && medio < 1.0, "frena al llegar: {medio}");
        assert!(d.quieto(1000 + ENTRAR_MS));
        assert_eq!(d.progreso(1000 + ENTRAR_MS), 1.0);
        // Pedir entrar otra vez no la reinicia.
        d.entrar(1000 + ENTRAR_MS + 5, true);
        assert_eq!(d.progreso(1000 + ENTRAR_MS + 5), 1.0);
        // Soltar a medio camino: se va desde donde iba, sin saltar.
        let mut d = Deslizamiento::default();
        d.entrar(0, true);
        let antes = d.progreso(100);
        d.salir(100, true);
        assert!((d.progreso(100) - antes).abs() < 1e-5);
        assert!(!d.quieto(100));
        assert!(d.progreso(130) < antes);
        // Se va en menos de lo que tarda una salida entera.
        assert!(d.quieto(100 + SALIR_MS));
        assert!(!d.se_ve(100 + SALIR_MS));
        // Sin animaciones, de golpe.
        let mut d = Deslizamiento::default();
        d.entrar(0, false);
        assert!(d.quieto(0));
        assert_eq!(d.progreso(0), 1.0);
        d.salir(5, false);
        assert!(!d.se_ve(5));
    }
}
