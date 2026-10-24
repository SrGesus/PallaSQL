%start StatementList
%avoid_insert "IDENTIFIER" "INTEGER_VALUE" "STRING_VALUE"
%%
StatementList -> Result<AST, Box<dyn Error>>:
    Statement ';' StatementList { let mut ast = $3?; ast.statements.insert(0, $1?); Ok(ast) }
    | %empty { Ok(AST { statements: vec![], foos: vec![] }) }
    ;

Statement -> Result<Statement, Box<dyn Error>>:
    'CREATE' 'TABLE' TableIdentifier '(' TableMemberList  ')'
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
    ;

Delimiter -> Result<String, Box<dyn Error>>:
    'DELIMITER' StringLiteral { $2 }
    | %empty { Ok("|".to_string()) }
    ;

StringLiteral -> Result<String, Box<dyn Error>>:
    'STRING_VALUE'
      {
        let str = $lexer.span_str($1?.span());
        Ok(str[1..str.len()-1].to_string())
      }
    ;

TableIdentifier -> Result<String, Box<dyn Error>>:
    'IDENTIFIER'
      {
        let str = $lexer.span_str($1?.span());
        Ok(str.to_string())
      }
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
    | Identifier ColumnType { Ok(Column { id: $1?, r#type: $2?, primary_key: false }) }
    ;

IdentifierList -> Result<Vec<String>, Box<dyn Error>>:
    Identifier { Ok(vec![$1?]) }
    | IdentifierList ',' Identifier
      { 
        let mut ids = $1?;
        ids.push($3?);
        Ok(ids) }
    ;

Identifier -> Result<String, Box<dyn Error>>:
    'IDENTIFIER'
      {
        let str = $lexer.span_str($1?.span());
        Ok(str.to_string())
      }
    ;

ColumnType -> Result<Type, Box<dyn Error>>:
    'BOOL'
      {
        Ok(Type::new_bool().as_nullable())
      }
    | 'INTEGER'
      {
        Ok(Type::new_integer().as_nullable())
      }
    | 'NUMERIC' '(' 'INTEGER_VALUE' ',' 'INTEGER_VALUE' ')'
      {
        let str = $lexer.span_str($3?.span());
        let str2 = $lexer.span_str($5?.span());
        Ok(Type::new_numeric(str.parse::<u32>()?, str2.parse::<u16>()?).as_nullable())
      }
    | 'CHAR' '(' 'INTEGER_VALUE' ')'
      {
        let str = $lexer.span_str($3?.span());
        Ok(Type::new_char(str.parse::<u32>()?).as_nullable())
      }
    | 'VARCHAR' '(' 'INTEGER_VALUE' ')'
      {
        let str = $lexer.span_str($3?.span());
        Ok(Type::new_varchar(str.parse::<u32>()?).as_nullable())
      }
    | 'TEXT'
      {
        Ok(Type::new_text().as_nullable())
      }
    | 'TIMESTAMP'
      {
        Ok(Type::new_timestamp().as_nullable())
      }
    | ColumnType 'NOT' 'NULL' { Ok($1?.as_not_nullable()) }
    ;

%%

// everything down here is in scope for all the grammar actions above

use std::error::Error;
use crate::parser::ast::*;
use crate::types::Type;
