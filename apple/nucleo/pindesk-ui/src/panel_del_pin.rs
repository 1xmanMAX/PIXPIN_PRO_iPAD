//! **Donde van el punto del estilo, su panel y la barra junto a un pin que
//! se anota** (12-dic-2026, el usuario: «con un pin de imagen, al elegir el
//! lapiz y editar, el puntito negro con las herramientas de edicion se queda
//! alejado de la zona de dibujo [...] Quiero que el punto este cerca, pegado
//! al ladito del pin como una barra lateral, no lejos; que su panel se siga
//! desplegando donde se despliega ahora, pero el punto cerca»).
//!
//! El pin lleva a un lado su riel (el lapiz y el marco, `riel_pin` de
//! `pindesk-pin`: a la derecha, a la izquierda si no cabe); el punto y su
//! panel van **al lado contrario** siempre que quepan. Si no caben mas que
//! del lado del riel, el punto baja bajo el riel, sin pisarlo.
//!
//! Antes el punto (el boton de quitar y sacar el panel,
//! [`crate::panel_lateral::boton_plegar`]) iba encima del panel, arriba a
//! su izquierda: con el panel a la izquierda del pin quedaba a casi 150 px
//! del borde, y con el panel a la derecha, en diagonal por encima de la
//! esquina. Ahora va **pegado al borde del pin** (2 px logicos: 2, 3 y 4 a
//! 100, 150 y 200 %), a la altura de su borde de arriba, y el panel cuelga
//! debajo de el en el mismo lado, como en el movil (`EditorAvanzadoDeVisor`:
//! el punto en el canto y el panel en columna bajo el). Si fuera del pin no
//! cabe en la pantalla, el punto va por dentro del borde.
//!
//! Y la barra de herramientas de anotar sigue arriba, salvo que tape el pin
//! (un pin arriba del todo): entonces se aparta ([`barra_sin_tapar`]).
//!
//! Todo en pixeles fisicos del escritorio virtual; `escala` es la del
//! monitor del pin (por cien).

use pindesk_geom::Rect;

use crate::panel_lateral::{ANCHO_LOGICO, PLEGAR_LOGICO, X_LOGICA, Y_LOGICA};

/// Lo que se separa el punto del borde del pin, logicos.
pub const PEGADO_LOGICO: u32 = 2;
/// Lo que se separa el panel del pin (el de siempre), logicos.
pub const HUECO_PANEL_LOGICO: u32 = 8;
/// Entre el punto y el panel que cuelga debajo, logicos.
pub const BAJO_EL_PUNTO_LOGICO: u32 = 8;
/// Entre la barra y lo que aparta (el pin, el punto, el panel), logicos.
pub const HUECO_BARRA_LOGICO: u32 = 8;
/// Lo menos que se deja al panel por debajo del punto: un pin abajo del
/// todo sube el punto antes que partir el panel en columnas.
pub const ALTO_MINIMO_PANEL_LOGICO: u32 = 240;
/// Lo que se deja libre bajo la barra para su desplegable (seis filas de
/// un grupo, con su relleno) cuando baja bajo el pin.
pub const RESERVA_MENU_LOGICA: u32 = 230;

fn px(v: u32, escala: u32) -> i32 {
    (v * escala / 100) as i32
}

/// De que lado del pin van el punto y su panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// La isla del riel del pin (`riel_pin::disponer` con el lapiz y el
/// marco): 36 de boton y 4 de relleno, logicos.
pub const ANCHO_RIEL_LOGICO: u32 = 44;
pub const ALTO_RIEL_LOGICO: u32 = 80;
/// Lo que se separa el riel del pin (`barra::SEPARACION_LOGICA`).
pub const SEPARACION_RIEL_LOGICA: u32 = 8;

