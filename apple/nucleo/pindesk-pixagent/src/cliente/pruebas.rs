//! El cliente contra un servidor de mentira que habla como el de PixAgent
//! (`server.py`: HTTP y WebSocket en el mismo puerto, sin mascara en sus
//! tramas, todos los eventos a todos los clientes) y, con
//! `PIXAGENT_PRUEBA=host:puerto`, contra el de verdad.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::*;
use crate::ws::{aceptacion, op, sacar_trama};

/// Lo que el servidor de mentira oyo del cliente.
type Oido = Arc<Mutex<Vec<Value>>>;

fn leer_hasta_cabeceras(s: &mut TcpStream) -> Vec<u8> {
    let mut b = Vec::new();
    let mut t = [0u8; 1];
    while http::fin_de_cabeceras(&b).is_none() {
        if s.read(&mut t).unwrap() == 0 {
            break;
        }
        b.push(t[0]);
    }
    b
}

fn trama_de_servidor(texto: &str) -> Vec<u8> {
    let d = texto.as_bytes();
    let mut t = vec![0x81];
    if d.len() < 126 {
        t.push(d.len() as u8);
    } else {
        t.push(126);
        t.extend_from_slice(&(d.len() as u16).to_be_bytes());
    }
    t.extend_from_slice(d);
    t
}

/// Un WebSocket de servidor ya saludado.
struct Lado {
    s: TcpStream,
    buf: Vec<u8>,
}

impl Lado {
    fn saludar(mut s: TcpStream) -> Lado {
        let cab = String::from_utf8(leer_hasta_cabeceras(&mut s)).unwrap();
        assert!(cab.starts_with("GET /ws"), "{cab}");
        let clave = cab
            .lines()
            .find_map(|l| l.strip_prefix("Sec-WebSocket-Key: "))
            .unwrap()
            .trim()
            .to_string();
        write!(
            s,
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            aceptacion(&clave)
        )
        .unwrap();
        Lado { s, buf: Vec::new() }
    }

    fn mandar(&mut self, v: Value) {
        self.s
            .write_all(&trama_de_servidor(&v.to_string()))
            .unwrap();
    }

    /// El siguiente mensaje de texto del cliente (los ping de JSON
    /// incluidos).
    fn oir(&mut self) -> Value {
        let mut t = [0u8; 4096];
        loop {
            if let Some(tr) = sacar_trama(&mut self.buf).unwrap() {
                if tr.codigo == op::TEXTO {
                    return serde_json::from_slice(&tr.datos).unwrap();
                }
                continue;
            }
            let n = self.s.read(&mut t).unwrap();
            assert!(n > 0, "el cliente cerro");
            self.buf.extend_from_slice(&t[..n]);
        }
    }

    /// Espera a que el cliente cierre (si se cerrara antes con lo suyo sin
    /// leer, el sistema mandaria un RST y el cliente podria perder lo
    /// ultimo que se le mando).
    fn hasta_que_cierre(mut self) {
        let mut t = [0u8; 4096];
        while matches!(self.s.read(&mut t), Ok(n) if n > 0) {}
    }

    /// Lo siguiente que no sea un ping.
    fn oir_sin_ping(&mut self) -> Value {
        loop {
            let v = self.oir();
            if v["type"] != "ping" {
                return v;
            }
        }
    }
}

fn cliente_de(puerto: u16) -> Cliente {
    Cliente {
        anfitrion: "127.0.0.1".into(),
        puerto,
        token: None,
        espera: Duration::from_secs(5),
        latido: Duration::from_millis(300),
    }
}

/// Un oyente que apunta lo que le preguntan y contesta lo dicho.
#[derive(Default)]
struct Apunta {
    permisos: Vec<Permiso>,
    dejar: bool,
    preguntas: Vec<Pregunta>,
    avances: usize,
}

impl Oyente for Apunta {
    fn permiso(&mut self, p: &Permiso) -> bool {
        self.permisos.push(p.clone());
        self.dejar
    }
    fn pregunta(&mut self, q: &Pregunta) -> Option<String> {
        self.preguntas.push(q.clone());
        Some("La primera".into())
    }
    fn avance(&mut self, _ev: &Evento) {
        self.avances += 1;
    }
}

