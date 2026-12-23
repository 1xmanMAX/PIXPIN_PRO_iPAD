//! El canal cifrado: saludo, claves de sesion y tramos.
//!
//! El mismo cable que `sincro/Canal.kt` de PinDesk Android. Nada de esto se
//! puede «mejorar» por libre: cambiar un orden, un tamano o un rotulo deja de
//! entenderse con el movil, que es justo lo que se quiere evitar.
//!
//! Como va: los dos lados escriben a la vez `PXS1` y 32 bytes al azar, y de
//! ahi salen dos claves, una por sentido. A partir del saludo todo va cifrado
//! con AES-256-GCM. **El codigo del grupo no viaja**: si el otro tiene otro
//! codigo, su primer tramo no descifra, y eso es toda la autenticacion. Por
//! eso un fallo de descifrado hay que contarlo como «el otro tiene otro
//! codigo» y no como un fallo de red.

use std::io::{Read, Write};

use aes_gcm::aead::{Aead, AeadInPlace, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};

use crate::codigo::hmac;

/// Los cuatro bytes con los que empieza todo. La `1` es la version del
/// saludo, que no es la del protocolo.
pub const MAGIA: &[u8; 4] = b"PXS1";
/// Lo que mide el numero al azar de cada lado.
pub const NONCE: usize = 32;
/// Lo mas grande que se admite en un tramo: 64 MiB. Un numero mayor solo
/// puede venir de basura, o de alguien que quiere que reservemos memoria.
pub const TOPE_DE_MENSAJE: usize = 64 << 20;
/// Lo que GCM pone detras de lo cifrado para saber que nadie lo toco.
const ETIQUETA: usize = 16;
/// Lo mas grande que se manda de una vez al trocear un archivo: 1 MiB.
pub const TOPE_DE_TRAMO: usize = 1 << 20;

/// **El bit del tipo que dice «lo de dentro va con Deflate»** (dic-2026,
/// `Canal.COMPRIMIDO_BIT` de Android, `comprimido1`). Los tipos de verdad son
/// pequenos (1, 2): `0x41` es un JSON comprimido y `0x42` un trozo. Un
/// aparato que no sabe de esto nunca lo recibe: solo se manda a quien dijo
/// [crate::COMPRIMIDO] en el saludo. Recibirlo se sabe siempre.
pub const COMPRIMIDO_BIT: u8 = 0x40;
/// Menos que esto no se comprime: lo que se ahorra no paga la vuelta.
pub const MINIMO_PARA_COMPRIMIR: usize = 128;
/// Nivel 1 de Deflate, como Android: deja el JSON de la sincronizacion en el
/// 33-44 % (el 6, en el 31-39 %) y comprime de 2 a 4 veces mas rapido, que
/// en un movil de gama baja es lo que cuenta (`docs/compresion.md` alli).
pub const NIVEL_DE_COMPRESION: u32 = 1;

/// De que es un tramo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    /// Una peticion o una respuesta, en JSON UTF-8.
    Json,
    /// Un trozo de archivo, en crudo.
    Trozo,
}

impl Tipo {
    pub fn byte(self) -> u8 {
        match self {
            Tipo::Json => 1,
            Tipo::Trozo => 2,
        }
    }

