//! **Los textos del formateador de las colecciones** en los catalogos de la
//! interfaz (`TextosDeFormatoDeRecursos` de Android, PT5): «Sin título»,
//! «Vacío», «hace 3 días»… con las claves `col-fmt-*` y `col-rel-*`.

use fluent_bundle::FluentArgs;
use pindesk_bases::formateador::{Formateador, Regional, TextosDeFormato};
use pindesk_bases::modelo::GrupoEstado;

use crate::idioma::{Catalogo, Idioma};

/// [`TextosDeFormato`] con el catalogo de un idioma.
pub struct TextosDeFormatoFluent {
    catalogo: Catalogo,
}

impl TextosDeFormatoFluent {
    pub fn nuevo(idioma: Idioma) -> Self {
        Self {
            catalogo: Catalogo::nuevo(idioma),
        }
    }

    fn con(&self, clave: &str, d1: impl Into<fluent_bundle::FluentValue<'static>>) -> String {
        let mut args = FluentArgs::new();
        args.set("d1", d1);
        self.catalogo.t_args(clave, &args)
    }
}

impl TextosDeFormato for TextosDeFormatoFluent {
    fn sin_titulo(&self) -> String {
        self.catalogo.t("col-fmt-sin-titulo")
    }
    fn si(&self) -> String {
        self.catalogo.t("col-fmt-si")
    }
    fn no(&self) -> String {
        self.catalogo.t("col-fmt-no")
    }
    fn vacio(&self) -> String {
        self.catalogo.t("col-fmt-vacio")
    }
    fn opcion_borrada(&self) -> String {
        self.catalogo.t("col-fmt-opcion-borrada")
    }
    fn fila_no_disponible(&self) -> String {
        self.catalogo.t("col-fmt-fila-no-disponible")
    }
    fn otros(&self, n: usize) -> String {
        self.con("col-fmt-otros", n)
    }
    fn grupo_estado(&self, g: GrupoEstado) -> String {
        self.catalogo.t(match g {
            GrupoEstado::PorHacer => "col-grupo-por-hacer",
            GrupoEstado::EnCurso => "col-grupo-en-curso",
            GrupoEstado::Hecho => "col-grupo-hecho",
        })
    }
    fn semana_del(&self, dia_y_mes: &str) -> String {
        self.con("col-fmt-semana-del", dia_y_mes.to_string())
    }
    fn archivos(&self, n: usize) -> String {
        self.con("col-fmt-archivos", n)
    }
    fn relativo(&self, dias: i64) -> String {
        match dias {
            0 => self.catalogo.t("col-rel-hoy"),
            1 => self.catalogo.t("col-rel-manana"),
            -1 => self.catalogo.t("col-rel-ayer"),
            d if d > 0 => self.con("col-fmt-dentro-de-dias", d),
            d => self.con("col-fmt-hace-dias", -d),
        }
    }
    fn antes(&self, nombre: &str) -> String {
        self.con("col-fmt-antes", nombre.to_string())
    }
}

/// **El formateador en el idioma de la interfaz** (`formateadorPara` de
/// Android): en espanol, el de serie; en los demas, los separadores de
/// en-US (los de cada idioma llegaran con PT2) y los textos del catalogo.
pub fn formateador_para(idioma: Idioma) -> Formateador {
    if idioma == Idioma::Espanol {
        return Formateador::default();
    }
    Formateador {
        regional: Regional::en_us(),
        textos: std::sync::Arc::new(TextosDeFormatoFluent::nuevo(idioma)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_plurales_y_los_relativos_salen_del_catalogo() {
        let es = TextosDeFormatoFluent::nuevo(Idioma::Espanol);
        assert_eq!(es.archivos(1), "1 archivo");
        assert_eq!(es.archivos(3), "3 archivos");
        assert_eq!(es.relativo(0), "hoy");
        assert_eq!(es.relativo(-4), "hace 4 días");
        assert_eq!(es.otros(2), "Otros (2)");
        assert_eq!(es.antes("Etiquetas"), "(antes) Etiquetas");
        let en = TextosDeFormatoFluent::nuevo(Idioma::Ingles);
        assert_eq!(en.archivos(1), "1 file");
        assert_eq!(en.relativo(2), "in 2 days");
    }
}
