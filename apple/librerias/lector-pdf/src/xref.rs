//! **Dónde está cada objeto** (ISO 32000-1, 7.5.4 a 7.5.8): la tabla clásica `xref`, los flujos de referencias
//! (`/Type /XRef`), los archivos híbridos (`/XRefStm`), las actualizaciones incrementales (`/Prev`) y, si nada de eso
//! cuadra, **la reconstrucción**: se recorre el archivo buscando `n g obj` y los `trailer`.
//!
//! Leer la tabla no lee ningún objeto: abrir un PDF de miles de páginas cuesta lo que cuesta leer su índice.

use crate::error::{formato, Error, Resultado};
use crate::filtros;
use crate::lexico::{buscar, buscar_atras, es_blanco, es_regular, Lexico};
use crate::objeto::{Datos, Dicc, Flujo, Obj};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entrada {
    /// Sin decir (ninguna sección habló de este número).
    Nada,
    Libre,
    Suelto { ofs: u64, gen: u16 },
    Paquete { num: u32, idx: u32 },
}

#[derive(Debug, Clone)]
pub struct Xref {
    pub entradas: Vec<Entrada>,
    pub trailer: Dicc,
    /// Si salió de reconstruir (el índice del archivo no valía).
    pub reconstruida: bool,
    /// Cuántas secciones (revisiones) tiene el archivo.
    pub secciones: usize,
}

/// Más objetos que esto no tiene sentido (y un `/Size` enorme no debe reservar memoria por las buenas).
const MAX_OBJETOS: usize = 16_000_000;
/// Tope de secciones `/Prev` (las actualizaciones incrementales).
const MAX_SECCIONES: usize = 4096;
const TOPE_XREF_STREAM: usize = 256 << 20;

impl Xref {
    pub fn get(&self, num: u32) -> Entrada {
        self.entradas.get(num as usize).copied().unwrap_or(Entrada::Nada)
    }

    fn poner_si_nada(&mut self, num: u64, e: Entrada) {
        if num as usize >= MAX_OBJETOS {
            return;
        }
        let n = num as usize;
        if n >= self.entradas.len() {
            self.entradas.resize(n + 1, Entrada::Nada);
        }
        if self.entradas[n] == Entrada::Nada {
            self.entradas[n] = e;
        }
    }
}

/// Lee `n g obj <objeto> [stream ...]` en `ofs`. Devuelve el número, la generación, el objeto y, si es un flujo,
/// dónde empiezan sus datos y el `/Length` que dice (sin resolver si es una referencia).
pub fn leer_indirecto(b: &[u8], ofs: usize) -> Option<(u32, u16, Obj, Option<usize>)> {
    let mut l = Lexico::new(b, ofs);
    let num = l.entero()?;
    let gen = l.entero()?;
    if !l.espera(b"obj") || num > u32::MAX as u64 {
        return None;
    }
    let o = l.objeto().unwrap_or(Obj::Nulo);
    if let Obj::Dicc(_) = &o {
        let guarda = l.pos;
        if l.espera(b"stream") {
            let mut p = l.pos;
            if b.get(p) == Some(&b'\r') {
                p += 1;
            }
            if b.get(p) == Some(&b'\n') {
                p += 1;
            }
            return Some((num as u32, gen.min(u16::MAX as u64) as u16, o, Some(p)));
        }
        let _ = guarda;
    }
    Some((num as u32, gen.min(u16::MAX as u64) as u16, o, None))
}

/// El largo de verdad de un flujo que empieza en `ini` y dice medir `declarado`: si tras él no viene `endstream`,
/// se busca (un `/Length` mal escrito es de lo más común).
pub fn largo_de_flujo(b: &[u8], ini: usize, declarado: Option<usize>) -> usize {
    if let Some(n) = declarado {
        if let Some(fin) = ini.checked_add(n) {
            if fin <= b.len() {
                let mut p = fin;
                while p < b.len() && p < fin + 4 && es_blanco(b[p]) {
                    p += 1;
                }
                if b[p..].starts_with(b"endstream") {
                    return n;
                }
            }
        }
    }
    match buscar(b, b"endstream", ini) {
        Some(mut fin) => {
            // Sin el fin de línea que precede a `endstream`.
            if fin > ini && b[fin - 1] == b'\n' {
                fin -= 1;
            }
            if fin > ini && b[fin - 1] == b'\r' {
                fin -= 1;
            }
            fin - ini
        }
        None => declarado.unwrap_or(0).min(b.len().saturating_sub(ini)),
    }
}

