//! **Un cliente WebSocket minimo** (RFC 6455) para `/ws` de PixAgent: el
//! saludo HTTP con su `Sec-WebSocket-Accept` comprobado, tramas de texto
//! enmascaradas (lo exige a los clientes), y al recibir: mensajes en varios
//! trozos, `ping` (se contesta `pong`) y `close`. Sin extensiones (no se
//! pide `permessage-deflate`, asi el servidor no comprime).
//!
//! Lo que llega se guarda en un bufer propio y la trama se saca de ahi
//! ([`sacar_trama`], puro): si se acaba la espera a mitad de una trama no
//! se pierde nada, sigue en el bufer para la siguiente vuelta.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::http::{self, Fallo};

/// El GUID de la RFC 6455 para la respuesta al saludo.
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Lo mas largo que se acepta en un mensaje (los eventos de PixAgent son
/// JSON pequenos; el texto de una herramienta va recortado a 3000).
pub const TOPE_MENSAJE: usize = 16 * 1024 * 1024;

/// El `Sec-WebSocket-Accept` que tiene que devolver el servidor.
pub fn aceptacion(clave: &str) -> String {
    crate::base64(&crate::sha1::sha1(format!("{clave}{GUID}").as_bytes()))
}

/// Los codigos de trama.
pub mod op {
    pub const SIGUE: u8 = 0x0;
    pub const TEXTO: u8 = 0x1;
    pub const BINARIO: u8 = 0x2;
    pub const CIERRE: u8 = 0x8;
    pub const PING: u8 = 0x9;
    pub const PONG: u8 = 0xA;
}

/// **Una trama de cliente**: `fin` puesto, enmascarada con `mascara`.
pub fn trama(codigo: u8, datos: &[u8], mascara: [u8; 4]) -> Vec<u8> {
    let mut t = Vec::with_capacity(datos.len() + 14);
    t.push(0x80 | (codigo & 0x0F));
    let n = datos.len();
    if n < 126 {
        t.push(0x80 | n as u8);
    } else if n <= 0xFFFF {
        t.push(0x80 | 126);
        t.extend_from_slice(&(n as u16).to_be_bytes());
    } else {
        t.push(0x80 | 127);
        t.extend_from_slice(&(n as u64).to_be_bytes());
    }
    t.extend_from_slice(&mascara);
    t.extend(datos.iter().enumerate().map(|(i, b)| b ^ mascara[i % 4]));
    t
}

/// Una trama recibida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trama {
    pub fin: bool,
    pub codigo: u8,
    pub datos: Vec<u8>,
}

/// **Saca la primera trama entera de `buf`** (y la quita de el). `Ok(None)`
/// si aun no ha llegado entera; `Err` si es mas larga que [`TOPE_MENSAJE`].
/// Acepta tramas enmascaradas o no (un servidor no deberia, pero no
/// cuesta).
pub fn sacar_trama(buf: &mut Vec<u8>) -> Result<Option<Trama>, String> {
    if buf.len() < 2 {
        return Ok(None);
    }
    let fin = buf[0] & 0x80 != 0;
    let codigo = buf[0] & 0x0F;
    let con_mascara = buf[1] & 0x80 != 0;
    let mut n = u64::from(buf[1] & 0x7F);
    let mut i = 2;
    if n == 126 {
        if buf.len() < 4 {
            return Ok(None);
        }
        n = u64::from(u16::from_be_bytes([buf[2], buf[3]]));
        i = 4;
    } else if n == 127 {
        if buf.len() < 10 {
            return Ok(None);
        }
        let mut b = [0u8; 8];
        b.copy_from_slice(&buf[2..10]);
        n = u64::from_be_bytes(b);
        i = 10;
    }
    if n > TOPE_MENSAJE as u64 {
        return Err(format!("una trama de {n} bytes"));
    }
    let n = n as usize;
    let mascara = if con_mascara {
        if buf.len() < i + 4 {
            return Ok(None);
        }
        let m = [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]];
        i += 4;
        Some(m)
    } else {
        None
    };
    if buf.len() < i + n {
        return Ok(None);
    }
    let mut datos: Vec<u8> = buf[i..i + n].to_vec();
    if let Some(m) = mascara {
        for (k, b) in datos.iter_mut().enumerate() {
            *b ^= m[k % 4];
        }
    }
    buf.drain(..i + n);
    Ok(Some(Trama { fin, codigo, datos }))
}

/// Lo que da [`WebSocket::recibir`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recibido {
    Texto(String),
    /// Se acabo la espera sin un mensaje entero.
    Nada,
    /// El servidor cerro.
    Cerrado,
}

/// Un WebSocket abierto.
pub struct WebSocket {
    flujo: TcpStream,
    buf: Vec<u8>,
    /// Los trozos de un mensaje partido.
    partido: Vec<u8>,
}

