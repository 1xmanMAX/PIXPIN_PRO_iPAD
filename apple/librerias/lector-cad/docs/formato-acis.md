# Notas del formato ACIS (SAT y SAB) para lector-cad

Notas propias, escritas al implementar `src/acis/` y `src/tres_d/`, de como guardan AutoCAD y el modelador ACIS
(ASM en AutoCAD) los solidos y superficies. Las fuentes son solo documentos publicos y lo observado en ficheros:

- **[ODA]** Open Design Alliance, *Open Design Specification for .dwg files* 5.4.1 (descarga libre): 20.4.41
  (REGION, 3DSOLID, BODY) para el cifrado y el contenedor, 24 (AcDb:AcDsPrototype_1b) para el almacen de 2013+.
- **[SAT]** Spatial, *SAT Save File Format*, capitulo de la documentacion de ACIS 7.0 que circula publicamente
  (copia en paulbourke.net/dataformats/sat). Describe la estructura general (cabecera, registros, punteros,
  subtipos, marcas de fin, numeros de version) y, como ejemplo, los registros de un cilindro en 4.0.
- **[DXF]** Autodesk, *DXF Reference*: los codigos de 3DSOLID, MESH y la seccion ACDSDATA.

No se ha leido el codigo de ningun otro lector o modelador (ni LibreDWG, ni el importador de FreeCAD, ni Open
CASCADE, ni opencadcodec). opencadcodec se uso solo desde fuera, como generador de muestras de cada version de DWG
(ver `../verificacion/README.md`). Lo que [SAT] no detalla (los campos de cada registro en las versiones 2xxxx, las
etiquetas del SAB, las superficies procedurales) sale de mirar los ficheros: va marcado **«Lo que dicen los
ficheros»**.

## 1. Donde estan los datos

| Fichero | Donde | Como |
|---|---|---|
| DWG R13-2007 | en la entidad, «version 1» [ODA 20.4.41] | trozos (BL largo + bytes) de SAT **cifrado**, hasta un largo 0 |
| DWG 2010 | en la entidad, «version 2» | el fichero ACIS seguido, sin largo: SAB (empieza por `ACIS BinaryFile`) o SAT, hasta su marca de fin |
| DWG 2013+ | AcDb:AcDsPrototype_1b [ODA 24] | la entidad dice «vacio»; el SAB va en un registro del almacen con el handle de la entidad |
| DXF hasta 2010 | pares 1 (una linea cada uno; el 3 continua la anterior) tras `AcDbModelerGeometry` | SAT cifrado como en el DWG |
| DXF 2013+ | seccion ACDSDATA | en cada `ACDSRECORD`: el handle de la entidad (320) y, tras `2 ASM_Data`, el SAB en trozos 310 |

Lo mismo vale para REGION, 3DSOLID, BODY y las superficies con clase (PLANESURFACE, EXTRUDEDSURFACE, LOFTEDSURFACE,
REVOLVEDSURFACE, SWEPTSURFACE, NURBSURFACE): todas empiezan sus datos con el modelo ACIS (despues van los datos
propios de cada tipo, que no hacen falta para dibujarlas).

**Cifrado del SAT.** Cada caracter imprimible `c` (0x21-0x7E) se guarda como `0x9F - c`; el espacio y los saltos de
linea quedan igual, y un tabulador pasa a espacio. Es su propia inversa (`descifrar_sat` sirve para las dos cosas).
Un SAT sin cifrar empieza por su numero de version: asi se distingue en el DXF.

**El almacen de 2013+** [ODA 24]: un flujo de bytes con una cabecera (el indice de segmentos esta en el desplazamiento
de +24 y su cuenta en +32; el segmento del indice de datos en +40), segmentos que empiezan por `0xD5AC` y un nombre
de 6 letras (`segidx`, `datidx`, `_data_`, `schidx`, `schdat`, `search`, `blob01`) con una cabecera de 48 bytes. El
indice de datos da, por registro, (segmento, desplazamiento local, esquema). En cada segmento `_data_` cada
cabecera de registro (en `48 + desplazamiento`) tiene tamano, un entero, el **handle** (u64) y el desplazamiento de
sus datos; los datos son un u32 de largo y los bytes (o la marca `0xBB106BB1` de un blob repartido en paginas
`blob01`).

> **Lo que dicen los ficheros.** Los datos de cada registro no empiezan justo tras la ultima cabecera, como se lee en
> [ODA 24.2.2.3], sino en la «alineacion de datos de objeto» de la cabecera del segmento **por 16** (entre medias hay
> relleno). Con eso cada desplazamiento cae exactamente en un `ACIS BinaryFile`.

