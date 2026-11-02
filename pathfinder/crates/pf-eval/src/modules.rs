use crate::{
    absolute, globals,
    interfaces::{Argument, ArrayType, InterfaceSpec, InterfaceValue, IoValue, TypeSpec},
    EvalError, Store,
};
use allocative::Allocative;
use anyhow::{anyhow, bail, ensure};
use pf_ir::Attributes;
use starlark::{
    environment::GlobalsBuilder,
    eval::{Arguments, Evaluator},
    starlark_module, starlark_simple_value,
    values::{
        dict::DictRef, list::ListRef, none::NoneType, starlark_value, Heap, NoSerialize,
        ProvidesStaticType, StarlarkPagablePanic, StarlarkValue, Value, ValueLike,
    },
};
use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Path, PathBuf},
};

/// The aspect a module's io declarations are recorded under: each io's type
/// by name and whether it may be left unbound. The nets themselves are the
/// instance's `io`; this is what an interface check reads beside them.
pub(crate) const IO_ASPECT: &str = "pf.io";

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ModuleValue {
    pub path: String,
    #[allocative(skip)]
    pub io: BTreeMap<String, IoValue>,
}
starlark_simple_value!(ModuleValue);
impl fmt::Display for ModuleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "module({})", self.path)
    }
}
#[starlark_value(type = "module_instance")]
impl<'v> StarlarkValue<'v> for ModuleValue {
    fn get_attr(&self, name: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        self.io.get(name).map(|v| v.alloc(heap))
    }
    fn dir_attr(&self) -> Vec<String> {
        self.io.keys().cloned().collect()
    }
    fn at(&self, index: Value<'v>, heap: Heap<'v>) -> starlark::Result<Value<'v>> {
        let name = index
            .unpack_str()
            .ok_or_else(|| starlark::Error::new_other(anyhow!("io name must be a string")))?;
        self.get_attr(name, heap).ok_or_else(|| {
            starlark::Error::new_other(anyhow!("unknown io {name} on {}", self.path))
        })
    }
}

#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub(crate) struct ModuleCallable {
    pub path: PathBuf,
}
starlark_simple_value!(ModuleCallable);
impl fmt::Display for ModuleCallable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Module({})", self.path.display())
    }
}
#[starlark_value(type = "module")]
impl<'v> StarlarkValue<'v> for ModuleCallable {
    fn invoke(
        &self,
        _me: Value<'v>,
        args: &Arguments<'v, '_>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> starlark::Result<Value<'v>> {
        let result = (|| -> anyhow::Result<_> {
            let store = globals::store(eval)?;
            store.require_instance()?;
            let mut params = BTreeMap::new();
            // A module instance takes an explicit name, first or as `name =`:
            // its children need their paths while it is being evaluated, so
            // it cannot wait for the variable it is assigned to.
            let positions: Vec<_> = args
                .positions(eval.heap())
                .map_err(|e| e.into_anyhow())?
                .collect();
            ensure!(
                positions.len() <= 1,
                "a module instance takes at most one positional argument, its name"
            );
            let mut name = positions
                .first()
                .map(|value| {
                    value
                        .unpack_str()
                        .map(str::to_owned)
                        .ok_or_else(|| anyhow!("module name must be a string"))
                })
                .transpose()?;
            for (key, value) in args.names_map().map_err(|e| e.into_anyhow())? {
                if key.as_str() == "name" {
                    ensure!(name.is_none(), "the module instance is named twice");
                    name = Some(
                        value
                            .unpack_str()
                            .ok_or_else(|| anyhow!("module name must be a string"))?
                            .to_owned(),
                    );
                } else {
                    params.insert(
                        key.as_str().to_owned(),
                        Argument::capture(value, &store.globals, 0)?,
                    );
                }
            }
            let name = name.ok_or_else(|| anyhow!("a module instance needs a name"))?;
            let at = globals::location(eval);
            let source = fs::read_to_string(&self.path)
                .map_err(|e| anyhow!("cannot read {}: {e}", self.path.display()))?;
            store
                .state
                .borrow_mut()
                .build
                .begin_module(&name, &store.label(&self.path))?;
            let result = store.evaluate_instance(
                &self.path,
                &self.path.to_string_lossy(),
                &source,
                params,
                &at,
            );
            store.state.borrow_mut().build.end_module();
            Ok(result?)
        })();
        result
            .map(|v| eval.heap().alloc(v))
            .map_err(starlark::Error::new_other)
    }
}

