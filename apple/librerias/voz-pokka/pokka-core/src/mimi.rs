//! Pokka 1.0 Mimi reference encoder. Activations are time-major throughout.
use crate::{
    ops,
    safetensors::{DType, SafeTensors},
};

use ndarray::{Array2, ArrayView2, ShapeBuilder};
type Matrix = Array2<f32>;

/// MLX uses f32 accumulators but stores each intermediate in the bundle's
/// precision. In particular, bias addition is separate from convolution.
#[derive(Clone, Copy)]
struct Precision {
    fp16: bool,
}
impl Precision {
    #[inline(always)]
    fn round(self, x: f32) -> f32 {
        if self.fp16 {
            half::f16::from_f32(x).to_f32()
        } else {
            x
        }
    }
    fn cast(self, x: &mut Matrix) {
        if self.fp16 {
            let slice = x.as_slice_mut().unwrap();
            crate::pool::parallel_chunks_mut(slice, 64, 4096, |_, sub| {
                for v in sub {
                    *v = self.round(*v);
                }
            });
        }
    }
    fn elu(self, x: f32) -> f32 {
        if x >= 0. {
            x
        } else if self.fp16 {
            self.round(self.round(x.exp()) - 1.)
        } else {
            x.exp_m1()
        }
    }
    fn elu_inplace(self, x: &mut Matrix) {
        let slice = x.as_slice_mut().unwrap();
        crate::pool::parallel_chunks_mut(slice, 64, 4096, |_, sub| {
            for v in sub {
                *v = self.elu(*v);
            }
        });
    }
    fn elu_copy(self, x: &Matrix) -> Matrix {
        let src = x.as_slice().unwrap();
        let mut out = Matrix::zeros(x.dim());
        let dst = out.as_slice_mut().unwrap();
        crate::pool::parallel_chunks_mut(dst, 64, 4096, |off, sub| {
            let n = sub.len();
            for (d, &s) in sub.iter_mut().zip(&src[off..off + n]) {
                *d = self.elu(s);
            }
        });
        out
    }
}

// Each output frame is independent. Split large projections by time so
// workers share the same weights and never reduce across threads.
fn project(x: ArrayView2<f32>, weights: &Matrix) -> Matrix {
    let mut y = Matrix::zeros((x.nrows(), weights.nrows()));
    let width = weights.nrows();
    #[cfg(target_os = "macos")]
    if let (Some(x_sl), Some(w_sl)) = (x.as_slice(), weights.as_slice()) {
        if x.nrows() > 0 && width > 0 {
            ops::sgemm_nt(
                x.nrows(),
                width,
                x.ncols(),
                1.0,
                x_sl,
                w_sl,
                y.as_slice_mut().unwrap(),
            );
            return y;
        }
    }
    let min_rows = x
        .nrows()
        .div_ceil(crate::pool::max_workers())
        .max(32)
        .next_multiple_of(8);
    crate::pool::parallel_chunks_mut(
        y.as_slice_mut().unwrap(),
        width,
        min_rows * width,
        |elem_off, chunk| {
            let start = elem_off / width;
            let n = chunk.len() / width;
            let src = x.slice(ndarray::s![start..start + n, ..]);
            let mut dest = ndarray::ArrayViewMut2::from_shape((n, width), chunk).unwrap();
            ndarray::linalg::general_mat_mul(1., &src, &weights.t(), 0., &mut dest);
        },
    );
    y
}

fn load(st: &SafeTensors, name: &str, shape: &[usize]) -> Result<Vec<f32>, String> {
    let (actual, data) = st.load_f32(&format!("mimi.{name}"))?;
    if actual != shape {
        return Err(format!("invalid Mimi shape for {name}: {actual:?}"));
    }
    Ok(data)
}

