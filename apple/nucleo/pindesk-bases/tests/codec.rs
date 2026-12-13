//! `CodecTest.kt` (Android 8c8e9fea): codec de registros (§4.3). Los casos
//! fijos van tal cual. Los que en Android usan `GeneradorDeDocumentos` con el
//! azar de Kotlin («ida y vuelta», «canonico barajado») se hacen aqui sobre
//! los documentos que ese mismo generador escribio en `datos/oro_android.txt`
//! (la ida y vuelta byte a byte esta en `oro_android.rs`).

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formato::{
    DocumentoDeRegistros, Lectura, MotivoDeLectura, basedatos, fila, pagina, valores_en_disco,
};
use pindesk_bases::json;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, Muestras};
use pindesk_bases::servicios::Operacion;

fn documentos() -> Vec<(String, String)> {
    include_str!("datos/oro_android.txt")
        .split("\n=====FIN=====\n")
        .filter(|t| !t.is_empty())
        .map(|t| {
            let (tipo, doc) = t.split_once('\n').unwrap();
            (tipo.trim_start_matches('#').to_string(), doc.to_string())
        })
        .collect()
}

fn meta0() -> MetaFila {
    MetaFila::simple(0, 0, None, None, "c")
}

fn barajar<T>(v: &mut [T], r: &mut Azar) {
    for i in (1..v.len()).rev() {
        v.swap(i, r.siguiente(i + 1));
    }
}

/// El orden de las listas no es parte del modelo.
fn normal(mut b: Base) -> Base {
    for p in &mut b.propiedades {
        if let ConfigProp::Opciones(o) = &mut p.config {
            o.opciones.sort_by(|a, b| a.id.cmp(&b.id));
        }
    }
    b.propiedades.sort_by(|a, b| a.id.cmp(&b.id));
    b.vistas.sort_by(|a, b| a.id.cmp(&b.id));
    b.plantillas.sort_by(|a, b| a.id.cmp(&b.id));
    b.reglas.sort_by(|a, b| a.id.cmp(&b.id));
    b
}

#[test]
fn ida_y_vuelta_el_modelo_vuelve_igual() {
    let docs = documentos();
    let mut esquema: Option<Base> = None;
    let mut n = 0;
    for (tipo, doc) in &docs {
        match tipo.as_str() {
            "base" | "esquema" => {
                let b = basedatos::leer(doc, &IdBase::new("B"), "c").ok().unwrap();
                let t = basedatos::escribir(&b);
                let otra = basedatos::leer(&t, &IdBase::new("B"), "c").ok().unwrap();
                assert_eq!(normal(b.clone()), normal(otra));
                if tipo == "esquema" {
                    esquema = Some(b);
                }
                n += 1;
            }
            "fila" => {
                let b = esquema.clone().unwrap();
                let es = |id: &IdProp| b.propiedad(id).cloned();
                let f = fila::leer(doc, &IdFila::new("F"), &meta0(), &es)
                    .ok()
                    .unwrap();
                let otra = fila::leer(&fila::escribir(&f), &IdFila::new("F"), &meta0(), &es)
                    .ok()
                    .unwrap();
                assert_eq!(f, otra);
                n += 1;
            }
            "pagina" => {
                let p = pagina::leer(doc).ok().unwrap();
                assert_eq!(Some(p.clone()), pagina::leer(&pagina::escribir(&p)).ok());
                n += 1;
            }
            _ => {}
        }
    }
    assert!(n >= 200, "{n}");
}

