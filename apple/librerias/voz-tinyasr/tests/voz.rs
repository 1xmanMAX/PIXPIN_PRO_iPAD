//! Lo que se puede probar sin voz de nadie y, con `TINYASR_PRUEBA=<carpeta>` (los modelos y `lista.tsv` + `wav/*.f32` de
//! FLEURS, que no van en el repositorio), con voz de verdad.
use voz_tinyasr::*;

fn carpeta() -> Option<String> {
    std::env::var("TINYASR_PRUEBA").ok()
}
fn lee(p: &str) -> Vec<f32> {
    std::fs::read(p).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
}
fn junta(w: &[Word]) -> String {
    w.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ")
}

#[test]
fn las_lineas() {
    let w = |t: &str, a, b, join| Word { text: t.into(), start: a, end: b, join };
    assert_eq!(lineas(&[w("Hola,", 0.52, 0.9, false), w("a\tb", -0.1, 1.0, true)]), "520\t900\t0\tHola,\n0\t1000\t1\ta b\n");
}

#[test]
fn un_modelo_roto_es_un_error() {
    assert!(Voz::abrir("/no/esta", "/tampoco", 1).is_err());
    assert!(Cortador::nuevo(b"no es un modelo", 600).is_err());
}

#[test]
fn frases_y_archivo_de_verdad() {
    let Some(c) = carpeta() else { return };
    let (m, v) = (format!("{c}/mod/en-es-it-pt.tzf"), format!("{c}/mod/silero_vad.onnx"));
    let voz = Voz::abrir(&m, &v, 4).unwrap();
    assert_eq!(voz.idiomas(), ["en", "es", "it", "pt"]);
    assert!(voz.frase(&[0.0; 16_000], "fr", 4, "").is_err());
    // Silencio, casi nada y nada: sin texto y sin fallo.
    for n in [0, 1, 200, 5_000, 32_000] {
        assert!(voz.frase(&vec![0.0; n], "es", 4, "").unwrap().is_empty(), "{n}");
    }
    let claves: Vec<String> = std::fs::read_to_string(format!("{c}/lista.tsv")).unwrap().lines().take(12).map(|l| l.split('\t').next().unwrap().into()).collect();
    // Doce frases con 1,2 s de silencio entre ellas, a bloques de 100 ms como el micrófono.
    let mut todo = vec![0.0; 8_000];
    let mut inicios = vec![];
    let mut sueltas = vec![];
    for k in &claves {
        let x = lee(&format!("{c}/wav/{k}.f32"));
        inicios.push(todo.len());
        todo.extend(&x);
        todo.extend(vec![0.0; 19_200]);
        sueltas.push(junta(&voz.frase(&x, "es", 4, "").unwrap()));
    }
    let mut cor = Cortador::nuevo(&std::fs::read(&v).unwrap(), 700).unwrap();
    let mut f: Vec<Frase> = todo.chunks(1_600).flat_map(|t| cor.dar(t)).collect();
    f.extend(cor.acabar());
    let mut dichas = String::new();
    for x in &f {
        assert!(x.audio.len() <= 20 * HERCIOS);
        let i = x.desde as usize;
        assert_eq!(x.audio[..], todo[i..i + x.audio.len()], "el audio y su sitio");
        dichas += &junta(&voz.frase(&x.audio, "es", 4, "").unwrap());
        dichas += " ";
    }
    println!("{} frases cortadas de {} dichas", f.len(), claves.len());
    println!("{dichas}");
    // Casi todas las palabras, estén cortadas donde estén.
    let palabras = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(String::from).collect::<std::collections::HashSet<_>>();
    let (a, b) = (palabras(&sueltas.join(" ")), palabras(&dichas));
    let comunes = a.intersection(&b).count();
    println!("{comunes} de {} palabras", a.len());
    assert!(comunes * 100 >= a.len() * 90);
    // El archivo entero, a trozos de 5 s: los tiempos crecen y caen donde se habló.
    let mut ar = voz.archivo("es", 4, "").unwrap();
    drop(voz); // el archivo se queda con su modelo
    let mut w: Vec<Word> = todo.chunks(80_000).flat_map(|t| ar.dar(t)).collect();
    w.extend(ar.acabar());
    assert!(w.windows(2).all(|p| p[0].start <= p[1].start + 0.05));
    assert!(w[0].start > 0.3 && w.last().unwrap().end <= todo.len() as f32 / 16_000.0);
    let d = palabras(&junta(&w));
    assert!(a.intersection(&d).count() * 100 >= a.len() * 90);
    // El idioma hablado.
    let mut o = tinyasr_oreja(&c, &v);
    let x = lee(&format!("{c}/wav/{}.f32", claves[0]));
    assert_eq!(o.detect(&x, &["en", "es"]).unwrap().0, "es");
    let _ = &mut o;
}

