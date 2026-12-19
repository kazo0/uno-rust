//! The Phase 7 stress pages (SC3, D-10): one builder for the four virtualizing item hosts, so
//! the gated small-count test (`tests/stress_small.rs`), the 100k-item runner (`bin/stress.rs`)
//! and the Win32 visual check (`uno-host-win32/examples/stress_page.rs`) all mount the same tree.
//!
//! Every page is a vertical-only ScrollViewer around an item host whose items are an
//! `ItemCollection` of strings shown through
//! `<DataTemplate><Border Height="30"><TextBlock Text="{Binding}"/></Border></DataTemplate>`:
//! an `ItemsControl` with an `ItemsStackPanel`, or an `ItemsRepeater` with a `StackLayout`,
//! `UniformGridLayout` or `FlowLayout`. The builder uses uno-element only and takes no host, so
//! any host mounts [`StressPage::root`].

use std::rc::Rc;

use uno_base::Strong;
use uno_element::repeater::{FlowLayout, ItemsRepeater, StackLayout, UniformGridLayout};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, DataTemplate, Grid, ItemCollection, ItemsControl,
    ItemsPanelTemplate, ItemsStackPanel, ModernCollectionBasePanel, Panel, ScrollContentPresenter,
    TemplateContext, TemplateFactory, TextBlock, UIElementCollection,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_TEXTBLOCK_TEXT, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};

use crate::{HeadlessHost, HostError};

/// The height of every item's Border.
pub const ITEM_HEIGHT: f64 = 30.0;
/// The Border width in the grid and flow layouts (four per line in a 400 px viewport).
pub const TILE_WIDTH: f64 = 90.0;

/// The four stress pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StressLayout {
    /// `ItemsControl` with an `ItemsStackPanel` items panel.
    ItemsStackPanel,
    /// `ItemsRepeater` with a `StackLayout`.
    RepeaterStack,
    /// `ItemsRepeater` with a `UniformGridLayout`.
    RepeaterUniformGrid,
    /// `ItemsRepeater` with a `FlowLayout`.
    RepeaterFlow,
}

impl StressLayout {
    /// All four, in record order.
    pub const ALL: [StressLayout; 4] = [
        StressLayout::ItemsStackPanel,
        StressLayout::RepeaterStack,
        StressLayout::RepeaterUniformGrid,
        StressLayout::RepeaterFlow,
    ];

    /// The command-line and record name (`items-stack-panel`, `repeater-stack`, ...).
    pub fn name(self) -> &'static str {
        match self {
            StressLayout::ItemsStackPanel => "items-stack-panel",
            StressLayout::RepeaterStack => "repeater-stack",
            StressLayout::RepeaterUniformGrid => "repeater-uniform-grid",
            StressLayout::RepeaterFlow => "repeater-flow",
        }
    }

    /// The layout named `name`, if any.
    pub fn from_name(name: &str) -> Option<StressLayout> {
        StressLayout::ALL.into_iter().find(|layout| layout.name() == name)
    }
}

/// A built stress page: the ScrollViewer root and the item host whose containers are counted.
pub struct StressPage {
    /// Which page this is.
    pub layout: StressLayout,
    /// The ScrollViewer: the page's root, mounted as window content.
    pub root: Strong<DependencyObject>,
    /// The `ItemsControl` (ItemsStackPanel page) or the `ItemsRepeater`.
    pub items_owner: Strong<DependencyObject>,
    /// The panel holding the containers: the `ItemsStackPanel` or the `ItemsRepeater` itself.
    pub items_host: Strong<DependencyObject>,
}

impl StressPage {
    /// Every container the host holds, realized or waiting for reuse.
    pub fn live_containers(&self) -> u32 {
        self.children().map_or(0, |children| UIElementCollection::size(&children))
    }

    fn children(&self) -> Option<Strong<DependencyObject>> {
        match self.layout {
            StressLayout::ItemsStackPanel => Panel::children(&self.items_host),
            _ => ItemsRepeater::children(&self.items_host),
        }
    }

    /// The containers currently showing an item.
    pub fn realized_containers(&self) -> Vec<Strong<DependencyObject>> {
        match self.layout {
            StressLayout::ItemsStackPanel => {
                let first = ModernCollectionBasePanel::first_realized_index(&self.items_host).max(0);
                let count = ModernCollectionBasePanel::realized_container_count(&self.items_host).max(0);
                (first..first + count)
                    .filter_map(|index| ItemsControl::container_from_index(&self.items_owner, index as u32))
                    .collect()
            }
            _ => {
                let Some(children) = self.children() else {
                    return Vec::new();
                };
                (0..UIElementCollection::size(&children))
                    .filter_map(|index| match UIElementCollection::get_at(&children, index) {
                        Ok(Value::Object(child)) => Some(child),
                        _ => None,
                    })
                    .filter(|child| ItemsRepeater::get_element_index(&self.items_host, child) >= 0)
                    .collect()
            }
        }
    }
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    // The stress pages set only valid values of declared properties.
    let _ = element.set_value(PropertyIndex(property), value);
}

