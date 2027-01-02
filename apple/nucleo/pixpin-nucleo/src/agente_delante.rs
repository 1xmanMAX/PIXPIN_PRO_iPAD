//! **Lo que el agente hace encima de lo que hay delante** (el usuario,
//! 2-ene-2027: «a pesar de que no esté en modo de edición, tiene que poder
//! hacer toda la edición… dibuja un pingüino»): anotar y dibujar en la hoja
//! que se ve, en el lienzo abierto o en el plano, y saber donde cae en la
//! pantalla lo que el modelo señala en la foto.
//!
//! Se escribe en la misma capa de tinta que el lapiz (`Nucleo::anotar_hoja`),
//! que no necesita el modo de edicion; un lienzo abierto, en su editor.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_agente::app::Clase;
use pindesk_codec::ImagenRgba;
use pindesk_agente::senales::{Donde, Gesto, Senal};
use pindesk_agente::vista_precisa::{Caja, Encaje, MapaAfin};
use pindesk_motor2d::elemento::Elemento;
use serde_json::{Value, json};

use crate::Nucleo;
use crate::asistente::al_lienzo;
use crate::asistente::documentos_acciones as docs;
use crate::editor::EditorLienzo;
use crate::unidades::{Unidades, llevar};

/// El `documento` de un lienzo abierto entre las hojas a la vista.
pub const LIENZO: &str = "pindesk:lienzo";

/// Un trozo de algo (la pantalla o una hoja), en fracciones de 0 a 1.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct TrozoDePantalla {
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
}

impl TrozoDePantalla {
    pub const TODO: TrozoDePantalla = TrozoDePantalla { x: 0.0, y: 0.0, ancho: 1.0, alto: 1.0 };

    /// El trozo `t` de este, en lo que mide este.
    pub fn dentro(&self, t: TrozoDePantalla) -> TrozoDePantalla {
        TrozoDePantalla { x: self.x + t.x * self.ancho, y: self.y + t.y * self.alto, ancho: t.ancho * self.ancho, alto: t.alto * self.alto }
    }

    /// `t` (en lo que mide este), como trozo de este.
    pub fn respecto(&self, t: TrozoDePantalla) -> TrozoDePantalla {
        let (w, h) = (self.ancho.max(1e-9), self.alto.max(1e-9));
        TrozoDePantalla { x: (t.x - self.x) / w, y: (t.y - self.y) / h, ancho: t.ancho / w, alto: t.alto / h }
    }

    /// Lo que tienen en comun.
    pub fn corte(&self, o: TrozoDePantalla) -> Option<TrozoDePantalla> {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = ((self.x + self.ancho).min(o.x + o.ancho), (self.y + self.alto).min(o.y + o.alto));
        (x1 > x0 && y1 > y0).then(|| TrozoDePantalla { x: x0, y: y0, ancho: x1 - x0, alto: y1 - y0 })
    }

    fn contiene(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.ancho && y >= self.y && y <= self.y + self.alto
    }
}

/// **Una hoja que se ve**: la pagina de un documento (desde 0) o un lienzo
/// ([`LIENZO`]), y donde cae entera en la pantalla.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HojaEnPantalla {
    pub documento: String,
    pub pagina: u32,
    pub sitio: TrozoDePantalla,
    /// Alto entre ancho de la hoja.
    pub proporcion: f64,
}

/// Como señala el agente (`pindesk_agente::senales::Gesto`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GestoDelAgente {
    Punto,
    Caja,
    Circulo,
    Resalta,
    Subraya,
    Linea,
    Flecha,
    Llave,
    Foco,
    Numero,
    Nada,
}

/// Un punto en fracciones de la pantalla o de una hoja.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct PuntoDePantalla {
    pub x: f64,
    pub y: f64,
}

/// **Lo que señala mientras habla**: un texto que hay que buscar, o un trozo
/// de la pantalla (y de que hoja es, para que siga ahi al desplazarse). Un trozo
/// son sus cuatro esquinas, desde la de arriba a la izquierda y como las agujas
/// (puede ir girado); una linea, sus dos puntas; un punto, el solo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SenalDelAgente {
    pub gesto: GestoDelAgente,
    pub texto: Option<String>,
    pub en_pantalla: Vec<PuntoDePantalla>,
    pub hoja: Option<HojaEnPantalla>,
    /// Los mismos en la hoja, si es de una.
    pub en_hoja: Vec<PuntoDePantalla>,
}

