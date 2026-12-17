//! A function owns its schematic. A location owns what the workshop builds.
//!
//! During evaluation the handles have the paths of the sheets that made
//! them. Resolve placement once, after the last sheet closes. This is the
//! only point where the two trees diverge. Downstream the ordinary assembly
//! hierarchy is authoritative for wiring, placement, reports and the BOM.
//! A moved object records its authoring sheet, so drawings need no copies.
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, ensure};
use pf_ir::{within, Design, End};
use serde_json::{json, Value as Json};
use starlark::{
    environment::GlobalsBuilder,
    eval::Evaluator,
    starlark_module,
    values::{
        dict::DictRef,
        list::ListRef,
        none::NoneType,
        structs::StructRef,
        tuple::{TupleRef, UnpackTuple},
        Value, ValueLike,
    },
};

use crate::{
    globals,
    interfaces::IoValue,
    modules::ModuleValue,
    values::{CableValue, ComponentValue},
    EvalError, Written,
};

#[derive(Default)]
pub(crate) struct Locations {
    // The part placed, the location and the line placing it.
    placed: BTreeMap<String, (String, String)>,
    // A switch can be on the panel and have a handle through the door.
    fitted: BTreeMap<String, BTreeSet<String>>,
    // JSON pointers into authored metadata, before handles become
    // indistinguishable from prose that happens to spell the same path.
    handles: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

fn instance(value: Value) -> anyhow::Result<String> {
    crate::layout::unreached(value)?;
    if let Some(part) = value.downcast_ref::<ComponentValue>() {
        return Ok(part.path.clone());
    }
    if let Some(cable) = value.downcast_ref::<CableValue>() {
        return Ok(cable.path.clone());
    }
    if let Some(module) = value.downcast_ref::<ModuleValue>() {
        return Ok(module.path.clone());
    }
    Err(anyhow!(
        "expected a component or a whole module, got {}",
        value.get_type()
    ))
}

#[starlark_module]
pub(crate) fn definitions(builder: &mut GlobalsBuilder) {
    /// Build a physical assembly from parts on this sheet and its sub-sheets.
    /// The layout function runs in the new assembly. Parts it puts on a
    /// Panel or Enclosure belong to it, as do the other members passed here. A module
    /// that declares a product is placed whole. A location can contain locations.
    ///
    /// # Arguments
    ///
    /// * `name`: the assembly's designation.
    /// * `layout`: a function of no arguments stating the kind and layout.
    /// * `members`: additional parts or modules built here.
    ///
    /// Examples:
    ///
    /// ```python
    /// def cabinet():
    ///     Panel(Rail(Row(card, feed.x1, drain.x2)))
    ///     Cabinet(wiring = ControlWiring)
    /// Location("CAB", cabinet)
    /// Location("FIELD", Skid, feed.pump, drain.pump)
    /// ```
    fn Location<'v>(
        name: &str,
        layout: Value<'v>,
        #[starlark(args)] members: UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let at = globals::sheet_line(eval);
        let mut parts = members
            .items
            .into_iter()
            .map(instance)
            .collect::<anyhow::Result<Vec<_>>>()?;
        let path = {
            let store = globals::store(eval)?;
            store.require_instance()?;
            store
                .layout_only(|file| format!("Location places parts in the layout sheet, {file}"))?;
            let mut state = store.state.borrow_mut();
            let ty = state.build.current().ty.clone().unwrap_or_default();
            let local = pf_ir::escape(name);
            let key = state
                .build
                .current()
                .aspects
                .get("pf.location")
                .and_then(Json::as_str)
                .map_or_else(|| local.clone(), |parent| format!("{parent}.{local}"));
            let path = state.build.begin_module(name, &ty, &at)?;
            state
                .build
                .current_mut()
                .aspects
                .insert("pf.location".into(), key.into());
            if let Some(lines) = globals::sheet_lines(eval) {
                state.written.insert(path.clone(), lines);
            }
            path
        };
        let result = eval.eval_function(layout, &[], &[]);
        let mut state = globals::store(eval)?.state.borrow_mut();
        let assembly = state.build.current().aspects.contains_key("assembly");
        if let Some(fitted) = state.locations.fitted.remove(&path) {
            parts.extend(fitted);
        }
        let closed = state.build.close();
        state.build.end_module();
        result.map_err(|e| anyhow!("{}", e))?;
        closed?;
        ensure!(
            assembly,
            "Location {name} needs an assembly kind such as Cabinet() or Harness()"
        );
        state.locations.place(parts, &path, &at)?;
        Ok(NoneType)
    }