/// The ScrollViewer template's layout: `Root` Border > Grid > `ScrollContentPresenter`.
fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let _ = cx.register_name("Root", &root);
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    let _ = cx.register_name("ScrollContentPresenter", &presenter);
    if let Some(children) = Panel::children(&grid) {
        let _ = UIElementCollection::append(&children, Value::Object(presenter));
    }
    let _ = Border::set_child(&root, Some(&grid));
    root
}

/// `<Border Height="30"><TextBlock Text="{Binding}"/></Border>`, `width` NaN = stretch.
fn item(width: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(ITEM_HEIGHT));
    if !width.is_nan() {
        set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    }
    let text = TextBlock::create();
    uno_binding::set_binding(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &uno_binding::Binding::with_path(""));
    let _ = Border::set_child(&border, Some(&text));
    border
}

fn row_item(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    item(f64::NAN)
}

fn tile_item(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    item(TILE_WIDTH)
}

/// The `ItemsPanelTemplate` recipe: returns the panel prepared by the builder.
fn the_prepared(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the stress page passes its panel as the template context")
}

/// Builds the `layout` page over `item_count` strings (`item 0`, `item 1`, ...).
pub fn build_stress_page(layout: StressLayout, item_count: usize) -> StressPage {
    let items: Vec<Value> = (0..item_count).map(|index| Value::Str(Rc::from(format!("item {index}")))).collect();
    let (items_owner, items_host) = match layout {
        StressLayout::ItemsStackPanel => {
            let panel = ItemsStackPanel::create();
            let control = ItemsControl::create();
            ItemCollection::replace_all(&ItemsControl::items(&control), items);
            let _ = ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(row_item))));
            let _ = ItemsControl::set_items_panel(
                &control,
                Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(the_prepared, Rc::new(panel.clone())))),
            );
            (control, panel)
        }
        _ => {
            let collection = ItemCollection::create();
            ItemCollection::replace_all(&collection, items);
            let (repeater_layout, template) = match layout {
                StressLayout::RepeaterStack => (StackLayout::create(), row_item as fn(&mut TemplateContext) -> _),
                StressLayout::RepeaterUniformGrid => (UniformGridLayout::create(), tile_item as _),
                _ => (FlowLayout::create(), tile_item as _),
            };
            let repeater = ItemsRepeater::create();
            let _ = ItemsRepeater::set_items_source(&repeater, Value::Object(collection));
            let _ = ItemsRepeater::set_item_template(&repeater, Some(&DataTemplate::create(TemplateFactory::new(template))));
            let _ = ItemsRepeater::set_layout(&repeater, Some(&repeater_layout));
            (repeater.clone(), repeater)
        }
    };
    let root = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    let _ = Control::set_template(&root, Some(&template));
    let _ = ContentControl::set_content(&root, Value::Object(items_owner.clone()));
    // Vertical only: Disabled / Disabled horizontally, Visible / Enabled vertically.
    set(&root, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(0));
    set(&root, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(0));
    set(&root, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&root, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(1));
    StressPage {
        layout,
        root,
        items_owner,
        items_host,
    }
}

/// Frame `frame` of `frames` of the scripted scroll: `ChangeView` (no animation) to
/// `frame / frames` of the scrollable height, then pump and render until idle on the fake clock.
pub fn scroll_frame(host: &mut HeadlessHost, page: &StressPage, frame: u32, frames: u32) -> Result<(), HostError> {
    let offset = ScrollViewer::scrollable_height(&page.root) * f64::from(frame) / f64::from(frames.max(1));
    // The offset is finite, the only case `ChangeView` rejects.
    let _ = ScrollViewer::change_view_with_animation(&page.root, None, Some(offset), None, true);
    host.run_until_idle()
}

/// The scripted scroll: frames `1..=frames` sweep the list top to bottom, calling `on_frame`
/// after each.
pub fn scripted_scroll(
    host: &mut HeadlessHost,
    page: &StressPage,
    frames: u32,
    mut on_frame: impl FnMut(u32, &StressPage),
) -> Result<(), HostError> {
    for frame in 1..=frames {
        scroll_frame(host, page, frame, frames)?;
        on_frame(frame, page);
    }
    Ok(())
}
