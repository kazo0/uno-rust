//! `Microsoft.UI.Xaml.FrameworkTemplate`: the recipe seam every template type shares (D-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Template.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TemplateNamescope.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkTemplate.cs
//! Implements: Microsoft.UI.Xaml.FrameworkTemplate
//!
//! WinUI's `CFrameworkTemplate` holds a parsed `CTemplateContent` and `LoadContent` replays it
//! against a fresh template namescope owned by the templated parent. Here the content is a
//! [`TemplateFactory`]: a plain function pointer plus an optional `Rc<dyn Any>` context (never a
//! stored closure, the binary-size rule). Phase 6's XAML loader and Phase 9's compiler both
//! produce this shape. The recipe receives a [`TemplateContext`] carrying the templated parent,
//! the template namescope, the resource scope captured where the template was defined (04-02)
//! and the helpers a recipe needs: `register_name`, `template_bind` and
//! `set_visual_state_groups`.
//!
//! `template_bind` only records the binding: bindings attach after the instantiated tree is
//! wired under its templated parent (WinUI `RefreshTemplateBindings(All)` runs after
//! `AddTemplateChild`), so a source-change callback can never run against a half-built tree
//! (T-04-28). A recipe holds no borrow of the template object while it runs.

use std::any::Any;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ANIMATEDICON_FALLBACKICONSOURCE, PROP_UIELEMENT_CLIP, PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS,
    TYPE_ANIMATEDICON, TYPE_FRAMEWORKTEMPLATE,
};
use uno_props::diagnostics::{DiagnosticKind, XamlPosition};
use uno_props::namescope::{self, NameScopeError, TemplateNamescope};
use uno_props::{BaseSource, ClassVTable, DependencyObject, PropertyError, Theme, Value};
use uno_styling::{ResourceKey, ResourceScope};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// A template recipe (D-05): `instantiate` builds one instance of the template's tree and
/// returns its root; `ctx` is the recipe's optional shared context (`TemplateContext::ctx`).
#[derive(Clone)]
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}

impl TemplateFactory {
    /// A recipe with no context.
    pub fn new(instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>) -> Self {
        Self {
            instantiate,
            ctx: None,
        }
    }

    /// A recipe with a shared context object.
    pub fn with_context(
        instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
        ctx: Rc<dyn Any>,
    ) -> Self {
        Self {
            instantiate,
            ctx: Some(ctx),
        }
    }
}

/// A `TemplateBinding` recorded by a recipe, attached once the tree is wired.
pub(crate) struct PendingTemplateBinding {
    pub(crate) target: Weak<DependencyObject>,
    pub(crate) target_property: PropertyIndex,
    pub(crate) source_property: PropertyIndex,
    /// The diagnostics position current when the recipe recorded it (XAML-07); the attach,
    /// which runs after the recipe returns, records under it.
    pub(crate) position: Option<XamlPosition>,
}

impl PendingTemplateBinding {
    /// `template_binding_expression::attach` under the recorded position.
    pub(crate) fn attach(self, templated_parent: &DependencyObject) {
        if let Some(target) = self.target.upgrade() {
            uno_props::diagnostics::with_position(self.position, || {
                crate::template_binding_expression::attach(
                    templated_parent,
                    &target,
                    self.target_property,
                    self.source_property,
                )
            });
        }
    }
}

/// What a recipe sees while it builds one template instance.
pub struct TemplateContext {
    templated_parent: Option<Strong<DependencyObject>>,
    namescope: Option<TemplateNamescope>,
    resource_scope: ResourceScope,
    ctx: Option<Rc<dyn Any>>,
    /// Names registered while there is no templated parent (`DataTemplate.LoadContent`); they
    /// move into the root's own namescope once the recipe returns.
    detached_names: Vec<(String, Strong<DependencyObject>)>,
    pub(crate) bindings: Vec<PendingTemplateBinding>,
}

impl TemplateContext {
    pub(crate) fn new(
        templated_parent: Option<&Strong<DependencyObject>>,
        resource_scope: ResourceScope,
        ctx: Option<Rc<dyn Any>>,
    ) -> Self {
        Self {
            templated_parent: templated_parent.cloned(),
            namescope: templated_parent.map(TemplateNamescope::new),
            resource_scope,
            ctx,
            detached_names: Vec::new(),
            bindings: Vec::new(),
        }
    }

