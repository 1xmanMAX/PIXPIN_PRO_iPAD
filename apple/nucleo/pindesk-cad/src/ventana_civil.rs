//! **Las coordenadas de un plano de Civil 3D en el visor** (Android 0.236,
//! `planos/civil/CoordenadasDelPlano.kt`). Con «Coordenadas» (la G, o el
//! menu del clic derecho) el plano dice donde esta cada punto:
//!
//! - el este y el norte bajo el raton, en vivo, en el panel de abajo a la
//!   derecha; un clic deja el punto (enganchado al punto COGO cercano, con
//!   su numero y su cota) y Ctrl+C lo copia;
//! - si se conoce el sistema (el del DWG, el elegido en el menu, recordado
//!   en los ajustes del plano, que viajan con el, o el de la ortofoto), la
//!   **latitud y longitud** y «Abrir en el mapa» (OpenStreetMap, solo al
//!   pedirlo);
//! - lo civil del plano: el sistema, su datum, las unidades, cuantos puntos
//!   COGO (y copiarlos en CSV) y la ortofoto, con su interruptor y su
//!   opacidad (y, en un ECW con fondo alrededor, «Fondo transparente»,
//!   Android 0.237), o por que no se puso;
//! - midiendo, las coordenadas de cada vertice.
//!
//! Lo de «mi posicion» con el GPS de Android no esta: un PC no suele tener.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use pindesk_geom::civil::{self as cuentas, Datum, Sistema};
use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, HMENU, MF_CHECKED, MF_GRAYED, MF_MENUBARBREAK, MF_POPUP,
    MF_SEPARATOR, MF_STRING,
};
use windows::core::PCWSTR;

use crate::civil::LoCivil;
use crate::convertir::rgba;
use crate::modelo::{Constructor, Modelo};
use crate::ortofoto::Resultado;
use crate::texto::Textos;

/// Los textos de lo civil, ya traducidos. Donde va el numero o el nombre, la
/// app deja `{n}`, `{s}` o `{nombre}`.
#[derive(Debug, Clone, Default)]
pub struct TextosCivil {
    /// «Coordenadas» (con su tecla, para el menu).
    pub coordenadas: String,
    pub sistema: String,
    pub sin_sistema: String,
    /// «Del dibujo: {s}».
    pub del_dibujo: String,
    /// «zona».
    pub zona: String,
    pub sur: String,
    pub norte: String,
    /// «Copiar coordenadas» (con su tecla).
    pub copiar: String,
    pub abrir_mapa: String,
    /// «Punto {n}».
    pub punto: String,
    /// «{n} puntos COGO».
    pub puntos: String,
    /// «Copiar los puntos COGO (CSV)».
    pub copiar_puntos: String,
    pub ortofoto: String,
    pub opacidad: String,
    pub leyendo: String,
    /// «Fondo transparente» (el blanco o negro de fuera de un ECW).
    pub fondo: String,
    /// Los avisos de la ortofoto que no se puso: `{nombre}` y `{motivo}`.
    /// El de un ECW es el de un ECW v3 (los demas se leen).
    pub ortofoto_ecw_v3: String,
    pub ortofoto_jp2: String,
    pub ortofoto_no_esta: String,
    pub ortofoto_rota: String,
    /// «Clic: fijar el punto · Ctrl+C: copiar · Esc: salir».
    pub pista: String,
    /// Si el idioma escribe la coma decimal.
    pub coma: bool,
}

/// Lo que da quien abre el visor para lo civil.
pub struct CivilDelVisor {
    /// Donde buscar la ortofoto: la carpeta del plano y, si salio de un ZIP,
    /// la raiz de ese ZIP.
    pub raices: Vec<PathBuf>,
    /// Archivos por su nombre visible (los del chat), por si la ortofoto se
    /// mando aparte.
    pub sueltos: Vec<(String, PathBuf)>,
    /// El nombre del plano (para probar una ortofoto con su nombre).
    pub nombre_plano: Option<String>,
    /// Donde se guarda la ortofoto leida, reducida.
    pub cache: Option<PathBuf>,
    /// Abrir un enlace en el navegador («Abrir en el mapa»).
    pub abrir_url: Box<dyn Fn(&str)>,
    pub textos: TextosCivil,
}