pub(crate) struct Conv {
    pub(crate) weight: Matrix,
    pub(crate) bias: Option<Vec<f32>>,
    pub(crate) stride: usize,
    pub(crate) kernel: usize,
}
impl Conv {
    fn new(
        st: &SafeTensors,
        name: &str,
        input: usize,
        output: usize,
        kernel: usize,
        stride: usize,
        bias: bool,
    ) -> Result<Self, String> {
        let data = load(
            st,
            &format!("{name}.conv.conv.weight"),
            &[output, kernel, input],
        )?;
        Ok(Self {
            weight: Matrix::from_shape_vec((output, kernel * input), data).unwrap(),
            bias: if bias {
                Some(load(st, &format!("{name}.conv.conv.bias"), &[output])?)
            } else {
                None
            },
            stride,
            kernel,
        })
    }
    fn forward(&self, x: &Matrix, precision: Precision) -> Result<Matrix, String> {
        let channels = x.ncols();
        let left = (self.kernel - self.stride) * channels;
        let mut padded = Vec::with_capacity(left + x.len());
        padded.resize(left, 0.);
        // Only the final bias-free latent downsampler uses edge padding.
        if self.bias.is_none() {
            for row in padded.chunks_exact_mut(channels) {
                row.copy_from_slice(x.row(0).as_slice().unwrap());
            }
        }
        padded.extend_from_slice(x.as_slice().unwrap());
        let rows = x.nrows() / self.stride;
        // Overlapping read-only windows avoid materializing an im2col matrix.
        let windows = ArrayView2::from_shape(
            (rows, self.kernel * channels).strides((self.stride * channels, 1)),
            &padded,
        )
        .unwrap();
        let mut y = project(windows, &self.weight);
        if let Some(bias) = &self.bias {
            let width = bias.len();
            let slice = y.as_slice_mut().unwrap();
            crate::pool::parallel_chunks_mut(slice, width, 64 * width, |_, sub| {
                for row in sub.chunks_exact_mut(width) {
                    for (v, b) in row.iter_mut().zip(bias) {
                        *v = precision.round(precision.round(*v) + b);
                    }
                }
            });
        } else {
            precision.cast(&mut y);
        }
        Ok(y)
    }
}

pub(crate) struct Block {
    pub(crate) norm: [(Vec<f32>, Vec<f32>); 2],
    pub(crate) scale: [Vec<f32>; 2],
    pub(crate) qkv: Matrix,
    pub(crate) out: Matrix,
    pub(crate) up: Matrix,
    pub(crate) down: Matrix,
}

