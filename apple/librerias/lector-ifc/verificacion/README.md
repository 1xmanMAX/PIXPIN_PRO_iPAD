# Verificación de lector-ifc

Medido el 9-nov-2026 en Linux x86_64, 4 núcleos, `--release`. Los archivos de prueba **no están en el
repositorio** (son de terceros): se bajan a una carpeta de trabajo y se usan desde allí.

## El corpus

| Origen | Archivos | Qué tiene |
|---|---|---|
| buildingSMART, `Sample-Test-Files` (github.com/buildingSMART) | 35 | la misma escena (arquitectura, estructura, instalaciones, puente, carretera, vía, paisaje) en IFC2x3, IFC4 e IFC 4.3, y ejemplos de la vista de referencia (teselados, colores por cara) |
| IfcOpenShell, `files` (github.com/IfcOpenShell) | 269 | casos que rompieron otros lectores: «segfault», «infinite loop», «wrong geometry», b-reps avanzados, armaduras, perfiles raros, mapeados anidados |
| `IfcSampleFiles` (github.com/youshengCode) | 18 | modelos reales de Revit (Duplex de arquitectura, MEP, fontanería…; arquitectura, MEP y estructura de Revit IFC4; el castillo de 49 MB) |

En total 322 archivos, 184 MB el más realista y 36 MB el más grande de los hostiles.

## Cómo se compara con ifc-lite

ifc-lite (la librería que usa hoy `crates/pindesk-bim`, MPL-2.0) se usó **solo como caja negra**: un programa
aparte, fuera del repositorio, la llama por su API pública (la misma función que `pindesk-bim`,
`process_geometry_filtered_with_quality_and_ids`) en un proceso por archivo y vuelca, por elemento, su tipo, sus
triángulos, su caja en el mundo y su superficie; las plantas salen del `niveles.rs` de `pindesk-bim`. No se miró
su código.

El JSON de ese oráculo (`{"archivos": [{"archivo", "ms", "elementos": [{"id", "tipo", "tris", "caja", "area"}],
"niveles", "nivel_de"}]}`) se compara con lo nuestro:

```sh
lifc-dump --comparar oraculo.json [archivo.ifc...]      # LIFC_TODOS=1 para ver todos los archivos
lifc-dump archivo.ifc --normalizado [--sitio]           # lo nuestro en el mismo formato
lifc-dump --tiempos [--hilos N] [--repeticiones N] carpeta   # LIFC_RETENER=1 guarda todas las mallas
```

- **Elementos**: los que tienen triángulos en uno, en el otro o en los dos (los `IfcOpeningElement` no cuentan: aquí
  se restan y no se entregan).
- **Cajas**: iguales si ninguna cara se separa más de 1 cm o del 1 % de la diagonal. ifc-lite da las coordenadas
  del mundo en unos archivos y relativas al sitio en otros (en 42 de 319): se compara en el marco que coincide
  (`Opciones::relativo_al_sitio`).
- **Superficie** de cada elemento (no depende del marco): igual si difiere menos del 5 %.
- **Triángulos**: «parecidos» si están entre 0,67x y 1,5x (cada lector tesela los círculos a su manera).
- **Plantas**: id, nombre y cota; y la planta de cada elemento.

## Resultados

Todo el corpus (319 archivos que ifc-lite lee; uno no es un IFC):

| Medida | Coincidencia |
|---|---|
| Elementos con geometría | **99,4 %** (25 348 comunes; 5 solo en ifc-lite, 144 solo nuestros) |
| Conteo por tipo | 99,4 % |
| Cajas | **99,8 %** |
| Superficie de cada elemento | **99,6 %** |
| Triángulos parecidos | 80,5 % (5,58 M nuestros, 6,28 M de ifc-lite) |
| Plantas (id, nombre, cota) | 97,7 % |
| Planta de cada elemento | 100 % |

