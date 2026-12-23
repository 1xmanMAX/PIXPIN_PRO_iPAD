//! **Formateo de valores para mostrar** (§3, «Formato al mostrar»;
//! `Formateador.kt`). Puro y sin estado. Lo guardado no cambia nunca
//! (ENTERO redondea solo al mostrar).
//!
//! Android saca separadores, simbolos y patrones de fecha de `java.text` y
//! `java.time` para cada idioma. Aqui van en [`Regional`]: de serie
//! [`Regional::es_es`] y [`Regional::en_us`] (los de las pruebas de
//! Android); la interfaz de Windows dara los demas cuando llegue (PT5).
//! Los textos (`Sin titulo`, «hace 5 dias»…) van en [`TextosDeFormato`],
//! con [`TextosEs`] de serie.

use std::sync::Arc;

use crate::decimal::{Decimal, Redondeo};
use crate::fecha::{Dia, Hora, Instante};
use crate::ids;
use crate::modelo::*;
use crate::servicios::Dato;

/// El espacio de no separar (U+00A0) delante de «%», «€» o una unidad.
pub const ESPACIO: &str = "\u{a0}";

/// Los textos que el formateo necesita. Los `patron_*` nulos significan
/// «lo que diga [`Regional`]».
pub trait TextosDeFormato: Send + Sync {
    fn sin_titulo(&self) -> String;
    fn si(&self) -> String;
    fn no(&self) -> String;
    fn vacio(&self) -> String;
    fn opcion_borrada(&self) -> String;
    fn fila_no_disponible(&self) -> String;
    fn otros(&self, n: usize) -> String;
    fn grupo_estado(&self, g: GrupoEstado) -> String;
    fn semana_del(&self, dia_y_mes: &str) -> String;
    fn archivos(&self, n: usize) -> String;
    fn relativo(&self, dias: i64) -> String;
    /// La propiedad oculta con lo que no se pudo convertir: «(antes) Nombre».
    fn antes(&self, nombre: &str) -> String;
    /// «8 dic 2026»; nulo = el patron medio del idioma.
    fn patron_corta(&self) -> Option<String> {
        None
    }
    /// «8 dic» (rangos dentro del anio en curso); nulo = `patron_corta`.
    fn patron_dia_mes(&self) -> Option<String> {
        None
    }
    /// «martes, 8 de diciembre de 2026»; nulo = el patron completo del idioma.
    fn patron_larga(&self) -> Option<String> {
        None
    }
    /// «diciembre de 2026»; nulo = «MMMM yyyy».
    fn patron_mes(&self) -> Option<String> {
        None
    }
    /// Abreviaturas de los meses; nulas = las del idioma.
    fn meses_cortos(&self) -> Option<[String; 12]> {
        None
    }
}

/// Espanol de Espana (es-ES), el de serie.
#[derive(Clone, Copy, Debug, Default)]
pub struct TextosEs;

