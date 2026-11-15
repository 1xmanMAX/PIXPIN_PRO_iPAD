//! **DXF** (ASCII y binario, R12 a 2018+), segun la DXF Reference de
//! Autodesk: se recorre el fichero una sola vez; cada entidad se junta en
//! un pequeno bufer de pares (prestados del fichero, sin copiar cadenas) y
//! se convierte al modelo en cuanto termina.

pub(crate) mod entidades;
mod pares;

use std::borrow::Cow;
use std::collections::HashMap;

use crate::armar::Armador;
use crate::error::{Error, Resultado};
use crate::modelo::*;
use crate::Opciones;
pub use pares::{parece_ascii, CENTINELA as CENTINELA_BINARIO};
use pares::{Par, Pares};

/// Grados a radianes.
pub(crate) fn rad(g: f64) -> f64 {
    g.to_radians()
}

/// Lo que queda por resolver al final (referencias por handle).
#[derive(Default)]
pub(crate) struct Pendientes {
    /// (bloque, indice de entidad, handle del IMAGEDEF).
    pub imagenes: Vec<(usize, usize, u64)>,
    /// (bloque, indice, handle del BLOCK_RECORD del contenido de una MLEADER).
    pub lideres: Vec<(usize, usize, u64)>,
    /// handle de IMAGEDEF -> ruta.
    pub defs_imagen: HashMap<u64, String>,
    /// handle de BLOCK_RECORD -> nombre.
    pub registros: HashMap<u64, String>,
    /// handle de la entidad -> su SAB (seccion ACDSDATA, 2013+).
    pub sab: HashMap<u64, Vec<u8>>,
}

pub(crate) struct Lector<'a> {
    pares: Pares<'a>,
    pub a: Armador,
    pub pend: Pendientes,
    pub opciones: &'a Opciones,
    buf: Vec<Par<'a>>,
}

/// Lee un DXF.
pub fn leer(datos: &[u8], binario: bool, opciones: &Opciones) -> Resultado<Dibujo> {
    let formato = if binario {
        Formato::DxfBinario
    } else {
        Formato::DxfAscii
    };
    let mut l = Lector {
        pares: Pares::nuevo(datos, binario),
        a: Armador::nuevo(formato, Version::R12),
        pend: Pendientes::default(),
        opciones,
        buf: Vec::with_capacity(64),
    };
    l.leer_todo()?;
    l.resolver();
    Ok(l.a.terminar())
}

impl<'a> Lector<'a> {
    fn leer_todo(&mut self) -> Resultado<()> {
        let mut vio_seccion = false;
        while let Some(p) = self.pares.siguiente()? {
            if p.codigo != 0 {
                continue;
            }
            if p.es("EOF") {
                break;
            }
            if !p.es("SECTION") {
                continue;
            }
            vio_seccion = true;
            let nombre = match self.pares.siguiente()? {
                Some(q) if q.codigo == 2 => q.s().to_uppercase(),
                Some(q) => {
                    self.pares.devolver(q);
                    String::new()
                }
                None => break,
            };
            match nombre.as_str() {
                "HEADER" => self.cabecera()?,
                "TABLES" => self.tablas()?,
                "BLOCKS" => self.bloques()?,
                "ENTITIES" => {
                    if self.opciones.sin_entidades {
                        self.saltar_seccion()?
                    } else {
                        let modelo = self.a.bloque("*Model_Space");
                        self.entidades(Some(modelo), &["ENDSEC"])?;
                    }
                }
                "OBJECTS" => self.objetos()?,
                "ACDSDATA" => self.acdsdata()?,
                _ => self.saltar_seccion()?,
            }
        }
        if !vio_seccion {
            return Err(Error::Corrupto("el DXF no tiene secciones".into()));
        }
        Ok(())
    }

