//! **Lo que dice un plano, para preguntarle** (como Android `00f39a34`,
//! PXINFO): las capas, cuantas entidades de cada tipo hay en cada capa, los
//! bloques puestos, los textos y atributos, las cotas y las areas de lo
//! cerrado, sacados con `lector-cad` del DWG/DXF. Es lo que el asistente
//! necesita para contestar «¿cuantas puertas hay?», «¿que dice la cota de la
//! cocina?» o «¿cuanto mide el area de esta zona?».
//!
//! La cache del visor (PXCAD, [`crate::modelo`]) solo lleva lo que va a la
//! tarjeta (rayas, triangulos, letras como glifos): ni nombres de capa ni
//! textos ni bloques. Esto es aparte y no la toca.
//!
//! - [`info_del_dibujo`]: de un [`Dibujo`] ya leido.
//! - [`info_del_fichero`]: lee el DWG/DXF y lo consulta (bloquea y puede
//!   pedir mucha memoria con un plano grande: hilo o proceso aparte, como
//!   [`crate::convertir::convertir_fichero`]).
//! - [`InfoPlano::a_pxinfo`] / [`InfoPlano::de_pxinfo`]: el mismo texto que
//!   el `.pxinfo` de Android, para guardarlo en una cache o pasarlo de un
//!   proceso a otro.
//! - [`InfoPlano::en_zona`]: solo lo que cae en un rectangulo del plano
//!   («mirar una zona»).
//!
//! **Coordenadas**: las del dibujo (WCS de AutoCAD, en `f64`), las mismas que
//! `PINDESK_CAD_VISTA` y [`crate::convertir::TextoDelPlano`]. El visor guarda
//! sus vertices en `f32` respecto a [`crate::modelo::Modelo::origen`]: un
//! punto del visor `p` es `origen + p` aqui.
//!
//! El formato PXINFO (texto UTF-8, un registro por linea, campos separados
//! por tabuladores; `\t`, `\n` y `\\` escapados):
//!
//! ```text
//! PXINFO  1
//! U  insunits  version  espacio(modelo|papel)
//! L  nombre  encendida  congelada  bloqueada  color(ACI o -1)
//! N  capa  tipo  cuantas                      (entidades desplegadas)
//! B  bloque  capa  x  y  giro  ex  ey  profundidad  copias  xref
//! T  clase(T|M|A|L)  capa  x  y  alto  bloque  texto
//! D  capa  x  y  tipo  medida  texto
//! A  clase(P|C|E|H)  capa  area  perimetro  x0  y0  x1  y1
//! X  x0  y0  x1  y1
//! F  entidades  recortado
//! ```
//!
//! `capa` es el indice en [`InfoPlano::capas`]. Cada lista tiene un tope
//! ([`TOPE`]): si se llega, [`InfoPlano::recortado`] lo dice.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use lector_cad::Dibujo;
use lector_cad::modelo::Sombreado;
use lector_cad::modelo::{Entidad, Forma, TipoPolilinea};
use serde::{Deserialize, Serialize};

use crate::convertir::{Afin, Bloques, anillos_de, ocs, polilinea_2d};
use crate::teselar;

/// Lo mas que se apunta de cada lista (textos, bloques, cotas, areas).
pub const TOPE: usize = 400_000;
const PROFUNDIDAD_MAX: u32 = 32;
const MINSERT_MAX: usize = 20_000;
/// Un contorno con mas puntos que estos no se mide (un sombreado roto).
const PUNTOS_MAX: usize = 200_000;

/// De que espacio sale lo consultado: el modelo, o el papel si el modelo
/// no tiene nada que no sean ventanas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Espacio {
    #[default]
    Modelo,
    Papel,
}

/// Una capa del plano.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CapaInfo {
    pub nombre: String,
    pub encendida: bool,
    pub congelada: bool,
    pub bloqueada: bool,
    /// Su color ACI (1-255); `None` si es un color verdadero o no se sabe.
    pub color: Option<u8>,
}

/// Cuantas entidades de un tipo (`LINE`, `INSERT`, `TEXT`...) hay en una
/// capa, con los bloques desplegados (las de dentro de cada INSERT cuentan
/// cada vez, en la capa efectiva: la «0» hereda la del INSERT).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cuenta {
    pub capa: u32,
    pub tipo: String,
    pub cuantas: usize,
}

/// Un bloque puesto (un INSERT o MINSERT), tambien los de dentro de otros.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloquePuesto {
    /// El nombre del bloque, como lo escribe el INSERT.
    pub bloque: String,
    pub capa: u32,
    /// Donde esta su punto de insercion.
    pub x: f64,
    pub y: f64,
    /// Su giro, en radianes.
    pub giro: f64,
    pub escala: [f64; 2],
    /// 0 en el espacio, 1 dentro de un bloque...
    pub profundidad: u32,
    /// Las filas por las columnas de un MINSERT (1 si es un INSERT).
    pub copias: usize,
    /// Si es una referencia externa.
    pub xref: bool,
}

/// Que es un texto del plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaseTexto {
    /// TEXT.
    Texto,
    /// MTEXT (los parrafos separados por « / »).
    TextoM,
    /// Un atributo de un bloque (o una definicion constante):
    /// `ETIQUETA=valor`.
    Atributo,
    /// El texto de una directriz multiple (MLEADER).
    Lider,
}

impl ClaseTexto {
    fn letra(self) -> char {
        match self {
            ClaseTexto::Texto => 'T',
            ClaseTexto::TextoM => 'M',
            ClaseTexto::Atributo => 'A',
            ClaseTexto::Lider => 'L',
        }
    }

    fn de_letra(c: &str) -> Option<ClaseTexto> {
        Some(match c {
            "T" => ClaseTexto::Texto,
            "M" => ClaseTexto::TextoM,
            "A" => ClaseTexto::Atributo,
            "L" => ClaseTexto::Lider,
            _ => return None,
        })
    }
}

/// Un texto, ya sin codigos de formato (`%%d` es «°», el MTEXT sin `\P`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextoInfo {
    pub clase: ClaseTexto,
    pub capa: u32,
    /// Donde se lee (su punto de alineacion si lo tiene).
    pub x: f64,
    pub y: f64,
    /// El alto de la letra, ya escalado por los bloques.
    pub alto: f64,
    /// El bloque que lo tiene dentro, si esta en uno.
    pub bloque: Option<String>,
    pub texto: String,
}

