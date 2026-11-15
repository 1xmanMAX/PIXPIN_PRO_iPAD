//! **El indice**: una pasada por el archivo que apunta, de cada entidad
//! `#id=TIPO(…);`, su numero, su tipo y donde empiezan sus atributos (12
//! bytes por entidad). Nada mas se decodifica: los atributos se leen cuando
//! alguien los pide. Asi un IFC de 500 MB se abre sin crear millones de
//! objetos.
//!
//! Con la feature `hilos`, la pasada se reparte en trozos: cada hilo empieza
//! en el primer `;` seguido de `#n=` despues de su corte. Como un texto
//! podria contener eso mismo, al final se comprueba que cada trozo termino
//! justo donde empezo el siguiente; si no, se repite todo en un hilo.

use std::collections::HashMap;

use crate::error::Error;
use crate::geom::dispersion::{self, Mapa};

/// Una entidad del archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Registro {
    pub id: u32,
    /// Indice en [`Indice::tipos`].
    pub tipo: u32,
    /// Byte del `(` que abre sus atributos.
    pub inicio: u32,
}

/// Lo que se apunto al indexar.
#[derive(Debug, Default)]
pub struct Indice {
    /// En el orden del archivo.
    pub registros: Vec<Registro>,
    /// Los nombres de tipo, en mayusculas (`IFCWALL`).
    pub tipos: Vec<Box<str>>,
    /// De cada tipo, sus registros (indices en `registros`).
    pub por_tipo: Vec<Vec<u32>>,
    tabla: Tabla,
    /// Entidades que no se entendieron (se saltan) y la primera, para el informe.
    pub entidades_rotas: usize,
    pub primera_rota: Option<(usize, String)>,
    /// `#n` repetidos (vale el primero).
    pub repetidos: usize,
}

#[derive(Debug, Default)]
enum Tabla {
    #[default]
    Vacia,
    /// Ids casi seguidos (lo normal): `densa[id]` = registro.
    Densa(Vec<u32>),
    Dispersa(Mapa<u32, u32>),
}

const NADA: u32 = u32::MAX;

/// Lo que se acepta al abrir.
#[derive(Debug, Clone)]
pub struct Limites {
    /// Bytes del archivo (los desplazamientos son de 32 bits: menos de 4 GiB).
    pub bytes: usize,
    /// Numero de entidades.
    pub entidades: usize,
}

impl Default for Limites {
    fn default() -> Self {
        Limites {
            bytes: u32::MAX as usize,
            entidades: 200_000_000,
        }
    }
}

impl Indice {
    /// El registro de `#id`.
    pub fn buscar(&self, id: u32) -> Option<&Registro> {
        let k = match &self.tabla {
            Tabla::Vacia => return None,
            Tabla::Densa(d) => *d.get(id as usize)?,
            Tabla::Dispersa(m) => *m.get(&id)?,
        };
        if k == NADA {
            return None;
        }
        self.registros.get(k as usize)
    }

    /// El numero de tipo de un nombre (en mayusculas).
    pub fn tipo_de_nombre(&self, nombre: &str) -> Option<u32> {
        self.tipos
            .iter()
            .position(|t| t.as_ref() == nombre)
            .map(|k| k as u32)
    }

    pub fn nombre_de_tipo(&self, tipo: u32) -> &str {
        self.tipos
            .get(tipo as usize)
            .map(|s| s.as_ref())
            .unwrap_or("")
    }
}

/// Un trozo indexado por un hilo: sus registros con tipos locales.
#[derive(Default)]
struct Trozo<'a> {
    registros: Vec<Registro>,
    tipos: Vec<&'a [u8]>,
    mapa: Mapa<&'a [u8], u32>,
    /// El tipo de la entidad anterior.
    ultimo: Option<(&'a [u8], u32)>,
    rotas: usize,
    primera_rota: Option<(usize, String)>,
    /// Donde quedo: el `#` de la primera entidad que ya no le toca, o el final.
    fin: usize,
    endsec: bool,
}

