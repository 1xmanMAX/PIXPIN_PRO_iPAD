//! **Los textos de las formulas** (§7.4; `Textos.kt`). El motor es puro y no
//! ve los catalogos: pide cada mensaje por su **clave** (`col_formula_…`,
//! los nombres de recurso de Android) y sus datos ([`Arg`]). [`TextosFormulasEs`]
//! es el de serie (el espanol de `values/strings_col_formulas.xml`); la
//! interfaz de Windows da uno que lea Fluent (`pindesk-store`,
//! claves `col-formula-…` con los datos `$d1`, `$d2`…: ver [`clave_fluent`]).

/// Un dato de un mensaje: texto (`%s`) o numero (`%d`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Txt(String),
    Num(i64),
}

impl std::fmt::Display for Arg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Arg::Txt(t) => f.write_str(t),
            Arg::Num(n) => write!(f, "{n}"),
        }
    }
}

impl From<&str> for Arg {
    fn from(s: &str) -> Arg {
        Arg::Txt(s.to_string())
    }
}

impl From<String> for Arg {
    fn from(s: String) -> Arg {
        Arg::Txt(s)
    }
}

impl From<i64> for Arg {
    fn from(n: i64) -> Arg {
        Arg::Num(n)
    }
}

impl From<i32> for Arg {
    fn from(n: i32) -> Arg {
        Arg::Num(i64::from(n))
    }
}

/// Quien pone los textos: `texto(clave, datos)`, como `getString(id, *datos)`.
pub trait TextosDeFormulas: Send + Sync {
    fn texto(&self, clave: &str, datos: &[Arg]) -> String;
}

impl<F> TextosDeFormulas for F
where
    F: Fn(&str, &[Arg]) -> String + Send + Sync,
{
    fn texto(&self, clave: &str, datos: &[Arg]) -> String {
        self(clave, datos)
    }
}

/// Los nombres de los recursos (`ClavesDeFormulas`).
pub mod claves {
    pub const FALTA_PARENTESIS: &str = "col_formula_falta_parentesis";
    pub const FALTA_CORCHETE: &str = "col_formula_falta_corchete";
    pub const FALTA_COMILLAS: &str = "col_formula_falta_comillas";
    pub const NO_SE_ESPERABA: &str = "col_formula_no_se_esperaba";
    pub const FALTA_DATO: &str = "col_formula_falta_dato";
    pub const COMA: &str = "col_formula_coma";
    pub const IDENTIFICADOR: &str = "col_formula_identificador";
    pub const PROP: &str = "col_formula_prop";
    pub const PROP_SUGERENCIA: &str = "col_formula_prop_sugerencia";
    pub const PROP_COMILLAS: &str = "col_formula_prop_comillas";
    pub const PROP_CON_ERROR: &str = "col_formula_prop_con_error";
    pub const FUNC: &str = "col_formula_func";
    pub const FUNC_SUGERENCIA: &str = "col_formula_func_sugerencia";
    pub const ARGS: &str = "col_formula_args";
    pub const ARGS_UNO: &str = "col_formula_args_uno";
    pub const ARGS_NINGUNO: &str = "col_formula_args_ninguno";
    pub const ARGS_ENTRE: &str = "col_formula_args_entre";
    pub const ARGS_AL_MENOS: &str = "col_formula_args_al_menos";
    pub const ARGS_AL_MENOS_UNO: &str = "col_formula_args_al_menos_uno";
    pub const TIPO_OPERAR: &str = "col_formula_tipo_operar";
    pub const TIPO_OPERAR_NUMERO: &str = "col_formula_tipo_operar_numero";
    pub const TIPO_DATO: &str = "col_formula_tipo_dato";
    pub const TIPO_LOGICO: &str = "col_formula_tipo_logico";
    pub const TIPO_SIGNO: &str = "col_formula_tipo_signo";
    pub const OP_SUMAR: &str = "col_formula_op_sumar";
    pub const OP_RESTAR: &str = "col_formula_op_restar";
    pub const OP_MULTIPLICAR: &str = "col_formula_op_multiplicar";
    pub const OP_DIVIDIR: &str = "col_formula_op_dividir";
    pub const OP_OPERAR: &str = "col_formula_op_operar";
    pub const OP_UNIR: &str = "col_formula_op_unir";
    pub const OP_COMPARAR: &str = "col_formula_op_comparar";
    pub const T_NUMERO: &str = "col_formula_t_numero";
    pub const T_TEXTO: &str = "col_formula_t_texto";
    pub const T_LOGICO: &str = "col_formula_t_logico";
    pub const T_FECHA: &str = "col_formula_t_fecha";
    pub const T_LISTA: &str = "col_formula_t_lista";
    pub const T_FILAS: &str = "col_formula_t_filas";
    pub const T_VACIO: &str = "col_formula_t_vacio";
    pub const CON_FRAGMENTO: &str = "col_formula_con_fragmento";
    pub const DIV0: &str = "col_formula_div0";
    pub const CICLO: &str = "col_formula_ciclo";
    pub const CICLO_OTRA: &str = "col_formula_ciclo_otra";
    pub const PROFUNDA: &str = "col_formula_profunda";
    pub const REL: &str = "col_formula_rel";
    pub const RESUMEN_CADENA: &str = "col_formula_resumen_cadena";
    pub const TIEMPO: &str = "col_formula_tiempo";
    pub const VALOR: &str = "col_formula_valor";
    pub const NO_ES_NUMERO: &str = "col_formula_no_es_numero";
    pub const GRANDE: &str = "col_formula_grande";
    pub const INTERNO: &str = "col_formula_interno";
    /// Prefijo de los nombres de los datos de cada funcion ([`super::NombreDeDato`]).
    pub const D: &str = "col_formula_d_";
}