#[test]
fn canonico_los_mismos_bytes_con_distinto_orden_de_creacion() {
    let mut r = Azar::new(29);
    let docs = documentos();
    let mut esquema: Option<Base> = None;
    for (tipo, doc) in &docs {
        match tipo.as_str() {
            "base" | "esquema" => {
                let b = basedatos::leer(doc, &IdBase::new("B"), "c").ok().unwrap();
                let mut x = b.clone();
                barajar(&mut x.propiedades, &mut r);
                for p in &mut x.propiedades {
                    if let ConfigProp::Opciones(o) = &mut p.config {
                        barajar(&mut o.opciones, &mut r);
                    }
                }
                barajar(&mut x.vistas, &mut r);
                barajar(&mut x.plantillas, &mut r);
                barajar(&mut x.reglas, &mut r);
                assert_eq!(basedatos::escribir(&b), basedatos::escribir(&x));
                if tipo == "esquema" {
                    esquema = Some(b);
                }
            }
            "fila" => {
                let b = esquema.clone().unwrap();
                let es = |id: &IdProp| b.propiedad(id).cloned();
                let f = fila::leer(doc, &IdFila::new("F"), &meta0(), &es)
                    .ok()
                    .unwrap();
                let mut x = f.clone();
                barajar(&mut x.cuerpo, &mut r);
                for v in x.valores.values_mut() {
                    match v {
                        Valor::Personas(l) => barajar(l, &mut r),
                        // 12.5 → 12.500: el mismo numero.
                        Valor::Numero(d) => {
                            *d = Decimal::nuevo(d.coeficiente() * 100, d.escala() + 2)
                        }
                        _ => {}
                    }
                }
                assert_eq!(fila::escribir(&f), fila::escribir(&x));
            }
            _ => {}
        }
    }
}

#[test]
fn las_muestras_se_escriben_como_en_android() {
    let docs = documentos();
    let b = Muestras::registro_de_planos(None);
    assert_eq!(
        ("muestra-base", basedatos::escribir(&b).as_str()),
        (docs[0].0.as_str(), docs[0].1.as_str())
    );
    let filas: Vec<&String> = docs
        .iter()
        .filter(|(t, _)| t == "muestra-fila")
        .map(|(_, d)| d)
        .collect();
    let ops = Muestras::filas_de_planos(&b);
    assert_eq!(6, filas.len());
    for (i, op) in ops.iter().enumerate() {
        let Operacion::CrearFila { valores, .. } = op else {
            panic!()
        };
        let ms = 1_765_000_000_000 + i as i64;
        let mut meta = MetaFila::simple(ms, ms, Some("ap:PRUEBA"), Some("ap:PRUEBA"), &b.chat);
        meta.aparato_creador = "PRUEBA".into();
        let f = Fila::nueva(
            IdFila::new(format!("F{i}")),
            b.id.clone(),
            valores.clone(),
            Vec::new(),
            meta,
        );
        assert_eq!(filas[i], &fila::escribir(&f), "fila {i}");
    }
}

#[test]
fn el_ejemplo_de_la_especificacion_se_lee_y_se_reescribe_igual() {
    let texto = [
        r#"{"base":"Q8k2LmP0aZ","doc":"fila","formato":1,"k":"cab"}"#,
        r#"{"id":"b3k9x2aa","k":"b","o":"a1","t":"titulo2","x":"Cambios en la revisión C"}"#,
        r#"{"id":"b7q0m4zz","k":"b","m":"P3n8Rk2LwQ","mo":"plano","o":"a3","pg":1,"t":"medio"}"#,
        r#"{"h":false,"id":"bz81kq0c","k":"b","o":"a2","t":"casilla","x":"Confirmar con la DF"}"#,
        r#"{"id":"e7aa01","k":"x","v":"o2"}"#,
        r#"{"id":"k3f901","k":"x","v":["chat:1733650000000"]}"#,
        r#"{"id":"n2hb01","k":"x","v":2}"#,
        r#"{"id":"tit001","k":"x","v":"E-102 Forjado de planta primera"}"#,
    ]
    .join("\n");
    let tipos = [
        ("e7aa01", TipoProp::Estado),
        ("k3f901", TipoProp::Relacion),
        ("n2hb01", TipoProp::Numero),
        ("tit001", TipoProp::Titulo),
    ];
    let es = |id: &IdProp| {
        tipos
            .iter()
            .find(|(i, _)| *i == id.as_str())
            .map(|(i, t)| Propiedad::nueva(id.clone(), i, *t, ConfigProp::Ninguna, Orden::new("V")))
    };
    let f = fila::leer(&texto, &IdFila::new("F1"), &meta0(), &es)
        .ok()
        .unwrap();
    assert_eq!(IdBase::new("Q8k2LmP0aZ"), f.base);
    assert_eq!(
        Some(&Valor::Opcion(IdOpcion::new("o2"))),
        f.valores.get(&IdProp::new("e7aa01"))
    );
    assert_eq!(
        Some(&Valor::Numero(Decimal::de_entero(2))),
        f.valores.get(&IdProp::new("n2hb01"))
    );
    assert_eq!(
        vec!["b3k9x2aa", "bz81kq0c", "b7q0m4zz"],
        f.cuerpo.iter().map(|b| b.id.as_str()).collect::<Vec<_>>()
    );
    assert!(matches!(
        f.cuerpo[1].clase,
        ClaseBloque::Texto {
            hecha: Some(false),
            ..
        }
    ));
    assert_eq!(texto, fila::escribir(&f));
}

