//! **El lector de PDF propio, con lo de Windows** (Android `f5ab4412`,
//! `PdfRapido`): `pindesk_pdf_rapido` (portable, sobre
//! `librerias/lector-pdf`) con la regla de Windows para proyectar el fichero
//! (solo en un disco del equipo, [`crate::vistazo::se_puede_proyectar`]), la
//! copia en claro de un PDF con contrasena abierto en PinDesk
//! (`pindesk_conclave::archivos::legible`) y lo que sale en los tipos de este
//! crate (`Marcador`, `PaginaDeTexto`).
//!
//! Todo da `None` si no se puede, y quien llama sigue por lo de siempre
//! (`texto`, `vistazo`, `con_anotaciones`, Windows).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};

pub use pindesk_pdf_rapido::{
    ABIERTOS, Acierto, Documento, Geometria, Hoja, MAX_ACIERTOS, Renglon, SUELTA, cerrar_todos,
    desactivar, dibujo, disponible, hilos_del_equipo, hilos_para, manda_la_rapida, ocr,
};

use crate::con_anotaciones::Marcador;
use crate::texto::PaginaDeTexto;

fn preparar() {
    static UNA: Once = Once::new();
    UNA.call_once(|| pindesk_pdf_rapido::proyectar_si(crate::vistazo::se_puede_proyectar));
}

/// La ruta que se lee de verdad: con contrasena y abierto, su copia en claro.
fn legible(ruta: &Path) -> PathBuf {
    pindesk_conclave::archivos::legible(ruta)
}

/// **El documento de `ruta`** abierto con el lector propio (o el que ya
/// estaba), o `None`.
pub fn abierto(ruta: &Path) -> Option<Arc<Documento>> {
    preparar();
    pindesk_pdf_rapido::abierto(&legible(ruta))
}

/// **Suelta** lo abierto de `ruta` (y de su copia en claro): antes de
/// escribir encima, que en Windows un fichero proyectado no se sustituye.
pub fn soltar(ruta: &Path) {
    pindesk_pdf_rapido::soltar(ruta);
    pindesk_pdf_rapido::soltar(&legible(ruta));
}

/// **Cuantas hojas** tiene, sin abrir ninguna (`None`: que las cuente
/// Windows).
pub fn paginas(ruta: &Path) -> Option<usize> {
    preparar();
    pindesk_pdf_rapido::paginas(&legible(ruta))
}

/// **Las medidas de todas las hojas** en DIP, como `PdfPage.Size`, sin abrir
/// ninguna. Uno cifrado sin su contrasena no: que lo diga Windows.
pub fn medidas(ruta: &Path) -> Option<Vec<(f32, f32)>> {
    abierto(ruta).filter(|d| !d.necesita_clave())?.medidas_dip()
}

/// **Los marcadores del indice** del PDF (los que van a una hoja, tambien
/// por un destino con nombre), como mucho `tope`.
pub fn marcadores(ruta: &Path, tope: usize) -> Option<Vec<Marcador>> {
    preparar();
    Some(
        pindesk_pdf_rapido::marcadores(&legible(ruta), tope)?
            .into_iter()
            .map(|m| Marcador {
                titulo: m.titulo,
                pagina: m.pagina,
                alto: m.alto,
            })
            .collect(),
    )
}

/// **El texto de las primeras `hasta` hojas** (orden de lectura, palabras
/// partidas unidas). `None` si no se puede o esta cifrado.
pub fn textos(ruta: &Path, hasta: usize) -> Option<Vec<String>> {
    preparar();
    pindesk_pdf_rapido::textos(&legible(ruta), hasta)
}

/// **La hoja `i` como [`PaginaDeTexto`]**: el texto de sus renglones con la
/// caja de cada letra (la de su palabra repartida a partes iguales). `None`
/// si no se lee (y entonces, `texto`). Uno con solo contrasena de
/// propietario si se lee (Android `4bb94442`).
pub fn pagina_de_texto(d: &Documento, i: usize) -> Option<PaginaDeTexto> {
    if !d.se_lee() {
        return None;
    }
    let (texto, cajas) = d.hoja(i)?.letras();
    Some(PaginaDeTexto { texto, cajas })
}

/// La carpeta de los indices de busqueda en los datos `raiz` (en `cache`,
/// que no se sincroniza). `None` para un PDF con contrasena: su texto no se
/// guarda en el disco en claro.
pub fn carpeta_de_indices(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    (!pindesk_conclave::archivos::tiene_clave(ruta) && !pindesk_conclave::archivos::esta(ruta))
        .then(|| raiz.join("cache").join("pdf-indices"))
}
