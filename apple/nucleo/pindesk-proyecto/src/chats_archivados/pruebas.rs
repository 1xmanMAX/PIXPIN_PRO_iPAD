//! Las pruebas de archivar en el PC (`ChatsArchivadosTest` de Android): el
//! contenedor, fuera de la lista, desarchivar byte a byte, los que no se
//! archivan, fallos a mitad y anadir mas.

use std::collections::BTreeMap;

use super::*;
use crate::cuaderno::{self, Mensaje, Sello};

fn montar(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pindesk-archivar-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un proyecto con dos notas, una foto y un lienzo.
fn proyecto(raiz: &Path, nombre: &str) -> Ficha {
    let f = Ficha::nueva(nombre, 1_000, "PC1");
    let mut i = Indice::leer(raiz);
    i.proyectos.push(f.clone());
    i.guardar(raiz).unwrap();
    let carpeta = almacen::carpeta(raiz, &f.id);
    for (n, t) in [(1, "primera nota"), (2, "tarea: comprar cemento")] {
        let m = Mensaje::nota(
            t,
            &Sello {
                cuando: 2_000 + n,
                numero: n,
                aparato: "PC1".into(),
                proyecto: f.id.clone(),
            },
        );
        cuaderno::anadir(&carpeta, &m).unwrap();
    }
    std::fs::create_dir_all(carpeta.join("adjuntos")).unwrap();
    std::fs::write(carpeta.join("adjuntos/foto.jpg"), [0xFFu8, 0xD8, 1, 2, 3]).unwrap();
    std::fs::create_dir_all(carpeta.join("lienzos")).unwrap();
    std::fs::write(
        carpeta.join("lienzos/d1.excalidraw"),
        "{\"elements\":[]}".repeat(200),
    )
    .unwrap();
    f
}

/// Todo lo de la carpeta del proyecto, byte a byte.
fn foto_de(raiz: &Path, id: &str) -> BTreeMap<String, Vec<u8>> {
    let mut v = Vec::new();
    ficheros(raiz, &almacen::carpeta(raiz, id), &mut v).unwrap();
    v.into_iter()
        .map(|(r, p)| (r, std::fs::read(p).unwrap()))
        .collect()
}

#[test]
fn archivar_comprime_saca_de_la_lista_y_del_disco_y_desarchivar_lo_devuelve_byte_a_byte() {
    let raiz = montar("ida-vuelta");
    let obra = proyecto(&raiz, "Obra");
    let otro = proyecto(&raiz, "Otro");
    let antes = foto_de(&raiz, &obra.id);
    let ficha_antes = Indice::leer(&raiz).buscar(&obra.id).cloned().unwrap();
    let r = Archivador::nuevo(&raiz)
        .archivar(std::slice::from_ref(&obra.id), 5_000)
        .unwrap();
    assert_eq!(r.hechos, vec![obra.id.clone()]);
    // Fuera de la lista y del disco: solo queda lo comprimido.
    assert!(Indice::leer(&raiz).buscar(&obra.id).is_none());
    assert!(
        Indice::leer(&raiz).buscar(&otro.id).is_some(),
        "los demas, igual"
    );
    assert!(
        !almacen::carpeta(&raiz, &obra.id).exists(),
        "su carpeta se fue"
    );
    assert!(arc::contenedor(&raiz).is_file());
    // Nada que liste lo ve: ni la sincronizacion.
    let d = DiscoPc::nuevo(&raiz);
    assert!(!d.chats().unwrap().iter().any(|c| c.nombre == "Obra"));
    // En «Archivados», con sus mensajes en solo lectura.
    let l = lista(&raiz);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].chat.nombre, "Obra");
    assert_eq!(l[0].chat.mensajes, 2);
    assert_eq!(l[0].id(), obra.id);
    assert_eq!(cuantos(&raiz), 1);
    let ms = mensajes(&raiz, &l[0].chat.id);
    assert_eq!(
        ms.iter().map(|m| m.texto.as_str()).collect::<Vec<_>>(),
        ["primera nota", "tarea: comprar cemento"]
    );
    // Desarchivar: todo vuelve tal cual.
    let r = Archivador::nuevo(&raiz)
        .desarchivar(std::slice::from_ref(&obra.id))
        .unwrap();
    assert_eq!(r.hechos, vec![obra.id.clone()]);
    assert_eq!(foto_de(&raiz, &obra.id), antes);
    assert_eq!(Indice::leer(&raiz).buscar(&obra.id), Some(&ficha_antes));
    assert!(
        !arc::contenedor(&raiz).exists(),
        "sin archivados, sin contenedor"
    );
    assert!(arc::leer_operacion(&raiz).is_none());
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn archivar_mas_los_anade_al_mismo_contenedor_y_se_desarchiva_uno_solo() {
    let raiz = montar("anadir");
    let a = proyecto(&raiz, "A");
    let b = proyecto(&raiz, "B");
    let fa = foto_de(&raiz, &a.id);
    Archivador::nuevo(&raiz)
        .archivar(std::slice::from_ref(&a.id), 10)
        .unwrap();
    Archivador::nuevo(&raiz)
        .archivar(std::slice::from_ref(&b.id), 20)
        .unwrap();
    assert_eq!(cuantos(&raiz), 2);
    assert_eq!(lista(&raiz)[0].chat.nombre, "B", "lo ultimo, arriba");
    Archivador::nuevo(&raiz)
        .desarchivar(std::slice::from_ref(&a.id))
        .unwrap();
    assert_eq!(foto_de(&raiz, &a.id), fa);
    assert_eq!(cuantos(&raiz), 1);
    assert!(Indice::leer(&raiz).buscar(&b.id).is_none());
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn la_general_el_asistente_enviados_y_una_carpeta_propia_no_se_archivan() {
    let raiz = montar("no");
    let g = almacen::asegurar_guardados(&raiz, 1, "PC1").unwrap();
    let asis = almacen::asegurar_asistente(&raiz, 1, "PC1").unwrap();
    let mut fuera = proyecto(&raiz, "Fuera");
    fuera.ubicacion = Some("D:/obras".into());
    let mut i = Indice::leer(&raiz);
    i.proyectos.retain(|f| f.id != fuera.id);
    i.proyectos.push(fuera.clone());
    i.guardar(&raiz).unwrap();
    let r = Archivador::nuevo(&raiz)
        .archivar(
            &[
                g.id.clone(),
                asis.id.clone(),
                fuera.id.clone(),
                "nada".into(),
            ],
            1,
        )
        .unwrap();
    assert!(r.hechos.is_empty());
    let motivos: Vec<Motivo> = r.saltados.iter().map(|(_, m)| *m).collect();
    assert_eq!(
        motivos,
        [
            Motivo::General,
            Motivo::Asistente,
            Motivo::EnOtraCarpeta,
            Motivo::NoExiste
        ]
    );
    assert!(!arc::contenedor(&raiz).exists());
    assert_eq!(motivo_para_no(&raiz, &g), Some(Motivo::General));
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn un_fallo_en_cualquier_paso_no_pierde_ni_duplica_nada() {
    for paso in [
        Paso::AntesDeSustituir,
        Paso::TrasSustituir,
        Paso::AMedioBorrar,
    ] {
        let raiz = montar(&format!("fallo-{paso:?}"));
        let obra = proyecto(&raiz, "Obra");
        let antes = foto_de(&raiz, &obra.id);
        let a = Archivador {
            raiz: raiz.clone(),
            fallar_en: Some(paso),
        };
        assert!(
            a.archivar(std::slice::from_ref(&obra.id), 7).is_err(),
            "{paso:?}"
        );
        // Al abrir otra vez (o antes de la siguiente operacion), se termina
        // o se deshace.
        Archivador::nuevo(&raiz).repasar().unwrap();
        if paso == Paso::AntesDeSustituir {
            assert_eq!(foto_de(&raiz, &obra.id), antes, "{paso:?}: sigue todo");
            assert!(Indice::leer(&raiz).buscar(&obra.id).is_some());
            assert_eq!(cuantos(&raiz), 0);
        } else {
            assert!(Indice::leer(&raiz).buscar(&obra.id).is_none(), "{paso:?}");
            assert!(!almacen::carpeta(&raiz, &obra.id).exists(), "{paso:?}");
            assert_eq!(cuantos(&raiz), 1);
            Archivador::nuevo(&raiz)
                .desarchivar(std::slice::from_ref(&obra.id))
                .unwrap();
            assert_eq!(foto_de(&raiz, &obra.id), antes, "{paso:?}");
        }
        assert_eq!(
            Indice::leer(&raiz)
                .proyectos
                .iter()
                .filter(|f| f.id == obra.id)
                .count(),
            1,
            "{paso:?}: ni perdido ni duplicado"
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
    // Desarchivar cortado tras devolver: se acaba al repasar.
    let raiz = montar("fallo-devolver");
    let obra = proyecto(&raiz, "Obra");
    let antes = foto_de(&raiz, &obra.id);
    Archivador::nuevo(&raiz)
        .archivar(std::slice::from_ref(&obra.id), 7)
        .unwrap();
    let a = Archivador {
        raiz: raiz.clone(),
        fallar_en: Some(Paso::TrasDevolver),
    };
    assert!(a.desarchivar(std::slice::from_ref(&obra.id)).is_err());
    Archivador::nuevo(&raiz).repasar().unwrap();
    assert_eq!(foto_de(&raiz, &obra.id), antes);
    assert_eq!(cuantos(&raiz), 0);
    assert_eq!(
        Indice::leer(&raiz)
            .proyectos
            .iter()
            .filter(|f| f.id == obra.id)
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn un_fichero_cambiado_mientras_tanto_no_se_borra() {
    let raiz = montar("cambiado");
    let obra = proyecto(&raiz, "Obra");
    let foto = almacen::carpeta(&raiz, &obra.id).join("adjuntos/foto.jpg");
    let a = Archivador {
        raiz: raiz.clone(),
        fallar_en: Some(Paso::TrasSustituir),
    };
    assert!(a.archivar(std::slice::from_ref(&obra.id), 7).is_err());
    std::fs::write(&foto, b"cambiada despues").unwrap();
    Archivador::nuevo(&raiz).repasar().unwrap();
    assert_eq!(std::fs::read(&foto).unwrap(), b"cambiada despues");
    // Y al desarchivar no se pisa.
    Archivador::nuevo(&raiz)
        .desarchivar(std::slice::from_ref(&obra.id))
        .unwrap();
    assert_eq!(std::fs::read(&foto).unwrap(), b"cambiada despues");
    let _ = std::fs::remove_dir_all(&raiz);
}

#[test]
fn una_ruta_trampa_del_contenedor_no_sale_de_proyectos() {
    let raiz = Path::new("/datos");
    assert!(destino_seguro(raiz, "proyectos/abc/adjuntos/x.jpg").is_some());
    for mala in [
        "proyectos/../indice.json",
        "proyectos/abc/../../x",
        "otra/abc/x",
        "proyectos/x",
        "proyectos/abc/C:\\x",
        "proyectos//x",
    ] {
        assert!(destino_seguro(raiz, mala).is_none(), "{mala}");
    }
}
