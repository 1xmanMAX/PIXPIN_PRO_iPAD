//! **La ortofoto debajo del plano** (Android 0.236, `PintorDePlano`: «un
//! Civil 3D con su ortofoto»): una imagen y donde caen sus cuatro esquinas
//! (arriba-izquierda, arriba-derecha, abajo-derecha, abajo-izquierda; en
//! coordenadas del plano respecto a su origen), pintada antes que el plano
//! con su opacidad. La imagen va en la tarjeta con sus mipmaps: alejada no
//! hace muare.
//!
//! Y **el fondo de satelite** ([`Satelite`], Android 0.256+): las teselas
//! debajo de todo (de la ortofoto tambien, que es la buena), cada una con
//! su textura y su malla en triangulos, como `PintorDePlano`: comparten los
//! vertices con las vecinas y no quedan rendijas. El velo oscurece la foto
//! en el sombreador.
//!
//! Este modulo habla con Direct3D: cada `unsafe` lleva su `// SAFETY:`.

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::gpu::{Gpu, Vista, compilar_de, elemento};

const SOMBREADORES: &str = r#"
cbuffer Vista : register(b0) {
    float2 escala;
    float2 centro;
    float4 color7;
    float  px;
    float  modo;
    float2 relleno_;   // x: la opacidad de la ortofoto
};
struct SalO { float4 pos : SV_Position; float2 uv : UV; };
SalO vs_orto(float2 p : POS, float2 uv : UV) {
    SalO o; o.pos = float4((p - centro) * escala, 0.5, 1); o.uv = uv; return o;
}
Texture2D imagen : register(t0);
SamplerState muestreo : register(s0);
float4 ps_orto(SalO i) : SV_Target {
    float4 c = imagen.Sample(muestreo, i.uv);
    return float4(c.rgb, c.a * saturate(relleno_.x));
}
// El satelite: opaco, con el velo (x) de negro encima.
float4 ps_satelite(SalO i) : SV_Target {
    float4 c = imagen.Sample(muestreo, i.uv);
    return float4(c.rgb * (1.0 - saturate(relleno_.x)), 1.0);
}
"#;

/// La ortofoto en la tarjeta.
pub struct Ortofoto {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    il: ID3D11InputLayout,
    muestreo: ID3D11SamplerState,
    vb: ID3D11Buffer,
    srv: ID3D11ShaderResourceView,
}

fn falta() -> windows::core::Error {
    windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
}

/// Los sombreadores de una imagen (`vs_orto` y el de pixeles `ps`) y su
/// entrada: posicion y coordenadas de la imagen.
fn sombreadores(
    d: &ID3D11Device,
    ps: windows::core::PCSTR,
) -> windows::core::Result<(ID3D11VertexShader, ID3D11PixelShader, ID3D11InputLayout)> {
    let vs_b = compilar_de(SOMBREADORES, s!("vs_orto"), s!("vs_5_0"))?;
    let ps_b = compilar_de(SOMBREADORES, ps, s!("ps_5_0"))?;
    // SAFETY: recursos de este dispositivo; los bytes compilados viven
    // durante cada llamada (Direct3D los copia).
    unsafe {
        let (mut vs, mut p, mut il) = (None, None, None);
        d.CreateVertexShader(&vs_b, None, Some(&mut vs))?;
        d.CreatePixelShader(&ps_b, None, Some(&mut p))?;
        d.CreateInputLayout(
            &[
                elemento(s!("POS"), DXGI_FORMAT_R32G32_FLOAT, 0, false),
                elemento(s!("UV"), DXGI_FORMAT_R32G32_FLOAT, 8, false),
            ],
            &vs_b,
            Some(&mut il),
        )?;
        Ok((
            vs.ok_or_else(falta)?,
            p.ok_or_else(falta)?,
            il.ok_or_else(falta)?,
        ))
    }
}

/// El muestreo con mipmaps, sin repetir la imagen en los bordes.
fn muestreo(d: &ID3D11Device) -> windows::core::Result<ID3D11SamplerState> {
    let mut m = None;
    // SAFETY: descripcion local que vive durante la llamada.
    unsafe {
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
    }
    m.ok_or_else(falta)
}

/// Un bufer de vertices que no cambia.
fn vertices(d: &ID3D11Device, v: &[f32]) -> windows::core::Result<ID3D11Buffer> {
    if v.is_empty() {
        return Err(falta());
    }
    let mut vb = None;
    // SAFETY: `v` vive durante la llamada (Direct3D lo copia).
    unsafe {
        d.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: (v.len() * 4) as u32,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                ..Default::default()
            },
            Some(&D3D11_SUBRESOURCE_DATA {
                pSysMem: v.as_ptr() as *const c_void,
                ..Default::default()
            }),
            Some(&mut vb),
        )?;
    }
    vb.ok_or_else(falta)
}

