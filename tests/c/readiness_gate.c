/* Projection-readiness gate (ABI-02, ABI-04; ROADMAP Phase 6 success criterion 5).
 * Built only against the generated headers, with no Rust and no C#: a C host subclasses core
 * classes and drives them through the C ABI. Each check prints `ok <name>` or `FAIL <name>`;
 * the program exits non-zero on any FAIL. Passing is the Phase 7 go.
 *
 * Steps (C-ABI entry points in brackets):
 *   1. Application subclass launched through the core launch path
 *      [uno_register_class, uno_class_set_callback(UNO_SLOT_ON_LAUNCHED), uno_create,
 *       uno_application_start, uno_application_current, uno_application_window]
 *   2. Control subclass with measure / OnApplyTemplate callbacks and a Foreign-typed custom
 *      property, created from XAML by its host type name
 *      [uno_register_class, uno_class_set_callback, uno_register_property, uno_xaml_load,
 *       uno_set_foreign, uno_window_frame]
 *   3. ControlTemplate loaded from XAML text and set on the control
 *      [uno_xaml_load, uno_set_object(UNO_PROP_CONTROL_TEMPLATE)]
 *   4. Foreign view-model bound through DataContext
 *      [uno_create_foreign_bindable, uno_set_object(UNO_PROP_FRAMEWORKELEMENT_DATACONTEXT)]
 *   5. Button Click handled
 *      [uno_subscribe_event, uno_raise_event(UNO_EVENT_BUTTONBASE_CLICK)]
 *   6. Teardown with live counters back to their starting values: zero live handles, and the
 *      live object count equal to the count taken after launch and a warm-up frame
 *      [uno_release, uno_live_handle_count, uno_live_object_count] */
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

typedef void (*uno_callback)(void);

/* --- 1. Application subclass ------------------------------------------------------------ */

typedef struct {
    int launched;
    uint64_t launched_handle_type;
} app_state;

/* UNO_SLOT_ON_LAUNCHED */
static void gate_on_launched(void *ctx, uint64_t handle, const uint8_t *args, size_t args_len,
                             int32_t kind) {
    app_state *state = (app_state *)ctx;
    uint32_t type_id = 0;
    (void)args;
    (void)args_len;
    (void)kind;
    state->launched++;
    if (uno_object_type(handle, &type_id) == UNO_OK) {
        state->launched_handle_type = type_id;
    }
}

/* --- 2. Control subclass ---------------------------------------------------------------- */

