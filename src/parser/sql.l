%%
\. "."
, ","
; ";"
\( "("
\) ")"

= "="

\* "*"
\+ "+"
- "-"

(?i:and) "AND"

(?i:create) "CREATE"
(?i:copy) "COPY"
(?i:select) "SELECT"
(?i:describe) "DESCRIBE"
(?i:exec) "EXEC"

(?i:table) "TABLE"
(?i:tables) "TABLES"
(?i:delimiter) "DELIMITER"
(?i:from) "FROM"
(?i:where) "WHERE"
(?i:as) "AS"
(?i:limit) "LIMIT"
(?i:order) "ORDER"
(?i:by) "BY"
(?i:asc) "ASC"
(?i:desc) "DESC"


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


(?i:true) "TRUE"
(?i:false) "FALSE"

[A-Za-z_@#][A-Za-z0-9_@#$]* "IDENTIFIER"
[0-9]*\.[0-9]+ "NUMERIC_VALUE"
[0-9]+ "INTEGER_VALUE"
\'(\\.|[^\\\'])*\' "STRING_VALUE"
\"(\\.|[^\\\"])*\" "QUOTED_IDENTIFIER"
[ \t\n]+ ;