    /// The templated parent (`GetTemplatedParent`), or `None` for `DataTemplate.LoadContent`.
    pub fn templated_parent(&self) -> Option<&Strong<DependencyObject>> {
        self.templated_parent.as_ref()
    }

    /// The recipe's shared context, if the factory carries one.
    pub fn ctx(&self) -> Option<&Rc<dyn Any>> {
        self.ctx.as_ref()
    }

    /// The resource scope captured where the template was defined (04-02).
    pub fn resource_scope(&self) -> &ResourceScope {
        &self.resource_scope
    }

    /// `NameScopeHelper::RegisterName`: registers `name` for `element` in this instance's
    /// template namescope. Names compare as exact, case-sensitive strings.
    pub fn register_name(
        &mut self,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError> {
        match &self.namescope {
            Some(scope) => scope.register_name(name, element),
            None => {
                if self
                    .detached_names
                    .iter()
                    .any(|(existing, other)| existing == name && !other.ptr_eq(element))
                {
                    return Err(NameScopeError::DuplicateName(name.to_string()));
                }
                self.detached_names.push((name.to_string(), element.clone()));
                Ok(())
            }
        }
    }

    /// `{TemplateBinding source_property}` on `target.target_property`. Recorded now, attached
    /// after the instance is wired under its templated parent.
    pub fn template_bind(
        &mut self,
        target: &Strong<DependencyObject>,
        target_property: PropertyIndex,
        source_property: PropertyIndex,
    ) {
        self.bindings.push(PendingTemplateBinding {
            target: target.downgrade(),
            target_property,
            source_property,
            position: uno_props::diagnostics::current_position(),
        });
    }

    /// Writes the `VisualStateManager.VisualStateGroups` attached property on `root` (the
    /// template root is where `GoToState` looks the groups up). The group objects are plan
    /// 04-11's types; this helper only stores the value.
    pub fn set_visual_state_groups(
        &mut self,
        root: &Strong<DependencyObject>,
        groups: Value,
    ) -> Result<(), PropertyError> {
        let property = PropertyIndex(PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS);
        match root.set_value(property, groups.clone()) {
            Err(PropertyError::ReadOnly) => root.set_value_internal(property, groups),
            other => other,
        }
    }

    /// Attaches a live `ThemeResource` reference to `target.property`, resolved through this
    /// template's definition scope: the template member's own and ancestor dictionaries up to
    /// the templated parent, then the captured scope, then the application. The reference
    /// re-resolves through the same scope on every theme flip (04-14).
    pub fn set_theme_resource(
        &self,
        target: &DependencyObject,
        property: PropertyIndex,
        key: impl Into<ResourceKey>,
        base_source: BaseSource,
    ) -> bool {
        uno_styling::set_theme_resource_with_scope(
            target,
            property,
            key,
            base_source,
            Some(&self.resource_scope),
        )
    }

    /// Resolves `key` for a template member `element`: its own and parent dictionaries up to
    /// the templated parent, then this template's definition scope, then the application
    /// (`ResourceResolver` with the cached parser context, 04-02).
    pub fn lookup_resource(&self, element: &DependencyObject, key: &ResourceKey) -> Option<Value> {
        let theme = match uno_props::theming::effective_theme(element) {
            Theme::None => uno_styling::framework_theming::effective_base_theme(),
            theme => theme,
        };
        uno_styling::lookup_with_scope(
            element,
            Some(&self.resource_scope),
            key,
            theme,
            uno_styling::framework_theming::high_contrast(),
        )
    }
}

/// Class data shared by every template type.
#[derive(Default)]
pub(crate) struct FrameworkTemplateData {
    pub(crate) factory: Option<TemplateFactory>,
    pub(crate) resource_scope: ResourceScope,
    /// `ControlTemplate.TargetType` (kept in class data like `Style.TargetType`: the model's
    /// `TypeName` is a struct the value system does not model).
    pub(crate) target_type: Option<TypeIndex>,
    /// Where the loader read the template (XAML-07): diagnostics from `GoToState` report it.
    pub(crate) origin: Option<XamlPosition>,
}

pub(crate) static FRAMEWORK_TEMPLATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKTEMPLATE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Allocates a template object of `type_index` with `vtable` and empty template data.
pub(crate) fn create_template(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let template = DependencyObject::with_type(type_index, vtable);
    template.set_class_data(FrameworkTemplateData::default());
    template
}

/// One instantiated template tree and the bindings its recipe recorded.
pub(crate) struct Instance {
    pub(crate) root: Strong<DependencyObject>,
    pub(crate) bindings: Vec<PendingTemplateBinding>,
}

/// Entry points shared by `ControlTemplate`, `DataTemplate` and `ItemsPanelTemplate`.
pub struct FrameworkTemplate;

impl FrameworkTemplate {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FRAMEWORK_TEMPLATE_VTABLE
    }

