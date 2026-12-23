//! **Analizador sintactico** (§7.1; `Analizador.kt`): descenso recursivo con
//! la posicion de cada nodo. Limites: 2.000 caracteres, 12 niveles de anidado
//! (parentesis y llamadas) y 200 nodos (E-PROFUNDA).

use super::lexico::{FalloDeCompilacion, Lexico, Pieza, TipoPieza};
use super::numeros::Big;
use super::textos::{Arg, TextosDeFormulas, claves};

#[derive(Clone, Debug)]
pub(crate) enum Clase {
    Num(Big),
    Txt(String),
    Log(bool),
    Vac,
    /// `[Nombre]` o `prop("Nombre")`.
    Prop(String),
    Llamada {
        nombre: String,
        escrito: String,
        args: Vec<Sintaxis>,
        desde_nombre: i32,
        hasta_nombre: i32,
    },
    /// op: + - & * / % ^ = ≠ < <= > >= y o
    Bin {
        op: String,
        a: Box<Sintaxis>,
        b: Box<Sintaxis>,
    },
    /// op: "-" o "no"
    Un {
        op: &'static str,
        a: Box<Sintaxis>,
    },
    Parentesis(Box<Sintaxis>),
}

#[derive(Clone, Debug)]
pub(crate) struct Sintaxis {
    pub clase: Clase,
    pub desde: i32,
    pub hasta: i32,
}

pub(crate) const MAX_CARACTERES: usize = 2000;
pub(crate) const MAX_NIVELES: i32 = 12;
pub(crate) const MAX_NODOS: i32 = 200;
const COMPARADORES: [&str; 6] = ["=", "≠", "<", "<=", ">", ">="];

pub(crate) struct Analizador<'a> {
    textos: &'a dyn TextosDeFormulas,
    piezas: Vec<Pieza>,
    i: usize,
    nodos: i32,
    nivel: i32,
    /// Operadores leidos a la espera de su operando (`!`, `-` y `^`).
    pendientes: i32,
}

type R<T> = Result<T, FalloDeCompilacion>;

impl<'a> Analizador<'a> {
    pub fn new(fuente: &[u16], coma_decimal: bool, textos: &'a dyn TextosDeFormulas) -> R<Self> {
        if fuente.len() > MAX_CARACTERES {
            return Err(FalloDeCompilacion {
                codigo: "E-PROFUNDA",
                mensaje: textos.texto(claves::PROFUNDA, &[]),
                desde: MAX_CARACTERES as i32,
                hasta: fuente.len() as i32,
            });
        }
        let piezas = Lexico::new(fuente, coma_decimal, textos).piezas()?;
        Ok(Analizador {
            textos,
            piezas,
            i: 0,
            nodos: 0,
            nivel: 0,
            pendientes: 0,
        })
    }

    fn profunda(&self, desde: i32, hasta: i32) -> FalloDeCompilacion {
        FalloDeCompilacion {
            codigo: "E-PROFUNDA",
            mensaje: self.textos.texto(claves::PROFUNDA, &[]),
            desde,
            hasta,
        }
    }

    fn sintaxis(&self, clave: &str, datos: &[Arg], desde: i32, hasta: i32) -> FalloDeCompilacion {
        FalloDeCompilacion {
            codigo: "E-SINTAXIS",
            mensaje: self.textos.texto(clave, datos),
            desde,
            hasta,
        }
    }

    fn actual(&self) -> &Pieza {
        &self.piezas[self.i]
    }

    fn siguiente(&self) -> &Pieza {
        &self.piezas[(self.i + 1).min(self.piezas.len() - 1)]
    }

    fn nodo(&mut self, clase: Clase, desde: i32, hasta: i32) -> R<Sintaxis> {
        self.nodos += 1;
        if self.nodos > MAX_NODOS {
            return Err(self.profunda(desde, hasta));
        }
        Ok(Sintaxis {
            clase,
            desde,
            hasta,
        })
    }

    fn es_palabra(p: &Pieza, v: &[&str]) -> bool {
        p.tipo == TipoPieza::Palabra && v.contains(&p.valor.as_str())
    }

    fn es_op(p: &Pieza, v: &[&str]) -> bool {
        p.tipo == TipoPieza::Operador && v.contains(&p.valor.as_str())
    }

    fn no_se_esperaba(&self, p: &Pieza) -> FalloDeCompilacion {
        if p.tipo == TipoPieza::Fin {
            let previa = self.i.checked_sub(1).and_then(|k| self.piezas.get(k));
            self.sintaxis(
                claves::FALTA_DATO,
                &[previa.map(|x| x.crudo.clone()).unwrap_or_default().into()],
                previa.map_or(0, |x| x.desde),
                previa.map_or(0, |x| x.hasta),
            )
        } else {
            self.sintaxis(
                claves::NO_SE_ESPERABA,
                &[p.crudo.clone().into()],
                p.desde,
                p.hasta,
            )
        }
    }