/// El `startxref` del final.
fn startxref(b: &[u8]) -> Option<usize> {
    let desde = b.len().saturating_sub(64 * 1024);
    let p = buscar_atras(&b[desde..], b"startxref", b.len() - desde)? + desde;
    let mut l = Lexico::new(b, p + 9);
    l.entero().map(|v| v as usize)
}

/// Carga el índice siguiendo `/Prev`. Si no cuadra, reconstruye.
pub fn cargar(b: &[u8]) -> Resultado<Xref> {
    match cargar_normal(b) {
        Ok(x) if raiz_valida(b, &x) => Ok(x),
        _ => reconstruir(b),
    }
}

/// Si `/Root` lleva a un objeto que de verdad está donde dice el índice.
fn raiz_valida(b: &[u8], x: &Xref) -> bool {
    let Some(r) = x.trailer.get(b"Root").and_then(Obj::como_ref) else { return false };
    match x.get(r.num) {
        Entrada::Suelto { ofs, .. } => leer_indirecto(b, ofs as usize).is_some_and(|(n, _, o, _)| n == r.num && o.como_dicc().is_some()),
        Entrada::Paquete { .. } => true,
        _ => false,
    }
}

fn cargar_normal(b: &[u8]) -> Resultado<Xref> {
    let mut x = Xref { entradas: Vec::new(), trailer: Dicc::default(), reconstruida: false, secciones: 0 };
    let mut ofs = startxref(b).ok_or_else(|| Error::Formato("sin startxref".into()))?;
    let mut vistos = HashSet::new();
    let mut primero = true;
    while vistos.insert(ofs) {
        if vistos.len() > MAX_SECCIONES {
            return Err(Error::Limite("demasiadas revisiones"));
        }
        let trailer = match seccion(b, ofs, &mut x) {
            Some(t) => t,
            None => {
                // El desplazamiento no cae justo: se busca `xref` o el objeto cerca.
                match cerca(b, ofs).and_then(|o| seccion(b, o, &mut x)) {
                    Some(t) => t,
                    None if primero => return formato("startxref no lleva a un índice"),
                    None => break,
                }
            }
        };
        x.secciones += 1;
        // El trailer más nuevo manda; los viejos solo completan claves que falten.
        for (k, v) in trailer.0.iter() {
            if &**k != b"Prev" && &**k != b"XRefStm" && !x.trailer.contiene(k) {
                x.trailer.0.push((k.clone(), v.clone()));
            }
        }
        primero = false;
        match trailer.get(b"Prev").and_then(|o| o.como_entero()) {
            Some(p) if p >= 0 && (p as usize) < b.len() => ofs = p as usize,
            _ => break,
        }
    }
    Ok(x)
}

/// Busca `xref` o `n g obj` a menos de 1 KB de `ofs`.
fn cerca(b: &[u8], ofs: usize) -> Option<usize> {
    let ini = ofs.saturating_sub(1024);
    let fin = (ofs + 1024).min(b.len());
    if ini >= fin {
        return None;
    }
    let v = &b[ini..fin];
    let mut mejor: Option<usize> = None;
    for p in memchr::memmem::find_iter(v, b"xref") {
        let abs = ini + p;
        if abs > 0 && b[abs - 1] == b't' {
            continue; // startxref
        }
        if mejor.is_none_or(|m| abs.abs_diff(ofs) < m.abs_diff(ofs)) {
            mejor = Some(abs);
        }
    }
    if mejor.is_some() {
        return mejor;
    }
    for p in memchr::memmem::find_iter(v, b" obj") {
        let fin_num = ini + p;
        if let Some(i) = inicio_de_obj(b, fin_num + 1) {
            if mejor.is_none_or(|m| i.abs_diff(ofs) < m.abs_diff(ofs)) {
                mejor = Some(i);
            }
        }
    }
    mejor
}

/// Lee una sección (tabla clásica o flujo de referencias) en `ofs` y devuelve su trailer.
fn seccion(b: &[u8], ofs: usize, x: &mut Xref) -> Option<Dicc> {
    let mut l = Lexico::new(b, ofs);
    if l.espera(b"xref") {
        return tabla_clasica(b, &mut l, x);
    }
    let (_, _, o, ini) = leer_indirecto(b, ofs)?;
    let Obj::Dicc(d) = o else { return None };
    if d.nombre(b"Type") != Some(b"XRef") {
        return None;
    }
    let ini = ini?;
    flujo_xref(b, &d, ini, x).ok()?;
    Some(d)
}

