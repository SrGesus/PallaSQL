//! SELECT statement implementation.

use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;

use dlopen2::wrapper::Container;
use pallasql_core::storage::Database;

use crate::algebra::{Op, OptimizerPass};
use crate::codegen::{Api, Codegen};
use crate::statement::Statement;

/// Executable SELECT statement for query processing.
pub struct SelectStatement {
    /// The relational algebra operator tree representing the query plan
    pub(crate) op: Option<Box<Op>>,
    // TODO: More fields, e.g., for the compiled code
    pub api: Option<Container<Api>>,
}

impl std::fmt::Debug for SelectStatement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectStatement")
            .field("op", &self.op)
            .field("fun", &())
            .finish()
    }
}

impl Statement for SelectStatement {
    /// Prepares the SELECT statement for execution.
    fn prepare(&mut self, _: &mut Database) -> Result<(), Box<dyn Error>> {
        // Implement SELECT preparation:
        // - Call optimize() on the root operator and replace the root with the returned operator
        // - Call prepare() on the root operator
        // - Call produce() on root operator to generate code
        // - Compile generated code to shared library
        // - Load the compiled function
        self.op = Some(
            std::mem::take(&mut self.op)
                .unwrap()
                .optimize(OptimizerPass::PredicatePushdown),
        );

        self.op.as_mut().unwrap().prepare(Vec::new().iter())?;

        let mut codegen = Codegen::default();

        self.op.as_ref().unwrap().produce(&mut codegen)?;

        let mut hasher = DefaultHasher::new();
        self.op.hash(&mut hasher);

        self.api = Some(codegen.compile(hasher.finish())?);

        Ok(())
    }

