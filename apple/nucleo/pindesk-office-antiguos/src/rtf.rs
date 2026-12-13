//! **RTF** (Android `LectorRtf.kt`): texto con formato, tablas sencillas e
//! imagenes. Lector propio a partir de la especificacion publica de RTF
//! 1.9.1: un recorrido de grupos `{…}` y palabras de control con su estado
//! (el de los caracteres y el del parrafo se guarda y se repone con cada
//! grupo).
//!
//! Se lee: negrita, cursiva, subrayado, tachado, tamano, color
//! (`\colortbl`), letra (`\fonttbl`), super/subindice, alineacion,
//! encabezados (por el nombre de su estilo o `\outlinelevel`), listas
//! (`\listtable` y `\ls`), tablas (`\trowd`/`\cellx`/`\cell`/`\row`, con
//! celdas unidas), Unicode (`\u` y `\uc`), la pagina de codigos
//! (`\ansicpg`) e imagenes `\pict` (PNG, JPEG, EMF, WMF, DIB). Lo demas
//! —encabezados y pies, notas, campos por dentro— se salta.

use std::collections::{BTreeSet, HashMap};

use encoding_rs::Encoding;

use crate::Motivo;
use crate::imagenes;
use crate::modelo::*;

#[derive(Clone, PartialEq)]
struct Car {
    negrita: bool,
    cursiva: bool,
    subrayado: bool,
    tachado: bool,
    medios: i32,
    color: i32,
    fuente: i32,
    vertical: i8,
    oculto: bool,
}

impl Default for Car {
    fn default() -> Self {
        Car {
            negrita: false,
            cursiva: false,
            subrayado: false,
            tachado: false,
            medios: 24,
            color: 0,
            fuente: -1,
            vertical: 0,
            oculto: false,
        }
    }
}

#[derive(Clone)]
struct Par {
    alin: Alineacion,
    en_tabla: bool,
    estilo: i32,
    ls: i32,
    ilvl: i32,
    esquema: i32,
}

