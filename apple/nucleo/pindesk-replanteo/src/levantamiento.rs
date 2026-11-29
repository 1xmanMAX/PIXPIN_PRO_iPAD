//! **El levantamiento en campo** (Android 0.238, `Levantamiento.kt`; el
//! usuario: «seguir ingresando puntos que tome en campo en la estacion,
//! como un levantamiento funcional, y que se vaya agregando al dibujo y
//! pueda unir puntos, para saber al final como esta quedando todo»).
//!
//! - **Puntos tomados** ([`Tomado`]): con sus coordenadas o como los da la
//!   estacion ([`polar`]). Van aparte de los del diseño (la capa
//!   «Levantamiento») y se editan o se borran (queda la marca de borrado,
//!   para que lo borrado tambien viaje). Uno puede ser **el replanteo de**
//!   un punto del diseño ([`Tomado::de`]): entonces se ve la diferencia.
//! - **Lineas** ([`Linea`]): polilineas tocando uno tras otro, abiertas o
//!   cerradas; y **por codigo** ([`por_codigo`]). Su largo y su area.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::cuentas;
use crate::json::comparar_como_kotlin;
use crate::puntos::Punto;
use crate::radiacion::{self, Estacion};

/// **Un punto tomado en campo.** Las coordenadas van en texto (con punto
/// decimal), como se escribieron o con los decimales con que se calcularon.
/// `de`: el nombre del punto del diseño del que es el replanteo.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tomado {
    pub id: String,
    pub nombre: String,
    pub norte: String,
    pub este: String,
    pub cota: Option<String>,
    pub codigo: String,
    pub de: Option<String>,
    pub cuando: i64,
    pub aparato: String,
    pub borrado: bool,
}

/// Un `toDoubleOrNull` de Kotlin para lo que se guarda (cifras, signo,
/// punto y exponente).
pub(crate) fn cifra(t: &str) -> Option<f64> {
    let t = t.trim();
    if t.is_empty()
        || !t
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
    {
        return None;
    }
    t.parse().ok()
}

impl Tomado {
    /// El tomado como un punto mas del plano y la lista (`None` si sus
    /// cifras no se leen). `orden`: el de toma, desde 0.
    pub fn como_punto(&self, orden: usize) -> Option<Punto> {
        Some(Punto {
            nombre: self.nombre.clone(),
            norte: cifra(&self.norte)?,
            este: cifra(&self.este)?,
            cota: self.cota.as_deref().and_then(cifra),
            descripcion: self.codigo.clone(),
            texto_norte: self.norte.clone(),
            texto_este: self.este.clone(),
            texto_cota: self.cota.clone(),
            linea: -(orden as i64 + 1),
            tomado: true,
        })
    }
}

/// Una polilinea entre puntos (por nombre), abierta o `cerrada`. `perfil`:
/// como se mira su perfil (la exageracion, el sentido y los umbrales de
/// color), si se cambio (Android 0.239, [`crate::perfil::Guardado`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Linea {
    pub id: String,
    pub puntos: Vec<String>,
    pub cerrada: bool,
    pub cuando: i64,
    pub aparato: String,
    pub borrada: bool,
    pub perfil: Option<crate::perfil::Guardado>,
}

/// De dos versiones del mismo tomado, la que se queda: la mas reciente; a
/// igualdad, el aparato mayor; a igualdad, la borrada.
pub fn gana_tomado(a: &Tomado, b: &Tomado) -> Tomado {
    let r = if a.cuando != b.cuando {
        a.cuando > b.cuando
    } else if a.aparato != b.aparato {
        comparar_como_kotlin(&a.aparato, &b.aparato) == Ordering::Greater
    } else {
        a.borrado
    };
    if r { a.clone() } else { b.clone() }
}

pub fn gana_linea(a: &Linea, b: &Linea) -> Linea {
    let r = if a.cuando != b.cuando {
        a.cuando > b.cuando
    } else if a.aparato != b.aparato {
        comparar_como_kotlin(&a.aparato, &b.aparato) == Ordering::Greater
    } else {
        a.borrada
    };
    if r { a.clone() } else { b.clone() }
}

