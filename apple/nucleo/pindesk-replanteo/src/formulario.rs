//! **Meter un punto tomado en campo**, sin la ventana (Android 0.238,
//! `MeterPunto.kt`): con sus coordenadas, o **como lo da la estacion**
//! (angulo horizontal desde el punto atras, distancia horizontal o
//! inclinada con su angulo vertical, alturas de instrumento y de prisma),
//! con lo calculado a la vista. El nombre sale solo (el siguiente libre), el
//! codigo es el del ultimo tomado, y **«Guardar y otro»** deja el formulario
//! listo para el siguiente.
//!
//! **La radiacion** (Android 0.257, `PuntosDeLaEstacion.kt`): desde la
//! estacion elegida o desde una escrita a mano (E, N, Z y altura de
//! instrumento), orientada a una referencia por azimut o por un punto
//! conocido, con la lectura que se le dio al visarla; los angulos en
//! `g.mmss` (o `g m s`) o en gon ([`crate::radiacion`]). La estacion, la
//! referencia y las alturas se quedan de un punto al siguiente
//! ([`Estado::radiacion`]). Con la estacion y el punto atras elegidos, la
//! referencia es el punto atras leido a 0°, lo de siempre.
//!
//! En el PC los angulos van en un campo cada uno, que se recorre con Tab;
//! el movil los parte en tres.

use crate::cuentas;
use crate::estado::{Editando, Estado};
use crate::levantamiento::{self as lev, Distancia, Medicion, Medido, Vertical};
use crate::puntos;
use crate::radiacion::{self, Estacion, Unidad};
use crate::reglas::Tipo;

/// **La estacion y la referencia de la radiacion**, en texto, como se
/// escribieron.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Radiacion {
    pub unidad: Unidad,
    pub este: String,
    pub norte: String,
    pub cota: String,
    /// La referencia es un punto conocido (si no, un azimut).
    pub por_punto: bool,
    pub azimut: String,
    pub punto: String,
    /// El angulo horizontal que marcaba el aparato al visar la referencia.
    pub lectura: String,
}

/// Cada campo del formulario, en el orden del Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Campo {
    Nombre,
    Norte,
    Este,
    Cota,
    /// La estacion de la radiacion.
    EstacionEste,
    EstacionNorte,
    EstacionCota,
    /// La referencia: su azimut o el nombre del punto.
    Referencia,
    LecturaReferencia,
    AnguloHorizontal,
    Distancia,
    Vertical,
    AlturaInstrumento,
    AlturaPrisma,
    Codigo,
}

/// Lo escrito en el formulario.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Formulario {
    /// El codigo del tomado que se edita (`None`: uno nuevo).
    pub id: Option<String>,
    pub nombre: String,
    pub norte: String,
    pub este: String,
    pub cota: String,
    pub codigo: String,
    pub de: Option<String>,
    /// Desde la estacion (si no, con sus coordenadas).
    pub polar: bool,
    pub angulo: String,
    pub distancia: String,
    pub inclinada: bool,
    pub vertical: String,
    /// Cenital (si no, de elevacion).
    pub cenital: bool,
}

impl Formulario {
    /// El formulario de lo que dice `e.editando` (`None` si esta cerrado o
    /// el tomado ya no esta).
    pub fn abrir(e: &Estado) -> Option<Formulario> {
        let editado = match e.editando.as_ref()? {
            Editando::Nuevo => None,
            Editando::Tomado(n) => Some(e.tomado(n)?.clone()),
        };
        Some(match editado {
            Some(t) => Formulario {
                id: Some(t.id),
                nombre: t.nombre,
                norte: t.norte,
                este: t.este,
                cota: t.cota.unwrap_or_default(),
                codigo: t.codigo,
                de: t.de,
                cenital: true,
                ..Default::default()
            },
            None => Formulario {
                nombre: e.nombre_siguiente(),
                codigo: e
                    .avance
                    .vivos()
                    .last()
                    .map(|t| t.codigo.clone())
                    .unwrap_or_default(),
                de: e.replanteo_de.clone(),
                polar: e.estacion().is_some() || !e.radiacion.este.trim().is_empty(),
                cenital: true,
                ..Default::default()
            },
        })
    }