impl Default for Par {
    fn default() -> Self {
        Par {
            alin: Alineacion::Izquierda,
            en_tabla: false,
            estilo: 0,
            ls: 0,
            ilvl: 0,
            esquema: -1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Destino {
    Texto,
    Saltar,
    Fuentes,
    Colores,
    Estilos,
    Foto,
    Listas,
    Sobrescrituras,
    TextoDeLista,
}

#[derive(Clone)]
struct Estado {
    car: Car,
    par: Par,
    destino: Destino,
    uc: i32,
}

#[derive(Clone, Copy)]
struct DefCelda {
    derecha: i32,
    horz: i32,
    vert: i32,
}

pub(crate) fn leer(b: &[u8]) -> Result<Documento, Motivo> {
    LectorRtf::nuevo(b).leer()
}

struct LectorRtf<'a> {
    b: &'a [u8],
    i: usize,
    e: Estado,
    pila: Vec<Estado>,
    fuentes: HashMap<i32, String>,
    colores: Vec<Option<u32>>,
    estilos: HashMap<i32, String>,
    codigos: &'static Encoding,
    nfcs_de_lista: HashMap<i32, Vec<i32>>,
    lista_de_ls: HashMap<i32, i32>,
    nfcs_en_curso: Vec<i32>,
    listid_en_curso: i32,
    ls_en_curso: i32,
    bloques: Vec<Bloque>,
    tramos: Vec<Tramo>,
    texto: String,
    car_del_texto: Option<Car>,
    texto_de_lista: String,
    bytes_pendientes: Vec<u8>,
    saltar_caracteres: i32,
    alto_pendiente: Option<u16>,
    salto_de_pagina: bool,
    hex: String,
    foto_tipo: &'static str,
    foto_ancho: i32,
    foto_alto: i32,
    escala_x: i32,
    escala_y: i32,
    foto_binaria: Option<Vec<u8>>,
    defs: Vec<DefCelda>,
    defs_nuevas: Vec<DefCelda>,
    horz_pend: i32,
    vert_pend: i32,
    filas: Vec<(Vec<Vec<Bloque>>, Vec<DefCelda>)>,
    celdas: Vec<Vec<Bloque>>,
    celda: Vec<Bloque>,
    estilo_en_curso: i32,
    nombre_en_curso: String,
    color_rgb: [i32; 3],
    color_puesto: bool,
    fuente_en_curso: i32,
    /// El destino que habia antes de un `\*` (un destino que se puede saltar
    /// si no se conoce).
    antes_del_asterisco: Option<Destino>,
}

impl<'a> LectorRtf<'a> {
    fn nuevo(b: &'a [u8]) -> Self {
        LectorRtf {
            b,
            i: 0,
            e: Estado {
                car: Car::default(),
                par: Par::default(),
                destino: Destino::Texto,
                uc: 1,
            },
            pila: Vec::new(),
            fuentes: HashMap::new(),
            colores: Vec::new(),
            estilos: HashMap::new(),
            codigos: encoding_rs::WINDOWS_1252,
            nfcs_de_lista: HashMap::new(),
            lista_de_ls: HashMap::new(),
            nfcs_en_curso: Vec::new(),
            listid_en_curso: 0,
            ls_en_curso: 0,
            bloques: Vec::new(),
            tramos: Vec::new(),
            texto: String::new(),
            car_del_texto: None,
            texto_de_lista: String::new(),
            bytes_pendientes: Vec::new(),
            saltar_caracteres: 0,
            alto_pendiente: None,
            salto_de_pagina: false,
            hex: String::new(),
            foto_tipo: "",
            foto_ancho: 0,
            foto_alto: 0,
            escala_x: 100,
            escala_y: 100,
            foto_binaria: None,
            defs: Vec::new(),
            defs_nuevas: Vec::new(),
            horz_pend: 0,
            vert_pend: 0,
            filas: Vec::new(),
            celdas: Vec::new(),
            celda: Vec::new(),
            estilo_en_curso: -1,
            nombre_en_curso: String::new(),
            color_rgb: [0; 3],
            color_puesto: false,
            fuente_en_curso: -1,
            antes_del_asterisco: None,
        }
    }

    fn leer(mut self) -> Result<Documento, Motivo> {
        let mut vueltas: u64 = 0;
        while self.i < self.b.len() {
            vueltas += 1;
            if vueltas > 200_000_000 {
                return Err(Motivo::Danado);
            }
            let c = self.b[self.i];
            match c {
                b'{' => {
                    self.volcar_bytes();
                    self.pila.push(self.e.clone());
                    self.i += 1;
                    if self.pila.len() > 4000 {
                        return Err(Motivo::Danado);
                    }
                }
                b'}' => {
                    self.volcar_bytes();
                    self.cerrar_grupo();
                    self.i += 1;
                }
                b'\\' => self.control(),
                b'\r' | b'\n' => self.i += 1,
                _ => {
                    self.caracter_crudo(c);
                    self.i += 1;
                }
            }
        }
        self.volcar_bytes();
        self.cerrar_parrafo(false, true);
        self.cerrar_tabla();
        Ok(Documento {
            bloques: self.bloques,
        })
    }

    fn cerrar_grupo(&mut self) {
        let saliendo = self.e.destino;
        if saliendo == Destino::Foto && self.pila.last().map(|e| e.destino) != Some(Destino::Foto) {
            self.terminar_foto();
        }
        let Some(anterior) = self.pila.pop() else {
            return;
        };
        // Al cerrar el grupo de un `\list` o un `\listoverride` se apunta lo leido.
        if saliendo == Destino::Listas
            && anterior.destino == Destino::Listas
            && self.listid_en_curso != 0
            && !self.nfcs_en_curso.is_empty()
        {
            self.nfcs_de_lista.insert(
                self.listid_en_curso,
                std::mem::take(&mut self.nfcs_en_curso),
            );
            self.listid_en_curso = 0;
        }
        if saliendo == Destino::Sobrescrituras
            && anterior.destino == Destino::Sobrescrituras
            && self.ls_en_curso != 0
        {
            self.lista_de_ls
                .insert(self.ls_en_curso, self.listid_en_curso);
            self.ls_en_curso = 0;
            self.listid_en_curso = 0;
        }
        if saliendo == Destino::Estilos && anterior.destino == Destino::Estilos {
            self.estilo_en_curso = -1;
        }
        self.e = anterior;
    }

    fn caracter_crudo(&mut self, c: u8) {
        match self.e.destino {
            Destino::Foto => {
                if char::from(c).is_alphanumeric() {
                    self.hex.push(char::from(c));
                }
            }
            Destino::Texto | Destino::TextoDeLista => self.bytes_pendientes.push(c),
            Destino::Fuentes => {
                if c == b';' {
                    if self.fuente_en_curso >= 0 {
                        self.fuentes.insert(
                            self.fuente_en_curso,
                            self.nombre_en_curso.trim().to_string(),
                        );
                    }
                    self.nombre_en_curso.clear();
                } else {
                    self.nombre_en_curso.push(char::from(c));
                }
            }
            Destino::Colores => {
                if c == b';' {
                    let [r, g, b] = self.color_rgb;
                    self.colores.push(self.color_puesto.then_some({
                        ((r as u32 & 0xFF) << 16) | ((g as u32 & 0xFF) << 8) | (b as u32 & 0xFF)
                    }));
                    self.color_puesto = false;
                    self.color_rgb = [0; 3];
                }
            }
            Destino::Estilos => {
                if c == b';' {
                    if self.estilo_en_curso != -2 {
                        self.estilos.insert(
                            self.estilo_en_curso.max(0),
                            self.nombre_en_curso.trim().to_string(),
                        );
                    }
                    self.nombre_en_curso.clear();
                } else {
                    self.nombre_en_curso.push(char::from(c));
                }
            }
            _ => {}
        }
    }

    /// Los bytes sueltos y los `\'hh` se juntan y se decodifican de una vez
    /// (paginas de codigos de dos bytes).
    fn volcar_bytes(&mut self) {
        if self.bytes_pendientes.is_empty() {
            return;
        }
        let b = std::mem::take(&mut self.bytes_pendientes);
        let (s, _, _) = self.codigos.decode(&b);
        let s = s.into_owned();
        for ch in s.chars() {
            self.emitir(ch);
        }
    }

    fn emitir(&mut self, ch: char) {
        if self.saltar_caracteres > 0 {
            self.saltar_caracteres -= 1;
            return;
        }
        match self.e.destino {
            Destino::Texto => {
                if self.e.car.oculto {
                    return;
                }
                if self.car_del_texto.as_ref() != Some(&self.e.car) {
                    self.cerrar_texto();
                    self.car_del_texto = Some(self.e.car.clone());
                }
                self.texto.push(ch);
            }
            Destino::TextoDeLista => self.texto_de_lista.push(ch),
            Destino::Fuentes | Destino::Estilos => self.nombre_en_curso.push(ch),
            _ => {}
        }
    }

    /// Una unidad UTF-16 de `\u`: las mitades de un par se juntan.
    fn emitir_unidad(&mut self, u: u16) {
        if (0xD800..0xDC00).contains(&u) {
            self.alto_pendiente = Some(u);
            return;
        }
        let ch = match self.alto_pendiente.take() {
            Some(alto) if (0xDC00..0xE000).contains(&u) => {
                let cp = 0x10000 + ((u32::from(alto) - 0xD800) << 10) + (u32::from(u) - 0xDC00);
                char::from_u32(cp).unwrap_or('\u{FFFD}')
            }
            _ => char::from_u32(u32::from(u)).unwrap_or('\u{FFFD}'),
        };
        self.emitir(ch);
    }

    fn cerrar_texto(&mut self) {
        if let Some(c) = &self.car_del_texto
            && !self.texto.is_empty()
        {
            let estilo = Estilo {
                negrita: c.negrita,
                cursiva: c.cursiva,
                subrayado: c.subrayado,
                tachado: c.tachado,
                tamano: Some(c.medios as f32 / 2.0),
                color: usize::try_from(c.color)
                    .ok()
                    .and_then(|i| self.colores.get(i).copied())
                    .flatten(),
                fuente: self.fuentes.get(&c.fuente).cloned(),
                vertical: c.vertical,
            };
            self.tramos
                .push(Tramo::texto(std::mem::take(&mut self.texto), estilo));
        }
        self.texto.clear();
        self.car_del_texto = None;
    }

    fn control(&mut self) {
        let b = self.b;
        self.i += 1;
        if self.i >= b.len() {
            return;
        }
        let c = b[self.i];
        if !c.is_ascii_alphabetic() {
            self.i += 1;
            match c {
                b'\'' => {
                    if self.i + 2 <= b.len() {
                        let v = std::str::from_utf8(&b[self.i..self.i + 2])
                            .ok()
                            .and_then(|h| u8::from_str_radix(h, 16).ok());
                        self.i += 2;
                        if let Some(v) = v {
                            if self.saltar_caracteres > 0 {
                                self.volcar_bytes();
                                self.saltar_caracteres -= 1;
                            } else if matches!(
                                self.e.destino,
                                Destino::Texto | Destino::TextoDeLista
                            ) {
                                self.bytes_pendientes.push(v);
                            } else if matches!(self.e.destino, Destino::Fuentes | Destino::Estilos)
                            {
                                let uno = [v];
                                let (s, _, _) = self.codigos.decode(&uno);
                                self.nombre_en_curso.push_str(&s);
                            }
                        }
                    }
                }
                b'*' => {
                    self.volcar_bytes();
                    self.antes_del_asterisco = Some(self.e.destino);
                    if !matches!(self.e.destino, Destino::Listas | Destino::Sobrescrituras) {
                        self.e.destino = Destino::Saltar;
                    }
                    return;
                }
                b'{' | b'}' | b'\\' => {
                    self.volcar_bytes();
                    self.emitir(char::from(c));
                }
                b'~' => {
                    self.volcar_bytes();
                    self.emitir(' ');
                }
                b'_' => {
                    self.volcar_bytes();
                    self.emitir('-');
                }
                b'\n' | b'\r' => {
                    self.volcar_bytes();
                    self.palabra("par", None);
                }
                b'\t' => {
                    self.volcar_bytes();
                    self.palabra("tab", None);
                }
                _ => {}
            }
            return;
        }
        let ini = self.i;
        while self.i < b.len() && b[self.i].is_ascii_alphabetic() {
            self.i += 1;
        }
        let nombre = String::from_utf8_lossy(&b[ini..self.i]).into_owned();
        let mut parametro: Option<i32> = None;
        if self.i < b.len() && (b[self.i] == b'-' || b[self.i].is_ascii_digit()) {
            let pi = self.i;
            self.i += 1;
            while self.i < b.len() && b[self.i].is_ascii_digit() && self.i - pi < 11 {
                self.i += 1;
            }
            parametro = std::str::from_utf8(&b[pi..self.i])
                .ok()
                .and_then(|s| s.parse::<i64>().ok())
                .map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);
        }
        if self.i < b.len() && b[self.i] == b' ' {
            self.i += 1;
        }
        if nombre == "bin" {
            let n = parametro.unwrap_or(0).max(0) as usize;
            if self.e.destino == Destino::Foto && self.i + n <= b.len() {
                self.foto_binaria = Some(b[self.i..self.i + n].to_vec());
            }
            self.i = self.i.saturating_add(n).min(b.len());
            return;
        }
        self.volcar_bytes();
        self.palabra(&nombre, parametro);
        self.antes_del_asterisco = None;
    }

    fn palabra(&mut self, n: &str, p: Option<i32>) {
        let en_texto = self.e.destino == Destino::Texto;
        // `{\*\shppict{\pict…}}`: la foto de verdad (la de `\nonshppict` es su copia antigua y se salta).
        if n == "shppict" {
            if self.antes_del_asterisco == Some(Destino::Texto) || self.e.destino == Destino::Texto
            {
                self.e.destino = Destino::Texto;
            }
            return;
        }
        let conocido = self.antes_del_asterisco;
        if self.e.destino == Destino::Saltar
            && (conocido.is_none() || conocido == Some(Destino::Saltar))
        {
            return;
        }
        if conocido.is_some()
            && self.e.destino == Destino::Saltar
            && n != "listtable"
            && n != "listoverridetable"
            && n != "pict"
        {
            return;
        }
        // Destinos
        match n {
            "fonttbl" => {
                self.e.destino = Destino::Fuentes;
                return;
            }
            "colortbl" => {
                self.e.destino = Destino::Colores;
                return;
            }
            "stylesheet" => {
                self.e.destino = Destino::Estilos;
                return;
            }
            "listtable" => {
                self.e.destino = Destino::Listas;
                return;
            }
            "listoverridetable" => {
                self.e.destino = Destino::Sobrescrituras;
                return;
            }
            "pict" => {
                if self.e.destino == Destino::Texto || conocido == Some(Destino::Texto) {
                    self.empezar_foto();
                } else {
                    self.e.destino = Destino::Saltar;
                }
                return;
            }
            "listtext" | "pntext" => {
                if self.e.destino == Destino::Texto {
                    self.e.destino = Destino::TextoDeLista;
                    self.texto_de_lista.clear();
                }
                return;
            }
            "nonshppict" | "info" | "header" | "headerl" | "headerr" | "headerf" | "footer"
            | "footerl" | "footerr" | "footerf" | "footnote" | "fldinst" | "annotation"
            | "atnid" | "atnauthor" | "xmlnstbl" | "themedata" | "colorschememapping"
            | "datastore" | "latentstyles" | "rsidtbl" | "generator" | "mmathPr" | "bkmkstart"
            | "bkmkend" | "objdata" | "nesttableprops" | "pgdsctbl" | "revtbl" | "listpicture"
            | "ftnsep" | "ftnsepc" | "aftnsep" | "aftnsepc" | "template" | "userprops"
            | "docvar" | "wgrffmtfilter" | "pnseclvl" | "fchars" | "lchars" | "falt" | "panose"
            | "leveltext" | "levelnumbers" | "sp" | "sn" | "sv" => {
                self.e.destino = Destino::Saltar;
                return;
            }
            _ => {}
        }
        match self.e.destino {
            Destino::Fuentes => {
                if n == "f" {
                    self.fuente_en_curso = p.unwrap_or(-1);
                    self.nombre_en_curso.clear();
                }
                return;
            }
            Destino::Colores => {
                let k = match n {
                    "red" => 0,
                    "green" => 1,
                    "blue" => 2,
                    _ => return,
                };
                self.color_rgb[k] = p.unwrap_or(0);
                self.color_puesto = true;
                return;
            }
            Destino::Estilos => {
                if matches!(n, "s" | "cs" | "ds" | "ts") {
                    self.estilo_en_curso = if n == "s" { p.unwrap_or(0) } else { -2 };
                    self.nombre_en_curso.clear();
                }
                return;
            }
            Destino::Listas => {
                match n {
                    "levelnfc" => self.nfcs_en_curso.push(p.unwrap_or(0)),
                    "listid" => self.listid_en_curso = p.unwrap_or(0),
                    "list" => {
                        self.nfcs_en_curso.clear();
                        self.listid_en_curso = 0;
                    }
                    _ => {}
                }
                return;
            }
            Destino::Sobrescrituras => {
                match n {
                    "listid" => self.listid_en_curso = p.unwrap_or(0),
                    "ls" => self.ls_en_curso = p.unwrap_or(0),
                    _ => {}
                }
                return;
            }
            Destino::Foto => {
                self.foto(n, p);
                return;
            }
            Destino::Saltar => return,
            Destino::Texto | Destino::TextoDeLista => {}
        }
        if n == "ansicpg" {
            if let Some(p) = p
                && let Some(enc) = pagina_de_codigos(p)
            {
                self.codigos = enc;
            }
            return;
        }
        if n == "uc" {
            self.e.uc = p.unwrap_or(1).clamp(0, 10);
            return;
        }
        if n == "u"
            && let Some(p) = p
        {
            let cp = if p < 0 { p + 65536 } else { p };
            self.emitir_unidad(cp as u16);
            self.saltar_caracteres = self.e.uc;
            return;
        }
        let car = &mut self.e.car;
        let par = &mut self.e.par;
        let encendido = p != Some(0);
        match n {
            "b" => car.negrita = encendido,
            "i" => car.cursiva = encendido,
            "ul" | "uld" | "uldb" | "uldash" | "uldashd" | "uldashdd" | "ulth" | "ulw"
            | "ulwave" | "uldb2" => car.subrayado = encendido,
            "ulnone" => car.subrayado = false,
            "strike" | "striked" => car.tachado = encendido,
            "fs" => car.medios = p.unwrap_or(24).clamp(2, 3276),
            "cf" => car.color = p.unwrap_or(0),
            "f" => car.fuente = p.unwrap_or(-1),
            "super" => car.vertical = 1,
            "sub" => car.vertical = -1,
            "nosupersub" => car.vertical = 0,
            "v" => car.oculto = encendido,
            "plain" => *car = Car::default(),
            "pard" => *par = Par::default(),
            "ql" => par.alin = Alineacion::Izquierda,
            "qc" => par.alin = Alineacion::Centro,
            "qr" => par.alin = Alineacion::Derecha,
            "qj" | "qd" => par.alin = Alineacion::Justificada,
            "intbl" => par.en_tabla = true,
            "s" => par.estilo = p.unwrap_or(0),
            "ls" => par.ls = p.unwrap_or(0),
            "ilvl" => par.ilvl = p.unwrap_or(0),
            "outlinelevel" => par.esquema = p.unwrap_or(-1),
            "par" | "sect" | "nestcell" => {
                if en_texto {
                    self.cerrar_parrafo(false, false)
                }
            }
            "page" => {
                if en_texto {
                    self.cerrar_parrafo(false, false);
                    self.salto_de_pagina = true;
                }
            }
            "line" => {
                if en_texto {
                    self.cerrar_texto();
                    self.tramos.push(Tramo::SaltoDeLinea);
                }
            }
            "tab" => {
                if en_texto {
                    self.cerrar_texto();
                    self.tramos.push(Tramo::Tabulador);
                }
            }
            "emdash" => self.emitir('—'),
            "endash" => self.emitir('–'),
            "bullet" => self.emitir('•'),
            "lquote" => self.emitir('‘'),
            "rquote" => self.emitir('’'),
            "ldblquote" => self.emitir('“'),
            "rdblquote" => self.emitir('”'),
            "emspace" | "enspace" | "qmspace" => self.emitir(' '),
            "trowd" => {
                self.defs_nuevas = Vec::new();
                self.horz_pend = 0;
                self.vert_pend = 0;
            }
            "clmgf" => self.horz_pend = 1,
            "clmrg" => self.horz_pend = 2,
            "clvmgf" => self.vert_pend = 3,
            "clvmrg" => self.vert_pend = 1,
            "cellx" => {
                self.defs_nuevas.push(DefCelda {
                    derecha: p.unwrap_or(0),
                    horz: self.horz_pend,
                    vert: self.vert_pend,
                });
                self.horz_pend = 0;
                self.vert_pend = 0;
                self.defs = self.defs_nuevas.clone();
            }
            "cell" => {
                if en_texto {
                    self.cerrar_parrafo(true, false)
                }
            }
            "row" if en_texto => self.cerrar_fila(),
            _ => {}
        }
    }

    fn cerrar_parrafo(&mut self, celda_fin: bool, fin: bool) {
        self.cerrar_texto();
        if fin && self.tramos.is_empty() && self.texto_de_lista.is_empty() {
            return;
        }
        let par = self.e.par.clone();
        let nombre = self
            .estilos
            .get(&par.estilo)
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        let titulo = titulo_por_nombre(&nombre).unwrap_or(if (0..=5).contains(&par.esquema) {
            (par.esquema + 1) as u8
        } else if nombre == "title" || nombre == "título" {
            1
        } else {
            0
        });
        let lista = (par.ls > 0 && titulo == 0).then(|| {
            let nivel = par.ilvl.clamp(0, 8);
            let nfc = self
                .lista_de_ls
                .get(&par.ls)
                .and_then(|l| self.nfcs_de_lista.get(l))
                .and_then(|n| n.get(nivel as usize).copied())
                .unwrap_or_else(|| {
                    let t = self.texto_de_lista.trim();
                    match t.chars().next() {
                        None => 0,
                        Some(c) if c.is_alphanumeric() => 0,
                        Some(_) => 23,
                    }
                });
            EnLista {
                numerada: nfc != 23 && nfc != 255,
                nivel: nivel as u8,
            }
        });
        let mut contenido = Vec::new();
        if lista.is_none() && !self.texto_de_lista.trim().is_empty() {
            contenido.push(Tramo::texto(self.texto_de_lista.clone(), Estilo::default()));
        }
        contenido.append(&mut self.tramos);
        self.texto_de_lista.clear();
        let p = Parrafo {
            tramos: contenido,
            titulo,
            alineacion: par.alin,
            lista,
            salto_de_pagina_antes: self.salto_de_pagina,
        };
        self.salto_de_pagina = false;
        if par.en_tabla || celda_fin {
            self.celda.push(Bloque::Parrafo(p));
            if celda_fin {
                let c = std::mem::take(&mut self.celda);
                self.celdas.push(c);
            }
        } else {
            self.cerrar_tabla();
            self.bloques.push(Bloque::Parrafo(p));
        }
    }

    fn cerrar_fila(&mut self) {
        self.cerrar_texto();
        if !self.tramos.is_empty() || !self.celda.is_empty() {
            if !self.tramos.is_empty() {
                let t = std::mem::take(&mut self.tramos);
                self.celda.push(Bloque::Parrafo(Parrafo::de(t)));
            }
            let c = std::mem::take(&mut self.celda);
            self.celdas.push(c);
        }
        let cs = std::mem::take(&mut self.celdas);
        self.filas.push((cs, self.defs.clone()));
    }

    fn cerrar_tabla(&mut self) {
        if !self.celdas.is_empty() {
            self.cerrar_fila();
        }
        if self.filas.is_empty() {
            return;
        }
        let mut bordes = BTreeSet::new();
        bordes.insert(0);
        for (_, d) in &self.filas {
            bordes.extend(d.iter().map(|x| x.derecha));
        }
        let rejilla: Vec<i32> = bordes.into_iter().collect();
        let anchos: Vec<i32> = rejilla.windows(2).map(|w| (w[1] - w[0]).max(1)).collect();
        let mut salida = Vec::new();
        for (cs, d) in std::mem::take(&mut self.filas) {
            let mut r = Vec::new();
            let mut k = 0usize;
            let mut izquierda = 0;
            while k < cs.len() {
                let def = d.get(k);
                let mut fin = k + 1;
                if def.map(|x| x.horz) == Some(1) {
                    while fin < cs.len() && d.get(fin).map(|x| x.horz) == Some(2) {
                        fin += 1;
                    }
                }
                let derecha = d.get(fin - 1).map(|x| x.derecha);
                let columnas = match derecha {
                    Some(der) if !anchos.is_empty() => {
                        let a = rejilla.iter().position(|&x| x == izquierda);
                        let b = rejilla.iter().position(|&x| x == der);
                        match (a, b) {
                            (Some(a), Some(b)) if b > a => (b - a) as i32,
                            _ => (fin - k) as i32,
                        }
                    }
                    _ => (fin - k) as i32,
                };
                let union = match def.map(|x| x.vert) {
                    Some(3) => Union::Empieza,
                    Some(1) => Union::Sigue,
                    _ => Union::No,
                };
                r.push(Celda {
                    bloques: cs[k..fin].iter().flatten().cloned().collect(),
                    columnas: columnas.max(1),
                    vertical: union,
                });
                izquierda = derecha.unwrap_or(izquierda);
                k = fin;
            }
            salida.push(Fila { celdas: r });
        }
        let maximo = salida
            .iter()
            .map(|f| f.celdas.iter().map(|c| c.columnas).sum::<i32>())
            .max()
            .unwrap_or(0);
        let anchos = if anchos.len() as i32 == maximo {
            anchos
        } else {
            Vec::new()
        };
        self.bloques.push(Bloque::Tabla(Tabla {
            filas: salida,
            anchos,
        }));
    }

    // ---------------------------------------------------------- fotos

    fn empezar_foto(&mut self) {
        self.e.destino = Destino::Foto;
        self.hex.clear();
        self.foto_tipo = "";
        self.foto_ancho = 0;
        self.foto_alto = 0;
        self.escala_x = 100;
        self.escala_y = 100;
        self.foto_binaria = None;
    }

    fn foto(&mut self, n: &str, p: Option<i32>) {
        match n {
            "pngblip" => self.foto_tipo = "png",
            "jpegblip" => self.foto_tipo = "jpeg",
            "emfblip" => self.foto_tipo = "emf",
            "wmetafile" => self.foto_tipo = "wmf",
            "dibitmap" => self.foto_tipo = "dib",
            "picwgoal" => self.foto_ancho = p.unwrap_or(0),
            "pichgoal" => self.foto_alto = p.unwrap_or(0),
            "picscalex" => self.escala_x = p.unwrap_or(100),
            "picscaley" => self.escala_y = p.unwrap_or(100),
            _ => {}
        }
    }

    fn terminar_foto(&mut self) {
        let datos = self.foto_binaria.take().or_else(|| de_hex(&self.hex));
        self.hex.clear();
        let Some(datos) = datos.filter(|d| !d.is_empty()) else {
            return;
        };
        if self.foto_tipo.is_empty() {
            return;
        }
        let bytes = if self.foto_tipo == "dib" {
            imagenes::dib_a_bmp(&datos)
        } else {
            datos
        };
        let ext = imagenes::extension(&bytes).unwrap_or(self.foto_tipo);
        let ancho = self.foto_ancho as f32 * self.escala_x as f32 / 100.0 / 20.0;
        let alto = self.foto_alto as f32 * self.escala_y as f32 / 100.0 / 20.0;
        // La foto va en el texto en curso (fuera del grupo `\pict`, que se esta cerrando).
        self.cerrar_texto();
        self.tramos.push(Tramo::Imagen(Imagen {
            extension: ext.to_string(),
            bytes,
            ancho,
            alto,
        }));
    }
}

fn de_hex(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len() / 2);
    for par in b.chunks_exact(2) {
        let a = char::from(par[0]).to_digit(16)?;
        let z = char::from(par[1]).to_digit(16)?;
        v.push((a * 16 + z) as u8);
    }
    Some(v)
}