impl Block {
    fn new(st: &SafeTensors, index: usize) -> Result<Self, String> {
        let get = |name: &str, shape: &[usize]| {
            load(
                st,
                &format!("encoder_transformer.transformer.layers.{index}.{name}"),
                shape,
            )
        };
        let linear = |name: &str, o, i| -> Result<Matrix, String> {
            Ok(Matrix::from_shape_vec((o, i), get(&format!("{name}.weight"), &[o, i])?).unwrap())
        };
        let norm = |n| -> Result<_, String> {
            Ok((
                get(&format!("norm{n}.weight"), &[512])?,
                get(&format!("norm{n}.bias"), &[512])?,
            ))
        };
        Ok(Self {
            norm: [norm(1)?, norm(2)?],
            scale: [
                get("layer_scale_1.scale", &[512])?,
                get("layer_scale_2.scale", &[512])?,
            ],
            qkv: linear("self_attn.in_proj", 1536, 512)?,
            out: linear("self_attn.out_proj", 512, 512)?,
            up: linear("gating.linear1", 2048, 512)?,
            down: linear("gating.linear2", 512, 2048)?,
        })
    }
    fn attention(&self, x: &Matrix, precision: Precision) -> Matrix {
        let mut projected = project(x.view(), &self.qkv);
        precision.cast(&mut projected);
        let qkv = projected.as_slice_mut().unwrap();
        let freq: [f32; 32] = std::array::from_fn(|i| 10000f32.powf(-(i as f32) / 32.));
        crate::pool::parallel_chunks_mut(qkv, 1536, 16 * 1536, |elem_off, sub| {
            let pos0 = elem_off / 1536;
            for (j, row) in sub.as_chunks_mut::<1536>().0.iter_mut().enumerate() {
                let pos = pos0 + j;
                for head in row[..1024].as_chunks_mut::<64>().0 {
                    ops::apply_partial_rope_inplace(head, pos, &freq);
                }
            }
        });
        precision.cast(&mut projected);
        let qkv = projected.as_slice().unwrap();
        let mut y = Matrix::zeros(x.dim());
        crate::pool::parallel_chunks_mut(
            y.as_slice_mut().unwrap(),
            512,
            8 * 512,
            |elem_off, sub| {
                let pos0 = elem_off / 512;
                for (j, row) in sub.as_chunks_mut::<512>().0.iter_mut().enumerate() {
                    let pos = pos0 + j;
                    let start = (pos + 1).saturating_sub(250);
                    for (h, head) in row.as_chunks_mut::<64>().0.iter_mut().enumerate() {
                        let offset = pos * 1536 + h * 64;
                        let q = &qkv[offset..offset + 64];
                        let mut scores = [0.; 250];
                        let scores = &mut scores[..pos + 1 - start];
                        for (k_idx, score) in scores.iter_mut().enumerate() {
                            let k = (start + k_idx) * 1536 + 512 + h * 64;
                            *score = ops::dot_f32(q, &qkv[k..k + 64]) * 0.125;
                        }
                        ops::softmax_inplace(scores);
                        for (k_idx, &score) in scores.iter().enumerate() {
                            let v = (start + k_idx) * 1536 + 1024 + h * 64;
                            ops::axpy_f32(head, &qkv[v..v + 64], score);
                        }
                    }
                }
            },
        );
        precision.cast(&mut y);
        project(y.view(), &self.out)
    }
    fn forward(&self, x: &mut Matrix, precision: Precision) {
        let mut n = Matrix::zeros(x.dim());
        let width = x.ncols();
        for (i, (weight, bias)) in self.norm.iter().enumerate() {
            let x_slice = x.as_slice().unwrap();
            crate::pool::parallel_chunks_mut(
                n.as_slice_mut().unwrap(),
                width,
                16 * width,
                |elem_off, sub| {
                    let row0 = elem_off / width;
                    for (j, dst) in sub.chunks_exact_mut(width).enumerate() {
                        let src = &x_slice[(row0 + j) * width..(row0 + j + 1) * width];
                        ops::layer_norm(src, weight, bias, 1e-5, dst);
                    }
                },
            );
            precision.cast(&mut n);
            let y = if i == 0 {
                self.attention(&n, precision)
            } else {
                let mut hidden = project(n.view(), &self.up);
                crate::pool::parallel_chunks_mut(
                    hidden.as_slice_mut().unwrap(),
                    64,
                    4096,
                    |_, sub| {
                        for v in sub {
                            *v = precision.round(ops::gelu_exact(precision.round(*v)));
                        }
                    },
                );
                project(hidden.view(), &self.down)
            };
            let y_slice = y.as_slice().unwrap();
            let scale = &self.scale[i];
            crate::pool::parallel_chunks_mut(
                x.as_slice_mut().unwrap(),
                width,
                16 * width,
                |elem_off, sub| {
                    let y_sub = &y_slice[elem_off..elem_off + sub.len()];
                    for (row_x, row_y) in sub.chunks_exact_mut(width).zip(y_sub.chunks_exact(width))
                    {
                        for ((a, &b), &s) in row_x.iter_mut().zip(row_y).zip(scale) {
                            *a = precision.round(*a + precision.round(precision.round(b) * s));
                        }
                    }
                },
            );
        }
    }
}

pub(crate) struct CpuMimiEncoder {
    precision: Precision,
    pub(crate) input: Conv,
    pub(crate) stages: Vec<[Conv; 3]>,
    pub(crate) output: Conv,
    pub(crate) blocks: [Block; 2],
    pub(crate) downsample: Conv,
}