/// `rgba` (`ancho` x `alto`, por filas de arriba abajo) en la tarjeta, con
/// todos sus niveles: se sube el primero y la tarjeta hace los demas.
fn textura(
    d: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    rgba: &[u8],
    ancho: u32,
    alto: u32,
) -> windows::core::Result<ID3D11ShaderResourceView> {
    if ancho == 0 || alto == 0 || rgba.len() < ancho as usize * alto as usize * 4 {
        return Err(falta());
    }
    // SAFETY: recursos de este dispositivo; `rgba` vive durante la llamada
    // y tiene `ancho * alto * 4` bytes (mirado arriba).
    unsafe {
        let mut tex = None;
        d.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: ancho,
                Height: alto,
                MipLevels: 0,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut tex),
        )?;
        let tex = tex.ok_or_else(falta)?;
        ctx.UpdateSubresource(&tex, 0, None, rgba.as_ptr() as *const c_void, ancho * 4, 0);
        let mut srv = None;
        d.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        let srv = srv.ok_or_else(falta)?;
        ctx.GenerateMips(&srv);
        Ok(srv)
    }
}

impl Ortofoto {
    /// Sube `rgba` (`ancho` x `alto`, por filas de arriba abajo) con sus
    /// esquinas en el plano (respecto a su origen).
    pub fn subir(
        gpu: &Gpu,
        rgba: &[u8],
        ancho: u32,
        alto: u32,
        esquinas: [[f32; 2]; 4],
    ) -> windows::core::Result<Ortofoto> {
        let d = &gpu.dispositivo;
        let srv = textura(d, &gpu.contexto, rgba, ancho, alto)?;
        let (vs, ps, il) = sombreadores(d, s!("ps_orto"))?;
        let uv = [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut v: Vec<f32> = Vec::with_capacity(24);
        for i in [0usize, 1, 2, 0, 2, 3] {
            v.extend_from_slice(&[esquinas[i][0], esquinas[i][1], uv[i][0], uv[i][1]]);
        }
        Ok(Ortofoto {
            vs,
            ps,
            il,
            muestreo: muestreo(d)?,
            vb: vertices(d, &v)?,
            srv,
        })
    }

    /// La pinta con la vista del plano y su opacidad (0-1).
    pub(crate) fn pintar(
        &self,
        ctx: &ID3D11DeviceContext,
        cb: &ID3D11Buffer,
        vista: &Vista,
        opacidad: f32,
    ) {
        let mut v = *vista;
        v.relleno = [opacidad.clamp(0.0, 1.0), 0.0];
        // SAFETY: recursos de este dispositivo y de este hilo; `v` vive
        // durante la llamada.
        unsafe {
            ctx.UpdateSubresource(cb, 0, None, &v as *const Vista as *const c_void, 0, 0);
            ctx.IASetInputLayout(&self.il);
            ctx.IASetVertexBuffers(0, 1, Some(&Some(self.vb.clone())), Some(&16), Some(&0));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetShaderResources(0, Some(&[Some(self.srv.clone())]));
            ctx.PSSetSamplers(0, Some(&[Some(self.muestreo.clone())]));
            ctx.Draw(6, 0);
            // Que los sombreados con patron no lean la imagen como su tabla.
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
    }
}

/// **El fondo de satelite en la tarjeta**: una textura por imagen (las que
/// dejan de verse, fuera) y un bufer con los triangulos de todas las
/// teselas, que se rehace solo si cambian.
pub struct Satelite {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    il: ID3D11InputLayout,
    muestreo: ID3D11SamplerState,
    texturas: HashMap<String, ID3D11ShaderResourceView>,
    vb: Option<ID3D11Buffer>,
    /// Lo que se dibuja: la imagen, el primer vertice y cuantos.
    tandas: Vec<(String, u32, u32)>,
    firma: Option<u64>,
}

/// Lo que identifica unas piezas (si cambia, se rehace el bufer).
fn firma(piezas: &[crate::satelite::Pieza], origen: [f64; 2]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    origen.iter().for_each(|v| v.to_bits().hash(&mut h));
    for p in piezas {
        p.clave.hash(&mut h);
        p.de.hash(&mut h);
        p.n.hash(&mut h);
        p.fuente.iter().for_each(|v| v.to_bits().hash(&mut h));
        p.malla
            .iter()
            .flatten()
            .for_each(|v| v.to_bits().hash(&mut h));
    }
    h.finish()
}

/// Los triangulos de las piezas (x, y respecto a `origen`; u, v de su
/// imagen), dos por trozo de la malla, como Android; y de donde a donde va
/// cada una.
pub(crate) fn triangulos(
    piezas: &[crate::satelite::Pieza],
    origen: [f64; 2],
) -> (Vec<f32>, Vec<(String, u32, u32)>) {
    let mut v: Vec<f32> = Vec::new();
    let mut tandas = Vec::with_capacity(piezas.len());
    for p in piezas {
        let n = p.n.max(1);
        if p.malla.len() != (n + 1) * (n + 1) {
            continue;
        }
        let desde = (v.len() / 4) as u32;
        let f = p.fuente;
        let mut punto = |fi: usize, co: usize| {
            let q = p.malla[fi * (n + 1) + co];
            v.extend_from_slice(&[
                (q[0] - origen[0]) as f32,
                (q[1] - origen[1]) as f32,
                f[0] + f[2] * co as f32 / n as f32,
                f[1] + f[3] * fi as f32 / n as f32,
            ]);
        };
        for fi in 0..n {
            for co in 0..n {
                punto(fi, co);
                punto(fi, co + 1);
                punto(fi + 1, co + 1);
                punto(fi, co);
                punto(fi + 1, co + 1);
                punto(fi + 1, co);
            }
        }
        tandas.push((p.de.clone(), desde, (n * n * 6) as u32));
    }
    (v, tandas)
}

impl Satelite {
    pub fn nuevo(d: &ID3D11Device) -> windows::core::Result<Satelite> {
        let (vs, ps, il) = sombreadores(d, s!("ps_satelite"))?;
        Ok(Satelite {
            vs,
            ps,
            il,
            muestreo: muestreo(d)?,
            texturas: HashMap::new(),
            vb: None,
            tandas: Vec::new(),
            firma: None,
        })
    }

    /// Las piezas de ahora (la malla en coordenadas absolutas del plano;
    /// `origen`, el del plano en la tarjeta): sube las imagenes nuevas y
    /// suelta las que ya no estan.
    pub fn poner(
        &mut self,
        d: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        piezas: &[crate::satelite::Pieza],
        origen: [f64; 2],
    ) {
        let f = firma(piezas, origen);
        if self.firma == Some(f) {
            return;
        }
        self.firma = Some(f);
        for p in piezas {
            if !self.texturas.contains_key(&p.de) {
                match textura(d, ctx, &p.imagen.pixeles, p.imagen.ancho, p.imagen.alto) {
                    Ok(t) => {
                        self.texturas.insert(p.de.clone(), t);
                    }
                    Err(e) => tracing::debug!(%e, "satelite: una tesela no cabe en la tarjeta"),
                }
            }
        }
        self.texturas
            .retain(|k, _| piezas.iter().any(|p| &p.de == k));
        let (v, tandas) = triangulos(piezas, origen);
        self.vb = vertices(d, &v).ok();
        self.tandas = tandas;
    }

    /// Cuantas teselas hay para pintar.
    pub fn cuantas(&self) -> usize {
        if self.vb.is_some() {
            self.tandas.len()
        } else {
            0
        }
    }

    /// Las pinta con la vista del plano y el velo (0-1).
    pub(crate) fn pintar(
        &self,
        ctx: &ID3D11DeviceContext,
        cb: &ID3D11Buffer,
        vista: &Vista,
        velo: f32,
    ) {
        let Some(vb) = &self.vb else { return };
        let mut v = *vista;
        v.relleno = [velo.clamp(0.0, 1.0), 0.0];
        // SAFETY: recursos de este dispositivo y de este hilo; `v` vive
        // durante la llamada.
        unsafe {
            ctx.UpdateSubresource(cb, 0, None, &v as *const Vista as *const c_void, 0, 0);
            ctx.IASetInputLayout(&self.il);
            ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&16), Some(&0));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.vs, None);
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetSamplers(0, Some(&[Some(self.muestreo.clone())]));
            for (de, desde, cuantos) in &self.tandas {
                if let Some(t) = self.texturas.get(de) {
                    ctx.PSSetShaderResources(0, Some(&[Some(t.clone())]));
                    ctx.Draw(*cuantos, *desde);
                }
            }
            ctx.PSSetShaderResources(0, Some(&[None]));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::satelite::Pieza;
    use pindesk_codec::imagen::ImagenRgba;
    use std::sync::Arc;

    #[test]
    fn cada_trozo_de_la_malla_son_dos_triangulos_con_su_imagen() {
        let img = Arc::new(ImagenRgba {
            ancho: 1,
            alto: 1,
            pixeles: vec![0; 4],
        });
        let p = Pieza {
            clave: "18/1/2".into(),
            de: "17/0/1".into(),
            imagen: img,
            n: 1,
            malla: vec![
                [110.0, 210.0],
                [120.0, 210.0],
                [110.0, 200.0],
                [120.0, 200.0],
            ],
            // La de arriba a la derecha de su padre.
            fuente: [0.5, 0.0, 0.5, 0.5],
        };
        let (v, tandas) = triangulos(&[p], [100.0, 200.0]);
        assert_eq!(tandas, vec![("17/0/1".to_string(), 0, 6)]);
        assert_eq!(v.len(), 6 * 4);
        // El primero: arriba a la izquierda, respecto al origen.
        assert_eq!(&v[..4], &[10.0, 10.0, 0.5, 0.0]);
        // El tercero: abajo a la derecha, con el rincon de su recorte.
        assert_eq!(&v[8..12], &[20.0, 0.0, 1.0, 0.5]);
    }
}
