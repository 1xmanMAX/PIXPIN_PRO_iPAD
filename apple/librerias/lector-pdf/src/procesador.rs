//! **Lo que la librería sabe del procesador** (dic-2026, docs/procesadores.md): qué instrucciones tiene de verdad este
//! aparato (en tiempo de ejecución, no lo que se pidió al compilar), en qué núcleo corre un hilo y cómo fijarlo a unos
//! núcleos, y un banco corto de los bucles calientes del pintor ([crate::dibujo::rapido]) frente a los de antes.
//!
//! La topología (cuántos núcleos grandes y pequeños), el chip, la memoria y la temperatura los mira la app en Kotlin
//! (`rendimiento/PerfilDelProcesador.kt`), que también los usa la compresión de PDF; aquí solo lo que hace falta desde
//! Rust: las funciones de la CPU (para decidir y para enseñarlas) y la afinidad de los hilos que pintan teselas.
//!
//! Por qué no hay rutas para dotprod, fp16, i8mm o SVE: lo que hace el pintor a mano es mezclar bytes de 8 bits
//! (multiplicar canal a canal y redondear), y eso es NEON básico (`umull`, `uqadd`, `shrn`). dotprod e i8mm suman
//! productos de cuatro u ocho bytes en un entero (redes neuronales), fp16 es coma flotante de 16 bits y SVE solo lo tienen
//! los Armv9 recientes con vectores de 128 bits (lo mismo que NEON). Se detectan y se enseñan, pero no cambian el código.

/// Bits de [funciones] (los mismos en JNI y en C).
pub mod bit {
    /// NEON / Advanced SIMD (siempre en arm64; en armv7, si el aparato lo tiene).
    pub const NEON: u32 = 1;
    pub const DOTPROD: u32 = 1 << 1;
    pub const FP16: u32 = 1 << 2;
    pub const I8MM: u32 = 1 << 3;
    pub const SVE: u32 = 1 << 4;
    pub const CRC: u32 = 1 << 5;
    pub const AES: u32 = 1 << 6;
    /// Atómicas LSE (Armv8.1): rayon y los `Arc` las usan solas (Rust compila `outline-atomics` en arm64).
    pub const LSE: u32 = 1 << 7;
    /// La librería se compiló con NEON (arm64 siempre; armv7 con `+neon`, ver compilar.sh).
    pub const COMPILADA_CON_NEON: u32 = 1 << 8;
    pub const SSE41: u32 = 1 << 9;
    pub const AVX2: u32 = 1 << 10;
}