    pub fn de_byte(b: u8) -> Option<Tipo> {
        match b {
            1 => Some(Tipo::Json),
            2 => Some(Tipo::Trozo),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ErrorCanal {
    #[error("no se pudo hablar con el otro aparato: {0}")]
    Io(#[from] std::io::Error),
    /// Lo que llego no empieza por `PXS1`: no es PinDesk.
    #[error("eso no es PinDesk")]
    NoEsPinDesk,
    /// No descifra. En la practica siempre significa lo mismo.
    #[error("el otro aparato tiene otro codigo de grupo")]
    CodigoDistinto,
    /// **Un tramo que no se descifra a mitad de conversacion** (27-oct-2026,
    /// `Canal.TramoDanado` de Android): repetido, fuera de orden o danado por
    /// el camino —cada tramo lleva su numero dentro del cifrado—. Es una
    /// conexion rota, no un aparato de otro grupo, y asi se dice.
    #[error("Llegó un trozo dañado o repetido: se corta la sincronización")]
    TramoDanado,
    #[error("tramo de {0} bytes, fuera de lo admitido")]
    TramoRaro(i32),
    #[error("tipo de tramo desconocido: {0}")]
    TipoDesconocido(u8),
    /// Un tramo con [COMPRIMIDO_BIT] que no es Deflate o se queda a medias.
    #[error("tramo comprimido dañado")]
    ComprimidoDanado,
    /// Un tramo con [COMPRIMIDO_BIT] que al descomprimirlo pasa de
    /// [TOPE_DE_MENSAJE]: nada de bombas de descompresion.
    #[error("tramo comprimido demasiado grande")]
    ComprimidoDemasiadoGrande,
    /// `Canal.NoEsMiembro`: quien llama (o a quien se llama) no esta en
    /// ningun chat compartido con este aparato.
    #[error("No compartís ningún chat")]
    NoEsMiembro,
}

/// **Una persona de un chat compartido** (`Canal.MAGIA_DE_PERSONA`).
pub const MAGIA_DE_PERSONA: &[u8; 4] = b"PXC1";
/// **Alguien que viene con una invitacion a un chat compartido**.
pub const MAGIA_DE_INVITACION: &[u8; 4] = b"PXI1";
/// Lo mas largo que se acepta como clave publica del otro: una P-256 en
/// X.509 son 91 bytes.
const TOPE_DE_CLAVE: usize = 512;

/// Las claves de una conversacion entre personas (ver
/// [Canal::entre_personas]).
pub fn claves_entre_personas(
    secreto: &[u8; 32],
    nonce_inicia: &[u8; NONCE],
    nonce_responde: &[u8; NONCE],
    clave_inicia: &[u8],
    clave_responde: &[u8],
    inicia: bool,
) -> Claves {
    let mut semilla = Vec::with_capacity(8 + NONCE * 2 + clave_inicia.len() + clave_responde.len());
    semilla.extend_from_slice(b"personas");
    semilla.extend_from_slice(nonce_inicia);
    semilla.extend_from_slice(nonce_responde);
    semilla.extend_from_slice(clave_inicia);
    semilla.extend_from_slice(clave_responde);
    let sesion = hmac(secreto, &semilla);
    let ida = hmac(&sesion, b"ida");
    let vuelta = hmac(&sesion, b"vuelta");
    if inicia {
        Claves {
            salida: ida,
            entrada: vuelta,
        }
    } else {
        Claves {
            salida: vuelta,
            entrada: ida,
        }
    }
}

/// Las dos claves de una sesion, ya repartidas por sentido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Claves {
    pub salida: [u8; 32],
    pub entrada: [u8; 32],
}

/// Reparte las claves del saludo.
///
/// `inicia` es quien abrio la conexion. Los dos derivan lo mismo y luego se
/// las reparten al reves, que es lo que hace que cada sentido tenga su clave
/// y su contador sin negociar nada.
pub fn claves_de_sesion(
    clave_grupo: &[u8; 32],
    nonce_inicia: &[u8; NONCE],
    nonce_responde: &[u8; NONCE],
    inicia: bool,
) -> Claves {
    let mut semilla = Vec::with_capacity(6 + NONCE * 2);
    semilla.extend_from_slice(b"sesion");
    semilla.extend_from_slice(nonce_inicia);
    semilla.extend_from_slice(nonce_responde);
    let sesion = hmac(clave_grupo, &semilla);
    let ida = hmac(&sesion, b"ida");
    let vuelta = hmac(&sesion, b"vuelta");
    if inicia {
        Claves {
            salida: ida,
            entrada: vuelta,
        }
    } else {
        Claves {
            salida: vuelta,
            entrada: ida,
        }
    }
}

/// El IV de un tramo: cuatro ceros y el contador, en big-endian.
///
/// El contador no se repite nunca dentro de una sesion, que es lo que GCM
/// exige para no romperse; por eso hay uno por sentido y no uno compartido.
fn iv(contador: u64) -> [u8; 12] {
    let mut v = [0u8; 12];
    v[4..].copy_from_slice(&contador.to_be_bytes());
    v
}

/// Un canal ya saludado: cifra al escribir y descifra al leer.
pub struct Canal<F> {
    flujo: F,
    claves: Claves,
    contador_salida: u64,
    contador_entrada: u64,
    /// Bytes de datos mandados y recibidos (`Canal.enviados`/`recibidos`):
    /// es lo que la pantalla cuenta al final y la velocidad de la barra.
    /// Siempre sin comprimir.
    enviados: u64,
    recibidos: u64,
    /// Lo que de verdad paso por el cable (sin el cifrado): comprimiendo,
    /// menos que `enviados`/`recibidos` (`Canal.enviadosPorElCable`).
    enviados_por_el_cable: u64,
    recibidos_por_el_cable: u64,
    /// **Comprimir lo comprimible al mandar** (`Canal.comprimir`, dic-2026):
    /// solo si los dos dijeron [crate::COMPRIMIDO] en el saludo. Con un PC o
    /// un movil de antes queda apagado y les llega lo de siempre.
    comprimir: bool,
    compresor: Option<flate2::Compress>,
    descompresor: Option<flate2::Decompress>,
}

impl<F: Read + Write> Canal<F> {
    /// Hace el saludo y devuelve el canal listo.
    ///
    /// `nonce_propio` se pasa desde fuera para poder probar esto sin azar; en
    /// la aplicacion sale de un generador criptografico.
    pub fn saludar(
        flujo: F,
        clave_grupo: &[u8; 32],
        nonce_propio: [u8; NONCE],
        inicia: bool,
    ) -> Result<Canal<F>, ErrorCanal> {
        Canal::saludar_con(flujo, clave_grupo, nonce_propio, inicia, MAGIA)
    }

    /// [Canal::saludar] con otra magia: la de una invitacion a un chat
    /// compartido ([MAGIA_DE_INVITACION]), con la clave que sale del codigo
    /// de la invitacion (`Canal.abrir(..., magia)` del movil).
    pub fn saludar_con(
        mut flujo: F,
        clave_grupo: &[u8; 32],
        nonce_propio: [u8; NONCE],
        inicia: bool,
        magia: &[u8; 4],
    ) -> Result<Canal<F>, ErrorCanal> {
        // Los dos escriben antes de leer: si los dos leyeran primero, se
        // quedarian esperandose el uno al otro para siempre.
        // De una sola escritura, como cada tramo ([Canal::mandar]).
        flujo.write_all(&[&magia[..], &nonce_propio].concat())?;
        flujo.flush()?;

        let mut saludo = [0u8; 4 + NONCE];
        flujo.read_exact(&mut saludo)?;
        if &saludo[..4] != magia {
            return Err(ErrorCanal::NoEsPinDesk);
        }
        let mut nonce_otro = [0u8; NONCE];
        nonce_otro.copy_from_slice(&saludo[4..]);

        let (ni, nr) = if inicia {
            (nonce_propio, nonce_otro)
        } else {
            (nonce_otro, nonce_propio)
        };
        Ok(Canal {
            flujo,
            claves: claves_de_sesion(clave_grupo, &ni, &nr, inicia),
            contador_salida: 0,
            contador_entrada: 0,
            enviados: 0,
            recibidos: 0,
            enviados_por_el_cable: 0,
            recibidos_por_el_cable: 0,
            comprimir: false,
            compresor: None,
            descompresor: None,
        })
    }

    /// **El canal entre dos personas de un chat compartido**
    /// (`Canal.abrirEntrePersonas`, Android 13-oct-2026). Aqui no hay codigo
    /// de grupo que los dos sepan: cada lado manda `PXC1`, el largo de su
    /// clave publica (u16 big-endian, `writeShort`), la clave (X.509) y 32
    /// bytes al azar. Con la clave del otro, `aceptar` dice si es alguien
    /// conocido (si no, se corta antes de hablar nada); con la privada propia
    /// y la publica del otro sale el mismo secreto en los dos (ECDH), y de el
    /// la clave de esta conversacion:
    ///
    /// `sesion = HMAC(secreto, "personas" ‖ azarI ‖ azarR ‖ claveI ‖ claveR)`
    ///
    /// Quien no tenga la privada de la clave que ensena no descifra ni el
    /// primer tramo: esa es la prueba de que es quien dice ser. Devuelve el
    /// canal y la clave publica del otro.
    pub fn entre_personas(
        mut flujo: F,
        llaves: &crate::compartidos::Llaves,
        nonce_propio: [u8; NONCE],
        inicia: bool,
        aceptar: impl FnOnce(&[u8]) -> bool,
    ) -> Result<(Canal<F>, Vec<u8>), ErrorCanal> {
        let mi_clave = llaves.publica().to_vec();
        let mut saludo = Vec::with_capacity(4 + 2 + mi_clave.len() + NONCE);
        saludo.extend_from_slice(MAGIA_DE_PERSONA);
        saludo.extend_from_slice(&(mi_clave.len() as u16).to_be_bytes());
        saludo.extend_from_slice(&mi_clave);
        saludo.extend_from_slice(&nonce_propio);
        flujo.write_all(&saludo)?;
        flujo.flush()?;

        let mut magia = [0u8; 4];
        flujo.read_exact(&mut magia)?;
        if &magia != MAGIA_DE_PERSONA {
            return Err(ErrorCanal::NoEsPinDesk);
        }
        let mut largo = [0u8; 2];
        flujo.read_exact(&mut largo)?;
        let largo = u16::from_be_bytes(largo) as usize;
        if !(1..=TOPE_DE_CLAVE).contains(&largo) {
            return Err(ErrorCanal::TramoRaro(largo as i32));
        }
        let mut su_clave = vec![0u8; largo];
        flujo.read_exact(&mut su_clave)?;
        let mut nonce_otro = [0u8; NONCE];
        flujo.read_exact(&mut nonce_otro)?;
        if !aceptar(&su_clave) {
            return Err(ErrorCanal::NoEsMiembro);
        }
        let secreto = llaves
            .acordar(&su_clave)
            .map_err(|_| ErrorCanal::NoEsMiembro)?;
        let (ni, nr) = if inicia {
            (nonce_propio, nonce_otro)
        } else {
            (nonce_otro, nonce_propio)
        };
        let (ci, cr) = if inicia {
            (mi_clave.as_slice(), su_clave.as_slice())
        } else {
            (su_clave.as_slice(), mi_clave.as_slice())
        };
        let claves = claves_entre_personas(&secreto, &ni, &nr, ci, cr, inicia);
        Ok((
            Canal {
                flujo,
                claves,
                contador_salida: 0,
                contador_entrada: 0,
                enviados: 0,
                recibidos: 0,
                enviados_por_el_cable: 0,
                recibidos_por_el_cable: 0,
                comprimir: false,
                compresor: None,
                descompresor: None,
            },
            su_clave,
        ))
    }

    pub fn claves(&self) -> Claves {
        self.claves
    }

    pub fn enviados(&self) -> u64 {
        self.enviados
    }

    pub fn recibidos(&self) -> u64 {
        self.recibidos
    }

    pub fn enviados_por_el_cable(&self) -> u64 {
        self.enviados_por_el_cable
    }

    pub fn recibidos_por_el_cable(&self) -> u64 {
        self.recibidos_por_el_cable
    }

    /// Enciende o apaga comprimir al mandar. Se enciende solo si los dos
    /// dijeron [crate::COMPRIMIDO]; recibir comprimido se sabe siempre.
    pub fn poner_comprimir(&mut self, si: bool) {
        self.comprimir = si;
    }

    pub fn comprime(&self) -> bool {
        self.comprimir
    }

    /// Manda un tramo tal cual. Es lo de las fotos, los PDF, el audio: ya van
    /// comprimidos y comprimirlos otra vez es gastar para nada.
    pub fn mandar(&mut self, tipo: Tipo, carga: &[u8]) -> Result<(), ErrorCanal> {
        self.cifrar_y_escribir(tipo.byte(), carga)?;
        self.enviados += carga.len() as u64;
        Ok(())
    }

    /// **Manda un tramo de lo que comprime bien** (JSON, texto;
    /// `Canal.enviar(..., comprimible = true)` de Android): si [Canal::comprime]
    /// y comprimido ocupa menos, sale con Deflate crudo y [COMPRIMIDO_BIT] en
    /// el tipo; si no, igual que [Canal::mandar].
    pub fn mandar_comprimible(&mut self, tipo: Tipo, carga: &[u8]) -> Result<(), ErrorCanal> {
        if self.comprimir && carga.len() >= MINIMO_PARA_COMPRIMIR {
            if let Some(z) = self.desinflar(carga).filter(|z| z.len() < carga.len()) {
                self.cifrar_y_escribir(tipo.byte() | COMPRIMIDO_BIT, &z)?;
                self.enviados += carga.len() as u64;
                return Ok(());
            }
        }
        self.mandar(tipo, carga)
    }

    /// Deflate crudo (sin cabecera zlib), nivel [NIVEL_DE_COMPRESION]. None si
    /// no cabe en menos de lo que ocupa: entonces no vale la pena.
    fn desinflar(&mut self, carga: &[u8]) -> Option<Vec<u8>> {
        use flate2::{Compress, Compression, FlushCompress, Status};
        let c = self
            .compresor
            .get_or_insert_with(|| Compress::new(Compression::new(NIVEL_DE_COMPRESION), false));
        c.reset();
        // Con la capacidad justa de lo que ocupa sin comprimir: si se llena,
        // comprimido no es menos.
        let mut salida = Vec::with_capacity(carga.len() - 1);
        loop {
            let (antes_in, antes_out) = (c.total_in(), c.total_out());
            let st = c
                .compress_vec(
                    &carga[c.total_in() as usize..],
                    &mut salida,
                    FlushCompress::Finish,
                )
                .ok()?;
            if st == Status::StreamEnd {
                return Some(salida);
            }
            if salida.len() >= salida.capacity()
                || (c.total_in() == antes_in && c.total_out() == antes_out)
            {
                return None;
            }
        }
    }

    /// Lo contrario, con tope: un tramo no puede crecer mas que
    /// [TOPE_DE_MENSAJE].
    fn inflar(&mut self, datos: &[u8]) -> Result<Vec<u8>, ErrorCanal> {
        use flate2::{Decompress, FlushDecompress, Status};
        let d = self
            .descompresor
            .get_or_insert_with(|| Decompress::new(false));
        d.reset(false);
        let mut salida = Vec::with_capacity((datos.len() * 4).clamp(1024, TOPE_DE_MENSAJE));
        loop {
            if salida.len() == salida.capacity() {
                if salida.len() > TOPE_DE_MENSAJE {
                    return Err(ErrorCanal::ComprimidoDemasiadoGrande);
                }
                // Crece, pero nunca mas alla de un byte por encima del tope:
                // ese byte de mas es lo que dice «demasiado grande».
                let mas = salida.len().clamp(64 << 10, 8 << 20);
                let hasta = (salida.len() + mas).min(TOPE_DE_MENSAJE + 1);
                salida.reserve_exact(hasta - salida.len());
            }
            let (antes_in, antes_out) = (d.total_in(), d.total_out());
            let st = d
                .decompress_vec(
                    &datos[d.total_in() as usize..],
                    &mut salida,
                    FlushDecompress::None,
                )
                .map_err(|_| ErrorCanal::ComprimidoDanado)?;
            if salida.len() > TOPE_DE_MENSAJE {
                return Err(ErrorCanal::ComprimidoDemasiadoGrande);
            }
            if st == Status::StreamEnd {
                return Ok(salida);
            }
            let sin_avanzar = d.total_in() == antes_in && d.total_out() == antes_out;
            if sin_avanzar && salida.len() < salida.capacity() {
                // Se acabo lo que llego y Deflate pide mas: a medias.
                return Err(ErrorCanal::ComprimidoDanado);
            }
        }
    }

    /// El tramo en el cable: tipo (con su bit si va comprimido), cifrado y
    /// con su largo delante.
    fn cifrar_y_escribir(&mut self, tipo: u8, carga: &[u8]) -> Result<(), ErrorCanal> {
        // El largo es el del criptograma (con su etiqueta), en cuatro bytes
        // big-endian CON signo: es lo que escribe `DataOutputStream.writeInt`
        // de Java.
        let largo = 1 + carga.len() + ETIQUETA;
        let mut tramo = Vec::with_capacity(4 + largo);
        tramo.extend_from_slice(&(largo as i32).to_be_bytes());
        tramo.push(tipo);
        tramo.extend_from_slice(carga);

        let cifrador = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.claves.salida));
        let etiqueta = cifrador
            .encrypt_in_place_detached(
                Nonce::from_slice(&iv(self.contador_salida)),
                &[],
                &mut tramo[4..],
            )
            .map_err(|_| ErrorCanal::CodigoDistinto)?;
        tramo.extend_from_slice(&etiqueta);
        self.contador_salida += 1;
        self.enviados_por_el_cable += carga.len() as u64;

        // **De una sola escritura** (23-dic-2026). Eran dos, el largo y luego
        // el cuerpo: en un socket sin `TCP_NODELAY` la segunda no salia hasta
        // que el otro acusaba la primera, y el otro tarda unos 40 ms en
        // acusar. Eso, en cada respuesta.
        self.flujo.write_all(&tramo)?;
        Ok(())
    }

    /// Empuja lo pendiente de salida (`Canal.vaciar`). Hace falta antes de
    /// cerrar sin leer nada mas: `recibir` vacia solo, pero un ultimo
    /// «no, gracias» sobre un flujo con bufer se quedaria sin salir.
    pub fn vaciar(&mut self) -> Result<(), ErrorCanal> {
        self.flujo.flush()?;
        Ok(())
    }

    /// Espera un tramo. Vacia lo pendiente de salida antes de bloquearse: si
    /// no, los dos lados podrian quedarse esperando.
    pub fn recibir(&mut self) -> Result<(Tipo, Vec<u8>), ErrorCanal> {
        self.flujo.flush()?;
        let mut largo = [0u8; 4];
        self.flujo.read_exact(&mut largo)?;
        let largo = i32::from_be_bytes(largo);
        // Lo minimo que puede medir un tramo es el byte de tipo y la etiqueta
        // de GCM; nada por debajo de 17 es un tramo de verdad.
        if !(17..=TOPE_DE_MENSAJE as i32).contains(&largo) {
            return Err(ErrorCanal::TramoRaro(largo));
        }

        let mut cifrado = vec![0u8; largo as usize];
        self.flujo.read_exact(&mut cifrado)?;
        let descifrador = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.claves.entrada));
        let claro = descifrador
            .decrypt(
                Nonce::from_slice(&iv(self.contador_entrada)),
                Payload {
                    msg: &cifrado,
                    aad: &[],
                },
            )
            // **Solo el primer tramo dice «otro codigo»**: que no descifre el
            // primero es que el otro deriva otra clave. Uno que falla despues
            // es un tramo repetido, reordenado o danado (Android 27-oct-2026).
            .map_err(|_| {
                if self.contador_entrada == 0 {
                    ErrorCanal::CodigoDistinto
                } else {
                    ErrorCanal::TramoDanado
                }
            })?;
        self.contador_entrada += 1;
        self.recibidos_por_el_cable += claro.len().saturating_sub(1) as u64;