macro_rules! nombres_de_dato {
    ($($v:ident = $clave:literal, $es:literal;)+) => {
        /// Lo que se le dice a quien escribe una funcion con los datos
        /// equivocados (E-ARGS). Cada uno es `col_formula_d_<clave>`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum NombreDeDato { $($v),+ }

        impl NombreDeDato {
            pub const TODOS: &'static [NombreDeDato] = &[$(NombreDeDato::$v),+];

            pub fn clave(self) -> &'static str {
                match self { $(NombreDeDato::$v => $clave),+ }
            }

            /// El nombre del recurso: `col_formula_d_<clave>`.
            pub fn recurso(self) -> String {
                format!("{}{}", claves::D, self.clave())
            }

            fn es(self) -> &'static str {
                match self { $(NombreDeDato::$v => $es),+ }
            }
        }
    };
}

nombres_de_dato! {
    Numero = "numero", "número";
    Texto = "texto", "texto";
    Fecha = "fecha", "fecha";
    Condicion = "condicion", "condición";
    SiSeCumple = "si_se_cumple", "si se cumple";
    SiNo = "si_no", "si no";
    Valor = "valor", "valor";
    Alternativa = "alternativa", "si está vacío";
    Lista = "lista", "lista";
    Relacion = "relacion", "relación";
    Propiedad = "propiedad", "\"Propiedad\"";
    Separador = "separador", "separador";
    Decimales = "decimales", "decimales";
    Exponente = "exponente", "exponente";
    Divisor = "divisor", "divisor";
    Buscado = "buscado", "lo que buscas";
    Reemplazo = "reemplazo", "por qué cambiarlo";
    Cantidad = "cantidad", "cantidad";
    Posicion = "posicion", "desde";
    Formato = "formato", "formato";
    Anio = "anio", "año";
    Mes = "mes", "mes";
    Dia = "dia", "día";
    Dias = "dias", "días";
    Meses = "meses", "meses";
    Indice = "indice", "número de opción";
    Opcion = "opcion", "opción";
    Caso = "caso", "caso";
    Resultado = "resultado", "resultado";
    Otro = "otro", "si no coincide";
    Relleno = "relleno", "carácter de relleno";
    Largo = "largo", "largo";
    Id = "id", "id";
}