/// **Un codigo nuevo** para un tomado o una linea: 12 cifras hexadecimales
/// al azar.
pub fn nuevo_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering as O};
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(CUENTA.fetch_add(1, O::Relaxed));
    if let Ok(d) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        h.write_u128(d.as_nanos());
    }
    format!("{:012x}", h.finish() & 0xFFFF_FFFF_FFFF)
}

/// **El siguiente nombre libre**: el `ultimo` con su numero subido (`L7` →
/// `L8`, `B-09` → `B-10`) o, sin el, `L1`, `L2`...; saltando los usados.
pub fn siguiente_nombre(
    usados: &std::collections::HashSet<String>,
    ultimo: Option<&str>,
) -> String {
    let (prefijo, cifras) = match ultimo {
        Some(u) => {
            let corte = u
                .char_indices()
                .rev()
                .take_while(|(_, c)| c.is_ascii_digit())
                .last()
                .map(|(i, _)| i);
            match corte {
                Some(i) => (u[..i].to_string(), Some(&u[i..])),
                None if !u.trim().is_empty() => (u.to_string(), None),
                None => ("L".to_string(), None),
            }
        }
        None => ("L".to_string(), None),
    };
    let mut n: u64 = cifras.and_then(|c| c.parse().ok()).unwrap_or(0) + 1;
    loop {
        let mut num = n.to_string();
        if let Some(c) = cifras
            && num.len() < c.len()
        {
            num = format!("{num:0>w$}", w = c.len());
        }
        let nombre = format!("{prefijo}{num}");
        if !usados.contains(&nombre) {
            return nombre;
        }
        n += 1;
    }
}

/// **Un angulo escrito a mano**, en grados: sexagesimal (`123°45'06"`,
/// `123 45 06`, `123-45-06.5`, `123°45'`) o decimal (`123.7517`,
/// `123,7517`). `None` si no se entiende o los minutos o segundos pasan de 60.
pub fn angulo(t: &str) -> Option<f64> {
    let s = t.trim().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    let negativo = s.starts_with('-');
    let cuerpo = s.strip_prefix('-').unwrap_or(&s);
    let cuerpo = cuerpo.strip_prefix('+').unwrap_or(cuerpo).trim();
    let corta = |c: char| "°º'\"′″dDmMsS:-".contains(c) || c.is_whitespace();
    let partes: Vec<&str> = cuerpo.split(corta).filter(|p| !p.is_empty()).collect();
    if partes.is_empty() || partes.len() > 3 {
        return None;
    }
    let n: Vec<f64> = partes.iter().map(|p| cifra(p)).collect::<Option<_>>()?;
    let signo = if negativo { -1.0 } else { 1.0 };
    if n.len() == 1 && !cuerpo.chars().any(|c| "°º'\"′″ -:".contains(c)) {
        return Some(signo * n[0]);
    }
    let g = n[0];
    let m = n.get(1).copied().unwrap_or(0.0);
    let sg = n.get(2).copied().unwrap_or(0.0);
    if !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&sg) {
        return None;
    }
    if n.len() > 1 && g != g.floor() {
        return None;
    }
    Some(signo * (g + m / 60.0 + sg / 3600.0))
}

/// Como se dio la distancia: horizontal o inclinada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distancia {
    Horizontal,
    Inclinada,
}

/// Como se dio el angulo vertical: cenital (90° es horizontal) o de
/// elevacion (0° horizontal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vertical {
    Cenital,
    Elevacion,
}

/// Lo calculado de una medicion: lo radiado ([`crate::radiacion::Radiado`]).
pub use crate::radiacion::Radiado as Medido;

