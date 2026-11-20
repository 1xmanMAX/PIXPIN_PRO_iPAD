//! **DWG** R13 a 2018+, escrito a partir de la «Open Design Specification
//! for .dwg files» (Open Design Alliance). Ver `docs/formato-dwg.md`.
//!
//! El orden: la version por los 6 primeros bytes, las secciones del
//! contenedor ([`archivo`]), las clases, el mapa de objetos (handle ->
//! posicion), la cabecera, y despues cada objeto del mapa por separado
//! ([`objetos`]). Al final se resuelven las referencias por handle (capa,
//! bloque, estilo...) y se juntan los hijos (vertices, atributos) con su
//! dueno.

mod acds;
mod archivo;
mod bits;
mod cabecera;
mod civil;
mod comprimir;
mod flujos;
mod objetos;

pub(crate) use objetos::es_superficie;

use crate::hash::Mapa;

use crate::armar::Armador;
use crate::error::{Error, Resultado};
use crate::modelo::*;
use crate::Opciones;
use bits::Bits;
use objetos::{BloqueDwg, Clase, EntLeida, Leido, Pendiente};

/// La version de los seis primeros bytes.
pub fn version(datos: &[u8]) -> Resultado<Version> {
    let c = datos.get(..6).ok_or(Error::FormatoDesconocido)?;
    let s = String::from_utf8_lossy(c);
    Ok(match &*s {
        "AC1012" => Version::R13,
        "AC1014" => Version::R14,
        "AC1015" => Version::R2000,
        "AC1018" => Version::R2004,
        "AC1021" => Version::R2007,
        "AC1024" => Version::R2010,
        "AC1027" => Version::R2013,
        "AC1032" => Version::R2018,
        otro => {
            let quien = match otro {
                "AC1009" | "AC1006" | "AC1004" | "AC1003" | "AC1002" => " (R12 o anterior)",
                "AC1001" | "AC2.10" | "AC1.50" | "AC1.40" | "AC1.2" => " (anterior a R10)",
                _ => "",
            };
            return Err(Error::VersionNoSoportada(format!(
                "{}{quien}",
                otro.trim_end_matches('\0')
            )));
        }
    })
}

const CENTINELA_CLASES: [u8; 16] = [
    0x8D, 0xA1, 0xC4, 0xB8, 0xC4, 0xA9, 0xF8, 0xC5, 0xC0, 0xDC, 0xF4, 0x5F, 0xE7, 0xCF, 0xB6, 0x8A,
];

/// Las clases (capitulo 10 y 5.8).
fn clases(d: &[u8], v: Version, mant: u8) -> Vec<Clase> {
    let mut r = Vec::new();
    let _ = clases_en(d, v, mant, &mut r);
    r
}

fn clases_en(d: &[u8], v: Version, mant: u8, r: &mut Vec<Clase>) -> Resultado<()> {
    let mut b = Bits::nuevo(d, v);
    let mut fin = b.fin;
    if d.starts_with(&CENTINELA_CLASES) {
        b.saltar(128)?;
        let tam = b.rl()? as usize;
        if (v >= Version::R2010 && mant > 3) || v >= Version::R2018 {
            b.rl()?;
        }
        fin = b.pos.saturating_add(tam.saturating_mul(8)).min(b.fin);
    }
    let mut cadenas = None;
    if v >= Version::R2007 {
        let ini = b.pos;
        let bits = b.rl()? as usize;
        let f = ini.saturating_add(bits).min(b.fin);
        cadenas = bits::flujo_de_cadenas(&b, ini, f)?;
        fin = f;
        if let Some(s) = &cadenas {
            fin = fin.min(s.pos);
        }
    }
    let mut d = b.trozo(b.pos, fin);
    if v >= Version::R2004 {
        d.bs()?;
        d.rc()?;
        d.rc()?;
        d.b()?;
    }
    while d.quedan() > 64 && r.len() < 10_000 {
        let numero = d.bs()? as u16;
        d.bs()?;
        bits::leer_tv(&mut d, &mut cadenas)?;
        bits::leer_tv(&mut d, &mut cadenas)?;
        let nombre_dxf = bits::leer_tv(&mut d, &mut cadenas)?;
        d.b()?;
        let item = d.bs()? as u16;
        if v >= Version::R2004 {
            d.bl()?;
            d.bl()?;
            d.bl()?;
            d.bl()?;
            d.bl()?;
        }
        r.push(Clase {
            numero,
            nombre_dxf: nombre_dxf.to_uppercase(),
            es_entidad: item == 0x1F2,
        });
    }
    Ok(())
}