/// Los mensajes (sin los nombres de dato), en el orden de `strings_col_formulas.xml`.
const PATRONES: &[(&str, &str)] = &[
    (
        claves::FALTA_PARENTESIS,
        "Falta cerrar el paréntesis abierto en la posición %1$d.",
    ),
    (
        claves::FALTA_CORCHETE,
        "Falta cerrar el corchete abierto en la posición %1$d.",
    ),
    (
        claves::FALTA_COMILLAS,
        "Faltan las comillas de cierre del texto que empieza en la posición %1$d.",
    ),
    (claves::NO_SE_ESPERABA, "No se esperaba \"%1$s\" aquí."),
    (claves::FALTA_DATO, "Falta un dato después de \"%1$s\"."),
    (
        claves::COMA,
        "No se esperaba \",\" aquí. En este idioma los datos se separan con \";\".",
    ),
    (
        claves::IDENTIFICADOR,
        "\"%1$s\" no es una función ni un valor. Para usar una propiedad, escribe [%1$s].",
    ),
    (claves::PROP, "No hay ninguna propiedad llamada \"%1$s\"."),
    (
        claves::PROP_SUGERENCIA,
        "No hay ninguna propiedad llamada \"%1$s\". ¿Querías decir \"%2$s\"?",
    ),
    (
        claves::PROP_COMILLAS,
        "El nombre de la propiedad va entre comillas, por ejemplo prop(\"Hojas\").",
    ),
    (
        claves::PROP_CON_ERROR,
        "La fórmula de \"%1$s\" tiene un error.",
    ),
    (claves::FUNC, "No conozco la función \"%1$s\"."),
    (
        claves::FUNC_SUGERENCIA,
        "No conozco la función \"%1$s\". ¿Querías decir \"%2$s\"?",
    ),
    (claves::ARGS, "\"%1$s\" necesita %2$d datos: %3$s."),
    (claves::ARGS_UNO, "\"%1$s\" necesita 1 dato: %2$s."),
    (
        claves::ARGS_NINGUNO,
        "\"%1$s\" no lleva datos: se escribe %1$s().",
    ),
    (
        claves::ARGS_ENTRE,
        "\"%1$s\" necesita entre %2$d y %3$d datos: %4$s.",
    ),
    (
        claves::ARGS_AL_MENOS,
        "\"%1$s\" necesita al menos %2$d datos: %3$s.",
    ),
    (
        claves::ARGS_AL_MENOS_UNO,
        "\"%1$s\" necesita al menos 1 dato: %2$s.",
    ),
    (claves::TIPO_OPERAR, "No se puede %1$s %2$s y %3$s."),
    (
        claves::TIPO_OPERAR_NUMERO,
        "No se puede %1$s %2$s y %3$s. Usa numero(%4$s).",
    ),
    (
        claves::TIPO_DATO,
        "\"%1$s\" necesita %2$s en el dato %3$d, no %4$s.",
    ),
    (
        claves::TIPO_LOGICO,
        "\"%1$s\" necesita un valor sí/no, no %2$s.",
    ),
    (claves::TIPO_SIGNO, "No se puede cambiar de signo %1$s."),
    (claves::OP_SUMAR, "sumar"),
    (claves::OP_RESTAR, "restar"),
    (claves::OP_MULTIPLICAR, "multiplicar"),
    (claves::OP_DIVIDIR, "dividir"),
    (claves::OP_OPERAR, "operar con"),
    (claves::OP_UNIR, "unir"),
    (claves::OP_COMPARAR, "comparar"),
    (claves::T_NUMERO, "un número"),
    (claves::T_TEXTO, "un texto"),
    (claves::T_LOGICO, "un valor sí/no"),
    (claves::T_FECHA, "una fecha"),
    (claves::T_LISTA, "una lista"),
    (claves::T_FILAS, "una relación"),
    (claves::T_VACIO, "un valor vacío"),
    (claves::CON_FRAGMENTO, "%1$s (%2$s)"),
    (claves::DIV0, "División entre cero."),
    (
        claves::CICLO,
        "Esta fórmula depende de sí misma a través de %1$s.",
    ),
    (
        claves::CICLO_OTRA,
        "\"%1$s\" depende de sí misma a través de %2$s.",
    ),
    (
        claves::PROFUNDA,
        "La fórmula es demasiado larga o anidada (máximo 12 niveles).",
    ),
    (
        claves::REL,
        "\"%1$s\" no es una relación; %2$s() necesita una relación.",
    ),
    (
        claves::RESUMEN_CADENA,
        "Una fórmula no puede usar un resumen que a su vez usa una fórmula de otra base de datos.",
    ),
    (claves::TIEMPO, "La fórmula tarda demasiado."),
    (claves::VALOR, "\"%1$s\" no puede calcular con %2$s."),
    (claves::NO_ES_NUMERO, "\"%1$s\" no es un número."),
    (claves::GRANDE, "El número es demasiado grande."),
    (claves::INTERNO, "No se ha podido calcular la fórmula."),
];