/// **Donde esta el riel del pin**, la misma regla que `riel_pin::colocar`
/// (`pindesk-pin` lo comprueba en sus pruebas): a la derecha y alineado
/// arriba; a la izquierda si a la derecha se sale; y si tampoco, por
/// dentro del borde derecho. Nunca fuera del area de trabajo.
pub fn riel_del_pin(pin: Rect, trabajo: Rect, escala: u32) -> Rect {
    let (ancho, alto) = (px(ANCHO_RIEL_LOGICO, escala), px(ALTO_RIEL_LOGICO, escala));
    let separacion = px(SEPARACION_RIEL_LOGICA, escala);
    let derecha = pin.derecha() + separacion;
    let izquierda = pin.x - separacion - ancho;
    let x = if derecha + ancho <= trabajo.derecha() {
        derecha
    } else if izquierda >= trabajo.x {
        izquierda
    } else {
        pin.derecha() - separacion - ancho
    };
    let max_x = (trabajo.derecha() - ancho).max(trabajo.x);
    let max_y = (trabajo.abajo() - alto).max(trabajo.y);
    Rect {
        x: x.clamp(trabajo.x, max_x),
        y: pin.y.clamp(trabajo.y, max_y),
        ancho: ancho as u32,
        alto: alto as u32,
    }
}

/// El lado del pin en que queda su riel.
pub fn lado_del_riel(pin: Rect, trabajo: Rect, escala: u32) -> Lado {
    let r = riel_del_pin(pin, trabajo, escala);
    if r.x + r.ancho as i32 / 2 < pin.x + pin.ancho as i32 / 2 {
        Lado::Izquierda
    } else {
        Lado::Derecha
    }
}

/// **El lado del panel**: el contrario al del riel si cabe en la pantalla
/// (con el riel a la derecha, la izquierda, como hasta ahora); si no, el
/// otro; si no cabe en ninguno, el que tenga mas sitio.
pub fn lado_del_panel(pin: Rect, trabajo: Rect, escala: u32) -> Lado {
    let columna = px(HUECO_PANEL_LOGICO, escala) + px(ANCHO_LOGICO, escala);
    let cabe = |l: Lado| match l {
        Lado::Izquierda => pin.x - columna >= trabajo.x,
        Lado::Derecha => pin.derecha() + columna <= trabajo.derecha(),
    };
    let (primero, segundo) = match lado_del_riel(pin, trabajo, escala) {
        Lado::Derecha => (Lado::Izquierda, Lado::Derecha),
        Lado::Izquierda => (Lado::Derecha, Lado::Izquierda),
    };
    if cabe(primero) {
        primero
    } else if cabe(segundo) {
        segundo
    } else if pin.x - trabajo.x >= trabajo.derecha() - pin.derecha() {
        Lado::Izquierda
    } else {
        Lado::Derecha
    }
}

/// Donde quedan el punto y el panel junto al pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JuntoAlPin {
    pub lado: Lado,
    /// El punto va fuera del pin (hay sitio en la pantalla) o por dentro
    /// de su borde.
    pub por_fuera: bool,
    /// El rect del punto, plegado y desplegado.
    pub punto: Rect,
    /// El `area` que se le da a `PanelLateral::construir`: el panel cae a
    /// 16 de su izquierda y 60 de su arriba, bajo el punto.
    pub area_panel: Rect,
}

