//! **El 3D en la tarjeta**: el modelo BIM con profundidad, luz y sus aristas
//! vivas encima, y lo que va plano (letreros) despues. Tambien sabe que
//! elemento hay bajo un pixel y en que punto del mundo (para girar alrededor
//! de lo que se toca y acercarse hacia ahi).
//!
//! Los sombreadores se compilan la primera vez que se usan: el visor de
//! planos no paga nada.
//!
//! Este modulo habla con Direct3D: cada `unsafe` lleva su `// SAFETY:`.

use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D::{
    D3D_PRIMITIVE_TOPOLOGY_LINELIST, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::gpu::{Gpu, PintarEncima, PlanoGpu, Vista, compilar_de, elemento};
use crate::modelo3d::Modelo3d;
use crate::modelo3d::V3;
use crate::trozos3d::{Barato, Diag3d, MINIMO_PX, TRAMOS_MAX, Trozos};

const SOMBREADORES_3D: &str = r#"
cbuffer Vista3d : register(b1) {
    row_major float4x4 mvp;
    float4 luz;      // hacia la luz (xyz)
    float4 ojo;      // la camara (xyz)
    float4 corte;    // x: 1 si hay caja de seccion, z: el radio de los puntos en pixeles
    float4 sec_min;  // la caja de seccion (xyz), relativa al origen
    float4 sec_max;
    uint elegido;    // elemento resaltado + 1 (0: ninguno)
    float claro;     // 1 fondo claro
    float2 pantalla; // ancho y alto en pixeles
    uint aislado;    // el unico elemento que se ve + 1 (0: todos)
    // Las aristas: x, los pixeles que mide una unidad a distancia 1; y, el
    // piso de la gama (0: las apretadas se quitan); z, 1 si hay separaciones.
    float3 arista;
};

// Lo que separa las aristas de cada elemento (`Modelo3d::separacion_de_aristas`).
StructuredBuffer<float> separacion : register(t0);

struct S3 {
    float4 pos : SV_Position;
    float3 n : NORMAL;
    float4 c : COLOR;
    float3 w : MUNDO;
    nointerpolation uint e : ELEM;
    // Las marcas del croquis (bits 29 a 31 de la normal): 1 sin luz, 2 de
    // contraste (negro en fondo claro, blanco en oscuro), 4 tono de pluma. El BIM no las usa.
    nointerpolation uint f : MARCA;
};

float3 normal_de(uint n) {
    int3 v = int3(int(n << 24) >> 24, int(n << 16) >> 24, int(n << 8) >> 24);
    return float3(v) / 127.0;
}
float4 color_de(uint c) {
    return float4(c & 255, (c >> 8) & 255, (c >> 16) & 255, (c >> 24) & 255) / 255.0;
}

S3 vs_3d(float3 p : POS, uint n : NORMAL, uint c : COLOR, uint e : ELEM) {
    S3 o;
    o.pos = mul(float4(p, 1), mvp);
    o.n = normal_de(n);
    o.c = color_de(c);
    o.w = p;
    o.e = e;
    o.f = (n >> 29) & 7;
    return o;
}

float3 de_contraste(S3 i) {
    if ((i.f & 2) != 0) return claro > 0.5 ? float3(0, 0, 0) : float3(1, 1, 1);
    return i.c.rgb;
}

// **La caja de seccion** (la de Revit): lo de fuera no se ve.
void cortar(float3 w, uint e) {
    if (corte.x > 0.5 && (any(w < sec_min.xyz) || any(w > sec_max.xyz))) discard;
    // Aislado: solo ese elemento.
    if (aislado != 0 && e + 1 != aislado) discard;
}

// Donde el rayo del ojo a `w` entra en la caja (en fraccion del camino;
// <= 0 si el ojo ya esta dentro) y por que cara (su normal, hacia fuera).
float entrada(float3 w, out float3 cara) {
    float3 d = w - ojo.xyz;
    d = (abs(d) < 1e-9) ? 1e-9 : d;
    float3 t1 = (sec_min.xyz - ojo.xyz) / d;
    float3 t2 = (sec_max.xyz - ojo.xyz) / d;
    float3 tn = min(t1, t2);
    float t = max(tn.x, max(tn.y, tn.z));
    float3 eje = (tn.x >= t) ? float3(1, 0, 0) : ((tn.y >= t) ? float3(0, 1, 0) : float3(0, 0, 1));
    cara = -eje * sign(d);
    return t;
}

// **La tapa del corte**: con la caja puesta, lo que se ve de un solido por
// el hueco que abre una cara de la caja es su cara de dentro. Esa es la
// tapa: se pinta maciza, como la seccion. La cara se mira con su normal
// geometrica (vuelta hacia el ojo) contra la guardada: asi las normales
// suaves no enganan en los bordes.
bool es_tapa(S3 i) {
    if (corte.x < 0.5) return false;
    float3 g = cross(ddx(i.w), ddy(i.w));
    if (dot(g, ojo.xyz - i.w) < 0) g = -g;
    float3 cara;
    return dot(i.n, g) < 0 && entrada(i.w, cara) > 0;
}

// El punto de la tapa: donde el rayo entra en la caja.
float3 en_el_corte(float3 w) {
    float3 cara;
    float t = max(entrada(w, cara), 0);
    return ojo.xyz + (w - ojo.xyz) * t;
}

float4 sombrear(S3 i) {
    if ((i.f & 4) != 0) {
        // **El tono de pluma del croquis** (`Croquis3DPluma.kt`): el color
        // elegido en el medio, hacia el blanco donde da la luz y hacia el
        // negro en el flanco, un 42 % a cada lado. Una tinta clara sigue clara.
        float3 np = normalize(i.n);
        if (dot(np, normalize(ojo.xyz - i.w)) < 0) np = -np;
        float t = dot(np, luz.xyz) * 0.42;
        float3 cp = t > 0 ? lerp(i.c.rgb, float3(1, 1, 1), t) : i.c.rgb * (1 + t);
        if (i.e + 1 == elegido) cp = lerp(cp, float3(0.10, 0.55, 1.0), 0.55);
        return float4(cp, i.c.a);
    }
    if (i.f != 0) {
        float3 plano = de_contraste(i);
        if (i.e + 1 == elegido) plano = lerp(plano, float3(0.10, 0.55, 1.0), 0.55);
        return float4(plano, i.c.a);
    }
    float3 n = normalize(i.n);
    float3 v = normalize(ojo.xyz - i.w);
    if (dot(n, v) < 0) n = -n;   // las dos caras
    float dif = saturate(dot(n, luz.xyz));
    float cielo = 0.5 + 0.5 * n.z;
    float3 h = normalize(luz.xyz + v);
    float brillo = pow(saturate(dot(n, h)), 40.0) * 0.12;
    float3 col = i.c.rgb * (0.30 + 0.22 * cielo + 0.55 * dif) + brillo;
    if (i.e + 1 == elegido) col = lerp(col, float3(0.10, 0.55, 1.0), 0.55);
    return float4(col, i.c.a);
}

// Lo opaco sin las tapas (van despues, en `ps_tapa`).
float4 ps_3d(S3 i) : SV_Target {
    cortar(i.w, i.e);
    if (es_tapa(i)) discard;
    return sombrear(i);
}

// Los vidrios: las dos caras, como siempre.
float4 ps_vidrio(S3 i) : SV_Target {
    cortar(i.w, i.e);
    return sombrear(i);
}

// La tapa: plana, mirando arriba y algo mas oscura que el elemento, para
// que se lea como corte.
float4 ps_tapa(S3 i) : SV_Target {
    cortar(i.w, i.e);
    if (!es_tapa(i)) discard;
    float3 cara;
    entrada(i.w, cara);
    float dif = saturate(dot(cara, luz.xyz));
    float3 col = i.c.rgb * (0.40 + 0.12 * (0.5 + 0.5 * cara.z) + 0.55 * dif) * 0.8;
    if (i.e + 1 == elegido) col = lerp(col, float3(0.10, 0.55, 1.0), 0.55);
    return float4(col, 1);
}

// Un punto: 4 vertices en el mismo sitio; la esquina (byte alto de la
// normal) lo abre en pantalla a un tamano fijo.
S3 vs_punto(float3 p : POS, uint n : NORMAL, uint c : COLOR, uint e : ELEM) {
    S3 o = vs_3d(p, 0, c, e);
    uint k = (n >> 24) & 3;
    float2 d = float2((k & 1) ? 1.0 : -1.0, (k & 2) ? 1.0 : -1.0);
    o.pos.xy += d * corte.z * 2.0 / pantalla * o.pos.w;
    o.n = float3(d, 0);
    return o;
}

float4 ps_punto(S3 i) : SV_Target {
    cortar(i.w, i.e);
    float r = length(i.n.xy);
    if (r > 1.0) discard;
    float3 col = i.c.rgb;
    if (i.e + 1 == elegido) col = float3(0.10, 0.55, 1.0);
    if (r > 0.62) col *= 0.35;
    return float4(col, 1);
}

float4 ps_linea(S3 i) : SV_Target {
    cortar(i.w, i.e);
    if (i.e + 1 == elegido) return float4(0.10, 0.55, 1.0, 1);
    return float4(de_contraste(i), i.c.a);
}

// **Las aristas que se sostienen** (como el Pintor3D de Android, 6f0951e6:
// «las lineas se vuelven un conjunto de cuadraditos»): un poco hacia el ojo
// por su mismo rayo (en pantalla no se mueven; en profundidad ganan a su cara,
// que de lejos empataba con ellas), y con la fuerza que les toca segun lo
// apretadas que caen las de su elemento: muchas en un pixel centellean a
// puntos al girar, y se atenuan (o se quitan en la gama baja). La fuerza va
// en el alfa del color.
static const float ACERCAR = 0.001;
static const float SEPARACION_HOLGADA = 3.0;
S3 vs_arista(float3 p : POS, uint n : NORMAL, uint c : COLOR, uint e : ELEM) {
    S3 o = vs_3d(p, n, c, e);
    o.pos = mul(float4(p + (ojo.xyz - p) * ACERCAR, 1), mvp);
    o.c.a = 1.0;
    if (arista.z > 0.5 && o.pos.w > 0.0) {
        uint cuantos, paso;
        separacion.GetDimensions(cuantos, paso);
        float sep = e < cuantos ? separacion[e] : 0.0;
        if (sep > 0.0) {
            float f = saturate(sep * arista.x / o.pos.w / SEPARACION_HOLGADA);
            if (arista.y <= 0.0) {
                if (f < 0.3333) f = 0.0;
            } else {
                f = max(f, arista.y);
            }
            o.c.a = f;
        }
    }
    return o;
}

float4 ps_arista(S3 i) : SV_Target {
    cortar(i.w, i.e);
    if (i.c.a < 0.02) discard;
    float3 base = i.c.rgb * 0.28;
    if (i.e + 1 == elegido) base = float3(0.0, 0.30, 0.75);
    return float4(base, (claro > 0.5 ? 0.75 : 0.85) * i.c.a);
}

struct Eleccion { uint id : SV_Target0; float4 mundo : SV_Target1; };
Eleccion ps_id(S3 i) {
    cortar(i.w, i.e);
    if (i.n.z == 0 && length(i.n.xy) > 1.05) discard;
    Eleccion o;
    o.id = i.e + 1;
    // En una tapa, el punto es el del corte: alli se gira y se acerca.
    // (Un punto no tiene cara: su normal geometrica es cero y no es tapa.)
    o.mundo = float4(es_tapa(i) ? en_el_corte(i.w) : i.w, 1);
    return o;
}
"#;

/// Lo que el sombreador 3D sabe de la vista.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vista3d {
    pub mvp: [[f32; 4]; 4],
    pub luz: [f32; 4],
    pub ojo: [f32; 4],
    pub corte: [f32; 4],
    pub sec_min: [f32; 4],
    pub sec_max: [f32; 4],
    pub elegido: u32,
    pub claro: f32,
    pub pantalla: [f32; 2],
    pub aislado: u32,
    /// Las aristas: los pixeles que mide una unidad a distancia 1, el piso
    /// de la gama ([`piso_de_aristas`]) y 1 si hay separaciones.
    pub arista: [f32; 3],
}

