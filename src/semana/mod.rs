//! Semantic analysis for SQL statements.
//!
//! This module performs semantic analysis on parsed AST nodes to validate
//! their correctness and convert them into executable Statement objects.
//! Semantic analysis includes:
//!
//! - Type checking and validation
//! - Reference resolution (table and column names)
//! - Constraint validation (primary keys)
//! - Scope management and name resolution

use std::error::Error;
use std::iter::zip;
use std::path::{Path, PathBuf};

use pallasql_core::storage;
use pallasql_core::storage::{Column, Database};
use pallasql_core::types::value::Value;
use pallasql_core::types::{Type, numeric};

use crate::algebra::Op;
use crate::algebra::join::{Join, JoinType};
use crate::algebra::limit::Limit;
use crate::algebra::prelude::Calculate;
use crate::algebra::print::Print;
use crate::algebra::scan::TableScan;
use crate::algebra::select::Select;
use crate::algebra::sort::Sort;
use crate::algebra::to_expr::ToExpr;
use crate::parser::ast::{self, Order};
use crate::parser::expr::*;
use crate::semana::scope::{IUMap, Scope};
use crate::statement::Statement;
use crate::statement::copy::CopyStatement;
use crate::statement::create::CreateStatement;
use crate::statement::describe::DescribeStatement;
use crate::statement::exec::ExecStatement;
use crate::statement::select::SelectStatement;

pub mod scope;

/// Semantic analyzer that validates AST nodes and produces executable statements.
///
/// The SemanticAnalysis struct holds a reference to the database object
/// to perform validation checks like ensuring table names don't conflict
/// and column references are valid.
pub struct SemanticAnalysis<'a> {
    /// Reference to the database for schema validation
    db: &'a Database,
}