fn tabla_clasica(b: &[u8], l: &mut Lexico, x: &mut Xref) -> Option<Dicc> {
    // Las entradas de esta sección: las libres van después que las del /XRefStm de un híbrido.
    let mut libres: Vec<u64> = Vec::new();
    let mut usadas: Vec<(u64, Entrada)> = Vec::new();
    loop {
        let guarda = l.pos;
        let Some(inicio) = l.entero() else {
            l.pos = guarda;
            break;
        };
        let Some(cuantas) = l.entero() else {
            l.pos = guarda;
            break;
        };
        let mut inicio = inicio;
        for k in 0..cuantas {
            let g2 = l.pos;
            let (Some(o), Some(g)) = (l.entero(), l.entero()) else {
                l.pos = g2;
                break;
            };
            let tipo = l.palabra();
            // El error clásico: «xref 1 n» cuya primera entrada es la del objeto 0.
            if k == 0 && inicio == 1 && tipo == Some(b"f") && g == 65535 && o == 0 {
                inicio = 0;
            }
            let num = inicio + k;
            match tipo {
                Some(b"n") if o > 0 => usadas.push((num, Entrada::Suelto { ofs: o, gen: g.min(65535) as u16 })),
                Some(b"n") | Some(b"f") => libres.push(num),
                _ => {
                    l.pos = g2;
                    break;
                }
            }
            if usadas.len() + libres.len() > MAX_OBJETOS {
                return None;
            }
        }
    }
    if !l.espera(b"trailer") {
        return None;
    }
    let trailer = match l.objeto() {
        Some(Obj::Dicc(d)) => d,
        _ => return None,
    };
    for (n, e) in usadas {
        x.poner_si_nada(n, e);
    }
    if let Some(p) = trailer.get(b"XRefStm").and_then(|o| o.como_entero()) {
        if p > 0 && (p as usize) < b.len() {
            if let Some((_, _, Obj::Dicc(d), Some(ini))) = leer_indirecto(b, p as usize) {
                let _ = flujo_xref(b, &d, ini, x);
            }
        }
    }
    for n in libres {
        x.poner_si_nada(n, Entrada::Libre);
    }
    Some(trailer)
}

fn flujo_xref(b: &[u8], d: &Dicc, ini: usize, x: &mut Xref) -> Resultado<()> {
    let declarado = d.get(b"Length").and_then(|o| o.como_entero()).map(|v| v.max(0) as usize);
    let largo = largo_de_flujo(b, ini, declarado);
    let crudo = &b[ini..(ini + largo).min(b.len())];
    let (filtros_, parms) = filtros_de(d, &|o: &Obj| o.clone());
    let datos = filtros::decodificar(crudo, &filtros_, &parms, TOPE_XREF_STREAM)?.datos;
    let w: Vec<usize> = d
        .get(b"W")
        .and_then(|o| o.como_lista())
        .map(|l| l.iter().map(|v| v.como_entero().unwrap_or(0).clamp(0, 8) as usize).collect())
        .unwrap_or_default();
    if w.len() < 3 {
        return formato("/W de la xref");
    }
    let tam = d.get(b"Size").and_then(|o| o.como_entero()).unwrap_or(0).max(0) as u64;
    let indice: Vec<u64> = match d.get(b"Index").and_then(|o| o.como_lista()) {
        Some(l) => l.iter().map(|v| v.como_entero().unwrap_or(0).max(0) as u64).collect(),
        None => vec![0, tam],
    };
    let ancho = w[0] + w[1] + w[2];
    if ancho == 0 {
        return formato("/W vacío");
    }
    let leer = |p: usize, n: usize| -> u64 { datos[p..p + n].iter().fold(0u64, |a, &c| (a << 8) | c as u64) };
    let mut p = 0usize;
    for par in indice.chunks(2) {
        if par.len() < 2 {
            break;
        }
        for k in 0..par[1] {
            if p + ancho > datos.len() {
                return Ok(());
            }
            let t = if w[0] == 0 { 1 } else { leer(p, w[0]) };
            let f2 = leer(p + w[0], w[1]);
            let f3 = leer(p + w[0] + w[1], w[2]);
            p += ancho;
            let num = par[0] + k;
            match t {
                0 => x.poner_si_nada(num, Entrada::Libre),
                1 => {
                    if f2 > 0 {
                        x.poner_si_nada(num, Entrada::Suelto { ofs: f2, gen: f3.min(65535) as u16 })
                    } else {
                        x.poner_si_nada(num, Entrada::Libre)
                    }
                }
                2 => x.poner_si_nada(num, Entrada::Paquete { num: f2.min(u32::MAX as u64) as u32, idx: f3 as u32 }),
                _ => {} // tipos reservados: como nulos
            }
        }
    }
    Ok(())
}