        let (&byte, carga) = claro.split_first().ok_or(ErrorCanal::TramoRaro(largo))?;
        // Con el bit de comprimido, se descomprime antes de darselo a nadie
        // (se haya dicho `comprimido1` o no) y queda el tipo de verdad.
        let tipo =
            Tipo::de_byte(byte & !COMPRIMIDO_BIT).ok_or(ErrorCanal::TipoDesconocido(byte))?;
        let carga = if byte & COMPRIMIDO_BIT != 0 {
            self.inflar(carga)?
        } else {
            carga.to_vec()
        };
        self.recibidos += carga.len() as u64;
        Ok((tipo, carga))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::codigo::clave_de_grupo;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn las_claves_de_sesion_son_las_del_movil() {
        // Vectores calculados aparte, con otra implementacion de HMAC.
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let ni = [1u8; NONCE];
        let nr = [2u8; NONCE];
        let quien_inicia = claves_de_sesion(&clave, &ni, &nr, true);
        assert_eq!(
            hex(&quien_inicia.salida),
            "2aa9bc6d16d774506e126d534783d0bb693d96e63d8cf3cea86dabc506411f3c",
            "la clave de ida"
        );
        assert_eq!(
            hex(&quien_inicia.entrada),
            "515ffbec20029392a540ef8dcc9579b8957e2eb8f2a8fdde2feeaa39b0ed4c9e",
            "la de vuelta"
        );
        // El otro lado deriva lo mismo y lo usa al reves: lo que uno manda,
        // el otro lo lee.
        let quien_responde = claves_de_sesion(&clave, &ni, &nr, false);
        assert_eq!(quien_responde.entrada, quien_inicia.salida);
        assert_eq!(quien_responde.salida, quien_inicia.entrada);
    }

