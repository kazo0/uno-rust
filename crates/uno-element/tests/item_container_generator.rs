//! ItemContainerGenerator and VirtualizingPanel tests (LAYT-03): the `ItemsControl`
//! `IGeneratorHost` surface, container generation/preparation/recycling and the virtualizing
//! panel base. Tests are written from WinUI `ItemContainerGenerator_Partial.cpp` and
//! `VirtualizingPanel_Partial.cpp` (Uno has no ItemContainerGenerator tests).

mod support;

use std::rc::Rc;

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CONTENTPRESENTER;
use uno_props::Value;

use uno_element::{
    ContentPresenter, GeneratorDirection, GeneratorPosition, ItemCollection,
    ItemContainerGenerator, ItemsControl,
};

#[test]
fn tracer_generator_realizes_first_item_through_generator_host() {
    let control = ItemsControl::create();
    let items = ItemsControl::items(&control);
    ItemCollection::append(&items, Value::Str(Rc::from("Zero")));
    ItemCollection::append(&items, Value::Str(Rc::from("One")));
    ItemCollection::append(&items, Value::Str(Rc::from("Two")));

    let generator = ItemsControl::item_container_generator(&control);
    assert_eq!(
        ItemContainerGenerator::generator_position_from_index(&generator, 0),
        Some(GeneratorPosition::new(-1, 1)),
        "item 0 is the first item of an unrealized run"
    );
    assert!(
        ItemContainerGenerator::start_at(
            &generator,
            GeneratorPosition::new(-1, 0),
            GeneratorDirection::Forward,
            false
        ),
        "StartAt begins the generation loop"
    );
    let (container, newly_realized) =
        ItemContainerGenerator::generate_next(&generator).expect("item 0 container");
    assert!(newly_realized, "item 0 was unrealized before generation");
    ItemContainerGenerator::prepare_item_container(&generator, &container);
    assert!(ItemContainerGenerator::stop(&generator));

    assert_eq!(
        container.type_index(),
        TypeIndex(TYPE_CONTENTPRESENTER),
        "the default container is a ContentPresenter"
    );
    assert_eq!(
        ContentPresenter::content(&container),
        Value::Str(Rc::from("Zero")),
        "the ContentPresenter is prepared for item 0"
    );
    assert_eq!(
        ItemsControl::container_from_index(&control, 0).map(|found| found.ptr_eq(&container)),
        Some(true),
        "ContainerFromIndex(0) returns the realized container"
    );
}