/// **El punto y el panel de un pin que se anota**. `barra`: el marco de la
/// barra de herramientas ya colocada ([`barra_sin_tapar`]); ni el punto ni
/// el panel se meten debajo.
pub fn colocar(pin: Rect, trabajo: Rect, barra: Rect, escala: u32) -> JuntoAlPin {
    let lado = lado_del_panel(pin, trabajo, escala);
    let l = px(PLEGAR_LOGICO, escala);
    let pegado = px(PEGADO_LOGICO, escala);
    let ancho = px(ANCHO_LOGICO, escala);
    let hueco = px(HUECO_BARRA_LOGICO, escala);
    let bajo = px(BAJO_EL_PUNTO_LOGICO, escala);
    let tope_x = |a: i32| (trabajo.derecha() - a).max(trabajo.x);

    // El punto: pegado por fuera si cabe; si no, por dentro del borde.
    let (x, por_fuera) = match lado {
        Lado::Izquierda => {
            let fuera = pin.x - pegado - l;
            if fuera >= trabajo.x {
                (fuera, true)
            } else {
                (pin.x.max(trabajo.x) + pegado, false)
            }
        }
        Lado::Derecha => {
            let fuera = pin.derecha() + pegado;
            if fuera + l <= trabajo.derecha() {
                (fuera, true)
            } else {
                (pin.derecha().min(trabajo.derecha()) - pegado - l, false)
            }
        }
    };
    let x = x.clamp(trabajo.x, tope_x(l));
    // El panel, donde iba: junto al pin, a su hueco de siempre.
    let x_panel = match lado {
        Lado::Izquierda => pin.x - px(HUECO_PANEL_LOGICO, escala) - ancho,
        Lado::Derecha => pin.derecha() + px(HUECO_PANEL_LOGICO, escala),
    }
    .clamp(trabajo.x, tope_x(ancho));

    // La columna del punto y el panel, para no meterse bajo la barra.
    let (c0, c1) = (x.min(x_panel), (x + l).max(x_panel + ancho));
    let pisa_x = barra.x < c1 && barra.derecha() > c0;

    // A la altura del borde de arriba del pin; mas arriba si debajo no
    // quedaria sitio para el panel.
    let minimo = px(ALTO_MINIMO_PANEL_LOGICO, escala);
    let mut y = pin.y.min(trabajo.abajo() - minimo - bajo - l);
    // Con la barra encima (arriba del todo), debajo de ella.
    if pisa_x && barra.y < y + l && barra.abajo() + hueco > y {
        y = barra.abajo() + hueco;
    }
    // Del lado del riel (no cabia al otro), bajo el riel.
    let riel = riel_del_pin(pin, trabajo, escala);
    let pisa_riel = riel.x < c1 && riel.derecha() > c0;
    if pisa_riel && riel.y < y + l && riel.abajo() + bajo > y {
        y = riel.abajo() + bajo;
    }
    let y = y.clamp(trabajo.y, (trabajo.abajo() - l).max(trabajo.y));
    let punto = Rect {
        x,
        y,
        ancho: l as u32,
        alto: l as u32,
    };

    // El panel cuelga bajo el punto; si la barra esta mas abajo (bajo el
    // pin), se para antes.
    let y_panel = punto.abajo() + bajo;
    let mut fondo = trabajo.abajo();
    if pisa_x && barra.y >= y_panel {
        fondo = fondo.min(barra.y - hueco);
    }
    let ax = x_panel - px(X_LOGICA, escala);
    let ay = y_panel - px(Y_LOGICA, escala);
    JuntoAlPin {
        lado,
        por_fuera,
        punto,
        area_panel: Rect {
            x: ax,
            y: ay,
            ancho: (trabajo.derecha() - ax).max(1) as u32,
            alto: (fondo - ay).max(1) as u32,
        },
    }
}

/// **La ventana que muestra el punto y el panel**: lo pintado
/// (`contenido`) con su sombra alrededor, pero sin meter la sombra en el
/// pin: la ventana se queda todos los clics de su rect, y si no el borde
/// del pin dejaba de dibujar. Lo pintado si puede entrar (el punto por
/// dentro del borde, o el desplegable de colores).
pub fn ventana(contenido: Rect, sombra: i32, pin: Rect, lado: Lado) -> Rect {
    let mut x0 = contenido.x - sombra;
    let mut x1 = contenido.derecha() + sombra;
    let (y0, y1) = (contenido.y - sombra, contenido.abajo() + sombra);
    let toca_en_alto = y0 < pin.abajo() && y1 > pin.y;
    if toca_en_alto {
        match lado {
            Lado::Izquierda => x1 = x1.min(pin.x.max(contenido.derecha())),
            Lado::Derecha => x0 = x0.max(pin.derecha().min(contenido.x)),
        }
    }
    Rect {
        x: x0,
        y: y0,
        ancho: (x1 - x0).max(1) as u32,
        alto: (y1 - y0).max(1) as u32,
    }
}