/// El mapa de objetos (capitulo 23): (handle, posicion) en orden.
fn mapa(d: &[u8], max: usize) -> Resultado<Vec<(u64, usize)>> {
    let mut r = Vec::new();
    let mut pos = 0usize;
    while let (Some(&a), Some(&b)) = (d.get(pos), d.get(pos + 1)) {
        let tam = u16::from_be_bytes([a, b]) as usize;
        if tam <= 2 {
            break;
        }
        let fin = pos.saturating_add(tam).min(d.len());
        let trozo = d.get(pos + 2..fin).unwrap_or(&[]);
        let mut bt = Bits::nuevo(trozo, Version::R2000);
        // Cada trozo del mapa empieza de cero: handle y posicion relativos
        // (la especificacion no lo dice, los ficheros si).
        let (mut h, mut p) = (0u64, 0i64);
        while bt.quedan() >= 16 {
            let dh = bt.umc()?;
            let dp = bt.mc()?;
            h = h.wrapping_add(dh);
            p = p.wrapping_add(dp);
            if p >= 0 {
                r.push((h, p as usize));
            }
            if r.len() > max {
                return Err(Error::Limite("numero de objetos"));
            }
        }
        pos = fin + 2;
    }
    Ok(r)
}

/// `*MODEL_SPACE` y `*PAPER_SPACE` como los escribe AutoCAD.
fn nombre_bloque(n: &str) -> String {
    let m = n.to_uppercase();
    if m == "*MODEL_SPACE" {
        "*Model_Space".into()
    } else if let Some(resto) = m.strip_prefix("*PAPER_SPACE") {
        format!("*Paper_Space{resto}")
    } else {
        n.to_string()
    }
}

/// Para investigar: la seccion AcDb:AcDsPrototype_1b tal cual.
pub fn seccion_acds(datos: &[u8]) -> Resultado<Option<Vec<u8>>> {
    let v = version(datos)?;
    let sec = archivo::leer(datos, v, &crate::Limites::default())?;
    Ok(sec.acds.map(|c| c.into_owned()))
}

/// La seccion de objetos descomprimida y el mapa (handle, byte donde
/// empieza cada objeto).
pub type SeccionObjetos = (Vec<u8>, Vec<(u64, usize)>);

/// Para investigar: la seccion de objetos descomprimida y el mapa (handle,
/// byte donde empieza cada objeto).
pub fn seccion_objetos(datos: &[u8]) -> Resultado<SeccionObjetos> {
    let v = version(datos)?;
    let lim = crate::Limites::default();
    let sec = archivo::leer(datos, v, &lim)?;
    let m = mapa(&sec.mapa, lim.max_objetos)?;
    Ok((sec.objetos.to_vec(), m))
}

