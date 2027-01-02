//! **Los vinculos para Swift** (`pindesk_motor2d::vinculo`): poner las dos
//! zonas, buscarlas al tocar, cambiar su modalidad y juntarlas de todas las
//! hojas de un documento (una zona puede estar en la hoja 3 y la otra en la
//! 10, cada una en su dibujo).

use std::path::Path;

use pindesk_motor2d::Escena;
use pindesk_motor2d::vector::Punto2;
use pindesk_motor2d::vinculo::{self, Lado, Vinculo};

use crate::Nucleo;
use crate::editor::EditorLienzo;

/// Una zona de un vinculo, en las unidades de su dibujo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ZonaVinculada {
    /// El nombre del vinculo: lo comparten sus dos zonas.
    pub par: String,
    /// La de llegada (la segunda que se marco).
    pub llegada: bool,
    /// De ida y vuelta.
    pub vuelta: bool,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// La hoja del documento (desde 0); 0 en un lienzo.
    pub hoja: u32,
}

/// Una zona por poner.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct ZonaNueva {
    pub llegada: bool,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    /// El elemento que se toco: la zona va con el al moverlo.
    pub elemento: Option<u64>,
}

fn de_zona(z: vinculo::Zona, hoja: u32) -> ZonaVinculada {
    let (x0, y0, x1, y1) = z.caja;
    ZonaVinculada {
        par: z.vinculo.par,
        llegada: z.vinculo.lado == Lado::Llegada,
        vuelta: z.vinculo.vuelta,
        x0,
        y0,
        x1,
        y1,
        hoja,
    }
}

pub(crate) fn de_la_escena(escena: &Escena) -> Vec<ZonaVinculada> {
    vinculo::zonas(escena).into_iter().map(|z| de_zona(z, 0)).collect()
}

/// Un nombre nuevo para un vinculo.
#[uniffi::export]
pub fn vinculo_nuevo() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("v{:x}{:x}", ns, N.fetch_add(1, Ordering::Relaxed) & 0xfff)
}

#[uniffi::export]
impl EditorLienzo {
    /// Las zonas vinculadas de este dibujo.
    pub fn vinculos(&self) -> Vec<ZonaVinculada> {
        de_la_escena(&self.tomar().escena)
    }

    /// **Pone zonas del vinculo `par`**, en un paso de deshacer. Las dos si
    /// estan en este dibujo; una, si la otra va en otra hoja. `false` si
    /// alguna no mide nada.
    pub fn poner_vinculo(&self, par: String, vuelta: bool, zonas: Vec<ZonaNueva>) -> bool {
        let vale = |z: &ZonaNueva| [z.x0, z.y0, z.x1, z.y1].iter().all(|v| v.is_finite()) && z.x1 > z.x0 && z.y1 > z.y0;
        if zonas.is_empty() || !zonas.iter().all(vale) {
            return false;
        }
        {
            let mut st = self.tomar();
            st.escena.abrir_paso();
            for z in zonas {
                let v = Vinculo {
                    par: par.clone(),
                    lado: if z.llegada { Lado::Llegada } else { Lado::Salida },
                    vuelta,
                };
                vinculo::poner(&mut st.escena, &v, (z.x0, z.y0, z.x1, z.y1), z.elemento);
            }
            st.escena.cerrar_paso();
        }
        self.cambio_de_vinculos()
    }

    /// La zona bajo el punto `(x, y)` del mundo que lleva a otro sitio.
    pub fn vinculo_en(&self, x: f32, y: f32) -> Option<ZonaVinculada> {
        vinculo::bajo(&self.tomar().escena, Punto2::nuevo(x, y), true).map(|z| de_zona(z, 0))
    }

    /// De una direccion o de ida y vuelta. `false` si no hay zonas suyas aqui.
    pub fn vinculo_de_vuelta(&self, par: String, vuelta: bool) -> bool {
        let hecho = vinculo::cambiar(&mut self.tomar().escena, &par, |v| Vinculo { vuelta, ..v });
        hecho && self.cambio_de_vinculos()
    }

