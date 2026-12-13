//! `texto(x; formato)` y `formato_fecha(f; formato)` (§7.3; `Formatos.kt`).
//!
//! **Fechas** (sin distinguir mayusculas): `aaaa` anio, `aa` anio con dos
//! cifras, `mmmm` mes con letra, `mmm` mes abreviado, `mm` mes con dos
//! cifras, `m` mes, `dddd` dia de la semana, `ddd` dia abreviado, `dd` dia
//! con dos cifras, `d` dia, `hh` hora (0–23) con dos cifras, `h` hora, `nn`
//! minutos, `ss` segundos. Tambien `yyyy`/`yy`. El resto se copia tal cual.
//! **Numeros:** `0`, `0.00`, `0,00`, `#.##0,00` y `%`.

use super::MotorDeFormulas;
use super::funciones::L;
use super::nucleo::*;
use super::numeros::Big;
use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::servicios::Dato;

pub(crate) fn texto(l: &L) -> String {
    let d = &l.v[0];
    let formato = (l.v.len() > 1 && !matches!(l.v[1], Dato::Vacio)).then(|| match &l.v[1] {
        Dato::Txt(s) => s.clone(),
        x => a_texto(x, l.c.motor).unwrap_or_default(),
    });
    if let Some(f) = &formato {
        match d {
            Dato::Num(n) => return numero(n, f, l.c.motor),
            Dato::Fecha { inicio, fin } => {
                let mut s = fecha(inicio, f, l.c);
                if let Some(fin) = fin {
                    s.push_str(" – ");
                    s.push_str(&fecha(fin, f, l.c));
                }
                return s;
            }
            _ => {}
        }
    }
    mostrar(d, l.c.motor, &l.c.hoy)
}

pub(crate) fn numero(n: &Decimal, formato: &str, motor: &MotorDeFormulas) -> String {
    let pct = formato.contains('%');
    let seps: Vec<char> = formato.chars().filter(|c| *c == '.' || *c == ',').collect();
    let miles = seps.len() >= 2 && seps.first() != seps.last();
    let ultimo = formato.rfind(['.', ',']);
    let decimales = match ultimo {
        Some(u) if miles || seps.len() == 1 => formato[u + 1..]
            .chars()
            .filter(|c| *c == '0' || *c == '#')
            .count() as i32,
        _ => 0,
    };
    let v = if pct {
        Big::de(n).mover_derecha(2).a_decimal().unwrap_or(*n)
    } else {
        *n
    };
    if pct {
        motor.formateador.porcentaje(&v, decimales, miles)
    } else {
        motor.formateador.cifras(&v, Some(decimales), miles)
    }
}

pub(crate) fn fecha(i: &Instante, formato: &str, c: &Comun) -> String {
    let f = &c.motor.formateador;
    let d = &i.fecha;
    let h = i.hora;
    let original: Vec<char> = formato.chars().collect();
    let bajo: Vec<char> = original
        .iter()
        .map(|ch| ch.to_lowercase().next().unwrap_or(*ch))
        .collect();
    let mut sb = String::new();
    let mut k = 0;
    while k < bajo.len() {
        let ch = bajo[k];
        let n = if "amdyhns".contains(ch) {
            bajo[k..].iter().take_while(|x| **x == ch).count()
        } else {
            0
        };
        let anio = ch == 'a' || ch == 'y';
        let hora = h.map_or(0, |x| x.hora);
        let minuto = h.map_or(0, |x| x.minuto);
        let segundo = h.map_or(0, |x| x.segundo);
        match () {
            _ if anio && n >= 4 => sb.push_str(&format!("{:04}", d.anio)),
            _ if anio && n >= 2 => sb.push_str(&format!("{:02}", d.anio.rem_euclid(100))),
            _ if ch == 'm' && n >= 4 => sb.push_str(&f.nombre_del_mes(d.mes)),
            _ if ch == 'm' && n == 3 => {
                let i = (d.mes - 1) as usize;
                match f.textos.meses_cortos() {
                    Some(m) => sb.push_str(&m[i]),
                    None => sb.push_str(f.regional.meses_cortos[i]),
                }
            }
            _ if ch == 'm' && n == 2 => sb.push_str(&format!("{:02}", d.mes)),
            _ if ch == 'm' && n == 1 => sb.push_str(&d.mes.to_string()),
            _ if ch == 'd' && n >= 4 => {
                sb.push_str(f.regional.dias[(d.dia_de_la_semana() - 1) as usize])
            }
            _ if ch == 'd' && n == 3 => {
                let dia = f.regional.dias[(d.dia_de_la_semana() - 1) as usize];
                sb.extend(dia.chars().take(3));
            }
            _ if ch == 'd' && n == 2 => sb.push_str(&format!("{:02}", d.dia)),
            _ if ch == 'd' && n == 1 => sb.push_str(&d.dia.to_string()),
            _ if ch == 'h' && n >= 2 => sb.push_str(&format!("{hora:02}")),
            _ if ch == 'h' && n == 1 => sb.push_str(&hora.to_string()),
            _ if ch == 'n' && n >= 2 => sb.push_str(&format!("{minuto:02}")),
            _ if ch == 's' && n >= 2 => sb.push_str(&format!("{segundo:02}")),
            _ => {
                sb.push(original[k]);
                k += 1;
                continue;
            }
        }
        k += n.max(1);
    }
    sb
}
