//! MPX: el formato de texto de Project 4.0/98. Las palabras (unidades, tipos de vinculo, si/no...)
//! van en el idioma de quien lo escribio, que el archivo no declara: se prueba con cada idioma
//! conocido y se queda el que menos valores deja sin entender.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use crate::calculo;
use crate::calendario::{resolver_excepciones, ExcepcionCruda};
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::*;
use crate::mpx_idiomas::{Idioma, IDIOMAS, INGLES};
use crate::texto;
use crate::tiempo::{Fecha, FechaHora};

/// Parte una linea en campos. Las comillas solo cuentan al principio de un campo; dentro, `""`
/// es una comilla. Un delimitador al final no anade un campo vacio.
pub(crate) fn campos_de(linea: &str, delim: char) -> Vec<String> {
    let mut salida = Vec::new();
    let mut resto = linea;
    loop {
        let mut campo = String::new();
        if let Some(r) = resto.strip_prefix('"') {
            let mut it = r.char_indices().peekable();
            let mut fin = r.len();
            while let Some((i, c)) = it.next() {
                if c == '"' {
                    if it.peek().is_some_and(|x| x.1 == '"') {
                        campo.push('"');
                        it.next();
                    } else {
                        fin = i + 1;
                        break;
                    }
                } else {
                    campo.push(c);
                }
            }
            resto = &r[fin..];
        }
        // Lo que quede hasta el siguiente delimitador se anade al campo.
        match resto.find(delim) {
            Some(i) => {
                campo.push_str(&resto[..i]);
                salida.push(campo);
                resto = &resto[i + delim.len_utf8()..];
                if resto.is_empty() {
                    break;
                }
            }
            None => {
                campo.push_str(resto);
                salida.push(campo);
                break;
            }
        }
    }
    salida
}

/// Lo que fijan los registros 10, 11 y 12 (o, si faltan, el idioma).
struct Ajustes<'a> {
    idioma: &'a Idioma,
    delim: char,
    moneda: String,
    miles: char,
    decimal: char,
    orden_fecha: u8,
    sep_fecha: char,
    sep_hora: char,
    horas_dia: f64,
    horas_semana: f64,
    /// Valores que no se pudieron interpretar: sirve para elegir idioma.
    errores: Cell<usize>,
}

