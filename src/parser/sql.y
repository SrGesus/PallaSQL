%start StatementList
%avoid_insert "IDENTIFIER" "INTEGER_VALUE" "STRING_VALUE" "QUOTED_IDENTIFIER"

%left 'AND' 'OR'
%nonassoc '='
%left '+' '-'

%%

StatementList -> Result<AST, Box<dyn Error>>:
  Statement ';' StatementList { let mut ast = $3?; ast.statements.insert(0, $1?); Ok(ast) }
  | %empty { Ok(AST { statements: vec![] }) }
  ;

Statement -> Result<Statement, Box<dyn Error>>:
  'CREATE' 'TABLE' TableIdentifier '(' TableMemberList ')'
    { 
      let (columns, primary_key) = $5?;
      Ok(Statement::CreateTable(CreateTable { table: Table {id: $3?, columns, primary_key }}))
    }
  | 'COPY' TableIdentifier 'FROM' StringLiteral Delimiter
    {
      Ok(Statement::CopyTable(CopyTable {
        table: $2?,
        file: $4?,
        delimiter: $5?,
      }))
    }
  | Describe { Ok(Statement::Describe($1?)) }
  | Query { Ok(Statement::Select($1?)) }
  | Exec { Ok(Statement::Exec($1?)) }
  ;

Exec -> Result<String, Box<dyn Error>>:
  'EXEC' StringLiteral { $2 }
  | 'EXEC' Identifier { $2 }
  ;

Describe -> Result<Describe, Box<dyn Error>>:
  'DESCRIBE' 'TABLES' { Ok(Describe::Tables) }
  | 'DESCRIBE' TableIdentifier { Ok(Describe::Table($2?)) }
  | 'DESCRIBE' Query { Ok(Describe::Query($2?)) }
  ;

Query -> Result<Query, Box<dyn Error>>:
  'SELECT' AliasedExpressionList
  {
    // Err("SELECT without FROM not implemented.")?
    {
      Ok(Query {
        targets: $2?,
        from: vec![],
        r#where: None,
        order: vec![],
        limit: 0,
      })
    }
  }
  | 'SELECT' QuerySelect 'FROM' QueryFromList OptionalOrderBy OptionalLimit
    {
      Ok(Query {
        targets: $2?,
        from: $4?,
        r#where: None,
        order: $5?,
        limit: $6?,
      })
    }
  | 'SELECT' QuerySelect 'FROM' QueryFromList 'WHERE' Expression OptionalOrderBy OptionalLimit
    {
      Ok(Query {
        targets: $2?,
        from: $4?,
        r#where: Some(Box::new($6?)),
        order: $7?,
        limit: $8?,
      })
    }
  ;

OptionalLimit -> Result<u64, Box<dyn Error>>:
  'LIMIT' IntegerLiteral { Ok($2?.parse()?) }
  | %empty { Ok(0) }
  ;

OptionalOrderBy -> Result<Vec<(ColId, Order)>, Box<dyn Error>>:
  'ORDER' 'BY' OrderByList { Ok($3?) }
  | %empty { Ok(vec![]) }
  ;

OrderByList -> Result<Vec<(ColId, Order)>, Box<dyn Error>>:
  ColId Order { Ok(vec![($1?, $2)]) }
  | OrderByList ',' ColId Order
    { 
      let mut cols = $1?;
      cols.push(($3?, $4));
      Ok(cols)
    }
  ;

Order -> Order:
  'ASC' { Order::Asc }
  | 'DESC' { Order::Desc }
  | %empty { Order::Asc }
  ;

QuerySelect -> Result<Vec<(Expression, String)>, Box<dyn Error>>:
  '*' { Ok(vec![])}
  | AliasedExpressionList { $1 }
  ;

AliasedExpressionList -> Result<Vec<(Expression, String)>, Box<dyn Error>>:
  Expression OptionalAlias { Ok(vec![($1?, $2?)]) }
  | AliasedExpressionList ',' Expression OptionalAlias
    { 
      let mut exprs = $1?;
      exprs.push(($3?, $4?));
      Ok(exprs)
    }
  ;

QueryFromList -> Result<Vec<(QueryFrom, String)>, Box<dyn Error>>:
  QueryFrom { Ok(vec![$1?]) }
  | QueryFromList ',' QueryFrom
    { 
      let mut targets = $1?;
      targets.push($3?);
      Ok(targets)
    }
  ;

QueryFrom -> Result<(QueryFrom, String), Box<dyn Error>>:
  TableIdentifier OptionalAlias
    {
      Ok((QueryFrom::Table($1?), $2?))
    }
  | '(' Query ')' OptionalAlias { Ok((QueryFrom::Subquery($2?), $4?)) }
  ;

OptionalAlias -> Result<String, Box<dyn Error>>:
  Identifier { $1 }
  | 'AS' Identifier { $2 }
  | %empty { Ok(String::new()) }
  ;

Expression -> Result<Expression, Box<dyn Error>>:
  ColId { Ok(Expression::ColumnRef($1?)) }
  | Literal { Ok(Expression::Literal($1?)) }
  | Expression 'AND' Expression { BinaryExpression::new(BinaryOperator::And, $1?, $3?) }
  | Expression '=' Expression { BinaryExpression::new(BinaryOperator::Eq, $1?, $3?) }
  | '-' Expression { UnaryExpression::new(UnaryOperator::Neg, $2?) }
  | '+' Expression { UnaryExpression::new(UnaryOperator::Pos, $2?) }
  | '(' Query ')' { Ok(Expression::Subquery($2?)) }
  | '(' Expression ')' { $2 }
  ;

