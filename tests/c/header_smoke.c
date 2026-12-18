/* Compile-only smoke test: both headers are valid C11 together.
 * The runtime equality uno_api_fingerprint() == UNO_API_FINGERPRINT is checked by
 * crates/uno-capi/tests/capi.rs; here the types and constants must agree. */
#include "uno.h"
#include "uno_generic.h"

_Static_assert(UNO_TYPE_UIELEMENT == 1u, "UIElement keeps the first type ID");
_Static_assert(UNO_PROP_UIELEMENT_OPACITY == 1u, "Opacity keeps the first member ID");
_Static_assert(UNO_API_FINGERPRINT != 0ULL, "fingerprint is set");
_Static_assert(sizeof(UNO_API_FINGERPRINT) == sizeof(uint64_t), "fingerprint is 64-bit");
_Static_assert(UNO_OK == 0, "UNO_OK keeps its SPIKE-08 value");
_Static_assert(UNO_ERR_UNKNOWN_TYPE == -1, "unknown type keeps its SPIKE-08 value");
_Static_assert(UNO_ERR_UNKNOWN_PROPERTY == -2, "unknown property keeps its SPIKE-08 value");
_Static_assert(UNO_ERR_BUFFER_TOO_SMALL == -3, "buffer too small keeps its SPIKE-08 value");
_Static_assert(UNO_ERR_NULL_POINTER == -4, "null pointer keeps its SPIKE-08 value");
_Static_assert(UNO_ERR_STALE_HANDLE == -5, "stale handle is appended");
_Static_assert(UNO_ERR_PANIC == -6, "panic status is appended");
_Static_assert(UNO_ERR_WRONG_THREAD == -7, "wrong thread status is appended");
_Static_assert(UNO_ERR_TYPE_MISMATCH == -8, "type mismatch status is appended");
_Static_assert(UNO_ERR_NOT_ACTIVATABLE == -9, "not activatable status is appended");
_Static_assert(UNO_ERR_READ_ONLY == -10, "read-only status is appended");
_Static_assert(UNO_ERR_INVALID_ARGUMENT == -11, "invalid argument status is appended");
_Static_assert(UNO_ERR_NOT_INITIALIZED == -12, "not initialised status is appended");
_Static_assert(UNO_DYNAMIC_BASE == 0x40000000u, "dynamic ID base is fixed");
_Static_assert(UNO_INPUT_RESIZE == 17u, "input kind wire discriminants are fixed");
_Static_assert(UNO_INPUT_FLAG_IN_CONTACT == 1u, "input flag bits are fixed");
_Static_assert(offsetof(UnoInputEvent, size) == 0, "size is the first member of UnoInputEvent");
_Static_assert(sizeof(((UnoHostServices *)0)->abi_version) == sizeof(uint32_t), "services carries abi_version");

/* Declared, not linked: the generic surface uses only scalars and pointers. */
int uno_smoke_fingerprint_matches(void) { return uno_api_fingerprint() == UNO_API_FINGERPRINT; }

int uno_smoke_grid_row_kind(void) {
    return uno_property_value_kind(UNO_TYPE_GRID, UNO_PROP_GRID_ROW) == UNO_VALUE_KIND_I32;
}

int uno_smoke_type_name(char *buf, size_t len) {
    return uno_type_name(UNO_TYPE_UIELEMENT, (uint8_t *)buf, len) >= UNO_OK && uno_type_count() > 0u;
}

/* Host contract (ABI-05): both wire structs and every new export compile together.
 * Declared, not linked: capi_harness.c exercises the calls at runtime. */
int uno_smoke_host_contract(UnoInputEvent *event, UnoHostServices *services, uint64_t *window,
                            int32_t *out) {
    (void)event->size;
    (void)services->abi_version;
    return uno_host_services_install(services) + uno_next_wake(window) +
           uno_post(NULL, NULL) + uno_window_create(0.0, 0.0, 1.0, window) +
           uno_window_destroy(*window) + uno_window_set_content(*window, 0) +
           uno_window_input(*window, event, out) + uno_window_frame(*window, 0, out);
}
