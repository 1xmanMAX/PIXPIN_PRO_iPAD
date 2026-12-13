//! **Lo fijo del cronograma, fijo** (Android `CronogramaFijoTest.kt`,
//! 12-dic-2026; el usuario: «la columna de actividades vibra al desplazar de
//! lado y al alejar: se mueve un poco con el dedo y vuelve a su sitio»). La
//! columna de los nombres y la escala de fechas las deja pegadas el propio
//! navegador (`sticky`, en su hilo de composicion, en el mismo fotograma que
//! las barras); nada las recoloca despues con un guion, el gesto no cambia
//! la escala del navegador (cambia el `zoom` del plan y el desplazamiento en
//! el mismo evento) y la pagina no se estira en el borde.

use super::Catalogo;
use crate::cronograma::{Origen, Predecesora, Proyecto, Relacion, Tarea};
use crate::fecha::Fecha;
use crate::pagina::{self, ALEJADA, MAS_CERCA};

/// Un plan inventado de `n` filas, con fases, hitos, vinculos y nombres
/// largos.
fn plan(n: usize) -> Proyecto {
    let base = Fecha::de_iso("2026-11-02T08:00").unwrap();
    let tareas = (0..n)
        .map(|i| {
            let ini = base.mas_dias((i * 3 % 150) as i64);
            let fase = i % 12 == 0;
            let dur = if fase { 30 } else { 4 + i % 9 };
            Tarea {
                id: i.to_string(),
                codigo: format!("1.{}.{}", i / 12, i % 12),
                nombre: if fase {
                    format!("Fase {}", i / 12 + 1)
                } else if i % 5 == 0 {
                    format!(
                        "Partida inventada {i} con un nombre bastante largo para ocupar dos líneas"
                    )
                } else {
                    format!("Partida inventada {i}")
                },
                nivel: if fase { 0 } else { 1 },
                inicio: Some(ini),
                fin: Some(ini.mas_dias(dur as i64)),
                duracion_dias: Some(dur as f64),
                avance: Some((i * 7 % 100) as f64),
                hito: i % 17 == 16,
                resumen: fase,
                critica: i % 4 == 0,
                predecesoras: if i % 12 > 1 {
                    vec![Predecesora {
                        codigo: (i - 1).to_string(),
                        id: (i - 1).to_string(),
                        relacion: Some(Relacion::FinComienzo),
                    }]
                } else {
                    Vec::new()
                },
                holgura_dias: None,
                costo: None,
            }
        })
        .collect();
    Proyecto {
        nombre: "Edificio de prueba".into(),
        tareas,
        origen: Origen::Primavera,
        libres: None,
    }
}

struct Pagina {
    h: String,
    guion: String,
    hoja: String,
}

impl Pagina {
    fn nueva() -> Pagina {
        let h = pagina::cronograma_con_hoy(
            &plan(120),
            &Catalogo::de("es-ES"),
            Fecha::de_iso("2026-12-12T00:00"),
        );
        let guion = entre(&h[h.rfind("<script>").unwrap()..], "<script>", "</script>");
        let hoja = entre(&h, "<style>", "</style>");
        Pagina { h, guion, hoja }
    }

    /// Lo que dice la hoja de `selector` (la primera regla que empieza asi,
    /// al principio de una linea o tras otra regla).
    fn regla(&self, selector: &str) -> String {
        let mut desde = 0;
        while let Some(i) = self.hoja[desde..].find(&format!("{selector}{{")) {
            let i = desde + i;
            let antes = self.hoja[..i].chars().last();
            if matches!(antes, None | Some('}') | Some('\n')) {
                let resto = &self.hoja[i + selector.len() + 1..];
                return resto[..resto.find('}').unwrap_or(resto.len())].to_string();
            }
            desde = i + 1;
        }
        String::new()
    }
}

fn entre(s: &str, a: &str, b: &str) -> String {
    let i = s.find(a).map_or(0, |i| i + a.len());
    let f = s[i..].find(b).map_or(s.len(), |f| i + f);
    s[i..f].to_string()
}

/// Ni `transform` ni `requestAnimationFrame` ni la ventana visible: nada
/// sigue a lo desplazado un fotograma tarde.
#[test]
fn nada_recoloca_lo_fijo_despues() {
    let p = Pagina::nueva();
    for no in [
        "requestAnimationFrame",
        "visualViewport",
        "transform",
        "translate",
        "onscroll",
        "'scroll'",
    ] {
        assert!(!p.guion.contains(no), "el guion usa {no}");
    }
    assert!(
        !p.hoja.contains("lejos") && !p.hoja.contains("will-change"),
        "ni clase que suelte lo pegado mientras se aleja"
    );
    // Fuera de imprimir, ninguna regla mueve la columna, la escala o sus
    // cabeceras.
    for r in p.hoja.split('}') {
        let Some((sel, decl)) = r.split_once('{') else {
            continue;
        };
        if [".nom", ".regla", ".th"].iter().any(|c| sel.contains(c)) {
            assert!(!decl.contains("transform"), "{sel}{{{decl}}}");
        }
    }
}

