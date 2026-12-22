//! Lo que cuesta escribir y leer un chat grande (paso 8, fase A). No es una
//! prueba: `cargo test -p pindesk-almacen --test medidas_paso8 -- --ignored
//! --nocapture`. Datos inventados.

use std::path::PathBuf;
use std::time::Instant;

use pindesk_almacen::contrato::{AlmacenDeMensajes, Espera, Mensaje, transaccion};
use pindesk_almacen::jsonl::AlmacenJsonl;
use pindesk_almacen::resumen::resumidor_simple;
use pindesk_proyecto::cuaderno::{self, Clase};

fn mediana(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    format!("{:.2} ms (peor {:.2})", v[v.len() / 2], v[v.len() - 1])
}

fn medir(veces: usize, mut f: impl FnMut(usize)) -> String {
    mediana(
        (0..veces)
            .map(|i| {
                let t = Instant::now();
                f(i);
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    )
}

#[test]
#[ignore = "medida, no prueba"]
fn medidas() {
    let raiz: PathBuf =
        std::env::temp_dir().join(format!("pindesk-medidas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let a = AlmacenJsonl::new(&raiz, resumidor_simple());
    let l: Vec<Mensaje> = (0..10_000)
        .map(|i| Mensaje {
            id: format!("m-{i}"),
            uid: Some(format!("U{i:09}")),
            cuando: i,
            numero: i,
            clase: Some(Clase::Nota),
            texto: format!(
                "Mensaje inventado {i} con un texto de largo corriente, como los de un chat."
            ),
            aparato: Some("A1".into()),
            ..Default::default()
        })
        .collect();
    let agrupada = |f: &mut dyn FnMut(&mut pindesk_almacen::contrato::Transaccion)| {
        transaccion(&a, "c", Espera::Agrupada, |t| {
            f(t);
            Ok(())
        })
        .unwrap();
    };
    agrupada(&mut |t| t.anadir(l.clone()));
    let texto = |i: usize, k: usize| Mensaje {
        texto: format!("cambiado {k}"),
        ..l[i].clone()
    };
    println!(
        "cambiar un mensaje: {}",
        medir(30, |k| agrupada(&mut |t| {
            t.poner(texto(k * 300, k));
        }))
    );
    println!(
        "anadir uno: {}",
        medir(30, |k| agrupada(&mut |t| {
            t.anadir(vec![Mensaje {
                id: format!("n{k}"),
                uid: Some(format!("N{k}")),
                ..l[0].clone()
            }]);
        }))
    );
    println!(
        "el final, sin nada en memoria: {}",
        medir(30, |_| {
            a.soltar_cache();
            assert_eq!(a.final_del_chat("c", 20).unwrap().len(), 20);
        })
    );
    println!(
        "el chat entero, sin nada en memoria: {}",
        medir(10, |_| {
            a.soltar_cache();
            a.del_chat("c").unwrap();
        })
    );
    let dir = pindesk_proyecto::almacen::carpeta(&raiz, "c");
    println!(
        "cuaderno::cambiar: {}",
        medir(30, |k| {
            cuaderno::cambiar(&dir, &format!("m-{}", k * 200 + 1), |m| {
                m.texto = format!("otra vez {k}");
                true
            })
            .unwrap();
        })
    );
    let _ = std::fs::remove_dir_all(&raiz);
    mesa(&raiz);
    let _ = std::fs::remove_dir_all(&raiz);
}

/// Una celda de una base de 3.000 filas.
fn mesa(raiz: &std::path::Path) {
    use pindesk_almacen::colecciones::RepositorioDeBasesAlmacen;
    use pindesk_bases::modelo::Valor;
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::Operacion;
    let a = std::sync::Arc::new(AlmacenJsonl::new(raiz, resumidor_simple()));
    let mut r = RepositorioDeBasesAlmacen::new(raiz, a, "A1", Box::new(|| 1_000), 7);
    let id = r.crear_base("Medidas", None, None);
    let titulo = r.base(&id).unwrap().titulo().unwrap().id.clone();
    let lote = Operacion::Lote {
        base: id.clone(),
        ops: (0..3_000)
            .map(|i| {
                let v = Valor::Texto(format!("Fila {i}").as_str().into());
                Operacion::crear_fila(id.clone(), [(titulo.clone(), v)].into(), Vec::new())
            })
            .collect(),
        etiqueta: "medida".into(),
    };
    let filas: Vec<_> = r.aplicar(&lote).unwrap().creadas;
    println!(
        "Mesa, una celda y volver a leer: {}",
        medir(20, |k| {
            r.aplicar(&Operacion::PonerValor {
                base: id.clone(),
                fila: filas[k * 100].clone(),
                prop: titulo.clone(),
                v: Some(Valor::Texto(format!("otra {k}").as_str().into())),
            })
            .unwrap();
            assert_eq!(r.filas(&id).tamano(), filas.len());
        })
    );
}
