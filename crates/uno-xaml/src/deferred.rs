//! Deferred instantiation in the loader (TMPL-06): `x:Load` and `x:DeferLoadStrategy`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/deferral/DeferredElementCustomWriter.cpp
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/XamlFileGenerator.cs
//!
//! `x:Load="False"` or `x:DeferLoadStrategy="Lazy"` on a FrameworkElement puts an
//! `ElementStub` in the tree instead of the element (Uno `TryGenerateDeferedLoadStrategy`).
//! The element's IR subtree, with the deferral directives removed, becomes the stub's content
//! builder: a `TemplateFactory` whose context is the subtree, never a closure. Nothing in the
//! subtree is created at load time. It is validated at load, as template content is, so a
//! later materialize cannot fail on an unknown type.
//!
//! The stub takes the element's `x:Name`, so `FindName` finds the stub and materializes it.
//! When the subtree is replayed, the name moves from the stub to the real element, and names
//! inside the subtree register in the same namescope the stub's name was in: the document
//! root's, or the templated parent's template namescope.
//!
//! The rules come from the WinUI XAML compiler, as Uno's generator applies them:
//! - `x:Load` needs an `x:Name` (WMC0907).
//! - `x:Load` cannot be on a root element: a document, template or dictionary-entry root
//!   (WMC0913).
//! - A non-FrameworkElement ignores the deferral.
//! - `x:Load="True"` loads normally.
//!
//! The runtime loader cannot evaluate `x:Load="{x:Bind ...}"`; the compiler (phase 9) does.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_element::element_stub::ElementStub;
use uno_element::{Border, TemplateContext, TemplateFactory};
use uno_meta::metadata_api::{self, TypeIndex};
use uno_meta::tables::TYPE_FRAMEWORKELEMENT;
use uno_props::namescope::{self, TemplateNamescope};
use uno_props::{DependencyObject, Value};

use crate::loader::XamlError;
use crate::node::DirectiveKind;
use crate::object_writer::{
    DocumentInfo, Env, ObjectNode, build_value, record_deferred_error, register_name, validate,
    validate_events,
};

/// What a stub replays: the deferred element and the context it was loaded in.
struct DeferredRecipe {
    doc: Rc<DocumentInfo>,
    node: ObjectNode,
    /// The namescope owner of the document (weak: the owner holds the stub).
    root: Option<Weak<DependencyObject>>,
    inline_page: Option<Weak<DependencyObject>>,
    /// The resource dictionaries around the element at load time, nearest last.
    scope: Vec<Weak<DependencyObject>>,
    target_type: Option<TypeIndex>,
}

/// Whether `node` asks for deferral: `Ok(true)` for `x:Load="False"` or
/// `x:DeferLoadStrategy="Lazy"`.
fn is_deferred(node: &ObjectNode, doc: &DocumentInfo) -> Result<bool, XamlError> {
    let lazy = node
        .directive(DirectiveKind::DeferLoadStrategy)
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("lazy"));
    let Some((_, load, pos)) = node.directives.iter().find(|(kind, ..)| *kind == DirectiveKind::Load)
    else {
        return Ok(lazy);
    };
    if node.directive(DirectiveKind::Name).is_none() {
        return Err(doc.error(*pos, "Element must have x:Name attribute specified since it uses x:Load."));
    }
    match load.trim() {
        value if value.eq_ignore_ascii_case("false") => Ok(true),
        value if value.eq_ignore_ascii_case("true") => Ok(lazy),
        value if value.starts_with('{') => Err(doc.error(*pos, "x:Load with a markup extension needs the XAML compiler")),
        value => Err(doc.error(*pos, format!("'{value}' is not a valid x:Load value"))),
    }
}

/// The root-element rule (WMC0913) for a subtree root: a template's content, a dictionary
/// entry or a document root.
pub(crate) fn check_not_root(node: &ObjectNode, doc: &DocumentInfo) -> Result<(), XamlError> {
    match node.directives.iter().find(|(kind, ..)| *kind == DirectiveKind::Load) {
        Some((_, _, pos)) => Err(doc.error(
            *pos,
            "x:Load cannot be used on the root of a Page, User Control or DataTemplate, or direct children of a Resource Dictionary",
        )),
        None => Ok(()),
    }
}

/// Builds an `ElementStub` for a deferred element, or `None` when `node` loads normally.
pub(crate) fn build_stub(
    node: &ObjectNode,
    ty: TypeIndex,
    env: &mut Env<'_>,
) -> Result<Option<Strong<DependencyObject>>, XamlError> {
    if !is_deferred(node, &env.doc)? {
        return Ok(None);
    }
    if env.root.is_none() {
        check_not_root(node, &env.doc)?;
    }
    if !metadata_api::is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), ty) {
        return Ok(None);
    }
    let mut deferred = node.clone();
    deferred
        .directives
        .retain(|(kind, ..)| !matches!(kind, DirectiveKind::Load | DirectiveKind::DeferLoadStrategy));
    // Embedded theme data drops an element of an unported type here too: without this the whole
    // deferred part is lost (`ExpandCollapseChevron` of NavigationViewItemPresenter).
    validate(&deferred, &env.doc, env.doc.drop_unresolved_entries)?;
    validate_events(&deferred, &env.doc)?;
    let recipe: Rc<dyn std::any::Any> = Rc::new(DeferredRecipe {
        doc: env.doc.clone(),
        node: deferred,
        root: env.root.as_ref().map(Strong::downgrade),
        inline_page: env.inline_page.as_ref().map(Strong::downgrade),
        scope: env.scope.iter().map(Strong::downgrade).collect(),
        target_type: env.target_type,
    });
    let stub = ElementStub::create_with_builder(TemplateFactory::with_context(replay_deferred, recipe));
    if let Some(name) = node.directive(DirectiveKind::Name) {
        register_name(&stub, name, node, env)?;
    }
    Ok(Some(stub))
}

/// The content builder of every XAML stub: replays the deferred element. Errors are reported
/// through `take_deferred_errors`, as for template replay.
fn replay_deferred(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let Some(recipe) = cx.ctx().cloned().and_then(|c| c.downcast::<DeferredRecipe>().ok()) else {
        // Only `build_stub` creates this builder, always with a `DeferredRecipe`.
        return Border::create();
    };
    let root = recipe.root.as_ref().and_then(Weak::upgrade);
    let inline_page = recipe.inline_page.as_ref().and_then(Weak::upgrade);
    let templated_parent = cx.templated_parent().cloned();
    // The stub held the element's name; the real element registers it again.
    if let Some(name) = recipe.node.directive(DirectiveKind::Name) {
        match (&templated_parent, &root) {
            (Some(owner), _) => {
                TemplateNamescope::new(owner).unregister_name(name);
            }
            (None, Some(owner)) => {
                namescope::unregister_name(owner, name);
                if let Some(page) = &inline_page {
                    namescope::unregister_name(page, name);
                }
            }
            (None, None) => {}
        }
    }
    let mut env = Env {
        doc: recipe.doc.clone(),
        root,
        inline_page,
        scope: recipe.scope.iter().filter_map(Weak::upgrade).collect(),
        target_type: recipe.target_type,
        template: templated_parent.is_some().then_some(cx),
    };
    match build_value(&recipe.node, &mut env) {
        Ok(Value::Object(element)) => element,
        Ok(_) => {
            record_deferred_error(env.doc.error(recipe.node.pos, "a deferred element must be an object"));
            Border::create()
        }
        Err(error) => {
            record_deferred_error(error);
            Border::create()
        }
    }
}
