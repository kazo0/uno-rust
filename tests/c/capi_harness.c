/* C harness for the generic ABI (ABI-01): built only against the generated headers.
 * Each check prints `ok <name>` or `FAIL <name>`; the program exits non-zero on any FAIL. */
#include "uno.h"
#include "uno_generic.h"

#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int failures = 0;

static void check(const char *name, int ok) {
    if (ok) {
        printf("ok %s\n", name);
    } else {
        printf("FAIL %s\n", name);
        failures++;
    }
}

static void on_wake(void *ctx) { (void)ctx; }
static void on_request_frame(void *ctx) { (void)ctx; }

int main(void) {
    int32_t st = uno_init(on_wake, on_request_frame, NULL);
    check("init", st == UNO_OK);

    uint64_t canvas = 0;
    st = uno_create(UNO_TYPE_CANVAS, &canvas);
    check("create_canvas", st == UNO_OK && canvas != 0);

    const char *canvas_name = "Microsoft.UI.Xaml.Controls.Canvas";
    uint64_t by_name = 0;
    st = uno_create_by_name((const uint8_t *)canvas_name, strlen(canvas_name), &by_name);
    check("create_by_name", st == UNO_OK && by_name != 0);
    if (by_name != 0) {
        check("release_by_name", uno_release(by_name) == UNO_OK);
    }

    st = uno_set_f64(canvas, UNO_PROP_UIELEMENT_OPACITY, 0.5);
    check("set_opacity", st == UNO_OK);

    double opacity = 0.0;
    st = uno_get_f64(canvas, UNO_PROP_UIELEMENT_OPACITY, &opacity);
    check("get_opacity", st == UNO_OK && opacity == 0.5);

    st = uno_release(canvas);
    check("release", st == UNO_OK);

    double after = 0.0;
    st = uno_get_f64(canvas, UNO_PROP_UIELEMENT_OPACITY, &after);
    check("stale_handle", st == UNO_ERR_STALE_HANDLE);

    return failures == 0 ? 0 : 1;
}