/// Los ids del menu de lo civil (los del visor van por debajo de 100).
pub(crate) const M_COORDENADAS: u32 = 100;
pub(crate) const M_COPIAR: u32 = 101;
pub(crate) const M_MAPA: u32 = 102;
pub(crate) const M_CSV: u32 = 103;
pub(crate) const M_ORTOFOTO: u32 = 104;
pub(crate) const M_FONDO: u32 = 105;
pub(crate) const M_OPACIDAD: u32 = 110; // 110..=113
pub(crate) const M_SIN_SISTEMA: u32 = 120;
pub(crate) const M_DEL_DIBUJO: u32 = 121;
pub(crate) const M_SISTEMA: u32 = 1000; // 1000 + datum * 120 + (zona - 1) * 2 + norte
const OPACIDADES: [f32; 4] = [1.0, 0.75, 0.5, 0.25];

/// La clave en los ajustes del plano (como Android).
pub(crate) const CLAVE: &str = "geo";

/// El estado de lo civil en la ventana.
#[derive(Default)]
pub(crate) struct EstadoCivil {
    pub civil: LoCivil,
    /// El modo coordenadas.
    pub activo: bool,
    /// El punto fijado (coordenadas del dibujo, absolutas).
    pub punto: Option<[f64; 2]>,
    pub cota: Option<f64>,
    pub numero: Option<i64>,
    /// El raton, en coordenadas del dibujo (absolutas).
    pub raton: Option<[f64; 2]>,
    pub elegido: Option<Sistema>,
    pub sin_sistema: bool,
    pub ver_ortofoto: bool,
    pub opacidad: f32,
    pub hay_ortofoto: bool,
    pub epsg_ortofoto: Option<u32>,
    /// El fondo de fuera de un ECW (blanco o negro exactos), sin pintar.
    pub fondo_transparente: bool,
    /// Si la ortofoto puesta es un ECW con ese fondo.
    pub con_fondo: bool,
    pub leyendo: Option<Receiver<Option<Resultado>>>,
    pub aviso: Option<String>,
    pub aviso_hasta: Option<Instant>,
}

impl EstadoCivil {
    pub fn nuevo() -> Self {
        EstadoCivil {
            ver_ortofoto: true,
            opacidad: 1.0,
            fondo_transparente: true,
            ..Default::default()
        }
    }

    pub fn hay_algo(&self) -> bool {
        !self.civil.vacio()
    }

    /// El elegido, si no el del dibujo, si no el de la ortofoto.
    pub fn sistema(&self) -> Option<Sistema> {
        if self.sin_sistema {
            return None;
        }
        self.elegido
            .or_else(|| self.civil.sistema_del_dibujo())
            .or_else(|| self.epsg_ortofoto.and_then(Sistema::de_epsg))
    }

    pub fn geograficas(&self, p: [f64; 2]) -> Option<[f64; 2]> {
        cuentas::geograficas(&self.sistema()?, p[0], p[1], self.civil.unidades)
    }

    /// Un clic con la mira en `p` (absolutas): el punto, enganchado al COGO
    /// mas cercano a menos de `radio`.
    pub fn tocar(&mut self, p: [f64; 2], radio: f64) {
        let puntos = &self.civil.puntos;
        match cuentas::punto_cercano(puntos, p[0], p[1], radio) {
            Some(c) => {
                self.punto = Some([c.x, c.y]);
                self.cota = Some(c.z);
                self.numero = Some(c.numero);
            }
            None => {
                self.punto = Some(p);
                self.cota = None;
                self.numero = None;
            }
        }
    }

    pub fn soltar(&mut self) {
        self.activo = false;
        self.punto = None;
        self.cota = None;
        self.numero = None;
    }