impl WebSocket {
    /// **Abre** `ws://anfitrion:puerto<ruta>`. `espera` vale para conectar,
    /// para el saludo y despues para cada [`WebSocket::recibir`].
    pub fn conectar(
        anfitrion: &str,
        puerto: u16,
        ruta: &str,
        espera: Duration,
    ) -> Result<WebSocket, Fallo> {
        let mut flujo = http::conectar(anfitrion, puerto, espera)?;
        let red = |e: std::io::Error| Fallo::Red(e.to_string());
        flujo.set_read_timeout(Some(espera)).map_err(red)?;
        flujo.set_write_timeout(Some(espera)).map_err(red)?;
        let clave = crate::base64(&crate::azar());
        let saludo = format!(
            "GET {ruta} HTTP/1.1\r\nHost: {anfitrion}:{puerto}\r\nUser-Agent: PinDesk\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {clave}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        flujo.write_all(saludo.as_bytes()).map_err(red)?;
        let mut buf = Vec::new();
        let mut trozo = [0u8; 4096];
        let fin = loop {
            if let Some(f) = http::fin_de_cabeceras(&buf) {
                break f;
            }
            if buf.len() > 64 * 1024 {
                return Err(Fallo::Respuesta("el saludo no acaba".into()));
            }
            let n = flujo.read(&mut trozo).map_err(red)?;
            if n == 0 {
                return Err(Fallo::Red("cerro la conexion en el saludo".into()));
            }
            buf.extend_from_slice(&trozo[..n]);
        };
        let (estado, cabeceras) = http::leer_cabeceras(&buf[..fin])
            .ok_or_else(|| Fallo::Respuesta("el saludo no es HTTP".into()))?;
        if estado != 101 {
            return Err(Fallo::Respuesta(format!("el saludo contesto {estado}")));
        }
        let acepta = cabeceras
            .iter()
            .find(|(k, _)| k == "sec-websocket-accept")
            .map(|(_, v)| v.as_str());
        if acepta != Some(aceptacion(&clave).as_str()) {
            return Err(Fallo::Respuesta("Sec-WebSocket-Accept no cuadra".into()));
        }
        // Lo que llegara pegado al saludo ya es de las tramas.
        buf.drain(..fin);
        Ok(WebSocket {
            flujo,
            buf,
            partido: Vec::new(),
        })
    }

    fn mandar(&mut self, codigo: u8, datos: &[u8]) -> Result<(), Fallo> {
        let mut m = [0u8; 4];
        m.copy_from_slice(&crate::azar()[..4]);
        self.flujo
            .write_all(&trama(codigo, datos, m))
            .map_err(|e| Fallo::Red(e.to_string()))
    }

    /// La espera de cada [`WebSocket::recibir`] desde ahora.
    pub fn poner_espera(&self, espera: Duration) -> Result<(), Fallo> {
        self.flujo
            .set_read_timeout(Some(espera))
            .map_err(|e| Fallo::Red(e.to_string()))
    }

    /// Manda un mensaje de texto.
    pub fn enviar(&mut self, texto: &str) -> Result<(), Fallo> {
        self.mandar(op::TEXTO, texto.as_bytes())
    }

    /// Lo cierra con un «adios» normal (1000).
    pub fn cerrar(mut self) {
        let _ = self.mandar(op::CIERRE, &1000u16.to_be_bytes());
    }

    /// **Espera un mensaje de texto** (lo que dure la espera de
    /// [`WebSocket::conectar`]). Contesta los `ping` sin decir nada.
    pub fn recibir(&mut self) -> Result<Recibido, Fallo> {
        let mut trozo = vec![0u8; 64 * 1024];
        loop {
            while let Some(t) = sacar_trama(&mut self.buf).map_err(Fallo::Respuesta)? {
                match t.codigo {
                    op::PING => self.mandar(op::PONG, &t.datos)?,
                    op::PONG => {}
                    op::CIERRE => return Ok(Recibido::Cerrado),
                    op::TEXTO | op::BINARIO | op::SIGUE => {
                        if self.partido.len() + t.datos.len() > TOPE_MENSAJE {
                            return Err(Fallo::Respuesta("un mensaje demasiado largo".into()));
                        }
                        self.partido.extend_from_slice(&t.datos);
                        if t.fin {
                            let m = std::mem::take(&mut self.partido);
                            return Ok(Recibido::Texto(String::from_utf8_lossy(&m).into_owned()));
                        }
                    }
                    _ => {}
                }
            }
            match self.flujo.read(&mut trozo) {
                Ok(0) => return Ok(Recibido::Cerrado),
                Ok(n) => self.buf.extend_from_slice(&trozo[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Ok(Recibido::Nada);
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(Fallo::Red(e.to_string())),
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_aceptacion_del_ejemplo_de_la_rfc() {
        assert_eq!(
            aceptacion("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn una_trama_va_y_vuelve_con_cualquier_largo() {
        for n in [0usize, 5, 125, 126, 300, 65_535, 70_000] {
            let datos: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let mut buf = trama(op::TEXTO, &datos, [1, 2, 3, 4]);
            assert!(buf[1] & 0x80 != 0, "los clientes enmascaran");
            let t = sacar_trama(&mut buf).unwrap().unwrap();
            assert!(t.fin);
            assert_eq!(t.codigo, op::TEXTO);
            assert_eq!(t.datos, datos, "{n}");
            assert!(buf.is_empty());
        }
    }

    #[test]
    fn una_trama_a_medias_espera_y_dos_seguidas_salen_en_orden() {
        // Como las manda el servidor: sin mascara.
        let mut entera = vec![0x81, 5];
        entera.extend_from_slice(b"Hola!");
        entera.extend_from_slice(&[0x89, 0]); // un ping vacio
        let mut buf = entera[..4].to_vec();
        assert_eq!(sacar_trama(&mut buf).unwrap(), None);
        assert_eq!(buf.len(), 4, "no se pierde lo que llego");
        buf.extend_from_slice(&entera[4..]);
        let t = sacar_trama(&mut buf).unwrap().unwrap();
        assert_eq!(t.datos, b"Hola!");
        let t = sacar_trama(&mut buf).unwrap().unwrap();
        assert_eq!(t.codigo, op::PING);
        assert_eq!(sacar_trama(&mut buf).unwrap(), None);
    }

    #[test]
    fn caso_negativo_una_trama_enorme_se_rechaza() {
        let mut buf = vec![0x81, 127];
        buf.extend_from_slice(&(u64::MAX).to_be_bytes());
        assert!(sacar_trama(&mut buf).is_err());
    }
}
