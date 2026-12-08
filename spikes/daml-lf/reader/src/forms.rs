// SPDX-License-Identifier: Apache-2.0

//! Which forms of the language are used. `walk` visits one expression; `report` follows
//! every value reference from the templates' expressions through all packages. That
//! closure is an upper bound on what evaluation reaches: a referenced type-class
//! dictionary brings in all of its methods.

use crate::package::{Dar, Package, ValueKey, lf};
use prost::Message;
use std::collections::BTreeSet;
use std::error::Error;

const DESCRIPTORS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/descriptors.bin"));

#[derive(Default)]
pub struct Forms {
    pub expr: BTreeSet<String>,
    pub update: BTreeSet<String>,
    pub builtin: BTreeSet<String>,
    pub pattern: BTreeSet<String>,
    pub builtin_type_of_literal: BTreeSet<String>,
    /// Interned expressions already visited, so a shared one is walked once. Its forms
    /// and references are in the same `Forms` and reference set already.
    visited: BTreeSet<(String, i32)>,
}

pub fn expr_kind(sum: &lf::expr::Sum) -> String {
    variant_name(sum)
}

pub fn update_kind(sum: &lf::update::Sum) -> String {
    variant_name(sum)
}

/// The name of a oneof variant, as the `.proto` file spells it.
fn variant_name(value: &impl std::fmt::Debug) -> String {
    let debug = format!("{value:?}");
    let camel = debug.split(['(', ' ', '{']).next().unwrap_or("?");
    let mut out = String::new();
    for (i, c) in camel.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

pub fn walk(
    p: &Package,
    e: &lf::Expr,
    forms: &mut Forms,
    refs: &mut BTreeSet<ValueKey>,
) -> Result<(), Box<dyn Error>> {
    use lf::expr::Sum;
    let Some(sum) = &e.sum else {
        return Err("expression with no form".into());
    };
    // Interning is part of the encoding, not a form of the language.
    if let Sum::InternedExpr(i) = sum {
        if forms.visited.insert((p.id.clone(), *i)) {
            walk(p, &p.ast.interned_exprs[*i as usize], forms, refs)?;
        }
        return Ok(());
    }
    forms.expr.insert(expr_kind(sum));
    let mut children: Vec<&lf::Expr> = Vec::new();
    match sum {
        Sum::VarInternedStr(_)
        | Sum::BuiltinCon(_)
        | Sum::EnumCon(_)
        | Sum::Nil(_)
        | Sum::OptionalNone(_)
        | Sum::TypeRep(_) => {}
        Sum::Val(v) => {
            refs.insert(p.value_key(v)?);
        }
        Sum::Builtin(b) => {
            let b = lf::BuiltinFunction::try_from(*b)?;
            forms.builtin.insert(b.as_str_name().to_string());
        }
        Sum::BuiltinLit(l) => {
            if let Some(lit) = &l.sum {
                forms.builtin_type_of_literal.insert(variant_name(lit));
            }
        }
        Sum::RecCon(r) => children.extend(r.fields.iter().filter_map(|f| f.expr.as_ref())),
        Sum::RecProj(r) => children.extend(r.record.as_deref()),
        Sum::RecUpd(r) => {
            children.extend(r.record.as_deref());
            children.extend(r.update.as_deref());
        }
        Sum::VariantCon(v) => children.extend(v.variant_arg.as_deref()),
        Sum::StructCon(s) => children.extend(s.fields.iter().filter_map(|f| f.expr.as_ref())),
        Sum::StructProj(s) => children.extend(s.r#struct.as_deref()),
        Sum::StructUpd(s) => {
            children.extend(s.r#struct.as_deref());
            children.extend(s.update.as_deref());
        }
        Sum::App(a) => {
            children.extend(a.fun.as_deref());
            children.extend(a.args.iter());
        }
        Sum::TyApp(a) => children.extend(a.expr.as_deref()),
        Sum::Abs(a) => children.extend(a.body.as_deref()),
        Sum::TyAbs(a) => children.extend(a.body.as_deref()),
        Sum::Case(c) => {
            children.extend(c.scrut.as_deref());
            for alt in &c.alts {
                if let Some(pattern) = &alt.sum {
                    forms.pattern.insert(variant_name(pattern));
                }
                children.extend(alt.body.as_ref());
            }
        }
        Sum::Let(b) => block_children(b, &mut children),
        Sum::Cons(c) => {
            children.extend(c.front.iter());
            children.extend(c.tail.as_deref());
        }
        Sum::OptionalSome(o) => children.extend(o.value.as_deref()),
        Sum::ToAny(a) => children.extend(a.expr.as_deref()),
        Sum::FromAny(a) => children.extend(a.expr.as_deref()),
        Sum::ToAnyException(a) => children.extend(a.expr.as_deref()),
        Sum::FromAnyException(a) => children.extend(a.expr.as_deref()),
        Sum::Throw(t) => children.extend(t.exception_expr.as_deref()),
        Sum::Update(u) => {
            use lf::update::Sum as U;
            let Some(update) = &u.sum else {
                return Err("update with no form".into());
            };
            forms.update.insert(update_kind(update));
            match update {
                U::Pure(v) => children.extend(v.expr.as_deref()),
                U::Block(b) => block_children(b, &mut children),
                U::Create(c) => children.extend(c.expr.as_deref()),
                U::Exercise(x) => {
                    children.extend(x.cid.as_deref());
                    children.extend(x.arg.as_deref());
                }
                U::Fetch(f) => children.extend(f.cid.as_deref()),
                U::GetTime(_) => {}
                U::EmbedExpr(x) => children.extend(x.body.as_deref()),
                U::TryCatch(t) => {
                    children.extend(t.try_expr.as_deref());
                    children.extend(t.catch_expr.as_deref());
                }
                U::LedgerTimeLt(x) => children.push(x),
                other => {
                    return Err(format!("update form not walked: {}", update_kind(other)).into());
                }
            }
        }
        // A form this walker cannot see into would make the counts too small.
        other => return Err(format!("expression form not walked: {}", expr_kind(other)).into()),
    }
    for child in children {
        walk(p, child, forms, refs)?;
    }
    Ok(())
}

fn block_children<'a>(b: &'a lf::Block, out: &mut Vec<&'a lf::Expr>) {
    out.extend(b.bindings.iter().filter_map(|bind| bind.bound.as_ref()));
    out.extend(b.body.as_deref());
}

/// The code of one template expression: itself and every value of its own package that
/// it reaches. The compiler lifts most of a template into such helper values. References
/// into other packages are returned, not followed.
pub struct Local {
    pub forms: Forms,
    pub helpers: Vec<ValueKey>,
    pub external: BTreeSet<ValueKey>,
}

pub fn local(dar: &Dar, p: &Package, root: &lf::Expr) -> Result<Local, Box<dyn Error>> {
    let values = dar.values();
    let mut forms = Forms::default();
    let mut found = BTreeSet::new();
    walk(p, root, &mut forms, &mut found)?;
    let mut helpers = Vec::new();
    let mut external = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut pending: Vec<ValueKey> = found.into_iter().collect();
    let mut next = 0;
    while next < pending.len() {
        let key = pending[next].clone();
        next += 1;
        if !seen.insert(key.clone()) {
            continue;
        }
        if key.0 != p.id {
            external.insert(key);
            continue;
        }
        let (_, def) = values
            .get(&key)
            .ok_or_else(|| format!("unresolved value {key:?}"))?;
        let mut more = BTreeSet::new();
        if let Some(e) = &def.expr {
            // `more` collects every helper's references; a shared expression seen
            // before has already put its references into the work list.
            walk(p, e, &mut forms, &mut more)?;
        }
        helpers.push(key);
        pending.extend(more);
    }
    Ok(Local {
        forms,
        helpers,
        external,
    })
}

/// Follow every value reference reachable from `roots`.
fn close(
    dar: &Dar,
    roots: Vec<(&Package, &lf::Expr)>,
) -> Result<(Forms, usize, BTreeSet<String>), Box<dyn Error>> {
    let values = dar.values();
    let mut forms = Forms::default();
    let mut pending = BTreeSet::new();
    for (p, e) in roots {
        walk(p, e, &mut forms, &mut pending)?;
    }
    let mut seen = BTreeSet::new();
    let mut packages = BTreeSet::new();
    while let Some(key) = pending.pop_first() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let (p, def) = values
            .get(&key)
            .ok_or_else(|| format!("unresolved value {key:?}"))?;
        packages.insert(p.id.clone());
        if let Some(e) = &def.expr {
            walk(p, e, &mut forms, &mut pending)?;
        }
    }
    Ok((forms, seen.len(), packages))
}

pub fn report(dar: &Dar, main: &Package) -> Result<(), Box<dyn Error>> {
    let mut roots: Vec<(&Package, &lf::Expr)> = Vec::new();
    for t in main.ast.modules.iter().flat_map(|m| &m.templates) {
        let template = [&t.precond, &t.signatories, &t.observers];
        roots.extend(template.into_iter().flatten().map(|e| (main, e)));
        for c in &t.choices {
            let choice = [&c.controllers, &c.observers, &c.update];
            roots.extend(
                choice
                    .into_iter()
                    .filter_map(|e| e.as_ref().map(|e| (main, e))),
            );
        }
    }
    let (reached, values, packages) = close(dar, roots)?;

    let mut library = Vec::new();
    let mut exceptions = 0;
    let mut interfaces = 0;
    let mut definitions = 0;
    for p in dar.packages.values().filter(|p| p.id != main.id) {
        for m in &p.ast.modules {
            definitions += m.values.len();
            exceptions += m.exceptions.len();
            interfaces += m.interfaces.len();
            library.extend(
                m.values
                    .iter()
                    .filter_map(|v| v.expr.as_ref().map(|e| (p, e))),
            );
        }
    }
    let (lib, _, _) = close(dar, library)?;

    println!("\nreached from the four templates through every value reference:");
    println!(
        "  value definitions: {values}, from {} packages",
        packages.len()
    );
    print_forms(&reached)?;
    println!("\nevery value definition of the standard packages in the DAR:");
    println!(
        "  value definitions: {definitions} in {} packages; exceptions: {exceptions}; interfaces: {interfaces}",
        dar.packages.len() - 1
    );
    print_forms(&lib)?;
    Ok(())
}

fn print_forms(f: &Forms) -> Result<(), Box<dyn Error>> {
    let set = prost_types::FileDescriptorSet::decode(DESCRIPTORS)?;
    let file = set
        .file
        .iter()
        .find(|f| f.package() == "daml_lf_2")
        .ok_or("no daml_lf_2 descriptor")?;
    // Numbers of 1000 and up are dev-only forms in these definitions. `interned_expr`
    // is left out: it is how an expression is stored, not a form.
    let oneof = |message: &str| -> Result<usize, String> {
        let m = file
            .message_type
            .iter()
            .find(|m| m.name() == message)
            .ok_or_else(|| format!("no message {message}"))?;
        Ok(m.field
            .iter()
            .filter(|f| f.oneof_index.is_some() && f.number() < 1000)
            .filter(|f| f.name() != "interned_expr")
            .count())
    };
    let builtins = file
        .enum_type
        .iter()
        .find(|e| e.name() == "BuiltinFunction")
        .ok_or("no BuiltinFunction")?
        .value
        .iter()
        .filter(|v| v.number() < 1000)
        .count();
    let line = |label: &str, used: &BTreeSet<String>, defined: usize| {
        let names = used.iter().cloned().collect::<Vec<_>>().join(", ");
        println!("  {label}: {} of {defined}: {names}", used.len());
    };
    line("expression forms", &f.expr, oneof("Expr")?);
    line("update forms", &f.update, oneof("Update")?);
    line("case patterns", &f.pattern, oneof("CaseAlt")?);
    line("builtin functions", &f.builtin, builtins);
    line(
        "literal kinds",
        &f.builtin_type_of_literal,
        oneof("BuiltinLit")?,
    );
    Ok(())
}
