// SPDX-License-Identifier: Apache-2.0

//! The DAR (a zip), the archives inside it and name resolution through the intern tables.

use prost::Message;
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Read;

pub mod archive {
    include!(concat!(env!("OUT_DIR"), "/daml_lf.rs"));
}
pub mod lf {
    include!(concat!(env!("OUT_DIR"), "/daml_lf_2.rs"));
}

pub struct Package {
    /// The archive's declared hash, which is the package id.
    pub id: String,
    pub minor: String,
    pub ast: lf::Package,
}

/// A value definition's address: package id, module, name.
pub type ValueKey = (String, String, String);

impl Package {
    pub fn string(&self, index: i32) -> &str {
        &self.ast.interned_strings[index as usize]
    }

    pub fn dotted(&self, index: i32) -> String {
        self.ast.interned_dotted_names[index as usize]
            .segments_interned_str
            .iter()
            .map(|s| self.string(*s))
            .collect::<Vec<_>>()
            .join(".")
    }

    pub fn name(&self) -> &str {
        self.ast
            .metadata
            .as_ref()
            .map_or("?", |m| self.string(m.name_interned_str))
    }

    pub fn version(&self) -> &str {
        self.ast
            .metadata
            .as_ref()
            .map_or("?", |m| self.string(m.version_interned_str))
    }

    /// An expression with any interning followed. LF 2.2 packages from this compiler
    /// keep most expressions in a per-package table.
    pub fn resolve<'a>(&'a self, mut e: &'a lf::Expr) -> &'a lf::Expr {
        while let Some(lf::expr::Sum::InternedExpr(i)) = &e.sum {
            e = &self.ast.interned_exprs[*i as usize];
        }
        e
    }

    /// The package id a reference inside this package points at.
    pub fn target(&self, id: Option<&lf::SelfOrImportedPackageId>) -> Result<String, String> {
        use lf::package::ImportsSum;
        use lf::self_or_imported_package_id::Sum;
        match id.and_then(|i| i.sum.as_ref()) {
            Some(Sum::SelfPackageId(_)) => Ok(self.id.clone()),
            Some(Sum::ImportedPackageIdInternedStr(i)) => Ok(self.string(*i).to_string()),
            Some(Sum::PackageImportId(i)) => match &self.ast.imports_sum {
                Some(ImportsSum::PackageImports(t)) => t
                    .imported_packages
                    .get(*i as usize)
                    .cloned()
                    .ok_or_else(|| format!("no import {i}")),
                _ => Err("import reference without an import table".into()),
            },
            None => Err("reference without a package".into()),
        }
    }

    /// `(package id, module, name)` of a reference to a value.
    pub fn value_key(&self, v: &lf::ValueId) -> Result<ValueKey, String> {
        let module = v
            .module
            .as_ref()
            .ok_or("value reference without a module")?;
        Ok((
            self.target(module.package_id.as_ref())?,
            self.dotted(module.module_name_interned_dname),
            self.dotted(v.name_interned_dname),
        ))
    }

    pub fn tycon(&self, t: Option<&lf::TypeConId>) -> String {
        let Some(t) = t else { return "?".into() };
        let module = t
            .module
            .as_ref()
            .map_or_else(String::new, |m| self.dotted(m.module_name_interned_dname));
        format!("{module}:{}", self.dotted(t.name_interned_dname))
    }
}

pub struct Dar {
    pub packages: BTreeMap<String, Package>,
    main_id: String,
}

impl Dar {
    pub fn open(path: &str) -> Result<Self, Box<dyn Error>> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?)?;
        let mut manifest = String::new();
        zip.by_name("META-INF/MANIFEST.MF")?
            .read_to_string(&mut manifest)?;
        // A manifest line is wrapped by a newline followed by one space.
        let manifest = manifest.replace("\r\n", "\n").replace("\n ", "");
        let main_name = manifest
            .lines()
            .find_map(|l| l.strip_prefix("Main-Dalf: "))
            .ok_or("no Main-Dalf in the manifest")?
            .to_string();

        let mut names = Vec::new();
        for name in zip.file_names() {
            let name = name?;
            if name.ends_with(".dalf") {
                names.push(name.into_owned());
            }
        }
        let mut packages = BTreeMap::new();
        let mut main_id = None;
        for name in names {
            let mut bytes = Vec::new();
            zip.by_name(&name)?.read_to_end(&mut bytes)?;
            let outer = archive::Archive::decode(bytes.as_slice())?;
            let payload = archive::ArchivePayload::decode(outer.payload.as_slice())?;
            let Some(archive::archive_payload::Sum::DamlLf2(body)) = payload.sum else {
                return Err(format!("{name}: not a Daml-LF 2 package").into());
            };
            let package = Package {
                id: outer.hash.clone(),
                minor: payload.minor,
                ast: lf::Package::decode(body.as_slice())?,
            };
            if name == main_name {
                main_id = Some(outer.hash.clone());
            }
            packages.insert(outer.hash, package);
        }
        Ok(Dar {
            packages,
            main_id: main_id.ok_or("the main DALF is not in the archive")?,
        })
    }

    pub fn main_package(&self) -> Result<&Package, Box<dyn Error>> {
        self.packages
            .get(&self.main_id)
            .ok_or_else(|| "main package missing".into())
    }

    /// Every value definition of every package.
    pub fn values(&self) -> BTreeMap<ValueKey, (&Package, &lf::DefValue)> {
        let mut out = BTreeMap::new();
        for p in self.packages.values() {
            for m in &p.ast.modules {
                let module = p.dotted(m.name_interned_dname);
                for v in &m.values {
                    if let Some(n) = &v.name_with_type {
                        let key = (
                            p.id.clone(),
                            module.clone(),
                            p.dotted(n.name_interned_dname),
                        );
                        out.insert(key, (p, v));
                    }
                }
            }
        }
        out
    }
}
