//! Las pruebas de las figuras propias: `RecortesDeImagenTest.kt` y
//! `LazoDeFiguraTest.kt` de Android, una a una, mas la libreria, el EXIF de
//! las fotos y el emoji. Las imagenes son inventadas, pintadas pixel a pixel.

use super::emoji;
use super::foto;
use super::libreria::{self, Destino, OfertaDelPortapapeles};
use super::recortes::*;

const BLANCO: u32 = 0xFFFF_FFFF;
const ROJO: u32 = 0xFFE0_3131;
const CREMA: u32 = 0xFFF4_EEDC;
const CIELO: u32 = 0xFF8E_C5FC;
const PERSONA: u32 = 0xFFC2_410C;
const ARBOL: u32 = 0xFF2F_9E44;

fn alfa(p: u32) -> u32 {
    p >> 24
}

// ------------------------------------------------ RecortesDeImagenTest

#[test]
fn recortar_saca_el_rectangulo_justo_y_nunca_se_sale() {
    let m = Mapa::de(10, 8, |x, y| {
        if (2..=5).contains(&x) && (3..=6).contains(&y) {
            ROJO
        } else {
            BLANCO
        }
    });
    let r = recortar(&m, 2, 3, 6, 7);
    assert_eq!((r.ancho, r.alto), (4, 4));
    assert!(r.px.iter().all(|&p| p == ROJO));
    // Al reves y fuera de la imagen: se ordena y se acota.
    let fuera = recortar(&m, 50, 50, -4, -4);
    assert_eq!((fuera.ancho, fuera.alto), (10, 8));
    assert_eq!(recortar(&m, 3, 3, 3, 3).ancho, 1);
    let mitad = recortar_en_fracciones(&m, 0.0, 0.0, 0.5, 0.5);
    assert_eq!((mitad.ancho, mitad.alto), (5, 4));
}

#[test]
fn recortar_al_contenido_quita_el_margen_transparente() {
    let m = Mapa::de(12, 10, |x, y| {
        if (4..=7).contains(&x) && (2..=4).contains(&y) {
            ROJO
        } else {
            0
        }
    });
    let r = recortar_al_contenido(&m, 8);
    assert_eq!((r.ancho, r.alto), (4, 3));
    let vacio = Mapa::de(5, 5, |_, _| 0);
    assert_eq!(recortar_al_contenido(&vacio, 8).ancho, 5);
}

#[test]
fn la_medida_reducida_nunca_agranda_y_el_submuestreo_no_se_pasa() {
    assert_eq!(medida_reducida(800, 600, LADO_MAXIMO), (800, 600));
    assert_eq!(medida_reducida(4000, 2000, LADO_MAXIMO), (1024, 512));
    assert_eq!(submuestreo(1500, 900, LADO_MAXIMO), 1);
    assert_eq!(submuestreo(4096, 3000, LADO_MAXIMO), 4);
    // Y reducir de verdad: la media de cada caja, sin oscurecer el canto.
    let m = Mapa::de(4, 2, |x, _| if x < 2 { ROJO } else { 0 });
    let r = reducir(&m, 2, 1);
    assert_eq!(r.en(0, 0), ROJO);
    assert_eq!(r.en(1, 0), 0);
}

#[test]
fn quitar_el_fondo_vacia_lo_unido_al_borde_y_deja_el_sujeto_entero() {
    let m = Mapa::de(40, 40, |x, y| {
        let d = (x as f64 - 20.0).hypot(y as f64 - 20.0);
        if d < 4.0 {
            CREMA
        } else if d < 14.0 {
            ROJO
        } else {
            CREMA
        }
    });
    let r = quitar_fondo(&m, 30, None);
    assert_eq!(alfa(r.en(0, 0)), 0);
    assert_eq!(alfa(r.en(39, 39)), 0);
    assert_eq!(alfa(r.en(2, 20)), 0);
    assert_eq!(alfa(r.en(20, 10)), 255);
    assert_eq!(r.en(20, 10) & 0xFF_FFFF, ROJO & 0xFF_FFFF);
    // El hueco de dentro, con el color del fondo pero sin tocar el borde.
    assert_eq!(alfa(r.en(20, 20)), 255);
    assert!(r.con_transparencia());
}

