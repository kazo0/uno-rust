/* Compile-only smoke test: the generated header is valid C11. */
#include "uno.h"

_Static_assert(UNO_TYPE_UIELEMENT == 1u, "UIElement keeps the first type ID");
_Static_assert(UNO_PROP_UIELEMENT_OPACITY > 0u, "member IDs start at 1");
_Static_assert(UNO_API_FINGERPRINT != 0ULL, "fingerprint is set");

unsigned long long uno_smoke_fingerprint(void) { return UNO_API_FINGERPRINT; }
