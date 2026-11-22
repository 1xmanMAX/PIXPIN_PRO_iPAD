//! **El cuaderno: el lienzo puesto en hojas** (13-nov-2026, puerto de
//! `motor/Cuaderno.kt` de Android 0.209–0.214). El usuario, en el movil:
//! «un lienzo que sea un cuaderno: las mismas herramientas, pero en hojas A4
//! verticales, con papel de cuaderno, que se vaya bajando de hoja en hoja y
//! se anadan hojas cuando yo quiera; y que salga como un PDF de varias
//! paginas».
//!
//! Una hoja **es un marco con papel** (`marco`): ya recorta, ya decide el
//! encuadre al exportar y el PDF ya saca una pagina por marco. Aqui va lo que
//! se hace con las hojas, todo con deshacer (un paso cada cosa):
//!
//! - **Anadir una hoja** ([`anadir_hoja`]): debajo de la ultima, del ancho
//!   de la anterior y con su pauta; la primera, delante de lo que se mira.
//! - **Subir, bajar y quitar** ([`mover_hoja`], [`quitar_hoja`]): cada hoja
//!   se lleva lo suyo (lo que tiene el centro dentro, [`contenido_propio`]) y
//!   las demas se vuelven a poner **en fila** ([`reapilar`]): centradas sobre
//!   la primera y a [`marco::HUECO_ENTRE_HOJAS`] (24) una de otra. Quitar
//!   borra lo suyo; la ultima no se quita.
//! - **El papel** ([`poner_pauta`]): una de las 28 pautas
//!   (`pautas_de_hoja`), a una hoja o a todas.
//!
//! El orden sale de donde estan (`marco::hojas_en_orden`): no hay lista
//! guardada que pueda contradecirse.

use crate::elemento::{Elemento, Figura, PautaHoja, TamanoPapel};
use crate::escena::Escena;
use crate::marco::{self, ANCHO_DE_LA_HOJA, HUECO_ENTRE_HOJAS};
use crate::pautas_de_hoja::{self, TipoPauta};
use crate::vector::Punto2;

/// **Las hojas del cuaderno** (los marcos con papel), en el orden en que se
/// leen. Los marcos sueltos no son paginas.
pub fn paginas(elementos: &[Elemento]) -> Vec<&Elemento> {
    marco::hojas_en_orden(elementos)
        .into_iter()
        .filter(|h| h.extras.papel.is_some())
        .collect()
}

/// **Lo que es de una hoja**: lo que tiene el centro dentro. No basta con que
/// la toque —un trazo que asoma desde la de arriba no es de esta—, y es lo
/// que se mueve con ella al reordenar y lo que se va con ella al quitarla.
pub fn contenido_propio(elementos: &[Elemento], hoja: &Elemento) -> Vec<u64> {
    let (x1, y1, x2, y2) = hoja.caja();
    elementos
        .iter()
        .filter(|e| !e.borrado && !marco::es_marco(e))
        .filter(|e| {
            let (a, b, c, d) = e.caja();
            let (mx, my) = ((a + c) / 2.0, (b + d) / 2.0);
            mx >= x1 && mx <= x2 && my >= y1 && my <= y2
        })
        .map(|e| e.id)
        .collect()
}

/// **Las hojas puestas en fila**: en el orden de `orden`, centradas sobre la
/// primera (con hojas de pie y tumbadas mezcladas se lee como un visor de
/// PDF), desde `desde` (la esquina de arriba a la izquierda de la primera) y
/// cada una [`HUECO_ENTRE_HOJAS`] debajo de la anterior. Devuelve cuanto hay
/// que mover cada una; las que ya estan en su sitio no salen.
pub fn reapilar(orden: &[&Elemento], desde: Punto2) -> Vec<(u64, f32, f32)> {
    let Some(primera) = orden.first() else {
        return Vec::new();
    };
    let centro = desde.x + primera.ancho.abs() / 2.0;
    let mut y = desde.y;
    let mut salida = Vec::new();
    for h in orden {
        let (x1, y1, x2, y2) = h.caja();
        let dx = centro - (x2 - x1) / 2.0 - x1;
        let dy = y - y1;
        if dx.abs() > 1e-3 || dy.abs() > 1e-3 {
            salida.push((h.id, dx, dy));
        }
        y += (y2 - y1) + HUECO_ENTRE_HOJAS;
    }
    salida
}