/// **La ultima imagen que le llego al modelo**: sus pixeles, que trozo de la
/// pantalla es y las hojas que se veian.
#[derive(Debug, Clone, PartialEq)]
pub struct LoMirado {
    pub ancho: u32,
    pub alto: u32,
    pub trozo: TrozoDePantalla,
    pub hojas: Vec<HojaEnPantalla>,
    /// La foto con todos sus pixeles, y que trozo de la pantalla es.
    pub foto: Option<(Arc<ImagenRgba>, TrozoDePantalla)>,
}

/// Lo que señala `s`, en la pantalla de `m`.
pub fn senal_de(s: &Senal, m: Option<&LoMirado>) -> Option<SenalDelAgente> {
    let gesto = match s.gesto {
        Gesto::Punto => GestoDelAgente::Punto,
        Gesto::Caja => GestoDelAgente::Caja,
        Gesto::Circulo => GestoDelAgente::Circulo,
        Gesto::Resalta => GestoDelAgente::Resalta,
        Gesto::Subraya => GestoDelAgente::Subraya,
        Gesto::Linea => GestoDelAgente::Linea,
        Gesto::Flecha => GestoDelAgente::Flecha,
        Gesto::Llave => GestoDelAgente::Llave,
        Gesto::Foco => GestoDelAgente::Foco,
        Gesto::Numero => GestoDelAgente::Numero,
        Gesto::Nada => GestoDelAgente::Nada,
    };
    let suelta = |texto| SenalDelAgente { gesto, texto, en_pantalla: Vec::new(), hoja: None, en_hoja: Vec::new() };
    // De la imagen que mira a la pantalla; y de la pantalla a la foto entera.
    let a_pantalla = |m: &LoMirado, (x, y): (f64, f64)| {
        m.trozo.dentro(TrozoDePantalla { x: x / m.ancho.max(1) as f64, y: y / m.alto.max(1) as f64, ancho: 0.0, alto: 0.0 })
    };
    let fuera = |m: &LoMirado, x: f64, y: f64| {
        let (an, al) = (m.ancho.max(1) as f64, m.alto.max(1) as f64);
        x > an * 1.02 || y > al * 1.02 || x < -an * 0.02 || y < -al * 0.02
    };
    let con_hoja = |m: &LoMirado, v: Vec<PuntoDePantalla>| {
        let n = v.len().max(1) as f64;
        let (cx, cy) = (v.iter().map(|p| p.x).sum::<f64>() / n, v.iter().map(|p| p.y).sum::<f64>() / n);
        let hoja = m.hojas.iter().find(|h| h.sitio.contiene(cx, cy)).cloned();
        let en_hoja = hoja.iter().flat_map(|h| {
            v.iter().map(|p| {
                let t = h.sitio.respecto(TrozoDePantalla { x: p.x, y: p.y, ancho: 0.0, alto: 0.0 });
                PuntoDePantalla { x: t.x, y: t.y }
            })
        }).collect();
        SenalDelAgente { gesto, texto: None, en_pantalla: v, hoja, en_hoja }
    };
    match &s.donde {
        Donde::Nada => Some(suelta(None)),
        Donde::Texto(t) => Some(suelta(Some(t.clone()))),
        Donde::Caja([x, y, w, h]) => {
            let m = m?;
            // Lo que se sale de la imagen no es de ahi.
            if fuera(m, *x, *y) {
                return None;
            }
            let (a, b) = (a_pantalla(m, (*x, *y)), a_pantalla(m, (x + w, y + h)));
            if *w <= 0.0 || *h <= 0.0 {
                return Some(con_hoja(m, vec![PuntoDePantalla { x: a.x, y: a.y }]));
            }
            // Un grupo o una figura entera se quedan como los dijo.
            let busca = !matches!(s.gesto, Gesto::Foco | Gesto::Llave | Gesto::Punto | Gesto::Numero);
            let v = m.foto.as_ref().filter(|_| busca).and_then(|(f, de)| {
                let (fw, fh) = (f.ancho as f64, f.alto as f64);
                let (p, q) = (de.respecto(a), de.respecto(b));
                let r = crate::agente_ajuste::ajustar(f, [p.x * fw, p.y * fh, (q.x - p.x) * fw, (q.y - p.y) * fh])?;
                Some(r.esquinas().map(|(x, y)| de_la_foto(*de, x / fw, y / fh)).to_vec())
            });
            Some(con_hoja(m, v.unwrap_or_else(|| {
                [(a.x, a.y), (b.x, a.y), (b.x, b.y), (a.x, b.y)].map(|(x, y)| PuntoDePantalla { x, y }).to_vec()
            })))
        }
        Donde::Linea([x0, y0, x1, y1]) => {
            let m = m?;
            if fuera(m, *x0, *y0) || fuera(m, *x1, *y1) {
                return None;
            }
            let (a, b) = (a_pantalla(m, (*x0, *y0)), a_pantalla(m, (*x1, *y1)));
            // Una flecha va de una cosa a otra: no se pega a nada.
            let v = m.foto.as_ref().filter(|_| s.gesto == Gesto::Linea).and_then(|(f, de)| {
                let (fw, fh) = (f.ancho as f64, f.alto as f64);
                let (p, q) = (de.respecto(a), de.respecto(b));
                let l = crate::agente_ajuste::ajustar_linea(f, [p.x * fw, p.y * fh, q.x * fw, q.y * fh])?;
                Some(vec![de_la_foto(*de, l[0] / fw, l[1] / fh), de_la_foto(*de, l[2] / fw, l[3] / fh)])
            });
            Some(con_hoja(m, v.unwrap_or_else(|| vec![PuntoDePantalla { x: a.x, y: a.y }, PuntoDePantalla { x: b.x, y: b.y }])))
        }
    }
}