Los 18 modelos de Revit y de ejemplo (17 951 elementos): **100 % de los elementos y 17 950 de 17 951 cajas**.

Lo que no coincide:

- **144 elementos solo nuestros**: todos en 13 archivos donde ifc-lite no saca nada (`acad2010_objects`,
  `nested_mapped_item`, perfiles elípticos y trapezoidales, armaduras con empalmes…).
- **5 solo de ifc-lite**: 3 `IfcStructuralCurveMember` (miembros del modelo de cálculo, que se representan como un
  eje), una viga y una pieza de un caso «wrong geometry».
- **Plantas**: las 3 del Duplex eléctrico, que está en pies: el oráculo (`niveles.rs`) las da en pies tratados como
  metros (10,17 en vez de 3,10). El error es de `niveles.rs`, no nuestro (ver `docs/integracion.md`).
- **Cajas**: los peores son casos de IfcOpenShell «wrong geometry» y armaduras con `StartParam/EndParam` sobre una
  curva compuesta, que no se aplican (ver «Qué falta»).
- **Triángulos**: ifc-lite parte más los círculos de las armaduras y tuberías (Revit STR: 1,6 M frente a 0,73 M con
  las mismas cajas y superficies); los cilindros de los b-reps avanzados salen más partidos aquí.

## Velocidad y memoria

Abrir (índice) + estructura + toda la geometría, con todos los núcleos, la mejor de 3; memoria: el pico del proceso
guardando todas las mallas (`LIFC_RETENER=1`). ifc-lite: solo su llamada de geometría (sin leer el archivo), y el
pico de su proceso.

| Archivo | MB | lector-ifc | ifc-lite | Memoria lector-ifc | Memoria ifc-lite |
|---|---|---|---|---|---|
| SampleCastle (IFC2x3) | 49,3 | **131 ms** (30 + 13 + 88) | 501 ms | **88 MB** | 155 MB |
| Revit MEP (IFC4) | 29,2 | **140 ms** (18 + 17 + 106) | 719 ms | **76 MB** | 192 MB |
| Duplex Plumbing (IFC2x3) | 31,6 | **71 ms** | 377 ms | **71 MB** | 148 MB |
| Revit ARC (IFC4) | 13,7 | **69 ms** | 379 ms | **70 MB** | 136 MB |
| Revit STR (IFC4) | 11,3 | **63 ms** | 291 ms | **68 MB** | 102 MB |
| 706 buildingElementProxy (hostil) | 36,3 | 672 ms | 865 ms | 146 MB | 216 MB |
| 411 walls (hostil) | 2,0 | **51 ms** | 263 s | — | 53 MB |

- El índice va a **1,3–2 GB/s** (en varios hilos en archivos de más de 8 MB).
- En un hilo (Wasm, o `hilos: 1`) la geometría del castillo tarda 184 ms y la de Revit MEP 186 ms.
- En Wasm (node 22, un hilo) Revit ARC entero, de abrir a la última malla, tarda 355 ms.
- Todo el corpus: 5,3 s nuestros frente a 344 s de ifc-lite (casi todo en el archivo 411).
- `cargo bench -p lector-ifc` (edificio sintético de 20 plantas × 400 muros con hueco y ventana mapeada, 11 MB):
  abrir 7,5 ms, estructura 1,1 ms, geometría 133 ms en un hilo y 99 ms en cuatro.

## Robustez

- `tests/mutaciones.rs`: 30 000 variantes rotas de la muestra en una pasada (y 1 500 en cada `cargo test`) sin
  pánico, sin cuelgue y ninguna de más de 15 ms; con la prueba de carpeta, los 304 archivos de buildingSMART e
  IfcOpenShell enteros y 10 variantes de cada uno. La prueba encontró un bucle infinito (un arco recortado con un
  parámetro de 1e300), ya corregido.
- Ningún archivo del corpus hace saltar la red de `catch_unwind` (la prueba lo comprueba).

