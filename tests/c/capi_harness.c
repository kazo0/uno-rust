/* C harness for the generic ABI (ABI-01/03): built only against the generated headers.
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

typedef struct {
    int releases;
} host_thing;

typedef struct {
    int count;
    uint64_t handle;
    uint32_t prop;
} callback_state;

static void release_thing(void *ud) {
    host_thing *thing = (host_thing *)ud;
    thing->releases++;
}

static void on_property_changed(void *ctx, uint64_t handle, uint32_t prop_id) {
    callback_state *state = (callback_state *)ctx;
    state->count++;
    state->handle = handle;
    state->prop = prop_id;
}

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

    const char *button_name = "Microsoft.UI.Xaml.Controls.Button";
    uint64_t button = 0;
    st = uno_create_by_name((const uint8_t *)button_name, strlen(button_name), &button);
    check("not_activatable", st == UNO_ERR_NOT_ACTIVATABLE);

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

    /* Custom Foreign property, change callback and release-once semantics. */
    uint64_t object = 0;
    st = uno_create(UNO_TYPE_CANVAS, &object);
    check("create_for_foreign", st == UNO_OK && object != 0);

    const char *foreign_name = "HostThing";
    uint32_t foreign_prop = 0;
    st = uno_register_property(UNO_TYPE_CANVAS, (const uint8_t *)foreign_name,
                               strlen(foreign_name), UNO_VALUE_KIND_FOREIGN, 0,
                               &foreign_prop);
    check("register_foreign_property", st == UNO_OK && foreign_prop >= UNO_DYNAMIC_BASE);

    callback_state callbacks = {0, 0, 0};
    uint64_t token = 0;
    st = uno_subscribe_property_changed(object, foreign_prop, on_property_changed,
                                        &callbacks, NULL, &token);
    check("subscribe", st == UNO_OK && token != 0);

    host_thing first = {0};
    st = uno_set_foreign(object, foreign_prop, &first, release_thing);
    check("set_foreign", st == UNO_OK);
    check("change_callback",
          callbacks.count == 1 && callbacks.handle == object &&
          callbacks.prop == foreign_prop);

    host_thing second = {0};
    st = uno_set_foreign(object, foreign_prop, &second, release_thing);
    check("overwrite_foreign", st == UNO_OK);
    check("foreign_released_once", first.releases == 1 && second.releases == 0);
    check("change_callback_twice", callbacks.count == 2);

    void *got_ud = NULL;
    st = uno_get_foreign(object, foreign_prop, &got_ud);
    check("get_foreign", st == UNO_OK && got_ud == &second);

    st = uno_release(object);
    check("release_object", st == UNO_OK);
    check("foreign_released_on_destroy", second.releases == 1);

    /* Composition: create a compositor, build a visual tree, set brush color. */
    uint64_t compositor = 0;
    st = uno_compositor_create(&compositor);
    check("composition_compositor_create", st == UNO_OK && compositor != 0);

    uint64_t root = 0;
    uint64_t sprite = 0;
    uint64_t brush = 0;
    st = uno_composition_create(compositor, UNO_TYPE_CONTAINERVISUAL, &root);
    check("composition_create_container", st == UNO_OK && root != 0);
    st = uno_composition_create(compositor, UNO_TYPE_SPRITEVISUAL, &sprite);
    check("composition_create_sprite", st == UNO_OK && sprite != 0);
    st = uno_composition_create(compositor, UNO_TYPE_COMPOSITIONCOLORBRUSH, &brush);
    check("composition_create_color_brush", st == UNO_OK && brush != 0);

    st = uno_composition_set_vec2(sprite, UNO_PROP_VISUAL_SIZE, 16.0, 8.0);
    check("composition_set_size", st == UNO_OK);
    st = uno_composition_set_color(brush, UNO_PROP_COMPOSITIONCOLORBRUSH_COLOR, 0xFF336699u);
    check("composition_set_brush_color", st == UNO_OK);
    st = uno_composition_set_object(sprite, UNO_PROP_SPRITEVISUAL_BRUSH, brush);
    check("composition_set_brush", st == UNO_OK);
    check("composition_dp_type_mismatch",
          uno_set_f64(sprite, UNO_PROP_UIELEMENT_OPACITY, 0.5) == UNO_ERR_TYPE_MISMATCH);

    st = uno_visual_children_insert_at_top(root, sprite);
    check("composition_insert_child", st == UNO_OK);
    uint32_t child_count = 0;
    st = uno_visual_children_count(root, &child_count);
    check("composition_child_count", st == UNO_OK && child_count == 1);
    st = uno_visual_children_remove(root, sprite);
    check("composition_remove_child", st == UNO_OK);
    st = uno_visual_children_count(root, &child_count);
    check("composition_child_count_after_remove", st == UNO_OK && child_count == 0);

    check("composition_release",
          uno_release(brush) == UNO_OK && uno_release(sprite) == UNO_OK &&
              uno_release(root) == UNO_OK && uno_release(compositor) == UNO_OK);

    return failures == 0 ? 0 : 1;
}
