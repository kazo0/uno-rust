//! Seed from the same resolved nodes used by page emission. Only the
//! selected builder names appear in the default linkage path.
use super::{HEADER, graph::Graph, unit_name};
use crate::{CompileError, ThemeMode};
use std::collections::BTreeSet;
use uno_meta::{
    metadata_api::{TypeIndex, is_assignable_from},
    tables::*,
};
use uno_xaml::{
    SchemaContext,
    object_writer::{ObjectNode, ValueNode},
};

pub(crate) struct Selection {
    graph: Graph,
    pending: Vec<usize>,
}

impl Selection {
    pub fn new(ThemeMode::ByUse: ThemeMode) -> Result<Self, CompileError> {
        let graph = uno_meta::dynamic_metadata::with_compiler_registry(Graph::load)?;
        Ok(Self {
            pending: graph.base.clone(),
            graph,
        })
    }

    fn select_type(&mut self, ty: TypeIndex) -> bool {
        if let Some(styles) = self.graph.style(ty) {
            self.pending.extend(styles.values());
            return true;
        }
        // UserControl (including Page) skips built-in styles. These controls
        // register their own templates in uno_element's framework_generic.
        !is_assignable_from(TypeIndex(TYPE_CONTROL), ty)
            || is_assignable_from(TypeIndex(TYPE_USERCONTROL), ty)
            || matches!(
                ty.0,
                TYPE_CONTENTCONTROL
                    | TYPE_FRAME
                    | TYPE_THUMB
                    | TYPE_LISTVIEW
                    | TYPE_GRIDVIEW
                    | TYPE_LISTVIEWHEADERITEM
                    | TYPE_GRIDVIEWHEADERITEM
            )
    }

    pub fn page(&mut self, node: &ObjectNode, schema: &SchemaContext) -> Result<(), CompileError> {
        if let Some(ty) = node.ty
            && !self.select_type(ty)
        {
            return Err(schema.error(node.pos, format!("no Fluent style unit for {}", node.name)));
        }
        for member in &node.members {
            for value in &member.values {
                if let ValueNode::Object(child) = value {
                    self.page(child, schema)?;
                }
            }
        }
        Ok(())
    }

    pub fn render(mut self) -> String {
        let mut reached = BTreeSet::new();
        while let Some(i) = self.pending.pop() {
            if reached.insert(i) {
                self.pending.extend(&self.graph.edges[i]);
            }
        }
        let mut paths = String::new();
        let mut builders = String::new();
        for i in reached {
            let file = &self.graph.paths[i];
            paths.push_str(&format!("    {file:?},\n"));
            builders.push_str(&format!(
                "        uno_theme_fluent::compiled::{}::build,\n",
                unit_name(file)
            ));
        }
        format!(
            r#"{HEADER}use uno_base::Strong;
use uno_props::DependencyObject;

pub const BY_USE_UNITS: &[&str] = &[
{paths}];

#[cfg(not(feature = "whole-theme"))]
pub fn install() -> Strong<DependencyObject> {{
    uno_theme_fluent::install_compiled(&[
{builders}    ])
}}

#[cfg(feature = "whole-theme")]
pub fn install() -> Strong<DependencyObject> {{
    uno_theme_fluent::install_compiled(uno_theme_fluent::compiled::ALL)
}}
"#
        )
    }
}
