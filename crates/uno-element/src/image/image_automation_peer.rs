//! `Microsoft.UI.Xaml.Automation.Peers.ImageAutomationPeer`: the peer `Image.OnCreateAutomationPeer`
//! returns (CTRL-01, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ImageAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Image_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ImageAutomationPeer
//!
//! - `GetClassNameCore` is `"Image"` and `GetAutomationControlTypeCore` is
//!   `AutomationControlType.Image` (ImageAutomationPeer_Partial.cpp:42-54).
//! - `GetNameCore`/`GetFullDescriptionCore` (:56-98) fall back to the source's title and
//!   description (`CImage::GetTitle`/`GetDescription`, image.cpp:193-211) when the
//!   FrameworkElementAutomationPeer result is empty. Only `CSvgImageSource` overrides
//!   `CImageSource::GetTitle`/`GetDescription` (imagesource.h:157 returns null); the port has no
//!   SVG source, so the fallback is always empty and the FrameworkElementAutomationPeer results
//!   stand unchanged (no override is installed).
//! - The constructor needs an owner (`CreateInstanceWithOwner`), so the type is not registered
//!   for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_IMAGEAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};

/// `AutomationControlType.Image`.
const CONTROL_TYPE_IMAGE: i64 = 6;

static IMAGE_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static IMAGE_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IMAGEAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&IMAGE_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetClassNameCore` (ImageAutomationPeer_Partial.cpp:42-47).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Image".to_owned())
}

/// `GetAutomationControlTypeCore` (ImageAutomationPeer_Partial.cpp:49-54).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_IMAGE)
}

/// `Image::OnCreateAutomationPeer` (Image_Partial.cpp:22-46): a new `ImageAutomationPeer` owned
/// by `image`.
pub(super) fn on_create_automation_peer(
    image: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        image,
        &IMAGE_AUTOMATION_PEER_VTABLE,
    ))
}