    /// Whether `object` is a template (carries template data).
    pub fn is_template(object: &DependencyObject) -> bool {
        object.class_data::<FrameworkTemplateData, _>(|_| ()).is_some()
    }

    /// Sets the template's recipe.
    pub fn set_factory(template: &DependencyObject, factory: TemplateFactory) {
        template.class_data_mut::<FrameworkTemplateData, _>(|data| data.factory = Some(factory));
    }

    /// Whether the template has a recipe (`CFrameworkTemplate::HasContent`).
    pub fn has_factory(template: &DependencyObject) -> bool {
        template
            .class_data::<FrameworkTemplateData, _>(|data| data.factory.is_some())
            .unwrap_or(false)
    }

    /// Sets the definition resource scope the template's members resolve against first.
    pub fn set_resource_scope(template: &DependencyObject, scope: ResourceScope) {
        template.class_data_mut::<FrameworkTemplateData, _>(|data| data.resource_scope = scope);
    }

    /// The definition resource scope.
    pub fn resource_scope(template: &DependencyObject) -> ResourceScope {
        template
            .class_data::<FrameworkTemplateData, _>(|data| data.resource_scope.clone())
            .unwrap_or_default()
    }

    /// Sets the XAML position the template was loaded from (the loader calls this).
    pub fn set_origin(template: &DependencyObject, origin: Option<XamlPosition>) {
        template.class_data_mut::<FrameworkTemplateData, _>(|data| data.origin = origin);
    }

    /// The XAML position the template was loaded from, if it came from XAML.
    pub fn origin(template: &DependencyObject) -> Option<XamlPosition> {
        template
            .class_data::<FrameworkTemplateData, _>(|data| data.origin.clone())
            .flatten()
    }
}

/// Runs the template's recipe (`CFrameworkTemplate::LoadContent`). With a templated parent the
/// names go into its template namescope and every instantiated member is marked as its template
/// member; without one (`DataTemplate.LoadContent`) the names go into a fresh namescope owned by
/// the root. Returns `None` when the template has no recipe.
pub(crate) fn instantiate(
    template: &DependencyObject,
    templated_parent: Option<&Strong<DependencyObject>>,
) -> Option<Instance> {
    // Copy the recipe out: no template borrow is held while app code runs.
    let (factory, scope) = template
        .class_data::<FrameworkTemplateData, _>(|data| {
            (data.factory.clone(), data.resource_scope.clone())
        })?;
    let factory = factory?;
    let mut cx = TemplateContext::new(templated_parent, scope, factory.ctx.clone());
    let root = (factory.instantiate)(&mut cx);

    match templated_parent {
        Some(owner) => mark_template_members(&root, owner),
        None => {
            if !cx.detached_names.is_empty() {
                namescope::ensure_name_scope(&root);
                for (name, element) in std::mem::take(&mut cx.detached_names) {
                    let _ = namescope::register_name(&root, &name, &element);
                }
            }
            for binding in &cx.bindings {
                if let Some(target) = binding.target.upgrade() {
                    uno_props::diagnostics::record_positioned(
                        DiagnosticKind::TemplateBindingUnresolved,
                        &target,
                        Some(binding.target_property),
                        "TemplatedParent",
                        "a TemplateBinding outside a control template has no templated parent",
                        binding.position.clone(),
                    );
                }
            }
            cx.bindings.clear();
        }
    }
    Some(Instance {
        root,
        bindings: std::mem::take(&mut cx.bindings),
    })
}

