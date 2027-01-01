//! **Los grupos de un solo uso y los archivados** (Windows 0.25.x con
//! Android 0.280–0.284, `pindesk_proyecto::grupos_de_tareas`): un grupo de
//! un solo uso se archiva solo cuando sus tareas estan hechas, o cuando se
//! queda vacio (tuvo tareas y se vacio, o lleva 24 h vacio; nunca el que se
//! mira en el tablero). Uno archivado vuelve solo si le llega algo
//! pendiente. Se guarda en `<datos>/grupos-de-tareas.json`, el mismo JSON
//! que Windows y el movil. Las claves que ve Swift son las del Mac
//! (`chat/mensaje`, [`super::tablero::clave`]).

use std::path::Path;

use pindesk_proyecto::grupos_de_tareas::{self as g, Estado, Uso};

use super::{tablero, ListaTareas};
use crate::{ErrorNucleo, Nucleo};

/// Lo que devuelve [`Nucleo::repasar_grupos`].
#[derive(Debug, Clone, uniffi::Record)]
pub struct RepasoDeGrupos {
    /// Las listas que se ven (sin las archivadas), en el mismo orden.
    pub visibles: Vec<ListaTareas>,
    /// Las archivadas («Archivados: N»).
    pub archivadas: Vec<ListaTareas>,
    /// Las que se acaban de archivar (claves del Mac): las del «Deshacer».
    pub recien_archivadas: Vec<String>,
    /// El nombre de la primera que se acaba de archivar, para el aviso.
    pub nombre_archivada: Option<String>,
    /// Si esa se archivo por quedarse vacia (`kanban-vacio-archivado`) y
    /// no por terminada (`kanban-terminado-archivado`).
    pub archivada_vacia: bool,
    /// El nombre de la primera que ha vuelto sola (`kanban-vuelto`).
    pub nombre_vuelta: Option<String>,
    /// Hay algo que archivar pero se espera el respiro tras un clic: se
    /// vuelve a repasar pasados [`respiro_de_grupos_ms`].
    pub espera: bool,
}

/// Lo que devuelve [`Nucleo::nuevo_grupo`]: la clave de la lista creada
/// (`chat/mensaje`) y su nombre limpio, o la clave Fluent de por que el
/// nombre no vale (`kanban-nombre-vacio`, `kanban-nombre-inbox`).
#[derive(Debug, Clone, uniffi::Record)]
pub struct GrupoNuevo {
    pub clave: Option<String>,
    pub nombre: String,
    pub fallo: Option<String>,
}

/// El respiro tras un clic antes de archivar (por si fue sin querer).
#[uniffi::export]
pub fn respiro_de_grupos_ms() -> u64 {
    g::RESPIRO_MS
}

/// La lista como la miran los grupos: con la clave de Android y las
/// subtareas bajo su tarea.
fn de_grupo(l: &ListaTareas) -> g::Lista {
    let mut tareas: Vec<g::Tarea> = Vec::new();
    for t in &l.tareas {
        if t.nivel > 0 {
            if let Some(p) = tareas.last_mut() {
                p.subtareas.push((t.crudo.clone(), t.hecha));
                continue;
            }
        }
        tareas.push(g::Tarea { crudo: t.crudo.clone(), hecha: t.hecha, subtareas: Vec::new() });
    }
    g::Lista {
        clave: g::clave_de_android(&l.chat, l.guardados, &l.mensaje),
        inbox: l.es_inbox,
        cuando: l.cuando,
        tareas,
    }
}

fn clave_de_android(chat: &str, guardados: bool, mensaje: &str) -> String {
    g::clave_de_android(chat, guardados, mensaje)
}

fn leer(raiz: &Path) -> Estado {
    std::fs::read_to_string(raiz.join(g::FICHERO)).map(|t| Estado::leer(&t)).unwrap_or_default()
}

fn guardar(raiz: &Path, e: &Estado) -> Result<(), ErrorNucleo> {
    pindesk_sistema::duradero::escribir(&raiz.join(g::FICHERO), e.escribir().as_bytes())
        .map_err(|e| ErrorNucleo::Disco { detalle: e.to_string() })
}

