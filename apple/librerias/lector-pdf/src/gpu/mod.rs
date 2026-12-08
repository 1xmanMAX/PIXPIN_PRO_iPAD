//! # Dibujo de teselas por GPU (fase 1, dic-2026; opción `gpu`)
//!
//! El usuario: «usar la GPU para procesar más rápido las páginas: en vez de un proceso secuencial, varios procesos
//! pequeños; reducir al máximo el consumo de recursos sin abandonar el resultado de alta calidad, de forma que aún en
//! celulares de gama baja se vea muy bien». Este módulo es el **prototipo medido**: no cambia lo normal.
//!
//! - [escena]: la lista de dibujo de una tesela traducida a vello (rellenos, trazos, glifos, recortes, grupos).
//! - `motor` (opción `gpu`): wgpu + `vello_hybrid` (Vulkan, GLES 3, DX12, Metal), arrancado en un hilo aparte.
//! - [pintar_tesela]: **la GPU si está lista y la tesela solo tiene lo que se sabe traducir; si no, el pintor de
//!   siempre** (`dibujo::teselas::pintar_tesela`), sin que se note. Cualquier error de la GPU la apaga para el resto del
//!   proceso y todo sigue en la CPU.
//! - Con la opción `vello-cpu`, [pintar_tesela_vello_cpu]: la misma traducción rasterizada con `vello_cpu` (para probar
//!   la traducción sin GPU y para el banco).
//!
//! Los números, la elección (por qué vello_hybrid y no Vello por cómputo) y lo que falta: `docs/gpu.md`.

pub mod escena;
#[cfg(all(feature = "gpu", feature = "jni"))]
pub mod jni;
#[cfg(feature = "gpu")]
pub mod motor;

use crate::dibujo::teselas::{self, Tesela};
use crate::dibujo::Informe;
use crate::documento::Documento;
use crate::error::{Error, Resultado};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// Cómo se pintó una tesela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Gpu,
    /// Con el pintor de siempre, y por qué.
    Cpu(&'static str),
}

/// Lo que se lleva contado (desde el arranque o el último [reiniciar_medidas]).
#[derive(Debug, Default, Clone, Copy)]
pub struct Medidas {
    pub teselas_gpu: u64,
    pub teselas_cpu: u64,
    /// Nanosegundos de las de la GPU: total (traducir + GPU + leer) y solo traducir (la parte de CPU de vello_hybrid).
    pub ns_gpu: u64,
    pub ns_traducir: u64,
    /// Nanosegundos de las que fueron a la CPU (con el pintor de siempre).
    pub ns_cpu: u64,
}

static TESELAS_GPU: AtomicU64 = AtomicU64::new(0);
static TESELAS_CPU: AtomicU64 = AtomicU64::new(0);
static NS_GPU: AtomicU64 = AtomicU64::new(0);
static NS_TRADUCIR: AtomicU64 = AtomicU64::new(0);
static NS_CPU: AtomicU64 = AtomicU64::new(0);

pub fn medidas() -> Medidas {
    Medidas {
        teselas_gpu: TESELAS_GPU.load(Ordering::Relaxed),
        teselas_cpu: TESELAS_CPU.load(Ordering::Relaxed),
        ns_gpu: NS_GPU.load(Ordering::Relaxed),
        ns_traducir: NS_TRADUCIR.load(Ordering::Relaxed),
        ns_cpu: NS_CPU.load(Ordering::Relaxed),
    }
}

pub fn reiniciar_medidas() {
    for a in [&TESELAS_GPU, &TESELAS_CPU, &NS_GPU, &NS_TRADUCIR, &NS_CPU] {
        a.store(0, Ordering::Relaxed);
    }
}

static ULTIMO_ERROR: Mutex<String> = Mutex::new(String::new());

#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) fn apuntar_error(e: String) {
    if let Ok(mut g) = ULTIMO_ERROR.lock() {
        *g = e;
    }
}

