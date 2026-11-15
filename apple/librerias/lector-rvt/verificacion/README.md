# Verificación contra rvt-rs

rvt-rs (Apache-2.0, la revisión `120e2f9` que usa `crates/pindesk-bim`) es la referencia: lo que lee lector-rvt
tiene que coincidir con lo que lee rvt-rs. Se usa como **caja negra**, por su API pública, en un arnés que vive solo
en el scratch (no en el repo), igual que las muestras y los JSON.

## El oráculo (fuera del repo)

Un binario de Rust con `rvt = { git = "https://github.com/DrunkOnJava/rvt-rs", rev = "120e2f9" }` y `serde_json`, en
su propio espacio de trabajo, que por cada archivo escribe un objeto JSON con estas claves (FNV-1a de 64 bits para
los hashes):

| Clave | De rvt-rs |
|---|---|
| `ruta`, `streams`, `ms` | la ruta, `RevitFile::stream_names()` ordenados, el tiempo |
| `version`, `build`, `guid`, `locale`, `ultima_ruta`, `worksharing`, `compartido`, `usuario`, `central`, `incrementos`, `propiedades` | `basic_file_info()` (y sus `last_save_path`, `worksharing`, `is_workshared`, `username`, `central_model_path`, `document_increments`, `properties`) |
| `atom_titulo`, `atom_id`, `atom_updated`, `atom_omniclass`, `atom_categorias`, `atom_taxonomias` | `part_atom()` (`entry_title`, …) |
| `pi_titulo`, `pi_updated` | `project_information()` |
| `preview_len`, `preview_hash` | `preview_png()` |
| `particiones[]`: `nombre`, `guardado`, `miembros`, `inflado`, `hash` | `partition_stream_names()`, `stream_size()`, `inflated_partition()` |
| `inflado:<flujo>`: `miembros`, `bytes`, `hash` | `compression::inflate_all_chunks_for_stream()` de los 7 `Global/*` y `Formats/Latest` |
| `elem_n`, `elem_ids_hash`, `elem_primero`, `elem_ultimo`, `elem_con_dueno`, `elem_duenos_hash` | `elem_table::parse_records()` (`id_primary`, `owner_id`) |
| `gram_n`, `gram_hash`, `gram_plane` | `schema_classes()`: `etiqueta:nombre:base` por línea, y la etiqueta de `Plane` |
| `niveles[]`: `[id, nombre, cota_pies]` | `partition_level_records::recover_partition_levels()` |

`lrvt-dump normalizado <archivos>` escribe lo mismo con lector-rvt. Con `ORACULO_MODO=nivel1|elementos|niveles` el
oráculo hace solo esa parte (para medir tiempo y memoria) e imprime su `VmHWM`; `LRVT_MEMORIA=1 lrvt-dump …` hace lo
mismo con lector-rvt.

## Uso

```sh
cd librerias/lector-rvt
export CARGO_TARGET_DIR=/ruta/del/scratch/target
oraculo-rvt-rs /scratch/muestras/rfa /scratch/muestras/proy > /scratch/oraculo.json
cargo run --release -p lrvt-dump -- comparar /scratch/oraculo.json [--detalle]
cargo run --release -p lrvt-dump -- tiempos --repeticiones 5 /scratch/muestras/proy
```

`comparar` vuelve a leer los archivos del oráculo con lector-rvt y da la tasa por grupo:

| Grupo | Puntos |
|---|---|
| `lee` | se abre |
| `version` | año y build |
| `identidad` | GUID, idioma, incrementos |
| `worksharing` | la línea, el sí/no, el usuario, la ruta del central |
| `rutas` | la última ruta de guardado |
| `propiedades` | cada línea `Clave: valor` |
| `familia` | título, id, fecha, OmniClass, categorías (solo los términos: rvt-rs deja el esquema en `null`), taxonomías |
| `proyecto` | título y fecha de `ProjectInformation` |
| `miniatura` | largo y hash del PNG |
| `flujos` | la lista de flujos |
| `particiones` | por partición: tamaño guardado, miembros, tamaño y hash descomprimido |
| `globales` | lo mismo para `Global/*` y `Formats/Latest` |
| `elementos` | número, hash de ids, primero, último, con dueño, hash de dueños |
| `esquema` | número de clases, hash de etiqueta/nombre/base, etiqueta de `Plane` |
| `niveles` | cada nivel del oráculo igual (id, nombre, cota); los que sobran restan |