#[test]
fn la_tolerancia_decide_hasta_donde_llega_el_relleno() {
    let beige = 0xFFD9_C9A0;
    let m = Mapa::de(30, 30, |x, y| {
        if (10..=19).contains(&x) && (10..=19).contains(&y) {
            beige
        } else {
            CREMA
        }
    });
    let baja = quitar_fondo(&m, 0, None);
    let alta = quitar_fondo(&m, 100, None);
    assert_eq!(alfa(baja.en(15, 15)), 255);
    assert_eq!(alfa(baja.en(2, 2)), 0);
    assert_eq!(alfa(alta.en(15, 15)), 0);
}

#[test]
fn un_sticker_ya_recortado_no_pierde_nada_al_quitarle_el_fondo() {
    let m = Mapa::de(20, 20, |x, y| {
        if (5..=14).contains(&x) && (5..=14).contains(&y) {
            ROJO
        } else {
            0
        }
    });
    let r = quitar_fondo(&m, 20, None);
    for y in 5..=14 {
        for x in 5..=14 {
            assert_eq!(alfa(r.en(x, y)), 255);
        }
    }
}

#[test]
fn solo_las_lineas_deja_la_tinta_opaca_y_el_papel_transparente() {
    let tinta = 0xFF1C_2E8A;
    let m = Mapa::de(80, 60, |x, y| {
        let sombra = 235 - x as u32 / 4;
        if (20..=22).contains(&y) && (10..=70).contains(&x)
            || (40..=42).contains(&x) && (5..=55).contains(&y)
        {
            tinta
        } else {
            0xFF00_0000 | sombra << 16 | sombra << 8 | (sombra - 10)
        }
    });
    let r = solo_lineas(&m, 50, None);
    assert_eq!(alfa(r.en(30, 21)), 255);
    assert_eq!(alfa(r.en(41, 50)), 255);
    assert_eq!(alfa(r.en(5, 5)), 0);
    assert_eq!(alfa(r.en(75, 55)), 0);
    // Con su propio color (azul), no gris ni negro.
    let p = r.en(30, 21);
    assert!((p & 0xFF) > ((p >> 16) & 0xFF));
    let roja = solo_lineas(&m, 50, Some(0xE03131));
    assert_eq!(roja.en(30, 21) & 0xFF_FFFF, 0xE03131);
    assert_eq!(alfa(roja.en(5, 5)), 0);
}

#[test]
fn mas_fuerza_recoge_trazos_mas_flojos() {
    let m = Mapa::de(60, 40, |x, y| {
        if (18..=20).contains(&y) && (5..=55).contains(&x) {
            0xFFB4_B4B4
        } else {
            BLANCO
        }
    });
    let floja = solo_lineas(&m, 0, None);
    let fuerte = solo_lineas(&m, 100, None);
    assert!(alfa(fuerte.en(30, 19)) > alfa(floja.en(30, 19)));
    assert!(alfa(fuerte.en(30, 19)) > 200);
    assert_eq!(alfa(fuerte.en(30, 5)), 0);
}

#[test]
fn el_emoji_es_texto_y_su_mapa_crece_por_escalones() {
    assert!(emoji::es_solo_emoji("📌"));
    assert!(emoji::es_solo_emoji("👍🏽 ✅"));
    assert!(emoji::es_solo_emoji("👨‍👩‍👧"));
    assert!(emoji::es_solo_emoji("1️⃣"));
    assert!(!emoji::es_solo_emoji("hola 📌"));
    assert!(!emoji::es_solo_emoji("12"));
    assert!(!emoji::es_solo_emoji(""));
    for lado in [100.0, 130.0, 300.0, 777.0] {
        let m = emoji::lado_del_mapa(lado) as f64;
        assert!(m >= lado && m <= lado * 1.2 + 1.0, "{lado} -> {m}");
    }
    assert_eq!(emoji::lado_del_mapa(301.0), emoji::lado_del_mapa(302.0));
    assert_eq!(emoji::lado_del_mapa(9000.0), emoji::MAXIMO);
    assert!((emoji::escalon(1.0) - 1.0).abs() < 1e-9);
    assert!((emoji::escalon(1.2) - 2f64.sqrt()).abs() < 1e-9);
    assert!((emoji::escalon(3.5) - 4.0).abs() < 1e-9);
    assert!((emoji::escalon(f64::NAN) - 1.0).abs() < 1e-9);
    assert_eq!(emoji::lado_para_pdf(48.0), 384);
}