/// Hasta cuanto se atenuan las aristas apretadas (las de un elemento que
/// caen varias en un pixel): en la gama baja se quitan (0); en las demas,
/// hasta una quinta parte (como `pisoDeAristas` de Android).
pub fn piso_de_aristas(g: crate::calidad::Gama) -> f32 {
    match g {
        crate::calidad::Gama::Baja => 0.0,
        _ => 0.2,
    }
}

/// Los pixeles que mide una unidad del mundo a distancia 1 de la camara
/// (la `arista.x` de [`Vista3d`]): con el angulo de vision vertical `fov` y
/// `alto` pixeles.
pub fn pixeles_a_distancia_uno(fov: f64, alto: u32) -> f32 {
    (alto.max(1) as f64 / 2.0 / (fov / 2.0).tan()) as f32
}

/// El modelo en la tarjeta.
pub struct ModeloGpu {
    vertices: Option<ID3D11Buffer>,
    opacos: Option<ID3D11Buffer>,
    transparentes: Option<ID3D11Buffer>,
    aristas: Option<ID3D11Buffer>,
    lineas: Option<ID3D11Buffer>,
    puntos: Option<ID3D11Buffer>,
    /// Lo que separa las aristas de cada elemento (`vs_arista`).
    separacion: Option<ID3D11ShaderResourceView>,
    n_opacos: u32,
    n_transparentes: u32,
    n_aristas: u32,
    n_lineas: u32,
    n_puntos: u32,
    /// Los opacos y las aristas partidos en trozos con su caja (sus bufers
    /// ya van reordenados), para pintar solo lo que cae en la pantalla
    /// ([`crate::trozos3d`]); `None`: la lista entera, como antes.
    trozos_opacos: Option<Trozos>,
    trozos_aristas: Option<Trozos>,
    /// **Las cajas baratas de lo detallado** (Android e8960833): sus indices
    /// (sus vertices van detras de los del modelo), sus trozos y la copia de
    /// lo de cada una para rehacerlas al esconder algo. Solo si lo opaco va
    /// en trozos.
    cajas: Option<ID3D11Buffer>,
    n_cajas: u32,
    trozos_cajas: Option<Trozos>,
    cajas_cpu: (Vec<V3>, Vec<u32>),
    /// El orden nuevo de los vertices (`nuevo[viejo]`): los de cada trozo,
    /// seguidos ([`crate::trozos3d::contiguos`]).
    nuevo: Vec<u32>,
    detallado: Vec<bool>,
    /// Lo que se quita en marcha: lo que mide menos de estos pixeles y lo
    /// detallado que va con su caja ([`ModeloGpu::poner_marcha`]).
    marcha: std::cell::Cell<(f32, Barato)>,
    /// Lo que se pinto en el ultimo fotograma.
    diag: std::cell::Cell<Diag3d>,
}