## Resultado (9-nov-2026)

18 archivos: las 12 familias de muestra de Autodesk de 2016 a 2027 (`phi-ag/rvt`), 4 familias de Revit 2020 y los
proyectos `2024_Core_Interior.rvt` (Revit 2024, 34 MB) y `Revit_IFC5_Einhoven.rvt` (Revit 2023) de
`magnetar-io/revit-test-datasets`.

```
grupo              bien    total     tasa
elementos           108      108  100.00%
esquema              54       54  100.00%
familia              96       96  100.00%
flujos               18       18  100.00%
globales            378      378  100.00%
identidad            54       54  100.00%
lee                  18       18  100.00%
miniatura            36       36  100.00%
niveles              15       16   93.75%
particiones         136      136  100.00%
propiedades         324      324  100.00%
proyecto              4        4  100.00%
rutas                18       18  100.00%
version              36       36  100.00%
worksharing          72       72  100.00%
TODO               1367     1368   99.93%
```

La única diferencia: en `Revit_IFC5_Einhoven.rvt` lector-rvt da el nivel `Level 1` (id 1905, 0 ft) y rvt-rs ninguno.
El bloque está, su dueño es un registro `OST_Levels` y la cota se confirma con su copia; rvt-rs lo descarta en su
comprobación de «conjunto de plantas». Sin una exportación de Revit de ese archivo no se puede decidir; parece un
acierto de lector-rvt.

En la primera pasada había 18 diferencias más, corregidas: el último `Clave: valor` (`ClientAppName`, `Author` o
`Model Identity` según la versión) termina en un CRLF de un byte, que se leía como parte del valor. Y 16 en las
categorías, que no eran errores de lector-rvt: rvt-rs no llena su esquema (`std:oc1`, `adsk:revit:grouping`).

## Tiempo y memoria

Proceso por tarea, `--release`, archivos en la caché del disco; tiempo de pared con el arranque del proceso
(mediana) y pico de memoria (`VmHWM`):

| `2024_Core_Interior.rvt` (34 MB) | lector-rvt | rvt-rs |
|---|---|---|
| nivel 1 (versión, propiedades, Atom, miniatura) | 1,7 ms · 2,5 MB | 24,6 ms · 35 MB |
| tabla de elementos | 9,2 ms · 5,8 MB | 30 ms · 39 MB |
| niveles | 833 ms · 131 MB | 810 ms · 256 MB |
| índice de particiones | 492 ms · 35 MB | — |

| `racbasicsamplefamily-2024.rfa` (0,4 MB) | lector-rvt | rvt-rs |
|---|---|---|
| nivel 1 | 1,8 ms · 2,5 MB | 2,1 ms · 3,0 MB |
| tabla de elementos | 2,4 ms · 2,7 MB | 2,8 ms · 3,4 MB |

Dentro del proceso (`lrvt-dump tiempos`), abrir el proyecto de 34 MB tarda 0,17 ms y sacar la miniatura menos de
10 µs. rvt-rs lee el archivo entero al abrir; lector-rvt solo la cabecera, la FAT, el directorio y los flujos chicos.
En niveles los dos pasan casi todo el tiempo descomprimiendo ~190 MB de particiones (los dos usan miniz_oxide);
lector-rvt guarda una partición a la vez.

## Fase 2: el grafo, el modelo, la geometria y el IFC (9-nov-2026)

### Los oraculos

1. **El eco de cada registro.** Un objeto leido con el esquema tiene que terminar justo donde su registro repite su
   tamano; un campo mal medido corre todo lo que sigue. `lrvt-dump censo` lo cuenta por clase.