/// Los `/Filter` y `/DecodeParms` de un flujo, ya como listas.
pub fn filtros_de(d: &Dicc, resolver: &dyn Fn(&Obj) -> Obj) -> (Vec<Vec<u8>>, Vec<Option<Dicc>>) {
    let f = d.get(b"Filter").or_else(|| d.get(b"F")).map(resolver);
    let filtros: Vec<Vec<u8>> = match &f {
        Some(Obj::Nombre(n)) => vec![n.to_vec()],
        Some(Obj::Lista(l)) => l.iter().filter_map(|o| resolver(o).como_nombre().map(|n| n.to_vec())).collect(),
        _ => vec![],
    };
    let p = d.get(b"DecodeParms").or_else(|| d.get(b"DP")).map(resolver);
    let parms: Vec<Option<Dicc>> = match &p {
        Some(Obj::Dicc(dd)) => vec![Some(dd.clone())],
        Some(Obj::Lista(l)) => l.iter().map(|o| resolver(o).como_dicc().cloned()).collect(),
        _ => vec![],
    };
    (filtros, parms)
}

/// Dado el final de los dígitos de `n g` (justo antes de `obj`), dónde empieza `n`. None si no hay `n g`.
fn inicio_de_obj(b: &[u8], pos_obj: usize) -> Option<usize> {
    let mut p = pos_obj;
    // blancos
    let salta_blancos = |p: &mut usize| {
        while *p > 0 && es_blanco(b[*p - 1]) {
            *p -= 1;
        }
    };
    let salta_digitos = |p: &mut usize| -> bool {
        let f = *p;
        while *p > 0 && b[*p - 1].is_ascii_digit() {
            *p -= 1;
        }
        *p < f && f - *p <= 10
    };
    salta_blancos(&mut p);
    if !salta_digitos(&mut p) {
        return None;
    }
    let antes = p;
    salta_blancos(&mut p);
    if p == antes {
        return None;
    }
    if !salta_digitos(&mut p) {
        return None;
    }
    if p > 0 && es_regular(b[p - 1]) {
        return None;
    }
    Some(p)
}