#[test]
fn una_tarea_entera_con_un_permiso_denegado_y_una_pregunta() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = l.local_addr().unwrap().port();
    let oido: Oido = Arc::default();
    let o = oido.clone();
    let hilo = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut w = Lado::saludar(s);
        let chat = w.oir_sin_ping();
        o.lock().unwrap().push(chat.clone());
        let yo = chat["client"].as_str().unwrap().to_string();
        // La interfaz web tiene su propia sesion abierta a la vez.
        w.mandar(json!({"type":"session","session":"web","client":"web-1","seq":1}));
        w.mandar(json!({"type":"approval_request","id":"ajeno","session":"web","name":"run_shell","summary":"ls","seq":2}));
        w.mandar(json!({"type":"session","session":"s1","client":yo,"seq":3}));
        w.mandar(json!({"type":"user","session":"s1","text":"x","seq":4}));
        w.mandar(json!({"type":"tool_end","session":"s1","name":"compose_plan","is_error":false,
            "files":["plans/plano.png","plans/plano.scene.json"],"images":["plans/plano.png"],"seq":5}));
        w.mandar(json!({"type":"approval_request","id":"a1","session":"s1","name":"run_shell","summary":"del C:\\x","seq":6}));
        let r = w.oir_sin_ping();
        o.lock().unwrap().push(r);
        w.mandar(json!({"type":"question","id":"q1","session":"s1","question":"¿Cuál?","options":[{"label":"La primera"}],"multi":false,"seq":7}));
        let r = w.oir_sin_ping();
        o.lock().unwrap().push(r);
        // Un rato callado: el cliente da un toque (ping) y sigue esperando.
        std::thread::sleep(Duration::from_millis(700));
        w.mandar(
            json!({"type":"assistant","session":"s1","text":"Listo: plans/plano.png","seq":8}),
        );
        w.mandar(json!({"type":"done","session":"web","text":"otra","seq":9}));
        w.mandar(json!({"type":"done","session":"s1","text":"Listo: plans/plano.png","seq":10}));
        w.hasta_que_cierre();
    });
    let mut oy = Apunta::default();
    let r = cliente_de(puerto)
        .tarea("Ubica las fotos", &["uploads/foto.jpg".into()], &mut oy)
        .unwrap();
    hilo.join().unwrap();
    let oido = oido.lock().unwrap();
    assert_eq!(oido[0]["type"], "chat");
    assert_eq!(oido[0]["text"], "Ubica las fotos");
    assert_eq!(oido[0]["attachments"][0], "uploads/foto.jpg");
    // Solo se pregunto el permiso de SU sesion, y se contesto que no.
    assert_eq!(oy.permisos.len(), 1);
    assert_eq!(oy.permisos[0].herramienta, "run_shell");
    assert_eq!(oido[1], json!({"type":"approve","id":"a1","ok":false}));
    assert_eq!(
        oido[2],
        json!({"type":"answer","id":"q1","text":"La primera"})
    );
    assert_eq!(r.sesion, "s1");
    assert_eq!(r.texto, "Listo: plans/plano.png");
    assert_eq!(r.archivos, vec!["plans/plano.png"]);
    assert!(!r.cancelada);
    assert!(oy.avances >= 3);
}

#[test]
fn si_se_corta_vuelve_y_pide_lo_perdido() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = l.local_addr().unwrap().port();
    let hilo = std::thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        let mut w = Lado::saludar(s);
        let chat = w.oir_sin_ping();
        let yo = chat["client"].as_str().unwrap().to_string();
        w.mandar(json!({"type":"session","session":"s1","client":yo,"seq":11}));
        w.mandar(json!({"type":"tool_end","session":"s1","name":"x","is_error":false,"files":["outputs/a.pdf"],"images":[],"seq":12}));
        // Se corta (el wifi, un reinicio del servidor web)…
        drop(w);
        let (s, _) = l.accept().unwrap();
        let mut w = Lado::saludar(s);
        let hola = w.oir_sin_ping();
        assert_eq!(hola, json!({"type":"hello","after":12}));
        // …y su buffer reenvia lo que siga.
        w.mandar(json!({"type":"hello_ok","seq":13}));
        w.mandar(json!({"type":"done","session":"s1","text":"ok","seq":13}));
        w.hasta_que_cierre();
    });
    let mut oy = Apunta::default();
    let r = cliente_de(puerto).tarea("x", &[], &mut oy).unwrap();
    hilo.join().unwrap();
    assert_eq!(r.archivos, vec!["outputs/a.pdf"]);
    assert_eq!(r.texto, "ok");
}

/// Un servidor HTTP de una sola respuesta: devuelve lo que pidio el cliente.
fn http_de_una(respuesta: &'static [u8]) -> (u16, std::thread::JoinHandle<Vec<u8>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let puerto = l.local_addr().unwrap().port();
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut pedido = leer_hasta_cabeceras(&mut s);
        let cab = String::from_utf8_lossy(&pedido).to_string();
        let largo: usize = cab
            .lines()
            .find_map(|l| l.strip_prefix("Content-Length: "))
            .map_or(0, |n| n.trim().parse().unwrap());
        let mut cuerpo = vec![0u8; largo];
        s.read_exact(&mut cuerpo).unwrap();
        pedido.extend_from_slice(&cuerpo);
        s.write_all(respuesta).unwrap();
        pedido
    });
    (puerto, h)
}

