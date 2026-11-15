/* Un programa en C contra include/lector_rvt.h. Sale con 0 si todo va bien,
 * y con el numero de la comprobacion que fallo si no. */
#include <stdio.h>
#include <string.h>
#include "lector_rvt.h"

#define COMPROBAR(n, c) do { if (!(c)) { fprintf(stderr, "fallo %d: %s\n", n, #c); return n; } } while (0)

int main(int argc, char **argv) {
    COMPROBAR(1, argc == 2 || argc == 3);
    COMPROBAR(2, strlen(lrvt_version()) > 0);
    COMPROBAR(3, lrvt_error_size() == sizeof(LrvtError));

    LrvtError err;
    LrvtDoc *doc = lrvt_open_path(argv[1], &err);
    COMPROBAR(4, doc != NULL && err.code == LRVT_OK);
    COMPROBAR(5, lrvt_revit_version(doc) == 2024);
    COMPROBAR(6, lrvt_is_workshared(doc) == 1);
    COMPROBAR(7, lrvt_is_family(doc) == 1);

    char *j = lrvt_summary_json(doc);
    COMPROBAR(8, j != NULL && strstr(j, "\"version\":2024") != NULL);
    lrvt_string_free(j);
    j = lrvt_json(doc, LRVT_JSON_ELEMENTOS);
    COMPROBAR(9, j != NULL && strstr(j, "\"registro\":40") != NULL);
    lrvt_string_free(j);
    COMPROBAR(10, lrvt_json(doc, 1234) == NULL);

    const uint8_t *png = NULL;
    size_t n = 0;
    uint32_t w = 0, h = 0;
    COMPROBAR(11, lrvt_preview_png(doc, &png, &n, &w, &h) == 1);
    COMPROBAR(12, n > 8 && png[1] == 'P' && png[2] == 'N' && png[3] == 'G' && w == 16 && h == 9);

    size_t largo = 0;
    uint8_t *d = lrvt_inflate_stream(doc, "Partitions/67", &largo);
    COMPROBAR(13, d != NULL && largo == 270015);
    lrvt_bytes_free(d, largo);
    COMPROBAR(14, lrvt_inflate_stream(doc, "NoExiste", &largo) == NULL);
    lrvt_free(doc);

    const uint8_t basura[] = {1, 2, 3};
    COMPROBAR(15, lrvt_open_bytes(basura, sizeof basura, &err) == NULL && err.code == LRVT_ERR_NO_ES_CFB);
    COMPROBAR(16, strlen(lrvt_error_message()) > 0);
    COMPROBAR(17, lrvt_open_path("/no/existe.rvt", NULL) == NULL);
    lrvt_free(NULL);
    printf("ok\n");
    if (argc > 2) {
        LrvtDoc *m = lrvt_open_path(argv[2], &err);
        COMPROBAR(30, m != NULL);
        char *jm = lrvt_json(m, LRVT_JSON_MODELO);
        COMPROBAR(31, jm != NULL && strstr(jm, "Nivel 1") != NULL);
        lrvt_string_free(jm);
        char *je = lrvt_element_json(m, 200);
        COMPROBAR(32, je != NULL && strstr(je, "SWall") != NULL);
        lrvt_string_free(je);
        size_t nb = 0;
        uint8_t *b = lrvt_mesh_buffer(m, LRVT_DETALLE_MEDIO, &nb);
        COMPROBAR(33, b != NULL && nb > 20 && memcmp(b, "LRVM", 4) == 0);
        lrvt_bytes_free(b, nb);
        size_t ne = 0;
        uint8_t *e = lrvt_scene_buffer(m, LRVT_DETALLE_MEDIO, &ne);
        COMPROBAR(35, e != NULL && ne > 40 && memcmp(e, "LRVE", 4) == 0);
        lrvt_bytes_free(e, ne);
        COMPROBAR(36, lrvt_scene_buffer(NULL, LRVT_DETALLE_MEDIO, &ne) == NULL);
        char *ifc = lrvt_ifc(m, LRVT_DETALLE_BAJO);
        COMPROBAR(34, ifc != NULL && strstr(ifc, "IFCWALL(") != NULL);
        lrvt_string_free(ifc);
        lrvt_free(m);
    }
    return 0;
}
