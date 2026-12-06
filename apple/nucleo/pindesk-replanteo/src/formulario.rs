//! **Añadir un punto** al levantamiento, sin la ventana (Android
//! `MeterPunto.kt`; 29-nov-2026, el dueño: «al añadir un punto, solo el
//! nombre, el este, el norte, la cota y la categoria»): cinco campos, en el
//! orden del Tab. El nombre sale solo (el siguiente libre), la categoria
//! (el codigo) es la del ultimo tomado y **«Guardar y otro»** deja el
//! formulario listo para el siguiente.
//!
//! Lo que da la estacion total no se mete aqui a mano: se importa su
//! archivo (`crate::estacion_total`), que ya trae las radiaciones hechas.

use crate::estado::{Editando, Estado};
use crate::levantamiento as lev;
use crate::puntos;
use crate::reglas::Tipo;

/// Cada campo del formulario, en el orden del Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Campo {
    Nombre,
    Este,
    Norte,
    Cota,
    /// La categoria (el codigo del punto).
    Codigo,
}

impl Campo {
    /// Todos, en el orden en que se ven.
    pub const TODOS: [Campo; 5] = [
        Campo::Nombre,
        Campo::Este,
        Campo::Norte,
        Campo::Cota,
        Campo::Codigo,
    ];
}

/// **Por que no se puede guardar**: el campo que esta mal, para marcarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falta {
    /// Sin nombre.
    Nombre,
    /// El nombre ya es de otro punto.
    NombreUsado,
    /// Sin este, o no es un numero.
    Este,
    /// Sin norte, o no es un numero.
    Norte,
    /// Una cota escrita que no es un numero (en blanco vale: sin cota).
    Cota,
}

impl Falta {
    /// El campo que hay que corregir.
    pub fn campo(self) -> Campo {
        match self {
            Falta::Nombre | Falta::NombreUsado => Campo::Nombre,
            Falta::Este => Campo::Este,
            Falta::Norte => Campo::Norte,
            Falta::Cota => Campo::Cota,
        }
    }
}

