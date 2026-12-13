//! **Chats archivados entre el PC y el movil** (Android 0.286,
//! `ArchivadosEnLaSincroTest`; `docs/archivar-chats.md` §4 del movil).
//!
//! Un chat archivado es, para la sincronizacion, como «Enviados»: solo de
//! ese aparato. Se prueba en los dos sentidos —archivado en el movil,
//! archivado en el PC—, dirija quien dirija, y con un aparato «de hoy» que
//! no lee `archivados` del catalogo y los pide igual: nadie borra, nadie
//! re-envia, nada resucita, la vuelta no se corta por ese chat y al
//! desarchivar llega lo escrito mientras tanto, sin duplicados.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pindesk_proyecto::almacen::{self, Ficha, Indice};
use pindesk_proyecto::chats_archivados::{self, Archivador};
use pindesk_proyecto::cuaderno::{self, Cuaderno, Mensaje, Sello};
use pindesk_proyecto::vista::{self, DiscoPc};
use pindesk_sincro::archivados;
use pindesk_sincro::canonico::Json;
use pindesk_sincro::disco::Disco;
use pindesk_sincro::disco_android::DiscoAndroid;
use pindesk_sincro::disco_android::prueba::{Reloj, conectado, crear_grupo, presentar};
use pindesk_sincro::kotlin;
use pindesk_sincro::protocolo::{Hecho, Resultado};
use serde_json::json;

struct Par {
    dir: PathBuf,
    pc: DiscoPc,
    movil: DiscoAndroid,
    reloj: Reloj,
}