    /// Donde mira el panel: el punto fijado o el raton.
    pub fn donde(&self) -> Option<[f64; 2]> {
        self.punto.or(self.raton)
    }

    /// El texto que se copia del punto de ahora.
    pub fn para_copiar(&self) -> Option<String> {
        let p = self.donde()?;
        let s = self.sistema();
        Some(cuentas::texto_para_copiar(
            p[0],
            p[1],
            self.cota.filter(|_| self.punto.is_some()),
            self.geograficas(p),
            s.as_ref(),
        ))
    }

    /// Lo guardado en los ajustes del plano.
    pub fn leer_ajustes(&mut self, v: Option<&Value>) {
        let Some(o) = v.and_then(Value::as_object) else {
            return;
        };
        match o.get("sistema").and_then(Value::as_str) {
            Some("ninguno") => self.sin_sistema = true,
            Some(s) => self.elegido = Sistema::de_id(s, None),
            None => {}
        }
        if let Some(b) = o.get("ortofoto").and_then(Value::as_bool) {
            self.ver_ortofoto = b;
        }
        if let Some(f) = o.get("opacidad").and_then(Value::as_f64) {
            self.opacidad = (f as f32).clamp(0.0, 1.0);
        }
        if let Some(b) = o.get("fondo").and_then(Value::as_bool) {
            self.fondo_transparente = b;
        }
    }

    pub fn ajustes(&self) -> Value {
        let mut o = serde_json::Map::new();
        if self.sin_sistema {
            o.insert("sistema".into(), json!("ninguno"));
        } else if let Some(s) = &self.elegido {
            o.insert("sistema".into(), json!(s.id()));
        }
        o.insert("ortofoto".into(), json!(self.ver_ortofoto));
        o.insert("opacidad".into(), json!(self.opacidad));
        o.insert("fondo".into(), json!(self.fondo_transparente));
        Value::Object(o)
    }

    /// La opacidad con que se pinta la ortofoto (0: escondida).
    pub fn opacidad_a_pintar(&self) -> f32 {
        if self.hay_ortofoto && self.ver_ortofoto {
            self.opacidad.max(0.05)
        } else {
            0.0
        }
    }

    /// El aviso de una ortofoto que no se puso, en el idioma.
    pub fn aviso_de(r: &Resultado, t: &TextosCivil) -> Option<String> {
        match r {
            Resultado::Hecha(_) => None,
            Resultado::SinLeer { extension, nombre } => Some(
                if extension == "ecw" {
                    &t.ortofoto_ecw_v3
                } else {
                    &t.ortofoto_jp2
                }
                .replace("{nombre}", nombre),
            ),
            Resultado::NoEsta { nombre } => Some(t.ortofoto_no_esta.replace("{nombre}", nombre)),
            Resultado::Rota { motivo } => Some(t.ortofoto_rota.replace("{motivo}", motivo)),
        }
    }

    pub fn poner_aviso(&mut self, a: Option<String>) {
        self.aviso_hasta = a.as_ref().map(|_| Instant::now() + Duration::from_secs(12));
        self.aviso = a;
    }
}

fn poner(m: HMENU, id: u32, texto: &str, marca: bool, gris: bool, columna: bool) {
    let v: Vec<u16> = texto.encode_utf16().chain(std::iter::once(0)).collect();
    let mut f = MF_STRING;
    if marca {
        f |= MF_CHECKED;
    }
    if gris {
        f |= MF_GRAYED;
    }
    if columna {
        f |= MF_MENUBARBREAK;
    }
    // SAFETY: menu vivo de quien llama; la cadena vive durante la llamada.
    let _ = unsafe { AppendMenuW(m, f, id as usize, PCWSTR(v.as_ptr())) };
}

fn sub(m: HMENU, hijo: HMENU, texto: &str) {
    let v: Vec<u16> = texto.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: los dos menus son de quien llama (el hijo se destruye con el padre).
    let _ = unsafe { AppendMenuW(m, MF_POPUP, hijo.0 as usize, PCWSTR(v.as_ptr())) };
}