ColId -> Result<ColId, Box<dyn Error>>:
  Identifier { Ok(ColId { table: String::new(), column: $1? }) }
  | TableIdentifier '.' Identifier  { Ok(ColId { table: $1?, column: $3? }) }
  ;

Delimiter -> Result<String, Box<dyn Error>>:
    'DELIMITER' StringLiteral { $2 }
    | %empty { Ok("|".to_string()) }
    ;

Literal -> Result<Literal, Box<dyn Error>>:
  IntegerLiteral { Ok(Literal::Integer($1?)) }
  | StringLiteral { Ok(Literal::Text($1?)) }
  | NumericLiteral { Ok(Literal::Numeric($1?)) }
  | BoolLiteral { Ok(Literal::Bool($1)) }
  ;

IntegerLiteral -> Result<String, Box<dyn Error>>:
  'INTEGER_VALUE'
    {
      let str = $lexer.span_str($1?.span());
      Ok(str.to_string())
    }
  ;

StringLiteral -> Result<String, Box<dyn Error>>:
  'STRING_VALUE'
    {
      let str = $lexer.span_str($1?.span());
      Ok(str[1..str.len()-1].to_string())
    }
  ;

NumericLiteral -> Result<String, Box<dyn Error>>:
  'NUMERIC_VALUE'
    {
      let str = $lexer.span_str($1?.span());
      Ok(str.to_string())
    }
  ;

BoolLiteral -> String:
  'TRUE' { String::from("t") }
  | 'FALSE' { String::from("f") }
  ;

TableIdentifier -> Result<String, Box<dyn Error>>:
  Identifier { $1 }
  ;

TableMemberList -> Result<(Vec<Column>, Vec<String>), Box<dyn Error>>:
  TableMember
    {
      let (c, pk) = $1?;
      let col = if let Some(c) = c { vec![c] } else { vec![] };
      Ok((col, pk))
    }
  | TableMemberList ',' TableMember
    {
      let (mut columns, mut primary_key) = $1?;
      let (c, pk) = $3?;
      if let Some(c) = c { columns.push(c) }
      if primary_key.is_empty() {
        primary_key = pk;
      } else if !pk.is_empty() {
        Err("You can't have more than one PRIMARY KEY")?;
      }
      Ok((columns, primary_key))
    }
  ;

TableMember -> Result<(Option<Column>, Vec<String>), Box<dyn Error>>:
  ColumnDef {
    let col = $1?;
    let pks = if col.primary_key { vec![col.id.clone()] } else { vec![] };
    Ok((Some(col), pks))
  }
  | 'PRIMARY' 'KEY' '(' IdentifierList ')' { Ok((None, $4?)) }
  ;

ColumnDef -> Result<Column, Box<dyn Error>>:
  ColumnDef 'PRIMARY' 'KEY' { let mut col = $1?; col.primary_key = true; Ok(col) }
  | Identifier ColumnType
    {
      let (r#type, nullable) = $2?;
      Ok(Column { id: $1?, r#type, primary_key: false, nullable })
    }
  ;

IdentifierList -> Result<Vec<String>, Box<dyn Error>>:
  Identifier { Ok(vec![$1?]) }
  | IdentifierList ',' Identifier
    { 
      let mut ids = $1?;
      ids.push($3?);
      Ok(ids)
    }
  ;

Identifier -> Result<String, Box<dyn Error>>:
  'IDENTIFIER'
    {
      let str = $lexer.span_str($1?.span());
      Ok(str.to_lowercase())
    }
  | 'QUOTED_IDENTIFIER'
    {
      let str = $lexer.span_str($1?.span());
      Ok(str[1..str.len()-1].replace("\\\"", "\""))
    }
  ;

ColumnType -> Result<(Type, bool), Box<dyn Error>>:
  'BOOL' { Ok((Type::Bool, true)) }
  | 'INTEGER' { Ok((Type::Integer, true)) }
  | 'NUMERIC' '(' 'INTEGER_VALUE' ',' 'INTEGER_VALUE' ')'
    {
      let str = $lexer.span_str($3?.span());
      let str2 = $lexer.span_str($5?.span());
      Ok((Type::Numeric(str.parse::<u32>()?, str2.parse::<u16>()?), true))
    }
  | 'CHAR' '(' 'INTEGER_VALUE' ')'
    {
      let str = $lexer.span_str($3?.span());
      Ok((Type::Char(str.parse::<u32>()?), true))
    }
  | 'VARCHAR' '(' 'INTEGER_VALUE' ')'
    {
      let str = $lexer.span_str($3?.span());
      Ok((Type::VarChar(str.parse::<u32>()?), true))
    }
  | 'TEXT' { Ok((Type::Text, true)) }
  | 'TIMESTAMP' { Ok((Type::Timestamp, true)) }
  | ColumnType 'NOT' 'NULL' { Ok(($1?.0, false)) }
  | ColumnType 'NULL' { Ok(($1?.0, true)) }
  ;

%%

// everything down here is in scope for all the grammar actions above

use std::error::Error;
use crate::parser::ast::*;
use crate::parser::expr::*;