/// Lo que se midio en la estacion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Medicion {
    pub angulo_horizontal: f64,
    pub distancia: f64,
    pub tipo: Distancia,
    pub vertical: Option<f64>,
    pub tipo_vertical: Vertical,
    pub altura_instrumento: f64,
    pub altura_prisma: f64,
}

impl Medicion {
    /// Solo el angulo y la distancia horizontal.
    pub fn horizontal(angulo_horizontal: f64, distancia: f64) -> Medicion {
        Medicion {
            angulo_horizontal,
            distancia,
            tipo: Distancia::Horizontal,
            vertical: None,
            tipo_vertical: Vertical::Cenital,
            altura_instrumento: 0.0,
            altura_prisma: 0.0,
        }
    }
}

/// **Del angulo y la distancia a las coordenadas**, con la estacion en
/// `estacion` orientada a `atras` (a 0°00'00"; sin el, el angulo es el
/// azimut). Es [`polar_orientado`] con el azimut al punto atras y la
/// lectura a cero.
///
/// `None` si falta algo para la DH (inclinada sin angulo vertical).
pub fn polar(estacion: &Punto, atras: Option<&Punto>, m: &Medicion) -> Option<Medido> {
    let est = Estacion {
        este: estacion.este,
        norte: estacion.norte,
        cota: estacion.cota,
        altura_instrumento: m.altura_instrumento,
    };
    let referencia = atras
        .filter(|a| cuentas::distancia(estacion, a) > 0.0)
        .map(|a| cuentas::azimut_entre(estacion, a))
        .unwrap_or(0.0);
    polar_orientado(&est, referencia, 0.0, m)
}

/// **La medicion desde una estacion orientada** a una referencia de azimut
/// `azimut_referencia` leida a `lectura_referencia` (Android 0.257,
/// `Radiacion.kt`; la altura de instrumento es la de `estacion`):
///
/// - azimut = azimut de la referencia + angulo horizontal − lectura;
/// - DH = la dada o, inclinada, `DI·sen(cenital)`;
/// - desnivel = `DI·cos(cenital)` (o `DH / tan(cenital)`) + altura de
///   instrumento − altura de prisma;
/// - N = Nₑ + DH·cos(az), E = Eₑ + DH·sen(az), Z = Zₑ + desnivel.
///
/// Las cuentas son las de [`radiacion::radiar`] y
/// [`radiacion::radiar_horizontal`]. `None` si falta algo para la DH.
pub fn polar_orientado(
    estacion: &Estacion,
    azimut_referencia: f64,
    lectura_referencia: f64,
    m: &Medicion,
) -> Option<Medido> {
    let cenital = m.vertical.map(|v| match m.tipo_vertical {
        Vertical::Cenital => v,
        Vertical::Elevacion => 90.0 - v,
    });
    match m.tipo {
        Distancia::Inclinada => Some(radiacion::radiar(
            estacion,
            azimut_referencia,
            lectura_referencia,
            m.angulo_horizontal,
            cenital?,
            m.distancia,
            m.altura_prisma,
        )),
        Distancia::Horizontal => {
            let dv = match cenital {
                None => None,
                Some(c) => {
                    let t = c.to_radians().tan();
                    if t.abs() < 1e-12 {
                        return None;
                    }
                    Some(m.distancia / t)
                }
            };
            Some(radiacion::radiar_horizontal(
                estacion,
                azimut_referencia + m.angulo_horizontal - lectura_referencia,
                m.distancia,
                dv,
                m.altura_prisma,
            ))
        }
    }
}

/// Lo que se separo lo tomado del diseño (tomado − diseño).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diferencia {
    pub d_norte: f64,
    pub d_este: f64,
    pub d_cota: Option<f64>,
    pub distancia: f64,
}

pub fn diferencia(diseno: &Punto, tomado: &Punto) -> Diferencia {
    let dn = tomado.norte - diseno.norte;
    let de = tomado.este - diseno.este;
    Diferencia {
        d_norte: dn,
        d_este: de,
        d_cota: diseno.cota.zip(tomado.cota).map(|(a, b)| b - a),
        distancia: dn.hypot(de),
    }
}

