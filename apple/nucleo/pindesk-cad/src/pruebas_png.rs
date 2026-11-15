//! **Ver el plano sin abrir ventanas** (solo pruebas): pinta un [`Modelo`]
//! a PNG con un rasterizador sencillo en la CPU (rayas de un pixel,
//! triangulos, arcos troceados, letras; los sombreados con patron, solo su
//! contorno en tenue). No es el pintor de la tarjeta, pero dibuja lo mismo
//! que le llega, que es lo que se quiere comprobar al leer un plano.
//!
//! `PINDESK_CAD_PLANO=<dwg> PINDESK_CAD_VISTA="x,y,ancho" PINDESK_CAD_PNG=<png>
//! cargo test -p pindesk-cad --lib pintar_vista -- --ignored`

use crate::modelo::{CORTE, GLIFO_DE_RAYAS, Modelo};

pub struct Lienzo {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
    /// Esquina de abajo a la izquierda (plano, relativo al origen) y
    /// unidades por pixel.
    x0: f64,
    y0: f64,
    upp: f64,
}

fn rgb(c: u32) -> [u8; 3] {
    if c >> 24 == 0 {
        return [0, 0, 0]; // el color 7 en fondo claro
    }
    [
        (c & 0xff) as u8,
        (c >> 8 & 0xff) as u8,
        (c >> 16 & 0xff) as u8,
    ]
}

impl Lienzo {
    /// `centro` y `ancho` en coordenadas del plano (absolutas).
    pub fn nuevo(m: &Modelo, centro: [f64; 2], ancho: f64, w: usize, h: usize) -> Lienzo {
        Lienzo::con_origen(m.origen, centro, ancho, w, h)
    }

    /// Como [`Lienzo::nuevo`], para lo que va respecto a `origen`.
    pub fn con_origen(
        origen: [f64; 2],
        centro: [f64; 2],
        ancho: f64,
        w: usize,
        h: usize,
    ) -> Lienzo {
        let upp = ancho / w as f64;
        Lienzo {
            w,
            h,
            px: vec![[255, 255, 255, 255]; w * h],
            x0: centro[0] - origen[0] - ancho / 2.0,
            y0: centro[1] - origen[1] - upp * h as f64 / 2.0,
            upp,
        }
    }

    /// **El teselado de `lector-cad`** (polilineas y rellenos en el mundo;
    /// sin letras, que la libreria solo coloca). Para comparar con lo que
    /// pinta el visor y para ver los niveles de detalle. Pinta lo que se
    /// veria con `detalle` (quieto o moviendose) a esta escala.
    pub fn pintar_teselado(
        &mut self,
        t: &lector_cad::teselar::Teselado,
        detalle: &lector_cad::teselar::Detalle,
    ) {
        use lector_cad::teselar::COLOR_7;
        let color = |c: u32| {
            if c & COLOR_7 != 0 {
                crate::convertir::COLOR_7
            } else {
                crate::convertir::de_rgb(c)
            }
        };
        let vista = lector_cad::Caja {
            min: [self.x0, self.y0],
            max: [
                self.x0 + self.upp * self.w as f64,
                self.y0 + self.upp * self.h as f64,
            ],
        };
        let px_por_unidad = 1.0 / self.upp;
        let f = |p: &[f64; 2]| [p[0] as f32, p[1] as f32];
        // Los rellenos de un mismo grupo van juntos (par-impar: los huecos).
        type Anillos = Vec<Vec<[f64; 2]>>;
        let mut grupos: std::collections::BTreeMap<u32, (u32, Anillos)> = Default::default();
        for tr in t.visibles(&vista, px_por_unidad, detalle) {
            let e = t.estilo_de(tr);
            if e.relleno {
                let g = grupos.entry(tr.grupo).or_insert((e.color, Vec::new()));
                g.1.push(t.puntos_de(tr).to_vec());
            }
        }
        for (c, anillos) in grupos.values() {
            let (p, i) = crate::relleno::rellenar(anillos);
            for k in i.chunks_exact(3) {
                let (a, b, cc) = (p[k[0] as usize], p[k[1] as usize], p[k[2] as usize]);
                self.triangulo(f(&a), f(&b), f(&cc), color(*c), 1.0);
                self.triangulo(f(&a), f(&cc), f(&b), color(*c), 1.0);
            }
        }
        for tr in t.visibles(&vista, px_por_unidad, detalle) {
            let (e, puntos) = (t.estilo_de(tr), t.puntos_de(tr));
            if e.relleno {
                continue;
            }
            for w in puntos.windows(2) {
                self.raya(f(&w[0]), f(&w[1]), color(e.color));
            }
            if tr.cerrado
                && let (Some(a), Some(b)) = (puntos.last(), puntos.first())
            {
                self.raya(f(a), f(b), color(e.color));
            }
        }
    }

