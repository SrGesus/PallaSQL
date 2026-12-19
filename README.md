# PallaSQL

<<<<<<< HEAD
=======
## Task 1

1. Implement row or column store for [your database](src/db/mod.rs). Create the TPC-C tables specified in
   [schema.sql](data/schema.sql) in [tpcc.rs](bin/tpcc.rs). Use the types specified [here](src/types). Add appropriate
   data structures for the primary keys in your database!
2. Implement load functions in [tpcc.rs](bin/tpcc.rs) to parse TBL files (= CSV files) and populate your tables with the
   data of [these TPC-C files](https://db.in.tum.de/teaching/ws2122/imlab/tpcc_5w.tar.gz) (please do not push them into
   the GitLab). Do not forget the primary keys!
3. Implement the [New Order](data/new_order.sql) transaction as a Rust function in [tpcc.rs](bin/tpcc.rs).
4. Add and extend the tests for your implementation [here](bin/tpcc.rs#L168-253).

How many New Order transactions per second can your implementation execute?

## Task 2

1. Implement a SQL parser using [lrpar](https://crates.io/crates/lrpar) and [lrlex](https://crates.io/crates/lrlex)
   * The parser takes the text input and returns an [AST](src/parser/ast.rs) struct
   * The `AST` should consist of a vector of SQL statements
   * The parser must be able to parse the DDL statements of [schema.sql](data/schema.sql) following the grammar
     specified below
   * The parser must also support the parsing of copy statements
2. Implement [semantic analysis](src/semana/mod.rs) for the AST of the parser
   * The semantic analysis takes an `AST` statement and returns an implementation of [Statement](src/statement/mod.rs)
   * Return a meaningful error if a table of that name already exists in the database
   * Return a meaningful error if attributes are not declared `NOT NULL` or are declared twice (the parser accepts
     attributes without `NOT NULL`, mark their type as nullable with `Type::as_nullable()`)
3. Implement a Read-Evaluate-Print-Loop (REPL) in [bin/sql.rs](bin/sql.rs):
   * Read one line from standard in
   * Run the parser on the input
   * For each statement of the `AST`:
      * Run the semantic analysis on the parsed AST statement, and call `prepare` and `execute` on the returned statement
      * In case of a [CreateStatement](src/statement/create.rs), create the table with its columns in the database.
      * In case of a [CopyStatement](src/statement/copy.rs), populate the tables with the data of the specified data
        file. Reinterpret your generic type for the data depending on the column type(s) and parse the table data
        using the input function of the type. It is enough to support only the TPC-C schema
   * Loop

This is the grammar for `CREATE` and `COPY`:

```
CREATE TABLE table_name '('
    [
        column_name data_type [NOT NULL]
        [',' column_name data_type [NOT NULL]]...
        [',' PRIMARY_KEY '(' column_name [',' column_name]... ')']
    ]
')';

COPY table_name FROM file [DELIMITER delimiter];

(where file and delimiter are single quoted string literals, e.g. 'foo')
```

The skeleton for this task contains a [lexemes](src/parser/foo.l) and a [grammar](src/parser/foo.y) file for a toy
format `FOO` which looks like this:

```
foo bar1 {
    a integer,
    b char{20}
};

foo bar2 {
    c integer
};
```

Take a look at [the parser](src/parser/mod.rs), the [lexemes](src/parser/foo.l) and the [grammar](src/parser/foo.y) file
as well as [the documentation for lrpar and lrlex](https://softdevteam.github.io/grmtools/latest_release/book/index.html)
to understand how they work together.

Replace the toy files with a new lexemes file `sql.l` and a grammar file `sql.y` and adapt the parser as needed. Remember to
update [build.rs](build.rs)!

Bonus tasks:

* Can you populate your tables with the TPC-C data in less than 1s?

Make sure your builds are not failing! <br/>
*Left Sidebar > Build > Pipelines*
>>>>>>> 623123a (Task 2)
