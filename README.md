# PallaSQL

A small, experimental but fun Main-Memory SQL Database that generates rust code for queries at run-time and then executes it.

Run an interactive REPL with
```sh
cargo run --bin sql --release
```

## Supports 

SELECT statements with WHERE defining equijoins (implemented as hash joins) or crossjoins, ORDER BY, LIMIT and supporting subqueries in target, WHERE and FROM.
```sql
SELECT * FROM orderline ORDER BY ol_dist_info LIMIT 10;

SELECT * FROM district WHERE d_tax=(SELECT -w_tax FROM warehouse WHERE w_id=d_w_id)
```

CREATE TABLE statements, nullable types not supported
```sql
CREATE TABLE orderline (
    ol_o_id integer not null,
    ol_d_id integer not null,
    ol_w_id integer not null,
    ol_number integer not null,
    ol_i_id integer not null,
    ol_supply_w_id integer not null,
    ol_delivery_d timestamp not null,
    ol_quantity numeric(2, 0) not null,
    ol_amount numeric(6, 2) not null,
    ol_dist_info char(24) not null
);
```

COPY (there is no INSERT) 
```sql
COPY 'file.csv' DELIMITER ','
```

(grammar defined in [sql.y](src/parser/sql.y))

(operators defined in [src/algebra](src/algebra))
