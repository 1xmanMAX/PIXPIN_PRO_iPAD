use super::*;
use crate::canonico::sha256_hex;

struct Carpeta(PathBuf);

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn carpeta(nombre: &str) -> Carpeta {
    let d = std::env::temp_dir().join(format!("pixpin-resumenes-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("guardados")).unwrap();
    Carpeta(std::fs::canonicalize(d).unwrap())
}

fn bytes(semilla: u64, n: usize) -> Vec<u8> {
    let mut x = semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

/// Escribe `f` con esa fecha, en su sitio o sustituyendolo.
fn pon(f: &Path, b: &[u8], hace_ms: i64, en_sitio: bool) {
    if en_sitio && f.is_file() {
        use std::io::Write;
        let mut a = std::fs::OpenOptions::new().write(true).open(f).unwrap();
        a.write_all(b).unwrap();
        a.set_len(b.len() as u64).unwrap();
    } else {
        let t = f.with_extension("tmp");
        std::fs::write(&t, b).unwrap();
        std::fs::rename(&t, f).unwrap();
    }
    let fecha = std::time::UNIX_EPOCH + std::time::Duration::from_millis(hace_ms as u64);
    std::fs::File::options()
        .write(true)
        .open(f)
        .unwrap()
        .set_modified(fecha)
        .unwrap();
}

fn dormir(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

const REL: &str = "guardados/a.bin";

#[test]
fn lo_que_no_cambia_sale_de_lo_recordado_y_sobrevive_al_proceso() {
    let c = carpeta("quieto");
    let r = ResumenesDeArchivos::de(&c.0);
    let f = c.0.join(REL);
    let b = bytes(1, 80_000);
    pon(&f, &b, ahora_ms() - 60_000, false);
    dormir(150);
    assert_eq!(r.resumen(REL, &f, false).unwrap(), sha256_hex(&b));
    assert_eq!(r.resumen(REL, &f, false).unwrap(), sha256_hex(&b));
    assert_eq!((r.cuentas().leidos, r.cuentas().recordados), (1, 1));
    r.guardar(false);
    r.releer();
    assert_eq!(r.resumen(REL, &f, false).unwrap(), sha256_hex(&b));
    assert_eq!((r.cuentas().leidos, r.cuentas().recordados), (0, 1));
    // La verificacion entera relee lo que lleva un dia sin comprobarse.
    r.resumen(REL, &f, true).unwrap();
    assert_eq!(r.cuentas().leidos, 0);
    r.envejecer(&f, 1);
    r.resumen(REL, &f, true).unwrap();
    assert_eq!(r.cuentas().leidos, 1);
}

#[test]
fn lo_recien_escrito_y_lo_de_texto_se_leen_siempre() {
    let c = carpeta("siempre");
    let r = ResumenesDeArchivos::de(&c.0);
    let f = c.0.join(REL);
    pon(&f, &bytes(1, 80_000), ahora_ms(), false);
    r.resumen(REL, &f, false).unwrap();
    r.resumen(REL, &f, false).unwrap();
    assert_eq!(r.cuentas().recordados, 0, "recien escrito");
    let g = c.0.join("guardados/p.bin");
    pon(&g, &bytes(1, 900), 1_000_000, false);
    dormir(150);
    for rel in ["tablas/t.json", "guardados/x.leccion"] {
        r.resumen(rel, &g, false).unwrap();
        r.resumen(rel, &g, false).unwrap();
    }
    assert_eq!(r.cuentas().recordados, 0);
    assert!(!ResumenesDeArchivos::entra("tablas/t.json", 1 << 20));
    assert!(!ResumenesDeArchivos::entra(
        disco::BIBLIOTECA_DE_FIGURAS,
        1 << 20
    ));
    assert!(
        r.resumen("guardados/no", &c.0.join("guardados/no"), false)
            .is_err()
    );
}

/// Lo pequeno: una lectura por vuelta, y ni un cambio sin ver.
#[test]
fn lo_pequeno_se_recuerda_solo_dentro_de_la_vuelta_y_los_cambios_se_ven() {
    let c = carpeta("pequeno");
    let r = ResumenesDeArchivos::de(&c.0);
    let f = c.0.join("guardados/p.bin");
    let (a, b) = (bytes(1, 900), bytes(2, 900));
    let hace = ahora_ms() - 60_000;
    let pide = |v: bool| r.resumen("guardados/p.bin", &f, v).unwrap();
    pon(&f, &a, hace, false);
    dormir(150);
    for v in [false, true, false] {
        assert_eq!(pide(v), sha256_hex(&a));
    }
    assert_eq!((r.cuentas().leidos, r.cuentas().recordados), (1, 2));
    // Otro contenido con el mismo tamano y la misma fecha, en su sitio y
    // sustituyendolo: lo dice la fecha de cambio.
    for (en_sitio, x) in [(true, &b), (false, &a), (true, &b)] {
        pon(&f, x, hace, en_sitio);
        assert_eq!(pide(false), sha256_hex(x), "en su sitio: {en_sitio}");
        dormir(150);
        assert_eq!(pide(false), sha256_hex(x));
    }
    // Recien escrito no se fia: se lee cada vez.
    pon(&f, &a, ahora_ms(), true);
    r.reiniciar_cuentas();
    pide(false);
    pide(false);
    assert_eq!(r.cuentas().recordados, 0);
    // La vuelta siguiente lo lee otra vez, y al disco no va.
    pon(&f, &a, hace, true);
    dormir(150);
    pide(false);
    r.olvidar_lo_pequeno();
    r.reiniciar_cuentas();
    pide(false);
    assert_eq!((r.cuentas().leidos, r.cuentas().recordados), (1, 0));
    r.guardar(false);
    assert!(!r.archivo().exists() && r.recordados() == 0);
}

/// Escrituras con el mismo tamano y la misma fecha, en el sitio o
/// sustituyendo, al instante o al rato: nunca se da por bueno uno viejo.
#[test]
fn al_azar_nunca_da_un_resumen_que_no_es() {
    let c = carpeta("azar");
    let r = ResumenesDeArchivos::de(&c.0);
    let rutas: Vec<PathBuf> = (0..5)
        .map(|i| c.0.join(format!("guardados/a{i}.bin")))
        .collect();
    let fechas = [1_000, 1_600_000_000_000, ahora_ms() + 3 * 86_400_000];
    for (i, f) in rutas.iter().enumerate() {
        pon(f, &bytes(i as u64, 70_000), fechas[i % 3], false);
    }
    let azar = bytes(9, 4_000);
    for k in 0..400usize {
        let x = &azar[k * 5..k * 5 + 5];
        let i = x[0] as usize % 5;
        let f = &rutas[i];
        match x[1] % 6 {
            0 | 1 => pon(
                f,
                &bytes(1000 + k as u64, 70_000),
                fechas[i % 3],
                x[1] % 6 == 0,
            ),
            2 => {
                let o = &rutas[x[2] as usize % 5];
                if o != f {
                    let t = f.with_extension("x");
                    std::fs::rename(f, &t).unwrap();
                    std::fs::rename(o, f).unwrap();
                    std::fs::rename(&t, o).unwrap();
                }
            }
            3 => dormir(u64::from(x[2] % 120)),
            4 => {
                r.guardar(false);
                if x[2] % 2 == 0 {
                    r.releer();
                }
            }
            _ => {}
        }
        let rel = format!("guardados/a{i}.bin");
        assert_eq!(
            r.resumen(&rel, f, false).unwrap(),
            sha256_hex(&std::fs::read(f).unwrap()),
            "paso {k}"
        );
    }
}

#[test]
fn rota_en_cualquier_punto_solo_cuesta_volver_a_leer() {
    let c = carpeta("rota");
    let r = ResumenesDeArchivos::de(&c.0);
    let l: Vec<(String, PathBuf, String)> = (0..3)
        .map(|i| {
            let rel = format!("guardados/a{i}.bin");
            let f = c.0.join(&rel);
            let b = bytes(i, 66_000);
            pon(&f, &b, 1_600_000_000_000, false);
            (rel, f, sha256_hex(&b))
        })
        .collect();
    dormir(150);
    for (rel, f, _) in &l {
        r.resumen(rel, f, false).unwrap();
    }
    r.guardar(false);
    let tsv = c.0.join("sincro").join(NOMBRE);
    let bueno = std::fs::read(&tsv).unwrap();
    let azar = bytes(3, 4_000);
    for k in 0..700usize {
        let mut b = bueno.clone();
        if k < bueno.len() / 2 {
            b.truncate(k * 2);
        } else {
            let i = (usize::from(azar[k]) << 8 | usize::from(azar[k + 1])) % b.len();
            b[i] = b'0' + azar[k + 2] % 10;
        }
        std::fs::write(&tsv, &b).unwrap();
        r.releer();
        for (rel, f, bien) in &l {
            assert_eq!(&r.resumen(rel, f, false).unwrap(), bien, "{k}");
        }
    }
}

#[test]
fn la_muestra_encuentra_lo_danado_y_nadie_lo_da_por_un_cambio() {
    let c = carpeta("danado");
    let r = ResumenesDeArchivos::de(&c.0);
    let f = c.0.join(REL);
    let hoy = ahora_ms();
    pon(&f, &bytes(1, 80_000), hoy - 60_000, false);
    dormir(150);
    r.resumen(REL, &f, false).unwrap();
    assert!(r.muestra_si_toca(hoy).is_empty(), "comprobado hoy");
    let bueno = "0".repeat(64);
    r.fingir_dano(&f, &bueno);
    assert!(r.muestra_si_toca(hoy + 1).is_empty(), "aun no toca otra");
    // Comprobado con el reloj adelantado: tambien se vuelve a mirar.
    r.envejecer(&f, hoy + 365 * 86_400_000);
    assert_eq!(r.verificar_muestra(8, PRESUPUESTO, hoy), [REL]);
    assert!(r.danado(&f));
    r.guardar(false);
    r.releer();
    assert!(r.danado(&f), "se recuerda");
    // Leido otra vez sigue danado; escrito por alguien, deja de estarlo.
    r.resumen(REL, &f, false).unwrap();
    assert!(r.danado(&f));
    dormir(20);
    pon(&f, &bytes(2, 80_000), hoy - 60_000, true);
    assert!(!r.danado(&f));
    dormir(150);
    r.resumen(REL, &f, false).unwrap();
    assert!(!r.danado(&f));
}

#[test]
fn en_un_dia_no_se_relee_mas_del_tope() {
    let c = carpeta("tope");
    let r = ResumenesDeArchivos::de(&c.0);
    let hoy = ahora_ms();
    for k in 0..3u64 {
        let f = c.0.join(format!("guardados/g{k}.bin"));
        std::fs::File::create(&f)
            .unwrap()
            .set_len(TOPE_DIARIO / 2 - k)
            .unwrap();
        // Sin leerlos aqui (son huecos): lo que importa es la muestra.
        r.fingir_dano(&f, &bytes_a_cero(TOPE_DIARIO / 2 - k));
    }
    let releido = |ahora: i64| {
        r.verificar_muestra(8, u64::MAX, ahora);
        r.dentro().releido
    };
    let uno = releido(hoy);
    assert!(uno > 0 && uno <= TOPE_DIARIO, "{uno}");
    r.guardar(false);
    r.releer();
    assert_eq!(releido(hoy), uno, "mismo dia");
}

fn bytes_a_cero(n: u64) -> String {
    use std::io::Read;
    sha256_de(&mut std::io::repeat(0).take(n)).unwrap()
}
