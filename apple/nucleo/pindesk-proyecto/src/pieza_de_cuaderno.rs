//! **Que hace cada pieza de un cuaderno** (21-nov-2026), sin pintar nada.
//!
//! El dueno: «al pulsar un documento dentro de un cuaderno no se abre el
//! documento: se abre el cuaderno dentro del chat». La ventana del cuaderno
//! mandaba al chat todo lo que no fuera un lienzo o una foto; y como lo de
//! dentro de un cuaderno **no sale suelto en el hilo** (lo representa la
//! tarjeta del cuaderno), el chat se iba a esa tarjeta. Un PDF, un plano o
//! un Word nunca llegaban a su visor.
//!
//! Aqui se decide, para cada pieza:
//!
//! - **Como se abre** ([`apertura`]): un subcuaderno en su ventana, una
//!   grabacion para estudiarla, un lienzo o una pagina en el lienzo, una foto
//!   en su lienzo, una nota en el editor de notas y un archivo **en su visor**
//!   (el PDF en el lector, el plano en el de planos...), lo mismo que al
//!   tocar su burbuja en el chat o abrirlo desde la lista de archivos. Solo
//!   lo que no tiene otro sitio (una mini-app que vive en el chat) va al chat.
//! - **Como se ve** ([`cara`]): un lienzo con su miniatura, un archivo con el
//!   logo de su formato (la hoja con su letra) y lo demas con su icono.
//! - **Que se puede traer** con «Añadir» ([`para_traer`]): lo del chat que
//!   aun no esta en este cuaderno y los cuadernos que caben dentro.
//! - **Todos los cuadernos de todos los chats** ([`cuadernos_de`]), para la
//!   funcion «Cuadernos».
//! - **Las caras de su tarjeta** ([`primeras_caras`]) y **su nombre nuevo**
//!   ([`nombre_nuevo`]), escrito en su sitio tras «Cambiar nombre».

use crate::carpeta_de_paginas::{self as carpetas, Carpeta};
use crate::cuaderno::{Clase, Mensaje};

/// **Adonde va una pieza al pulsarla.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Apertura {
    /// Una clase o reunion grabada metida en el cuaderno: estudiarla.
    Clase,
    /// Un cuaderno dentro de este: su ventana.
    Subcuaderno,
    /// Una lista de tareas: la ventana de Tareas, en esa lista.
    Tareas,
    /// Un proyecto adjunto (con su `id`): ese chat.
    OtroChat(String),
    /// Un lienzo, o una pagina de un PDF (tenga o no dibujo): el lienzo.
    Lienzo,
    /// Una foto: su lienzo, con la foto de fondo.
    Foto,
    /// Una nota escrita: el editor de notas.
    Nota,
    /// Un archivo (PDF, plano, Word, Excel, audio, video, ZIP...), una tabla
    /// o un croquis: **su visor**, el mismo que desde el chat.
    Visor,
    /// Lo que solo vive en el chat (una mini-app sin ventana propia): el chat.
    EnElChat,
}

fn lleno(s: Option<&str>) -> bool {
    s.is_some_and(|s| !s.trim().is_empty())
}

/// **Como se abre la pieza `m`** de un cuaderno.
pub fn apertura(m: &Mensaje) -> Apertura {
    // La grabacion antes que el cuaderno: tambien es una carpeta.
    if carpetas::es_grabacion(m) {
        return Apertura::Clase;
    }
    if carpetas::es_carpeta(m) {
        return Apertura::Subcuaderno;
    }
    let con_ruta = lleno(m.ruta.as_deref());
    let con_dibujo = lleno(m.referencia.as_deref());
    match &m.clase {
        Some(Clase::MiniApp) => match m.miniapp.as_deref() {
            Some(crate::mini::TAREAS) => Apertura::Tareas,
            Some(crate::tabla::MINIAPP) => Apertura::Visor,
            _ => Apertura::EnElChat,
        },
        Some(Clase::Proyecto) => match m.referencia.as_deref().map(str::trim) {
            Some(id) if !id.is_empty() => Apertura::OtroChat(id.to_string()),
            _ => Apertura::EnElChat,
        },
        Some(Clase::Dibujo) if con_dibujo => Apertura::Lienzo,
        // Una pagina de un PDF: con su dibujo, o sin el todavia (se estrena
        // al abrirla, como en el movil); nunca en el lector, que no deja
        // dibujar encima.
        Some(Clase::Pagina) if con_dibujo || (m.pagina.is_some() && !con_ruta) => Apertura::Lienzo,
        // Un video es un archivo aunque llegue como imagen.
        _ if crate::cuaderno::es_video(m) && con_ruta => Apertura::Visor,
        Some(Clase::Imagen) if con_ruta || con_dibujo => Apertura::Foto,
        Some(Clase::Nota) | None if m.miniapp.is_none() && !con_ruta => Apertura::Nota,
        Some(Clase::Otra(c)) if c == "TABLA" || c == "CROQUIS" => Apertura::Visor,
        _ if con_ruta => Apertura::Visor,
        _ => Apertura::EnElChat,
    }
}

