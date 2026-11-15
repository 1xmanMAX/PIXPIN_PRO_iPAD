//! **Un HTTP/1.1 minimo hacia este mismo equipo** (`http://127.0.0.1:…`):
//! el transporte de las pruebas de punta a punta contra la nube de
//! referencia, y el de un PinDesk sin WinHTTP. Solo `http://` y solo hacia
//! `127.0.0.1` o `localhost`: una llave nunca sale sin cifrar a la red. En
//! Windows la app usa WinHTTP (`pindesk_ia::nube::http`), con TLS.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use super::cliente::{Contestado, LIMITE_EN_MEMORIA, Transporte};

/// El transporte hacia este equipo.
pub struct HttpLocal;

/// `(servidor, puerto, ruta)` de una direccion `http://` local.
pub fn partir(url: &str) -> Option<(String, u16, String)> {
    let resto = url.strip_prefix("http://")?;
    let (anfitrion, ruta) = match resto.find('/') {
        Some(i) => (&resto[..i], &resto[i..]),
        None => (resto, "/"),
    };
    let (servidor, puerto) = match anfitrion.rsplit_once(':') {
        Some((s, p)) => (s, p.parse().ok()?),
        None => (anfitrion, 80),
    };
    matches!(servidor, "127.0.0.1" | "localhost")
        .then(|| (servidor.to_string(), puerto, ruta.to_string()))
}

fn leer_troceado(r: &mut impl BufRead, salida: &mut dyn Write) -> std::io::Result<()> {
    let mut trozo = Vec::new();
    loop {
        let mut linea = String::new();
        r.read_line(&mut linea)?;
        let n = usize::from_str_radix(linea.trim().split(';').next().unwrap_or("0"), 16)
            .map_err(std::io::Error::other)?;
        if n == 0 {
            let mut fin = String::new();
            let _ = r.read_line(&mut fin);
            return Ok(());
        }
        // Un trozo cada vez (como mucho 1 MB de golpe, diga lo que diga el
        // servidor): nunca la respuesta entera.
        let mut quedan = n;
        while quedan > 0 {
            let k = quedan.min(1024 * 1024);
            trozo.resize(k, 0);
            r.read_exact(&mut trozo)?;
            salida.write_all(&trozo)?;
            quedan -= k;
        }
        let mut crlf = [0u8; 2];
        r.read_exact(&mut crlf)?;
    }
}

