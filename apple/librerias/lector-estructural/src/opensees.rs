//! **OpenSees en Tcl** (`.tcl`). Un modelo de OpenSees es un programa: se arma con variables, bucles y cuentas
//! (`set h 3.0`, `for {set i 1} {$i <= $n} {incr i} { node $i 0 [expr $i*$h] }`). Aquí se **interpreta un trozo
//! seguro de Tcl** —`set`, `expr`, `incr`, `for`, `foreach`, `while`, `if`, `proc`, listas sencillas— con un tope de
//! pasos y de profundidad, sin tocar archivos ni nada de fuera (`source`, `exec`, `open`… no hacen nada), y se
//! recogen las órdenes del modelo: `model`, `node`, `fix`, `fixX/Y/Z`, `element`, `load`, `eleLoad`, `pattern`.
//! Lo que no se conoce no hace nada. No es Tcl entero: un modelo raro puede quedar a medias (se avisa).

use std::collections::HashMap;

use crate::modelo::*;
use crate::texto::numero;
use crate::unidades::Unidades;

/// Si el texto parece un modelo de OpenSees.
pub fn parece(texto: &str) -> bool {
    let mut model = false;
    let mut nodos = 0;
    for l in texto.lines().take(4000) {
        let t = l.trim_start();
        if t.starts_with("model ") || t.starts_with("wipe") {
            model = true;
        }
        if t.starts_with("node ") || t.starts_with("element ") {
            nodos += 1;
        }
    }
    model && nodos > 0 || nodos >= 3 && texto.contains("element ")
}

/// Lo más que se ejecuta (órdenes) y lo más hondo que se llama: un archivo malicioso no cuelga la lectura.
const PASOS: usize = 1_000_000;
const HONDO: usize = 64;

#[derive(Debug)]
enum Corte {
    Romper,
    Seguir,
    Volver(String),
    Error(String),
}

type R = Result<String, Corte>;

struct Interprete {
    pilas: Vec<HashMap<String, String>>,
    procs: HashMap<String, (Vec<(String, Option<String>)>, String)>,
    pasos: usize,
    hondo: usize,
    // Lo del modelo.
    ndm: usize,
    nudos: Vec<(String, [f64; 3])>,
    fijos: Vec<(String, Vec<bool>)>,
    fijar_en: Vec<(usize, f64, Vec<bool>)>,
    elementos: Vec<(String, String, Vec<String>, Vec<f64>)>,
    cargas: Vec<(String, String, String)>,
    patron: String,
    ignoradas: usize,
}

fn es_nombre(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == ':'
}

impl Interprete {
    fn nuevo() -> Self {
        Interprete {
            pilas: vec![HashMap::new()],
            procs: HashMap::new(),
            pasos: 0,
            hondo: 0,
            ndm: 3,
            nudos: Vec::new(),
            fijos: Vec::new(),
            fijar_en: Vec::new(),
            elementos: Vec::new(),
            cargas: Vec::new(),
            patron: String::new(),
            ignoradas: 0,
        }
    }

    fn var(&self, n: &str) -> Option<String> {
        // `a(1)`: un elemento de un arreglo (se guarda con su nombre entero).
        self.pilas
            .last()
            .and_then(|p| p.get(n))
            .or_else(|| self.pilas.first().and_then(|p| p.get(n)))
            .cloned()
    }

    fn poner(&mut self, n: &str, v: String) {
        if let Some(p) = self.pilas.last_mut() {
            p.insert(n.to_string(), v);
        }
    }

    // ------------------------------------------------------------ partir y sustituir

    /// Ejecuta un guion entero.
    fn guion(&mut self, s: &str) -> R {
        self.hondo += 1;
        if self.hondo > HONDO {
            self.hondo -= 1;
            return Err(Corte::Error("demasiado hondo".into()));
        }
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        let mut ultimo = String::new();
        let r = loop {
            match self.orden(&c, &mut i) {
                Ok(None) => break Ok(ultimo),
                Ok(Some(palabras)) => {
                    if palabras.is_empty() {
                        continue;
                    }
                    self.pasos += 1;
                    if self.pasos > PASOS {
                        break Err(Corte::Error("demasiados pasos".into()));
                    }
                    match self.ejecutar(&palabras) {
                        Ok(v) => ultimo = v,
                        Err(e) => break Err(e),
                    }
                }
                Err(e) => break Err(e),
            }
        };
        self.hondo -= 1;
        r
    }

    /// Lee la orden siguiente (sus palabras ya sustituidas); `None` al final.
    fn orden(&mut self, c: &[char], i: &mut usize) -> Result<Option<Vec<String>>, Corte> {
        // Blancos, renglones y comentarios antes de la orden.
        loop {
            while *i < c.len() && (c[*i].is_whitespace() || c[*i] == ';') {
                *i += 1;
            }
            if *i < c.len() && c[*i] == '#' {
                while *i < c.len() && c[*i] != '\n' {
                    if c[*i] == '\\' {
                        *i += 1;
                    }
                    *i += 1;
                }
                continue;
            }
            break;
        }
        if *i >= c.len() {
            return Ok(None);
        }
        let mut palabras = Vec::new();
        loop {
            while *i < c.len() && c[*i] != '\n' && c[*i].is_whitespace() {
                *i += 1;
            }
            if *i < c.len() && c[*i] == '\\' && c.get(*i + 1) == Some(&'\n') {
                *i += 2;
                continue;
            }
            if *i >= c.len() || c[*i] == '\n' || c[*i] == ';' {
                break;
            }
            palabras.push(self.palabra(c, i)?);
        }
        Ok(Some(palabras))
    }

