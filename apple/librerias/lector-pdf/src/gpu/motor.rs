//! **El motor GPU** (opción `gpu`): un dispositivo de wgpu y un `vello_hybrid::Renderer` para todo el proceso. Se
//! arranca en un hilo aparte ([preparar]): hasta que está listo (o si falla, o si el adaptador es de software y no se
//! pidió), las teselas se pintan con la CPU sin esperar. Las teselas de varios hilos se traducen a la vez (la parte de
//! CPU de vello_hybrid: tiras y cobertura) y se turnan solo para mandar a la GPU y leer el resultado.

use super::Medidas;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Qué APIs gráficas probar, en este orden: Vulkan, DX12, Metal y, al final, OpenGL ES (bits de [preparar]).
pub const VULKAN: u32 = 1;
pub const GLES: u32 = 2;
pub const DX12: u32 = 4;
pub const METAL: u32 = 8;

/// Lo que tarda como mucho una tesela en la GPU antes de darla por perdida (y pasar a la CPU).
const ESPERA: Duration = Duration::from_secs(2);

pub struct Motor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    interno: Mutex<Interno>,
    /// Se pone si el dispositivo se pierde o da un error: entonces todo vuelve a la CPU.
    roto: Arc<AtomicBool>,
    pub adaptador: String,
    pub api: String,
    pub software: bool,
    pub iniciar_ms: f64,
}

struct Interno {
    renderer: vello_hybrid::Renderer,
    res: vello_hybrid::Resources,
    lado: u32,
    tex: Option<(wgpu::Texture, wgpu::TextureView)>,
    buf: Option<wgpu::Buffer>,
}

/// `block_on` mínimo (las promesas de wgpu en nativo se cumplen al momento o al sondear el dispositivo).
fn esperar<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct Hilo(std::thread::Thread);
    impl Wake for Hilo {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Hilo(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park_timeout(Duration::from_millis(5));
    }
}

fn formato() -> wgpu::TextureFormat {
    wgpu::TextureFormat::Rgba8Unorm
}