#[test]
fn el_estado_la_subida_y_la_bajada() {
    let (p, h) = http_de_una(
        b"HTTP/1.1 200 OK\r\nContent-Length: 126\r\n\r\n{\"workspace\": \"C:/PixAgent\", \"version\": \"0.1.0\", \"permission_mode\": \"ask\", \"api_key\": {\"configured\": false}, \"seq\": 4, \"x\": 0}",
    );
    let e = cliente_de(p).estado().unwrap();
    assert!(
        String::from_utf8(h.join().unwrap())
            .unwrap()
            .starts_with("GET /api/status HTTP/1.1\r\n")
    );
    assert_eq!(e.version, "0.1.0");
    assert_eq!(e.permisos, Permisos::Preguntar);
    assert!(!e.con_clave);

    let (p, h) = http_de_una(
        b"HTTP/1.1 200 OK\r\nContent-Length: 39\r\n\r\n{\"files\": [\"uploads/2026-11-08/a.png\"]}",
    );
    let rutas = cliente_de(p)
        .subir(&[("a.png".into(), b"\x89PNG".to_vec())])
        .unwrap();
    let pedido = String::from_utf8_lossy(&h.join().unwrap()).to_string();
    assert!(pedido.starts_with("POST /api/upload HTTP/1.1\r\n"));
    assert!(pedido.contains("Content-Type: multipart/form-data; boundary=----PinDesk"));
    assert!(pedido.contains("name=\"files\"; filename=\"a.png\""));
    assert_eq!(rutas, vec!["uploads/2026-11-08/a.png"]);

    let (p, h) = http_de_una(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n%PDF");
    let datos = cliente_de(p).bajar("reports/Informe final.pdf").unwrap();
    assert!(
        String::from_utf8(h.join().unwrap())
            .unwrap()
            .starts_with("GET /files/reports/Informe%20final.pdf HTTP/1.1")
    );
    assert_eq!(datos, b"%PDF");
}

#[test]
fn caso_negativo_otro_servidor_un_401_y_rutas_de_fuera() {
    let (p, h) = http_de_una(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
    assert!(
        cliente_de(p).estado().is_err(),
        "un servidor que no es PixAgent"
    );
    h.join().unwrap();
    let (p, h) = http_de_una(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
    let e = cliente_de(p).estado().unwrap_err();
    assert!(e.to_string().contains("token"), "{e}");
    h.join().unwrap();
    // Nada de fuera del workspace, ni lo subido: ni se pide.
    let c = cliente_de(1);
    assert!(c.bajar("../secreto.txt").is_err());
    assert!(c.bajar("uploads/x.png").is_err());
    assert!(c.subir(&[]).unwrap().is_empty());
}

/// **Contra el PixAgent de verdad** (su `create_app` con un modelo de
/// mentira: ver docs/integraciones.md, «Probar con PixAgent»). Con
/// `PIXAGENT_PRUEBA=127.0.0.1:8799`.
#[test]
#[ignore]
fn con_el_pixagent_de_verdad() {
    let Ok(dir) = std::env::var("PIXAGENT_PRUEBA") else {
        eprintln!("sin PIXAGENT_PRUEBA");
        return;
    };
    let (h, p) = dir.rsplit_once(':').unwrap();
    let c = Cliente {
        anfitrion: h.into(),
        puerto: p.parse().unwrap(),
        token: std::env::var("PIXAGENT_PRUEBA_TOKEN").ok(),
        espera: Duration::from_secs(10),
        latido: Duration::from_secs(5),
    };
    let e = c.estado().unwrap();
    eprintln!("PixAgent {} ({})", e.version, e.permisos.texto());
    let subidos = c
        .subir(&[(
            "captura de PinDesk.png".into(),
            b"\x89PNG\r\n\x1a\nno es png".to_vec(),
        )])
        .unwrap();
    assert!(subidos[0].starts_with("uploads/"), "{subidos:?}");
    let mut oy = Apunta::default();
    let r = c
        .tarea("Prueba de PinDesk: escribe el resultado", &subidos, &mut oy)
        .unwrap();
    eprintln!("{r:#?}\npermisos: {:#?}", oy.permisos);
    assert!(!r.sesion.is_empty());
    assert_eq!(oy.permisos.len(), 1, "la shell pide permiso (modo auto)");
    assert_eq!(oy.permisos[0].herramienta, "run_shell");
    assert!(
        r.archivos.iter().any(|a| a == "outputs/resultado.md"),
        "{r:?}"
    );
    let datos = c.bajar("outputs/resultado.md").unwrap();
    assert!(String::from_utf8_lossy(&datos).contains("PinDesk"));
    assert!(r.texto.contains("resultado"), "{}", r.texto);
}