    /// Una palabra: `{…}` tal cual, `"…"` con sustituciones, o lo que haya hasta un blanco.
    fn palabra(&mut self, c: &[char], i: &mut usize) -> Result<String, Corte> {
        if c[*i] == '{' {
            let (s, fin) = llaves(c, *i).ok_or_else(|| Corte::Error("llave sin cerrar".into()))?;
            *i = fin;
            return Ok(s);
        }
        let comillas = c[*i] == '"';
        if comillas {
            *i += 1;
        }
        let mut s = String::new();
        while *i < c.len() {
            let ch = c[*i];
            if comillas && ch == '"' {
                *i += 1;
                break;
            }
            if !comillas && (ch.is_whitespace() || ch == ';') {
                break;
            }
            match ch {
                '$' => s.push_str(&self.dolar(c, i)?),
                '[' => {
                    let (dentro, fin) = corchetes(c, *i)
                        .ok_or_else(|| Corte::Error("corchete sin cerrar".into()))?;
                    *i = fin;
                    s.push_str(&self.guion(&dentro)?);
                }
                '\\' => {
                    *i += 1;
                    if let Some(&n) = c.get(*i) {
                        s.push(match n {
                            'n' => '\n',
                            't' => '\t',
                            _ => n,
                        });
                        *i += 1;
                    }
                }
                _ => {
                    s.push(ch);
                    *i += 1;
                }
            }
        }
        Ok(s)
    }

    /// `$nombre`, `${nombre}` o `$nombre(indice)`.
    fn dolar(&mut self, c: &[char], i: &mut usize) -> Result<String, Corte> {
        *i += 1;
        let mut n = String::new();
        if c.get(*i) == Some(&'{') {
            *i += 1;
            while *i < c.len() && c[*i] != '}' {
                n.push(c[*i]);
                *i += 1;
            }
            *i += 1;
        } else {
            while *i < c.len() && es_nombre(c[*i]) {
                n.push(c[*i]);
                *i += 1;
            }
            if n.is_empty() {
                return Ok("$".into());
            }
            if c.get(*i) == Some(&'(') {
                let mut prof = 0;
                let mut ind = String::new();
                *i += 1;
                while *i < c.len() {
                    let ch = c[*i];
                    if ch == '(' {
                        prof += 1;
                    } else if ch == ')' {
                        if prof == 0 {
                            *i += 1;
                            break;
                        }
                        prof -= 1;
                    }
                    ind.push(ch);
                    *i += 1;
                }
                let ind = self.sustituir(&ind)?;
                n = format!("{n}({ind})");
            }
        }
        Ok(self.var(&n).unwrap_or_default())
    }

    /// Las sustituciones de un texto (lo de `expr {…}` y las comillas).
    fn sustituir(&mut self, s: &str) -> R {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        let mut o = String::new();
        while i < c.len() {
            match c[i] {
                '$' => o.push_str(&self.dolar(&c, &mut i)?),
                '[' => {
                    let (dentro, fin) = corchetes(&c, i)
                        .ok_or_else(|| Corte::Error("corchete sin cerrar".into()))?;
                    i = fin;
                    o.push_str(&self.guion(&dentro)?);
                }
                ch => {
                    o.push(ch);
                    i += 1;
                }
            }
        }
        Ok(o)
    }

    fn expr(&mut self, s: &str) -> R {
        let t = self.sustituir(s)?;
        let v = Expr::new(&t)
            .todo()
            .ok_or_else(|| Corte::Error(format!("expresión: {t}")))?;
        Ok(v.texto())
    }

    /// Cada vuelta de un bucle cuenta como un paso (un bucle de cuerpo vacío no ejecuta órdenes y no acabaría).
    fn verdad(&mut self, s: &str) -> Result<bool, Corte> {
        self.pasos += 1;
        if self.pasos > PASOS {
            return Err(Corte::Error("demasiados pasos".into()));
        }
        let v = self.expr(s)?;
        Ok(match numero(&v) {
            Some(x) => x != 0.0,
            None => matches!(v.to_ascii_lowercase().as_str(), "true" | "yes" | "on"),
        })
    }

    // ------------------------------------------------------------ las órdenes