    /// La formula entera; nada si la fuente esta en blanco.
    pub fn analizar(&mut self) -> R<Option<Sintaxis>> {
        if self.actual().tipo == TipoPieza::Fin {
            return Ok(None);
        }
        let e = self.expr()?;
        if self.actual().tipo != TipoPieza::Fin {
            return Err(self.no_se_esperaba(self.actual()));
        }
        Ok(Some(e))
    }

    fn expr(&mut self) -> R<Sintaxis> {
        self.o()
    }

    fn o(&mut self) -> R<Sintaxis> {
        let mut a = self.y()?;
        while Self::es_palabra(self.actual(), &["o"]) || Self::es_op(self.actual(), &["o"]) {
            self.i += 1;
            let b = self.y()?;
            let (d, h) = (a.desde, b.hasta);
            a = self.nodo(
                Clase::Bin {
                    op: "o".into(),
                    a: Box::new(a),
                    b: Box::new(b),
                },
                d,
                h,
            )?;
        }
        Ok(a)
    }

    fn y(&mut self) -> R<Sintaxis> {
        let mut a = self.no()?;
        while Self::es_palabra(self.actual(), &["y"]) || Self::es_op(self.actual(), &["y"]) {
            self.i += 1;
            let b = self.no()?;
            let (d, h) = (a.desde, b.hasta);
            a = self.nodo(
                Clase::Bin {
                    op: "y".into(),
                    a: Box::new(a),
                    b: Box::new(b),
                },
                d,
                h,
            )?;
        }
        Ok(a)
    }

    fn no(&mut self) -> R<Sintaxis> {
        let p = self.actual().clone();
        // «no(x)» pegado es la funcion no(); «no x» y «!x», el operador.
        if (Self::es_palabra(&p, &["no"]) && self.siguiente().tipo != TipoPieza::Abre)
            || Self::es_op(&p, &["no"])
        {
            let a = self.operando(&p, Self::no)?;
            let h = a.hasta;
            return self.nodo(
                Clase::Un {
                    op: "no",
                    a: Box::new(a),
                },
                p.desde,
                h,
            );
        }
        self.comp()
    }

    fn comp(&mut self) -> R<Sintaxis> {
        let a = self.suma()?;
        if self.actual().tipo == TipoPieza::Operador
            && COMPARADORES.contains(&self.actual().valor.as_str())
        {
            let op = self.actual().valor.clone();
            self.i += 1;
            let b = self.suma()?;
            if self.actual().tipo == TipoPieza::Operador
                && COMPARADORES.contains(&self.actual().valor.as_str())
            {
                return Err(self.no_se_esperaba(self.actual()));
            }
            let (d, h) = (a.desde, b.hasta);
            return self.nodo(
                Clase::Bin {
                    op,
                    a: Box::new(a),
                    b: Box::new(b),
                },
                d,
                h,
            );
        }
        Ok(a)
    }

    fn binarios(&mut self, ops: &[&str], siguiente: fn(&mut Self) -> R<Sintaxis>) -> R<Sintaxis> {
        let mut a = siguiente(self)?;
        while Self::es_op(self.actual(), ops) {
            let op = self.actual().valor.clone();
            self.i += 1;
            let b = siguiente(self)?;
            let (d, h) = (a.desde, b.hasta);
            a = self.nodo(
                Clase::Bin {
                    op,
                    a: Box::new(a),
                    b: Box::new(b),
                },
                d,
                h,
            )?;
        }
        Ok(a)
    }

    fn suma(&mut self) -> R<Sintaxis> {
        self.binarios(&["+", "-", "&"], Self::prod)
    }

    fn prod(&mut self) -> R<Sintaxis> {
        self.binarios(&["*", "/", "%"], Self::unario)
    }

    fn unario(&mut self) -> R<Sintaxis> {
        if Self::es_op(self.actual(), &["-"]) {
            let p = self.actual().clone();
            let d = p.desde;
            let a = self.operando(&p, Self::unario)?;
            let h = a.hasta;
            return self.nodo(
                Clase::Un {
                    op: "-",
                    a: Box::new(a),
                },
                d,
                h,
            );
        }
        self.potencia()
    }

    fn potencia(&mut self) -> R<Sintaxis> {
        let a = self.primario()?;
        if Self::es_op(self.actual(), &["^"]) {
            let p = self.actual().clone();
            let b = self.operando(&p, Self::unario)?;
            let (d, h) = (a.desde, b.hasta);
            return self.nodo(
                Clase::Bin {
                    op: "^".into(),
                    a: Box::new(a),
                    b: Box::new(b),
                },
                d,
                h,
            );
        }
        Ok(a)
    }