impl Ajustes<'_> {
    fn error(&self) {
        self.errores.set(self.errores.get() + 1);
    }

    /// Numero con los separadores del archivo; ignora moneda y espacios delante y texto detras.
    /// Devuelve tambien lo que sigue al numero.
    fn numero_y_resto<'s>(&self, s: &'s str) -> Option<(f64, &'s str)> {
        let mut t = s.trim();
        let entre_parentesis = t.starts_with('(') && t.ends_with(')');
        if entre_parentesis {
            t = &t[1..t.len() - 1];
        }
        if !self.moneda.is_empty() {
            t = t.trim_start_matches(self.moneda.as_str());
        }
        let t = t.trim_start_matches(|c: char| {
            !(c.is_ascii_digit() || c == '-' || c == '+' || c == self.decimal)
        });
        let mut limpio = String::new();
        let mut fin = t.len();
        for (i, c) in t.char_indices() {
            if c.is_ascii_digit() || ((c == '-' || c == '+') && limpio.is_empty()) {
                limpio.push(c);
            } else if c == self.decimal && !limpio.contains('.') {
                limpio.push('.');
            } else if c == self.miles
                && t[i + c.len_utf8()..].starts_with(|x: char| x.is_ascii_digit())
                && !limpio.is_empty()
            {
                // separador de miles
            } else {
                fin = i;
                break;
            }
        }
        let v: f64 = limpio.parse().ok()?;
        Some((if entre_parentesis { -v } else { v }, &t[fin..]))
    }

    fn numero(&self, s: &str) -> Option<f64> {
        self.numero_y_resto(s).map(|x| x.0)
    }

    fn unidad(&self, texto: &str) -> Option<Unidad> {
        const NORMALES: [Unidad; 7] = [
            Unidad::Minutos,
            Unidad::Horas,
            Unidad::Dias,
            Unidad::Semanas,
            Unidad::Meses,
            Unidad::Anios,
            Unidad::Porcentaje,
        ];
        const TRANSCURRIDAS: [Unidad; 7] = [
            Unidad::MinutosT,
            Unidad::HorasT,
            Unidad::DiasT,
            Unidad::SemanasT,
            Unidad::MesesT,
            Unidad::AniosT,
            Unidad::PorcentajeT,
        ];
        let t = texto.trim().trim_end_matches(['?', '.']).to_lowercase();
        if t.is_empty() {
            return Some(Unidad::Dias);
        }
        for idioma in [self.idioma, &INGLES] {
            for k in 0..7 {
                if idioma.unidades[k].iter().any(|u| *u == t) {
                    return Some(NORMALES[k]);
                }
                if !idioma.transcurridas[k].is_empty() && idioma.transcurridas[k] == t {
                    return Some(TRANSCURRIDAS[k]);
                }
            }
        }
        // Ingles con prefijo de transcurrida: «edays», «ehrs».
        if let Some(r) = t.strip_prefix('e') {
            if let Some(k) = INGLES.unidades.iter().position(|l| l.contains(&r)) {
                return Some(TRANSCURRIDAS[k]);
            }
        }
        None
    }

    fn duracion(&self, s: &str) -> Option<Duracion> {
        let (v, resto) = self.numero_y_resto(s)?;
        let estimada = resto.trim_end().ends_with('?');
        let unidad = self.unidad(resto).unwrap_or_else(|| {
            self.error();
            Unidad::Dias
        });
        Some(Duracion {
            valor: v,
            unidad,
            estimada,
        })
    }

    /// Una duracion expresada en horas (trabajo).
    fn horas(&self, s: &str) -> Option<f64> {
        let d = self.duracion(s)?;
        let conv = Conversion {
            minutos_dia: self.horas_dia * 60.0,
            minutos_semana: self.horas_semana * 60.0,
            dias_mes: 20.0,
        };
        conv.minutos_de(d.unidad).map(|m| d.valor * m / 60.0)
    }

    /// Importe por unidad de tiempo -> importe por hora.
    fn tasa(&self, s: &str) -> Option<f64> {
        let (importe, unidad) = match s.rsplit_once('/') {
            Some((a, u)) => (self.numero(a)?, self.unidad(u).unwrap_or(Unidad::Horas)),
            None => (self.numero(s)?, Unidad::Horas),
        };
        let horas = match unidad {
            Unidad::Minutos | Unidad::MinutosT => 1.0 / 60.0,
            Unidad::Dias => self.horas_dia,
            Unidad::Semanas => self.horas_semana,
            Unidad::Meses => self.horas_dia * 20.0,
            Unidad::Anios => self.horas_semana * 52.0,
            Unidad::DiasT => 24.0,
            Unidad::SemanasT => 168.0,
            _ => 1.0,
        };
        Some(if horas > 0.0 {
            importe / horas
        } else {
            importe
        })
    }

    fn es_na(&self, s: &str) -> bool {
        let t = s.trim();
        t.is_empty()
            || t.eq_ignore_ascii_case("NA")
            || t.to_lowercase() == self.idioma.na.to_lowercase()
    }

    fn si(&self, s: &str) -> Option<bool> {
        let t = s.trim().to_lowercase();
        if t.is_empty() {
            return None;
        }
        Some(!(t == self.idioma.no.to_lowercase() || t == "no" || t == "0"))
    }

    fn mes(&self, s: &str) -> Option<u32> {
        let t = s.trim().trim_end_matches('.').to_lowercase();
        if t.chars().count() < 3 {
            return None;
        }
        for idioma in [self.idioma, &INGLES] {
            if let Some(i) = idioma.meses.iter().position(|m| m.starts_with(&t)) {
                return Some(i as u32 + 1);
            }
        }
        None
    }

    /// `hh:mm` con AM/PM opcional -> minutos del dia.
    fn hora(&self, s: &str) -> Option<u16> {
        let t = s.trim().to_lowercase();
        let (cuerpo, pm, am) =
            if let Some(r) = t.strip_suffix("pm").or_else(|| t.strip_suffix("p.m.")) {
                (r.trim(), true, false)
            } else if let Some(r) = t.strip_suffix("am").or_else(|| t.strip_suffix("a.m.")) {
                (r.trim(), false, true)
            } else {
                (t.as_str(), false, false)
            };
        let mut p = cuerpo.split([self.sep_hora, ':', '.']);
        let mut h: u16 = p.next()?.trim().parse().ok().filter(|h| *h < 24)?;
        let m: u16 = p
            .next()
            .map_or(Some(0), |x| x.trim().parse().ok())
            .filter(|m| *m < 60)?;
        if pm && h < 12 {
            h += 12;
        }
        if am && h == 12 {
            h = 0;
        }
        Some(h * 60 + m)
    }

    /// Fecha (y hora, si viene) en el orden y con los separadores del archivo.
    fn fecha(&self, s: &str) -> Option<FechaHora> {
        if self.es_na(s) {
            return None;
        }
        let r = self.fecha_sin_contar(s);
        if r.is_none() {
            self.error();
        }
        r
    }

    fn fecha_sin_contar(&self, s: &str) -> Option<FechaHora> {
        let mut t = s.trim();
        // Nombre abreviado del dia de la semana delante: se ignora.
        if let Some((primero, resto)) = t.split_once(' ') {
            if !primero.is_empty()
                && primero.chars().all(|c| c.is_alphabetic() || c == '.')
                && resto.trim_start().starts_with(|c: char| c.is_ascii_digit())
            {
                t = resto.trim_start();
            }
        }
        // La fecha: tres partes separadas por algo que no sea letra ni digito (salvo espacio tras el mes en letras).
        let mut partes: Vec<&str> = Vec::new();
        let mut pos = 0usize;
        let b = t.as_bytes();
        while partes.len() < 3 && pos < t.len() {
            let ini = pos;
            while pos < t.len() && (b[pos].is_ascii_alphanumeric() || b[pos] >= 0x80) {
                pos += 1;
            }
            if pos == ini {
                return None;
            }
            partes.push(&t[ini..pos]);
            if partes.len() < 3 {
                // Separador (uno o varios caracteres que no son alfanumericos).
                while pos < t.len() && !(b[pos].is_ascii_alphanumeric() || b[pos] >= 0x80) {
                    pos += 1;
                }
            }
        }
        if partes.len() != 3 {
            return None;
        }
        let resto = t[pos..].trim();
        let (ia, im, id) = match self.orden_fecha {
            0 => (2, 0, 1),
            2 => (0, 1, 2),
            _ => (2, 1, 0),
        };
        let mes = partes[im]
            .parse::<u32>()
            .ok()
            .or_else(|| self.mes(partes[im]))?;
        let dia: u32 = partes[id].parse().ok()?;
        let mut anio: i32 = partes[ia].parse().ok()?;
        if partes[ia].len() <= 2 {
            // Project no representa fechas anteriores a 1984: los anos de dos cifras 84-99 son
            // del siglo XX y el resto del XXI (asi el resultado no depende de la fecha de hoy).
            anio += if anio >= 84 { 1900 } else { 2000 };
        }
        let fecha = Fecha::de_amd(anio, mes, dia)?;
        let minuto = if resto.is_empty() {
            0
        } else {
            self.hora(resto)?
        };
        Some(FechaHora { fecha, minuto })
    }

    fn porcentaje(&self, s: &str) -> Option<f64> {
        self.numero(s.trim().trim_end_matches('%'))
    }

    fn tipo_vinculo(&self, s: &str) -> Option<TipoVinculo> {
        const TIPOS: [TipoVinculo; 4] = [
            TipoVinculo::FF,
            TipoVinculo::FC,
            TipoVinculo::CF,
            TipoVinculo::CC,
        ];
        let t = s.to_uppercase();
        for idioma in [self.idioma, &INGLES] {
            if let Some(i) = idioma.vinculos.iter().position(|v| v.to_uppercase() == t) {
                return Some(TIPOS[i]);
            }
        }
        None
    }

    /// Lista de vinculos: `12`, `12FS`, `12SS+2d`, separados por el delimitador del archivo.
    fn vinculos(&self, s: &str) -> Vec<(i32, TipoVinculo, Duracion)> {
        let mut salida = Vec::new();
        for elem in s.split([self.delim, ',', ';']) {
            let e = elem.trim();
            if e.is_empty() {
                continue;
            }
            let fin_num = e.find(|c: char| !c.is_ascii_digit()).unwrap_or(e.len());
            let Ok(n) = e[..fin_num].parse::<i32>() else {
                self.error();
                continue;
            };
            let resto = &e[fin_num..];
            let fin_tipo = resto.find(['+', '-']).unwrap_or(resto.len());
            let tipo_txt = resto[..fin_tipo].trim();
            let tipo = if tipo_txt.is_empty() {
                TipoVinculo::FC
            } else {
                self.tipo_vinculo(tipo_txt).unwrap_or_else(|| {
                    self.error();
                    TipoVinculo::FC
                })
            };
            let lag = resto[fin_tipo..].trim();
            let posposicion = if lag.is_empty() {
                Duracion::nueva(0.0, Unidad::Dias)
            } else {
                self.duracion(lag.trim_start_matches('+'))
                    .unwrap_or(Duracion::nueva(0.0, Unidad::Dias))
            };
            salida.push((n, tipo, posposicion));
        }
        salida
    }

    fn posicion(lista: &[&str], otra: &[&str], s: &str) -> Option<usize> {
        let t = s.trim().to_lowercase();
        lista
            .iter()
            .position(|x| x.to_lowercase() == t)
            .or_else(|| otra.iter().position(|x| x.to_lowercase() == t))
    }
}

