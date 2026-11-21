//! **Meter un punto tomado en campo**, sin la ventana (Android 0.238,
//! `MeterPunto.kt`): con sus coordenadas, o **como lo da la estacion**
//! (angulo horizontal desde el punto atras, distancia horizontal o
//! inclinada con su angulo vertical, alturas de instrumento y de prisma),
//! con lo calculado a la vista. El nombre sale solo (el siguiente libre), el
//! codigo es el del ultimo tomado, y **«Guardar y otro»** deja el formulario
//! listo para el siguiente.
//!
//! En el PC los angulos van en un campo cada uno (`123 45 06`, `123°45'06"`
//! o decimal), que se recorre con Tab; el movil los parte en tres.

use crate::cuentas;
use crate::estado::{Editando, Estado};
use crate::levantamiento::{self as lev, Distancia, Medicion, Medido, Vertical};
use crate::puntos;

/// Cada campo del formulario, en el orden del Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Campo {
    Nombre,
    Norte,
    Este,
    Cota,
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
                polar: e.estacion().is_some(),
                cenital: true,
                ..Default::default()
            },
        })
    }

    pub fn es_nuevo(&self) -> bool {
        self.id.is_none()
    }

    /// Los campos que se ven, en el orden del Tab.
    pub fn campos(&self, hay_estacion: bool) -> Vec<Campo> {
        let mut v = vec![Campo::Nombre];
        if self.polar && hay_estacion {
            v.extend([
                Campo::AnguloHorizontal,
                Campo::Distancia,
                Campo::Vertical,
                Campo::AlturaInstrumento,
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

    /// **Lo calculado** desde la estacion (`None` si no es desde la
    /// estacion o falta algo).
    pub fn medido(&self, e: &Estado) -> Option<Medido> {
        if !self.polar {
            return None;
        }
        let est = e.estacion()?;
        let m = Medicion {
            angulo_horizontal: lev::angulo(&self.angulo)?,
            distancia: Self::num(&self.distancia)?,
            tipo: if self.inclinada {
                Distancia::Inclinada
            } else {
                Distancia::Horizontal
            },
            vertical: lev::angulo(&self.vertical),
            tipo_vertical: if self.cenital {
                Vertical::Cenital
            } else {
                Vertical::Elevacion
            },
            altura_instrumento: Self::num(&e.altura_instrumento).unwrap_or(0.0),
            altura_prisma: Self::num(&e.altura_prisma).unwrap_or(0.0),
        };
        lev::polar(est, e.atras(), &m)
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
        let (n, es, z) = if self.polar && e.estacion().is_some() {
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
            f.campos(false),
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
        assert_eq!(f.campos(true)[1], Campo::AnguloHorizontal);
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
}