impl<'a> Trozo<'a> {
    fn tipo(&mut self, nombre: &'a [u8]) -> u32 {
        // Las entidades de un tipo suelen ir seguidas: el ultimo, sin mapa.
        if let Some((n, k)) = self.ultimo
            && n == nombre
        {
            return k;
        }
        let k = match self.mapa.get(nombre) {
            Some(&k) => k,
            None => {
                let k = self.tipos.len() as u32;
                self.tipos.push(nombre);
                self.mapa.insert(nombre, k);
                k
            }
        };
        self.ultimo = Some((nombre, k));
        k
    }

    fn rota(&mut self, pos: usize, m: &str) {
        self.rotas += 1;
        if self.primera_rota.is_none() {
            self.primera_rota = Some((pos, m.to_owned()));
        }
    }
}

fn es_blanco(c: u8) -> bool {
    matches!(c, b' ' | b'\n' | b'\r' | b'\t')
}

/// Salta blancos y comentarios.
pub(crate) fn blancos(b: &[u8], mut i: usize) -> usize {
    loop {
        while i < b.len() && es_blanco(b[i]) {
            i += 1;
        }
        if b.get(i) == Some(&b'/') && b.get(i + 1) == Some(&b'*') {
            i = match b[i + 2..].windows(2).position(|w| w == b"*/") {
                Some(k) => i + 2 + k + 2,
                None => b.len(),
            };
            continue;
        }
        return i;
    }
}

/// El `;` que cierra lo que empieza en `i` (los de dentro de un texto no
/// cuentan). `None` si el archivo se acaba antes.
pub(crate) fn fin_de_sentencia(b: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let k = b.get(i..)?.iter().position(|&c| c == b';' || c == b'\'')?;
        i += k;
        if b[i] == b';' {
            return Some(i);
        }
        // Un texto: hasta la comilla que no va seguida de otra.
        i += 1;
        loop {
            let k = b.get(i..)?.iter().position(|&c| c == b'\'')?;
            i += k + 1;
            if b.get(i) == Some(&b'\'') {
                i += 1;
            } else {
                break;
            }
        }
    }
}

fn palabra(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
        i += 1;
    }
    i
}

/// Indexa desde `i` las entidades que empiezan antes de `hasta`.
fn escanear<'a>(b: &'a [u8], mut i: usize, hasta: usize, t: &mut Trozo<'a>) {
    loop {
        i = blancos(b, i);
        if i >= b.len() || i >= hasta {
            t.fin = i.min(b.len());
            return;
        }
        if b[i] != b'#' {
            if b[i..].starts_with(b"ENDSEC") {
                t.fin = i;
                t.endsec = true;
                return;
            }
            // Basura: hasta el siguiente `;`.
            t.rota(i, "se esperaba «#»");
            match fin_de_sentencia(b, i) {
                Some(f) => {
                    i = f + 1;
                    continue;
                }
                None => {
                    t.fin = b.len();
                    return;
                }
            }
        }
        let ini = i;
        i += 1;
        let mut id: u64 = 0;
        let d0 = i;
        while i < b.len() && b[i].is_ascii_digit() && id <= u64::from(u32::MAX) {
            id = id * 10 + u64::from(b[i] - b'0');
            i += 1;
        }
        let mut ok = i > d0 && id <= u64::from(u32::MAX);
        i = blancos(b, i);
        ok &= b.get(i) == Some(&b'=');
        i = blancos(b, i + 1);
        // `#1=(IFCA(...)IFCB(...));`: instancia compleja (mapeo externo). Se
        // apunta con el tipo vacio; nadie la usa en IFC.
        let (tipo_ini, tipo_fin) = if b.get(i) == Some(&b'(') {
            (i, i)
        } else {
            let f = palabra(b, i);
            (i, f)
        };
        ok &= tipo_fin > tipo_ini || b.get(i) == Some(&b'(');
        let abre = blancos(b, tipo_fin);
        ok &= b.get(abre) == Some(&b'(');
        let Some(fin) = fin_de_sentencia(b, if ok { abre } else { ini }) else {
            if ok {
                t.rota(ini, "entidad sin «;» final");
            }
            t.fin = b.len();
            return;
        };
        if ok {
            let tipo = t.tipo(&b[tipo_ini..tipo_fin]);
            t.registros.push(Registro {
                id: id as u32,
                tipo,
                inicio: abre as u32,
            });
        } else {
            t.rota(ini, "entidad mal escrita");
        }
        i = fin + 1;
    }
}