    /// Executes the SELECT statement.
    fn execute(
        &mut self,
        db: &mut Database,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Box<dyn Error>> {
        self.api
            .as_ref()
            .ok_or("SelectStatement executed without prepare")?
            .execute(db, out)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use pallasql_core::storage::Database;

    use crate::algebra::shape;
    use crate::parser::Parser;
    use crate::parser::ast;
    use crate::semana::SemanticAnalysis;
    use crate::statement::Statement;

    const WAREHOUSE: &str =
        "4|LPESIfo|aiAcXSImDqLf|wVqSpx1e3DNVdD3mo|2vIomPtgo1U3PJUgHYr|bw|584811111|.1973|3000000.00
1|2Xtbfe|XlZDbdUdAn6B9wq5qmzV|8SGj3S1diu|qFlC5kZz3Rk|Nb|657611111|.1923|3000000.00
5|f616uFN|sEZcx4foeppu|NZgdLndt5qAE4btW9H|0hoEsJKQTC7XoM|oG|334311111|.1938|3000000.00
2|hbgihp9pfk|8Uheuf5hvj3YjQHXNVLr|xPUx0Y5ICDEr|dClA1jnPNt|vL|470911111|.1040|3000000.00
3|z0Y98H|SLtA4eJWLXusdTB|4kmgyhsiT6xKR505F|YFmTwj83737pFjSX|jy|299411111|.1157|3000000.00
";

    const NEWORDER: &str = "2101|1|4\n2102|1|4\n2103|1|4\n2104|1|4\n2105|1|4\n";

    /// Parses, analyzes, prepares, and executes all statements of the input and returns their output.
    fn run(db: &mut Database, input: &str) -> String {
        let mut out = Vec::new();
        for stmt in Parser::default().parse(input).unwrap().statements {
            let mut stmt = SemanticAnalysis::new(db).analyze(stmt).unwrap();
            stmt.prepare(db).unwrap();
            stmt.execute(db, &mut out).unwrap();
        }
        String::from_utf8(out).unwrap()
    }

    /// Runs the query and returns its sorted tuples without the column names in the first line.
    fn query(db: &mut Database, input: &str) -> Vec<String> {
        let mut tuples: Vec<_> = run(db, input).lines().skip(1).map(str::to_string).collect();
        tuples.sort();
        tuples
    }

    /// Returns the sorted tuples.
    fn sorted(tuples: &[&str]) -> Vec<String> {
        let mut tuples: Vec<_> = tuples.iter().map(|t| t.to_string()).collect();
        tuples.sort();
        tuples
    }

    /// Creates the table with the schema and copies the data into it.
    fn load(db: &mut Database, schema: &str, table: &str, data: &str) {
        let file = std::env::temp_dir().join(format!(
            "pallasql-select-{table}-{}.tbl",
            std::process::id()
        ));
        std::fs::write(&file, data).unwrap();
        run(
            db,
            &format!("{schema} copy {table} from '{}';", file.display()),
        );
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn select_query() {
        let mut db = Database::default();
        load(
            &mut db,
            "create table warehouse (
            w_id integer not null,
            w_name varchar(10) not null,
            w_street_1 varchar(20) not null,
            w_street_2 varchar(20) not null,
            w_city varchar(20) not null,
            w_state char(2) not null,
            w_zip char(9) not null,
            w_tax numeric(4, 4) not null,
            w_ytd numeric(12, 2) not null,
            primary key (w_id)
        );",
            "warehouse",
            WAREHOUSE,
        );
        load(
            &mut db,
            "create table neworder (
            no_o_id integer not null,
            no_d_id integer not null,
            no_w_id integer not null,
            primary key (no_w_id, no_d_id, no_o_id)
        );",
            "neworder",
            NEWORDER,
        );

        assert_eq!(
            query(&mut db, "select * from warehouse;"),
            sorted(&[
                "4, LPESIfo, aiAcXSImDqLf, wVqSpx1e3DNVdD3mo, 2vIomPtgo1U3PJUgHYr, bw, 584811111, 0.1973, 3000000.00",
                "1, 2Xtbfe, XlZDbdUdAn6B9wq5qmzV, 8SGj3S1diu, qFlC5kZz3Rk, Nb, 657611111, 0.1923, 3000000.00",
                "5, f616uFN, sEZcx4foeppu, NZgdLndt5qAE4btW9H, 0hoEsJKQTC7XoM, oG, 334311111, 0.1938, 3000000.00",
                "2, hbgihp9pfk, 8Uheuf5hvj3YjQHXNVLr, xPUx0Y5ICDEr, dClA1jnPNt, vL, 470911111, 0.1040, 3000000.00",
                "3, z0Y98H, SLtA4eJWLXusdTB, 4kmgyhsiT6xKR505F, YFmTwj83737pFjSX, jy, 299411111, 0.1157, 3000000.00",
            ])
        );

        assert_eq!(
            query(&mut db, "select * from warehouse where w_id = 5;"),
            sorted(&[
                "5, f616uFN, sEZcx4foeppu, NZgdLndt5qAE4btW9H, 0hoEsJKQTC7XoM, oG, 334311111, 0.1938, 3000000.00",
            ])
        );

        assert_eq!(
            query(
                &mut db,
                "select w_name, w_tax from warehouse where w_name = 'z0Y98H';"
            ),
            sorted(&["z0Y98H, 0.1157"])
        );

        // the order of the columns of multiple tables is not defined for *, so the query lists them explicitly
        assert_eq!(
            query(
                &mut db,
                "select no_o_id, no_d_id, no_w_id, w_id, w_name, w_tax from neworder, warehouse where no_w_id = w_id;"
            ),
            sorted(&[
                "2101, 1, 4, 4, LPESIfo, 0.1973",
                "2102, 1, 4, 4, LPESIfo, 0.1973",
                "2103, 1, 4, 4, LPESIfo, 0.1973",
                "2104, 1, 4, 4, LPESIfo, 0.1973",
                "2105, 1, 4, 4, LPESIfo, 0.1973",
            ])
        );
    }

    #[test]
    fn select_predicate_pushdown() {
        let mut db = Database::default();
        run(
            &mut db,
            "create table foo (a integer not null); create table bar (b integer not null);",
        );

        let ast = Parser::default()
            .parse("select * from foo f, bar b where f.a = 1234 and f.a = b.b;")
            .unwrap();
        let Some(ast::Statement::Select(query)) = ast.statements.into_iter().next() else {
            panic!("expected a select statement")
        };
        let mut stmt = SemanticAnalysis::new(&db)
            .analyze_select_stmt(query)
            .unwrap();
        assert_eq!(
            "Print(Select(Select(Join(TableScan, TableScan))))",
            shape(stmt.op.as_ref().unwrap()),
        );

        // prepare pushes the selection on f.a into the scan of foo and the join condition into the join
        stmt.prepare(&mut db).unwrap();
        assert_eq!(
            "Print(Join(Select(TableScan), TableScan))",
            shape(stmt.op.as_ref().unwrap())
        );
    }
}
