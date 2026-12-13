//! **Cuanto tarda en abrirse un lienzo, paso a paso** (Android 0.283, el
//! usuario en el P40: «abrir el lienzo tarda unos 5 segundos»). Los mismos
//! tres lienzos inventados que `AperturaDelLienzoTiempoTest` del movil
//! —vacio; mediano con 500 trazos y 10 fotos; grande, un cuaderno de 20
//! hojas con 5 000 trazos y 40 fotos— y uno «enorme» de trazos largos, en el
//! formato que escribe el movil (puntos como objetos, `pressures`, `files`
//! con la ruta). Se cronometra lo que hace el PC antes de ensenar nada:
//! leer el JSON, pasarlo a escena, la rejilla y la geometria del primer
//! fotograma (al encuadre de todo y al 100 %).
//!
//! Las fotos no son de este crate (las decodifica `pindesk-codec`): aqui
//! solo cuentan como elementos.
//!
//! `cargo test --release -p pindesk-motor2d --test apertura_del_lienzo -- --ignored --nocapture`

use std::time::Instant;

use pindesk_motor2d::cache::Cache;
use pindesk_motor2d::excalidraw;
use pindesk_motor2d::indice::Rejilla;
use pindesk_motor2d::marco::{ANCHO_DE_LA_HOJA, HUECO_ENTRE_HOJAS};
use serde_json::{Value, json};

