// SPDX-License-Identifier: Apache-2.0

//! Print each template of a package: fields, signatories, observers, precondition and
//! choices, with the compiled expressions in a compact notation. Types are erased from
//! expressions.

use crate::forms::local;
use crate::package::{Dar, Package, lf};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

pub fn templates(dar: &Dar, p: &Package) -> Result<usize, Box<dyn Error>> {
    let mut found = 0;
    for module in &p.ast.modules {
        let module_name = p.dotted(module.name_interned_dname);
        for t in &module.templates {
            found += 1;
            let name = p.dotted(t.tycon_interned_dname);
            println!("\ntemplate {module_name}:{name}");
            println!("  fields:");
            for (field, ty) in record_fields(p, module, t.tycon_interned_dname)? {
                println!("    {field} : {ty}");
            }
            println!("  parameter bound as: {}", p.string(t.param_interned_str));
            let mut printed = BTreeSet::new();
            let items = [
                ("signatories", &t.signatories),
                ("observers", &t.observers),
                ("precondition", &t.precond),
            ];
            for (label, e) in items {
                item(dar, p, "  ", label, e.as_ref(), &mut printed)?;
            }
            println!(
                "  contract key: {}",
                if t.key.is_some() { "yes" } else { "none" }
            );
            println!("  interface instances: {}", t.implements.len());
            for c in &t.choices {
                let arg = c.arg_binder.as_ref().ok_or("choice without argument")?;
                println!("  choice {}", p.string(c.name_interned_str));
                println!("    consuming: {}", c.consuming);
                println!(
                    "    argument: {} : {}",
                    p.string(arg.var_interned_str),
                    type_name(p, arg.r#type.as_ref())
                );
                for (field, ty) in argument_fields(p, arg.r#type.as_ref())? {
                    println!("      {field} : {ty}");
                }
                println!("    returns: {}", type_name(p, c.ret_type.as_ref()));
                item(
                    dar,
                    p,
                    "    ",
                    "controllers",
                    c.controllers.as_ref(),
                    &mut printed,
                )?;
                println!(
                    "    choice observers: {}",
                    opt(dar, p, c.observers.as_ref())
                );
                item(dar, p, "    ", "body", c.update.as_ref(), &mut printed)?;
            }
        }
    }
    println!("\ntemplates: {found}");
    Ok(found)
}

/// One expression of a template: as compiled, what it is made of once its own helper
/// values are followed, and each helper not printed yet for this template.
fn item(
    dar: &Dar,
    p: &Package,
    indent: &str,
    label: &str,
    e: Option<&lf::Expr>,
    printed: &mut BTreeSet<String>,
) -> Result<(), Box<dyn Error>> {
    let Some(e) = e else {
        println!("{indent}{label}: none");
        return Ok(());
    };
    println!("{indent}{label}: {}", expr(dar, p, e));
    let code = local(dar, p, e)?;
    println!("{indent}  expression kinds: {}", list(&code.forms.expr));
    println!("{indent}  update kinds: {}", list(&code.forms.update));
    println!("{indent}  builtins: {}", list(&code.forms.builtin));
    let mut modules: BTreeMap<String, u32> = BTreeMap::new();
    for (_, module, _) in &code.external {
        *modules.entry(module.clone()).or_default() += 1;
    }
    let modules: BTreeSet<String> = modules
        .into_iter()
        .map(|(module, n)| format!("{module} ({n})"))
        .collect();
    println!("{indent}  library values referenced: {}", list(&modules));
    let values = dar.values();
    for key in code.helpers {
        if !printed.insert(format!("{}:{}", key.1, key.2)) {
            continue;
        }
        if let Some(body) = values.get(&key).and_then(|(_, def)| def.expr.as_ref()) {
            println!(
                "{indent}  where {}:{} = {}",
                key.1,
                key.2,
                expr(dar, p, body)
            );
        }
    }
    Ok(())
}

fn list(set: &BTreeSet<String>) -> String {
    if set.is_empty() {
        "none".into()
    } else {
        set.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

fn record_fields(
    p: &Package,
    module: &lf::Module,
    name: i32,
) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let wanted = p.dotted(name);
    for d in &module.data_types {
        if p.dotted(d.name_interned_dname) == wanted
            && let Some(lf::def_data_type::DataCons::Record(r)) = &d.data_cons
        {
            return Ok(r
                .fields
                .iter()
                .map(|f| {
                    (
                        p.string(f.field_interned_str).to_string(),
                        type_name(p, f.r#type.as_ref()),
                    )
                })
                .collect());
        }
    }
    Err(format!("no record type {wanted}").into())
}

/// The fields of a choice argument whose record type is declared in this package. The
/// `Archive` argument is declared in the standard library and has no field.
fn argument_fields(
    p: &Package,
    t: Option<&lf::Type>,
) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    use lf::r#type::Sum;
    match t.and_then(|t| t.sum.as_ref()) {
        Some(Sum::InternedType(i)) => argument_fields(p, p.ast.interned_types.get(*i as usize)),
        Some(Sum::Con(c)) => {
            let tycon = c.tycon.as_ref().ok_or("type constructor without a name")?;
            let module = tycon.module.as_ref().ok_or("type without a module")?;
            if p.target(module.package_id.as_ref())? != p.id {
                return Ok(Vec::new());
            }
            let wanted = p.dotted(module.module_name_interned_dname);
            let found = p
                .ast
                .modules
                .iter()
                .find(|m| p.dotted(m.name_interned_dname) == wanted)
                .ok_or("argument type's module is missing")?;
            record_fields(p, found, tycon.name_interned_dname)
        }
        _ => Err("choice argument is not a record type".into()),
    }
}

fn type_name(p: &Package, t: Option<&lf::Type>) -> String {
    use lf::r#type::Sum;
    match t.and_then(|t| t.sum.as_ref()) {
        Some(Sum::InternedType(i)) => type_name(p, p.ast.interned_types.get(*i as usize)),
        Some(Sum::Builtin(b)) => {
            let head = lf::BuiltinType::try_from(b.builtin)
                .map_or("?", |b| b.as_str_name())
                .to_string();
            applied(p, head, &b.args)
        }
        Some(Sum::Con(c)) => applied(p, p.tycon(c.tycon.as_ref()), &c.args),
        Some(Sum::Var(v)) => applied(p, p.string(v.var_interned_str).to_string(), &v.args),
        Some(Sum::Tapp(a)) => {
            let head = type_name(p, a.lhs.as_deref());
            let arg = type_name(p, a.rhs.as_deref());
            if arg.contains(' ') {
                format!("{head} ({arg})")
            } else {
                format!("{head} {arg}")
            }
        }
        _ => "?".into(),
    }
}

fn applied(p: &Package, head: String, args: &[lf::Type]) -> String {
    args.iter().fold(head, |acc, a| {
        let a = type_name(p, Some(a));
        if a.contains(' ') {
            format!("{acc} ({a})")
        } else {
            format!("{acc} {a}")
        }
    })
}

fn opt(dar: &Dar, p: &Package, e: Option<&lf::Expr>) -> String {
    e.map_or_else(|| "none".into(), |e| expr(dar, p, e))
}

fn expr(dar: &Dar, p: &Package, e: &lf::Expr) -> String {
    use lf::expr::Sum;
    let x = |e: &Option<Box<lf::Expr>>| e.as_ref().map_or_else(String::new, |e| expr(dar, p, e));
    let s = |i: i32| p.string(i).to_string();
    let Some(sum) = &p.resolve(e).sum else {
        return "?".into();
    };
    match sum {
        Sum::VarInternedStr(i) => s(*i),
        Sum::Val(v) => match p.value_key(v) {
            Ok((id, module, name)) if id == p.id => format!("{module}:{name}"),
            Ok((id, module, name)) => {
                let pkg = dar.packages.get(&id).map_or("?", |q| q.name());
                // The standard packages are split into many; the module says enough.
                let pkg = if pkg.starts_with("daml-prim") {
                    "daml-prim"
                } else if pkg.starts_with("daml-stdlib") {
                    "daml-stdlib"
                } else {
                    pkg
                };
                format!("{pkg}/{module}:{name}")
            }
            Err(e) => e,
        },
        Sum::Builtin(b) => lf::BuiltinFunction::try_from(*b)
            .map_or_else(|_| "?".into(), |b| b.as_str_name().to_string()),
        Sum::BuiltinCon(c) => match lf::BuiltinCon::try_from(*c) {
            Ok(lf::BuiltinCon::ConUnit) => "()".into(),
            Ok(lf::BuiltinCon::ConFalse) => "False".into(),
            Ok(lf::BuiltinCon::ConTrue) => "True".into(),
            Err(_) => "?".into(),
        },
        Sum::BuiltinLit(l) => match &l.sum {
            Some(lf::builtin_lit::Sum::TextInternedStr(i)) => format!("{:?}", p.string(*i)),
            Some(lf::builtin_lit::Sum::Int64(n)) => n.to_string(),
            other => format!("{other:?}"),
        },
        Sum::RecCon(r) => {
            let fields: Vec<_> = r
                .fields
                .iter()
                .map(|f| {
                    let value = f
                        .expr
                        .as_ref()
                        .map_or_else(String::new, |e| expr(dar, p, e));
                    format!("{} = {value}", s(f.field_interned_str))
                })
                .collect();
            let ty = p.tycon(r.tycon.as_ref().and_then(|t| t.tycon.as_ref()));
            format!("{ty}{{{}}}", fields.join(", "))
        }
        Sum::RecProj(r) => format!("{}.{}", x(&r.record), s(r.field_interned_str)),
        Sum::RecUpd(r) => format!(
            "{}{{{} := {}}}",
            x(&r.record),
            s(r.field_interned_str),
            x(&r.update)
        ),
        Sum::VariantCon(v) => format!(
            "{}.{}({})",
            p.tycon(v.tycon.as_ref().and_then(|t| t.tycon.as_ref())),
            s(v.variant_con_interned_str),
            x(&v.variant_arg)
        ),
        Sum::StructProj(r) => format!("{}.{}", x(&r.r#struct), s(r.field_interned_str)),
        Sum::StructCon(r) => {
            let fields: Vec<_> = r
                .fields
                .iter()
                .map(|f| {
                    let value = f
                        .expr
                        .as_ref()
                        .map_or_else(String::new, |e| expr(dar, p, e));
                    format!("{} = {value}", s(f.field_interned_str))
                })
                .collect();
            format!("<{}>", fields.join(", "))
        }
        Sum::App(a) => {
            let args: Vec<_> = a.args.iter().map(|a| expr(dar, p, a)).collect();
            format!("({} {})", x(&a.fun), args.join(" "))
        }
        Sum::TyApp(a) => x(&a.expr),
        Sum::TyAbs(a) => x(&a.body),
        Sum::Abs(a) => {
            let names: Vec<_> = a.param.iter().map(|v| s(v.var_interned_str)).collect();
            format!("(\\{} -> {})", names.join(" "), x(&a.body))
        }
        Sum::Case(c) => {
            let alts: Vec<_> = c
                .alts
                .iter()
                .map(|alt| {
                    let body = alt
                        .body
                        .as_ref()
                        .map_or_else(String::new, |e| expr(dar, p, e));
                    format!("{} -> {body}", pattern(p, alt))
                })
                .collect();
            format!("case {} of {{{}}}", x(&c.scrut), alts.join("; "))
        }
        Sum::Let(b) => block(dar, p, b, "let", "="),
        Sum::Nil(_) => "[]".into(),
        Sum::Cons(c) => {
            let front: Vec<_> = c.front.iter().map(|a| expr(dar, p, a)).collect();
            format!("([{}] ++ {})", front.join(", "), x(&c.tail))
        }
        Sum::Update(u) => update(dar, p, u),
        _ => format!("<{}>", crate::forms::expr_kind(sum)),
    }
}

fn pattern(p: &Package, alt: &lf::CaseAlt) -> String {
    use lf::case_alt::Sum;
    let s = |i: i32| p.string(i).to_string();
    match &alt.sum {
        Some(Sum::Default(_)) => "_".into(),
        Some(Sum::Variant(v)) => format!(
            "{}.{} {}",
            p.tycon(v.con.as_ref()),
            s(v.variant_interned_str),
            s(v.binder_interned_str)
        ),
        Some(Sum::BuiltinCon(c)) => match lf::BuiltinCon::try_from(*c) {
            Ok(lf::BuiltinCon::ConUnit) => "()".into(),
            Ok(lf::BuiltinCon::ConFalse) => "False".into(),
            Ok(lf::BuiltinCon::ConTrue) => "True".into(),
            Err(_) => "?".into(),
        },
        Some(Sum::Nil(_)) => "[]".into(),
        Some(Sum::Cons(c)) => format!(
            "{} :: {}",
            s(c.var_head_interned_str),
            s(c.var_tail_interned_str)
        ),
        Some(Sum::OptionalNone(_)) => "None".into(),
        Some(Sum::OptionalSome(o)) => format!("Some {}", s(o.var_body_interned_str)),
        Some(Sum::Enum(e)) => s(e.constructor_interned_str),
        None => "?".into(),
    }
}

fn block(dar: &Dar, p: &Package, b: &lf::Block, head: &str, arrow: &str) -> String {
    let binds: Vec<_> = b
        .bindings
        .iter()
        .map(|bind| {
            let name = bind
                .binder
                .as_ref()
                .map_or("?", |v| p.string(v.var_interned_str));
            let bound = bind
                .bound
                .as_ref()
                .map_or_else(String::new, |e| expr(dar, p, e));
            format!("{name} {arrow} {bound}")
        })
        .collect();
    let body = b
        .body
        .as_ref()
        .map_or_else(String::new, |e| expr(dar, p, e));
    format!("{head} {{{}}} in {body}", binds.join("; "))
}

fn update(dar: &Dar, p: &Package, u: &lf::Update) -> String {
    use lf::update::Sum;
    let x = |e: &Option<Box<lf::Expr>>| e.as_ref().map_or_else(String::new, |e| expr(dar, p, e));
    match &u.sum {
        Some(Sum::Pure(v)) => format!("pure {}", x(&v.expr)),
        Some(Sum::Block(b)) => block(dar, p, b, "do", "<-"),
        Some(Sum::Create(c)) => format!("create {} {}", p.tycon(c.template.as_ref()), x(&c.expr)),
        Some(Sum::Exercise(e)) => format!(
            "exercise {}.{} {} {}",
            p.tycon(e.template.as_ref()),
            p.string(e.choice_interned_str),
            x(&e.cid),
            x(&e.arg)
        ),
        Some(Sum::Fetch(f)) => format!("fetch {} {}", p.tycon(f.template.as_ref()), x(&f.cid)),
        Some(Sum::GetTime(_)) => "get_time".into(),
        Some(Sum::EmbedExpr(e)) => x(&e.body),
        Some(Sum::LedgerTimeLt(e)) => format!("ledger_time_lt {}", expr(dar, p, e)),
        Some(other) => format!("<{}>", crate::forms::update_kind(other)),
        None => "?".into(),
    }
}