/// **El menu del sistema**: sin sistema, el del dibujo y la lista (datum,
/// sur o norte y zona), con el de ahora marcado. Es de quien lo pide.
fn submenu_de_sistema(e: &EstadoCivil, t: &TextosCivil) -> Option<HMENU> {
    // SAFETY: un menu nuevo; quien lo pide lo cuelga del suyo o lo destruye.
    let sm = unsafe { CreatePopupMenu() }.ok()?;
    let actual = e.sistema();
    poner(
        sm,
        M_SIN_SISTEMA,
        &t.sin_sistema,
        e.sin_sistema,
        false,
        false,
    );
    if let Some(s) = e.civil.sistema_del_dibujo() {
        let id = e.civil.sistema.clone().unwrap_or_else(|| s.id());
        poner(
            sm,
            M_DEL_DIBUJO,
            &format!(
                "{} — {}",
                s.nombre(&t.zona),
                t.del_dibujo.replace("{s}", &id)
            ),
            !e.sin_sistema && e.elegido.is_none(),
            false,
            false,
        );
    }
    // SAFETY: separador en un menu propio vivo.
    let _ = unsafe { AppendMenuW(sm, MF_SEPARATOR, 0, PCWSTR::null()) };
    for (di, d) in Datum::TODOS.iter().enumerate() {
        // SAFETY: como arriba.
        let Ok(dm) = (unsafe { CreatePopupMenu() }) else {
            continue;
        };
        for (lado, sur) in [(&t.sur, true), (&t.norte, false)] {
            // SAFETY: como arriba.
            let Ok(zm) = (unsafe { CreatePopupMenu() }) else {
                continue;
            };
            for zona in 1..=60u8 {
                let s = Sistema {
                    datum: *d,
                    zona,
                    sur,
                };
                let id = M_SISTEMA + di as u32 * 120 + (zona as u32 - 1) * 2 + u32::from(!sur);
                let texto = format!("{} {zona}{}", t.zona, if sur { "S" } else { "N" });
                poner(
                    zm,
                    id,
                    &texto,
                    actual == Some(s),
                    false,
                    zona > 1 && (zona - 1) % 20 == 0,
                );
            }
            sub(dm, zm, lado);
        }
        let marcado = actual.is_some_and(|a| a.datum == *d);
        sub(
            sm,
            dm,
            &if marcado {
                format!("{} ✓", d.nombre())
            } else {
                d.nombre().to_string()
            },
        );
    }
    Some(sm)
}

/// **Solo el sistema**, colgando de `donde` (la ficha del satelite): lo
/// elegido llega a `hwnd` con los ids de siempre (ver [`al_menu`]).
pub(crate) fn menu_de_sistema(
    hwnd: windows::Win32::Foundation::HWND,
    e: &EstadoCivil,
    t: &TextosCivil,
    donde: Option<windows::Win32::Foundation::POINT>,
) {
    let Some(sm) = submenu_de_sistema(e, t) else {
        return;
    };
    // SAFETY: el menu es nuestro y se destruye despues; la ventana es la
    // del visor, viva.
    unsafe {
        crate::ventana::sacar_menu(sm, hwnd, donde);
        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(sm);
    }
}

