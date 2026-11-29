//! **El constructor de las piezas**: de una receta a sus elementos de
//! Excalidraw, ya agrupados (`Piezas.construir` del movil, con sus mismas
//! medidas, roles, colores y letras: `docs/piezas-de-anotar.md` §3).
//!
//! Todas salen **alrededor del origen** (el centro de la nota, el de la
//! insignia, el principio de una flecha…) y quien las pone las lleva a su
//! sitio. Se construyen como el JSON que escribe el movil y se leen con el
//! mismo puente que un fichero suyo (`excalidraw::elementos_de_json`): lo
//! que sale de aqui es, campo a campo, lo que saldria de abrir lo suyo.

use serde_json::{Map, Value, json};

use super::geometria::{self, P};
use super::{AzarDeJava, ColorDePieza, Receta, TipoDePieza, hash_de_java, letras, numero, tintas};
use crate::Elemento;

/// El grosor fino de los trazos a mano (el lapiz pinta unas cuatro veces su
/// numero).
pub const GROSOR_FINO: f64 = 0.8;
/// La opacidad del marcador fluorescente.
pub const OPACIDAD_DEL_MARCADOR: i64 = 40;
/// La holgura del texto medido: un redondeo no puede mandar la ultima
/// palabra al renglon siguiente.
const HOLGURA: f64 = 0.04;

/// **Lo que mide un texto con su letra**: ancho y alto (con sus saltos), en
/// las unidades del tamano dado. El de verdad es `medidor_real` (DirectWrite
/// si la aplicacion lo instalo; a ojo si no).
pub type Medidor = dyn Fn(&str, u8, f64) -> (f64, f64);

/// La medida con la letra de verdad, la misma del pintor (`texto::medida`).
pub fn medidor_real(texto: &str, familia: u8, tam: f64) -> (f64, f64) {
    let nombre = crate::texto::nombre_de_familia(Some(familia));
    let (w, h) = crate::texto::medida(
        texto,
        tam as f32,
        nombre,
        crate::texto::EstiloDeTexto::default(),
    );
    (w as f64, h as f64)
}

/// Un grupo nuevo para una pieza (`pieza-<id>`): la hora y un contador, que
/// no se repiten en la sesion; el movil pone un nanoid.
pub fn grupo_nuevo(ahora_ms: i64) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let n = CUENTA.fetch_add(1, Ordering::Relaxed);
    format!("pieza-{:x}{:03x}", ahora_ms.max(0), n & 0xfff)
}

/// **Los elementos de la pieza de `receta`**, alrededor del origen, con el
/// grupo `grupo`, como JSON de Excalidraw.
pub fn construir_json(receta: &Receta, grupo: &str, medidor: &Medidor, ahora: i64) -> Vec<Value> {
    let mut o = Obra::nueva(receta, grupo, medidor, ahora);
    match receta.tipo {
        TipoDePieza::Emoji => emoji(&mut o),
        TipoDePieza::Nota | TipoDePieza::Acta => nota(&mut o),
        TipoDePieza::Banner => banner(&mut o),
        TipoDePieza::Insignia => insignia(&mut o),
        TipoDePieza::Sello => sello(&mut o),
        TipoDePieza::Bocadillo => bocadillo(&mut o),
        TipoDePieza::Circulo => circulo(&mut o),
        TipoDePieza::Subrayado => subrayado(&mut o),
        TipoDePieza::Marcador => marcador(&mut o),
        TipoDePieza::Flecha => flecha(&mut o),
        TipoDePieza::Membrete => membrete(&mut o),
        TipoDePieza::Avance => avance(&mut o),
        TipoDePieza::Flujo => flujo(&mut o),
        TipoDePieza::Firma => firma(&mut o),
        TipoDePieza::Tarjeta => tarjeta(&mut o),
        TipoDePieza::Seccion => seccion(&mut o),
        TipoDePieza::Visto => visto(&mut o),
    }
    o.json()
}

/// Lo mismo, como elementos del motor y con el origen en `(x, y)`.
pub fn construir_en(
    receta: &Receta,
    grupo: &str,
    x: f64,
    y: f64,
    medidor: &Medidor,
    ahora: i64,
) -> Vec<Elemento> {
    let mut v =
        crate::excalidraw::elementos_de_json(&construir_json(receta, grupo, medidor, ahora));
    if x != 0.0 || y != 0.0 {
        for e in &mut v {
            e.mover(x as f32, y as f32);
        }
    }
    v
}

// -------------------------------------------------------------------------
// La mesa de montaje
// -------------------------------------------------------------------------

/// Un texto ya medido (y partido, si tenia tope), en medidas de diseno.
#[derive(Debug, Clone)]
struct Medido {
    texto: String,
    w: f64,
    h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Alinear {
    Izquierda,
    Centro,
    Derecha,
}

impl Alinear {
    fn palabra(self) -> &'static str {
        match self {
            Alinear::Izquierda => "left",
            Alinear::Centro => "center",
            Alinear::Derecha => "right",
        }
    }
}

/// Una parte de la pieza antes de ser JSON: en medidas de la capa (ya por
/// la escala). Los puntos, relativos a `(x, y)`.
#[derive(Debug, Clone)]
struct Parte {
    tipo: &'static str,
    rol: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    angulo: f64,
    trazo: String,
    fondo: String,
    relleno: &'static str,
    grosor: f64,
    rugosa: i64,
    opacidad: i64,
    /// `roundness.type`: 3 adaptativo (cajas), 2 proporcional (curvas).
    redondo: Option<u8>,
    texto: Option<(String, f64, u8, Alinear, bool)>,
    puntos: Vec<P>,
    inicio: Option<&'static str>,
    fin: Option<&'static str>,
}

impl Parte {
    fn centro(&self) -> P {
        if self.puntos.is_empty() {
            return (self.x + self.w / 2.0, self.y + self.h / 2.0);
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (px, py) in &self.puntos {
            (x0, y0, x1, y1) = (x0.min(*px), y0.min(*py), x1.max(*px), y1.max(*py));
        }
        (self.x + (x0 + x1) / 2.0, self.y + (y0 + y1) / 2.0)
    }
}

struct Obra<'a> {
    receta: &'a Receta,
    grupo: &'a str,
    medidor: &'a Medidor,
    ahora: i64,
    /// A cuantas unidades de la capa va un pixel de diseno.
    k: f64,
    partes: Vec<Parte>,
}

