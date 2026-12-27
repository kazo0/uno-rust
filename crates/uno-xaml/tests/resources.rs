//! Resource-loading suite (RES-07): `x:Uid` expansion from `.resw`, `ms-resource:` values and
//! `ms-appx:///` assets, all read through the package provider.

use std::ffi::c_void;

use uno_element::TextBlock;
use uno_imaging::{PackagePath, install_package_provider};
use uno_props::Value;
use uno_xaml::XamlReader;

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

const NEUTRAL: &str = r#"<root>
  <data name="Title.Text"><value>Hello</value></data>
  <data name="Title.Content"><value>not a TextBlock member</value></data>
  <data name="Title.Width"><value>120</value></data>
  <data name="Label.AutomationProperties.Name"><value>Accessible</value></data>
  <data name="Label.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip"><value>Tip</value></data>
  <data name="Hint.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip"><value>From the resource</value></data>
  <data name="Greeting"><value>Hi</value></data>
</root>"#;

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "Strings/Resources.resw" => Some(NEUTRAL),
        _ => None,
    }
}

fn text_of(block: &uno_props::DependencyObject) -> String {
    match TextBlock::text(block) {
        Value::Str(text) => text.to_string(),
        other => panic!("Text is not a string: {other:?}"),
    }
}

#[test]
fn tracer_xuid_sets_text_block_text_from_resw() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" xmlns:x="{XAML}" x:Uid="Title"/>"#);
    let block = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(text_of(&block), "Hello");
}

#[test]
fn tracer_xuid_overrides_the_markup_value() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" xmlns:x="{XAML}" x:Uid="Title" Text="markup"/>"#);
    let block = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(text_of(&block), "Hello");
}

// ---- ms-resource values, x:Uid member rules, fonts (Task 2) ----

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE};
use uno_props::diagnostics::{self, DiagnosticKind};

const ASSET: &[u8] = b"png";

fn assets(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]> {
    match path.as_str() {
        "Assets/logo.png" | "Fonts/OpenSans.ttf" => Some(ASSET),
        _ => None,
    }
}