/// Un calendario en construccion (sus horas y excepciones llegan en registros posteriores).
struct CalMpx {
    nombre: String,
    /// Nombre del calendario base (solo en los de recurso).
    base: Option<String>,
    /// De domingo a sabado: 1 laborable, 0 no laborable, 2 por defecto (heredado).
    dias: [u8; 7],
    horas: [Option<Vec<Tramo>>; 7],
    excepciones: Vec<ExcepcionCruda>,
    recurso: Option<usize>,
}

fn opt(c: &[String], i: usize) -> Option<&str> {
    c.get(i).map(|s| s.trim()).filter(|s| !s.is_empty())
}

fn nota(s: &str) -> Option<String> {
    texto::no_vacio(s.replace('\u{7f}', "\n"))
}

fn tramos(a: &Ajustes, c: &[String], desde: usize) -> Vec<Tramo> {
    let mut t = Vec::new();
    for k in 0..3 {
        let (Some(x), Some(y)) = (
            opt(c, desde + 2 * k).and_then(|s| a.hora(s)),
            opt(c, desde + 2 * k + 1).and_then(|s| a.hora(s)),
        ) else {
            continue;
        };
        // 00:00 como fin es la medianoche del final del dia.
        let y = if y == 0 { 1440 } else { y };
        if y > x {
            t.push(Tramo { desde: x, hasta: y });
        }
    }
    t
}

