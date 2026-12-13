//! **Los mensajes de las formulas de las colecciones** en los catalogos de la
//! interfaz. El motor (`pindesk_bases::formulas`) no lleva textos: da una
//! clave (`col_formula_div0`) y sus datos, y aqui se buscan en Fluent
//! (`col-formula-div0`, datos `{ $d1 }`, `{ $d2 }`…). Las traducciones son
//! las de Android (`strings_col_formulas.xml`, commit de139b00).

use fluent_bundle::FluentArgs;
use pindesk_bases::formulas::{Arg, TextosDeFormulas, clave_fluent, dato_fluent};

use crate::idioma::{Catalogo, Idioma};

/// [`TextosDeFormulas`] con el catalogo de un idioma.
pub struct TextosDeFormulasFluent {
    catalogo: Catalogo,
}

impl TextosDeFormulasFluent {
    pub fn nuevo(idioma: Idioma) -> Self {
        Self {
            catalogo: Catalogo::nuevo(idioma),
        }
    }
}

impl TextosDeFormulas for TextosDeFormulasFluent {
    fn texto(&self, clave: &str, datos: &[Arg]) -> String {
        let k = clave_fluent(clave);
        let r = if datos.is_empty() {
            self.catalogo.t(&k)
        } else {
            let mut args = FluentArgs::new();
            for (i, d) in datos.iter().enumerate() {
                // Como texto: `%2$d` en Android no lleva separador de miles.
                args.set(dato_fluent(i + 1), d.to_string());
            }
            self.catalogo.t_args(&k, &args)
        };
        // Una clave que no existe sale tal cual (como en Android).
        if r == k { clave.to_string() } else { r }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pindesk_bases::formulas::{TextosFormulasEs, patrones_es};

    /// Cuantos datos lleva un patron de Android (`%1$s`, `%2$d`…).
    fn datos_de(patron: &str) -> usize {
        (1..=9)
            .filter(|i| patron.contains(&format!("%{i}$")))
            .max()
            .unwrap_or(0)
    }

    fn marcas(n: usize) -> Vec<Arg> {
        (1..=n).map(|i| Arg::Txt(format!("⟨{i}⟩"))).collect()
    }

    /// Cada clave que puede dar el motor existe en los catorce catalogos y
    /// usa todos sus datos (y ninguno de mas).
    #[test]
    fn cada_mensaje_del_motor_tiene_su_clave_en_los_catorce_idiomas() {
        let mut fallos = Vec::new();
        for idioma in Idioma::TODOS {
            let cat = Catalogo::nuevo(idioma);
            let t = TextosDeFormulasFluent::nuevo(idioma);
            for (clave, patron) in patrones_es() {
                let k = clave_fluent(&clave);
                if !cat.traducida(&k) {
                    fallos.push(format!("{}: falta {k}", idioma.etiqueta()));
                    continue;
                }
                let n = datos_de(&patron);
                let r = t.texto(&clave, &marcas(n));
                for i in 1..=n {
                    if !r.contains(&format!("⟨{i}⟩")) {
                        fallos.push(format!("{}: {k} no usa $d{i}: «{r}»", idioma.etiqueta()));
                    }
                }
                if r.contains("{$") || r.contains("{ $") {
                    fallos.push(format!(
                        "{}: {k} usa un dato que no hay: «{r}»",
                        idioma.etiqueta()
                    ));
                }
            }
        }
        assert!(fallos.is_empty(), "{}", fallos.join("\n"));
    }

    /// El espanol del catalogo es el de serie del motor (que es el de
    /// `values/strings_col_formulas.xml`).
    #[test]
    fn el_espanol_del_catalogo_es_el_del_motor() {
        let fluent = TextosDeFormulasFluent::nuevo(Idioma::Espanol);
        for (clave, patron) in patrones_es() {
            let datos = marcas(datos_de(&patron));
            assert_eq!(
                fluent.texto(&clave, &datos),
                TextosFormulasEs.texto(&clave, &datos),
                "{clave}"
            );
        }
    }

    #[test]
    fn una_clave_desconocida_sale_tal_cual() {
        let t = TextosDeFormulasFluent::nuevo(Idioma::Ingles);
        assert_eq!(
            t.texto("col_formula_desconocida", &[]),
            "col_formula_desconocida"
        );
        assert_eq!(t.texto("col_formula_div0", &[]), "Division by zero.");
    }
}