    fn primario(&mut self) -> R<Sintaxis> {
        let p = self.actual().clone();
        match p.tipo {
            TipoPieza::Numero => {
                self.i += 1;
                let v = p.numero.clone().unwrap_or_else(Big::cero);
                self.nodo(Clase::Num(v), p.desde, p.hasta)
            }
            TipoPieza::Texto => {
                self.i += 1;
                self.nodo(Clase::Txt(p.valor.clone()), p.desde, p.hasta)
            }
            TipoPieza::Nombre => {
                self.i += 1;
                self.nodo(Clase::Prop(p.valor.clone()), p.desde, p.hasta)
            }
            TipoPieza::Abre => {
                self.i += 1;
                self.entrar(&p)?;
                let e = self.expr()?;
                if self.actual().tipo != TipoPieza::Cierra {
                    return Err(self.falta_cerrar(&p));
                }
                let fin = self.actual().hasta;
                self.i += 1;
                self.nivel -= 1;
                self.nodo(Clase::Parentesis(Box::new(e)), p.desde, fin)
            }
            TipoPieza::Palabra => self.palabra(&p),
            _ => Err(self.no_se_esperaba(&p)),
        }
    }

    /// Lo que va detras de `!`, `-` o `^`. Cada uno acaba siendo un nodo, asi
    /// que con los que esperan ya se sabe si la formula pasa de
    /// [`MAX_NODOS`]: se corta sin seguir bajando, y todo lo que cabe en
    /// Android sigue cabiendo.
    fn operando(&mut self, op: &Pieza, leer: fn(&mut Self) -> R<Sintaxis>) -> R<Sintaxis> {
        self.i += 1;
        self.pendientes += 1;
        if self.nodos + self.pendientes > MAX_NODOS {
            return Err(self.profunda(op.desde, op.hasta));
        }
        let a = leer(self);
        self.pendientes -= 1;
        a
    }

    fn entrar(&mut self, abre: &Pieza) -> R<()> {
        self.nivel += 1;
        if self.nivel > MAX_NIVELES {
            return Err(self.profunda(abre.desde, abre.hasta));
        }
        Ok(())
    }

    fn falta_cerrar(&self, abre: &Pieza) -> FalloDeCompilacion {
        if self.actual().tipo == TipoPieza::Fin {
            self.sintaxis(
                claves::FALTA_PARENTESIS,
                &[(i64::from(abre.desde) + 1).into()],
                abre.desde,
                abre.hasta,
            )
        } else {
            self.no_se_esperaba(self.actual())
        }
    }

    fn palabra(&mut self, p: &Pieza) -> R<Sintaxis> {
        let llamada = self.siguiente().tipo == TipoPieza::Abre;
        if !llamada {
            self.i += 1;
            return match p.valor.as_str() {
                "verdadero" => self.nodo(Clase::Log(true), p.desde, p.hasta),
                "falso" => self.nodo(Clase::Log(false), p.desde, p.hasta),
                "vacio" => self.nodo(Clase::Vac, p.desde, p.hasta),
                _ => Err(self.sintaxis(
                    claves::IDENTIFICADOR,
                    &[p.crudo.clone().into()],
                    p.desde,
                    p.hasta,
                )),
            };
        }
        self.i += 1; // nombre
        let abre = self.actual().clone();
        self.i += 1; // «(»
        self.entrar(&abre)?;
        let mut args = Vec::new();
        if self.actual().tipo != TipoPieza::Cierra {
            args.push(self.expr()?);
            while self.actual().tipo == TipoPieza::Separador {
                self.i += 1;
                args.push(self.expr()?);
            }
        }
        if self.actual().tipo != TipoPieza::Cierra {
            return Err(self.falta_cerrar(&abre));
        }
        let fin = self.actual().hasta;
        self.i += 1;
        self.nivel -= 1;
        if p.valor == "prop" {
            return match args.as_slice() {
                [
                    Sintaxis {
                        clase: Clase::Txt(v),
                        ..
                    },
                ] => {
                    let v = v.clone();
                    self.nodo(Clase::Prop(v), p.desde, fin)
                }
                _ => Err(FalloDeCompilacion {
                    codigo: "E-PROP",
                    mensaje: self.textos.texto(claves::PROP_COMILLAS, &[]),
                    desde: p.desde,
                    hasta: fin,
                }),
            };
        }
        self.nodo(
            Clase::Llamada {
                nombre: p.valor.clone(),
                escrito: p.crudo.clone(),
                args,
                desde_nombre: p.desde,
                hasta_nombre: p.hasta,
            },
            p.desde,
            fin,
        )
    }
}
