---
quick: 261224-tmp
type: execute
---

# Clean up api-gen test directories

Give each model test a guard that removes its generated repository on
normal return and panic. Avoid deleting existing directories on PID reuse.

This is local test infrastructure with no upstream UI counterpart.

Build and test api-gen, including cleanup on return and unwind, and check
for leftover directories after running the suite.