/// **La barra de anotar sin tapar el pin**: donde la puso
/// `CajaHerramientas::barra_superior` (arriba en el centro) si no lo pisa.
/// Si lo pisa (un pin arriba del todo), arriba pero a un lado del pin, en
/// el contrario al del panel si cabe; si no cabe a ningun lado, justo bajo
/// el pin, centrada con el, si debajo queda sitio para su desplegable. Si
/// tampoco (un pin que llena la pantalla), donde estaba: no hay sitio
/// libre. Nunca se sale del `trabajo`.
pub fn barra_sin_tapar(barra: Rect, pin: Rect, trabajo: Rect, escala: u32) -> Rect {
    // El pin con su riel: la barra tampoco tapa el lapiz para salir.
    let riel = riel_del_pin(pin, trabajo, escala);
    let tapa = |b: Rect| b.interseccion(pin).is_some() || b.interseccion(riel).is_some();
    if !tapa(barra) {
        return barra;
    }
    let pin = pin.union(riel);
    let hueco = px(HUECO_BARRA_LOGICO, escala);
    let ancho = barra.ancho as i32;
    let izquierda = (pin.x - hueco - ancho >= trabajo.x).then(|| pin.x - hueco - ancho);
    let derecha =
        (pin.derecha() + hueco + ancho <= trabajo.derecha()).then(|| pin.derecha() + hueco);
    let a_un_lado = match lado_del_panel(pin, trabajo, escala) {
        Lado::Izquierda => derecha.or(izquierda),
        Lado::Derecha => izquierda.or(derecha),
    };
    if let Some(x) = a_un_lado {
        return Rect { x, ..barra };
    }
    // Bajo el pin (y su riel), centrada con ellos.
    let y = pin.abajo() + hueco;
    if y + barra.alto as i32 + px(RESERVA_MENU_LOGICA, escala) <= trabajo.abajo() {
        let x = (pin.x + (pin.ancho as i32 - ancho) / 2)
            .clamp(trabajo.x, (trabajo.derecha() - ancho).max(trabajo.x));
        return Rect { x, y, ..barra };
    }
    barra
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ESCALAS: [u32; 3] = [100, 150, 200];

    /// Un monitor de 1920x1080 con la barra de tareas abajo, a la escala
    /// dada, en `x0`.
    fn trabajo_en(x0: i32) -> Rect {
        Rect {
            x: x0,
            y: 0,
            ancho: 1920,
            alto: 1032,
        }
    }

    /// La barra de anotar de `barra_superior`: arriba en el centro, a 16
    /// del borde, 44 de alto (una fila) y `ancho` de largo.
    fn barra_de(trabajo: Rect, ancho: u32, escala: u32) -> Rect {
        let alto = px(44, escala) as u32;
        Rect {
            x: trabajo.x + (trabajo.ancho as i32 - ancho as i32) / 2,
            y: trabajo.y + px(16, escala),
            ancho,
            alto,
        }
    }

    fn pin(x: i32, y: i32, ancho: u32, alto: u32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    /// El rect del panel (su primera columna) que sale del `area`.
    fn panel_de(j: &JuntoAlPin, escala: u32) -> Rect {
        Rect {
            x: j.area_panel.x + px(X_LOGICA, escala),
            y: j.area_panel.y + px(Y_LOGICA, escala),
            ancho: px(ANCHO_LOGICO, escala) as u32,
            alto: 200,
        }
    }

    fn dentro(r: Rect, t: Rect) -> bool {
        r.x >= t.x && r.y >= t.y && r.derecha() <= t.derecha() && r.abajo() <= t.abajo()
    }

    /// Lo que separa el punto del borde del pin de su lado (por fuera) o
    /// lo que se mete (por dentro), siempre >= 0.
    fn distancia_al_borde(j: &JuntoAlPin, p: Rect) -> i32 {
        match (j.lado, j.por_fuera) {
            (Lado::Izquierda, true) => p.x - j.punto.derecha(),
            (Lado::Derecha, true) => j.punto.x - p.derecha(),
            (Lado::Izquierda, false) => j.punto.x - p.x,
            (Lado::Derecha, false) => p.derecha() - j.punto.derecha(),
        }
    }

    #[test]
    fn en_medio_el_punto_va_pegado_a_la_izquierda_y_el_panel_cuelga_debajo() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let barra = barra_de(t, 900, escala);
            let p = pin(800, 300, 400, 300);
            let j = colocar(p, t, barra, escala);
            assert_eq!(j.lado, Lado::Izquierda, "{escala}");
            assert!(j.por_fuera);
            let d = distancia_al_borde(&j, p);
            assert!((0..=4).contains(&d), "{escala}: {d}");
            assert_eq!(d, px(PEGADO_LOGICO, escala));
            assert_eq!(j.punto.y, p.y, "a la altura del borde de arriba");
            assert!(j.punto.interseccion(p).is_none(), "no tapa el pin");
            // El panel, donde iba (a 8 del pin), bajo el punto sin pisarlo.
            let panel = panel_de(&j, escala);
            assert_eq!(panel.derecha(), p.x - px(HUECO_PANEL_LOGICO, escala));
            assert_eq!(
                panel.y,
                j.punto.abajo() + px(BAJO_EL_PUNTO_LOGICO, escala),
                "{escala}"
            );
            assert!(panel.interseccion(j.punto).is_none());
            assert!(panel.interseccion(p).is_none());
        }
    }

    #[test]
    fn pin_pegado_al_borde_izquierdo_el_punto_y_el_panel_van_a_la_derecha() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let p = pin(10, 300, 400, 300);
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            assert_eq!(j.lado, Lado::Derecha, "{escala}");
            assert!(j.por_fuera);
            assert_eq!(j.punto.x, p.derecha() + px(PEGADO_LOGICO, escala));
            let panel = panel_de(&j, escala);
            assert_eq!(panel.x, p.derecha() + px(HUECO_PANEL_LOGICO, escala));
            assert!(dentro(j.punto, t));
        }
    }

    #[test]
    fn pin_que_llena_el_ancho_el_punto_va_por_dentro_del_borde() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let p = pin(0, 200, 1920, 600);
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            assert!(!j.por_fuera, "{escala}");
            let d = distancia_al_borde(&j, p);
            assert!((0..=4).contains(&d), "{escala}: {d}");
            assert!(dentro(j.punto, t), "{escala}: {:?}", j.punto);
            assert!(dentro(j.punto, p), "por dentro del pin");
        }
        // Caso negativo: un pin que se sale de la pantalla por la derecha
        // no se lleva el punto fuera de ella.
        let t = trabajo_en(0);
        let p = pin(1500, 200, 800, 400);
        for escala in ESCALAS {
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            assert!(dentro(j.punto, t), "{escala}: {:?}", j.punto);
        }
    }

    #[test]
    fn un_pin_pequeno_tambien_lleva_el_punto_pegado() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let p = pin(900, 300, 60, 40);
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            let d = distancia_al_borde(&j, p);
            assert!(j.por_fuera && (0..=4).contains(&d), "{escala}: {d}");
            assert_eq!(j.punto.y, p.y);
            assert!(panel_de(&j, escala).interseccion(p).is_none());
        }
    }

    /// Dos monitores mas a los lados del principal, a otra escala y con
    /// coordenadas negativas: cuenta su area de trabajo, no la del
    /// principal.
    #[test]
    fn en_otro_monitor_y_otra_escala_cuenta_su_area() {
        for (x0, escala) in [(-1920, 150), (1920, 200), (0, 100)] {
            let t = trabajo_en(x0);
            let barra = barra_de(t, 900, escala);
            // Pegado al borde izquierdo de ESE monitor: va a la derecha
            // aunque en el escritorio virtual hubiera sitio a la izquierda.
            let p = pin(x0 + 5, 400, 500, 300);
            let j = colocar(p, t, barra, escala);
            assert_eq!(j.lado, Lado::Derecha, "{x0} {escala}");
            assert!(dentro(j.punto, t));
            // Pegado al borde derecho de ese monitor: a la izquierda.
            let p = pin(t.derecha() - 505, 400, 500, 300);
            let j = colocar(p, t, barra, escala);
            assert_eq!(j.lado, Lado::Izquierda, "{x0} {escala}");
            assert!(dentro(j.punto, t));
            assert!((0..=4).contains(&distancia_al_borde(&j, p)));
        }
    }

    /// El punto va al lado contrario al riel (la barra lateral del pin);
    /// si solo cabe del lado del riel, bajo el riel, sin pisarlo.
    #[test]
    fn el_punto_va_al_lado_contrario_del_riel_y_nunca_lo_pisa() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let barra = barra_de(t, 900, escala);
            // En medio: riel a la derecha, punto a la izquierda.
            let p = pin(800, 300, 400, 300);
            assert_eq!(lado_del_riel(p, t, escala), Lado::Derecha);
            assert_eq!(colocar(p, t, barra, escala).lado, Lado::Izquierda);
            // Contra el borde derecho: el riel pasa a la izquierda; el panel
            // no cabe a la derecha, asi que van los dos a la izquierda y
            // el punto baja bajo el riel.
            let p = pin(1920 - 420, 300, 400, 300);
            assert_eq!(lado_del_riel(p, t, escala), Lado::Izquierda);
            let j = colocar(p, t, barra, escala);
            assert_eq!(j.lado, Lado::Izquierda, "{escala}");
            let r = riel_del_pin(p, t, escala);
            assert!(j.punto.interseccion(r).is_none(), "{escala}");
            // Contra el borde izquierdo: los dos a la derecha; el punto,
            // pegado al pin bajo el riel.
            let p = pin(10, 300, 400, 300);
            let j = colocar(p, t, barra, escala);
            let r = riel_del_pin(p, t, escala);
            assert_eq!(j.lado, Lado::Derecha);
            assert!(j.punto.interseccion(r).is_none(), "{escala}: {j:?} {r:?}");
            assert!(j.punto.y >= r.abajo());
            assert!(panel_de(&j, escala).interseccion(r).is_none());
            assert_eq!(distancia_al_borde(&j, p), px(PEGADO_LOGICO, escala));
        }
    }

    #[test]
    fn la_barra_se_queda_arriba_si_no_tapa_el_pin() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let barra = barra_de(t, 900, escala);
            let p = pin(800, 300, 400, 300);
            assert_eq!(barra_sin_tapar(barra, p, t, escala), barra);
        }
    }

    #[test]
    fn con_el_pin_arriba_del_todo_la_barra_se_aparta_sin_salirse() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let barra = barra_de(t, 600, escala);
            // Estrecho y arriba: a un lado, arriba, en el lado contrario al
            // del panel (que va a la izquierda).
            let estrecho = pin(900, 0, 200, 300);
            let b = barra_sin_tapar(barra, estrecho, t, escala);
            assert!(b.interseccion(estrecho).is_none(), "{escala}: {b:?}");
            assert_eq!(b.y, barra.y, "sigue arriba");
            assert!(b.x >= estrecho.derecha(), "al otro lado del panel");
            assert!(dentro(b, t));
            // Ancho y arriba: bajo el pin.
            let ancho = pin(300, 0, 1300, 400);
            let b = barra_sin_tapar(barra, ancho, t, escala);
            assert!(b.interseccion(ancho).is_none(), "{escala}: {b:?}");
            assert!(b.y >= ancho.abajo());
            assert!(dentro(b, t));
            // Y el punto y el panel no se meten bajo ella.
            for p in [estrecho, ancho] {
                let b = barra_sin_tapar(barra, p, t, escala);
                let j = colocar(p, t, b, escala);
                assert!(j.punto.interseccion(b).is_none(), "{escala}: {j:?}");
                let panel = panel_de(&j, escala);
                assert!(
                    j.area_panel.abajo() <= b.y || panel.interseccion(b).is_none(),
                    "{escala}: {j:?} {b:?}"
                );
            }
        }
        // Caso negativo: un pin que llena la pantalla no deja sitio libre;
        // la barra se queda donde estaba (dentro de la pantalla).
        let t = trabajo_en(0);
        let barra = barra_de(t, 900, 100);
        let lleno = pin(0, 0, 1920, 1032);
        assert_eq!(barra_sin_tapar(barra, lleno, t, 100), barra);
    }

    #[test]
    fn con_la_barra_encima_el_punto_baja_bajo_ella() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            // La barra no se pudo apartar (pin enorme) y pisa el sitio del
            // punto: el punto baja bajo ella.
            let barra = barra_de(t, 1900, escala);
            let p = pin(400, 0, 1100, 1032);
            let j = colocar(p, t, barra, escala);
            assert!(j.punto.y >= barra.abajo(), "{escala}: {j:?}");
        }
    }

    #[test]
    fn un_pin_abajo_del_todo_sube_el_punto_para_que_quepa_el_panel() {
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let p = pin(800, 950, 300, 80);
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            let panel = panel_de(&j, escala);
            assert!(
                t.abajo() - panel.y >= px(ALTO_MINIMO_PANEL_LOGICO, escala),
                "{escala}: {j:?}"
            );
            assert!(dentro(j.punto, t));
            assert!(panel.interseccion(j.punto).is_none());
        }
    }

    #[test]
    fn la_ventana_no_mete_la_sombra_en_el_pin() {
        let p = pin(800, 300, 400, 300);
        for escala in ESCALAS {
            let t = trabajo_en(0);
            let j = colocar(p, t, barra_de(t, 900, escala), escala);
            let contenido = j.punto.union(panel_de(&j, escala));
            let v = ventana(contenido, px(14, escala), p, j.lado);
            assert!(v.interseccion(p).is_none(), "{escala}: {v:?}");
            assert!(v.x < contenido.x && v.y < contenido.y && v.abajo() > contenido.abajo());
            assert_eq!(v.derecha(), p.x, "la sombra llega hasta el pin");
        }
        // A la derecha, lo mismo por el otro lado.
        let p = pin(10, 300, 400, 300);
        let t = trabajo_en(0);
        let j = colocar(p, t, barra_de(t, 900, 150), 150);
        let v = ventana(j.punto, px(14, 150), p, j.lado);
        assert_eq!(v.x, p.derecha());
        // Caso negativo: lo pintado que entra en el pin (el punto por
        // dentro) no se recorta.
        let lleno = pin(0, 200, 1920, 600);
        let j = colocar(lleno, t, barra_de(t, 900, 100), 100);
        let v = ventana(j.punto, 14, lleno, j.lado);
        assert!(v.x <= j.punto.x && v.derecha() >= j.punto.derecha());
    }

    /// Barrido: en cualquier sitio de la pantalla y a cualquier escala, el
    /// punto queda dentro de ella, a 0-4 px del borde del pin y sin taparlo
    /// cuando va por fuera.
    #[test]
    fn barrido_el_punto_siempre_cerca_y_en_pantalla() {
        let t = trabajo_en(0);
        for escala in ESCALAS {
            for x in (-200..1900).step_by(97) {
                for y in (0..900).step_by(83) {
                    for (w, h) in [(60u32, 40u32), (400, 300), (1200, 700)] {
                        let p = pin(x, y, w, h);
                        let barra = barra_sin_tapar(barra_de(t, 900, escala), p, t, escala);
                        assert!(dentro(barra, t), "{escala} {p:?}: barra {barra:?}");
                        let j = colocar(p, t, barra, escala);
                        assert!(dentro(j.punto, t), "{escala} {p:?}: {j:?}");
                        let d = distancia_al_borde(&j, p);
                        let visible = p.x >= t.x && p.derecha() <= t.derecha();
                        if visible {
                            assert!((0..=4).contains(&d), "{escala} {p:?}: {d} {j:?}");
                        }
                        if j.por_fuera {
                            assert!(j.punto.interseccion(p).is_none(), "{escala} {p:?}");
                        }
                        // La barra o no tapa ni el pin ni su riel, o se
                        // quedo donde estaba porque no habia sitio libre.
                        let r = riel_del_pin(p, t, escala);
                        let libre =
                            barra.interseccion(p).is_none() && barra.interseccion(r).is_none();
                        assert!(
                            libre || barra == barra_de(t, 900, escala),
                            "{escala} {p:?}: la barra tapa el pin o el riel"
                        );
                    }
                }
            }
        }
    }
}
