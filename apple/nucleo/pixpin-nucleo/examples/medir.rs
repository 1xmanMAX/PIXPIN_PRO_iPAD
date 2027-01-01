//! **Cuanto tarda lo que mas se usa** con muchos datos: 80 chats de 600
//! mensajes y uno de 15 000. `cargo run --release --example medir`.
use pixpin_nucleo::*;
use pixpin_nucleo::buscar::OpcionesBusqueda;
use std::time::Instant;

fn mide<T>(que: &str, n: u32, mut f: impl FnMut() -> T) {
    let t = Instant::now();
    f();
    let primera = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    for _ in 0..n {
        f();
    }
    println!("{que:<42} primera {primera:8.1} ms · despues {:8.2} ms", t.elapsed().as_secs_f64() * 1000.0 / f64::from(n));
}

fn main() {
    let r = std::env::temp_dir().join("pindesk-medir");
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(&r).unwrap();
    let n = Nucleo::abrir(r.display().to_string(), "iPhone".into()).unwrap();
    let mut grande = String::new();
    let mut medio = String::new();
    for c in 0..81 {
        let id = n.crear_chat(format!("Obra {c}")).unwrap().id;
        n.escribir_nota(id.clone(), format!("nota {c} de la viga"), None).unwrap();
        n.apuntar_tarea_en_el_chat(id.clone(), "Revisar el encofrado".into(), vec![], 0).unwrap();
        for _ in 0..3 {
            n.crear_carpeta_de_paginas(id.clone(), None).unwrap();
        }
        // Lo demas, a mano: escribirlo de uno en uno tardaria minutos.
        let f = r.join("proyectos").join(&id).join("guardados.jsonl");
        let texto = std::fs::read_to_string(&f).unwrap();
        let molde: serde_json::Value = serde_json::from_str(texto.lines().next().unwrap()).unwrap();
        let cuantos = if c == 80 { 15_000 } else { 600 };
        let mut s = String::new();
        for i in 0..cuantos {
            let mut m = molde.clone();
            m["id"] = format!("{}", 1_700_000_000_000i64 + i).into();
            m["cuando"] = (1_700_000_000_000i64 + i * 60_000).into();
            m["numero"] = (i + 10).into();
            m["texto"] = format!("Mensaje {i}: el concreto de la zapata {} llega el martes, avisar a Ramos y medir otra vez", i % 97).into();
            s += &m.to_string();
            s.push('\n');
        }
        std::fs::write(&f, s + &texto).unwrap();
        if c == 80 { grande = id } else { medio = id }
    }
    println!("{} chats", n.chats().unwrap().len());
    mide("la lista de chats", 20, || n.chats().unwrap());
    mide("abrir un chat de 600", 20, || n.ultimos_mensajes(medio.clone(), 60).unwrap());
    mide("abrir el de 15 000", 20, || n.ultimos_mensajes(grande.clone(), 60).unwrap());
    mide("todo el de 15 000, de 500 en 500", 2, || (0..30).map(|i| n.mensajes(grande.clone(), i * 500, 500).unwrap().mensajes.len()).sum::<usize>());
    mide("las tareas de todos", 5, || n.tareas_con_jev(0).unwrap());
    let t = n.tareas_con_jev(0).unwrap();
    mide("repasar los grupos de tareas", 5, || n.repasar_grupos(t.clone(), None, false).unwrap());
    mide("los cuadernos de todos", 5, || n.todos_los_cuadernos());
    mide("los cuadernos de un chat", 5, || n.cuadernos_del_chat(medio.clone()));
    mide("la posicion de un mensaje (15 000)", 5, || n.posicion_de_mensaje(grande.clone(), "1700000007000".into()).unwrap());
    mide("la informacion del chat (15 000)", 3, || n.ficha_del_chat(grande.clone(), None).map(|_| ()));
    mide("buscar «zapata» en todo", 3, || n.buscar("zapata".into(), 0, 50, None).unwrap());
    let todo = |q: &str| OpcionesBusqueda { consulta: q.into(), clases: vec![], tope: 50, desfase_ms: 0, dias_caducidad: 7 };
    mide("la pantalla Buscar: «zapata»", 3, || n.buscar_en_todo(todo("zapata"), None).unwrap());
    mide("la pantalla Buscar: algo que no esta", 3, || n.buscar_en_todo(todo("xilofono"), None).unwrap());
    mide("buscar algo que no esta", 3, || n.buscar("xilofono".into(), 0, 50, None).unwrap());
    mide("escribir una nota en el de 15 000", 10, || n.escribir_nota(grande.clone(), "hola".into(), None).unwrap());
    mide("apuntar una tarea", 5, || n.apuntar_tarea_en_el_chat(medio.clone(), "Otra".into(), vec![], 0).unwrap());
    mide("lo nuevo es de la IA (15 000)", 5, || n.ia_lo_nuevo_es_suyo(grande.clone(), i64::MAX).unwrap());
    let _ = std::fs::remove_dir_all(r);
}
