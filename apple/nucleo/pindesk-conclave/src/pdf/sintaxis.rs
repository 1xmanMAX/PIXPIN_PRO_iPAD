//! **La sintaxis del PDF, lo justo para descifrarlo**: leer los valores
//! (con las cadenas y los nombres ya en bytes), los dos indices (la tabla
//! clasica y el flujo `/XRef`), los flujos de objetos y volver a escribirlo.
//!
//! Sigue al lector de `pindesk-pdf` (`union.rs`, puerto de `PdfUnion.kt`) y al
//! `PdfLector`/`PdfEscritura` de Android, pero guarda las cadenas
//! **descodificadas**: descifrar es cambiar sus bytes y escribirlas de nuevo.
//! Nada aqui lanza ni se cuelga con un archivo roto: da `None`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

/// Tope de elementos de una lista o un diccionario: mas es un archivo roto.
const MAX_ELEMENTOS: usize = 1_000_000;

/// Un valor de la sintaxis del PDF.
#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Nulo,
    Booleano(bool),
    /// El numero tal como venia escrito: reescribirlo con otros decimales es
    /// arriesgarse a cambiarlo.
    Numero(Vec<u8>),
    /// Sin la barra y con los `#xx` ya deshechos.
    Nombre(Vec<u8>),
    /// Los bytes de la cadena, sin delimitadores ni escapes.
    Cadena(Vec<u8>),
    Lista(Vec<Valor>),
    Dicc(Dicc),
    Ref(u32, u16),
    /// El diccionario y los datos tal cual (sin descomprimir).
    Flujo(Dicc, Vec<u8>),
}

/// Un diccionario, en el orden en que venia.
pub type Dicc = Vec<(Vec<u8>, Valor)>;

pub fn en<'a>(d: &'a Dicc, clave: &str) -> Option<&'a Valor> {
    d.iter()
        .rev()
        .find(|(k, _)| k == clave.as_bytes())
        .map(|(_, v)| v)
}

pub fn numero_de(v: Option<&Valor>) -> Option<f64> {
    match v? {
        Valor::Numero(t) => std::str::from_utf8(t).ok()?.parse::<f64>().ok(),
        _ => None,
    }
}

pub fn entero(v: Option<&Valor>) -> Option<i64> {
    numero_de(v).map(|n| n as i64)
}

pub fn nombre(v: Option<&Valor>) -> Option<&[u8]> {
    match v? {
        Valor::Nombre(n) => Some(n),
        _ => None,
    }
}

pub fn es_blanco(c: u8) -> bool {
    matches!(c, 0 | 9 | 10 | 12 | 13 | 32)
}