/// **Lo civil en el menu del clic derecho**: coordenadas, copiar, el mapa,
/// el sistema (sin sistema, el del dibujo y la lista: datum, sur o norte y
/// zona), los puntos COGO y la ortofoto.
pub(crate) fn poner_en_menu(m: HMENU, e: &EstadoCivil, t: &TextosCivil) {
    // SAFETY: separador en el menu vivo de quien llama.
    let _ = unsafe { AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()) };
    poner(m, M_COORDENADAS, &t.coordenadas, e.activo, false, false);
    let donde = e.donde();
    poner(m, M_COPIAR, &t.copiar, false, donde.is_none(), false);
    let geo = donde.and_then(|p| e.geograficas(p));
    poner(m, M_MAPA, &t.abrir_mapa, false, geo.is_none(), false);
    let Some(sm) = submenu_de_sistema(e, t) else {
        return;
    };
    let actual = e.sistema();
    let nombre = match actual {
        Some(s) => format!("{}: {}", t.sistema, s.nombre(&t.zona)),
        None => t.sistema.clone(),
    };
    sub(m, sm, &nombre);
    let n = e.civil.puntos.len();
    if n > 0 {
        poner(
            m,
            M_CSV,
            &format!(
                "{} ({})",
                t.copiar_puntos,
                t.puntos.replace("{n}", &n.to_string())
            ),
            false,
            false,
            false,
        );
    }
    if e.hay_ortofoto {
        poner(m, M_ORTOFOTO, &t.ortofoto, e.ver_ortofoto, false, false);
        // SAFETY: como arriba.
        if let Ok(om) = unsafe { CreatePopupMenu() } {
            for (i, o) in OPACIDADES.iter().enumerate() {
                let marca = (e.opacidad - o).abs() < 0.01;
                poner(
                    om,
                    M_OPACIDAD + i as u32,
                    &format!("{:.0} %", o * 100.0),
                    marca,
                    !e.ver_ortofoto,
                    false,
                );
            }
            sub(m, om, &t.opacidad);
        }
        if e.con_fondo {
            poner(
                m,
                M_FONDO,
                &t.fondo,
                e.fondo_transparente,
                !e.ver_ortofoto,
                false,
            );
        }
    }
}

/// Lo que pide un id del menu de lo civil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pedido {
    Alternar,
    Copiar,
    Mapa,
    Csv,
    Ortofoto,
    /// «Fondo transparente» cambio: la ortofoto se vuelve a leer.
    Fondo,
    /// Cambio el sistema o la ortofoto: a los ajustes del plano.
    Ajustes,
}

/// Aplica un id del menu; `None` si no es de lo civil.
pub(crate) fn al_menu(id: u32, e: &mut EstadoCivil) -> Option<Pedido> {
    Some(match id {
        M_COORDENADAS => Pedido::Alternar,
        M_COPIAR => Pedido::Copiar,
        M_MAPA => Pedido::Mapa,
        M_CSV => Pedido::Csv,
        M_ORTOFOTO => Pedido::Ortofoto,
        M_FONDO => {
            e.fondo_transparente = !e.fondo_transparente;
            Pedido::Fondo
        }
        x if (M_OPACIDAD..M_OPACIDAD + OPACIDADES.len() as u32).contains(&x) => {
            e.opacidad = OPACIDADES[(x - M_OPACIDAD) as usize];
            Pedido::Ajustes
        }
        M_SIN_SISTEMA => {
            e.sin_sistema = true;
            e.elegido = None;
            Pedido::Ajustes
        }
        M_DEL_DIBUJO => {
            e.sin_sistema = false;
            e.elegido = None;
            Pedido::Ajustes
        }
        x if (M_SISTEMA..M_SISTEMA + Datum::TODOS.len() as u32 * 120).contains(&x) => {
            let k = x - M_SISTEMA;
            let datum = Datum::TODOS[(k / 120) as usize];
            let zona = ((k % 120) / 2 + 1) as u8;
            let sur = k % 2 == 0;
            let s = Sistema { datum, zona, sur };
            e.sin_sistema = false;
            // El del dibujo no se guarda como elegido (como Android).
            e.elegido = (e.civil.sistema_del_dibujo() != Some(s)).then_some(s);
            Pedido::Ajustes
        }
        _ => return None,
    })
}

/// Parte `t` en lineas que quepan en `ancho` (por palabras).
fn partir(textos: &mut Textos, t: &str, tam: f64, ancho: f64) -> Vec<String> {
    let mut lineas = Vec::new();
    let mut l = String::new();
    for p in t.split_whitespace() {
        let prueba = if l.is_empty() {
            p.to_string()
        } else {
            format!("{l} {p}")
        };
        if !l.is_empty() && textos.medir_pantalla(&prueba, tam) > ancho {
            lineas.push(std::mem::take(&mut l));
            l = p.to_string();
        } else {
            l = prueba;
        }
    }
    if !l.is_empty() {
        lineas.push(l);
    }
    lineas
}