/// [`Nucleo::repasar_grupos`] sin el `Nucleo`, con `ahora` a mano.
fn repasar_en(
    raiz: &Path,
    listas: Vec<ListaTareas>,
    elegida: Option<String>,
    esperar: bool,
    ahora: i64,
) -> Result<RepasoDeGrupos, ErrorNucleo> {
    let leido = leer(raiz);
    let vistas: Vec<g::Lista> = listas.iter().map(de_grupo).collect();
    let elegida = elegida.and_then(|k| listas.iter().find(|l| tablero::clave(l) == k)).map(|l| de_grupo(l).clave);
    let r = g::repasar(&leido, &vistas, ahora, elegida.as_deref());
    let espera = esperar && !r.archivadas.is_empty();
    let mut estado = leido;
    let mut rep = RepasoDeGrupos {
        visibles: Vec::new(),
        archivadas: Vec::new(),
        recien_archivadas: Vec::new(),
        nombre_archivada: None,
        archivada_vacia: false,
        nombre_vuelta: None,
        espera,
    };
    if !espera {
        if r.cambio {
            estado = r.estado;
            guardar(raiz, &estado)?;
        }
        let de = |k: &String| listas.iter().zip(&vistas).find(|(_, v)| v.clave == *k);
        if let Some((l, v)) = r.archivadas.first().and_then(de) {
            rep.nombre_archivada = Some(l.titulo.clone());
            rep.archivada_vacia = v.tareas.is_empty();
        }
        rep.recien_archivadas = r.archivadas.iter().filter_map(de).map(|(l, _)| tablero::clave(l)).collect();
        rep.nombre_vuelta = r.vueltas.first().and_then(de).map(|(l, _)| l.titulo.clone());
    }
    for (l, v) in listas.into_iter().zip(&vistas) {
        if estado.archivada(&v.clave) {
            rep.archivadas.push(l);
        } else {
            rep.visibles.push(l);
        }
    }
    Ok(rep)
}

#[uniffi::export]
impl Nucleo {
    /// **Repasa los grupos** con las listas de ahora ([`Nucleo::tareas`]):
    /// archiva los de un solo uso terminados o vacios (nunca `elegida`, la
    /// clave del grupo que se mira en el tablero), devuelve los archivados
    /// a los que llego algo y separa lo que se ve de lo archivado. Con
    /// `esperar` (justo tras un clic que cambio las listas) no archiva aun:
    /// `espera` pide repasar otra vez tras el respiro.
    pub fn repasar_grupos(
        &self,
        listas: Vec<ListaTareas>,
        elegida: Option<String>,
        esperar: bool,
    ) -> Result<RepasoDeGrupos, ErrorNucleo> {
        repasar_en(self.ruta(), listas, elegida, esperar, crate::ahora_ms())
    }

    /// Si la lista es de un solo uso.
    pub fn grupo_de_un_uso(&self, chat: String, mensaje: String, guardados: bool) -> bool {
        leer(self.ruta()).uso(&clave_de_android(&chat, guardados, &mensaje)) == Uso::Uno
    }

    /// Pone la lista de un solo uso (`uno`) o de varios usos.
    pub fn grupo_poner_uso(&self, chat: String, mensaje: String, guardados: bool, uno: bool) -> Result<(), ErrorNucleo> {
        let e = leer(self.ruta());
        let uso = if uno { Uso::Uno } else { Uso::Varios };
        guardar(self.ruta(), &e.con_uso(&clave_de_android(&chat, guardados, &mensaje), uso))
    }

    /// «Archivar ahora».
    pub fn grupo_archivar(&self, lista: ListaTareas) -> Result<(), ErrorNucleo> {
        guardar(self.ruta(), &leer(self.ruta()).archivar(&de_grupo(&lista)))
    }

    /// **«＋ Nuevo grupo»** (Android 0.280, Windows `nuevo_grupo`): una
    /// lista vacia en «Mensajes guardados» (se ve en el chat y viaja), de
    /// un solo uso si `uno`.
    pub fn nuevo_grupo(&self, escrito: String, uno: bool) -> Result<GrupoNuevo, ErrorNucleo> {
        let nombre = match g::nombre(&escrito) {
            Ok(n) => n,
            Err(f) => {
                let fallo = match f {
                    g::Fallo::Vacio => "kanban-nombre-vacio",
                    g::Fallo::EsElInbox => "kanban-nombre-inbox",
                };
                return Ok(GrupoNuevo { clave: None, nombre: String::new(), fallo: Some(fallo.into()) });
            }
        };
        let chat = self.chat_guardados()?.id;
        let m = self.crear_miniapp(chat.clone(), pindesk_proyecto::mini::TAREAS.to_string(), nombre.clone(), String::new())?;
        if uno {
            self.grupo_poner_uso(chat.clone(), m.id.clone(), true, true)?;
        }
        Ok(GrupoNuevo { clave: Some(format!("{chat}/{}", m.id)), nombre, fallo: None })
    }