/// El último error de la GPU (vacío si no hubo).
pub fn ultimo_error() -> String {
    ULTIMO_ERROR.lock().map(|g| g.clone()).unwrap_or_default()
}

/// El estado del motor GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    /// No se pidió (o se apagó).
    Apagado,
    Iniciando,
    /// Listo: el adaptador, la API y lo medido al arrancar.
    Listo(String),
    /// No hay GPU utilizable, o falló: por qué. Todo va a la CPU.
    NoDisponible(String),
}

impl Estado {
    pub fn codigo(&self) -> i32 {
        match self {
            Estado::Apagado => 0,
            Estado::Iniciando => 1,
            Estado::Listo(_) => 2,
            Estado::NoDisponible(_) => 3,
        }
    }
}

#[cfg(feature = "gpu")]
enum Interno {
    Apagado,
    Iniciando,
    Listo(std::sync::Arc<motor::Motor>),
    NoDisponible(String),
}

#[cfg(feature = "gpu")]
static MOTOR: Mutex<Interno> = Mutex::new(Interno::Apagado);

/// **Arranca la GPU** en un hilo aparte (si no estaba): `apis`, bits de `motor::{VULKAN, GLES, DX12, METAL}` (0: todas);
/// `software`: aceptar un adaptador de software (solo para pruebas: llvmpipe, WARP). Con `esperar`, vuelve cuando acaba.
pub fn preparar(apis: u32, software: bool, esperar: bool) -> Estado {
    #[cfg(feature = "gpu")]
    {
        let apis = if apis == 0 { motor::VULKAN | motor::DX12 | motor::METAL | motor::GLES } else { apis };
        let lanzar = {
            let mut g = MOTOR.lock().unwrap();
            match &*g {
                Interno::Apagado => {
                    *g = Interno::Iniciando;
                    true
                }
                _ => false,
            }
        };
        if lanzar {
            let hacer = move || {
                let r = std::panic::catch_unwind(|| motor::Motor::abrir(apis, software, teselas::LADO_POR_DEFECTO));
                let nuevo = match r {
                    Ok(Ok(m)) => Interno::Listo(std::sync::Arc::new(m)),
                    Ok(Err(e)) => Interno::NoDisponible(e),
                    Err(_) => Interno::NoDisponible("pánico al arrancar la GPU".into()),
                };
                let mut g = MOTOR.lock().unwrap();
                if matches!(*g, Interno::Iniciando) {
                    *g = nuevo;
                }
            };
            if esperar {
                hacer();
            } else if std::thread::Builder::new().name("pixpinpdf-gpu".into()).spawn(hacer).is_err() {
                *MOTOR.lock().unwrap() = Interno::NoDisponible("no se pudo crear el hilo".into());
            }
        }
        while esperar && matches!(*MOTOR.lock().unwrap(), Interno::Iniciando) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    #[cfg(not(feature = "gpu"))]
    let _ = (apis, software, esperar);
    estado()
}

pub fn estado() -> Estado {
    #[cfg(feature = "gpu")]
    {
        match &*MOTOR.lock().unwrap() {
            Interno::Apagado => Estado::Apagado,
            Interno::Iniciando => Estado::Iniciando,
            Interno::Listo(m) if m.roto() => Estado::NoDisponible(format!("se apagó tras un error: {}", ultimo_error())),
            Interno::Listo(m) => Estado::Listo(motor::describir(m, &medidas())),
            Interno::NoDisponible(e) => Estado::NoDisponible(e.clone()),
        }
    }
    #[cfg(not(feature = "gpu"))]
    Estado::NoDisponible("la librería se compiló sin la opción gpu".into())
}

/// **Suelta la GPU** (al salir del lector o con poca memoria): el dispositivo y su memoria. Se puede volver a [preparar].
pub fn apagar() {
    #[cfg(feature = "gpu")]
    {
        *MOTOR.lock().unwrap() = Interno::Apagado;
    }
}

/// La memoria que tiene reservada la GPU (Vulkan y DX12), si se sabe.
pub fn memoria_gpu() -> Option<u64> {
    #[cfg(feature = "gpu")]
    if let Interno::Listo(m) = &*MOTOR.lock().unwrap() {
        return m.memoria();
    }
    None
}

#[cfg(feature = "gpu")]
fn listo() -> Option<std::sync::Arc<motor::Motor>> {
    match &*MOTOR.lock().ok()? {
        Interno::Listo(m) if !m.roto() => Some(m.clone()),
        _ => None,
    }
}

fn avisos_de(lista: &crate::dibujo::lista::Lista) -> u32 {
    let mut a = lista.avisos;
    for &k in lista.imagenes() {
        if let Some(crate::dibujo::lista::Orden::Imagen { img, .. }) = lista.ordenes.get(k as usize) {
            a |= *img.avisos.lock().unwrap();
        }
    }
    a
}

fn comprobar(escala: f64, lado: u32, destino: &[u8]) -> Resultado<()> {
    if !(escala.is_finite() && escala > 0.0) || lado == 0 || lado > 4096 || destino.len() < lado as usize * lado as usize * 4 {
        return Err(Error::Formato("tesela no válida".into()));
    }
    Ok(())
}

/// **Una tesela, por la GPU si se puede**: lo mismo que `dibujo::teselas::pintar_tesela` (los mismos píxeles salvo el
/// antialias: ver docs/gpu.md) y además por dónde fue. Si la GPU no está lista, si la tesela tiene algo que la
/// traducción no cubre, o si la GPU falla, la pinta el pintor de siempre.
#[allow(clippy::too_many_arguments)]
pub fn pintar_tesela(doc: &Documento, pagina: usize, escala: f64, lado: u32, t: Tesela, destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>) -> Resultado<(Informe, Via)> {
    comprobar(escala, lado, destino)?;
    #[cfg(feature = "gpu")]
    let t0 = std::time::Instant::now();
    #[allow(unused_mut)]
    let mut via = Via::Cpu("la GPU no está lista");
    #[cfg(feature = "gpu")]
    if let Some(m) = listo() {
        match por_gpu(&m, doc, pagina, escala, lado, t, destino, fondo, cancelar) {
            Ok((inf, ns_traducir)) => {
                TESELAS_GPU.fetch_add(1, Ordering::Relaxed);
                NS_GPU.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                NS_TRADUCIR.fetch_add(ns_traducir, Ordering::Relaxed);
                return Ok((inf, Via::Gpu));
            }
            Err(PorGpu::Error(e)) => return Err(e),
            Err(PorGpu::Cpu(m)) => via = Via::Cpu(m),
        }
    }
    let t1 = std::time::Instant::now();
    let inf = teselas::pintar_tesela(doc, pagina, escala, lado, t, destino, fondo, cancelar)?;
    TESELAS_CPU.fetch_add(1, Ordering::Relaxed);
    NS_CPU.fetch_add(t1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    Ok((inf, via))
}

#[cfg(feature = "gpu")]
enum PorGpu {
    Error(Error),
    Cpu(&'static str),
}

#[cfg(feature = "gpu")]
thread_local! {
    /// La escena de cada hilo (se reutiliza entre teselas: sus búferes ya tienen tamaño).
    static ESCENA: std::cell::RefCell<Option<(u32, vello_hybrid::Scene)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(feature = "gpu")]
#[allow(clippy::too_many_arguments)]
fn por_gpu(m: &motor::Motor, doc: &Documento, pagina: usize, escala: f64, lado: u32, t: Tesela, destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>) -> Result<(Informe, u64), PorGpu> {
    if lado > u16::MAX as u32 {
        return Err(PorGpu::Cpu("tesela demasiado grande"));
    }
    let lista = doc.lista_de_dibujo(pagina).map_err(PorGpu::Error)?;
    let disp = teselas::transformacion(escala, lado, t);
    let mut tr = escena::Traductor::nuevo(disp, lado, lado, cancelar);
    match tr.traducir(&lista, fondo, &mut escena::Mirar) {
        Ok(()) => {}
        Err(escena::Fallo::NoSoportado(q)) => return Err(PorGpu::Cpu(q)),
        Err(escena::Fallo::Cancelado) => return Err(PorGpu::Error(Error::Cancelado)),
    }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ESCENA.with(|celda| {
            let mut c = celda.borrow_mut();
            if c.as_ref().map(|(l, _)| *l != lado).unwrap_or(true) {
                *c = Some((lado, vello_hybrid::Scene::new(lado as u16, lado as u16)));
            }
            let escena = &mut c.as_mut().unwrap().1;
            escena.reset();
            let t0 = std::time::Instant::now();
            tr.traducir(&lista, fondo, escena).map_err(|_| "cancelada o cambió")?;
            let ns = t0.elapsed().as_nanos() as u64;
            m.pintar(escena, lado, destino).map_err(|e| {
                apuntar_error(e);
                "la GPU falló"
            })?;
            Ok::<u64, &'static str>(ns)
        })
    }));
    let ns = match r {
        Ok(Ok(ns)) => ns,
        Ok(Err(q)) => return Err(PorGpu::Cpu(q)),
        Err(_) => {
            apuntar_error("pánico en vello_hybrid".into());
            *MOTOR.lock().unwrap() = Interno::NoDisponible("pánico en vello_hybrid".into());
            return Err(PorGpu::Cpu("pánico en vello_hybrid"));
        }
    };
    let cancelado = cancelar.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) || doc.cancelado();
    Ok((Informe { avisos: avisos_de(&lista), ordenes: lista.ordenes.len(), pintadas: tr.pintadas, cancelado }, ns))
}