/// Un azar fijo y sin dependencias (xorshift), para que el lienzo sea
/// siempre el mismo.
struct Azar(u64);
impl Azar {
    fn real(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn trazo(r: &mut Azar, id: &str, x: f64, y: f64, n: usize) -> Value {
    let (mut px, mut py) = (0.0f64, 0.0f64);
    let mut puntos = Vec::with_capacity(n);
    let mut presiones = Vec::with_capacity(n);
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for _ in 0..n {
        puntos.push(json!({"x": px, "y": py}));
        presiones.push(0.3 + r.real() * 0.5);
        x0 = x0.min(px);
        y0 = y0.min(py);
        x1 = x1.max(px);
        y1 = y1.max(py);
        px += r.real() * 4.0 - 0.5;
        py += r.real() * 6.0 - 3.0;
    }
    json!({
        "id": id, "type": "freedraw", "x": x, "y": y,
        "width": x1 - x0, "height": y1 - y0, "angle": 0,
        "strokeColor": "#1e1e1e", "backgroundColor": "transparent",
        "fillStyle": "solid", "strokeWidth": 2.0, "strokeStyle": "solid",
        "roughness": 1, "opacity": 100, "seed": (r.real() * 2e9) as i64 + 1,
        "version": 1, "isDeleted": false,
        "points": puntos, "pressures": presiones, "simulatePressure": false
    })
}

fn imagen(id: &str, fichero: &str, x: f64, y: f64) -> Value {
    json!({
        "id": id, "type": "image", "x": x, "y": y, "width": 320.0, "height": 240.0,
        "angle": 0, "strokeColor": "transparent", "backgroundColor": "transparent",
        "seed": 1, "version": 1, "isDeleted": false, "fileId": fichero, "status": "saved"
    })
}

fn hoja(i: usize, y: f64, alto: f64) -> Value {
    json!({
        "id": format!("hoja-{i}"), "type": "frame", "x": 0.0, "y": y,
        "width": ANCHO_DE_LA_HOJA as f64, "height": alto, "angle": 0,
        "strokeColor": "#bbbbbb", "backgroundColor": "transparent",
        "seed": 1, "version": 1, "isDeleted": false, "locked": true,
        "papel": "A4", "pauta": "rayada", "name": format!("Hoja {}", i + 1)
    })
}

fn ficheros(n: usize) -> Value {
    let mut m = serde_json::Map::new();
    for i in 0..n {
        let id = format!("foto-inventada-{i}");
        m.insert(
            id.clone(),
            json!({"id": id, "mimeType": "image/jpeg", "path": format!("imagenes/{id}"), "created": 1}),
        );
    }
    Value::Object(m)
}

fn documento(elementos: Vec<Value>, fotos: usize) -> String {
    serde_json::to_string(&json!({
        "type": "excalidraw", "version": 2, "source": "pindesk-android",
        "elements": elementos,
        "appState": {"viewBackgroundColor": "#ffffff"},
        "files": ficheros(fotos)
    }))
    .unwrap()
}

/// Los lienzos inventados, como en el movil.
pub fn mediano() -> String {
    let mut r = Azar(11);
    let mut l = Vec::new();
    for k in 0..500 {
        let (x, y) = (r.real() * 1000.0, r.real() * 2000.0);
        l.push(trazo(&mut r, &format!("t-{k}"), x, y, 60));
    }
    for i in 0..10 {
        l.push(imagen(
            &format!("img-{i}"),
            &format!("foto-inventada-{i}"),
            (i % 3) as f64 * 340.0,
            2100.0 + (i / 3) as f64 * 260.0,
        ));
    }
    documento(l, 10)
}

/// Un cuaderno de `hojas` hojas A4 con `por_hoja` trazos de `puntos` puntos
/// y dos fotos por hoja.
pub fn cuaderno(hojas: usize, por_hoja: usize, puntos: usize) -> String {
    let mut r = Azar(13);
    let ancho = ANCHO_DE_LA_HOJA as f64;
    let alto = ancho * 1.414;
    let mut l = Vec::new();
    for i in 0..hojas {
        l.push(hoja(i, i as f64 * (alto + HUECO_ENTRE_HOJAS as f64), alto));
    }
    for i in 0..hojas {
        let y0 = i as f64 * (alto + HUECO_ENTRE_HOJAS as f64);
        for k in 0..por_hoja {
            let (x, y) = (
                40.0 + r.real() * (ancho - 160.0),
                y0 + 40.0 + r.real() * (alto - 160.0),
            );
            l.push(trazo(&mut r, &format!("t-{i}-{k}"), x, y, puntos));
        }
        l.push(imagen(
            &format!("img-{i}-a"),
            &format!("foto-inventada-{}", 2 * i),
            60.0,
            y0 + 300.0,
        ));
        l.push(imagen(
            &format!("img-{i}-b"),
            &format!("foto-inventada-{}", 2 * i + 1),
            420.0,
            y0 + 600.0,
        ));
    }
    documento(l, 2 * hojas)
}

fn ms(desde: Instant) -> f64 {
    desde.elapsed().as_secs_f64() * 1000.0
}

/// Lo que tarda cada paso de abrir `texto` en una ventana de 1920 x 1080.
fn medir(nombre: &str, texto: &str) {
    let t = Instant::now();
    let lienzo = excalidraw::leer(texto).unwrap();
    let leer = ms(t);

    let t = Instant::now();
    let copia = std::hint::black_box(lienzo.clone());
    let clonar = ms(t);
    drop(copia);

    let t = Instant::now();
    let escena = excalidraw::a_escena(&lienzo);
    let a_escena = ms(t);

    let t = Instant::now();
    let fotos = excalidraw::ficheros(&lienzo).len();
    let caja = escena
        .visibles()
        .map(|e| e.caja())
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
        .unwrap_or((0.0, 0.0, 1.0, 1.0));
    let mut rejilla = Rejilla::nueva();
    rejilla.sincronizar(&escena);
    let rejilla_ms = ms(t);

    // Al encuadre de todo (como abre hoy el PC) y al 100 % (lo que se veria
    // abriendo donde se dejo, una hoja a la vista).
    let (w, h) = (1920.0f32, 1080.0f32);
    let zoom_todo = (w / (caja.2 - caja.0).max(1.0))
        .min(h / (caja.3 - caja.1).max(1.0))
        .clamp(0.05, 30.0);
    let geometria = |zoom: f32, vista: (f32, f32, f32, f32)| {
        let mut cache = Cache::nueva();
        let t = Instant::now();
        let mut ordenes = 0usize;
        for id in rejilla.candidatos(vista) {
            if let Some(e) = escena.elementos.iter().find(|e| e.id == id) {
                ordenes += cache.ordenes(e, zoom).len();
            }
        }
        (ms(t), ordenes)
    };
    // La busqueda por id de arriba es lineal: se descuenta midiendola sola.
    let busqueda = {
        let t = Instant::now();
        let mut n = 0;
        for id in rejilla.candidatos(caja) {
            n += escena
                .elementos
                .iter()
                .position(|e| e.id == id)
                .unwrap_or(0);
        }
        std::hint::black_box(n);
        ms(t)
    };
    let (geo_todo, ord_todo) = geometria(zoom_todo, caja);
    let vista_100 = (caja.0, caja.1, caja.0 + w, caja.1 + h);
    let (geo_100, ord_100) = geometria(1.0, vista_100);
    let busqueda_100 = {
        let t = Instant::now();
        let mut n = 0;
        for id in rejilla.candidatos(vista_100) {
            n += escena
                .elementos
                .iter()
                .position(|e| e.id == id)
                .unwrap_or(0);
        }
        std::hint::black_box(n);
        ms(t)
    };
    let puntos: usize = escena
        .elementos
        .iter()
        .map(|e| match &e.figura {
            pindesk_motor2d::Figura::Lapiz { puntos, .. } => puntos.len(),
            _ => 0,
        })
        .sum();
    println!(
        "| {nombre} | {:.1} MB | {} | {} | {fotos} | {leer:.0} | {clonar:.0} | {a_escena:.0} | {rejilla_ms:.0} | {:.0} ({ord_todo}) | {:.0} ({ord_100}) |",
        texto.len() as f64 / 1e6,
        escena.elementos.len(),
        puntos,
        (geo_todo - busqueda).max(0.0),
        (geo_100 - busqueda_100).max(0.0),
    );
}

#[test]
#[ignore = "medida: --ignored --nocapture, mejor en --release"]
fn tabla_de_tiempos_de_abrir() {
    println!(
        "| lienzo | JSON | elementos | puntos | fotos | leer ms | clonar ms | a_escena ms | rejilla ms | geometria todo ms (ordenes) | geometria 100 % ms (ordenes) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    medir("vacio", &documento(Vec::new(), 0));
    medir("mediano", &mediano());
    medir("grande (20 hojas, 5000 trazos)", &cuaderno(20, 250, 60));
    medir(
        "enorme (40 hojas, 12000 trazos x 200)",
        &cuaderno(40, 300, 200),
    );

    // Reabrir el mismo fichero sin que haya cambiado (`leidos`).
    let ruta = std::env::temp_dir().join(format!(
        "pindesk-apertura-{}.excalidraw",
        std::process::id()
    ));
    std::fs::write(&ruta, cuaderno(20, 250, 60)).unwrap();
    let t = Instant::now();
    let primera = pindesk_motor2d::leidos::leer(&ruta).unwrap();
    let leer_disco = ms(t);
    let t = Instant::now();
    let segunda = pindesk_motor2d::leidos::leer(&ruta).unwrap();
    let reabrir = ms(t);
    assert!(std::sync::Arc::ptr_eq(&primera, &segunda));
    println!(
        "\ngrande, de disco: primera vez {leer_disco:.0} ms, reabrir sin cambios {reabrir:.2} ms"
    );
    let _ = std::fs::remove_file(&ruta);
}