    #[test]
    fn el_iv_es_el_contador_en_big_endian_detras_de_cuatro_ceros() {
        assert_eq!(hex(&iv(0)), "000000000000000000000000");
        assert_eq!(hex(&iv(1)), "000000000000000000000001");
        assert_eq!(hex(&iv(258)), "000000000000000000000102");
        // Dos contadores distintos nunca dan el mismo IV, que es lo que GCM
        // exige para no romperse.
        assert_ne!(iv(7), iv(8));
    }

    /// Lo que se escribe, y en cuantas veces.
    #[derive(Default)]
    struct Cuenta {
        escrito: Vec<u8>,
        veces: usize,
    }

    impl Read for Cuenta {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Ok(0)
        }
    }

    impl Write for Cuenta {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.escrito.extend_from_slice(b);
            self.veces += 1;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn cada_tramo_sale_de_una_escritura_y_con_los_bytes_de_siempre() {
        let claves = claves_de_sesion(
            &clave_de_grupo("K7Q2M9XMPA"),
            &[1u8; NONCE],
            &[2u8; NONCE],
            true,
        );
        let salida = claves.salida;
        let mut c = Canal {
            flujo: Cuenta::default(),
            claves,
            contador_salida: 0,
            contador_entrada: 0,
            enviados: 0,
            recibidos: 0,
            enviados_por_el_cable: 0,
            recibidos_por_el_cable: 0,
            comprimir: false,
            compresor: None,
            descompresor: None,
        };
        let cargas: [&[u8]; 3] = [b"", b"{\"t\":\"catalogo\"}", &[7u8; 70_000]];
        for carga in cargas {
            c.mandar(Tipo::Trozo, carga).unwrap();
        }
        assert_eq!(c.flujo.veces, cargas.len(), "una escritura por tramo");
        // El cable, como se escribia antes: largo y cuerpo por separado.
        let cifrador = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&salida));
        let mut esperado = Vec::new();
        for (i, carga) in cargas.iter().enumerate() {
            let claro = [&[Tipo::Trozo.byte()], *carga].concat();
            let cifrado = cifrador
                .encrypt(
                    Nonce::from_slice(&iv(i as u64)),
                    Payload {
                        msg: &claro,
                        aad: &[],
                    },
                )
                .unwrap();
            esperado.extend_from_slice(&(cifrado.len() as i32).to_be_bytes());
            esperado.extend_from_slice(&cifrado);
        }
        assert!(c.flujo.escrito == esperado, "ni un byte distinto");
    }

    /// Dos canales enfrentados sobre tuberias en memoria, para probar el
    /// cable entero sin red.
    struct Tuberia {
        lee: std::sync::mpsc::Receiver<u8>,
        escribe: std::sync::mpsc::Sender<u8>,
    }

    impl Read for Tuberia {
        fn read(&mut self, destino: &mut [u8]) -> std::io::Result<usize> {
            for hueco in destino.iter_mut() {
                *hueco = self
                    .lee
                    .recv()
                    .map_err(|_| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;
            }
            Ok(destino.len())
        }
    }

    impl Write for Tuberia {
        // Se manda al momento, como un socket sin bufer: guardarlo hasta un
        // `flush` que el otro lado no provoca deja a los dos esperandose.
        fn write(&mut self, datos: &[u8]) -> std::io::Result<usize> {
            for b in datos {
                let _ = self.escribe.send(*b);
            }
            Ok(datos.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn par() -> (Tuberia, Tuberia) {
        let (a_tx, a_rx) = std::sync::mpsc::channel();
        let (b_tx, b_rx) = std::sync::mpsc::channel();
        (
            Tuberia {
                lee: b_rx,
                escribe: a_tx,
            },
            Tuberia {
                lee: a_rx,
                escribe: b_tx,
            },
        )
    }

    /// Saluda los dos lados a la vez. Tiene que ser en hilos: cada uno
    /// escribe lo suyo y se queda esperando lo del otro, asi que hacerlos
    /// uno detras de otro se bloquea para siempre (y se bloqueo).
    fn saludar_los_dos(
        uno: Tuberia,
        otro: Tuberia,
        clave_uno: [u8; 32],
        clave_otro: [u8; 32],
    ) -> (Canal<Tuberia>, Canal<Tuberia>) {
        let hilo =
            std::thread::spawn(move || Canal::saludar(otro, &clave_otro, [9u8; NONCE], false));
        let cliente = Canal::saludar(uno, &clave_uno, [7u8; NONCE], true).unwrap();
        let servidor = hilo
            .join()
            .expect("el hilo del servidor no puede reventar")
            .unwrap();
        (cliente, servidor)
    }

    #[test]
    fn dos_canales_con_el_mismo_codigo_se_entienden() {
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let (uno, otro) = par();
        let (mut cliente, mut servidor) = saludar_los_dos(uno, otro, clave, clave);

        cliente.mandar(Tipo::Json, br#"{"t":"hola"}"#).unwrap();
        let (tipo, carga) = servidor.recibir().unwrap();
        assert_eq!(tipo, Tipo::Json);
        assert_eq!(carga, br#"{"t":"hola"}"#);

        // Y de vuelta, con otro tipo y el contador ya andando.
        servidor.mandar(Tipo::Trozo, &[1, 2, 3]).unwrap();
        cliente.mandar(Tipo::Json, b"{}").unwrap();
        assert_eq!(cliente.recibir().unwrap(), (Tipo::Trozo, vec![1, 2, 3]));
        assert_eq!(servidor.recibir().unwrap(), (Tipo::Json, b"{}".to_vec()));
    }

    #[test]
    fn con_otro_codigo_no_descifra_y_se_dice_por_que() {
        let (uno, otro) = par();
        let (mut cliente, mut servidor) = saludar_los_dos(
            uno,
            otro,
            clave_de_grupo("K7Q2M9XMPA"),
            clave_de_grupo("K7Q2M9XMPB"),
        );
        cliente.mandar(Tipo::Json, b"{}").unwrap();
        // El saludo va en claro, asi que no falla ahi: falla al descifrar el
        // primer tramo, y eso hay que contarlo como «otro codigo», no como un
        // fallo de red.
        assert!(matches!(
            servidor.recibir(),
            Err(ErrorCanal::CodigoDistinto)
        ));
    }

    /// Una tuberia que ademas guarda lo que escribe, para mandarlo otra vez.
    struct Grabadora {
        dentro: Tuberia,
        copia: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        crudo: std::sync::mpsc::Sender<u8>,
    }

    impl Read for Grabadora {
        fn read(&mut self, d: &mut [u8]) -> std::io::Result<usize> {
            self.dentro.read(d)
        }
    }

    impl Write for Grabadora {
        fn write(&mut self, d: &[u8]) -> std::io::Result<usize> {
            self.copia.lock().unwrap().extend_from_slice(d);
            self.dentro.write(d)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn un_tramo_repetido_a_mitad_es_un_trozo_danado_y_no_otro_codigo() {
        // Android 27-oct-2026 (`Canal.TramoDanado`): cada tramo lleva su
        // numero dentro del cifrado; uno repetido no se descifra, y eso es
        // una conexion rota, no un aparato de otro grupo.
        let (uno, otro) = par();
        let copia = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let crudo = uno.escribe.clone();
        let g = Grabadora {
            dentro: uno,
            copia: copia.clone(),
            crudo,
        };
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let hilo = std::thread::spawn(move || Canal::saludar(otro, &clave, [9u8; NONCE], false));
        let mut cliente = Canal::saludar(g, &clave, [7u8; NONCE], true).unwrap();
        let mut servidor = hilo.join().unwrap().unwrap();
        cliente.mandar(Tipo::Json, b"{}").unwrap();
        assert_eq!(servidor.recibir().unwrap().0, Tipo::Json);
        copia.lock().unwrap().clear();
        cliente.mandar(Tipo::Trozo, &[1u8; 10]).unwrap();
        let tramo = copia.lock().unwrap().clone();
        for b in &tramo {
            cliente.flujo.crudo.send(*b).unwrap();
        }
        assert_eq!(servidor.recibir().unwrap().0, Tipo::Trozo);
        assert!(matches!(servidor.recibir(), Err(ErrorCanal::TramoDanado)));
    }

    #[test]
    fn un_trozo_de_mas_corta_sin_escribir_nada() {
        let (uno, otro) = par();
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let (mut cliente, mut servidor) = saludar_los_dos(uno, otro, clave, clave);
        cliente.mandar(Tipo::Trozo, &[0u8; 10]).unwrap();
        let mut salida = Vec::new();
        let r = crate::protocolo::recibir_trozos(&mut servidor, 5, &mut salida, &mut |_| {});
        assert!(r.is_err(), "de mas no");
        assert!(salida.is_empty());
    }

    #[test]
    fn lo_que_no_empieza_por_pxs1_se_rechaza() {
        let (mut uno, otro) = par();
        // Alguien que habla otro idioma en el mismo puerto.
        uno.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        uno.write_all(&[0u8; NONCE]).unwrap();
        uno.flush().unwrap();
        let r = Canal::saludar(otro, &clave_de_grupo("K7Q2M9XMPA"), [1u8; NONCE], false);
        assert!(matches!(r, Err(ErrorCanal::NoEsPinDesk)));
    }

    use crate::compartidos::{Llaves, mezcladas};

    type Lado = Result<(Canal<Tuberia>, Vec<u8>), ErrorCanal>;

    /// Los dos lados de una conversacion entre personas, a la vez. `acepta`
    /// dice que claves acepta cada uno.
    fn personas(
        uno: (Llaves, fn(&[u8]) -> bool),
        otro: (Llaves, fn(&[u8]) -> bool),
    ) -> (Lado, Lado) {
        let (a, b) = par();
        let hilo = std::thread::spawn(move || {
            Canal::entre_personas(b, &otro.0, [9u8; NONCE], false, otro.1)
        });
        let r = Canal::entre_personas(a, &uno.0, [7u8; NONCE], true, uno.1);
        (r, hilo.join().unwrap())
    }

    #[test]
    fn dos_personas_con_sus_claves_se_entienden_y_cada_una_ve_la_del_otro() {
        let (max, ana) = (Llaves::nuevas(), Llaves::nuevas());
        let (pub_max, pub_ana) = (max.publica().to_vec(), ana.publica().to_vec());
        let (r1, r2) = personas((max, |_| true), (ana, |_| true));
        let (mut c1, su1) = r1.unwrap();
        let (mut c2, su2) = r2.unwrap();
        assert_eq!(su1, pub_ana);
        assert_eq!(su2, pub_max);
        c1.mandar(Tipo::Json, b"{\"t\":\"hola\"}").unwrap();
        assert_eq!(c2.recibir().unwrap().1, b"{\"t\":\"hola\"}");
        c2.mandar(Tipo::Json, b"{}").unwrap();
        assert_eq!(c1.recibir().unwrap().1, b"{}");
    }

    #[test]
    fn a_quien_no_se_conoce_se_le_corta_antes_de_hablar() {
        let (r1, r2) = personas((Llaves::nuevas(), |_| true), (Llaves::nuevas(), |_| false));
        assert!(matches!(r2, Err(ErrorCanal::NoEsMiembro)));
        // El que llama si saluda (los dos escriben antes de leer), pero lo
        // que mande ya no lo lee nadie.
        assert!(r1.is_ok());
    }

    #[test]
    fn quien_ensena_la_clave_de_otro_sin_su_privada_no_descifra() {
        let (ana, eva) = (Llaves::nuevas(), Llaves::nuevas());
        // Eva se presenta con la publica de Ana: se la aceptan, pero el
        // secreto que saca no es el de Max y su primer tramo no descifra.
        let impostora = mezcladas(&ana, &eva);
        let (r1, r2) = personas((impostora, |_| true), (Llaves::nuevas(), |_| true));
        let (mut c1, _) = r1.unwrap();
        let (mut c2, _) = r2.unwrap();
        c1.mandar(Tipo::Json, b"{\"t\":\"hola\"}").unwrap();
        assert!(matches!(c2.recibir(), Err(ErrorCanal::CodigoDistinto)));
    }

    #[test]
    fn una_clave_absurda_se_rechaza_sin_reservar_memoria() {
        let (mut uno, otro) = par();
        uno.write_all(MAGIA_DE_PERSONA).unwrap();
        uno.write_all(&u16::MAX.to_be_bytes()).unwrap();
        uno.flush().unwrap();
        let r = Canal::entre_personas(otro, &Llaves::nuevas(), [1u8; NONCE], false, |_| true);
        assert!(matches!(r, Err(ErrorCanal::TramoRaro(_))));
    }

    #[test]
    fn una_invitacion_no_se_confunde_con_el_grupo() {
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let (uno, otro) = par();
        let hilo = std::thread::spawn(move || Canal::saludar(otro, &clave, [9u8; NONCE], false));
        let r = Canal::saludar_con(uno, &clave, [7u8; NONCE], true, MAGIA_DE_INVITACION);
        assert!(matches!(r, Err(ErrorCanal::NoEsPinDesk)));
        assert!(matches!(hilo.join().unwrap(), Err(ErrorCanal::NoEsPinDesk)));
    }

    // ------------------------------------------------ comprimido1 (dic-2026)
    //
    // `CompresionDeLaSincroTest` de Android: ida y vuelta, lo que no encoge
    // va tal cual, quien no lo tiene encendido lee lo comprimido, muchos
    // tramos con el mismo compresor y el tope de 64 MiB.

    /// Azar de prueba sin dependencias (un LCG): lo mismo cada vez.
    struct Azar(u64);

    impl Azar {
        fn siguiente(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn hasta(&mut self, n: usize) -> usize {
            (self.siguiente() % n as u64) as usize
        }
        fn bytes(&mut self, n: usize) -> Vec<u8> {
            (0..n).map(|_| self.siguiente() as u8).collect()
        }
    }

    /// Una tanda de mensajes inventada, con la forma del JSON de la
    /// sincronizacion.
    fn json_de_mensajes(n: usize, semilla: u64) -> Vec<u8> {
        let mut r = Azar(semilla);
        let palabras = [
            "viga", "pilar", "losa", "cota", "planta", "obra", "clase", "tema", "nota", "foto",
            "revisar", "enviar",
        ];
        let mut s = String::from(r#"{"t":"mensajes","mensajes":["#);
        for i in 0..n {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                r#"{{"id":"{:x}","cuando":{},"clase":"NOTA","texto":""#,
                r.siguiente() << 20 | r.siguiente(),
                1_780_000_000_000u64 + i as u64 * 60_000
            ));
            for _ in 0..3 + r.hasta(37) {
                s.push_str(palabras[r.hasta(palabras.len())]);
                s.push(' ');
            }
            s.push_str(r#""}"#);
        }
        s.push_str("]}");
        s.into_bytes()
    }

    fn dos() -> (Canal<Tuberia>, Canal<Tuberia>) {
        let clave = clave_de_grupo("K7Q2M9XMPA");
        let (uno, otro) = par();
        saludar_los_dos(uno, otro, clave, clave)
    }

    #[test]
    fn comprimido_va_y_vuelve_y_por_el_cable_va_mucho_menos() {
        let (mut a, mut b) = dos();
        a.poner_comprimir(true);
        let json = json_de_mensajes(200, 7);
        a.mandar_comprimible(Tipo::Json, &json).unwrap();
        let (tipo, llego) = b.recibir().unwrap();
        assert_eq!(tipo, Tipo::Json);
        assert_eq!(llego, json);
        // Lo que se cuenta es lo de verdad, sin comprimir.
        assert_eq!(a.enviados(), json.len() as u64);
        assert_eq!(b.recibidos(), json.len() as u64);
        assert!(
            a.enviados_por_el_cable() * 2 < json.len() as u64,
            "por el cable {} de {}",
            a.enviados_por_el_cable(),
            json.len()
        );
        assert_eq!(a.enviados_por_el_cable(), b.recibidos_por_el_cable());
    }

    #[test]
    fn lo_que_no_encoge_y_lo_pequeno_van_tal_cual() {
        let (mut a, mut b) = dos();
        a.poner_comprimir(true);
        let ruido = Azar(3).bytes(200_000);
        a.mandar_comprimible(Tipo::Trozo, &ruido).unwrap();
        let corto = br#"{"t":"adios"}"#;
        a.mandar_comprimible(Tipo::Json, corto).unwrap();
        // Sin «comprimible» (una foto, un PDF): ni se intenta.
        let texto = json_de_mensajes(50, 1);
        a.mandar(Tipo::Trozo, &texto).unwrap();
        assert_eq!(b.recibir().unwrap(), (Tipo::Trozo, ruido.clone()));
        assert_eq!(b.recibir().unwrap(), (Tipo::Json, corto.to_vec()));
        assert_eq!(b.recibir().unwrap(), (Tipo::Trozo, texto.clone()));
        assert_eq!(
            a.enviados_por_el_cable(),
            (ruido.len() + corto.len() + texto.len()) as u64
        );
    }

    #[test]
    fn apagado_no_manda_nada_comprimido_y_apagado_lee_lo_comprimido() {
        let (mut a, mut b) = dos();
        let json = json_de_mensajes(200, 7);
        // Apagado (con un PC o un movil de antes): sale tal cual, que es lo
        // unico que ellos entienden.
        assert!(!a.comprime());
        a.mandar_comprimible(Tipo::Json, &json).unwrap();
        assert_eq!(b.recibir().unwrap().1, json);
        assert_eq!(a.enviados_por_el_cable(), json.len() as u64);
        // b no comprime, pero lee lo que a manda comprimido.
        a.poner_comprimir(true);
        a.mandar_comprimible(Tipo::Trozo, &json).unwrap();
        let (tipo, llego) = b.recibir().unwrap();
        assert_eq!(tipo, Tipo::Trozo);
        assert_eq!(llego, json);
        assert!(b.recibidos_por_el_cable() < 2 * json.len() as u64);
        // Y de vuelta, b apagado contesta sin comprimir.
        b.mandar_comprimible(Tipo::Json, &json).unwrap();
        assert_eq!(a.recibir().unwrap().1, json);
        assert_eq!(a.recibidos_por_el_cable(), json.len() as u64);
    }

    #[test]
    fn muchos_tramos_seguidos_con_el_mismo_compresor() {
        let (mut a, mut b) = dos();
        a.poner_comprimir(true);
        let mut r = Azar(11);
        let enviados: Vec<Vec<u8>> = (1..=40)
            .map(|i| {
                if i % 3 == 0 {
                    let n = 1 + r.hasta(5000);
                    r.bytes(n)
                } else {
                    json_de_mensajes(1 + r.hasta(30), i)
                }
            })
            .collect();
        let copia = enviados.clone();
        let hilo = std::thread::spawn(move || {
            for e in &copia {
                a.mandar_comprimible(Tipo::Json, e).unwrap();
            }
            a
        });
        for e in &enviados {
            assert_eq!(&b.recibir().unwrap().1, e);
        }
        hilo.join().unwrap();
    }

    fn deflate_crudo(datos: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(9));
        e.write_all(datos).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn un_comprimido_que_pasa_de_64_mib_corta_y_hasta_ahi_se_lee() {
        let (mut a, mut b) = dos();
        // Una bomba: 64 MiB y un byte de ceros caben en unos 64 KB.
        let bomba = deflate_crudo(&vec![0u8; TOPE_DE_MENSAJE + 1]);
        assert!(bomba.len() < TOPE_DE_TRAMO);
        a.cifrar_y_escribir(Tipo::Json.byte() | COMPRIMIDO_BIT, &bomba)
            .unwrap();
        assert!(matches!(
            b.recibir(),
            Err(ErrorCanal::ComprimidoDemasiadoGrande)
        ));
        // Justo el tope si se lee.
        let (mut a, mut b) = dos();
        a.cifrar_y_escribir(
            Tipo::Trozo.byte() | COMPRIMIDO_BIT,
            &deflate_crudo(&vec![0u8; TOPE_DE_MENSAJE]),
        )
        .unwrap();
        let (tipo, llego) = b.recibir().unwrap();
        assert_eq!(tipo, Tipo::Trozo);
        assert_eq!(llego.len(), TOPE_DE_MENSAJE);
    }

    #[test]
    fn un_comprimido_danado_o_de_tipo_raro_corta() {
        let (mut a, mut b) = dos();
        let bueno = deflate_crudo(&json_de_mensajes(20, 2));
        // A medias.
        a.cifrar_y_escribir(
            Tipo::Json.byte() | COMPRIMIDO_BIT,
            &bueno[..bueno.len() / 2],
        )
        .unwrap();
        assert!(matches!(b.recibir(), Err(ErrorCanal::ComprimidoDanado)));
        // Basura que no es Deflate (tipo de bloque 3, reservado).
        let (mut a, mut b) = dos();
        a.cifrar_y_escribir(Tipo::Json.byte() | COMPRIMIDO_BIT, &[0xff; 64])
            .unwrap();
        assert!(matches!(b.recibir(), Err(ErrorCanal::ComprimidoDanado)));
        // El bit sobre un tipo que no existe sigue siendo desconocido.
        let (mut a, mut b) = dos();
        a.cifrar_y_escribir(3 | COMPRIMIDO_BIT, &bueno).unwrap();
        assert!(matches!(
            b.recibir(),
            Err(ErrorCanal::TipoDesconocido(0x43))
        ));
    }
}
