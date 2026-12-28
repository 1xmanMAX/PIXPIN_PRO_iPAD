//! **Seguir leyendo mientras se escribe** (27-dic-2026, `EntradaAdelantada`
//! de Android 8668cdeb). Un PinDesk de estos dias (PC 0.25.42, Mac, iPhone)
//! puede mandar en la misma tanda lo que pide y lo que envia, sin leer nada
//! hasta el final. Si las dos cosas pesan mas de lo que cabe por el camino,
//! quien responde se queda escribiendo la foto pedida y quien dirige la suya:
//! ninguno lee y no se mueve nada hasta que alguien se cansa. Con esto quien
//! responde nunca deja de leer, asi que quien dirige siempre acaba de
//! escribir y se pone a leer.
//!
//! Un hilo lee por delante, como mucho [`TOPE`] bytes (mas que una tanda
//! entera; pasado eso espera a que se gasten), y se acaba con la conexion.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

const TOPE: usize = 6 << 20;

#[derive(Default)]
struct Dentro {
    cola: VecDeque<Vec<u8>>,
    /// Lo gastado del primer bloque.
    primero: usize,
    guardados: usize,
    /// No va a llegar mas; con fallo o sin el.
    fin: Option<Option<io::Error>>,
    /// Desde cuando espera quien lee, si esta esperando.
    espera: Option<Instant>,
    suelta: bool,
}

#[derive(Default)]
struct Compartido {
    dentro: Mutex<Dentro>,
    cambio: Condvar,
}

impl Compartido {
    fn mirar(&self) -> MutexGuard<'_, Dentro> {
        self.dentro.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn acabar(&self, e: Option<io::Error>) {
        self.mirar().fin = Some(e);
        self.cambio.notify_all();
    }

    fn adelantar(&self, mut de: impl Read, tope: usize) {
        let mut buf = vec![0u8; 64 << 10];
        loop {
            {
                let mut d = self.mirar();
                while d.guardados >= tope && !d.suelta {
                    d = self.cambio.wait(d).unwrap_or_else(|e| e.into_inner());
                }
            }
            let desde = Instant::now();
            match de.read(&mut buf) {
                Ok(0) => return self.acabar(None),
                Ok(n) => {
                    let mut d = self.mirar();
                    // Ya nadie lo quiere: se lee y se tira hasta que el otro
                    // cierre, que cerrarle con cosas sin leer le cortaria.
                    if !d.suelta {
                        d.cola.push_back(buf[..n].to_vec());
                        d.guardados += n;
                        self.cambio.notify_all();
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                // El plazo es para quien lleva todo ese rato esperando, no
                // para quien estaba haciendo lo que le pidieron.
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    let d = self.mirar();
                    if d.suelta || d.espera.is_some_and(|t| t <= desde) {
                        drop(d);
                        return self.acabar(Some(e));
                    }
                }
                Err(e) => return self.acabar(Some(e)),
            }
        }
    }
}

struct AlAcabar(Arc<Compartido>);

impl Drop for AlAcabar {
    fn drop(&mut self) {
        let mut d = self.0.mirar();
        d.fin
            .get_or_insert_with(|| Some(io::Error::other("el lector se cayo")));
        drop(d);
        self.0.cambio.notify_all();
    }
}

/// Lo que se escribe va a `escribe`; lo que se lee, de lo que el hilo ya leyo.
pub struct PorDelante<W> {
    escribe: W,
    compartido: Arc<Compartido>,
    al_soltar: Option<Box<dyn FnOnce() + Send>>,
}

impl PorDelante<TcpStream> {
    pub fn de_tcp(flujo: TcpStream) -> io::Result<Self> {
        let (lee, cierra) = (flujo.try_clone()?, flujo.try_clone()?);
        // El hilo tiene su copia del enchufe: al acabar hay que decirle al
        // otro que ya esta, que soltar la nuestra no lo cierra.
        let al_soltar = move || {
            let _ = cierra.shutdown(Shutdown::Write);
        };
        Self::nueva(lee, flujo, TOPE, Some(Box::new(al_soltar)))
    }
}

impl<W> PorDelante<W> {
    fn nueva(
        lee: impl Read + Send + 'static,
        escribe: W,
        tope: usize,
        al_soltar: Option<Box<dyn FnOnce() + Send>>,
    ) -> io::Result<Self> {
        let compartido = Arc::<Compartido>::default();
        let suyo = compartido.clone();
        std::thread::Builder::new()
            .name("sincro-lee-por-delante".into())
            .spawn(move || {
                // Pase lo que pase aqui, quien lee no se queda esperando.
                let _fin = AlAcabar(suyo.clone());
                suyo.adelantar(lee, tope);
            })?;
        Ok(PorDelante {
            escribe,
            compartido,
            al_soltar,
        })
    }
}

impl<W> Read for PorDelante<W> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() {
            return Ok(0);
        }
        let c = &self.compartido;
        let mut d = c.mirar();
        d.espera = Some(Instant::now());
        while d.cola.is_empty() && d.fin.is_none() {
            d = c.cambio.wait(d).unwrap_or_else(|e| e.into_inner());
        }
        d.espera = None;
        // Lo que ya habia llegado se da antes que el fallo.
        let desde = d.primero;
        let Some(bloque) = d.cola.front() else {
            return match d.fin.as_mut().and_then(Option::take) {
                Some(e) => Err(e),
                None => Ok(0),
            };
        };
        let n = b.len().min(bloque.len() - desde);
        b[..n].copy_from_slice(&bloque[desde..desde + n]);
        if desde + n == bloque.len() {
            d.cola.pop_front();
            d.primero = 0;
        } else {
            d.primero += n;
        }
        d.guardados -= n;
        c.cambio.notify_all();
        Ok(n)
    }
}