    /// ACDSDATA (2013+): en cada ACDSRECORD, el handle de su entidad (320)
    /// y, tras «ASM_Data», el SAB en trozos 310.
    fn acdsdata(&mut self) -> Resultado<()> {
        let max = self.opciones.limites.max_descomprimido;
        let mut total = 0usize;
        let mut handle = 0u64;
        let mut en_asm = false;
        let mut datos: Vec<u8> = Vec::new();
        let cerrar = |handle: u64, datos: &mut Vec<u8>, pend: &mut Pendientes| {
            if handle != 0 && crate::acis::es_sab(datos) {
                pend.sab.insert(handle, std::mem::take(datos));
            }
            datos.clear();
        };
        while let Some(p) = self.pares.siguiente()? {
            match p.codigo {
                0 => {
                    cerrar(handle, &mut datos, &mut self.pend);
                    handle = 0;
                    en_asm = false;
                    if p.es("ENDSEC") {
                        return Ok(());
                    }
                }
                320 => handle = p.handle(),
                2 => en_asm = p.es("ASM_Data"),
                310 if en_asm => {
                    let b = p.binario();
                    total = total.saturating_add(b.len());
                    if total > max {
                        return Err(Error::Limite("datos ACIS del DXF"));
                    }
                    datos.extend_from_slice(&b);
                }
                _ => {}
            }
        }
        cerrar(handle, &mut datos, &mut self.pend);
        Ok(())
    }

    fn saltar_seccion(&mut self) -> Resultado<()> {
        while let Some(p) = self.pares.siguiente()? {
            if p.codigo == 0 && p.es("ENDSEC") {
                break;
            }
        }
        Ok(())
    }

    /// Junta en `self.buf` los pares hasta el siguiente codigo 0 (que se
    /// devuelve al lector). `None` al final del fichero.
    fn juntar(&mut self) -> Resultado<()> {
        self.buf.clear();
        let max = self
            .opciones
            .limites
            .max_vertices
            .saturating_mul(4)
            .max(1024);
        while let Some(p) = self.pares.siguiente()? {
            if p.codigo == 0 {
                self.pares.devolver(p);
                break;
            }
            if self.buf.len() >= max {
                return Err(Error::Limite("pares de una entidad"));
            }
            self.buf.push(p);
        }
        Ok(())
    }