    /// Cuantos pixeles tienen algo (no son el blanco del fondo).
    pub fn con_tinta(&self) -> usize {
        self.px.iter().filter(|p| p[..3] != [255, 255, 255]).count()
    }

    /// De los pixeles con algo en `self`, cuantos tienen algo en `otro` a
    /// `radio` pixeles o menos (0 a 1).
    pub fn cubierto_por(&self, otro: &Lienzo, radio: i64) -> f64 {
        let tinta = |l: &Lienzo, x: i64, y: i64| {
            x >= 0
                && y >= 0
                && (x as usize) < l.w
                && (y as usize) < l.h
                && l.px[y as usize * l.w + x as usize][..3] != [255, 255, 255]
        };
        let (mut n, mut si) = (0usize, 0usize);
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                if !tinta(self, x, y) {
                    continue;
                }
                n += 1;
                let cerca = (-radio..=radio)
                    .any(|dy| (-radio..=radio).any(|dx| tinta(otro, x + dx, y + dy)));
                if cerca {
                    si += 1;
                }
            }
        }
        if n == 0 { 1.0 } else { si as f64 / n as f64 }
    }

    pub fn a_pixel(&self, p: [f32; 2]) -> [f64; 2] {
        [
            (p[0] as f64 - self.x0) / self.upp,
            self.h as f64 - (p[1] as f64 - self.y0) / self.upp,
        ]
    }

    pub fn mezclar(&mut self, x: i64, y: i64, c: [u8; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        for k in 0..3 {
            p[k] = (p[k] as f32 * (1.0 - a) + c[k] as f32 * a) as u8;
        }
    }

    pub fn raya(&mut self, a: [f32; 2], b: [f32; 2], c: u32) {
        let (p, q) = (self.a_pixel(a), self.a_pixel(b));
        let n = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()).ceil() as usize).clamp(1, 20_000);
        let col = rgb(c);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            self.mezclar(
                (p[0] + (q[0] - p[0]) * t) as i64,
                (p[1] + (q[1] - p[1]) * t) as i64,
                col,
                1.0,
            );
        }
    }

    pub fn triangulo(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], color: u32, alfa: f32) {
        let (p, q, r) = (self.a_pixel(a), self.a_pixel(b), self.a_pixel(c));
        let x0 = p[0].min(q[0]).min(r[0]).floor().max(0.0) as i64;
        let x1 = p[0].max(q[0]).max(r[0]).ceil().min(self.w as f64) as i64;
        let y0 = p[1].min(q[1]).min(r[1]).floor().max(0.0) as i64;
        let y1 = p[1].max(q[1]).max(r[1]).ceil().min(self.h as f64) as i64;
        let area = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        if area.abs() < 1e-12 {
            return;
        }
        let col = rgb(color);
        for y in y0..y1 {
            for x in x0..x1 {
                let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
                let e = |u: [f64; 2], v: [f64; 2]| {
                    ((v[0] - u[0]) * (sy - u[1]) - (v[1] - u[1]) * (sx - u[0])) / area
                };
                if e(p, q) >= 0.0 && e(q, r) >= 0.0 && e(r, p) >= 0.0 {
                    self.mezclar(x, y, col, alfa);
                }
            }
        }
    }

    /// Todo el modelo.
    pub fn pintar(&mut self, m: &Modelo) {
        let v = |i: u32| [m.vertices[i as usize].x, m.vertices[i as usize].y];
        // Para mirar solo las letras (en negro): PINDESK_CAD_SOLO_LETRAS=1.
        let solo_letras = std::env::var("PINDESK_CAD_SOLO_LETRAS").is_ok();
        if !solo_letras {
            for t in m.triangulos_trama.chunks_exact(3) {
                let p: Vec<_> = t.iter().map(|&i| m.vertices_trama[i as usize]).collect();
                self.triangulo(
                    [p[0].x, p[0].y],
                    [p[1].x, p[1].y],
                    [p[2].x, p[2].y],
                    p[0].color,
                    0.25,
                );
            }
            for t in m.triangulos.chunks_exact(3) {
                self.triangulo(
                    v(t[0]),
                    v(t[1]),
                    v(t[2]),
                    m.vertices[t[0] as usize].color,
                    1.0,
                );
            }
            for a in &m.arcos {
                let n = 96;
                for k in 0..n {
                    let t0 = a.inicio + a.barrido * k as f32 / n as f32;
                    let t1 = a.inicio + a.barrido * (k + 1) as f32 / n as f32;
                    let p = [
                        a.centro[0] + a.radio * t0.cos(),
                        a.centro[1] + a.radio * t0.sin(),
                    ];
                    let q = [
                        a.centro[0] + a.radio * t1.cos(),
                        a.centro[1] + a.radio * t1.sin(),
                    ];
                    self.raya(p, q, a.color);
                }
            }
            for w in m.lineas.windows(2) {
                if w[0] != CORTE && w[1] != CORTE {
                    self.raya(v(w[0]), v(w[1]), m.vertices[w[0] as usize].color);
                }
            }
        }
        for l in &m.letras {
            let color = if solo_letras { 0xff00_0000 } else { l.color };
            let [desde, cuantos] = m.glifos[l.glifo as usize];
            let rayas = cuantos & GLIFO_DE_RAYAS != 0;
            let n = (cuantos & !GLIFO_DE_RAYAS) as usize;
            let em = &m.malla_letras[desde as usize..desde as usize + n];
            let a_plano = |e: [f32; 2]| {
                [
                    l.pos[0] + l.m[0] * e[0] + l.m[1] * e[1],
                    l.pos[1] + l.m[2] * e[0] + l.m[3] * e[1],
                ]
            };
            if rayas {
                for s in em.chunks_exact(2) {
                    self.raya(a_plano(s[0]), a_plano(s[1]), color);
                }
            } else {
                for t in em.chunks_exact(3) {
                    // Las letras pueden venir en cualquier sentido de giro.
                    let (a, b, c) = (a_plano(t[0]), a_plano(t[1]), a_plano(t[2]));
                    self.triangulo(a, b, c, color, 1.0);
                    self.triangulo(a, c, b, color, 1.0);
                }
            }
        }
    }

    #[cfg(any(test, feature = "pintar-png"))]
    pub fn guardar(&self, ruta: &str) {
        let f = std::fs::File::create(ruta).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(self.px.as_flattened()).unwrap();
    }
}

