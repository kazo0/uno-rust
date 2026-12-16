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

/* Declared, not linked: the generic surface uses only scalars and pointers. */
int uno_smoke_fingerprint_matches(void) { return uno_api_fingerprint() == UNO_API_FINGERPRINT; }

int uno_smoke_grid_row_kind(void) {
    return uno_property_value_kind(UNO_TYPE_GRID, UNO_PROP_GRID_ROW) == UNO_VALUE_KIND_I32;
}

int uno_smoke_type_name(char *buf, size_t len) {
    return uno_type_name(UNO_TYPE_UIELEMENT, (uint8_t *)buf, len) >= UNO_OK && uno_type_count() > 0u;
}
