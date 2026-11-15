//! **La gama del equipo por la generacion de su procesador y su grafica**
//! (Android v0.200, `FamiliasDeChips` y `GamaDelTelefono`: el chip manda
//! sobre la RAM y los nucleos cuando se reconoce el modelo).
//!
//! En un PC los nucleos y la memoria no dicen la edad: un Core i5 de 3a
//! generacion con 8 GB y su Intel HD 4000 tiene los numeros de un portatil
//! de hoy y va a la mitad. Aqui se lee el nombre del procesador
//! (`ProcessorNameString` del registro) y el de la grafica (la descripcion
//! del adaptador de DXGI) y se cuenta su generacion:
//!
//! - **Fuerte**: Intel Core de 8a generacion en adelante y Core Ultra, Ryzen
//!   3000 en adelante, Snapdragon X; Iris Xe, Arc, Radeon RX, GeForce RTX.
//! - **Normal**: Core de 5a a 7a, Ryzen 1000 y 2000, Snapdragon de antes;
//!   Intel UHD, Iris Plus/Pro, Radeon integradas de Ryzen (Vega), GeForce
//!   GTX y MX.
//! - **Floja**: Core de 4a y antes, Core 2, Celeron, Pentium, Atom, AMD A, E,
//!   FX y Athlon; Intel HD 2000 a 6000 (la HD 4000 de la maquina suelo), la
//!   «HD Graphics» sin numero de los Atom, Radeon HD y R5/R7, GeForce GT y la
//!   «Basic Render» de Microsoft.
//! - **Desconocida**: lo que no se reconoce; entonces deciden la RAM y los
//!   nucleos, como antes.
//!
//! Solo cadenas: se prueba en cualquier sistema.

/// Lo que da de si una pieza del equipo, por su generacion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Fuerza {
    #[default]
    Desconocida,
    Floja,
    Normal,
    Fuerte,
}

/// La gama del equipo, para lo que se ensena en Ajustes y para lo que hace
/// «Automatico» en cada optimizacion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gama {
    Alta,
    Media,
    Baja,
}

/// Las cifras seguidas que empiezan en `i` de `s`.
fn cifras(s: &str) -> Option<u32> {
    let c: String = s.chars().take_while(char::is_ascii_digit).collect();
    c.parse().ok()
}

/// El numero que va despues de `marca` («i5-3317U» → 3317), si lo hay.
fn modelo_tras(nombre: &str, marca: &str) -> Option<u32> {
    let i = nombre.find(marca)? + marca.len();
    cifras(nombre[i..].trim_start_matches([' ', '-']))
}

/// **La fuerza del procesador** por su nombre.
pub fn fuerza_del_procesador(nombre: &str) -> Fuerza {
    let n = nombre.to_ascii_lowercase();
    if n.trim().is_empty() {
        return Fuerza::Desconocida;
    }
    if n.contains("core(tm) ultra")
        || n.contains("core ultra")
        || n.contains("snapdragon x")
        || n.contains("snapdragon(r) x")
    {
        return Fuerza::Fuerte;
    }
    if [
        "celeron",
        "pentium",
        "atom",
        "core(tm)2",
        "core 2",
        "core(tm) 2",
        "core(tm) duo",
        "core(tm) solo",
    ]
    .iter()
    .any(|m| n.contains(m))
    {
        return Fuerza::Floja;
    }
    // Intel Core i3/i5/i7/i9-NNNN(N): la generacion son las cifras de
    // delante: 2 a 9 con cuatro cifras («i5-3317U»), 10 a 14 con cinco
    // («i9-13900K») o con cuatro que empiezan por 1 (los portatiles,
    // «i7-1165G7»: no hubo generacion 1 de cuatro cifras). Las primeras
    // («i5-520M», tres cifras) son de 2010.
    for marca in ["i3", "i5", "i7", "i9"] {
        if let Some(m) = modelo_tras(&n, &format!("{marca}-")) {
            let generacion = match m {
                0..=999 => 1,
                1000..=1999 => m / 100,
                2000..=9999 => m / 1000,
                _ => m / 1000,
            };
            return match generacion {
                0..=4 => Fuerza::Floja,
                5..=7 => Fuerza::Normal,
                _ => Fuerza::Fuerte,
            };
        }
    }
    // AMD Ryzen 3/5/7/9 NNNN: la serie es la primera cifra del modelo.
    if n.contains("ryzen") {
        let i = n.find("ryzen").unwrap_or(0) + 5;
        let resto = n[i..].trim_start();
        // Salta la clase (3, 5, 7, 9, «threadripper», «ai»...).
        let modelo = resto
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(cifras)
            .find(|m| *m >= 100);
        return match modelo {
            Some(m) if m >= 1000 && m / 1000 <= 2 => Fuerza::Normal,
            Some(_) => Fuerza::Fuerte,
            None => Fuerza::Normal,
        };
    }
    if [
        " a4-", " a6-", " a8-", " a9-", " a10-", " a12-", " e1-", " e2-", "fx-", "fx(tm)",
        "athlon", "phenom", "turion", "sempron",
    ]
    .iter()
    .any(|m| n.contains(m))
    {
        return Fuerza::Floja;
    }
    if n.contains("snapdragon") || n.contains("microsoft sq") {
        return Fuerza::Normal;
    }
    Fuerza::Desconocida
}

