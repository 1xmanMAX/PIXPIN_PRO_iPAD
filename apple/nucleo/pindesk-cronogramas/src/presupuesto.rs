//! **Los presupuestos de obra en BC3** (FIEBDC-3): puerto de
//! `motor/Presupuesto.kt` de Android (v0.181.0, y v0.183.0 para la norma
//! FIEBDC-3/2024). Es el formato de intercambio que exportan Presto,
//! Arquimedes (CYPE), TCQ, Delphin y casi todos los programas de costos y
//! presupuestos. Se lee el arbol (titulo → capitulos → partidas → sus
//! recursos), con unidad, metrado, precio unitario y parcial, sus mediciones
//! (largo × ancho × alto, subtotales y formulas) y los textos largos.
//!
//! Los registros que se usan: `~V` (cabecera, juego de caracteres,
//! certificacion y su numero), `~C` (conceptos: codigo, unidad, resumen,
//! precio, tipo), `~D` y `~Y` (descomposicion: hijo\factor\rendimiento y,
//! en el campo 3, sus porcentajes), `~M` y `~N` (mediciones) y `~T`
//! (textos). Los campos van con `|` y los subcampos con `\`. El codigo raiz
//! acaba en `##` y los capitulos en `#`.
//!
//! Lo de la norma FIEBDC-3/2024 (`docs/formatos-de-obra.md` de Android):
//!
//! - Un codigo con y sin `#`/`##` es el mismo concepto: el `#` solo es
//!   obligatorio en `~C`.
//! - `~D` trae el campo 2 (`hijo\factor\rendimiento\`) por compatibilidad y
//!   el 3 (`hijo\factor\rendimiento\porcentajes;\`), que se lee primero.
//! - **Porcentajes** (medios auxiliares, costes indirectos): un hijo cuyo
//!   codigo lleva `%` o `&` es un tanto por uno sobre las lineas
//!   *anteriores* que empiezan por lo que va antes del `%` (`%CI`: todas);
//!   si alguna linea lo nombra en sus porcentajes, solo sobre esas.
//! - `~Y` añade lineas a una descomposicion y `~N` a una medicion.
//! - Mediciones: tipo 1 subtotal parcial, 2 subtotal acumulado, 3 formula
//!   en el comentario ([`expresion`]), valida hasta la siguiente; el ultimo
//!   campo es la numeracion que imprime el programa («2.10»).
//! - Un capitulo no lo cambian ni el factor ni el rendimiento.
//! - El precio de la raiz en `~C` viene para comprobar: si no cuadra (mas de
//!   un 0,5 %), la pagina lo avisa ([`Presupuesto::descuadre`]).
//! - Presto 8.8 llena el archivo de bytes nulos; MS-DOS deja un 0x1A al
//!   final; Arquimedes parte las descomposiciones en varias lineas.

use std::collections::{HashMap, HashSet};

use crate::NoSeLee;
use crate::juego::{self, Juego};

/// Un concepto (`~C`).
#[derive(Debug, Clone, PartialEq)]
pub struct Concepto {
    pub codigo: String,
    pub unidad: String,
    pub resumen: String,
    pub precio: Option<f64>,
    pub tipo: String,
}

/// Un hijo de una descomposicion (`~D`). `porcentajes`: los conceptos
/// porcentaje que se aplican a esta linea (campo 3 de `~D`, con `;`).
#[derive(Debug, Clone, PartialEq)]
pub struct Hijo {
    pub codigo: String,
    pub factor: f64,
    pub rendimiento: f64,
    pub porcentajes: Vec<String>,
}

/// El tipo de una linea de medicion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoLinea {
    /// Una linea normal: el producto de lo que traiga.
    Normal,
    /// Tipo 1: la suma desde el subtotal anterior.
    Subtotal,
    /// Tipo 2: la suma desde el principio.
    SubtotalAcumulado,
    /// Tipo 3: el comentario es una formula, valida hasta la siguiente.
    Formula,
}