/// Para investigar: una linea por objeto (handle, tipo, lo leido o el error).
pub fn diagnostico(datos: &[u8]) -> Resultado<Vec<String>> {
    let v = version(datos)?;
    let lim = crate::Limites::default();
    let sec = archivo::leer(datos, v, &lim)?;
    let cl = clases(&sec.clases, v, sec.mantenimiento);
    let mut r = vec![format!(
        "{v:?} mant {} secciones: cabecera {} clases {} mapa {} objetos {}",
        sec.mantenimiento,
        sec.cabecera.len(),
        sec.clases.len(),
        sec.mapa.len(),
        sec.objetos.len()
    )];
    for c in &cl {
        r.push(format!(
            "clase {} {} entidad={}",
            c.numero, c.nombre_dxf, c.es_entidad
        ));
    }
    match cabecera::flujos(&sec.cabecera, v, sec.mantenimiento) {
        Ok(mut f) => {
            let c = cabecera::leer(&mut f);
            r.push(format!(
                "cabecera completa={} ext {:?} {:?} insunits {} modelo {:X} papel {:X} (datos en {} de {})",
                c.completa, c.c.ext_min, c.c.ext_max, c.c.insunits, c.h_modelo, c.h_papel, f.d.pos, f.d.fin
            ));
        }
        Err(e) => r.push(format!("cabecera: {e}")),
    }
    for (h, pos) in mapa(&sec.mapa, lim.max_objetos)? {
        let tipo = objetos::Obj::abrir(&sec.objetos, pos, v)
            .map(|o| o.tipo)
            .unwrap_or(0);
        let res = objetos::leer(&sec.objetos, pos, v, &cl, lim.max_vertices);
        let txt = match res {
            Ok(Leido::Entidad(e)) => format!(
                "{} {:?}",
                e.e.as_ref().map_or("VERTEX", Entidad::tipo),
                e.p.modo
            ),
            Ok(Leido::Capa(c, _)) => format!("capa {}", c.nombre),
            Ok(Leido::Bloque(b)) => format!("bloque {} ({} ent)", b.nombre, b.entidades.len()),
            Ok(Leido::Estilo(e)) => format!("estilo {}", e.nombre),
            Ok(Leido::TipoLinea(t)) => format!("tipo {}", t.nombre),
            Ok(Leido::Presentacion(p, _)) => format!("presentacion {}", p.nombre),
            Ok(Leido::DefImagen(_, x)) => format!("imagen {x}"),
            Ok(Leido::Geo(g)) => format!("geodata {}", g.sistema),
            Ok(Leido::PuntosCogo(p)) => format!("puntos cogo {}", p.len()),
            Ok(Leido::Nada) => "-".into(),
            Err(e) => format!("ERROR {e}"),
        };
        r.push(format!("{h:X} @{pos} tipo {tipo:#x}: {txt}"));
    }
    Ok(r)
}