/// **Lo que ensena una pieza a su izquierda** (en la lista) o arriba (en la
/// tarjeta).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cara {
    /// Su miniatura: lo dibujado en un lienzo, la foto, la pagina.
    Miniatura,
    /// El logo de su formato, por este nombre de fichero (`plano.dwg`).
    Logo(String),
    /// Su icono (un subcuaderno, una nota, un lienzo aun en blanco).
    Icono,
}

/// El nombre de fichero de una pieza, si lleva extension: el suyo y, en
/// blanco, el de su ruta (como el movil, `m.nombre.ifBlank { m.ruta }`).
pub fn nombre_de_fichero(m: &Mensaje) -> Option<String> {
    let nombre = if m.nombre.trim().is_empty() {
        m.ruta.clone().unwrap_or_default()
    } else {
        m.nombre.clone()
    };
    let hoja = nombre.rsplit(['/', '\\']).next().unwrap_or_default();
    let ext = hoja.rsplit_once('.').map(|(base, ext)| (base, ext.trim()));
    match ext {
        Some((base, ext)) if !base.is_empty() && !ext.is_empty() && ext.len() <= 10 => Some(nombre),
        _ => None,
    }
}

/// **Como se ve la pieza `m`**; `con_miniatura` dice si se pudo leer lo
/// que lleva dibujado (un lienzo, una foto, una pagina). Un lienzo ensena
/// su miniatura; un archivo, **el logo de su formato** (nunca lo de dentro:
/// la «R» de Revit y no el plano que guarda); lo demas, su icono.
pub fn cara(m: &Mensaje, con_miniatura: bool) -> Cara {
    if carpetas::es_carpeta(m) {
        return Cara::Icono;
    }
    if con_miniatura {
        return Cara::Miniatura;
    }
    let es_fichero = matches!(m.clase, Some(Clase::Archivo | Clase::Voz))
        || crate::cuaderno::es_video(m)
        || (m.clase == Some(Clase::Imagen) && lleno(m.ruta.as_deref()));
    match nombre_de_fichero(m) {
        Some(n) if es_fichero => Cara::Logo(n),
        _ => Cara::Icono,
    }
}

/// **Las caras de las primeras piezas de un cuaderno** (21-nov-2026, el
/// dueno: «arriba salen unos paneles blancos como iconos de archivo
/// genericos; mejor que salgan los logos: si es un PDF, el logo del PDF;
/// JPG, etc., es mas intuitivo»). Las `n` primeras que siguen en el chat,
/// en el orden del cuaderno, por su posicion en `mensajes` y con su cara
/// sin miniatura: quien pinta pone la miniatura donde la tenga (un lienzo,
/// una foto) y, si no, el logo de su formato. Vacio si no es un cuaderno.
pub fn primeras_caras(carpeta: &Mensaje, mensajes: &[Mensaje], n: usize) -> Vec<(usize, Cara)> {
    let Some(doc) = Carpeta::de_mensaje(carpeta) else {
        return Vec::new();
    };
    doc.vivas(mensajes)
        .into_iter()
        .take(n)
        .map(|(i, _)| (i, cara(&mensajes[i], false)))
        .collect()
}

/// **El nombre nuevo de un cuaderno** escrito en su sitio (21-nov-2026, el
/// dueno: «para editar el nombre, clic derecho, "Cambiar nombre", lo edito
/// ahi mismo y le doy Enter»): en una linea, sin espacios a los lados y a
/// [`carpetas::TOPE_TITULO`] letras como mucho. `None` si queda vacio o es
/// el mismo de antes: no hay nada que guardar.
pub fn nombre_nuevo(antes: &str, escrito: &str) -> Option<String> {
    let limpio: String = escrito
        .replace(['\n', '\r'], " ")
        .trim()
        .chars()
        .take(carpetas::TOPE_TITULO)
        .collect();
    let limpio = limpio.trim().to_string();
    (!limpio.is_empty() && limpio != antes.trim()).then_some(limpio)
}