fn tinyasr_oreja(c: &str, v: &str) -> tinyasr::lid::Model {
    let mut o = tinyasr::lid::Model::from_bytes(&std::fs::read(format!("{c}/mod/tinylid.bin")).unwrap()).unwrap();
    o.set_vad(&std::fs::read(v).unwrap()).unwrap();
    o
}

/// Español, inglés y mezclado (media frase de cada uno, sin pausa), con el par es+en.
#[test]
fn dos_idiomas_de_verdad() {
    let Some(c) = carpeta() else { return };
    let (m, v) = (format!("{c}/mod/en-es-it-pt.tzf"), format!("{c}/mod/silero_vad.onnx"));
    let (voz, o) = (Voz::abrir(&m, &v, 4).unwrap(), tinyasr_oreja(&c, &v));
    let lista = |f: &str| -> Vec<(Vec<f32>, String)> {
        std::fs::read_to_string(format!("{c}/{f}")).unwrap().lines().take(40).map(|l| { let (k, t) = l.split_once('\t').unwrap(); (lee(&format!("{c}/wav/{k}.f32")), t.to_string()) }).collect()
    };
    let (es, en) = (lista("lista.tsv"), lista("lista-en.tsv"));
    let palabras = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(String::from).collect::<std::collections::HashSet<_>>();
    let par = ["es", "en"];
    let una = |x: &[f32], k: usize| junta(&voz.frase(x, par[k], 4, "").unwrap());
    let ambas = |x: &[f32], antes: usize| {
        let lid = o.detect(x, &par).map(|(l, p)| ((l == "en") as usize, p));
        let (k, w) = dos::oir(x.len() as f32 / 16_000.0, lid, antes, |k| voz.frase(x, par[k], 4, "")).unwrap();
        (k, junta(&w))
    };
    for (nombre, l, k) in [("español", &es, 0), ("inglés", &en, 1)] {
        let (mut t, mut sola, mut con, mut mal) = (0, 0, 0, 0);
        for (x, r) in l {
            let r = palabras(r);
            t += r.len();
            sola += r.intersection(&palabras(&una(x, k))).count();
            let (q, d) = ambas(x, 1 - k);
            con += r.intersection(&palabras(&d)).count();
            mal += (q != k) as usize;
        }
        println!("{nombre}: palabras acertadas {sola}/{t} sabiendo el idioma, {con}/{t} con los dos; idioma equivocado {mal}/{}", l.len());
        assert!(con * 100 >= sola * 97 && mal == 0);
    }
    // Mezclada: los 4 primeros segundos de cada una, seguidos.
    let (mut t, mut sola, mut con) = (0, 0, 0);
    for ((a, _), (b, _)) in es.iter().zip(&en).take(20) {
        let (a, b) = (&a[..a.len().min(64_000)], &b[..b.len().min(64_000)]);
        let r: std::collections::HashSet<_> = palabras(&una(a, 0)).union(&palabras(&una(b, 1))).cloned().collect();
        let x = [a, b].concat();
        let (_, d) = ambas(&x, 0);
        t += r.len();
        sola += r.intersection(&palabras(&una(&x, 0))).count();
        con += r.intersection(&palabras(&d)).count();
        if t < 60 { println!("   {d}") }
    }
    println!("mezclada: {sola}/{t} solo en español, {con}/{t} con los dos");
    assert!(con * 100 >= t * 75);
}