pub fn leer(datos: &[u8], o: &Opciones) -> Resultado<Dibujo> {
    let v = version(datos)?;
    let sec = archivo::leer(datos, v, &o.limites)?;
    let mut a = Armador::nuevo(Formato::Dwg, v);
    let cl = clases(&sec.clases, v, sec.mantenimiento);
    let objetos_mapa = mapa(&sec.mapa, o.limites.max_objetos)?;
    // La cabecera.
    let cab = match cabecera::flujos(&sec.cabecera, v, sec.mantenimiento) {
        Ok(mut f) => cabecera::leer(&mut f),
        Err(_) => cabecera::CabeceraDwg::default(),
    };
    if !cab.completa {
        a.d.avisos.push("la cabecera no se pudo leer entera".into());
    }
    a.d.cabecera = cab.c.clone();
    a.d.cabecera.codepage = format!("ANSI_{}", pagina(sec.codepage));
    if let Some(p) = &sec.plantilla {
        if let Some(m) = medicion(p) {
            a.d.cabecera.medicion = Some(m);
        }
    }
    // Todos los objetos.
    let mut capas: Vec<(Capa, u64)> = Vec::new();
    let mut tipos: Mapa<u64, String> = Mapa::default();
    let mut estilos: Mapa<u64, String> = Mapa::default();
    let mut bloques: Vec<BloqueDwg> = Vec::new();
    let mut presentaciones: Vec<(Presentacion, u64)> = Vec::new();
    let mut imagenes: Mapa<u64, String> = Mapa::default();
    // Las entidades en un vector (y su indice por handle): se mueven una
    // vez a su sitio, sin copiarlas.
    // La entidad ya hecha y, aparte, lo que falta por resolver de cada una.
    let mut ents: Vec<Option<Entidad>> = Vec::with_capacity(objetos_mapa.len());
    let mut pend: Vec<Pendiente> = Vec::with_capacity(objetos_mapa.len());
    let mut indice: Mapa<u64, usize> =
        Mapa::with_capacity_and_hasher(objetos_mapa.len(), Default::default());
    let mut orden: Vec<u64> = Vec::with_capacity(objetos_mapa.len());
    let mut rotos = 0usize;
    let mut primer_error = None;
    // Los objetos se leen por tandas (en hilos si se puede: cada uno es
    // independiente de los demas) y se apuntan en el orden del mapa, asi que
    // sale lo mismo con uno que con varios.
    let hilos = hilos_de(o.hilos).min(objetos_mapa.len() / POR_TROZO);
    let tanda = POR_TROZO * hilos.max(1) * 8;
    let leer_uno = |pos: usize| objetos::leer(&sec.objetos, pos, v, &cl, o.limites.max_vertices);
    for trozo in objetos_mapa.chunks(tanda) {
        for (&(h, _), leido) in trozo.iter().zip(leer_tanda(trozo, hilos, &leer_uno)) {
            match leido {
                Ok(Leido::Entidad(e)) => {
                    if o.sin_entidades {
                        continue;
                    }
                    let EntLeida { e, p } = *e;
                    let h = if p.handle != 0 { p.handle } else { h };
                    orden.push(h);
                    indice.insert(h, ents.len());
                    ents.push(e);
                    pend.push(p);
                }
                Ok(Leido::Capa(c, lt)) => capas.push((c, lt)),
                Ok(Leido::TipoLinea(t)) => {
                    tipos.insert(t.handle, t.nombre.clone());
                    a.d.tipos_linea.push(t);
                }
                Ok(Leido::Estilo(e)) => {
                    estilos.insert(e.handle, e.nombre.clone());
                    a.d.estilos_texto.push(e);
                }
                Ok(Leido::Bloque(b)) => bloques.push(b),
                Ok(Leido::Presentacion(p, h)) => presentaciones.push((p, h)),
                Ok(Leido::DefImagen(h, r)) => {
                    imagenes.insert(h, r);
                }
                Ok(Leido::Geo(g)) => {
                    if a.d.geo.is_none() {
                        a.d.geo = Some(g);
                    }
                }
                Ok(Leido::PuntosCogo(p)) => a.d.puntos_cogo.extend(p),
                Ok(Leido::Nada) => {}
                Err(e) => {
                    rotos += 1;
                    if primer_error.is_none() {
                        primer_error = Some(format!("{h:X}: {e}"));
                    }
                }
            }
        }
    }
    // 2013+: los SAB de los solidos van aparte, en AcDs, por handle.
    if let Some(ds) = &sec.acds {
        let mut sab = acds::sab_por_handle(ds, o.limites.max_descomprimido);
        if !sab.is_empty() {
            for (e, p) in ents.iter_mut().zip(&pend) {
                let Some(e) = e else { continue };
                if e.tres_d.is_none() && objetos::es_acis(p.tipo, &e.forma) {
                    if let Some(bytes) = sab.remove(&e.handle) {
                        e.tres_d = Some(Box::new(Geom3d::Acis(DatosAcis {
                            binario: true,
                            bytes,
                        })));
                    }
                }
            }
        }
    }
    if rotos > 0 {
        a.d.avisos.push(format!(
            "{rotos} objetos no se pudieron leer (el primero, {})",
            primer_error.unwrap_or_default()
        ));
    }
    // Capas.
    let mut capa_de: Mapa<u64, u32> = Mapa::default();
    for (mut c, lt) in capas {
        c.tipo_linea = tipos
            .get(&lt)
            .cloned()
            .unwrap_or_else(|| "Continuous".into());
        let h = c.handle;
        let i = a.poner_capa(c);
        capa_de.insert(h, i);
    }
    a.capa("0");
    // Bloques: nombres por handle.
    let mut bloque_de: Mapa<u64, String> = Mapa::default();
    let mut usados: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut contador: Mapa<String, usize> = Mapa::default();
    for b in &bloques {
        let mut n = nombre_bloque(&b.nombre);
        // Los anonimos se guardan como «*U», «*D», «*X»... y cada lector
        // les pone numero: aqui, por orden y sin repetir.
        let anonimo_sin_numero = n.len() == 2 && n.starts_with('*');
        if anonimo_sin_numero || usados.contains(&n.to_lowercase()) {
            let base = n.clone();
            let k = contador.entry(base.to_lowercase()).or_insert(0);
            loop {
                *k += 1;
                let cand = format!("{base}{k}");
                if !usados.contains(&cand.to_lowercase()) {
                    n = cand;
                    break;
                }
            }
        }
        usados.insert(n.to_lowercase());
        bloque_de.insert(b.handle, n.clone());
        let i = a.bloque(&n);
        if let Some(x) = a.d.bloques.get_mut(i) {
            x.base = b.base;
            x.anonimo = b.anonimo || n.starts_with('*') && !x.es_modelo() && !x.es_papel();
            x.es_xref = b.xref;
            x.ruta_xref = b.ruta.clone();
            x.handle = b.handle;
        }
    }
    let modelo = bloque_de
        .get(&cab.h_modelo)
        .cloned()
        .unwrap_or_else(|| "*Model_Space".into());
    let papel = bloque_de
        .get(&cab.h_papel)
        .cloned()
        .unwrap_or_else(|| "*Paper_Space".into());
    let i_modelo = a.bloque(&modelo);
    let i_papel = a.bloque(&papel);
    // Presentaciones.
    for (mut p, h) in presentaciones {
        p.bloque = bloque_de.get(&h).cloned().unwrap_or_default();
        a.d.presentaciones.push(p);
    }
    a.d.presentaciones.sort_by_key(|p| p.orden);
    // Los hijos por dueno (en el orden del mapa) y el modo de cada una.
    let mut hijos_de: Mapa<u64, Vec<u64>> = Mapa::default();
    let mut modos: Vec<(u64, u8)> = Vec::with_capacity(orden.len());
    for h in &orden {
        if let Some(p) = indice.get(h).and_then(|&i| pend.get(i)) {
            if let Some(d) = p.dueno {
                hijos_de.entry(d).or_default().push(*h);
            }
            modos.push((*h, p.modo));
        }
    }
    drop(orden);
    let n_ents = ents.len();
    let mut r = Resolver {
        ents,
        tomada: vec![false; n_ents],
        pend,
        indice,
        capa_de: &capa_de,
        tipos: &tipos,
        estilos: &estilos,
        bloque_de: &bloque_de,
        imagenes: &imagenes,
        hijos_de: &hijos_de,
        colocadas: Vec::with_capacity(n_ents),
        nombres_tl: Vec::new(),
        tl_de: Mapa::default(),
    };
    // Cada bloque: sus entidades (2004+ en el orden del registro; si no, en
    // el del mapa).
    for b in &bloques {
        let Some(nombre) = bloque_de.get(&b.handle) else {
            continue;
        };
        let destino = a.bloque(nombre);
        let lista: &[u64] = if !b.entidades.is_empty() {
            &b.entidades
        } else {
            hijos_de.get(&b.handle).map_or(&[], Vec::as_slice)
        };
        for &h in lista {
            r.colocar(h, destino);
        }
    }
    // Las del modelo y el papel sin dueno explicito (modo 2 y 1) que no
    // estaban en ninguna lista.
    for (h, modo) in modos {
        let destino = match modo {
            2 => i_modelo,
            1 => i_papel,
            _ => continue,
        };
        r.colocar(h, destino);
    }
    r.mover_a(&mut a);
    Ok(a.terminar())
}

