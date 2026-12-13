//! **Byte a byte con Android**: `datos/oro_android.txt` lo escribio el
//! nucleo de Android (commit 8c8e9fea, `CodecBaseDatos`/`CodecFila`/
//! `CodecPagina` con `GeneradorDeDocumentos(13)` y `conDesconocidos` de
//! `CodecTest`, mas las muestras de `Muestras`). Cada documento tiene que
//! leerse y volver a escribirse aqui exactamente igual, con lo desconocido
//! incluido.

use pindesk_bases::formato::{Lectura, basedatos, fila, pagina};
use pindesk_bases::modelo::{Base, IdBase, IdFila, MetaFila};

fn documentos() -> Vec<(String, String)> {
    let texto = include_str!("datos/oro_android.txt");
    let mut v = Vec::new();
    for trozo in texto.split("\n=====FIN=====\n") {
        if trozo.is_empty() {
            continue;
        }
        let (tipo, doc) = trozo.split_once('\n').expect("tipo");
        v.push((tipo.trim_start_matches('#').to_string(), doc.to_string()));
    }
    v
}

#[test]
fn los_documentos_de_android_vuelven_byte_a_byte() {
    let docs = documentos();
    assert!(docs.len() > 300, "{}", docs.len());
    let mut esquema: Option<Base> = None;
    let meta = MetaFila::simple(0, 0, None, None, "chat-x");
    let (mut bases, mut filas, mut paginas, mut crudas) = (0, 0, 0, 0);
    for (n, (tipo, doc)) in docs.iter().enumerate() {
        match tipo.as_str() {
            "base" | "muestra-base" | "esquema" => {
                let l = basedatos::leer(doc, &IdBase::new("B"), "chat-x");
                let Lectura::Ok { v, crudas: c } = l else {
                    panic!("documento {n} no se lee")
                };
                crudas += c;
                assert_eq!(&basedatos::escribir(&v), doc, "documento {n} ({tipo})");
                if tipo == "esquema" {
                    esquema = Some(v);
                }
                bases += 1;
            }
            "fila" | "muestra-fila" => {
                let b = if tipo == "fila" {
                    esquema.clone().expect("esquema")
                } else {
                    basedatos::leer(&docs[0].1, &IdBase::new("B"), "c")
                        .ok()
                        .unwrap()
                };
                let es = |id: &pindesk_bases::modelo::IdProp| b.propiedad(id).cloned();
                let Lectura::Ok { v, crudas: c } = fila::leer(doc, &IdFila::new("F"), &meta, &es)
                else {
                    panic!("documento {n} no se lee")
                };
                crudas += c;
                assert_eq!(&fila::escribir(&v), doc, "documento {n} ({tipo})");
                filas += 1;
            }
            "pagina" => {
                let p = pagina::leer(doc).ok().expect("pagina");
                assert_eq!(&pagina::escribir(&p), doc, "documento {n}");
                paginas += 1;
            }
            otro => panic!("tipo {otro}"),
        }
    }
    assert!(
        bases >= 120 && filas >= 120 && paginas >= 40,
        "{bases} {filas} {paginas}"
    );
    assert!(crudas > 0);
}
