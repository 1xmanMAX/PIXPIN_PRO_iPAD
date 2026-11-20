//! **La ortofoto debajo del plano** (Android 0.236, `PintorDePlano`: «un
//! Civil 3D con su ortofoto»): una imagen y donde caen sus cuatro esquinas
//! (arriba-izquierda, arriba-derecha, abajo-derecha, abajo-izquierda; en
//! coordenadas del plano respecto a su origen), pintada antes que el plano
//! con su opacidad. La imagen va en la tarjeta con sus mipmaps: alejada no
//! hace muare.
//!
//! Este modulo habla con Direct3D: cada `unsafe` lleva su `// SAFETY:`.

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
        if ancho == 0 || alto == 0 || rgba.len() < ancho as usize * alto as usize * 4 {
            return Err(falta());
        }
        let d = &gpu.dispositivo;
        let vs_b = compilar_de(SOMBREADORES, s!("vs_orto"), s!("vs_5_0"))?;
        let ps_b = compilar_de(SOMBREADORES, s!("ps_orto"), s!("ps_5_0"))?;
        let uv = [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut v: Vec<f32> = Vec::with_capacity(24);
        for i in [0usize, 1, 2, 0, 2, 3] {
            v.extend_from_slice(&[esquinas[i][0], esquinas[i][1], uv[i][0], uv[i][1]]);
        }
        // SAFETY: recursos de este dispositivo; descripciones y datos locales
        // que viven durante cada llamada (Direct3D los copia).
        unsafe {
            let (mut vs, mut ps, mut il) = (None, None, None);
            d.CreateVertexShader(&vs_b, None, Some(&mut vs))?;
            d.CreatePixelShader(&ps_b, None, Some(&mut ps))?;
            d.CreateInputLayout(
                &[
                    elemento(s!("POS"), DXGI_FORMAT_R32G32_FLOAT, 0, false),
                    elemento(s!("UV"), DXGI_FORMAT_R32G32_FLOAT, 8, false),
                ],
                &vs_b,
                Some(&mut il),
            )?;
            let mut muestreo = None;
            d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut muestreo),
            )?;
            let mut vb = None;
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
            // La imagen con todos sus niveles: se sube el primero y la
            // tarjeta hace los demas.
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
            gpu.contexto.UpdateSubresource(
                &tex,
                0,
                None,
                rgba.as_ptr() as *const c_void,
                ancho * 4,
                0,
            );
            let mut srv = None;
            d.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
            let srv = srv.ok_or_else(falta)?;
            gpu.contexto.GenerateMips(&srv);
            Ok(Ortofoto {
                vs: vs.ok_or_else(falta)?,
                ps: ps.ok_or_else(falta)?,
                il: il.ok_or_else(falta)?,
                muestreo: muestreo.ok_or_else(falta)?,
                vb: vb.ok_or_else(falta)?,
                srv,
            })
        }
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
