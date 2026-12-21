//! **La portada de las tarjetas, pura** (§9.4): `PortadasDeGaleria.kt` de
//! Android. De una propiedad ARCHIVOS (el primer archivo que se sepa pintar
//! o, si no se sabe ninguno, el primero), de la primera imagen del cuerpo, o
//! ninguna. Quien pinta busca despues el fichero del mensaje.

use crate::modelo::*;

/// De donde sale la portada de una fila: el uid de un mensaje del chat o un
/// enlace (que no se descarga).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrigenDePortada {
    Mensaje(String),
    Enlace(String),
}

/// El origen de la portada de `f` segun `portada`. Con una propiedad
/// ARCHIVOS se prefiere el primer mensaje que `se_pinta` sepa pintar.
pub fn origen(
    f: &Fila,
    portada: &Portada,
    base: &Base,
    se_pinta: &dyn Fn(&str) -> bool,
) -> Option<OrigenDePortada> {
    match portada {
        Portada::Ninguna => None,
        Portada::PrimeraImagen => f
            .cuerpo
            .iter()
            .filter_map(|b| match &b.clase {
                ClaseBloque::Medio {
                    msg,
                    modo: ModoMedio::Imagen | ModoMedio::Plano,
                    ..
                } => Some((&b.orden, &b.id, msg)),
                _ => None,
            })
            .min_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.0.cmp(&b.1.0)))
            .map(|(_, _, msg)| OrigenDePortada::Mensaje(msg.clone())),
        Portada::Prop(p) => {
            let p = base
                .propiedad(p)
                .filter(|p| p.tipo == TipoProp::Archivos && p.borrada.is_none())?;
            let Some(Valor::Archivos(lista)) = f.valores.get(&p.id) else {
                return None;
            };
            let con_vista = lista
                .iter()
                .find(|r| matches!(r, RefArchivo::Mensaje(uid) if se_pinta(uid)));
            match con_vista.or(lista.first())? {
                RefArchivo::Mensaje(uid) => Some(OrigenDePortada::Mensaje(uid.clone())),
                RefArchivo::Enlace(url) => Some(OrigenDePortada::Enlace(url.clone())),
            }
        }
    }
}

/// Las propiedades ARCHIVOS que pueden dar portada (para el selector).
pub fn propiedades_de_portada(base: &Base) -> Vec<&Propiedad> {
    base.vivas()
        .into_iter()
        .filter(|p| p.tipo == TipoProp::Archivos)
        .collect()
}
