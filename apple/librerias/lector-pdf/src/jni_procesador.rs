//! **El puente del procesador para Android** (dic-2026, clase `com.forge.pixpin.pdf.nativo.PdfCpuNativo`; ver
//! [crate::procesador] y docs/procesadores.md):
//!
//! ```kotlin
//! external fun funciones(): Int                  // bits de procesador::bit
//! external fun fijarHilo(cpus: IntArray): Boolean // este hilo, solo a esos núcleos (vacío: a todos)
//! external fun cpuActual(): Int
//! external fun muestra(tipo: Int): ByteArray?    // el PDF inventado del banco (0 texto, 1 plano, 2 foto)
//! external fun nucleos(ms: Int): LongArray       // por bucle: ns antes, ns ahora
//! ```
//!
//! Nada lanza a la JVM: un pánico da el valor neutro (0, false, −1, null, vacío).

use crate::jni_dibujo::seguro;
use crate::procesador;
use jni::objects::{JClass, JIntArray};
use jni::sys::{jboolean, jbyteArray, jint, jlongArray};
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfCpuNativo_funciones(_env: JNIEnv, _c: JClass) -> jint {
    seguro(0, || procesador::funciones() as jint)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfCpuNativo_fijarHilo(env: JNIEnv, _c: JClass, cpus: JIntArray) -> jboolean {
    seguro(0, || {
        let n = env.get_array_length(&cpus).unwrap_or(0).max(0) as usize;
        let mut v = vec![0i32; n];
        if n > 0 && env.get_int_array_region(&cpus, 0, &mut v).is_err() {
            return 0;
        }
        let si = if v.is_empty() {
            procesador::soltar_hilo()
        } else {
            procesador::fijar_hilo(&v.iter().filter(|&&c| c >= 0).map(|&c| c as usize).collect::<Vec<_>>())
        };
        si as jboolean
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfCpuNativo_cpuActual(_env: JNIEnv, _c: JClass) -> jint {
    seguro(-1, procesador::cpu_actual)
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfCpuNativo_muestra(env: JNIEnv, _c: JClass, tipo: jint) -> jbyteArray {
    seguro(std::ptr::null_mut(), || {
        let Some(m) = crate::banco::Muestra::de(tipo) else {
            return std::ptr::null_mut();
        };
        env.byte_array_from_slice(&crate::banco::pdf(m)).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
    })
}

#[no_mangle]
pub extern "system" fn Java_com_forge_pixpin_pdf_nativo_PdfCpuNativo_nucleos(env: JNIEnv, _c: JClass, ms: jint) -> jlongArray {
    seguro(std::ptr::null_mut(), || {
        let v: Vec<i64> = procesador::medir_nucleos(ms.clamp(5, 5_000) as u64).iter().flat_map(|n| [n.antes_ns as i64, n.ahora_ns as i64]).collect();
        let Ok(a) = env.new_long_array(v.len() as i32) else {
            return std::ptr::null_mut();
        };
        if env.set_long_array_region(&a, 0, &v).is_err() {
            return std::ptr::null_mut();
        }
        a.into_raw()
    })
}
