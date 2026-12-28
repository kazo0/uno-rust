kind: behaviour
files: crates/uno-element/src/dropdowns/combo_box.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ComboBox_Partial.cpp:329
reason: The ComboBox sets MinWidth and MinHeight of its `EditableText` part to 0 when it takes the part, so that Width and Height of 0 hide it. A `TextBoxStyle` of the app that sets MinWidth or MinHeight therefore has no effect on the part. WinUI sets no minimum, so it would honour that style and show the text box over the value.
evidence: crates/uno-theme-fluent/tests/text_input_fluent.rs a_closed_editable_combo_box_shows_its_value_once

kind: behaviour
files: crates/uno-element/src/dropdowns/combo_box.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:21358
reason: A TextBox with an explicit style that sets no minimum size keeps the minimum of 64 by 32. The built-in style of the port is the Fluent one (crates/uno-theme-fluent/corpus/Resources/Priority02/TextBox_themeresources.xaml:193-194), because generic.xaml is not vendored. The built-in TextBox style of WinUI sets no minimum. Only the text box of the ComboBox is corrected.
evidence: crates/uno-theme-fluent/tests/text_input_fluent.rs a_closed_editable_combo_box_shows_its_value_once failed with a size of 64 by 32