/// La columna, pegada por el navegador y **siempre donde esta en reposo**
/// (el margen de 16 px y el borde del plan), a cualquier zoom.
#[test]
fn la_columna_y_la_escala_las_pega_el_navegador() {
    let p = Pagina::nueva();
    let nom = p.regla(".nom");
    assert!(
        nom.contains("position:sticky") && nom.contains("left:calc(17px / var(--z,1))"),
        "{nom}"
    );
    // Lo que asoma entre el borde y la columna al desplazar se tapa con el
    // papel (la sombra sin difuminar).
    assert!(
        nom.contains("box-shadow:calc(-17px / var(--z,1)) 0 0 calc(1px / var(--z,1)) var(--papel)"),
        "{nom}"
    );
    assert!(p.regla(".regla").contains("position:sticky;top:0"));
    assert!(p.regla(".th").contains("position:sticky;top:0"));
    // Columna y barras en la misma fila de un mismo plan: bajan juntas, sin
    // sincronizar nada.
    assert!(p.h.contains(r#"<div class="zona"><figure class="plan""#));
    assert!(p.h.find(r#"<div class="nom">"#) < p.h.find(r#"<div class="gan">"#));
    // Caso negativo: la cabeza ya no lleva su ancho fijo del visor.
    assert!(!p.h.contains(r#"<div class="crono" style="#) && !p.hoja.contains("html.fija"));
}

/// El gesto es de la pagina: el navegador no puede cambiar su escala ni
/// estirar el borde.
#[test]
fn el_pellizco_no_es_del_navegador() {
    let p = Pagina::nueva();
    assert!(p.hoja.contains("html{overscroll-behavior:none}"));
    assert!(
        p.hoja
            .contains("html:not(.anotada) body{touch-action:pan-x pan-y}")
    );
    let plan = p.regla(".plan");
    assert!(plan.contains("zoom:var(--z,1)"), "{plan}");
    // Su borde mide 1 px a cualquier zoom: la columna, pegada a 17 px (16 de
    // margen y 1 de borde), esta donde en reposo.
    assert!(
        plan.contains("border:calc(1px / var(--z,1)) solid"),
        "{plan}"
    );
    assert!(p.hoja.contains("html.anotada .plan{zoom:1}"));
    assert!(p.h.contains("minimum-scale=1\""));
    // El zoom y el desplazamiento, en la misma funcion y en el mismo evento:
    // se pintan en el mismo fotograma.
    let poner = entre(&p.guion, "function poner(", "window.cronoZoom");
    assert!(
        poner.contains("setProperty('--z',z)") && poner.contains("scrollTo("),
        "{poner}"
    );
    assert!(
        p.guion.contains("p.addEventListener('touchmove'")
            && p.guion.contains("{passive:false}")
            && p.guion.contains("e.preventDefault()")
    );
    // Ctrl+rueda y el pellizco del panel tactil (una rueda con Ctrl): se
    // cancelan (no amplian el WebView2) y van por el mismo `poner`.
    let rueda = entre(&p.guion, "addEventListener('wheel'", "})()");
    assert!(
        rueda.contains("e.ctrlKey")
            && rueda.contains("e.preventDefault()")
            && rueda.contains("poner(z*f,")
            && rueda.contains("{passive:false}"),
        "{rueda}"
    );
    // De lo que hace caber el plan (sin bajar de la escala minima) a 4: las
    // constantes, antes del guion y con su valor en el.
    assert!(
        p.guion
            .contains(&format!("Math.max({ALEJADA},Math.min(1,(innerWidth-32)/"))
            && p.guion.contains(&format!("Math.min({MAS_CERCA},")),
        "{}",
        p.guion
    );
}

/// Una anotada: nada pegado, el plan a su tamano y la escala abierta, como
/// antes; y pasa sola en cuanto el riel le pone tinta o marcos.
#[test]
fn anotada_nada_cambia() {
    let p = Pagina::nueva();
    assert!(p.hoja.contains(
        "html.anotada .cabeza,html.anotada .nom,html.anotada .th,html.anotada .regla{position:static}"
    ));
    assert!(p.guion.contains(
        "window.cronoAnotar=function(){if(suelta())return;a=null;z=1;if(p)p.style.removeProperty('--z')"
    ));
    assert!(p.guion.contains(&format!("'minimum-scale={ALEJADA}'")));
    // Con la anotada no se acerca: Ctrl+rueda vuelve a ser del visor.
    assert!(p.guion.contains("if(!e.ctrlKey||suelta())return"));
    assert!(p.guion.contains("getElementById('pixpin-riel-capa')"));
}

/// Con la carpeta a mano (`PRUEBAS_CRONO_FIJO`), la pagina queda en ella:
/// para medirla en un navegador.
#[test]
fn volcar_la_pagina() {
    if let Some(d) = std::env::var_os("PRUEBAS_CRONO_FIJO")
        .map(std::path::PathBuf::from)
        .filter(|d| d.is_dir())
    {
        std::fs::write(d.join("cronograma.html"), Pagina::nueva().h).unwrap();
    }
}