/// Una linea de medicion: comentario, unidades, largo, ancho, alto y su
/// parcial (el producto de lo que haya, el subtotal o la formula).
#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    pub comentario: String,
    pub unidades: Option<f64>,
    pub largo: Option<f64>,
    pub ancho: Option<f64>,
    pub alto: Option<f64>,
    pub parcial: Option<f64>,
    pub tipo: TipoLinea,
}

/// La medicion de una partida (`~M`). `etiqueta`: el numero que imprime el
/// programa para esa partida o capitulo («2.10», «A-27b»).
#[derive(Debug, Clone, PartialEq)]
pub struct Medicion {
    pub total: Option<f64>,
    pub lineas: Vec<Linea>,
    pub etiqueta: String,
}

/// Un nodo del arbol: un capitulo, una partida o un recurso.
#[derive(Debug, Clone, PartialEq)]
pub struct Nodo {
    pub codigo: String,
    pub resumen: String,
    pub unidad: String,
    pub cantidad: f64,
    pub precio: f64,
    pub es_capitulo: bool,
    pub hijos: Vec<Nodo>,
    pub medicion: Option<Medicion>,
    pub texto: String,
}

impl Nodo {
    /// Cantidad × precio.
    pub fn importe(&self) -> f64 {
        self.cantidad * self.precio
    }
}

/// Un presupuesto leido. `certificacion`: el BC3 es una **certificacion**
/// (valorizacion: el avance medido), no el presupuesto (`~V`, tipo 3), y
/// `numero_certificacion` su numero.
#[derive(Debug, Clone, PartialEq)]
pub struct Presupuesto {
    pub titulo: String,
    pub programa: String,
    pub raiz: Nodo,
    pub partidas: usize,
    pub certificacion: bool,
    pub numero_certificacion: String,
    /// El total que trae escrito el archivo (el precio de la raiz en `~C`),
    /// para comprobar el calculado.
    pub total_del_archivo: Option<f64>,
}

impl Presupuesto {
    /// Si lo calculado no cuadra con lo que dice el archivo (mas de un
    /// 0,5 %): la norma pide avisar.
    pub fn descuadre(&self) -> bool {
        self.total_del_archivo
            .is_some_and(|t| t > 0.0 && (self.raiz.importe() - t).abs() > t * 0.005)
    }
}