impl CpuMimiEncoder {
    fn encode(&self, samples: &[f32]) -> Result<Vec<f32>, String> {
        let p = self.precision;
        let mut padded = Matrix::zeros((samples.len().next_multiple_of(1920), 1));
        padded.as_slice_mut().unwrap()[..samples.len()].copy_from_slice(samples);
        p.cast(&mut padded);
        let mut x = self.input.forward(&padded, p)?;
        for [a, b, down] in &self.stages {
            let mut residual = a.forward(&p.elu_copy(&x), p)?;
            p.elu_inplace(&mut residual);
            let delta = b.forward(&residual, p)?;
            let d_slice = delta.as_slice().unwrap();
            crate::pool::parallel_chunks_mut(x.as_slice_mut().unwrap(), 64, 4096, |off, sub| {
                let n = sub.len();
                for (xv, &dv) in sub.iter_mut().zip(&d_slice[off..off + n]) {
                    *xv = p.elu(p.round(*xv + dv));
                }
            });
            x = down.forward(&x, p)?;
        }
        p.elu_inplace(&mut x);
        x = self.output.forward(&x, p)?;
        for block in &self.blocks {
            block.forward(&mut x, p);
        }
        Ok(self.downsample.forward(&x, p)?.into_raw_vec_and_offset().0)
    }
}

enum Backend {
    Cpu(Box<CpuMimiEncoder>),
}

pub struct MimiEncoder {
    backend: Backend,
}
impl MimiEncoder {
    fn from_safetensors(st: &SafeTensors<'_>) -> Result<Self, String> {
        let mut stages = Vec::new();
        for (i, stride) in [4, 5, 6].into_iter().enumerate() {
            let d = 64 << i;
            let name = format!("encoder.layers.{i}");
            stages.push([
                Conv::new(
                    st,
                    &format!("{name}.residuals.0.block.0"),
                    d,
                    d / 2,
                    3,
                    1,
                    true,
                )?,
                Conv::new(
                    st,
                    &format!("{name}.residuals.0.block.1"),
                    d / 2,
                    d,
                    1,
                    1,
                    true,
                )?,
                Conv::new(
                    st,
                    &format!("{name}.downsample"),
                    d,
                    d * 2,
                    2 * stride,
                    stride,
                    true,
                )?,
            ]);
        }
        Ok(Self {
            backend: Backend::Cpu(Box::new(CpuMimiEncoder {
                precision: Precision {
                    fp16: st.info("mimi.encoder.init_conv1d.conv.conv.weight")?.dtype == DType::F16,
                },
                input: Conv::new(st, "encoder.init_conv1d", 1, 64, 7, 1, true)?,
                stages,
                output: Conv::new(st, "encoder.final_conv1d", 512, 512, 3, 1, true)?,
                blocks: [Block::new(st, 0)?, Block::new(st, 1)?],
                downsample: Conv::new(st, "downsample.conv", 512, 32, 32, 16, false)?,
            })),
        })
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let st = SafeTensors::parse(bytes)?;
        Self::from_safetensors(&st)
    }

    /// Load Mimi encoder weights directly from a safetensors file without reading
    /// the rest of the bundle into RAM.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let st = SafeTensors::open(path)?;
        Self::from_safetensors(&st)
    }
    /// Encode mono 24 kHz samples into one 32-dimensional vector per 80 ms.
    pub fn encode(&self, samples: &[f32]) -> Result<Vec<f32>, String> {
        if samples.is_empty() || !samples.iter().all(|s| s.is_finite()) {
            return Err("expected nonempty finite reference audio".into());
        }
        match &self.backend {
            Backend::Cpu(cpu) => cpu.encode(samples),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::array;

    #[test]
    fn precision_follows_encoder_weights() {
        let half = Precision { fp16: true };
        let full = Precision { fp16: false };
        // Both addends are representable in half. Rounding the dot product
        // before adding the bias changes the result by one ULP at 1.0.
        let delta = 1.0 / 2048.0;
        let conv = Conv {
            weight: array![[1., delta]],
            bias: Some(vec![delta]),
            stride: 1,
            kernel: 1,
        };
        let input = array![[1., 1.]];
        assert_eq!(conv.forward(&input, half).unwrap()[[0, 0]], 1.);
        assert_eq!(conv.forward(&input, full).unwrap()[[0, 0]], 1. + 2. * delta);
        assert_eq!(half.elu(-0.0001), 0.);
        assert_eq!(full.elu(-0.0001), (-0.0001_f32).exp_m1());
    }
}
