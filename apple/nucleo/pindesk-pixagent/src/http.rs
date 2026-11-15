//! **HTTP/1.1 minimo** para hablar con el PixAgent de este equipo: una
//! peticion por conexion (`Connection: close`), sin TLS (escucha en
//! `127.0.0.1`), con el cuerpo por `Content-Length`, por trozos
//! (`chunked`) o hasta que se cierra. Armar la peticion y leer la respuesta
//! es puro y se prueba sin red; [`pedir`] es lo unico que toca un socket.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Lo que contesto el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respuesta {
    pub estado: u16,
    /// Las cabeceras, con el nombre en minusculas.
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn cabecera(&self, nombre: &str) -> Option<&str> {
        let n = nombre.to_ascii_lowercase();
        self.cabeceras
            .iter()
            .find(|(k, _)| *k == n)
            .map(|(_, v)| v.as_str())
    }

    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.cuerpo).into_owned()
    }
}

/// Tope de lo que se lee de una respuesta (un PDF de un informe largo cabe
/// de sobra; una respuesta sin fin, no).
pub const TOPE_CUERPO: usize = 512 * 1024 * 1024;

/// Donde acaban las cabeceras (`\r\n\r\n`), si ya llegaron.
pub fn fin_de_cabeceras(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

/// **Lee la linea de estado y las cabeceras.** `None` si no es HTTP.
pub fn leer_cabeceras(b: &[u8]) -> Option<(u16, Vec<(String, String)>)> {
    let texto = std::str::from_utf8(b).ok()?;
    let mut lineas = texto.split("\r\n");
    let estado = lineas.next()?;
    let mut partes = estado.splitn(3, ' ');
    if !partes.next()?.starts_with("HTTP/1.") {
        return None;
    }
    let codigo = partes.next()?.parse::<u16>().ok()?;
    let mut cabeceras = Vec::new();
    for l in lineas {
        if l.is_empty() {
            continue;
        }
        let (k, v) = l.split_once(':')?;
        cabeceras.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    Some((codigo, cabeceras))
}

/// Deshace `Transfer-Encoding: chunked`. `None` si esta cortado o roto.
pub fn sin_trozos(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let fin = b.windows(2).position(|w| w == b"\r\n")?;
        let linea = std::str::from_utf8(&b[..fin]).ok()?;
        let tam = usize::from_str_radix(linea.split(';').next()?.trim(), 16).ok()?;
        b = &b[fin + 2..];
        if tam == 0 {
            return Some(out);
        }
        if b.len() < tam + 2 || out.len() + tam > TOPE_CUERPO {
            return None;
        }
        out.extend_from_slice(&b[..tam]);
        b = &b[tam + 2..];
    }
}

/// **Lee una respuesta entera** (lo recibido hasta que el servidor cerro).
pub fn leer_respuesta(b: &[u8]) -> Result<Respuesta, String> {
    let fin = fin_de_cabeceras(b).ok_or("la respuesta no trae cabeceras")?;
    let (estado, cabeceras) = leer_cabeceras(&b[..fin]).ok_or("la respuesta no es HTTP")?;
    let mut r = Respuesta {
        estado,
        cabeceras,
        cuerpo: Vec::new(),
    };
    let resto = &b[fin..];
    r.cuerpo = if r
        .cabecera("transfer-encoding")
        .is_some_and(|t| t.to_ascii_lowercase().contains("chunked"))
    {
        sin_trozos(resto).ok_or("la respuesta por trozos llego cortada")?
    } else if let Some(n) = r.cabecera("content-length") {
        let n: usize = n.parse().map_err(|_| "Content-Length raro")?;
        if resto.len() < n {
            return Err(format!("llegaron {} de {n} bytes", resto.len()));
        }
        resto[..n].to_vec()
    } else {
        resto.to_vec()
    };
    Ok(r)
}

/// **Codifica una ruta del workspace para la URL** (`/files/<ruta>`): cada
/// trozo en `%XX` salvo letras, cifras y `-_.~`, y las barras como `/`.
pub fn codificar_ruta(rel: &str) -> String {
    rel.split(['/', '\\'])
        .map(codificar)
        .collect::<Vec<_>>()
        .join("/")
}

/// Todo lo que no sea letra, cifra o `-_.~`, en `%XX` (los bytes UTF-8).
pub fn codificar(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// **La cabecera de una peticion**: `metodo ruta`, `Host`, `Connection:
/// close`, el token como `Bearer` si hay, y las demas.
pub fn cabecera_de_peticion(
    metodo: &str,
    ruta: &str,
    anfitrion: &str,
    puerto: u16,
    token: Option<&str>,
    otras: &[(&str, String)],
) -> String {
    let mut s = format!(
        "{metodo} {ruta} HTTP/1.1\r\nHost: {anfitrion}:{puerto}\r\nUser-Agent: PinDesk\r\nAccept: */*\r\nConnection: close\r\n"
    );
    if let Some(t) = token {
        s.push_str(&format!("Authorization: Bearer {t}\r\n"));
    }
    for (k, v) in otras {
        s.push_str(&format!("{k}: {v}\r\n"));
    }
    s.push_str("\r\n");
    s
}

/// Un nombre de fichero que se puede poner entre comillas en el multipart
/// (sin comillas, barras ni saltos; lo demas lo limpia el servidor igual).
fn nombre_seguro(n: &str) -> String {
    let n: String = n
        .chars()
        .map(|c| {
            if c.is_control() || "\"\\/".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    if n.trim().is_empty() {
        "archivo".into()
    } else {
        n
    }
}

/// **El cuerpo `multipart/form-data`** de `/api/upload`: un campo `files`
/// por fichero. Devuelve el `Content-Type` y el cuerpo.
pub fn multipart(separador: &str, ficheros: &[(String, Vec<u8>)]) -> (String, Vec<u8>) {
    let mut c = Vec::new();
    for (nombre, datos) in ficheros {
        c.extend_from_slice(
            format!(
                "--{separador}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
                nombre_seguro(nombre)
            )
            .as_bytes(),
        );
        c.extend_from_slice(datos);
        c.extend_from_slice(b"\r\n");
    }
    c.extend_from_slice(format!("--{separador}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={separador}"), c)
}

/// Por que no se pudo hablar con el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// No se pudo conectar (no esta abierto) o se corto.
    Red(String),
    /// Contesto, pero no lo que se esperaba.
    Respuesta(String),
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::Red(e) => write!(f, "{e}"),
            Fallo::Respuesta(e) => write!(f, "{e}"),
        }
    }
}

/// Conecta con `anfitrion:puerto` en `espera` como mucho.
pub fn conectar(anfitrion: &str, puerto: u16, espera: Duration) -> Result<TcpStream, Fallo> {
    let dir = (anfitrion, puerto)
        .to_socket_addrs()
        .map_err(|e| Fallo::Red(e.to_string()))?
        .next()
        .ok_or_else(|| Fallo::Red(format!("{anfitrion} no tiene direccion")))?;
    let s = TcpStream::connect_timeout(&dir, espera).map_err(|e| Fallo::Red(e.to_string()))?;
    let _ = s.set_nodelay(true);
    Ok(s)
}

/// **Una peticion entera**: se manda la cabecera y el cuerpo, se lee hasta
/// que el servidor cierra y se lee la respuesta. `espera` vale para
/// conectar y para cada lectura.
#[allow(clippy::too_many_arguments)]
pub fn pedir(
    anfitrion: &str,
    puerto: u16,
    token: Option<&str>,
    metodo: &str,
    ruta: &str,
    tipo: Option<&str>,
    cuerpo: &[u8],
    espera: Duration,
) -> Result<Respuesta, Fallo> {
    let mut s = conectar(anfitrion, puerto, espera)?;
    let _ = s.set_read_timeout(Some(espera));
    let _ = s.set_write_timeout(Some(espera));
    let mut otras = Vec::new();
    if let Some(t) = tipo {
        otras.push(("Content-Type", t.to_string()));
    }
    if metodo != "GET" || !cuerpo.is_empty() {
        otras.push(("Content-Length", cuerpo.len().to_string()));
    }
    let cab = cabecera_de_peticion(metodo, ruta, anfitrion, puerto, token, &otras);
    let red = |e: std::io::Error| Fallo::Red(e.to_string());
    s.write_all(cab.as_bytes()).map_err(red)?;
    s.write_all(cuerpo).map_err(red)?;
    s.flush().map_err(red)?;
    let mut todo = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = s.read(&mut buf).map_err(red)?;
        if n == 0 {
            break;
        }
        todo.extend_from_slice(&buf[..n]);
        if todo.len() > TOPE_CUERPO {
            return Err(Fallo::Respuesta("la respuesta es demasiado grande".into()));
        }
    }
    leer_respuesta(&todo).map_err(Fallo::Respuesta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_respuesta_con_content_length() {
        let r = leer_respuesta(
            b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nContent-Length: 11\r\n\r\n{\"ok\":true}",
        )
        .unwrap();
        assert_eq!(r.estado, 200);
        assert_eq!(r.cabecera("Content-Type"), Some("application/json"));
        assert_eq!(r.texto(), "{\"ok\":true}");
    }

    #[test]
    fn una_respuesta_por_trozos_y_otra_hasta_el_cierre() {
        let r = leer_respuesta(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nHola\r\n6;x=y\r\n mundo\r\n0\r\n\r\n",
        )
        .unwrap();
        assert_eq!(r.texto(), "Hola mundo");
        let r = leer_respuesta(b"HTTP/1.0 404 Not Found\r\n\r\nno esta").unwrap();
        assert_eq!((r.estado, r.texto().as_str()), (404, "no esta"));
    }

    #[test]
    fn caso_negativo_respuestas_rotas() {
        assert!(leer_respuesta(b"").is_err());
        assert!(leer_respuesta(b"SSH-2.0-OpenSSH\r\n\r\n").is_err());
        assert!(leer_respuesta(b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\ncorto").is_err());
        assert!(
            leer_respuesta(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n10\r\nmuy poco")
                .is_err()
        );
        assert!(leer_respuesta(b"HTTP/1.1 abc OK\r\n\r\n").is_err());
    }

    #[test]
    fn las_rutas_del_workspace_en_la_url() {
        assert_eq!(codificar_ruta("plans/plano.png"), "plans/plano.png");
        assert_eq!(
            codificar_ruta("reports/Informe de obra ñ.pdf"),
            "reports/Informe%20de%20obra%20%C3%B1.pdf"
        );
        assert_eq!(
            codificar_ruta(r"outputs\a?b#c.txt"),
            "outputs/a%3Fb%23c.txt"
        );
    }

    #[test]
    fn la_peticion_y_el_multipart() {
        let c = cabecera_de_peticion(
            "POST",
            "/api/upload",
            "127.0.0.1",
            8765,
            Some("tok"),
            &[("Content-Length", "3".into())],
        );
        assert!(c.starts_with("POST /api/upload HTTP/1.1\r\nHost: 127.0.0.1:8765\r\n"));
        assert!(c.contains("Authorization: Bearer tok\r\n"));
        assert!(c.contains("Connection: close\r\n"));
        assert!(c.ends_with("Content-Length: 3\r\n\r\n"));
        let (tipo, cuerpo) = multipart(
            "XYZ",
            &[
                ("captura \"1\".png".into(), b"PNG".to_vec()),
                ("".into(), b"x".to_vec()),
            ],
        );
        assert_eq!(tipo, "multipart/form-data; boundary=XYZ");
        let t = String::from_utf8(cuerpo).unwrap();
        assert!(t.starts_with("--XYZ\r\nContent-Disposition: form-data; name=\"files\"; filename=\"captura _1_.png\"\r\n"));
        assert!(t.contains("\r\n\r\nPNG\r\n--XYZ\r\n"));
        assert!(t.contains("filename=\"archivo\""));
        assert!(t.ends_with("--XYZ--\r\n"));
    }

    #[test]
    fn caso_negativo_nadie_escucha() {
        // Un puerto que se acaba de soltar: nadie contesta.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        drop(l);
        let r = pedir(
            "127.0.0.1",
            p,
            None,
            "GET",
            "/api/status",
            None,
            b"",
            Duration::from_millis(500),
        );
        assert!(matches!(r, Err(Fallo::Red(_))));
    }
}
