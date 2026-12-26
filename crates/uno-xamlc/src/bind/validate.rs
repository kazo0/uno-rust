//! Resolve a path against the compiled component, preserving the type and offset
//! of each step. Only names looked up in declarations enter Rust expressions.
use super::{
    Binding,
    parser::{Argument, ArgumentValue, BindPathError, Kind, Step},
};
use crate::{
    code_behind::CodeBehind,
    emit::{
        ident,
        object::{Graph, property},
    },
};
use uno_meta::{
    dynamic_metadata::DYNAMIC_BASE,
    metadata_api::{
        self as meta, PropRef, PropertyIndex, TypeIndex, is_assignable_from, property_info,
    },
    tables::*,
};
use uno_xaml::SchemaContext;

type Result<T> = std::result::Result<T, BindPathError>;

pub(super) struct Scope<'a> {
    pub code: &'a CodeBehind,
    pub class: &'a str,
    pub graph: &'a Graph<'a>,
    pub schema: &'a SchemaContext,
    pub root: TypeIndex,
    pub tracking: bool,
    pub observes_dp: bool,
    pub roots: std::collections::BTreeSet<String>,
}

// A native expression (including helper structs) remains typed up to a DP
// boundary. Metadata expressions already produce a boxed uno_props::Value.
struct Expr {
    text: String,
    ty: Ty,
}

enum Ty {
    Native(String),
    Object(TypeIndex),
    Boxed(i32, u32),
}

pub(super) fn box_field(field: &str, ty: &str) -> Option<String> {
    Expr::rust(format!("self.get_{field}()"), ty)
        .boxed()
        .map(|x| x.0)
}

pub(super) fn native(ty: &str) -> Option<(i32, &'static str)> {
    Some(match ty {
        "String" | "Rc<str>" | "&str" => (VALUE_KIND_STRING, "Str"),
        "bool" => (VALUE_KIND_BOOL, "Bool"),
        "i32" => (VALUE_KIND_I32, "I32"),
        "i64" => (VALUE_KIND_I64, "I64"),
        "f64" => (VALUE_KIND_F64, "F64"),
        "Strong<DependencyObject>" | "Option<Strong<DependencyObject>>" => {
            (VALUE_KIND_OBJECT, "Object")
        }
        _ => return None,
    })
}

impl Expr {
    fn rust(text: String, ty: &str) -> Self {
        Self {
            text,
            ty: Ty::Native(ty.into()),
        }
    }
    fn object(text: String, ty: TypeIndex) -> Self {
        Self {
            text,
            ty: Ty::Object(ty),
        }
    }

    fn into_object(self) -> Option<(String, TypeIndex)> {
        if let Ty::Object(ty) = self.ty {
            return Some((self.text, ty));
        }
        let (text, VALUE_KIND_OBJECT, ty) = self.boxed()? else {
            return None;
        };
        let object = format!(
            "{{ let value = {text}; let uno_props::Value::Object(obj) = value else {{ {MISS} }}; obj }}"
        );
        Some((object, TypeIndex(ty)))
    }
    fn boxed(self) -> Option<(String, i32, u32)> {
        let text = self.text;
        let ty = match self.ty {
            Ty::Object(ty) => {
                return Some((
                    format!("uno_props::Value::Object({text})"),
                    VALUE_KIND_OBJECT,
                    ty.0,
                ));
            }
            Ty::Boxed(k, t) => return Some((text, k, t)),
            Ty::Native(ty) => ty,
        };
        let (kind, variant) = native(&ty)?;
        let expr = match ty.as_str() {
            "String" | "&str" => format!("uno_props::Value::Str({text}.into())"),
            "Option<Strong<DependencyObject>>" => {
                format!("{text}.map_or(uno_props::Value::Null, uno_props::Value::Object)")
            }
            _ => format!("uno_props::Value::{variant}({text})"),
        };
        Some((
            expr,
            kind,
            if kind == VALUE_KIND_OBJECT {
                TYPE_DEPENDENCYOBJECT
            } else {
                0
            },
        ))
    }
}

// Failed downcasts, null intermediates and missing indexes select the fallback.
// Evaluation never borrows the code-behind across an app call.
const MISS: &str = "break 'binding None";

pub(super) struct Resolved {
    pub value: String,
    pub write: Option<String>,
    pub kind: i32,
    pub ty: u32,
}