2. **Las exportaciones IFC de Revit** de cinco modelos (Core Interior, IFC4 de Revit 24; los cuatro RE1, IFC2X3 de
   Revit 26): el `Tag` de cada producto es el ElementId. Un script del scratch (`comparar_ifc.py`) cruza cada producto
   con el modelo de `lrvt-dump modelo`: que exista, que su categoria sea compatible con la clase IFC, el nombre del tipo
   y de la familia (`Name` = «Familia:Tipo:Id»), la planta (`IfcRelContainedInSpatialStructure`) y las plantas (nombre y
   cota). Otro (`geo_ifc.py`) saca la caja de la geometria de cada producto (`IfcTriangulatedFaceSet`,
   `IfcFacetedBrep`, `IfcMappedItem`, `IfcExtrudedAreaSolid`, con su colocacion y su unidad) y la compara, a 0,1 ft +
   2 %, con la caja de la malla teselada (`LRVT_CAJAS_JSON=… lrvt-dump geometria`) o con la de otro IFC.
3. **rvt-rs** (`120e2f9`) como caja negra, por su API publica (`banco-rvtrs` en el scratch: `RevitFile::open`,
   `RvtDocExporter` en modo `Scaffold`, `saved_meshes::attach`, `write_step`, como `crates/pindesk-bim`), para tiempo,
   memoria y para puntuar su IFC con el mismo comparador.
4. **El mismo modelo en cada version.** Autodesk vuelve a guardar sus proyectos de muestra en cada version: de 2016 a
   2027 tienen que dar lo mismo.

### Resultados

Objetos leidos enteros (40 archivos, 2016-2027): **4 590 961 de 4 591 103 (99,997 %)**; cabeceras 100 % en todos.
Los 142 que faltan son almacenamiento extensible.

Modelo contra las exportaciones de Revit:

| grupo | Core Interior | RE1-Arq | RE1-Mec | RE1-Fon | RE1-Ele | total |
|---|---:|---:|---:|---:|---:|---:|
| existe | 1055/1055 | 80/80 | 74/74 | 123/123 | 49/49 | 1381/1381 (100 %) |
| categoria | 992/992 | 69/71 | 73/73 | 123/123 | 12/12 | 1269/1271 (99,8 %) |
| nivel | 854/854 | 21/21 | 74/74 | 123/123 | 46/49 | 1118/1121 (99,7 %) |
| familia | 394/394 | 56/56 | 43/43 | 60/60 | 49/49 | 602/602 (100 %) |
| tipo | 854/854 | 73/73 | 74/74 | 123/123 | 46/49 | 1170/1173 (99,7 %) |
| plantas (nombre y cota) | 15/15 | 2/2 | 2/2 | 2/2 | 2/2 | 23/23 |

Las 2 de categoria son puertas que Revit exporta como `IfcOpeningElement`; los 3 tipos, tableros que la exportacion
nombra por su marca; los 3 niveles, sensores colgados de una cara.

Geometria (caja de cada producto contra la geometria de la exportacion de Revit):

| archivo | lector-rvt | rvt-rs (el mismo comparador) |
|---|---:|---:|
| Core Interior | 836/854 (97,9 %) | 854/854 |
| RE1-Architecture | 68/72 (94,4 %) | 67/72 |
| RE1-Mechanical | 68/74 (91,9 %) | 74/74 |
| RE1-Plumbing | 123/123 (100 %) | 123/123 |
| RE1-Electrical | 41/47 (87,2 %) | 47/47 |

rvt-rs escribe como cuerpo la caja del registro cuando no decodifica la forma, asi que coincide en caja por
construccion; lector-rvt tesela el B-rep. Lo que falta: 18 pilares que Revit recorta con los muros (aqui enteros), 6
rejillas de aire y 6 tableros algo mas grandes (geometria condicionada por vista que Revit no exporta), 2 muebles.
El IFC de lector-rvt, releido, da las mismas cajas.

El mismo modelo en cada version: el proyecto `rac_basic` da 780 elementos con geometria, 510 productos IFC y entre
127 708 y 127 767 triangulos en las doce versiones de 2016 a 2027; `rst_basic`, 540 productos en 2020, 2023 y 2025.

### Tiempo y memoria (RVT -> IFC, un proceso por archivo)

