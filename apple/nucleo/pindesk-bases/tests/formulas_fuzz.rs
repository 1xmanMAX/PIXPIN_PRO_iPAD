//! **Fuzz** (§13.2 PT4; `FuzzFormulasTest.kt`, Android de139b00): 10.000
//! formulas aleatorias (con la gramatica, mutando los casos compartidos y con
//! caracteres cualesquiera) se compilan y se evaluan en todas las filas sin
//! ningun panico y sin ningun E-INTERNO; los errores llevan mensaje y una
//! posicion dentro de la fuente. Semilla fija (20261213); el azar no es el de
//! Kotlin, asi que las formulas no son las mismas que en Android.
//! `FUZZ_SEMILLA` y `FUZZ_CUANTAS` cambian la semilla y el numero.

mod comun;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use pindesk_bases::formulas::{MotorDeFormulas, TextosFormulasEs, nombres_de_funciones};
use pindesk_bases::repositorio::Azar;
use pindesk_bases::servicios::Dato;

use comun::*;

struct R(Azar);

impl R {
    /// [0, n)
    fn n(&mut self, n: usize) -> usize {
        self.0.siguiente(n)
    }

    /// [a, b)
    fn entre(&mut self, a: i64, b: i64) -> i64 {
        a + self.n((b - a) as usize) as i64
    }

    fn de<'a, T: ?Sized>(&mut self, l: &[&'a T]) -> &'a T {
        l[self.n(l.len())]
    }

    fn letra(&mut self, s: &str) -> char {
        let c: Vec<char> = s.chars().collect();
        c[self.n(c.len())]
    }
}

struct Fuzz {
    r: R,
    funciones: Vec<&'static str>,
    props: Vec<String>,
}

impl Fuzz {
    fn hoja(&mut self) -> String {
        match self.r.n(9) {
            0 => self.r.entre(-5, 1000).to_string(),
            1 => format!("{},{}", self.r.n(100), self.r.n(100)),
            2 => format!("{}.{}", self.r.n(100), self.r.n(100)),
            3 => format!(
                "\"{}\"",
                self.r.de(&["", "a", "Hecho", "3", "ñandú", "x\\\"y", "  "])
            ),
            4 => self
                .r
                .de(&["verdadero", "falso", "vacio", "VERDADERO"])
                .to_string(),
            5 | 6 => {
                let i = self.r.n(self.props.len());
                format!("[{}]", self.props[i])
            }
            7 => {
                let i = self.r.n(self.props.len());
                format!("prop(\"{}\")", self.props[i])
            }
            _ => self.r.de(&["hoy()", "ahora()", "pi()"]).to_string(),
        }
    }

    fn expr(&mut self, n: i32) -> String {
        if n <= 0 || self.r.n(4) == 0 {
            return self.hoja();
        }
        match self.r.n(6) {
            0 | 1 => {
                let f = self.funciones[self.r.n(self.funciones.len())];
                let k = self.r.n(5);
                let sep = self.r.de(&["; ", ";", ", "]);
                let args: Vec<String> = (0..k).map(|_| self.expr(n - 1)).collect();
                format!("{f}({})", args.join(sep))
            }
            2 => {
                let a = self.expr(n - 1);
                let op = self.r.de(&[
                    "+", "-", "*", "/", "%", "^", "&", "=", "≠", "!=", "<", "<=", ">", ">=", "y",
                    "o", "&&", "||", "×", "÷",
                ]);
                let b = self.expr(n - 1);
                format!("{a} {op} {b}")
            }
            3 => format!("({})", self.expr(n - 1)),
            4 => {
                let op = self.r.de(&["-", "no ", "!"]);
                format!("{op}{}", self.expr(n - 1))
            }
            _ => self.hoja(),
        }
    }

    fn mutar(&mut self, s: &str) -> String {
        let mut sb: Vec<u16> = s.encode_utf16().collect();
        for _ in 0..self.r.entre(1, 4) {
            if sb.is_empty() {
                let c = self.r.de(&["(", "[", "\"", "1"]);
                sb.extend(c.encode_utf16());
                continue;
            }
            let i = self.r.n(sb.len());
            match self.r.n(3) {
                0 => {
                    sb.remove(i);
                }
                1 => {
                    let c = self.r.letra("()[]\";,.+-*/^&=<>!#@\\  aé9_");
                    sb.insert(i, c as u16);
                }
                _ => sb[i] = self.r.letra("()[]\";,.+-*/^&=<>!0123xyz") as u16,
            }
        }
        String::from_utf16_lossy(&sb)
    }

