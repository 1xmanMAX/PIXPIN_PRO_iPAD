//! **La barra inferior de la lista de chats** (Android 0.284, Windows
//! df6c7cf2): Chats, dos huecos que elige el usuario, Sincronizar y Ajustes.
//! Aqui, lo que puede ir en un hueco y los dos huecos guardados en este
//! aparato (`barra_hueco1` y `barra_hueco2` de `estado.toml`, como Windows).
//! La logica es de `pindesk_store::barra_inferior`; se pinta en Swift.

use pindesk_store::barra_inferior::{Acceso, Huecos};
use pindesk_store::estado;

use crate::{ErrorNucleo, Nucleo};

/// Lo que puede ir en un hueco.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AccesoDeLaBarra {
    /// El de Android (`tareas`, `asistente`…): el que se guarda.
    pub id: String,
    /// La clave del texto corto de la barra y la del nombre entero.
    pub corta: String,
    pub nombre: String,
    /// La funcion del catalogo de la que depende.
    pub catalogo: String,
    /// La de «Funciones que uso» que lo oculta, si la hay.
    pub funcion: Option<String>,
}

/// **Los que se ofrecen**, en su orden. Sin el navegador: el de aqui solo lo
/// abre el asistente.
#[uniffi::export]
pub fn accesos_de_la_barra() -> Vec<AccesoDeLaBarra> {
    Acceso::TODOS
        .into_iter()
        .filter(|a| *a != Acceso::Navegador)
        .map(|a| AccesoDeLaBarra {
            id: a.id().into(),
            corta: a.clave_corta().into(),
            nombre: a.clave_nombre(),
            catalogo: a.del_catalogo().into(),
            funcion: a.del_usuario().map(|f| f.id().to_string()),
        })
        .collect()
}

fn ids(h: &Huecos) -> Vec<String> {
    let (a, b) = h.a_texto();
    vec![a, b]
}

#[uniffi::export]
impl Nucleo {
    /// Los dos huecos, por su id («» vacio).
    pub fn huecos_de_la_barra(&self) -> Vec<String> {
        ids(&estado::cargar(&self.ubicacion()).huecos_de_la_barra())
    }

    /// **Pone `acceso` («» lo vacia) en el hueco `cual`** (0 o 1) y lo
    /// guarda; si ya estaba en el otro, se cambian de sitio. Devuelve como
    /// quedan.
    pub fn poner_hueco_de_la_barra(&self, cual: u32, acceso: String) -> Result<Vec<String>, ErrorNucleo> {
        let u = self.ubicacion();
        let mut e = estado::cargar(&u);
        let h = e.huecos_de_la_barra().con(cual as usize, Acceso::de_id(&acceso));
        e.poner_huecos_de_la_barra(&h);
        estado::guardar(&u, &e)?;
        Ok(ids(&h))
    }

    /// «Como de fabrica»: Asistente y Tareas.
    pub fn barra_como_de_fabrica(&self) -> Result<Vec<String>, ErrorNucleo> {
        let u = self.ubicacion();
        let mut e = estado::cargar(&u);
        let h = Huecos::default();
        e.poner_huecos_de_la_barra(&h);
        estado::guardar(&u, &e)?;
        Ok(ids(&h))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mesa_los_huecos_de_la_barra_se_guardan_y_vuelven() {
        let d = std::env::temp_dir().join(format!("barra-inferior-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let n = Nucleo::abrir(d.display().to_string(), "iPhone".into()).unwrap();
        assert_eq!(n.huecos_de_la_barra(), ["asistente", "tareas"]);
        assert_eq!(n.poner_hueco_de_la_barra(0, "canciones".into()).unwrap(), ["canciones", "tareas"]);
        // El que ya esta en el otro: se cambian de sitio.
        assert_eq!(n.poner_hueco_de_la_barra(0, "tareas".into()).unwrap(), ["tareas", "canciones"]);
        assert_eq!(n.poner_hueco_de_la_barra(1, String::new()).unwrap(), ["tareas", ""]);
        assert_eq!(n.huecos_de_la_barra(), ["tareas", ""]);
        assert_eq!(n.barra_como_de_fabrica().unwrap(), ["asistente", "tareas"]);
        let a = accesos_de_la_barra();
        assert_eq!(a[0].id, "asistente");
        assert!(a.iter().all(|x| x.id != "navegador"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