    /// Place parts of transparent functions directly in this assembly.
    /// Their product designations are local to it. On a panel the row
    /// already places its parts, so use this for the rest.
    ///
    /// # Arguments
    ///
    /// * `members`: components and whole modules to install here.
    ///
    /// Examples:
    ///
    /// ```python
    /// Place(lox.pressure.sensor, fuel.pressure.sensor)
    /// ```
    fn Place<'v>(
        #[starlark(args)] members: UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        store.layout_only(|file| format!("Place belongs in the layout sheet, {file}"))?;
        let parts = members
            .items
            .into_iter()
            .map(instance)
            .collect::<anyhow::Result<Vec<_>>>()?;
        let mut state = store.state.borrow_mut();
        let path = state.build.current().path.clone();
        state
            .locations
            .place(parts, &path, &globals::sheet_line(eval))?;
        Ok(NoneType)
    }

    /// Show a shared device or another module on a function's schematic,
    /// restricted to the pins or interface fields on the given circuits.
    /// The circuits must already reach both objects. This connects nothing.
    ///
    /// # Arguments
    ///
    /// * `sheet`: a child function made with Module.
    /// * `device`: a component or a module, reached only at its io.
    /// * `circuits`: the nets or interfaces to show.
    ///
    /// Examples:
    ///
    /// ```python
    /// Show(pressure, inputs, loop)
    /// ```
    fn Show<'v>(
        sheet: Value<'v>,
        device: Value<'v>,
        #[starlark(args)] circuits: UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let store = globals::store(eval)?;
        store.require_instance()?;
        store.schematic_only(|file| format!("Show belongs on the schematic, {file}"))?;
        let target = sheet
            .downcast_ref::<ModuleValue>()
            .ok_or_else(|| anyhow!("Show takes a function module"))?;
        ensure!(
            target.assembly.is_none(),
            "Show belongs on a function; {} is a product with its own interface",
            target.path
        );
        let path = instance(device)?;
        ensure!(path != target.path, "a sheet cannot show itself");
        let mut fields = vec![];
        for value in circuits.items {
            IoValue::from_value(value)?.fields("", &mut fields);
        }
        let nets: BTreeSet<_> = fields.into_iter().map(|(_, net)| net.id).collect();
        ensure!(!nets.is_empty(), "Show needs a net or interface");
        let mut state = store.state.borrow_mut();
        let design = &mut state.build.design;
        let part = design.instance(&path).unwrap();
        let reached: BTreeSet<_> = part
            .io
            .values()
            .chain(
                design
                    .ports
                    .iter()
                    .filter(|p| p.instance == path)
                    .map(|p| &p.net),
            )
            .collect();
        let host = design.instance(&target.path).unwrap();
        for net in &nets {
            ensure!(
                host.io.values().any(|id| id == net),
                "{net} is not an io of {}",
                target.path
            );
            ensure!(reached.contains(net), "{net} does not reach {path}");
        }
        let host = design
            .instances
            .iter_mut()
            .find(|i| i.path == target.path)
            .unwrap();
        host.aspects.insert("pf.function".into(), true.into());
        let shown = host
            .aspects
            .entry("pf.show".into())
            .or_insert_with(|| json!({}));
        ensure!(
            shown.get(&path).is_none(),
            "{path} is already shown on {}",
            target.path
        );
        shown[&path] = json!(nets);
        Ok(NoneType)
    }
}