/// **Lo que «Añadir» puede traer a un cuaderno** (su `id` es `carpeta`) de su
/// chat (`mensajes`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParaTraer {
    /// Lo del chat que aun no esta en el cuaderno (sin cuadernos), lo mas
    /// nuevo primero, por su posicion en `mensajes`.
    pub del_chat: Vec<usize>,
    /// Los cuadernos que caben dentro (no el mismo, ni uno de los suyos de
    /// fuera: no se hacen circulos), lo mas nuevo primero.
    pub cuadernos: Vec<usize>,
}

/// **Que se puede traer al cuaderno `carpeta`**, como mucho `tope` de cada.
/// Lo de una grabacion se trae como adjunto: entonces no van cuadernos.
pub fn para_traer(carpeta: &str, mensajes: &[Mensaje], tope: usize) -> ParaTraer {
    let Some(c) = mensajes.iter().find(|m| m.id == carpeta) else {
        return ParaTraer::default();
    };
    let Some(doc) = Carpeta::de_mensaje(c) else {
        return ParaTraer::default();
    };
    let mut orden: Vec<usize> = (0..mensajes.len()).collect();
    orden.sort_by_key(|&i| std::cmp::Reverse((mensajes[i].cuando, i)));
    let mut t = ParaTraer::default();
    for i in orden {
        let m = &mensajes[i];
        if doc.contiene(&m.id) || !carpetas::puede_ir_en(m, c, mensajes) {
            continue;
        }
        if carpetas::es_carpeta(m) {
            if t.cuadernos.len() < tope {
                t.cuadernos.push(i);
            }
        } else if t.del_chat.len() < tope && m.responde_a.is_none() {
            t.del_chat.push(i);
        }
    }
    t
}

/// **Un cuaderno de un chat**, para la lista de todos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeUnChat {
    /// El chat (`proyecto`) y la posicion del cuaderno en sus mensajes.
    pub proyecto: String,
    pub indice: usize,
    /// Lo que lleva (lo que aun esta en el chat).
    pub piezas: usize,
    pub cuando: i64,
    pub grabacion: bool,
}

