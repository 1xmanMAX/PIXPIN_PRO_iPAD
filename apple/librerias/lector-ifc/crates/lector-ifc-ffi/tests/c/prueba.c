/* Prueba de la API en C de lector-ifc: ABI, errores, JSON y geometria. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "lector_ifc.h"

#define COMPROBAR(c)                                                   \
    do {                                                               \
        if (!(c)) {                                                    \
            fprintf(stderr, "fallo en la linea %d: %s\n", __LINE__, #c); \
            return 1;                                                  \
        }                                                              \
    } while (0)

int main(int argc, char **argv) {
    COMPROBAR(argc == 2);
    /* El ABI: los sizeof de C y de Rust. */
    COMPROBAR(lifc_struct_size(LIFC_STRUCT_ERROR) == sizeof(LifcError));
    COMPROBAR(lifc_struct_size(LIFC_STRUCT_OPTIONS) == sizeof(LifcOptions));
    COMPROBAR(lifc_struct_size(LIFC_STRUCT_INSTANCE) == sizeof(LifcInstance));
    COMPROBAR(lifc_struct_size(LIFC_STRUCT_ELEMENT) == sizeof(LifcElement));
    COMPROBAR(strcmp(lifc_version(), "0.1.0") == 0);

    /* Errores. */
    LifcError err;
    COMPROBAR(lifc_open_bytes((const uint8_t *)"hola", 4, &err) == NULL);
    COMPROBAR(err.code == LIFC_ERR_FORMAT && strlen(err.message) > 0);
    COMPROBAR(lifc_open_path("/no/existe.ifc", &err) == NULL && err.code == LIFC_ERR_IO);

    LifcModel *m = lifc_open_path(argv[1], &err);
    COMPROBAR(m != NULL && err.code == LIFC_OK);

    char *info = lifc_info_json(m);
    COMPROBAR(info && strstr(info, "\"esquema\":\"IFC4\""));
    lifc_string_free(info);
    char *esp = lifc_spatial_json(m);
    /* La ñ del nombre de la planta, de \X2\00F1\X0\ a UTF-8. */
    COMPROBAR(esp && strstr(esp, "Planta \xc3\xb1") && strstr(esp, "\"cota\":3.0"));
    lifc_string_free(esp);
    char *el = lifc_element_json(m, 5);
    COMPROBAR(el && strstr(el, "Ventana A") && strstr(el, "\"planta\":2"));
    lifc_string_free(el);

    LifcOptions op;
    lifc_options_default(&op);
    COMPROBAR(op.subtract_openings == 1 && op.circle_segments == 24);
    LifcGeometry *g = lifc_geometry_start(m, &op);
    lifc_free(m); /* la geometria sigue valida */
    COMPROBAR(g != NULL);
    LifcElement e;
    int n = 0, compartidas = 0;
    uint32_t malla_ventana = 0;
    while (lifc_geometry_next(g, &e) == 1) {
        n++;
        COMPROBAR(e.storey == 2 && e.has_bbox == 1 && e.instance_count == 1);
        const LifcInstance *in = &e.instances[0];
        COMPROBAR(in->vertex_count > 0 && in->index_count % 3 == 0);
        for (uint32_t k = 0; k < in->index_count; k++) COMPROBAR(in->indices[k] < in->vertex_count);
        if (strcmp(e.type_name, "IFCWINDOW") == 0) {
            COMPROBAR(in->shared == 1);
            if (malla_ventana == 0) malla_ventana = in->mesh_id;
            COMPROBAR(in->mesh_id == malla_ventana); /* la misma malla */
            compartidas++;
            /* En metros: la ventana B empieza en x = 1 - 0,4. */
            if (strcmp(e.name, "Ventana B") == 0) COMPROBAR(fabs(e.bbox[0] - 0.6) < 1e-6);
        } else {
            COMPROBAR(strcmp(e.type_name, "IFCWALL") == 0 && e.triangles == 12);
            COMPROBAR(fabs(e.bbox[5] - 2.5) < 1e-6 && fabs(in->matrix[0] - 0.001) < 1e-12);
        }
    }
    COMPROBAR(n == 3 && compartidas == 2);
    char *res = lifc_geometry_summary_json(g);
    COMPROBAR(res && strstr(res, "\"mallas_compartidas\":1"));
    lifc_string_free(res);
    lifc_geometry_free(g);
    printf("bien: %d elementos\n", n);
    return 0;
}