/// Desde `i`, el primer `#` de una entidad (`;` blancos `#n=`).
fn sincronizar(b: &[u8], mut i: usize, hasta: usize) -> Option<usize> {
    while i < hasta {
        let k = b[i..hasta].iter().position(|&c| c == b';')?;
        let j = blancos(b, i + k + 1);
        if b.get(j) == Some(&b'#') {
            let d = j + 1;
            let mut e = d;
            while e < b.len() && b[e].is_ascii_digit() {
                e += 1;
            }
            if e > d && b.get(blancos(b, e)) == Some(&b'=') {
                return Some(j);
            }
        }
        i += k + 1;
    }
    None
}

/// Indexa la seccion DATA que empieza en `datos`.
pub fn indexar(b: &[u8], datos: usize, lim: &Limites) -> Result<Indice, Error> {
    if b.len() > lim.bytes {
        return Err(Error::Limite(format!(
            "el archivo tiene {} bytes (maximo {})",
            b.len(),
            lim.bytes
        )));
    }
    let trozos = trozos(b, datos);
    unir(b, trozos, lim)
}

fn hilos_para(bytes: usize) -> usize {
    #[cfg(all(feature = "hilos", not(target_family = "wasm")))]
    {
        if bytes < 8 << 20 {
            return 1;
        }
        let n = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        n.clamp(1, 16).min(bytes / (4 << 20)).max(1)
    }
    #[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
    {
        let _ = bytes;
        1
    }
}

fn trozos(b: &[u8], datos: usize) -> Vec<Trozo<'_>> {
    let n = hilos_para(b.len().saturating_sub(datos));
    if n > 1 {
        let largo = (b.len() - datos) / n;
        let mut cortes = vec![datos];
        for k in 1..n {
            let c = datos + k * largo;
            match sincronizar(b, c, b.len()) {
                Some(s) if s > *cortes.last().unwrap_or(&0) => cortes.push(s),
                _ => break,
            }
        }
        if cortes.len() > 1 {
            let res = escanear_en_hilos(b, &cortes);
            // Cada trozo debe acabar donde empieza el siguiente.
            let alineados = res
                .iter()
                .zip(cortes.iter().skip(1))
                .all(|(t, &s)| t.fin == s && !t.endsec);
            if alineados {
                return res;
            }
        }
    }
    let mut t = Trozo::default();
    escanear(b, datos, usize::MAX, &mut t);
    vec![t]
}

#[cfg(all(feature = "hilos", not(target_family = "wasm")))]
fn escanear_en_hilos<'a>(b: &'a [u8], cortes: &[usize]) -> Vec<Trozo<'a>> {
    std::thread::scope(|s| {
        let manos: Vec<_> = (0..cortes.len())
            .map(|k| {
                let ini = cortes[k];
                let hasta = cortes.get(k + 1).copied().unwrap_or(usize::MAX);
                s.spawn(move || {
                    let mut t = Trozo::default();
                    escanear(b, ini, hasta, &mut t);
                    t
                })
            })
            .collect();
        manos
            .into_iter()
            .map(|m| m.join().unwrap_or_default())
            .collect()
    })
}

#[cfg(not(all(feature = "hilos", not(target_family = "wasm"))))]
fn escanear_en_hilos<'a>(b: &'a [u8], cortes: &[usize]) -> Vec<Trozo<'a>> {
    let _ = (b, cortes);
    Vec::new()
}