#[test]
fn la_marca_de_creacion_viaja_en_la_cabecera_de_la_fila() {
    let b = Muestras::registro_de_planos(None);
    let mut meta = MetaFila::simple(
        1_765_000_000_123,
        1_765_000_000_999,
        Some("ap:K7Q2"),
        Some("ap:K7Q2"),
        "c",
    );
    meta.aparato_creador = "K7Q2".into();
    let f = Fila::nueva(
        IdFila::new("F1"),
        b.id.clone(),
        [(Muestras::titulo(), Valor::texto("Uno"))].into(),
        Vec::new(),
        meta,
    );
    let t = fila::escribir(&f);
    let primera = t.lines().next().unwrap();
    assert!(
        primera.contains("\"aparato\":\"K7Q2\"") && primera.contains("\"creado\":1765000000123")
    );
    // El mensaje puede traer otra hora (una copia): manda la de la cabecera.
    let mut otra = f.meta.clone();
    otra.creado = 5;
    otra.aparato_creador = "OTRO".into();
    let es = |id: &IdProp| b.propiedad(id).cloned();
    let leida = fila::leer(&t, &f.id, &otra, &es).ok().unwrap();
    assert_eq!(f.meta.marca(), leida.meta.marca());
}

#[test]
fn valores_sin_esquema_o_de_otro_tipo_se_conservan_crudos_y_no_se_pierden() {
    let b = Muestras::registro_de_planos(None);
    let texto = [
        r#"{"base":"B","doc":"fila","formato":1,"k":"cab"}"#,
        r#"{"id":"hoj001","k":"x","v":"doce"}"#,
        r#"{"id":"tit001","k":"x","v":"Uno"}"#,
        r#"{"id":"tit001","k":"x","v":"Duplicado"}"#,
        r#"{"id":"zzz999","k":"x","v":[1,2]}"#,
    ]
    .join("\n");
    let es = |id: &IdProp| b.propiedad(id).cloned();
    let Lectura::Ok { v, crudas } = fila::leer(&texto, &IdFila::new("F"), &meta0(), &es) else {
        panic!("no se lee");
    };
    assert_eq!(
        std::collections::BTreeMap::from([(Muestras::titulo(), Valor::texto("Uno"))]),
        v.valores
    );
    assert_eq!(3, crudas);
    assert_eq!(texto, fila::escribir(&v));
}