fn campo_pers(lista: &mut Vec<Campo>, nombre: String, v: Option<Valor>) {
    if let Some(valor) = v {
        lista.push(Campo { nombre, valor });
    }
}

/// Una lectura completa con un idioma. Devuelve el proyecto y cuantos valores no se entendieron.
fn intentar(lineas: &[Vec<String>], delim: char, idioma: &Idioma) -> (Proyecto, usize) {
    let mut a = Ajustes {
        idioma,
        delim,
        moneda: idioma.moneda.to_string(),
        miles: idioma.miles,
        decimal: idioma.decimal,
        orden_fecha: idioma.orden_fecha,
        sep_fecha: idioma.sep_fecha,
        sep_hora: ':',
        horas_dia: 8.0,
        horas_semana: 40.0,
        errores: Cell::new(0),
    };
    let mut p = Proyecto::nuevo(Origen::Mpx);
    let mut cals: Vec<CalMpx> = Vec::new();
    let mut ultimo_base: Option<usize> = None;
    let mut ultimo_de_recurso: Option<usize> = None;
    let mut def_recursos: Option<Vec<i32>> = None;
    let mut def_tareas: Option<Vec<i32>> = None;
    let mut nombre_calendario: Option<String> = None;
    // Vinculos pendientes: (sucesora, numero, por ID unico, tipo, posposicion).
    let mut pendientes: Vec<(i32, i32, bool, TipoVinculo, Duracion)> = Vec::new();
    let mut trae_critica = false;
    let mut mayor_id = 0i32;
    // Asignaciones pendientes: (tarea, ID de recurso, ID unico de recurso, asignacion).
    let mut asignaciones: Vec<(Option<i32>, Option<i32>, Asignacion)> = Vec::new();

    for c in lineas {
        let Some(numero) = c.first().and_then(|s| s.trim().parse::<u32>().ok()) else {
            continue;
        };
        let c = &c[1..];
        match numero {
            10 => {
                if let Some(s) = c.first() {
                    a.moneda = s.trim().to_string();
                }
                if let Some(m) = c.get(3).and_then(|s| s.chars().next()) {
                    a.miles = m;
                }
                if let Some(d) = c.get(4).and_then(|s| s.chars().next()) {
                    a.decimal = d;
                }
                p.propiedades.moneda = texto::no_vacio(a.moneda.clone());
            }
            11 => {
                if let Some(h) = opt(c, 3).and_then(|s| a.numero(s)).filter(|h| *h > 0.0) {
                    a.horas_dia = h;
                }
                if let Some(h) = opt(c, 4).and_then(|s| a.numero(s)).filter(|h| *h > 0.0) {
                    a.horas_semana = h;
                }
                p.propiedades.unidad_duracion = match opt(c, 0).and_then(|s| s.parse::<u32>().ok())
                {
                    Some(0) => Unidad::Minutos,
                    Some(1) => Unidad::Horas,
                    Some(3) => Unidad::Semanas,
                    _ => Unidad::Dias,
                };
            }
            12 => {
                if let Some(o) = opt(c, 0)
                    .and_then(|s| s.parse::<u8>().ok())
                    .filter(|o| *o <= 2)
                {
                    a.orden_fecha = o;
                }
                if let Some(s) = c.get(3).and_then(|s| s.chars().next()) {
                    a.sep_fecha = s;
                }
                if let Some(s) = c.get(4).and_then(|s| s.chars().next()) {
                    a.sep_hora = s;
                }
            }
            20 => {
                let mut dias = [0u8; 7];
                for (k, d) in dias.iter_mut().enumerate() {
                    *d = opt(c, 1 + k)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(if (1..=5).contains(&k) { 1 } else { 0 });
                }
                cals.push(CalMpx {
                    nombre: c.first().map(|s| s.trim().to_string()).unwrap_or_default(),
                    base: None,
                    dias,
                    horas: Default::default(),
                    excepciones: Vec::new(),
                    recurso: None,
                });
                ultimo_base = Some(cals.len() - 1);
            }
            55 => {
                let mut dias = [2u8; 7];
                for (k, d) in dias.iter_mut().enumerate() {
                    *d = opt(c, 1 + k).and_then(|s| s.parse().ok()).unwrap_or(2);
                }
                let recurso = p.recursos.len().checked_sub(1);
                cals.push(CalMpx {
                    nombre: String::new(),
                    base: c.first().map(|s| s.trim().to_string()),
                    dias,
                    horas: Default::default(),
                    excepciones: Vec::new(),
                    recurso,
                });
                ultimo_de_recurso = Some(cals.len() - 1);
            }
            25 | 56 => {
                let destino = if numero == 25 {
                    ultimo_base
                } else {
                    ultimo_de_recurso
                };
                if let (Some(i), Some(dia @ 1..=7)) =
                    (destino, opt(c, 0).and_then(|s| s.parse::<usize>().ok()))
                {
                    cals[i].horas[dia - 1] = Some(tramos(&a, c, 1));
                }
            }
            26 | 57 => {
                let destino = if numero == 26 {
                    ultimo_base
                } else {
                    ultimo_de_recurso
                };
                let (Some(i), Some(desde)) = (destino, opt(c, 0).and_then(|s| a.fecha(s))) else {
                    continue;
                };
                let hasta = opt(c, 1).and_then(|s| a.fecha(s)).unwrap_or(desde);
                let laborable = opt(c, 2).is_some_and(|s| s == "1");
                let mut t = if laborable {
                    tramos(&a, c, 3)
                } else {
                    Vec::new()
                };
                if laborable && t.is_empty() {
                    t = tramos_estandar();
                }
                cals[i].excepciones.push(ExcepcionCruda {
                    nombre: None,
                    desde: desde.fecha,
                    hasta: Some(hasta.fecha),
                    tramos: t,
                    regla: None,
                    repeticiones: 0,
                    diaria: false,
                });
            }
            30 => {
                let pr = &mut p.propiedades;
                pr.titulo = opt(c, 0).map(str::to_string);
                pr.empresa = opt(c, 1).map(str::to_string);
                pr.responsable = opt(c, 2).map(str::to_string);
                nombre_calendario = opt(c, 3).map(str::to_string);
                pr.inicio = opt(c, 4).and_then(|s| a.fecha(s));
                pr.fin = opt(c, 5).and_then(|s| a.fecha(s));
                pr.desde_el_comienzo = opt(c, 6).is_none_or(|s| s == "0");
                pr.fecha_estado = None;
                pr.comentarios = c.get(8).and_then(|s| nota(s));
                pr.asunto = opt(c, 26).map(str::to_string);
                pr.autor = opt(c, 27).map(str::to_string);
                pr.palabras_clave = opt(c, 28).map(str::to_string);
            }
            41 if def_recursos.is_none() => {
                def_recursos = Some(
                    c.iter()
                        .map(|s| s.trim().parse::<i32>().unwrap_or(0))
                        .take_while(|n| *n != -1)
                        .collect(),
                );
            }
            61 if def_tareas.is_none() => {
                let d: Vec<i32> = c
                    .iter()
                    .map(|s| s.trim().parse::<i32>().unwrap_or(0))
                    .take_while(|n| *n != -1)
                    .collect();
                trae_critica = d.contains(&82);
                def_tareas = Some(d);
            }
            50 => {
                let Some(def) = &def_recursos else { continue };
                let orden = p.recursos.len() as i32 + 1;
                let mut r = Recurso::nuevo(0, 0);
                let (mut id, mut uid) = (None, None);
                for (campo, v) in def.iter().zip(c.iter()) {
                    let v = v.trim();
                    if v.is_empty() {
                        continue;
                    }
                    match campo {
                        1 => r.nombre = v.to_string(),
                        2 => r.iniciales = Some(v.to_string()),
                        3 => r.grupo = Some(v.to_string()),
                        4 => r.codigo = Some(v.to_string()),
                        5..=9 => r.campos.push(Campo {
                            nombre: format!("Text{}", campo - 4),
                            valor: Valor::Texto(v.to_string()),
                        }),
                        10 => r.notas = nota(v),
                        11 => r.correo = Some(v.to_string()),
                        20 => r.trabajo = a.duracion(v),
                        30 => r.costo = a.numero(v),
                        40 => id = v.parse().ok(),
                        41 => r.capacidad = a.numero(v).map(|x| x * 100.0),
                        42 => r.tasa = a.tasa(v),
                        43 => r.tasa_extra = a.tasa(v),
                        44 => r.costo_por_uso = a.numero(v),
                        49 => uid = v.parse().ok(),
                        _ => {}
                    }
                }
                r.id = id.unwrap_or(orden);
                r.uid = uid.unwrap_or(r.id);
                p.recursos.push(r);
            }
            51 => {
                if let (Some(r), Some(n)) = (p.recursos.last_mut(), c.first()) {
                    r.notas = nota(n);
                }
            }
            70 => {
                let Some(def) = &def_tareas else { continue };
                let mut t = Tarea::nueva(0, 0);
                let (mut id, mut uid) = (None, None);
                let mut lb = LineaBase {
                    numero: 0,
                    inicio: None,
                    fin: None,
                    duracion: None,
                    trabajo: None,
                    costo: None,
                };
                let mut critica = None;
                let (mut por_id, mut por_uid) = (None, None);
                t.nivel = 1;
                for (campo, v) in def.iter().zip(c.iter()) {
                    let v = v.trim();
                    if v.is_empty() {
                        continue;
                    }
                    let n = *campo;
                    match n {
                        1 => t.nombre = v.to_string(),
                        2 => t.edt = Some(v.to_string()),
                        3 => t.nivel = v.parse::<i32>().unwrap_or(1).clamp(0, 1000),
                        4..=13 => t.campos.push(Campo {
                            nombre: format!("Text{}", n - 3),
                            valor: Valor::Texto(v.to_string()),
                        }),
                        14 => t.notas = nota(v),
                        20 => t.trabajo = a.duracion(v),
                        21 => lb.trabajo = a.horas(v),
                        25 => t.porcentaje_trabajo = a.porcentaje(v),
                        30 => t.costo = a.numero(v),
                        31 => lb.costo = a.numero(v),
                        32 => t.costo_real = a.numero(v),
                        35 => t.costo_fijo = a.numero(v),
                        36..=38 => campo_pers(
                            &mut t.campos,
                            format!("Cost{}", n - 35),
                            a.numero(v).filter(|x| *x != 0.0).map(Valor::Costo),
                        ),
                        40 => t.duracion = a.duracion(v),
                        41 => lb.duracion = a.duracion(v),
                        44 => t.porcentaje = a.porcentaje(v),
                        46..=48 => campo_pers(
                            &mut t.campos,
                            format!("Duration{}", n - 45),
                            a.duracion(v)
                                .filter(|d| d.valor != 0.0)
                                .map(Valor::Duracion),
                        ),
                        50 => t.inicio = a.fecha(v),
                        51 => t.fin = a.fecha(v),
                        52 => t.inicio_temprano = a.fecha(v),
                        53 => t.fin_temprano = a.fecha(v),
                        54 => t.inicio_tardio = a.fecha(v),
                        55 => t.fin_tardio = a.fecha(v),
                        56 => lb.inicio = a.fecha(v),
                        57 => lb.fin = a.fecha(v),
                        58 => t.inicio_real = a.fecha(v),
                        59 => t.fin_real = a.fecha(v),
                        60..=65 => {
                            let k = (n - 60) / 2 + 1;
                            campo_pers(
                                &mut t.campos,
                                format!(
                                    "{}{k}",
                                    if (n - 60) % 2 == 0 { "Start" } else { "Finish" }
                                ),
                                a.fecha(v).map(Valor::Fecha),
                            );
                        }
                        126..=129 => {
                            let k = (n - 126) / 2 + 4;
                            campo_pers(
                                &mut t.campos,
                                format!(
                                    "{}{k}",
                                    if (n - 126) % 2 == 0 {
                                        "Start"
                                    } else {
                                        "Finish"
                                    }
                                ),
                                a.fecha(v).map(Valor::Fecha),
                            );
                        }
                        68 => t.fecha_restriccion = a.fecha(v),
                        70 => por_id = Some(a.vinculos(v)),
                        74 => por_uid = Some(a.vinculos(v)),
                        81 => t.hito = a.si(v).unwrap_or(false),
                        82 => critica = a.si(v),
                        90 => id = v.parse().ok(),
                        91 => {
                            t.restriccion = Restriccion::de_codigo(
                                Ajustes::posicion(&idioma.restricciones, &INGLES.restricciones, v)
                                    .unwrap_or(0) as u32,
                            )
                        }
                        93 => t.holgura_libre = a.duracion(v),
                        94 => t.holgura_total = a.duracion(v),
                        95 => {
                            t.prioridad = Some(
                                Ajustes::posicion(&idioma.prioridades, &INGLES.prioridades, v)
                                    .map_or(500, |i| (i as i32 + 1) * 100),
                            )
                        }
                        98 => uid = v.parse().ok(),
                        99 => t.numero_esquema = Some(v.to_string()),
                        110..=119 => campo_pers(
                            &mut t.campos,
                            format!("Flag{}", n - 109),
                            a.si(v).filter(|b| *b).map(Valor::SiNo),
                        ),
                        140..=144 => campo_pers(
                            &mut t.campos,
                            format!("Number{}", n - 139),
                            a.numero(v).filter(|x| *x != 0.0).map(Valor::Numero),
                        ),
                        _ => {}
                    }
                }
                t.id = id.unwrap_or(mayor_id.saturating_add(1));
                mayor_id = mayor_id.max(t.id);
                t.uid = uid.unwrap_or(t.id);
                // Archivos de otros programas: sin comienzo ni fin, valen los tempranos.
                t.inicio = t.inicio.or(t.inicio_temprano);
                t.fin = t.fin.or(t.fin_temprano);
                if t.hito && t.duracion.is_some_and(|d| d.valor != 0.0) {
                    t.hito = false;
                }
                if !lb.vacia() {
                    t.lineas_base.push(lb);
                }
                t.critica = critica.unwrap_or(false);
                // Basta una de las dos listas; se prefiere la que va por ID unico.
                match (por_uid, por_id) {
                    (Some(l), _) => pendientes.extend(
                        l.into_iter()
                            .map(|(n, tipo, lag)| (t.uid, n, true, tipo, lag)),
                    ),
                    (None, Some(l)) => pendientes.extend(
                        l.into_iter()
                            .map(|(n, tipo, lag)| (t.uid, n, false, tipo, lag)),
                    ),
                    _ => {}
                }
                p.tareas.push(t);
            }
            71 => {
                if let (Some(t), Some(n)) = (p.tareas.last_mut(), c.first()) {
                    t.notas = nota(n);
                }
            }
            75 => {
                let Some(t) = p.tareas.last() else { continue };
                let mut x = Asignacion::nueva(asignaciones.len() as i32 + 1, t.uid, None);
                x.unidades = opt(c, 1).and_then(|s| a.numero(s)).map(|v| v * 100.0);
                x.trabajo = opt(c, 2).and_then(|s| a.horas(s));
                x.trabajo_real = opt(c, 4).and_then(|s| a.horas(s));
                x.costo = opt(c, 6).and_then(|s| a.numero(s));
                x.costo_real = opt(c, 8).and_then(|s| a.numero(s));
                x.inicio = opt(c, 9).and_then(|s| a.fecha(s));
                x.fin = opt(c, 10).and_then(|s| a.fecha(s));
                asignaciones.push((
                    opt(c, 0).and_then(|s| s.parse().ok()),
                    opt(c, 12).and_then(|s| s.parse().ok()),
                    x,
                ));
            }
            _ => {}
        }
    }

    p.propiedades.conversion = Conversion {
        minutos_dia: a.horas_dia * 60.0,
        minutos_semana: a.horas_semana * 60.0,
        dias_mes: 20.0,
    };

    // Calendarios: ID unico = orden de aparicion.
    let por_nombre: HashMap<String, i32> = cals
        .iter()
        .enumerate()
        .filter(|(_, c)| c.base.is_none())
        .map(|(i, c)| (c.nombre.clone(), i as i32 + 1))
        .collect();
    let bases: Vec<i32> = cals
        .iter()
        .enumerate()
        .filter(|(_, c)| c.base.is_none())
        .map(|(i, _)| i as i32 + 1)
        .collect();
    let del_proyecto = nombre_calendario
        .as_ref()
        .and_then(|n| por_nombre.get(n).copied())
        .or_else(|| por_nombre.get("Standard").copied())
        .or(bases.first().copied());
    for (i, c) in cals.into_iter().enumerate() {
        let uid = i as i32 + 1;
        let es_de_recurso = c.base.is_some();
        let base = c
            .base
            .as_ref()
            .and_then(|n| por_nombre.get(n).copied())
            .or(if es_de_recurso { del_proyecto } else { None });
        let semana: Semana = std::array::from_fn(|k| {
            // k: 0 = lunes; en el archivo, 0 = domingo.
            let d = (k + 1) % 7;
            match c.dias[d] {
                1 => Dia::Laborable(
                    c.horas[d]
                        .clone()
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(tramos_estandar),
                ),
                2 if base.is_some() => Dia::Heredado,
                2 if (0..5).contains(&k) => Dia::Laborable(tramos_estandar()),
                _ => Dia::NoLaborable,
            }
        });
        let mut nombre = c.nombre;
        let mut recurso = None;
        if let Some(r) = c.recurso.and_then(|k| p.recursos.get_mut(k)) {
            r.calendario = Some(uid);
            nombre = r.nombre.clone();
            recurso = Some(r.uid);
        }
        p.calendarios.push(Calendario {
            uid,
            nombre,
            base,
            recurso,
            semana,
            excepciones: resolver_excepciones(c.excepciones),
            semanas: Vec::new(),
        });
    }
    if p.calendarios.is_empty() {
        p.calendarios.push(Calendario::nuevo(1, "Standard"));
    }
    p.propiedades.calendario = del_proyecto.or(Some(p.calendarios[0].uid));

    // Jerarquia y vinculos.
    calculo::ordenar_por_id(&mut p.tareas);
    let mut vistos = HashSet::new();
    p.tareas.retain(|t| vistos.insert(t.uid));
    let madres = calculo::madres_por_nivel(&p.tareas);
    calculo::aplicar_jerarquia(&mut p.tareas, &madres, true);
    let por_id: HashMap<i32, i32> = p.tareas.iter().map(|t| (t.id, t.uid)).collect();
    let vinculos = pendientes
        .into_iter()
        .filter_map(|(sucesora, n, es_uid, tipo, posposicion)| {
            let predecesora = if es_uid { n } else { *por_id.get(&n)? };
            Some(Vinculo {
                predecesora,
                sucesora,
                tipo,
                posposicion,
            })
        })
        .collect();
    calculo::repartir_vinculos(&mut p.tareas, vinculos);
    if !trae_critica {
        for t in &mut p.tareas {
            let holgura = t.holgura_total.map(|h| h.valor).or_else(|| {
                Some((t.inicio_tardio?.minutos() - t.inicio_temprano?.minutos()) as f64)
            });
            t.critica = t.fin_real.is_none()
                && t.porcentaje != Some(100.0)
                && holgura.is_some_and(|h| h <= 0.0);
        }
    }

    // Asignaciones: el recurso por su ID unico y, si no, por su ID.
    for (id, uid, mut x) in asignaciones {
        x.recurso = uid
            .filter(|u| p.recursos.iter().any(|r| r.uid == *u))
            .or_else(|| {
                id.and_then(|i| p.recursos.iter().find(|r| r.id == i))
                    .map(|r| r.uid)
            });
        p.asignaciones.push(x);
    }
    calculo::completar_fechas_del_proyecto(&mut p);
    let errores = a.errores.get();
    (p, errores)
}