fn unir(_b: &[u8], trozos: Vec<Trozo<'_>>, lim: &Limites) -> Result<Indice, Error> {
    let total: usize = trozos.iter().map(|t| t.registros.len()).sum();
    if total > lim.entidades {
        return Err(Error::Limite(format!(
            "{total} entidades (maximo {})",
            lim.entidades
        )));
    }
    let mut ix = Indice::default();
    let mut global: HashMap<Box<str>, u32> = HashMap::new();
    ix.registros.reserve_exact(total);
    for t in trozos {
        let remap: Vec<u32> = t
            .tipos
            .iter()
            .map(|n| {
                let nombre: Box<str> = String::from_utf8_lossy(n).to_ascii_uppercase().into();
                if let Some(&k) = global.get(&nombre) {
                    return k;
                }
                let k = ix.tipos.len() as u32;
                ix.tipos.push(nombre.clone());
                global.insert(nombre, k);
                k
            })
            .collect();
        ix.entidades_rotas += t.rotas;
        if ix.primera_rota.is_none() {
            ix.primera_rota = t.primera_rota;
        }
        ix.registros.extend(t.registros.into_iter().map(|mut r| {
            r.tipo = remap.get(r.tipo as usize).copied().unwrap_or(0);
            r
        }));
    }
    // De cada tipo, sus registros.
    let mut cuenta = vec![0usize; ix.tipos.len()];
    for r in &ix.registros {
        cuenta[r.tipo as usize] += 1;
    }
    ix.por_tipo = cuenta.iter().map(|&c| Vec::with_capacity(c)).collect();
    for (k, r) in ix.registros.iter().enumerate() {
        ix.por_tipo[r.tipo as usize].push(k as u32);
    }
    // De cada id, su registro.
    let max = ix.registros.iter().map(|r| r.id).max().unwrap_or(0) as usize;
    let n = ix.registros.len();
    if max <= n.saturating_mul(3).saturating_add(1 << 20) {
        let mut d = vec![NADA; max + 1];
        for (k, r) in ix.registros.iter().enumerate() {
            let c = &mut d[r.id as usize];
            if *c == NADA {
                *c = k as u32;
            } else {
                ix.repetidos += 1;
            }
        }
        ix.tabla = Tabla::Densa(d);
    } else {
        let mut m = dispersion::mapa(n);
        for (k, r) in ix.registros.iter().enumerate() {
            if m.insert(r.id, k as u32).is_some() {
                ix.repetidos += 1;
            }
        }
        ix.tabla = Tabla::Dispersa(m);
    }
    Ok(ix)
}

/// La cabecera (`HEADER; … ENDSEC;`).
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Cabecera {
    /// `FILE_SCHEMA`: «IFC2X3», «IFC4», «IFC4X3_ADD2»…
    pub esquemas: Vec<String>,
    pub descripcion: Vec<String>,
    pub nivel_de_implementacion: String,
    pub nombre: String,
    pub fecha: String,
    pub autores: Vec<String>,
    pub organizaciones: Vec<String>,
    pub preprocesador: String,
    pub sistema_de_origen: String,
    pub autorizacion: String,
}

/// Lee la cabecera y devuelve donde empieza la primera entidad de DATA.
pub fn cabecera(b: &[u8]) -> Result<(Cabecera, usize), Error> {
    let i = blancos(b, 0);
    if !b[i..].starts_with(b"ISO-10303-21") {
        return Err(Error::FormatoDesconocido);
    }
    let mut i = fin_de_sentencia(b, i)
        .ok_or_else(|| Error::Truncado("sin «;» tras ISO-10303-21".into()))?
        + 1;
    let mut cab = Cabecera::default();
    let mut en_cabecera = false;
    loop {
        i = blancos(b, i);
        if i >= b.len() {
            return Err(Error::Truncado("no hay seccion DATA".into()));
        }
        let f = palabra(b, i);
        let clave = &b[i..f];
        let j = blancos(b, f);
        match clave {
            b"HEADER" => en_cabecera = true,
            b"ENDSEC" => en_cabecera = false,
            b"DATA" => {
                // `DATA;` o `DATA('nombre',('esquema'));` (STEP edicion 3).
                let fin =
                    fin_de_sentencia(b, j).ok_or_else(|| Error::Truncado("DATA sin «;»".into()))?;
                return Ok((cab, fin + 1));
            }
            _ if en_cabecera && b.get(j) == Some(&b'(') => {
                if let Ok(v) = super::valor::leer_atributos(b, j) {
                    leer_campo(&mut cab, clave, &v);
                }
            }
            _ if clave.is_empty() => {
                return Err(Error::Sintaxis {
                    posicion: i,
                    mensaje: "se esperaba una palabra de la cabecera".into(),
                });
            }
            _ => {}
        }
        i = fin_de_sentencia(b, j)
            .ok_or_else(|| Error::Truncado("cabecera sin terminar".into()))?
            + 1;
    }
}

fn textos(v: Option<&super::Valor<'_>>) -> Vec<String> {
    match v {
        Some(super::Valor::Lista(l)) => l.iter().filter_map(|x| x.como_texto()).collect(),
        Some(x) => x.como_texto().into_iter().collect(),
        None => Vec::new(),
    }
}