/// Un punto de la foto (en fracciones de ella), en la pantalla.
fn de_la_foto(de: TrozoDePantalla, x: f64, y: f64) -> PuntoDePantalla {
    let t = de.dentro(TrozoDePantalla { x, y, ancho: 0.0, alto: 0.0 });
    PuntoDePantalla { x: t.x, y: t.y }
}

/// Las hojas a la vista como las entiende `marcar_en_imagen`, en los pixeles
/// de una imagen de `ancho` x `alto` que es el `trozo` de la pantalla.
pub fn encajes(hojas: &[HojaEnPantalla], trozo: TrozoDePantalla, ancho: f64, alto: f64) -> Vec<Encaje> {
    hojas
        .iter()
        .filter(|h| h.sitio.corte(trozo).is_some() && h.proporcion > 0.0)
        .map(|h| {
            let s = trozo.respecto(h.sitio);
            let hoja = Caja::nueva(0.0, 0.0, docs::ANCHO_HOJA as f64, docs::ANCHO_HOJA as f64 * h.proporcion);
            let en = Caja::nueva(s.x * ancho, s.y * alto, (s.x + s.ancho) * ancho, (s.y + s.alto) * alto);
            Encaje { documento: Some(h.documento.clone()), parte: Some(h.pagina as usize), caja: hoja, a_ventana: MapaAfin::de_cajas(hoja, en) }
        })
        .collect()
}

/// **Donde se escribe.**
enum Destino {
    Lienzo(Arc<EditorLienzo>),
    Hoja { ruta: PathBuf, pagina: u32, alto: f32, sitio: TrozoDePantalla },
    Plano(PathBuf, Option<TrozoDePantalla>),
}

/// Lo que sabe el agente de lo de delante en este turno.
#[derive(Debug, Clone, Default)]
pub struct Delante {
    pub hojas: Vec<HojaEnPantalla>,
    /// Lo que marco el usuario, en la pantalla.
    pub zona: Option<TrozoDePantalla>,
}

impl Delante {
    /// La hoja que mas se ve (de la zona marcada, si hay).
    fn hoja(&self) -> Option<&HojaEnPantalla> {
        let mira = self.zona.unwrap_or(TrozoDePantalla::TODO);
        self.hojas
            .iter()
            .filter_map(|h| Some((h, h.sitio.corte(mira)?)))
            .max_by(|a, b| (a.1.ancho * a.1.alto).total_cmp(&(b.1.ancho * b.1.alto)))
            .map(|(h, _)| h)
    }