impl Locations {
    /// Panel and enclosure requirements name actual hardware. Read the
    /// handles before metadata erases their types.
    pub fn fit(&mut self, path: &str, requirement: Value) -> anyhow::Result<()> {
        let subjects = DictRef::from_value(requirement)
            .and_then(|d| {
                d.iter()
                    .find(|(k, _)| k.unpack_str() == Some("at"))
                    .map(|(_, v)| v)
            })
            .and_then(ListRef::from_value)
            .ok_or_else(|| anyhow!("a panel places actual parts"))?;
        let fitted = self.fitted.entry(path.to_owned()).or_default();
        for value in subjects.iter() {
            fitted.insert(instance(value)?);
        }
        Ok(())
    }

    pub fn record(&mut self, path: &str, aspects: Option<Value>) {
        if let Some(dict) = aspects.and_then(DictRef::from_value) {
            for (key, value) in dict.iter() {
                self.track(path, key.unpack_str().unwrap(), value, String::new());
            }
        }
    }

    /// Called only after metadata has checked depth, keys and value types.
    pub fn track(&mut self, path: &str, name: &str, value: Value, pointer: String) {
        fn walk(v: Value, at: String, handles: &mut Vec<String>) {
            let field = |key: &str| format!("{at}/{}", key.replace('~', "~0").replace('/', "~1"));
            if let Some(dict) = DictRef::from_value(v) {
                for (key, value) in dict.iter() {
                    walk(value, field(key.unpack_str().unwrap()), handles);
                }
            } else if let Some(fields) = StructRef::from_value(v) {
                for (key, value) in fields.iter() {
                    walk(value, field(key.as_str()), handles);
                }
            } else if let Some(list) = ListRef::from_value(v) {
                for (n, item) in list.iter().enumerate() {
                    walk(item, format!("{at}/{n}"), handles);
                }
            } else if let Some(tuple) = TupleRef::from_value(v) {
                for (n, item) in tuple.iter().enumerate() {
                    walk(item, format!("{at}/{n}"), handles);
                }
            } else if !v.is_none() && !matches!(v.get_type(), "int" | "float" | "bool" | "string") {
                handles.push(at);
            }
        }
        let handles = self
            .handles
            .entry(path.into())
            .or_default()
            .entry(name.into())
            .or_default();
        walk(value, pointer, handles);
    }

    fn remap(&self, path: &str, key: &str, value: &mut Json, ids: &BTreeMap<String, String>) {
        if let Some(fields) = self.handles.get(path).and_then(|map| map.get(key)) {
            for field in fields {
                if let Some(handle) = value.pointer_mut(field) {
                    references(handle, ids);
                }
            }
        } else {
            // Generated entry ports, leads and terminations.
            if matches!(key, "pf.show" | pf_aspects::LANDS) {
                if let Json::Object(old) = std::mem::take(value) {
                    for (mut key, data) in old {
                        reference(&mut key, ids);
                        value[key] = data;
                    }
                }
            }
            references(value, ids);
        }
    }

    fn place(&mut self, parts: Vec<String>, path: &str, at: &str) -> anyhow::Result<()> {
        for part in parts {
            if let Some((there, line)) = self.placed.get(&part) {
                anyhow::bail!(
                    "{part} cannot be placed in {path}: it is already placed in {there} at {line}"
                );
            }
            ensure!(!within(path, &part), "{part} cannot contain itself");
            self.placed.insert(part, (path.to_owned(), at.to_owned()));
        }
        Ok(())
    }