    pub fn es_nuevo(&self) -> bool {
        self.id.is_none()
    }

    /// Los campos que se ven, en el orden del Tab.
    pub fn campos(&self) -> Vec<Campo> {
        let mut v = vec![Campo::Nombre];
        if self.polar {
            v.extend([
                Campo::EstacionEste,
                Campo::EstacionNorte,
                Campo::EstacionCota,
                Campo::AlturaInstrumento,
                Campo::Referencia,
                Campo::LecturaReferencia,
                Campo::AnguloHorizontal,
                Campo::Distancia,
                Campo::Vertical,
                Campo::AlturaPrisma,
            ]);
        } else {
            v.extend([Campo::Norte, Campo::Este, Campo::Cota]);
        }
        v.push(Campo::Codigo);
        v
    }

    /// El texto de un campo (las alturas son del estado: se quedan de un
    /// punto al siguiente).
    pub fn texto<'a>(&'a self, e: &'a Estado, c: Campo) -> &'a str {
        match c {
            Campo::Nombre => &self.nombre,
            Campo::Norte => &self.norte,
            Campo::Este => &self.este,
            Campo::Cota => &self.cota,
            Campo::EstacionEste => &e.radiacion.este,
            Campo::EstacionNorte => &e.radiacion.norte,
            Campo::EstacionCota => &e.radiacion.cota,
            Campo::Referencia if e.radiacion.por_punto => &e.radiacion.punto,
            Campo::Referencia => &e.radiacion.azimut,
            Campo::LecturaReferencia => &e.radiacion.lectura,
            Campo::AnguloHorizontal => &self.angulo,
            Campo::Distancia => &self.distancia,
            Campo::Vertical => &self.vertical,
            Campo::AlturaInstrumento => &e.altura_instrumento,
            Campo::AlturaPrisma => &e.altura_prisma,
            Campo::Codigo => &self.codigo,
        }
    }

    pub fn poner(&mut self, e: &mut Estado, c: Campo, t: String) {
        match c {
            Campo::Nombre => self.nombre = t,
            Campo::Norte => self.norte = t,
            Campo::Este => self.este = t,
            Campo::Cota => self.cota = t,
            Campo::EstacionEste => e.radiacion.este = t,
            Campo::EstacionNorte => e.radiacion.norte = t,
            Campo::EstacionCota => e.radiacion.cota = t,
            Campo::Referencia if e.radiacion.por_punto => e.radiacion.punto = t,
            Campo::Referencia => e.radiacion.azimut = t,
            Campo::LecturaReferencia => e.radiacion.lectura = t,
            Campo::AnguloHorizontal => self.angulo = t,
            Campo::Distancia => self.distancia = t,
            Campo::Vertical => self.vertical = t,
            Campo::AlturaInstrumento => e.altura_instrumento = t,
            Campo::AlturaPrisma => e.altura_prisma = t,
            Campo::Codigo => self.codigo = t,
        }
    }

    fn num(t: &str) -> Option<f64> {
        puntos::numero(t, true).map(|n| n.0)
    }

    /// La estacion escrita (`None` si faltan E o N).
    pub fn estacion(e: &Estado) -> Option<Estacion> {
        let r = &e.radiacion;
        Some(Estacion {
            este: Self::num(&r.este)?,
            norte: Self::num(&r.norte)?,
            cota: Self::num(&r.cota),
            altura_instrumento: Self::num(&e.altura_instrumento).unwrap_or(0.0),
        })
    }

    /// El azimut a la referencia: el escrito (en blanco, 0) o el de la
    /// estacion al punto conocido. `None` si no se sabe.
    pub fn azimut_de_referencia(e: &Estado, est: &Estacion) -> Option<f64> {
        let r = &e.radiacion;
        if r.por_punto {
            let p = e.punto(r.punto.trim())?;
            Some(radiacion::azimut(est.este, est.norte, p.este, p.norte))
        } else if r.azimut.trim().is_empty() {
            Some(0.0)
        } else {
            radiacion::angulo(&r.azimut, r.unidad)
        }
    }