    /// El siguiente codigo 0 (su nombre en mayusculas), o `None`.
    fn tipo(&mut self) -> Resultado<Option<Cow<'a, str>>> {
        loop {
            match self.pares.siguiente()? {
                None => return Ok(None),
                Some(p) if p.codigo == 0 => {
                    let b = p.bytes();
                    let b = b.trim_ascii();
                    if b.iter()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_')
                    {
                        if let Ok(t) = std::str::from_utf8(b) {
                            return Ok(Some(Cow::Borrowed(t)));
                        }
                    }
                    let t = p.s();
                    return Ok(Some(Cow::Owned(t.trim().to_uppercase())));
                }
                Some(_) => continue,
            }
        }
    }

    // ------------------------------------------------------------ cabecera

    fn cabecera(&mut self) -> Resultado<()> {
        let mut var = String::new();
        let mut version = None;
        let c = &mut self.a.d.cabecera;
        let mut punto = [0.0f64; 3];
        let mut con_punto = false;
        let cerrar = |var: &str, punto: [f64; 3], c: &mut Cabecera| {
            let util = |p: [f64; 3]| {
                if p.iter().all(|v| v.is_finite() && v.abs() < 1e19) {
                    Some(p)
                } else {
                    None
                }
            };
            match var {
                "$EXTMIN" => c.ext_min = util(punto),
                "$EXTMAX" => c.ext_max = util(punto),
                "$PEXTMIN" => c.pext_min = util(punto),
                "$PEXTMAX" => c.pext_max = util(punto),
                "$LIMMIN" => c.lim_min = [punto[0], punto[1]],
                "$LIMMAX" => c.lim_max = [punto[0], punto[1]],
                "$INSBASE" => c.base = punto,
                _ => {}
            }
        };
        while let Some(p) = self.pares.siguiente()? {
            match p.codigo {
                0 => {
                    if con_punto {
                        cerrar(&var, punto, c);
                    }
                    if p.es("ENDSEC") {
                        break;
                    }
                }
                9 => {
                    if con_punto {
                        cerrar(&var, punto, c);
                    }
                    var = p.s().trim().to_uppercase();
                    punto = [0.0; 3];
                    con_punto = false;
                }
                10 | 20 | 30 => {
                    if let Some(x) = punto.get_mut((p.codigo / 10 - 1) as usize) {
                        *x = p.f();
                    }
                    con_punto = true;
                }
                _ => match var.as_str() {
                    "$ACADVER" => version = Version::de_codigo(p.s().trim()),
                    "$INSUNITS" => c.insunits = p.i() as i16,
                    "$LUNITS" => c.lunits = p.i() as i16,
                    "$MEASUREMENT" => c.medicion = Some(p.i() as i16),
                    "$LTSCALE" => c.ltscale = p.f(),
                    "$TEXTSIZE" => c.textsize = p.f(),
                    "$DIMSCALE" => c.dimscale = p.f(),
                    "$DIMASZ" => c.dimasz = p.f(),
                    "$ANGBASE" => c.angbase = rad(p.f()),
                    "$ANGDIR" => c.angdir = p.i() as i16,
                    "$PDMODE" => c.pdmode = p.i() as i16,
                    "$PDSIZE" => c.pdsize = p.f(),
                    "$DWGCODEPAGE" => c.codepage = p.s().trim().to_string(),
                    "$CLAYER" => c.capa_actual = p.s(),
                    "$TILEMODE" => c.tilemode = p.i() as i16,
                    _ => {}
                },
            }
        }
        if let Some(v) = version {
            self.a.d.version = v;
        }
        Ok(())
    }

    // -------------------------------------------------------------- tablas

    fn tablas(&mut self) -> Resultado<()> {
        loop {
            let Some(t) = self.tipo()? else {
                return Ok(());
            };
            match &*t {
                "ENDSEC" => return Ok(()),
                "TABLE" | "ENDTAB" => {
                    self.juntar()?;
                }
                "LAYER" => {
                    self.juntar()?;
                    let c = entidades::capa(&self.buf);
                    self.a.poner_capa(c);
                }
                "LTYPE" => {
                    self.juntar()?;
                    let t = entidades::tipo_linea(&self.buf);
                    self.a.d.tipos_linea.push(t);
                }
                "STYLE" => {
                    self.juntar()?;
                    let e = entidades::estilo(&self.buf);
                    self.a.d.estilos_texto.push(e);
                }
                "BLOCK_RECORD" => {
                    self.juntar()?;
                    let mut nombre = String::new();
                    let mut h = 0;
                    for p in &self.buf {
                        match p.codigo {
                            2 => nombre = p.s(),
                            5 => h = p.handle(),
                            _ => {}
                        }
                    }
                    if !nombre.is_empty() {
                        self.pend.registros.insert(h, nombre);
                    }
                }
                _ => {
                    self.juntar()?;
                }
            }
        }
    }

    // ------------------------------------------------------------- bloques

    fn bloques(&mut self) -> Resultado<()> {
        loop {
            let Some(t) = self.tipo()? else {
                return Ok(());
            };
            match &*t {
                "ENDSEC" => return Ok(()),
                "BLOCK" => {
                    self.juntar()?;
                    let mut nombre = String::new();
                    let mut base = [0.0; 3];
                    let mut flags = 0i64;
                    let mut ruta = String::new();
                    let mut h = 0;
                    for p in &self.buf {
                        match p.codigo {
                            2 => nombre = p.s(),
                            3 if nombre.is_empty() => nombre = p.s(),
                            10 => base[0] = p.f(),
                            20 => base[1] = p.f(),
                            30 => base[2] = p.f(),
                            70 => flags = p.i(),
                            1 => ruta = p.s(),
                            5 => h = p.handle(),
                            _ => {}
                        }
                    }
                    let i = self.a.bloque(&nombre);
                    if let Some(b) = self.a.d.bloques.get_mut(i) {
                        b.base = base;
                        b.anonimo = flags & 1 != 0 || nombre.starts_with('*');
                        b.es_xref = flags & 4 != 0;
                        b.ruta_xref = ruta;
                        b.handle = h;
                    }
                    let destino = if self.opciones.sin_entidades {
                        None
                    } else {
                        Some(i)
                    };
                    self.entidades(destino, &["ENDBLK"])?;
                    self.juntar()?; // los pares del ENDBLK
                }
                _ => {
                    self.juntar()?;
                }
            }
        }
    }

    // ----------------------------------------------------------- entidades

    /// Lee entidades hasta uno de `fin` (que se consume) y las agrega a
    /// `bloque` (`None`: se leen y se tiran). En el espacio modelo las de
    /// `67 = 1` van al espacio papel.
    fn entidades(&mut self, bloque: Option<usize>, fin: &[&str]) -> Resultado<()> {
        let mut siguiente: Option<Cow<'a, str>> = None;
        loop {
            let t = match siguiente.take() {
                Some(t) => t,
                None => match self.tipo()? {
                    Some(t) => t,
                    None => return Ok(()),
                },
            };
            if fin.contains(&&*t) || t == "ENDSEC" || t == "EOF" {
                if t == "ENDSEC" && !fin.contains(&"ENDSEC") {
                    // Bloque sin ENDBLK: la seccion se acaba igual.
                    self.pares.devolver(Par {
                        codigo: 0,
                        valor: pares::Valor::Texto(b"ENDSEC"),
                    });
                }
                return Ok(());
            }
            self.a.objetos += 1;
            if self.a.objetos > self.opciones.limites.max_objetos {
                return Err(Error::Limite("numero de entidades"));
            }
            self.juntar()?;
            let papel = self.buf.iter().any(|p| p.codigo == 67 && p.i() == 1);
            let mut e = match &*t {
                "POLYLINE" => {
                    let (e, t2) = self.polilinea()?;
                    siguiente = t2;
                    e
                }
                "INSERT" => {
                    let (e, t2) = self.insercion()?;
                    siguiente = t2;
                    e
                }
                "VERTEX" | "SEQEND" | "ATTRIB" => continue,
                _ => entidades::entidad(&t, &self.buf, &mut self.a, &mut self.pend),
            };
            let Some(b) = bloque else { continue };
            let destino = if papel && self.a.d.bloques.get(b).is_some_and(Bloque::es_modelo) {
                self.a.bloque("*Paper_Space")
            } else {
                b
            };
            let idx = self
                .a
                .d
                .bloques
                .get(destino)
                .map_or(0, |b| b.entidades.len());
            if let Forma::Imagen(_) = e.forma {
                if let Some(h) = entidades::buscar_handle(&self.buf, 340) {
                    self.pend.imagenes.push((destino, idx, h));
                }
            }
            if let Forma::LiderM(_) = e.forma {
                if let Some(h) = entidades::buscar_handle(&self.buf, 344) {
                    self.pend.lideres.push((destino, idx, h));
                }
            }
            if e.handle == 0 {
                e.handle = entidades::buscar_handle(&self.buf, 5).unwrap_or(0);
            }
            self.a.agregar(destino, e);
        }
    }

    /// POLYLINE con sus VERTEX hasta SEQEND. Devuelve el tipo siguiente si
    /// no hubo SEQEND (ficheros mal cerrados).
    fn polilinea(&mut self) -> Resultado<(Entidad, Option<Cow<'a, str>>)> {
        let cab: Vec<Par<'a>> = std::mem::take(&mut self.buf);
        // Los pares de todos los VERTEX seguidos en un solo vector (y donde
        // empieza y acaba cada uno), no un vector por vertice.
        let mut pares: Vec<Par<'a>> = Vec::new();
        let mut rangos: Vec<(usize, usize)> = Vec::new();
        let mut siguiente = None;
        let max = self.opciones.limites.max_vertices;
        loop {
            match self.tipo()? {
                Some(t) if t == "VERTEX" => {
                    self.juntar()?;
                    if rangos.len() >= max {
                        return Err(Error::Limite("vertices de una polilinea"));
                    }
                    let ini = pares.len();
                    pares.extend_from_slice(&self.buf);
                    rangos.push((ini, pares.len()));
                }
                Some(t) if t == "SEQEND" => {
                    self.juntar()?;
                    break;
                }
                otro => {
                    siguiente = otro;
                    break;
                }
            }
        }
        let verts: Vec<&[Par<'a>]> = rangos
            .iter()
            .filter_map(|&(i, j)| pares.get(i..j))
            .collect();
        let e = entidades::polilinea(&cab, &verts, &mut self.a);
        self.buf = cab;
        Ok((e, siguiente))
    }

    /// INSERT con sus ATTRIB (si los trae) hasta SEQEND.
    fn insercion(&mut self) -> Resultado<(Entidad, Option<Cow<'a, str>>)> {
        let cab: Vec<Par<'a>> = std::mem::take(&mut self.buf);
        let mut atributos = Vec::new();
        let mut siguiente = None;
        loop {
            match self.tipo()? {
                Some(t) if t == "ATTRIB" => {
                    self.juntar()?;
                    let at = entidades::entidad("ATTRIB", &self.buf, &mut self.a, &mut self.pend);
                    atributos.push(at);
                }
                Some(t) if t == "SEQEND" && !atributos.is_empty() => {
                    self.juntar()?;
                    break;
                }
                otro => {
                    siguiente = otro;
                    break;
                }
            }
        }
        let mut e = entidades::entidad("INSERT", &cab, &mut self.a, &mut self.pend);
        if let Forma::Insercion(fv) = &mut e.forma {
            fv.atributos = atributos;
        }
        self.buf = cab;
        Ok((e, siguiente))
    }

    // ------------------------------------------------------------- objetos

    fn objetos(&mut self) -> Resultado<()> {
        loop {
            let Some(t) = self.tipo()? else {
                return Ok(());
            };
            match &*t {
                "ENDSEC" => return Ok(()),
                "LAYOUT" => {
                    self.juntar()?;
                    let (p, h) = entidades::presentacion(&self.buf);
                    self.a.d.presentaciones.push(p);
                    // El bloque se resuelve al final por el handle.
                    if let Some(h) = h {
                        let n = self.a.d.presentaciones.len() - 1;
                        self.pend.lideres.push((usize::MAX, n, h));
                    }
                }
                "IMAGEDEF" => {
                    self.juntar()?;
                    let mut h = 0;
                    let mut ruta = String::new();
                    for p in &self.buf {
                        match p.codigo {
                            5 => h = p.handle(),
                            1 => ruta = p.s(),
                            _ => {}
                        }
                    }
                    self.pend.defs_imagen.insert(h, ruta);
                }
                _ => self.juntar()?,
            }
        }
    }

    /// Las referencias por handle que no se podian resolver al leer.
    fn resolver(&mut self) {
        let Pendientes {
            imagenes,
            lideres,
            defs_imagen,
            registros,
            mut sab,
        } = std::mem::take(&mut self.pend);
        if !sab.is_empty() {
            for e in self.a.d.bloques.iter_mut().flat_map(|b| &mut b.entidades) {
                if e.tres_d.is_none() && entidades::es_acis(e.tipo()) {
                    if let Some(bytes) = sab.remove(&e.handle) {
                        e.tres_d = Some(Box::new(Geom3d::Acis(DatosAcis {
                            binario: true,
                            bytes,
                        })));
                    }
                }
            }
        }
        for (b, i, h) in imagenes {
            let Some(ruta) = defs_imagen.get(&h) else {
                continue;
            };
            if let Some(Forma::Imagen(im)) = self
                .a
                .d
                .bloques
                .get_mut(b)
                .and_then(|b| b.entidades.get_mut(i))
                .map(|e| &mut e.forma)
            {
                im.ruta = ruta.clone();
            }
        }
        for (b, i, h) in lideres {
            let Some(nombre) = registros.get(&h) else {
                continue;
            };
            if b == usize::MAX {
                if let Some(p) = self.a.d.presentaciones.get_mut(i) {
                    p.bloque = nombre.clone();
                }
                continue;
            }
            if let Some(Forma::LiderM(m)) = self
                .a
                .d
                .bloques
                .get_mut(b)
                .and_then(|b| b.entidades.get_mut(i))
                .map(|e| &mut e.forma)
            {
                m.bloque = Some(nombre.clone());
            }
        }
        // Una presentacion sin bloque conocido: por su nombre.
        for p in &mut self.a.d.presentaciones {
            if p.bloque.is_empty() && p.nombre.eq_ignore_ascii_case("Model") {
                p.bloque = "*Model_Space".into();
            }
        }
    }
}
