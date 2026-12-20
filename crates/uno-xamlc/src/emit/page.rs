use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_PAGE, TYPE_USERCONTROL};
use uno_xaml::{SchemaContext, object_writer::ObjectNode};

use super::object::Graph;
use crate::CompileError;

pub fn emit(
    root: &ObjectNode,
    schema: &SchemaContext,
    name: &str,
    class: &str,
    setup: &str,
    file: &str,
) -> Result<String, CompileError> {
    let base = match root.ty {
        Some(TypeIndex(TYPE_PAGE)) => "Page",
        Some(TypeIndex(TYPE_USERCONTROL)) => "UserControl",
        _ => return Err(schema.error(root.pos, "expected a Page or UserControl")),
    };
    let mut graph = Graph::new(file);
    graph.populate(root, schema, "page")?;
    let Graph {
        fields, init, body, ..
    } = graph;
    Ok(format!(
        r#"{helper_import}use uno_base::{{Strong, Weak}};
use uno_element::PageOverrides;
use uno_meta::metadata_api::TypeIndex;
{property_import}use uno_props::{{ClassVTable, DependencyObject}};

pub struct {class} {{
    page: Weak<DependencyObject>,
{fields}}}

impl {class} {{
    pub fn initialize_component(&mut self) {{
        let Some({binding}) = self.page.upgrade().filter(|p| uno_element::Page::component(p).is_none()) else {{ return }};
{body}    }}
}}

fn init(page: &Strong<DependencyObject>) {{
    let mut component = {class} {{
        page: page.downgrade(),
{init}    }};
    component.initialize_component();
    uno_element::Page::set_component(page, std::rc::Rc::new(component));
}}

static OVERRIDES: PageOverrides = PageOverrides {{
    initialize_component: Some(init),
    ..PageOverrides::NONE
}};

pub fn register() -> TypeIndex {{
    thread_local! {{
        static TYPE: std::cell::OnceCell<TypeIndex> = const {{ std::cell::OnceCell::new() }};
    }}
    TYPE.with(|slot| *slot.get_or_init(|| {{
{setup}        let base = uno_element::{base}::class_vtable();
        let ty = uno_meta::dynamic_metadata::register_type({name:?}, base.type_index).expect("component type");
        uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {{
            type_index: ty,
            base: Some(base),
            overrides: Some(&OVERRIDES),
            validate_set: base.validate_set,
            on_property_changed: base.on_property_changed,
            for_each_child: base.for_each_child,
            drain_class_data: base.drain_class_data,
            ..ClassVTable::EMPTY
        }})));
        ty
    }}))
}}
"#,
        binding = if body.is_empty() { "_page" } else { "page" },
        helper_import = if body.is_empty() {
            ""
        } else {
            "use super::helpers;\n"
        },
        property_import = if body.contains("PropertyIndex(") {
            "use uno_meta::metadata_api::PropertyIndex;\n"
        } else {
            ""
        }
    ))
}