impl<W: Write> Write for PorDelante<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.escribe.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.escribe.flush()
    }
}

impl<W> Drop for PorDelante<W> {
    fn drop(&mut self) {
        {
            let mut d = self.compartido.mirar();
            d.suelta = true;
            d.cola.clear();
            d.guardados = 0;
        }
        self.compartido.cambio.notify_all();
        if let Some(f) = self.al_soltar.take() {
            f();
        }
    }
}

#[cfg(test)]
pub(crate) mod tubo {
    //! Una conexion en memoria por la que cabe poco: lo que en una red justa
    //! se queda parado, aqui tambien (y falla a los pocos segundos).
    use super::*;
    use std::time::Duration;

    const PLAZO: Duration = Duration::from_secs(8);

    #[derive(Default)]
    struct Cano {
        datos: Mutex<(VecDeque<u8>, bool)>,
        cambio: Condvar,
    }

    pub struct Lee(Arc<Cano>);
    pub struct Escribe(Arc<Cano>, usize);
    pub struct Punta(pub Lee, pub Escribe);

    pub fn par(cabe: usize) -> (Punta, Punta) {
        let (a, b) = (Arc::<Cano>::default(), Arc::<Cano>::default());
        (
            Punta(Lee(a.clone()), Escribe(b.clone(), cabe)),
            Punta(Lee(b), Escribe(a, cabe)),
        )
    }

    impl Read for Lee {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let d = self.0.datos.lock().unwrap();
            let (mut d, t) = self
                .0
                .cambio
                .wait_timeout_while(d, PLAZO, |d| d.0.is_empty() && !d.1)
                .unwrap();
            if t.timed_out() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let n = b.len().min(d.0.len());
            for (x, y) in b.iter_mut().zip(d.0.drain(..n)) {
                *x = y;
            }
            self.0.cambio.notify_all();
            Ok(n)
        }
    }

    impl Write for Escribe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            let d = self.0.datos.lock().unwrap();
            let (mut d, t) = self
                .0
                .cambio
                .wait_timeout_while(d, PLAZO, |d| d.0.len() >= self.1 && !d.1)
                .unwrap();
            if t.timed_out() || d.1 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let n = b.len().min(self.1 - d.0.len());
            d.0.extend(&b[..n]);
            self.0.cambio.notify_all();
            Ok(n)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Drop for Lee {
        fn drop(&mut self) {
            self.0.datos.lock().unwrap().1 = true;
            self.0.cambio.notify_all();
        }
    }

    impl Drop for Escribe {
        fn drop(&mut self) {
            self.0.datos.lock().unwrap().1 = true;
            self.0.cambio.notify_all();
        }
    }

    impl Read for Punta {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }

    impl Write for Punta {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.1.write(b)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_dos_escriben_mas_de_lo_que_cabe_y_nadie_se_queda_parado() {
        let mucho = |semilla: u8| -> Vec<u8> {
            (0..1_500_000u32)
                .map(|i| (i % 251) as u8 ^ semilla)
                .collect()
        };
        let (mut dirige, tubo::Punta(lee, escribe)) = tubo::par(16 << 10);
        let responde = std::thread::spawn(move || {
            let mut f = PorDelante::nueva(lee, escribe, TOPE, None).unwrap();
            f.write_all(&mucho(7)).unwrap();
            let mut b = vec![0; 1_500_000];
            f.read_exact(&mut b).unwrap();
            b
        });
        // Escribe todo lo suyo antes de leer nada.
        dirige.write_all(&mucho(3)).unwrap();
        let mut b = vec![0; 1_500_000];
        dirige.read_exact(&mut b).unwrap();
        assert!(b == mucho(7));
        assert!(responde.join().unwrap() == mucho(3));
    }

    #[test]
    fn un_fallo_raro_leyendo_por_delante_no_deja_a_nadie_esperando() {
        struct Raro;
        impl Read for Raro {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                panic!("raro, a proposito")
            }
        }
        let mut f = PorDelante::nueva(Raro, io::sink(), TOPE, None).unwrap();
        assert!(f.read(&mut [0; 4]).is_err());
    }

    #[test]
    fn al_soltarla_el_otro_ve_el_final_y_lo_llegado_se_da_antes_que_el_corte() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut otro = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut f = PorDelante::de_tcp(l.accept().unwrap().0).unwrap();
        otro.write_all(b"hola y adios").unwrap();
        let mut b = [0; 4];
        f.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"hola");
        f.write_all(b"vale").unwrap();
        drop(f);
        let mut todo = Vec::new();
        otro.read_to_end(&mut todo).unwrap();
        assert_eq!(todo, b"vale");

        let mut otro = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut f = PorDelante::de_tcp(l.accept().unwrap().0).unwrap();
        otro.write_all(b"lo ultimo").unwrap();
        drop(otro);
        let mut todo = Vec::new();
        f.read_to_end(&mut todo).unwrap();
        assert_eq!(todo, b"lo ultimo");
    }
}