/// Lo que va en el cuerpo de una peticion.
enum Cuerpo<'a> {
    Bytes(&'a [u8]),
    Lector(&'a mut dyn Read, u64),
}

/// Como viene el cuerpo de una respuesta.
struct Cabecera {
    codigo: u16,
    largo: Option<u64>,
    troceado: bool,
}

/// Manda la peticion y lee la cabecera de la respuesta.
fn abrir(
    metodo: &str,
    url: &str,
    cabeceras: &[(&'static str, String)],
    cuerpo: Cuerpo<'_>,
    tiempo: Duration,
) -> Result<(BufReader<TcpStream>, Cabecera), String> {
    let (servidor, puerto, ruta) =
        partir(url).ok_or_else(|| format!("solo http:// hacia este equipo: {url}"))?;
    let mut s = TcpStream::connect((servidor.as_str(), puerto)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(tiempo))
        .map_err(|e| e.to_string())?;
    let largo = match &cuerpo {
        Cuerpo::Bytes(b) => b.len() as u64,
        Cuerpo::Lector(_, n) => *n,
    };
    let mut cab = format!(
        "{metodo} {ruta} HTTP/1.1\r\nHost: {servidor}:{puerto}\r\nConnection: close\r\nContent-Length: {largo}\r\n"
    );
    for (k, v) in cabeceras {
        cab.push_str(&format!("{k}: {v}\r\n"));
    }
    cab.push_str("\r\n");
    s.write_all(cab.as_bytes()).map_err(|e| e.to_string())?;
    match cuerpo {
        Cuerpo::Bytes(b) => s.write_all(b).map_err(|e| e.to_string())?,
        Cuerpo::Lector(r, n) => {
            let hecho = std::io::copy(&mut r.take(n), &mut s).map_err(|e| e.to_string())?;
            if hecho != n {
                return Err("el cuerpo se acorto mientras se mandaba".into());
            }
        }
    }
    let mut r = BufReader::new(s);
    let mut linea = String::new();
    r.read_line(&mut linea).map_err(|e| e.to_string())?;
    let codigo: u16 = linea
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| format!("respuesta rara: {linea}"))?;
    let mut largo = None;
    let mut troceado = false;
    loop {
        let mut l = String::new();
        r.read_line(&mut l).map_err(|e| e.to_string())?;
        let l = l.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "content-length" {
                largo = v.parse::<u64>().ok();
            } else if k == "transfer-encoding" && v.eq_ignore_ascii_case("chunked") {
                troceado = true;
            }
        }
    }
    Ok((
        r,
        Cabecera {
            codigo,
            largo,
            troceado,
        },
    ))
}

/// Lee el cuerpo de la respuesta a `salida`.
fn leer_cuerpo(
    r: &mut BufReader<TcpStream>,
    c: &Cabecera,
    salida: &mut dyn Write,
) -> std::io::Result<()> {
    if c.troceado {
        leer_troceado(r, salida)
    } else if let Some(n) = c.largo {
        let hecho = std::io::copy(&mut r.take(n), salida)?;
        if hecho != n {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    } else {
        std::io::copy(r, salida).map(|_| ())
    }
}

/// La respuesta entera en memoria, como mucho [LIMITE_EN_MEMORIA].
fn en_memoria(r: &mut BufReader<TcpStream>, c: &Cabecera) -> Result<Vec<u8>, String> {
    let mut cuerpo = Vec::new();
    leer_cuerpo(r, c, &mut Tope(&mut cuerpo)).map_err(|e| e.to_string())?;
    Ok(cuerpo)
}

impl Transporte for HttpLocal {
    fn enviar(
        &self,
        metodo: &str,
        url: &str,
        cabeceras: &[(&'static str, String)],
        cuerpo: &[u8],
        tiempo: Duration,
    ) -> Result<Contestado, String> {
        let (mut r, c) = abrir(metodo, url, cabeceras, Cuerpo::Bytes(cuerpo), tiempo)?;
        let cuerpo = if metodo == "HEAD" {
            Vec::new()
        } else {
            en_memoria(&mut r, &c)?
        };
        Ok(Contestado {
            codigo: c.codigo,
            cuerpo,
        })
    }

    fn subir_desde(
        &self,
        metodo: &str,
        url: &str,
        cabeceras: &[(&'static str, String)],
        fuente: &mut dyn Read,
        largo: u64,
        tiempo: Duration,
    ) -> Result<Contestado, String> {
        let (mut r, c) = abrir(
            metodo,
            url,
            cabeceras,
            Cuerpo::Lector(fuente, largo),
            tiempo,
        )?;
        let cuerpo = en_memoria(&mut r, &c)?;
        Ok(Contestado {
            codigo: c.codigo,
            cuerpo,
        })
    }

    fn bajar_en(
        &self,
        url: &str,
        cabeceras: &[(&'static str, String)],
        destino: &mut dyn Write,
        tiempo: Duration,
    ) -> Result<Contestado, String> {
        let (mut r, c) = abrir("GET", url, cabeceras, Cuerpo::Bytes(&[]), tiempo)?;
        let cuerpo = if (200..300).contains(&c.codigo) {
            leer_cuerpo(&mut r, &c, destino).map_err(|e| e.to_string())?;
            Vec::new()
        } else {
            en_memoria(&mut r, &c)?
        };
        Ok(Contestado {
            codigo: c.codigo,
            cuerpo,
        })
    }
}

/// Un `Vec` que no pasa de [LIMITE_EN_MEMORIA].
struct Tope<'a>(&'a mut Vec<u8>);

impl Write for Tope<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.0.len() + b.len() > LIMITE_EN_MEMORIA {
            return Err(std::io::Error::other(format!(
                "la respuesta pasa de {} MB",
                LIMITE_EN_MEMORIA / (1024 * 1024)
            )));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_hacia_este_equipo() {
        assert_eq!(
            partir("http://127.0.0.1:3000/nube/api/v1/hola"),
            Some(("127.0.0.1".into(), 3000, "/nube/api/v1/hola".into()))
        );
        assert_eq!(partir("http://obra.ejemplo.com/x"), None);
        assert_eq!(partir("https://127.0.0.1/x"), None);
    }

    #[test]
    fn lee_una_respuesta_troceada() {
        let mut r = std::io::Cursor::new(b"4\r\nhola\r\n1\r\n!\r\n0\r\n\r\n".to_vec());
        let mut v = Vec::new();
        leer_troceado(&mut r, &mut v).unwrap();
        assert_eq!(v, b"hola!");
    }
}