    fn basura(&mut self) -> String {
        let mut s = String::new();
        for _ in 0..self.r.n(40) {
            if self.r.n(5) == 0 {
                s.push(char::from_u32(self.r.entre(0x20, 0x2FFF) as u32).unwrap_or('?'));
            } else {
                s.push(self.r.letra("()[];,.\"+-*/^&=<>!0123456789abcxyz "));
            }
        }
        s
    }
}

#[test]
fn diez_mil_formulas_aleatorias_sin_panicos() {
    let juego = cargar();
    let semilla = std::env::var("FUZZ_SEMILLA")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20_261_213);
    let cuantas: usize = std::env::var("FUZZ_CUANTAS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let mut props: Vec<String> = Vec::new();
    for c in &juego.colecciones {
        for p in c.base.propiedades.iter() {
            if !props.contains(&p.nombre) {
                props.push(p.nombre.clone());
            }
        }
    }
    let mut funciones = nombres_de_funciones();
    funciones.push("id_prop");
    let semillas: Vec<String> = juego.casos.iter().map(|c| texto(c, "f").unwrap()).collect();
    let mut z = Fuzz {
        r: R(Azar::new(semilla)),
        funciones,
        props,
    };
    let motores = [
        MotorDeFormulas::con_idioma("es-ES", Arc::new(TextosFormulasEs)),
        MotorDeFormulas::con_idioma("en-US", Arc::new(TextosFormulasEs)),
    ];
    let resolver = juego.resolver();
    let ctx = juego.contexto();
    let mut problemas = Vec::new();
    let (mut compilan, mut evaluadas) = (0, 0);
    // Los panicos se cuentan como problema; que no ensucien la salida.
    let gancho = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for n in 0..cuantas {
        let f = match n % 4 {
            0 | 1 => {
                let k = z.r.entre(1, 6) as i32;
                z.expr(k)
            }
            2 => {
                let i = z.r.n(semillas.len());
                z.mutar(&semillas[i].clone())
            }
            _ => z.basura(),
        };
        let largo = f.encode_utf16().count() as i32;
        let m = &motores[n % 2];
        let col = &juego.colecciones[if z.r.n(4) == 0 { 1 } else { 0 }];
        let r = catch_unwind(AssertUnwindSafe(|| {
            let mut problemas = Vec::new();
            let mut ev = 0;
            let c = m.compilar(&f, &col.esquema, &resolver);
            for e in &c.errores {
                if e.mensaje.trim().is_empty()
                    || e.desde < 0
                    || e.hasta < e.desde
                    || e.hasta > largo
                {
                    problemas.push(format!("posicion o mensaje mal: «{f}» → {e:?}"));
                }
            }
            if c.errores.is_empty() {
                for fila in col.filas.filas() {
                    let v = m.evaluar(&c, fila, &ctx);
                    ev += 1;
                    if let Dato::Error(e) = &v.dato {
                        if e.codigo == "E-INTERNO" {
                            problemas.push(format!("E-INTERNO: «{f}»"));
                        }
                        if e.mensaje.trim().is_empty() || e.hasta > largo {
                            problemas.push(format!("error de evaluacion mal: «{f}» → {e:?}"));
                        }
                    }
                }
            }
            (c.errores.is_empty(), ev, problemas)
        }));
        match r {
            Ok((ok, ev, p)) => {
                compilan += usize::from(ok);
                evaluadas += ev;
                problemas.extend(p);
            }
            Err(_) => problemas.push(format!("panico con «{f}»")),
        }
    }
    std::panic::set_hook(gancho);
    assert!(
        problemas.is_empty(),
        "{} problemas:\n{}",
        problemas.len(),
        problemas
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    // Que el fuzz no sea solo basura: una parte compila y se evalua.
    assert!(compilan > cuantas / 10, "solo compilan {compilan}");
    println!("Fuzz: {cuantas} formulas, {compilan} compilan, {evaluadas} evaluaciones");
}