    pub fn resolve(
        self,
        design: &mut Design,
        written: &mut BTreeMap<String, Written>,
        products: BTreeSet<String>,
    ) -> Result<(), EvalError> {
        // A functional cable can terminate at an exact pin passed by an
        // ancestor, even when no Location was needed. Such a run belongs
        // to the nearest common assembly. A closed product instead ends
        // at its bindings and leaves landing to its parent.
        let mut crossing = false;
        for c in &design.connections {
            for pin in c.ends().into_iter().filter_map(End::port) {
                if within(pin, &c.owner) {
                    continue;
                }
                crossing = true;
                if let Some(product) = products
                    .iter()
                    .find(|p| within(&c.owner, p) && !within(pin, p))
                {
                    return Err(EvalError::new(&c.id,format!("{} reaches outside product {product}. Bind its lead in the product and land it above", c.name())));
                }
            }
        }
        if self.placed.is_empty() && !crossing {
            return Ok(());
        }
        let mut ids = BTreeMap::new();
        let paths = self.assign(design, &mut ids)?;
        self.routes(design, &mut ids, paths)?;
        Self::nets(design, &mut ids);
        self.rewrite(design, &ids);
        // The layout can close a product with bind alone. Keep that
        // boundary even when the parent placed the product elsewhere.
        let products = products
            .into_iter()
            .map(|path| ids.get(&path).cloned().unwrap_or(path))
            .collect();
        Self::boundaries(design, &products)?;
        *written = std::mem::take(written)
            .into_iter()
            .map(|(old, lines)| (ids.remove(&old).unwrap_or(old), lines))
            .collect();
        Ok(())
    }

    fn assign(
        &self,
        design: &mut Design,
        ids: &mut BTreeMap<String, String>,
    ) -> Result<BTreeSet<String>, EvalError> {
        // A whole product can move after its own layout has assigned
        // parts to locations inside it. Resolve each parent first, even
        // when a location was declared after the component it contains.
        for (part, (destination, at)) in &self.placed {
            if design.instance(part).is_none() {
                return Err(EvalError::new(at, format!("no part {part} to place")));
            }
            for outer in self.placed.keys() {
                if part != outer && within(part, outer) && !within(destination, outer) {
                    return Err(EvalError::new(
                        at,
                        format!(
                            "{outer} is placed whole; cannot also place {part} in {destination}"
                        ),
                    ));
                }
            }
        }
        let mut paths = BTreeSet::new();
        for i in &mut design.instances {
            let mut at = i.path.as_str();
            let mut parent = i.parent.as_deref();
            let mut names = vec![i.name()];
            let mut cursor = i.path.as_str();
            let mut visited = BTreeSet::new();
            while let Some(original) = parent {
                let next = if let Some((there, line)) = self.placed.get(cursor) {
                    at = line;
                    there.as_str()
                } else {
                    original
                };
                if !visited.insert(next) {
                    return Err(EvalError::new(at, format!("placement cycle at {next}")));
                }
                cursor = next;
                parent = next.rsplit_once('/').map(|(p, name)| {
                    names.push(name);
                    p
                });
            }
            let path = if i.parent.is_none() {
                i.path.clone()
            } else {
                names.push(cursor);
                names.reverse();
                names.join("/")
            };
            if !paths.insert(path.clone()) {
                return Err(EvalError::new(
                    at,
                    format!("{path} would name two parts in one location"),
                ));
            }
            if path != i.path {
                ids.insert(i.path.clone(), path);
            }
            if let Some((location, _)) = self.placed.get(&i.path) {
                if i.parent.as_ref() != Some(location) {
                    i.aspects.insert("pf.sheet".into(), json!(i.parent));
                    i.parent = Some(location.clone());
                }
            }
        }
        Ok(paths)
    }