/// An io or config is written `x = io(T)` or `x = io("x", T)`: its name is
/// given, or it is the variable's.
fn declared<'v>(
    what: &str,
    first: Value<'v>,
    second: Option<Value<'v>>,
    store: &Store,
    eval: &Evaluator<'v, '_, '_>,
) -> anyhow::Result<(String, Value<'v>, String)> {
    store.require_instance()?;
    let at = globals::location(eval);
    let assigned = store.assigned_name(eval);
    ensure!(
        assigned.is_some(),
        "{what} must be declared by a direct top-level assignment; declarations in functions or comprehensions are not supported"
    );
    let (name, ty) = match (first.unpack_str(), second) {
        (Some(name), Some(ty)) => (name.to_owned(), ty),
        (None, None) => (assigned.unwrap(), first),
        (Some(_), None) => bail!("{what} needs a type: {what}(type) or {what}(name, type)"),
        (None, Some(_)) => bail!("the {what} name must be a string"),
    };
    ensure!(
        name != "name",
        "name is reserved for the module instance name"
    );
    Ok((name, ty, at))
}

/// Record the declaration and take what the caller passed for it.
fn declare(store: &Store, name: &str) -> anyhow::Result<Option<Argument>> {
    let mut contexts = store.contexts.borrow_mut();
    let context = contexts.last_mut().unwrap();
    ensure!(
        context.declared.insert(name.into()),
        "duplicate io/config declaration {name}"
    );
    Ok(context.args.get(name).cloned())
}