    /// **Lo calculado** desde la estacion (`None` si no es desde la
    /// estacion o falta algo).
    pub fn medido(&self, e: &Estado) -> Option<Medido> {
        if !self.polar {
            return None;
        }
        let u = e.radiacion.unidad;
        let est = Self::estacion(e)?;
        let az = Self::azimut_de_referencia(e, &est)?;
        let lectura = match e.radiacion.lectura.trim() {
            "" => 0.0,
            t => radiacion::angulo(t, u)?,
        };
        let m = Medicion {
            angulo_horizontal: radiacion::angulo(&self.angulo, u)?,
            distancia: Self::num(&self.distancia)?,
            tipo: if self.inclinada {
                Distancia::Inclinada
            } else {
                Distancia::Horizontal
            },
            vertical: radiacion::angulo(&self.vertical, u),
            tipo_vertical: if self.cenital {
                Vertical::Cenital
            } else {
                Vertical::Elevacion
            },
            altura_instrumento: est.altura_instrumento,
            altura_prisma: Self::num(&e.altura_prisma).unwrap_or(0.0),
        };
        lev::polar_orientado(&est, az, lectura, &m)
    }

    /// **Los codigos a un clic**: los usados hace poco y los de las reglas
    /// (Android 0.257), filtrados por lo escrito si no es ya uno de ellos.
    pub fn codigos_sugeridos(&self, e: &Estado) -> Vec<String> {
        let escrito = lev::clave_de_codigo(&self.codigo);
        let mut vistos = std::collections::HashSet::new();
        let todos: Vec<String> = e
            .codigos_recientes(6)
            .into_iter()
            .chain(
                Tipo::TODOS
                    .iter()
                    .flat_map(|t| t.codigos().iter().map(|c| c.to_string())),
            )
            .filter(|c| vistos.insert(lev::clave_de_codigo(c)))
            .collect();
        let entero = escrito.is_empty() || todos.iter().any(|c| lev::clave_de_codigo(c) == escrito);
        todos
            .into_iter()
            .filter(|c| entero || lev::clave_de_codigo(c).starts_with(&escrito))
            .take(14)
            .collect()
    }

    /// Lo calculado en una linea: «N 5010.006  E 3010.006  Z 250.000».
    pub fn calculado(&self, e: &Estado) -> String {
        let d = e.decimales();
        match self.medido(e) {
            None => "N —  E —  Z —".to_string(),
            Some(m) => format!(
                "N {}  E {}  Z {}",
                cuentas::metros(m.norte, d),
                cuentas::metros(m.este, d),
                m.cota
                    .map(|z| cuentas::metros(z, d))
                    .unwrap_or_else(|| "—".into())
            ),
        }
    }

    /// **Guarda el punto** en `e`. `false` si no se pudo (falta una cifra o
    /// el nombre ya es de otro).
    pub fn guardar(&self, e: &mut Estado) -> bool {
        let (n, es, z) = if self.polar {
            let Some(m) = self.medido(e) else {
                return false;
            };
            let d = e.decimales();
            (
                cuentas::metros(m.norte, d),
                cuentas::metros(m.este, d),
                m.cota.map(|z| cuentas::metros(z, d)),
            )
        } else {
            (
                self.norte.clone(),
                self.este.clone(),
                Some(self.cota.clone()).filter(|c| !c.trim().is_empty()),
            )
        };
        e.guardar_tomado(
            &self.nombre,
            &n,
            &es,
            z.as_deref(),
            &self.codigo,
            self.de.as_deref(),
            self.id.as_deref(),
        )
        .is_some()
    }