impl ModeloGpu {
    /// Lo que se pinto en el ultimo fotograma ([`Diag3d`]).
    pub fn diagnostico(&self) -> Diag3d {
        self.diag.get()
    }

    /// **Lo barato del fotograma que viene** (el nivel de
    /// `pindesk_geom::ritmo::Ritmo3d`): no se pinta lo que mide menos de
    /// `minimo_px`, y lo detallado de menos de `cajas_bajo_px` va con su
    /// caja (0: ninguna). Quieto: [`MINIMO_PX`] y 0.
    pub fn poner_marcha(&self, minimo_px: f32, cajas_bajo_px: f32) {
        let barato = if cajas_bajo_px > 0.0 && self.trozos_cajas.is_some() {
            Barato::QuitarBajo(cajas_bajo_px)
        } else {
            Barato::Nada
        };
        self.marcha.set((minimo_px.max(MINIMO_PX), barato));
    }

    /// Los triangulos (opacos y vidrios) y las aristas que tiene, para lo
    /// que pesa ([`pindesk_geom::ritmo::Ritmo3d::complejidad`]).
    pub fn cuantos(&self) -> (u64, u64) {
        (
            u64::from(self.n_opacos + self.n_transparentes) / 3,
            u64::from(self.n_aristas) / 2,
        )
    }

    /// Cuantos elementos van con caja barata.
    pub fn con_caja(&self) -> usize {
        self.cajas_cpu.1.len() / 36
    }
}

/// Una lista de indices con los vertices en su orden nuevo.
fn renumerar(l: &[u32], nuevo: &[u32]) -> Vec<u32> {
    l.iter()
        .map(|&i| nuevo.get(i as usize).copied().unwrap_or(i))
        .collect()
}

/// Las cajas de los elementos que `ver` deja (los de `todas`), con sus
/// trozos (sus indices ya llevan `base`).
fn cajas_en_trozos(
    todas: &(Vec<V3>, Vec<u32>),
    base: u32,
    ver: &dyn Fn(u32) -> bool,
) -> (Vec<u32>, Option<Trozos>) {
    let (vs, ix) = todas;
    let locales: Vec<u32> = ix
        .chunks_exact(3)
        .filter(|t| {
            vs.get((t[0] - base) as usize)
                .is_some_and(|v| ver(v.elemento))
        })
        .flat_map(|t| [t[0] - base, t[1] - base, t[2] - base])
        .collect();
    let n_el = vs
        .iter()
        .map(|v| v.elemento as usize + 1)
        .max()
        .unwrap_or(0);
    match Trozos::de_con(vs, &locales, 3, n_el, crate::trozos3d::POR_TROZO, 1) {
        Some((orden, t)) => (orden.into_iter().map(|i| i + base).collect(), Some(t)),
        None => (Vec::new(), None),
    }
}

/// La lista `l` (de a `pp`) reordenada en trozos si merece la pena; si no,
/// tal cual.
fn en_trozos(
    m: &Modelo3d,
    l: Vec<u32>,
    pp: usize,
    detallado: Option<&[bool]>,
) -> (Vec<u32>, Option<Trozos>) {
    if !crate::trozos3d::con_trozos() {
        return (l, None);
    }
    match Trozos::de_con_detalle(&m.vertices, &l, pp, m.elementos.len(), detallado) {
        Some((orden, t)) => (orden, Some(t)),
        None => (l, None),
    }
}

/// Los opacos y las aristas en trozos a la vez, cada lista en su hilo (con
/// 3,6 millones de triangulos, unos 0,35 s en un hilo).
type EnTrozos = (Vec<u32>, Option<Trozos>);
fn en_trozos_las_dos(
    m: &Modelo3d,
    opacos: Vec<u32>,
    aristas: Vec<u32>,
    detallado: &[bool],
) -> (EnTrozos, EnTrozos) {
    std::thread::scope(|s| {
        let h = s.spawn(|| en_trozos(m, aristas, 2, None));
        let o = en_trozos(m, opacos, 3, Some(detallado));
        let a = h.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        (o, a)
    })
}

/// Pinta `n` indices del bufer ya puesto: enteros o, con trozos, solo los
/// `tramos` de este fotograma. Cuenta los dibujos y los indices.
///
/// # Safety
///
/// `ctx` con el bufer de indices, la topologia y los sombreadores puestos.
unsafe fn pintar_tramos(
    ctx: &ID3D11DeviceContext,
    n: u32,
    tramos: Option<&[(u32, u32)]>,
    d: &mut Diag3d,
) {
    // SAFETY: lo dice la funcion; los tramos caben en el bufer (salen de sus
    // trozos).
    unsafe {
        match tramos {
            Some(t) => {
                for &(desde, cuantos) in t {
                    ctx.DrawIndexed(cuantos, desde, 0);
                    d.dibujos += 1;
                    d.indices += cuantos as u64;
                }
            }
            None => {
                ctx.DrawIndexed(n, 0, 0);
                d.dibujos += 1;
                d.indices += n as u64;
            }
        }
    }
}

pub(crate) struct Tres {
    vs: ID3D11VertexShader,
    vs_punto: ID3D11VertexShader,
    vs_arista: ID3D11VertexShader,
    ps_punto: ID3D11PixelShader,
    ps_linea: ID3D11PixelShader,
    ps: ID3D11PixelShader,
    ps_vidrio: ID3D11PixelShader,
    ps_tapa: ID3D11PixelShader,
    ps_arista: ID3D11PixelShader,
    ps_id: ID3D11PixelShader,
    il: ID3D11InputLayout,
    cb: ID3D11Buffer,
    /// Escribe y prueba profundidad; solo prueba (vidrios y aristas).
    prof: ID3D11DepthStencilState,
    prof_leer: ID3D11DepthStencilState,
    /// Los solidos un poco hacia atras: asi las aristas quedan encima.
    raster_solido: ID3D11RasterizerState,
    raster_aristas: ID3D11RasterizerState,
    raster_id: ID3D11RasterizerState,
    profundidad: Option<ID3D11DepthStencilView>,
    eleccion: Option<Destinos>,
    /// **El ojo de pez curvo del paseo** (Android 878b8546 y 5eddc8ea): lo
    /// que va al sombreador ([`pindesk_geom::paseo::juego::Curva::uniformes`])
    /// si esta puesto, y su lienzo (se hace la primera vez).
    curva: Option<[f32; 4]>,
    pez: Option<Pez>,
}