/// **La misma traducción, rasterizada con vello_cpu** (opción `vello-cpu`): para probar la traducción sin GPU y para el
/// banco. `Err(Fallo)` si la tesela tiene algo que la traducción no cubre. `hilos`: los de vello_cpu (0: este).
#[cfg(feature = "vello-cpu")]
#[allow(clippy::too_many_arguments)]
pub fn pintar_tesela_vello_cpu(doc: &Documento, pagina: usize, escala: f64, lado: u32, t: Tesela, destino: &mut [u8], fondo: Option<[u8; 4]>) -> Resultado<Result<Informe, escena::Fallo>> {
    comprobar(escala, lado, destino)?;
    if lado > u16::MAX as u32 {
        return Ok(Err(escena::Fallo::NoSoportado("tesela demasiado grande")));
    }
    let lista = doc.lista_de_dibujo(pagina)?;
    let disp = teselas::transformacion(escala, lado, t);
    let mut tr = escena::Traductor::nuevo(disp, lado, lado, None);
    if let Err(f) = tr.traducir(&lista, fondo, &mut escena::Mirar) {
        return Ok(Err(f));
    }
    let ajustes = vello_cpu::RenderSettings { num_threads: 0, ..Default::default() };
    let mut ctx = vello_cpu::RenderContext::new_with(lado as u16, lado as u16, ajustes);
    if let Err(f) = tr.traducir(&lista, fondo, &mut ctx) {
        return Ok(Err(f));
    }
    ctx.flush();
    let n = lado as usize * lado as usize * 4;
    let dest = &mut destino[..n];
    dest.fill(0);
    let mut pm = vello_cpu::Pixmap::new(lado as u16, lado as u16);
    ctx.render(&mut pm, &mut vello_cpu::Resources::default());
    dest.copy_from_slice(pm.data_as_u8_slice());
    Ok(Ok(Informe { avisos: avisos_de(&lista), ordenes: lista.ordenes.len(), pintadas: tr.pintadas, cancelado: false }))
}