impl TextosDeFormato for TextosEs {
    fn sin_titulo(&self) -> String {
        "Sin título".into()
    }
    fn si(&self) -> String {
        "Sí".into()
    }
    fn no(&self) -> String {
        "No".into()
    }
    fn vacio(&self) -> String {
        "Vacío".into()
    }
    fn opcion_borrada(&self) -> String {
        "(opción borrada)".into()
    }
    fn fila_no_disponible(&self) -> String {
        "Fila no disponible".into()
    }
    fn otros(&self, n: usize) -> String {
        format!("Otros ({n})")
    }
    fn grupo_estado(&self, g: GrupoEstado) -> String {
        match g {
            GrupoEstado::PorHacer => "Por hacer",
            GrupoEstado::EnCurso => "En curso",
            GrupoEstado::Hecho => "Hecho",
        }
        .into()
    }
    fn semana_del(&self, dia_y_mes: &str) -> String {
        format!("Semana del {dia_y_mes}")
    }
    fn archivos(&self, n: usize) -> String {
        if n == 1 {
            "1 archivo".into()
        } else {
            format!("{n} archivos")
        }
    }
    fn antes(&self, nombre: &str) -> String {
        format!("(antes) {nombre}")
    }
    fn relativo(&self, dias: i64) -> String {
        match dias {
            0 => "hoy".into(),
            -1 => "ayer".into(),
            1 => "mañana".into(),
            -13..=-2 => format!("hace {} días", -dias),
            2..=13 => format!("dentro de {dias} días"),
            -59..=-14 => format!("hace {} semanas", -dias / 7),
            14..=59 => format!("dentro de {} semanas", dias / 7),
            -364..=-60 => format!("hace {} meses", -dias / 30),
            60..=364 => format!("dentro de {} meses", dias / 30),
            d if d < 0 => match -d / 365 {
                1 => "hace 1 año".into(),
                a => format!("hace {a} años"),
            },
            d => match d / 365 {
                1 => "dentro de 1 año".into(),
                a => format!("dentro de {a} años"),
            },
        }
    }
    fn patron_corta(&self) -> Option<String> {
        Some("d MMM yyyy".into())
    }
    fn patron_dia_mes(&self) -> Option<String> {
        Some("d MMM".into())
    }
    fn patron_larga(&self) -> Option<String> {
        Some("EEEE, d 'de' MMMM 'de' yyyy".into())
    }
    fn patron_mes(&self) -> Option<String> {
        Some("MMMM 'de' yyyy".into())
    }
    fn meses_cortos(&self) -> Option<[String; 12]> {
        Some(
            [
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
            ]
            .map(String::from),
        )
    }
}

/// Donde va un simbolo (`%`, `€`) respecto del numero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Simbolo {
    Delante { espacio: bool },
    Detras { espacio: bool },
}

