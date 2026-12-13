//! **Aparatos del grupo: quitar los que ya no se usan** (Windows 0.25.18 y
//! 0.25.20, Android 0.284; `pindesk_sincro::quitar_aparatos`). Cuando se vio
//! cada uno desde este Mac, quitar uno (con su baja, que viaja en cada
//! saludo para que los demas tambien lo olviden), los que llevan 30 dias sin
//! verse y las conexiones viejas duplicadas (una app reinstalada que se
//! volvio a emparejar).

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::disco::Disco;
use pindesk_sincro::quitar_aparatos as qa;

use crate::{ErrorNucleo, Nucleo};

/// Un aparato del grupo (no este) en «Aparatos del grupo».
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AparatoDelGrupo {
    pub id: String,
    pub nombre: String,
    /// "movil", "tableta", "pc" o vacio si no se sabe.
    pub tipo: String,
    /// Cuando se vio por ultima vez desde aqui (ms UTC); 0 si nunca.
    pub visto_ms: i64,
    /// Dias enteros desde que se vio; -1 si nunca.
    pub dias: i32,
    /// Una conexion vieja de un aparato que se volvio a emparejar.
    pub duplicado: bool,
    /// Lleva [`qa::DIAS_SIN_USO`] dias o mas sin verse.
    pub sin_uso: bool,
}

#[uniffi::export]
impl Nucleo {
    /// **Los aparatos del grupo**, los nunca vistos y los mas viejos primero.
    pub fn aparatos_del_grupo(&self) -> Result<Vec<AparatoDelGrupo>, ErrorNucleo> {
        let disco = DiscoPc::nuevo(self.ruta());
        let i = disco.identidad()?;
        let fichas = qa::fichas(&i, |id| disco.visto_por_ultima_vez(id));
        let duplicados = qa::duplicados(&fichas, Some(&i.yo));
        let ahora = crate::ahora_ms();
        let sin_uso: Vec<String> = qa::sin_uso(&fichas, ahora, qa::DIAS_SIN_USO)
            .into_iter()
            .map(|f| f.aparato.id)
            .collect();
        Ok(fichas
            .iter()
            .map(|f| AparatoDelGrupo {
                id: f.aparato.id.clone(),
                nombre: f.aparato.nombre.clone(),
                tipo: f.aparato.tipo.clone().unwrap_or_default(),
                visto_ms: f.visto.max(0),
                dias: f.dias(ahora),
                duplicado: duplicados.contains(&f.aparato.id),
                sin_uso: sin_uso.contains(&f.aparato.id),
            })
            .collect())
    }

    /// Los dias sin verse a partir de los que un aparato «no se usa».
    pub fn dias_sin_uso(&self) -> i32 {
        qa::DIAS_SIN_USO
    }

    /// **Quita del grupo** `ids` (nunca este Mac). Devuelve cuantos se
    /// quitaron.
    pub fn quitar_del_grupo(&self, ids: Vec<String>) -> Result<u32, ErrorNucleo> {
        let disco = DiscoPc::nuevo(self.ruta());
        Ok(disco.quitar_del_grupo(&ids, crate::ahora_ms())?.len() as u32)
    }
}
