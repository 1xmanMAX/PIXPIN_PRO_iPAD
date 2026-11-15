/*
 * lector_ifc.h — API en C de lector-ifc (PinDesk). Licencia propietaria.
 *
 * Un IFC (2x3, 4, 4.3; .ifc o .ifczip) abierto es un LifcModel* opaco, de
 * solo lectura y seguro entre hilos. La geometria se pide elemento a
 * elemento, planta por planta de abajo arriba:
 *
 *     LifcError err;
 *     LifcModel *m = lifc_open_path("obra.ifc", &err);
 *     if (!m) { fprintf(stderr, "%s\n", err.message); return 1; }
 *     LifcGeometry *g = lifc_geometry_start(m, NULL);
 *     LifcElement e;
 *     while (lifc_geometry_next(g, &e) == 1) {
 *         for (uint32_t i = 0; i < e.instance_count; i++) {
 *             const LifcInstance *in = &e.instances[i];
 *             // subir in->positions/normals/indices una vez por in->mesh_id
 *             // y dibujar con in->matrix y in->color
 *         }
 *     }
 *     lifc_geometry_free(g);
 *     lifc_free(m);
 *
 * Convenciones:
 * - Cadenas UTF-8 terminadas en NUL. Las de LifcElement valen hasta la
 *   siguiente lifc_geometry_next; las de *_json se liberan con
 *   lifc_string_free.
 * - Mallas: posiciones y normales float x,y,z por vertice, indices de 3 en 3
 *   (antihorario visto desde fuera), en las coordenadas de la malla. Valen
 *   hasta lifc_geometry_free. Una malla compartida (shared = 1) aparece en
 *   varias instancias con el mismo mesh_id: subirla una vez.
 * - matrix: de la malla al mundo, en metros, por columnas (column-major,
 *   como OpenGL/Metal): x' = m[0]*x + m[4]*y + m[8]*z + m[12].
 * - color: RGBA 0..1 (el del estilo IFC, el del material o uno por tipo).
 * - Ningun panico cruza la frontera.
 */
#ifndef LECTOR_IFC_H
#define LECTOR_IFC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define LIFC_OK 0
#define LIFC_ERR_FORMAT 1
#define LIFC_ERR_TRUNCATED 2
#define LIFC_ERR_SYNTAX 3
#define LIFC_ERR_LIMIT 4
#define LIFC_ERR_ZIP 5
#define LIFC_ERR_IO 6
#define LIFC_ERR_INVALID_ARGUMENT 7
#define LIFC_ERR_PANIC 8

#define LIFC_STRUCT_ERROR 0
#define LIFC_STRUCT_OPTIONS 1
#define LIFC_STRUCT_INSTANCE 2
#define LIFC_STRUCT_ELEMENT 3

typedef struct LifcModel LifcModel;
typedef struct LifcGeometry LifcGeometry;

typedef struct LifcError {
    int32_t code;          /* LIFC_ERR_* */
    char message[256];     /* en espanol, UTF-8, terminado en NUL */
} LifcError;

typedef struct LifcOptions {
    uint8_t subtract_openings;  /* restar los huecos (IfcRelVoidsElement): 1 */
    uint8_t include_openings;   /* entregar tambien los IfcOpeningElement: 0 */
    uint8_t include_spaces;     /* entregar los IfcSpace: 1 */
    uint8_t _reserved;
    uint32_t circle_segments;   /* segmentos de un circulo: 24 */
    uint32_t threads;           /* 0 = los de la maquina */
    uint32_t max_triangles_csg; /* operandos mas grandes no se recortan: 20000 */
} LifcOptions;

typedef struct LifcInstance {
    uint32_t mesh_id;
    uint32_t shared;
    float color[4];
    double matrix[16];
    const float *positions;  /* 3 * vertex_count */
    const float *normals;    /* 3 * vertex_count */
    uint32_t vertex_count;
    uint32_t index_count;    /* multiplo de 3 */
    const uint32_t *indices;
} LifcInstance;

typedef struct LifcElement {
    uint32_t id;             /* el #id del archivo */
    uint32_t storey;         /* #id del IfcBuildingStorey, 0 si ninguno */
    uint32_t triangles;
    uint32_t instance_count;
    const char *type_name;   /* "IFCWALL" */
    const char *global_id;
    const char *name;
    const LifcInstance *instances;
    double bbox[6];          /* xmin, ymin, zmin, xmax, ymax, zmax (metros) */
    uint32_t has_bbox;
    uint32_t _reserved;
} LifcElement;

/* «0.1.0». Cadena estatica. */
const char *lifc_version(void);
/* El ultimo error de este hilo (vacio si no hubo). */
const char *lifc_error_message(void);

/* Abre desde memoria (los bytes se copian) o desde un archivo (no en Wasm).
 * NULL si falla; el detalle en err (puede ser NULL) y lifc_error_message(). */
LifcModel *lifc_open_bytes(const uint8_t *data, size_t len, LifcError *err);
LifcModel *lifc_open_path(const char *path, LifcError *err);
void lifc_free(LifcModel *m);

/* JSON (claves en espanol); liberar con lifc_string_free. */
char *lifc_info_json(const LifcModel *m);           /* cabecera, esquema, unidades, conteos por tipo */
char *lifc_spatial_json(const LifcModel *m);        /* {"raices": [arbol], "plantas": [...]} */
char *lifc_element_json(const LifcModel *m, uint32_t id); /* tipo, nombre, planta, material, propiedades */
void lifc_string_free(char *s);

void lifc_options_default(LifcOptions *o);
/* options puede ser NULL. El modelo se puede liberar antes que la geometria. */
LifcGeometry *lifc_geometry_start(const LifcModel *m, const LifcOptions *options);
/* 1: hay elemento en out; 0: se acabo; -1: error. */
int32_t lifc_geometry_next(LifcGeometry *g, LifcElement *out);
/* Lo mismo empaquetado (para JNI y Wasm); NULL al terminar. Todo en
 * little-endian:
 *   "LIFC", u32 id, u32 storey, u32 triangles, u32 instance_count,
 *   u32 has_bbox, f64 bbox[6], (u32 len + bytes) type, global_id, name,
 *   y por instancia: u32 mesh_id, u32 flags (bit0 shared, bit1 la malla va
 *   aqui), f32 color[4], f64 matrix[16] y, si bit1: u32 vertex_count,
 *   u32 index_count, f32 positions[3n], f32 normals[3n], u32 indices[k].
 * Cada malla va solo la primera vez que aparece. Valido hasta la siguiente. */
const uint8_t *lifc_geometry_next_packed(LifcGeometry *g, size_t *len);
/* Elementos, triangulos, mallas, tipos sin soporte..., en JSON. */
char *lifc_geometry_summary_json(const LifcGeometry *g);
void lifc_geometry_free(LifcGeometry *g);

/* sizeof de cada estructura del lado de Rust (LIFC_STRUCT_*). */
size_t lifc_struct_size(int32_t kind);

#ifdef __wasm__
/* Solo en Wasm: memoria para copiar el archivo antes de lifc_open_bytes. */
uint8_t *lifc_alloc(size_t len);
void lifc_dealloc(uint8_t *p, size_t len);
#endif

#ifdef __cplusplus
}
#endif

#endif /* LECTOR_IFC_H */