/// Lo escrito en el formulario.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Formulario {
    /// El codigo del tomado que se edita (`None`: uno nuevo).
    pub id: Option<String>,
    pub nombre: String,
    pub este: String,
    pub norte: String,
    pub cota: String,
    pub codigo: String,
    /// El punto del diseño del que es el replanteo, si ya lo era (al
    /// editar se conserva; uno nuevo no lo es).
    pub de: Option<String>,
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
                este: t.este,
                norte: t.norte,
                cota: t.cota.unwrap_or_default(),
                codigo: t.codigo,
                de: t.de,
            },
            None => Formulario {
                nombre: e.nombre_siguiente(),
                codigo: e
                    .avance
                    .vivos()
                    .last()
                    .map(|t| t.codigo.clone())
                    .unwrap_or_default(),
                ..Default::default()
            },
        })
    }

    pub fn es_nuevo(&self) -> bool {
        self.id.is_none()
    }

    /// Los campos, en el orden del Tab.
    pub fn campos(&self) -> [Campo; 5] {
        Campo::TODOS
    }

    pub fn texto(&self, c: Campo) -> &str {
        match c {
            Campo::Nombre => &self.nombre,
            Campo::Este => &self.este,
            Campo::Norte => &self.norte,
            Campo::Cota => &self.cota,
            Campo::Codigo => &self.codigo,
        }
    }

    pub fn poner(&mut self, c: Campo, t: String) {
        match c {
            Campo::Nombre => self.nombre = t,
            Campo::Este => self.este = t,
            Campo::Norte => self.norte = t,
            Campo::Cota => self.cota = t,
            Campo::Codigo => self.codigo = t,
        }
    }

    fn es_numero(t: &str) -> bool {
        puntos::numero(t, true).is_some()
    }

    /// **Lo que falta para guardar** (`None`: se puede), en el orden de los
    /// campos: el nombre (vacio o de otro punto), el este, el norte y la
    /// cota (en blanco vale).
    pub fn revisar(&self, e: &Estado) -> Option<Falta> {
        let nombre = self.nombre.trim();
        if nombre.is_empty() {
            return Some(Falta::Nombre);
        }
        let propio = self
            .id
            .as_deref()
            .and_then(|i| e.avance.tomados.get(i))
            .map(|t| t.nombre.as_str());
        if propio != Some(nombre) && e.puntos().iter().any(|p| p.nombre == nombre) {
            return Some(Falta::NombreUsado);
        }
        if !Self::es_numero(&self.este) {
            return Some(Falta::Este);
        }
        if !Self::es_numero(&self.norte) {
            return Some(Falta::Norte);
        }
        if !self.cota.trim().is_empty() && !Self::es_numero(&self.cota) {
            return Some(Falta::Cota);
        }
        None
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

    /// **Guarda el punto** en `e`. Si no se puede, lo que falta
    /// ([`Formulario::revisar`]).
    pub fn guardar(&self, e: &mut Estado) -> Result<(), Falta> {
        if let Some(f) = self.revisar(e) {
            return Err(f);
        }
        let cota = Some(self.cota.as_str()).filter(|c| !c.trim().is_empty());
        e.guardar_tomado(
            &self.nombre,
            &self.norte,
            &self.este,
            cota,
            &self.codigo,
            self.de.as_deref(),
            self.id.as_deref(),
        )
        .map(|_| ())
        .ok_or(Falta::NombreUsado)
    }

    /// **«Guardar y otro»**: el nombre siguiente y las coordenadas en
    /// blanco; la categoria se queda.
    pub fn limpiar_para_otro(&mut self, e: &Estado) {
        self.nombre = e.nombre_siguiente();
        self.este.clear();
        self.norte.clear();
        self.cota.clear();
        self.de = None;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::avance::Avance;
    use crate::estado::pruebas::{PUNTOS, reloj};

    #[test]
    fn guardar_y_otro_con_el_nombre_siguiente_y_el_codigo_de_antes() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(crate::nuevo::texto(), Avance::default(), "pc1", ahora);
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        assert_eq!(f.nombre, "L1");
        // Solo los cinco campos de Android, en este orden.
        assert_eq!(
            f.campos(),
            [
                Campo::Nombre,
                Campo::Este,
                Campo::Norte,
                Campo::Cota,
                Campo::Codigo
            ]
        );
        f.poner(Campo::Este, "2000.000".into());
        f.poner(Campo::Norte, "1000.000".into());
        f.poner(Campo::Cota, "10.5".into());
        f.poner(Campo::Codigo, "BORDE".into());
        assert_eq!(f.guardar(&mut e), Ok(()));
        let t = e.avance.vivos()[0].clone();
        assert_eq!(
            (t.este.as_str(), t.norte.as_str(), t.cota.as_deref()),
            ("2000.000", "1000.000", Some("10.5"))
        );
        f.limpiar_para_otro(&e);
        assert_eq!(
            (f.nombre.as_str(), f.codigo.as_str(), f.este.as_str()),
            ("L2", "BORDE", "")
        );
        f.norte = "1000.000".into();
        assert_eq!(f.guardar(&mut e), Err(Falta::Este), "falta el este");
        f.este = "2010.000".into();
        assert_eq!(f.guardar(&mut e), Ok(()), "sin cota tambien vale");
        assert_eq!(e.avance.vivos().len(), 2);
        assert_eq!(e.avance.vivos()[1].cota, None);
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
    fn revisar_dice_que_campo_esta_mal() {
        let (_, ahora) = reloj();
        let mut e = Estado::nuevo(PUNTOS.into(), Avance::default(), "pc1", ahora);
        // Con un punto del diseño elegido, el nuevo NO es su replanteo
        // (solo nombre, E, N, cota y categoria).
        e.elegido = Some("A1".into());
        e.meter_punto();
        let mut f = Formulario::abrir(&e).unwrap();
        assert_eq!(f.de, None);
        f.nombre = "  ".into();
        assert_eq!(f.revisar(&e), Some(Falta::Nombre));
        f.nombre = "A1".into();
        assert_eq!(f.revisar(&e), Some(Falta::NombreUsado));
        assert_eq!(Falta::NombreUsado.campo(), Campo::Nombre);
        f.nombre = "P9".into();
        assert_eq!(f.revisar(&e), Some(Falta::Este));
        f.este = "abc".into();
        assert_eq!(f.revisar(&e), Some(Falta::Este), "no es un numero");
        f.este = "3010,5".into();
        assert_eq!(f.revisar(&e), Some(Falta::Norte), "la coma decimal vale");
        f.norte = "5010.25".into();
        f.cota = "x".into();
        assert_eq!(f.revisar(&e), Some(Falta::Cota));
        assert_eq!(Falta::Cota.campo(), Campo::Cota);
        f.cota.clear();
        assert_eq!(f.revisar(&e), None);
        assert_eq!(f.guardar(&mut e), Ok(()));
        assert!(!e.avance.hecho("A1"), "el del diseño no queda hecho");
        // Editarlo y dejarle su nombre no choca consigo mismo.
        e.editando = Some(Editando::Tomado("P9".into()));
        let g = Formulario::abrir(&e).unwrap();
        assert_eq!(g.revisar(&e), None);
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