/// Pinta un modelo a PNG (para las pruebas de cada arreglo).
#[cfg(any(test, feature = "pintar-png"))]
pub fn pintar_a_png(m: &Modelo, centro: [f64; 2], ancho: f64, ruta: &str) {
    let mut l = Lienzo::nuevo(m, centro, ancho, 1000, 750);
    l.pintar(m);
    l.guardar(ruta);
}

#[test]
#[ignore = "pinta PINDESK_CAD_PLANO en PINDESK_CAD_VISTA a PINDESK_CAD_PNG"]
fn pintar_vista() {
    let plano = std::env::var("PINDESK_CAD_PLANO").unwrap();
    let (m, _) = crate::convertir::convertir_fichero(std::path::Path::new(&plano)).unwrap();
    println!("origen {:?} caja {:?}", m.origen, m.caja);
    for (i, vista) in std::env::var("PINDESK_CAD_VISTA")
        .unwrap()
        .split(';')
        .enumerate()
    {
        let n: Vec<f64> = vista
            .split(',')
            .filter_map(|t| t.trim().parse().ok())
            .collect();
        let (centro, ancho) = if n.len() == 3 {
            ([n[0], n[1]], n[2])
        } else {
            let c = m.caja_util();
            (
                [
                    m.origen[0] + (c[0] + c[2]) as f64 / 2.0,
                    m.origen[1] + (c[1] + c[3]) as f64 / 2.0,
                ],
                (c[2] - c[0]).max(c[3] - c[1]) as f64,
            )
        };
        let ruta = std::env::var("PINDESK_CAD_PNG")
            .unwrap()
            .replace("{}", &i.to_string());
        pintar_a_png(&m, centro, ancho, &ruta);
        println!("{ruta}: centro {centro:?} ancho {ancho}");
    }
}

/// Vuelca las entidades del espacio modelo con algun punto en la caja
/// `PINDESK_CAD_CAJA="x0,y0,x1,y1"` (para investigar un fallo de dibujo).
#[test]
#[ignore = "vuelca las entidades de PINDESK_CAD_PLANO en PINDESK_CAD_CAJA"]
fn volcar_zona() {
    use lector_cad::{Borde, Forma};
    let plano = std::env::var("PINDESK_CAD_PLANO").unwrap();
    let c: Vec<f64> = std::env::var("PINDESK_CAD_CAJA")
        .unwrap()
        .split(',')
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    let dentro = |x: f64, y: f64| x >= c[0] && x <= c[2] && y >= c[1] && y <= c[3];
    let doc = crate::leer::leer(std::path::Path::new(&plano)).unwrap();
    let largo = std::env::var("PINDESK_CAD_LARGO").map_or(600, |v| v.parse().unwrap_or(600));
    for e in doc.modelo() {
        let pts: Vec<(f64, f64)> = match &e.forma {
            Forma::Linea { a, b } => vec![(a[0], a[1]), (b[0], b[1])],
            Forma::Polilinea { vertices, .. } => {
                vertices.iter().map(|v| (v.p[0], v.p[1])).collect()
            }
            Forma::Solido(s) => vec![
                (s.esquinas[0][0], s.esquinas[0][1]),
                (s.esquinas[3][0], s.esquinas[3][1]),
            ],
            Forma::Insercion(i) => vec![(i.pos[0], i.pos[1])],
            Forma::Texto(t) => vec![(t.pos[0], t.pos[1])],
            Forma::TextoM(t) => vec![(t.pos[0], t.pos[1])],
            Forma::Sombreado(h) => h
                .contornos
                .iter()
                .flat_map(|p| p.bordes.iter())
                .filter_map(|b| match b {
                    Borde::Linea { a, .. } => Some((a[0], a[1])),
                    Borde::Polilinea { vertices, .. } => vertices.first().map(|v| (v[0], v[1])),
                    _ => None,
                })
                .collect(),
            Forma::Circulo { centro, .. } | Forma::Arco { centro, .. } => {
                vec![(centro[0], centro[1])]
            }
            _ => vec![],
        };
        if pts.iter().any(|p| dentro(p.0, p.1)) {
            let mut s = format!("{e:?}");
            s.truncate(largo);
            println!("{} {} :: {s}\n", e.tipo(), doc.capa_de(e).nombre);
        }
    }
}

