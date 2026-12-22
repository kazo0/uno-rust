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
    int wakes;
    int frame_requests;
    uint64_t frame_window;
    int posted_ran;
} host_loop_state;

static void loop_wake(void *ctx) {
    host_loop_state *state = (host_loop_state *)ctx;
    state->wakes++;
}

static void loop_request_frame(void *ctx, uint64_t window) {
    host_loop_state *state = (host_loop_state *)ctx;
    state->frame_requests++;
    state->frame_window = window;
}

static void loop_posted_work(void *ctx) {
    host_loop_state *state = (host_loop_state *)ctx;
    state->posted_ran++;
}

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

    /* 06-09 gave Button a vtable (the minimal ButtonBase/Button) and 08-03 Slider; CalendarView
     * (Tier 3) is still table-only. */
    const char *button_name = "Microsoft.UI.Xaml.Controls.Button";
    uint64_t button = 0;
    st = uno_create_by_name((const uint8_t *)button_name, strlen(button_name), &button);
    check("button_activatable", st == UNO_OK && button != 0);
    if (button != 0) {
        check("release_button", uno_release(button) == UNO_OK);
    }

    const char *calendar_view_name = "Microsoft.UI.Xaml.Controls.CalendarView";
    uint64_t calendar_view = 0;
    st = uno_create_by_name((const uint8_t *)calendar_view_name, strlen(calendar_view_name),
                            &calendar_view);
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

    /* Host loop (ABI-05): services table, window, input, frame, post, next-wake and errors. */
    host_loop_state loop = {0, 0, 0, 0};
    st = uno_init(loop_wake, NULL, &loop);
    check("host_loop_init", st == UNO_OK);

    UnoHostServices services;
    memset(&services, 0, sizeof(services));
    services.size = (uint32_t)sizeof(UnoHostServices);
    services.abi_version = 1;
    services.ctx = &loop;
    services.request_frame = loop_request_frame;
    st = uno_host_services_install(&services);
    check("host_loop_services_install", st == UNO_OK);

    uint64_t next_wake = 0;
    st = uno_next_wake(&next_wake);
    check("host_loop_next_wake_idle", st == UNO_OK && next_wake == UINT64_MAX);

    uint64_t window = 0;
    st = uno_window_create(200.0, 100.0, 1.0, &window);
    check("host_loop_window_create", st == UNO_OK && window != 0);

    uint64_t host_border = 0;
    uint64_t host_brush = 0;
    st = uno_create(UNO_TYPE_BORDER, &host_border);
    check("host_loop_create_border", st == UNO_OK && host_border != 0);
    st = uno_create(UNO_TYPE_SOLIDCOLORBRUSH, &host_brush);
    check("host_loop_create_brush", st == UNO_OK && host_brush != 0);
    st = uno_set_object(host_border, UNO_PROP_BORDER_BACKGROUND, host_brush);
    check("host_loop_set_background", st == UNO_OK);
    st = uno_window_set_content(window, host_border);
    check("host_loop_set_content", st == UNO_OK);
    /* Drain the deferred Loaded raise before checking the idle/pending wake states. */
    st = uno_pump(0, NULL);
    check("host_loop_initial_pump", st == UNO_OK);

    UnoInputEvent resize;
    memset(&resize, 0, sizeof(resize));
    resize.size = (uint32_t)sizeof(UnoInputEvent);
    resize.kind = UNO_INPUT_RESIZE;
    resize.width = 300.0;
    resize.height = 150.0;
    int32_t handled = -1;
    st = uno_window_input(window, &resize, &handled);
    check("host_loop_resize_input", st == UNO_OK && handled == 0);
    check("host_loop_request_frame_after_resize",
          loop.frame_requests == 1 && loop.frame_window == window);

    int32_t needs_frame = -1;
    st = uno_window_frame(window, 0, &needs_frame);
    check("host_loop_frame", st == UNO_OK && needs_frame == 0);
    double host_width = 0.0;
    st = uno_get_f64(host_border, UNO_PROP_FRAMEWORKELEMENT_ACTUALWIDTH, &host_width);
    check("host_loop_actual_width", st == UNO_OK && host_width == 300.0);

    UnoInputEvent down;
    memset(&down, 0, sizeof(down));
    down.size = (uint32_t)sizeof(UnoInputEvent);
    down.kind = UNO_INPUT_POINTER_DOWN;
    down.device = 2;
    down.pointer_id = 1;
    down.x = 10.0;
    down.y = 10.0;
    down.flags = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON | UNO_INPUT_FLAG_PRIMARY;
    down.update_kind = 1;
    st = uno_window_input(window, &down, &handled);
    check("host_loop_pointer_down", st == UNO_OK);

    UnoInputEvent up = down;
    up.kind = UNO_INPUT_POINTER_UP;
    up.flags = UNO_INPUT_FLAG_PRIMARY;
    up.update_kind = 2;
    st = uno_window_input(window, &up, &handled);
    check("host_loop_pointer_up", st == UNO_OK);

    st = uno_post(loop_posted_work, &loop);
    check("host_loop_post", st == UNO_OK && loop.posted_ran == 0);
    st = uno_next_wake(&next_wake);
    check("host_loop_next_wake_pending", st == UNO_OK && next_wake == 0);
    st = uno_pump(0, NULL);
    check("host_loop_pump_runs_posted", st == UNO_OK && loop.posted_ran == 1);
    st = uno_next_wake(&next_wake);
    check("host_loop_next_wake_after_pump", st == UNO_OK && next_wake == UINT64_MAX);

    uint8_t err[256];
    UnoInputEvent bad_size = resize;
    bad_size.size = (uint32_t)(sizeof(UnoInputEvent) - 1);
    st = uno_window_input(window, &bad_size, &handled);
    int32_t err_len = uno_last_error(err, sizeof(err));
    check("host_loop_bad_size_rejected", st < 0 && err_len > 0);

    const uint8_t bad_utf8[2] = {0xFF, 0xFE};
    UnoInputEvent bad_text = down;
    bad_text.kind = UNO_INPUT_CHARACTER;
    bad_text.text = bad_utf8;
    bad_text.text_len = sizeof(bad_utf8);
    st = uno_window_input(window, &bad_text, &handled);
    err_len = uno_last_error(err, sizeof(err));
    check("host_loop_bad_utf8_rejected", st < 0 && err_len > 0);

    st = uno_host_services_install(NULL);
    check("host_loop_services_clear", st == UNO_OK);

    st = uno_window_destroy(window);
    check("host_loop_window_destroy", st == UNO_OK);
    st = uno_window_input(window, &resize, &handled);
    check("host_loop_destroyed_window_rejected", st == UNO_ERR_STALE_HANDLE);

    check("host_loop_release",
          uno_release(host_border) == UNO_OK && uno_release(host_brush) == UNO_OK);

    return failures == 0 ? 0 : 1;
}
