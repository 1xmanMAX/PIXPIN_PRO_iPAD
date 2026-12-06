//! **La pila de las tarjetas de los recordatorios** (29-nov-2026, el dueno:
//! «que los recordatorios salgan como ventanas flotantes, apiladas en la
//! pantalla, llamativas, como en Android»).
//!
//! Cada recordatorio que toca es su propia ventanita (`tarjeta_de_aviso` de
//! la app), y todas van en **una columna arriba a la derecha** del area de
//! trabajo del monitor, con su margen y un hueco entre una y otra: **la mas
//! nueva arriba** (como las notificaciones del movil) y las de antes debajo.
//! Cuando una se cierra, las demas suben a tapar su hueco
//! ([`acercar`], un paso por fotograma).
//!
//! Si no caben todas, sale una tarjetita **«+N»** debajo de las que caben
//! ([`Mas`]); pulsarla pasa a las siguientes ([`siguiente`]) y, tras las
//! ultimas, vuelve a las primeras.
//!
//! **A un lado, como burbuja** (Android `4f22834d`, 29-nov-2026, el usuario:
//! «parecía una notificación, no se puede mover»): una tarjeta arrastrada
//! hasta el canto de la pantalla (soltada con buena parte fuera, o con el
//! raton pegado al borde) se achica a una **burbuja pegada al canto, medio
//! escondida** ([`al_soltar`], [`burbuja_en`]); varias burbujas se apilan
//! sin taparse ([`apilar_burbuja`]). La burbuja se arrastra y vuelve al canto
//! mas cercano ([`lado_mas_cercano`]); pulsarla abre la tarjeta otra vez.
//! Solo cuentan los cantos de fuera del escritorio: entre dos monitores no
//! hay canto ([`canto_de_fuera`]).
//!
//! Aqui solo cuentas, sin ventanas, para probarlas: todo en pixeles fisicos
//! del escritorio; los margenes, en logicos por la escala del monitor.

use pindesk_geom::{Punto, Rect};

/// Lo que separa la pila del borde del area de trabajo (logico).
pub const MARGEN: u32 = 24;
/// Lo que separa una tarjeta de la siguiente (logico).
pub const HUECO: u32 = 12;
/// Lo alto de la tarjetita «+N» (logico).
pub const ALTO_MAS: u32 = 44;
/// Lo que se ve a fondo un desplazamiento de la pila (para [`acercar`]).
pub const DESLIZAR_MS: f32 = 90.0;

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien.max(1) / 100
}

/// **La tarjetita «+N»**: donde va y cuantas tarjetas no se ven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mas {
    pub marco: Rect,
    pub escondidas: usize,
}

/// **Donde va cada tarjeta** de la pila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colocacion {
    /// Por tarjeta, en el orden en que se pasaron: su marco, o `None` si no
    /// cabe en esta pagina (su ventana se esconde, sin cerrarse).
    pub puestos: Vec<Option<Rect>>,
    /// La tarjetita «+N», si alguna no cabe.
    pub mas: Option<Mas>,
    /// Cuantas se ven.
    pub visibles: usize,
}

