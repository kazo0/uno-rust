//! The popups of ComboBox and ContentDialog in a right-to-left page (CTRL-02; quick plan
//! 261227-f73). Both are in the tree, so their child lies in the mirrored space of the popup.

mod support;

use uno_base::Strong;
use uno_element::dialogs::content_dialog::ContentDialog;
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::{Control, FrameworkElement, UIElement};
use uno_props::DependencyObject;

type Element = Strong<DependencyObject>;

const NAMESPACES: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;
const FRAMES: u32 = 60;

/// The left and right edge in the window.
fn edges(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let far = matrix.offset_x + matrix.m11 * f64::from(UIElement::render_size(element).width);
    (matrix.offset_x.min(far), matrix.offset_x.max(far))
}

fn part(control: &Element, name: &str) -> Element {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("no part {name}"))
}

fn is_mirrored(element: &Element) -> bool {
    UIElement::transform_to_visual(element, None).m11 < 0.0
}

#[test]
fn the_list_of_a_combo_box_lies_under_it_and_is_mirrored() {
    for (direction, mirrored) in [("LeftToRight", false), ("RightToLeft", true)] {
        let (mut host, page) = support::load_page(
            &format!(
                r#"<Page {NAMESPACES}><Grid FlowDirection="{direction}">
    <ComboBox x:Name="Box" Width="200" Margin="50,50,0,0" HorizontalAlignment="Left" VerticalAlignment="Top">
    <ComboBoxItem x:Name="Item" Content="One" /></ComboBox></Grid></Page>"#
            ),
            (800.0, 500.0),
        );
        let combo_box = FrameworkElement::find_name(&page, "Box").expect("Box");
        ComboBox::set_is_drop_down_open(&combo_box, true).expect("open");
        host.pump_frames(FRAMES).expect("settle");
        let border = part(&combo_box, "PopupBorder");
        assert_eq!(edges(&combo_box), if mirrored { (550.0, 750.0) } else { (50.0, 250.0) });
        let (box_edges, list) = (edges(&combo_box), edges(&border));
        assert!((box_edges.0 - list.0).abs() <= 1.0 && (box_edges.1 - list.1).abs() <= 1.0, "{direction}: {list:?}");
        assert_eq!(is_mirrored(&border), mirrored, "{direction}");
    }
}

#[test]
fn a_content_dialog_covers_the_window_and_is_mirrored() {
    for (direction, mirrored) in [("LeftToRight", false), ("RightToLeft", true)] {
        let (mut host, page) = support::load_page(
            &format!(
                r#"<Page {NAMESPACES}><Grid FlowDirection="{direction}">
    <ContentDialog x:Name="Dialog" Title="Title" PrimaryButtonText="Save" CloseButtonText="Cancel" /></Grid></Page>"#
            ),
            (800.0, 500.0),
        );
        let dialog = FrameworkElement::find_name(&page, "Dialog").expect("Dialog");
        ContentDialog::show_async(&dialog).expect("show");
        host.pump_frames(FRAMES).expect("settle");
        assert_eq!(edges(&part(&dialog, "LayoutRoot")), (0.0, 800.0), "{direction}");
        let background = edges(&part(&dialog, "BackgroundElement"));
        assert!((background.0 + background.1 - 800.0).abs() <= 1.0, "{direction}: {background:?} is centred");
        let (save, cancel) = (edges(&part(&dialog, "PrimaryButton")), edges(&part(&dialog, "CloseButton")));
        assert_eq!(save.0 > cancel.0, mirrored, "{direction}: {save:?} {cancel:?}");
    }
}