    fn routes(
        &self,
        design: &mut Design,
        ids: &mut BTreeMap<String, String>,
        mut paths: BTreeSet<String>,
    ) -> Result<(), EvalError> {
        // A run whose ends have left its original sheet is installed at
        // their nearest common parent. All cores travel with the jacket.
        // Leave an explicit cable placement to normal scope validation.
        let mut routes = BTreeMap::new();
        for c in &design.connections {
            let item = c.cable.as_ref().unwrap_or(&c.id);
            if self.placed.contains_key(item)
                || design
                    .instance(&c.owner)
                    .is_some_and(|i| i.aspects.contains_key("pf.location"))
            {
                continue;
            }
            for port in c.ends().into_iter().filter_map(End::port) {
                let part = port.split_once(':').unwrap().0;
                let path = ids.get(part).map_or(part, String::as_str);
                let owner = routes
                    .entry(item.clone())
                    .or_insert_with(|| path.rsplit_once('/').unwrap().0.to_owned());
                include(owner, path);
            }
        }
        for i in &mut design.instances {
            let Some(owner) = routes.get(&i.path) else {
                continue;
            };
            let Some(parent) = &i.parent else {
                continue;
            };
            if !within(owner, ids.get(parent).unwrap_or(parent)) {
                let path = format!("{owner}/{}", i.name());
                if !paths.insert(path.clone()) {
                    return Err(EvalError::new(
                        &i.path,
                        format!("two cables installed as {path}"),
                    ));
                }
                ids.insert(i.path.clone(), path);
                i.aspects.insert("pf.sheet".into(), json!(i.parent));
                i.parent = Some(owner.clone());
            }
        }
        for c in &mut design.connections {
            let current = ids.get(&c.owner).unwrap_or(&c.owner);
            let owner = c
                .cable
                .as_ref()
                .and_then(|path| ids.get(path))
                .map(|path| path.rsplit_once('/').unwrap().0)
                .or_else(|| {
                    routes
                        .get(&c.id)
                        .filter(|path| !within(path, current))
                        .map(String::as_str)
                })
                .unwrap_or(current);
            if owner != c.owner {
                c.owner = owner.to_owned();
                ids.insert(c.id.clone(), format!("{}/connection:{}", c.owner, c.name()));
            }
        }
        Ok(())
    }

    fn nets(design: &mut Design, ids: &mut BTreeMap<String, String>) {
        // A private net that now spans locations lives at their common
        // ancestor. Qualify its name by the function to keep two identical
        // channels' local nets distinct. The ports and their nets do not
        // change, only their addresses.
        let moved = |path: &str| ids.get(path).cloned().unwrap_or_else(|| path.to_owned());
        let mut owners: BTreeMap<_, _> = design
            .nets
            .iter()
            .map(|n| (n.id.clone(), moved(&n.owner)))
            .collect();
        for port in &design.ports {
            include(owners.get_mut(&port.net).unwrap(), &moved(&port.instance));
        }
        for i in &design.instances {
            for net in i.io.values() {
                include(owners.get_mut(net).unwrap(), &moved(&i.path));
            }
        }
        for c in &design.connections {
            include(owners.get_mut(&c.net).unwrap(), &c.owner);
        }
        for n in &mut design.nets {
            let owner = owners.remove(&n.id).unwrap();
            if owner == n.owner {
                continue;
            }
            let mut local = n.id.split_once("/net:").unwrap().1.to_string();
            let original = ids.get(&n.owner).unwrap_or(&n.owner);
            if &owner != original {
                let prefix = original.strip_prefix(&format!("{owner}/")).unwrap();
                local = format!(
                    "{}.{}",
                    prefix
                        .split('/')
                        .map(pf_ir::escape)
                        .collect::<Vec<_>>()
                        .join("."),
                    local
                );
            }
            ids.insert(n.id.clone(), format!("{owner}/net:{local}"));
            n.owner = owner;
        }
        for port in &mut design.ports {
            if let Some(path) = ids.get(&port.instance) {
                port.instance = path.clone();
                ids.insert(port.id.clone(), format!("{path}:{}", port.name));
            }
        }
    }

    fn rewrite(&self, design: &mut Design, ids: &BTreeMap<String, String>) {
        let rename = |id: &mut String| {
            if let Some(new) = ids.get(id) {
                id.clone_from(new);
            }
        };
        for i in &mut design.instances {
            for (key, value) in &mut i.aspects {
                self.remap(&i.path, key, value, ids);
            }
            rename(&mut i.path);
            if let Some(parent) = &mut i.parent {
                rename(parent);
            }
            for id in i.io.values_mut() {
                rename(id);
            }
        }
        for n in &mut design.nets {
            rename(&mut n.id);
            for port in &mut n.ports {
                rename(port);
            }
        }
        for p in &mut design.ports {
            rename(&mut p.id);
            rename(&mut p.net);
        }
        for c in &mut design.connections {
            for (key, value) in &mut c.aspects {
                self.remap(&c.id, key, value, ids);
            }
            rename(&mut c.id);
            rename(&mut c.net);
            for end in [&mut c.a, &mut c.b] {
                if let End::Port(port) = end {
                    rename(port);
                }
            }
            if let Some(cable) = &mut c.cable {
                rename(cable);
            }
        }
    }