/// **Reconstruye el índice** recorriendo el archivo: cada `n g obj` (el último gana, como en una actualización
/// incremental), los objetos de los paquetes (`/ObjStm`) y el trailer (el último; si no hay, se busca el catálogo).
pub fn reconstruir(b: &[u8]) -> Resultado<Xref> {
    let mut x = Xref { entradas: Vec::new(), trailer: Dicc::default(), reconstruida: true, secciones: 0 };
    let mut sueltos: Vec<(u32, u16, usize)> = Vec::new();
    for p in memchr::memmem::find_iter(b, b"obj") {
        if p >= 3 && &b[p - 3..p] == b"end" {
            continue;
        }
        if b.get(p + 3).is_some_and(|&c| es_regular(c)) {
            continue;
        }
        let Some(i) = inicio_de_obj(b, p) else { continue };
        let mut l = Lexico::new(b, i);
        let (Some(n), Some(g)) = (l.entero(), l.entero()) else { continue };
        if n == 0 || n as usize >= MAX_OBJETOS {
            continue;
        }
        sueltos.push((n as u32, g.min(65535) as u16, i));
    }
    // El último de cada número gana.
    let mut ultimo: std::collections::HashMap<u32, (u16, usize)> = std::collections::HashMap::new();
    for (n, g, i) in &sueltos {
        ultimo.insert(*n, (*g, *i));
    }
    let maximo = ultimo.keys().copied().max().unwrap_or(0) as usize;
    x.entradas = vec![Entrada::Nada; maximo + 1];
    for (&n, &(g, i)) in &ultimo {
        x.entradas[n as usize] = Entrada::Suelto { ofs: i as u64, gen: g };
    }
    // Trailers: el último manda, los anteriores completan.
    let mut trailers = Vec::new();
    for p in memchr::memmem::find_iter(b, b"trailer") {
        let mut l = Lexico::new(b, p + 7);
        if let Some(Obj::Dicc(d)) = l.objeto() {
            trailers.push(d);
        }
    }
    // Los dicc de los flujos de referencias también son trailers (y los paquetes, objetos que añadir).
    let mut paquetes = Vec::new();
    let mut ordenados: Vec<(&u32, &(u16, usize))> = ultimo.iter().collect();
    ordenados.sort_by_key(|(_, (_, i))| *i);
    for (&n, &(_, i)) in &ordenados {
        // Mirar solo el principio del objeto para no leer cada uno entero.
        let ventana = &b[i..(i + 512).min(b.len())];
        let tiene = |s: &[u8]| memchr::memmem::find(ventana, s).is_some();
        if tiene(b"/XRef") || tiene(b"/ObjStm") || tiene(b"/Catalog") {
            if let Some((_, _, Obj::Dicc(d), ini)) = leer_indirecto(b, i) {
                match d.nombre(b"Type") {
                    Some(b"XRef") => trailers.push(d),
                    Some(b"ObjStm") => {
                        if let Some(ini) = ini {
                            paquetes.push((n, d, ini));
                        }
                    }
                    Some(b"Catalog") if !x.trailer.contiene(b"Root") => {
                        x.trailer.poner(b"Root", Obj::Ref(crate::objeto::Ref { num: n, gen: 0 }));
                    }
                    _ => {}
                }
            }
        }
    }
    let catalogo = x.trailer.get(b"Root").cloned();
    x.trailer = Dicc::default();
    for t in trailers.iter().rev() {
        for (k, v) in t.0.iter() {
            if !matches!(&**k, b"Prev" | b"XRefStm" | b"Length" | b"Filter" | b"DecodeParms" | b"W" | b"Index" | b"Type")
                && !x.trailer.contiene(k)
            {
                x.trailer.0.push((k.clone(), v.clone()));
            }
        }
    }
    // Un /Root que no lleva a un catálogo no vale.
    let root_ok = x.trailer.get(b"Root").and_then(|o| o.como_ref()).is_some_and(|r| matches!(x.get(r.num), Entrada::Suelto { .. }));
    if !root_ok {
        if let Some(c) = catalogo {
            x.trailer.poner(b"Root", c);
        }
    }
    // Los objetos de los paquetes que no están sueltos.
    for (n, d, ini) in paquetes {
        let declarado = d.get(b"Length").and_then(|o| o.como_entero()).map(|v| v.max(0) as usize);
        let largo = largo_de_flujo(b, ini, declarado);
        let flujo = Flujo { dicc: d.clone(), datos: Datos::Archivo { ini, largo }, de: None };
        // Si está cifrado no se puede leer aquí: se deja que el documento lo encuentre al pedirlo.
        let (f, p) = filtros_de(&flujo.dicc, &|o: &Obj| o.clone());
        let Ok(dec) = filtros::decodificar(&b[ini..(ini + largo).min(b.len())], &f, &p, 64 << 20) else { continue };
        let cuantos = d.get(b"N").and_then(|o| o.como_entero()).unwrap_or(0).clamp(0, 1_000_000) as usize;
        let mut l = Lexico::new(&dec.datos, 0);
        for k in 0..cuantos {
            let (Some(num), Some(_)) = (l.entero(), l.entero()) else { break };
            if (num as usize) < MAX_OBJETOS {
                let num = num as usize;
                if num >= x.entradas.len() {
                    x.entradas.resize(num + 1, Entrada::Nada);
                }
                if x.entradas[num] == Entrada::Nada {
                    x.entradas[num] = Entrada::Paquete { num: n, idx: k as u32 };
                }
            }
        }
    }
    if !x.trailer.contiene(b"Root") {
        // ¿Un catálogo dentro de un paquete? Se busca por el texto.
        return formato("no se encontró el catálogo");
    }
    Ok(x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn inicio_de_obj_bien() {
        let b = b"xx\n12 0 obj << >> endobj";
        let p = memchr::memmem::find(b, b"obj").unwrap();
        assert_eq!(inicio_de_obj(b, p), Some(3));
    }
}
