/* Prueba de la API en C: tamanos de las estructuras, errores, y un plano DXF de punta a punta. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "lector_cad.h"

static int fallos = 0;
#define COMPROBAR(c)                                                   \
    do {                                                               \
        if (!(c)) {                                                    \
            fprintf(stderr, "FALLA %s:%d: %s\n", __FILE__, __LINE__, #c); \
            fallos++;                                                  \
        }                                                              \
    } while (0)

static unsigned char *leer(const char *ruta, size_t *n) {
    FILE *f = fopen(ruta, "rb");
    if (!f) return NULL;
    fseek(f, 0, SEEK_END);
    long t = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *b = malloc((size_t)t);
    *n = fread(b, 1, (size_t)t, f);
    fclose(f);
    return b;
}

int main(int argc, char **argv) {
    /* ABI: los sizeof de C y de Rust. */
    COMPROBAR(sizeof(LcError) == lc_struct_size(LC_STRUCT_ERROR));
    COMPROBAR(sizeof(LcInfo) == lc_struct_size(LC_STRUCT_INFO));
    COMPROBAR(sizeof(LcLayer) == lc_struct_size(LC_STRUCT_LAYER));
    COMPROBAR(sizeof(LcLinetype) == lc_struct_size(LC_STRUCT_LINETYPE));
    COMPROBAR(sizeof(LcTextStyle) == lc_struct_size(LC_STRUCT_STYLE));
    COMPROBAR(sizeof(LcBlock) == lc_struct_size(LC_STRUCT_BLOCK));
    COMPROBAR(sizeof(LcLayout) == lc_struct_size(LC_STRUCT_LAYOUT));
    COMPROBAR(sizeof(LcEntity) == lc_struct_size(LC_STRUCT_ENTITY));
    COMPROBAR(sizeof(LcTessOptions) == lc_struct_size(LC_STRUCT_TESS_OPTIONS));
    COMPROBAR(sizeof(LcPolyline) == lc_struct_size(LC_STRUCT_POLYLINE));
    COMPROBAR(sizeof(LcText) == lc_struct_size(LC_STRUCT_TEXT));
    COMPROBAR(sizeof(LcModel3dOptions) == lc_struct_size(LC_STRUCT_MODEL3D_OPTIONS));
    COMPROBAR(sizeof(LcModel3dInfo) == lc_struct_size(LC_STRUCT_MODEL3D_INFO));
    COMPROBAR(sizeof(LcMesh3d) == lc_struct_size(LC_STRUCT_MESH3D));
    COMPROBAR(sizeof(LcPlaced3d) == lc_struct_size(LC_STRUCT_PLACED3D));
    COMPROBAR(lc_struct_size(999) == 0);
    COMPROBAR(strlen(lc_version()) > 0);

    /* Errores: basura, un DWG de version desconocida, NULL. */
    LcError err;
    const unsigned char basura[] = "esto no es un plano";
    COMPROBAR(lc_open_bytes(basura, sizeof basura, &err) == NULL);
    COMPROBAR(err.code == LC_ERR_UNKNOWN_FORMAT);
    COMPROBAR(strlen(err.message) > 0);
    COMPROBAR(strcmp(lc_error_message(), err.message) == 0);
    const unsigned char viejo[] = "AC1009\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    COMPROBAR(lc_open_bytes(viejo, sizeof viejo, &err) == NULL);
    COMPROBAR(err.code == LC_ERR_UNSUPPORTED_VERSION);
    COMPROBAR(lc_open_bytes(NULL, 5, &err) == NULL);
    COMPROBAR(err.code == LC_ERR_INVALID_ARGUMENT);
    COMPROBAR(lc_open_bytes(basura, 3, NULL) == NULL); /* err NULL vale */
    COMPROBAR(lc_info(NULL, NULL) == 0);
    lc_free(NULL);
    lc_mesh_free(NULL);
    lc_string_free(NULL);

    if (argc < 2) {
        fprintf(stderr, "falta el plano de prueba\n");
        return 2;
    }
    size_t n = 0;
    unsigned char *datos = leer(argv[1], &n);
    COMPROBAR(datos != NULL);
    LcDrawing *p = lc_open_bytes(datos, n, &err);
    free(datos);
    COMPROBAR(p != NULL);
    if (!p) {
        fprintf(stderr, "%s\n", err.message);
        return 1;
    }
    COMPROBAR(err.code == LC_OK);

    LcInfo info;
    COMPROBAR(lc_info(p, &info) == 1);
    COMPROBAR(info.format == LC_FORMAT_DXF);
    COMPROBAR(info.version == 2000);
    COMPROBAR(strcmp(info.version_code, "AC1015") == 0);
    COMPROBAR(info.insunits == 6);
    COMPROBAR(info.has_extents == 1);
    COMPROBAR(fabs(info.ext_max[0] - 10.0) < 1e-9);

    /* Capas: «0» y «MUROS» (roja, apagada). */
    LcLayer capa;
    int vista_muros = 0;
    for (size_t i = 0; lc_layer_get(p, i, &capa); i++) {
        if (strcmp(capa.name, "MUROS") == 0) {
            vista_muros = 1;
            COMPROBAR(capa.rgb == 0xff0000);
            COMPROBAR(capa.aci == 1);
            COMPROBAR(capa.on == 0);
            COMPROBAR(capa.lineweight == 50);
        }
    }
    COMPROBAR(vista_muros);
    COMPROBAR(lc_layer_get(p, 1000, &capa) == 0);

    /* El modelo: una LINE, un CIRCLE y un INSERT del bloque PUERTA. */
    LcBlock modelo;
    COMPROBAR(lc_block_get(p, info.model_block, &modelo) == 1);
    COMPROBAR(modelo.is_model == 1);
    COMPROBAR(modelo.entity_count == 3);
    LcEntity e;
    COMPROBAR(lc_entity_get(p, info.model_block, 0, &e) == 1);
    COMPROBAR(strcmp(e.type_name, "LINE") == 0);
    COMPROBAR(e.has_bbox == 1);
    COMPROBAR(fabs(e.bbox_max[0] - 10.0) < 1e-9);
    COMPROBAR(lc_entity_get(p, info.model_block, 2, &e) == 1);
    COMPROBAR(strcmp(e.type_name, "INSERT") == 0);
    COMPROBAR(lc_block_index(p, "puerta") >= 0);
    char *j = lc_entity_json(p, info.model_block, 1);
    COMPROBAR(j != NULL && strstr(j, "Circulo") != NULL);
    lc_string_free(j);
    char *todo = lc_to_json(p);
    COMPROBAR(todo != NULL && strstr(todo, "MUROS") != NULL);
    lc_string_free(todo);
    /* Exportar a DXF R12 y volver a leerlo. */
    char *r12 = lc_to_dxf(p);
    COMPROBAR(r12 != NULL && strstr(r12, "AC1009") != NULL);
    LcDrawing *p2 = lc_open_bytes((const uint8_t *)r12, strlen(r12), &err);
    COMPROBAR(p2 != NULL);
    LcInfo info2;
    COMPROBAR(lc_info(p2, &info2) == 1 && info2.version == 12);
    lc_free(p2);
    lc_string_free(r12);

    /* Teselado: con la capa apagada no sale la LINE de MUROS. */
    LcMesh *m = lc_tessellate(p, NULL, &err);
    COMPROBAR(m != NULL);
    size_t trazos = lc_mesh_polyline_count(m);
    COMPROBAR(trazos == 2); /* el circulo y la linea del bloque */
    LcPolyline pl;
    size_t puntos = 0;
    for (size_t i = 0; lc_mesh_polyline_get(m, i, &pl); i++) {
        COMPROBAR(pl.point_count >= 2);
        puntos += pl.point_count;
    }
    COMPROBAR(puntos == lc_mesh_point_count(m));
    double mn[2], mx[2];
    COMPROBAR(lc_mesh_bounds(m, mn, mx) == 1);
    double vmin[2] = {-100, -100}, vmax[2] = {100, 100};
    uint32_t idx[8];
    COMPROBAR(lc_mesh_visible(m, vmin, vmax, 10.0, 0, 0, idx, 8) == trazos);
    /* De muy lejos, moviendose, lo diminuto no se pinta. */
    COMPROBAR(lc_mesh_visible(m, vmin, vmax, 0.001, 1, 3, idx, 8) == 0);
    LcMesh *grueso = lc_mesh_simplified(m, 1.0);
    COMPROBAR(grueso != NULL);
    COMPROBAR(lc_mesh_point_count(grueso) <= lc_mesh_point_count(m));
    size_t largo = 0;
    uint8_t *b = lc_mesh_pack(m, &largo);
    COMPROBAR(b != NULL && largo > 32 && memcmp(b, "LCM1", 4) == 0);
    lc_buffer_free(b, largo);
    lc_mesh_free(grueso);
    lc_mesh_free(m);

    /* Con las capas ocultas, sale tambien la de MUROS. */
    LcTessOptions o;
    memset(&o, 0, sizeof o);
    o.include_hidden_layers = 1;
    o.hatch_patterns = 1;
    m = lc_tessellate(p, &o, &err);
    COMPROBAR(lc_mesh_polyline_count(m) == 3);
    lc_mesh_free(m);

    /* 3D: el CIRCLE con espesor 3 es un tubo. */
    LcModel3d *m3 = lc_model3d(p, NULL, &err);
    COMPROBAR(m3 != NULL);
    LcModel3dInfo i3;
    COMPROBAR(lc_model3d_info(m3, &i3) == 1);
    COMPROBAR(i3.mesh_count == 1 && i3.placed_count == 1 && i3.triangle_count > 8);
    COMPROBAR(i3.has_bbox == 1 && i3.bbox_max[2] > 2.99 && i3.bbox_max[2] < 3.01);
    LcMesh3d ma;
    COMPROBAR(lc_model3d_mesh_get(m3, 0, &ma) == 1 && ma.vertex_count > 0 && ma.positions != NULL);
    COMPROBAR(lc_model3d_mesh_get(m3, 1, &ma) == 0);
    LcPlaced3d pc;
    COMPROBAR(lc_model3d_placed_get(m3, 0, &pc) == 1 && strcmp(pc.entity_type, "CIRCLE") == 0);
    COMPROBAR(pc.matrix[0] == 1.0 && pc.matrix[4] == 1.0);
    size_t l3 = 0;
    uint8_t *b3 = lc_model3d_pack(m3, &l3);
    COMPROBAR(b3 != NULL && l3 > 64 && memcmp(b3, "LC3D", 4) == 0);
    lc_buffer_free(b3, l3);
    lc_model3d_free(m3);
    /* La malla de una entidad sola, en sus coordenadas: alguna la tiene y las que no dan NULL sin error. */
    LcInfo inf3;
    COMPROBAR(lc_info(p, &inf3) == 1);
    size_t con_malla = 0;
    for (size_t b = 0; b < inf3.block_count; b++) {
        LcEntity en;
        for (size_t k = 0; lc_entity_get(p, b, k, &en); k++) {
            LcEntityMesh3d *em = lc_entity_mesh3d(p, b, k, NULL, &err);
            COMPROBAR(err.code == LC_OK);
            if (!em) continue;
            LcMesh3d mm;
            uint32_t caras[3];
            COMPROBAR(lc_entity_mesh3d_get(em, &mm, caras) == 1 && mm.index_count >= 3 && mm.positions != NULL);
            con_malla++;
            lc_entity_mesh3d_free(em);
        }
    }
    COMPROBAR(con_malla >= 1);
    COMPROBAR(lc_entity_mesh3d(p, 99999, 0, NULL, &err) == NULL && err.code == LC_ERR_INVALID_ARGUMENT);
    lc_entity_mesh3d_free(NULL);

    lc_free(p);
    if (fallos) {
        fprintf(stderr, "%d fallos\n", fallos);
        return 1;
    }
    printf("prueba en C: bien\n");
    return 0;
}