impl Drop for Par {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn montar(etiqueta: &str) -> Par {
    let dir = std::env::temp_dir().join(format!(
        "pixpin-archivar-movil-{etiqueta}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let pc = DiscoPc::nuevo(&dir.join("PixPin Max"));
    let movil = DiscoAndroid::nuevo(dir.join("movil/files"), "movil");
    presentar(&pc, "id-pc", "Portátil");
    presentar(&movil, "id-movil", "Teléfono");
    let p = Par {
        dir,
        pc,
        movil,
        reloj: Reloj::nuevo(),
    };
    crear_grupo(&p.movil, "ABCDE23456", p.reloj.ahora());
    conectado(&p.pc, &p.movil, true, Some("ABCDE23456"), &p.reloj, |_| {}).unwrap();
    p
}

impl Par {
    fn raiz(&self) -> PathBuf {
        self.pc.raiz()
    }

    /// Una vuelta entera sin preguntar. `de_hoy`: quien dirige no lee
    /// `archivados` del catalogo (un aparato sin actualizar).
    fn vuelta<A: Disco + Sync, B: Disco + Sync>(
        &self,
        desde: &A,
        hacia: &B,
        de_hoy: bool,
    ) -> Resultado<Vec<String>> {
        let mut hecho = Hecho::default();
        conectado(desde, hacia, false, None, &self.reloj, |s| {
            s.ignorar_archivados_del_otro = de_hoy;
            pindesk_sincro::vuelta::una(
                s,
                None,
                &mut hecho,
                "",
                &|| self.reloj.ahora(),
                &mut |_| {},
            )
            .map(|v| v.avisos)
        })?
    }

    fn proyecto_pc(&self, nombre: &str) -> Ficha {
        let f = Ficha::nueva(nombre, self.reloj.tic(), &self.aparato_pc());
        let mut i = Indice::leer(&self.raiz());
        i.proyectos.push(f.clone());
        i.guardar(&self.raiz()).unwrap();
        f
    }

    fn aparato_pc(&self) -> String {
        pindesk_proyecto::codigos::de_aparato("id-pc")
    }

    fn nota_pc(&self, ficha: &Ficha, texto: &str) {
        let carpeta = almacen::carpeta(&self.raiz(), &ficha.id);
        let numero = Cuaderno::leer_de(&carpeta)
            .map(|c| c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0))
            .unwrap_or(0)
            + 1;
        let m = Mensaje::nota(
            texto,
            &Sello {
                cuando: self.reloj.tic(),
                numero,
                aparato: self.aparato_pc(),
                proyecto: ficha.id.clone(),
            },
        );
        cuaderno::anadir(&carpeta, &m).unwrap();
    }

    fn textos_pc(&self, ficha_id: &str) -> Vec<String> {
        Cuaderno::leer_de(&almacen::carpeta(&self.raiz(), ficha_id))
            .map(|c| c.mensajes.into_iter().map(|m| m.texto).collect())
            .unwrap_or_default()
    }

    fn nota_movil(&self, id: &str, texto: &str, chat: &str) {
        self.movil
            .anadir_mensaje(&Json::de_valor(&json!({
                "id": id, "cuando": self.reloj.tic(), "clase": "NOTA", "texto": texto,
                "proyecto": chat, "numero": 90, "letra": "a",
            })))
            .unwrap();
    }

    fn textos_movil(&self, chat: &str) -> Vec<String> {
        self.movil
            .leer_mensajes()
            .iter()
            .filter(|m| kotlin::chat_de(m) == chat)
            .map(|m| kotlin::cadena(m, "texto").unwrap_or_default().to_string())
            .collect()
    }

    fn chat_de(&self, f: &Ficha) -> String {
        vista::chat_de_ficha(&self.raiz(), &f.id).unwrap_or_else(|| f.id.clone())
    }
}

fn sin_repetidos(v: &[String]) -> bool {
    v.iter().collect::<BTreeSet<_>>().len() == v.len()
}

#[test]
fn archivado_en_el_movil_el_pc_lo_conserva_no_lo_pide_y_al_desarchivar_llega_lo_nuevo() {
    let p = montar("en-movil");
    let obra = p.proyecto_pc("Obra");
    p.nota_pc(&obra, "antes de archivar");
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    let chat = p.chat_de(&obra);
    assert_eq!(p.textos_movil(&chat), ["antes de archivar"]);

    archivados::archivar_en_android(&p.movil, &chat, p.reloj.tic()).unwrap();
    assert!(p.textos_movil(&chat).is_empty(), "fuera de guardados.jsonl");

    // El PC dirige: lo conserva entero, sin lapidas ni avisos.
    let avisos = p.vuelta(&p.pc, &p.movil, false).unwrap();
    assert!(avisos.is_empty(), "{avisos:?}");
    assert_eq!(p.textos_pc(&obra.id), ["antes de archivar"]);
    assert!(!p.pc.lapidas().iter().any(|l| l.chat == chat));
    assert!(p.textos_movil(&chat).is_empty(), "no resucita en el movil");

    // El PC escribe en el mientras esta archivado: se queda aqui, y la
    // vuelta (tambien la de un PC sin actualizar, que lo pide igual y recibe
    // `NO_VIAJA`) no se corta por ese chat: los demas siguen viajando.
    p.nota_pc(&obra, "escrito con el archivado");
    let otra = p.proyecto_pc("Otra");
    p.nota_pc(&otra, "de otro chat");
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    p.vuelta(&p.pc, &p.movil, true)
        .expect("un PC de hoy no corta la vuelta");
    assert!(p.textos_movil(&chat).is_empty());
    assert_eq!(p.textos_movil(&p.chat_de(&otra)), ["de otro chat"]);

    // El movil dirige: tampoco lo pide ni lo borra aqui.
    p.vuelta(&p.movil, &p.pc, false).unwrap();
    assert!(p.textos_movil(&chat).is_empty());
    assert_eq!(p.textos_pc(&obra.id).len(), 2);
    assert!(archivados::ids(&p.movil.raiz()).contains(&chat));

    // Al desarchivar en el movil, llega lo escrito mientras tanto.
    archivados::desarchivar_en_android(&p.movil, &chat).unwrap();
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    let t = p.textos_movil(&chat);
    assert!(t.contains(&"escrito con el archivado".to_string()), "{t:?}");
    assert!(sin_repetidos(&t), "{t:?}");
    assert_eq!(p.textos_pc(&obra.id).len(), 2, "y en el PC, sin duplicados");
}

#[test]
fn archivado_en_el_pc_el_movil_lo_conserva_y_al_desarchivar_vuelve_y_llega_lo_suyo() {
    let p = montar("en-pc");
    let obra = p.proyecto_pc("Obra");
    p.nota_pc(&obra, "del pc");
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    let chat = p.chat_de(&obra);
    assert_eq!(p.textos_movil(&chat), ["del pc"]);

    let r = Archivador::nuevo(&p.raiz())
        .archivar(std::slice::from_ref(&obra.id), p.reloj.tic())
        .unwrap();
    assert_eq!(r.hechos, vec![obra.id.clone()]);
    assert!(Indice::leer(&p.raiz()).buscar(&obra.id).is_none());

    // El catalogo del PC lo dice archivado y no lo ofrece.
    conectado(&p.movil, &p.pc, false, None, &p.reloj, |s| {
        let cat = s.catalogo().unwrap();
        assert!(!cat.iter().any(|c| c.id == chat));
        assert!(s.archivados_del_otro().contains(&chat));
    })
    .unwrap();

    // Dirija quien dirija, el movil lo conserva entero y sin lapida.
    p.vuelta(&p.movil, &p.pc, false).unwrap();
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    assert_eq!(p.textos_movil(&chat), ["del pc"]);
    assert!(!p.movil.lapidas().iter().any(|l| l.chat == chat));
    assert_eq!(
        chats_archivados::cuantos(&p.raiz()),
        1,
        "sigue archivado aqui"
    );

    // Un movil sin actualizar, con algo nuevo en ese chat, lo pide igual:
    // recibe lo congelado y `NO_VIAJA` al querer mandarlo; no se corta.
    p.nota_movil("m-nueva", "escrito en el movil", &chat);
    p.vuelta(&p.movil, &p.pc, true)
        .expect("un movil de hoy no corta la vuelta");
    assert!(
        Indice::leer(&p.raiz()).buscar(&obra.id).is_none(),
        "no resucita aqui"
    );
    assert_eq!(chats_archivados::cuantos(&p.raiz()), 1);
    assert_eq!(p.textos_movil(&chat), ["del pc", "escrito en el movil"]);

    // Lo que lo cambiaria, pedido a mano, se rechaza sin tocar nada.
    let e = conectado(&p.movil, &p.pc, false, None, &p.reloj, |s| {
        s.borrar_alla(&chat).unwrap_err()
    })
    .unwrap();
    assert!(e.archivado_alli(), "{e}");
    assert_eq!(chats_archivados::cuantos(&p.raiz()), 1);

    // Desarchivar: vuelve igual y llega lo del movil, sin duplicados.
    Archivador::nuevo(&p.raiz())
        .desarchivar(std::slice::from_ref(&obra.id))
        .unwrap();
    assert_eq!(p.textos_pc(&obra.id), ["del pc"]);
    p.vuelta(&p.pc, &p.movil, false).unwrap();
    let t = p.textos_pc(&obra.id);
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t.contains(&"escrito en el movil".to_string()));
    assert!(sin_repetidos(&p.textos_movil(&chat)));
}