/// Donde dejar los PNG de las pruebas: `PINDESK_CAD_PNG_CARPETA` (para
/// mirarlos) o la carpeta temporal.
#[cfg(test)]
fn carpeta_png() -> std::path::PathBuf {
    let d = std::env::var_os("PINDESK_CAD_PNG_CARPETA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("pindesk-cad-png"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// **El teselado de `lector-cad` dibuja lo mismo que el visor**: la planta
/// de muestra pintada de las dos maneras (sin letras: la libreria no las
/// dibuja), y lo que pinta la libreria cae donde pinta el visor. Y sus
/// niveles de detalle: mientras se mueve se pinta menos, quieto lo mismo.
#[test]
fn el_teselado_de_la_libreria_dibuja_lo_mismo_que_el_visor() {
    use lector_cad::teselar::{Detalle, Niveles, OpcionesTeselado, teselar};
    let ruta = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("muestras")
        .join("planta-2000.dxf");
    let d = crate::leer::leer(&ruta).unwrap();
    let (m, _) = crate::convertir::Convertidor::nuevo(&d).convertir();
    let (centro, ancho) = ([3000.0, 1800.0], 7200.0);
    let carpeta = carpeta_png();
    let mut visor = Lienzo::nuevo(&m, centro, ancho, 1000, 750);
    {
        // Sin las letras, para comparar con la libreria.
        let mut sin_letras = m.clone();
        sin_letras.letras.clear();
        visor.pintar(&sin_letras);
    }
    visor.guardar(carpeta.join("planta-visor.png").to_str().unwrap());

    let fino = teselar(&d, &OpcionesTeselado::default());
    assert!(fino.sin_dibujar.is_empty(), "{:?}", fino.sin_dibujar);
    let mut libreria = Lienzo::con_origen([0.0, 0.0], centro, ancho, 1000, 750);
    libreria.pintar_teselado(&fino, &Detalle::QUIETO);
    libreria.guardar(carpeta.join("planta-teselado.png").to_str().unwrap());

    let (a, b) = (visor.con_tinta(), libreria.con_tinta());
    assert!(a > 5_000 && b > 5_000, "{a} {b}");
    // Lo de la libreria cae donde pinta el visor (con dos pixeles de margen:
    // las curvas se trocean distinto). Al reves no se compara: el visor
    // rellena la trama en tenue y la libreria raya sus lineas.
    let cubierto = libreria.cubierto_por(&visor, 2);
    assert!(
        cubierto > 0.97,
        "solo {cubierto:.3} de la libreria cae en el visor"
    );

    // Los niveles de detalle: mas ligeros, la misma caja.
    let niveles = Niveles::nuevo(fino.clone(), 4);
    assert_eq!(niveles.niveles.len(), 4);
    let px_por_unidad = 1000.0 / ancho;
    let quieto = niveles.para(px_por_unidad, false);
    let moviendo = niveles.para(px_por_unidad, true);
    assert!(moviendo.puntos() <= quieto.puntos());
    assert_eq!(quieto.caja, fino.caja);
    let mut mov = Lienzo::con_origen([0.0, 0.0], centro, ancho, 1000, 750);
    mov.pintar_teselado(moviendo, &Detalle::de(true, 3));
    mov.guardar(carpeta.join("planta-moviendo.png").to_str().unwrap());
    // Moviendose se pinta menos, pero lo que se pinta es lo de quieto.
    let (q, mv) = (libreria.con_tinta(), mov.con_tinta());
    assert!(mv <= q, "{mv} {q}");
    assert!(mov.cubierto_por(&libreria, 2) > 0.97);
    // Y lo grande (los muros, la cota) sigue: mas de la mitad de la tinta.
    assert!(mv * 2 > q, "{mv} {q}");
}