pub fn es_delimitador(c: u8) -> bool {
    matches!(
        c,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

pub fn buscar(b: &[u8], desde: usize, aguja: &[u8]) -> Option<usize> {
    if aguja.is_empty() || desde >= b.len() {
        return None;
    }
    b[desde..]
        .windows(aguja.len())
        .position(|w| w == aguja)
        .map(|i| desde + i)
}

fn texto_a<T: std::str::FromStr>(b: &[u8]) -> Option<T> {
    std::str::from_utf8(b).ok()?.parse().ok()
}

/// El lector de la sintaxis, sobre bytes y nunca sobre texto.
pub struct Lector<'a> {
    pub b: &'a [u8],
    pub pos: usize,
}

impl<'a> Lector<'a> {
    pub fn new(b: &'a [u8], pos: usize) -> Lector<'a> {
        Lector { b, pos }
    }

    pub fn saltar_blancos(&mut self) {
        while self.pos < self.b.len() {
            let c = self.b[self.pos];
            if es_blanco(c) {
                self.pos += 1;
            } else if c == b'%' {
                while self.pos < self.b.len() && !matches!(self.b[self.pos], b'\n' | b'\r') {
                    self.pos += 1;
                }
            } else {
                return;
            }
        }
    }

    pub fn palabra(&mut self, p: &[u8]) -> bool {
        self.saltar_blancos();
        if self.b[self.pos.min(self.b.len())..].starts_with(p) {
            let tras = self.pos + p.len();
            if tras < self.b.len() && !es_blanco(self.b[tras]) && !es_delimitador(self.b[tras]) {
                return false;
            }
            self.pos = tras;
            true
        } else {
            false
        }
    }

    /// Un numero tal como viene, y si lleva punto.
    fn numero_crudo(&mut self) -> Option<(Vec<u8>, bool)> {
        self.saltar_blancos();
        let inicio = self.pos;
        if self.pos < self.b.len() && matches!(self.b[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut digitos = 0;
        let mut punto = false;
        while self.pos < self.b.len() {
            match self.b[self.pos] {
                b'0'..=b'9' => digitos += 1,
                b'.' if !punto => punto = true,
                _ => break,
            }
            self.pos += 1;
        }
        if digitos == 0 {
            self.pos = inicio;
            return None;
        }
        Some((self.b[inicio..self.pos].to_vec(), punto))
    }

    /// Un entero sin signo (numero de objeto, generacion, desplazamiento).
    pub fn entero(&mut self) -> Option<u64> {
        let guardado = self.pos;
        match self.numero_crudo() {
            Some((t, false)) if !t.starts_with(b"-") && !t.starts_with(b"+") => texto_a(&t),
            _ => {
                self.pos = guardado;
                None
            }
        }
    }

    /// Un valor entero. `archivo` solo hace falta para la longitud de un
    /// flujo que venga como referencia.
    pub fn valor(&mut self, archivo: Option<&Archivo>, hondo: u32) -> Option<Valor> {
        if hondo > 256 {
            return None;
        }
        self.saltar_blancos();
        let c = *self.b.get(self.pos)?;
        match c {
            b'<' if self.b.get(self.pos + 1) == Some(&b'<') => self.dicc_o_flujo(archivo, hondo),
            b'<' => {
                let fin = buscar(self.b, self.pos, b">")?;
                let mut digitos: Vec<u8> = self.b[self.pos + 1..fin]
                    .iter()
                    .copied()
                    .filter(|c| c.is_ascii_hexdigit())
                    .collect();
                if digitos.len() % 2 == 1 {
                    digitos.push(b'0');
                }
                let bytes = digitos
                    .chunks(2)
                    .map(|p| (hex(p[0]) << 4) | hex(p[1]))
                    .collect();
                self.pos = fin + 1;
                Some(Valor::Cadena(bytes))
            }
            b'(' => Some(Valor::Cadena(self.literal())),
            b'[' => {
                self.pos += 1;
                let mut v = Vec::new();
                loop {
                    self.saltar_blancos();
                    match self.b.get(self.pos) {
                        None => break,
                        Some(b']') => {
                            self.pos += 1;
                            break;
                        }
                        _ => {}
                    }
                    v.push(self.valor(archivo, hondo + 1)?);
                    if v.len() > MAX_ELEMENTOS {
                        return None;
                    }
                }
                Some(Valor::Lista(v))
            }
            b'/' => {
                self.pos += 1;
                let inicio = self.pos;
                while self.pos < self.b.len()
                    && !es_blanco(self.b[self.pos])
                    && !es_delimitador(self.b[self.pos])
                {
                    self.pos += 1;
                }
                Some(Valor::Nombre(deshacer_almohadillas(
                    &self.b[inicio..self.pos],
                )))
            }
            b']' | b'>' | b')' | b'}' => None,
            _ => {
                if self.palabra(b"true") {
                    return Some(Valor::Booleano(true));
                }
                if self.palabra(b"false") {
                    return Some(Valor::Booleano(false));
                }
                if self.palabra(b"null") {
                    return Some(Valor::Nulo);
                }
                let (texto, punto) = self.numero_crudo()?;
                if !punto && !texto.starts_with(b"-") && !texto.starts_with(b"+") {
                    // `12 0 R` es una referencia; `12 0` a secas, dos numeros.
                    let guardado = self.pos;
                    if let Some(g) = self.entero()
                        && self.palabra(b"R")
                    {
                        return Some(Valor::Ref(texto_a(&texto)?, u16::try_from(g).ok()?));
                    }
                    self.pos = guardado;
                }
                Some(Valor::Numero(texto))
            }
        }
    }

    /// Una cadena literal `( ... )`, con sus escapes deshechos.
    fn literal(&mut self) -> Vec<u8> {
        self.pos += 1;
        let mut out = Vec::new();
        let mut nivel = 1;
        while self.pos < self.b.len() {
            let c = self.b[self.pos];
            self.pos += 1;
            match c {
                b'\\' => {
                    let Some(&e) = self.b.get(self.pos) else {
                        break;
                    };
                    self.pos += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' => {
                            // Una linea partida: el salto no cuenta.
                            if self.b.get(self.pos) == Some(&b'\n') {
                                self.pos += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut v = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.b.get(self.pos) {
                                    Some(&d @ b'0'..=b'7') => {
                                        v = v * 8 + (d - b'0') as u32;
                                        self.pos += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push(v as u8);
                        }
                        otro => out.push(otro),
                    }
                }
                b'(' => {
                    nivel += 1;
                    out.push(c);
                }
                b')' => {
                    nivel -= 1;
                    if nivel == 0 {
                        break;
                    }
                    out.push(c);
                }
                b'\r' => {
                    // Un fin de linea dentro de la cadena es un `\n`.
                    if self.b.get(self.pos) == Some(&b'\n') {
                        self.pos += 1;
                    }
                    out.push(b'\n');
                }
                _ => out.push(c),
            }
        }
        out
    }

    fn dicc_o_flujo(&mut self, archivo: Option<&Archivo>, hondo: u32) -> Option<Valor> {
        self.pos += 2;
        let mut d: Dicc = Vec::new();
        loop {
            self.saltar_blancos();
            if self.pos >= self.b.len() {
                return None;
            }
            if self.b[self.pos..].starts_with(b">>") {
                self.pos += 2;
                break;
            }
            let Valor::Nombre(k) = self.valor(archivo, hondo + 1)? else {
                return None;
            };
            // Un valor que falta (`/Clave >>`) se lee como nulo, como hacen
            // los lectores con los archivos remendados.
            self.saltar_blancos();
            let v = if self.b[self.pos.min(self.b.len())..].starts_with(b">>") {
                Valor::Nulo
            } else {
                self.valor(archivo, hondo + 1)?
            };
            d.push((k, v));
            if d.len() > MAX_ELEMENTOS {
                return None;
            }
        }
        let guardado = self.pos;
        if !self.palabra(b"stream") {
            self.pos = guardado;
            return Some(Valor::Dicc(d));
        }
        // Tras `stream` va un salto (o retorno y salto) y luego los datos.
        if self.b.get(self.pos) == Some(&b'\r') {
            self.pos += 1;
        }
        if self.b.get(self.pos) == Some(&b'\n') {
            self.pos += 1;
        }
        let inicio = self.pos;
        let declarado = match en(&d, "Length") {
            Some(Valor::Ref(n, _)) => archivo.and_then(|a| entero(a.objeto(*n).as_ref())),
            v => entero(v),
        };
        // **La longitud declarada no se cree a ciegas**: se comprueba que
        // detras venga `endstream`.
        let fin = match declarado {
            Some(l)
                if l >= 0 && inicio + l as usize <= self.b.len() && {
                    let mut i = inicio + l as usize;
                    while i < self.b.len() && es_blanco(self.b[i]) && i < inicio + l as usize + 4 {
                        i += 1;
                    }
                    self.b[i..].starts_with(b"endstream")
                } =>
            {
                inicio + l as usize
            }
            _ => {
                let f = buscar(self.b, inicio, b"endstream")?;
                let mut f2 = f;
                if f2 > inicio && self.b[f2 - 1] == b'\n' {
                    f2 -= 1;
                }
                if f2 > inicio && self.b[f2 - 1] == b'\r' {
                    f2 -= 1;
                }
                f2
            }
        };
        let datos = self.b[inicio..fin].to_vec();
        self.pos = fin;
        self.palabra(b"endstream");
        Some(Valor::Flujo(d, datos))
    }
}

fn hex(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 0,
    }
}

fn deshacer_almohadillas(n: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(n.len());
    let mut i = 0;
    while i < n.len() {
        if n[i] == b'#'
            && i + 2 < n.len()
            && n[i + 1].is_ascii_hexdigit()
            && n[i + 2].is_ascii_hexdigit()
        {
            out.push((hex(n[i + 1]) << 4) | hex(n[i + 2]));
            i += 3;
        } else {
            out.push(n[i]);
            i += 1;
        }
    }
    out
}

/// Donde esta un objeto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    /// Escrito suelto, en ese desplazamiento.
    Suelto(usize),
    /// Dentro del flujo de objetos `paquete`, en la posicion `indice`.
    Empaquetado { paquete: u32, indice: u32 },
}

/// Un flujo de objetos ya descomprimido: sus datos y, por objeto, su numero
/// y donde empieza.
pub struct Paquete {
    pub datos: Vec<u8>,
    pub objetos: Vec<(u32, usize)>,
}

/// Un PDF leido lo justo para ir a buscar sus objetos.
pub struct Archivo<'a> {
    pub bytes: &'a [u8],
    pub indice: BTreeMap<u32, Sitio>,
    /// El trailer mas nuevo (o el diccionario del indice comprimido mas nuevo).
    pub trailer: Dicc,
    paquetes: RefCell<HashMap<u32, Option<Rc<Paquete>>>>,
}

impl<'a> Archivo<'a> {
    /// **El lector estricto**: por el `startxref` y los indices, como dicen.
    /// `None` si no cuadran.
    pub fn leer(bytes: &'a [u8]) -> Option<Archivo<'a>> {
        if buscar(bytes, 0, b"%PDF-").is_none_or(|i| i > 1024) {
            return None;
        }
        let mut a = Archivo::vacio(bytes);
        a.leer_indices()?;
        if a.indice.is_empty() {
            return None;
        }
        Some(a)
    }

    fn vacio(bytes: &'a [u8]) -> Archivo<'a> {
        Archivo {
            bytes,
            indice: BTreeMap::new(),
            trailer: Vec::new(),
            paquetes: RefCell::new(HashMap::new()),
        }
    }

    /// Un archivo con el indice y la cola que se le den (los rehechos).
    pub fn con(bytes: &'a [u8], indice: BTreeMap<u32, Sitio>, trailer: Dicc) -> Archivo<'a> {
        Archivo {
            indice,
            trailer,
            ..Archivo::vacio(bytes)
        }
    }

    fn leer_indices(&mut self) -> Option<()> {
        let sx = self.bytes.windows(9).rposition(|w| w == b"startxref")?;
        let mut l = Lector::new(self.bytes, sx + 9);
        let inicio = l.entero()? as usize;
        let mut cola = vec![inicio];
        let mut vistos = HashSet::new();
        // Lo libre en una revision nueva no lo resucita una vieja.
        let mut libres = HashSet::new();
        let mut primero = true;
        while let Some(off) = cola.pop() {
            if off >= self.bytes.len() || !vistos.insert(off) || vistos.len() > 512 {
                continue;
            }
            let mut l = Lector::new(self.bytes, off);
            l.saltar_blancos();
            let trailer = if self.bytes[l.pos..].starts_with(b"xref") {
                l.pos += 4;
                self.tabla_clasica(&mut l, &mut libres)?;
                if !l.palabra(b"trailer") {
                    return None;
                }
                let Valor::Dicc(d) = l.valor(None, 0)? else {
                    return None;
                };
                d
            } else {
                let (_, _, v) = objeto_en(self.bytes, off, None)?;
                let Valor::Flujo(d, datos) = v else {
                    return None;
                };
                if nombre(en(&d, "Type")) != Some(b"XRef") {
                    return None;
                }
                self.flujo_de_indice(&d, &datos, &mut libres)?;
                d
            };
            if primero {
                self.trailer = trailer.clone();
                primero = false;
            }
            // Los mas viejos despues: lo ya puesto (mas nuevo) manda. El
            // `/XRefStm` de un hibrido va antes que su `/Prev`.
            if let Some(p) = entero(en(&trailer, "Prev")) {
                cola.push(p as usize);
            }
            if let Some(p) = entero(en(&trailer, "XRefStm")) {
                cola.push(p as usize);
            }
        }
        Some(())
    }

    fn tabla_clasica(&mut self, l: &mut Lector, libres: &mut HashSet<u32>) -> Option<()> {
        loop {
            let guardado = l.pos;
            let (Some(desde), Some(cuantos)) = (l.entero(), l.entero()) else {
                l.pos = guardado;
                return Some(());
            };
            for i in 0..cuantos {
                let off = l.entero()?;
                let _gen = l.entero()?;
                l.saltar_blancos();
                let marca = *self.bytes.get(l.pos)?;
                l.pos += 1;
                let n = u32::try_from(desde + i).ok()?;
                if self.indice.contains_key(&n) || libres.contains(&n) {
                    continue;
                }
                if marca == b'n' && off > 0 {
                    self.indice.insert(n, Sitio::Suelto(off as usize));
                } else if marca == b'f' {
                    libres.insert(n);
                }
            }
        }
    }

    fn flujo_de_indice(&mut self, d: &Dicc, datos: &[u8], libres: &mut HashSet<u32>) -> Option<()> {
        let datos = descodificar(d, datos)?;
        let w: Vec<usize> = match en(d, "W") {
            Some(Valor::Lista(l)) => l
                .iter()
                .map(|v| entero(Some(v)).unwrap_or(0).max(0) as usize)
                .collect(),
            _ => return None,
        };
        if w.len() < 3 || w.iter().any(|&x| x > 8) {
            return None;
        }
        let tamano = entero(en(d, "Size")).unwrap_or(0);
        let tramos: Vec<(i64, i64)> = match en(d, "Index") {
            Some(Valor::Lista(l)) => l
                .chunks(2)
                .filter_map(|p| Some((entero(p.first())?, entero(p.get(1))?)))
                .collect(),
            _ => vec![(0, tamano)],
        };
        let paso = w[0] + w[1] + w[2];
        if paso == 0 {
            return None;
        }
        let campo = |fila: &[u8], desde: usize, ancho: usize| -> u64 {
            fila[desde..desde + ancho]
                .iter()
                .fold(0u64, |acc, &b| (acc << 8) | b as u64)
        };
        let mut fila = 0usize;
        for (desde, cuantos) in tramos {
            for i in 0..cuantos.max(0) {
                let Some(f) = datos.get(fila * paso..(fila + 1) * paso) else {
                    return Some(());
                };
                fila += 1;
                let tipo = if w[0] == 0 { 1 } else { campo(f, 0, w[0]) };
                let b = campo(f, w[0], w[1]);
                let c = campo(f, w[0] + w[1], w[2]);
                let Ok(n) = u32::try_from(desde + i) else {
                    continue;
                };
                if self.indice.contains_key(&n) || libres.contains(&n) {
                    continue;
                }
                match tipo {
                    0 => {
                        libres.insert(n);
                    }
                    1 if b > 0 => {
                        self.indice.insert(n, Sitio::Suelto(b as usize));
                    }
                    2 => {
                        self.indice.insert(
                            n,
                            Sitio::Empaquetado {
                                paquete: b as u32,
                                indice: c as u32,
                            },
                        );
                    }
                    _ => {}
                }
            }
        }
        Some(())
    }

    /// El objeto `n` tal como esta en el archivo (sin descifrar).
    pub fn objeto(&self, n: u32) -> Option<Valor> {
        match *self.indice.get(&n)? {
            Sitio::Suelto(off) => objeto_en(self.bytes, off, Some(self))
                .filter(|(m, _, _)| *m == n)
                .map(|(_, _, v)| v),
            Sitio::Empaquetado { paquete, indice } => {
                let p = self.paquete(paquete)?;
                let (_, inicio) = *p.objetos.get(indice as usize)?;
                Lector::new(&p.datos, inicio).valor(None, 0)
            }
        }
    }

    /// Un flujo de objetos, abierto (sin descifrar: para un archivo en claro).
    fn paquete(&self, n: u32) -> Option<Rc<Paquete>> {
        if let Some(p) = self.paquetes.borrow().get(&n) {
            return p.clone();
        }
        let p = match self.objeto(n) {
            Some(Valor::Flujo(d, datos)) => abrir_paquete(&d, &datos).map(Rc::new),
            _ => None,
        };
        self.paquetes.borrow_mut().insert(n, p.clone());
        p
    }

    pub fn resolver(&self, v: Option<&Valor>) -> Option<Valor> {
        match v? {
            Valor::Ref(n, _) => self.objeto(*n),
            otro => Some(otro.clone()),
        }
    }

    pub fn dicc_de(&self, v: Option<&Valor>) -> Option<Dicc> {
        match self.resolver(v)? {
            Valor::Dicc(d) | Valor::Flujo(d, _) => Some(d),
            _ => None,
        }
    }

    /// Si la cola dice `/Encrypt`.
    pub fn cifrado(&self) -> bool {
        en(&self.trailer, "Encrypt").is_some()
    }

    pub fn raiz(&self) -> Option<Dicc> {
        self.dicc_de(en(&self.trailer, "Root"))
    }

    /// Los numeros de objeto de las paginas, en orden.
    pub fn paginas(&self) -> Vec<u32> {
        let mut salida = Vec::new();
        let Some(raiz) = self.raiz() else {
            return salida;
        };
        let Some(Valor::Ref(n, _)) = en(&raiz, "Pages") else {
            return salida;
        };
        let mut pila = vec![*n];
        let mut vistos = HashSet::new();
        while let Some(n) = pila.pop() {
            if !vistos.insert(n) || vistos.len() > MAX_ELEMENTOS {
                continue;
            }
            let Some(d) = self.dicc_de(Some(&Valor::Ref(n, 0))) else {
                continue;
            };
            match self.resolver(en(&d, "Kids")) {
                Some(Valor::Lista(hijos)) => {
                    for h in hijos.iter().rev() {
                        if let Valor::Ref(k, _) = h {
                            pila.push(*k);
                        }
                    }
                }
                _ => salida.push(n),
            }
        }
        salida
    }
}

/// Lee `N G obj <valor>` en `off`: numero, generacion y valor.
pub fn objeto_en(b: &[u8], off: usize, archivo: Option<&Archivo>) -> Option<(u32, u16, Valor)> {
    if off >= b.len() {
        return None;
    }
    let mut l = Lector::new(b, off);
    let n = u32::try_from(l.entero()?).ok()?;
    let g = u16::try_from(l.entero()?).ok()?;
    if !l.palabra(b"obj") {
        return None;
    }
    let v = l.valor(archivo, 0)?;
    Some((n, g, v))
}

/// Un flujo de objetos (`/Type /ObjStm`), ya en claro: su tabla.
pub fn abrir_paquete(d: &Dicc, crudo: &[u8]) -> Option<Paquete> {
    let datos = descodificar(d, crudo)?;
    let cuantos = entero(en(d, "N"))?.clamp(0, MAX_ELEMENTOS as i64) as usize;
    let primero = entero(en(d, "First"))?.max(0) as usize;
    let mut l = Lector::new(&datos, 0);
    let mut objetos = Vec::with_capacity(cuantos);
    for _ in 0..cuantos {
        let n = u32::try_from(l.entero()?).ok()?;
        let o = l.entero()? as usize;
        objetos.push((n, primero + o));
    }
    Some(Paquete { datos, objetos })
}

/// Los datos de un flujo sin su filtro. Solo Flate (con o sin predictor
/// PNG) o sin filtro: es lo que llevan los indices y los flujos de objetos.
pub fn descodificar(d: &Dicc, datos: &[u8]) -> Option<Vec<u8>> {
    let filtros: Vec<Vec<u8>> = match en(d, "Filter") {
        None | Some(Valor::Nulo) => Vec::new(),
        Some(Valor::Nombre(n)) => vec![n.clone()],
        Some(Valor::Lista(l)) => l
            .iter()
            .filter_map(|v| match v {
                Valor::Nombre(n) => Some(n.clone()),
                _ => None,
            })
            .collect(),
        _ => return None,
    };
    let mut salida = datos.to_vec();
    for f in &filtros {
        if f != b"FlateDecode" && f != b"Fl" {
            return None;
        }
        let mut z = flate2::read::ZlibDecoder::new(&salida[..]);
        let mut fuera = Vec::new();
        // Un flujo cortado al final aun da lo que llevaba: se acepta si salio algo.
        if z.read_to_end(&mut fuera).is_err() && fuera.is_empty() {
            return None;
        }
        salida = fuera;
    }
    let parametros = match en(d, "DecodeParms") {
        Some(Valor::Dicc(p)) => Some(p.clone()),
        Some(Valor::Lista(l)) => l.iter().find_map(|v| match v {
            Valor::Dicc(p) => Some(p.clone()),
            _ => None,
        }),
        _ => None,
    };
    if let Some(p) = parametros {
        let predictor = entero(en(&p, "Predictor")).unwrap_or(1);
        if predictor >= 10 {
            let columnas = entero(en(&p, "Columns")).unwrap_or(1).max(1) as usize;
            salida = deshacer_png(&salida, columnas)?;
        } else if predictor != 1 {
            return None;
        }
    }
    Some(salida)
}

/// El predictor PNG de los indices: cada fila lleva delante su tipo.
fn deshacer_png(datos: &[u8], columnas: usize) -> Option<Vec<u8>> {
    let fila = columnas + 1;
    let mut salida = Vec::with_capacity(datos.len());
    let mut arriba = vec![0u8; columnas];
    for f in datos.chunks(fila) {
        if f.len() < fila {
            break;
        }
        let tipo = f[0];
        let mut actual = f[1..].to_vec();
        for i in 0..columnas {
            let izq = if i > 0 { actual[i - 1] } else { 0 };
            let sup = arriba[i];
            let sup_izq = if i > 0 { arriba[i - 1] } else { 0 };
            actual[i] = match tipo {
                0 => actual[i],
                1 => actual[i].wrapping_add(izq),
                2 => actual[i].wrapping_add(sup),
                3 => actual[i].wrapping_add(((izq as u16 + sup as u16) / 2) as u8),
                4 => {
                    let p = izq as i16 + sup as i16 - sup_izq as i16;
                    let (pa, pb, pc) = (
                        (p - izq as i16).abs(),
                        (p - sup as i16).abs(),
                        (p - sup_izq as i16).abs(),
                    );
                    let pred = if pa <= pb && pa <= pc {
                        izq
                    } else if pb <= pc {
                        sup
                    } else {
                        sup_izq
                    };
                    actual[i].wrapping_add(pred)
                }
                _ => return None,
            };
        }
        salida.extend_from_slice(&actual);
        arriba = actual;
    }
    Some(salida)
}

// ---------------------------------------------------------------- Escribir

/// Un valor en la sintaxis del PDF (el `PdfEscritura.serializar` de Android).
pub fn serializar(v: &Valor, s: &mut Vec<u8>) {
    match v {
        Valor::Nulo => s.extend_from_slice(b"null"),
        Valor::Booleano(true) => s.extend_from_slice(b"true"),
        Valor::Booleano(false) => s.extend_from_slice(b"false"),
        Valor::Numero(t) => s.extend_from_slice(t),
        Valor::Cadena(b) => escribir_cadena(b, s),
        Valor::Nombre(n) => escribir_nombre(n, s),
        Valor::Lista(l) => {
            s.push(b'[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    s.push(b' ');
                }
                serializar(x, s);
            }
            s.push(b']');
        }
        Valor::Dicc(d) => escribir_dicc(d, s),
        Valor::Ref(n, g) => s.extend_from_slice(format!("{n} {g} R").as_bytes()),
        Valor::Flujo(d, datos) => {
            let mut d: Dicc = d.iter().filter(|(k, _)| k != b"Length").cloned().collect();
            d.push((
                b"Length".to_vec(),
                Valor::Numero(datos.len().to_string().into_bytes()),
            ));
            escribir_dicc(&d, s);
            s.extend_from_slice(b"\nstream\n");
            s.extend_from_slice(datos);
            s.extend_from_slice(b"\nendstream");
        }
    }
}

fn escribir_dicc(d: &Dicc, s: &mut Vec<u8>) {
    s.extend_from_slice(b"<<");
    for (k, v) in d {
        escribir_nombre(k, s);
        s.push(b' ');
        serializar(v, s);
        s.push(b' ');
    }
    s.extend_from_slice(b">>");
}

fn escribir_nombre(n: &[u8], s: &mut Vec<u8>) {
    s.push(b'/');
    for &c in n {
        if c <= 0x20 || c >= 0x7F || c == b'#' || es_delimitador(c) {
            s.extend_from_slice(format!("#{c:02X}").as_bytes());
        } else {
            s.push(c);
        }
    }
}

/// Una cadena: literal, con sus escapes, salvo que sea casi toda binaria
/// (entonces en hexadecimal, que no hay salto de linea que la estropee).
fn escribir_cadena(b: &[u8], s: &mut Vec<u8>) {
    let raros = b
        .iter()
        .filter(|&&c| c < 0x20 && !matches!(c, b'\n' | b'\t'))
        .count();
    if raros * 4 > b.len() {
        s.push(b'<');
        for c in b {
            s.extend_from_slice(format!("{c:02X}").as_bytes());
        }
        s.push(b'>');
        return;
    }
    s.push(b'(');
    for &c in b {
        match c {
            b'(' | b')' | b'\\' => {
                s.push(b'\\');
                s.push(c);
            }
            b'\r' => s.extend_from_slice(b"\\r"),
            b'\n' => s.extend_from_slice(b"\\n"),
            _ => s.push(c),
        }
    }
    s.push(b')');
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn leer(t: &str) -> Valor {
        Lector::new(t.as_bytes(), 0).valor(None, 0).unwrap()
    }

    #[test]
    fn cadenas_con_escapes_y_en_hexadecimal() {
        assert_eq!(leer("(a\\(b\\)c\\\\)"), Valor::Cadena(b"a(b)c\\".to_vec()));
        assert_eq!(leer("(\\101\\n)"), Valor::Cadena(b"A\n".to_vec()));
        assert_eq!(leer("(a(b)c)"), Valor::Cadena(b"a(b)c".to_vec()));
        assert_eq!(leer("<48 6 9>"), Valor::Cadena(b"Hi".to_vec()));
        assert_eq!(leer("<4>"), Valor::Cadena(vec![0x40]));
    }

    #[test]
    fn nombres_referencias_y_numeros() {
        assert_eq!(leer("/A#20B"), Valor::Nombre(b"A B".to_vec()));
        assert_eq!(leer("12 0 R"), Valor::Ref(12, 0));
        assert_eq!(leer("-3.5"), Valor::Numero(b"-3.5".to_vec()));
        assert_eq!(leer("[1 2 R]"), Valor::Lista(vec![Valor::Ref(1, 2)]));
    }

    #[test]
    fn lo_escrito_se_vuelve_a_leer_igual() {
        for v in [
            Valor::Cadena((0u8..=255).collect()),
            Valor::Cadena(b"(par\\entesis)\r\n".to_vec()),
            Valor::Nombre(b"Con espacio#".to_vec()),
            Valor::Dicc(vec![(
                b"K".to_vec(),
                Valor::Lista(vec![Valor::Booleano(true), Valor::Nulo]),
            )]),
        ] {
            let mut s = Vec::new();
            serializar(&v, &mut s);
            assert_eq!(Lector::new(&s, 0).valor(None, 0).unwrap(), v);
        }
    }
}