    fn boundaries(design: &mut Design, products: &BTreeSet<String>) -> Result<(), EvalError> {
        // A location has no authored interface. Its boundary is exactly
        // the nets with a port on each side. No wire or terminal is added.
        let mut on = BTreeMap::<_, Vec<_>>::new();
        for p in &design.ports {
            on.entry(&p.net).or_default().push(p);
        }
        for location in design
            .instances
            .iter_mut()
            .filter(|i| i.aspects.contains_key("pf.location"))
        {
            for (net, ports) in &on {
                let inside = |p: &&pf_ir::Port| within(&p.instance, &location.path);
                if ports.iter().all(inside) {
                    continue;
                }
                if let Some(port) = ports.iter().copied().filter(inside).min_by_key(|p| &p.id) {
                    let relative = &port.instance[location.path.len() + 1..];
                    location.io.insert(
                        format!("{}.{}", pf_ir::escape(relative), pf_ir::escape(&port.name)),
                        (*net).clone(),
                    );
                }
            }
        }
        // A lead built on a location's bench can land outside. Preserve
        // the named destination using the ordinary io and landing records
        // consumed by routing, termination tables and the system drawing.
        let mut landed = Vec::new();
        for location in design
            .instances
            .iter()
            .filter(|i| i.aspects.contains_key("pf.location"))
        {
            for c in design
                .connections
                .iter_mut()
                .filter(|c| c.owner == location.path)
            {
                for (side, end) in [("a", &mut c.a), ("b", &mut c.b)] {
                    let End::Port(id) = end else { continue };
                    if within(id, &location.path) {
                        continue;
                    }
                    let Some((field, _)) = location.io.iter().find(|(_, net)| **net == c.net)
                    else {
                        continue;
                    };
                    landed.push((
                        location.parent.clone().unwrap(),
                        format!("{}#{side}", c.id),
                        id.clone(),
                    ));
                    *end = End::Io(field.clone());
                }
            }
        }
        for (parent, end, port) in landed {
            let host = design
                .instances
                .iter_mut()
                .find(|i| i.path == parent)
                .unwrap();
            let map = host
                .aspects
                .entry(pf_aspects::LANDS.into())
                .or_insert_with(|| json!({}));
            map.as_object_mut()
                .ok_or_else(|| EvalError::new(&parent, "pf.lands must be an object"))?
                .insert(end, port.into());
        }
        // A functional module whose hardware was distributed across
        // locations is not another physical body of the system.
        let mut functions = BTreeSet::new();
        for i in &design.instances {
            let mut at = i.aspects.get("pf.sheet").and_then(Json::as_str);
            while let Some(path) = at {
                let sheet = design.instance(path).unwrap();
                if products.contains(path) || sheet.aspects.contains_key("assembly") {
                    break;
                }
                functions.insert(path.to_owned());
                at = sheet.parent.as_deref();
            }
        }
        for i in &mut design.instances {
            if functions.contains(&i.path) {
                i.aspects.insert("pf.function".into(), true.into());
                i.aspects.remove(pf_aspects::ENTRIES);
            }
        }
        Ok(())
    }
}

fn include(owner: &mut String, path: &str) {
    while !within(path, owner) {
        owner.truncate(owner.rfind('/').expect("all instances share a design root"));
    }
}

fn reference(text: &mut String, ids: &BTreeMap<String, String>) {
    let id = text.split_once('#').map_or(text.as_str(), |(id, _)| id);
    if let Some(new) = ids.get(id) {
        text.replace_range(..id.len(), new);
    }
}

fn references(value: &mut Json, ids: &BTreeMap<String, String>) {
    match value {
        Json::String(text) => reference(text, ids),
        Json::Array(values) => values.iter_mut().for_each(|v| references(v, ids)),
        Json::Object(values) => values.values_mut().for_each(|v| references(v, ids)),
        _ => {}
    }
}