impl SemanticAnalysis<'_> {
    /// Creates a new semantic analyzer with access to the database.
    pub fn new(db: &'_ Database) -> SemanticAnalysis<'_> {
        SemanticAnalysis { db }
    }

    /// Analyzes an AST statement and converts it to an executable Statement.
    pub fn analyze(&self, stmt: ast::Statement) -> Result<Box<dyn Statement>, Box<dyn Error>> {
        // Dispatch to the analysis of the respective statement type
        Ok(match stmt {
            ast::Statement::CreateTable(stmt) => Box::from(self.analyze_create_stmt(stmt)?),
            ast::Statement::CopyTable(stmt) => Box::from(self.analyze_copy_stmt(stmt)?),
            ast::Statement::Select(stmt) => Box::from(self.analyze_select_stmt(stmt)?),
            ast::Statement::Describe(stmt) => Box::from(self.analyze_describe_stmt(stmt)?),
            ast::Statement::Exec(stmt) => Box::from(self.analyze_exec_stmt(stmt)?),
        })
    }

    fn analyze_exec_stmt(&self, path: String) -> Result<ExecStatement, Box<dyn Error>> {
        if path.ends_with(".rs") {
            if !Path::new(&path).exists() {
                Err(format!("Query source file \"{}\" does not exist.", path))?;
            }
            Ok(ExecStatement::SourceRust(PathBuf::from(path)))
        } else if path.ends_with(".so") {
            if !Path::new(&path).exists() {
                Err(format!("Compiled query file \"{}\" does not exist.", path))?;
            }

            Ok(ExecStatement::SharedLibrary(PathBuf::from(path)))
        } else {
            Err(format!(
                "Unrecognized file format for execution: \"{}\"",
                path
            ))?
        }
    }

    /// Analyzes a DESCRIBE statement AST node.
    /// - Table name exists
    /// - Query is valid
    fn analyze_describe_stmt(
        &self,
        stmt: ast::Describe,
    ) -> Result<DescribeStatement, Box<dyn Error>> {
        Ok(match stmt {
            ast::Describe::Tables => DescribeStatement::Tables,
            ast::Describe::Table(table) => {
                self.db.get_table(&table)?;

                DescribeStatement::Table(table)
            }
            ast::Describe::Query(query) => {
                DescribeStatement::Query(self.analyze_select_stmt(query)?)
            }
        })
    }

    /// Analyzes a COPY statement AST node.
    /// - Table name exists
    /// - File exists
    fn analyze_copy_stmt(&self, stmt: ast::CopyTable) -> Result<CopyStatement, Box<dyn Error>> {
        self.db.get_table(&stmt.table)?;

        if let Err(err) = std::fs::File::open(&stmt.file) {
            Err(format!("File {} fails to open:\n{}", stmt.file, err))?;
        }

        Ok(CopyStatement {
            table: stmt.table,
            file: stmt.file,
            delimiter: stmt.delimiter,
            file_contents: String::new(),
        })
    }

    /// Analyzes a CREATE TABLE statement AST node.
    ///
    /// Validates:
    /// - Table name doesn't already exist
    /// - Column names are unique within the table
    /// - Columns are declared NOT NULL
    /// - Data types are valid and supported
    /// - Primary key references valid columns
    fn analyze_create_stmt(
        &self,
        mut stmt: ast::CreateTable,
    ) -> Result<CreateStatement, Box<dyn Error>> {
        if self.db.get_table(&stmt.table.id).is_ok() {
            Err(format!("Table {} already exists.", stmt.table.id))?;
        }

        let mut columns: Vec<Column<{ storage::SEGMENT_SIZE }>> = vec![];
        for c in stmt.table.columns {
            if c.nullable {
                Err(format!(
                    "Table {} has NULL column {}.\nNULL columns are not supported.",
                    stmt.table.id, c.id
                ))?;
            }
            for cc in &columns {
                if c.id == cc.id() {
                    Err(format!(
                        "Table {} has multiple columns are named {}.",
                        stmt.table.id, c.id
                    ))?;
                }
            }
            columns.push(Column::new(c.id, c.r#type.try_into()?));
        }

        for pk in &mut stmt.table.primary_key {
            if columns.iter().all(|c| c.id() != pk) {
                Err(format!(
                    "Table {} has PRIMARY KEY over column {}, but no such column.",
                    stmt.table.id, pk
                ))?;
            }
        }

        let table = storage::Table::new(stmt.table.id, columns, stmt.table.primary_key);

        Ok(CreateStatement { table })
    }

    /// Analyzes a SELECT statement AST node.
    pub(crate) fn analyze_select_stmt(
        &self,
        stmt: ast::Query,
    ) -> Result<SelectStatement, Box<dyn Error>> {
        let mut scope = Scope::default();
        let op = self.analyze_select(stmt, &mut scope)?;

        // put print operator on top of the operator tree (using the remaining IUs of the scope)
        let op = Print::new(op, scope.to_iumap()).into();

        Ok(SelectStatement {
            op: Some(op),
            api: None,
        })
    }

    /// Builds relational algebra tree from SELECT statement components.
    fn analyze_select(
        &self,
        query: ast::Query,
        scope: &mut Scope,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        // analyze the from clause first, then the where clause, and finally the target clause

        // Analyze FROM adding the Scans and Joins stuff
        let mut op = self.analyze_from(query.from, scope)?;
        // Analyze WHERE adding the Selects
        if let Some(r#where) = query.r#where {
            op = self.analyze_where(*r#where, scope, op)?;
        }

        // Analyze ORDER BY
        op = self.analyze_order(query.order, scope, op)?;

        // Analyze LIMIT
        op = self.analyze_limit(query.limit, scope, op)?;

        // Analyze SELECT adding Maps (not yet) and Print
        op = self.analyze_target(query.targets, scope, op)?;

        Ok(op)
    }

    fn analyze_order(
        &self,
        order: Vec<(ColId, Order)>,
        scope: &mut Scope,
        op: Box<Op>,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        if order.is_empty() {
            Ok(op)
        } else {
            Ok(Sort::new(
                op,
                order
                    .into_iter()
                    .map(|(col, order)| Ok((scope.iu(&col)?, order)))
                    .collect::<Result<Vec<_>, Box<dyn Error>>>()?,
            )
            .into())
        }
    }

    fn analyze_limit(
        &self,
        limit: u64,
        _scope: &mut Scope,
        op: Box<Op>,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        if limit > 0 {
            Ok(Limit::new(op, limit).into())
        } else {
            Ok(op)
        }
    }

    /// Analyzes FROM clause and builds table scan operators.
    ///
    /// Validates:
    /// - Table names exist
    /// - There's no ambiguous aliases
    fn analyze_from(
        &self,
        from: Vec<(ast::QueryFrom, String)>,
        scope: &mut Scope,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        // for each table reference in the from clause, analyze the table reference and
        //   build a algebra tree out of the operators returned from analyze_table_reference()
        //   with cross products (i.e., joins without join condition)
        let mut final_op = None;

        for (from, alias) in from {
            let op = match from {
                ast::QueryFrom::Table(table) => {
                    let table = self.db.get_table(&table)?;

                    let scan = TableScan::new(table);

                    let ius: Vec<IUMap> = zip(&table.cols, &scan.iurefs)
                        .map(|(c, iu)| IUMap::new(c.id().to_string(), iu.clone()))
                        .collect();

                    // Add ius to scope
                    if alias.is_empty() {
                        scope.add_ius(&table.id, ius)?;
                    } else {
                        scope.add_ius(&alias, ius)?;
                    }

                    scan.into()
                }
                ast::QueryFrom::Subquery(query) => {
                    // collerated subqueries in FROM not supported because it's not
                    // compatible with what I have in mind
                    let mut scope_subquery = Scope::default();

                    // after this, scope_subquery will only have the desired ius
                    let op = self.analyze_select(query, &mut scope_subquery)?;

                    let ius = scope_subquery.to_iumap_subquery()?;

                    // Add ius to scope
                    if alias.is_empty() {
                        let a = scope.next_subquery_alias();
                        scope.add_ius(&a, ius)?;
                    } else {
                        scope.add_ius(&alias, ius)?;
                    }

                    op
                }
            };

            // Build the tree
            final_op = if let Some(o) = final_op {
                Some(Join::new(o, op, JoinType::CrossJoin).into())
            } else {
                Some(op)
            };
        }

        Ok(final_op.ok_or("Queries with empty FOR clause not yet implemented.")?)
    }

    /// Analyzes WHERE clause and adds selection operators.
    fn analyze_where(
        &self,
        r#where: Expression,
        scope: &mut Scope,
        mut op: Box<Op>,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        // put the (binary) expressions of the where clause as select operators on top of the passed operator

        // Analyze condition
        let mut ands = vec![self.analyze_expression(r#where, scope)?];
        let mut conditions = vec![];

        // For now do what is expected in task 3 and make on select per condition inside AND exprs
        // In the future better handling might be necessary for funkier where conditions
        while let Some(expr) = ands.pop() {
            let expr = self.cast_expression(expr, Type::new_bool())?;
            if let Expression::BinaryExpr(bin_expr) = expr {
                match bin_expr.op {
                    BinaryOperator::And => {
                        ands.push(bin_expr.l);
                        ands.push(bin_expr.r);
                    }
                    _ => conditions.push(Expression::BinaryExpr(bin_expr)),
                }
            } else {
                conditions.push(expr);
            }
        }

        for cond in conditions {
            op = Select::new(op, cond).into();
        }

        Ok(op)
    }

    /// Analyzes SELECT target list and updates scope.
    fn analyze_target(
        &self,
        target: Vec<(Expression, String)>,
        scope: &mut Scope,
        mut op: Box<Op>,
    ) -> Result<Box<Op>, Box<dyn Error>> {
        // change the IU scope such that the only remaining IUs are the ones referenced in the target list
        //       (you do not have to change the passed operator ... why are we passing the operator to this function
        //       then? because this is the place where map operators would be put on top of the tree, e.g., if the
        //       target was an expression like a + 2)

        if target.is_empty() {
            scope.finalize_glob();
            return Ok(op);
        }

        let mut iurefs = vec![];
        // IURefs and alias of each
        for (mut t, a) in target {
            t = self.analyze_expression(t, scope)?;
            match t {
                Expression::ColumnRef(_) | Expression::Literal(_) | Expression::Subquery(_) => {
                    unreachable!()
                }
                // Handle IURef
                Expression::IURef(iuref) => {
                    iurefs.push((a, iuref));
                }
                // Handle Calculate
                expr => {
                    let iuref = expr.iuref();
                    iurefs.push(("expr".to_owned(), iuref.clone()));
                    op = Calculate::new(op, expr, iuref).into();
                }
            }
        }
        scope.finalize(iurefs);

        Ok(op)
    }

    /// Performs type checking and column resolution on expressions.
    fn analyze_expression(
        &self,
        expr: Expression,
        scope: &mut Scope,
    ) -> Result<Expression, Box<dyn Error>> {
        // check types and replace all ColumnRef (if column can be found in scope) with IURef, and all Literal
        //       with Const (see analyze_literal)
        Ok(match expr {
            Expression::ColumnRef(col_id) => Expression::IURef(scope.iu(&col_id)?),
            Expression::Literal(literal) => self.analyze_literal(literal)?,
            Expression::BinaryExpr(binary_expression) => {
                self.analyze_binary_expression(binary_expression, scope)?
            }
            Expression::UnaryExpr(unary_expression) => {
                self.analyze_unary_expression(unary_expression, scope)?
            }
            Expression::Subquery(query) => {
                // If columnrefs can see it it's fine if a subquery sees it at this point?
                // not sure. Probably yes since we will just use resulting op instead of
                // Map
                let mut subquery_scope = scope.clone();
                let op = self.analyze_select(query, &mut subquery_scope)?;
                let iuref = match subquery_scope.to_iumap() {
                    iumaps if iumaps.len() == 1 => iumaps.into_iter().next().unwrap().iu,
                    _ => Err("More than one column returned by a subquery used as an expression")?,
                };

                Expression::Operator(ToExpr::new(op, iuref).into())
            }
            // Expression already has been analyzed before so simply do nothing
            Expression::Const(_, _) | Expression::IURef(_) | Expression::Operator(_) => expr,
        })
    }

    /// Analyzes a literal and returns a constant expression.
    fn analyze_literal(&self, literal: Literal) -> Result<Expression, Box<dyn Error>> {
        // type of a literal:
        //  - Integer: INTEGER
        //  - Numeric: NUMERIC with as many digits as the literal, e.g., NUMERIC(4, 2) for 12.34
        //  - Text: TEXT
        //  - Bool: BOOL
        let literal_type = |literal: &Literal| -> Result<Type, Box<dyn Error>> {
            match literal {
                Literal::Integer(s) => {
                    s.parse::<i32>()
                        .map_err(|_| format!("integer literal {s} is out of range"))?;
                    Ok(Type::new_integer())
                }
                Literal::Numeric(s) => {
                    let (before, after) = s
                        .split_once('.')
                        .ok_or_else(|| format!("numeric literal {s} has no decimal point"))?;
                    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).count() as u32;
                    let (precision, scale) = (digits(before) + digits(after), digits(after) as u16);
                    if precision > numeric::MAX_PRECISION {
                        Err(format!(
                            "numeric literal {s} exceeds the maximum precision {}",
                            numeric::MAX_PRECISION
                        ))?
                    }
                    if scale > numeric::MAX_SCALE {
                        Err(format!(
                            "numeric literal {s} exceeds the maximum scale {}",
                            numeric::MAX_SCALE
                        ))?
                    }
                    // at least one digit, e.g., for .0
                    Ok(Type::new_numeric(precision.max(1), scale))
                }
                Literal::Text(_) => Ok(Type::new_text()),
                Literal::Bool(_) => Ok(Type::new_bool()),
            }
        };

        // determine the type of the literal with literal_type, parse it into a Value with Value::input(), and
        //       return an Expression::Const, so that invalid literals are reported during the semantic analysis
        let r#type = literal_type(&literal)?;
        let value = Value::input(literal.value(), r#type)?;

        Ok(Expression::Const(value, r#type))
    }

    fn analyze_binary_expression(
        &self,
        mut expr: Box<BinaryExpression>,
        scope: &mut Scope,
    ) -> Result<Expression, Box<dyn Error>> {
        // Resolve child expressions
        expr.l = self.analyze_expression(expr.l, scope)?;
        expr.r = self.analyze_expression(expr.r, scope)?;

        // If there is exactly one IURef it should be on the left for convenience
        if let Expression::IURef(_) = &expr.r {
            match &expr.l {
                Expression::IURef(_) => (), // do nothing
                _ => expr.invert(),         // invert binexpr
            }
        }

        // Implicit casting from binary expressions.
        let (lt, rt) = expr.implicit_casts()?;
        expr.l = self.cast_expression(expr.l, lt)?;
        expr.r = self.cast_expression(expr.r, rt)?;

        // If they're both const evaluate into a new const now. only done
        // after implicit casting just so i don't have to think about corner cases
        if let Expression::Const(lv, lt) = expr.l {
            if let Expression::Const(rv, rt) = expr.r {
                let (v, t) = expr.op.evaluate((lv, lt), (rv, rt))?;
                return Ok(Expression::Const(v, t));
            }
            // Move ownership of l back to expr
            expr.l = Expression::Const(lv, lt);
        }

        Ok(Expression::BinaryExpr(expr))
    }

    fn cast_expression(
        &self,
        expr: Expression,
        to_type: Type,
    ) -> Result<Expression, Box<dyn Error>> {
        let from_type = expr.result_type();
        if from_type == to_type {
            Ok(expr)
        } else {
            let cast = UnaryExpression {
                op: UnaryOperator::Cast(to_type),
                expr,
            };

            // If expression is const evaluate it now
            if let Expression::Const(v, t) = cast.expr {
                let (v, t) = cast.op.evaluate((v, t))?;
                Ok(Expression::Const(v, t))
            } else {
                Ok(cast.into())
            }
        }
    }

    fn analyze_unary_expression(
        &self,
        mut expr: Box<UnaryExpression>,
        scope: &mut Scope,
    ) -> Result<Expression, Box<dyn Error>> {
        // Resolve child expression
        expr.expr = self.analyze_expression(expr.expr, scope)?;

        // If expression is const evaluate it now
        if let Expression::Const(v, t) = expr.expr {
            let (v, t) = expr.op.evaluate((v, t))?;
            Ok(Expression::Const(v, t))
        } else {
            Ok(Expression::UnaryExpr(expr))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;
    use crate::types::integer::Integer;

    /// Parses the input and analyzes its first statement.
    fn analyze(db: &Database, input: &str) -> Result<Box<dyn Statement>, Box<dyn Error>> {
        let ast = Parser::default().parse(input).unwrap();
        SemanticAnalysis::new(db).analyze(ast.statements.into_iter().next().unwrap())
    }

    /// Parses, analyzes, prepares, and executes all statements of the input.
    fn run(db: &mut Database, input: &str) {
        for stmt in Parser::default().parse(input).unwrap().statements {
            let mut stmt = SemanticAnalysis::new(db).analyze(stmt).unwrap();
            stmt.prepare(db).unwrap();
            stmt.execute(db, &mut std::io::sink()).unwrap();
        }
    }

    #[test]
    fn semana_analyze() {
        let mut db = Database::default();

        // analyze(&db, "create table foo ();").unwrap(); // No columness tables!
        analyze(
            &db,
            "create table foo (a integer not null, b integer not null, primary key (a));",
        )
        .unwrap();

        // attributes must be declared not null
        analyze(&db, "create table foo (a integer);").unwrap_err();
        // attributes must not be declared twice
        analyze(
            &db,
            "create table foo (a integer not null, a integer not null);",
        )
        .unwrap_err();
        // primary keys must reference declared attributes
        analyze(
            &db,
            "create table foo (a integer not null, primary key (b));",
        )
        .unwrap_err();
        // tables must exist to copy data into them
        analyze(&db, "copy foo from 'foo.tbl';").unwrap_err();

        run(&mut db, "create table foo (a integer not null);");
        assert!(db.get_table("foo").is_ok());
        // tables must not be created twice
        analyze(&db, "create table foo (a integer not null);").unwrap_err();

        // copy data into the created table
        let file = std::env::temp_dir().join(format!("pallasql-semana-{}.tbl", std::process::id()));
        std::fs::write(&file, "1\n2\n").unwrap();
        run(&mut db, &format!("copy foo from '{}';", file.display()));
        std::fs::remove_file(&file).unwrap();

        // write tests for your implementation of the semantic analysis, e.g., check that the column a of the
        //       table foo contains the values 1 and 2
        let col = db.get_table("foo").unwrap().get("a").unwrap().as_Integer();
        assert_eq!(Integer::new(1), *col.get(0));
        assert_eq!(Integer::new(2), *col.get(1));
    }

    /// Analyzes the select statement of the input and returns the structure of its operator tree.
    fn tree(db: &Database, input: &str) -> Result<String, Box<dyn Error>> {
        let ast = Parser::default().parse(input).unwrap();
        let Some(ast::Statement::Select(query)) = ast.statements.into_iter().next() else {
            panic!("expected a select statement")
        };
        let stmt = SemanticAnalysis::new(db).analyze_select_stmt(query)?;
        Ok(crate::algebra::shape(&stmt.op.unwrap()))
    }

    #[test]
    fn semana_select() {
        let mut db = Database::default();
        run(
            &mut db,
            "create table foo (a integer not null, b integer not null); create table bar (c integer not null);",
        );

        // tables and attributes must exist
        tree(&db, "select * from baz;").unwrap_err();
        tree(&db, "select c from foo;").unwrap_err();
        tree(&db, "select * from foo where c = 1234 and d = 2345;").unwrap_err();
        // table aliases must be unique and attributes unambiguous
        tree(&db, "select * from foo, foo;").unwrap_err();
        tree(&db, "select a from foo f1, foo f2;").unwrap_err();
        // literals must be valid and comparable to the attribute
        tree(&db, "select * from foo where a = 2147483648;").unwrap_err();
        tree(&db, "select * from foo where a = 'foo';").unwrap_err();

        assert_eq!(tree(&db, "select * from foo;").unwrap(), "Print(TableScan)");
        assert_eq!(tree(&db, "select a from foo;").unwrap(), "Print(TableScan)");
        assert_eq!(
            tree(&db, "select f.a from foo f;").unwrap(),
            "Print(TableScan)"
        );
        assert_eq!(
            tree(&db, "select * from foo where a = 1234;").unwrap(),
            "Print(Select(TableScan))"
        );
        assert_eq!(
            tree(&db, "select * from foo where a = 1234 and b = 2345;").unwrap(),
            "Print(Select(Select(TableScan)))"
        );
        assert_eq!(
            tree(&db, "select f1.a, f2.a from foo f1, foo f2;").unwrap(),
            "Print(Join(TableScan, TableScan))"
        );
        // join trees are left-deep in the order of the from clause
        assert_eq!(
            tree(&db, "select * from foo, bar;").unwrap(),
            "Print(Join(TableScan, TableScan))"
        );
        assert_eq!(
            tree(&db, "select * from foo f1, bar, foo f2;").unwrap(),
            "Print(Join(Join(TableScan, TableScan), TableScan))"
        );
        assert_eq!(
            tree(&db, "select * from foo, bar where a = c;").unwrap(),
            "Print(Select(Join(TableScan, TableScan)))"
        );
    }
}