## Segunda pasada (10-nov-2026): mirando las fotos

Las cajas y las superficies coincidían, pero una caja no dice si una cara mira al revés ni si la malla está
cerrada. Esta vez se dibujó cada modelo (un rasterizador propio, fuera del repositorio, que pinta en magenta las
caras vistas por detrás) y se contó lo que un visor dibujaría como arista con su regla habitual (un lado con un solo
triángulo, o dos caras que doblan más de 30°).

Corpus: 368 archivos (35 de buildingSMART `Sample-Test-Files`, 46 de `IFC4.3.x-sample-models`, 269 de IfcOpenShell
`files` y los 18 de Revit). 350 dan algo que dibujar; 16 no traen ningún producto con cuerpo (bibliotecas de tipos,
alineamientos solos, modelos de cálculo); 2 dan su error, como deben (un `.ifc` que no lo es y un `.ifczip` con un
`.ifcxml` dentro).

| Medida (los 350 archivos con geometría) | Antes | Ahora |
|---|---:|---:|
| Lados sueltos que el visor dibuja como arista | 397 308 | 170 570 |
| Lados con más de dos caras (sólidos repetidos; el visor no los dibuja) | 320 801 | 82 718 |
| Huecos restados / sin restar | 916 / 237 | 1 147 / 3 |
| Triángulos entregados | 5,62 M | 5,60 M |
| Pares de triángulos vecinos mal orientados | — | 12 558 de 7,96 M |
| Tiempo de todo el corpus (un proceso por archivo, con la foto) | 11,9 s | 12,3 s |

- **Los lados sueltos** venían de Revit: triangula cada cara por su cuenta (un arco partido en tres a un lado y en
  dos al otro) y escribe sólidos repetidos. `geom/coser.rs` lo arregla sin mover vértices de sitio (solo los junta
  a menos de una diezmillonésima de la malla). Revit MEP: 51 142 → 5 680; el Duplex de arquitectura: 2 771 → 123;
  Revit STR: 1 686 → 0; el Duplex MEP: 162 078 lados con más de dos caras → 3 278. Lo que queda son bordes de verdad
  (árboles hechos de láminas, piezas abiertas) y mallas rotas de los casos de IfcOpenShell.
- **Caras al revés**: los `IfcFaceBasedSurfaceModel` no se orientaban (la cama del Duplex salía con la tapa mirando
  abajo; los grifos, con las manillas del revés).
- **Huecos**: restarlos de a uno rehacía el árbol con los trozos del anterior. Un muro con 52 huecos
  (`617--wall--missing-subtractions`): 11 783 triángulos con 18 huecos sin restar → 1 952 y ninguno, de 245 ms a
  5 ms. Los 3 que quedan sin restar son de casos rotos a propósito. En esos casos rotos (huecos que se pisan, muros
  con los marcos dentro) restar más huecos deja también más juntas sin cerrar que antes
  (`793--wall--segfault`: de 4 huecos restados de 46 y 556 lados sueltos, a los 46 y 7 929).
- **Tubos** (`IfcSweptDiskSolid`): con 12 lados cada cara doblaba justo 30°, el ángulo con el que el visor decide
  que hay arista, y el redondeo decidía cara a cara. `reinforcing-assembly.ifc` de buildingSMART: 10 509 aristas
  dibujadas con 12 lados, 1 100 con 16 y con 14; Revit STR: 273 641 con 12, 153 108 con 14. Ahora 14 por defecto
  (un 14 % más de triángulos en los tubos).
- `IfcGridPlacement`: las 25 columnas de `grid-placement.ifc` caen en los cruces de su rejilla (foto).
- IFC 4.3: la escena de buildingSMART (puente, carretera, vía, paisaje, edificio) se dibuja entera. Lo que usa
  alineamientos como geometría (`IfcSectionedSolidHorizontal`, `IfcGradientCurve`, `IfcSegmentedReferenceCurve`:
  3 de los 46 de `IFC4.3.x-sample-models`) sigue sin dibujarse y sale en `sin_soporte`.
