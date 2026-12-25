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

pub(super) enum Body<'a> {
    Loader(String),
    Compiled(
        &'a str,
        crate::code_behind::CodeBehind,
        &'a super::object::Setters,
    ),
}

/// Bindings initialise on Loading (CSharpPagePass2.tt:300, 870-877, 990). `init` runs this before
/// the app can add a handler. The parser connects the root's plain event attributes first and asks
/// for the binding connector next (binaryformatobjectwriter.cpp:604-650), so a handler from a
/// `Loading="..."` attribute runs earlier, and one from `Loading="{x:Bind ...}"` later.
fn loading(class: &str) -> String {
    format!(
        r#"
        extern "C" fn loading(ctx: *mut std::ffi::c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {{
            let Some(owner) = helpers::events::owner::<{class}>(ctx as usize) else {{ return }};
            if !owner.__initialized.get() {{ owner.update_bindings(); }}
        }}
        if let Some(page) = this.page.upgrade() {{
            let owner = helpers::events::insert(std::rc::Rc::downgrade(this) as std::rc::Weak<dyn std::any::Any>);
            uno_element::UIElement::add_handler(&page, uno_element::FrameworkElement::LOADING, loading, owner, Some(helpers::events::release), false);
        }}
"#
    )
}

pub(super) fn emit(
    root: &ObjectNode,
    schema: &SchemaContext,
    name: &str,
    class: &str,
    setup: &str,
    file: &str,
    body: Body<'_>,
) -> Result<String, CompileError> {
    let base = match root.ty {
        Some(TypeIndex(TYPE_PAGE)) => "Page",
        Some(TypeIndex(TYPE_USERCONTROL)) => "UserControl",
        _ => return Err(schema.error(root.pos, "expected a Page or UserControl")),
    };
    let mut graph = Graph::new(file);
    let mut accessors = String::new();
    let mut implementation = String::new();
    match &body {
        Body::Loader(code) => graph.body.push_str(code),
        Body::Compiled(source, methods, setters) => {
            graph.setters = Some(setters);
            graph.component = Some((class, methods, source));
            if root.directive(uno_xaml::DirectiveKind::Class).is_some() {
                graph.stamp(root, "page");
            }
            graph.populate(root, schema, "page")?;
            (accessors, implementation) =
                crate::bind::bindable::emit(class, methods, &mut graph, schema, root.pos)?;
            let bound = !graph.bindings.is_empty();
            crate::bind::emit(
                source,
                schema,
                methods,
                class,
                &mut graph,
                &mut accessors,
                root.ty.expect("visual root"),
            )?;
            if bound {
                graph.connect.push_str(&loading(class));
            }
            let events = std::mem::take(&mut graph.connect_bound);
            graph.connect.push_str(&events);
        }
    }
    let Graph {
        mut fields,
        init,
        body,
        connect,
        needs_handlers,
        ..
    } = graph;
    let mut constructor =
        format!("    let mut component = {class} {{\n        page: page.downgrade(),\n{init}");
    if needs_handlers {
        fields.push_str("    __handlers: std::rc::Rc<dyn std::any::Any>,\n");
        constructor.push_str("        __handlers: std::rc::Rc::new(helpers::events::TemplateHandlers(owner.clone())),\n");
    }
    constructor.push_str("    };\n    component.initialize_component();\n");
    // Recipes need the weak owner while initialize_component builds the graph.
    // Ordinary handlers only need an Rc after the component has been initialized.
    if needs_handlers {
        let indented: String = constructor
            .lines()
            .map(|line| format!("    {line}\n"))
            .collect();
        constructor = format!(
            "    let component = std::rc::Rc::new_cyclic(|owner: &std::rc::Weak<{class}>| {{\n{indented}        component\n    }});\n"
        );
    } else if !connect.is_empty() {
        constructor.push_str("    let component = std::rc::Rc::new(component);\n");
    }
    let component = match (needs_handlers, connect.is_empty()) {
        (false, true) => "std::rc::Rc::new(component)",
        (true, true) => "component",
        (_, false) => "component.clone()",
    };
    constructor.push_str(&format!(
        "    uno_element::Page::set_component(page, {component});\n"
    ));
    let connect = if connect.is_empty() {
        connect
    } else {
        constructor.push_str(&format!("    {class}::connect(&component);\n"));
        format!("\n    fn connect(this: &std::rc::Rc<Self>) {{{connect}    }}\n")
    };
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
{accessors}{connect}}}
{implementation}
fn init(page: &Strong<DependencyObject>) {{
{constructor}}}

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
        helper_import = if !body.contains("helpers::")
            && !fields.contains("helpers::")
            && connect.is_empty()
        {
            ""
        } else {
            "use super::helpers;\n"
        },
        property_import = if body.contains("PropertyIndex(")
            || accessors.contains("PropertyIndex(")
            || connect.contains("PropertyIndex(")
        {
            "use uno_meta::metadata_api::PropertyIndex;\n"
        } else {
            ""
        }
    ))
}