/// Un numero de BC3: con punto o con coma decimal.
fn n(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    if s.is_empty() {
        return None;
    }
    s.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn antes_de_barra(s: &str) -> &str {
    s.split('\\').next().unwrap_or("")
}

/// El codigo sin las marcas de raiz (`##`) y capitulo (`#`): la norma dice
/// que con y sin ellas es el mismo concepto.
fn limpio(c: &str) -> String {
    c.trim().trim_end_matches('#').to_string()
}

/// Si el codigo es de un concepto porcentaje (`%` no acumulable, `&`
/// acumulable): lo que va antes, su mascara.
fn mascara(c: &str) -> Option<&str> {
    c.find(['%', '&']).map(|i| &c[..i])
}

/// **El juego de caracteres que dice la cabecera `~V`**: ANSI es
/// Windows-1252; 850 y 437, los de MS-DOS. Vacio o «850»: el 850, el de la
/// norma. Los bytes nulos (Presto 8.8) no cuentan.
pub fn juego(bytes: &[u8]) -> Juego {
    let cab: String = juego::latin1(&bytes[..bytes.len().min(4000)])
        .chars()
        .filter(|&c| c != '\0')
        .collect();
    let v: Vec<&str> = cab
        .split(['\n', '\r'])
        .find(|l| l.trim_start().starts_with("~V"))
        .map(|l| l.split('|').collect())
        .unwrap_or_default();
    match v.get(5).map(|s| s.trim().to_ascii_uppercase()).as_deref() {
        Some("ANSI" | "1252" | "WINDOWS-1252") => Juego::Windows1252,
        Some("437") => Juego::Ibm437,
        Some("UTF-8" | "UTF8") => Juego::Utf8,
        _ => Juego::Ibm850,
    }
}

/// Las lineas de una descomposicion: de 3 en 3 subcampos (campo 2) o de 4
/// en 4 con sus porcentajes (campo 3). Los codigos citados con `#` se
/// apuntan como capitulos.
fn lineas_d(campo: &str, con_porcentajes: bool, capitulos: &mut HashSet<String>) -> Vec<Hijo> {
    let partes: Vec<&str> = campo.split('\\').collect();
    let paso = if con_porcentajes { 4 } else { 3 };
    (0..partes.len() / paso)
        .filter_map(|k| {
            let bruto = partes[k * paso].trim();
            let cod = limpio(bruto);
            if cod.is_empty() {
                return None;
            }
            if bruto.ends_with('#') {
                capitulos.insert(cod.clone());
            }
            let porcentajes = if con_porcentajes {
                partes[k * paso + 3]
                    .split(';')
                    .map(limpio)
                    .filter(|p| !p.is_empty())
                    .collect()
            } else {
                Vec::new()
            };
            Some(Hijo {
                codigo: cod,
                factor: n(Some(partes[k * paso + 1])).unwrap_or(1.0),
                rendimiento: n(Some(partes[k * paso + 2])).unwrap_or(1.0),
                porcentajes,
            })
        })
        .collect()
}

/// Las lineas de una medicion, de 6 en 6 subcampos (tipo, comentario,
/// unidades, largo, ancho, alto), con el parcial de cada una: el producto
/// de lo que traiga, el subtotal o la formula.
fn lineas_m(campo: &str) -> Vec<Linea> {
    let datos: Vec<&str> = campo.split('\\').collect();
    let mut formula: Option<String> = None;
    let mut desde_subtotal = 0.0;
    let mut acumulado = 0.0;
    (0..datos.len() / 6)
        .map(|k| {
            let tipo = match datos[k * 6].trim() {
                "1" => TipoLinea::Subtotal,
                "2" => TipoLinea::SubtotalAcumulado,
                "3" => TipoLinea::Formula,
                _ => TipoLinea::Normal,
            };
            let com = datos[k * 6 + 1]
                .split('#')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let u = n(Some(datos[k * 6 + 2]));
            let l = n(Some(datos[k * 6 + 3]));
            let a = n(Some(datos[k * 6 + 4]));
            let h = n(Some(datos[k * 6 + 5]));
            if tipo == TipoLinea::Formula {
                formula = Some(com.clone());
            }
            let parcial = match tipo {
                TipoLinea::Subtotal => Some(std::mem::take(&mut desde_subtotal)),
                TipoLinea::SubtotalAcumulado => Some(acumulado),
                TipoLinea::Normal | TipoLinea::Formula => {
                    let factores: Vec<f64> = [u, l, a, h].into_iter().flatten().collect();
                    let v = match &formula {
                        Some(f) if tipo == TipoLinea::Formula || !factores.is_empty() => {
                            expresion::valor(
                                f,
                                [
                                    u.unwrap_or(0.0),
                                    l.unwrap_or(0.0),
                                    a.unwrap_or(0.0),
                                    h.unwrap_or(0.0),
                                ],
                            )
                        }
                        _ => (!factores.is_empty()).then(|| factores.iter().product()),
                    };
                    if let Some(v) = v {
                        desde_subtotal += v;
                        acumulado += v;
                    }
                    v
                }
            };
            Linea {
                comentario: com,
                unidades: u,
                largo: l,
                ancho: a,
                alto: h,
                parcial,
                tipo,
            }
        })
        .filter(|l| !l.comentario.is_empty() || l.parcial.is_some())
        .collect()
}

/// **Lee un BC3.**
pub fn leer(bytes: &[u8]) -> Result<Presupuesto, NoSeLee> {
    // Presto 8.8 deja bytes nulos por todo el archivo, y MS-DOS el de fin de
    // archivo (0x1A) al final.
    let texto: String = juego::descodificar(bytes, juego(bytes))
        .chars()
        .filter(|&c| c != '\0' && c != '\u{1A}')
        .collect();
    let mut conceptos: HashMap<String, Concepto> = HashMap::new();
    let mut capitulos: HashSet<String> = HashSet::new();
    let mut raiz_cod: Option<String> = None;
    let mut desc: HashMap<String, Vec<Hijo>> = HashMap::new();
    let mut orden_desc: Vec<String> = Vec::new();
    let mut med: HashMap<String, Medicion> = HashMap::new();
    let mut textos: HashMap<String, String> = HashMap::new();
    let mut programa = String::new();
    let mut certificacion = false;
    let mut numero_certificacion = String::new();
    // Un registro empieza en «~» a principio de linea y puede ocupar varias
    // (Arquimedes parte las descomposiciones).
    for reg in registros(&texto) {
        let campos: Vec<String> = reg
            .split('|')
            .map(|c| c.replace('\r', "").replace('\n', " "))
            .collect();
        let c = |i: usize| campos.get(i).map(String::as_str).unwrap_or("");
        let tipo = c(0).trim();
        match tipo {
            "V" => {
                programa = antes_de_barra(c(3)).trim().to_string();
                certificacion = c(7).trim() == "3";
                numero_certificacion = c(8).trim().to_string();
            }
            "C" => {
                // Puede traer varios codigos (sinonimos) separados por «\».
                let codigos: Vec<&str> = c(1)
                    .split('\\')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                let Some(primero) = codigos.first() else {
                    continue;
                };
                let nuevo = Concepto {
                    codigo: limpio(primero),
                    unidad: c(2).trim().to_string(),
                    resumen: c(3).trim().to_string(),
                    precio: n(Some(antes_de_barra(c(4)))),
                    tipo: c(6).trim().to_string(),
                };
                for cod in codigos {
                    let l = limpio(cod);
                    if cod.ends_with("##") {
                        raiz_cod.get_or_insert_with(|| l.clone());
                    } else if cod.ends_with('#') {
                        capitulos.insert(l.clone());
                    }
                    conceptos.insert(l, nuevo.clone());
                }
            }
            // ~D cambia la descomposicion entera; ~Y le añade lineas. La
            // norma pide leer el campo 3 (con los porcentajes) y, si no
            // viene, el 2.
            "D" | "Y" => {
                let padre = limpio(c(1));
                if padre.is_empty() {
                    continue;
                }
                let mut lineas = lineas_d(c(3), true, &mut capitulos);
                if lineas.is_empty() {
                    lineas = lineas_d(c(2), false, &mut capitulos);
                }
                if !desc.contains_key(&padre) {
                    orden_desc.push(padre.clone());
                }
                let d = desc.entry(padre).or_default();
                if tipo == "D" {
                    *d = lineas;
                } else {
                    d.extend(lineas);
                }
            }
            // ~M pone la medicion (padre\hijo); ~N le añade lineas.
            "M" | "N" => {
                let par: Vec<String> = c(1).split('\\').map(limpio).collect();
                let clave = if par.len() >= 2 {
                    format!("{}\\{}", par[0], par[1])
                } else {
                    format!("\\{}", par.first().map(String::as_str).unwrap_or(""))
                };
                let nueva = Medicion {
                    total: n(Some(c(3))),
                    lineas: lineas_m(c(4)),
                    etiqueta: c(5).trim().to_string(),
                };
                let unida = match med.remove(&clave) {
                    Some(mut vieja) if tipo == "N" => {
                        vieja.total = Some(vieja.total.unwrap_or(0.0) + nueva.total.unwrap_or(0.0));
                        vieja.lineas.extend(nueva.lineas);
                        if vieja.etiqueta.is_empty() {
                            vieja.etiqueta = nueva.etiqueta;
                        }
                        vieja
                    }
                    _ => nueva,
                };
                med.insert(clave, unida);
            }
            "T" => {
                textos.insert(limpio(c(1)), c(2).trim().to_string());
            }
            _ => {}
        }
    }
    let raiz = raiz_cod
        .filter(|r| desc.contains_key(r) || conceptos.contains_key(r))
        .or_else(|| {
            orden_desc
                .iter()
                .find(|k| !desc.values().any(|l| l.iter().any(|h| &h.codigo == *k)))
                .cloned()
        })
        .ok_or(NoSeLee::Bc3SinRaiz)?;
    capitulos.remove(&raiz);

    let mut l = Lector {
        conceptos: &conceptos,
        capitulos: &capitulos,
        desc: &desc,
        med: &med,
        textos: &textos,
        raiz: &raiz,
        hechos: HashMap::new(),
        en_curso: HashSet::new(),
    };
    let (hijos, total) = l.calcula(&raiz);
    let raiz_nodo = Nodo {
        resumen: l.resumen(&raiz),
        unidad: String::new(),
        cantidad: 1.0,
        precio: total,
        es_capitulo: true,
        hijos,
        medicion: None,
        texto: l.texto(&raiz),
        codigo: raiz.clone(),
    };
    Ok(Presupuesto {
        titulo: raiz_nodo.resumen.clone(),
        programa,
        partidas: raiz_nodo.hijos.iter().map(partidas).sum(),
        raiz: raiz_nodo,
        certificacion,
        numero_certificacion,
        total_del_archivo: conceptos.get(&raiz).and_then(|c| c.precio),
    })
}

/// Las partidas: lo que cuelga de un capitulo y no es capitulo.
fn partidas(nd: &Nodo) -> usize {
    if nd.es_capitulo {
        nd.hijos.iter().map(partidas).sum()
    } else {
        1
    }
}

/// Los registros: lo que va de un «~» a principio de linea (con blancos
/// delante o no) al siguiente, sin el «~» y sin blancos a los lados
/// (`split(Regex("(?m)^\\s*~"))`).
fn registros(texto: &str) -> Vec<&str> {
    let mut cortes = vec![0usize];
    let b = texto.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if c != b'~' || i == 0 {
            continue;
        }
        // Lo de antes en la linea, si lo hay, son blancos.
        let antes = b[..i]
            .iter()
            .rposition(|&x| x != b' ' && x != b'\t')
            .map(|j| b[j]);
        if matches!(antes, None | Some(b'\n' | b'\r')) {
            cortes.push(i);
        }
    }
    cortes.push(texto.len());
    cortes
        .windows(2)
        .map(|w| {
            let t = texto[w[0]..w[1]].trim_start();
            t.strip_prefix('~').unwrap_or(t).trim()
        })
        .filter(|t| !t.is_empty())
        .collect()
}

