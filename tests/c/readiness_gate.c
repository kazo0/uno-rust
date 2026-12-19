/* Projection-readiness gate (ABI-02, ABI-04; ROADMAP Phase 6 success criterion 5).
 * Built only against the generated headers, with no Rust and no C#: a C host subclasses core
 * classes and drives them through the C ABI. Each check prints `ok <name>` or `FAIL <name>`;
 * the program exits non-zero on any FAIL. Passing is the Phase 7 go. */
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

typedef struct {
    int measures;
    double last_available_width;
} control_state;

/* UNO_SLOT_MEASURE_OVERRIDE */
static void gate_measure(void *ctx, uint64_t handle, double available_width,
                         double available_height, double *out_width, double *out_height) {
    control_state *state = (control_state *)ctx;
    (void)handle;
    (void)available_height;
    state->measures++;
    state->last_available_width = available_width;
    *out_width = 40.0;
    *out_height = 20.0;
}

int main(void) {
    check("init", uno_init(NULL, NULL, NULL) == UNO_OK);

    /* A Control subclass with a measure callback (uno_register_class, uno_class_set_callback). */
    const char *control_name = "Gate.GateControl";
    uint32_t control_type = 0;
    int32_t st = uno_register_class(UNO_TYPE_CONTROL, (const uint8_t *)control_name,
                                    strlen(control_name), &control_type);
    check("register_control_class", st == UNO_OK && control_type >= UNO_DYNAMIC_BASE);

    control_state control_cb = {0, 0.0};
    st = uno_class_set_callback(control_type, UNO_SLOT_MEASURE_OVERRIDE,
                                (void (*)(void))gate_measure, &control_cb);
    check("set_measure_callback", st == UNO_OK);

    uint64_t control = 0;
    st = uno_create(control_type, &control);
    check("create_foreign_control", st == UNO_OK && control != 0);

    /* Measure runs through the core layout pass of a host window (uno_window_frame). */
    uint64_t window = 0;
    st = uno_window_create(200.0, 100.0, 1.0, &window);
    check("window_create", st == UNO_OK && window != 0);
    check("window_set_content", uno_window_set_content(window, control) == UNO_OK);
    int32_t needs_frame = -1;
    st = uno_window_frame(window, 0, &needs_frame);
    check("window_frame", st == UNO_OK);
    check("measure_callback_invoked",
          control_cb.measures >= 1 && control_cb.last_available_width == 200.0);

    check("window_destroy", uno_window_destroy(window) == UNO_OK);
    check("release_control", uno_release(control) == UNO_OK);

    return failures == 0 ? 0 : 1;
}