/// Cuantos objetos lee cada hilo de una vez.
const POR_TROZO: usize = 512;

/// Los hilos para leer: `0` los de la maquina (hasta 8); en Wasm, uno.
fn hilos_de(pedidos: usize) -> usize {
    #[cfg(target_family = "wasm")]
    {
        let _ = pedidos;
        1
    }
    #[cfg(not(target_family = "wasm"))]
    match pedidos {
        0 => std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(8),
        n => n.min(64),
    }
}

/// Lee los objetos de `trozo` (handle, posicion), en su orden. Con varios
/// hilos, cada uno coge trozos de [`POR_TROZO`] seguidos; lo de un hilo que
/// no arranca o se cae se lee aqui, como siempre.
fn leer_tanda<F>(trozo: &[(u64, usize)], hilos: usize, leer: &F) -> Vec<Resultado<Leido>>
where
    F: Fn(usize) -> Resultado<Leido> + Sync,
{
    let uno_a_uno = |t: &[(u64, usize)]| -> Vec<Resultado<Leido>> {
        t.iter().map(|&(_, pos)| leer(pos)).collect()
    };
    #[cfg(not(target_family = "wasm"))]
    if hilos > 1 && trozo.len() > POR_TROZO {
        let partes: Vec<&[(u64, usize)]> = trozo.chunks(POR_TROZO).collect();
        let siguiente = std::sync::atomic::AtomicUsize::new(0);
        let mut hechas: Vec<Option<Vec<Resultado<Leido>>>> = std::thread::scope(|s| {
            let trabajo = || {
                let mut v = Vec::new();
                loop {
                    let i = siguiente.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(t) = partes.get(i) else { break };
                    v.push((i, uno_a_uno(t)));
                }
                v
            };
            let lanzados: Vec<_> = (0..hilos.min(partes.len()))
                .filter_map(|_| {
                    std::thread::Builder::new()
                        .stack_size(8 << 20)
                        .spawn_scoped(s, trabajo)
                        .ok()
                })
                .collect();
            let mut r: Vec<Option<Vec<Resultado<Leido>>>> = partes.iter().map(|_| None).collect();
            for (i, x) in lanzados.into_iter().filter_map(|h| h.join().ok()).flatten() {
                if let Some(sitio) = r.get_mut(i) {
                    *sitio = Some(x);
                }
            }
            r
        });
        let mut todo = Vec::with_capacity(trozo.len());
        for (i, t) in partes.iter().enumerate() {
            match hechas.get_mut(i).and_then(Option::take) {
                Some(x) => todo.extend(x),
                None => todo.extend(uno_a_uno(t)),
            }
        }
        return todo;
    }
    let _ = hilos;
    uno_a_uno(trozo)
}