#[test]
fn no_es_un_documento_de_registros() {
    let nada = |_: &IdProp| None;
    assert_eq!(
        Lectura::NoEs(MotivoDeLectura::SinCabecera),
        fila::leer("hola", &IdFila::new("F"), &meta0(), &nada)
    );
    assert_eq!(
        Lectura::NoEs(MotivoDeLectura::SinCabecera),
        basedatos::leer("{\"formato\":1}", &IdBase::new("B"), "c")
    );
    assert_eq!(
        Lectura::NoEs(MotivoDeLectura::OtroDocumento),
        pagina::leer("{\"doc\":\"fila\",\"k\":\"cab\"}")
    );
    let fila_doc = "{\"doc\":\"fila\",\"k\":\"cab\"}\n{\"id\":\"a\",\"k\":\"x\",\"v\":1}";
    assert_eq!(
        Some("fila".to_string()),
        DocumentoDeRegistros::tipo_de(Some(fila_doc))
    );
    assert_eq!(None, DocumentoDeRegistros::tipo_de(Some("- [ ] tarea")));
    assert_eq!(
        None,
        DocumentoDeRegistros::tipo_de(Some("{\"formato\":1,\"paginas\":[]}"))
    );
}

#[test]
fn formato_futuro_se_lee_y_se_marca_para_no_editar() {
    let b = Muestras::registro_de_planos(None);
    let t = basedatos::escribir(&b).replacen("\"formato\":1", "\"formato\":2", 1);
    let l = basedatos::leer(&t, &b.id, &b.chat).ok().unwrap();
    assert!(l.formato_futuro());
    assert_eq!(t, basedatos::escribir(&l));
}

#[test]
fn fechas_en_disco() {
    let d = |dia| Dia::nuevo(2026, 12, dia).unwrap();
    let v = Valor::rango(
        Instante::con_hora(d(8), Hora::hm(10, 0), Some("Europe/Madrid")),
        Instante::con_hora(d(9), Hora::nueva(9, 30, 5).unwrap(), Some("Europe/Madrid")),
    );
    let e = valores_en_disco::escribir(&v);
    assert_eq!(
        r#"{"f":"2026-12-09T09:30:05","i":"2026-12-08T10:00","z":"Europe/Madrid"}"#,
        json::escribir(&e)
    );
    assert_eq!(
        r#"{"i":"2026-12-08"}"#,
        json::escribir(&valores_en_disco::escribir(&Valor::fecha(Instante::dia(
            d(8)
        ))))
    );
    assert_eq!(Some(v), valores_en_disco::leer(TipoProp::Fecha, &e));
    let n = |s: &str| {
        json::escribir(&valores_en_disco::escribir(&Valor::Numero(
            Decimal::leer(s).unwrap(),
        )))
    };
    assert_eq!("2", n("2.000"));
    assert_eq!("1200", n("1.2E3"));
}

/// En Android se cambia el idioma del aparato (cifras persas); aqui nada
/// depende del idioma, y se comprueba el mismo caso de fecha.
#[test]
fn lo_escrito_no_depende_del_idioma_del_aparato() {
    let v = Valor::fecha(Instante::con_hora(
        Dia::nuevo(2026, 12, 8).unwrap(),
        Hora::hm(9, 5),
        Some("Asia/Tehran"),
    ));
    assert_eq!(
        r#"{"i":"2026-12-08T09:05","z":"Asia/Tehran"}"#,
        json::escribir(&valores_en_disco::escribir(&v))
    );
}

#[test]
fn vaciar_una_lista_conocida_no_resucita_trozos_del_resto() {
    let b = Muestras::registro_de_planos(None);
    let t = basedatos::escribir(&b);
    let con_extra = t
        .lines()
        .map(|l| {
            l.replace(
                "\"ordenes\":[{\"p\":\"tit001\"}]",
                "\"ordenes\":[{\"p\":\"tit001\",\"zz\":1}]",
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(con_extra.contains("\"zz\":1"));
    let leida = basedatos::leer(&con_extra, &b.id, &b.chat).ok().unwrap();
    assert_eq!(con_extra, basedatos::escribir(&leida));
    let mut sin_ordenes = leida.clone();
    for v in &mut sin_ordenes.vistas {
        v.ordenes.clear();
    }
    assert!(!basedatos::escribir(&sin_ordenes).contains("\"zz\":1"));
}
