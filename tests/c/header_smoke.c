/* Compile-only smoke test: both headers are valid C11 together.
 * The runtime equality uno_api_fingerprint() == UNO_API_FINGERPRINT is asserted by
 * spikes/s08-api-model's `header_fingerprint_matches` test; here the types must agree. */
#include "uno.h"
#include "uno_generic.h"

_Static_assert(UNO_TYPE_UIELEMENT == 1u, "UIElement keeps the first type ID");
_Static_assert(UNO_PROP_UIELEMENT_OPACITY == 1u, "Opacity keeps the first member ID");
_Static_assert(UNO_API_FINGERPRINT != 0ULL, "fingerprint is set");
_Static_assert(sizeof(UNO_API_FINGERPRINT) == sizeof(uint64_t), "fingerprint is 64-bit");
_Static_assert(UNO_ERR_UNKNOWN_TYPE < 0, "status codes are negative");

/* Declared, not linked: the generic surface uses only scalars and pointers. */
int uno_smoke_fingerprint_matches(void) { return uno_api_fingerprint() == UNO_API_FINGERPRINT; }

int uno_smoke_grid_row_kind(void) {
    return uno_property_value_kind(UNO_TYPE_GRID, UNO_PROP_GRID_ROW) == UNO_VALUE_KIND_I32;
}

int uno_smoke_type_name(char *buf, size_t len) {
    return uno_type_name(UNO_TYPE_UIELEMENT, (uint8_t *)buf, len) >= UNO_OK && uno_type_count() > 0u;
}