    fn ejecutar(&mut self, w: &[String]) -> R {
        let a = |k: usize| w.get(k).map(String::as_str).unwrap_or("");
        match a(0) {
            "set" | "pset" | "variable" => {
                if w.len() >= 3 {
                    self.poner(a(1), w[2].clone());
                    Ok(w[2].clone())
                } else {
                    Ok(self.var(a(1)).unwrap_or_default())
                }
            }
            "global" | "upvar" => Ok(String::new()),
            "unset" => {
                for n in &w[1..] {
                    if let Some(p) = self.pilas.last_mut() {
                        p.remove(n);
                    }
                }
                Ok(String::new())
            }
            "expr" => self.expr(&w[1..].join(" ")),
            "incr" => {
                let v = numero(&self.var(a(1)).unwrap_or_default()).unwrap_or(0.0)
                    + w.get(2).and_then(|x| numero(x)).unwrap_or(1.0);
                let t = Valor::entero(v).texto();
                self.poner(a(1), t.clone());
                Ok(t)
            }
            "puts" | "print" | "source" | "exec" | "open" | "close" | "file" | "cd" | "exit"
            | "after" | "update" | "package" | "namespace" => Ok(String::new()),
            "if" => {
                let mut k = 1;
                loop {
                    let cond = a(k).to_string();
                    k += 1;
                    if a(k) == "then" {
                        k += 1;
                    }
                    let cuerpo = a(k).to_string();
                    k += 1;
                    if self.verdad(&cond)? {
                        return self.guion(&cuerpo);
                    }
                    match a(k) {
                        "elseif" => {
                            k += 1;
                            continue;
                        }
                        "else" => return self.guion(a(k + 1)),
                        "" => return Ok(String::new()),
                        // `if {c} {a} {b}`: el «else» sin palabra.
                        otro => return self.guion(otro),
                    }
                }
            }
            "for" => {
                let (ini, cond, paso, cuerpo) = (
                    a(1).to_string(),
                    a(2).to_string(),
                    a(3).to_string(),
                    a(4).to_string(),
                );
                self.guion(&ini)?;
                while self.verdad(&cond)? {
                    match self.guion(&cuerpo) {
                        Ok(_) | Err(Corte::Seguir) => {}
                        Err(Corte::Romper) => break,
                        Err(e) => return Err(e),
                    }
                    self.guion(&paso)?;
                }
                Ok(String::new())
            }
            "while" => {
                let (cond, cuerpo) = (a(1).to_string(), a(2).to_string());
                while self.verdad(&cond)? {
                    match self.guion(&cuerpo) {
                        Ok(_) | Err(Corte::Seguir) => {}
                        Err(Corte::Romper) => break,
                        Err(e) => return Err(e),
                    }
                }
                Ok(String::new())
            }
            "foreach" => {
                if w.len() < 4 {
                    return Ok(String::new());
                }
                let nombres = lista(a(1));
                let valores = lista(a(2));
                let cuerpo = a(3).to_string();
                let paso = nombres.len().max(1);
                let mut k = 0;
                while k < valores.len() {
                    self.pasos += 1;
                    if self.pasos > PASOS {
                        return Err(Corte::Error("demasiados pasos".into()));
                    }
                    for (q, n) in nombres.iter().enumerate() {
                        self.poner(n, valores.get(k + q).cloned().unwrap_or_default());
                    }
                    match self.guion(&cuerpo) {
                        Ok(_) | Err(Corte::Seguir) => {}
                        Err(Corte::Romper) => break,
                        Err(e) => return Err(e),
                    }
                    k += paso;
                }
                Ok(String::new())
            }
            "break" => Err(Corte::Romper),
            "continue" => Err(Corte::Seguir),
            "return" => Err(Corte::Volver(w.get(1).cloned().unwrap_or_default())),
            "proc" => {
                if w.len() >= 4 {
                    let params = lista(a(2))
                        .into_iter()
                        .map(|p| {
                            let v = lista(&p);
                            (v.first().cloned().unwrap_or_default(), v.get(1).cloned())
                        })
                        .collect();
                    self.procs.insert(a(1).to_string(), (params, w[3].clone()));
                }
                Ok(String::new())
            }
            "list" => Ok(w[1..]
                .iter()
                .map(|x| {
                    if x.is_empty() || x.contains(char::is_whitespace) {
                        format!("{{{x}}}")
                    } else {
                        x.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")),
            "lindex" => Ok(w
                .get(2)
                .and_then(|k| numero(k))
                .and_then(|k| lista(a(1)).get(k as usize).cloned())
                .unwrap_or_default()),
            "llength" => Ok(lista(a(1)).len().to_string()),
            "lappend" => {
                let mut v = self.var(a(1)).unwrap_or_default();
                for x in &w[2..] {
                    if !v.is_empty() {
                        v.push(' ');
                    }
                    v.push_str(x);
                }
                self.poner(a(1), v.clone());
                Ok(v)
            }
            "concat" => Ok(w[1..].join(" ")),
            "string" => Ok(match a(1) {
                "length" => a(2).chars().count().to_string(),
                "toupper" => a(2).to_uppercase(),
                "tolower" => a(2).to_lowercase(),
                "equal" => ((a(2) == a(3)) as i32).to_string(),
                _ => String::new(),
            }),
            "format" => Ok(formato(a(1), &w[2..])),
            "model" => {
                if let Some(k) = w.iter().position(|x| x == "-ndm") {
                    self.ndm = w
                        .get(k + 1)
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(3)
                        .clamp(1, 3);
                }
                Ok(String::new())
            }
            "node" => {
                if w.len() >= 3 {
                    let mut p = [0.0; 3];
                    for (q, v) in p.iter_mut().enumerate().take(self.ndm) {
                        *v = w.get(2 + q).and_then(|x| numero(x)).unwrap_or(0.0);
                    }
                    self.nudos.push((a(1).to_string(), p));
                }
                Ok(String::new())
            }
            "fix" => {
                if w.len() >= 3 {
                    self.fijos.push((
                        a(1).to_string(),
                        w[2..]
                            .iter()
                            .filter(|x| !x.starts_with('-'))
                            .map(|x| x.trim() == "1")
                            .collect(),
                    ));
                }
                Ok(String::new())
            }
            "fixX" | "fixY" | "fixZ" => {
                let eje = match a(0) {
                    "fixX" => 0,
                    "fixY" => 1,
                    _ => 2,
                };
                if let Some(c) = w.get(1).and_then(|x| numero(x)) {
                    self.fijar_en.push((
                        eje,
                        c,
                        w[2..]
                            .iter()
                            .filter(|x| !x.starts_with('-'))
                            .map(|x| x.trim() == "1")
                            .collect(),
                    ));
                }
                Ok(String::new())
            }
            "element" => {
                if w.len() >= 4 {
                    let nums: Vec<f64> = w[3..].iter().filter_map(|x| numero(x)).collect();
                    self.elementos.push((
                        a(1).to_string(),
                        a(2).to_string(),
                        w[3..].to_vec(),
                        nums,
                    ));
                }
                Ok(String::new())
            }
            "pattern" => {
                // pattern Plain tag serie {cuerpo}: el cuerpo, con el patrón puesto.
                self.patron = format!("{} {}", a(1), a(2));
                if w.len() >= 4 {
                    let c = w[w.len() - 1].clone();
                    self.guion(&c)?;
                }
                Ok(String::new())
            }
            "load" => {
                if self.cargas.len() < 50_000 {
                    self.cargas
                        .push((self.patron.clone(), a(1).to_string(), w[2..].join(" ")));
                }
                Ok(String::new())
            }
            "eleLoad" => {
                if self.cargas.len() < 50_000 {
                    self.cargas
                        .push((self.patron.clone(), "ele".into(), w[1..].join(" ")));
                }
                Ok(String::new())
            }
            nombre => {
                if let Some((params, cuerpo)) = self.procs.get(nombre).cloned() {
                    let mut ambito = HashMap::new();
                    for (k, (p, defecto)) in params.iter().enumerate() {
                        if p == "args" && k == params.len() - 1 {
                            ambito.insert(p.clone(), w[1 + k.min(w.len() - 1)..].join(" "));
                        } else {
                            ambito.insert(
                                p.clone(),
                                w.get(1 + k)
                                    .cloned()
                                    .or_else(|| defecto.clone())
                                    .unwrap_or_default(),
                            );
                        }
                    }
                    self.pilas.push(ambito);
                    let r = self.guion(&cuerpo);
                    self.pilas.pop();
                    return match r {
                        Ok(v) | Err(Corte::Volver(v)) => Ok(v),
                        Err(e) => Err(e),
                    };
                }
                self.ignoradas += 1;
                Ok(String::new())
            }
        }
    }
}

/// Lo de dentro de unas llaves que empiezan en `i`, y dónde acaban.
fn llaves(c: &[char], i: usize) -> Option<(String, usize)> {
    let mut prof = 0;
    let mut k = i;
    while k < c.len() {
        match c[k] {
            '\\' => k += 1,
            '{' => prof += 1,
            '}' => {
                prof -= 1;
                if prof == 0 {
                    return Some((c[i + 1..k].iter().collect(), k + 1));
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// Lo de dentro de unos corchetes que empiezan en `i` (con llaves y corchetes dentro), y dónde acaban.
fn corchetes(c: &[char], i: usize) -> Option<(String, usize)> {
    let mut prof = 0;
    let mut k = i;
    while k < c.len() {
        match c[k] {
            '\\' => k += 1,
            '{' => {
                let (_, fin) = llaves(c, k)?;
                k = fin;
                continue;
            }
            '[' => prof += 1,
            ']' => {
                prof -= 1;
                if prof == 0 {
                    return Some((c[i + 1..k].iter().collect(), k + 1));
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

/// Una lista de Tcl (palabras, con `{…}` como una).
fn lista(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        while i < c.len() && c[i].is_whitespace() {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        if c[i] == '{' {
            match llaves(&c, i) {
                Some((x, fin)) => {
                    v.push(x);
                    i = fin;
                }
                None => break,
            }
        } else if c[i] == '"' {
            let mut x = String::new();
            i += 1;
            while i < c.len() && c[i] != '"' {
                x.push(c[i]);
                i += 1;
            }
            i += 1;
            v.push(x);
        } else {
            let mut x = String::new();
            while i < c.len() && !c[i].is_whitespace() {
                x.push(c[i]);
                i += 1;
            }
            v.push(x);
        }
    }
    v
}

/// `format "%.2f" $x`: lo justo para los nombres de nudos.
fn formato(f: &str, args: &[String]) -> String {
    let mut o = String::new();
    let mut it = args.iter();
    let c: Vec<char> = f.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '%' && i + 1 < c.len() {
            let mut j = i + 1;
            let mut spec = String::new();
            while j < c.len() && !c[j].is_ascii_alphabetic() && c[j] != '%' {
                spec.push(c[j]);
                j += 1;
            }
            let t = c.get(j).copied().unwrap_or('s');
            let a = it.next().cloned().unwrap_or_default();
            match t {
                'd' | 'i' => o.push_str(&format!("{}", numero(&a).unwrap_or(0.0) as i64)),
                'f' | 'g' | 'e' => {
                    let dec = spec
                        .split('.')
                        .nth(1)
                        .and_then(|d| d.parse::<usize>().ok())
                        .unwrap_or(6);
                    o.push_str(&format!("{:.*}", dec, numero(&a).unwrap_or(0.0)));
                }
                '%' => o.push('%'),
                _ => o.push_str(&a),
            }
            i = j + 1;
            continue;
        }
        o.push(c[i]);
        i += 1;
    }
    o
}

// ------------------------------------------------------------ las cuentas de `expr`

/// Un valor de `expr`: un número (y si es real, como `3.` o lo que sale de una cuenta con reales) o un texto.
#[derive(Clone, Debug)]
enum Valor {
    N(f64, bool),
    T(String),
}

impl Valor {
    fn n(&self) -> Option<f64> {
        match self {
            Valor::N(x, _) => Some(*x),
            Valor::T(t) => numero(t),
        }
    }
    /// Si es un real (en Tcl, `7/2` es 3 y `7./2` es 3.5).
    fn real(&self) -> bool {
        match self {
            Valor::N(_, r) => *r,
            Valor::T(t) => t.contains(['.', 'e', 'E']) || t.trim().parse::<i64>().is_err(),
        }
    }
    fn entero(x: f64) -> Valor {
        Valor::N(x, false)
    }
    fn texto(&self) -> String {
        match self {
            Valor::N(x, real) => {
                if !real && x.fract() == 0.0 && x.abs() < 1e15 {
                    format!("{}", *x as i64)
                } else if x.fract() == 0.0 && x.abs() < 1e15 {
                    format!("{x:.1}")
                } else {
                    format!("{x}")
                }
            }
            Valor::T(t) => t.clone(),
        }
    }
}

/// El resultado de una cuenta de dos valores: real si lo es alguno.
fn cuenta(a: &Valor, b: &Valor, x: f64) -> Valor {
    Valor::N(x, a.real() || b.real())
}

struct Expr {
    c: Vec<char>,
    i: usize,
}

impl Expr {
    fn new(s: &str) -> Expr {
        Expr {
            c: s.chars().collect(),
            i: 0,
        }
    }
    fn blancos(&mut self) {
        while self.i < self.c.len() && self.c[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn mira(&mut self, s: &str) -> bool {
        self.blancos();
        let t: Vec<char> = s.chars().collect();
        if self.c.get(self.i..).is_some_and(|r| r.starts_with(&t)) {
            self.i += t.len();
            true
        } else {
            false
        }
    }
    fn todo(&mut self) -> Option<Valor> {
        let v = self.ternario(0)?;
        self.blancos();
        (self.i >= self.c.len()).then_some(v)
    }
    fn ternario(&mut self, d: usize) -> Option<Valor> {
        if d > 200 {
            return None;
        }
        let c = self.o(d + 1)?;
        if self.mira("?") {
            let a = self.ternario(d + 1)?;
            if !self.mira(":") {
                return None;
            }
            let b = self.ternario(d + 1)?;
            return Some(if c.n().unwrap_or(0.0) != 0.0 { a } else { b });
        }
        Some(c)
    }
    fn o(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.y(d)?;
        while self.mira("||") {
            let b = self.y(d)?;
            a = Valor::entero((a.n()? != 0.0 || b.n()? != 0.0) as i32 as f64);
        }
        Some(a)
    }
    fn y(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.igual(d)?;
        while self.mira("&&") {
            let b = self.igual(d)?;
            a = Valor::entero((a.n()? != 0.0 && b.n()? != 0.0) as i32 as f64);
        }
        Some(a)
    }
    fn igual(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.compara(d)?;
        loop {
            let igual = if self.mira("==") || self.mira("eq ") {
                true
            } else if self.mira("!=") || self.mira("ne ") {
                false
            } else {
                break;
            };
            let b = self.compara(d)?;
            let es = match (a.n(), b.n()) {
                (Some(x), Some(y)) => x == y,
                _ => a.texto() == b.texto(),
            };
            a = Valor::entero((es == igual) as i32 as f64);
        }
        Some(a)
    }
    fn compara(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.suma(d)?;
        loop {
            let op = if self.mira("<=") {
                0
            } else if self.mira(">=") {
                1
            } else if self.mira("<") {
                2
            } else if self.mira(">") {
                3
            } else {
                break;
            };
            let b = self.suma(d)?;
            let (x, y) = (a.n()?, b.n()?);
            a = Valor::entero(match op {
                0 => x <= y,
                1 => x >= y,
                2 => x < y,
                _ => x > y,
            } as i32 as f64);
        }
        Some(a)
    }
    fn suma(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.producto(d)?;
        loop {
            if self.mira("+") {
                let b = self.producto(d)?;
                a = cuenta(&a, &b, a.n()? + b.n()?);
            } else if self.mira("-") {
                let b = self.producto(d)?;
                a = cuenta(&a, &b, a.n()? - b.n()?);
            } else {
                break;
            }
        }
        Some(a)
    }
    fn producto(&mut self, d: usize) -> Option<Valor> {
        let mut a = self.potencia(d)?;
        loop {
            if self.mira("**") {
                // (se mira en potencia; aquí no llega)
                return None;
            } else if self.mira("*") {
                let b = self.potencia(d)?;
                a = cuenta(&a, &b, a.n()? * b.n()?);
            } else if self.mira("/") {
                let b = self.potencia(d)?;
                let (x, y) = (a.n()?, b.n()?);
                if y == 0.0 {
                    return None;
                }
                a = if a.real() || b.real() {
                    Valor::N(x / y, true)
                } else {
                    Valor::entero((x / y).floor())
                };
            } else if self.mira("%") {
                let b = self.potencia(d)?;
                let (x, y) = (a.n()?, b.n()?);
                if y == 0.0 {
                    return None;
                }
                a = cuenta(&a, &b, x.rem_euclid(y));
            } else {
                break;
            }
        }
        Some(a)
    }
    fn potencia(&mut self, d: usize) -> Option<Valor> {
        let a = self.unario(d)?;
        if self.mira("**") {
            let b = self.potencia(d + 1)?;
            return Some(cuenta(&a, &b, a.n()?.powf(b.n()?)));
        }
        Some(a)
    }
    fn unario(&mut self, d: usize) -> Option<Valor> {
        if d > 200 {
            return None;
        }
        if self.mira("-") {
            let v = self.unario(d + 1)?;
            return Some(Valor::N(-v.n()?, v.real()));
        }
        if self.mira("+") {
            return self.unario(d + 1);
        }
        if self.mira("!") {
            return Some(Valor::entero(
                (self.unario(d + 1)?.n()? == 0.0) as i32 as f64,
            ));
        }
        self.atomo(d)
    }
    fn atomo(&mut self, d: usize) -> Option<Valor> {
        self.blancos();
        let ch = *self.c.get(self.i)?;
        if ch == '(' {
            self.i += 1;
            let v = self.ternario(d + 1)?;
            if !self.mira(")") {
                return None;
            }
            return Some(v);
        }
        if ch == '"' || ch == '{' {
            let cierre = if ch == '"' { '"' } else { '}' };
            self.i += 1;
            let mut t = String::new();
            while self.i < self.c.len() && self.c[self.i] != cierre {
                t.push(self.c[self.i]);
                self.i += 1;
            }
            self.i += 1;
            return Some(Valor::T(t));
        }
        if ch.is_ascii_digit() || ch == '.' {
            let ini = self.i;
            while self.i < self.c.len() {
                let x = self.c[self.i];
                let exp = (x == '-' || x == '+')
                    && matches!(self.c.get(self.i.wrapping_sub(1)), Some('e') | Some('E'))
                    && self.i > ini;
                if x.is_ascii_digit() || x == '.' || x == 'e' || x == 'E' || exp {
                    self.i += 1;
                } else {
                    break;
                }
            }
            let t: String = self.c[ini..self.i].iter().collect();
            return numero(&t).map(|_| Valor::T(t));
        }
        if ch.is_ascii_alphabetic() {
            let ini = self.i;
            while self.i < self.c.len()
                && (self.c[self.i].is_ascii_alphanumeric() || self.c[self.i] == '_')
            {
                self.i += 1;
            }
            let nombre: String = self.c[ini..self.i].iter().collect();
            if self.mira("(") {
                let mut args = Vec::new();
                if !self.mira(")") {
                    loop {
                        args.push(self.ternario(d + 1)?.n()?);
                        if self.mira(")") {
                            break;
                        }
                        if !self.mira(",") {
                            return None;
                        }
                    }
                }
                let x = args.first().copied().unwrap_or(0.0);
                let y = args.get(1).copied().unwrap_or(0.0);
                let entera = matches!(nombre.as_str(), "int" | "entier" | "wide" | "round");
                return Some(Valor::N(
                    match nombre.as_str() {
                        "sqrt" => x.sqrt(),
                        "pow" => x.powf(y),
                        "abs" => x.abs(),
                        "sin" => x.sin(),
                        "cos" => x.cos(),
                        "tan" => x.tan(),
                        "asin" => x.asin(),
                        "acos" => x.acos(),
                        "atan" => x.atan(),
                        "atan2" => x.atan2(y),
                        "exp" => x.exp(),
                        "log" => x.ln(),
                        "log10" => x.log10(),
                        "int" | "entier" | "wide" => x.trunc(),
                        "double" => x,
                        "round" => x.round(),
                        "floor" => x.floor(),
                        "ceil" => x.ceil(),
                        "hypot" => x.hypot(y),
                        "fmod" => x % y,
                        "min" => args.iter().copied().fold(f64::INFINITY, f64::min),
                        "max" => args.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                        _ => return None,
                    },
                    !entera,
                ));
            }
            // Una palabra suelta (lo que dejó una variable de texto: `$analysis == "LINEAR"`).
            return Some(Valor::T(nombre));
        }
        None
    }
}

// ------------------------------------------------------------ al modelo

/// Cuántos nudos lleva un elemento de cada tipo (los de dos, por defecto).
fn nudos_del_tipo(tipo: &str) -> usize {
    let t = tipo.to_ascii_lowercase();
    if t.starts_with("shell") && (t.ends_with("t") || t.contains("dkgt"))
        || t == "tri31"
        || t.starts_with("tri")
    {
        3
    } else if t.starts_with("shell")
        || t.starts_with("asdshellq4")
        || t.contains("quad")
        || t == "bbarquad"
        || t == "enhancedquad"
        || t == "fourNodeQuadUP".to_ascii_lowercase()
    {
        4
    } else if t.contains("brick") || t == "ssbrick" {
        8
    } else {
        2
    }
}

/// **Lee un `.tcl` de OpenSees.**
pub fn leer(texto: &str) -> ModeloEstructural {
    let mut m = ModeloEstructural::nuevo(Formato::OpenSees);
    m.programa = Some("OpenSees".into());
    // Las unidades, si un comentario las dice («# units: kN, m», «#units kip, in»).
    for l in texto.lines().take(200) {
        let t = l.trim_start();
        if let Some(r) = t.strip_prefix('#') {
            let r = r.trim().to_ascii_lowercase();
            if let Some(k) = r.find("unit") {
                let u = Unidades::de_texto(&r[k..].replace(['(', ')', ':', '=', '-'], " "));
                if u.declaradas {
                    m.unidades = u;
                    break;
                }
            }
        }
    }
    let mut it = Interprete::nuevo();
    let r = it.guion(texto);
    match r {
        Ok(_) | Err(Corte::Volver(_)) | Err(Corte::Romper) | Err(Corte::Seguir) => {}
        Err(Corte::Error(e)) => m.avisos.push(format!(
            "El guion de OpenSees se leyó hasta donde se pudo ({e})"
        )),
    }
    if it.ignoradas > 0 {
        m.avisos.push(format!(
            "{} órdenes de OpenSees no son del modelo y se saltaron",
            it.ignoradas
        ));
    }
    if !m.unidades.declaradas {
        m.avisos
            .push("OpenSees no tiene unidades: se toman metros".into());
    }
    // ¿Y arriba? En 2D siempre (x, y); en 3D, si los apoyos están todos a la misma Y y no a la misma Z.
    let mut nudo_de: HashMap<String, usize> = HashMap::new();
    let coord: HashMap<&str, [f64; 3]> = it.nudos.iter().map(|(n, p)| (n.as_str(), *p)).collect();
    let rango = |k: usize| {
        let a = it
            .nudos
            .iter()
            .map(|(_, p)| p[k])
            .fold(f64::INFINITY, f64::min);
        let b = it
            .nudos
            .iter()
            .map(|(_, p)| p[k])
            .fold(f64::NEG_INFINITY, f64::max);
        if a.is_finite() { b - a } else { 0.0 }
    };
    let y_arriba = if it.ndm == 2 || rango(2) == 0.0 && rango(1) > 0.0 {
        true
    } else {
        // Los nudos de la base: los que tienen fijas sus tres traslaciones.
        let base: Vec<[f64; 3]> = it
            .fijos
            .iter()
            .filter(|(_, r)| r.len() >= 3 && r[..3].iter().all(|x| *x))
            .filter_map(|(n, _)| coord.get(n.as_str()).copied())
            .collect();
        let igual =
            |k: usize| base.len() >= 2 && base.iter().all(|p| (p[k] - base[0][k]).abs() < 1e-9);
        igual(1) && !igual(2)
    };
    m.y_arriba = y_arriba;
    for (n, p) in &it.nudos {
        if nudo_de.contains_key(n) || p.iter().any(|x| !x.is_finite()) {
            continue;
        }
        let q = if y_arriba { [p[0], -p[2], p[1]] } else { *p };
        nudo_de.insert(n.clone(), m.nudos.len());
        m.nudos.push(Nudo {
            nombre: n.clone(),
            p: q,
            piso: None,
        });
    }
    let mut barra_de: HashMap<String, usize> = HashMap::new();
    let mut faltan = 0;
    for (tipo, tag, args, nums) in &it.elementos {
        let k = nudos_del_tipo(tipo);
        let ids: Vec<&String> = args.iter().take(k).collect();
        let v: Option<Vec<usize>> = ids
            .iter()
            .map(|x| nudo_de.get(x.as_str()).copied())
            .collect();
        let Some(v) = v else {
            faltan += 1;
            continue;
        };
        if k == 2 {
            if v[0] == v[1] || m.nudos[v[0]].p == m.nudos[v[1]].p {
                continue;
            }
            let t = tipo.to_ascii_lowercase();
            let tipo_barra = if t.contains("truss") {
                TipoBarra::Barra
            } else if t.contains("link") || t.contains("bearing") || t.contains("zerolength") {
                TipoBarra::Enlace
            } else {
                TipoBarra::Barra
            };
            // La sección equivalente de un elasticBeamColumn: un rectángulo con su área y su inercia.
            let seccion = if t.starts_with("elasticbeamcolumn")
                || t.starts_with("elastictimoshenko")
            {
                let (a, iz) = if it.ndm == 2 {
                    (nums.get(2).copied(), nums.get(4).copied())
                } else {
                    (nums.get(2).copied(), nums.get(7).copied())
                };
                match (a, iz) {
                    (Some(a), Some(iz))
                        if a > 0.0
                            && iz > 0.0
                            && (0.1..=10.0).contains(
                                &(a / (12.0 * iz / a).sqrt() / (12.0 * iz / a).sqrt()),
                            ) =>
                    {
                        let h = (12.0 * iz / a).sqrt();
                        let b = a / h;
                        let nombre =
                            format!("A={} I={}", crate::texto::corto(a), crate::texto::corto(iz));
                        if m.seccion(&nombre).is_none() && h.is_finite() && b.is_finite() && b > 0.0
                        {
                            m.secciones.push(Seccion {
                                nombre: nombre.clone(),
                                material: None,
                                forma: Forma::Rectangular { h, b },
                                forma_texto: "rectángulo equivalente (A, I)".into(),
                                aproximada: true,
                                propiedades: vec![
                                    ("A".into(), crate::texto::corto(a)),
                                    ("Iz".into(), crate::texto::corto(iz)),
                                ],
                            });
                        }
                        Some(nombre)
                    }
                    _ => None,
                }
            } else {
                None
            };
            barra_de.insert(tag.clone(), m.barras.len());
            m.barras.push(Barra {
                nombre: tag.clone(),
                i: v[0],
                j: v[1],
                tipo: tipo_barra,
                tipo_del_archivo: tipo_barra == TipoBarra::Enlace,
                seccion,
                material: None,
                piso: None,
                angulo: 0.0,
                punto_cardinal: 10,
            });
            let _ = tipo;
        } else if k == 8 {
            m.solidos.push(Solido {
                nombre: tag.clone(),
                nudos: v,
            });
        } else {
            let espesor = if tipo.to_ascii_lowercase().contains("quad") {
                nums.get(k).copied().filter(|x| *x > 0.0)
            } else {
                None
            };
            m.areas.push(Area {
                nombre: tag.clone(),
                nudos: v,
                tipo: TipoArea::Area,
                tipo_del_archivo: false,
                seccion: None,
                piso: None,
                espesor,
            });
        }
    }
    if faltan > 0 {
        m.avisos
            .push(format!("{faltan} elementos nombran nudos que no existen"));
    }
    // Los apoyos: `fix` y los `fixX/Y/Z` por cota. Los grados de libertad de OpenSees van en sus ejes: con Y
    // arriba, el 2.º es la vertical.
    let ndf3 = |r: &[bool]| -> [bool; 6] {
        let g = |k: usize| r.get(k).copied().unwrap_or(false);
        if it.ndm == 2 {
            // (ux, uy, rz) en 2D → UX, UZ, RY.
            [g(0), false, g(1), false, g(2), false]
        } else if y_arriba {
            [g(0), g(2), g(1), g(3), g(5), g(4)]
        } else {
            [g(0), g(1), g(2), g(3), g(4), g(5)]
        }
    };
    let mut apoyo_de: HashMap<usize, usize> = HashMap::new();
    let mut poner = |m: &mut ModeloEstructural, i: usize, r: [bool; 6]| {
        if !r.iter().any(|x| *x) {
            return;
        }
        match apoyo_de.get(&i) {
            Some(&k) => {
                for q in 0..6 {
                    m.apoyos[k].impedidos[q] |= r[q];
                }
            }
            None => {
                apoyo_de.insert(i, m.apoyos.len());
                m.apoyos.push(Apoyo {
                    nudo: i,
                    impedidos: r,
                    muelle: false,
                });
            }
        }
    };
    for (n, r) in &it.fijos {
        if let Some(&i) = nudo_de.get(n) {
            poner(&mut m, i, ndf3(r));
        }
    }
    for (eje, c, r) in &it.fijar_en {
        for (n, p) in &it.nudos {
            if (p[*eje] - c).abs() < 1e-6 * (1.0 + c.abs())
                && let Some(&i) = nudo_de.get(n)
            {
                poner(&mut m, i, ndf3(r));
            }
        }
    }
    // Las cargas.
    let mut tabla = Tabla::nueva("LOADS", "carga", &["Pattern", "Node / elements", "Values"]);
    for (patron, sobre, valores) in &it.cargas {
        if let Some(&i) = nudo_de.get(sobre) {
            m.cargas.push(Carga {
                patron: patron.clone(),
                sobre: Sobre::Nudo(i),
                texto: valores.clone(),
            });
        } else if sobre == "ele" {
            let w = lista(valores);
            if let Some(k) = w.iter().position(|x| x == "-ele") {
                for e in w[k + 1..].iter().take_while(|x| !x.starts_with('-')) {
                    if let Some(&b) = barra_de.get(e) {
                        m.cargas.push(Carga {
                            patron: patron.clone(),
                            sobre: Sobre::Barra(b),
                            texto: valores.clone(),
                        });
                    }
                }
            }
        }
        tabla
            .filas
            .push(vec![patron.clone(), sobre.clone(), valores.clone()]);
    }
    if !tabla.filas.is_empty() {
        m.tablas.push(tabla);
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuentas_de_expr() {
        let e = |s: &str| Expr::new(s).todo().map(|v| v.texto());
        assert_eq!(e("1 + 2*3").as_deref(), Some("7"));
        assert_eq!(e("7/2").as_deref(), Some("3"));
        assert_eq!(e("7./2").as_deref(), Some("3.5"));
        assert_eq!(e("2**3").as_deref(), Some("8"));
        assert_eq!(e("sqrt(16) + max(1, 5)").as_deref(), Some("9.0"));
        assert_eq!(e("(1 < 2) && (3 >= 3)").as_deref(), Some("1"));
        assert_eq!(e("LINEAR == \"NONLINEAR\"").as_deref(), Some("0"));
        assert_eq!(e("1 ? 4 : 5").as_deref(), Some("4"));
        assert!(e("1 +").is_none());
        assert!(e("1/0").is_none());
    }

    #[test]
    fn un_bucle_con_variables() {
        let m = leer(
            "model BasicBuilder -ndm 3 -ndf 6\nset h 3.0\nset n 3\nnode 1 0 0 0\nfix 1 1 1 1 1 1 1\nfor {set i 1} {$i <= $n} {incr i} {\n  node [expr $i+1] 0 0 [expr $i*$h]\n  element elasticBeamColumn $i $i [expr $i+1] 0.09 2e7 1e7 1e-3 6.75e-4 6.75e-4 1\n}\n",
        );
        assert_eq!(m.nudos.len(), 4);
        assert_eq!(m.barras.len(), 3);
        assert_eq!(m.nudos[3].p, [0.0, 0.0, 9.0]);
        assert_eq!(m.apoyos.len(), 1);
        assert!(
            m.secciones
                .iter()
                .any(|s| matches!(s.forma, Forma::Rectangular { h, .. } if (h - 0.3).abs() < 1e-9))
        );
    }

    #[test]
    fn un_bucle_sin_fin_se_corta() {
        let m = leer("model basic -ndm 2\nnode 1 0 0\nwhile {1} { set a 1 }\nnode 2 1 0\n");
        assert!(m.avisos.iter().any(|a| a.contains("pasos")));
        let m = leer("proc f {} { f }\nf\n");
        assert!(m.avisos.iter().any(|a| a.contains("hondo")));
    }
}