    /// **«Guardar y otro»**: el nombre siguiente y lo medido en blanco; el
    /// codigo y las alturas se quedan.
    pub fn limpiar_para_otro(&mut self, e: &Estado) {
        self.nombre = e.nombre_siguiente();
        for t in [
            &mut self.norte,
            &mut self.este,
            &mut self.cota,
            &mut self.angulo,
            &mut self.distancia,
            &mut self.vertical,
        ] {
            t.clear();
        }
        self.de = None;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::avance::Avance;
    use crate::estado::pruebas::{PUNTOS, reloj};
    use crate::levantamiento::diferencia;

    #[test]
    fn guardar_y_otro_con_el_nombre_siguiente_y_el_codigo_de_antes() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "pc1", ahora);
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        assert!(!f.polar, "sin estacion, con coordenadas");
        assert_eq!(f.nombre, "L1");
        assert_eq!(
            f.campos(),
            [
                Campo::Nombre,
                Campo::Norte,
                Campo::Este,
                Campo::Cota,
                Campo::Codigo
            ]
        );
        f.norte = "1000.000".into();
        f.este = "2000.000".into();
        f.cota = "10.5".into();
        f.codigo = "BORDE".into();
        assert!(f.guardar(&mut e));
        f.limpiar_para_otro(&e);
        assert_eq!(
            (f.nombre.as_str(), f.codigo.as_str(), f.norte.as_str()),
            ("L2", "BORDE", "")
        );
        f.norte = "1000.000".into();
        assert!(!f.guardar(&mut e), "falta el este");
        f.este = "2010.000".into();
        assert!(f.guardar(&mut e));
        assert_eq!(e.avance.vivos().len(), 2);
        // Uno nuevo despues trae el codigo del ultimo.
        e.meter_punto();
        let g = Formulario::abrir(&e).unwrap();
        assert_eq!((g.nombre.as_str(), g.codigo.as_str()), ("L3", "BORDE"));
        // Editar uno trae lo suyo.
        e.editando = Some(Editando::Tomado("L1".into()));
        let h = Formulario::abrir(&e).unwrap();
        assert_eq!((h.cota.as_str(), h.es_nuevo()), ("10.5", false));
    }

    #[test]
    fn el_replanteo_de_un_punto_desde_la_estacion_y_lo_que_se_separo_del_diseno() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        // Elegido A1 (del diseño): «+ Punto» lo mete como su replanteo,
        // desde ST1 con REF a 0°.
        e.elegido = Some("A1".into());
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        assert!(f.polar);
        assert_eq!(f.de.as_deref(), Some("A1"));
        assert_eq!(f.campos()[1], Campo::EstacionEste);
        assert_eq!(f.campos()[7], Campo::AnguloHorizontal);
        // La estacion y la referencia, las del levantamiento.
        assert_eq!(f.texto(&e, Campo::EstacionNorte), "5000.000");
        assert!(e.radiacion.por_punto);
        assert_eq!(f.texto(&e, Campo::Referencia), "REF");
        // A1 esta a 45° de azimut y REF a 90°: 315° de angulo horizontal,
        // 14,15 m (algo mas que los 14,142 del diseño).
        f.angulo = "315".into();
        f.distancia = "14.15".into();
        f.vertical = "90".into();
        f.poner(&mut e, Campo::AlturaInstrumento, "1.5".into());
        f.poner(&mut e, Campo::AlturaPrisma, "1.5".into());
        assert!(
            f.calculado(&e).starts_with("N 5010.006"),
            "{}",
            f.calculado(&e)
        );
        assert!(f.guardar(&mut e));
        let t = e.avance.vivos()[0].clone();
        assert_eq!(t.de.as_deref(), Some("A1"));
        assert_eq!(t.cota.as_deref(), Some("250.000"));
        assert!(e.avance.hecho("A1"), "el punto del diseño queda hecho");
        assert_eq!(e.hechos(), 1);
        // Lo que se separo: ΔN +0.006, ΔE +0.006, ΔZ -1.250.
        let a1 = e.punto("A1").unwrap().clone();
        let r = e.replanteos_de(&a1);
        assert_eq!(r.len(), 1);
        let d = diferencia(&a1, &r[0]);
        assert_eq!(cuentas::con_signo(d.d_norte, 3), "+0.006");
        assert_eq!(cuentas::con_signo(d.d_este, 3), "+0.006");
        assert_eq!(cuentas::con_signo(d.d_cota.unwrap(), 3), "-1.250");
        // Las alturas se quedan para el siguiente.
        e.meter_punto();
        let g = Formulario::abrir(&e).unwrap();
        assert_eq!(g.texto(&e, Campo::AlturaInstrumento), "1.5");
        // Inclinada sin angulo vertical: no se puede.
        let mut x = g.clone();
        x.angulo = "10".into();
        x.distancia = "5".into();
        x.inclinada = true;
        assert!(x.medido(&e).is_none());
        assert!(!x.guardar(&mut e));
    }

    #[test]
    fn radiacion_desde_una_estacion_escrita_con_azimut_o_punto_y_en_gon() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "pc1", ahora);
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        assert!(!f.polar, "sin estacion, con coordenadas de partida");
        f.polar = true;
        assert!(f.medido(&e).is_none(), "falta la estacion");
        for (c, t) in [
            (Campo::EstacionEste, "1000"),
            (Campo::EstacionNorte, "1000"),
            (Campo::EstacionCota, "100"),
            (Campo::AlturaInstrumento, "1.5"),
            (Campo::AlturaPrisma, "1.5"),
            (Campo::Referencia, "45.0000"),
        ] {
            f.poner(&mut e, c, t.into());
        }
        f.angulo = "0".into();
        f.distancia = "100".into();
        f.inclinada = true;
        f.vertical = "90.0000".into();
        assert_eq!(f.calculado(&e), "N 1070.711  E 1070.711  Z 100.000");
        // En gon: el azimut 50 y el cenital 100.
        e.radiacion.unidad = Unidad::Centesimal;
        f.poner(&mut e, Campo::Referencia, "50".into());
        f.vertical = "100".into();
        assert_eq!(f.calculado(&e), "N 1070.711  E 1070.711  Z 100.000");
        assert!(f.guardar(&mut e));
        let t = e.avance.vivos()[0].clone();
        assert_eq!(
            (t.este.as_str(), t.norte.as_str()),
            ("1070.711", "1070.711")
        );
        // La referencia por un punto conocido (el recien tomado, a 45°)
        // leida a 30°: el punto leido a 75° va a azimut 90.
        e.radiacion.unidad = Unidad::Sexagesimal;
        e.radiacion.por_punto = true;
        f.limpiar_para_otro(&e);
        f.poner(&mut e, Campo::Referencia, t.nombre.clone());
        f.poner(&mut e, Campo::LecturaReferencia, "30".into());
        f.angulo = "75".into();
        f.distancia = "10".into();
        f.vertical = "90".into();
        assert_eq!(f.calculado(&e), "N 1000.000  E 1010.000  Z 100.000");
        f.poner(&mut e, Campo::Referencia, "NO-ESTA".into());
        assert!(f.medido(&e).is_none(), "un punto que no esta");
        // Lo que se queda para el siguiente.
        e.meter_punto();
        let g = Formulario::abrir(&e).unwrap();
        assert!(g.polar, "con la estacion escrita, desde la estacion");
        assert_eq!(g.texto(&e, Campo::EstacionEste), "1000");
    }

    #[test]
    fn los_codigos_sugeridos_con_los_de_las_reglas() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "pc1", ahora);
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        let todos = f.codigos_sugeridos(&e);
        assert!(todos.iter().any(|c| c == "TN") && todos.iter().any(|c| c == "BC"));
        f.codigo = "c".into();
        let v = f.codigos_sugeridos(&e);
        assert!(v.iter().all(|c| c.starts_with('C')), "{v:?}");
        assert!(v.iter().any(|c| c == "CA"));
        // Con un codigo entero escrito, todos (el puesto se ve elegido).
        f.codigo = "TN".into();
        assert_eq!(f.codigos_sugeridos(&e), todos);
    }
}