## 2. SAT (texto)

Tres lineas de cabecera y despues registros terminados en `#`, hasta `End-of-ACIS-data` (o `End-of-ASM-data`; si
hay historia, lo que sigue a `Begin-of-ACIS-History-Data` no se lee):

```
700 0 1 0                         version, registros (0 = hasta la marca), cuerpos, historia
@7 autor @8 ACIS 7.0 @24 fecha    tres textos con su largo (sin @ antes de 7.0)
25.4 1e-06 1e-10                  milimetros por unidad, resabs, resnor
```

Cada registro: un numero de secuencia opcional (`-12`), el tipo con guiones del mas derivado al mas basico
(`plane-surface`, `ref_vt-eye-attrib`) y sus valores: numeros, punteros `$n` (`$-1` nulo), palabras (`forward`,
`reversed`, `single`, `double`, `I` y `F` en los intervalos, `open`/`periodic`...), cadenas `@n texto` (7.0+) y
subtipos entre llaves. Un subtipo se numera al abrirse, en orden de fichero (los anidados tambien); `{ ref n }`
reutiliza el n-esimo **sin contar** como nuevo.

### Lo que cambia con la version (el primer numero)

| Version | Que cambia |
|---|---|
| < 200 (1.05, 1.06: los 3DSOLID y REGION de R13 y R14) | la cabecera es **una sola linea** (`106 133 1 0`) y ya siguen los registros; los sentidos van como numeros (`0` = `forward`) |
| 200-699 (4.0, 5.0, 6.0) | `entidad $atributo datos...`; las aristas no guardan sus parametros; textos de la cabecera con el largo delante |
| 700 (7.0) | cada entidad lleva un **id** entero tras el atributo (`-1` si no tiene) [SAT]; cadenas con `@` |
| 2xxxx (ASM de AutoCAD: 21200, 21500, 21800...) | ademas, **un puntero mas** tras el id; aristas con el parametro de cada vertice y su convexidad (`@7 unknown`); vertices con un entero antes del punto; un registro `asmheader` primero |

> **Lo que dicen los ficheros.** El puntero de mas de las 2xxxx no depende solo de la version: hay SAT «700»
> escritos por ASM que lo llevan. El lector lo detecta en el primer `lump` (o `shell`, o `point`): si tras el id hay
> un puntero mas de los que le tocan, todas las entidades lo tienen.

## 3. SAB (binario)

`ACIS BinaryFile` (o `ASM BinaryFile4`, del mismo largo: el de AutoCAD 2018+, en el almacen AcDs y en ACDSDATA),
cuatro enteros de 4 bytes (version, registros, cuerpos, banderas) y despues los mismos datos que el SAT, cada uno con
una etiqueta de un byte. Las etiquetas que aparecen en los ficheros:

| Etiqueta | Que es |
|---|---|
| 2, 3, 4 | entero de 1, 2 o 4 bytes |
| 5, 6 | real de 4 u 8 bytes |
| 7, 8, 9 | cadena con largo de 1, 2 o 4 bytes |
| 10, 11 | logico: 11 es el **primer** valor del enumerado (`forward`, `forward_v`, `single`, `I`), 10 el segundo |
| 12 | puntero (4 bytes) |
| 13 | palabra (largo de 1 byte); la ultima parte del tipo de un registro |
| 14 | parte de un tipo con guion (`plane` de `plane-surface`) |
| 15, 16 | `{` y `}` |
| 17 | `#`, fin del registro |
| 19, 20 | posicion y vector (tres reales de 8 bytes) |
| 18 | cadena con largo de 4 bytes (como la 9) |
| 21 | enumerado (4 bytes): los cierres de las B-spline (0 abierta, 1 cerrada, 2 periodica) y otros |
| 23 | entero de 8 bytes (en las superficies de extrusion, revolucion y barrido de ASM 223: valores 1, 2, 3) |

La marca de fin es `End`, `of`, `ACIS` (o `ASM`) y `data` como palabras (14, 14, 14, 13): `\x0E\x02of\x0E\x04ACIS\x0D\x04data`
al final.

> **Lo que dicen los ficheros.** Un mismo modelo pasado de SAB a SAT (texto 21500) da exactamente la misma malla en
> lector-cad (162 274 triangulos en las dos formas del plano «condominium»). En esos SAT los enumerados de las
> B-spline salen como numeros en vez de palabras: el lector prueba las dos lecturas.

