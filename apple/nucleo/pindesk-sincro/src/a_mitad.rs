//! **Lo que el usuario hace mientras se sincroniza no se pisa.**
//!
//! Entre mirar un chat (su inventario) y aplicarle lo del otro pasa un rato:
//! el de la red y el de los demas chats. Lo que se tocara en ese hueco se
//! perdia, porque lo que llega se calculo con lo de antes. Aqui se compara lo
//! que hay con lo que se vio; si cambio, se juntan los dos, y la vuelta
//! siguiente lleva lo junto al otro lado. No cambia nada en el cable.
//!
//! No esta en Android 0.288.0: lo encontro la prueba de tres aparatos
//! (`diario_de_verdad::tres_aparatos`).

use std::collections::HashMap;
use std::io;

use crate::base::Mapa;
use crate::canonico::Json;
use crate::disco::Disco;
use crate::fusion::{self, Criterio, Cuenta};
use crate::kotlin;
use crate::mensajes::Apunte;

/// Codigo unico → resumen de cada mensaje, como se vio.
pub type Visto = HashMap<String, String>;

pub fn visto<'a>(apuntes: impl IntoIterator<Item = &'a Apunte>) -> Visto {
    apuntes
        .into_iter()
        .map(|a| (a.sena.clone(), a.resumen.clone()))
        .collect()
}

/// `llegan`, con lo de aqui dentro si se toco despues de verlo.
pub fn sin_pisar<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    llegan: &[String],
    visto: &Visto,
    acordado: Option<&Mapa>,
) -> io::Result<Vec<String>> {
    if llegan.is_empty() {
        return Ok(Vec::new());
    }
    let mios: HashMap<String, Json> = d.mensajes_por_clave(chat)?.into_iter().collect();
    let objeto = |r: &str| d.objeto(r).and_then(|t| Json::analizar(&t).ok());
    let junto = |t: &String| -> Option<String> {
        let suyo = kotlin::mensaje_de_texto(t)?;
        let clave = kotlin::unico(&suyo);
        let mio = mios.get(&clave)?;
        let ahora = kotlin::resumen_de(mio);
        let lo_vi = visto.get(&clave);
        if lo_vi == Some(&ahora) || ahora == kotlin::resumen_de(&suyo) {
            return None;
        }
        let base = lo_vi
            .and_then(|r| objeto(r))
            .or_else(|| objeto(acordado?.obtener(&clave)?));
        let criterio = Criterio {
            mio_mas_nuevo: true,
            desfase: 0,
        };
        fusion::json(
            base.as_ref(),
            Some(mio),
            Some(&suyo),
            &criterio,
            &mut Cuenta::default(),
        )
        .map(|j| j.a_texto())
    };
    Ok(llegan
        .iter()
        .map(|t| junto(t).unwrap_or_else(|| t.clone()))
        .collect())
}
