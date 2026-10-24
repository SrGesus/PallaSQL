%%
, ","
; ";"
\( "("
\) ")"

(?i:create) "CREATE"
(?i:copy) "COPY"

(?i:table) "TABLE"
(?i:view) "VIEW"
(?i:delimiter) "DELIMITER"
(?i:from) "FROM"

(?i:bool) "BOOL"
(?i:integer) "INTEGER"
(?i:numeric) "NUMERIC"
(?i:char) "CHAR"
(?i:varchar) "VARCHAR"
(?i:text) "TEXT"
(?i:timestamp) "TIMESTAMP"

(?i:not) "NOT"
(?i:null) "NULL"
(?i:primary) "PRIMARY"
(?i:key) "KEY"

[a-z][a-z0-9]* "IDENTIFIER"
[0-9]+ "INTEGER_VALUE"
\'(\\.|[^\\\'])*\' "STRING_VALUE"
[ \t\n]+ ;
