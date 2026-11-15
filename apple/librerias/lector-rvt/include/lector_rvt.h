/*
 * lector_rvt.h — la API en C de lector-rvt (lector de Autodesk Revit).
 * Copyright (c) 2026 Max Anthony Mamani Maquera. Licencia propietaria de
 * PinDesk; partes bajo Apache-2.0 (ver NOTICE).
 *
 * Escrita a mano; la prueba crates/lector-rvt-ffi/tests/prueba_c.rs la
 * compila con un programa en C y compara sizeof(LrvtError) con Rust.
 *
 * Convenciones:
 *  - Cadenas UTF-8 terminadas en NUL.
 *  - Lo que devuelven lrvt_json, lrvt_summary_json, lrvt_element_json y
 *    lrvt_ifc es del que llama: lrvt_string_free. Lo de lrvt_inflate_stream
 *    lrvt_mesh_buffer y lrvt_scene_buffer: lrvt_bytes_free.
 *  - La miniatura de lrvt_preview_png es del documento: vale hasta lrvt_free.
 *  - Un documento abierto es de solo lectura y se puede usar desde varios
 *    hilos a la vez.
 *  - Ningun panico cruza la frontera: un fallo interno vuelve como
 *    LRVT_ERR_INTERNO.
 *  - El JSON es el del modelo de Rust, con claves en espanol (ver README).
 */
#ifndef LECTOR_RVT_H
#define LECTOR_RVT_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Codigos de error (LrvtError.code). */
#define LRVT_OK                0
#define LRVT_ERR_NO_ES_CFB     1  /* no es un archivo compuesto OLE2 */
#define LRVT_ERR_CFB_ROTO      2  /* contenedor danado */
#define LRVT_ERR_NO_ES_REVIT   3  /* CFB sin BasicFileInfo */
#define LRVT_ERR_SIN_FLUJO     4  /* falta el flujo pedido */
#define LRVT_ERR_DESCOMPRESION 5
#define LRVT_ERR_LIMITE        6  /* se paso un tope de tamano */
#define LRVT_ERR_FORMATO       7
#define LRVT_ERR_IO            8
#define LRVT_ERR_ARGUMENTO     9  /* puntero nulo, valor desconocido */
#define LRVT_ERR_INTERNO       10
#define LRVT_ERR_VERSION       11 /* Revit anterior a 2016: su modelo no se lee (el resumen y la miniatura, si) */

/* Que JSON pedir a lrvt_json. */
#define LRVT_JSON_RESUMEN      0  /* nivel 1: version, proyecto, familia, miniatura, flujos (barato) */
#define LRVT_JSON_PARTICIONES  1  /* indice de particiones (descomprime de a un miembro) */
#define LRVT_JSON_ELEMENTOS    2  /* Global/ElemTable */
#define LRVT_JSON_NIVELES      3  /* niveles con su cota (proyectos 2023+) */
#define LRVT_JSON_ESQUEMA      4  /* clases de Formats/Latest */
#define LRVT_JSON_SUBPROYECTOS 5  /* nombres de Global/PartitionTable */
#define LRVT_JSON_MODELO       6  /* el modelo entero: elementos (categoria, tipo, familia, nivel,
                                     fases, anfitrion, caja, colocacion, parametros), familias,
                                     niveles, fases, definiciones de parametros, materiales,
                                     vistas, hojas y subproyectos (se arma una vez por documento) */

/* Nivel de detalle de la geometria (lrvt_scene_buffer, lrvt_mesh_buffer, lrvt_ifc). */
#define LRVT_DETALLE_BAJO  0  /* tramos curvos de hasta 22,5 grados (un telefono) */
#define LRVT_DETALLE_MEDIO 1  /* 15 grados */
#define LRVT_DETALLE_ALTO  2  /* 5 grados */

typedef struct LrvtDoc LrvtDoc;

typedef struct LrvtError {
    int32_t code;
    const char *message; /* vale hasta la siguiente llamada en el mismo hilo */
} LrvtError;

/* "0.1.0" (estatica). */
const char *lrvt_version(void);

/* Abrir. NULL si falla; err puede ser NULL (y entonces lrvt_error_message). */
LrvtDoc *lrvt_open_bytes(const uint8_t *data, size_t len, LrvtError *err);
#ifndef __wasm__
/* Desde el disco, sin cargarlo entero. No existe en Wasm. */
LrvtDoc *lrvt_open_path(const char *path_utf8, LrvtError *err);
#endif
void lrvt_free(LrvtDoc *doc);

/* El ultimo error de este hilo ("" si no hubo). */
const char *lrvt_error_message(void);

/* Ano de Revit (2024...), 0 si no se supo, -1 si doc es NULL. */
int32_t lrvt_revit_version(const LrvtDoc *doc);
/* 1 trabajo compartido, 0 no, -1 no se sabe. */
int32_t lrvt_is_workshared(const LrvtDoc *doc);
/* 1 familia (.rfa), 0 proyecto, -1 si doc es NULL. */
int32_t lrvt_is_family(const LrvtDoc *doc);