/// **El panel de las coordenadas**, abajo a la derecha (y la mira en el
/// punto fijado), en pixeles de la ventana.
#[allow(clippy::too_many_arguments)]
pub(crate) fn panel(
    textos: &mut Textos,
    e: &EstadoCivil,
    t: &TextosCivil,
    cam: &crate::ventana::Camara,
    origen: [f64; 2],
    w: u32,
    h: u32,
    esc: f64,
    claro: bool,
) -> Modelo {
    let mut c = Constructor::nuevo();
    let (fondo, letra, apagada) = if claro {
        (0xEE1C1C1Eu32, rgba(255, 255, 255), rgba(0xB8, 0xC0, 0xCC))
    } else {
        (
            0xEEF5F5F7u32,
            rgba(0x1C, 0x1C, 0x1E),
            rgba(0x5A, 0x60, 0x6B),
        )
    };
    let rosa = rgba(0xD0, 0x00, 0x6F);
    let ambar = rgba(0xC2, 0x6A, 0x00);
    // La mira en el punto fijado.
    if let Some(p) = e.punto {
        let q = cam.pantalla([p[0] - origen[0], p[1] - origen[1]], w, h);
        let (r, hueco) = (14.0 * esc, 4.0 * esc);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            crate::ventana::raya(
                &mut c,
                [q[0] + dx * hueco, q[1] + dy * hueco],
                [q[0] + dx * (r + 8.0 * esc), q[1] + dy * (r + 8.0 * esc)],
                1.6 * esc,
                rosa,
            );
        }
        let n = 24;
        for i in 0..n {
            let (a0, a1) = (
                i as f64 / n as f64 * std::f64::consts::TAU,
                (i + 1) as f64 / n as f64 * std::f64::consts::TAU,
            );
            crate::ventana::raya(
                &mut c,
                [q[0] + r * a0.cos(), q[1] + r * a0.sin()],
                [q[0] + r * a1.cos(), q[1] + r * a1.sin()],
                1.6 * esc,
                rosa,
            );
        }
    }
    let tam = 12.5 * esc;
    let grande = 14.0 * esc;
    let ancho = (420.0 * esc).min(w as f64 - 24.0 * esc).max(120.0 * esc);
    let mut lineas: Vec<(String, f64, u32)> = Vec::new();
    let unidad = cuentas::unidad_corta(e.civil.unidades);
    match e.donde() {
        Some(p) => {
            if let Some(n) = e.numero.filter(|_| e.punto.is_some()) {
                lineas.push((t.punto.replace("{n}", &n.to_string()), tam, rosa));
            }
            let mut en = format!(
                "E {}   N {}",
                cuentas::numero(p[0], 3, t.coma),
                cuentas::numero(p[1], 3, t.coma)
            );
            if let Some(z) = e.cota.filter(|_| e.punto.is_some()) {
                en.push_str(&format!("   Z {}", cuentas::numero(z, 3, t.coma)));
            }
            if !unidad.is_empty() {
                en.push_str(&format!(" {unidad}"));
            }
            lineas.push((en, grande, letra));
            if let Some(g) = e.geograficas(p) {
                lineas.push((
                    format!("{}, {}", cuentas::grados(g[0]), cuentas::grados(g[1])),
                    tam,
                    letra,
                ));
            }
        }
        None => lineas.push((t.pista.clone(), tam, letra)),
    }
    let mut sis = match e.sistema() {
        Some(s) => s.nombre(&t.zona),
        None => t.sin_sistema.clone(),
    };
    if !e.civil.puntos.is_empty() {
        sis.push_str(&format!(
            " · {}",
            t.puntos.replace("{n}", &e.civil.puntos.len().to_string())
        ));
    }
    lineas.push((sis, tam, apagada));
    if e.leyendo.is_some() {
        lineas.push((t.leyendo.clone(), tam, apagada));
    }
    if let Some(a) = &e.aviso {
        for l in partir(textos, a, tam, ancho - 20.0 * esc) {
            lineas.push((l, tam, ambar));
        }
    }
    if e.donde().is_some() {
        lineas.push((t.pista.clone(), tam * 0.92, apagada));
    }
    let alto: f64 = lineas.iter().map(|(_, s, _)| s * 1.45).sum::<f64>() + 14.0 * esc;
    let (x1, y1) = (w as f64 - 12.0 * esc, h as f64 - 12.0 * esc);
    let (x0, y0) = (x1 - ancho, y1 - alto);
    crate::ventana::rect(&mut c, x0, y0, x1, y1, fondo);
    let mut y = y0 + 7.0 * esc;
    for (l, s, color) in &lineas {
        y += s * 1.45;
        textos.en_pantalla(
            &mut c,
            l,
            x0 + 10.0 * esc,
            y - s * 0.4,
            *s,
            *color,
            x1 - 8.0 * esc,
        );
    }
    c.terminar()
}

