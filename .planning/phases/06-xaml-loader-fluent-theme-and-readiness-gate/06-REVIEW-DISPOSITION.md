---
phase: 06
review: 06-REVIEW.md
fix_report: 06-REVIEW-FIX.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "Unbounded recursion in `ResourceLoader::lookup` lets untrusted XAML overflow the stack"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "`ms_appdata::resolve` accepts backslash traversal (T-06-13 core check incomplete)"
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "`uno_host_services_install` rejects first-version tables, breaking the append-only contract"
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "`Launcher.LaunchUriAsync` passes drive paths and `file:` URIs to `ShellExecuteW(\"open\")`"
  - id: WR-03
    severity: warning
    disposition: fixed
    title: "Win32 clipboard read scans for a NUL with no bound"
  - id: WR-04
    severity: warning
    disposition: fixed
    title: "`Clipboard` mixes stale and foreign data into `GetContent`"
  - id: WR-05
    severity: warning
    disposition: skipped
    reason: "Needs a loader refactor (document-wide prefix scope in attribute values); left open for a later pass."
    title: "Prefixes in attribute values resolve against the first document-wide declaration, ignoring XML scoping"
  - id: WR-06
    severity: warning
    disposition: fixed
    title: "`ElementStub::materialize` silently fails outside `Panel` and `Border` parents; the name is lost when placement fails"
  - id: WR-07
    severity: warning
    disposition: fixed
    title: "`DEFERRED_ERRORS` grows without bound in production"
  - id: WR-08
    severity: warning
    disposition: skipped
    reason: "Owner decision needed on the ~1,900 Fluent theme keys the xaml-strict gate would then load."
    title: "The `xaml-strict` gate never materializes the Fluent entries, so its \"loads clean\" check is close to vacuous"
  - id: WR-09
    severity: warning
    disposition: fixed
    title: "The Win32 host holds the `CORE` `RefCell` borrow while app and element-tree callbacks run"
  - id: WR-10
    severity: warning
    disposition: fixed
    title: "Named arguments of custom markup extensions are not converted for enum, struct or object properties"
  - id: IN-01
    severity: info
    disposition: open
    title: "`x:Uid` suffixes are applied in nondeterministic order"
  - id: IN-02
    severity: info
    disposition: open
    title: "A `.resw` `<value>` loses text after a comment or CDATA split"
  - id: IN-03
    severity: info
    disposition: open
    title: "`map_api_error` collapses `NotFound` and `AccessDenied` into `UNO_ERR_INVALID_ARGUMENT`"
  - id: IN-04
    severity: info
    disposition: open
    title: "Impossible-state guard: recipe downcast fallbacks build a placeholder `Border`"
  - id: IN-05
    severity: info
    disposition: open
    title: "`uno_theme_fluent::install` registers a duplicate package provider on retry after a failed load"
  - id: IN-06
    severity: info
    disposition: open
    title: "`ButtonBase` marks every pointer release as handled, even without a tracked press"
  - id: IN-07
    severity: info
    disposition: open
    title: "`Window::is_window` and `Application::start_with_object` edge cases"
---