/* JSON (LRVT_JSON_*), NULL si falla. Liberar con lrvt_string_free. */
char *lrvt_json(const LrvtDoc *doc, int32_t which);
char *lrvt_summary_json(const LrvtDoc *doc);
void lrvt_string_free(char *s);

/* Miniatura PNG: 1 si hay (punteros llenos), 0 si no trae, -1 si falla.
 * Cualquier puntero de salida puede ser NULL. */
int32_t lrvt_preview_png(const LrvtDoc *doc, const uint8_t **data, size_t *len,
                         uint32_t *width, uint32_t *height);

/* Un flujo descomprimido ("Partitions/46", "Global/Latest"...). NULL si falla.
 * Liberar con lrvt_bytes_free(p, *len). */
uint8_t *lrvt_inflate_stream(const LrvtDoc *doc, const char *path, size_t *len);
void lrvt_bytes_free(uint8_t *p, size_t len);

/* Los registros de un elemento (cabecera, cuerpo y grafico) leidos con el
 * esquema, en JSON: [{"particion","registro","documento","completo",
 * "objetos":[{"indice","clase","campos":[[nombre, valor], ...]}]}]. Un valor
 * {"Objeto": n} apunta a objetos[n]. NULL si falla. Recorre todas las
 * particiones: para inspeccionar un elemento. */
char *lrvt_element_json(const LrvtDoc *doc, uint32_t element_id);

/* Las mallas de los elementos de modelo, en el bufer binario "LRVM"
 * (little-endian, sin relleno). NULL si falla. Liberar con
 * lrvt_bytes_free(p, *len).
 *
 *   "LRVM" 4 bytes, version u32 (1), unidad f32 (metros por unidad: 0.3048),
 *   n_mallas u32, n_elementos u32,
 *   mallas:    n_vert u32, n_ind u32, n_vert*3 f32 (x,y,z), n_ind u32 (triangulos)
 *   elementos: id u32, malla u32 (indice o 0xFFFFFFFF), banderas u32
 *              (bit 0: es la geometria de un tipo: no dibujar suelto),
 *              n_ejemplares u32, y por ejemplar: elemento u32 (indice del tipo
 *              en elementos), trf 12 f32 (matriz 3x3 por filas y origen:
 *              p' = M*p + o).
 *
 * La geometria de cada tipo de familia va una vez; sus ejemplares la
 * referencian con su matriz. */
uint8_t *lrvt_mesh_buffer(const LrvtDoc *doc, int32_t detail, size_t *len);

/* La escena: lo que se dibuja del documento, listo para un visor. Cada
 * elemento de obra (sin el modelo analitico, las masas, las caras de
 * referencia ni lo que es de una vista) con su clase IFC como la escribe el
 * esquema ("IfcWall"), su categoria de Revit, su nombre («Familia:Tipo:Id»),
 * su familia, su tipo, su nivel y un GlobalId estable (el mismo que le da
 * lrvt_ifc); y su malla ya colocada, en METROS, partida en piezas por
 * material con su color RGBA (el vidrio de una ventana aparte del marco).
 * De una familia (.rfa) salen sus formas. NULL si falla (lrvt_error_message).
 * Liberar con lrvt_bytes_free(p, len).
 *
 * Little-endian, sin relleno; un texto es su largo en bytes (u32) y su UTF-8:
 *
 *   "LRVE" 4 bytes, version u32 (1),
 *   n_niveles u32, y por nivel:      id u32, cota f64 (m), nombre, global_id
 *   n_elementos u32, y por elemento: id u32, nivel i32 (indice en niveles, o -1),
 *       clase_ifc, categoria, nombre, familia, tipo, global_id,
 *       n_piezas u32, y por pieza:   material u32 (ElementId; 0: ninguno),
 *           color 4 f32 (RGBA, 0..1), n_vert u32, n_ind u32,
 *           n_vert*3 f32 (x, y, z), n_ind u32 (triangulos, antihorarios
 *           vistos desde fuera)
 */
uint8_t *lrvt_scene_buffer(const LrvtDoc *doc, int32_t detail, size_t *len);

/* El IFC4 (STEP) del documento: estructura espacial, elementos con su
 * geometria (tipos como IfcRepresentationMap) y propiedades, materiales.
 * NULL si falla. Liberar con lrvt_string_free. */
char *lrvt_ifc(const LrvtDoc *doc, int32_t detail);

/* Para Wasm: reservar y liberar memoria del modulo. */
uint8_t *lrvt_alloc(size_t len);
void lrvt_dealloc(uint8_t *p, size_t len);

/* sizeof(LrvtError) del lado de Rust. */
size_t lrvt_error_size(void);

#ifdef __cplusplus
}
#endif

#endif /* LECTOR_RVT_H */