/// **Las coordenadas de cada vertice medido** (Android: «midiendo, las
/// coordenadas de cada vertice»), los ultimos 40.
#[allow(clippy::too_many_arguments)]
pub(crate) fn vertices(
    textos: &mut Textos,
    cadenas: &[&[[f64; 2]]],
    cam: &crate::ventana::Camara,
    origen: [f64; 2],
    w: u32,
    h: u32,
    esc: f64,
    claro: bool,
    coma: bool,
) -> Modelo {
    let mut c = Constructor::nuevo();
    let tinta = if claro {
        rgba(0x30, 0x30, 0x34)
    } else {
        rgba(0xF5, 0xF5, 0xF7)
    };
    let tam = 11.0 * esc;
    let todos: Vec<[f64; 2]> = cadenas.iter().flat_map(|v| v.iter().copied()).collect();
    for p in todos.iter().rev().take(40) {
        let q = cam.pantalla(*p, w, h);
        let t = format!(
            "E {}  N {}",
            cuentas::numero(p[0] + origen[0], 2, coma),
            cuentas::numero(p[1] + origen[1], 2, coma)
        );
        textos.en_pantalla(
            &mut c,
            &t,
            q[0] + 10.0 * esc,
            q[1] + 16.0 * esc,
            tam,
            tinta,
            q[0] + 400.0 * esc,
        );
    }
    c.terminar()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_menu_del_sistema_va_y_vuelve() {
        let mut e = EstadoCivil::nuevo();
        e.civil.sistema = Some("UTM84-19S".into());
        assert_eq!(e.sistema(), Sistema::de_id("UTM84-19S", None));
        // PSAD56 (indice 3), zona 18, sur.
        let id = M_SISTEMA + 3 * 120 + 17 * 2;
        assert_eq!(al_menu(id, &mut e), Some(Pedido::Ajustes));
        assert_eq!(
            e.sistema().map(|s| s.id()).as_deref(),
            Some("PSAD56.UTM-18S")
        );
        assert_eq!(e.ajustes()["sistema"], "PSAD56.UTM-18S");
        // Elegir el del dibujo no lo guarda como elegido.
        assert_eq!(al_menu(M_SISTEMA + 18 * 2, &mut e), Some(Pedido::Ajustes));
        assert_eq!(e.elegido, None);
        al_menu(M_SIN_SISTEMA, &mut e);
        assert_eq!(e.sistema(), None);
        let mut otro = EstadoCivil::nuevo();
        otro.leer_ajustes(Some(&e.ajustes()));
        assert!(otro.sin_sistema);
        assert_eq!(al_menu(7, &mut e), None);
        // «Fondo transparente» va y vuelve, y viaja en los ajustes.
        assert!(e.fondo_transparente);
        assert_eq!(al_menu(M_FONDO, &mut e), Some(Pedido::Fondo));
        assert!(!e.fondo_transparente);
        let mut otro = EstadoCivil::nuevo();
        otro.leer_ajustes(Some(&e.ajustes()));
        assert!(!otro.fondo_transparente);
    }
}