impl Scope<'_> {
    pub fn resolve(&mut self, binding: &Binding, target: PropertyIndex) -> Result<Resolved> {
        let offset = binding.path.last().map_or(0, |s| s.offset);
        let error = |kind| BindPathError { kind, offset };
        let expr = self.path(&binding.path)?;
        let leaf = match &expr.ty {
            Ty::Native(ty) => Some(ty.clone()),
            _ => None,
        };
        let (value, kind, ty) = expr
            .boxed()
            .ok_or_else(|| error("unsupported binding result"))?;
        let prop = property_info(target).ok_or_else(|| error("unknown target"))?;
        if prop.flags() & PROP_FLAG_READ_ONLY != 0 {
            return Err(error("read-only binding target"));
        }
        let expected = prop.value_type();
        let compatible = match prop.value_kind() {
            VALUE_KIND_OBJECT if expected == 0 => true,
            VALUE_KIND_OBJECT => {
                kind == VALUE_KIND_OBJECT && is_assignable_from(TypeIndex(expected), TypeIndex(ty))
            }
            VALUE_KIND_STRUCT | VALUE_KIND_ENUM => prop.value_kind() == kind && ty == expected,
            VALUE_KIND_F32 | VALUE_KIND_F64 => matches!(kind, VALUE_KIND_F32 | VALUE_KIND_F64),
            k => k == kind,
        };
        if !compatible && !binding.options.contains_key("Converter") {
            return Err(error("target type mismatch"));
        }
        if binding.options.contains_key("Converter")
            && matches!(binding.path.last().map(|s| &s.kind), Some(Kind::Call(..)))
        {
            return Err(error("converter on function binding"));
        }
        let write = if let Some(back) = &binding.bind_back {
            let invalid = || BindPathError {
                kind: "invalid BindBack method",
                offset: back.first().map_or(offset, |s| s.offset),
            };
            let [
                Step {
                    kind: Kind::Member(name),
                    ..
                },
            ] = back.as_slice()
            else {
                return Err(invalid());
            };
            let name = ident::snake(name).ok_or_else(invalid)?;
            let param = if let Some(method) = self.code.methods.get(&name) {
                let [receiver, param] = method.parameters.as_slice() else {
                    return Err(invalid());
                };
                if receiver != "&self" || method.result != "()" {
                    return Err(invalid());
                }
                param
            } else {
                let field = name.strip_prefix("set_").ok_or_else(invalid)?;
                &self
                    .code
                    .structs
                    .get(&format!("{}Code", self.class))
                    .and_then(|fields| fields.get(field))
                    .ok_or_else(invalid)?
                    .ty
            };
            if binding.mode != super::Mode::TwoWay || native(param).map(|v| v.0) != Some(kind) {
                return Err(invalid());
            }
            Some(super::bindable::write_value(
                param,
                &name,
                "component",
                "return false",
            ) + " true")
        } else if binding.mode == super::Mode::TwoWay {
            self.tracking = false;
            Some(self.write_path(&binding.path, leaf.as_deref(), offset)?)
        } else {
            None
        };
        Ok(Resolved {
            value,
            write,
            kind,
            ty,
        })
    }

    fn write_path(&mut self, steps: &[Step], leaf: Option<&str>, offset: usize) -> Result<String> {
        let invalid = || BindPathError {
            kind: "expected a writable source or BindBack",
            offset,
        };
        let (last, prefix) = steps.split_last().ok_or_else(invalid)?;
        if let Some(ty) = leaf {
            let mut path = steps
                .iter()
                .map(|s| match &s.kind {
                    Kind::Member(n) => ident::snake(n).ok_or_else(invalid),
                    _ => Err(invalid()),
                })
                .collect::<Result<Vec<_>>>()?;
            let field = path.remove(0);
            if !self.roots.contains(&field) {
                return Err(invalid());
            }
            let setter = format!("set_{field}");
            if path.is_empty() {
                return Ok(super::bindable::write_value(
                    ty,
                    &setter,
                    "component",
                    "return false",
                ) + " true");
            }
            let unbox = super::bindable::unbox(ty, "return false");
            let tail = path.join(".");
            return Ok(format!(
                "let v = {unbox}; let mut root = component.get_{field}(); root.{tail} = v; component.{setter}(root); true"
            ));
        }
        let (object, ty) = self.path(prefix)?.into_object().ok_or_else(invalid)?;
        let p = match &last.kind {
            Kind::Member(n) if self.graph.item_type.is_some() || !prefix.is_empty() => {
                meta::property_by_name(ty, n)
            }
            Kind::Attached(owner, n) => {
                meta::property_by_name(self.schema.resolve_type_name(owner).ok_or_else(invalid)?, n)
            }
            _ => None,
        }
        .ok_or_else(invalid)?;
        if property_info(p).ok_or_else(invalid)?.flags() & PROP_FLAG_READ_ONLY != 0 {
            return Err(invalid());
        }
        let prop = property(p).ok_or_else(invalid)?;
        let object = super::optional(&object);
        Ok(format!(
            "({object}).is_some_and(|source| source.set_value({prop}, value).is_ok())"
        ))
    }

    fn path(&mut self, steps: &[Step]) -> Result<Expr> {
        let mut expr = Expr::object("page.clone()".into(), self.root);
        for (index, step) in steps.iter().enumerate() {
            let error = |kind| BindPathError {
                kind,
                offset: step.offset,
            };
            let unknown = || error("unknown member");
            expr = match (&step.kind, &expr.ty) {
                (Kind::Member(name), _) if index == 0 && self.graph.item_type.is_none() => {
                    if let Some((ty, expr, _)) = self.graph.elements.get(name) {
                        Expr::object(expr.clone(), *ty)
                    } else {
                        let field = ident::snake(name).ok_or_else(unknown)?;
                        let getter = format!("get_{field}");
                        if let Some(f) = self
                            .code
                            .structs
                            .get(&format!("{}Code", self.class))
                            .and_then(|fields| fields.get(&field))
                        {
                            self.roots.insert(field);
                            Expr::rust(format!("component.{getter}()"), &f.ty)
                        } else if self.code.methods.contains_key(&getter) {
                            self.call(&getter, &[], step.offset)?
                        } else {
                            return Err(unknown());
                        }
                    }
                }
                (Kind::Call(name, args), _) if index == 0 => self.call(name, args, step.offset)?,
                (Kind::Call(..), _) => return Err(error("expected a component method")),
                (Kind::Member(name), Ty::Native(ty)) if self.code.structs.contains_key(ty) => {
                    let field = ident::snake(name).ok_or_else(unknown)?;
                    let info = self.code.structs[ty].get(&field).ok_or_else(unknown)?;
                    Expr::rust(format!("{}.{field}", expr.text), &info.ty)
                }
                (Kind::Index(n), Ty::Native(ty)) if ty.starts_with("Vec<") => {
                    let item = ty
                        .strip_prefix("Vec<")
                        .and_then(|s| s.strip_suffix('>'))
                        .ok_or_else(unknown)?;
                    Expr::rust(
                        format!(
                            "{{ let Some(item) = {}.into_iter().nth({n}) else {{ {MISS} }}; item }}",
                            expr.text
                        ),
                        item,
                    )
                }
                (kind, _) => self.metadata(expr, kind, step.offset)?,
            };
        }
        Ok(expr)
    }

    fn metadata(&mut self, expr: Expr, kind: &Kind, offset: usize) -> Result<Expr> {
        let error = |kind| BindPathError { kind, offset };
        let unknown = || error("unknown member");
        let (object, ty) = expr
            .into_object()
            .ok_or_else(|| error("expected an object"))?;
        Ok(match kind {
            Kind::Cast(name) => {
                let invalid = || error("invalid cast");
                let to = self.schema.resolve_type_name(name).ok_or_else(invalid)?;
                if !is_assignable_from(TypeIndex(TYPE_DEPENDENCYOBJECT), to)
                    || (ty.0 != 0 && !is_assignable_from(ty, to) && !is_assignable_from(to, ty))
                {
                    return Err(invalid());
                }
                let id = if to.0 >= DYNAMIC_BASE {
                    format!(
                        "helpers::type_named({:?})",
                        meta::type_info(to).ok_or_else(invalid)?.name()
                    )
                } else {
                    format!("TypeIndex({})", to.0)
                };
                Expr::object(
                    format!(
                        "{{ let obj = {object}; if !uno_meta::metadata_api::is_assignable_from({id}, obj.type_index()) {{ {MISS} }} obj }}"
                    ),
                    to,
                )
            }
            Kind::Member(name) | Kind::Attached(_, name) => {
                let owner = if let Kind::Attached(owner, _) = kind {
                    self.schema
                        .resolve_type_name(owner)
                        .ok_or_else(|| error("unknown attached owner"))?
                } else {
                    ty
                };
                let p = meta::property_by_name(owner, name).ok_or_else(unknown)?;
                let info = property_info(p).ok_or_else(unknown)?;
                if matches!(kind, Kind::Attached(..))
                    && (info.flags() & PROP_FLAG_ATTACHED == 0
                        || matches!(&info,PropRef::Static(p) if p.target_type!=0 && !is_assignable_from(TypeIndex(p.target_type),ty)))
                {
                    return Err(error("invalid attached property"));
                }
                let prop = property(p).ok_or_else(unknown)?;
                Expr {
                    text: if self.tracking {
                        self.observes_dp = true;
                        format!("link.read(&{object}, {prop})")
                    } else {
                        format!("{object}.get_value({prop})")
                    },
                    ty: Ty::Boxed(info.value_kind(), info.value_type()),
                }
            }
            Kind::Index(n) => {
                let (collection, item) = match ty.0 {
                    TYPE_UIELEMENTCOLLECTION => ("UIElementCollection", TYPE_UIELEMENT),
                    TYPE_ITEMCOLLECTION => ("ItemCollection", 0),
                    TYPE_DEPENDENCYOBJECTCOLLECTION => {
                        ("DependencyObjectCollection", TYPE_DEPENDENCYOBJECT)
                    }
                    TYPE_INLINECOLLECTION => ("InlineCollection", TYPE_INLINE),
                    TYPE_GRADIENTSTOPCOLLECTION => ("GradientStopCollection", TYPE_GRADIENTSTOP),
                    TYPE_TRANSFORMCOLLECTION => ("TransformCollection", TYPE_TRANSFORM),
                    _ => return Err(error("expected an indexed collection")),
                };
                Expr {
                    text: format!(
                        "{{ let collection = {object}; let Ok(item) = uno_element::{collection}::get_at(&collection, {n}) else {{ {MISS} }}; item }}"
                    ),
                    ty: Ty::Boxed(VALUE_KIND_OBJECT, item),
                }
            }
            Kind::Key(key) if is_assignable_from(TypeIndex(TYPE_RESOURCEDICTIONARY), ty) => Expr {
                text: format!(
                    "{{ let dictionary = {object}; let Some(item) = uno_styling::ResourceDictionary::lookup_own(&dictionary, &uno_styling::ResourceKey::string({key:?})) else {{ {MISS} }}; item }}"
                ),
                ty: Ty::Boxed(VALUE_KIND_OBJECT, 0),
            },
            _ => return Err(error("invalid indexer")),
        })
    }

    fn call(&mut self, name: &str, args: &[Argument], offset: usize) -> Result<Expr> {
        let invalid = || BindPathError {
            kind: "unknown component method",
            offset,
        };
        let name = ident::snake(name).ok_or_else(invalid)?;
        let method = self.code.methods.get(&name).ok_or_else(invalid)?;
        let [receiver, params @ ..] = method.parameters.as_slice() else {
            return Err(invalid());
        };
        if receiver != "&self" || params.len() != args.len() {
            return Err(BindPathError {
                kind: "wrong method signature",
                offset: args.get(params.len()).map_or(offset, |arg| arg.offset),
            });
        }
        let mut values = Vec::new();
        for (param, arg) in params.iter().zip(args) {
            values.push(self.argument(arg, param)?);
        }
        Ok(Expr::rust(
            format!("component.{name}({})", values.join(", ")),
            &method.result,
        ))
    }

    fn argument(&mut self, arg: &Argument, param: &str) -> Result<String> {
        let mismatch = || BindPathError {
            kind: "argument type mismatch",
            offset: arg.offset,
        };
        Ok(match (&arg.value, param) {
            (ArgumentValue::Path(path), ty) => {
                let expr = self.path(path)?;
                match expr.ty {
                    Ty::Native(t) if t == ty => expr.text,
                    Ty::Native(t) if ty == "&str" && matches!(t.as_str(), "String" | "Rc<str>") => {
                        format!("&{}", expr.text)
                    }
                    Ty::Object(_) if ty == "Strong<DependencyObject>" => expr.text,
                    Ty::Boxed(kind, _) => {
                        let (k, variant) = native(ty).ok_or_else(mismatch)?;
                        if kind != k || ty.starts_with("Option<") {
                            return Err(mismatch());
                        }
                        let value = format!(
                            "{{ let value = {}; let uno_props::Value::{variant}(v) = value else {{ {MISS} }}; v }}",
                            expr.text
                        );
                        match ty {
                            "String" => format!("{value}.to_string()"),
                            "&str" => format!("{value}.as_ref()"),
                            _ => value,
                        }
                    }
                    _ => return Err(mismatch()),
                }
            }
            (ArgumentValue::String(s), "&str") => format!("{s:?}"),
            (ArgumentValue::String(s), "String" | "Rc<str>") => format!("{s:?}.into()"),
            (ArgumentValue::Bool(v), "bool") => v.to_string(),
            (ArgumentValue::Number(n), "i32") => {
                n.parse::<i32>().map_err(|_| mismatch())?.to_string()
            }
            (ArgumentValue::Number(n), "i64") => {
                n.parse::<i64>().map_err(|_| mismatch())?.to_string()
            }
            (ArgumentValue::Number(n), "f64") => format!(
                "{:?}",
                n.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(mismatch)?
            ),
            (ArgumentValue::Null, "Option<Strong<DependencyObject>>") => "None".into(),
            _ => return Err(mismatch()),
        })
    }
}
