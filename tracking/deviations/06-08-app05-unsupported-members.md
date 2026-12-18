kind: behaviour
files: crates/uno-appmodel/src/clipboard.rs, crates/uno-appmodel/src/application_data.rs, crates/uno-appmodel/src/storage_file.rs, crates/uno-appmodel/src/launcher.rs, crates/uno-appmodel/src/display_information.rs, crates/uno-appmodel/src/ui_settings.rs
upstream: uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationData.cs:93-107; uno@2644c82a6f src/Uno.WinRT/System/Launcher.cs:57; uno@2644c82a6f src/Uno.WinRT/ApplicationModel/DataTransfer/Clipboard.cs; uno@2644c82a6f src/Uno.WinRT/Storage/StorageFile.cs
reason: The APP-05 `Windows.*` subset implements the members in the approved table below. The members in the approved unsupported list return `ApiError::NotSupported("Type.Member")` in Rust and `UNO_ERR_NOT_SUPPORTED` (-13) at the C ABI with `uno_last_error` naming `Type.Member` (D-08), where WinUI/Uno either reach an OS service this port does not model or throw `NotImplementedException` (Uno's `ApplicationData.GetPublisherCacheFolder`, `SignalDataChanged`). Members not in the table are not in the API model and return `UNO_ERR_UNKNOWN_PROPERTY` from `uno_member_supported`, not -13.
evidence: `crates/uno-capi/tests/capi.rs` `every_unsupported_member_returns_not_supported_naming_type_member` checks that the model's `unsupported` flags (`uno_meta::tables::UNSUPPORTED_MEMBERS`) equal the approved list, that `uno_member_supported` returns -13 naming each member, and that each Rust implementation returns the same typed error. `crates/uno-appmodel/tests/appmodel.rs` covers the supported members headlessly.

## Decision provenance

Task 1 of plan 06-08 (a `checkpoint:decision`) was resolved as **approve-proposed**: the
proposed APP-05 member table and the UNO_ERR_NOT_SUPPORTED list are approved exactly as written
in the plan's Task 1 `<context>`.

The owner delegated this decision in `06-CONTEXT.md` → "Claude's Discretion" → "Exact member list per `Windows.*` class in the APP-05 subset". The orchestrator decided it under that delegation on 2026-12-18 while the owner was away; it is flagged for owner review.

## Approved member table (verbatim from 06-08-PLAN.md Task 1)

Proposed list (core unless noted): Clipboard — GetContent, SetContent, Clear, Flush, ContentChanged event (buffer in core; OS get/set via HostServices); DataPackage — SetText, GetTextAsync via DataPackageView, SetData, SetWebLink, SetUri, SetHtmlFormat, SetRtf, SetBitmap, RequestedOperation, Properties, GetView; ResourceLoader — GetForCurrentView, GetForViewIndependentUse, GetString, GetStringForUri (landed in 06-07); ApplicationData — Current, LocalFolder, RoamingFolder, LocalCacheFolder, TemporaryFolder, LocalSettings, RoamingSettings, Version, SignalDataChanged, GetPublisherCacheFolder; StorageFile — GetFileFromPathAsync, GetFileFromApplicationUriAsync, Name, Path, Exists, OpenAsync; Launcher — LaunchUriAsync, LaunchFileAsync (host slot); UISettings — GetColorValue, GetDisplayRange, TextScaleFactor, AnimationsEnabled (reads the Phase 4 SystemSettingsProvider); DisplayInformation — GetForCurrentView, LogicalDpi, RawPixelsPerViewPixel, ResolutionScale, ScreenWidthInRawPixels, ScreenHeightInRawPixels, CurrentOrientation, DpiChanged/OrientationChanged events (host slot); ApplicationLanguages — PrimaryLanguageOverride, Languages, ManifestLanguages.

## Approved UNO_ERR_NOT_SUPPORTED list (verbatim from 06-08-PLAN.md Task 1)

Proposed UNO_ERR_NOT_SUPPORTED members: ApplicationData.GetPublisherCacheFolder and SignalDataChanged (publisher cache/change notifications out of scope), StorageFile.OpenAsync stream surface beyond basic read (if any), Launcher.LaunchFileAsync (host slot returns NotSupported when unset), Clipboard.Flush, DisplayInformation event delivery on headless (events are no-ops, not unsupported). Anything omitted from the proposed list returns UNO_ERR_UNKNOWN_PROPERTY, not NotSupported.

## How the approved list maps to the code

| Member | Rust | C ABI | Files |
|--------|------|-------|-------|
| `ApplicationData.GetPublisherCacheFolder` | `ApiError::NotSupported("ApplicationData.GetPublisherCacheFolder")` | -13 | crates/uno-appmodel/src/application_data.rs |
| `ApplicationData.SignalDataChanged` | `ApiError::NotSupported("ApplicationData.SignalDataChanged")` | -13 | crates/uno-appmodel/src/application_data.rs |
| `StorageFile.OpenAsync` (`ReadWrite`; `Read` returns the bytes) | `ApiError::NotSupported("StorageFile.OpenAsync")` | -13 | crates/uno-appmodel/src/storage_file.rs |
| `Launcher.LaunchFileAsync` | `ApiError::NotSupported("Launcher.LaunchFileAsync")` | -13 | crates/uno-appmodel/src/launcher.rs |
| `Clipboard.Flush` | `ApiError::NotSupported("Clipboard.Flush")` | -13 | crates/uno-appmodel/src/clipboard.rs |
| `DisplayInformation` events on headless | subscribe/unsubscribe work; the headless display never changes, so they never fire (not unsupported) | n/a | crates/uno-appmodel/src/display_information.rs |

Implementation notes on the approved table:

- `Launcher.LaunchFileAsync`: the plan's note reads "host slot returns NotSupported when unset". The `HostServices` table gained no file-launch slot (the plan's slot list has none), so the member always returns NotSupported.
- `UISettings.GetDisplayRange` is not a member of `Windows.UI.ViewManagement.UISettings` in the Windows SDK or in Uno (`uno@2644c82a6f src/Uno.WinRT/UI/ViewManagement/UISettings.cs` has no such member). It is listed in the approved table verbatim above but not implemented and not added to the API model, so `uno_member_supported` reports it as an unknown member, per the table's own rule for omitted members. Flagged for owner review with the rest of the table.
- `StorageFile.Exists` is not a WinRT member either; it is a Rust convenience (`StorageFile::exists`) and is not in the API model.
- The `*Async` members return synchronously: the core never blocks and every host call returns at once.