| archivo | lector-rvt | rvt-rs |
|---|---:|---:|
| `2024_Core_Interior.rvt` | 2,7 s · 426 MB | 9,3 s · 644 MB |
| `rac2024.rvt` | 1,3 s · 174 MB | 9,5 s · 975 MB |
| `AA-SingleDwellingHouse.rvt` (2026) | 2,7 s · 363 MB | 14,1 s · 1686 MB |
| `rst2023.rvt` | 0,7 s · 76 MB | 3,8 s · 441 MB |
| `RE1-Electrical.rvt` | 0,6 s · 178 MB | 3,5 s · 351 MB |
| `RE1-Architecture.rvt` | 0,4 s · 67 MB | 2,5 s · 226 MB |
| `Revit_IFC5_Einhoven.rvt` | 0,06 s · 17 MB | 0,4 s · 55 MB |

(lector-rvt medido con 4 hilos salvo Core Interior, con 2; Core con 4 hilos: 2,3 s y 718 MB; con 1: 4,6 s y
293 MB.) En 2016-2022 rvt-rs tarda 0,6 s
pero su IFC esta vacio (no lee esas versiones); lector-rvt da el modelo entero en 1,2 s.

### Como se corre

```sh
cd librerias/lector-rvt
export CARGO_TARGET_DIR=/scratch/target
cargo build --release -p lrvt-dump
lrvt-dump censo /scratch/muestras/proy/*.rvt /scratch/muestras/rfa/*.rfa
lrvt-dump modelo obra.rvt > modelo.json && python3 comparar_ifc.py modelo.json export_de_revit.ifc --detalle
LRVT_CAJAS_JSON=cajas.json lrvt-dump geometria obra.rvt && python3 geo_ifc.py export_de_revit.ifc cajas.json
lrvt-dump ifc obra.rvt obra.ifc && python3 geo_ifc.py export_de_revit.ifc obra.ifc
banco-rvtrs obra.rvt obra.rvtrs.ifc            # rvt-rs, en el scratch
```

Los scripts y el arnes viven en el scratch, no en el repo, como las muestras.

## Fase 3: mirar lo que se dibuja (10-nov-2026)

Las cajas coincidían y la geometría estaba mal: una caja no dice si una cara mira al revés, si una pata sale
retorcida ni si delante de una ventana hay una cara que la tapa. Esta vez cada modelo se dibujó (un rasterizador
propio, fuera del repositorio, que pinta en magenta las caras vistas por detrás) y se miró. Y se midió con cuatro
cosas que no necesitan a Revit:

1. **Las costuras.** Cada arista guarda sus puntos en el (u, v) de sus dos caras. Si las fórmulas de las dos
   superficies están bien, los dos dan el mismo punto 3D. En `rac_basic` de 2016 y 2024, `2024_Core_Interior`,
   `rst_basic` 2023 y `RE1-Plumbing`: **346 632 costuras, ninguna a más de 0,001 ft** (27 entre 1e-6 y 1e-3; las
   demás, por debajo de 1e-6). Con la fórmula anterior del cono y de la superficie reglada (y sin la de revolución),
   las de esas caras fallaban todas: así se encontraron.
2. **El sentido.** Dos triángulos vecinos de una malla bien orientada recorren su lado común en sentidos opuestos.
   Pares al revés (con `Detalle::Medio`): `rac_basic` 19 727 de 219 762 → 110 de 789 505; `2024_Core_Interior`
   39 675 de 336 223 → 18 de 372 207; `rst_basic` 14 902 de 99 722 → 304 de 98 148.
3. **Los bordes sueltos** (lo que un visor dibuja como arista sin serlo), pieza a pieza: `rac_basic` 73 865 (con
   197 000 triángulos) → 41 001 (con 630 000, porque ahora hay esferas y toros donde había caras planas);
   `2024_Core_Interior` 45 761 → 25 105; `rst_basic` 24 228 → 8 609; la familia de muestra, 447 → 8. Lo que queda es
   borde de verdad (láminas, y el límite entre dos materiales, que al partir la malla por material es borde de
   cada pieza: `ElementoEscena::aristas` lo da una sola vez) o caras vecinas que no se pudieron evaluar.