fn config_matches(ty: &TypeSpec, value: Value) -> bool {
    match ty {
        TypeSpec::Scalar(name) if name == "str" => value.unpack_str().is_some(),
        TypeSpec::Scalar(name) if name == "Interface" => {
            value.downcast_ref::<InterfaceValue>().is_some()
        }
        TypeSpec::Scalar(name) if matches!(name.as_str(), "mm" | "mm2" | "awg" | "bar" | "DN") => {
            let Ok(json) = globals::metadata(value, 0, false) else {
                return false;
            };
            json.get("unit").and_then(|v| v.as_str())
                == Some(if name == "awg" { "AWG" } else { name.as_str() })
                && json.get("value").is_some_and(|v| v.is_number())
        }
        TypeSpec::Scalar(name) => value.get_type() == name,
        _ => IoValue::from_value(value).is_ok_and(|value| ty.matches_io(&value)),
    }
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    fn Module(path: &str, eval: &mut Evaluator) -> anyhow::Result<ModuleCallable> {
        let store = globals::store(eval)?;
        let origin = eval
            .call_stack_top_location()
            .map(|span| absolute(Path::new(span.filename())))
            .unwrap_or_else(|| store.contexts.borrow().last().unwrap().path.clone());
        Ok(ModuleCallable {
            path: store.resolve(path, &origin)?,
        })
    }

    fn Interface() -> anyhow::Result<NoneType> {
        bail!("Interface is a config type; use interface(...) to define one")
    }

    fn interface(
        #[starlark(kwargs)] kwargs: Value,
        eval: &mut Evaluator,
    ) -> anyhow::Result<InterfaceValue> {
        let store = globals::store(eval)?;
        let mut fields = BTreeMap::new();
        let mut field_order = Vec::new();
        let mut attrs = Attributes::new();
        for (key, value) in DictRef::from_value(kwargs).unwrap().iter() {
            let name = key.unpack_str().unwrap();
            ensure!(
                name != "fields",
                "fields is reserved for the interface field list"
            );
            if let Ok(ty) = TypeSpec::from_value(value, &store.globals) {
                ensure!(
                    ty.is_io(),
                    "interface field {name} must be Net, Line, interface, or array"
                );
                fields.insert(name.into(), ty);
                field_order.push(name.into());
            } else {
                attrs.insert(name.into(), globals::metadata(value, 0, false)?);
            }
        }
        let span = eval
            .call_stack_top_location()
            .ok_or_else(|| anyhow!("interface requires a source location"))?;
        let label = store.label(&absolute(Path::new(span.filename())));
        let key = format!(
            "{label}{}",
            span.to_string()
                .strip_prefix(span.filename())
                .unwrap_or_default()
        );
        Ok(InterfaceValue {
            spec: InterfaceSpec {
                key,
                fields,
                field_order,
                attrs,
            },
        })
    }

    fn array(r#type: Value, n: i32, eval: &mut Evaluator) -> anyhow::Result<ArrayType> {
        ensure!(n >= 0, "array length must be nonnegative");
        let element = TypeSpec::from_value(r#type, &globals::store(eval)?.globals)?;
        ensure!(
            element.is_io(),
            "array elements must be Net, Line, interface, or array"
        );
        Ok(ArrayType {
            element,
            len: n as usize,
        })
    }

    /// Whether `value` is a connection of `type`: a net of its domain, an
    /// instance of that interface, or an array of them. Library functions use
    /// it to check what they are handed, as `io()` does for a module.
    fn conforms<'v>(
        value: Value<'v>,
        r#type: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<bool> {
        let store = globals::store(eval)?;
        let ty = TypeSpec::from_value(r#type, &store.globals)?;
        ensure!(
            ty.is_io(),
            "conforms requires Net, Line, interface, or array"
        );
        Ok(IoValue::from_value(value).is_ok_and(|value| ty.matches_io(&value)))
    }

    /// Declare a connection of this module: `x10 = io(Field)`, or with an
    /// explicit name, `x10 = io("x10", Field)`. Each field is a net. If the
    /// caller passed one, the field is that net; if not, a net is made for it
    /// and the caller gets a handle, `cab.x10`.
    fn io<'v>(
        first: Value<'v>,
        second: Option<Value<'v>>,
        #[starlark(require = named, default = false)] optional: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = globals::store(eval)?;
        let (name, ty, at) = declared("io", first, second, store, eval)?;
        let supplied = declare(store, &name)?;
        let ty = TypeSpec::from_value(ty, &store.globals)?;
        ensure!(ty.is_io(), "io requires Net, Line, interface, or array");
        let value = if let Some(value) = &supplied {
            let value = IoValue::from_value(value.alloc(eval.heap(), &store.globals))?;
            if !ty.matches_io(&value) {
                return Err(EvalError::new(
                    &store.contexts.borrow().last().unwrap().called_at,
                    format!(
                        "interface mismatch for io {name:?}: expected {} (declared at {at})",
                        ty.label(store)
                    ),
                )
                .into());
            }
            value
        } else {
            store.fresh_io(&ty, &pf_ir::escape(&name), true)?
        };
        ty.classify(&value, eval)?;
        {
            let mut fields = vec![];
            value.fields(&name, &mut fields);
            let label = ty.label(store);
            let mut state = store.state.borrow_mut();
            let instance = state.build.current_mut();
            for (field, net) in fields {
                // One junction, one io name: two fields on one net would be
                // two names for it.
                if let Some((other, _)) = instance.io.iter().find(|(_, id)| **id == net.id) {
                    bail!(
                        "io {field} and io {other} of {} are the same net {}; a junction is exposed under one name",
                        instance.path,
                        net.id
                    );
                }
                instance.io.insert(field, net.id);
            }
            let declared = instance
                .aspects
                .entry(IO_ASPECT.into())
                .or_insert_with(|| serde_json::json!({}));
            declared[&name] = if optional {
                serde_json::json!({"type": label, "optional": true})
            } else {
                serde_json::json!({"type": label})
            };
        }
        store
            .contexts
            .borrow_mut()
            .last_mut()
            .unwrap()
            .exports
            .insert(name, value.clone());
        Ok(value.alloc(eval.heap()))
    }

    /// Declare a parameter of this module: `n = config(int, default = 8)`, or
    /// with an explicit name, `n = config("n", int, default = 8)`.
    fn config<'v>(
        first: Value<'v>,
        second: Option<Value<'v>>,
        #[starlark(require = named)] default: Option<Value<'v>>,
        #[starlark(require = named)] allowed: Option<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let store = globals::store(eval)?;
        let (name, ty, _) = declared("config", first, second, store, eval)?;
        let supplied = declare(store, &name)?;
        let path = store.state.borrow().build.current().path.clone();
        let key = match path.split_once('/') {
            Some((_, relative)) => format!("{relative}.{name}"),
            None => name.clone(),
        };
        let supplied = store
            .config_overrides
            .borrow_mut()
            .remove(&key)
            .map(Argument::Json)
            .or(supplied);
        let ty = TypeSpec::from_value(ty, &store.globals)?;
        let value = match supplied {
            Some(value) => value.alloc(eval.heap(), &store.globals),
            None => default.ok_or_else(|| anyhow!("missing required config {name:?}"))?,
        };
        let allowed = allowed
            .map(|v| ListRef::from_value(v).ok_or_else(|| anyhow!("allowed must be a list")))
            .transpose()?;
        if let Some(allowed) = allowed {
            let mut matched = false;
            for choice in allowed.iter() {
                matched |= value.equals(choice).map_err(|e| e.into_anyhow())?;
            }
            ensure!(matched, "config {name:?} is not one of its allowed values");
        }
        let nullable = value.is_none()
            && (default.is_some_and(|v| v.is_none())
                || allowed.is_some_and(|values| values.iter().any(|v| v.is_none())));
        ensure!(
            nullable || config_matches(&ty, value),
            "config {name:?} expects {}",
            ty.label(store)
        );
        let owned = Argument::capture(value, &store.globals, 0)?;
        store
            .state
            .borrow_mut()
            .build
            .current_mut()
            .attributes
            .insert(name, owned.json(store));
        Ok(owned.alloc(eval.heap(), &store.globals))
    }
}