/// Una cota.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CotaInfo {
    pub capa: u32,
    /// Donde se lee su texto (o su punto de definicion).
    pub x: f64,
    pub y: f64,
    /// 0 lineal, 1 alineada, 2 angular, 3 diametro, 4 radio, 5 angular de 3
    /// puntos, 6 por coordenadas (DXF 70 & 7).
    pub tipo: u8,
    /// La medida, en unidades del plano (ya con la escala de los bloques; en
    /// las angulares, en radianes), si el fichero la trae.
    pub medida: Option<f64>,
    /// El texto escrito, sin formato; vacio si es la medida tal cual.
    pub texto: String,
}

/// De que sale un area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaseArea {
    /// Una polilinea cerrada (con sus arcos, exacta).
    Polilinea,
    Circulo,
    /// Una elipse entera.
    Elipse,
    /// Un sombreado, con sus islas restadas.
    Sombreado,
}

impl ClaseArea {
    fn letra(self) -> char {
        match self {
            ClaseArea::Polilinea => 'P',
            ClaseArea::Circulo => 'C',
            ClaseArea::Elipse => 'E',
            ClaseArea::Sombreado => 'H',
        }
    }

    fn de_letra(c: &str) -> Option<ClaseArea> {
        Some(match c {
            "P" => ClaseArea::Polilinea,
            "C" => ClaseArea::Circulo,
            "E" => ClaseArea::Elipse,
            "H" => ClaseArea::Sombreado,
            _ => return None,
        })
    }
}

/// El area de algo cerrado, en unidades del plano al cuadrado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AreaInfo {
    pub clase: ClaseArea,
    pub capa: u32,
    pub area: f64,
    pub perimetro: f64,
    /// Su caja `[x0, y0, x1, y1]`.
    pub caja: [f64; 4],
}

/// **Lo que hay en un plano.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct InfoPlano {
    /// `$INSUNITS` del plano (0 sin unidades, 1 pulgadas, 2 pies, 4 mm, 5
    /// cm, 6 m...). Ver [`InfoPlano::metros_por_unidad`].
    pub insunits: i16,
    /// La version de AutoCAD del fichero («AC1032»...).
    pub version: String,
    pub espacio: Espacio,
    pub capas: Vec<CapaInfo>,
    /// Ordenadas por capa y tipo.
    pub cuentas: Vec<Cuenta>,
    pub bloques: Vec<BloquePuesto>,
    pub textos: Vec<TextoInfo>,
    pub cotas: Vec<CotaInfo>,
    pub areas: Vec<AreaInfo>,
    /// La caja de todo lo recorrido `[x0, y0, x1, y1]`; `None` si no hay nada.
    pub caja: Option<[f64; 4]>,
    /// Las entidades recorridas (con los bloques desplegados).
    pub entidades: usize,
    /// Si alguna lista llego a [`TOPE`] y lo demas no se apunto.
    pub recortado: bool,
}

/// **Lo que dice un plano ya leido.**
pub fn info_del_dibujo(doc: &Dibujo) -> InfoPlano {
    let mut c = Consulta::nueva(doc);
    let espacio = c.recorrer();
    c.terminar(espacio)
}

/// **Lee el DWG/DXF de `ruta` y dice lo que tiene.** Bloquea (hilo o proceso
/// aparte); un plano roto da un error, no un panico.
pub fn info_del_fichero(ruta: &Path) -> Result<InfoPlano, String> {
    std::panic::catch_unwind(|| crate::leer::leer(ruta).map(|d| info_del_dibujo(&d)))
        .map_err(|_| "el lector de planos se cayo".to_string())?
}

impl InfoPlano {
    /// Cuantos metros es una unidad del plano, por `$INSUNITS`; `None` si el
    /// plano no lo dice (0) o es una unidad rara.
    pub fn metros_por_unidad(&self) -> Option<f64> {
        Some(match self.insunits {
            1 => 0.0254,
            2 => 0.3048,
            3 => 1609.344,
            4 => 0.001,
            5 => 0.01,
            6 => 1.0,
            7 => 1000.0,
            8 => 0.0254e-6,
            9 => 0.0254e-3,
            10 => 0.9144,
            11 => 1e-10,
            12 => 1e-9,
            13 => 1e-6,
            14 => 0.1,
            15 => 10.0,
            16 => 100.0,
            _ => return None,
        })
    }

    /// El nombre de la capa `i` (las de los registros).
    pub fn nombre_de_capa(&self, i: u32) -> &str {
        self.capas.get(i as usize).map_or("", |c| c.nombre.as_str())
    }

