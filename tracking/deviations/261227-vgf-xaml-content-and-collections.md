kind: behaviour
files: crates/uno-xaml/src/object_writer.rs, crates/uno-element/src/commands/command_bar.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBarElementCollection_Partial.cpp:160
reason: PrimaryCommands and SecondaryCommands of a CommandBar take any DependencyObject, so a TextBlock written directly inside a CommandBar loads and is laid out among the commands. WinUI refuses an item that is no ICommandBarElement (ValidateItem). The property elements took such an item before quick task 261227-vgf too.
evidence: a temporary test in crates/uno-theme-fluent/tests/commands_fluent.rs, since deleted: a TextBlock after an AppBarButton is drawn

kind: behaviour
files: crates/uno-meta/src/generated.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.controls2.idl:1344
reason: The model has no content property for Hub (Sections), HubSection (ContentTemplate, line 1372) and AnimatedIcon (Source, src/controls/dev/AnimatedIcon/AnimatedIcon.idl:14). Hub and HubSection are not implemented, and AnimatedIcon has no member Source in the model.
evidence: api/model/uno-api.json; all [contentproperty] lines of the WinUI IDL were compared with it