// ------------------------------------------------ LazoDeFiguraTest

fn cuadrado(a: f64, b: f64) -> Vec<(f64, f64)> {
    rectangulo(a, a, b, b)
}

fn rectangulo(x1: f64, y1: f64, x2: f64, y2: f64) -> Vec<(f64, f64)> {
    let n = 10;
    let mut v = Vec::new();
    for i in 0..n {
        v.push((x1 + (x2 - x1) * i as f64 / n as f64, y1));
    }
    for i in 0..n {
        v.push((x2, y1 + (y2 - y1) * i as f64 / n as f64));
    }
    for i in 0..n {
        v.push((x2 - (x2 - x1) * i as f64 / n as f64, y2));
    }
    for i in 0..n {
        v.push((x1, y2 - (y2 - y1) * i as f64 / n as f64));
    }
    v
}

fn foto_con_persona_y_arbol() -> Mapa {
    Mapa::de(120, 100, |x, y| {
        if (40..=69).contains(&x) && (20..=89).contains(&y) {
            PERSONA
        } else if (95..=110).contains(&x) && (10..=90).contains(&y) {
            ARBOL
        } else {
            CIELO
        }
    })
}

fn en_fracciones(v: Vec<(f64, f64)>, w: f64, h: f64) -> Vec<(f64, f64)> {
    v.into_iter().map(|(x, y)| (x / w, y / h)).collect()
}

#[test]
fn el_lazo_deja_dentro_opaco_fuera_transparente_y_el_canto_suave() {
    let m = mascara_de_lazo(100, 100, &cuadrado(20.0, 80.0), 2).unwrap();
    assert_eq!(m[50 * 100 + 50], 255);
    assert_eq!(m[5 * 100 + 5], 0);
    assert_eq!(m[50 * 100 + 95], 0);
    let canto = m[50 * 100 + 20];
    assert!((60..=200).contains(&canto), "canto {canto}");
    let duro = mascara_de_lazo(100, 100, &cuadrado(20.0, 80.0), 0).unwrap();
    assert_eq!(duro.iter().filter(|&&k| k == 255).count(), 60 * 60);
    assert_eq!(duro.iter().filter(|&&k| k != 0).count(), 60 * 60);
}

#[test]
fn un_lazo_que_no_encierra_nada_no_es_lazo() {
    assert!(mascara_de_lazo(50, 50, &[(1.0, 1.0), (10.0, 10.0)], 1).is_none());
    assert!(mascara_de_lazo(50, 50, &[(1.0, 1.0), (10.0, 1.0), (20.0, 1.0)], 1).is_none());
    assert!(mascara_de_lazo(50, 50, &cuadrado(60.0, 90.0), 1).is_none());
}

#[test]
fn un_lazo_en_forma_de_ele_respeta_la_esquina_de_dentro() {
    let l = [
        (10.0, 10.0),
        (30.0, 10.0),
        (30.0, 30.0),
        (50.0, 30.0),
        (50.0, 50.0),
        (10.0, 50.0),
    ];
    let m = mascara_de_lazo(60, 60, &l, 0).unwrap();
    assert_eq!(m[20 * 60 + 20], 255);
    assert_eq!(m[40 * 60 + 40], 255);
    assert_eq!(m[20 * 60 + 40], 0, "el hueco de la ele queda fuera");
}

#[test]
fn rodear_deja_solo_lo_de_dentro_y_recorta_al_contenido() {
    let foto = foto_con_persona_y_arbol();
    let lazo = en_fracciones(rectangulo(30.0, 10.0, 80.0, 95.0), 120.0, 100.0);
    let r = procesar(
        &foto,
        &AjustesDeFigura {
            lazo: Some(lazo),
            ..Default::default()
        },
    );
    assert!((50..=56).contains(&r.mapa.ancho), "ancho {}", r.mapa.ancho);
    assert!((27..=31).contains(&r.x));
    assert!(r.mapa.px.iter().all(|&p| p != ARBOL));
    assert!(r.mapa.con_transparencia());
    assert_eq!(r.mapa.en(50 - r.x, 50 - r.y), PERSONA);
    assert_eq!(r.mapa.en(35 - r.x, 50 - r.y), CIELO);
}