    /// Cuantas entidades hay de cada tipo en todo el plano, de mas a menos.
    pub fn cuentas_por_tipo(&self) -> Vec<(String, usize)> {
        let mut m: HashMap<&str, usize> = HashMap::new();
        for c in &self.cuentas {
            *m.entry(c.tipo.as_str()).or_default() += c.cuantas;
        }
        let mut v: Vec<(String, usize)> = m.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    /// Cuantas veces esta puesto cada bloque (con las copias de los MINSERT),
    /// por nombre sin mayusculas, de mas a menos. Los nombres anonimos de
    /// AutoCAD (`*U12`, `*D3`: cotas, sombreados) no salen.
    pub fn bloques_por_nombre(&self) -> Vec<(String, usize)> {
        let mut m: HashMap<String, (String, usize)> = HashMap::new();
        for b in self.bloques.iter().filter(|b| !b.bloque.starts_with('*')) {
            let e = m
                .entry(b.bloque.to_lowercase())
                .or_insert_with(|| (b.bloque.clone(), 0));
            e.1 += b.copias.max(1);
        }
        let mut v: Vec<(String, usize)> = m.into_values().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    /// **Solo lo que cae en `zona`** (`[x0, y0, x1, y1]`, en el orden que
    /// sea): los textos, cotas y bloques con su punto dentro y las areas cuya
    /// caja la toca. Las capas se quedan todas (los indices siguen valiendo);
    /// las cuentas son las del plano entero, porque no llevan sitio, y
    /// `entidades` es lo que queda en la zona.
    pub fn en_zona(&self, zona: [f64; 4]) -> InfoPlano {
        let (x0, x1) = (zona[0].min(zona[2]), zona[0].max(zona[2]));
        let (y0, y1) = (zona[1].min(zona[3]), zona[1].max(zona[3]));
        let dentro = |x: f64, y: f64| x >= x0 && x <= x1 && y >= y0 && y <= y1;
        let bloques: Vec<BloquePuesto> = self
            .bloques
            .iter()
            .filter(|b| dentro(b.x, b.y))
            .cloned()
            .collect();
        let textos: Vec<TextoInfo> = self
            .textos
            .iter()
            .filter(|t| dentro(t.x, t.y))
            .cloned()
            .collect();
        let cotas: Vec<CotaInfo> = self
            .cotas
            .iter()
            .filter(|c| dentro(c.x, c.y))
            .cloned()
            .collect();
        let areas: Vec<AreaInfo> = self
            .areas
            .iter()
            .filter(|a| a.caja[0] <= x1 && a.caja[2] >= x0 && a.caja[1] <= y1 && a.caja[3] >= y0)
            .cloned()
            .collect();
        let entidades = bloques.len() + textos.len() + cotas.len() + areas.len();
        InfoPlano {
            insunits: self.insunits,
            version: self.version.clone(),
            espacio: self.espacio,
            capas: self.capas.clone(),
            cuentas: self.cuentas.clone(),
            bloques,
            textos,
            cotas,
            areas,
            caja: self
                .caja
                .map(|c| [c[0].max(x0), c[1].max(y0), c[2].min(x1), c[3].min(y1)]),
            entidades,
            recortado: self.recortado,
        }
    }

    /// **Todo en el formato PXINFO 1** (el `.pxinfo` de Android).
    pub fn a_pxinfo(&self) -> String {
        let mut s = String::with_capacity(
            64 * (self.textos.len() + self.bloques.len() + self.cotas.len() + self.areas.len())
                + 4096,
        );
        s.push_str("PXINFO\t1\n");
        let espacio = match self.espacio {
            Espacio::Modelo => "modelo",
            Espacio::Papel => "papel",
        };
        s.push_str("U\t");
        let _ = write!(s, "{}\t", self.insunits);
        esc(&self.version, &mut s);
        let _ = writeln!(s, "\t{espacio}");
        for c in &self.capas {
            s.push_str("L\t");
            esc(&c.nombre, &mut s);
            let color = c.color.map_or(-1, i32::from);
            let _ = writeln!(
                s,
                "\t{}\t{}\t{}\t{color}",
                c.encendida as u8, c.congelada as u8, c.bloqueada as u8
            );
        }
        for c in &self.cuentas {
            let _ = write!(s, "N\t{}\t", c.capa);
            esc(&c.tipo, &mut s);
            let _ = writeln!(s, "\t{}", c.cuantas);
        }
        for b in &self.bloques {
            s.push_str("B\t");
            esc(&b.bloque, &mut s);
            let _ = write!(s, "\t{}", b.capa);
            for v in [b.x, b.y, b.giro, b.escala[0], b.escala[1]] {
                s.push('\t');
                num(v, &mut s);
            }
            let _ = writeln!(s, "\t{}\t{}\t{}", b.profundidad, b.copias, b.xref as u8);
        }
        for t in &self.textos {
            let _ = write!(s, "T\t{}\t{}", t.clase.letra(), t.capa);
            for v in [t.x, t.y, t.alto] {
                s.push('\t');
                num(v, &mut s);
            }
            s.push('\t');
            if let Some(b) = &t.bloque {
                esc(b, &mut s);
            }
            s.push('\t');
            esc(&t.texto, &mut s);
            s.push('\n');
        }
        for c in &self.cotas {
            let _ = write!(s, "D\t{}\t", c.capa);
            num(c.x, &mut s);
            s.push('\t');
            num(c.y, &mut s);
            let _ = write!(s, "\t{}\t", c.tipo);
            if let Some(v) = c.medida {
                num(v, &mut s);
            }
            s.push('\t');
            esc(&c.texto, &mut s);
            s.push('\n');
        }
        for a in &self.areas {
            let _ = write!(s, "A\t{}\t{}", a.clase.letra(), a.capa);
            for v in [
                a.area,
                a.perimetro,
                a.caja[0],
                a.caja[1],
                a.caja[2],
                a.caja[3],
            ] {
                s.push('\t');
                num(v, &mut s);
            }
            s.push('\n');
        }
        if let Some(c) = self.caja {
            s.push('X');
            for v in c {
                s.push('\t');
                num(v, &mut s);
            }
            s.push('\n');
        }
        let _ = writeln!(s, "F\t{}\t{}", self.entidades, self.recortado as u8);
        s
    }

    /// **Lee un PXINFO 1** (el de [`InfoPlano::a_pxinfo`] o el de Android).
    /// `None` si no lo es; las lineas que no se entienden se saltan (una
    /// version futura puede traer registros nuevos).
    pub fn de_pxinfo(t: &str) -> Option<InfoPlano> {
        let mut lineas = t.lines();
        if lineas.next()?.trim_end() != "PXINFO\t1" {
            return None;
        }
        let mut info = InfoPlano::default();
        let f = |c: Option<&str>| c.and_then(|v| v.parse::<f64>().ok());
        for l in lineas {
            let c: Vec<String> = l.split('\t').map(desesc).collect();
            let campo = |i: usize| c.get(i).map(String::as_str);
            let fv = |i: usize| f(campo(i));
            let u = |i: usize| campo(i).and_then(|v| v.parse::<u32>().ok());
            let b = |i: usize| campo(i) == Some("1");
            match campo(0) {
                Some("U") => {
                    info.insunits = campo(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                    info.version = campo(2).unwrap_or("").to_string();
                    info.espacio = if campo(3) == Some("papel") {
                        Espacio::Papel
                    } else {
                        Espacio::Modelo
                    };
                }
                Some("L") => info.capas.push(CapaInfo {
                    nombre: campo(1).unwrap_or("").to_string(),
                    encendida: b(2),
                    congelada: b(3),
                    bloqueada: b(4),
                    color: campo(5).and_then(|v| v.parse::<u8>().ok()),
                }),
                Some("N") => {
                    if let (Some(capa), Some(tipo), Some(cuantas)) = (u(1), campo(2), u(3)) {
                        info.cuentas.push(Cuenta {
                            capa,
                            tipo: tipo.to_string(),
                            cuantas: cuantas as usize,
                        });
                    }
                }
                Some("B") => {
                    let (Some(capa), Some(x), Some(y)) = (u(2), fv(3), fv(4)) else {
                        continue;
                    };
                    info.bloques.push(BloquePuesto {
                        bloque: campo(1).unwrap_or("").to_string(),
                        capa,
                        x,
                        y,
                        giro: fv(5).unwrap_or(0.0),
                        escala: [fv(6).unwrap_or(1.0), fv(7).unwrap_or(1.0)],
                        profundidad: u(8).unwrap_or(0),
                        copias: u(9).unwrap_or(1) as usize,
                        xref: b(10),
                    });
                }
                Some("T") => {
                    let (Some(clase), Some(capa), Some(x), Some(y)) =
                        (campo(1).and_then(ClaseTexto::de_letra), u(2), fv(3), fv(4))
                    else {
                        continue;
                    };
                    info.textos.push(TextoInfo {
                        clase,
                        capa,
                        x,
                        y,
                        alto: fv(5).unwrap_or(0.0),
                        bloque: campo(6).filter(|b| !b.is_empty()).map(str::to_string),
                        texto: campo(7).unwrap_or("").to_string(),
                    });
                }
                Some("D") => {
                    let (Some(capa), Some(x), Some(y)) = (u(1), fv(2), fv(3)) else {
                        continue;
                    };
                    info.cotas.push(CotaInfo {
                        capa,
                        x,
                        y,
                        tipo: campo(4).and_then(|v| v.parse().ok()).unwrap_or(0),
                        medida: fv(5),
                        texto: campo(6).unwrap_or("").to_string(),
                    });
                }
                Some("A") => {
                    let (Some(clase), Some(capa)) = (campo(1).and_then(ClaseArea::de_letra), u(2))
                    else {
                        continue;
                    };
                    let (Some(area), Some(perimetro)) = (fv(3), fv(4)) else {
                        continue;
                    };
                    info.areas.push(AreaInfo {
                        clase,
                        capa,
                        area,
                        perimetro,
                        caja: [
                            fv(5).unwrap_or(0.0),
                            fv(6).unwrap_or(0.0),
                            fv(7).unwrap_or(0.0),
                            fv(8).unwrap_or(0.0),
                        ],
                    });
                }
                Some("X") => {
                    if let (Some(a), Some(b), Some(c), Some(d)) = (fv(1), fv(2), fv(3), fv(4)) {
                        info.caja = Some([a, b, c, d]);
                    }
                }
                Some("F") => {
                    info.entidades = u(1).unwrap_or(0) as usize;
                    info.recortado = b(2);
                }
                _ => {}
            }
        }
        Some(info)
    }
}

// ------------------------------------------------------------- utilidades

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
}

fn desesc(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Un numero corto: sin decimales de mas (el plano no es mas preciso que esto).
fn num(v: f64, out: &mut String) {
    if !v.is_finite() {
        out.push('0');
        return;
    }
    let r = (v * 1e6).round() / 1e6;
    // Sin «-0».
    let r = if r == 0.0 { 0.0 } else { r };
    let _ = write!(out, "{r}");
}

/// Redondeado como en el PXINFO: lo de las listas es lo mismo escrito que
/// leido.
fn red(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 { 0.0 } else { r }
}

/// **Los codigos de un TEXT** (`%%d`, `%%c`, `%%p`, `%%u`...) como se leen.
pub fn texto_limpio(t: &str) -> String {
    let t = lector_cad::texto::escapes_unicode(t);
    let mut s = String::with_capacity(t.len());
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if c == '%' && it.peek() == Some(&'%') {
            it.next();
            match it.next() {
                Some('d' | 'D') => s.push('°'),
                Some('c' | 'C') => s.push('Ø'),
                Some('p' | 'P') => s.push('±'),
                Some('%') => s.push('%'),
                Some('u' | 'U' | 'o' | 'O' | 'k' | 'K') => {}
                Some(d) if d.is_ascii_digit() => {
                    // %%nnn: el caracter por su codigo.
                    let mut n = d.to_digit(10).unwrap_or(0);
                    for _ in 0..2 {
                        if let Some(x) = it.peek().and_then(|c| c.to_digit(10)) {
                            n = n * 10 + x;
                            it.next();
                        }
                    }
                    if let Some(ch) = char::from_u32(n) {
                        s.push(ch);
                    }
                }
                Some(o) => {
                    s.push_str("%%");
                    s.push(o);
                }
                None => s.push_str("%%"),
            }
        } else {
            s.push(c);
        }
    }
    s.trim().to_string()
}

/// Un MTEXT sin formato, sus parrafos separados por « / ».
pub fn mtext_limpio(t: &str) -> String {
    lector_cad::mtext::lineas(t)
        .iter()
        .map(|l| texto_limpio(l))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Area con signo (antihoraria positiva) y largo de una polilinea con sus
/// bultos, exactos (el segmento circular de cada arco, no su troceado).
pub fn area_y_largo(v: &[([f64; 2], f64)], cerrada: bool) -> (f64, f64) {
    let n = v.len();
    if n < 2 {
        return (0.0, 0.0);
    }
    let tramos = if cerrada { n } else { n - 1 };
    let (mut a, mut l) = (0.0, 0.0);
    for i in 0..tramos {
        let (p, b) = v[i];
        let q = v[(i + 1) % n].0;
        a += p[0] * q[1] - q[0] * p[1];
        let c = (q[0] - p[0]).hypot(q[1] - p[1]);
        if b.abs() < 1e-12 || c == 0.0 {
            l += c;
            continue;
        }
        // El arco barre 4·atan(b); el segmento circular entre cuerda y
        // arco, con el signo del bulto.
        let th = 4.0 * b.atan();
        let r = c / (2.0 * (th / 2.0).sin()).abs();
        l += r * th.abs();
        a += 2.0 * (r * r / 2.0 * (th.abs() - th.abs().sin())) * th.signum();
    }
    (a / 2.0, l)
}

fn shoelace(p: &[[f64; 2]]) -> (f64, f64) {
    let n = p.len();
    let (mut a, mut l) = (0.0, 0.0);
    for i in 0..n {
        let (x, y) = (p[i], p[(i + 1) % n]);
        a += x[0] * y[1] - y[0] * x[1];
        l += (y[0] - x[0]).hypot(y[1] - x[1]);
    }
    (a / 2.0, l)
}

fn dentro(p: [f64; 2], anillo: &[[f64; 2]]) -> bool {
    let mut d = false;
    let n = anillo.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (anillo[i], anillo[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            d = !d;
        }
        j = i;
    }
    d
}

/// **El area de un sombreado** con sus islas (los contornos dentro de un
/// numero impar de otros restan) y su perimetro (el de todos).
pub fn area_de_anillos(anillos: &[Vec<[f64; 2]>]) -> (f64, f64) {
    let medidos: Vec<(f64, f64)> = anillos.iter().map(|a| shoelace(a)).collect();
    let mut total = 0.0;
    let mut largo = 0.0;
    for (i, a) in anillos.iter().enumerate() {
        let (s, l) = medidos[i];
        largo += l;
        let Some(&p) = a.first() else { continue };
        let por_fuera = anillos
            .iter()
            .enumerate()
            .filter(|(k, o)| *k != i && medidos[*k].0.abs() > s.abs() && dentro(p, o))
            .count();
        total += if por_fuera % 2 == 0 {
            s.abs()
        } else {
            -s.abs()
        };
    }
    (total.max(0.0), largo)
}

/// Lo que agranda una matriz en areas (el determinante en el plano).
fn det(m: &Afin) -> f64 {
    (m.m[0][0] * m.m[1][1] - m.m[0][1] * m.m[1][0]).abs()
}

// --------------------------------------------------------------- recorrer

struct Ctx {
    m: Afin,
    capa: Option<u32>,
    bloque: Option<usize>,
    profundidad: u32,
}

/// Lo recogido al recorrer el plano.
struct Consulta<'d> {
    doc: &'d Dibujo,
    bloques: Bloques<'d>,
    capa_cero: Option<u32>,
    abiertos: Vec<usize>,
    copias_minsert: usize,
    cuentas: HashMap<(u32, &'d str), usize>,
    info: InfoPlano,
    caja: [f64; 4],
}

impl<'d> Consulta<'d> {
    fn nueva(doc: &'d Dibujo) -> Self {
        Consulta {
            doc,
            bloques: Bloques::nuevo(doc),
            capa_cero: doc
                .capas
                .iter()
                .position(|c| c.nombre == "0")
                .map(|i| i as u32),
            abiertos: Vec::new(),
            copias_minsert: 0,
            cuentas: HashMap::new(),
            info: InfoPlano::default(),
            caja: [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        }
    }

    /// La capa que vale para una entidad: la suya, o la del INSERT si esta
    /// en la «0» (o en una que no existe).
    fn capa_efectiva(&self, propia: u32, del_bloque: Option<u32>) -> u32 {
        match del_bloque {
            Some(c)
                if Some(propia) == self.capa_cero
                    || self.doc.capas.get(propia as usize).is_none() =>
            {
                c
            }
            _ => propia,
        }
    }

    fn sumar(&mut self, p: [f64; 2]) {
        if p[0].is_finite() && p[1].is_finite() && p[0].abs() < 1e15 && p[1].abs() < 1e15 {
            self.caja[0] = self.caja[0].min(p[0]);
            self.caja[1] = self.caja[1].min(p[1]);
            self.caja[2] = self.caja[2].max(p[0]);
            self.caja[3] = self.caja[3].max(p[1]);
        }
    }

    /// Si cabe otro en una lista de `n`; si no, se apunta que se recorto.
    fn cabe(&mut self, n: usize) -> bool {
        if n >= TOPE {
            self.info.recortado = true;
            return false;
        }
        true
    }

    /// Recorre el espacio modelo (o el papel, si el modelo no tiene nada).
    fn recorrer(&mut self) -> Espacio {
        let doc = self.doc;
        let modelo = doc.modelo();
        let (espacio, cual): (&'d [Entidad], Espacio) =
            if modelo.iter().any(|e| !matches!(e.forma, Forma::Ventana(_))) {
                (modelo, Espacio::Modelo)
            } else {
                (
                    doc.bloque("*Paper_Space")
                        .map_or(&[], |b| b.entidades.as_slice()),
                    Espacio::Papel,
                )
            };
        let raiz = Ctx {
            m: Afin::IDENTIDAD,
            capa: None,
            bloque: None,
            profundidad: 0,
        };
        for e in espacio {
            self.entidad(e, &raiz);
        }
        cual
    }

    fn terminar(mut self, espacio: Espacio) -> InfoPlano {
        let d = self.doc;
        let mut info = std::mem::take(&mut self.info);
        info.insunits = d.cabecera.insunits;
        info.version = d.version.nombre().to_string();
        info.espacio = espacio;
        info.capas = d
            .capas
            .iter()
            .map(|c| CapaInfo {
                nombre: c.nombre.clone(),
                encendida: c.encendida,
                congelada: c.congelada,
                bloqueada: c.bloqueada,
                color: match c.color {
                    lector_cad::Color::Indice(i) => Some(i),
                    _ => None,
                },
            })
            .collect();
        let mut cuentas: Vec<Cuenta> = self
            .cuentas
            .iter()
            .map(|(&(capa, tipo), &cuantas)| Cuenta {
                capa,
                tipo: tipo.to_string(),
                cuantas,
            })
            .collect();
        cuentas.sort_by(|a, b| a.capa.cmp(&b.capa).then_with(|| a.tipo.cmp(&b.tipo)));
        info.cuentas = cuentas;
        info.caja = (self.caja[0] <= self.caja[2]).then(|| self.caja.map(red));
        info
    }

    fn texto(&mut self, clase: ClaseTexto, capa: u32, p: [f64; 2], alto: f64, cx: &Ctx, t: String) {
        if t.is_empty() || !self.cabe(self.info.textos.len()) {
            return;
        }
        self.sumar(p);
        let bloque = cx
            .bloque
            .and_then(|b| self.doc.bloques.get(b))
            .map(|b| b.nombre.clone());
        self.info.textos.push(TextoInfo {
            clase,
            capa,
            x: red(p[0]),
            y: red(p[1]),
            alto: red(alto),
            bloque,
            texto: t,
        });
    }

    fn area(&mut self, clase: ClaseArea, capa: u32, area: f64, largo: f64, pts: &[[f64; 2]]) {
        if !(area > 0.0) || !area.is_finite() || pts.is_empty() || !self.cabe(self.info.areas.len())
        {
            return;
        }
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in pts {
            c = [
                c[0].min(p[0]),
                c[1].min(p[1]),
                c[2].max(p[0]),
                c[3].max(p[1]),
            ];
        }
        self.info.areas.push(AreaInfo {
            clase,
            capa,
            area: red(area),
            perimetro: red(largo),
            caja: c.map(red),
        });
    }

    fn entidad(&mut self, e: &'d Entidad, cx: &Ctx) {
        let capa = self.capa_efectiva(e.capa, cx.capa);
        self.info.entidades += 1;
        *self.cuentas.entry((capa, e.tipo())).or_default() += 1;
        let m = &cx.m;
        match &e.forma {
            Forma::Linea { a, b } => {
                self.sumar(m.p3(a));
                self.sumar(m.p3(b));
            }
            Forma::Punto { p, .. } => self.sumar(m.p3(p)),
            Forma::Circulo {
                centro,
                radio,
                normal,
            } => {
                let t = m.por(&ocs(normal));
                let c = t.p3(centro);
                let k = det(&t).sqrt();
                self.sumar([c[0] - radio * k, c[1] - radio * k]);
                self.sumar([c[0] + radio * k, c[1] + radio * k]);
                let pts: Vec<[f64; 2]> = teselar::circulo([centro[0], centro[1]], *radio)
                    .iter()
                    .map(|p| t.punto(p[0], p[1], centro[2]))
                    .collect();
                self.area(
                    ClaseArea::Circulo,
                    capa,
                    std::f64::consts::PI * radio * radio * det(&t),
                    std::f64::consts::TAU * radio * k,
                    &pts,
                );
            }
            Forma::Arco {
                centro,
                radio,
                normal,
                ..
            } => {
                let c = m.por(&ocs(normal)).p3(centro);
                self.sumar([c[0] - radio, c[1] - radio]);
                self.sumar([c[0] + radio, c[1] + radio]);
            }
            Forma::Elipse(x) => {
                let c = m.p3(&x.centro);
                self.sumar(c);
                let barrido = (x.fin - x.inicio).abs();
                let completa = (barrido - std::f64::consts::TAU).abs() < 1e-6 || barrido < 1e-9;
                if completa {
                    let pts: Vec<[f64; 2]> = teselar::elipse(
                        [x.centro[0], x.centro[1]],
                        [x.eje[0], x.eje[1]],
                        x.razon,
                        0.0,
                        std::f64::consts::TAU,
                    )
                    .iter()
                    .map(|p| m.punto(p[0], p[1], x.centro[2]))
                    .collect();
                    let (a, l) = shoelace(&pts);
                    self.area(ClaseArea::Elipse, capa, a.abs(), l, &pts);
                }
            }
            Forma::Polilinea {
                vertices,
                cerrada,
                elevacion,
                normal,
                tipo,
                ..
            } => {
                let d3 = *tipo == TipoPolilinea::D3;
                let t = if d3 { *m } else { m.por(&ocs(normal)) };
                let z = if d3 { 0.0 } else { *elevacion };
                let v: Vec<([f64; 2], f64)> = vertices
                    .iter()
                    .map(|v| ([v.p[0], v.p[1]], v.bulto))
                    .collect();
                for (p, _) in v.iter().step_by((v.len() / 64).max(1)) {
                    self.sumar(t.punto(p[0], p[1], z));
                }
                // Cerrada, o con el ultimo punto sobre el primero (como la
                // cierra AutoCAD al medir).
                let cierra =
                    *cerrada || (v.len() > 3 && v.first().map(|a| a.0) == v.last().map(|a| a.0));
                if cierra && v.len() >= 3 && v.len() < PUNTOS_MAX {
                    let (a, l) = area_y_largo(&v, true);
                    let k = det(&t);
                    let pts: Vec<[f64; 2]> = polilinea_2d(&v, true)
                        .iter()
                        .map(|p| t.punto(p[0], p[1], z))
                        .collect();
                    self.area(ClaseArea::Polilinea, capa, a.abs() * k, l * k.sqrt(), &pts);
                }
            }
            Forma::Spline(s) => {
                if let Some(p) = s.control.first() {
                    self.sumar(m.p3(p));
                }
            }
            Forma::Texto(t) => {
                let donde = t
                    .alineado
                    .filter(|_| t.alin_h != 0 || t.alin_v != 0)
                    .unwrap_or(t.pos);
                let p = m.por(&ocs(&t.normal)).p3(&donde);
                let alto = t.alto * m.escala_media();
                self.texto(ClaseTexto::Texto, capa, p, alto, cx, texto_limpio(&t.texto));
            }
            Forma::TextoM(t) => {
                let alto = t.alto * m.escala_media();
                let p = m.p3(&t.pos);
                self.texto(
                    ClaseTexto::TextoM,
                    capa,
                    p,
                    alto,
                    cx,
                    mtext_limpio(&t.texto),
                );
            }
            Forma::Atributo(a) | Forma::DefAtributo(a) => {
                // Las definiciones (ATTDEF) solo si son constantes: las
                // demas son la plantilla.
                if matches!(e.forma, Forma::DefAtributo(_)) && !a.constante {
                    return;
                }
                let valor = a
                    .mtext
                    .as_ref()
                    .map(|t| mtext_limpio(&t.texto))
                    .unwrap_or_else(|| texto_limpio(&a.texto.texto));
                let t = &a.texto;
                let p = m.por(&ocs(&t.normal)).p3(&t.alineado.unwrap_or(t.pos));
                let alto = t.alto * m.escala_media();
                let valor = format!("{}={}", a.etiqueta, valor);
                self.texto(ClaseTexto::Atributo, capa, p, alto, cx, valor);
            }
            Forma::Insercion(_) => self.insertar(e, capa, cx),
            Forma::Cota(c) => {
                let p = m.p3(&c.def);
                self.sumar(p);
                if self.cabe(self.info.cotas.len()) {
                    // Donde se lee: el medio del texto (OCS de la cota) si
                    // viene; si no, el punto de definicion.
                    let q = m.por(&ocs(&c.normal)).p3(&c.medio_texto);
                    let donde = if q[0].is_finite() && c.medio_texto != [0.0; 3] {
                        q
                    } else {
                        p
                    };
                    // La medida del fichero esta en unidades del bloque: con
                    // la escala del INSERT que la contiene (no las angulares).
                    let medida = c.medida.filter(|v| v.is_finite()).map(|v| {
                        red(if c.tipo == 2 || c.tipo == 5 {
                            v
                        } else {
                            v * m.escala_media()
                        })
                    });
                    self.info.cotas.push(CotaInfo {
                        capa,
                        x: red(donde[0]),
                        y: red(donde[1]),
                        tipo: c.tipo,
                        medida,
                        texto: mtext_limpio(&c.texto),
                    });
                }
            }
            Forma::Sombreado(h) => self.sombreado(h, capa, m),
            Forma::LiderM(l) => {
                if let Some(t) = &l.texto {
                    let alto = l.alto_texto * m.escala_media();
                    let p = m.p3(&l.pos_texto);
                    self.texto(ClaseTexto::Lider, capa, p, alto, cx, mtext_limpio(t));
                }
            }
            _ => {}
        }
    }

    fn sombreado(&mut self, h: &Sombreado, capa: u32, m: &Afin) {
        let t = m.por(&ocs(&h.normal));
        let anillos: Vec<Vec<[f64; 2]>> = anillos_de(h)
            .into_iter()
            .filter(|a| a.len() < PUNTOS_MAX)
            .map(|a| a.iter().map(|p| t.punto(p[0], p[1], h.elevacion)).collect())
            .collect();
        if anillos.is_empty() {
            return;
        }
        for a in &anillos {
            if let Some(p) = a.first() {
                self.sumar(*p);
            }
        }
        let (area, largo) = area_de_anillos(&anillos);
        let todos: Vec<[f64; 2]> = anillos.concat();
        self.area(ClaseArea::Sombreado, capa, area, largo, &todos);
    }

    fn insertar(&mut self, ins: &'d Entidad, capa: u32, cx: &Ctx) {
        let Forma::Insercion(fv) = &ins.forma else {
            return;
        };
        let i = &**fv;
        for a in &i.atributos {
            if !a.invisible {
                self.entidad(a, cx);
            }
        }
        let indice = self.bloques.get(&i.bloque);
        let (filas, cols) = (i.filas.max(1) as usize, i.columnas.max(1) as usize);
        let copias = filas * cols;
        let p = cx.m.por(&ocs(&i.normal)).p3(&i.pos);
        self.sumar(p);
        let xref = indice
            .and_then(|k| self.doc.bloques.get(k))
            .is_some_and(|b| b.es_xref);
        if self.cabe(self.info.bloques.len()) {
            self.info.bloques.push(BloquePuesto {
                bloque: i.bloque.clone(),
                capa,
                x: red(p[0]),
                y: red(p[1]),
                giro: red(i.giro),
                escala: [red(i.escala[0]), red(i.escala[1])],
                profundidad: cx.profundidad,
                copias,
                xref,
            });
        }
        let Some(indice) = indice else {
            return;
        };
        if cx.profundidad >= PROFUNDIDAD_MAX || self.abiertos.contains(&indice) {
            return;
        }
        let base = self.doc.bloques[indice].base;
        let mut copias = copias;
        if copias > 1 {
            self.copias_minsert += copias;
            if self.copias_minsert > MINSERT_MAX {
                copias = 1;
            }
        }
        let comun =
            cx.m.por(&ocs(&i.normal))
                .por(&Afin::traslacion(i.pos[0], i.pos[1], i.pos[2]))
                .por(&Afin::giro_z(i.giro));
        let escala = Afin::escala(i.escala[0], i.escala[1], i.escala[2])
            .por(&Afin::traslacion(-base[0], -base[1], -base[2]));
        self.abiertos.push(indice);
        for k in 0..copias {
            let (f, c) = (k / cols, k % cols);
            let m = comun
                .por(&Afin::traslacion(
                    c as f64 * i.esp_columnas,
                    f as f64 * i.esp_filas,
                    0.0,
                ))
                .por(&escala);
            let hijo = Ctx {
                m,
                capa: Some(capa),
                bloque: Some(indice),
                profundidad: cx.profundidad + 1,
            };
            let doc = self.doc;
            for e in &doc.bloques[indice].entidades {
                self.entidad(e, &hijo);
            }
        }
        self.abiertos.pop();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use lector_cad::modelo::{Atributo, Cota, Insercion, Texto, TextoM, Vertice, Vertices};
    use lector_cad::{Bloque, Capa};

    fn plano(entidades: Vec<Entidad>, bloques: Vec<Bloque>) -> Dibujo {
        let mut d = Dibujo::default();
        d.capas.push(Capa::cero());
        d.capas.push(Capa {
            nombre: "Muros".into(),
            ..Capa::cero()
        });
        d.capas.push(Capa {
            nombre: "Apagada".into(),
            encendida: false,
            ..Capa::cero()
        });
        d.bloques.push(Bloque {
            nombre: "*Model_Space".into(),
            entidades,
            ..Default::default()
        });
        d.bloques.extend(bloques);
        d.cabecera.insunits = 6;
        d
    }

    fn en_capa(capa: u32, f: Forma) -> Entidad {
        let mut e = Entidad::nueva(f);
        e.capa = capa;
        e
    }

    fn rectangulo(x0: f64, y0: f64, x1: f64, y1: f64) -> Forma {
        let mut v = Vertices::new();
        for p in [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] {
            v.push(Vertice {
                p: [p[0], p[1], 0.0],
                ..Default::default()
            });
        }
        Forma::Polilinea {
            tipo: TipoPolilinea::Ligera,
            vertices: v,
            cerrada: true,
            elevacion: 0.0,
            ancho_constante: 0.0,
            normal: [0.0, 0.0, 1.0],
        }
    }

    fn con_puertas() -> Dibujo {
        let puerta = Bloque {
            nombre: "PUERTA".into(),
            entidades: vec![
                Entidad::nueva(Forma::Linea {
                    a: [0.0; 3],
                    b: [0.9, 0.0, 0.0],
                }),
                Entidad::nueva(Forma::Texto(Box::new(Texto {
                    texto: "P-1".into(),
                    pos: [0.1, 0.1, 0.0],
                    alto: 0.1,
                    normal: [0.0, 0.0, 1.0],
                    ..Default::default()
                }))),
            ],
            ..Default::default()
        };
        let insertar = |x: f64, etiqueta: &str| {
            let at = en_capa(
                0,
                Forma::Atributo(Box::new(Atributo {
                    etiqueta: "CODIGO".into(),
                    texto: Texto {
                        texto: etiqueta.into(),
                        pos: [x, 0.0, 0.0],
                        alto: 0.2,
                        normal: [0.0, 0.0, 1.0],
                        ..Default::default()
                    },
                    ..Default::default()
                })),
            );
            en_capa(
                1,
                Forma::Insercion(Box::new(Insercion {
                    bloque: "puerta".into(),
                    pos: [x, 5.0, 0.0],
                    escala: [2.0, 2.0, 1.0],
                    normal: [0.0, 0.0, 1.0],
                    atributos: vec![at],
                    ..Default::default()
                })),
            )
        };
        plano(
            vec![
                insertar(0.0, "C-12"),
                insertar(10.0, "C-13"),
                en_capa(1, rectangulo(0.0, 0.0, 4.0, 2.5)),
                en_capa(
                    2,
                    Forma::TextoM(Box::new(TextoM {
                        texto: "COCINA\\P12,5 m²".into(),
                        pos: [1.0, 1.0, 0.0],
                        alto: 0.25,
                        normal: [0.0, 0.0, 1.0],
                        ..Default::default()
                    })),
                ),
                en_capa(
                    0,
                    Forma::Cota(Box::new(Cota {
                        tipo: 0,
                        texto: String::new(),
                        medida: Some(4.0),
                        def: [4.0, -1.0, 0.0],
                        normal: [0.0, 0.0, 1.0],
                        ..Default::default()
                    })),
                ),
                en_capa(
                    0,
                    Forma::Circulo {
                        centro: [20.0, 20.0, 0.0],
                        radio: 1.0,
                        normal: [0.0, 0.0, 1.0],
                    },
                ),
            ],
            vec![puerta],
        )
    }

    #[test]
    fn el_area_con_bultos_es_exacta() {
        // Un semicirculo de radio 1 sobre su diametro: π/2, y de largo 2 + π.
        let (a, l) = area_y_largo(&[([-1.0, 0.0], 0.0), ([1.0, 0.0], 1.0)], true);
        assert!((a - std::f64::consts::FRAC_PI_2).abs() < 1e-9, "{a}");
        assert!((l - (2.0 + std::f64::consts::PI)).abs() < 1e-9, "{l}");
        // Un cuadrado de 2 × 2 en sentido horario: -4 con signo.
        let cuadrado = [
            ([0.0, 0.0], 0.0),
            ([0.0, 2.0], 0.0),
            ([2.0, 2.0], 0.0),
            ([2.0, 0.0], 0.0),
        ];
        let (a, _) = area_y_largo(&cuadrado, true);
        assert!((a + 4.0).abs() < 1e-12);
    }

    #[test]
    fn el_sombreado_con_isla_resta_la_isla() {
        let fuera = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let isla = vec![[2.0, 2.0], [4.0, 2.0], [4.0, 4.0], [2.0, 4.0]];
        let (a, l) = area_de_anillos(&[fuera.clone(), isla]);
        assert!((a - 96.0).abs() < 1e-9);
        assert!((l - 48.0).abs() < 1e-9);
        // Dos contornos sueltos se suman.
        let otro = vec![[20.0, 0.0], [21.0, 0.0], [21.0, 1.0], [20.0, 1.0]];
        assert!((area_de_anillos(&[fuera, otro]).0 - 101.0).abs() < 1e-9);
    }

    #[test]
    fn los_codigos_del_texto_se_leen() {
        assert_eq!(
            texto_limpio("90%%d %%c12 %%p0.5 %%uSub"),
            "90° Ø12 ±0.5 Sub"
        );
        assert_eq!(
            mtext_limpio("{\\fArial|b1;Sala}\\Pcomedor"),
            "Sala / comedor"
        );
    }

    #[test]
    fn se_cuentan_bloques_textos_cotas_y_areas_de_dentro_de_los_bloques() {
        let info = info_del_dibujo(&con_puertas());
        // Lo mismo que el PXINFO de Android (`consulta.rs`, 00f39a34).
        let t = info.a_pxinfo();
        assert!(t.starts_with("PXINFO\t1\nU\t6\t"), "{t}");
        assert!(t.contains("L\tApagada\t0\t0\t0\t7\n"), "{t}");
        assert_eq!(
            t.lines()
                .filter(|l| l.starts_with("B\tpuerta\t1\t"))
                .count(),
            2,
            "{t}"
        );
        assert!(t.contains("T\tA\t0\t0\t0\t0.2\t\tCODIGO=C-12\n"), "{t}");
        // El texto de dentro del bloque, en su sitio del mundo (escala 2) y
        // con el bloque que lo tiene; en la capa del INSERT.
        assert!(t.contains("T\tT\t1\t10.2\t5.2\t0.2\tPUERTA\tP-1\n"), "{t}");
        assert!(
            t.contains("T\tM\t2\t1\t1\t0.25\t\tCOCINA / 12,5 m²\n"),
            "{t}"
        );
        assert!(t.contains("D\t0\t4\t-1\t0\t4\t\n"), "{t}");
        assert!(t.contains("A\tP\t1\t10\t13\t0\t0\t4\t2.5\n"), "{t}");
        assert!(
            t.lines()
                .any(|l| l.starts_with("A\tC\t0\t3.141593\t6.283185\t")),
            "{t}"
        );
        assert!(
            t.contains("N\t1\tINSERT\t2\n") && t.contains("N\t1\tLINE\t2\n"),
            "{t}"
        );
        assert!(t.trim_end().ends_with("F\t12\t0"), "{t}");
        // Lo tipado.
        assert_eq!(info.metros_por_unidad(), Some(1.0));
        assert_eq!(info.bloques_por_nombre(), vec![("puerta".to_string(), 2)]);
        assert_eq!(info.nombre_de_capa(1), "Muros");
        let por_tipo = info.cuentas_por_tipo();
        assert!(
            por_tipo.contains(&("INSERT".to_string(), 2)),
            "{por_tipo:?}"
        );
        assert!(!info.recortado);
    }

    #[test]
    fn el_pxinfo_se_lee_igual_que_se_escribe() {
        let info = info_del_dibujo(&con_puertas());
        let t = info.a_pxinfo();
        let leido = InfoPlano::de_pxinfo(&t).unwrap();
        assert_eq!(leido, info);
        assert_eq!(leido.a_pxinfo(), t);
        // Los escapes van y vuelven.
        let mut raro = info.clone();
        raro.textos[0].texto = "a\tb\\c\nd".into();
        assert_eq!(InfoPlano::de_pxinfo(&raro.a_pxinfo()).unwrap(), raro);
        // Caso negativo: lo que no es un PXINFO no se lee.
        assert!(InfoPlano::de_pxinfo("PXCAD\t1\n").is_none());
        assert!(InfoPlano::de_pxinfo("").is_none());
    }

    #[test]
    fn la_zona_se_queda_con_lo_de_dentro() {
        let info = info_del_dibujo(&con_puertas());
        // Alrededor de la segunda puerta (en 10,5): su INSERT, su texto P-1
        // y nada de la cocina ni del circulo.
        let z = info.en_zona([12.0, 7.0, 9.0, 4.0]);
        assert_eq!(z.bloques.len(), 1);
        assert_eq!(z.bloques[0].x, 10.0);
        assert!(z.textos.iter().any(|t| t.texto == "P-1"));
        assert!(!z.textos.iter().any(|t| t.texto.starts_with("COCINA")));
        assert!(z.areas.is_empty() && z.cotas.is_empty());
        assert_eq!(z.capas, info.capas);
        // Una zona que toca la caja del rectangulo se queda con su area.
        let z = info.en_zona([3.0, 2.0, 5.0, 3.0]);
        assert_eq!(z.areas.len(), 1);
        assert_eq!(z.areas[0].clase, ClaseArea::Polilinea);
        // Caso negativo: lejos de todo, nada.
        let z = info.en_zona([100.0, 100.0, 101.0, 101.0]);
        assert_eq!(z.entidades, 0);
    }

    #[test]
    fn el_dxf_de_muestra_se_consulta() {
        let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/muestras/planta-2000.dxf");
        let info = info_del_fichero(&ruta).unwrap();
        assert!(info.entidades > 0 && info.caja.is_some(), "{info:?}");
        assert!(!info.capas.is_empty());
        let t = info.a_pxinfo();
        assert!(t.contains("\nX\t") && t.contains("\nF\t"), "{t}");
        assert_eq!(InfoPlano::de_pxinfo(&t).unwrap(), info);
    }

    #[test]
    fn un_fichero_que_no_es_un_plano_da_error() {
        let d = std::env::temp_dir().join(format!("pindesk-info-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("no.dwg"), b"no es un plano").unwrap();
        assert!(info_del_fichero(&d.join("no.dwg")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