/// El nivel de un estilo «heading 2», «Titulo 1», «Überschrift 3»…
fn titulo_por_nombre(nombre: &str) -> Option<u8> {
    for pre in [
        "heading",
        "título",
        "titulo",
        "titre",
        "überschrift",
        "titolo",
        "encabezado",
    ] {
        if let Some(resto) = nombre.strip_prefix(pre) {
            let resto = resto.trim_start();
            if let Some(d) = resto.chars().next().and_then(|c| c.to_digit(10))
                && (1..=9).contains(&d)
            {
                return Some(d.min(6) as u8);
            }
        }
    }
    None
}

/// La codificacion de un `\ansicpg`.
fn pagina_de_codigos(p: i32) -> Option<&'static Encoding> {
    match p {
        65001 => Some(encoding_rs::UTF_8),
        932 => Some(encoding_rs::SHIFT_JIS),
        936 => Some(encoding_rs::GBK),
        949 => Some(encoding_rs::EUC_KR),
        950 => Some(encoding_rs::BIG5),
        10000 => Some(encoding_rs::MACINTOSH),
        _ => Encoding::for_label(format!("windows-{p}").as_bytes())
            .or_else(|| Encoding::for_label(format!("cp{p}").as_bytes())),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn titulos_por_el_nombre_del_estilo() {
        assert_eq!(titulo_por_nombre("heading 2"), Some(2));
        assert_eq!(titulo_por_nombre("título 1"), Some(1));
        assert_eq!(titulo_por_nombre("überschrift 9"), Some(6));
        // Caso negativo: un estilo normal.
        assert_eq!(titulo_por_nombre("normal"), None);
        assert_eq!(titulo_por_nombre("heading"), None);
        assert!(pagina_de_codigos(1251).is_some());
        assert!(pagina_de_codigos(123456).is_none());
    }
}