fn load(body: &str) -> uno_base::Strong<uno_props::DependencyObject> {
    install_package_provider(std::ptr::null_mut(), package);
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), assets);
    let xaml = body.replace("XMLNS", &format!(r#"xmlns="{PRESENTATION}" xmlns:x="{XAML}""#));
    XamlReader::load(&xaml, None).expect("loads")
}

#[test]
fn xuid_key_for_a_member_the_target_lacks_is_ignored_and_others_convert() {
    // `Title.Content` names no TextBlock member: ignored, as Uno. `Title.Width` converts.
    let block = load(r#"<TextBlock XMLNS x:Uid="Title"/>"#);
    assert_eq!(text_of(&block), "Hello");
    assert_eq!(block.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(120.0));
}

#[test]
fn xuid_sets_attached_and_using_qualified_members() {
    let block = load(r#"<TextBlock XMLNS x:Uid="Label"/>"#);
    let name = uno_meta::metadata_api::type_by_name("Microsoft.UI.Xaml.Automation.AutomationProperties")
        .and_then(|ty| uno_meta::metadata_api::property_by_name(ty, "Name"))
        .expect("AutomationProperties.Name");
    assert_eq!(block.get_value(name), Value::Str("Accessible".into()));
}

#[test]
fn ms_resource_attribute_resolves_through_the_resource_loader() {
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:Greeting"/>"#);
    assert_eq!(text_of(&block), "Hi");
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:///Resources/Greeting"/>"#);
    assert_eq!(text_of(&block), "Hi");
}

#[test]
fn ms_resource_file_uri_resolves_to_a_package_asset() {
    let image = load(r#"<Image XMLNS Source="ms-resource:///Files/Assets/logo.png"/>"#);
    let Value::Object(source) = image.get_value(PropertyIndex(PROP_IMAGE_SOURCE)) else {
        panic!("Image.Source is not set");
    };
    let uri = uno_imaging::BitmapImage::uri_source(&source).expect("UriSource");
    assert_eq!(uri.to_string(), "ms-appx:///Assets/logo.png");
}

#[test]
fn ms_resource_with_a_traversal_file_path_is_a_load_error() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<Image xmlns="{PRESENTATION}" Source="ms-resource:///Files/../x.png"/>"#);
    let error = XamlReader::load(&xaml, None).err().expect("refused");
    assert!(error.to_string().contains("ms-resource"), "{error}");
}

#[test]
fn missing_ms_resource_and_xuid_record_diagnostics_in_strict_mode() {
    diagnostics::set_strict(true);
    let _ = diagnostics::take_records();
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:Nope"/>"#);
    assert_eq!(text_of(&block), "", "a missing key is the empty string, as GetString");
    let _ = load(r#"<TextBlock XMLNS x:Uid="Nobody"/>"#);
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    let unresolved: Vec<_> = records.iter().filter(|r| r.kind == DiagnosticKind::ResourceUnresolved).collect();
    assert_eq!(unresolved.len(), 2, "{records:?}");
    assert_eq!(unresolved[0].key_or_path, "ms-resource:Nope");
    assert!(unresolved[0].position.is_some(), "positioned at the attribute");
}

#[test]
fn font_family_ms_appx_uri_is_checked_against_the_package() {
    diagnostics::set_strict(true);
    let _ = diagnostics::take_records();
    let _ok = load(r#"<TextBlock XMLNS FontFamily="ms-appx:///Fonts/OpenSans.ttf#Open Sans"/>"#);
    assert!(diagnostics::take_records().is_empty(), "a packaged font records nothing");
    let _missing = load(r#"<TextBlock XMLNS FontFamily="ms-appx:///Fonts/Missing.ttf#X"/>"#);
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::ResourceUnresolved);
    assert!(records[0].key_or_path.contains("Fonts/Missing.ttf"));

    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" FontFamily="ms-appx:///../Fonts/x.ttf#X"/>"#);
    let error = XamlReader::load(&xaml, None).err().expect("a traversal font URI is refused");
    assert!(error.to_string().contains("FontFamily"), "{error}");
}

// ---- Given_Image URI tests (Task 3) ----
//
// Uno's `ImageControls/When_Image.xaml` and `ImageSource_TargetNullValue.xaml` pages, loaded
// through the runtime loader. The page's `x:Class`, `x:FieldModifier` and the
// `{ThemeResource ApplicationPageBackgroundThemeBrush}` background (Fluent resources are 06-09)
// are dropped; the image files the page names are served from the package provider with
// committed test images standing in for Uno's runtime-test assets.

use std::cell::RefCell;
use std::sync::Arc;

use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, UIElement};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_imaging::{AssetLoader, BitmapImage, LoadError, complete_load, install_asset_loader, install_image_decoder};
use uno_props::namescope;
use uno_types::SizeF;

const SQUARE: &[u8] = include_bytes!("../../../tests/assets/package/Assets/square100.png");
const RECT: &[u8] = include_bytes!("../../../tests/assets/package/Assets/rect.png");

fn runtime_test_assets(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]> {
    match path.as_str() {
        "Assets/Transitive-ingredient01.png" | "Uno.UI.RuntimeTests/Assets/Transitive-ingredient01.png" => Some(SQUARE),
        "Assets/cart.png" => Some(RECT),
        _ => None,
    }
}

thread_local! {
    static REQUESTS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

/// A host loader that answers from the package provider on the next [`serve`] call.
extern "C" fn package_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    REQUESTS.with(|r| r.borrow_mut().push(request_id));
}

fn serve() {
    loop {
        let pending = REQUESTS.with(|r| std::mem::take(&mut *r.borrow_mut()));
        if pending.is_empty() {
            break;
        }
        for id in pending {
            let result = uno_imaging::request_path(id)
                .and_then(|path| uno_imaging::package_provider::lookup_bytes(&path))
                .map(Arc::from)
                .ok_or(LoadError::NotFound);
            complete_load(id, result);
        }
    }
}

extern "C" fn noop(_: *mut c_void) {}

/// Loads Uno's `When_Image` page into a laid-out content root.
fn when_image_page() -> (DispatcherQueue, Rc<ContentRoot>, uno_base::Strong<uno_props::DependencyObject>) {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks { ctx: std::ptr::null_mut(), wake: noop, request_frame: noop });
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    install_image_decoder(factory.create_image_decoder());
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), package_loader));
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), runtime_test_assets);
    let page = XamlReader::load(WHEN_IMAGE, None).expect("When_Image loads");
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 800.0 });
    root.set_root_visual(Some(page.clone())).expect("root visual");
    for _ in 0..8 {
        uno_element::update_layout(&root).expect("layout");
        serve();
        queue.pump(0).expect("pump");
    }
    uno_element::update_layout(&root).expect("layout");
    (queue, root, page)
}