#[test]
fn rodear_y_luego_quitar_el_fondo_limpia_lo_que_quedo_dentro_del_lazo() {
    let foto = foto_con_persona_y_arbol();
    let lazo = en_fracciones(rectangulo(30.0, 10.0, 80.0, 95.0), 120.0, 100.0);
    let r = procesar(
        &foto,
        &AjustesDeFigura {
            lazo: Some(lazo),
            efecto: EfectoDeFigura::QuitarFondo,
            tolerancia: 20,
            ..Default::default()
        },
    );
    assert!((30..=32).contains(&r.mapa.ancho), "ancho {}", r.mapa.ancho);
    assert!((70..=72).contains(&r.mapa.alto), "alto {}", r.mapa.alto);
    assert_eq!(r.mapa.en(r.mapa.ancho / 2, r.mapa.alto / 2), PERSONA);
    assert!(r.mapa.px.iter().all(|&p| p != ARBOL));
    assert!(r.mapa.px.iter().all(|&p| p != CIELO), "queda cielo opaco");
}

#[test]
fn quitar_el_fondo_con_semillas_del_lazo_llega_a_lo_que_no_toca_el_borde() {
    let gris = 0xFF55_5555;
    let foto = Mapa::de(60, 60, |x, y| {
        if x < 6 || y < 6 || x >= 54 || y >= 54 {
            gris
        } else if (25..=34).contains(&x) && (25..=34).contains(&y) {
            PERSONA
        } else {
            CIELO
        }
    });
    let sin = quitar_fondo(&foto, 20, None);
    assert_eq!(alfa(sin.en(15, 15)), 255);
    let semillas: Vec<bool> = (0..60 * 60)
        .map(|i| {
            let (x, y) = (i % 60, i / 60);
            x < 12 || y < 12 || x >= 48 || y >= 48
        })
        .collect();
    let con = quitar_fondo(&foto, 20, Some(&semillas));
    assert_eq!(alfa(con.en(15, 15)), 0);
    assert_eq!(con.en(30, 30), PERSONA);
}