impl Motor {
    /// Abre la GPU con la primera API de `apis` que dé un adaptador (sin los de software salvo `software`).
    pub fn abrir(apis: u32, software: bool, lado: u32) -> Result<Motor, String> {
        let t0 = Instant::now();
        let orden = [(VULKAN, wgpu::Backends::VULKAN, "Vulkan"), (DX12, wgpu::Backends::DX12, "DX12"), (METAL, wgpu::Backends::METAL, "Metal"), (GLES, wgpu::Backends::GL, "GLES")];
        let mut motivos = Vec::new();
        for (bit, b, nombre) in orden {
            if apis & bit == 0 {
                continue;
            }
            let instancia = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: b, ..wgpu::InstanceDescriptor::new_without_display_handle() });
            let adaptador = match esperar(instancia.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: None,
            })) {
                Ok(a) => a,
                Err(e) => {
                    motivos.push(format!("{nombre}: sin adaptador ({e})"));
                    continue;
                }
            };
            let info = adaptador.get_info();
            let es_software = info.device_type == wgpu::DeviceType::Cpu;
            if es_software && !software {
                // llvmpipe, SwiftShader, WARP: pintar en la CPU con vello por wgpu es más lento que el pintor propio.
                motivos.push(format!("{nombre}: {} es de software", info.name));
                continue;
            }
            let limites = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adaptador.limits());
            let (device, queue) = match esperar(adaptador.request_device(&wgpu::DeviceDescriptor {
                label: Some("pixpinpdf"),
                required_features: wgpu::Features::empty(),
                required_limits: limites,
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })) {
                Ok(x) => x,
                Err(e) => {
                    motivos.push(format!("{nombre}: {e}"));
                    continue;
                }
            };
            let roto = Arc::new(AtomicBool::new(false));
            {
                let r = roto.clone();
                device.on_uncaptured_error(Arc::new(move |e| {
                    r.store(true, Ordering::Relaxed);
                    super::apuntar_error(format!("wgpu: {e}"));
                }));
                let r = roto.clone();
                device.set_device_lost_callback(move |_, m| {
                    r.store(true, Ordering::Relaxed);
                    super::apuntar_error(format!("GPU perdida: {m}"));
                });
            }
            let renderer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                vello_hybrid::Renderer::new(&device, &vello_hybrid::RenderTargetConfig { format: formato(), width: lado, height: lado })
            }));
            let Ok((renderer, res)) = renderer else {
                motivos.push(format!("{nombre}: vello_hybrid no arrancó"));
                continue;
            };
            let m = Motor {
                device,
                queue,
                interno: Mutex::new(Interno { renderer, res, lado, tex: None, buf: None }),
                roto,
                adaptador: format!("{} ({:?}, {})", info.name, info.device_type, info.driver_info),
                api: nombre.to_string(),
                software: es_software,
                iniciar_ms: 0.0,
            };
            // Calentar: la primera tesela compila los sombreadores (que no la pague el usuario).
            let mut e = vello_hybrid::Scene::new(lado as u16, lado as u16);
            {
                use super::escena::Destino;
                use peniko::kurbo::{BezPath, Rect};
                e.pintura(peniko::color::AlphaColor::from_rgba8(255, 255, 255, 255));
                e.rellenar_rect(&Rect::new(0.0, 0.0, lado as f64, lado as f64));
                let mut p = BezPath::new();
                p.move_to((1.0, 1.0));
                p.line_to((30.0, 9.0));
                p.line_to((9.0, 30.0));
                p.close_path();
                e.recorte(&p);
                e.capa(0.5);
                e.pintura(peniko::color::AlphaColor::from_rgba8(0, 0, 0, 255));
                e.rellenar(&p);
                e.quitar();
                e.quitar();
            }
            let mut basura = vec![0u8; (lado * lado * 4) as usize];
            if let Err(err) = m.pintar(&e, lado, &mut basura) {
                motivos.push(format!("{nombre}: la prueba falló ({err})"));
                continue;
            }
            return Ok(Motor { iniciar_ms: t0.elapsed().as_secs_f64() * 1e3, ..m });
        }
        Err(if motivos.is_empty() { "ninguna API pedida".into() } else { motivos.join("; ") })
    }

    pub fn roto(&self) -> bool {
        self.roto.load(Ordering::Relaxed)
    }

    /// La memoria de la GPU que tiene reservada wgpu (Vulkan y DX12), si lo sabe.
    pub fn memoria(&self) -> Option<u64> {
        self.device.generate_allocator_report().map(|r| r.total_reserved_bytes)
    }

    /// Manda la escena a la GPU y deja los píxeles (RGBA premultiplicado) en `destino` (`lado`×`lado`×4).
    pub fn pintar(&self, escena: &vello_hybrid::Scene, lado: u32, destino: &mut [u8]) -> Result<(), String> {
        if self.roto() {
            return Err("la GPU dio un error antes".into());
        }
        let mut g = self.interno.lock().map_err(|_| "cerrojo envenenado".to_string())?;
        let fila = (lado * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        if g.lado != lado {
            let (r, res) = vello_hybrid::Renderer::new(&self.device, &vello_hybrid::RenderTargetConfig { format: formato(), width: lado, height: lado });
            g.renderer = r;
            g.res = res;
            g.lado = lado;
            g.tex = None;
            g.buf = None;
        }
        if g.tex.is_none() {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tesela"),
                size: wgpu::Extent3d { width: lado, height: lado, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: formato(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let vista = tex.create_view(&Default::default());
            g.tex = Some((tex, vista));
            g.buf = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lectura"),
                size: fila as u64 * lado as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
        }
        let Interno { renderer, res, tex, buf, .. } = &mut *g;
        let (tex, vista) = tex.as_ref().expect("puesta arriba");
        let buf = buf.as_ref().expect("puesto arriba");
        let mut enc = self.device.create_command_encoder(&Default::default());
        renderer
            .render(escena, res, &self.device, &self.queue, &mut enc, &vello_hybrid::RenderSize { width: lado, height: lado }, vista, &vello_hybrid::TextureBindings::new())
            .map_err(|e| format!("{e:?}"))?;
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(fila), rows_per_image: None } },
            wgpu::Extent3d { width: lado, height: lado, depth_or_array_layers: 1 },
        );
        let indice = self.queue.submit([enc.finish()]);
        let listo = Arc::new(Mutex::new(None));
        let l2 = listo.clone();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| *l2.lock().unwrap() = Some(r.is_ok()));
        self.device.poll(wgpu::PollType::Wait { submission_index: Some(indice), timeout: Some(ESPERA) }).map_err(|e| {
            self.roto.store(true, Ordering::Relaxed);
            format!("la GPU no respondió: {e}")
        })?;
        if *listo.lock().unwrap() != Some(true) {
            buf.unmap();
            return Err("no se pudo leer la tesela de la GPU".into());
        }
        {
            let datos = buf.slice(..).get_mapped_range();
            let w = lado as usize * 4;
            for (y, f) in destino.chunks_exact_mut(w).take(lado as usize).enumerate() {
                let o = y * fila as usize;
                f.copy_from_slice(&datos[o..o + w]);
            }
        }
        buf.unmap();
        if self.roto() {
            return Err("la GPU dio un error".into());
        }
        Ok(())
    }
}

/// Lo que se mide del motor para el informe (además de [Medidas]).
pub fn describir(m: &Motor, med: &Medidas) -> String {
    format!(
        "{} por {}{}: arranque {:.0} ms, {} teselas en GPU ({:.2} ms de media), {} en CPU; memoria de la GPU {}",
        m.adaptador,
        m.api,
        if m.software { " (de software)" } else { "" },
        m.iniciar_ms,
        med.teselas_gpu,
        if med.teselas_gpu > 0 { med.ns_gpu as f64 / med.teselas_gpu as f64 / 1e6 } else { 0.0 },
        med.teselas_cpu,
        m.memoria().map(|b| format!("{:.1} MB", b as f64 / 1048576.0)).unwrap_or_else(|| "desconocida".into())
    )
}