struct Lector<'a> {
    conceptos: &'a HashMap<String, Concepto>,
    capitulos: &'a HashSet<String>,
    desc: &'a HashMap<String, Vec<Hijo>>,
    med: &'a HashMap<String, Medicion>,
    textos: &'a HashMap<String, String>,
    raiz: &'a str,
    /// Los hijos y el precio de cada concepto ya calculado: un recurso que
    /// sale en cien partidas se calcula una vez.
    hechos: HashMap<String, (Vec<Nodo>, f64)>,
    /// Los que se estan calculando: si uno vuelve a salir es un ciclo.
    en_curso: HashSet<String>,
}

impl Lector<'_> {
    /// El resumen de `cod` o, si no lo trae, el codigo.
    fn resumen(&self, cod: &str) -> String {
        self.conceptos
            .get(cod)
            .map(|c| c.resumen.clone())
            .filter(|r| !r.trim().is_empty())
            .unwrap_or_else(|| cod.to_string())
    }

    fn texto(&self, cod: &str) -> String {
        self.textos.get(cod).cloned().unwrap_or_default()
    }

    /// Los hijos de un concepto con su cantidad y precio, y el precio del
    /// concepto. Los porcentajes, sobre las lineas de antes.
    fn calcula(&mut self, cod: &str) -> (Vec<Nodo>, f64) {
        if let Some(h) = self.hechos.get(cod) {
            return h.clone();
        }
        let propio = self.conceptos.get(cod).and_then(|c| c.precio);
        // Un ciclo, o demasiado hondo: no se sigue.
        if self.en_curso.contains(cod) || self.en_curso.len() >= 60 {
            return (Vec::new(), propio.unwrap_or(0.0));
        }
        self.en_curso.insert(cod.to_string());
        let desc = self.desc;
        let lineas: &[Hijo] = desc.get(cod).map(Vec::as_slice).unwrap_or(&[]);
        let mut hijos: Vec<Nodo> = Vec::with_capacity(lineas.len());
        for (i, h) in lineas.iter().enumerate() {
            let m = self
                .med
                .get(&format!("{cod}\\{}", h.codigo))
                .or_else(|| self.med.get(&format!("\\{}", h.codigo)))
                .cloned();
            let con = self.conceptos.get(&h.codigo);
            let capitulo = self.capitulos.contains(&h.codigo);
            // Es porcentaje si su codigo lleva «%» o «&», o si una linea
            // anterior lo nombra en sus porcentajes (y entonces su codigo
            // es libre).
            let explicitas: Vec<usize> = lineas[..i]
                .iter()
                .enumerate()
                .filter(|(_, l)| l.porcentajes.contains(&h.codigo))
                .map(|(j, _)| j)
                .collect();
            let mas = mascara(&h.codigo).or((!explicitas.is_empty()).then_some(""));
            let nodo = match mas {
                Some(mas) if !capitulo => {
                    // El porcentaje: su rendimiento (tanto por uno) sobre la
                    // suma de las lineas anteriores que lo nombran o, si
                    // ninguna lo hace, las que empiezan por su mascara.
                    let sobre: f64 = if explicitas.is_empty() {
                        hijos
                            .iter()
                            .filter(|x| x.codigo.starts_with(mas))
                            .map(Nodo::importe)
                            .sum()
                    } else {
                        explicitas.iter().map(|&j| hijos[j].importe()).sum()
                    };
                    Nodo {
                        codigo: h.codigo.clone(),
                        resumen: self.resumen(&h.codigo),
                        unidad: con
                            .map(|c| c.unidad.clone())
                            .filter(|u| !u.trim().is_empty())
                            .unwrap_or_else(|| "%".into()),
                        cantidad: h.factor * h.rendimiento,
                        precio: sobre,
                        es_capitulo: false,
                        hijos: Vec::new(),
                        medicion: None,
                        texto: self.texto(&h.codigo),
                    }
                }
                _ => {
                    let (sub, precio) = self.calcula(&h.codigo);
                    // Un capitulo no lo cambian ni el factor ni el
                    // rendimiento.
                    let cantidad = if capitulo {
                        1.0
                    } else {
                        m.as_ref()
                            .and_then(|m| m.total)
                            .unwrap_or(h.factor * h.rendimiento)
                    };
                    Nodo {
                        codigo: h.codigo.clone(),
                        resumen: self.resumen(&h.codigo),
                        unidad: con.map(|c| c.unidad.clone()).unwrap_or_default(),
                        cantidad,
                        precio,
                        es_capitulo: capitulo,
                        hijos: sub,
                        medicion: m,
                        texto: self.texto(&h.codigo),
                    }
                }
            };
            hijos.push(nodo);
        }
        // Un capitulo vale lo suyo; una partida, su precio (el que se
        // imprime) o, si no lo trae, su descomposicion.
        let precio = match propio {
            Some(p) if !self.capitulos.contains(cod) && cod != self.raiz => p,
            _ => hijos.iter().map(Nodo::importe).sum(),
        };
        self.en_curso.remove(cod);
        self.hechos.insert(cod.to_string(), (hijos.clone(), precio));
        (hijos, precio)
    }
}

