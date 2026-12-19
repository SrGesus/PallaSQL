%start FooList
%avoid_insert "FOO_IDENTIFIER" "MEMBER_IDENTIFIER" "INTEGER_VALUE"
%%
FooList -> Result<AST, Box<dyn Error>>:
    Foo ';' FooList { let mut ast = $3?; ast.foos.push($1?); Ok(ast) }
    | %empty { Ok(AST { statements: vec![], foos: vec![] }) }
    ;

Foo -> Result<Foo, Box<dyn Error>>:
    'FOO' FooIdentifier '{' MemberList '}' { Ok(Foo { name: $2?, members: $4? }) }
    ;

MemberList -> Result<Vec<Member>, Box<dyn Error>>:
    Member { Ok(vec![$1?]) }
    | MemberList ',' Member { let mut cols = $1?; cols.push($3?); Ok(cols) }
    ;

Member -> Result<Member, Box<dyn Error>>:
    MemberIdentifier MemberType { Ok(Member { name: $1?, r#type: $2? }) }
    ;

FooIdentifier -> Result<String, Box<dyn Error>>:
    'FOO_IDENTIFIER'
      {
        let str = $lexer.span_str($1?.span());
        Ok(str.to_string())
      }
    ;

MemberIdentifier -> Result<String, Box<dyn Error>>:
    'MEMBER_IDENTIFIER'
      {
        let str = $lexer.span_str($1?.span());
        Ok(str.to_string())
      }
    ;

MemberType -> Result<Type, Box<dyn Error>>:
    'INTEGER'
      {
        Ok(Type::Integer)
      }
    | 'CHAR' '{' 'INTEGER_VALUE' '}'
      {
        let str = $lexer.span_str($3?.span());
        Ok(Type::Char(str.parse::<u64>()?))
      }

    ;

%%

// everything down here is in scope for all the grammar actions above

use std::error::Error;
use crate::parser::ast::*;