fn leer_campo(cab: &mut Cabecera, clave: &[u8], v: &[super::Valor<'_>]) {
    let t = |k: usize| v.get(k).and_then(|x| x.como_texto()).unwrap_or_default();
    match clave {
        b"FILE_DESCRIPTION" => {
            cab.descripcion = textos(v.first());
            cab.nivel_de_implementacion = t(1);
        }
        b"FILE_NAME" => {
            cab.nombre = t(0);
            cab.fecha = t(1);
            cab.autores = textos(v.get(2));
            cab.organizaciones = textos(v.get(3));
            cab.preprocesador = t(4);
            cab.sistema_de_origen = t(5);
            cab.autorizacion = t(6);
        }
        b"FILE_SCHEMA" => cab.esquemas = textos(v.first()),
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const IFC: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');\n\
FILE_NAME('a.ifc','2026-01-01T00:00:00',('Max'),('PinDesk'),'x','y','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\n\
DATA;\n#1= IFCWALL('a;b',$);\n/* comentario; */\n#3=IFCSLAB('x''y;',#1);\n#2=ifcWall($,$);\nbasura;\n#5=IFCWALL($);\nENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn lee_cabecera_e_indice() {
        let b = IFC.as_bytes();
        let (cab, datos) = cabecera(b).unwrap();
        assert_eq!(cab.esquemas, vec!["IFC4"]);
        assert_eq!(cab.nivel_de_implementacion, "2;1");
        assert_eq!(cab.autores, vec!["Max"]);
        let ix = indexar(b, datos, &Limites::default()).unwrap();
        assert_eq!(ix.registros.len(), 4);
        assert_eq!(ix.entidades_rotas, 1);
        let muro = ix.tipo_de_nombre("IFCWALL").unwrap();
        assert_eq!(
            ix.por_tipo[muro as usize].len(),
            3,
            "ifcWall se pasa a mayusculas"
        );
        let r = ix.buscar(3).unwrap();
        assert_eq!(ix.nombre_de_tipo(r.tipo), "IFCSLAB");
        assert_eq!(b[r.inicio as usize], b'(');
        assert!(ix.buscar(4).is_none());
        assert!(ix.buscar(99).is_none());
    }

    #[test]
    fn ids_dispersos_usan_mapa() {
        let s = "ISO-10303-21;HEADER;ENDSEC;DATA;#1=A();#4000000000=B();ENDSEC;";
        let (_, d) = cabecera(s.as_bytes()).unwrap();
        let ix = indexar(s.as_bytes(), d, &Limites::default()).unwrap();
        assert!(matches!(ix.tabla, Tabla::Dispersa(_)));
        assert_eq!(ix.buscar(4_000_000_000).map(|r| r.id), Some(4_000_000_000));
    }

    #[test]
    fn no_es_ifc() {
        assert_eq!(cabecera(b"hola").unwrap_err(), Error::FormatoDesconocido);
        assert!(matches!(
            cabecera(b"ISO-10303-21;HEADER;"),
            Err(Error::Truncado(_))
        ));
    }

    #[test]
    fn trozos_en_hilos_dan_lo_mismo_que_uno() {
        let mut s = String::from("ISO-10303-21;HEADER;ENDSEC;DATA;\n");
        for k in 1..400_000 {
            s.push_str(&format!("#{k}=IFCCARTESIANPOINT((1.,2.,{k}.));\n"));
            if k % 1000 == 0 {
                // Un texto con algo que parece el principio de una entidad.
                s.push_str(&format!("#{}=IFCLABEL('x;\n#9=Y(');\n", k + 1_000_000));
            }
        }
        s.push_str("ENDSEC;\n");
        let b = s.as_bytes();
        let (_, d) = cabecera(b).unwrap();
        let ix = indexar(b, d, &Limites::default()).unwrap();
        let mut uno = Trozo::default();
        escanear(b, d, usize::MAX, &mut uno);
        assert_eq!(ix.registros.len(), uno.registros.len());
        assert_eq!(ix.entidades_rotas, 0);
        assert!(ix.buscar(9).map(|r| ix.nombre_de_tipo(r.tipo)) == Some("IFCCARTESIANPOINT"));
    }
}