/// **Coloca las tarjetas** de `tamanos` (ancho y alto en pixeles fisicos,
/// de la mas vieja a la mas nueva) en `area` (el area de trabajo del
/// monitor) con la escala `escala_por_cien`: en columna, arriba a la
/// derecha, la mas nueva arriba. `desde`: cuantas de las mas nuevas se
/// saltan (la pagina que se ve, [`siguiente`]); si ya no hay tantas, desde
/// la primera.
///
/// Siempre se ve al menos una, aunque no quepa entera. Si no caben todas,
/// se guarda sitio abajo para la tarjetita «+N».
pub fn colocar(
    area: Rect,
    escala_por_cien: u32,
    tamanos: &[(u32, u32)],
    desde: usize,
) -> Colocacion {
    let n = tamanos.len();
    let mut puestos = vec![None; n];
    if n == 0 {
        return Colocacion {
            puestos,
            mas: None,
            visibles: 0,
        };
    }
    let desde = if desde >= n { 0 } else { desde };
    let margen = e(MARGEN, escala_por_cien) as i32;
    let hueco = e(HUECO, escala_por_cien) as i32;
    let alto_mas = e(ALTO_MAS, escala_por_cien) as i32;
    let ancho_util = area.ancho.saturating_sub(2 * margen as u32).max(1);
    let arriba = area.y + margen;
    let tope = area.abajo() - margen;
    // De la mas nueva a la mas vieja, saltando las `desde` primeras.
    let orden: Vec<usize> = (0..n).rev().skip(desde).collect();
    let cabe_hasta = |reservar: i32| {
        let mut y = arriba;
        let mut caben = 0usize;
        for &i in &orden {
            let alto = tamanos[i].1 as i32;
            if caben > 0 && y + alto > tope - reservar {
                break;
            }
            y += alto + hueco;
            caben += 1;
        }
        caben
    };
    // Sin saltar ninguna y cabiendo todas, sin «+N»; si no, con su sitio.
    let caben = if desde == 0 && cabe_hasta(0) == n {
        n
    } else {
        cabe_hasta(alto_mas + hueco)
    };
    let derecha = area.derecha() - margen;
    let mut y = arriba;
    let mut ancho_mas = 0u32;
    for &i in orden.iter().take(caben) {
        let (ancho, alto) = tamanos[i];
        let ancho = ancho.min(ancho_util);
        puestos[i] = Some(Rect {
            x: derecha - ancho as i32,
            y,
            ancho,
            alto,
        });
        ancho_mas = ancho_mas.max(ancho);
        y += alto as i32 + hueco;
    }
    let escondidas = n - caben;
    let mas = (escondidas > 0).then(|| Mas {
        marco: Rect {
            x: derecha - ancho_mas as i32,
            y: y.min(tope - alto_mas).max(arriba),
            ancho: ancho_mas,
            alto: alto_mas as u32,
        },
        escondidas,
    });
    Colocacion {
        puestos,
        mas,
        visibles: caben,
    }
}

/// **La pagina siguiente** al pulsar «+N»: salta las que se ven; tras las
/// ultimas, otra vez las mas nuevas.
pub fn siguiente(desde: usize, visibles: usize, total: usize) -> usize {
    let otra = desde + visibles.max(1);
    if otra >= total { 0 } else { otra }
}

/// **Un paso de `actual` hacia `destino`** tras `ms` milisegundos: rapido
/// al principio y frenando al llegar, sin pasarse y sin quedarse a un
/// pixel.
pub fn acercar(actual: i32, destino: i32, ms: u64) -> i32 {
    let falta = destino - actual;
    if falta == 0 {
        return destino;
    }
    let k = 1.0 - (-(ms as f32) / DESLIZAR_MS).exp();
    let paso = (falta as f32 * k).round() as i32;
    let paso = if paso == 0 { falta.signum() } else { paso };
    if paso.abs() >= falta.abs() {
        destino
    } else {
        actual + paso
    }
}