/// **Las funciones de la CPU de este aparato**, en bits de [bit].
pub fn funciones() -> u32 {
    let mut f = 0;
    #[cfg(target_arch = "aarch64")]
    {
        use std::arch::is_aarch64_feature_detected as hay;
        f |= bit::NEON | bit::COMPILADA_CON_NEON;
        for (b, si) in [
            (bit::DOTPROD, hay!("dotprod")),
            (bit::FP16, hay!("fp16")),
            (bit::I8MM, hay!("i8mm")),
            (bit::SVE, hay!("sve")),
            (bit::CRC, hay!("crc")),
            (bit::AES, hay!("aes")),
            (bit::LSE, hay!("lse")),
        ] {
            if si {
                f |= b;
            }
        }
    }
    #[cfg(all(target_arch = "arm", any(target_os = "android", target_os = "linux")))]
    {
        // `is_arm_feature_detected!` aún no es estable: AT_HWCAP y AT_HWCAP2 de getauxval (bionic desde la API 18).
        extern "C" {
            fn getauxval(t: std::os::raw::c_ulong) -> std::os::raw::c_ulong;
        }
        const AT_HWCAP: std::os::raw::c_ulong = 16;
        const AT_HWCAP2: std::os::raw::c_ulong = 26;
        // SAFETY: getauxval solo lee el vector auxiliar del proceso.
        let (h, h2) = unsafe { (getauxval(AT_HWCAP), getauxval(AT_HWCAP2)) };
        if h & (1 << 12) != 0 {
            f |= bit::NEON;
        }
        if h2 & (1 << 0) != 0 {
            f |= bit::AES;
        }
        if h2 & (1 << 4) != 0 {
            f |= bit::CRC;
        }
        if cfg!(target_feature = "neon") {
            f |= bit::COMPILADA_CON_NEON;
        }
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    {
        if std::arch::is_x86_feature_detected!("sse4.1") {
            f |= bit::SSE41;
        }
        if std::arch::is_x86_feature_detected!("avx2") {
            f |= bit::AVX2;
        }
        if std::arch::is_x86_feature_detected!("aes") {
            f |= bit::AES;
        }
    }
    f
}

/// Las funciones en texto («neon dotprod fp16 crc aes lse»), para el banco y el diagnóstico.
pub fn texto(f: u32) -> String {
    let nombres = [
        (bit::NEON, "neon"),
        (bit::DOTPROD, "dotprod"),
        (bit::FP16, "fp16"),
        (bit::I8MM, "i8mm"),
        (bit::SVE, "sve"),
        (bit::CRC, "crc"),
        (bit::AES, "aes"),
        (bit::LSE, "lse"),
        (bit::SSE41, "sse4.1"),
        (bit::AVX2, "avx2"),
    ];
    let mut v: Vec<&str> = nombres.iter().filter(|(b, _)| f & b != 0).map(|(_, n)| *n).collect();
    if f & bit::NEON != 0 && f & bit::COMPILADA_CON_NEON == 0 {
        v.push("(sin usar neon)");
    }
    v.join(" ")
}

#[cfg(any(target_os = "android", target_os = "linux"))]
mod sistema {
    use std::os::raw::c_int;
    extern "C" {
        fn sched_setaffinity(pid: c_int, tam: usize, mascara: *const u64) -> c_int;
        fn sched_getcpu() -> c_int;
    }

    /// 1024 CPU (lo de `cpu_set_t` en glibc y en bionic de 64 bits; el núcleo acepta cualquier tamaño que las cubra).
    pub fn fijar(cpus: &[usize]) -> bool {
        let mut m = [0u64; 16];
        for &c in cpus {
            if c < 1024 {
                m[c / 64] |= 1 << (c % 64);
            }
        }
        if m.iter().all(|&w| w == 0) {
            return false;
        }
        // SAFETY: pid 0 es este hilo; la máscara vive durante la llamada y mide lo que se dice.
        unsafe { sched_setaffinity(0, std::mem::size_of_val(&m), m.as_ptr()) == 0 }
    }

    pub fn cpu() -> i32 {
        // SAFETY: sin argumentos; -1 si no se puede.
        unsafe { sched_getcpu() }
    }
}

/// **Fija el hilo que llama a estos núcleos** (p. ej. los grandes, para las teselas que se ven). False si no se pudo (el
/// sistema no deja, ninguno existe, o no es Linux/Android). Lo que diga el sistema manda: si la app pasa a segundo plano,
/// Android cambia sus `cpuset` y el núcleo recorta la afinidad sola.
pub fn fijar_hilo(cpus: &[usize]) -> bool {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        sistema::fijar(cpus)
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        let _ = cpus;
        false
    }
}

/// **Suelta el hilo**: puede ir a cualquier núcleo (de los que el sistema le deje).
pub fn soltar_hilo() -> bool {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8).max(64);
    let todos: Vec<usize> = (0..n.min(1024)).collect();
    fijar_hilo(&todos)
}

/// En qué núcleo corre ahora este hilo (−1 si no se sabe).
pub fn cpu_actual() -> i32 {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        sistema::cpu()
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        -1
    }
}

/// Un núcleo del banco: nombre y ns por tesela de 256 px, con lo de antes y con lo de ahora.
#[derive(Clone, Debug)]
pub struct Nucleo {
    pub nombre: &'static str,
    pub antes_ns: u64,
    pub ahora_ns: u64,
}

