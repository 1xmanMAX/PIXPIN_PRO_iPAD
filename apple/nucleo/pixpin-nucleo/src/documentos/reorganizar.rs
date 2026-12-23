//! **Las hojas de un documento en otro orden** (o sin algunas), en un PDF
//! nuevo: el de partida no se toca. Lo anotado va por numero de hoja, asi que
//! se lleva a la hoja que ahora le toca: la tinta y su marco, los marcadores,
//! los espacios y las pegatinas. Los marcos de imprimir los lleva Swift.

use super::*;

/// **Escribe en `destino` las hojas `orden`** (desde 0, sin repetir) del PDF
/// `origen`, como paginas de verdad. `false` si no se puede (cifrado, roto):
/// entonces lo intenta quien llama con PDFKit.
#[uniffi::export]
pub fn reorganizar_pdf(origen: String, destino: String, orden: Vec<u32>) -> bool {
    let indices: Vec<usize> = orden.iter().map(|i| *i as usize).collect();
    std::fs::read(&origen)
        .ok()
        .and_then(|b| pindesk_pdf::union::solo_paginas(&b, &indices))
        .is_some_and(|b| std::fs::write(&destino, b).is_ok())
}

#[uniffi::export]
impl Nucleo {
    /// **Lleva lo anotado de `documento` a `destino`**, cuya hoja `n` es la
    /// `orden[n]` de antes. `altos`: los de las hojas de antes, en unidades
    /// de la tinta. Lo de las hojas quitadas se queda en el de partida.
    /// Devuelve cuantas hojas llevaban tinta.
    pub fn llevar_lo_anotado(
        &self,
        documento: String,
        destino: String,
        orden: Vec<u32>,
        altos: Vec<f32>,
    ) -> Result<u32, ErrorNucleo> {
        let (de, a) = (PathBuf::from(&documento), PathBuf::from(&destino));
        let viejo = Donde::de(self.ruta(), &de);
        let nuevo = Donde::de(self.ruta(), &a);
        let ajustes = leer_ajustes(&viejo);
        let mut con_tinta = 0;
        for (n, v) in orden.iter().enumerate() {
            let (n, v) = (n as u32, *v);
            let tinta = viejo.ruta(v);
            if !tinta.is_file() {
                continue;
            }
            let alto = altos.get(v as usize).copied().unwrap_or(0.0);
            let propia = hoja_propia(if alto.is_finite() && alto > 0.0 {
                alto
            } else {
                1980.0
            });
            // En que unidades esta: las de su marco o las de la regla de antes.
            let u = viejo
                .base_de_la_hoja(v)
                .as_ref()
                .and_then(leer_marco)
                .and_then(|m| Unidades::del_marco(&propia, &m))
                .unwrap_or_else(|| viejo.unidades(ajustes.espacios));
            let sitio = nuevo.ruta(n);
            if let Some(c) = sitio.parent() {
                std::fs::create_dir_all(c)?;
            }
            std::fs::copy(&tinta, &sitio)?;
            if let Some(b) = nuevo.base_de_la_hoja(n) {
                b.escribir_marco(&u.marco_de(&propia))?;
            }
            con_tinta += 1;
        }
        // Los marcadores: `y` es la hoja mas la fraccion de su alto.
        let marcas = marcas_de_texto(&ajustes.marcas)
            .into_iter()
            .filter_map(|m| {
                let hoja = m.y.floor();
                let n = orden.iter().position(|v| f64::from(*v) == hoja)?;
                Some(MarcaDocumento {
                    y: n as f64 + (m.y - hoja),
                    ..m
                })
            })
            .collect();
        self.guardar_lectura_de_documento(
            destino,
            LecturaDocumento {
                zoom: ajustes.zoom,
                pagina: 0.0,
                espacios: ajustes.espacios & 3,
                marcas,
                donde: nuevo.donde(),
            },
            Vec::new(),
        )?;
        crate::pegatinas::llevar(self.ruta(), &de, &a, &orden)?;
        Ok(con_tinta)
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::pruebas::{con_adjunto, nucleo, raiz, trazar};
    use super::*;

    #[test]
    fn cada_hoja_se_lleva_lo_suyo_a_su_sitio_nuevo() {
        let r = raiz("reorganizar");
        let (pdf, _) = con_adjunto(&r, "informe.pdf", b"%PDF-1.4");
        let n = nucleo(&r);
        let doc = pdf.display().to_string();
        let tinta = |i: u32, x: f32| {
            let ed = n.anotar_hoja(doc.clone(), i, 1980.0).unwrap();
            trazar(&ed, (x, 200.0), (x + 100.0, 260.0));
            ed.guardar().unwrap();
        };
        tinta(0, 100.0);
        tinta(2, 700.0);
        let marca = |id: i64, y: f64| MarcaDocumento {
            id,
            x: 0.5,
            y,
            emoji: "⭐".into(),
        };
        let mut l = n.lectura_de_documento(doc.clone());
        l.marcas = vec![marca(1, 0.25), marca(2, 2.5)];
        l.espacios = 2;
        n.guardar_lectura_de_documento(doc.clone(), l, vec![1980.0; 3])
            .unwrap();
        n.poner_pegatina(doc.clone(), "nota".into(), 2, 10.0, 20.0)
            .unwrap();
        // La 2 pasa delante y la 0 se quita.
        let nuevo = r.join("nuevo.pdf").display().to_string();
        std::fs::write(&nuevo, b"%PDF-1.4").unwrap();
        let cuantas = n
            .llevar_lo_anotado(doc.clone(), nuevo.clone(), vec![2, 1], vec![1980.0; 3])
            .unwrap();
        assert_eq!(cuantas, 1);
        assert_eq!(n.hojas_con_tinta(nuevo.clone(), 3), vec![0]);
        let l = n.lectura_de_documento(nuevo.clone());
        assert_eq!(l.espacios, 2);
        assert_eq!(l.marcas.len(), 1);
        assert_eq!((l.marcas[0].id, l.marcas[0].y), (2, 0.5));
        let p = n.pegatinas_del_documento(nuevo);
        assert_eq!(p.iter().map(|p| p.pagina).collect::<Vec<_>>(), vec![0]);
        // Lo de partida, como estaba.
        assert_eq!(n.hojas_con_tinta(doc.clone(), 3), vec![0, 2]);
        assert_eq!(n.lectura_de_documento(doc.clone()).marcas.len(), 2);
        assert_eq!(n.pegatinas_del_documento(doc)[0].pagina, 2);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_pdf_nuevo_lleva_solo_esas_hojas_y_el_de_partida_no_cambia() {
        let r = raiz("reorganizar-pdf");
        std::fs::create_dir_all(&r).unwrap();
        let blanca = pindesk_codec::imagen::ImagenRgba {
            ancho: 20,
            alto: 30,
            pixeles: vec![255; 20 * 30 * 4],
        };
        let bytes = pindesk_pdf::union::de_imagenes(&[blanca.clone(), blanca.clone(), blanca]).unwrap();
        let (a, b) = (r.join("a.pdf"), r.join("b.pdf"));
        std::fs::write(&a, &bytes).unwrap();
        let ruta = |p: &Path| p.display().to_string();
        assert!(reorganizar_pdf(ruta(&a), ruta(&b), vec![2, 0]));
        let hecho = std::fs::read(&b).unwrap();
        assert_eq!(pindesk_pdf::union::contar_paginas(&hecho), Some(2));
        assert_eq!(std::fs::read(&a).unwrap(), bytes);
        assert!(!reorganizar_pdf(ruta(&a), ruta(&b), vec![9]));
        let _ = std::fs::remove_dir_all(&r);
    }
}