#[test]
fn el_pincel_borra_y_devuelve_y_el_ultimo_trazo_manda() {
    let foto = Mapa::de(80, 60, |x, _| if x < 40 { PERSONA } else { CIELO });
    let borrar = TrazoDeRetoque {
        puntos: vec![(0.1, 0.5), (0.4, 0.5)],
        radio: 4.0 / 80.0,
        restaurar: false,
    };
    let r = procesar(
        &foto,
        &AjustesDeFigura {
            trazos: vec![borrar.clone()],
            ..Default::default()
        },
    );
    assert_eq!(r.mapa.ancho, 80);
    assert_eq!(alfa(r.mapa.en(20, 30)), 0);
    assert_eq!(r.mapa.en(20, 10), PERSONA);
    let lazo = vec![(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (0.0, 1.0)];
    let devolver = TrazoDeRetoque {
        puntos: vec![(0.75, 0.2), (0.75, 0.8)],
        radio: 3.0 / 80.0,
        restaurar: true,
    };
    let r2 = procesar(
        &foto,
        &AjustesDeFigura {
            lazo: Some(lazo),
            trazos: vec![borrar.clone(), devolver],
            ..Default::default()
        },
    );
    assert_eq!(r2.mapa.en(60 - r2.x, 30 - r2.y), CIELO);
    let encima = TrazoDeRetoque {
        puntos: vec![(0.2, 0.5), (0.3, 0.5)],
        radio: 4.0 / 80.0,
        restaurar: true,
    };
    let r3 = procesar(
        &foto,
        &AjustesDeFigura {
            trazos: vec![borrar, encima],
            ..Default::default()
        },
    );
    assert_eq!(r3.mapa.en(20, 30), PERSONA);
    assert_eq!(alfa(r3.mapa.en(10, 30)), 0);
}

#[test]
fn el_recuadro_y_el_lazo_se_combinan_en_las_mismas_coordenadas() {
    let foto = Mapa::de(100, 100, |x, y| {
        if (40..=59).contains(&x) && (40..=59).contains(&y) {
            PERSONA
        } else {
            CIELO
        }
    });
    let lazo = en_fracciones(cuadrado(35.0, 65.0), 100.0, 100.0);
    let r = procesar(
        &foto,
        &AjustesDeFigura {
            lazo: Some(lazo),
            recorte: RecorteEnFracciones {
                x1: 0.3,
                y1: 0.3,
                x2: 0.9,
                y2: 0.9,
            },
            efecto: EfectoDeFigura::QuitarFondo,
            tolerancia: 20,
            ..Default::default()
        },
    );
    assert_eq!((r.x, r.y, r.mapa.ancho), (40, 40, 20));
    assert!(r.mapa.px.iter().all(|&p| p == PERSONA));
}

#[test]
fn sin_tocar_nada_sale_la_imagen_tal_cual_y_es_rapido_en_una_foto_de_1024() {
    let foto = Mapa::de(1024, 768, |x, y| {
        let (dx, dy) = (x as i64 - 512, y as i64 - 384);
        if dx * dx + dy * dy < 200 * 200 {
            PERSONA
        } else {
            CIELO
        }
    });
    assert!(AjustesDeFigura::default().sin_cambios());
    assert_eq!(procesar(&foto, &AjustesDeFigura::default()).mapa, foto);
    let lazo: Vec<(f64, f64)> = (0..200)
        .map(|i| {
            let t = 2.0 * std::f64::consts::PI * i as f64 / 200.0;
            (
                (512.0 + 260.0 * t.cos()) / 1024.0,
                (384.0 + 260.0 * t.sin()) / 768.0,
            )
        })
        .collect();
    let t0 = std::time::Instant::now();
    let r = procesar(
        &foto,
        &AjustesDeFigura {
            lazo: Some(lazo),
            efecto: EfectoDeFigura::QuitarFondo,
            ..Default::default()
        },
    );
    // Sin optimizar (las pruebas) va mas lento que el movil: de sobra.
    assert!(t0.elapsed().as_secs() < 20, "tardo {:?}", t0.elapsed());
    assert!(
        (398..=404).contains(&r.mapa.ancho),
        "ancho {}",
        r.mapa.ancho
    );
}

#[test]
fn el_recorte_en_fracciones_se_mueve_dentro_y_con_un_lado_minimo() {
    let r = RecorteEnFracciones::default().con(-0.5, 0.2, 0.1, 2.0);
    assert_eq!(r.x1, 0.0);
    assert!((r.x2 - 0.1).abs() < 1e-9);
    assert_eq!(r.y2, 1.0);
    let r = RecorteEnFracciones::default().con(0.99, 0.99, 0.5, 0.5);
    assert!(r.x2 - r.x1 >= 0.04 - 1e-9 && r.x2 <= 1.0);
}

// ------------------------------------------------ la libreria

fn carpeta_de_prueba(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-figuras-propias-{nombre}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn png_falso(semilla: u8, largo: usize) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend((0..largo).map(|i| (i as u8).wrapping_mul(31).wrapping_add(semilla)));
    v
}

#[test]
fn pegar_dos_veces_el_mismo_recorte_no_lo_duplica() {
    let d = carpeta_de_prueba("duplicar");
    let png = png_falso(7, 500);
    let (a, nueva) = libreria::guardar_png(&d, &png, 1_790_000_000_000).unwrap();
    assert!(nueva);
    assert_eq!(
        std::fs::read(&a.ruta).unwrap(),
        png,
        "tal cual, byte a byte"
    );
    let (b, nueva) = libreria::guardar_png(&d, &png, 1_790_000_000_001).unwrap();
    assert!(!nueva);
    assert_eq!(a.id, b.id);
    let (c, _) = libreria::guardar_png(&d, &png_falso(9, 500), 1_790_000_000_002).unwrap();
    assert_ne!(c.id, a.id);
    assert_eq!(libreria::todas(&d).len(), 2);
    // Lo que no es un PNG no entra.
    assert!(libreria::guardar_png(&d, b"hola", 0).is_err());
    assert!(libreria::borrar(&d, &a.id));
    assert!(!libreria::borrar(&d, "../fuera"));
    assert_eq!(libreria::todas(&d).len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn los_nombres_llevan_la_hora_y_azar_y_no_se_repiten() {
    let d = carpeta_de_prueba("nombres");
    std::fs::create_dir_all(&d).unwrap();
    let mut n = 0u64;
    let fijo = libreria::id_nuevo(&d, 1_790_000_000_000, || {
        n += 1;
        0
    });
    assert_eq!(
        fijo,
        format!("{}-aaaa", libreria::base36(1_790_000_000_000))
    );
    assert!(libreria::es_id_valido(&fijo));
    // Con ese ya ocupado, el siguiente es otro.
    std::fs::write(d.join(format!("{fijo}.png")), b"x").unwrap();
    let mut k = 0u64;
    let otro = libreria::id_nuevo(&d, 1_790_000_000_000, || {
        k += 1;
        k / 5
    });
    assert_ne!(otro, fijo);
    assert_eq!(libreria::base36(35), "z");
    assert_eq!(libreria::base36(36), "10");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn lo_que_llega_con_transparencia_se_guarda_y_lo_opaco_va_al_taller() {
    assert_eq!(libreria::destino_de(true), Destino::TalCual);
    assert_eq!(libreria::destino_de(false), Destino::Taller);
    let png = png_falso(1, 20);
    assert!(libreria::png_listo(&png, true, 90, 120));
    assert!(!libreria::png_listo(&png, false, 90, 120));
    assert!(!libreria::png_listo(&png, true, 4000, 120));
    assert!(!libreria::png_listo(b"RIFF....WEBP", true, 90, 120));
}

#[test]
fn el_recorte_copiado_se_ofrece_una_vez() {
    let mut o = OfertaDelPortapapeles::default();
    assert!(o.ofrecer(true, 41));
    assert!(!o.ofrecer(false, 41), "sin imagen no se ofrece");
    o.hecho(41);
    assert!(!o.ofrecer(true, 41), "ya pegado o descartado");
    assert!(o.ofrecer(true, 42), "lo copiado despues, si");
}

// ------------------------------------------------ la foto

#[test]
fn la_foto_se_reduce_a_2048_y_mide_320_en_el_dibujo() {
    assert_eq!(
        medida_reducida(4000, 3000, foto::LADO_DE_FOTO),
        (2048, 1536)
    );
    assert_eq!(medida_reducida(1200, 900, foto::LADO_DE_FOTO), (1200, 900));
    assert_eq!(
        foto::medida_en_el_dibujo(2048, 1536, foto::ANCHO_DE_FOTO),
        (320.0, 240.0)
    );
    assert_eq!(
        foto::medida_en_el_dibujo(90, 120, foto::ANCHO_DE_FIGURA),
        (120.0, 160.0)
    );
}

#[test]
fn rgba_y_vuelta() {
    let m = Mapa::de(2, 1, |x, _| if x == 0 { 0x80FF_0000 } else { 0xFF00_00FF });
    let b = m.a_rgba();
    assert_eq!(b, vec![255, 0, 0, 128, 0, 0, 255, 255]);
    assert_eq!(Mapa::de_rgba(2, 1, &b).unwrap(), m);
    assert!(Mapa::de_rgba(3, 1, &b).is_none());
}

// ------------------------------------------------ La figura vectorial (TomarDelPdfTest)

use super::vectorial;

/// El SVG a mano de `laFiguraVectorialSePintaNitidaA8AumentosSinLaSo`.
const SVG_A_MANO: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" data-pindesk=\"tomar-1\" viewBox=\"0 0 10 10\" width=\"10pt\" height=\"10pt\"><path d=\"M2 2L8 2L8 8L2 8Z\" fill=\"#000000\"/><path d=\"M1 9.5L9 9.5\" stroke=\"#000000\" stroke-width=\"0.25\" fill=\"none\"/></svg>";

fn sin_imagenes(_: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    None
}

fn alfa_en(px: &[u8], ancho: u32, x: u32, y: u32) -> u8 {
    px[((y * ancho + x) * 4 + 3) as usize]
}

#[test]
fn la_figura_vectorial_se_pinta_nitida_a_8_aumentos() {
    let d = vectorial::leer(SVG_A_MANO).expect("se lee");
    assert!(d.propio);
    assert_eq!((d.ancho, d.alto), (10.0, 10.0));
    assert_eq!(d.piezas.len(), 2);
    let (w, h, px) = vectorial::rasterizar(&d, 80, &sin_imagenes).unwrap();
    assert_eq!((w, h), (80, 80));
    // El borde del cuadro cae justo en su pixel: nada a medias.
    assert_eq!(alfa_en(&px, w, 15, 40), 0);
    assert_eq!(alfa_en(&px, w, 16, 40), 255);
    assert_eq!(alfa_en(&px, w, 63, 40), 255);
    assert_eq!(alfa_en(&px, w, 64, 40), 0);
    let a_medias = (0..70)
        .filter(|y| (25..=230).contains(&alfa_en(&px, w, 40, *y)))
        .count();
    assert_eq!(a_medias, 0);
    // La linea de un cuarto de punto, a 8x: dos pixeles enteros, no una
    // mancha.
    let linea: Vec<u32> = (70..80).filter(|y| alfa_en(&px, w, 40, *y) > 230).collect();
    assert_eq!(linea, [75, 76]);
    assert_eq!(d.medida_de_diseno(), (40, 40));
}

#[test]
fn el_lector_de_svg_entiende_lo_que_escribe_la_libreria_y_nada_mas() {
    let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" version="1.1" data-pindesk="tomar-1" width="20pt" height="10pt" viewBox="5 5 20 10">
<!-- un comentario con <path d="M0 0L1 1"/> dentro -->
<defs>
<clipPath id="c0" clipPathUnits="userSpaceOnUse"><path clip-rule="evenodd" transform="matrix(1 0 0 1 0 0)" d="M5 5L25 5L25 15L5 15Z"/></clipPath>
<clipPath id="c1" clipPathUnits="userSpaceOnUse" clip-path="url(#c0)"><path d="M5 5h10v10h-10z"/></clipPath>
</defs>
<path clip-path="url(#c1)" fill="#ff0000" fill-opacity="0.5" fill-rule="evenodd" transform="matrix(2 0 0 -2 1 30)" d="M1 1L3 1Q4 2 3 3C2 4 1 4 1 3Z"/>
<path fill="none" stroke="#0000ff" stroke-width="0.5" stroke-linecap="round" stroke-linejoin="bevel" stroke-miterlimit="10" stroke-dasharray="1 2 3" stroke-dashoffset="0.5" d="m5 5 l2 0 h3 v2"/>
<image preserveAspectRatio="none" width="1" height="1" transform="matrix(4 0 0 -3 6 9)" xlink:href="data:image/png;base64,iVBORw0K" href="data:image/png;base64,iVBORw0K"/>
<g fill-opacity="0" font-family="sans-serif"><text x="1" y="2" font-size="3">a</text></g>
</svg>
"##;
    assert!(vectorial::es_svg(svg.as_bytes()));
    assert!(!vectorial::es_svg(b"\x89PNG\r\n"));
    let d = vectorial::leer(svg).unwrap();
    assert_eq!((d.x0, d.y0, d.ancho, d.alto), (5.0, 5.0, 20.0, 10.0));
    assert_eq!(d.piezas.len(), 3, "el texto invisible no pinta");
    let vectorial::Pieza::Camino(c) = &d.piezas[0] else {
        panic!("un camino")
    };
    assert_eq!(c.matriz, [2.0, 0.0, 0.0, -2.0, 1.0, 30.0]);
    assert_eq!(c.relleno, Some([1.0, 0.0, 0.0, 0.5]));
    assert!(c.par_impar && c.trazo.is_none());
    assert_eq!(
        c.trayecto.ops,
        [
            vectorial::Paso::M,
            vectorial::Paso::L,
            vectorial::Paso::Q,
            vectorial::Paso::C,
            vectorial::Paso::Z
        ]
    );
    // Los recortes, de fuera a dentro.
    let cadena: Vec<&str> = d
        .cadena_de_recortes(&d.piezas[0])
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(cadena, ["c0", "c1"]);
    let vectorial::Pieza::Camino(t) = &d.piezas[1] else {
        panic!("el trazo")
    };
    assert!(t.relleno.is_none());
    assert_eq!(t.trazo, Some([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(t.extremo, vectorial::Extremo::Redondo);
    assert_eq!(t.union, vectorial::Union::Bisel);
    assert_eq!(
        t.guiones.as_deref(),
        Some(&[1.0, 2.0, 3.0, 1.0, 2.0, 3.0][..])
    );
    // Relativas: m5 5 l2 0 h3 v2 → (5,5) (7,5) (10,5) (10,7).
    assert_eq!(t.trayecto.nums, [5.0, 5.0, 7.0, 5.0, 10.0, 5.0, 10.0, 7.0]);
    let vectorial::Pieza::Imagen(i) = &d.piezas[2] else {
        panic!("la imagen")
    };
    assert_eq!(i.datos, [0x89, b'P', b'N', b'G', 0x0D, 0x0A]);
    assert_eq!((i.ancho, i.alto), (1.0, 1.0));
    // Lo que no se lee: con DTD, sin medida, roto.
    assert!(vectorial::leer("<!DOCTYPE svg><svg viewBox=\"0 0 1 1\"/>").is_none());
    assert!(vectorial::leer("<svg><path d=\"M0 0L1 1\"/></svg>").is_none());
    assert!(vectorial::leer("<svg viewBox=\"0 0 1 1\"><path d=\"M0 0L1 1").is_none());
    // Sin viewBox, de su ancho y alto.
    let s = vectorial::leer("<svg width=\"30pt\" height=\"15px\"/>").unwrap();
    assert_eq!((s.ancho, s.alto), (30.0, 15.0));
    assert!(!s.propio);
}

#[test]
fn la_imagen_de_dentro_cae_en_su_caja() {
    // Una imagen de 1x1 roja en el cuadrado unidad, llevada a (2,2)-(6,6)
    // con la y hacia arriba como la escribe la libreria.
    let svg = "<svg viewBox=\"0 0 8 8\"><image width=\"1\" height=\"1\" transform=\"matrix(4 0 0 -4 2 6)\" href=\"data:image/png;base64,AAAA\"/></svg>";
    let d = vectorial::leer(svg).unwrap();
    let roja = |_: &[u8]| Some((1, 1, vec![255, 0, 0, 255]));
    let (w, _, px) = vectorial::rasterizar(&d, 80, &roja).unwrap();
    assert_eq!(alfa_en(&px, w, 40, 40), 255);
    assert_eq!(px[((40 * w + 40) * 4) as usize], 255);
    assert_eq!(alfa_en(&px, w, 10, 10), 0);
    assert_eq!(alfa_en(&px, w, 70, 70), 0);
}

#[test]
fn guardar_un_svg_en_mias_no_lo_duplica_y_convive_con_los_png() {
    let d = carpeta_de_prueba("svg");
    let (a, nueva) = libreria::guardar_svg(&d, SVG_A_MANO.as_bytes(), 1_790_000_000_000).unwrap();
    assert!(nueva && a.vectorial());
    assert_eq!(a.ruta.extension().unwrap(), "svg");
    let (b, nueva) = libreria::guardar_svg(&d, SVG_A_MANO.as_bytes(), 1_790_000_000_001).unwrap();
    assert!(!nueva, "el mismo dos veces no se repite");
    assert_eq!(a.id, b.id);
    assert!(
        libreria::guardar_svg(&d, b"<svg/>", 0).is_err(),
        "sin medida no se pinta"
    );
    let png = png_falso(3, 200);
    let (p, _) = libreria::guardar_png(&d, &png, 1_790_000_000_002).unwrap();
    assert!(!p.vectorial());
    assert_eq!(libreria::todas(&d).len(), 2);
    assert!(libreria::borrar(&d, &a.id));
    assert_eq!(libreria::todas(&d).len(), 1);
    let _ = std::fs::remove_dir_all(&d);
}

// ------------------------------------------------ CompartirDesdeMiasTest

#[test]
fn compartir_desde_mias_ofrece_png_primero_y_svg_solo_si_es_vectorial() {
    use libreria::FormatoAlCompartir as F;
    assert_eq!(
        libreria::formatos_para_compartir(true),
        vec![F::Png, F::Svg, F::Pdf]
    );
    assert_eq!(
        libreria::formatos_para_compartir(false),
        vec![F::Png, F::Pdf]
    );
    assert_eq!(
        libreria::nombre_para_compartir("k9x2", F::Svg),
        "PinDesk-k9x2.svg"
    );
    assert_eq!(F::Pdf.rotulo(), "PDF");
}

#[test]
fn el_png_de_una_vectorial_al_compartir_tiene_2048_de_lado_mayor() {
    assert_eq!(libreria::ancho_al_compartir(300.0, 100.0), 2048);
    assert_eq!(libreria::ancho_al_compartir(100.0, 100.0), 2048);
    assert_eq!(libreria::ancho_al_compartir(100.0, 400.0), 512);
    assert_eq!(libreria::ancho_al_compartir(0.0, 400.0), 1);
}