/// El numero de la pagina de codigos de la cabecera del fichero.
fn pagina(c: u16) -> u16 {
    match c {
        30 => 1252,
        29 => 1251,
        31 => 1253,
        32 => 1254,
        33 => 1255,
        34 => 1256,
        35 => 1257,
        36 => 874,
        37 => 932,
        38 => 936,
        39 => 949,
        40 => 950,
        41 => 1361,
        43 => 1250,
        _ => 1252,
    }
}

/// $MEASUREMENT de la seccion AcDb:Template (capitulo 22).
fn medicion(p: &[u8]) -> Option<i16> {
    let n = u16::from_le_bytes([*p.first()?, *p.get(1)?]) as usize;
    let a = *p.get(2 + n)?;
    let b = *p.get(3 + n)?;
    Some(i16::from_le_bytes([a, b]))
}

struct Resolver<'r> {
    ents: Vec<Option<Entidad>>,
    /// Si ya se coloco (o se la llevo su dueno): no se coloca otra vez.
    tomada: Vec<bool>,
    pend: Vec<Pendiente>,
    indice: Mapa<u64, usize>,
    capa_de: &'r Mapa<u64, u32>,
    tipos: &'r Mapa<u64, String>,
    estilos: &'r Mapa<u64, String>,
    bloque_de: &'r Mapa<u64, String>,
    imagenes: &'r Mapa<u64, String>,
    hijos_de: &'r Mapa<u64, Vec<u64>>,
    /// Donde va cada una ya resuelta (bloque, sitio en `ents`), en orden.
    colocadas: Vec<(usize, usize)>,
    /// Los nombres de tipo de linea que piden (`Dibujo::nombres_tipo_linea`).
    nombres_tl: Vec<String>,
    tl_de: Mapa<String, u32>,
}