/// La semilla de un id, como la del movil (`hashCode and 0x7fffffff`, al
/// menos 1).
fn semilla(de: &str) -> i64 {
    ((hash_de_java(de) & 0x7fff_ffff) as i64).max(1)
}

impl<'a> Obra<'a> {
    fn nueva(receta: &'a Receta, grupo: &'a str, medidor: &'a Medidor, ahora: i64) -> Obra<'a> {
        let k = if receta.escala.is_finite() && receta.escala > 0.0 {
            receta.escala
        } else {
            1.0
        };
        Obra {
            receta,
            grupo,
            medidor,
            ahora,
            k,
            partes: Vec::new(),
        }
    }

    fn azar(&self) -> AzarDeJava {
        AzarDeJava::del_grupo(self.grupo)
    }

    /// Lo que ocupa `texto` con esa letra; con `tope`, partido en renglones
    /// que caben (`renglonesQueCaben` del movil).
    fn medir(&self, texto: &str, familia: u8, tamano: f64, tope: Option<f64>) -> Medido {
        if texto.trim().is_empty() {
            return Medido {
                texto: String::new(),
                w: 0.0,
                h: 0.0,
            };
        }
        let real = tamano * self.k;
        let partido = match tope {
            Some(t) if t > 0.0 => crate::texto_pegado::ajustar(texto, (t * self.k) as f32, &|r| {
                (self.medidor)(r, familia, real).0 as f32
            }),
            _ => texto.to_string(),
        };
        let (w, h) = (self.medidor)(&partido, familia, real);
        Medido {
            w: (w + real * HOLGURA) / self.k,
            h: h / self.k,
            texto: partido,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn caja(
        &mut self,
        rol: &str,
        (x, y, w, h): (f64, f64, f64, f64),
        trazo: &str,
        fondo: &str,
        grosor: f64,
        redonda: bool,
        opacidad: i64,
        rugosa: i64,
        tipo: &'static str,
        relleno: &'static str,
        angulo: f64,
    ) {
        let k = self.k;
        self.partes.push(Parte {
            tipo,
            rol: rol.into(),
            x: x * k,
            y: y * k,
            w: w * k,
            h: h * k,
            angulo,
            trazo: trazo.into(),
            fondo: fondo.into(),
            relleno,
            grosor: grosor * k,
            rugosa,
            opacidad,
            redondo: redonda.then_some(3),
            texto: None,
            puntos: Vec::new(),
            inicio: None,
            fin: None,
        });
    }

    /// Una caja con lo de fabrica de `caja()` del movil: trazo de 2, redonda,
    /// opaca, lisa, rectangulo y relleno solido.
    fn caja_simple(&mut self, rol: &str, r: (f64, f64, f64, f64), trazo: &str, fondo: &str) {
        self.caja(
            rol,
            r,
            trazo,
            fondo,
            2.0,
            true,
            100,
            0,
            "rectangle",
            "solid",
            0.0,
        );
    }

    /// Un texto. `(x, y)` es su esquina de arriba: la izquierda, el centro o
    /// la derecha segun `alinear`. Uno vacio no deja nada.
    #[allow(clippy::too_many_arguments)]
    fn texto(
        &mut self,
        rol: &str,
        x: f64,
        y: f64,
        m: &Medido,
        familia: u8,
        tamano: f64,
        color: &str,
        alinear: Alinear,
        negrita: bool,
    ) {
        if m.texto.is_empty() {
            return;
        }
        let x0 = match alinear {
            Alinear::Centro => x - m.w / 2.0,
            Alinear::Derecha => x - m.w,
            Alinear::Izquierda => x,
        };
        let k = self.k;
        self.partes.push(Parte {
            tipo: "text",
            rol: rol.into(),
            x: x0 * k,
            y: y * k,
            w: m.w * k,
            h: m.h * k,
            angulo: 0.0,
            trazo: color.into(),
            fondo: "transparent".into(),
            relleno: "solid",
            grosor: 2.0 * k,
            rugosa: 0,
            opacidad: 100,
            redondo: None,
            texto: Some((m.texto.clone(), tamano * k, familia, alinear, negrita)),
            puntos: Vec::new(),
            inicio: None,
            fin: None,
        });
    }

    /// Una linea, una flecha o un trazo a mano por `puntos` (medidas de
    /// diseno, absolutas).
    #[allow(clippy::too_many_arguments)]
    fn camino(
        &mut self,
        rol: &str,
        tipo: &'static str,
        puntos: &[P],
        color: &str,
        grosor: f64,
        fin: Option<&'static str>,
        inicio: Option<&'static str>,
        curva: bool,
        rugosa: i64,
    ) {
        let Some(&(ox, oy)) = puntos.first() else {
            return;
        };
        let k = self.k;
        let relativos: Vec<P> = puntos
            .iter()
            .map(|(x, y)| ((x - ox) * k, (y - oy) * k))
            .collect();
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (px, py) in &relativos {
            (x0, y0, x1, y1) = (x0.min(*px), y0.min(*py), x1.max(*px), y1.max(*py));
        }
        self.partes.push(Parte {
            tipo,
            rol: rol.into(),
            x: ox * k,
            y: oy * k,
            w: x1 - x0,
            h: y1 - y0,
            angulo: 0.0,
            trazo: color.into(),
            fondo: "transparent".into(),
            relleno: "solid",
            grosor: grosor * k,
            rugosa,
            opacidad: 100,
            redondo: curva.then_some(2),
            texto: None,
            puntos: relativos,
            inicio,
            fin,
        });
    }

    /// Una raya recta de dos puntos, sin puntas.
    fn raya(&mut self, rol: &str, puntos: &[P], color: &str, grosor: f64) {
        self.camino(rol, "line", puntos, color, grosor, None, None, false, 0);
    }

    /// Una flecha recta con su punta al final.
    fn paso(&mut self, rol: &str, puntos: &[P], color: &str, grosor: f64) {
        self.camino(
            rol,
            "arrow",
            puntos,
            color,
            grosor,
            Some("arrow"),
            None,
            false,
            0,
        );
    }

    /// Gira todo lo montado `grados` alrededor del origen, como un grupo de
    /// Excalidraw: cada parte gira sobre si misma y su centro da la vuelta.
    fn girar(&mut self, grados: f64) {
        if grados == 0.0 || !grados.is_finite() {
            return;
        }
        let rad = grados.to_radians();
        for p in &mut self.partes {
            let c = p.centro();
            let n = geometria::girar(c, (0.0, 0.0), rad);
            p.x += n.0 - c.0;
            p.y += n.1 - c.1;
            p.angulo += rad;
        }
    }

    fn datos(&self, rol: &str) -> Value {
        let tipo = self.receta.tipo;
        let mut m = Map::new();
        m.insert("pindesk".into(), Value::String(tipo.palabra().into()));
        // El emoji va pelado: `{pindesk: "emoji"}`.
        if tipo != TipoDePieza::Emoji {
            m.insert("rol".into(), Value::String(rol.into()));
            if rol == tipo.base() {
                m.insert("pieza".into(), self.receta.a_json());
            }
        }
        Value::Object(m)
    }

    /// Las partes, a JSON: con su rol unico (`raya`, `raya-2`…), su id
    /// `<grupo>-<rol>`, el grupo y el `customData`.
    fn json(self) -> Vec<Value> {
        let mut vistos = std::collections::HashSet::new();
        let mut salida = Vec::with_capacity(self.partes.len());
        for p in &self.partes {
            let mut rol = p.rol.clone();
            let mut n = 2;
            while !vistos.insert(rol.clone()) {
                rol = format!("{}-{n}", p.rol);
                n += 1;
            }
            let id = format!("{}-{rol}", self.grupo);
            let mut v = json!({
                "type": p.tipo,
                "id": id,
                "x": p.x,
                "y": p.y,
                "width": p.w,
                "height": p.h,
                "angle": p.angulo,
                "strokeColor": p.trazo,
                "backgroundColor": p.fondo,
                "fillStyle": p.relleno,
                "strokeWidth": p.grosor,
                "strokeStyle": "solid",
                "roughness": p.rugosa,
                "opacity": p.opacidad,
                "seed": semilla(&id),
                "versionNonce": semilla(&format!("n{id}")),
                "version": 1,
                "updated": self.ahora,
                "isDeleted": false,
                "locked": false,
                "groupIds": [self.grupo],
                "boundElements": Value::Null,
                "roundness": p.redondo.map_or(Value::Null, |t| json!({ "type": t })),
                "customData": self.datos(&rol),
            });
            let m = v.as_object_mut().expect("objeto");
            if let Some((texto, tam, familia, alinear, negrita)) = &p.texto {
                m.insert("text".into(), Value::String(texto.clone()));
                m.insert("originalText".into(), Value::String(texto.clone()));
                m.insert("fontSize".into(), numero(*tam));
                m.insert("fontFamily".into(), Value::from(*familia));
                m.insert("textAlign".into(), Value::String(alinear.palabra().into()));
                m.insert("verticalAlign".into(), Value::String("top".into()));
                if *negrita {
                    m.insert("negrita".into(), Value::Bool(true));
                }
            }
            if !p.puntos.is_empty() {
                let puntos: Vec<Value> = p
                    .puntos
                    .iter()
                    .map(|(x, y)| json!({ "x": x, "y": y }))
                    .collect();
                m.insert("points".into(), Value::Array(puntos));
                if p.tipo == "freedraw" {
                    m.insert(
                        "pressures".into(),
                        Value::Array(vec![numero(0.5); p.puntos.len()]),
                    );
                    m.insert("simulatePressure".into(), Value::Bool(true));
                } else {
                    m.insert(
                        "startArrowhead".into(),
                        p.inicio.map_or(Value::Null, |s| Value::String(s.into())),
                    );
                    m.insert(
                        "endArrowhead".into(),
                        p.fin.map_or(Value::Null, |s| Value::String(s.into())),
                    );
                }
            }
            salida.push(v);
        }
        salida
    }
}

// -------------------------------------------------------------------------
// Cada pieza (`docs/piezas-de-anotar.md` §3)
// -------------------------------------------------------------------------

use Alinear::{Centro, Derecha, Izquierda};

const NADA: &str = "transparent";

/// §1 — Un texto con un emoji, centrado en el origen.
fn emoji(o: &mut Obra) {
    let tam = o.receta.n("tamano", 48.0);
    let m = o.medir(o.receta.t("emoji", "📌"), letras::A_MANO, tam, None);
    o.texto(
        "emoji",
        0.0,
        -m.h / 2.0,
        &m,
        letras::A_MANO,
        tam,
        tintas::TEXTO,
        Centro,
        false,
    );
}

/// §2 — La nota adhesiva (y el acta del kit): papel pastel con borde fuerte,
/// sombra, cinta y giro; el alto sale del texto.
fn nota(o: &mut Obra) {
    let r = o.receta;
    let c = r.color;
    let ancho = r.n("ancho", 220.0).clamp(120.0, 900.0);
    let margen = 14.0;
    let emoji = o.medir(r.t("emoji", ""), letras::A_MANO, 26.0, None);
    let sangria = if emoji.w > 0.0 { emoji.w + 8.0 } else { 0.0 };
    let titulo = o.medir(
        r.t("titulo", ""),
        letras::TITULO,
        22.0,
        Some(ancho - 2.0 * margen - sangria),
    );
    let cuerpo = o.medir(
        r.t("cuerpo", ""),
        letras::A_MANO,
        18.0,
        Some(ancho - 2.0 * margen),
    );
    let cabecera = emoji.h.max(titulo.h);
    let arriba = margen + 8.0;
    let alto = arriba
        + cabecera
        + if cuerpo.h > 0.0 && cabecera > 0.0 {
            8.0
        } else {
            0.0
        }
        + cuerpo.h
        + margen;
    let (x0, y0) = (-ancho / 2.0, -alto / 2.0);
    o.caja(
        "sombra",
        (x0 + 4.0, y0 + 6.0, ancho, alto),
        NADA,
        "#000000",
        2.0,
        true,
        14,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.caja(
        "papel",
        (x0, y0, ancho, alto),
        c.fuerte(),
        c.pastel(),
        2.0,
        true,
        100,
        1,
        "rectangle",
        "solid",
        0.0,
    );
    o.caja(
        "cinta",
        (-36.0, y0 - 10.0, 72.0, 22.0),
        NADA,
        c.fuerte(),
        2.0,
        false,
        45,
        0,
        "rectangle",
        "solid",
        -0.04,
    );
    let y_cab = y0 + arriba;
    o.texto(
        "emoji",
        x0 + margen,
        y_cab + (cabecera - emoji.h) / 2.0,
        &emoji,
        letras::A_MANO,
        26.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    o.texto(
        "titulo",
        x0 + margen + sangria,
        y_cab + (cabecera - titulo.h) / 2.0,
        &titulo,
        letras::TITULO,
        22.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    o.texto(
        "cuerpo",
        x0 + margen,
        y_cab + cabecera + if cabecera > 0.0 { 8.0 } else { 0.0 },
        &cuerpo,
        letras::A_MANO,
        18.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    o.girar(r.n("giro", -2.0));
}

/// §3 — La cabecera: barra pastel, franja fuerte, emoji, titulo, subtitulo y
/// fecha a la derecha.
fn banner(o: &mut Obra) {
    let r = o.receta;
    let c = r.color;
    let margen = 14.0;
    let franja = 10.0;
    let emoji = o.medir(r.t("emoji", ""), letras::A_MANO, 30.0, None);
    let titulo = o.medir(r.t("titulo", ""), letras::TITULO, 26.0, None);
    let sub = o.medir(r.t("subtitulo", ""), letras::LIMPIA, 14.0, None);
    let fecha = o.medir(r.t("fecha", ""), letras::A_MANO, 18.0, None);
    let textos = titulo.h + if sub.h > 0.0 { sub.h + 2.0 } else { 0.0 };
    let alto = textos.max(emoji.h).max(fecha.h) + 2.0 * margen;
    let x_emoji = franja + margen;
    let x_texto = x_emoji + if emoji.w > 0.0 { emoji.w + 10.0 } else { 0.0 };
    let ancho = r.n("ancho", 0.0).max(
        x_texto + titulo.w.max(sub.w) + if fecha.w > 0.0 { 24.0 + fecha.w } else { 0.0 } + margen,
    );
    let (x0, y0) = (-ancho / 2.0, -alto / 2.0);
    o.caja_simple("barra", (x0, y0, ancho, alto), NADA, c.pastel());
    o.caja_simple("franja", (x0, y0, franja, alto), NADA, c.fuerte());
    o.texto(
        "emoji",
        x0 + x_emoji,
        y0 + (alto - emoji.h) / 2.0,
        &emoji,
        letras::A_MANO,
        30.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    let y_texto = y0 + (alto - textos) / 2.0;
    o.texto(
        "titulo",
        x0 + x_texto,
        y_texto,
        &titulo,
        letras::TITULO,
        26.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    o.texto(
        "subtitulo",
        x0 + x_texto,
        y_texto + titulo.h + 2.0,
        &sub,
        letras::LIMPIA,
        14.0,
        tintas::APAGADA,
        Izquierda,
        false,
    );
    o.texto(
        "fecha",
        x0 + ancho - margen,
        y0 + (alto - fecha.h) / 2.0,
        &fecha,
        letras::A_MANO,
        18.0,
        tintas::APAGADA,
        Derecha,
        false,
    );
}

/// §4 — La insignia: circulo fuerte con su numero blanco.
fn insignia(o: &mut Obra) {
    let r = o.receta;
    let d = r.n("tamano", 34.0).clamp(12.0, 400.0);
    let numero = (r.n("numero", 1.0) as i64).max(1).to_string();
    o.caja(
        "circulo",
        (-d / 2.0, -d / 2.0, d, d),
        r.color.fuerte(),
        r.color.fuerte(),
        1.5,
        true,
        100,
        0,
        "ellipse",
        "solid",
        0.0,
    );
    // Tres cifras caben estrechando la letra, no agrandando el circulo.
    let tam = d * if numero.chars().count() >= 3 {
        0.42
    } else {
        0.56
    };
    let m = o.medir(&numero, letras::TITULO, tam, None);
    o.texto(
        "numero",
        0.0,
        -m.h / 2.0,
        &m,
        letras::TITULO,
        tam,
        tintas::BLANCO,
        Centro,
        false,
    );
}

/// §5 — El sello: texto en mayusculas dentro de un doble marco a su medida,
/// de un solo color, girado.
fn sello(o: &mut Obra) {
    let r = o.receta;
    let tinta = r.t("tinta", tintas::ROJO).to_string();
    let texto = o.medir(
        &r.t("texto", "SELLO").to_uppercase(),
        letras::TITULO,
        30.0,
        None,
    );
    let fecha = o.medir(r.t("fecha", ""), letras::TITULO, 14.0, None);
    let (mx, my) = (18.0, 10.0);
    let dentro = texto.h + if fecha.h > 0.0 { fecha.h + 2.0 } else { 0.0 };
    let ancho = texto.w.max(fecha.w) + 2.0 * mx;
    let alto = dentro + 2.0 * my;
    let aire = 6.0;
    o.caja(
        "marco",
        (
            -ancho / 2.0 - aire,
            -alto / 2.0 - aire,
            ancho + 2.0 * aire,
            alto + 2.0 * aire,
        ),
        &tinta,
        NADA,
        3.0,
        true,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.caja(
        "marco-interior",
        (-ancho / 2.0, -alto / 2.0, ancho, alto),
        &tinta,
        NADA,
        1.5,
        true,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.texto(
        "texto",
        0.0,
        -dentro / 2.0,
        &texto,
        letras::TITULO,
        30.0,
        &tinta,
        Centro,
        false,
    );
    o.texto(
        "fecha",
        0.0,
        -dentro / 2.0 + texto.h + 2.0,
        &fecha,
        letras::TITULO,
        14.0,
        &tinta,
        Centro,
        false,
    );
    o.girar(r.n("giro", -5.0));
}

/// §6 — El bocadillo: la caja con su texto, centrada en el origen, y la
/// colita hasta el punto senalado (`dx`, `dy`, en unidades de la capa).
fn bocadillo(o: &mut Obra) {
    let r = o.receta;
    let c = r.color;
    let margen = 12.0;
    let texto = o.medir(
        r.t("texto", ""),
        letras::A_MANO,
        18.0,
        Some(r.n("ancho", 200.0) - 2.0 * margen),
    );
    let ancho = (texto.w + 2.0 * margen).max(80.0);
    let alto = (texto.h + 2.0 * margen).max(40.0);
    let dx = r.n("dx", 0.0) / o.k;
    let dy = r.n("dy", 0.0) / o.k;
    if let Some(cola) = geometria::colita(ancho, alto, dx, dy) {
        o.camino(
            "colita",
            "arrow",
            &cola,
            c.fuerte(),
            2.5,
            Some("arrow"),
            None,
            true,
            1,
        );
    }
    o.caja(
        "caja",
        (-ancho / 2.0, -alto / 2.0, ancho, alto),
        c.fuerte(),
        c.pastel(),
        2.0,
        true,
        100,
        1,
        "rectangle",
        "solid",
        0.0,
    );
    o.texto(
        "texto",
        -ancho / 2.0 + margen,
        -texto.h / 2.0,
        &texto,
        letras::A_MANO,
        18.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
}

/// §8a — El circulo a mano alrededor de la caja `w`×`h` (esquina en el origen).
fn circulo(o: &mut Obra) {
    let r = o.receta;
    let w = (r.n("w", 120.0 * o.k) / o.k).max(4.0);
    let h = (r.n("h", 60.0 * o.k) / o.k).max(4.0);
    let puntos = geometria::circulo(w, h, &mut o.azar());
    let tinta = r.t("tinta", r.color.fuerte()).to_string();
    o.camino(
        "trazo",
        "freedraw",
        &puntos,
        &tinta,
        r.n("grosor", GROSOR_FINO),
        None,
        None,
        false,
        0,
    );
}

/// §8b — El subrayado ondulado: un trazo por renglon (`cajas`), o uno de
/// `ancho` sin ellas.
fn subrayado(o: &mut Obra) {
    let r = o.receta;
    let mut cajas = geometria::cajas_de(r.t("cajas", ""));
    if cajas.is_empty() {
        cajas.push([0.0, -18.0 * o.k, r.n("ancho", 160.0 * o.k), 0.0]);
    }
    let tinta = r.t("tinta", r.color.fuerte()).to_string();
    let grosor = r.n("grosor", GROSOR_FINO);
    let mut azar = o.azar();
    for c in cajas {
        let k = o.k;
        if let Some(puntos) =
            geometria::subrayado((c[0] / k, c[1] / k, c[2] / k, c[3] / k), &mut azar)
        {
            o.camino(
                "trazo", "freedraw", &puntos, &tinta, grosor, None, None, false, 0,
            );
        }
    }
}

/// §9 — El marcador fluorescente sin borde: el trazo es el color con alfa
/// cero al final (`#rrggbb00`).
fn marcador(o: &mut Obra) {
    let r = o.receta;
    let w = r.n("w", 160.0 * o.k) / o.k;
    let h = r.n("h", 24.0 * o.k) / o.k;
    let fuerte = r.color.fuerte();
    o.caja(
        "marca",
        (0.0, 0.0, w, h),
        &format!("{fuerte}00"),
        fuerte,
        1.0,
        false,
        OPACIDAD_DEL_MARCADOR,
        0,
        "rectangle",
        "solid",
        0.0,
    );
}

/// §10 — La flecha curva de rotulador, del origen a (`dx`, `dy`).
fn flecha(o: &mut Obra) {
    let r = o.receta;
    let dx = r.n("dx", 120.0 * o.k) / o.k;
    let dy = r.n("dy", -40.0 * o.k) / o.k;
    let puntos = geometria::flecha_curva(dx, dy, r.n("curva", 0.18));
    o.camino(
        "flecha",
        "arrow",
        &puntos,
        r.color.fuerte(),
        3.0,
        Some("arrow"),
        None,
        true,
        1,
    );
}

/// Los campos del membrete, en su orden, con el rotulo de fabrica. La
/// escala del plano es `escala_del_plano`: `escala` es la de la receta.
pub const CAMPOS_DEL_MEMBRETE: [(&str, &str); 6] = [
    ("plano", "PLANO"),
    ("lamina", "LÁMINA"),
    ("revision", "REVISIÓN"),
    ("escala_del_plano", "ESCALA"),
    ("dibujo", "DIBUJÓ"),
    ("estado", "ESTADO"),
];

/// §11 — El membrete: cabecera oscura y seis casillas con rotulo y valor.
fn membrete(o: &mut Obra) {
    let r = o.receta;
    let margen = 10.0;
    let emoji = o.medir(r.t("emoji", "📐"), letras::A_MANO, 18.0, None);
    let proyecto = o.medir(r.t("proyecto", ""), letras::TITULO, 16.0, None);
    let codigo = o.medir(r.t("codigo", ""), letras::LIMPIA, 12.0, None);
    let casillas: Vec<(&str, Medido, Medido)> = CAMPOS_DEL_MEMBRETE
        .iter()
        .map(|(campo, rotulo)| {
            (
                *campo,
                o.medir(
                    r.t(&format!("rotulo_{campo}"), rotulo),
                    letras::LIMPIA,
                    9.0,
                    None,
                ),
                o.medir(r.t(campo, "—"), letras::LIMPIA, 14.0, None),
            )
        })
        .collect();
    let columnas = 2usize;
    let ancho_de_casilla = casillas
        .iter()
        .map(|c| c.1.w.max(c.2.w))
        .fold(0.0, f64::max)
        + 2.0 * margen;
    let ancho_de_casilla = ancho_de_casilla.max(140.0);
    let cabecera = emoji.h.max(proyecto.h).max(codigo.h) + 2.0 * margen;
    let ancho = (ancho_de_casilla * columnas as f64).max(
        margen
            + emoji.w
            + 8.0
            + proyecto.w
            + if codigo.w > 0.0 { 20.0 + codigo.w } else { 0.0 }
            + margen,
    );
    let casilla = ancho / columnas as f64;
    let alto_de_fila = casillas
        .iter()
        .map(|c| c.1.h + 2.0 + c.2.h)
        .fold(0.0, f64::max)
        + 2.0 * 6.0;
    let filas = casillas.len().div_ceil(columnas);
    let alto = cabecera + filas as f64 * alto_de_fila;
    let (x0, y0) = (-ancho / 2.0, -alto / 2.0);
    o.caja(
        "marco",
        (x0, y0, ancho, alto),
        tintas::TEXTO,
        tintas::BLANCO,
        1.5,
        false,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.caja(
        "cabecera",
        (x0, y0, ancho, cabecera),
        tintas::TEXTO,
        tintas::TEXTO,
        1.5,
        false,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.texto(
        "emoji",
        x0 + margen,
        y0 + (cabecera - emoji.h) / 2.0,
        &emoji,
        letras::A_MANO,
        18.0,
        tintas::BLANCO,
        Izquierda,
        false,
    );
    o.texto(
        "proyecto",
        x0 + margen + emoji.w + 8.0,
        y0 + (cabecera - proyecto.h) / 2.0,
        &proyecto,
        letras::TITULO,
        16.0,
        tintas::BLANCO,
        Izquierda,
        false,
    );
    o.texto(
        "codigo",
        x0 + ancho - margen,
        y0 + (cabecera - codigo.h) / 2.0,
        &codigo,
        letras::LIMPIA,
        12.0,
        tintas::BLANCO,
        Derecha,
        true,
    );
    for f in 1..filas {
        let y = y0 + cabecera + f as f64 * alto_de_fila;
        o.raya("raya", &[(x0, y), (x0 + ancho, y)], tintas::TEXTO, 1.0);
    }
    for c in 1..columnas {
        let x = x0 + c as f64 * casilla;
        o.raya(
            "raya",
            &[(x, y0 + cabecera), (x, y0 + alto)],
            tintas::TEXTO,
            1.0,
        );
    }
    for (i, (campo, rotulo, valor)) in casillas.iter().enumerate() {
        let x = x0 + (i % columnas) as f64 * casilla + margen;
        let y = y0 + cabecera + (i / columnas) as f64 * alto_de_fila + 6.0;
        o.texto(
            &format!("rotulo-{campo}"),
            x,
            y,
            rotulo,
            letras::LIMPIA,
            9.0,
            tintas::ROTULO,
            Izquierda,
            false,
        );
        o.texto(
            &format!("valor-{campo}"),
            x,
            y + rotulo.h + 2.0,
            valor,
            letras::LIMPIA,
            14.0,
            tintas::TEXTO,
            Izquierda,
            false,
        );
    }
}

/// §12a — Las barras de avance: por cada fila, su nombre, la barra de color y
/// el tanto por ciento. Los colores rotan por la paleta desde `color`.
fn avance(o: &mut Obra) {
    let r = o.receta;
    let margen = 14.0;
    let barra = 150.0;
    let mut filas = geometria::filas_de_avance(r.t("filas", "A=100\nB=60\nC=20"));
    if filas.is_empty() {
        filas.push(("—".into(), 0));
    }
    let titulo = o.medir(r.t("titulo", ""), letras::TITULO, 18.0, None);
    let nombres: Vec<Medido> = filas
        .iter()
        .map(|f| o.medir(&f.0, letras::LIMPIA, 14.0, None))
        .collect();
    let tantos: Vec<Medido> = filas
        .iter()
        .map(|f| o.medir(&format!("{} %", f.1), letras::LIMPIA, 13.0, None))
        .collect();
    let columna = nombres.iter().map(|m| m.w).fold(0.0, f64::max);
    let paso = nombres.iter().map(|m| m.h).fold(0.0, f64::max).max(18.0) + 10.0;
    let ancho = (margen
        + columna
        + 12.0
        + barra
        + 10.0
        + tantos.iter().map(|m| m.w).fold(0.0, f64::max)
        + margen)
        .max(titulo.w + 2.0 * margen);
    let arriba = margen + if titulo.h > 0.0 { titulo.h + 8.0 } else { 0.0 };
    let alto = arriba + filas.len() as f64 * paso - 10.0 + margen;
    let (x0, y0) = (-ancho / 2.0, -alto / 2.0);
    o.caja(
        "panel",
        (x0, y0, ancho, alto),
        tintas::RAYA,
        tintas::BLANCO,
        1.5,
        true,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.texto(
        "titulo",
        x0 + margen,
        y0 + margen,
        &titulo,
        letras::TITULO,
        18.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    for (i, (_, tanto)) in filas.iter().enumerate() {
        let y = y0 + arriba + i as f64 * paso;
        let centro = y + (paso - 10.0) / 2.0;
        let color = ColorDePieza::TODOS[(r.color.indice() + i) % ColorDePieza::TODOS.len()];
        let x_barra = x0 + margen + columna + 12.0;
        o.texto(
            "nombre",
            x0 + margen,
            centro - nombres[i].h / 2.0,
            &nombres[i],
            letras::LIMPIA,
            14.0,
            tintas::TEXTO,
            Izquierda,
            false,
        );
        o.caja_simple(
            "carril",
            (x_barra, centro - 6.0, barra, 12.0),
            NADA,
            color.pastel(),
        );
        if *tanto > 0 {
            o.caja_simple(
                "avance",
                (x_barra, centro - 6.0, barra * *tanto as f64 / 100.0, 12.0),
                NADA,
                color.fuerte(),
            );
        }
        o.texto(
            "tanto",
            x_barra + barra + 10.0,
            centro - tantos[i].h / 2.0,
            &tantos[i],
            letras::LIMPIA,
            13.0,
            tintas::TEXTO,
            Izquierda,
            true,
        );
    }
}

/// §12b — Hecho → En curso → Pendiente, y debajo el rombo de decision.
fn flujo(o: &mut Obra) {
    let r = o.receta;
    let (w, h, hueco) = (116.0, 44.0, 44.0);
    let estados = [
        (
            "hecho",
            r.t("hecho", "Hecho").to_string(),
            ColorDePieza::Menta,
        ),
        (
            "curso",
            r.t("curso", "En curso").to_string(),
            ColorDePieza::Amarillo,
        ),
        (
            "pendiente",
            r.t("pendiente", "Pendiente").to_string(),
            ColorDePieza::Coral,
        ),
    ];
    let total = 3.0 * w + 2.0 * hueco;
    let x0 = -total / 2.0;
    let y0 = -(h + 46.0 + 76.0) / 2.0;
    for (i, (rol, texto, color)) in estados.iter().enumerate() {
        let x = x0 + i as f64 * (w + hueco);
        o.caja(
            rol,
            (x, y0, w, h),
            color.fuerte(),
            color.pastel(),
            2.0,
            true,
            100,
            1,
            "rectangle",
            "solid",
            0.0,
        );
        let m = o.medir(texto, letras::LIMPIA, 14.0, Some(w - 12.0));
        o.texto(
            &format!("texto-{rol}"),
            x + w / 2.0,
            y0 + (h - m.h) / 2.0,
            &m,
            letras::LIMPIA,
            14.0,
            tintas::TEXTO,
            Centro,
            true,
        );
        if i > 0 {
            o.paso(
                "paso",
                &[(x - hueco + 4.0, y0 + h / 2.0), (x - 4.0, y0 + h / 2.0)],
                tintas::APAGADA,
                1.5,
            );
        }
    }
    let (rw, rh) = (132.0, 76.0);
    let rx = -rw / 2.0;
    let ry = y0 + h + 46.0;
    let lila = ColorDePieza::Lila;
    o.paso(
        "paso",
        &[(0.0, y0 + h + 4.0), (0.0, ry - 4.0)],
        tintas::APAGADA,
        1.5,
    );
    o.caja(
        "decision",
        (rx, ry, rw, rh),
        lila.fuerte(),
        lila.pastel(),
        2.0,
        false,
        100,
        1,
        "diamond",
        "solid",
        0.0,
    );
    let d = o.medir(
        r.t("decision", "¿Conforme?"),
        letras::LIMPIA,
        13.0,
        Some(rw * 0.6),
    );
    o.texto(
        "texto-decision",
        0.0,
        ry + (rh - d.h) / 2.0,
        &d,
        letras::LIMPIA,
        13.0,
        tintas::TEXTO,
        Centro,
        false,
    );
    let x_hecho = x0 + w / 2.0;
    let x_pendiente = x0 + 2.0 * (w + hueco) + w / 2.0;
    let y_rombo = ry + rh / 2.0;
    o.paso(
        "salida",
        &[
            (rx - 4.0, y_rombo),
            (x_hecho, y_rombo),
            (x_hecho, y0 + h + 4.0),
        ],
        tintas::APAGADA,
        1.5,
    );
    o.paso(
        "salida",
        &[
            (rx + rw + 4.0, y_rombo),
            (x_pendiente, y_rombo),
            (x_pendiente, y0 + h + 4.0),
        ],
        tintas::APAGADA,
        1.5,
    );
    let si = o.medir(r.t("si", "Sí"), letras::A_MANO, 14.0, None);
    let no = o.medir(r.t("no", "No"), letras::A_MANO, 14.0, None);
    o.texto(
        "si",
        (rx + x_hecho) / 2.0,
        y_rombo - si.h - 2.0,
        &si,
        letras::A_MANO,
        14.0,
        tintas::APAGADA,
        Centro,
        false,
    );
    o.texto(
        "no",
        (rx + rw + x_pendiente) / 2.0,
        y_rombo - no.h - 2.0,
        &no,
        letras::A_MANO,
        14.0,
        tintas::APAGADA,
        Centro,
        false,
    );
}

/// §12c — La raya de firmar, el nombre debajo y, si se pide, la rubrica.
fn firma(o: &mut Obra) {
    let r = o.receta;
    let ancho = r.n("ancho", 180.0);
    let x0 = -ancho / 2.0;
    if r.n("rubrica", 1.0) != 0.0 {
        let puntos = geometria::rubrica(x0, ancho, &mut o.azar());
        o.camino(
            "rubrica",
            "freedraw",
            &puntos,
            tintas::AZUL,
            0.6,
            None,
            None,
            false,
            0,
        );
    }
    o.raya("raya", &[(x0, 0.0), (x0 + ancho, 0.0)], tintas::TEXTO, 1.5);
    let nombre = o.medir(r.t("nombre", ""), letras::LIMPIA, 13.0, None);
    let rotulo = o.medir(r.t("rotulo", "Firma"), letras::LIMPIA, 10.0, None);
    o.texto(
        "nombre",
        0.0,
        6.0,
        &nombre,
        letras::LIMPIA,
        13.0,
        tintas::TEXTO,
        Centro,
        false,
    );
    o.texto(
        "rotulo",
        0.0,
        6.0 + nombre.h + if nombre.h > 0.0 { 1.0 } else { 0.0 },
        &rotulo,
        letras::LIMPIA,
        10.0,
        tintas::ROTULO,
        Centro,
        false,
    );
}

/// §12d — La tarjeta de seccion: panel blanco, insignia, titulo y texto.
fn tarjeta(o: &mut Obra) {
    let r = o.receta;
    let margen = 14.0;
    let d = 30.0;
    let ancho = r.n("ancho", 260.0).clamp(140.0, 900.0);
    let titulo = o.medir(
        r.t("titulo", ""),
        letras::TITULO,
        20.0,
        Some(ancho - 2.0 * margen - d - 10.0),
    );
    let cuerpo = o.medir(
        r.t("cuerpo", ""),
        letras::LIMPIA,
        14.0,
        Some(ancho - 2.0 * margen),
    );
    let cabecera = d.max(titulo.h);
    let alto =
        (margen + cabecera + if cuerpo.h > 0.0 { 10.0 + cuerpo.h } else { 0.0 } + margen).max(84.0);
    let (x0, y0) = (-ancho / 2.0, -alto / 2.0);
    o.caja(
        "sombra",
        (x0 + 3.0, y0 + 5.0, ancho, alto),
        NADA,
        "#000000",
        2.0,
        true,
        12,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    o.caja(
        "panel",
        (x0, y0, ancho, alto),
        tintas::RAYA,
        tintas::BLANCO,
        1.5,
        true,
        100,
        0,
        "rectangle",
        "solid",
        0.0,
    );
    let cy = y0 + margen + cabecera / 2.0;
    o.caja(
        "insignia",
        (x0 + margen, cy - d / 2.0, d, d),
        r.color.fuerte(),
        r.color.fuerte(),
        1.5,
        true,
        100,
        0,
        "ellipse",
        "solid",
        0.0,
    );
    let n = o.medir(r.t("numero", "1"), letras::TITULO, 16.0, None);
    o.texto(
        "numero",
        x0 + margen + d / 2.0,
        cy - n.h / 2.0,
        &n,
        letras::TITULO,
        16.0,
        tintas::BLANCO,
        Centro,
        false,
    );
    o.texto(
        "titulo",
        x0 + margen + d + 10.0,
        cy - titulo.h / 2.0,
        &titulo,
        letras::TITULO,
        20.0,
        tintas::TEXTO,
        Izquierda,
        false,
    );
    o.texto(
        "cuerpo",
        x0 + margen,
        y0 + margen + cabecera + 10.0,
        &cuerpo,
        letras::LIMPIA,
        14.0,
        tintas::APAGADA,
        Izquierda,
        false,
    );
}

/// §12e — La seccion tipica acotada: zanja, terreno, tubo, cama y dos cotas.
fn seccion(o: &mut Obra) {
    let r = o.receta;
    let (x0, y0) = (-140.0, -75.0);
    let p = |x: f64, y: f64| (x0 + x, y0 + y);
    o.raya(
        "terreno",
        &[
            p(0.0, 0.0),
            p(70.0, 0.0),
            p(84.0, 150.0),
            p(196.0, 150.0),
            p(210.0, 0.0),
            p(280.0, 0.0),
        ],
        tintas::TEXTO,
        2.0,
    );
    for x in [12.0, 28.0, 44.0, 60.0, 224.0, 240.0, 256.0, 272.0] {
        o.raya(
            "tierra",
            &[p(x, 0.0), p(x - 8.0, 10.0)],
            tintas::APAGADA,
            1.0,
        );
    }
    let arena = ColorDePieza::Naranja;
    o.caja(
        "cama",
        (x0 + 84.0 + 2.3, y0 + 126.0, 112.0 - 4.6, 24.0),
        arena.fuerte(),
        arena.fuerte(),
        1.0,
        false,
        100,
        0,
        "rectangle",
        "hachure",
        0.0,
    );
    o.caja(
        "tubo",
        (x0 + 118.0, y0 + 82.0, 44.0, 44.0),
        tintas::TEXTO,
        ColorDePieza::Cielo.pastel(),
        2.0,
        true,
        100,
        0,
        "ellipse",
        "solid",
        0.0,
    );
    for puntos in [
        [p(232.0, 0.0), p(232.0, 150.0)],
        [p(84.0, 166.0), p(196.0, 166.0)],
    ] {
        o.camino(
            "cota",
            "arrow",
            &puntos,
            tintas::AZUL,
            1.0,
            Some("arrow"),
            Some("arrow"),
            false,
            0,
        );
    }
    let hondo = o.medir(r.t("profundidad", "1,20 m"), letras::LIMPIA, 12.0, None);
    let ancho_zanja = o.medir(r.t("ancho", "0,60 m"), letras::LIMPIA, 12.0, None);
    o.texto(
        "profundidad",
        x0 + 238.0,
        y0 + 75.0 - hondo.h / 2.0,
        &hondo,
        letras::LIMPIA,
        12.0,
        tintas::AZUL,
        Izquierda,
        false,
    );
    o.texto(
        "ancho",
        x0 + 140.0,
        y0 + 170.0,
        &ancho_zanja,
        letras::LIMPIA,
        12.0,
        tintas::AZUL,
        Centro,
        false,
    );
    let terreno = o.medir(
        r.t("terreno", "Terreno natural"),
        letras::LIMPIA,
        11.0,
        None,
    );
    let tubo = o.medir(r.t("tubo", "Tubería Ø200"), letras::LIMPIA, 11.0, None);
    let cama = o.medir(r.t("cama", "Cama de arena"), letras::LIMPIA, 11.0, None);
    o.texto(
        "rotulo-terreno",
        x0,
        y0 - terreno.h - 4.0,
        &terreno,
        letras::LIMPIA,
        11.0,
        tintas::APAGADA,
        Izquierda,
        false,
    );
    o.texto(
        "rotulo-tubo",
        x0 + 140.0,
        y0 + 58.0,
        &tubo,
        letras::LIMPIA,
        11.0,
        tintas::APAGADA,
        Centro,
        false,
    );
    o.texto(
        "rotulo-cama",
        x0 + 140.0,
        y0 + 106.0 + 22.0 + (24.0 - cama.h) / 2.0 - 2.0,
        &cama,
        letras::LIMPIA,
        11.0,
        tintas::TEXTO,
        Centro,
        false,
    );
}

/// §13 — El visto bueno: un trazo verde en forma de ✓, de `tamano` (unidades
/// de la capa), centrado en el origen.
fn visto(o: &mut Obra) {
    let r = o.receta;
    let s = (r.n("tamano", 20.0 * o.k) / o.k).max(4.0);
    let puntos = geometria::visto(s, &mut o.azar());
    o.camino(
        "trazo",
        "freedraw",
        &puntos,
        tintas::VERDE,
        r.n("grosor", 1.1),
        None,
        None,
        false,
        0,
    );
}