/// **La fuerza de la grafica** por la descripcion de su adaptador.
pub fn fuerza_de_la_grafica(nombre: &str) -> Fuerza {
    let n = nombre.to_ascii_lowercase();
    if n.trim().is_empty() {
        return Fuerza::Desconocida;
    }
    if n.contains("basic render") || n.contains("basic display") || n.contains("warp") {
        return Fuerza::Floja;
    }
    if n.contains("intel") {
        if n.contains("iris") && n.contains("xe") || n.contains(" arc") {
            return Fuerza::Fuerte;
        }
        if n.contains("uhd") || n.contains("iris") {
            return Fuerza::Normal;
        }
        // «HD Graphics 4000», «HD Graphics 520», o sin numero (los Atom).
        if n.contains("hd graphics") || n.contains("gma") {
            return match modelo_tras(&n, "hd graphics") {
                // La HD 5xx/6xx de 6a y 7a generacion.
                Some(m) if (500..1000).contains(&m) => Fuerza::Normal,
                _ => Fuerza::Floja,
            };
        }
        return Fuerza::Desconocida;
    }
    if n.contains("nvidia") || n.contains("geforce") || n.contains("quadro") {
        if n.contains("rtx") {
            return Fuerza::Fuerte;
        }
        if n.contains("gtx") || n.contains(" mx") {
            return Fuerza::Normal;
        }
        if n.contains(" gt ") || n.contains("gt ") || n.contains("nvs") {
            return Fuerza::Floja;
        }
        return Fuerza::Normal;
    }
    if n.contains("radeon") || n.contains("amd") {
        if n.contains(" rx ") || n.contains(" rx") && !n.contains("vega") {
            return Fuerza::Fuerte;
        }
        if n.contains("radeon hd") || n.contains(" r5 ") || n.contains(" r7 ") || n.contains(" r5")
        {
            return Fuerza::Floja;
        }
        return Fuerza::Normal;
    }
    if n.contains("adreno") || n.contains("qualcomm") {
        return Fuerza::Normal;
    }
    Fuerza::Desconocida
}