## 4. La topologia

Todos con `atributo [id] [puntero 2xxxx]` delante:

| Registro | Datos |
|---|---|
| `body` | lump, alambre, transformacion |
| `lump` | siguiente, shell, body |
| `shell` | siguiente, subshell, primera cara, alambre, lump |
| `subshell` | padre, siguiente, hijo, cara, alambre |
| `face` | siguiente, primer lazo, shell, subshell, superficie, sentido (`forward`/`reversed`), una o dos caras (`single`/`double`; con `double` sigue `in`/`out`) |
| `loop` | siguiente, primera coarista, cara |
| `coedge` | siguiente, anterior, pareja, arista, sentido, lazo, curva de parametros |
| `edge` | vertice inicial, [su parametro], vertice final, [su parametro], coarista, curva, sentido, [convexidad] |
| `vertex` | arista, [entero], punto |
| `point` | posicion |
| `transform` | tres filas (las imagenes de x, y, z), la traslacion, la escala y `rotate`/`no_rotate`, `reflect`, `shear` |

Con la transformacion, los puntos del cuerpo pasan al plano como `p' = escala·(x·fila0 + y·fila1 + z·fila2) + t`.
Las caras se recorren por los lumps, shells y subshells del cuerpo (con tope, por si hay ciclos).

Los lazos de una cara van antihorarios vistos desde fuera (la cara a la izquierda): el exterior y los agujeros no
estan marcados; se distinguen por anidamiento.

## 5. La geometria

| Registro | Datos |
|---|---|
| `plane-surface` | origen, normal, eje u (desde 2.x), `forward_v`/`reverse_v`, intervalos |
| `cone-surface` | elipse de base (centro, eje, semieje mayor, razon, intervalo), seno y coseno del semiangulo, [escala de u], sentido, intervalos |
| `sphere-surface` | centro, radio, [eje u, polo], sentido, intervalos |
| `torus-surface` | centro, eje, radio mayor, radio menor, [eje u], sentido, intervalos |
| `spline-surface` | sentido, `{ subtipo }`, intervalos |
| `straight-curve` | origen, direccion, intervalo |
| `ellipse-curve` | centro, normal, semieje mayor, razon, intervalo |
| `intcurve-curve` | sentido, `{ subtipo }`, intervalo |

Un intervalo es `I` (infinito) o `F valor`, dos veces (u y v en las superficies, cuatro).

> **Lo que dicen los ficheros.**
> - **Cilindros** son conos con seno 0. Un **coseno negativo** da las normales hacia el eje (la cara hacia dentro);
>   el cono se abre a lo largo del eje con la tangente `seno/coseno`, asi que el apice esta en `h = -a·coseno/seno`.
>   Con un semiangulo de casi 90° (coseno ≈ -0,04) el «cono» es casi un plano: la base de una lampara.
> - **Radio negativo** en la esfera y **radio menor negativo** en el toro: la misma superficie con las normales
>   hacia dentro (los toros de los redondeos de las aristas concavas).
> - El **sentido de `spline-surface` e `intcurve-curve`** cuenta: una superficie `reversed` tiene la normal
>   opuesta a la de su B-spline y una curva `reversed` recorre su B-spline al reves (su parametro es el opuesto:
>   el de la arista no coincide con el de la B-spline).

### Las B-spline (`nubs` y `nurbs`)

Curva: `nubs|nurbs grado cierre n_nudos (nudo multiplicidad)×n polos`; superficie: `nubs|nurbs grado_u grado_v
[racionalidad] cierre_u cierre_v singular_u singular_v n_nudos_u n_nudos_v (nudos u) (nudos v) polos`. Los polos son
x y z (y el peso si es `nurbs`), con **u variando mas rapido**.

> **Lo que dicen los ficheros.** Los nudos van **sin el nudo extra de cada punta**: la suma de multiplicidades es
> `n_polos + grado - 1`, y el vector completo se obtiene repitiendo el primero y el ultimo una vez mas.

### Las superficies y curvas procedurales

ACIS guarda muchas superficies como su definicion (un barrido, un redondeo, un desfase) mas una **aproximacion
B-spline**. El lector usa la aproximacion: en el subtipo de una `spline-surface`, la **ultima** `nubs/nurbs` de dos
grados del primer nivel del subtipo (las anidadas son de las superficies y curvas que la definen); en un
`intcurve`, la **primera** `nubs/nurbs` 3D del primer nivel.