/// El lienzo y los sombreadores de la pasada que curva.
struct Pez {
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    muestreo: ID3D11SamplerState,
    cb: ID3D11Buffer,
    ancho: u32,
    alto: u32,
}

/// La pasada que curva: un triangulo que cubre la pantalla y, en cada
/// pixel, el punto del lienzo del que sale (la cuenta de `Curva::fuente`).
const SOMBREADOR_PEZ: &str = r#"
cbuffer Curva : register(b0) { float4 curva; };
Texture2D lienzo : register(t0);
SamplerState muestreo : register(s0);
struct S { float4 p : SV_Position; float2 q : TEXCOORD0; };
S vs_pez(uint i : SV_VertexID) {
    S o;
    float2 c = float2((i << 1) & 2, i & 2);
    o.q = c * float2(2.0, -2.0) + float2(-1.0, 1.0);
    o.p = float4(o.q, 0.0, 1.0);
    return o;
}
float4 ps_pez(S i) : SV_Target {
    float2 q = i.q * curva.zw;
    float2 f = i.q * (curva.y / (1.0 - dot(q, q) * curva.x));
    float2 uv = float2(f.x * 0.5 + 0.5, 0.5 - f.y * 0.5);
    if (any(uv < 0.0) || any(uv > 1.0)) return float4(0.0, 0.0, 0.0, 1.0);
    return float4(lienzo.SampleLevel(muestreo, uv, 0).rgb, 1.0);
}
"#;

struct Destinos {
    id: (ID3D11Texture2D, ID3D11RenderTargetView),
    mundo: (ID3D11Texture2D, ID3D11RenderTargetView),
    prof: ID3D11DepthStencilView,
    copia_id: ID3D11Texture2D,
    copia_mundo: ID3D11Texture2D,
}

impl Tres {
    pub(crate) fn soltar_destinos(&mut self) {
        self.profundidad = None;
        self.eleccion = None;
        self.pez = None;
    }
}

fn falta() -> windows::core::Error {
    windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
}