/// **La entrada de una tarjeta nueva**, de 0 a 1 a los `ms` de salir: se
/// desliza desde un poco a la derecha y aparece (ya entera a los 260 ms).
pub fn entrada(ms: u64) -> f32 {
    let t = (ms as f32 / 260.0).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// --- La burbuja del canto -------------------------------------------------------

/// El lado de la pantalla donde se pega una burbuja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// Lo que mide la burbuja (logico), como en el movil.
pub const BURBUJA: u32 = 56;
/// Si al soltarla queda fuera al menos esta parte de su ancho, se hace
/// burbuja en ese canto (la del movil).
pub const FUERA_PARA_BURBUJA: f32 = 0.4;
/// O si se suelta con el raton a esto del canto (logico): en el PC el raton
/// no sale de la pantalla y la tarjeta se lleva por su cabecera.
pub const ORILLA: u32 = 8;
/// Lo que se mueve el raton antes de que pulsar la burbuja sea arrastrarla
/// (logico).
pub const ARRASTRE_MINIMO: u32 = 4;

/// Si el canto `lado` de `monitor` da afuera del escritorio: ningun otro
/// monitor de `monitores` sigue por ese lado a la misma altura.
pub fn canto_de_fuera(monitor: Rect, monitores: &[Rect], lado: Lado) -> bool {
    !monitores.iter().any(|m| {
        *m != monitor
            && m.y < monitor.abajo()
            && monitor.y < m.abajo()
            && match lado {
                Lado::Izquierda => m.derecha() == monitor.x,
                Lado::Derecha => m.x == monitor.derecha(),
            }
    })
}

/// El monitor de `cursor` o, si no esta en ninguno, el que mas tapa
/// `marco`.
pub fn monitor_de(marco: Rect, cursor: Punto, monitores: &[Rect]) -> Option<Rect> {
    monitores
        .iter()
        .copied()
        .find(|m| m.contiene(cursor))
        .or_else(|| {
            monitores
                .iter()
                .copied()
                .max_by_key(|m| m.interseccion(marco).map_or(0, |r| r.area()))
        })
}

/// **Al soltar una tarjeta** en `marco` con el raton en `cursor`: el canto
/// donde se queda como burbuja, o `None` si se queda tarjeta. Cuenta lo que
/// queda fuera del monitor por un canto de fuera (desde
/// [`FUERA_PARA_BURBUJA`]) o el raton pegado a ese canto ([`ORILLA`]).
pub fn al_soltar(
    marco: Rect,
    cursor: Punto,
    monitores: &[Rect],
    escala_por_cien: u32,
) -> Option<Lado> {
    let m = monitor_de(marco, cursor, monitores)?;
    let ancho = marco.ancho.max(1) as f32;
    let izq = (m.x - marco.x).max(0) as f32 / ancho;
    let der = (marco.derecha() - m.derecha()).max(0) as f32 / ancho;
    let fuera = |l| canto_de_fuera(m, monitores, l);
    if izq >= FUERA_PARA_BURBUJA && izq >= der && fuera(Lado::Izquierda) {
        return Some(Lado::Izquierda);
    }
    if der >= FUERA_PARA_BURBUJA && fuera(Lado::Derecha) {
        return Some(Lado::Derecha);
    }
    let orilla = e(ORILLA, escala_por_cien) as i32;
    if cursor.x <= m.x + orilla && fuera(Lado::Izquierda) {
        Some(Lado::Izquierda)
    } else if cursor.x >= m.derecha() - 1 - orilla && fuera(Lado::Derecha) {
        Some(Lado::Derecha)
    } else {
        None
    }
}

/// El canto mas cercano al centro de `r` en `monitor`.
pub fn lado_mas_cercano(r: Rect, monitor: Rect) -> Lado {
    if r.x + r.ancho as i32 / 2 < monitor.x + monitor.ancho as i32 / 2 {
        Lado::Izquierda
    } else {
        Lado::Derecha
    }
}

/// **El iman al canto**: la burbuja de `tamano` pegada a `lado` de
/// `monitor`, con la mitad fuera, a la altura `y` pero dentro de `area` (la
/// de trabajo: sin tapar la barra de tareas).
pub fn burbuja_en(lado: Lado, y: i32, tamano: u32, monitor: Rect, area: Rect) -> Rect {
    let t = tamano as i32;
    let x = match lado {
        Lado::Izquierda => monitor.x - t / 2,
        Lado::Derecha => monitor.derecha() - t / 2,
    };
    let tope = (area.abajo() - t).max(area.y);
    Rect {
        x,
        y: y.clamp(area.y, tope),
        ancho: tamano,
        alto: tamano,
    }
}

/// **Apila** la burbuja `deseada` con las `ocupadas` sin taparlas: se queda
/// donde esta si no pisa a nadie; si no, a la altura libre mas cercana
/// (encima o debajo de cada una) dentro de `area`. Sin sitio, donde queria.
pub fn apilar_burbuja(deseada: Rect, ocupadas: &[Rect], area: Rect, hueco: i32) -> Rect {
    let libre = |r: Rect| {
        ocupadas.iter().all(|o| {
            let o = Rect {
                x: o.x - hueco / 2,
                y: o.y - hueco / 2,
                ancho: o.ancho + hueco as u32,
                alto: o.alto + hueco as u32,
            };
            o.interseccion(r).is_none()
        })
    };
    let cabe = |r: Rect| r.y >= area.y && r.abajo() <= area.abajo();
    if libre(deseada) {
        return deseada;
    }
    let h = deseada.alto as i32;
    let mut alturas: Vec<i32> = ocupadas
        .iter()
        .flat_map(|o| [o.abajo() + hueco, o.y - hueco - h])
        .collect();
    alturas.sort_by_key(|y| (y - deseada.y).abs());
    alturas
        .into_iter()
        .map(|y| Rect { y, ..deseada })
        .find(|r| cabe(*r) && libre(*r))
        .unwrap_or(deseada)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    fn puestos(c: &Colocacion) -> Vec<Rect> {
        c.puestos.iter().map(|p| p.expect("se ve")).collect()
    }

    #[test]
    fn en_columna_arriba_a_la_derecha_y_la_mas_nueva_arriba() {
        let c = colocar(AREA, 100, &[(400, 150), (400, 120), (400, 200)], 0);
        let p = puestos(&c);
        assert_eq!(c.visibles, 3);
        assert!(c.mas.is_none());
        // La mas nueva (la ultima) arriba, pegada al margen.
        assert_eq!(
            p[2],
            Rect {
                x: 1920 - 24 - 400,
                y: 24,
                ancho: 400,
                alto: 200
            }
        );
        // Debajo la de antes, con su hueco; y debajo, la mas vieja.
        assert_eq!(p[1].y, 24 + 200 + 12);
        assert_eq!(p[0].y, p[1].y + 120 + 12);
        // Todas alineadas a la derecha y sin taparse.
        assert!(p.iter().all(|r| r.derecha() == 1920 - 24));
        assert!(p[0].y >= p[1].abajo() && p[1].y >= p[2].abajo());
    }

    #[test]
    fn con_otro_monitor_y_otra_escala() {
        // Un monitor a la izquierda (x negativas), al 150 %.
        let area = Rect {
            x: -2560,
            y: 40,
            ancho: 2560,
            alto: 1400,
        };
        let c = colocar(area, 150, &[(600, 300), (600, 300)], 0);
        let p = puestos(&c);
        assert_eq!(p[1].x, -36 - 600);
        assert_eq!(p[1].y, 40 + 36);
        assert_eq!(p[0].y, 40 + 36 + 300 + 18);
        // Una tarjeta mas ancha que el area no se sale.
        let chica = Rect {
            x: 0,
            y: 0,
            ancho: 300,
            alto: 600,
        };
        let c = colocar(chica, 100, &[(400, 100)], 0);
        let r = c.puestos[0].unwrap();
        assert!(r.x >= 0 && r.derecha() <= 300);
    }

    #[test]
    fn al_cerrarse_una_las_demas_suben_a_tapar_el_hueco() {
        let antes = colocar(AREA, 100, &[(400, 100), (400, 140), (400, 100)], 0);
        // Se cierra la de en medio.
        let despues = colocar(AREA, 100, &[(400, 100), (400, 100)], 0);
        let (a, d) = (puestos(&antes), puestos(&despues));
        // La mas nueva no se mueve; la vieja sube lo que ocupaba la otra.
        assert_eq!(d[1], a[2]);
        assert_eq!(d[0].y, a[0].y - 140 - 12);
        assert_eq!(d[0].y, a[2].abajo() + 12);
    }

    #[test]
    fn si_no_caben_sale_mas_y_dice_cuantas_faltan() {
        let tamanos = vec![(400, 300); 6];
        let c = colocar(AREA, 100, &tamanos, 0);
        // 1040 de alto: tres de 300 y el «+N» debajo.
        assert_eq!(c.visibles, 3);
        let mas = c.mas.expect("con «+N»");
        assert_eq!(mas.escondidas, 3);
        // Las que se ven son las mas nuevas; las otras, escondidas.
        assert!(c.puestos[3..].iter().all(Option::is_some));
        assert!(c.puestos[..3].iter().all(Option::is_none));
        // El «+N» debajo de la ultima que se ve y dentro del area.
        assert_eq!(mas.marco.y, c.puestos[3].unwrap().abajo() + 12);
        assert!(mas.marco.abajo() <= AREA.abajo() - 24);
        assert_eq!(mas.marco.alto, ALTO_MAS);
        // Con 310 caben tres justas sin el «+N»: con cuatro, hay que
        // dejarle sitio y se ven dos.
        let cuatro = colocar(AREA, 100, &[(400, 310); 4], 0);
        assert_eq!(cuatro.visibles, 2);
        assert_eq!(cuatro.mas.unwrap().escondidas, 2);
        let tres = colocar(AREA, 100, &[(400, 310); 3], 0);
        assert_eq!(tres.visibles, 3);
        assert!(tres.mas.is_none());
        // Al 200 %, el margen y el hueco tambien doblan.
        let doble = colocar(AREA, 200, &[(800, 300); 4], 0);
        assert_eq!(doble.puestos[3].unwrap().y, 48);
        assert_eq!(doble.puestos[2].unwrap().y, 48 + 300 + 24);
        assert_eq!(doble.mas.unwrap().marco.alto, ALTO_MAS * 2);
    }

    #[test]
    fn el_mas_pasa_a_las_siguientes_y_vuelve_al_principio() {
        let tamanos = vec![(400, 300); 5];
        let c = colocar(AREA, 100, &tamanos, 0);
        assert_eq!(c.visibles, 3);
        let desde = siguiente(0, c.visibles, 5);
        assert_eq!(desde, 3);
        let c2 = colocar(AREA, 100, &tamanos, desde);
        // Ahora las de antes: la 1 y la 0 (de nuevas a viejas), arriba.
        assert!(c2.puestos[1].is_some() && c2.puestos[0].is_some());
        assert!(c2.puestos[2..].iter().all(Option::is_none));
        assert_eq!(c2.puestos[1].unwrap().y, 24);
        // Saltando, el «+N» sigue: las nuevas estan escondidas.
        assert_eq!(c2.mas.unwrap().escondidas, 3);
        // Tras las ultimas, otra vez las mas nuevas.
        assert_eq!(siguiente(desde, c2.visibles, 5), 0);
        // Si se cerraron las de la pagina, se vuelve a la primera.
        let c3 = colocar(AREA, 100, &tamanos[..2], 4);
        assert_eq!(c3.visibles, 2);
        assert!(c3.mas.is_none());
    }

    #[test]
    fn una_sola_mas_alta_que_el_area_se_ve_igual() {
        let c = colocar(AREA, 100, &[(400, 2000)], 0);
        assert_eq!(c.visibles, 1);
        assert_eq!(c.puestos[0].unwrap().y, 24);
        assert!(c.mas.is_none());
        assert!(colocar(AREA, 100, &[], 0).puestos.is_empty());
    }

    #[test]
    fn acercar_frena_sin_pasarse_y_llega() {
        assert_eq!(acercar(100, 100, 16), 100);
        let paso = acercar(0, 300, 16);
        assert!(paso > 0 && paso < 300, "{paso}");
        // Hacia arriba, igual.
        let arriba = acercar(300, 0, 16);
        assert!(arriba < 300 && arriba > 0);
        // A un pixel no se queda.
        assert_eq!(acercar(10, 11, 1), 11);
        assert_eq!(acercar(11, 10, 1), 10);
        // Con mucho tiempo, de una.
        assert_eq!(acercar(0, 300, 10_000), 300);
        // Y acaba llegando, fotograma a fotograma.
        let mut y = 0;
        for _ in 0..60 {
            y = acercar(y, -500, 16);
        }
        assert_eq!(y, -500);
    }

    #[test]
    fn la_entrada_va_de_cero_a_uno() {
        assert_eq!(entrada(0), 0.0);
        assert!(entrada(100) > 0.5);
        assert_eq!(entrada(260), 1.0);
        assert_eq!(entrada(5_000), 1.0);
    }

    const PANTALLA: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1080,
    };

    fn tarjeta(x: i32) -> Rect {
        Rect {
            x,
            y: 300,
            ancho: 400,
            alto: 200,
        }
    }

    #[test]
    fn soltada_medio_fuera_o_con_el_raton_en_el_canto_se_hace_burbuja() {
        let m = [PANTALLA];
        let c = Punto { x: 900, y: 320 };
        // Dentro: se queda tarjeta.
        assert_eq!(al_soltar(tarjeta(700), c, &m, 100), None);
        // Un 40 % fuera por la derecha (160 de 400): burbuja a la derecha.
        assert_eq!(
            al_soltar(tarjeta(1920 - 240), c, &m, 100),
            Some(Lado::Derecha)
        );
        // Poco fuera (100 de 400) y el raton lejos del canto: tarjeta.
        assert_eq!(al_soltar(tarjeta(1920 - 300), c, &m, 100), None);
        // Por la izquierda, igual.
        assert_eq!(al_soltar(tarjeta(-200), c, &m, 100), Some(Lado::Izquierda));
        // Con el raton pegado al canto, aunque la tarjeta este dentro.
        let canto = Punto { x: 1917, y: 320 };
        assert_eq!(
            al_soltar(tarjeta(1500), canto, &m, 100),
            Some(Lado::Derecha)
        );
        let canto = Punto { x: 2, y: 320 };
        assert_eq!(al_soltar(tarjeta(0), canto, &m, 100), Some(Lado::Izquierda));
        // Al 200 %, la orilla dobla: a 12 px del canto aun cuenta.
        let cerca = Punto {
            x: 1920 - 13,
            y: 320,
        };
        assert_eq!(al_soltar(tarjeta(1000), cerca, &m, 100), None);
        assert_eq!(
            al_soltar(tarjeta(1000), cerca, &m, 200),
            Some(Lado::Derecha)
        );
    }

    #[test]
    fn entre_dos_monitores_no_hay_canto() {
        let otro = Rect {
            x: 1920,
            y: 0,
            ancho: 2560,
            alto: 1440,
        };
        let m = [PANTALLA, otro];
        assert!(!canto_de_fuera(PANTALLA, &m, Lado::Derecha));
        assert!(canto_de_fuera(PANTALLA, &m, Lado::Izquierda));
        assert!(canto_de_fuera(otro, &m, Lado::Derecha));
        // Medio en el otro monitor no es «fuera»: se queda tarjeta.
        let c = Punto { x: 1900, y: 320 };
        assert_eq!(al_soltar(tarjeta(1920 - 200), c, &m, 100), None);
        // Con el raton en la junta, tampoco.
        let junta = Punto { x: 1918, y: 320 };
        assert_eq!(al_soltar(tarjeta(1500), junta, &m, 100), None);
        // Un monitor a otra altura (sin tocarse en vertical) no tapa el canto.
        let abajo = Rect {
            x: 1920,
            y: 1080,
            ancho: 1920,
            alto: 1080,
        };
        assert!(canto_de_fuera(PANTALLA, &[PANTALLA, abajo], Lado::Derecha));
        assert!(monitor_de(tarjeta(100), Punto { x: -50, y: -50 }, &m) == Some(PANTALLA));
        assert_eq!(al_soltar(tarjeta(0), c, &[], 100), None);
    }

    #[test]
    fn la_burbuja_va_medio_escondida_en_su_canto_y_sin_tapar_la_barra() {
        let area = Rect {
            alto: 1040,
            ..PANTALLA
        };
        let b = burbuja_en(Lado::Derecha, 300, 56, PANTALLA, area);
        assert_eq!(
            b,
            Rect {
                x: 1920 - 28,
                y: 300,
                ancho: 56,
                alto: 56
            }
        );
        let b = burbuja_en(Lado::Izquierda, 300, 56, PANTALLA, area);
        assert_eq!(b.x, -28);
        // Ni encima de la barra de tareas ni por arriba de la pantalla.
        assert_eq!(
            burbuja_en(Lado::Derecha, 2000, 56, PANTALLA, area).y,
            1040 - 56
        );
        assert_eq!(burbuja_en(Lado::Derecha, -40, 56, PANTALLA, area).y, 0);
        // El canto mas cercano.
        assert_eq!(lado_mas_cercano(tarjeta(100), PANTALLA), Lado::Izquierda);
        assert_eq!(lado_mas_cercano(tarjeta(1400), PANTALLA), Lado::Derecha);
    }

    #[test]
    fn las_burbujas_se_apilan_sin_taparse() {
        let area = PANTALLA;
        let a = burbuja_en(Lado::Derecha, 300, 56, PANTALLA, area);
        // Sola, donde quiere.
        assert_eq!(apilar_burbuja(a, &[], area, 8), a);
        // Encima de otra: a la altura libre mas cercana, sin pisarla.
        let b = apilar_burbuja(a, &[a], area, 8);
        assert!(b.interseccion(a).is_none());
        assert!((b.y - a.y).abs() == 56 + 8);
        // Una tercera, tampoco pisa a ninguna.
        let c = apilar_burbuja(a, &[a, b], area, 8);
        assert!(c.interseccion(a).is_none() && c.interseccion(b).is_none());
        // Pegada arriba: la de al lado va debajo, dentro del area.
        let arriba = burbuja_en(Lado::Derecha, 0, 56, PANTALLA, area);
        let d = apilar_burbuja(arriba, &[arriba], area, 8);
        assert_eq!(d.y, 56 + 8);
    }
}