/// WinUI's template expansion sets the templated parent on every instantiated member. Walks the
/// fresh tree iteratively (before any TemplateBinding pushes outside content into it).
///
/// The fresh tree under `root` is walked whole. A template-namescope member outside it is walked
/// only when it was not marked yet: a deferred part realized after the template was applied
/// must not descend through an existing `ContentPresenter` into the control's outside content.
pub(crate) fn mark_template_members(root: &Strong<DependencyObject>, owner: &Strong<DependencyObject>) {
    let mut stack = vec![(root.clone(), true)];
    // Named template members that are not visual children (a Grid's `ColumnDefinition`s, a
    // `VisualStateGroup`) are registered in the template namescope; walk them too.
    stack.extend(namescope::template_scope_elements(owner).into_iter().map(|element| (element, false)));
    while let Some((element, fresh)) = stack.pop() {
        let unmarked = namescope::templated_parent(&element).is_none();
        if unmarked {
            namescope::set_templated_parent(&element, owner);
            // A `RelativeSource TemplatedParent` binding attached while the template was built
            // found no parent yet; resolve it now.
            uno_binding::resolve_templated_parent_bindings(&element);
        }
        // The timelines and key frames of a visual state are template members too: the Fluent
        // ProgressBar binds them to `RelativeSource TemplatedParent` `TemplateSettings`. They never
        // lead to outside content, so they are walked even under a marked member.
        stack.extend(animation_members(&element).into_iter().map(|member| (member, fresh)));
        if !fresh && !unmarked {
            continue;
        }
        stack.extend(crate::live_tree::children_of(&element).into_iter().map(|child| (child, fresh)));
        // A group without a name is not in the namescope, and its transitions have none at all.
        let groups = crate::VisualStateManager::visual_state_groups(&element);
        stack.extend(groups.into_iter().map(|group| (group, fresh)));
        // A member's `Clip` geometry is instantiated with the template too (the Fluent CommandBar
        // `LayoutRoot.Clip` binds `RelativeSource TemplatedParent` `TemplateSettings.ClipRect`).
        if let Value::Object(clip) = element.get_value(PropertyIndex(PROP_UIELEMENT_CLIP)) {
            stack.push((clip, fresh));
        }
        // The fallback source itself is outside the visual tree. PaneToggleButtonStyle
        // binds its FontSize to the button that owns this template.
        if element.type_index() == TypeIndex(TYPE_ANIMATEDICON)
            && let Value::Object(source) = element.get_value(PropertyIndex(PROP_ANIMATEDICON_FALLBACKICONSOURCE))
        {
            stack.push((source, fresh));
        }
        // A closed `Popup`'s child is not in the live tree yet, but its template members still
        // belong to the owning control (`ItemsPresenter` inside the ComboBox dropdown).
        if crate::popup::is_popup(&element)
            && let Some(child) = crate::popup::popup_child(&element)
        {
            stack.push((child, fresh));
        }
    }
}

/// The key frames of the storyboards that `element` owns outside the live tree (a visual state, or
/// every state and transition of a visual state group), and their timelines that have a binding:
/// the Fluent CommandBar binds the end of its opening transitions to `CommandBarTemplateSettings`,
/// and ToggleSwitch the offset of its theme animations. The other timelines take their templated
/// parent when the state starts them. The caller only marks the members and resolves their
/// bindings; the storyboard keeps them.
fn animation_members(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut timelines: Vec<_> = if crate::VisualStateGroup::is_visual_state_group(element) {
        let states = crate::VisualStateGroup::states(element);
        let transitions = crate::VisualStateGroup::transitions(element);
        (states.iter().filter_map(|state| crate::VisualState::storyboard(state)))
            .chain(transitions.iter().filter_map(|transition| crate::VisualTransition::storyboard(transition)))
            .collect()
    } else if crate::VisualState::is_visual_state(element) {
        crate::VisualState::storyboard(element).into_iter().collect()
    } else {
        return Vec::new();
    };
    let mut members = Vec::new();
    while let Some(timeline) = timelines.pop() {
        let collection = uno_anim::DoubleAnimationUsingKeyFrames::key_frames(&timeline)
            .or_else(|| uno_anim::ColorAnimationUsingKeyFrames::key_frames(&timeline))
            .or_else(|| uno_anim::PointAnimationUsingKeyFrames::key_frames(&timeline))
            .or_else(|| uno_anim::ObjectAnimationUsingKeyFrames::key_frames(&timeline));
        if let Some(collection) = collection {
            members.extend(uno_anim::key_frame_collection::frames(&collection));
        }
        // What a theme animation makes while it plays is no part of the template.
        if !uno_anim::DynamicTimeline::is_dynamic_timeline(&timeline) {
            timelines.extend(uno_anim::Storyboard::children(&timeline));
        }
        // The namescope walks all members on each call, and a theme has some hundred timelines for
        // each control: one without a binding waits for `set_storyboard_scope`.
        if timeline.expression_count() > 0 {
            members.push(timeline);
        }
    }
    members
}