/// **Los cuadernos de un chat que no cuelgan de otro** (los de dentro se
/// abren desde el suyo), lo mas nuevo primero.
pub fn cuadernos_de(proyecto: &str, mensajes: &[Mensaje]) -> Vec<DeUnChat> {
    let escondidos = carpetas::escondidos_del_chat(mensajes);
    let mut v: Vec<DeUnChat> = carpetas::carpetas_de(mensajes)
        .into_iter()
        .filter(|&i| !escondidos.contains(&mensajes[i].id))
        .filter_map(|i| {
            let c = Carpeta::de_mensaje(&mensajes[i])?;
            Some(DeUnChat {
                proyecto: proyecto.to_string(),
                indice: i,
                piezas: c.vivas(mensajes).len(),
                cuando: mensajes[i].cuando,
                grabacion: c.es_grabacion(),
            })
        })
        .collect();
    v.sort_by_key(|d| std::cmp::Reverse(d.cuando));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mensaje(id: &str, clase: Clase, nombre: &str) -> Mensaje {
        Mensaje {
            id: id.into(),
            cuando: 1,
            clase: Some(clase),
            nombre: nombre.into(),
            ..Default::default()
        }
    }

    fn con_ruta(mut m: Mensaje, ruta: &str) -> Mensaje {
        m.ruta = Some(ruta.into());
        m
    }

    fn cuaderno(id: &str, nombre: &str, dentro: &[&str]) -> Mensaje {
        let mut c = Carpeta::default();
        for id in dentro {
            c.anadir(id, "");
        }
        let mut m = mensaje(id, Clase::MiniApp, nombre);
        m.miniapp = Some(carpetas::MINIAPP.into());
        m.texto = c.escribir();
        m
    }

    #[test]
    fn un_documento_del_cuaderno_se_abre_en_su_visor_y_no_en_el_chat() {
        // El fallo del dueno: un PDF, un plano, un Word dentro de un
        // cuaderno iban al chat (que ensenaba el cuaderno).
        for nombre in ["planta.pdf", "plano.dwg", "memoria.docx", "obra.rvt"] {
            let m = con_ruta(
                mensaje("a", Clase::Archivo, nombre),
                &format!("adj/{nombre}"),
            );
            assert_eq!(apertura(&m), Apertura::Visor, "{nombre}");
        }
        // Un audio y un video, tambien a lo suyo.
        let voz = con_ruta(mensaje("v", Clase::Voz, "nota.m4a"), "adj/nota.m4a");
        assert_eq!(apertura(&voz), Apertura::Visor);
        let video = con_ruta(mensaje("w", Clase::Imagen, "obra.mp4"), "adj/obra.mp4");
        assert_eq!(apertura(&video), Apertura::Visor);
        // Caso negativo: un archivo que aun no ha llegado (sin ruta) no
        // tiene visor; va al chat, que dice que falta.
        assert_eq!(
            apertura(&mensaje("b", Clase::Archivo, "x.pdf")),
            Apertura::EnElChat
        );
    }

    #[test]
    fn un_cuaderno_dentro_abre_su_cuaderno_y_una_grabacion_su_clase() {
        let sub = cuaderno("s", "Planos", &[]);
        assert_eq!(apertura(&sub), Apertura::Subcuaderno);
        let mut g = sub.clone();
        g.texto = Carpeta::grabacion("voz", 1000).escribir();
        assert_eq!(apertura(&g), Apertura::Clase);
    }

    #[test]
    fn lienzos_paginas_fotos_y_notas_van_a_su_editor() {
        let mut lienzo = mensaje("l", Clase::Dibujo, "Lienzo");
        lienzo.referencia = Some("dib-1".into());
        assert_eq!(apertura(&lienzo), Apertura::Lienzo);
        // Una pagina de un PDF sin dibujo todavia: al lienzo, a estrenarlo.
        let mut pagina = mensaje("p", Clase::Pagina, "");
        pagina.pagina = Some(3);
        assert_eq!(apertura(&pagina), Apertura::Lienzo);
        let foto = con_ruta(mensaje("f", Clase::Imagen, "f.jpg"), "adj/f.jpg");
        assert_eq!(apertura(&foto), Apertura::Foto);
        let mut nota = mensaje("n", Clase::Nota, "");
        nota.texto = "Comprar tornillos".into();
        assert_eq!(apertura(&nota), Apertura::Nota);
        // Un `.md` adjunto es un archivo: su visor (el editor de notas lo
        // abre desde alli).
        let md = con_ruta(mensaje("m", Clase::Nota, "a.md"), "adj/a.md");
        assert_eq!(apertura(&md), Apertura::Visor);
        // Caso negativo: un lienzo sin dibujo apuntado no tiene que abrir.
        assert_eq!(
            apertura(&mensaje("l2", Clase::Dibujo, "")),
            Apertura::EnElChat
        );
    }

    #[test]
    fn tareas_tablas_y_otro_chat_a_su_ventana() {
        let mut t = mensaje("t", Clase::MiniApp, "");
        t.miniapp = Some(crate::mini::TAREAS.into());
        assert_eq!(apertura(&t), Apertura::Tareas);
        t.miniapp = Some(crate::tabla::MINIAPP.into());
        assert_eq!(apertura(&t), Apertura::Visor);
        t.miniapp = Some("gastos".into());
        assert_eq!(apertura(&t), Apertura::EnElChat);
        let mut p = mensaje("p", Clase::Proyecto, "Obra");
        p.referencia = Some("obra-1".into());
        assert_eq!(apertura(&p), Apertura::OtroChat("obra-1".into()));
    }

    #[test]
    fn un_lienzo_ensena_su_miniatura_y_un_archivo_el_logo_de_su_formato() {
        let mut lienzo = mensaje("l", Clase::Dibujo, "Lienzo");
        lienzo.referencia = Some("dib".into());
        assert_eq!(cara(&lienzo, true), Cara::Miniatura);
        // Aun en blanco (sin miniatura), su icono.
        assert_eq!(cara(&lienzo, false), Cara::Icono);
        let rvt = con_ruta(mensaje("r", Clase::Archivo, "obra.rvt"), "adj/obra.rvt");
        assert_eq!(cara(&rvt, false), Cara::Logo("obra.rvt".into()));
        // Sin nombre, el de su ruta.
        let sin_nombre = con_ruta(mensaje("x", Clase::Archivo, " "), "adj/plano.dwg");
        assert_eq!(cara(&sin_nombre, false), Cara::Logo("adj/plano.dwg".into()));
        // Un subcuaderno, siempre su icono; una nota, tambien.
        assert_eq!(cara(&cuaderno("c", "Obra", &[]), true), Cara::Icono);
        assert_eq!(cara(&mensaje("n", Clase::Nota, ""), false), Cara::Icono);
        // Caso negativo: un archivo sin extension no tiene logo que ensenar.
        let raro = con_ruta(mensaje("z", Clase::Archivo, "LEEME"), "adj/LEEME");
        assert_eq!(cara(&raro, false), Cara::Icono);
        assert_eq!(
            nombre_de_fichero(&mensaje("y", Clase::Archivo, ".git")),
            None
        );
    }

    #[test]
    fn la_tarjeta_ensena_el_logo_de_las_primeras_piezas() {
        let ms = vec![
            cuaderno("obra", "Obra", &["pdf", "borrada", "foto", "dwg", "nota"]),
            con_ruta(
                mensaje("pdf", Clase::Archivo, "planta.pdf"),
                "adj/planta.pdf",
            ),
            con_ruta(mensaje("foto", Clase::Imagen, "f.jpg"), "adj/f.jpg"),
            con_ruta(mensaje("dwg", Clase::Archivo, "plano.dwg"), "adj/plano.dwg"),
            mensaje("nota", Clase::Nota, ""),
        ];
        let caras = primeras_caras(&ms[0], &ms, 3);
        // En el orden del cuaderno, sin la que ya no esta en el chat.
        assert_eq!(
            caras,
            vec![
                (1, Cara::Logo("planta.pdf".into())),
                (2, Cara::Logo("f.jpg".into())),
                (3, Cara::Logo("plano.dwg".into())),
            ]
        );
        assert_eq!(
            primeras_caras(&ms[0], &ms, 9).last(),
            Some(&(4, Cara::Icono))
        );
        // Caso negativo: lo que no es un cuaderno no tiene caras.
        assert!(primeras_caras(&ms[1], &ms, 3).is_empty());
    }

    #[test]
    fn el_nombre_nuevo_se_limpia_y_no_guarda_lo_mismo() {
        assert_eq!(
            nombre_nuevo("Cuaderno", "  Clases\nde fisica "),
            Some("Clases de fisica".into())
        );
        let largo = "a".repeat(200);
        assert_eq!(
            nombre_nuevo("x", &largo).map(|n| n.chars().count()),
            Some(carpetas::TOPE_TITULO)
        );
        // Casos negativos: vacio o el mismo, nada que guardar.
        assert_eq!(nombre_nuevo("Obra", "   "), None);
        assert_eq!(nombre_nuevo("Obra", " Obra "), None);
    }

    #[test]
    fn anadir_trae_lo_que_no_esta_y_los_cuadernos_que_caben() {
        let mut ms = vec![
            cuaderno("obra", "Obra", &["pdf", "planos"]),
            cuaderno("planos", "Planos", &[]),
            cuaderno("otro", "Otro", &[]),
            mensaje("pdf", Clase::Archivo, "a.pdf"),
            mensaje("foto", Clase::Imagen, "f.jpg"),
            mensaje("nota", Clase::Nota, ""),
        ];
        ms[4].cuando = 5;
        ms[5].cuando = 3;
        let t = para_traer("planos", &ms, 10);
        // Lo del chat, lo mas nuevo primero; el PDF tambien (puede estar en
        // dos cuadernos).
        assert_eq!(t.del_chat, vec![4, 5, 3]);
        // «Otro» cabe; «Obra» no: «Planos» cuelga de ella (seria un circulo).
        assert_eq!(t.cuadernos, vec![2]);
        let t = para_traer("obra", &ms, 1);
        assert_eq!(t.del_chat, vec![4], "el tope");
        assert_eq!(t.cuadernos, vec![2], "«Planos» ya esta dentro");
        // Caso negativo: un cuaderno que no esta no trae nada.
        assert_eq!(para_traer("nada", &ms, 10), ParaTraer::default());
    }

    #[test]
    fn la_lista_de_todos_lleva_los_de_fuera_con_lo_que_tienen() {
        let mut ms = vec![
            cuaderno("obra", "Obra", &["planos", "pdf"]),
            cuaderno("planos", "Planos", &[]),
            cuaderno("viaje", "Viaje", &[]),
            mensaje("pdf", Clase::Archivo, "a.pdf"),
        ];
        ms[2].cuando = 9;
        let v = cuadernos_de("p1", &ms);
        assert_eq!(v.len(), 2, "«Planos» se abre desde «Obra»");
        assert_eq!((v[0].indice, v[0].piezas), (2, 0));
        assert_eq!((v[1].indice, v[1].piezas), (0, 2));
        assert!(v.iter().all(|d| d.proyecto == "p1" && !d.grabacion));
        // Caso negativo: un chat sin cuadernos no da ninguno.
        assert!(cuadernos_de("p2", &ms[3..]).is_empty());
    }
}