/// **El banco de los bucles calientes** (en este hilo): cada uno sobre una tesela de 256×256 inventada (el borde de unas
/// letras sobre papel, como en una tesela de texto), el mejor de varias pasadas durante unos `ms` en total. Para ver en
/// el teléfono cuánto gana la vectorización (en el PC se ve con `examples/procesador.rs`).
pub fn medir_nucleos(ms: u64) -> Vec<Nucleo> {
    use crate::dibujo::rapido::{self, antes};
    use std::hint::black_box;
    use std::time::{Duration, Instant};
    const L: usize = 256;
    // Una tesela «de texto»: un 20 % de píxeles con tinta a medias o entera, el resto transparente.
    let mut x = 0x9e37_79b9u32;
    let mut azar = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };
    let tesela: Vec<u8> = (0..L * L)
        .flat_map(|_| {
            let r = azar();
            let a = if r % 5 == 0 { (r >> 8) as u8 | 1 } else { 0 };
            [a / 3, a / 2, a / 4, a]
        })
        .collect();
    let cobertura: Vec<u8> = (0..L * L).map(|i| if (i / 7) % 3 == 0 { (azar() >> 4) as u8 } else { 0 }).collect();
    let presupuesto = Duration::from_millis(ms.max(5)) / 10;
    let mejor = |f: &mut dyn FnMut()| -> u64 {
        let t0 = Instant::now();
        let mut m = u64::MAX;
        let mut n = 0;
        while n < 3 || (t0.elapsed() < presupuesto && n < 200) {
            let t = Instant::now();
            f();
            m = m.min(t.elapsed().as_nanos() as u64);
            n += 1;
        }
        m
    };
    let mut buf = tesela.clone();
    let mut par = |nombre, a: &mut dyn FnMut(&mut [u8]), b: &mut dyn FnMut(&mut [u8])| {
        let antes_ns = mejor(&mut || {
            buf.copy_from_slice(&tesela);
            a(black_box(&mut buf));
        });
        let ahora_ns = mejor(&mut || {
            buf.copy_from_slice(&tesela);
            b(black_box(&mut buf));
        });
        Nucleo { nombre, antes_ns, ahora_ns }
    };
    let bg = [255u8; 4];
    let pre = [20u8, 40, 120, 255];
    let pre_a_medias = [10u8, 20, 60, 128];
    vec![
        par("papel debajo", &mut |b| antes::papel_debajo(b, bg), &mut |b| rapido::papel_debajo(b, bg)),
        par(
            "glifo (cobertura)",
            &mut |b| {
                for (c, d) in cobertura.chunks_exact(L).zip(b.chunks_exact_mut(L * 4)) {
                    antes::componer_cobertura(c, d, pre)
                }
            },
            &mut |b| {
                for (c, d) in cobertura.chunks_exact(L).zip(b.chunks_exact_mut(L * 4)) {
                    rapido::componer_cobertura(c, d, pre)
                }
            },
        ),
        par("relleno a medias", &mut |b| antes::rellenar_fila(b, pre_a_medias), &mut |b| rapido::rellenar_fila(b, pre_a_medias)),
        par("RGBA a BGRA", &mut |b| antes::a_bgra(b), &mut |b| rapido::a_bgra(b)),
        par(
            "¿en blanco?",
            &mut |b| {
                b.fill(0xFF);
                black_box(antes::es_blanco(b));
            },
            &mut |b| {
                b.fill(0xFF);
                black_box(rapido::es_blanco(b));
            },
        ),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_funciones_se_detectan_y_se_nombran() {
        let f = funciones();
        #[cfg(target_arch = "aarch64")]
        assert!(f & bit::NEON != 0 && f & bit::COMPILADA_CON_NEON != 0);
        let t = texto(f);
        assert!(!t.contains("  "));
        assert_eq!(texto(bit::NEON | bit::DOTPROD), "neon dotprod (sin usar neon)");
    }

    #[test]
    fn fijar_y_soltar_el_hilo() {
        std::thread::spawn(|| {
            #[cfg(any(target_os = "android", target_os = "linux"))]
            {
                let c = cpu_actual();
                assert!(c >= 0);
                // A la CPU en la que ya está (la que seguro que deja el sistema) y luego a todas.
                assert!(fijar_hilo(&[c as usize]));
                assert_eq!(cpu_actual(), c);
                assert!(soltar_hilo());
            }
            assert!(!fijar_hilo(&[]));
        })
        .join()
        .unwrap();
    }

    #[test]
    fn el_banco_de_nucleos_mide_algo() {
        let v = medir_nucleos(20);
        assert_eq!(v.len(), 5);
        assert!(v.iter().all(|n| n.antes_ns > 0 && n.ahora_ns > 0));
    }
}