pub fn leer(datos: &[u8]) -> Resultado<Proyecto> {
    let sin_bom = datos.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(datos);
    let ini = sin_bom
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(sin_bom.len());
    let cuerpo = &sin_bom[ini..];
    if !cuerpo.starts_with(b"MPX") {
        return Err(ErrorLectura::FormatoDesconocido);
    }
    // El delimitador es el caracter que sigue a «MPX».
    let delim = match cuerpo.get(3) {
        Some(&d)
            if d < 0x80 && !d.is_ascii_alphanumeric() && d != b'"' && d != b'\r' && d != b'\n' =>
        {
            d as char
        }
        _ => {
            return Err(ErrorLectura::Danado(
                "la cabecera MPX no trae delimitador".into(),
            ))
        }
    };
    let primera = &cuerpo[..cuerpo
        .iter()
        .position(|b| *b == b'\r' || *b == b'\n')
        .unwrap_or(cuerpo.len())];
    let pagina = campos_de(&String::from_utf8_lossy(primera), delim)
        .get(3)
        .map(|s| s.trim().to_ascii_uppercase());
    // La cabecera declara la pagina: ANSI, 437, 850 o MAC. Si no es ANSI y el archivo entero es
    // UTF-8 valido (lo escriben asi programas modernos), se lee como UTF-8.
    let en_pagina = |p: u32| -> String { cuerpo.iter().map(|&c| texto::caracter(p, c)).collect() };
    let texto = match pagina.as_deref() {
        Some("ANSI") | None => en_pagina(1252),
        Some(otra) => match (std::str::from_utf8(cuerpo), otra) {
            (Ok(s), _) => s.to_string(),
            (Err(_), "437") => en_pagina(437),
            (Err(_), "850") => en_pagina(850),
            (Err(_), "MAC") => en_pagina(10_000),
            (Err(_), _) => en_pagina(1252),
        },
    };
    let lineas: Vec<Vec<String>> = texto
        .split(['\r', '\n'])
        .filter(|l| !l.trim().is_empty())
        .skip(1)
        .map(|l| campos_de(l, delim))
        .collect();

    let mut mejor: Option<(Proyecto, usize)> = None;
    for idioma in IDIOMAS {
        let (p, errores) = intentar(&lineas, delim, idioma);
        if errores == 0 {
            return Ok(p);
        }
        if mejor.as_ref().is_none_or(|m| errores < m.1) {
            mejor = Some((p, errores));
        }
    }
    let (mut p, errores) = mejor.ok_or(ErrorLectura::FormatoDesconocido)?;
    p.avisos.push(format!(
        "{errores} valores del MPX no se pudieron interpretar"
    ));
    Ok(p)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ajustes() -> Ajustes<'static> {
        Ajustes {
            idioma: &INGLES,
            delim: ',',
            moneda: "£".into(),
            miles: ',',
            decimal: '.',
            orden_fecha: 1,
            sep_fecha: '/',
            sep_hora: ':',
            horas_dia: 8.0,
            horas_semana: 40.0,
            errores: Cell::new(0),
        }
    }

    #[test]
    fn tokenizado() {
        assert_eq!(
            campos_de("10,£,1,2,\",\",.", ','),
            ["10", "£", "1", "2", ",", "."]
        );
        assert_eq!(campos_de("a,\"b \"\"c\"\"\"x,", ','), ["a", "b \"c\"x"]);
        assert_eq!(campos_de("a;;b", ';'), ["a", "", "b"]);
        assert_eq!(campos_de("\"sin cerrar", ','), ["sin cerrar"]);
    }

    #[test]
    fn valores() {
        let a = ajustes();
        assert_eq!(
            a.fecha("Tue 07/01/03").unwrap().to_string(),
            "2003-01-07T00:00"
        );
        assert_eq!(
            a.fecha("07/01/1998 8:30 PM").unwrap().to_string(),
            "1998-01-07T20:30"
        );
        assert_eq!(
            a.fecha("7 January 2003").unwrap().to_string(),
            "2003-01-07T00:00"
        );
        assert_eq!(a.fecha("NA"), None);
        assert_eq!(a.numero("£3,526.25"), Some(3526.25));
        assert_eq!(a.numero("(5)"), Some(-5.0));
        assert_eq!(a.tasa("£400.00/d"), Some(50.0));
        let d = a.duracion("50d").unwrap();
        assert_eq!((d.valor, d.unidad), (50.0, Unidad::Dias));
        assert_eq!(a.duracion("2ed").unwrap().unidad, Unidad::DiasT);
        let v = a.vinculos("12SS+2d,14FF-1d,7");
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].0, v[0].1, v[0].2.valor), (12, TipoVinculo::CC, 2.0));
        assert_eq!((v[1].1, v[1].2.valor), (TipoVinculo::FF, -1.0));
        assert_eq!(v[2].1, TipoVinculo::FC);
        assert_eq!(a.errores.get(), 0);
    }

    #[test]
    fn cabecera_mala() {
        assert!(matches!(leer(b"MPXA,x"), Err(ErrorLectura::Danado(_))));
        assert!(leer(b"MPX,Microsoft Project for Windows,4.0,ANSI\r\n")
            .unwrap()
            .tareas
            .is_empty());
    }
}