use std::rc::Rc;

fn actual_height_of(page: &uno_props::DependencyObject, name: &str) -> f32 {
    let image = namescope::find_name(page, name).unwrap_or_else(|| panic!("x:Name '{name}'"));
    UIElement::render_size(&image).height
}

const WHEN_IMAGE: &str = r#"<Grid
    xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
    xmlns:d="http://schemas.microsoft.com/expression/blend/2008"
    xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"
    mc:Ignorable="d">
	<StackPanel x:Name="test" Spacing="10">
		<Border BorderBrush="Red" BorderThickness="1" Padding="2">
			<Image x:Name="explicitRelativeNonRooted">
				<Image.Source>
					<BitmapImage UriSource="Assets/Transitive-ingredient01.png" />
				</Image.Source>
			</Image>
		</Border>
		<Border BorderBrush="Red" BorderThickness="1" Padding="2">
			<Image x:Name="relativeNonRooted" Source="Assets/Transitive-ingredient01.png" />
		</Border>
		<Border BorderBrush="Red" BorderThickness="1" Padding="2">
			<Image x:Name="relativeRooted" Source="/Assets/cart.png" />
		</Border>
		<Border BorderBrush="Red" BorderThickness="1" Padding="2">
			<Image x:Name="absoluteMain" Source="ms-appx:///Assets/cart.png" />
		</Border>
		<Border BorderBrush="Red" BorderThickness="1" Padding="2">
			<Image x:Name="absoluteLocal" Source="ms-appx:///Uno.UI.RuntimeTests/Assets/Transitive-ingredient01.png" />
		</Border>
	</StackPanel>
</Grid>"#;

/// Given_Image.cs:238-249.
#[test]
fn when_explicit_bitmap_image_relative_non_rooted() {
    let (_queue, _root, page) = when_image_page();
    assert!(actual_height_of(&page, "explicitRelativeNonRooted") > 0.0);
}

/// Given_Image.cs:253-263.
#[test]
fn when_relative_non_rooted() {
    let (_queue, _root, page) = when_image_page();
    assert!(actual_height_of(&page, "relativeNonRooted") > 0.0);
}

/// Given_Image.cs:267-277.
#[test]
fn when_relative_rooted() {
    let (_queue, _root, page) = when_image_page();
    assert!(actual_height_of(&page, "relativeRooted") > 0.0);
}

/// Given_Image.cs:282-292.
#[test]
fn when_absolute_local() {
    let (_queue, _root, page) = when_image_page();
    assert!(actual_height_of(&page, "absoluteLocal") > 0.0);
}

/// Given_Image.cs:296-306.
#[test]
fn when_absolute_main() {
    let (_queue, _root, page) = when_image_page();
    assert!(actual_height_of(&page, "absoluteMain") > 0.0);
}

/// Given_Image.cs:150-159.
#[test]
fn target_null_value_is_correctly_applied() {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks { ctx: std::ptr::null_mut(), wake: noop, request_frame: noop });
    let page = XamlReader::load(IMAGE_SOURCE_TARGET_NULL_VALUE, None).expect("ImageSource_TargetNullValue loads");
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 800.0 });
    root.set_root_visual(Some(page.clone())).expect("root visual");
    uno_element::update_layout(&root).expect("layout");
    queue.pump(0).expect("pump");
    let source_uri = |name: &str| {
        let image = namescope::find_name(&page, name).unwrap_or_else(|| panic!("x:Name '{name}'"));
        let Value::Object(source) = image.get_value(PropertyIndex(PROP_IMAGE_SOURCE)) else {
            panic!("{name}.Source is not a BitmapImage");
        };
        BitmapImage::uri_source(&source).map(|uri| uri.to_string())
    };
    assert_eq!(source_uri("nameIsApplied").as_deref(), Some("ms-appx:///mypanel"));
    assert_eq!(source_uri("targetNullValueIsApplied").as_deref(), Some("ms-appx:///Assets/StoreLogo.png"));
}