impl Resolver<'_> {
    /// Toma la entidad `h` (su sitio en `ents`) si no se tomo ya.
    fn tomar(&mut self, h: u64) -> Option<usize> {
        let i = *self.indice.get(&h)?;
        let t = self.tomada.get_mut(i)?;
        if *t {
            return None;
        }
        *t = true;
        Some(i)
    }

    /// Los hijos de la entidad `i` (cada uno tiene un solo dueno), tomados.
    fn hijos(&mut self, i: usize) -> Vec<usize> {
        let Some(p) = self.pend.get(i) else {
            return Vec::new();
        };
        let lista: Vec<u64> = if !p.hijos.is_empty() {
            p.hijos.clone()
        } else {
            self.hijos_de.get(&p.handle).cloned().unwrap_or_default()
        };
        lista.into_iter().filter_map(|h| self.tomar(h)).collect()
    }

    /// Coloca la entidad `h` en el bloque `destino`, ya resuelta (nada si no
    /// es de las que se dibujan sueltas: VERTEX, SEQEND, ATTRIB, BLOCK,
    /// ENDBLK; o si ya se coloco). Se resuelve en su sitio: se mueve al
    /// final, con [`Resolver::mover_a`].
    fn colocar(&mut self, h: u64, destino: usize) {
        let Some(&i) = self.indice.get(&h) else {
            return;
        };
        match (self.pend.get(i), self.tomada.get(i)) {
            (Some(p), Some(false)) if p.vertice.is_none() && !matches!(p.tipo, 2 | 4 | 5 | 6) => {}
            _ => return,
        }
        if self.tomar(h).is_none() {
            return;
        }
        let Some(mut x) = self.ents.get_mut(i).and_then(Option::take) else {
            return;
        };
        self.convertir(i, &mut x);
        if let Some(sitio) = self.ents.get_mut(i) {
            *sitio = Some(x);
            self.colocadas.push((destino, i));
        }
    }

    /// La referencia al tipo de linea `n` (cada nombre se apunta una vez).
    fn ref_tl(&mut self, n: &str) -> RefTipoLinea {
        if let Some(&i) = self.tl_de.get(n) {
            return RefTipoLinea::Nombre(i);
        }
        let i = self.nombres_tl.len() as u32;
        self.nombres_tl.push(n.to_string());
        self.tl_de.insert(n.to_string(), i);
        RefTipoLinea::Nombre(i)
    }

    /// Resuelve los handles de la entidad `i` (que esta en `x`).
    fn convertir(&mut self, i: usize, x: &mut Entidad) {
        let Some(e) = self.pend.get(i) else { return };
        x.capa = self.capa_de.get(&e.capa).copied().unwrap_or(0);
        let tipos = self.tipos;
        let (lt_flags, tl) = (e.lt_flags, e.tipo_linea);
        x.tipo_linea = match (lt_flags, tl) {
            (_, Some(h)) => match tipos.get(&h) {
                Some(n) if n.eq_ignore_ascii_case("BYLAYER") => RefTipoLinea::PorCapa,
                Some(n) if n.eq_ignore_ascii_case("BYBLOCK") => RefTipoLinea::PorBloque,
                Some(n) => self.ref_tl(n),
                None => RefTipoLinea::PorCapa,
            },
            (1, _) => RefTipoLinea::PorBloque,
            (2, _) => self.ref_tl("Continuous"),
            _ => RefTipoLinea::PorCapa,
        };
        let Some(e) = self.pend.get(i) else { return };
        let referencia = e.referencia;
        let flags_polilinea = e.flags_polilinea;
        let malla_mn = e.malla_mn;
        let estilo = |h: u64| {
            self.estilos
                .get(&h)
                .cloned()
                .unwrap_or_else(|| "Standard".into())
        };
        match &mut x.forma {
            Forma::Texto(t) => t.estilo = estilo(referencia),
            Forma::TextoM(t) => t.estilo = estilo(referencia),
            Forma::Atributo(a) | Forma::DefAtributo(a) => a.texto.estilo = estilo(referencia),
            Forma::Insercion(fv) => {
                let Insercion {
                    bloque, atributos, ..
                } = &mut **fv;
                *bloque = self.bloque_de.get(&referencia).cloned().unwrap_or_default();
                for k in self.hijos(i) {
                    if self.pend.get(k).is_some_and(|p| p.tipo == 2) {
                        if let Some(mut h) = self.ents.get_mut(k).and_then(Option::take) {
                            self.convertir(k, &mut h);
                            atributos.push(h);
                        }
                    }
                }
            }
            Forma::Cota(k) => {
                k.bloque = self.bloque_de.get(&referencia).cloned().unwrap_or_default();
            }
            Forma::LiderM(m) => {
                if referencia != 0 {
                    m.bloque = self.bloque_de.get(&referencia).cloned();
                }
            }
            Forma::Imagen(fv) => {
                let Imagen { ruta, .. } = &mut **fv;
                *ruta = self.imagenes.get(&referencia).cloned().unwrap_or_default();
            }
            Forma::Polilinea { tipo, vertices, .. } => {
                let d3 = *tipo == TipoPolilinea::D3;
                for k in self.hijos(i) {
                    if let Some(v) = self.pend.get(k).and_then(|p| p.vertice.as_deref()) {
                        // Los puntos de control del marco de una spline no se ven.
                        if !d3 && v.flags & 16 != 0 {
                            continue;
                        }
                        vertices.push(v.v);
                    }
                }
            }
            Forma::Malla { vertices, caras } => {
                for k in self.hijos(i) {
                    if let Some(v) = self.pend.get(k).and_then(|p| p.vertice.as_deref()) {
                        match v.cara {
                            Some(c) => caras.push(c),
                            None => vertices.push(v.v.p),
                        }
                    }
                }
                if flags_polilinea & 16 != 0 {
                    let (m, n) = malla_mn;
                    *caras = crate::dxf::entidades::caras_de_malla(
                        m.max(0) as usize,
                        n.max(0) as usize,
                        flags_polilinea & 1 != 0,
                        flags_polilinea & 32 != 0,
                        vertices.len(),
                    );
                }
            }
            _ => {}
        }
    }

    /// Mueve las entidades colocadas a sus bloques, en el orden en que se
    /// colocaron. Si las del bloque que mas tiene (el espacio modelo) van en
    /// el orden de `ents`, ese vector se queda como el suyo, apretado en su
    /// sitio: sin un segundo vector de todas las entidades a la vez.
    fn mover_a(self, a: &mut Armador) {
        let Resolver {
            mut ents,
            colocadas,
            tomada,
            pend,
            indice,
            nombres_tl,
            ..
        } = self;
        a.d.nombres_tipo_linea = nombres_tl;
        // Lo de resolver ya no hace falta: fuera antes de mover.
        drop((tomada, pend, indice));
        // El bloque con mas entidades.
        let mut cuenta: Mapa<usize, usize> = Mapa::default();
        for &(d, _) in &colocadas {
            *cuenta.entry(d).or_default() += 1;
        }
        let grande = cuenta
            .iter()
            .max_by_key(|&(d, n)| (*n, std::cmp::Reverse(*d)))
            .map(|(&d, _)| d);
        let en_orden = grande.is_some_and(|g| {
            let mut ultimo = None;
            colocadas.iter().filter(|c| c.0 == g).all(|&(_, i)| {
                let ok = ultimo.map_or(true, |u| i > u);
                ultimo = Some(i);
                ok
            })
        }) && grande
            .is_some_and(|g| a.d.bloques.get(g).is_some_and(|b| b.entidades.is_empty()));
        let grande = if en_orden { grande } else { None };
        for &(d, i) in &colocadas {
            if Some(d) == grande {
                continue;
            }
            if let Some(e) = ents.get_mut(i).and_then(Option::take) {
                a.agregar(d, e);
            }
        }
        let Some(g) = grande else { return };
        // Las del grande, hacia delante en el mismo vector (cada una va a
        // un sitio igual o anterior al suyo, ya vacio o ya movido).
        let mut w = 0;
        for &(d, i) in &colocadas {
            if d != g {
                continue;
            }
            let e = ents.get_mut(i).and_then(Option::take);
            if let Some(sitio) = ents.get_mut(w) {
                *sitio = e;
            }
            w += 1;
        }
        ents.truncate(w);
        // `Option<Entidad>` mide lo mismo que `Entidad`: se recoge en el
        // mismo sitio (con filter_map; con flatten la biblioteca no lo hace
        // en su sitio y pide otro vector entero).
        #[allow(clippy::filter_map_identity)]
        let mut lista: Vec<Entidad> = ents.into_iter().filter_map(|e| e).collect();
        // Lo reservado para los objetos que no eran entidades.
        if lista.capacity() > lista.len() + lista.len() / 8 {
            lista.shrink_to_fit();
        }
        if let Some(b) = a.d.bloques.get_mut(g) {
            b.entidades = lista;
        }
    }
}