    /// «Recuperar» (o el «Deshacer» del aviso): vuelven al tablero tal cual.
    pub fn grupos_recuperar(&self, listas: Vec<ListaTareas>) -> Result<(), ErrorNucleo> {
        let mut e = leer(self.ruta());
        for l in &listas {
            e = e.recuperar(&de_grupo(l));
        }
        guardar(self.ruta(), &e)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tareas::Tarea;

    fn tarea(crudo: &str, hecha: bool) -> Tarea {
        Tarea {
            indice: 0,
            crudo: crudo.into(),
            texto: crudo.into(),
            hecha,
            recuerda: None,
            creada: None,
            dias: None,
            imagenes: Vec::new(),
            adjuntos: Vec::new(),
            prioridad: None,
            motivo_jev: None,
            nivel: 0,
            progreso: None,
            llama: false,
        }
    }

    fn lista(mensaje: &str, tareas: Vec<Tarea>) -> ListaTareas {
        ListaTareas {
            chat: "guardados".into(),
            nombre_chat: "Mensajes guardados".into(),
            guardados: true,
            mensaje: mensaje.into(),
            titulo: mensaje.to_uppercase(),
            cuando: 0,
            es_inbox: false,
            pendientes: 0,
            tareas,
            asignatura: None,
            uid: None,
        }
    }

    #[test]
    fn terminados_y_vacios_se_archivan_y_vuelven() {
        let dir = std::env::temp_dir().join(format!("pixpin-grupos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let un_uso = |m: &str| {
            let e = leer(&dir).con_uso(&clave_de_android("guardados", true, m), Uso::Uno);
            guardar(&dir, &e).unwrap();
        };
        un_uso("a");
        un_uso("b");
        let ahora = 10 * g::VACIO_MS;
        // «a» con algo pendiente, «b» con algo: no se va nada; «b» tuvo tareas.
        let r = repasar_en(&dir, vec![lista("a", vec![tarea("x", false)]), lista("b", vec![tarea("y", false)])], None, false, ahora).unwrap();
        assert_eq!(r.visibles.len(), 2);
        assert!(r.recien_archivadas.is_empty());
        // Tras un clic, «a» terminada espera el respiro.
        let r = repasar_en(&dir, vec![lista("a", vec![tarea("x", true)])], None, true, ahora).unwrap();
        assert!(r.espera);
        assert_eq!(r.visibles.len(), 1);
        // Ya sin respiro, se va; «b» vacia y elegida, no.
        let r = repasar_en(&dir, vec![lista("a", vec![tarea("x", true)]), lista("b", vec![])], Some("guardados/b".into()), false, ahora).unwrap();
        assert_eq!(r.recien_archivadas, ["guardados/a"]);
        assert_eq!(r.nombre_archivada.as_deref(), Some("A"));
        assert!(!r.archivada_vacia);
        assert_eq!(r.archivadas.len(), 1);
        assert_eq!(r.visibles.len(), 1);
        // Sin elegirla, «b» vacia se archiva con su aviso propio.
        let r = repasar_en(&dir, vec![lista("a", vec![tarea("x", true)]), lista("b", vec![])], None, false, ahora).unwrap();
        assert_eq!(r.recien_archivadas, ["guardados/b"]);
        assert!(r.archivada_vacia);
        assert_eq!(r.archivadas.len(), 2);
        // Le llega algo pendiente a «a»: vuelve sola.
        let r = repasar_en(&dir, vec![lista("a", vec![tarea("x", true), tarea("z", false)]), lista("b", vec![])], None, false, ahora).unwrap();
        assert_eq!(r.nombre_vuelta.as_deref(), Some("A"));
        assert_eq!(r.visibles.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nuevo_grupo_en_guardados() {
        let dir = std::env::temp_dir().join(format!("pixpin-grupo-nuevo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = Nucleo::abrir(dir.to_string_lossy().into(), "Mac de prueba".into()).unwrap();
        assert_eq!(n.nuevo_grupo("  ".into(), true).unwrap().fallo.as_deref(), Some("kanban-nombre-vacio"));
        assert_eq!(n.nuevo_grupo("inbox".into(), true).unwrap().fallo.as_deref(), Some("kanban-nombre-inbox"));
        let r = n.nuevo_grupo("Viaje".into(), true).unwrap();
        let clave = r.clave.unwrap();
        let listas = n.tareas(0).unwrap();
        let l = listas.iter().find(|l| tablero::clave(l) == clave).unwrap();
        assert_eq!(l.titulo, "Viaje");
        assert!(n.grupo_de_un_uso(l.chat.clone(), l.mensaje.clone(), l.guardados));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
