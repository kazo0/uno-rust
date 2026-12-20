use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_PAGE, TYPE_USERCONTROL};
use uno_xaml::{SchemaContext, object_writer::ObjectNode};

use super::object::Graph;
use crate::CompileError;

/// Applications and dictionaries own class data but have no PageOverrides slot.
/// Their registered factory initializes the allocated subclass directly.
pub(super) fn non_visual(
    root: &ObjectNode,
    schema: &SchemaContext,
    name: &str,
    class: &str,
    setup: &str,
    file: &str,
) -> Result<String, CompileError> {
    let mut graph = Graph::new(file);
    let base = if super::resources::is_dictionary(root) {
        graph.dictionary_body(root, schema, "page")?;
        "ResourceDictionary"
    } else {
        graph.stamp(root, "page");
        graph.populate(root, schema, "page")?;
        "Application"
    };
    if !graph.fields.is_empty() {
        return Err(schema.error(root.pos, "named component fields require a visual root"));
    }
    let mut code = String::from(
        "use uno_base::Strong;\nuse uno_props::{ClassVTable, DependencyObject};\nuse uno_meta::metadata_api::TypeIndex;\n",
    );
    if graph.body.contains("helpers::") {
        code.push_str("use super::helpers;\n");
    }
    if graph.body.contains("PropertyIndex(") {
        code.push_str("use uno_meta::metadata_api::PropertyIndex;\n");
    }
    let body = graph.body;
    code.push_str(&format!(r#"
pub struct {class};

impl {class} {{
    fn create(ty: TypeIndex) -> Strong<DependencyObject> {{
        let class = uno_element::find_vtable(ty).expect("compiled class");
        let obj = uno_styling::{base}::create_subclass(class);
        populate(&obj);
        obj
    }}
}}

pub(super) fn populate(target: &Strong<DependencyObject>) {{
        let page = target.clone();
{body}}}

pub fn register() -> TypeIndex {{
    thread_local! {{
        static TYPE: std::cell::OnceCell<TypeIndex> = const {{ std::cell::OnceCell::new() }};
    }}
    TYPE.with(|slot| *slot.get_or_init(|| {{
{setup}        let base = uno_styling::{base}::class_vtable();
        let ty = uno_meta::dynamic_metadata::register_type({name:?}, base.type_index).expect("component type");
        uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {{
            type_index: ty,
            base: Some(base),
            create: Some({class}::create),
            drain_class_data: base.drain_class_data,
            ..ClassVTable::EMPTY
        }})));
        ty
    }}))
}}
"#));
    Ok(code)
}

pub fn emit(
    root: &ObjectNode,
    schema: &SchemaContext,
    name: &str,
    class: &str,
    setup: &str,
    file: &str,
    methods: &crate::code_behind::Methods,
) -> Result<String, CompileError> {
    let base = match root.ty {
        Some(TypeIndex(TYPE_PAGE)) => "Page",
        Some(TypeIndex(TYPE_USERCONTROL)) => "UserControl",
        _ => return Err(schema.error(root.pos, "expected a Page or UserControl")),
    };
    let mut graph = Graph::new(file);
    graph.component = Some((class, methods));
    if root.directive(uno_xaml::DirectiveKind::Class).is_some() {
        graph.stamp(root, "page");
    }
    graph.populate(root, schema, "page")?;
    let (connect, attach) = super::events::connection(&graph);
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
{connect}}}

fn init(page: &Strong<DependencyObject>) {{
    let mut component = {class} {{
        page: page.downgrade(),
{init}    }};
    component.initialize_component();
{attach}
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
        helper_import = if !body.contains("helpers::") && connect.is_empty() {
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