/// **Lo del idioma** que en Android sale de la configuracion regional.
#[derive(Clone, Debug)]
pub struct Regional {
    /// Etiqueta BCP 47 (`es-ES`).
    pub etiqueta: &'static str,
    pub decimal: char,
    pub miles: char,
    pub menos: char,
    pub porcentaje: Simbolo,
    pub moneda: Simbolo,
    /// Simbolos de moneda propios (`USD` → `US$` en es-ES); los demas, el codigo.
    pub simbolos: &'static [(&'static str, &'static str)],
    /// `FormatStyle.MEDIUM` de fecha.
    pub patron_media: &'static str,
    /// `FormatStyle.FULL` de fecha.
    pub patron_completa: &'static str,
    /// `FormatStyle.SHORT` de hora.
    pub patron_hora: &'static str,
    pub meses: [&'static str; 12],
    pub meses_cortos: [&'static str; 12],
    /// Lunes … domingo.
    pub dias: [&'static str; 7],
    pub am_pm: [&'static str; 2],
}

/// Monedas sin decimales (las demas, dos).
const SIN_DECIMALES: [&str; 8] = ["JPY", "KRW", "CLP", "PYG", "ISK", "VND", "UGX", "XOF"];

impl Regional {
    pub fn es_es() -> Regional {
        Regional {
            etiqueta: "es-ES",
            decimal: ',',
            miles: '.',
            menos: '-',
            porcentaje: Simbolo::Detras { espacio: true },
            moneda: Simbolo::Detras { espacio: true },
            simbolos: &[("EUR", "€"), ("USD", "US$"), ("JPY", "JPY"), ("GBP", "GBP")],
            patron_media: "d MMM y",
            patron_completa: "EEEE, d 'de' MMMM 'de' y",
            patron_hora: "H:mm",
            meses: [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ],
            meses_cortos: [
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
            ],
            dias: [
                "lunes",
                "martes",
                "miércoles",
                "jueves",
                "viernes",
                "sábado",
                "domingo",
            ],
            am_pm: ["a. m.", "p. m."],
        }
    }

    pub fn en_us() -> Regional {
        Regional {
            etiqueta: "en-US",
            decimal: '.',
            miles: ',',
            menos: '-',
            porcentaje: Simbolo::Detras { espacio: false },
            moneda: Simbolo::Delante { espacio: false },
            simbolos: &[
                ("USD", "$"),
                ("EUR", "€"),
                ("GBP", "£"),
                ("JPY", "¥"),
                ("CAD", "CA$"),
                ("MXN", "MX$"),
            ],
            patron_media: "MMM d, y",
            patron_completa: "EEEE, MMMM d, y",
            patron_hora: "h:mm\u{202f}a",
            meses: [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ],
            meses_cortos: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            dias: [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ],
            am_pm: ["AM", "PM"],
        }
    }

    fn simbolo(&self, codigo: &str) -> String {
        self.simbolos
            .iter()
            .find(|(c, _)| *c == codigo)
            .map_or_else(|| codigo.to_string(), |(_, s)| s.to_string())
    }
}

/// Mayuscula la primera letra (`replaceFirstChar { titlecase }`).
fn capitalizar(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// El formateador: un idioma ([`Regional`]) y sus textos.
#[derive(Clone)]
pub struct Formateador {
    pub regional: Regional,
    pub textos: Arc<dyn TextosDeFormato>,
}

impl Default for Formateador {
    fn default() -> Self {
        Formateador {
            regional: Regional::es_es(),
            textos: Arc::new(TextosEs),
        }
    }
}

impl std::fmt::Debug for Formateador {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Formateador({})", self.regional.etiqueta)
    }
}

const RECUENTOS: [FuncionCalculo; 5] = [
    FuncionCalculo::Contar,
    FuncionCalculo::ContarValores,
    FuncionCalculo::ContarVacias,
    FuncionCalculo::Distintos,
    FuncionCalculo::Marcadas,
];
const PORCENTAJES: [FuncionCalculo; 4] = [
    FuncionCalculo::PctVacias,
    FuncionCalculo::PctNoVacias,
    FuncionCalculo::PctMarcadas,
    FuncionCalculo::PctGrupoHecho,
];

impl Formateador {
    pub fn new(regional: Regional, textos: Arc<dyn TextosDeFormato>) -> Formateador {
        Formateador { regional, textos }
    }

    // ───────────── Numeros ─────────────

    /// Con los separadores del idioma, `decimales` fijos (nulo = los que
    /// tenga) y miles si `miles`.
    pub fn cifras(&self, n: &Decimal, decimales: Option<i32>, miles: bool) -> String {
        let r = match decimales {
            Some(d) => n
                .con_escala(d.clamp(0, 18), Redondeo::MitadArriba)
                .unwrap_or(*n),
            None => n.canonico(),
        };
        let s = r.abs().texto_plano();
        let (entero, frac) = s.split_once('.').unwrap_or((&s, ""));
        let mut sb = String::new();
        if r.signo() < 0 {
            sb.push(self.regional.menos);
        }
        if miles {
            let largo = entero.len();
            for (i, c) in entero.chars().enumerate() {
                if i > 0 && (largo - i) % 3 == 0 {
                    sb.push(self.regional.miles);
                }
                sb.push(c);
            }
        } else {
            sb.push_str(entero);
        }
        if !frac.is_empty() {
            sb.push(self.regional.decimal);
            sb.push_str(frac);
        }
        sb
    }

    /// Segun `FormatoNumero`: «12», «25 %», «1.234,50 €», «12,5 m²».
    pub fn numero(&self, n: &Decimal, cfg: Option<&ConfigProp>) -> String {
        let defecto = ConfigProp::numero(FormatoNumero::Decimal);
        let c = match cfg {
            Some(c @ ConfigProp::Numero { .. }) => c,
            _ => &defecto,
        };
        let ConfigProp::Numero {
            formato,
            decimales,
            miles,
            unidad,
            moneda,
        } = c
        else {
            return String::new();
        };
        let dec = (*decimales > 0).then_some(*decimales);
        match formato {
            FormatoNumero::Entero => self.cifras(n, Some(0), *miles),
            FormatoNumero::Decimal => self.cifras(n, dec, *miles),
            FormatoNumero::Porcentaje => {
                self.porcentaje(&n.mover_punto_derecha(2), *decimales, *miles)
            }
            FormatoNumero::Moneda => self.moneda(n, *decimales, *miles, moneda.as_deref()),
            FormatoNumero::Unidad => {
                let t = self.cifras(n, dec, *miles);
                match unidad {
                    Some(u) if !u.trim().is_empty() => format!("{t}{ESPACIO}{u}"),
                    _ => t,
                }
            }
        }
    }

    /// `n` ya en tanto por ciento (25 → «25 %»).
    pub fn porcentaje(&self, n: &Decimal, decimales: i32, miles: bool) -> String {
        let cuerpo = self.cifras(n, Some(decimales), miles);
        match self.regional.porcentaje {
            Simbolo::Delante { espacio } => {
                format!("%{}{cuerpo}", if espacio { ESPACIO } else { "" })
            }
            Simbolo::Detras { espacio: true } => format!("{cuerpo}{ESPACIO}%"),
            Simbolo::Detras { espacio: false } => format!("{cuerpo}%"),
        }
    }

    fn moneda(&self, n: &Decimal, decimales: i32, miles: bool, moneda: Option<&str>) -> String {
        let codigo = moneda.unwrap_or("EUR");
        let simbolo = self.regional.simbolo(codigo);
        let por_defecto = if SIN_DECIMALES.contains(&codigo) {
            0
        } else {
            2
        };
        let dec = if decimales > 0 {
            decimales
        } else {
            por_defecto
        };
        let cuerpo = self.cifras(n, Some(dec), miles);
        match self.regional.moneda {
            Simbolo::Delante { espacio } => {
                format!("{simbolo}{}{cuerpo}", if espacio { ESPACIO } else { "" })
            }
            Simbolo::Detras { espacio: true } => format!("{cuerpo}{ESPACIO}{simbolo}"),
            Simbolo::Detras { espacio: false } => format!("{cuerpo}{simbolo}"),
        }
    }

    // ───────────── Fechas ─────────────

    /// Un patron de `DateTimeFormatter` (`d`, `M…MMMM`, `y`, `E…EEEE`,
    /// `'literal'`); `MMM` con las abreviaturas de los textos si las dan.
    fn patron(&self, p: &str, d: &Dia) -> String {
        let cortos = self.textos.meses_cortos();
        let ch: Vec<char> = p.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < ch.len() {
            let c = ch[i];
            if c == '\'' {
                // Literal entre comillas; '' es una comilla.
                let mut j = i + 1;
                if j < ch.len() && ch[j] == '\'' {
                    out.push('\'');
                    i += 2;
                    continue;
                }
                while j < ch.len() {
                    if ch[j] == '\'' {
                        if j + 1 < ch.len() && ch[j + 1] == '\'' {
                            out.push('\'');
                            j += 2;
                            continue;
                        }
                        break;
                    }
                    out.push(ch[j]);
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            if !c.is_ascii_alphabetic() {
                out.push(c);
                i += 1;
                continue;
            }
            let mut n = 1;
            while i + n < ch.len() && ch[i + n] == c {
                n += 1;
            }
            match c {
                'd' => out.push_str(&if n >= 2 {
                    format!("{:02}", d.dia)
                } else {
                    d.dia.to_string()
                }),
                'M' | 'L' => {
                    let m = d.mes as usize - 1;
                    match n {
                        1 => out.push_str(&d.mes.to_string()),
                        2 => out.push_str(&format!("{:02}", d.mes)),
                        3 => match &cortos {
                            Some(c) => out.push_str(&c[m]),
                            None => out.push_str(self.regional.meses_cortos[m]),
                        },
                        _ => out.push_str(self.regional.meses[m]),
                    }
                }
                'y' | 'u' => {
                    if n == 2 {
                        out.push_str(&format!("{:02}", d.anio.rem_euclid(100)));
                    } else {
                        out.push_str(&format!("{:0width$}", d.anio, width = n));
                    }
                }
                'E' => {
                    let dia = self.regional.dias[d.dia_de_la_semana() as usize - 1];
                    if n >= 4 {
                        out.push_str(dia);
                    } else {
                        out.push_str(&dia.chars().take(3).collect::<String>());
                    }
                }
                otro => (0..n).for_each(|_| out.push(otro)),
            }
            i += n;
        }
        out
    }

    /// La hora a la manera de la region («10:05», «10:05 AM»).
    pub fn hora(&self, h: &Hora) -> String {
        let p = self.regional.patron_hora;
        let mut out = String::new();
        let ch: Vec<char> = p.chars().collect();
        let mut i = 0;
        while i < ch.len() {
            let c = ch[i];
            let mut n = 1;
            while i + n < ch.len() && ch[i + n] == c && c.is_ascii_alphabetic() {
                n += 1;
            }
            match c {
                'H' => out.push_str(&if n >= 2 {
                    format!("{:02}", h.hora)
                } else {
                    h.hora.to_string()
                }),
                'h' => {
                    let h12 = if h.hora % 12 == 0 { 12 } else { h.hora % 12 };
                    out.push_str(&if n >= 2 {
                        format!("{h12:02}")
                    } else {
                        h12.to_string()
                    });
                }
                'm' => out.push_str(&format!("{:02}", h.minuto)),
                'a' => out.push_str(self.regional.am_pm[usize::from(h.hora >= 12)]),
                otro => (0..n).for_each(|_| out.push(otro)),
            }
            i += n;
        }
        out
    }

    pub fn dia(&self, d: &Dia, formato: FormatoFecha, hoy: &Dia) -> String {
        match formato {
            FormatoFecha::Corta => {
                let p = self
                    .textos
                    .patron_corta()
                    .unwrap_or_else(|| self.regional.patron_media.into());
                self.patron(&p, d)
            }
            FormatoFecha::Larga => {
                let p = self
                    .textos
                    .patron_larga()
                    .unwrap_or_else(|| self.regional.patron_completa.into());
                self.patron(&p, d)
            }
            FormatoFecha::Relativa => self.textos.relativo(hoy.dias_hasta(d)),
            FormatoFecha::Iso => d.to_string(),
        }
    }

    /// El dia y el mes, sin el anio («12 dic»).
    pub fn dia_y_mes(&self, d: &Dia) -> String {
        match self.textos.patron_dia_mes() {
            Some(p) => self.patron(&p, d),
            None => self.dia(d, FormatoFecha::Corta, d),
        }
    }

    /// Un instante: el dia y, si lleva, la hora («8 dic 2026 10:00»).
    pub fn instante(&self, i: &Instante, formato: FormatoFecha, hoy: &Dia) -> String {
        let d = self.dia(&i.fecha, formato, hoy);
        let Some(h) = i.hora else {
            return d;
        };
        let hora = if formato == FormatoFecha::Iso {
            format!("{:02}:{:02}", h.hora, h.minuto)
        } else {
            self.hora(&h)
        };
        format!("{d} {hora}")
    }

    /// Un valor FECHA: con rango, «8 dic – 22 ene» (sin el anio si los dos
    /// caen en el de hoy y no llevan hora).
    pub fn fecha(
        &self,
        inicio: &Instante,
        fin: Option<&Instante>,
        cfg: Option<&ConfigProp>,
        hoy: &Dia,
    ) -> String {
        let formato = match cfg {
            Some(ConfigProp::Fecha { formato, .. }) => *formato,
            _ => FormatoFecha::Corta,
        };
        match fin {
            None => self.instante(inicio, formato, hoy),
            Some(f) => self.rango(inicio, f, formato, hoy),
        }
    }

    pub fn rango(&self, a: &Instante, b: &Instante, formato: FormatoFecha, hoy: &Dia) -> String {
        let corto = formato == FormatoFecha::Corta
            && a.hora.is_none()
            && b.hora.is_none()
            && a.fecha.anio == hoy.anio
            && b.fecha.anio == hoy.anio;
        if corto {
            format!(
                "{} – {}",
                self.dia_y_mes(&a.fecha),
                self.dia_y_mes(&b.fecha)
            )
        } else {
            format!(
                "{} – {}",
                self.instante(a, formato, hoy),
                self.instante(b, formato, hoy)
            )
        }
    }

    pub fn semana_del(&self, lunes: &Dia) -> String {
        self.textos.semana_del(&self.dia_y_mes(lunes))
    }

    pub fn mes(&self, d: &Dia) -> String {
        let p = self
            .textos
            .patron_mes()
            .unwrap_or_else(|| "MMMM yyyy".into());
        capitalizar(&self.patron(&p, d))
    }

    pub fn nombre_del_mes(&self, mes: u32) -> String {
        self.regional.meses[(mes.clamp(1, 12) - 1) as usize].to_string()
    }

    // ───────────── Otros ─────────────

    pub fn si_no(&self, v: bool) -> String {
        if v {
            self.textos.si()
        } else {
            self.textos.no()
        }
    }

    pub fn vacio(&self) -> String {
        self.textos.vacio()
    }

    pub fn otros(&self, n: usize) -> String {
        self.textos.otros(n)
    }

    pub fn grupo_estado(&self, g: GrupoEstado) -> String {
        self.textos.grupo_estado(g)
    }

    pub fn rango_numeros(&self, desde: &Decimal, hasta: &Decimal) -> String {
        format!(
            "{} – {}",
            self.cifras(desde, None, true),
            self.cifras(hasta, None, true)
        )
    }

    /// «ejemplo.com/planos/…»: dominio sin «www.» y la ruta abreviada.
    pub fn url(&self, u: &str, largo: usize) -> String {
        let Some((servidor, ruta, consulta)) = partes_de_url(u) else {
            return u.to_string();
        };
        let host = servidor.strip_prefix("www.").unwrap_or(servidor);
        let mut r = ruta.to_string();
        if let Some(q) = consulta {
            r.push('?');
            r.push_str(q);
        }
        let t = format!("{host}{}", r.trim_end_matches('/'));
        let n = t.encode_utf16().count();
        if n <= largo {
            t
        } else {
            let mut corto: String = String::new();
            let mut cuenta = 0;
            for c in t.chars() {
                let w = c.len_utf16();
                if cuenta + w > largo - 1 {
                    break;
                }
                cuenta += w;
                corto.push(c);
            }
            corto.push('…');
            corto
        }
    }

    /// Texto de un valor para una celda o una ficha.
    pub fn valor(
        &self,
        p: &Propiedad,
        v: Option<&Valor>,
        hoy: &Dia,
        titulo_de: &dyn Fn(&IdFila) -> Option<String>,
    ) -> String {
        let Some(v) = v else {
            return match p.tipo {
                TipoProp::Titulo => self.textos.sin_titulo(),
                TipoProp::Casilla => self.textos.no(),
                _ => String::new(),
            };
        };
        match v {
            Valor::Texto(t) => {
                if p.tipo == TipoProp::Titulo && t.trim().is_empty() {
                    self.textos.sin_titulo()
                } else if p.tipo == TipoProp::Lugar {
                    crate::lugar::LugarDeMapa::de(t).visible()
                } else if p.tipo == TipoProp::Url {
                    self.url(t, 32)
                } else {
                    t.clone()
                }
            }
            Valor::Numero(n) => self.numero(n, Some(&p.config)),
            Valor::Opcion(id) => match p.opciones().and_then(|o| o.opcion(id)) {
                Some(o) if o.borrada.is_none() => o.nombre.clone(),
                _ => self.textos.opcion_borrada(),
            },
            Valor::Opciones(ids) => p
                .opciones()
                .map(|o| {
                    o.vivas()
                        .into_iter()
                        .filter(|x| ids.contains(&x.id))
                        .map(|x| x.nombre.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default(),
            Valor::Fecha { inicio, fin } => self.fecha(inicio, fin.as_ref(), Some(&p.config), hoy),
            Valor::Personas(l) => l
                .iter()
                .map(|x| x.nombre.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            Valor::Casilla(b) => self.si_no(*b),
            Valor::Archivos(l) => self.textos.archivos(l.len()),
            Valor::Relacion(f) => f
                .iter()
                .map(|x| titulo_de(x).unwrap_or_else(|| self.textos.fila_no_disponible()))
                .collect::<Vec<_>>()
                .join(", "),
            Valor::Ident(n) => ids::texto(*n, &p.config),
        }
    }

    /// Texto de un dato calculado (formula, resumen).
    pub fn dato(&self, d: &Dato, cfg: Option<&ConfigProp>, hoy: &Dia) -> String {
        match d {
            Dato::Num(n) => self.numero(n, cfg),
            Dato::Txt(t) => t.clone(),
            Dato::Logico(b) => self.si_no(*b),
            Dato::Fecha { inicio, fin } => match fin {
                Some(f) => self.rango(inicio, f, FormatoFecha::Corta, hoy),
                None => self.instante(inicio, FormatoFecha::Corta, hoy),
            },
            Dato::Lista(l) => l
                .iter()
                .map(|x| self.dato(x, cfg, hoy))
                .collect::<Vec<_>>()
                .join(", "),
            Dato::Filas(f) => f.len().to_string(),
            Dato::Vacio => String::new(),
            Dato::Error(_) => "⚠".into(),
        }
    }

    /// Texto de un calculo al pie (§6.7): recuentos enteros, porcentajes con
    /// una cifra, la media con un decimal mas, el resto como la propiedad.
    pub fn calculo(
        &self,
        f: FuncionCalculo,
        d: &Dato,
        cfg: Option<&ConfigProp>,
        hoy: &Dia,
    ) -> String {
        let Dato::Num(n) = d else {
            return self.dato(d, cfg, hoy);
        };
        if RECUENTOS.contains(&f) {
            return self.cifras(n, Some(0), true);
        }
        if PORCENTAJES.contains(&f) {
            return self.porcentaje(n, 1, true);
        }
        if f == FuncionCalculo::Media {
            let base = match cfg {
                Some(c @ ConfigProp::Numero { .. }) => c.clone(),
                _ => ConfigProp::numero(FormatoNumero::Decimal),
            };
            let c = match base {
                ConfigProp::Numero {
                    formato,
                    decimales,
                    miles,
                    unidad,
                    moneda,
                } => ConfigProp::Numero {
                    formato: if formato == FormatoNumero::Entero {
                        FormatoNumero::Decimal
                    } else {
                        formato
                    },
                    decimales: decimales + 1,
                    miles,
                    unidad,
                    moneda,
                },
                otra => otra,
            };
            return self.numero(n, Some(&c));
        }
        self.numero(n, cfg)
    }
}

/// `(servidor, ruta, consulta)` de una URL con esquema y servidor (como
/// `java.net.URI` con `host` no nulo).
pub(crate) fn partes_de_url(u: &str) -> Option<(&str, &str, Option<&str>)> {
    let (esquema, resto) = u.split_once("://")?;
    if esquema.is_empty() || !esquema.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    let fin_aut = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let autoridad = &resto[..fin_aut];
    let tras = &resto[fin_aut..];
    let sin_frag = tras.split('#').next().unwrap_or("");
    let (ruta, consulta) = match sin_frag.split_once('?') {
        Some((r, q)) => (r, Some(q)),
        None => (sin_frag, None),
    };
    let host = autoridad.rsplit_once('@').map_or(autoridad, |(_, h)| h);
    let host = match host.rsplit_once(':') {
        Some((h, p)) if p.bytes().all(|c| c.is_ascii_digit()) && !h.is_empty() => h,
        _ => host,
    };
    crate::validacion::servidor_valido(host).then_some((host, ruta, consulta))
}