/// **Todas las claves con su espanol**, en el orden del catalogo (mensajes y
/// despues los nombres de dato): para comprobar los catalogos de Windows.
pub fn patrones_es() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = PATRONES
        .iter()
        .map(|(k, p)| ((*k).to_string(), (*p).to_string()))
        .collect();
    v.extend(
        NombreDeDato::TODOS
            .iter()
            .map(|d| (d.recurso(), d.es().to_string())),
    );
    v
}

/// La clave Fluent de un recurso: `col_formula_div0` → `col-formula-div0`.
pub fn clave_fluent(clave: &str) -> String {
    clave.replace('_', "-")
}

/// El nombre Fluent del dato `i` (desde 1): `d1`, `d2`…
pub fn dato_fluent(i: usize) -> String {
    format!("d{i}")
}

/// `String.format` con `%1$s` y `%1$d` (lo unico que usan los mensajes).
pub fn formatear(patron: &str, datos: &[Arg]) -> String {
    let c: Vec<char> = patron.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '%' {
            let mut j = i + 1;
            let mut n = 0usize;
            while j < c.len() && c[j].is_ascii_digit() {
                n = n * 10 + c[j].to_digit(10).unwrap_or(0) as usize;
                j += 1;
            }
            if j + 1 < c.len() && c[j] == '$' && matches!(c[j + 1], 's' | 'd') && n >= 1 {
                if let Some(a) = datos.get(n - 1) {
                    out.push_str(&a.to_string());
                }
                i = j + 2;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// **Espanol de serie**: los mismos textos que `values/strings_col_formulas.xml`
/// y que `es-ES/main.ftl` (`col-formula-…`).
#[derive(Clone, Copy, Debug, Default)]
pub struct TextosFormulasEs;

impl TextosDeFormulas for TextosFormulasEs {
    fn texto(&self, clave: &str, datos: &[Arg]) -> String {
        let p = PATRONES.iter().find(|(k, _)| *k == clave).map(|(_, p)| *p);
        let p = match p {
            Some(p) => p,
            None => match NombreDeDato::TODOS.iter().find(|d| d.recurso() == clave) {
                Some(d) => d.es(),
                None => return clave.to_string(),
            },
        };
        if datos.is_empty() {
            p.to_string()
        } else {
            formatear(p, datos)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// `TextosDeFormulasTest`: los mensajes en espanol salen con sus datos.
    #[test]
    fn los_mensajes_en_espanol_salen_con_sus_datos() {
        let t = TextosFormulasEs;
        assert_eq!(
            t.texto(claves::PROP_SUGERENCIA, &["Hojass".into(), "Hojas".into()]),
            "No hay ninguna propiedad llamada \"Hojass\". ¿Querías decir \"Hojas\"?"
        );
        assert_eq!(
            t.texto(claves::ARGS_NINGUNO, &["pi".into()]),
            "\"pi\" no lleva datos: se escribe pi()."
        );
        assert_eq!(
            t.texto("col_formula_desconocida", &[]),
            "col_formula_desconocida"
        );
        assert_eq!(
            t.texto(&NombreDeDato::Alternativa.recurso(), &[]),
            "si está vacío"
        );
        assert_eq!(patrones_es().len(), 83);
    }
}
