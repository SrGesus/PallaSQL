//! SQL Parser using lrlex and lrpar.
//!
//! This module implements a complete SQL parser that can handle DDL (Data Definition Language)
//! and DQL (Data Query Language) statements. The parser is built using the lrlex lexer
//! and lrpar parser generators, which compile grammar files into efficient parsing code.
//!
//! The parsing process:
//! 1. Lexical analysis breaks input into tokens using the `.l` lexer file
//! 2. Syntactic analysis builds an AST using the `.y` grammar file
//! 3. The AST is then passed to semantic analysis for validation and statement creation

pub mod ast;
pub mod expr;

use ast::AST;
use std::error::Error;

use lrlex::lrlex_mod;
use lrpar::lrpar_mod;

// Include the generated lexer and parser modules
lrlex_mod!("parser/sql.l");
lrpar_mod!("parser/sql.y");

/// SQL parser that converts text input into an Abstract Syntax Tree (AST).
///
/// # Examples
/// ```no_run
/// use pallasql::parser::Parser;
///
/// let parser = Parser::default();
/// let ast = parser.parse("select * from foo;").unwrap();
/// ```
#[derive(Default)]
pub struct Parser;

impl Parser {
    /// Parses input text into an Abstract Syntax Tree.
    ///
    /// Takes a string input and performs lexical and syntactic analysis to produce
    /// an AST that can be used for semantic analysis and statement execution.
    pub fn parse(&self, input: &str) -> Result<AST, Box<dyn Error>> {
        let lexerdef = sql_l::lexerdef();

        // create the lexer
        let lexer = lexerdef.lexer(input);
        // pass the lexer to the parser and lex and parse the input
        let (res, errs) = sql_y::parse(&lexer);

        if !errs.is_empty() {
            Err(errs.iter().fold(String::new(), |a, e| {
                a + &e.pp(&lexer, &sql_y::token_epp) + "\n"
            }))?;
        }

        // no errors occurred, this should be fine (famous last words)
        let ast: AST = res.ok_or("no parser output")??;

        Ok(ast)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{ast::QueryFrom, expr::ColId};
    use crate::types::{Tag, Type};
    use ast::{self, Column, CopyTable, CreateTable, Query, Statement, Table};
    use expr::{BinaryExpression, BinaryOperator, Expression, Literal};

    /// Parses the input and returns the parsed statements.
    fn parse(input: &str) -> Vec<Statement> {
        Parser::default().parse(input).unwrap().statements
    }

    fn type_to_ast(r#type: Type) -> ast::Type {
        match r#type.r#type() {
            Tag::Bool => ast::Type::Bool,
            Tag::Integer => ast::Type::Integer,
            Tag::Numeric => ast::Type::Numeric(r#type.precision(), r#type.scale()),
            Tag::Char => ast::Type::Char(r#type.precision()),
            Tag::Text => ast::Type::Text,
            Tag::VarChar => ast::Type::VarChar(r#type.precision()),
            Tag::Timestamp => ast::Type::Timestamp,
        }
    }

    /// Builds the expected AST of a create table statement.
    fn create(id: &str, columns: &[(&str, Type)], primary_key: &[&str]) -> Statement {
        Statement::CreateTable(CreateTable {
            table: Table {
                id: id.to_string(),
                columns: columns
                    .iter()
                    .map(|&(id, r#type)| Column {
                        id: id.to_string(),
                        r#type: type_to_ast(r#type),
                        primary_key: false,
                        nullable: r#type.is_nullable(),
                    })
                    .collect(),
                primary_key: primary_key.iter().map(|c| c.to_string()).collect(),
            },
        })
    }

    /// Builds the expected AST of a copy statement.
    fn copy(table: &str, file: &str, delimiter: &str) -> Statement {
        Statement::CopyTable(CopyTable {
            table: table.to_string(),
            file: file.to_string(),
            delimiter: delimiter.to_string(),
        })
    }

    /// Builds a column identifier.
    fn col_id(table: &str, column: &str) -> Expression {
        Expression::ColumnRef(ColId {
            table: table.to_string(),
            column: column.to_string(),
        })
    }

    /// Builds a table reference.
    fn table_ref(table: &str, alias: &str) -> (QueryFrom, String) {
        (QueryFrom::Table(table.to_string()), alias.to_string())
    }

    /// Builds the comparison of a column with a literal.
    fn eq((table, column): (&str, &str), literal: Literal) -> Option<Box<Expression>> {
        Some(Box::new(Expression::BinaryExpr(Box::new(
            BinaryExpression {
                l: col_id(table, column),
                r: Expression::Literal(literal),
                op: BinaryOperator::Eq,
            },
        ))))
    }

    /// Builds the expected AST of a select statement.
    fn select(
        targets: &[(&str, &str)],
        from: Vec<(QueryFrom, String)>,
        r#where: Option<Box<Expression>>,
    ) -> Statement {
        Statement::Select(Query {
            targets: targets
                .iter()
                .map(|&(t, c)| (col_id(t, c), String::new()))
                .collect(),
            from,
            r#where: r#where,
            order: vec![],
            limit: 0,
        })
    }

    fn and(l: Expression, r: Expression) -> Option<Box<Expression>> {
        Some(Box::new(Expression::BinaryExpr(Box::new(
            BinaryExpression {
                l: l,
                r: r,
                op: BinaryOperator::And,
            },
        ))))
    }

    #[test]
    fn parse_create() {
        let p = Parser::default();
        p.parse(
            "
            create table warehouse (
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
            );

            create table district (
                d_id integer not null,
                d_w_id integer not null,
                d_name varchar(10) not null,
                d_street_1 varchar(20) not null,
                d_street_2 varchar(20) not null,
                d_city varchar(20) not null,
                d_state char(2) not null,
                d_zip char(9) not null,
                d_tax numeric(4, 4) not null,
                d_ytd numeric(12, 2) not null,
                d_next_o_id integer not null,
                primary key (d_w_id, d_id)
            );",
        )
        .unwrap();
    }

    #[test]
    fn parse_create_stmt() {
        let (integer, timestamp) = (Type::new_integer(), Type::new_timestamp());
        let (numeric, char, varchar) = (
            Type::new_numeric(4, 2),
            Type::new_char(20),
            Type::new_varchar(20),
        );

        assert!(parse("").is_empty());
        // // Tables must have at least one column why would i have the parser
        // // specifically support columnless tables....
        // assert_eq!(parse("CREATE TABLE foo ();"), [create("foo", &[], &[])]);
        // assert_eq!(parse("create table foo ();"), [create("foo", &[], &[])]);
        // assert_eq!(
        //     parse("create table foo (); create table bar ();"),
        //     [create("foo", &[], &[]), create("bar", &[], &[])]
        // );
        assert_eq!(
            parse("create table foo ( bar integer not null );"),
            [create("foo", &[("bar", integer)], &[])]
        );
        assert_eq!(
            parse("create table foo ( bar timestamp not null );"),
            [create("foo", &[("bar", timestamp)], &[])]
        );
        assert_eq!(
            parse("create table foo ( bar numeric(4, 2) not null );"),
            [create("foo", &[("bar", numeric)], &[])]
        );
        assert_eq!(
            parse("create table foo ( bar char(20) not null );"),
            [create("foo", &[("bar", char)], &[])]
        );
        assert_eq!(
            parse("create table foo ( bar varchar(20) not null );"),
            [create("foo", &[("bar", varchar)], &[])]
        );

        // columns without not null are nullable
        assert_eq!(
            parse("create table foo ( bar integer, baz integer not null );"),
            [create(
                "foo",
                &[("bar", integer.as_nullable()), ("baz", integer)],
                &[]
            )]
        );

        let c = [
            ("c1", integer),
            ("c2", timestamp),
            ("c3", numeric),
            ("c4", char),
            ("c5", varchar),
        ];
        let f = [
            ("f1", integer),
            ("f2", timestamp),
            ("f3", numeric),
            ("f4", char),
            ("f5", varchar),
        ];
        let b = [
            ("b1", integer),
            ("b2", timestamp),
            ("b3", numeric),
            ("b4", char),
            ("b5", varchar),
        ];

        assert_eq!(
            parse(
                "
        create table foo (
            c1 integer not null,
            c2 timestamp not null,
            c3 numeric(4, 2) not null,
            c4 char(20) not null,
            c5 varchar(20) not null
        );
        "
            ),
            [create("foo", &c, &[])]
        );

        assert_eq!(
            parse(
                "
        create table foo (
            f1 integer not null,
            f2 timestamp not null,
            f3 numeric(4, 2) not null,
            f4 char(20) not null,
            f5 varchar(20) not null
        );

        create table bar (
            b1 integer not null,
            b2 timestamp not null,
            b3 numeric(4, 2) not null,
            b4 char(20) not null,
            b5 varchar(20) not null
        );
        "
            ),
            [create("foo", &f, &[]), create("bar", &b, &[])]
        );

        assert_eq!(
            parse(
                "
        create table foo (
            c1 integer not null,
            c2 timestamp not null,
            c3 numeric(4, 2) not null,
            c4 char(20) not null,
            c5 varchar(20) not null,
            primary key (c1)
        );
        "
            ),
            [create("foo", &c, &["c1"])]
        );

        assert_eq!(
            parse(
                "
        create table foo (
            c1 integer not null,
            c2 timestamp not null,
            c3 numeric(4, 2) not null,
            c4 char(20) not null,
            c5 varchar(20) not null,
            primary key (c1, c2)
        );
        "
            ),
            [create("foo", &c, &["c1", "c2"])]
        );
    }

    #[test]
    fn parse_copy_stmt() {
        // the delimiter is '|' if not specified
        assert_eq!(
            parse("COPY students FROM 'students.csv';"),
            [copy("students", "students.csv", "|")]
        );
        assert_eq!(
            parse("COPY district FROM 'districts.csv' DELIMITER '|';"),
            [copy("district", "districts.csv", "|")]
        );
        assert_eq!(
            parse("copy foo from 'bar/foo' delimiter ',';"),
            [copy("foo", "bar/foo", ",")]
        );
    }

    #[test]
    fn parse_select_stmt() {
        let students = || vec![table_ref("students", "")];
        let s = || vec![table_ref("students", "s")];

        assert_eq!(
            parse("select * from students;"),
            [select(&[], students(), None)]
        );
        assert_eq!(
            parse("select matrnr from students;"),
            [select(&[("", "matrnr")], students(), None)]
        );
        assert_eq!(
            parse("select matrnr, name from students;"),
            [select(&[("", "matrnr"), ("", "name")], students(), None)]
        );
        assert_eq!(parse("select * from students s;"), [select(&[], s(), None)]);
        assert_eq!(
            parse("select s.matrnr from students s;"),
            [select(&[("s", "matrnr")], s(), None)]
        );
        assert_eq!(
            parse("select s.matrnr, s.name from students s;"),
            [select(&[("s", "matrnr"), ("s", "name")], s(), None)]
        );
        assert_eq!(
            parse("select * from students, attend, lectures;"),
            [select(
                &[],
                vec![
                    table_ref("students", ""),
                    table_ref("attend", ""),
                    table_ref("lectures", "")
                ],
                None
            )]
        );
        assert_eq!(
            parse("select * from students s, attend a, lectures l;"),
            [select(
                &[],
                vec![
                    table_ref("students", "s"),
                    table_ref("attend", "a"),
                    table_ref("lectures", "l")
                ],
                None
            )]
        );

        // text literals are stored without the quotes
        let name = || eq(("", "name"), Literal::Text("foo".to_string()));
        assert_eq!(
            parse("select * from students where name = 'foo';"),
            [select(&[], students(), name())]
        );
        let name = || eq(("s", "name"), Literal::Text("foo".to_string()));
        let matrnr = || eq(("s", "matrnr"), Literal::Integer("1234".to_string()));
        assert_eq!(
            parse("select * from students s where s.name = 'foo';"),
            [select(&[], s(), name())]
        );
        assert_eq!(
            parse("select * from students s where s.matrnr = 1234;"),
            [select(&[], s(), matrnr())]
        );
        assert_eq!(
            parse("select * from students s where s.name = 'foo' and s.matrnr = 1234;"),
            [select(&[], s(), and(*name().unwrap(), *matrnr().unwrap()))]
        );
        assert_eq!(
            parse("select * from students s where s.grade = 1.3;"),
            [select(
                &[],
                s(),
                eq(("s", "grade"), Literal::Numeric("1.3".to_string()))
            )]
        );

        // attributes can be compared with attributes
        let join = Expression::BinaryExpr(Box::new(BinaryExpression {
            l: col_id("s", "matrnr"),
            r: col_id("a", "matrnr"),
            op: BinaryOperator::Eq,
        }));
        assert_eq!(
            parse("select * from students s, attend a where s.matrnr = a.matrnr;"),
            [select(
                &[],
                vec![table_ref("students", "s"), table_ref("attend", "a")],
                Some(Box::new(join))
            )]
        );
    }
}
