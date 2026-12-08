//! **El puente JNI del dibujo por GPU** (opciones `gpu` y `jni`): `com.forge.pixpin.pdf.nativo.PdfGpuNativo`. Aparte
//! de `jni_dibujo.rs` (usa su asa, sus tareas y su búfer) para que crezcan sin pisarse.
//!
//! ```kotlin
//! @JvmStatic external fun preparar(apis: Int, software: Boolean): Int   // arranca en otro hilo; el estado
//! @JvmStatic external fun estado(): Int          // 0 apagado, 1 iniciando, 2 lista, 3 no disponible
//! @JvmStatic external fun descripcion(): String  // el adaptador y lo medido, o por qué no
//! @JvmStatic external fun apagar()
//! // Como PdfDibujoNativo.tesela, y además los bits GPU (1 shl 20: la pintó la GPU) y VACIA (1 shl 21: no hay nada).
//! @JvmStatic external fun tesela(h: Long, pagina: Int, escala: Double, lado: Int, tx: Int, ty: Int, destino: ByteBuffer,
//!     fondo: Int, tarea: Long, bgra: Boolean): Int
//! @JvmStatic external fun medidas(): LongArray   // teselas GPU, CPU, ns GPU, ns traducir, ns CPU, bytes de GPU (-1)
//! ```

use crate::jni_dibujo::{a_bgra, asa, bufer, cancelar, codigo, fondo_de, seguro};
use jni::objects::{JByteBuffer, JClass};
use jni::sys::{jboolean, jdouble, jint, jlong, jlongArray, jstring};
use jni::JNIEnv;

/// Bit de la respuesta de `tesela`: la pintó la GPU.
pub const BIT_GPU: i32 = 1 << 20;
/// Bit de la respuesta de `tesela`: no se pintó nada (solo el papel): quien llama puede compartir una en blanco.
pub const BIT_VACIA: i32 = 1 << 21;

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_preparar(_env: JNIEnv, _c: JClass, apis: jint, software: jboolean) -> jint {
    seguro(3, || super::preparar(apis.max(0) as u32, software != 0, false).codigo())
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_estado(_env: JNIEnv, _c: JClass) -> jint {
    seguro(3, || super::estado().codigo())
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_descripcion(env: JNIEnv, _c: JClass) -> jstring {
    let texto = seguro(String::new(), || match super::estado() {
        super::Estado::Apagado => "apagada".to_string(),
        super::Estado::Iniciando => "arrancando".to_string(),
        super::Estado::Listo(d) => d,
        super::Estado::NoDisponible(e) => format!("no disponible: {e}"),
    });
    env.new_string(texto).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_apagar(_env: JNIEnv, _c: JClass) {
    seguro((), super::apagar)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_medidas(env: JNIEnv, _c: JClass) -> jlongArray {
    let m = super::medidas();
    let v = [m.teselas_gpu as i64, m.teselas_cpu as i64, m.ns_gpu as i64, m.ns_traducir as i64, m.ns_cpu as i64, super::memoria_gpu().map(|b| b as i64).unwrap_or(-1)];
    match env.new_long_array(v.len() as i32) {
        Ok(a) => {
            let _ = env.set_long_array_region(&a, 0, &v);
            a.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfGpuNativo_tesela(
    env: JNIEnv,
    _c: JClass,
    h: jlong,
    pagina: jint,
    escala: jdouble,
    lado: jint,
    tx: jint,
    ty: jint,
    destino: JByteBuffer,
    fondo: jint,
    tarea: jlong,
    bgra: jboolean,
) -> jint {
    if !(1..=4096).contains(&lado) || pagina < 0 || !(escala.is_finite() && escala > 0.0) {
        return -1;
    }
    let n = lado as usize * lado as usize * 4;
    let Some(buf) = bufer(&env, &destino, n) else { return -1 };
    seguro(-1, || {
        let Some(d) = asa(h) else { return -1 };
        let t = crate::dibujo::teselas::Tesela { x: tx as i64, y: ty as i64 };
        match super::pintar_tesela(&d, pagina as usize, escala, lado as u32, t, buf, fondo_de(fondo), cancelar(tarea).as_deref()) {
            Ok((i, _)) if i.cancelado => -2,
            Ok((i, via)) => {
                if bgra != 0 {
                    a_bgra(buf);
                }
                let mut r = (i.avisos & 0x000f_ffff) as jint;
                if via == super::Via::Gpu {
                    r |= BIT_GPU;
                }
                if i.pintadas == 0 {
                    r |= BIT_VACIA;
                }
                r
            }
            Err(e) => codigo(&e),
        }
    })
}