/// Mueve cada hoja de `movimientos` con lo suyo, apuntandolo en el paso
/// abierto. Lo de cada hoja se mira ANTES de mover ninguna.
fn mover_con_lo_suyo(escena: &mut Escena, movimientos: &[(u64, f32, f32)]) {
    let mut de: Vec<(u64, f32, f32)> = Vec::new();
    for &(id, dx, dy) in movimientos {
        let Some(h) = escena.buscar(id) else {
            continue;
        };
        de.push((id, dx, dy));
        for e in contenido_propio(&escena.elementos, h) {
            if !de.iter().any(|(x, _, _)| *x == e) {
                de.push((e, dx, dy));
            }
        }
    }
    for (id, dx, dy) in de {
        escena.apuntar_edicion(id);
        if let Some(e) = escena.buscar_mut(id) {
            e.mover(dx, dy);
            e.tocar();
        }
    }
}

/// **Sube (`delta` < 0) o baja una hoja** `delta` puestos, con lo que lleva
/// escrito, y vuelve a poner todas en fila desde donde empezaba el cuaderno.
/// `true` si cambio algo.
pub fn mover_hoja(escena: &mut Escena, id: u64, delta: i32) -> bool {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    let Some(i) = hojas.iter().position(|h| *h == id) else {
        return false;
    };
    let j = (i as i64 + delta as i64).clamp(0, hojas.len() as i64 - 1) as usize;
    if j == i {
        return false;
    }
    let mut orden = hojas.clone();
    let h = orden.remove(i);
    orden.insert(j, h);
    en_fila(escena, &hojas, &orden)
}