    fn destino(&self, n: &Nucleo) -> Option<Destino> {
        let v = crate::ventanas_del_mac::para_el_agente().into_iter().next()?;
        if v.clase == Clase::Lienzo {
            return crate::editor::abierto_al_frente(n.ruta()).map(Destino::Lienzo);
        }
        let ruta = PathBuf::from(v.documento?);
        if docs::es_plano(&pindesk_docs::nombre(&ruta)) {
            let sitio = self.hoja().filter(|h| Path::new(&h.documento) == ruta).map(|h| h.sitio);
            return Some(Destino::Plano(ruta, sitio));
        }
        let h = self.hoja().filter(|h| Path::new(&h.documento) == ruta)?;
        Some(Destino::Hoja { ruta, pagina: h.pagina, alto: docs::ANCHO_HOJA * h.proporcion as f32, sitio: h.sitio })
    }

    /// Lo que se ve de la hoja (o lo que marco), en fracciones de ella.
    fn a_la_vista(&self, sitio: TrozoDePantalla) -> TrozoDePantalla {
        // Ni lo de debajo de las barras ni los bordes.
        let pantalla = TrozoDePantalla { x: 0.02, y: 0.1, ancho: 0.96, alto: 0.6 };
        match self.zona {
            Some(z) => sitio.respecto(z),
            None => sitio.respecto(sitio.corte(pantalla).unwrap_or(sitio)),
        }
    }
}

fn avisar(pedido: &mut dyn FnMut(Value) -> Result<String, String>, ruta: &Path) {
    let _ = pedido(json!({"pindesk": 1, "accion": "manejar_app", "que": "anotado", "ruta": ruta}));
}

/// La vista de un lienzo (lo que se ve de el), en sus unidades.
fn vista_de(ed: &EditorLienzo) -> [f32; 4] {
    ed.con_la_escena(|e, v| {
        let c = v.or_else(|| e.caja()).unwrap_or((0.0, 0.0, 800.0, 600.0));
        [c.0, c.1, c.2, c.3]
    })
}

/// **`anotar_documento` sobre lo que hay delante**, si es de ahi: no hace
/// falta que el archivo este en el chat del asistente, ni decir cual. `None`:
/// va a otro documento, por el camino de siempre.
pub fn anotar(
    n: &Arc<Nucleo>,
    app: &dyn crate::asistente::turno::AppIa,
    d: &Delante,
    args: &Value,
    pedido: &mut dyn FnMut(Value) -> Result<String, String>,
) -> Option<Result<String, String>> {
    let destino = d.destino(n)?;
    let dicho = docs::texto_de(args, "archivo").unwrap_or("").trim();
    let ventana = crate::ventanas_del_mac::para_el_agente().into_iter().next()?;
    let este = |ruta: &Path| {
        let llano = |t: &str| pindesk_ia::acciones::normalizar(t);
        let q = llano(dicho);
        dicho.is_empty() || Path::new(dicho) == ruta || q == llano(&ventana.titulo) || q == llano(&pindesk_docs::nombre(ruta))
            || ["este", "este documento", "este pdf", "el documento", "el pdf", "este plano"].contains(&q.as_str())
    };
    let mut args = args.clone();
    match destino {
        Destino::Lienzo(ed) => {
            if !dicho.is_empty() && dicho != LIENZO {
                return None;
            }
            Some(docs::anotar_en_lienzo(&ed, vista_de(&ed), &args).map(|k| format!("hecho: {k} en el lienzo que tiene delante")))
        }
        Destino::Hoja { ruta, pagina, .. } => {
            if !este(&ruta) {
                return None;
            }
            // Sin pagina ni texto que buscar, la que se ve.
            if args.get("pagina").and_then(Value::as_u64).is_none() && docs::texto_de(&args, "texto").is_none() {
                args["pagina"] = json!(pagina + 1);
            }
            Some(en_documento(n, app, &ruta, &args, pedido, pagina))
        }
        Destino::Plano(ruta, _) => este(&ruta).then(|| en_documento(n, app, &ruta, &args, pedido, 0)),
    }
}