4. **Lo que cuelga de dónde.** Los sólidos bajo un grupo con el bit 25 de `GInfo.m_flags` son, los 7 015 de tres
   proyectos, de una sola cara plana (las caras de referencia de muros y suelos). Los sólidos de las condiciones de
   nivel de detalle se reparten como Revit dibuja: en una tubería, líneas en «bajo o medio» y el tubo en «fino».

Lo que estaba mal y ya no (todo en `geometria/` y `ifc/`):

| Lo que se veía | Por qué | Ahora |
|---|---|---|
| Caras mirando hacia dentro (casi una de cada diez) | el sentido salía de `m_orientFlag`, que no lo dice | sale del sentido del contorno y se remata por el volumen de cada sólido |
| Un triángulo enorme entre las cuatro patas de una mesa | una cara con cuatro contornos se tomaba por un contorno y tres agujeros | cada contorno, con sus agujeros |
| Patas y tubos retorcidos | en (u, v) un triángulo largo vale; en el cilindro corta por dentro | cremallera entre los dos arcos |
| Una bañera de 11 × 36 m | el cono medía por el eje y no por la generatriz; la reglada usaba `u` como ángulo | fórmulas medidas con las costuras |
| Esferas amarillas de metros en las luminarias | la forma del haz (`OST_LightingFixtureSource`) | no se dibuja |
| Muros y suelos con caras de más, y puertas y ventanas tapadas | las caras de referencia | fuera |
| Vigas dobles, símbolos de planta en 3D | se dibujaba todo sin mirar los `GFilter` | dirección, corte y nivel de detalle |
| Cajas grises enormes tapando la estructura | masas, modelo analítico, piezas, cajas de sección | no son obra |
| Ventanas de un solo color | un material por elemento | el de cada cara |
| Esferas y toros planos | `SurfRev` no se evaluaba | se evalúa |
| Una familia (`.rfa`) daba un IFC vacío | solo se exportaban ejemplares colocados | salen sus formas |
| «el esquema no tiene ElementHeader» con una familia de 2013 | es anterior a lo que se lee | `Error::VersionNoSoportada`, con el nivel 1 leído |

Las muestras de esta fase (además de las de arriba): `rac_basic` 2016, 2019 y 2024 y `rst_basic` 2023 de Autodesk,
`2024_Core_Interior` y `Revit_IFC5_Einhoven` con sus cuatro familias de 2020, los cuatro RE1, siete familias de
muestra de 2016 a 2027 y `empty.rfa` (Revit 2013, de las pruebas de Dynamo). Todas pasan `carpeta_de_muestras` (que
ahora también arma la escena y comprueba sus índices) y `carpeta_mutaciones`.

Lo que no se pudo comprobar: los colores contra Revit (no hay exportación con colores), los modelos de trabajo
compartido, y ninguna versión entre 2013 y 2016.

## Muestras

Nunca en git. Las familias: `https://media.githubusercontent.com/media/phi-ag/rvt/main/examples/Autodesk/<archivo>`;
los proyectos y las familias de 2020:
`https://media.githubusercontent.com/media/magnetar-io/revit-test-datasets/main/Revit/<archivo>` (y su exportacion,
`…/IFC%20Exports/2024_Core_Interior_slim.ifc`). Fase 2:

- los proyectos de muestra de Autodesk de cada version:
  `https://revit.downloads.autodesk.com/download/<año>RVT_RTM/Docs/InProd/<archivo>` (`rac_basic_sample_project.rvt`
  hasta 2019, `racbasicsampleproject.rvt` desde 2020; `rst…` igual), la lista con hashes en
  `research/autodesk-sample-projects.tsv` de rvt-rs;
- los RE1 de IFC-ECS (MIT) con sus exportaciones:
  `https://raw.githubusercontent.com/Drshelden/IFC-ECS/main/data/RE1/RE1-<Architecture|Mechanical|Plumbing|Electrical>.<rvt|ifc>`;
- `AA-SingleDwellingHouse-RVT-CIADD.rvt` (Revit 2026) de flowbim.ee.

No se encontraron muestras publicas de trabajo compartido.