typedef struct {
    int measures;
    int templates_applied;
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

/* UNO_SLOT_ON_APPLY_TEMPLATE */
static void gate_apply_template(void *ctx, uint64_t handle) {
    control_state *state = (control_state *)ctx;
    (void)handle;
    state->templates_applied++;
}

typedef struct {
    int releases;
} host_thing;

static void release_thing(void *ud) {
    host_thing *thing = (host_thing *)ud;
    thing->releases++;
}

/* --- 4. Foreign view-model -------------------------------------------------------------- */

typedef struct {
    const char *name;
    void (*observer)(void *);
    void *observer_ctx;
    int releases;
} view_model;

static int name_is(const uint8_t *ptr, size_t len, const char *expected) {
    return len == strlen(expected) && memcmp(ptr, expected, len) == 0;
}

static int32_t vm_get(void *ctx, const uint8_t *name, size_t name_len, int32_t *out_kind,
                      double *out_f64, const uint8_t **out_ptr, size_t *out_len) {
    view_model *vm = (view_model *)ctx;
    (void)out_f64;
    if (!name_is(name, name_len, "Name")) {
        return 1;
    }
    *out_kind = UNO_VALUE_KIND_STRING;
    *out_ptr = (const uint8_t *)vm->name;
    *out_len = strlen(vm->name);
    return 0;
}

static int32_t vm_set(void *ctx, const uint8_t *name, size_t name_len, int32_t kind,
                      double f64_value, const uint8_t *ptr, size_t len) {
    (void)ctx;
    (void)name;
    (void)name_len;
    (void)kind;
    (void)f64_value;
    (void)ptr;
    (void)len;
    return 1; /* read-only */
}

static uint64_t vm_subscribe(void *ctx, const uint8_t *name, size_t name_len,
                             void (*cb)(void *), void *cb_ctx) {
    view_model *vm = (view_model *)ctx;
    if (!name_is(name, name_len, "Name")) {
        return 0;
    }
    vm->observer = cb;
    vm->observer_ctx = cb_ctx;
    return 1;
}

static void vm_unsubscribe(void *ctx, const uint8_t *name, size_t name_len, uint64_t token) {
    view_model *vm = (view_model *)ctx;
    (void)name;
    (void)name_len;
    (void)token;
    vm->observer = NULL;
    vm->observer_ctx = NULL;
}

static void vm_release(void *ctx) {
    view_model *vm = (view_model *)ctx;
    vm->releases++;
}

/* --- 5. Click ----------------------------------------------------------------------------- */

typedef struct {
    int clicks;
    uint64_t sender;
    uint32_t event_id;
    int releases;
} click_state;

static void on_click(void *ctx, uint64_t handle, uint32_t event_id) {
    click_state *state = (click_state *)ctx;
    state->clicks++;
    state->sender = handle;
    state->event_id = event_id;
}

static void release_click(void *ctx) {
    click_state *state = (click_state *)ctx;
    state->releases++;
}

static int32_t load(const char *text, uint64_t *out) {
    return uno_xaml_load((const uint8_t *)text, strlen(text), NULL, 0, out);
}

static int string_equals(uint64_t handle, uint32_t prop, const char *expected) {
    uint8_t buf[64];
    int32_t len = uno_get_string(handle, prop, buf, sizeof(buf));
    return len >= 0 && (size_t)len == strlen(expected) && memcmp(buf, expected, (size_t)len) == 0;
}

int main(void) {
    check("init", uno_init(NULL, NULL, NULL) == UNO_OK);

    /* 1. Application subclass -> uno_application_start -> OnLaunched. */
    const char *app_name = "Gate.GateApplication";
    uint32_t app_type = 0;
    int32_t st = uno_register_class(UNO_TYPE_APPLICATION, (const uint8_t *)app_name,
                                    strlen(app_name), &app_type);
    check("register_application_class", st == UNO_OK && app_type >= UNO_DYNAMIC_BASE);
    app_state app_cb = {0, 0};
    st = uno_class_set_callback(app_type, UNO_SLOT_ON_LAUNCHED, (uno_callback)gate_on_launched,
                                &app_cb);
    check("set_on_launched", st == UNO_OK);
    uint64_t app = 0;
    check("create_application", uno_create(app_type, &app) == UNO_OK && app != 0);
    check("application_start", uno_application_start(app) == UNO_OK);
    check("on_launched_ran", app_cb.launched == 1 && app_cb.launched_handle_type == app_type);
    uint64_t current = 0;
    uint32_t current_type = 0;
    st = uno_application_current(&current);
    check("application_current",
          st == UNO_OK && current != 0 && uno_object_type(current, &current_type) == UNO_OK &&
              current_type == app_type);
    uint64_t app_window = 0;
    uint32_t window_type = 0;
    st = uno_application_window(&app_window);
    check("application_window",
          st == UNO_OK && app_window != 0 && uno_object_type(app_window, &window_type) == UNO_OK &&
              window_type == UNO_TYPE_WINDOW);
    check("release_application_refs", uno_release(current) == UNO_OK &&
                                          uno_release(app_window) == UNO_OK &&
                                          uno_release(app) == UNO_OK);

    /* The first frame of a window with content creates the thread's framework caches (theme
     * resources), which live as long as the thread, and the first text layout creates the
     * thread's shared default text brush, which does too. Run one frame with a TextBlock before
     * taking the baseline so the object count measures this scenario's objects only. */
    uint64_t warm_window = 0;
    uint64_t warm_content = 0;
    int32_t warm_frame = 0;
    check("warm_up_frame",
          uno_window_create(10.0, 10.0, 1.0, &warm_window) == UNO_OK &&
              load("<ContentControl"
                   " xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\">"
                   "<TextBlock Text=\"warm-up\" /></ContentControl>",
                   &warm_content) == UNO_OK &&
              uno_window_set_content(warm_window, warm_content) == UNO_OK &&
              uno_window_frame(warm_window, 0, &warm_frame) == UNO_OK &&
              uno_window_destroy(warm_window) == UNO_OK && uno_release(warm_content) == UNO_OK);

    /* Live counters from here on: everything created below must be gone at teardown. */
    uint64_t handles_before = uno_live_handle_count();
    uint64_t objects_before = uno_live_object_count();
    check("no_live_handles_after_launch", handles_before == 0);

    /* 2. Control subclass with callbacks and a Foreign-typed custom property. */
    const char *control_name = "Gate.GateControl";
    uint32_t control_type = 0;
    st = uno_register_class(UNO_TYPE_CONTROL, (const uint8_t *)control_name,
                            strlen(control_name), &control_type);
    check("register_control_class", st == UNO_OK && control_type >= UNO_DYNAMIC_BASE);
    control_state control_cb = {0, 0, 0.0};
    check("set_measure_callback",
          uno_class_set_callback(control_type, UNO_SLOT_MEASURE_OVERRIDE,
                                 (uno_callback)gate_measure, &control_cb) == UNO_OK);
    check("set_apply_template_callback",
          uno_class_set_callback(control_type, UNO_SLOT_ON_APPLY_TEMPLATE,
                                 (uno_callback)gate_apply_template, &control_cb) == UNO_OK);
    const char *thing_name = "HostThing";
    uint32_t thing_prop = 0;
    st = uno_register_property(control_type, (const uint8_t *)thing_name, strlen(thing_name),
                               UNO_VALUE_KIND_FOREIGN, 0, &thing_prop);
    check("register_foreign_property", st == UNO_OK && thing_prop >= UNO_DYNAMIC_BASE);

    /* The metadata provider exposes the host type to the loader: created by element name. */
    uint32_t looked_up = 0;
    st = uno_type_by_name((const uint8_t *)control_name, strlen(control_name), &looked_up);
    check("type_by_name", st == UNO_OK && looked_up == control_type);
    uint64_t control = 0;
    st = load("<local:GateControl"
              " xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\""
              " xmlns:local=\"using:Gate\" Tag=\"{Binding Name}\" />",
              &control);
    uint32_t control_actual_type = 0;
    check("xaml_creates_foreign_control",
          st == UNO_OK && control != 0 && uno_object_type(control, &control_actual_type) == UNO_OK &&
              control_actual_type == control_type);

    host_thing thing = {0};
    check("set_foreign_property",
          uno_set_foreign(control, thing_prop, &thing, release_thing) == UNO_OK);
    void *thing_back = NULL;
    check("get_foreign_property",
          uno_get_foreign(control, thing_prop, &thing_back) == UNO_OK && thing_back == &thing);

    /* 3. ControlTemplate from XAML text. */
    uint64_t template_handle = 0;
    st = load("<ControlTemplate"
              " xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\""
              " xmlns:local=\"using:Gate\" TargetType=\"local:GateControl\">"
              "<Border><TextBlock Text=\"templated\" /></Border></ControlTemplate>",
              &template_handle);
    check("xaml_load_template", st == UNO_OK && template_handle != 0);
    check("set_template", uno_set_object(control, UNO_PROP_CONTROL_TEMPLATE, template_handle) ==
                              UNO_OK);
    uint64_t bad = 0;
    st = load("<Grid", &bad);
    uint8_t err[256];
    int32_t err_len = uno_last_error(err, sizeof(err));
    check("xaml_parse_error_positioned",
          st == UNO_ERR_XAML_PARSE && err_len > 11 && memcmp(err, "<string>:1:", 11) == 0);

    /* Measure and OnApplyTemplate run through the core layout pass of a host window. */
    uint64_t window = 0;
    st = uno_window_create(200.0, 100.0, 1.0, &window);
    check("window_create", st == UNO_OK && window != 0);
    check("window_set_content", uno_window_set_content(window, control) == UNO_OK);
    int32_t needs_frame = -1;
    check("window_frame", uno_window_frame(window, 0, &needs_frame) == UNO_OK);
    check("measure_callback_invoked",
          control_cb.measures >= 1 && control_cb.last_available_width == 200.0);
    check("apply_template_callback_invoked", control_cb.templates_applied == 1);

    /* 4. Foreign view-model as DataContext; {Binding Name} on the control's Tag. */
    view_model vm = {"first", NULL, NULL, 0};
    uint64_t vm_handle = 0;
    st = uno_create_foreign_bindable(vm_get, vm_set, vm_subscribe, vm_unsubscribe, &vm,
                                     vm_release, &vm_handle);
    check("create_foreign_bindable", st == UNO_OK && vm_handle != 0);
    check("set_data_context",
          uno_set_object(control, UNO_PROP_FRAMEWORKELEMENT_DATACONTEXT, vm_handle) == UNO_OK);
    check("binding_reads_view_model", string_equals(control, UNO_PROP_FRAMEWORKELEMENT_TAG, "first"));
    check("binding_subscribed", vm.observer != NULL);
    vm.name = "second";
    if (vm.observer != NULL) {
        vm.observer(vm.observer_ctx);
    }
    check("binding_follows_host_change",
          string_equals(control, UNO_PROP_FRAMEWORKELEMENT_TAG, "second"));
    check("release_view_model_handle", uno_release(vm_handle) == UNO_OK && vm.releases == 0);

    /* 5. Button Click through the event manager. */
    uint64_t button = 0;
    check("create_button", uno_create(UNO_TYPE_BUTTON, &button) == UNO_OK && button != 0);
    click_state clicks = {0, 0, 0, 0};
    uint64_t click_token = 0;
    st = uno_subscribe_event(button, UNO_EVENT_BUTTONBASE_CLICK, on_click, &clicks,
                             release_click, &click_token);
    check("subscribe_click", st == UNO_OK && click_token != 0);
    check("raise_click", uno_raise_event(button, UNO_EVENT_BUTTONBASE_CLICK) == UNO_OK);
    check("click_handled", clicks.clicks == 1 && clicks.sender == button &&
                               clicks.event_id == UNO_EVENT_BUTTONBASE_CLICK);
    check("unsubscribe_click", uno_unsubscribe_event(button, click_token) == UNO_OK &&
                                   clicks.releases == 1);
    check("raise_click_after_unsubscribe",
          uno_raise_event(button, UNO_EVENT_BUTTONBASE_CLICK) == UNO_OK && clicks.clicks == 1);

    /* 6. Teardown: every handle released, every object freed, every host release run once. */
    check("window_destroy", uno_window_destroy(window) == UNO_OK);
    check("release_all", uno_release(button) == UNO_OK && uno_release(template_handle) == UNO_OK &&
                             uno_release(control) == UNO_OK);
    check("view_model_released_once", vm.releases == 1);
    check("foreign_property_released_once", thing.releases == 1);
    check("live_handles_zero", uno_live_handle_count() == 0);
    uint64_t objects_after = uno_live_object_count();
    if (objects_after != objects_before) {
        printf("  live objects: %llu before, %llu after\n", (unsigned long long)objects_before,
               (unsigned long long)objects_after);
    }
    check("live_objects_back_to_start", objects_after == objects_before);
    check("stale_handle_after_teardown", uno_release(control) == UNO_ERR_STALE_HANDLE);

    return failures == 0 ? 0 : 1;
}