fn en_documento(
    n: &Arc<Nucleo>,
    app: &dyn crate::asistente::turno::AppIa,
    ruta: &Path,
    args: &Value,
    pedido: &mut dyn FnMut(Value) -> Result<String, String>,
    a_la_vista: u32,
) -> Result<String, String> {
    let cx = docs::Contexto { nucleo: n, proyecto: "", adjuntos: &[], app: Some(app), parar: &|| false, desfase_ms: 0 };
    let h = docs::anotar_en(&cx, ruta, args)?;
    avisar(pedido, ruta);
    // Si quedo en otra pagina, se va a ella.
    if let Some(p) = h.pagina.filter(|p| *p != a_la_vista as usize) {
        pedido(json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": ruta, "pagina": p + 1}}))?;
    }
    Ok(format!(
        "hecho: {} figura(s){} en «{}», ya se ve y queda guardado",
        h.figuras,
        h.pagina.map(|p| format!(" en la pagina {}", p + 1)).unwrap_or_default(),
        pindesk_docs::nombre(ruta)
    ))
}

/// Como se describe `dibujar`.
pub fn esquema_de_dibujar() -> Value {
    json!({
        "descripcion": "Dibuja de verdad encima de lo que el usuario tiene delante (la página que ve de un PDF o Word, su lienzo o su plano) o, si no hay dónde, en un lienzo nuevo. Sirve para todo: un pingüino, una casa, un esquema, una flecha larga, una figura de geometría. Queda como trazos y figuras editables, en la capa del lápiz.\n\
            El dibujo va en «svg» con viewBox. Hazlo BIEN, como un ilustrador: piensa primero las partes y sus proporciones; de atrás hacia delante (sombra, cuerpo, barriga, alas, cabeza, pico, ojos con su brillo, patas); formas cerradas con curvas suaves (path con C, S, Q y A; circle, ellipse, rect, polygon), 12 a 40 figuras con fill, un contorno más oscuro del mismo tono (stroke, stroke-width, stroke-linejoin round), 4 a 7 colores que combinen y detalles que le den vida. Simétrico lo que lo sea. Sin fondo que tape la hoja, sin degradados, filtros ni imágenes. Un esquema para estudiar: pocas piezas, flechas y rótulos grandes (text).\n\
            «trazo»: liso (ilustración limpia), a_mano (boceto), lapiz o grafito (a pincel, si lo pide a lápiz).",
        "parametros": {
            "type": "object",
            "required": ["svg"],
            "properties": {
                "svg": {"type": "string", "description": "el dibujo entero, de <svg viewBox=…> a </svg>"},
                "caja": {"type": "array", "items": {"type": "number"}, "description": "[x, y, ancho, alto] en fracciones 0-1 de la página (o de lo que se ve del lienzo) donde va; omitir: en la zona marcada o en el centro de lo que ve"},
                "pagina": {"type": "integer", "description": "página desde 1, si no es la que ve"},
                "trazo": {"type": "string", "enum": ["liso", "a_mano", "lapiz", "grafito"]},
                "donde": {"type": "string", "enum": ["delante", "lienzo"], "description": "delante (de serie): lo que está viendo; lienzo: uno suyo, si pide un lienzo"}
            }
        }
    })
}

/// El dibujo de `args`, en elementos, y su `.excalidraw`.
fn leer_dibujo(args: &Value) -> Result<(Vec<Elemento>, String), String> {
    let mut a = args.as_object().cloned().ok_or("faltan los datos del dibujo")?;
    // La caja es de la hoja, no la del lienzo de 800x600 del lector de SVG.
    a.remove("caja");
    let s = pindesk_ia::svg::validar(&a, &mut Vec::new()).map_err(|e| e.to_string())?;
    let v = pindesk_ia::lienzo::elementos(&pindesk_ia::herramientas::Llamada::Svg(s), (0.0, 0.0), crate::ahora_ms() as u64);
    let doc = pindesk_ia::lienzo::documento(v);
    Ok((al_lienzo::elementos_de(&doc)?, doc))
}

/// Lleva `els` al centro de `a` (`[x0, y0, x1, y1]`), lo mas grande que quepa.
fn encajar(els: &mut [Elemento], a: [f32; 4]) -> Result<(), String> {
    let c = al_lienzo::caja(els).ok_or("el dibujo no tiene medida")?;
    let (w, h) = ((c.2 - c.0).max(1.0), (c.3 - c.1).max(1.0));
    let k = ((a[2] - a[0]) / w).min((a[3] - a[1]) / h).max(1e-4);
    let u = Unidades { ex: k, ey: k, dx: (a[0] + a[2]) / 2.0 - (c.0 + c.2) / 2.0 * k, dy: (a[1] + a[3]) / 2.0 - (c.1 + c.3) / 2.0 * k };
    // Uno solo para todo el dibujo: se mueve y se borra entero.
    let grupo = format!("{}-{}", docs::GRUPO, crate::ahora_ms());
    for e in els {
        llevar(e, u);
        e.grupos.push(grupo.clone());
    }
    Ok(())
}

/// El trozo `t` de la caja `m`, con un poco de aire si `aire`.
fn trozo_de(m: [f32; 4], t: TrozoDePantalla, aire: f64) -> [f32; 4] {
    let (w, h) = ((m[2] - m[0]) as f64, (m[3] - m[1]) as f64);
    let (ax, ay) = (t.ancho * aire, t.alto * aire);
    let (x, y) = (m[0] as f64, m[1] as f64);
    [(x + (t.x + ax) * w) as f32, (y + (t.y + ay) * h) as f32, (x + (t.x + t.ancho - ax) * w) as f32, (y + (t.y + t.alto - ay) * h) as f32]
}

fn caja_pedida(args: &Value) -> Option<TrozoDePantalla> {
    match docs::numeros_de(args, "caja").as_slice() {
        [x, y, w, h] if *w > 0.01 && *h > 0.01 && (-0.2..=1.2).contains(x) && (-0.2..=1.2).contains(y) && *w <= 1.5 && *h <= 1.5 => {
            Some(TrozoDePantalla { x: *x, y: *y, ancho: *w, alto: *h })
        }
        _ => None,
    }
}

/// **`dibujar`**: el dibujo, encima de lo que hay delante.
pub fn dibujar(
    n: &Arc<Nucleo>,
    d: &Delante,
    args: &Value,
    pedido: &mut dyn FnMut(Value) -> Result<String, String>,
) -> Result<String, String> {
    let (mut els, doc) = leer_dibujo(args)?;
    let cuantas = els.len();
    let caja = caja_pedida(args);
    let destino = (docs::texto_de(args, "donde") != Some("lienzo")).then(|| d.destino(n)).flatten();
    match destino {
        Some(Destino::Lienzo(ed)) => {
            let v = vista_de(&ed);
            let t = caja.unwrap_or(TrozoDePantalla { x: 0.15, y: 0.15, ancho: 0.7, alto: 0.5 });
            encajar(&mut els, trozo_de(v, t, 0.0))?;
            docs::meter_y_guardar(&ed, els)?;
            Ok(format!("hecho: dibujado en el lienzo que tiene delante ({cuantas} figuras, editables)"))
        }
        Some(Destino::Hoja { ruta, pagina, alto, sitio }) => {
            let otra = args.get("pagina").and_then(Value::as_u64).filter(|p| *p >= 1).map(|p| p as u32 - 1).filter(|p| *p != pagina);
            let t = caja.unwrap_or_else(|| if otra.is_some() { TrozoDePantalla { x: 0.2, y: 0.2, ancho: 0.6, alto: 0.5 } } else { d.a_la_vista(sitio) });
            encajar(&mut els, trozo_de([0.0, 0.0, docs::ANCHO_HOJA, alto], t, if caja.is_some() || d.zona.is_some() { 0.0 } else { 0.14 }))?;
            let p = otra.unwrap_or(pagina);
            docs::escribir_en_la_hoja(n, &ruta, p as usize, alto, els)?;
            avisar(pedido, &ruta);
            if otra.is_some() {
                pedido(json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": ruta, "pagina": p + 1}}))?;
            }
            Ok(format!("hecho: dibujado en la pagina {} de «{}» ({cuantas} figuras, editables)", p + 1, pindesk_docs::nombre(&ruta)))
        }
        Some(Destino::Plano(ruta, sitio)) => {
            let caja = caja.or_else(|| Some(d.a_la_vista(sitio?)));
            docs::dibujar_en_plano(n, &ruta, caja.map(|t| [t.x, t.y, t.ancho, t.alto]), |m| {
                encajar(&mut els, m)?;
                Ok(std::mem::take(&mut els))
            })?;
            avisar(pedido, &ruta);
            Ok(format!("hecho: dibujado en el plano «{}» ({cuantas} figuras)", pindesk_docs::nombre(&ruta)))
        }
        None => {
            let chat = n.chat_asistente().map_err(|e| e.to_string())?.id;
            let (_, referencia) = al_lienzo::en_el_chat(n, &chat, None, &al_lienzo::Trabajo::Dibujar(doc), None)?;
            if let Some(r) = referencia {
                pedido(json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "hoja", "proyecto": chat, "referencia": r}}))?;
            }
            Ok(format!("hecho: dibujado en un lienzo tuyo, ya abierto ({cuantas} figuras, editables)"))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hoja(doc: &str, pagina: u32, y: f64, alto: f64) -> HojaEnPantalla {
        HojaEnPantalla { documento: doc.into(), pagina, sitio: TrozoDePantalla { x: 0.1, y, ancho: 0.8, alto }, proporcion: 1.5 }
    }

    #[test]
    fn lo_senalado_cae_en_su_sitio_de_la_hoja() {
        let m = LoMirado { ancho: 1000, alto: 2000, trozo: TrozoDePantalla::TODO, hojas: vec![hoja("/a.pdf", 2, 0.0, 0.5), hoja("/a.pdf", 3, 0.5, 0.5)], foto: None };
        let s = |x, y, w, h| Senal { gesto: Gesto::Caja, donde: Donde::Caja([x, y, w, h]) };
        let r = senal_de(&s(100.0, 1000.0, 800.0, 500.0), Some(&m)).unwrap();
        assert_eq!(r.hoja.as_ref().unwrap().pagina, 3);
        let (a, c) = (r.en_hoja[0], r.en_hoja[2]);
        assert!(a.x.abs() < 1e-9 && a.y.abs() < 1e-9 && (c.x - 1.0).abs() < 1e-9 && (c.y - 0.5).abs() < 1e-9);
        // De una zona acercada: la mitad de abajo, a la derecha.
        let z = LoMirado { ancho: 500, alto: 500, trozo: TrozoDePantalla { x: 0.5, y: 0.5, ancho: 0.5, alto: 0.5 }, hojas: m.hojas.clone(), foto: None };
        let r = senal_de(&s(0.0, 0.0, 250.0, 250.0), Some(&z)).unwrap();
        assert_eq!((r.en_pantalla[0], r.en_pantalla[2]), (PuntoDePantalla { x: 0.5, y: 0.5 }, PuntoDePantalla { x: 0.75, y: 0.75 }));
        // Con la foto delante, centrado en lo que hay: un cuadro en su esquina.
        let mut f = ImagenRgba { ancho: 1000, alto: 1000, pixeles: vec![255; 4_000_000] };
        for y in 100..140 {
            for x in 300..360 {
                f.pixeles[(y * 1000 + x) * 4..][..3].copy_from_slice(&[0, 0, 0]);
            }
        }
        let con = LoMirado { foto: Some((Arc::new(f), TrozoDePantalla { x: 0.5, y: 0.5, ancho: 0.5, alto: 0.5 })), ..z.clone() };
        let r = senal_de(&s(130.0, 40.0, 55.0, 35.0), Some(&con)).unwrap();
        let (a, c) = (r.en_pantalla[0], r.en_pantalla[2]);
        assert!(((a.x + c.x) / 2.0 - 0.665).abs() < 0.002 && ((a.y + c.y) / 2.0 - 0.56).abs() < 0.002, "{r:?}");
        let l = senal_de(&Senal { gesto: Gesto::Linea, donde: Donde::Linea([0.0, 0.0, 250.0, 500.0]) }, Some(&z)).unwrap();
        assert_eq!(l.en_pantalla, vec![PuntoDePantalla { x: 0.5, y: 0.5 }, PuntoDePantalla { x: 0.75, y: 1.0 }]);
        // Fuera de la imagen o sin haber mirado, no; un texto, siempre.
        assert!(senal_de(&s(4000.0, 10.0, 5.0, 5.0), Some(&m)).is_none() && senal_de(&s(1.0, 1.0, 5.0, 5.0), None).is_none());
        let t = senal_de(&Senal { gesto: Gesto::Subraya, donde: Donde::Texto("plazo".into()) }, None).unwrap();
        assert_eq!(t.texto.as_deref(), Some("plazo"));
    }

    #[test]
    fn marcar_en_la_foto_sabe_de_que_hoja_es() {
        let e = encajes(&[hoja("/a.pdf", 2, 0.0, 0.5)], TrozoDePantalla::TODO, 1000.0, 2000.0);
        let k = e[0].a_ventana.caja(e[0].caja);
        assert!((k.x0 - 100.0).abs() < 1e-6 && (k.x1 - 900.0).abs() < 1e-6 && (k.y1 - 1000.0).abs() < 1e-6, "{k:?}");
        assert_eq!((e[0].parte, e[0].documento.as_deref()), (Some(2), Some("/a.pdf")));
        assert!(encajes(&[hoja("/a.pdf", 2, 0.0, 0.2)], TrozoDePantalla { x: 0.0, y: 0.5, ancho: 1.0, alto: 0.5 }, 10.0, 10.0).is_empty());
    }

    const PINGUINO: &str = "<svg viewBox='0 0 200 300'><ellipse cx='100' cy='170' rx='70' ry='105' fill='#22303c' stroke='#111' stroke-width='3'/>\
        <path d='M100 90 C60 110 55 240 100 265 C145 240 140 110 100 90 Z' fill='#fff'/><circle cx='80' cy='85' r='9' fill='#fff'/>\
        <circle cx='120' cy='85' r='9' fill='#fff'/><path d='M88 100 L112 100 L100 118 Z' fill='#f59f00'/></svg>";

    #[test]
    fn un_pinguino_cabe_donde_se_le_dice_y_sin_deformarse() {
        let (mut els, _) = leer_dibujo(&json!({"svg": PINGUINO, "caja": [0.1, 0.1, 0.5, 0.5]})).unwrap();
        assert!(els.len() >= 5);
        encajar(&mut els, [100.0, 100.0, 400.0, 1000.0]).unwrap();
        let c = al_lienzo::caja(&els).unwrap();
        assert!(c.0 >= 95.0 && c.2 <= 405.0 && c.1 >= 95.0 && c.3 <= 1005.0, "{c:?}");
        assert!(((c.0 + c.2) / 2.0 - 250.0).abs() < 4.0 && ((c.3 - c.1) / (c.2 - c.0) - 1.5).abs() < 0.1, "{c:?}");
        assert!(els.iter().all(|e| e.grupos.last().is_some_and(|g| g.starts_with(docs::GRUPO))));
        assert!(leer_dibujo(&json!({"svg": "nada"})).is_err());
    }

    /// El pingüino en una pagina que no esta en edicion, y quitarlo.
    #[test]
    fn dibuja_y_marca_en_un_pdf_que_solo_se_lee() {
        let dir = std::env::temp_dir().join(format!("pindesk-delante-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = Nucleo::abrir(dir.to_string_lossy().into(), "iPad".into()).unwrap();
        let pdf = dir.join("grafico.pdf");
        std::fs::write(&pdf, b"%PDF-1.4\n%%EOF").unwrap();
        let d = Delante { hojas: vec![hoja(&pdf.to_string_lossy(), 1, 0.0, 0.9)], zona: None };
        let h = d.hoja().unwrap();
        assert_eq!(h.pagina, 1);
        let (mut els, _) = leer_dibujo(&json!({"svg": PINGUINO})).unwrap();
        let alto = docs::ANCHO_HOJA * 1.5;
        encajar(&mut els, trozo_de([0.0, 0.0, docs::ANCHO_HOJA, alto], d.a_la_vista(h.sitio), 0.14)).unwrap();
        let cuantas = els.len();
        docs::escribir_en_la_hoja(&n, &pdf, 1, alto, els).unwrap();
        assert_eq!(n.hojas_con_tinta(pdf.to_string_lossy().into(), 5), vec![1]);
        assert_eq!(n.tinta_de_hoja(&pdf, 1, alto).cuantos_visibles(), cuantas);
        assert_eq!(docs::borrar_lo_del_asistente(&n, &pdf, 1, alto).unwrap(), cuantas);
        assert_eq!(n.tinta_de_hoja(&pdf, 1, alto).cuantos_visibles(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