/// El largo de una polilinea (con el tramo de vuelta si esta cerrada).
pub fn largo(puntos: &[Punto], cerrada: bool) -> f64 {
    let base = cuentas::largo(puntos);
    if cerrada && puntos.len() > 2 {
        base + cuentas::distancia(&puntos[puntos.len() - 1], &puntos[0])
    } else {
        base
    }
}

/// El area de una polilinea cerrada (la formula del agrimensor), en m².
pub fn area(puntos: &[Punto]) -> f64 {
    if puntos.len() < 3 {
        return 0.0;
    }
    let (e0, n0) = (puntos[0].este, puntos[0].norte);
    let mut s = 0.0;
    for i in 0..puntos.len() {
        let a = &puntos[i];
        let b = &puntos[(i + 1) % puntos.len()];
        s += (a.este - e0) * (b.norte - n0) - (b.este - e0) * (a.norte - n0);
    }
    s.abs() / 2.0
}

/// El centro (de los vertices) de una polilinea, para su rotulo: (este,
/// norte).
pub fn centro(puntos: &[Punto]) -> (f64, f64) {
    let n = puntos.len().max(1) as f64;
    (
        puntos.iter().map(|p| p.este).sum::<f64>() / n,
        puntos.iter().map(|p| p.norte).sum::<f64>() / n,
    )
}

/// Una linea ya con sus puntos, para pintarla o listarla. `codigo`: el de
/// la union por codigo, o `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct Trazada {
    pub id: String,
    pub puntos: Vec<Punto>,
    pub cerrada: bool,
    pub codigo: Option<String>,
}

impl Trazada {
    pub fn largo(&self) -> f64 {
        largo(&self.puntos, self.cerrada)
    }

    pub fn area(&self) -> f64 {
        if self.cerrada {
            area(&self.puntos)
        } else {
            0.0
        }
    }

    /// Su perfil en el sentido en que se traza ([`crate::perfil`]).
    pub fn perfil(&self) -> crate::perfil::Perfil {
        crate::perfil::de(&self.puntos, self.cerrada)
    }
}

/// El codigo para juntar: en mayusculas y sin espacios de los lados.
pub fn clave_de_codigo(c: &str) -> String {
    c.trim().to_uppercase()
}

