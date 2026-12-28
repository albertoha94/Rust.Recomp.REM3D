# Overrides

Hand-written C that replaces game functions (3dsrecomp `RECOMP_OVERRIDE`).
Every `*.c` here is compiled into the port by `.\build.ps1 -Recompile`.

```c
#include "overrides.h"

RECOMP_OVERRIDE(0x00123456) {   /* Class::method, see build/symbols.csv */
    ...
    RETURN_TO(ctx->r[14]);
}
```

A variable that says what the game is at (not a setting, a log or a set-up mark) goes
into its file's `<file>_remember`, so save states have it: see `remember` in aim.c.

See 3dsrecomp's docs/overrides.md for the calling convention.