/// The page root is a `Grid` here: `Page` is not activatable until phase 7.
const IMAGE_SOURCE_TARGET_NULL_VALUE: &str = r#"<Grid
    xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
	<StackPanel x:Name="mypanel" Margin="10">
		<Grid BorderBrush="Red" BorderThickness="3">
			<Image Width="100" Height="100" x:Name="nameIsApplied">
				<Image.Source>
					<Binding ElementName="mypanel" Path="Name" Mode="OneTime">
						<Binding.TargetNullValue>
							<ImageSource>/Assets/StoreLogo.png</ImageSource>
						</Binding.TargetNullValue>
					</Binding>
				</Image.Source>
			</Image>
		</Grid>
		<Grid BorderBrush="Red" BorderThickness="3">
			<Image Width="100" Height="100" x:Name="targetNullValueIsApplied">
				<Image.Source>
					<Binding ElementName="mypanel" Path="Tag" Mode="OneTime">
						<Binding.TargetNullValue>
							<ImageSource>/Assets/StoreLogo.png</ImageSource>
						</Binding.TargetNullValue>
					</Binding>
				</Image.Source>
			</Image>
		</Grid>
	</StackPanel>
</Grid>"#;

// ---- ToolTipService.ToolTip in markup and from x:Uid (11-03) ----

/// Loads a Button with `markup`, gives it keyboard focus and returns the text of the tooltip that
/// opens after the delay, with the tooltip.
fn open_by_keyboard(markup: &str) -> (Value, uno_base::Strong<uno_props::DependencyObject>) {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks { ctx: std::ptr::null_mut(), wake: noop, request_frame: noop });
    let button = load(markup);
    let tooltip = uno_element::get_actual_tool_tip(&button).expect("the loaded value registers the Button");
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 300.0 });
    root.set_root_visual(Some(button.clone())).expect("root visual");
    uno_element::update_layout(&root).expect("layout");
    assert!(UIElement::focus(&button, uno_element::FocusState::Keyboard), "keyboard focus");
    for ms in [0, 799, 800] {
        assert!(!uno_element::ToolTip::is_open(&tooltip), "closed before the delay");
        queue.pump(ms * 1_000_000).expect("pump");
    }
    assert!(uno_element::ToolTip::is_open(&tooltip), "keyboard focus opens the tooltip");
    let content = match uno_element::ContentControl::content(&tooltip) {
        Value::Object(block) => TextBlock::text(&block),
        content => content,
    };
    (content, tooltip)
}

#[test]
fn tool_tip_attribute_opens_a_tool_tip() {
    let (text, _) = open_by_keyboard(r#"<Button XMLNS ToolTipService.ToolTip="Save"/>"#);
    assert_eq!(text, Value::Str("Save".into()));
}

#[test]
fn tool_tip_property_element_opens_the_tool_tip_of_the_markup() {
    let (text, tooltip) = open_by_keyboard(
        r#"<Button XMLNS><ToolTipService.ToolTip><ToolTip Placement="Left" Content="Left tip"/></ToolTipService.ToolTip></Button>"#,
    );
    assert_eq!(text, Value::Str("Left tip".into()));
    let left = 9; // PlacementMode.Left
    assert_eq!(tooltip.get_value(PropertyIndex(uno_meta::tables::PROP_TOOLTIP_PLACEMENT)), Value::Enum(left));
}

#[test]
fn tool_tip_from_xuid_opens_a_tool_tip() {
    let (text, _) = open_by_keyboard(r#"<Button XMLNS x:Uid="Hint"/>"#);
    assert_eq!(text, Value::Str("From the resource".into()));
}