| Subtipo | Como se evalua |
|---|---|
| `exactsur`, `rot_spl_sur`, `sweep_spl_sur`, `sweep_sur`, `skin_spl_sur`, `sum_spl_sur`, `rb_blend_spl_sur`... con aproximacion | su B-spline |
| `cyl_spl_sur` (sin aproximacion) | extrusion exacta: la curva (un `intcurve`) mas `v·direccion` |
| `off_spl_sur` (sin aproximacion) | desfase de su superficie base (anidada o `ref`) por su normal |
| `exact_int_cur`, `int_int_cur`, `par_int_cur`, `blend_int_cur`, `off_int_cur`... | su B-spline 3D |
| `off_surf_int_cur` y otros sin B-spline 3D | la superficie del subtipo (desfasada la distancia del final en `off_surf_int_cur`) evaluada en su curva 2D de parametros |
| `VBL_SURF` (redondeo de vertice de n lados) y cualquier otra sin aproximacion ni construccion conocida | **membrana**: la cara se triangula en el plano que mejor ajusta sus lazos, con puntos dentro, y esos puntos se relajan (cada uno a la media de sus vecinos) hasta quedar tendidos entre las aristas, que si son exactas. Cuenta como aproximada: no es la superficie verdadera (no guarda la tangencia con las caras vecinas) |

## 6. Del modelo a triangulos (`tres_d::brep`)

1. Cada arista se trocea una sola vez (con la tolerancia de cuerda y el angulo): sus puntos se comparten entre las
   dos caras que la usan. Las elipses por su angulo; las B-spline y las curvas sobre superficie por su parametro, con
   el de cada vertice buscado en la curva y partiendo tramos mientras el punto medio se aleje de la cuerda.
2. Caras planas: los lazos en el plano, recorte de orejas con puentes a los agujeros. Si las cuerdas de una cara
   muy estrecha se cruzan, sus aristas curvas se trocean mas finas antes de teselar nada. Si la cara es de aristas
   rectas y un lazo **se corta a si mismo** (en ocho), se parte en sus lazos simples por los puntos de cruce y se
   rellena cada uno (con aristas curvas no se parte: lo que se cruza son las cuerdas, por una astilla, y los puntos
   de cruce no los tendria la cara vecina).
3. Caras curvas: cada punto de los lazos pasa a (u, v) (con la inversa analitica o Newton en las B-spline), se
   «desenvuelve» en las direcciones periodicas y se cierra el dominio: dos lazos que dan la vuelta forman una franja
   (unidos por la costura), uno solo se cierra con el polo (apice del cono, polos de la esfera) del lado que dice la
   normal de la cara; una esfera o un toro sin lazos es el dominio entero. Se agregan puntos en rejilla (el paso sale
   de la curvatura y la tolerancia) y se triangula en (u, v) escalado por la metrica de la superficie, con cambios de
   diagonal de Delaunay que respetan los bordes.
4. El sentido de los triangulos de cada cara se decide por mayoria frente a la normal de la superficie (con el
   sentido de la cara); los degenerados de los polos se quitan.
5. Al final de cada cuerpo se arreglan las uniones en T (un vertice de una cara en medio de un lado de otra) y se
   aplica la transformacion del cuerpo.

Un solido sale **cerrado** si, soldando los vertices por posicion, cada arista tiene tantos triangulos en un sentido
como en el otro (`Malla::aristas_abiertas`).

Las B-spline se evaluan con sus **derivadas exactas** (de las funciones base): la normal y el Newton que busca el
(u, v) de cada punto del borde usan una evaluacion por paso. Las entidades de un plano se teselan repartidas en
hilos (`Opciones3d::hilos`): cada una es independiente y el resultado no cambia.

## 7. Lo que no se lee

- `VBL_SURF` y cualquier superficie procedural sin aproximacion ni construccion conocida: una membrana entre sus
  aristas (seccion 5), no la superficie verdadera.
- Un lazo que da la vuelta a un **toro en sus dos direcciones a la vez** (una helice sobre el toro): la cara se da por
  fallida (`Informe::fallidas`). Los que dan la vuelta en una sola (lo normal: codos, redondeos) si salen. No hay
  muestra con ese caso.
- Los lazos que se cortan a si mismos en caras **curvas** o con aristas curvas.
- Curvas procedurales sin B-spline ni curva de parametros: la cuerda entre sus vertices.
- Cuerpos de alambre (aristas sueltas sin caras) y la historia de ACIS.
- Las mallas de ACIS (`mesh-surface`, facetas guardadas) y las leyes (`law`).
