//! **La vista previa de un lienzo en el chat**, sus decisiones puras
//! (Android 0.247, `VistaPreviaDelLienzo.kt`; el usuario: «algunos lienzos no
//! tienen vista previa en el chat ni en la lista»).
//!
//! Por que faltaba, caso por caso, y que se hace:
//!
//! - **Cuadernos con hojas**: se encuadraba todo lo dibujado, y un cuaderno
//!   con diez hojas salia encogido hasta no verse nada. Ahora se encuadra como
//!   el cuaderno ([`encuadre`]): **la primera hoja con algo**; sin plantillas
//!   ni marcos, todo lo dibujado.
//! - **Lo que llega por sincronizacion**: el mensaje llega antes que el
//!   fichero. Ahora la burbuja ensena el marcador «llegara al sincronizar»
//!   ([`Falta::SinArchivo`]) del mismo tamano, y no un hueco que luego empuja.
//! - **Lo que no va a llegar** (29-nov-2026, el dueno: lienzos de hace dos
//!   meses con «llegara al sincronizar»): si ya se cerro una vuelta con su
//!   mensaje y el lienzo no paso, el otro aparato no lo tiene
//!   (`pindesk_sincro::paradero`). Se dice ([`Falta::NoLlego`]) en vez de
//!   prometer que llegara.
//! - **Vacios e ilegibles**: un lienzo en blanco o uno que no se deja leer
//!   tenian una burbuja sin vista; ahora su marcador ([`Falta::Vacio`],
//!   [`Falta::Ilegible`]).
//!
//! La cache en disco del movil no hace falta aqui: el PC pinta las ordenes
//! del lienzo (vectores), no un mapa de bits, y las lee cuando se van a ver
//! (`ventana_chat/vistas.rs`).

use pindesk_motor2d::Escena;
use pindesk_motor2d::exportar::hojas_de_cuaderno;
use pindesk_motor2d::marco::es_marco;

/// Lo que falta cuando no hay imagen que ensenar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falta {
    /// Un lienzo en blanco: no hay nada que ensenar.
    Vacio,
    /// El fichero aun no esta en este equipo (llegara al sincronizar).
    SinArchivo,
    /// No esta aqui y ya se sincronizo su mensaje sin el: el otro aparato
    /// no lo tenia. Hay que abrirlo alli para que se guarde y viaje.
    NoLlego,
    /// El fichero esta pero no se deja leer como lienzo.
    Ilegible,
}

impl Falta {
    /// La clave del texto del marcador.
    pub fn clave(self) -> &'static str {
        match self {
            Falta::Vacio => "lienzo-vista-vacio",
            Falta::SinArchivo => "lienzo-vista-sin-llegar",
            Falta::NoLlego => "lienzo-vista-no-llego",
            Falta::Ilegible => "lienzo-vista-ilegible",
        }
    }

    /// Lo que falta cuando no hay fichero, segun lo que dice la
    /// sincronizacion: `no_llego` si ya se acordo su mensaje sin el.
    pub fn sin_fichero(no_llego: bool) -> Falta {
        if no_llego {
            Falta::NoLlego
        } else {
            Falta::SinArchivo
        }
    }
}

/// **Que caja se ensena**: lo mismo que el cuaderno, la primera hoja con algo
/// dibujado (la de una plantilla o un marco); sin plantillas ni marcos, todo
/// lo dibujado. `None`: no hay nada.
pub fn encuadre(escena: &Escena) -> Option<(f32, f32, f32, f32)> {
    let hojas = hojas_de_cuaderno(escena, None);
    let con_algo = |c: (f32, f32, f32, f32)| {
        escena.a_la_vista().any(|e| {
            if es_marco(e) {
                return false;
            }
            let (x0, y0, x1, y1) = e.caja();
            x0 < c.2 && c.0 < x1 && y0 < c.3 && c.1 < y1
        })
    };
    hojas
        .iter()
        .map(|h| h.caja)
        .find(|c| con_algo(*c))
        .or_else(|| hojas.first().map(|h| h.caja))
}

/// **Que le pasa a un lienzo** antes de pintarlo: sin fichero, ilegible o
/// vacio. `None`: hay algo que ensenar.
pub fn falta_de(existe: bool, legible: bool, con_algo: bool) -> Option<Falta> {
    if !existe {
        Some(Falta::SinArchivo)
    } else if !legible {
        Some(Falta::Ilegible)
    } else if !con_algo {
        Some(Falta::Vacio)
    } else {
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn escena(json: &str) -> Escena {
        pindesk_motor2d::excalidraw::a_escena(&pindesk_motor2d::excalidraw::leer(json).unwrap())
    }

    fn rect(id: &str, x: f32, y: f32) -> String {
        format!(
            r##"{{"id":"{id}","type":"rectangle","x":{x},"y":{y},"width":40,"height":30,
            "strokeColor":"#000000","backgroundColor":"transparent","strokeWidth":2,
            "angle":0,"isDeleted":false}}"##
        )
    }

    fn marco(id: &str, x: f32, y: f32) -> String {
        format!(
            r#"{{"id":"{id}","type":"frame","x":{x},"y":{y},"width":300,"height":200,
            "angle":0,"isDeleted":false,"name":"{id}"}}"#
        )
    }

    fn documento(elementos: &[String]) -> String {
        format!(
            r#"{{"type":"excalidraw","version":2,"elements":[{}],"appState":{{}},"files":{{}}}}"#,
            elementos.join(",")
        )
    }

    #[test]
    fn sin_marcos_se_ensena_todo_lo_dibujado() {
        let e = escena(&documento(&[rect("a", 0.0, 0.0), rect("b", 500.0, 400.0)]));
        let (x0, y0, x1, y1) = encuadre(&e).unwrap();
        assert!(x0 <= 0.0 && y0 <= 0.0 && x1 >= 540.0 && y1 >= 430.0);
    }

    #[test]
    fn en_un_cuaderno_se_ensena_la_primera_hoja_con_algo() {
        // La primera hoja vacia y lo dibujado en la segunda: se ve la segunda.
        let e = escena(&documento(&[
            marco("h1", 0.0, 0.0),
            marco("h2", 400.0, 0.0),
            rect("dentro", 450.0, 50.0),
        ]));
        let (x0, _, x1, _) = encuadre(&e).unwrap();
        assert!(x0 >= 390.0 && x1 <= 710.0, "{x0} {x1}");
    }

    #[test]
    fn un_lienzo_en_blanco_no_tiene_encuadre() {
        let e = escena(&documento(&[]));
        assert_eq!(encuadre(&e), None);
    }

    #[test]
    fn lo_que_falta_se_dice_en_su_orden() {
        assert_eq!(falta_de(false, false, false), Some(Falta::SinArchivo));
        assert_eq!(falta_de(true, false, false), Some(Falta::Ilegible));
        assert_eq!(falta_de(true, true, false), Some(Falta::Vacio));
        assert_eq!(falta_de(true, true, true), None);
        assert_eq!(Falta::SinArchivo.clave(), "lienzo-vista-sin-llegar");
    }

    #[test]
    fn lo_que_no_llego_se_distingue_de_lo_que_llegara() {
        assert_eq!(Falta::sin_fichero(false), Falta::SinArchivo);
        assert_eq!(Falta::sin_fichero(true), Falta::NoLlego);
        assert_eq!(Falta::NoLlego.clave(), "lienzo-vista-no-llego");
        // Caso negativo: lo que llegara no dice que no llego.
        assert_ne!(Falta::SinArchivo.clave(), Falta::NoLlego.clave());
    }
}
