//! Print operator for outputting query results.

use std::error::Error;
use std::hash::Hash;
use std::ptr::NonNull;

use crate::algebra::iu::IURef;
use crate::algebra::{Op, OptimizerPass};
use crate::codegen::Codegen;
use crate::semana::scope::IUMap;

/// Print operator that outputs query results.
///
/// Serves as the root operator in our query tree, receiving the final result
/// tuples and formatting them for display: the first line contains the names of
/// the output columns, followed by one line per tuple with the values separated
/// by `, `, e.g., `1, foo, 12.34`.
#[derive(Debug, PartialEq)]
pub struct Print {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Owned child operator providing tuples
    pub child: Option<Box<Op>>,
    // Final names of the columns to be printed, duplicates is fine here
    pub names: Vec<String>,
    // Their iurefs
    pub iurefs: Vec<IURef>,
}

impl Hash for Print {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.names.hash(state);
        self.iurefs.iter().for_each(|iuref| {
            iuref.name.hash(state);
            iuref.r#type.hash(state);
        });
        self.child.hash(state);
    }
}

impl Print {
    /// Creates a new Print operator with the specified child.
    pub fn new(child: Box<Op>, targets: Vec<IUMap>) -> Self {
        let (names, iurefs): (Vec<_>, Vec<_>) =
            targets.into_iter().map(|i| (i.alias, i.iu)).unzip();
        Self {
            parent: None,
            child: Some(child),
            // Will be sent to writeln! so has to be escaped
            names: names.iter().map(|a| a.escape_default().collect()).collect(),
            iurefs,
        }
    }

    pub fn prepare<'a>(
        &mut self,
        op: NonNull<Op>,
        _: impl Iterator<Item = &'a IURef>,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);

        child.prepare(self.iurefs.iter())?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        if self.names.is_empty() {
            Err("Attempt to print but no columns to print")?;
        }

        // codegen.frags.push(format!(
        //     "let mut rows = vec![vec![\"{}\".to_string()]];",
        //     self.names.join("\".to_string(), \"")
        // ));

        codegen
            .main
            .push(format!("writeln!(out, \"{}\")?;\n", self.names.join(", ")));

        self.child.as_ref().unwrap().produce(codegen)?;

        // codegen.frags.push("println!(\"Ending\");".to_owned());
        // codegen.frags.push("Ok(rows)".to_owned());

        Ok(())
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push(format!(
            "writeln!(out, \"{}\"{})?;\n",
            std::iter::repeat("{}")
                .take(self.iurefs.len())
                .collect::<Vec<&str>>()
                .join(", "),
            self.iurefs
                .iter()
                .map(|iu| format!(", VT({}, const {{ {} }})", iu.as_var(), iu.r#type.r#gen()))
                .collect::<String>()
        ));
        // codegen.frags.push(format!(
        //     "rows.push(vec![{}]);",
        //     self.iurefs
        //         .iter()
        //         .map(|iuref| format!("format!(\"{{}}\", VT({}, {}))", iuref.as_var(), iuref.r#type.r#gen()))
        //         .reduce(|p, n| format!("{p}, {n}"))
        //         .ok_or("Attempt to print but no columns to print")?
        // ));
        Ok(())
    }

    pub fn optimize(&mut self, pass: OptimizerPass) -> Option<Box<Op>> {
        // Print there's nothing to optimise...
        self.child = Some(self.child.take().unwrap().optimize(pass));

        None
    }
}

impl From<Print> for Box<Op> {
    fn from(value: Print) -> Self {
        Op::Print(value).boxed()
    }
}