    /// Cambia el sentido: la salida pasa a ser la llegada.
    pub fn vinculo_al_reves(&self, par: String) -> bool {
        let hecho = vinculo::cambiar(&mut self.tomar().escena, &par, |v| Vinculo {
            lado: if v.lado == Lado::Salida { Lado::Llegada } else { Lado::Salida },
            ..v
        });
        hecho && self.cambio_de_vinculos()
    }

    /// Quita las zonas de `par` que haya en este dibujo.
    pub fn quitar_vinculo(&self, par: String) -> bool {
        let hecho = vinculo::quitar(&mut self.tomar().escena, &par);
        hecho && self.cambio_de_vinculos()
    }
}

impl EditorLienzo {
    fn cambio_de_vinculos(&self) -> bool {
        self.subir_cambios();
        self.subir_version();
        true
    }
}

#[uniffi::export]
impl Nucleo {
    /// **Las zonas vinculadas de todas las hojas** de un documento, cada una
    /// con su hoja. `altos`: el alto de cada una en unidades de la tinta.
    /// Solo lee las que tienen tinta. Bloqueante.
    pub fn vinculos_del_documento(&self, documento: String, altos: Vec<f32>) -> Vec<ZonaVinculada> {
        let doc = Path::new(&documento);
        self.hojas_con_tinta(documento.clone(), altos.len() as u32)
            .into_iter()
            .flat_map(|i| {
                let e = self.tinta_de_hoja(doc, i, altos[i as usize]);
                vinculo::zonas(&e).into_iter().map(move |z| de_zona(z, i)).collect::<Vec<_>>()
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::editor::{FasePuntero, PeticionLienzo};

    fn arrastrar(ed: &EditorLienzo, a: (f32, f32), b: (f32, f32)) {
        ed.puntero(FasePuntero::Pulsar, a.0, a.1, None, 0, 1.0);
        ed.puntero(FasePuntero::Mover, b.0, b.1, None, 0, 1.0);
        ed.puntero(FasePuntero::Soltar, b.0, b.1, None, 0, 1.0);
    }

    fn zona(llegada: bool, c: (f32, f32, f32, f32)) -> ZonaNueva {
        ZonaNueva { llegada, x0: c.0, y0: c.1, x1: c.2, y1: c.3, elemento: None }
    }

    #[test]
    fn la_herramienta_da_la_zona_arrastrada_y_lo_que_se_toca() {
        let dir = std::env::temp_dir().join(format!("pindesk-vinculos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ed = EditorLienzo::de_fichero(dir.join("e.excalidraw").display().to_string(), true).unwrap();
        ed.herramienta("rectangulo".into()).unwrap();
        arrastrar(&ed, (300.0, 300.0), (400.0, 360.0));
        ed.herramienta("vinculo".into()).unwrap();
        assert_eq!(ed.herramienta_actual(), "vinculo");
        let antes = ed.cuantos_elementos();
        arrastrar(&ed, (10.0, 10.0), (110.0, 60.0));
        match ed.tomar_peticion() {
            Some(PeticionLienzo::Vinculo { x0, y0, x1, y1, elemento: None, puesto: None }) => {
                assert_eq!((x0, y0, x1, y1), (10.0, 10.0, 110.0, 60.0));
            }
            otra => panic!("{otra:?}"),
        }
        assert_eq!(ed.cuantos_elementos(), antes, "aun no pone nada");
        // Un toque en el borde del rectangulo: su caja.
        arrastrar(&ed, (300.0, 330.0), (300.0, 330.0));
        let Some(PeticionLienzo::Vinculo { elemento: Some(id), x0, .. }) = ed.tomar_peticion() else { panic!("el elemento") };
        assert!(x0 < 300.0);
        // Un toque en nada: nada.
        arrastrar(&ed, (900.0, 900.0), (900.0, 900.0));
        assert_eq!(ed.tomar_peticion(), None);

        let par = vinculo_nuevo();
        let llega = ZonaNueva { elemento: Some(id), ..zona(true, (294.0, 294.0, 406.0, 366.0)) };
        assert!(ed.poner_vinculo(par.clone(), false, vec![zona(false, (10.0, 10.0, 110.0, 60.0)), llega]));
        assert!(!ed.poner_vinculo(par.clone(), false, vec![zona(false, (10.0, 10.0, 10.0, 60.0))]));
        assert_eq!(ed.vinculos().len(), 2);
        assert!(ed.vinculo_en(50.0, 30.0).is_some() && ed.vinculo_en(350.0, 330.0).is_none());
        // Con la herramienta, tocar una puesta dice cual.
        arrastrar(&ed, (50.0, 30.0), (50.0, 30.0));
        let Some(PeticionLienzo::Vinculo { puesto, .. }) = ed.tomar_peticion() else { panic!("la puesta") };
        assert_eq!(puesto.as_ref(), Some(&par));
        assert!(ed.vinculo_de_vuelta(par.clone(), true));
        assert!(ed.vinculo_en(350.0, 330.0).is_some());
        assert!(ed.vinculo_de_vuelta(par.clone(), false) && ed.vinculo_al_reves(par.clone()));
        assert!(ed.vinculo_en(50.0, 30.0).is_none() && ed.vinculo_en(350.0, 330.0).is_some());
        // En el SVG sale el enlace; el icono de la zona al chat, no.
        let svg = ed.svg_para_exportar(crate::editor_exportar::QueExportar::Todo, false).remove(0);
        assert_eq!(svg.matches("data-va=").count(), 1);
        assert!(ed.enlaces_en_la_vista(0.0, 0.0, 999.0, 999.0).is_empty());
        // Para tocarla en un navegador: `PINDESK_WEB_EN=<carpeta>`.
        if let Ok(c) = std::env::var("PINDESK_WEB_EN") {
            let hojas = [crate::editor_exportar::QueExportar::Todo, crate::editor_exportar::QueExportar::Todo]
                .iter()
                .flat_map(|q| ed.svg_para_exportar(*q, false))
                .map(|svg| crate::compartir::HojaParaWeb { nombre: "L".into(), svg, fondo: "#ffffff".into() })
                .collect();
            std::fs::write(Path::new(&c).join("lienzo.html"), crate::compartir::pagina_web_compartida("L".into(), hojas, None).unwrap()).unwrap();
        }
        assert!(ed.quitar_vinculo(par.clone()) && ed.vinculos().is_empty());
        ed.deshacer();
        assert_eq!(ed.vinculos().len(), 2, "se deshace de una vez");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn las_de_un_pdf_se_juntan_con_su_hoja_y_salen_en_la_web() {
        let dir = std::env::temp_dir().join(format!("pindesk-vinculos-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let doc = dir.join("m.pdf");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/Tests/PixPinKitTests/Muestras/muestra.pdf"), &doc).unwrap();
        let n = Nucleo::abrir(dir.display().to_string(), "iPhone".into()).unwrap();
        let doc = doc.display().to_string();
        for (i, llegada) in [(0u32, false), (1, true)] {
            let ed = n.anotar_hoja(doc.clone(), i, 1980.0).unwrap();
            assert!(ed.poner_vinculo("k1".into(), true, vec![zona(llegada, (100.0, 200.0, 400.0, 300.0))]));
            ed.guardar().unwrap();
        }
        let v = n.vinculos_del_documento(doc.clone(), vec![1980.0, 1980.0]);
        assert_eq!(v.iter().map(|z| (z.hoja, z.llegada, z.vuelta)).collect::<Vec<_>>(), [(0, false, true), (1, true, true)]);
        struct Nada;
        impl crate::documento_web::FotoDeHoja for Nada {
            fn foto(&self, _: u32, _: u32) -> Option<Vec<u8>> {
                None
            }
        }
        let web = n.web_de_pdf(doc, "M".into(), vec![], true, Box::new(Nada)).unwrap();
        if let Ok(c) = std::env::var("PINDESK_WEB_EN") {
            std::fs::write(Path::new(&c).join("pdf.html"), &web).unwrap();
        }
        for d in ["data-pv=\"k1-a\"", "data-pv=\"k1-b\"", "data-va=\"k1-a\"", "data-va=\"k1-b\""] {
            assert!(web.contains(d), "{d}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