/// **La union por codigo**: para cada codigo (con si se cierra), los puntos
/// de ese codigo en orden: los del diseño en el del archivo y luego los
/// tomados en el de toma.
pub fn por_codigo(
    diseno: &[Punto],
    tomados: &[(Punto, i64)],
    codigos: &BTreeMap<String, bool>,
) -> Vec<Trazada> {
    codigos
        .iter()
        .filter_map(|(codigo, &cerrada)| {
            let k = clave_de_codigo(codigo);
            let mut t: Vec<&(Punto, i64)> = tomados
                .iter()
                .filter(|(p, _)| clave_de_codigo(&p.descripcion) == k)
                .collect();
            t.sort_by_key(|(_, c)| *c);
            let ps: Vec<Punto> = diseno
                .iter()
                .filter(|p| clave_de_codigo(&p.descripcion) == k)
                .cloned()
                .chain(t.into_iter().map(|(p, _)| p.clone()))
                .collect();
            (ps.len() >= 2).then(|| Trazada {
                id: format!("codigo:{k}"),
                cerrada: cerrada && ps.len() > 2,
                puntos: ps,
                codigo: Some(codigo.clone()),
            })
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    //! `LevantamientoTest.kt` (las cuentas; lo que viaja y se exporta, en
    //! `avance`).
    use super::*;
    use std::collections::HashSet;

    pub(crate) fn p(n: &str, norte: f64, este: f64, cota: Option<f64>, d: &str) -> Punto {
        Punto {
            nombre: n.into(),
            norte,
            este,
            cota,
            descripcion: d.into(),
            texto_norte: norte.to_string(),
            texto_este: este.to_string(),
            texto_cota: cota.map(|c| c.to_string()),
            linea: 0,
            tomado: false,
        }
    }

    fn est() -> Punto {
        p("ST1", 5000.0, 3000.0, Some(250.0), "")
    }

    fn atras() -> Punto {
        p("REF", 5000.0, 3020.0, None, "")
    }

    fn cerca(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    #[test]
    fn de_la_estacion_a_las_coordenadas_en_los_cuatro_cuadrantes() {
        let dh = 10f64.hypot(10.0);
        for (ah, n, e) in [
            (315.0, 5010.0, 3010.0),
            (45.0, 4990.0, 3010.0),
            (135.0, 4990.0, 2990.0),
            (225.0, 5010.0, 2990.0),
        ] {
            let m = polar(&est(), Some(&atras()), &Medicion::horizontal(ah, dh)).unwrap();
            cerca(m.norte, n, 1e-9);
            cerca(m.este, e, 1e-9);
            assert!(m.cota.is_none(), "sin angulo vertical no hay cota");
        }
        // Sin punto atras, el angulo es el azimut.
        let sin = polar(&est(), None, &Medicion::horizontal(90.0, 7.0)).unwrap();
        cerca(sin.norte, 5000.0, 1e-9);
        cerca(sin.este, 3007.0, 1e-9);
    }

    #[test]
    fn inclinada_con_cenital_o_elevacion_y_las_alturas() {
        let med = |tipo, v, tv, hi, hp, d, ah| Medicion {
            angulo_horizontal: ah,
            distancia: d,
            tipo,
            vertical: v,
            tipo_vertical: tv,
            altura_instrumento: hi,
            altura_prisma: hp,
        };
        let i = Distancia::Inclinada;
        let m = polar(
            &est(),
            None,
            &med(i, Some(60.0), Vertical::Cenital, 1.5, 1.8, 10.0, 0.0),
        )
        .unwrap();
        cerca(m.norte, 5000.0 + 10.0 * 60f64.to_radians().sin(), 1e-9);
        cerca(m.horizontal, 10.0 * 60f64.to_radians().sin(), 1e-9);
        cerca(m.cota.unwrap(), 250.0 + 5.0 + 1.5 - 1.8, 1e-9);
        let e = polar(
            &est(),
            None,
            &med(i, Some(30.0), Vertical::Elevacion, 1.5, 1.8, 10.0, 0.0),
        )
        .unwrap();
        cerca(m.norte, e.norte, 1e-9);
        cerca(m.cota.unwrap(), e.cota.unwrap(), 1e-9);
        // Horizontal con cenital: DH / tan(cenital); bajo el horizonte, negativo.
        let h = Distancia::Horizontal;
        let x = polar(
            &est(),
            None,
            &med(h, Some(95.0), Vertical::Cenital, 0.0, 0.0, 20.0, 180.0),
        )
        .unwrap();
        cerca(x.norte, 4980.0, 1e-9);
        cerca(
            x.cota.unwrap(),
            250.0 + 20.0 / 95f64.to_radians().tan(),
            1e-9,
        );
        assert!(x.cota.unwrap() < 250.0);
        assert!(
            polar(
                &est(),
                None,
                &med(i, None, Vertical::Cenital, 0.0, 0.0, 10.0, 0.0)
            )
            .is_none(),
            "inclinada sin angulo vertical no se puede"
        );
        let sin_cota = p("S", 0.0, 0.0, None, "");
        assert!(
            polar(
                &sin_cota,
                None,
                &med(i, Some(80.0), Vertical::Cenital, 0.0, 0.0, 10.0, 0.0)
            )
            .unwrap()
            .cota
            .is_none(),
            "sin cota de la estacion no hay Z"
        );
    }

    #[test]
    fn angulos_escritos_a_mano() {
        cerca(
            angulo("123°45'06\"").unwrap(),
            123.0 + 45.0 / 60.0 + 6.0 / 3600.0,
            1e-12,
        );
        cerca(
            angulo("123 45 06.5").unwrap(),
            123.0 + 45.0 / 60.0 + 6.5 / 3600.0,
            1e-12,
        );
        cerca(angulo("123-45").unwrap(), 123.0 + 45.0 / 60.0, 1e-12);
        cerca(angulo("123,7517").unwrap(), 123.7517, 1e-12);
        cerca(angulo("-10°30'").unwrap(), -(10.0 + 30.0 / 60.0), 1e-12);
        assert!(angulo("10°75'").is_none());
        assert!(angulo("abc").is_none());
        assert!(angulo("").is_none());
    }

    #[test]
    fn el_siguiente_nombre_libre() {
        let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        assert_eq!(siguiente_nombre(&set(&[]), None), "L1");
        assert_eq!(siguiente_nombre(&set(&["L1"]), None), "L2");
        assert_eq!(siguiente_nombre(&set(&["L8"]), Some("L7")), "L9");
        assert_eq!(siguiente_nombre(&set(&[]), Some("B-09")), "B-10");
        assert_eq!(siguiente_nombre(&set(&["100"]), Some("100")), "101");
        assert_eq!(siguiente_nombre(&set(&[]), Some("BORDE")), "BORDE1");
    }

    #[test]
    fn largo_area_y_union_por_codigo() {
        let a = p("a", 0.0, 0.0, None, "");
        let b = p("b", 0.0, 10.0, None, "");
        let c = p("c", 5.0, 10.0, None, "");
        let d = p("d", 5.0, 0.0, None, "");
        cerca(largo(&[a.clone(), b.clone(), c.clone()], false), 15.0, 1e-9);
        cerca(
            largo(&[a.clone(), b.clone(), c.clone(), d.clone()], true),
            30.0,
            1e-9,
        );
        cerca(
            area(&[a.clone(), b.clone(), c.clone(), d.clone()]),
            50.0,
            1e-9,
        );
        cerca(area(&[d, c.clone(), b.clone(), a.clone()]), 50.0, 1e-9);
        cerca(area(&[a, b, c]), 25.0, 1e-9);
        let diseno = [
            p("D1", 0.0, 0.0, None, "Borde"),
            p("D2", 1.0, 0.0, None, "eje"),
        ];
        let tom = [
            (p("L2", 3.0, 0.0, None, "BORDE"), 20),
            (p("L1", 2.0, 0.0, None, "borde "), 10),
            (p("L3", 9.0, 9.0, None, "EJE"), 5),
        ];
        let codigos = BTreeMap::from([
            ("BORDE".to_string(), true),
            ("EJE".to_string(), false),
            ("NADA".to_string(), false),
        ]);
        let l = por_codigo(&diseno, &tom, &codigos);
        let de = |c: &str| l.iter().find(|t| t.codigo.as_deref() == Some(c)).unwrap();
        let nombres = |t: &Trazada| {
            t.puntos
                .iter()
                .map(|p| p.nombre.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nombres(de("BORDE")), ["D1", "L1", "L2"]);
        assert!(de("BORDE").cerrada);
        assert_eq!(nombres(de("EJE")), ["D2", "L3"]);
        assert_eq!(l.len(), 2);
    }

    #[test]
    fn diseno_contra_levantado() {
        let d = diferencia(
            &p("P1", 1002.0, 1003.0, Some(100.0), ""),
            &p("L1", 1002.012, 1002.995, Some(100.03), ""),
        );
        cerca(d.d_norte, 0.012, 1e-9);
        cerca(d.d_este, -0.005, 1e-9);
        cerca(d.d_cota.unwrap(), 0.03, 1e-9);
        cerca(d.distancia, 0.013, 1e-9);
    }

    #[test]
    fn los_codigos_nuevos_son_de_doce_cifras_y_distintos() {
        let a = nuevo_id();
        let b = nuevo_id();
        assert_eq!(a.len(), 12);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