fn bytes_de<T: Copy>(v: &[T]) -> &[u8] {
    // SAFETY: tipos `Copy` de solo numeros de 4 bytes, sin relleno.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

impl Gpu {
    fn preparar_3d(&mut self) -> windows::core::Result<()> {
        if self.tres.is_some() {
            return Ok(());
        }
        let d = &self.dispositivo;
        let vs = compilar_de(SOMBREADORES_3D, s!("vs_3d"), s!("vs_5_0"))?;
        let ps = compilar_de(SOMBREADORES_3D, s!("ps_3d"), s!("ps_5_0"))?;
        let pa = compilar_de(SOMBREADORES_3D, s!("ps_arista"), s!("ps_5_0"))?;
        let pi = compilar_de(SOMBREADORES_3D, s!("ps_id"), s!("ps_5_0"))?;
        let vp = compilar_de(SOMBREADORES_3D, s!("vs_punto"), s!("vs_5_0"))?;
        let va = compilar_de(SOMBREADORES_3D, s!("vs_arista"), s!("vs_5_0"))?;
        let pp = compilar_de(SOMBREADORES_3D, s!("ps_punto"), s!("ps_5_0"))?;
        let pl = compilar_de(SOMBREADORES_3D, s!("ps_linea"), s!("ps_5_0"))?;
        let pv = compilar_de(SOMBREADORES_3D, s!("ps_vidrio"), s!("ps_5_0"))?;
        let pt = compilar_de(SOMBREADORES_3D, s!("ps_tapa"), s!("ps_5_0"))?;
        // SAFETY: llamadas sobre el dispositivo propio; descripciones locales.
        unsafe {
            let (mut v, mut p, mut p2, mut p3, mut il, mut cb) =
                (None, None, None, None, None, None);
            d.CreateVertexShader(&vs, None, Some(&mut v))?;
            d.CreatePixelShader(&ps, None, Some(&mut p))?;
            d.CreatePixelShader(&pa, None, Some(&mut p2))?;
            d.CreatePixelShader(&pi, None, Some(&mut p3))?;
            let (mut v2, mut p4, mut p5, mut v3) = (None, None, None, None);
            d.CreateVertexShader(&vp, None, Some(&mut v2))?;
            d.CreateVertexShader(&va, None, Some(&mut v3))?;
            d.CreatePixelShader(&pp, None, Some(&mut p4))?;
            d.CreatePixelShader(&pl, None, Some(&mut p5))?;
            let (mut p6, mut p7) = (None, None);
            d.CreatePixelShader(&pv, None, Some(&mut p6))?;
            d.CreatePixelShader(&pt, None, Some(&mut p7))?;
            d.CreateInputLayout(
                &[
                    elemento(s!("POS"), DXGI_FORMAT_R32G32B32_FLOAT, 0, false),
                    elemento(s!("NORMAL"), DXGI_FORMAT_R32_UINT, 12, false),
                    elemento(s!("COLOR"), DXGI_FORMAT_R32_UINT, 16, false),
                    elemento(s!("ELEM"), DXGI_FORMAT_R32_UINT, 20, false),
                ],
                &vs,
                Some(&mut il),
            )?;
            d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: std::mem::size_of::<Vista3d>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut cb),
            )?;
            let prof_desc = |escribe: bool| D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: if escribe {
                    D3D11_DEPTH_WRITE_MASK_ALL
                } else {
                    D3D11_DEPTH_WRITE_MASK_ZERO
                },
                DepthFunc: D3D11_COMPARISON_LESS_EQUAL,
                ..Default::default()
            };
            let (mut pr, mut pl) = (None, None);
            d.CreateDepthStencilState(&prof_desc(true), Some(&mut pr))?;
            d.CreateDepthStencilState(&prof_desc(false), Some(&mut pl))?;
            let raster = |sesgo: i32, pendiente: f32, msaa: bool| D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthBias: sesgo,
                SlopeScaledDepthBias: pendiente,
                DepthClipEnable: true.into(),
                MultisampleEnable: msaa.into(),
                AntialiasedLineEnable: (!msaa).into(),
                ..Default::default()
            };
            let msaa = self.muestras > 1;
            let (mut rs, mut ra, mut ri) = (None, None, None);
            d.CreateRasterizerState(&raster(800, 1.5, msaa), Some(&mut rs))?;
            d.CreateRasterizerState(&raster(0, 0.0, msaa), Some(&mut ra))?;
            d.CreateRasterizerState(&raster(0, 0.0, false), Some(&mut ri))?;
            self.tres = Some(Tres {
                vs: v.ok_or_else(falta)?,
                vs_punto: v2.ok_or_else(falta)?,
                vs_arista: v3.ok_or_else(falta)?,
                ps_punto: p4.ok_or_else(falta)?,
                ps_linea: p5.ok_or_else(falta)?,
                ps: p.ok_or_else(falta)?,
                ps_vidrio: p6.ok_or_else(falta)?,
                ps_tapa: p7.ok_or_else(falta)?,
                ps_arista: p2.ok_or_else(falta)?,
                ps_id: p3.ok_or_else(falta)?,
                il: il.ok_or_else(falta)?,
                cb: cb.ok_or_else(falta)?,
                prof: pr.ok_or_else(falta)?,
                prof_leer: pl.ok_or_else(falta)?,
                raster_solido: rs.ok_or_else(falta)?,
                raster_aristas: ra.ok_or_else(falta)?,
                raster_id: ri.ok_or_else(falta)?,
                profundidad: None,
                eleccion: None,
                curva: None,
                pez: None,
            });
        }
        Ok(())
    }

    fn textura(
        &self,
        formato: DXGI_FORMAT,
        muestras: u32,
        bind: D3D11_BIND_FLAG,
        ancho: u32,
        alto: u32,
    ) -> windows::core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: ancho,
            Height: alto,
            MipLevels: 1,
            ArraySize: 1,
            Format: formato,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: muestras,
                Quality: 0,
            },
            Usage: if bind.0 == 0 {
                D3D11_USAGE_STAGING
            } else {
                D3D11_USAGE_DEFAULT
            },
            BindFlags: bind.0 as u32,
            CPUAccessFlags: if bind.0 == 0 {
                D3D11_CPU_ACCESS_READ.0 as u32
            } else {
                0
            },
            ..Default::default()
        };
        let mut t = None;
        // SAFETY: descripcion local; dispositivo propio.
        unsafe {
            self.dispositivo
                .CreateTexture2D(&desc, None, Some(&mut t))?
        };
        t.ok_or_else(falta)
    }

    fn vista_profundidad(
        &self,
        t: &ID3D11Texture2D,
    ) -> windows::core::Result<ID3D11DepthStencilView> {
        let mut v = None;
        // SAFETY: textura propia con BIND_DEPTH_STENCIL.
        unsafe {
            self.dispositivo
                .CreateDepthStencilView(t, None, Some(&mut v))?
        };
        v.ok_or_else(falta)
    }

    fn vista_destino(&self, t: &ID3D11Texture2D) -> windows::core::Result<ID3D11RenderTargetView> {
        let mut v = None;
        // SAFETY: textura propia con BIND_RENDER_TARGET.
        unsafe {
            self.dispositivo
                .CreateRenderTargetView(t, None, Some(&mut v))?
        };
        v.ok_or_else(falta)
    }

    /// Sube el modelo 3D: lo opaco y las aristas en trozos (lo detallado
    /// aparte, con sus cajas baratas detras de los vertices del modelo), y
    /// los vertices en el orden de los trozos (los de cada uno, seguidos).
    pub fn subir_3d(&self, m: &Modelo3d) -> windows::core::Result<ModeloGpu> {
        let detallado = crate::trozos3d::detallados(m);
        let ((opacos, trozos_opacos), (aristas, trozos_aristas)) =
            en_trozos_las_dos(m, m.opacos.clone(), m.aristas.clone(), &detallado);
        let nv = m.vertices.len();
        let nuevo = crate::trozos3d::contiguos(
            nv,
            &[&opacos, &m.transparentes, &aristas, &m.lineas, &m.puntos],
        );
        let mut ordenados = vec![
            V3 {
                pos: [0.0; 3],
                normal: 0,
                color: 0,
                elemento: 0
            };
            nv
        ];
        for (viejo, v) in m.vertices.iter().enumerate() {
            ordenados[nuevo[viejo] as usize] = *v;
        }
        // Las cajas, solo con lo opaco en trozos (un modelo chico va fluido).
        let cajas_cpu = if trozos_opacos.is_some() {
            crate::trozos3d::cajas(m, &detallado, nv as u32)
        } else {
            (Vec::new(), Vec::new())
        };
        let (cajas, trozos_cajas) = cajas_en_trozos(&cajas_cpu, nv as u32, &|_| true);
        ordenados.extend_from_slice(&cajas_cpu.0);
        let vb: Vec<u32> = ordenados
            .iter()
            .flat_map(|v| {
                [
                    v.pos[0].to_bits(),
                    v.pos[1].to_bits(),
                    v.pos[2].to_bits(),
                    v.normal,
                    v.color,
                    v.elemento,
                ]
            })
            .collect();
        drop(ordenados);
        let (opacos, aristas) = (renumerar(&opacos, &nuevo), renumerar(&aristas, &nuevo));
        if !cajas.is_empty() {
            tracing::info!(
                elementos = cajas.len() / 36,
                "3d: cajas baratas de lo detallado"
            );
        }
        Ok(ModeloGpu {
            vertices: self.buffer(bytes_de(&vb), D3D11_BIND_VERTEX_BUFFER, 0)?,
            opacos: self.buffer(bytes_de(&opacos), D3D11_BIND_INDEX_BUFFER, 0)?,
            transparentes: self.buffer(
                bytes_de(&renumerar(&m.transparentes, &nuevo)),
                D3D11_BIND_INDEX_BUFFER,
                0,
            )?,
            aristas: self.buffer(bytes_de(&aristas), D3D11_BIND_INDEX_BUFFER, 0)?,
            lineas: self.buffer(
                bytes_de(&renumerar(&m.lineas, &nuevo)),
                D3D11_BIND_INDEX_BUFFER,
                0,
            )?,
            puntos: self.buffer(
                bytes_de(&renumerar(&m.puntos, &nuevo)),
                D3D11_BIND_INDEX_BUFFER,
                0,
            )?,
            separacion: if m.aristas.is_empty() {
                None
            } else {
                self.estructurado(bytes_de(&m.separacion_de_aristas()), 4)?
            },
            n_lineas: m.lineas.len() as u32,
            n_puntos: m.puntos.len() as u32,
            n_opacos: m.opacos.len() as u32,
            n_transparentes: m.transparentes.len() as u32,
            n_aristas: m.aristas.len() as u32,
            trozos_opacos,
            trozos_aristas,
            cajas: self.buffer(bytes_de(&cajas), D3D11_BIND_INDEX_BUFFER, 0)?,
            n_cajas: cajas.len() as u32,
            trozos_cajas,
            cajas_cpu,
            nuevo,
            detallado,
            marcha: std::cell::Cell::new((MINIMO_PX, Barato::Nada)),
            diag: Default::default(),
        })
    }

    /// Lo que se ve, de nuevo: solo los elementos para los que `ver` dice
    /// que si (los indices se rehacen; los vertices se quedan).
    pub fn filtrar_3d(
        &self,
        g: &mut ModeloGpu,
        m: &Modelo3d,
        ver: &dyn Fn(u32) -> bool,
    ) -> windows::core::Result<()> {
        let f = |l: &[u32], paso: usize| -> Vec<u32> {
            l.chunks_exact(paso)
                .filter(|t| {
                    m.vertices
                        .get(t[0] as usize)
                        .is_some_and(|v| ver(v.elemento))
                })
                .flatten()
                .copied()
                .collect()
        };
        let (o, t, a, l, p) = (
            f(&m.opacos, 3),
            f(&m.transparentes, 3),
            f(&m.aristas, 2),
            f(&m.lineas, 2),
            f(&m.puntos, 6),
        );
        let ((o, trozos_opacos), (a, trozos_aristas)) = en_trozos_las_dos(m, o, a, &g.detallado);
        let r = |l: &[u32]| renumerar(l, &g.nuevo);
        g.opacos = self.buffer(bytes_de(&r(&o)), D3D11_BIND_INDEX_BUFFER, 0)?;
        g.transparentes = self.buffer(bytes_de(&r(&t)), D3D11_BIND_INDEX_BUFFER, 0)?;
        g.aristas = self.buffer(bytes_de(&r(&a)), D3D11_BIND_INDEX_BUFFER, 0)?;
        (g.trozos_opacos, g.trozos_aristas) = (trozos_opacos, trozos_aristas);
        g.lineas = self.buffer(bytes_de(&r(&l)), D3D11_BIND_INDEX_BUFFER, 0)?;
        g.puntos = self.buffer(bytes_de(&r(&p)), D3D11_BIND_INDEX_BUFFER, 0)?;
        // Las cajas, de lo que se sigue viendo (sin trozos de lo opaco, ninguna).
        let (cajas, trozos_cajas) = if g.trozos_opacos.is_some() {
            cajas_en_trozos(&g.cajas_cpu, m.vertices.len() as u32, ver)
        } else {
            (Vec::new(), None)
        };
        g.cajas = self.buffer(bytes_de(&cajas), D3D11_BIND_INDEX_BUFFER, 0)?;
        (g.n_cajas, g.trozos_cajas) = (cajas.len() as u32, trozos_cajas);
        (
            g.n_opacos,
            g.n_transparentes,
            g.n_aristas,
            g.n_lineas,
            g.n_puntos,
        ) = (
            o.len() as u32,
            t.len() as u32,
            a.len() as u32,
            l.len() as u32,
            p.len() as u32,
        );
        Ok(())
    }

    fn poner_modelo(&self, t: &Tres, m: &ModeloGpu, v: &Vista3d) {
        let ctx = &self.contexto;
        // SAFETY: recursos propios; `v` vive durante la llamada.
        unsafe {
            ctx.UpdateSubresource(&t.cb, 0, None, v as *const Vista3d as *const c_void, 0, 0);
            ctx.VSSetConstantBuffers(1, Some(&[Some(t.cb.clone())]));
            ctx.PSSetConstantBuffers(1, Some(&[Some(t.cb.clone())]));
            ctx.IASetInputLayout(&t.il);
            ctx.IASetVertexBuffers(0, 1, Some(&m.vertices.clone()), Some(&24), Some(&0));
            ctx.VSSetShader(&t.vs, None);
        }
    }

    /// **El ojo de pez curvo**: con `Some(uniformes)`, el modelo se pinta en
    /// un lienzo (con la vista recta mas abierta que pide la curva) y una
    /// pasada lo curva en la pantalla; `None`, recto como siempre.
    pub fn poner_ojo_de_pez(&mut self, curva: Option<[f32; 4]>) -> windows::core::Result<()> {
        self.preparar_3d()?;
        if let Some(t) = &mut self.tres {
            t.curva = curva;
        }
        Ok(())
    }

    /// El lienzo y los sombreadores de la curva, si hacen falta y no estan
    /// (o la ventana cambio de tamano).
    fn preparar_pez(&mut self) -> windows::core::Result<()> {
        let quiere = self.tres.as_ref().is_some_and(|t| t.curva.is_some());
        let vale = self
            .tres
            .as_ref()
            .and_then(|t| t.pez.as_ref())
            .is_some_and(|p| p.ancho == self.ancho && p.alto == self.alto);
        if !quiere || vale {
            return Ok(());
        }
        let d = &self.dispositivo;
        let vs = compilar_de(SOMBREADOR_PEZ, s!("vs_pez"), s!("vs_5_0"))?;
        let ps = compilar_de(SOMBREADOR_PEZ, s!("ps_pez"), s!("ps_5_0"))?;
        let tex = self.textura(
            DXGI_FORMAT_B8G8R8A8_UNORM,
            1,
            D3D11_BIND_SHADER_RESOURCE,
            self.ancho,
            self.alto,
        )?;
        // SAFETY: llamadas sobre el dispositivo propio; descripciones locales.
        let pez = unsafe {
            let (mut v, mut p, mut srv, mut m, mut cb) = (None, None, None, None, None);
            d.CreateVertexShader(&vs, None, Some(&mut v))?;
            d.CreatePixelShader(&ps, None, Some(&mut p))?;
            d.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut m),
            )?;
            d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: 16,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut cb),
            )?;
            Pez {
                tex,
                srv: srv.ok_or_else(falta)?,
                vs: v.ok_or_else(falta)?,
                ps: p.ok_or_else(falta)?,
                muestreo: m.ok_or_else(falta)?,
                cb: cb.ok_or_else(falta)?,
                ancho: self.ancho,
                alto: self.alto,
            }
        };
        if let Some(t) = &mut self.tres {
            t.pez = Some(pez);
        }
        Ok(())
    }

    /// **La pasada que curva**: lo pintado (en `tex`, con su suavizado) al
    /// lienzo y, curvado, de vuelta a la pantalla.
    ///
    /// # Safety
    /// `tex` y `rtv` son el destino de este dispositivo y este hilo.
    unsafe fn curvar(&self, tex: &ID3D11Texture2D, rtv: &ID3D11RenderTargetView, fondo: &[f32; 4]) {
        let Some(t) = &self.tres else { return };
        let (Some(u), Some(p)) = (t.curva, &t.pez) else {
            return;
        };
        let ctx = &self.contexto;
        // SAFETY: lo dice la funcion; recursos propios.
        unsafe {
            if self.muestras > 1 {
                ctx.ResolveSubresource(&p.tex, 0, tex, 0, DXGI_FORMAT_B8G8R8A8_UNORM);
            } else {
                ctx.CopyResource(&p.tex, tex);
            }
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.ClearRenderTargetView(rtv, fondo);
            ctx.RSSetViewports(Some(&[self.ventana_entera()]));
            ctx.OMSetBlendState(None, None, 0xffff_ffff);
            ctx.OMSetDepthStencilState(None, 0);
            ctx.RSSetState(None);
            ctx.UpdateSubresource(&p.cb, 0, None, u.as_ptr() as *const c_void, 0, 0);
            ctx.IASetInputLayout(None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&p.vs, None);
            ctx.PSSetShader(&p.ps, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(p.cb.clone())]));
            ctx.PSSetShaderResources(0, Some(&[Some(p.srv.clone())]));
            ctx.PSSetSamplers(0, Some(&[Some(p.muestreo.clone())]));
            ctx.Draw(3, 0);
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
    }

    /// Dibuja el modelo y, encima, lo plano (`encima`, sin profundidad).
    pub fn dibujar_3d(
        &mut self,
        fondo: [f32; 4],
        modelo: Option<(&ModeloGpu, Vista3d)>,
        aristas: bool,
        encima: &[(&PlanoGpu, Vista)],
    ) -> windows::core::Result<()> {
        self.dibujar_3d_con(fondo, modelo, aristas, encima, None)
    }

    /// [`Gpu::dibujar_3d`], dejando a `tinta` pintar al final sobre el bufer
    /// de la ventana (lo anotado sobre un marcador, con el motor del lienzo).
    pub fn dibujar_3d_con(
        &mut self,
        fondo: [f32; 4],
        modelo: Option<(&ModeloGpu, Vista3d)>,
        aristas: bool,
        encima: &[(&PlanoGpu, Vista)],
        tinta: PintarEncima<'_>,
    ) -> windows::core::Result<()> {
        self.preparar_3d()?;
        if let Err(e) = self.preparar_pez() {
            tracing::warn!(error = %e, "3d: sin ojo de pez curvo");
            if let Some(t) = &mut self.tres {
                t.curva = None;
            }
        }
        let Some((tex, rtv)) = self.destino.clone() else {
            return Ok(());
        };
        if self.tres.as_ref().is_some_and(|t| t.profundidad.is_none()) {
            let t = self.textura(
                DXGI_FORMAT_D32_FLOAT,
                self.muestras,
                D3D11_BIND_DEPTH_STENCIL,
                self.ancho,
                self.alto,
            )?;
            let v = self.vista_profundidad(&t)?;
            if let Some(tr) = &mut self.tres {
                tr.profundidad = Some(v);
            }
        }
        let Some(t) = &self.tres else { return Ok(()) };
        let Some(dsv) = t.profundidad.clone() else {
            return Ok(());
        };
        let ctx = &self.contexto;
        // **Lo que cae en la pantalla y se veria** ([`crate::trozos3d`]): los
        // tramos de este fotograma, para lo opaco (y sus tapas) y para las
        // aristas. Sin trozos, la lista entera.
        let (mut tramos_o, mut tramos_a, mut tramos_c) = (Vec::new(), Vec::new(), Vec::new());
        let mut diag = Diag3d::default();
        let mut con_cajas = false;
        if let Some((m, v)) = &modelo {
            let ojo = [v.ojo[0], v.ojo[1], v.ojo[2]];
            // En marcha, lo barato del nivel puesto (quieto, todo).
            let (minimo, barato) = m.marcha.get();
            let solo = match barato {
                Barato::QuitarBajo(u) => Barato::SoloBajo(u),
                _ => Barato::Nada,
            };
            con_cajas = solo != Barato::Nada;
            for (t, salida, b) in [
                (&m.trozos_opacos, &mut tramos_o, barato),
                (&m.trozos_aristas, &mut tramos_a, Barato::Nada),
                (&m.trozos_cajas, &mut tramos_c, solo),
            ] {
                if b == Barato::Nada && std::ptr::eq(t, &m.trozos_cajas) {
                    continue;
                }
                if let Some(t) = t {
                    let visto =
                        t.visibles_con(&v.mvp, ojo, v.arista[0], minimo, b, TRAMOS_MAX, salida);
                    diag.trozos += visto.trozos;
                    diag.trozos_vistos += visto.trozos_vistos;
                }
            }
            diag.indices_total = [
                m.n_opacos,
                m.n_transparentes,
                m.n_aristas,
                m.n_lineas,
                m.n_puntos,
            ]
            .iter()
            .map(|&n| n as u64)
            .sum();
        }
        let tramos_opacos = modelo
            .as_ref()
            .and_then(|(m, _)| m.trozos_opacos.as_ref())
            .map(|_| tramos_o.as_slice());
        let tramos_aristas = modelo
            .as_ref()
            .and_then(|(m, _)| m.trozos_aristas.as_ref())
            .map(|_| tramos_a.as_slice());
        // SAFETY: todo es de este dispositivo y de este hilo.
        unsafe {
            ctx.ClearRenderTargetView(&rtv, &fondo);
            ctx.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0, 1.0, 0);
            if let Some((m, v)) = modelo {
                ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), &dsv);
                ctx.RSSetViewports(Some(&[self.ventana_entera()]));
                self.poner_modelo(t, m, &v);
                ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                // 1. Lo opaco.
                ctx.OMSetBlendState(None, None, 0xffff_ffff);
                ctx.OMSetDepthStencilState(&t.prof, 0);
                ctx.RSSetState(&t.raster_solido);
                ctx.PSSetShader(&t.ps, None);
                if let Some(ib) = &m.opacos {
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_opacos, tramos_opacos, &mut diag);
                }
                // 1b. En marcha, las cajas de lo detallado que no se pinto.
                if con_cajas && let Some(ib) = &m.cajas {
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_cajas, Some(&tramos_c), &mut diag);
                }
                // 2. Las aristas, encima.
                if aristas && let Some(ib) = &m.aristas {
                    ctx.OMSetBlendState(&self.mezcla, None, 0xffff_ffff);
                    ctx.OMSetDepthStencilState(&t.prof_leer, 0);
                    ctx.RSSetState(&t.raster_aristas);
                    // Si no hay separaciones, las aristas van enteras.
                    let mut va = v;
                    if m.separacion.is_none() {
                        va.arista[2] = 0.0;
                        ctx.UpdateSubresource(
                            &t.cb,
                            0,
                            None,
                            &va as *const Vista3d as *const c_void,
                            0,
                            0,
                        );
                    }
                    ctx.VSSetShaderResources(0, Some(std::slice::from_ref(&m.separacion)));
                    ctx.VSSetShader(&t.vs_arista, None);
                    ctx.PSSetShader(&t.ps_arista, None);
                    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_LINELIST);
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_aristas, tramos_aristas, &mut diag);
                    ctx.VSSetShader(&t.vs, None);
                    ctx.VSSetShaderResources(0, Some(&[None]));
                    if m.separacion.is_none() {
                        ctx.UpdateSubresource(
                            &t.cb,
                            0,
                            None,
                            &v as *const Vista3d as *const c_void,
                            0,
                            0,
                        );
                    }
                }
                // 2a. Las tapas de la caja de seccion: despues de las aristas,
                // para que las de dentro del solido (las del fondo) queden tapadas.
                if v.corte[0] > 0.5
                    && let Some(ib) = &m.opacos
                {
                    ctx.OMSetBlendState(None, None, 0xffff_ffff);
                    ctx.OMSetDepthStencilState(&t.prof, 0);
                    ctx.RSSetState(&t.raster_solido);
                    ctx.PSSetShader(&t.ps_tapa, None);
                    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_opacos, tramos_opacos, &mut diag);
                }
                // 2b. Las rayas sueltas y los puntos.
                if let Some(ib) = &m.lineas {
                    ctx.OMSetBlendState(&self.mezcla, None, 0xffff_ffff);
                    ctx.OMSetDepthStencilState(&t.prof, 0);
                    ctx.RSSetState(&t.raster_aristas);
                    ctx.PSSetShader(&t.ps_linea, None);
                    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_LINELIST);
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_lineas, None, &mut diag);
                }
                if let Some(ib) = &m.puntos {
                    ctx.OMSetBlendState(None, None, 0xffff_ffff);
                    ctx.OMSetDepthStencilState(&t.prof, 0);
                    ctx.RSSetState(&t.raster_aristas);
                    ctx.VSSetShader(&t.vs_punto, None);
                    ctx.PSSetShader(&t.ps_punto, None);
                    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_puntos, None, &mut diag);
                    ctx.VSSetShader(&t.vs, None);
                }
                // 3. Los vidrios, al final y sin tapar.
                if let Some(ib) = &m.transparentes {
                    ctx.OMSetBlendState(&self.mezcla, None, 0xffff_ffff);
                    ctx.OMSetDepthStencilState(&t.prof_leer, 0);
                    ctx.RSSetState(&t.raster_solido);
                    ctx.PSSetShader(&t.ps_vidrio, None);
                    ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    pintar_tramos(ctx, m.n_transparentes, None, &mut diag);
                }
                m.diag.set(diag);
                // 4. El ojo de pez curvo, si esta puesto (lo plano va despues, recto).
                self.curvar(&tex, &rtv, &fondo);
            }
        }
        self.pasadas_2d(&rtv, encima);
        self.presentar(&tex)
    }

    /// Que elemento (y que punto del mundo, relativo al origen del modelo)
    /// hay bajo el pixel (x, y). Solo los opacos y los vidrios.
    pub fn elegir(
        &mut self,
        m: &ModeloGpu,
        v: &Vista3d,
        x: i32,
        y: i32,
    ) -> windows::core::Result<Option<(u32, [f32; 3])>> {
        if x < 0 || y < 0 || x as u32 >= self.ancho || y as u32 >= self.alto {
            return Ok(None);
        }
        self.preparar_3d()?;
        if self.tres.as_ref().is_some_and(|t| t.eleccion.is_none()) {
            let (w, h) = (self.ancho, self.alto);
            let ti = self.textura(DXGI_FORMAT_R32_UINT, 1, D3D11_BIND_RENDER_TARGET, w, h)?;
            let tm = self.textura(
                DXGI_FORMAT_R32G32B32A32_FLOAT,
                1,
                D3D11_BIND_RENDER_TARGET,
                w,
                h,
            )?;
            let tp = self.textura(DXGI_FORMAT_D32_FLOAT, 1, D3D11_BIND_DEPTH_STENCIL, w, h)?;
            let d = Destinos {
                id: (ti.clone(), self.vista_destino(&ti)?),
                mundo: (tm.clone(), self.vista_destino(&tm)?),
                prof: self.vista_profundidad(&tp)?,
                copia_id: self.textura(DXGI_FORMAT_R32_UINT, 1, D3D11_BIND_FLAG(0), 1, 1)?,
                copia_mundo: self.textura(
                    DXGI_FORMAT_R32G32B32A32_FLOAT,
                    1,
                    D3D11_BIND_FLAG(0),
                    1,
                    1,
                )?,
            };
            if let Some(t) = &mut self.tres {
                t.eleccion = Some(d);
            }
        }
        let Some(t) = &self.tres else { return Ok(None) };
        let Some(d) = &t.eleccion else {
            return Ok(None);
        };
        let ctx = &self.contexto;
        // SAFETY: recursos de este dispositivo; las lecturas mapean texturas
        // de 1x1 propias y se desmapean antes de salir.
        unsafe {
            ctx.ClearRenderTargetView(&d.id.1, &[0.0; 4]);
            ctx.ClearRenderTargetView(&d.mundo.1, &[0.0; 4]);
            ctx.ClearDepthStencilView(&d.prof, D3D11_CLEAR_DEPTH.0, 1.0, 0);
            ctx.OMSetRenderTargets(
                Some(&[Some(d.id.1.clone()), Some(d.mundo.1.clone())]),
                &d.prof,
            );
            ctx.RSSetViewports(Some(&[self.ventana_entera()]));
            ctx.RSSetState(&t.raster_id);
            ctx.OMSetBlendState(None, None, 0xffff_ffff);
            ctx.OMSetDepthStencilState(&t.prof, 0);
            // Solo ese pixel: el recorte ahorra todo lo demas.
            let mut sin_recorte = D3D11_RASTERIZER_DESC::default();
            t.raster_id.GetDesc(&mut sin_recorte);
            sin_recorte.ScissorEnable = true.into();
            let mut rr = None;
            self.dispositivo
                .CreateRasterizerState(&sin_recorte, Some(&mut rr))?;
            if let Some(rr) = &rr {
                ctx.RSSetState(rr);
            }
            ctx.RSSetScissorRects(Some(&[windows::Win32::Foundation::RECT {
                left: x,
                top: y,
                right: x + 1,
                bottom: y + 1,
            }]));
            self.poner_modelo(t, m, v);
            ctx.PSSetShader(&t.ps_id, None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            for (ib, n) in [
                (&m.opacos, m.n_opacos),
                (&m.transparentes, m.n_transparentes),
            ] {
                if let Some(ib) = ib {
                    ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                    ctx.DrawIndexed(n, 0, 0);
                }
            }
            if let Some(ib) = &m.puntos {
                ctx.VSSetShader(&t.vs_punto, None);
                ctx.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                ctx.DrawIndexed(m.n_puntos, 0, 0);
            }
            let caja = D3D11_BOX {
                left: x as u32,
                top: y as u32,
                front: 0,
                right: x as u32 + 1,
                bottom: y as u32 + 1,
                back: 1,
            };
            ctx.CopySubresourceRegion(&d.copia_id, 0, 0, 0, 0, &d.id.0, 0, Some(&caja));
            ctx.CopySubresourceRegion(&d.copia_mundo, 0, 0, 0, 0, &d.mundo.0, 0, Some(&caja));
            ctx.OMSetRenderTargets(None, None);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            ctx.Map(&d.copia_id, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let id = *(map.pData as *const u32);
            ctx.Unmap(&d.copia_id, 0);
            if id == 0 {
                return Ok(None);
            }
            ctx.Map(&d.copia_mundo, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let w = *(map.pData as *const [f32; 4]);
            ctx.Unmap(&d.copia_mundo, 0);
            Ok(Some((id - 1, [w[0], w[1], w[2]])))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los sombreadores 3D compilan (sin ventana ni tarjeta): con las marcas
    /// del croquis (sin luz, de contraste) no se puede romper el del BIM.
    #[test]
    fn los_sombreadores_3d_compilan() {
        for (punto, perfil) in [
            (s!("vs_3d"), s!("vs_5_0")),
            (s!("vs_punto"), s!("vs_5_0")),
            (s!("vs_arista"), s!("vs_5_0")),
            (s!("ps_3d"), s!("ps_5_0")),
            (s!("ps_arista"), s!("ps_5_0")),
            (s!("ps_id"), s!("ps_5_0")),
            (s!("ps_punto"), s!("ps_5_0")),
            (s!("ps_linea"), s!("ps_5_0")),
            (s!("ps_vidrio"), s!("ps_5_0")),
            (s!("ps_tapa"), s!("ps_5_0")),
        ] {
            assert!(compilar_de(SOMBREADORES_3D, punto, perfil).is_ok());
        }
        // Caso negativo: un punto de entrada que no existe no compila.
        assert!(compilar_de(SOMBREADORES_3D, s!("ps_no_esta"), s!("ps_5_0")).is_err());
    }
}