/// **La gama del equipo**: Baja en nivel Ligero; Alta con un procesador
/// fuerte y una grafica fuerte (o dedicada con 2 GB o mas, si no se
/// reconoce); Media lo demas.
pub fn gama(h: &crate::Hechos, nivel: crate::Nivel) -> Gama {
    if nivel == crate::Nivel::Ligero {
        return Gama::Baja;
    }
    let grafica_buena = h.grafica == Fuerza::Fuerte
        || (h.grafica == Fuerza::Desconocida && h.vram_dedicada_bytes >= 2 * crate::GIB);
    if h.procesador == Fuerza::Fuerte && grafica_buena {
        Gama::Alta
    } else {
        Gama::Media
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_procesadores_por_su_generacion() {
        use Fuerza::*;
        for (nombre, f) in [
            // La maquina suelo y su familia.
            ("Intel(R) Core(TM) i3-3217U CPU @ 1.80GHz", Floja),
            ("Intel(R) Core(TM) i5-3470 CPU @ 3.20GHz", Floja),
            ("Intel(R) Core(TM) i7-4770K CPU @ 3.50GHz", Floja),
            ("Intel(R) Core(TM) i5 CPU M 520 @ 2.40GHz", Desconocida),
            ("Intel(R) Core(TM) i5-6200U CPU @ 2.30GHz", Normal),
            ("Intel(R) Core(TM) i7-7700HQ CPU @ 2.80GHz", Normal),
            ("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz", Fuerte),
            ("11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz", Fuerte),
            ("13th Gen Intel(R) Core(TM) i9-13900K", Fuerte),
            ("Intel(R) Core(TM) Ultra 7 155H", Fuerte),
            ("Intel(R) Celeron(R) N4020 CPU @ 1.10GHz", Floja),
            ("Intel(R) Pentium(R) Silver N5000 CPU @ 1.10GHz", Floja),
            ("Intel(R) Core(TM)2 Duo CPU     E8400  @ 3.00GHz", Floja),
            ("AMD Ryzen 5 2500U with Radeon Vega Mobile Gfx", Normal),
            ("AMD Ryzen 7 5800H with Radeon Graphics", Fuerte),
            ("AMD Ryzen 9 7950X 16-Core Processor", Fuerte),
            ("AMD A8-6410 APU with AMD Radeon R5 Graphics", Floja),
            ("AMD FX(tm)-8350 Eight-Core Processor", Floja),
            (
                "Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Oryon(TM) CPU",
                Fuerte,
            ),
            ("Qualcomm(R) Snapdragon(TM) 8cx Gen 3", Normal),
            ("", Desconocida),
            ("Procesador de prueba", Desconocida),
        ] {
            assert_eq!(fuerza_del_procesador(nombre), f, "{nombre}");
        }
    }

    #[test]
    fn las_graficas_por_su_generacion() {
        use Fuerza::*;
        for (nombre, f) in [
            ("Intel(R) HD Graphics 4000", Floja),
            ("Intel(R) HD Graphics 2500", Floja),
            ("Intel(R) HD Graphics 4600", Floja),
            ("Intel(R) HD Graphics", Floja),
            ("Intel(R) HD Graphics 620", Normal),
            ("Intel(R) UHD Graphics 620", Normal),
            ("Intel(R) Iris(R) Xe Graphics", Fuerte),
            ("Intel(R) Arc(TM) Graphics", Fuerte),
            ("NVIDIA GeForce GT 730", Floja),
            ("NVIDIA GeForce GTX 1050 Ti", Normal),
            ("NVIDIA GeForce RTX 3060 Laptop GPU", Fuerte),
            ("AMD Radeon(TM) Graphics", Normal),
            ("AMD Radeon RX 6600", Fuerte),
            ("AMD Radeon HD 7660G", Floja),
            ("Microsoft Basic Render Driver", Floja),
            ("", Desconocida),
            ("Pantalla de prueba", Desconocida),
        ] {
            assert_eq!(fuerza_de_la_grafica(nombre), f, "{nombre}");
        }
    }

    #[test]
    fn la_gama_junta_el_nivel_el_procesador_y_la_grafica() {
        let base = crate::Hechos {
            ram_fisica_bytes: 16 * crate::GIB,
            nucleos_fisicos: 8,
            nucleos_logicos: 16,
            vram_dedicada_bytes: 0,
            gpu_es_software: false,
            nivel_caracteristica: crate::FL_11_0,
            procesador: Fuerza::Fuerte,
            grafica: Fuerza::Fuerte,
        };
        assert_eq!(gama(&base, crate::Nivel::Completo), Gama::Alta);
        assert_eq!(gama(&base, crate::Nivel::Ligero), Gama::Baja);
        // Un Core de 8a con una UHD: media.
        let uhd = crate::Hechos {
            grafica: Fuerza::Normal,
            ..base
        };
        assert_eq!(gama(&uhd, crate::Nivel::Completo), Gama::Media);
        // Sin reconocer la grafica, la memoria dedicada decide.
        let dedicada = crate::Hechos {
            grafica: Fuerza::Desconocida,
            vram_dedicada_bytes: 4 * crate::GIB,
            ..base
        };
        assert_eq!(gama(&dedicada, crate::Nivel::Completo), Gama::Alta);
    }
}