/// Pone en fila `orden` desde la esquina de la que era la primera de `antes`.
fn en_fila(escena: &mut Escena, antes: &[u64], orden: &[u64]) -> bool {
    let Some(inicio) = antes.first().and_then(|id| escena.buscar(*id)) else {
        return false;
    };
    let (x1, y1, _, _) = inicio.caja();
    let desde = Punto2::nuevo(x1, y1);
    let refs: Vec<&Elemento> = orden.iter().filter_map(|id| escena.buscar(*id)).collect();
    let movimientos = reapilar(&refs, desde);
    if movimientos.is_empty() {
        return false;
    }
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    mover_con_lo_suyo(escena, &movimientos);
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// **Quita una hoja** y lo que tiene escrito (borrado como se borra todo,
/// para que deshacer lo devuelva) y sube las de debajo para cerrar el hueco.
/// Un cuaderno no se queda sin hojas: con una sola, no se quita.
pub fn quitar_hoja(escena: &mut Escena, id: u64) -> bool {
    let hojas: Vec<u64> = paginas(&escena.elementos).iter().map(|h| h.id).collect();
    if hojas.len() <= 1 || !hojas.contains(&id) {
        return false;
    }
    let Some(hoja) = escena.buscar(id) else {
        return false;
    };
    let suyo = contenido_propio(&escena.elementos, hoja);
    escena.abrir_paso();
    for e in suyo {
        escena.borrar_apuntando(e);
    }
    escena.borrar_apuntando(id);
    let quedan: Vec<u64> = hojas.iter().copied().filter(|h| *h != id).collect();
    // Desde donde empezaba el cuaderno (aunque se quite la primera).
    let inicio = escena.buscar(hojas[0]).map(Elemento::caja);
    if let Some((x1, y1, _, _)) = inicio {
        let refs: Vec<&Elemento> = quedan.iter().filter_map(|h| escena.buscar(*h)).collect();
        let movimientos = reapilar(&refs, Punto2::nuevo(x1, y1));
        mover_con_lo_suyo(escena, &movimientos);
    }
    escena.cerrar_paso();
    true
}

/// **Anade una hoja** debajo de la ultima (o, sin hojas, centrada en
/// `donde_si_no_hay`, lo que se mira): A4 o el papel de la anterior, de su
/// ancho y con su pauta. Devuelve su id.
pub fn anadir_hoja(escena: &mut Escena, donde_si_no_hay: Punto2) -> u64 {
    let ultima = paginas(&escena.elementos).last().map(|h| (*h).clone());
    let papel = ultima
        .as_ref()
        .and_then(|u| u.extras.papel)
        .unwrap_or(TamanoPapel::A4);
    let ((x, y, ancho, alto), pauta) =
        marco::sitio_de_la_hoja_siguiente(&escena.elementos, papel, donde_si_no_hay);
    // Sin hojas, la de un cuaderno nuevo: cuadriculada.
    let pauta = if ultima.is_none() {
        PautaHoja::Cuadros
    } else {
        pauta
    };
    let ancho = if ultima.is_none() {
        ANCHO_DE_LA_HOJA
    } else {
        ancho
    };
    let mut e = Elemento {
        figura: Figura::Marco {
            nombre: String::new(),
        },
        x,
        y,
        ancho,
        alto: if ultima.is_none() {
            ancho * papel.proporcion()
        } else {
            alto
        },
        ..Elemento::default()
    };
    e.extras.papel = Some(papel);
    e.extras.pauta = pauta;
    // La pauta fina, tambien de la anterior (Android c146f643).
    e.extras.tipo_de_pauta = ultima.and_then(|u| u.extras.tipo_de_pauta);
    escena.anadir(e)
}

/// **Pone una de las 28 pautas** a la hoja `id`, o a todas las hojas con
/// `None`. `true` si cambio algo.
pub fn poner_pauta(escena: &mut Escena, id: Option<u64>, tipo: TipoPauta) -> bool {
    let ids: Vec<u64> = paginas(&escena.elementos)
        .iter()
        .filter(|h| id.is_none_or(|i| h.id == i))
        .filter(|h| pautas_de_hoja::tipo_de(h) != tipo)
        .map(|h| h.id)
        .collect();
    if ids.is_empty() {
        return false;
    }
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    for i in ids {
        escena.apuntar_edicion(i);
        if let Some(e) = escena.buscar_mut(i) {
            pautas_de_hoja::poner(e, tipo);
            e.tocar();
        }
    }
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    true
}

/// El numero de la hoja `id` y cuantas hay («3 de 7»), si es una hoja.
pub fn numero(elementos: &[Elemento], id: u64) -> Option<(usize, usize)> {
    let p = paginas(elementos);
    p.iter().position(|h| h.id == id).map(|i| (i + 1, p.len()))
}

/// Las claves de la escena de un cuaderno (`docs/cuaderno-android.md` de
/// Android, «El formato»): un lector que no las entiende abre el cuaderno como
/// lo que es, un lienzo con sus hojas en fila.
pub const CLAVE_DISPOSICION: &str = "disposicion";
pub const CLAVE_CUADRICULA: &str = "cuadricula";
pub const CLAVE_CUADRICULA_AL_EXPORTAR: &str = "cuadriculaAlExportar";

/// **Un cuaderno nuevo** (21-nov-2026, el mosaico «Cuaderno de hojas» de
/// Funciones; el usuario: «quiero el modo cuaderno del lienzo, las hojas de
/// papel»): lo que escribe `cuadernoNuevo` de Android, para que nazca igual
/// venga de donde venga. Una hoja A4 cuadriculada junto al origen
/// ([`anadir_hoja`]), `disposicion: "cuaderno"`, el fondo pautado como la
/// hoja (`cuadricula: "cuadros"`) y el papel en el PDF de entrada
/// (`cuadriculaAlExportar: true`). Es el formato del lienzo de siempre: el
/// mismo fichero, el mismo `.pindesk` y la misma sincronizacion.
pub fn cuaderno_nuevo() -> crate::excalidraw::Lienzo {
    let mut escena = Escena::nueva();
    anadir_hoja(&mut escena, Punto2::nuevo(0.0, 0.0));
    let mut lienzo = crate::excalidraw::con_escena(&crate::excalidraw::Lienzo::vacio(), &escena);
    lienzo
        .resto
        .insert(CLAVE_DISPOSICION.into(), "cuaderno".into());
    lienzo
        .resto
        .insert(CLAVE_CUADRICULA.into(), "cuadros".into());
    lienzo
        .resto
        .insert(CLAVE_CUADRICULA_AL_EXPORTAR.into(), true.into());
    lienzo
}

/// Si el lienzo es un cuaderno (`disposicion: "cuaderno"`, el de Android).
pub fn es_cuaderno(lienzo: &crate::excalidraw::Lienzo) -> bool {
    lienzo.resto.get(CLAVE_DISPOSICION).and_then(|v| v.as_str()) == Some("cuaderno")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// 21-nov-2026: el cuaderno nuevo es el del movil y vuelve igual del
    /// disco (las claves que el PC no pinta se conservan al guardar).
    #[test]
    fn un_cuaderno_nuevo_nace_con_su_hoja_a4_y_las_claves_del_movil() {
        let l = cuaderno_nuevo();
        assert!(es_cuaderno(&l));
        let escena = crate::excalidraw::a_escena(&l);
        let hojas = paginas(&escena.elementos);
        assert_eq!(hojas.len(), 1, "una hoja");
        let h = hojas[0];
        assert_eq!(h.extras.papel, Some(TamanoPapel::A4));
        assert_eq!(h.extras.pauta, PautaHoja::Cuadros);
        assert_eq!(h.ancho, ANCHO_DE_LA_HOJA);
        assert!(h.alto > h.ancho, "vertical");
        let json = crate::excalidraw::escribir(&l);
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["disposicion"], "cuaderno");
        assert_eq!(v["cuadricula"], "cuadros");
        assert_eq!(v["cuadriculaAlExportar"], true);
        assert!(!json.contains("\"excalidraw.com\""), "nada de otra app");
        // Vuelve del disco igual.
        let vuelta = crate::excalidraw::leer(&json).unwrap();
        assert!(es_cuaderno(&vuelta));
        let guardado =
            crate::excalidraw::con_escena(&vuelta, &crate::excalidraw::a_escena(&vuelta));
        assert!(es_cuaderno(&guardado));
        // Caso negativo: un lienzo de siempre no es cuaderno.
        assert!(!es_cuaderno(&crate::excalidraw::Lienzo::vacio()));
    }

    fn cuaderno(n: usize) -> Escena {
        let mut e = Escena::nueva();
        for _ in 0..n {
            anadir_hoja(&mut e, Punto2::nuevo(0.0, 0.0));
        }
        e
    }

    fn trazo(escena: &mut Escena, x: f32, y: f32) -> u64 {
        escena.anadir(Elemento {
            figura: Figura::Rectangulo,
            x,
            y,
            ancho: 40.0,
            alto: 40.0,
            ..Elemento::default()
        })
    }

    fn ys(e: &Escena) -> Vec<f32> {
        paginas(&e.elementos).iter().map(|h| h.y).collect()
    }

    #[test]
    fn las_hojas_nacen_en_fila_a4_cuadriculadas_y_mas_juntas() {
        let e = cuaderno(3);
        let p = paginas(&e.elementos);
        assert_eq!(p.len(), 3);
        let alto = ANCHO_DE_LA_HOJA * TamanoPapel::A4.proporcion();
        assert!((p[0].alto - alto).abs() < 1e-3);
        assert!((p[1].y - (p[0].y + alto + 24.0)).abs() < 1e-3);
        assert!(p.iter().all(|h| h.extras.pauta == PautaHoja::Cuadros));
        assert_eq!(numero(&e.elementos, p[2].id), Some((3, 3)));
    }

    #[test]
    fn bajar_una_hoja_se_lleva_lo_suyo_y_deshacer_lo_devuelve() {
        let mut e = cuaderno(3);
        let p: Vec<(u64, f32)> = paginas(&e.elementos).iter().map(|h| (h.id, h.y)).collect();
        let suyo = trazo(&mut e, 100.0, p[0].1 + 100.0);
        let antes = ys(&e);
        assert!(mover_hoja(&mut e, p[0].0, 1));
        // La primera es ahora la segunda, y su trazo fue con ella.
        assert_eq!(numero(&e.elementos, p[0].0), Some((2, 3)));
        let h = e.buscar(p[0].0).unwrap().y;
        let t = e.buscar(suyo).unwrap().y;
        assert!((t - h - 100.0).abs() < 1e-3);
        // En fila: mismas posiciones que antes, otro orden.
        assert!(ys(&e).iter().zip(&antes).all(|(a, b)| (a - b).abs() < 1e-2));
        assert!(e.deshacer());
        assert_eq!(numero(&e.elementos, p[0].0), Some((1, 3)));
        assert!((e.buscar(suyo).unwrap().y - (p[0].1 + 100.0)).abs() < 1e-3);
        // Caso negativo: la primera no sube mas.
        assert!(!mover_hoja(&mut e, p[0].0, -1));
    }

    #[test]
    fn quitar_una_hoja_borra_lo_suyo_y_cierra_el_hueco_pero_no_la_ultima() {
        let mut e = cuaderno(3);
        let p: Vec<(u64, f32)> = paginas(&e.elementos).iter().map(|h| (h.id, h.y)).collect();
        let suyo = trazo(&mut e, 100.0, p[1].1 + 50.0);
        let de_la_tercera = trazo(&mut e, 100.0, p[2].1 + 50.0);
        assert!(quitar_hoja(&mut e, p[1].0));
        assert!(e.buscar(suyo).unwrap().borrado);
        assert_eq!(paginas(&e.elementos).len(), 2);
        // La tercera sube a donde estaba la segunda, con lo suyo.
        assert!((e.buscar(p[2].0).unwrap().y - p[1].1).abs() < 1e-3);
        assert!((e.buscar(de_la_tercera).unwrap().y - (p[1].1 + 50.0)).abs() < 1e-3);
        assert!(e.deshacer());
        assert!(!e.buscar(suyo).unwrap().borrado);
        assert_eq!(paginas(&e.elementos).len(), 3);
        // Caso negativo: con una sola, no se quita.
        let mut uno = cuaderno(1);
        let id = paginas(&uno.elementos)[0].id;
        assert!(!quitar_hoja(&mut uno, id));
    }

    #[test]
    fn el_papel_pasa_a_una_hoja_o_a_todas_y_la_siguiente_lo_hereda() {
        let mut e = cuaderno(2);
        let p: Vec<u64> = paginas(&e.elementos).iter().map(|h| h.id).collect();
        assert!(poner_pauta(&mut e, Some(p[0]), TipoPauta::Tianzige));
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[0]).unwrap()),
            TipoPauta::Tianzige
        );
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[1]).unwrap()),
            TipoPauta::Cuadros
        );
        assert!(poner_pauta(&mut e, None, TipoPauta::Caligrafia4));
        assert!(
            !poner_pauta(&mut e, None, TipoPauta::Caligrafia4),
            "ya estaba"
        );
        let nueva = anadir_hoja(&mut e, Punto2::nuevo(0.0, 0.0));
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(nueva).unwrap()),
            TipoPauta::Caligrafia4
        );
        assert!(e.deshacer() && e.deshacer());
        assert_eq!(
            pautas_de_hoja::tipo_de(e.buscar(p[1]).unwrap()),
            TipoPauta::Cuadros
        );
    }

    #[test]
    fn la_pauta_fina_viaja_en_el_excalidraw_y_una_desconocida_se_conserva() {
        use crate::excalidraw::{Lienzo, a_escena, con_escena, escribir, leer};
        let mut e = cuaderno(1);
        let id = paginas(&e.elementos)[0].id;
        poner_pauta(&mut e, Some(id), TipoPauta::Mizige);
        let texto = escribir(&con_escena(&Lienzo::vacio(), &e));
        assert!(
            texto.contains("\"tipoDePauta\": \"mizige\"")
                || texto.contains("\"tipoDePauta\":\"mizige\"")
        );
        assert!(
            texto.contains("\"pauta\": \"cuadros\"") || texto.contains("\"pauta\":\"cuadros\"")
        );
        let vuelta = a_escena(&leer(&texto).unwrap());
        let h = paginas(&vuelta.elementos)[0];
        assert_eq!(pautas_de_hoja::tipo_de(h), TipoPauta::Mizige);
        // Una de un PinDesk mas nuevo: se pinta la de siempre y se conserva.
        let otra = texto.replace("mizige", "espiral");
        let l = leer(&otra).unwrap();
        let vuelta = a_escena(&l);
        let h = paginas(&vuelta.elementos)[0];
        assert_eq!(pautas_de_hoja::tipo_de(h), TipoPauta::Cuadros);
        assert!(escribir(&con_escena(&l, &vuelta)).contains("espiral"));
        // Volver a una de siempre la quita del fichero.
        let mut e2 = vuelta.clone();
        poner_pauta(&mut e2, None, TipoPauta::Rayada);
        assert!(!escribir(&con_escena(&l, &e2)).contains("tipoDePauta"));
    }

    #[test]
    fn la_fila_va_centrada_sobre_la_primera() {
        let mut a = Elemento {
            id: 1,
            ancho: 820.0,
            alto: 1160.0,
            figura: Figura::Marco {
                nombre: String::new(),
            },
            ..Elemento::default()
        };
        a.extras.papel = Some(TamanoPapel::A4);
        let mut b = a.clone();
        b.id = 2;
        b.x = 300.0;
        b.y = 5000.0;
        b.ancho = 400.0;
        let m = reapilar(&[&a, &b], Punto2::nuevo(0.0, 0.0));
        assert_eq!(m.len(), 1, "la primera ya esta");
        let (_, dx, dy) = m[0];
        assert!((300.0 + dx - 210.0).abs() < 1e-3, "centrada");
        assert!((5000.0 + dy - (1160.0 + 24.0)).abs() < 1e-3);
    }
}