/// **Las formulas de las mediciones** (`~M`, tipo 3): `+ - * / ^`,
/// parentesis, las variables `a b c d` (unidades, largo, ancho, alto), `p`
/// (π) y las funciones del anexo 2 de la norma (ABS, INT, ROUND, SQRT, SIN,
/// COS, TAN…, en grados). Lo que no se entiende vale `None`.
pub mod expresion {
    /// El valor de `e` con `a b c d` = `vars`.
    pub fn valor(e: &str, vars: [f64; 4]) -> Option<f64> {
        let s: Vec<char> = e.to_lowercase().chars().collect();
        let mut l = Lector { s: &s, i: 0, vars };
        let v = l.suma()?;
        (l.fin() && v.is_finite()).then_some(v)
    }

    struct Lector<'a> {
        s: &'a [char],
        i: usize,
        vars: [f64; 4],
    }

    impl Lector<'_> {
        fn blancos(&mut self) {
            while self.s.get(self.i) == Some(&' ') {
                self.i += 1;
            }
        }

        fn fin(&mut self) -> bool {
            self.blancos();
            self.i >= self.s.len()
        }

        fn ve(&mut self, c: char) -> bool {
            self.blancos();
            if self.s.get(self.i) == Some(&c) {
                self.i += 1;
                true
            } else {
                false
            }
        }

        fn suma(&mut self) -> Option<f64> {
            let mut v = self.producto()?;
            loop {
                if self.ve('+') {
                    v += self.producto()?;
                } else if self.ve('-') {
                    v -= self.producto()?;
                } else {
                    return Some(v);
                }
            }
        }

        fn producto(&mut self) -> Option<f64> {
            let mut v = self.potencia()?;
            loop {
                if self.ve('*') {
                    v *= self.potencia()?;
                } else if self.ve('/') {
                    v /= self.potencia()?;
                } else {
                    return Some(v);
                }
            }
        }

        fn potencia(&mut self) -> Option<f64> {
            let b = self.unario()?;
            if self.ve('^') {
                Some(b.powf(self.potencia()?))
            } else {
                Some(b)
            }
        }

        fn unario(&mut self) -> Option<f64> {
            if self.ve('-') {
                Some(-self.unario()?)
            } else if self.ve('+') {
                self.unario()
            } else {
                self.atomo()
            }
        }

        fn atomo(&mut self) -> Option<f64> {
            if self.ve('(') {
                let v = self.suma()?;
                return self.ve(')').then_some(v);
            }
            let ini = self.i;
            let es_cifra = |c: &char| c.is_ascii_digit() || *c == '.';
            if self.s.get(self.i).is_some_and(es_cifra) {
                while self.s.get(self.i).is_some_and(es_cifra) {
                    self.i += 1;
                }
                return self.s[ini..self.i].iter().collect::<String>().parse().ok();
            }
            while self.s.get(self.i).is_some_and(|c| c.is_alphanumeric()) {
                self.i += 1;
            }
            let nombre: String = self.s[ini..self.i].iter().collect();
            if nombre.is_empty() {
                return None;
            }
            if self.ve('(') {
                let mut args = Vec::new();
                if !self.ve(')') {
                    loop {
                        args.push(self.suma()?);
                        if !self.ve(',') {
                            break;
                        }
                    }
                    if !self.ve(')') {
                        return None;
                    }
                }
                let x = *args.first()?;
                let g = std::f64::consts::PI / 180.0;
                return Some(match nombre.as_str() {
                    "abs" => x.abs(),
                    "int" => x.trunc(),
                    "sqrt" => x.sqrt(),
                    "round" => redondea(x, args.get(1).copied().unwrap_or(0.0) as i32),
                    "sin" => (x * g).sin(),
                    "cos" => (x * g).cos(),
                    "tan" => (x * g).tan(),
                    "asin" => x.asin() / g,
                    "acos" => x.acos() / g,
                    "atan" => x.atan() / g,
                    "atan2" => args.get(1)?.atan2(x) / g,
                    _ => return None,
                });
            }
            match nombre.as_str() {
                "a" => Some(self.vars[0]),
                "b" => Some(self.vars[1]),
                "c" => Some(self.vars[2]),
                "d" => Some(self.vars[3]),
                "p" => Some(std::f64::consts::PI),
                _ => None,
            }
        }
    }

    /// Redondeo a `d` decimales, la mitad hacia fuera (el `HALF_UP` de
    /// Android). Con un pelo de margen: 2,675 en f64 es 2,67499…, y quien
    /// lo escribio queria 2,68.
    pub(crate) fn redondea(x: f64, d: i32) -> f64 {
        let f = 10f64.powi(d);
        let v = (x * f).abs() + 1e-9;
        let r = if v.fract() >= 0.5 {
            v.floor() + 1.0
        } else {
            v.floor()
        };
        r.copysign(x) / f
    }
}
