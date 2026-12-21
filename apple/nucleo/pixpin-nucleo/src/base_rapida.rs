//! **La base de datos rapida** (Windows 0.25.28 `a1125b86`, Android 0.287.0
//! `TarjetaDelAlmacen`): la sombra SQLite de `pindesk_almacen`. Se enciende
//! de fabrica y migra sola de fondo al abrir el nucleo (la migracion espera
//! ademas 90 s antes de lo caro); el JSONL se sigue escribiendo siempre.
//! Ajustes › Rendimiento ensena su estado y «Volver al almacen anterior» /
//! «Activar» (K/Ajustes, los textos `almacen-rapida-*`).

use pindesk_almacen::migracion::{self, EstadoVisible, Motivo};

use crate::{ErrorNucleo, Nucleo};

/// Como esta, para su fila de Ajustes.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BaseRapidaMac {
    /// «activa», «migrando» o «espera».
    pub estado: String,
    /// Con «migrando», el porcentaje.
    pub porcentaje: u32,
    /// Con «espera», la clave de su motivo (`almacen-motivo-*`).
    pub motivo: Option<String>,
    /// Si esta encendida (el boton dice «Volver» y no «Activar»).
    pub encendida: bool,
    /// Lo que ocupa en disco, en MB redondeados hacia arriba (0: nada).
    pub megas: u64,
}

/// Al abrir el nucleo: el almacen del proceso, en su hilo.
pub(crate) fn arrancar(raiz: std::path::PathBuf) {
    let _ = std::thread::Builder::new()
        .name("base-rapida".into())
        .spawn(move || {
            let _ = pindesk_almacen::del_proceso(&raiz);
        });
}

fn leer(raiz: &std::path::Path) -> BaseRapidaMac {
    let doble = pindesk_almacen::del_proceso(raiz);
    let (estado, porcentaje, motivo) = match doble.estado_visible() {
        EstadoVisible::Activa => ("activa", 0, None),
        EstadoVisible::Migrando(n) => ("migrando", n, None),
        EstadoVisible::EnEspera(m) => (
            "espera",
            0,
            Some(match m {
                Motivo::Apagada => "almacen-motivo-apagada",
                Motivo::SinEspacio => "almacen-motivo-sin-espacio",
                Motivo::Comprobando => "almacen-motivo-comprobando",
                Motivo::Reintento => "almacen-motivo-reintento",
            }),
        ),
    };
    BaseRapidaMac {
        estado: estado.into(),
        porcentaje,
        motivo: motivo.map(str::to_string),
        encendida: doble.interruptor().sombra(),
        megas: migracion::bytes_en_disco(raiz).div_ceil(1024 * 1024),
    }
}

#[uniffi::export]
impl Nucleo {
    /// El estado de la base de datos rapida.
    pub fn base_rapida(&self) -> BaseRapidaMac {
        leer(self.ruta())
    }

    /// El boton de su fila: si esta encendida, la apaga y libera su disco
    /// («Volver al almacen anterior», que Swift confirma antes); si no, la
    /// enciende. Devuelve como queda.
    pub fn base_rapida_cambiar(&self) -> Result<BaseRapidaMac, ErrorNucleo> {
        let doble = pindesk_almacen::del_proceso(self.ruta());
        if doble.interruptor().sombra() {
            doble.apagar(true)?;
        } else {
            doble.encender()?;
        }
        Ok(leer(self.ruta()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_apaga_y_se_vuelve_a_encender() {
        let dir = std::env::temp_dir().join(format!("base-rapida-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = Nucleo::abrir(dir.to_string_lossy().into(), "Mac".into()).unwrap();
        let antes = n.base_rapida();
        assert!(["activa", "migrando", "espera"].contains(&antes.estado.as_str()), "{antes:?}");
        let otra = n.base_rapida_cambiar().unwrap();
        assert_ne!(otra.encendida, antes.encendida);
        if !otra.encendida {
            assert_eq!(otra.motivo.as_deref(), Some("almacen-motivo-apagada"), "{otra:?}");
        }
        let vuelta = n.base_rapida_cambiar().unwrap();
        assert_eq!(vuelta.encendida, antes.encendida);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