- `.ifczip`: el que trae un `.ifc` se lee igual que el `.ifc` suelto (mismos triángulos); el que trae un `.ifcxml`
  da su error.

Tiempos (la mejor de 3, 16 segmentos por vuelta, sin guardar las mallas; máquina compartida de 4 núcleos):

| Archivo | Antes, 1 hilo | Ahora, 1 hilo | Ahora, 4 hilos | Memoria (pico) |
|---|---:|---:|---:|---:|
| SampleCastle (47 MB) | 251 ms | 254 ms | 146 ms | 73 MB |
| Revit MEP (27 MB) | 237 ms | 262 ms | 149 ms | 53 MB |
| Duplex Plumbing (30 MB) | 127 ms | 172 ms | 104 ms | 58 MB |
| Revit STR (10 MB) | 104 ms | 120 ms | 66 ms | 24 MB |
| 706 buildingElementProxy (hostil, 34 MB, 100 000 lados sueltos) | 683 ms | 1 383 ms | 1 344 ms | 133 MB |

Coser cuesta: entre nada y un 35 % en un Revit normal, y el doble en una malla rota de un cuarto de millón de
triángulos. La primera versión costaba el triple (2 140 ms el 706, 226 ms el Duplex Plumbing): contar los lados
ordenando en vez de con un mapa, buscar los vértices por su eje más largo y una dispersión rápida lo bajaron a esto.
El pico de memoria incluye el archivo entero, que se lee sin copiar.

En varios hilos, los que triangulan ya no se adelantan más de una ventana a lo entregado (antes, mientras un
elemento lento no terminaba, todo lo demás esperaba en memoria).

## Qué falta

- `.ifcxml` (y `.ifczip` con un `.ifcxml` dentro).
- `StartParam`/`EndParam` de `IfcSweptDiskSolid` y de los barridos sobre curvas que no son un círculo o una elipse
  (se usa la curva entera): armaduras de Revit con la longitud recortada.
- `IfcAdvancedBrep` con superficies de revolución, de extrusión, offset o B-spline recortadas: se aproximan por el
  contorno (aviso «cara curva aproximada»); los parches B-spline se dibujan enteros, sin recortar.
- `IfcExtrudedAreaSolidTapered` / `IfcRevolvedAreaSolidTapered`: sin el ahusado (como la recta).
- `IfcLinearPlacement` solo con su posición cartesiana; los alineamientos de IFC 4.3 como geometría
  (`IfcSectionedSolidHorizontal`, `IfcGradientCurve`, `IfcSegmentedReferenceCurve`, `IfcCurveSegment`, clotoides) no
  se dibujan; `IfcGridPlacement` con una segunda intersección como dirección usa la del primer eje.
- `IfcOffsetCurve2D/3D`, `IfcPcurve`, `IfcArbitraryOpenProfileDef` en sólidos.
- Texturas (`IfcIndexedTriangleTextureMap`…), capas de presentación con estilo, estilos de curva.
- Los psets predefinidos de IFC4 (`IfcDoorLiningProperties`…) salen con su nombre y sin valores.
- Booleanas (`IfcBooleanResult`): con BSP y tope de tamaño; operandos de más de 20 000 triángulos
  (`max_triangulos_csg`) no se recortan. Los huecos (`IfcRelVoidsElement`) sí se restan en elementos más grandes,
  cortando solo cerca de cada hueco.
- Las normales que trae un `IfcTriangulatedFaceSet` no se usan (se dan las de cada cara plana).
- Teselado adaptativo por tamaño (hoy: segmentos fijos por vuelta, `segmentos_circulo`).
- La integración en Android (la de `crates/pindesk-bim` en Windows está hecha; ver `docs/integracion.md`).
