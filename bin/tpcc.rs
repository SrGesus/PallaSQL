//! TPC-C Benchmark Implementation
//!
//! Implement the New Order transaction of the TPC-C (Transaction Processing Performance
//! Council - C) in this binary. Add data structures in `Database` to store schema
//! information and table data, create the tables for TPC-C here, load the data
//! from the CSV files, translate the transaction from SQL to Rust, and run it!
//!
//! How many transactions can you run per second?

extern crate core;

use std::error::Error;
use std::io::Read as _;
use std::time::{Duration, Instant};

use imlab::db::filter::Filter;
use imlab::parser::ast;
use rand::RngExt;

use imlab::db::{Database, Table};
use imlab::types::{Type, TypeTrait as _, prelude::*};

/// Number of warehouses in the TPC-C dataset
const WAREHOUSES: usize = 5;

/// Wrapper for the TPC-C related functions.
#[derive(Default)]
#[allow(clippy::upper_case_acronyms)]
struct TPCC;

impl TPCC {
    /// Creates the TPC-C tables specified in data/schema.sql, including their primary keys.
    fn create_tables(db: &mut Database) -> Result<(), Box<dyn Error>> {
        TPCC::create_tables_hardcoded(db)
    }

    /// Loads the TPC-C tables from CSV files in the specified directory.
    ///
    /// Expected files: warehouse.tbl, district.tbl, customer.tbl, history.tbl,
    /// neworder.tbl, order.tbl, orderline.tbl, item.tbl, stock.tbl
    fn load(db: &mut Database, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_customer(
            db.get_table_mut("customer").unwrap(),
            &format!("{path}/tpcc_customer.tbl"),
        )?;
        TPCC::load_district(
            db.get_table_mut("district").unwrap(),
            &format!("{path}/tpcc_district.tbl"),
        )?;
        TPCC::load_history(
            db.get_table_mut("history").unwrap(),
            &format!("{path}/tpcc_history.tbl"),
        )?;
        TPCC::load_item(
            db.get_table_mut("item").unwrap(),
            &format!("{path}/tpcc_item.tbl"),
        )?;
        TPCC::load_neworder(
            db.get_table_mut("neworder").unwrap(),
            &format!("{path}/tpcc_neworder.tbl"),
        )?;
        TPCC::load_order(
            db.get_table_mut("order").unwrap(),
            &format!("{path}/tpcc_order.tbl"),
        )?;
        TPCC::load_orderline(
            db.get_table_mut("orderline").unwrap(),
            &format!("{path}/tpcc_orderline.tbl"),
        )?;
        TPCC::load_stock(
            db.get_table_mut("stock").unwrap(),
            &format!("{path}/tpcc_stock.tbl"),
        )?;
        TPCC::load_warehouse(
            db.get_table_mut("warehouse").unwrap(),
            &format!("{path}/tpcc_warehouse.tbl"),
        )?;

        Ok(())
    }

    fn read_file(path: &str, res: usize) -> Result<String, Box<dyn Error>> {
        let mut file = std::fs::File::open(path)?;

        let mut buf = Vec::with_capacity(res);
        file.read_to_end(&mut buf).unwrap();
        Ok(unsafe { String::from_utf8_unchecked(buf) })
    }

    fn load_table(table: &mut Table, path: &str, res: usize) -> Result<(), Box<dyn Error>> {
        use std::time::Instant;
        let now = Instant::now();

        let contents = TPCC::read_file(path, res)?;

        table.push_rows(contents.lines().map(|line| line.split('|')));

        let elapsed = now.elapsed();
        println!("{} | {:.2?}", table.id, elapsed);

        Ok(())
    }

    /// Loads customer table data from customer.tbl file.
    fn load_customer(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 83_020_400)
    }

    /// Loads district table data from district.tbl file.
    fn load_district(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 4_834)
    }

    /// Loads history table data from history.tbl file.
    fn load_history(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 6_125_211)
    }

    /// Loads item table data from item.tbl file.
    fn load_item(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 7_412_275)
    }

    /// Loads neworder table data from neworder.tbl file.
    fn load_neworder(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 409_500)
    }

    /// Loads order table data from order.tbl file.
    fn load_order(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 3_439_898)
    }

    /// Loads orderline table data from orderline.tbl file.
    fn load_orderline(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 77_902_465)
    }

    /// Loads stock table data from stock.tbl file.
    fn load_stock(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 151_935_016)
    }

    /// Loads warehouse table data from warehouse.tbl file.
    fn load_warehouse(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        TPCC::load_table(table, path, 439)
    }

    /// Generates and executes a random New Order transaction.
    fn random_new_order(db: &mut Database) -> Result<Duration, Box<dyn Error>> {
        let mut rng = rand::rng();

        let mut nu_rng = rand::rng();
        let mut nu_rand = |a, x, y| {
            (((nu_rng.random_range(0..a + 1) | nu_rng.random_range(x..y + 1)) + 42) % (y - x + 1))
                + x
        };

        let w_id = Integer::new(rng.random_range(1i32..(WAREHOUSES + 1) as i32));
        let d_id = Integer::new(rng.random_range(1..11));
        let c_id = Integer::new(nu_rand(1023, 1, 3000));
        let ol_cnt = Integer::new(rng.random_range(5..16));

        let mut supware = [Integer::new(0); 15];
        let mut itemid = [Integer::new(0); 15];
        let mut qty = [Integer::new(0); 15];

        let ts = Timestamp::new(0);

        for i in 0..i32::from(ol_cnt) as usize {
            let supware_item = if rng.random_range(1..101) > 1 {
                w_id
            } else {
                let mut r = rng.random_range(1..WAREHOUSES as i32);
                r += (r >= i32::from(w_id)) as i32;
                Integer::new(r)
            };

            supware[i] = supware_item;
            itemid[i] = Integer::new(nu_rand(8191, 1, 100000));
            qty[i] = Integer::new(rng.random_range(1..11));
        }

        let now = Instant::now();
        TPCC::new_order(db, w_id, d_id, c_id, ol_cnt, &supware, &itemid, &qty, ts)?;
        let elapsed = now.elapsed();

        Ok(elapsed)
    }

    /// Executes a New Order transaction.
    #[allow(clippy::too_many_arguments)]
    fn new_order(
        db: &mut Database,
        w_id: Integer,
        d_id: Integer,
        c_id: Integer,
        items: Integer,
        supware: &[Integer],
        itemid: &[Integer],
        qty: &[Integer],
        datetime: Timestamp,
    ) -> Result<(), Box<dyn Error>> {
        // select w_tax from warehouse w where w.w_id=w_id;
        let warehouse = db.get_table("warehouse").unwrap();
        let w = *warehouse
            .rowid_where([("w_id", Filter::Eq(&w_id))].into_iter())
            .get(0)
            .unwrap();
        let w_tax: Numeric = *warehouse.get("w_tax").unwrap().get(w);

        // select c_discount from customer c where c_w_id=w_id and c_d_id=d_id and c.c_id=c_id;
        let customer = db.get_table("customer").unwrap();
        let c = *customer
            .rowid_where(
                [
                    ("c_w_id", Filter::Eq(&w_id)),
                    ("c_d_id", Filter::Eq(&d_id)),
                    ("c_id", Filter::Eq(&c_id)),
                ]
                .into_iter(),
            )
            .get(0)
            .unwrap();
        let c_discount: Numeric = *customer.get("c_discount").unwrap().get(c);

        // select d_next_o_id as o_id,d_tax from district d where d_w_id=w_id and d.d_id=d_id;
        let district = db.get_table_mut("district").unwrap();
        let d = *district
            .rowid_where([("d_w_id", Filter::Eq(&w_id)), ("d_id", Filter::Eq(&d_id))].into_iter())
            .get(0)
            .unwrap();
        let o_id: Integer = *district.get("d_next_o_id").unwrap().get(d);
        let d_tax: Numeric = *district.get("d_tax").unwrap().get(d);

        // update district set d_next_o_id=o_id+1 where d_w_id=w_id and district.d_id=d_id;
        let new_d_next_o_id = o_id + Integer::new(1);
        district
            .get_mut("d_next_o_id")
            .unwrap()
            .update(d, &new_d_next_o_id);

        // var integer all_local = 1;
        // forsequence (index between 0 and items-1) {
        // if (w_id<>supware[index])
        //     all_local=0;
        // }
        let mut all_local = 1;
        for s in supware {
            if w_id != *s {
                all_local = 0;
            }
        }

        // insert into "order" values (o_id,d_id,w_id,c_id,datetime,0,items,all_local);
        let table_o = db.get_table_mut("order").unwrap();
        table_o.push_rows(std::iter::once(
            ([
                o_id.as_bytes_raw(),
                d_id.as_bytes_raw(),
                w_id.as_bytes_raw(),
                c_id.as_bytes_raw(),
                datetime.as_bytes_raw(),
                Integer::new(0).as_bytes_raw(),
                items
                    .to_numeric(Type::new_numeric(2, 0))
                    .unwrap()
                    .as_bytes_raw(),
                Numeric::new(all_local).as_bytes_raw(),
            ])
            .into_iter(),
        ));

        // insert into neworder values (o_id,d_id,w_id);
        let table_no = db.get_table_mut("neworder").unwrap();
        table_no.push_rows(std::iter::once(
            ([
                o_id.as_bytes_raw(),
                d_id.as_bytes_raw(),
                w_id.as_bytes_raw(),
            ])
            .into_iter(),
        ));

        let one_4 = Numeric::new(1_0000);

        // forsequence (index between 0 and items-1) {
        for i in 0..Into::<i32>::into(items) as usize {
            // select i_price from item where i_id=itemid[index];
            let table_item = db.get_table("item").unwrap();
            let item = *table_item
                .rowid_where([("i_id", Filter::Eq(&itemid[i]))].into_iter())
                .get(0)
                .unwrap();
            // um weird numeric
            let i_price: Numeric = *table_item.get("i_price").unwrap().get(item);

            // select s_quantity,s_remote_cnt,s_order_cnt,case d_id when 1 then s_dist_01 when 2 then s_dist_02 when 3 then s_dist_03 when 4 then s_dist_04 when 5 then s_dist_05 when 6 then s_dist_06 when 7 then s_dist_07 when 8 then s_dist_08 when 9 then s_dist_09 when 10 then s_dist_10 end as s_dist
            // from stock where s_w_id=supware[index] and s_i_id=itemid[index];
            let table_stock = db.get_table_mut("stock").unwrap();
            let stock = *table_stock
                .rowid_where(
                    [
                        ("s_w_id", Filter::Eq(&supware[i])),
                        ("s_i_id", Filter::Eq(&itemid[i])),
                    ]
                    .into_iter(),
                )
                .get(0)
                .unwrap();
            let mut s_quantity: Numeric = *table_stock.get("s_quantity").unwrap().get(stock);
            let s_remote_cnt: Numeric = *table_stock.get("s_remote_cnt").unwrap().get(stock);
            let s_order_cnt: Numeric = *table_stock.get("s_order_cnt").unwrap().get(stock);
            let col = format!("s_dist_{:02}", Into::<i32>::into(d_id));
            let s_dist = table_stock.get(&col).unwrap().get::<Text>(stock).clone();

            // if (s_quantity>qty[index]) {
            //     update stock set s_quantity=s_quantity-qty[index] where s_w_id=supware[index] and s_i_id=itemid[index];
            // } else {
            //     update stock set s_quantity=s_quantity+91-qty[index] where s_w_id=supware[index] and s_i_id=itemid[index];
            // }
            let qtyi = qty[i].to_numeric(Type::new_numeric(4, 0)).unwrap();
            if s_quantity <= qtyi {
                s_quantity += Numeric::new(91);
            }
            table_stock
                .get_mut("s_quantity")
                .unwrap()
                .update(stock, &(s_quantity - qtyi));

            // if (supware[index]<>w_id) {
            //     update stock set s_remote_cnt=s_remote_cnt+1 where s_w_id=w_id and s_i_id=itemid[index];
            // } else {
            //     update stock set s_order_cnt=s_order_cnt+1 where s_w_id=w_id and s_i_id=itemid[index];
            // }
            if supware[i] != w_id {
                table_stock
                    .get_mut("s_remote_cnt")
                    .unwrap()
                    .update(stock, &(s_remote_cnt + Numeric::new(1)));
            } else {
                table_stock
                    .get_mut("s_order_cnt")
                    .unwrap()
                    .update(stock, &(s_order_cnt + Numeric::new(1)));
            }

            // var numeric(6,2) ol_amount=qty[index]*i_price*(1.0+w_tax+d_tax)*(1.0-c_discount);

            // numeric(10,8)
            // (5,4)*(5,4)=(10,8)->(6,5)
            let modifier = ((one_4 + w_tax + d_tax) * (one_4 - c_discount))
                .cast(Type::new_numeric(10, 8), Type::new_numeric(6, 5))
                .unwrap();
            // (4,0)*(5,2)*(6,5)=(15,7)->(6,2)
            let ol_amount = (qtyi * i_price * modifier)
                .cast(Type::new_numeric(11, 7), Type::new_numeric(6, 2))
                .unwrap();

            // insert into orderline values (o_id,d_id,w_id,index+1,itemid[index],supware[index],0,qty[index],ol_amount,s_dist);
            db.get_table_mut("orderline")
                .unwrap()
                .push_rows(std::iter::once(
                    [
                        o_id.as_bytes_raw(),
                        d_id.as_bytes_raw(),
                        w_id.as_bytes_raw(),
                        Integer::new(i as i32 + 1).as_bytes_raw(),
                        itemid[i].as_bytes_raw(),
                        supware[i].as_bytes_raw(),
                        Timestamp::new(0).as_bytes_raw(),
                        qtyi.as_bytes_raw(), // qtyi is precision 4 but idc because precision is fake anyway
                        ol_amount.as_bytes_raw(),
                        s_dist.as_bytes_raw(), // Text will be copied to table
                    ]
                    .into_iter(),
                ));
            std::mem::forget(s_dist); // This is now owned by orderline table
        }
        Ok(())
    }
}

/// Main entry point for the TPC-C benchmark program.
#[hotpath::main]
pub fn main() -> Result<(), Box<dyn Error>> {
    // number of transactions to execute
    const TRANSACTIONS: usize = 1_000_000;

    // the database
    let mut db = Database::default();

    TPCC::create_tables(&mut db)?;

    let now = Instant::now();
    TPCC::load(&mut db, "data/tpcc")?;
    let elapsed = now.elapsed();

    println!("Loaded TPC-C data in {}ms", elapsed.as_millis());

    let mut elapsed = Duration::default();
    for _ in 0..TRANSACTIONS {
        elapsed += TPCC::random_new_order(&mut db)?;
    }

    let throughput = TRANSACTIONS as f64 / elapsed.as_secs_f64();
    let elapsed = elapsed.as_millis();
    println!(
        "Executed {TRANSACTIONS} transactions in {elapsed}ms, that's {throughput} transactions per second!"
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::iter::zip;

    use imlab::db::filter::Filter;

    use super::*;

    #[test]
    fn create_tables() {
        let mut db = Database::default();

        // create the tables
        TPCC::create_tables(&mut db).unwrap();

        // assert that they exist with the following number of columns
        for (t, c) in [
            ("customer", 21),
            ("district", 11),
            ("history", 8),
            ("item", 5),
            ("neworder", 3),
            ("order", 8),
            ("orderline", 10),
            ("stock", 17),
            ("warehouse", 9),
        ] {
            assert_eq!(c, db.get_table(t).unwrap().cols.len());
        }
    }

    #[test]
    // not tested with CI as it needs the TPC-C data
    fn load() {
        // create the tables
        let mut db = Database::default();
        TPCC::create_tables(&mut db).unwrap();

        // load the data
        TPCC::load(&mut db, "./data/tpcc").unwrap();

        // assert loaded all tuples
        for (t, c) in [
            ("customer", 150000),
            ("district", 50),
            ("history", 150000),
            ("item", 100000),
            ("neworder", 45000),
            ("order", 150000),
            ("orderline", 1425564),
            ("stock", 500000),
            ("warehouse", 5),
        ] {
            assert_eq!(c, db.get_table(t).unwrap().count());
        }

        let table_no = db.get_table("neworder").unwrap();
        // look up [no_o_id = 2101, no_d_id = 1, no_w_id = 4] in neworder
        let row_ids = table_no.rowid_where(
            [
                ("no_o_id", Filter::Eq(&Integer::new(2101))),
                ("no_d_id", Filter::Eq(&Integer::new(1))),
                ("no_w_id", Filter::Eq(&Integer::new(4))),
            ]
            .into_iter(),
        );
        assert_eq!(vec![0], row_ids);

        // assert that o_ol_cnt = 14 for [o_id = 2101, o_d_id = 1, o_w_id = 4] in order
        let table_order = db.get_table("order").unwrap();
        let row_id = *table_order
            .rowid_where(
                [
                    ("o_id", Filter::Eq(&Integer::new(2101))),
                    ("o_d_id", Filter::Eq(&Integer::new(1))),
                    ("o_w_id", Filter::Eq(&Integer::new(4))),
                ]
                .into_iter(),
            )
            .get(0)
            .unwrap();
        let cnt: Numeric = *table_order.get("o_ol_cnt").unwrap().get(row_id);
        // Numeric is scale 0 so can be directly parsed
        assert_eq!(Numeric::new(14), cnt);

        // assert that [no_o_id = 3001, no_d_id = 1, no_w_id = 4] is not in neworder yet
        let row_ids = table_no.rowid_where(
            [
                ("no_o_id", Filter::Eq(&Integer::new(3001))),
                ("no_d_id", Filter::Eq(&Integer::new(1))),
                ("no_w_id", Filter::Eq(&Integer::new(4))),
            ]
            .into_iter(),
        );
        assert_eq!(Vec::<usize>::new(), row_ids);
    }

    #[test]
    fn insert() {
        // create the tables
        let mut db = Database::default();
        TPCC::create_tables(&mut db).unwrap();

        // insert the following tuples into orderline
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 1, ol_i_id = 2000, ol_supply_w_id = 2, ol_delivery_d = 0, ol_quantity = 2, ol_amount = 103.89, ol_dist_info = BNtvegAMKuMUjTFs4DsVSpcN]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 2, ol_i_id = 4000, ol_supply_w_id = 3, ol_delivery_d = 0, ol_quantity = 4, ol_amount = 47.74, ol_dist_info = qPGVnI55KQLBPVsupnpx2DVv]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 3, ol_i_id = 6000, ol_supply_w_id = 4, ol_delivery_d = 0, ol_quantity = 6, ol_amount = 287.73, ol_dist_info = KMBpiXpYSwaMYEYlN4FGtwsa]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 4, ol_i_id = 8000, ol_supply_w_id = 1, ol_delivery_d = 0, ol_quantity = 8, ol_amount = 247.29, ol_dist_info = OGRIrXrkKCQkL2Y4aZILws20]
        // just strings them
        let vals = [
            [
                "3001",
                "1",
                "4",
                "1",
                "2000",
                "2",
                "0",
                "2",
                "103.89",
                "BNtvegAMKuMUjTFs4DsVSpcN",
            ],
            [
                "3001",
                "1",
                "4",
                "2",
                "4000",
                "3",
                "0",
                "4",
                "47.74",
                "qPGVnI55KQLBPVsupnpx2DVv",
            ],
            [
                "3001",
                "1",
                "4",
                "3",
                "6000",
                "4",
                "0",
                "6",
                "287.73",
                "KMBpiXpYSwaMYEYlN4FGtwsa",
            ],
            [
                "3001",
                "1",
                "4",
                "4",
                "8000",
                "1",
                "0",
                "8",
                "247.29",
                "OGRIrXrkKCQkL2Y4aZILws20",
            ],
        ];
        let table_ol = db.get_table_mut("orderline").unwrap();
        table_ol.push_rows(vals.into_iter().map(|s| s.into_iter()));

        // look up the inserted tuples and assert that ol_quantity is correct
        for row in vals.iter() {
            let ol_number = Integer::new(row[3].parse().unwrap());
            let row_id = *table_ol
                .rowid_where([("ol_number", Filter::Eq(&ol_number))].into_iter())
                .get(0)
                .unwrap();
            let ol_quantity = *table_ol.get("ol_quantity").unwrap().get::<Numeric>(row_id);
            // Numeric is scale 0 so can be directly parsed
            assert_eq!(Numeric::new(row[7].parse().unwrap()), ol_quantity);
        }
    }

    #[test]
    // not tested with CI as it needs the TPC-C data
    fn new_order() {
        // create the tables
        let mut db = Database::default();
        TPCC::create_tables(&mut db).unwrap();

        // load the data
        TPCC::load(&mut db, "./data/tpcc").unwrap();

        // run the new order transaction with
        //  w_id = 4, d_id = 1, c_id = 1, items = 4, supware = [2, 3, 4, 1], itemid = [2000, 4000, 6000, 8000], qty = [2, 4, 6, 8], datetime = 0
        TPCC::new_order(
            &mut db,
            Integer::new(4),
            Integer::new(1),
            Integer::new(1),
            Integer::new(4),
            &[
                Integer::new(2),
                Integer::new(3),
                Integer::new(4),
                Integer::new(1),
            ],
            &[
                Integer::new(2000),
                Integer::new(4000),
                Integer::new(6000),
                Integer::new(8000),
            ],
            &[
                Integer::new(2),
                Integer::new(4),
                Integer::new(6),
                Integer::new(8),
            ],
            Timestamp::new(0),
        )
        .unwrap();

        // assert that the transaction inserted one tuple into neworder and order each, four tuples into orderline, and
        //  did not change the number of tuples in the other tables
        for (t, c) in [
            ("customer", 150000),
            ("district", 50),
            ("history", 150000),
            ("item", 100000),
            ("neworder", 45001),
            ("order", 150001),
            ("orderline", 1425568),
            ("stock", 500000),
            ("warehouse", 5),
        ] {
            assert_eq!(c, db.get_table(t).unwrap().count());
        }

        // assert that d_next_o_id = 3002 for [d_id = 1, d_w_id = 4] in district
        let table_district = db.get_table("district").unwrap();
        let d = *table_district
            .rowid_where(
                [
                    ("d_id", Filter::Eq(&Integer::new(1))),
                    ("d_w_id", Filter::Eq(&Integer::new(4))),
                ]
                .into_iter(),
            )
            .get(0)
            .unwrap();
        assert_eq!(
            Integer::new(3002),
            *table_district.get("d_next_o_id").unwrap().get(d)
        );

        // look up [no_o_id = 3001, no_d_id = 1, no_w_id = 4] in neworder
        assert!(
            db.get_table("neworder")
                .unwrap()
                .rowid_where(
                    [
                        ("no_o_id", Filter::Eq(&Integer::new(3001))),
                        ("no_d_id", Filter::Eq(&Integer::new(1))),
                        ("no_w_id", Filter::Eq(&Integer::new(4)))
                    ]
                    .into_iter()
                )
                .get(0)
                .is_some()
        );

        // assert that o_ol_cnt = 4 and o_all_local = 0 for [o_id = 3001, o_d_id = 1, o_w_id = 4] in order
        let table_order = db.get_table("order").unwrap();
        let o = *table_order
            .rowid_where(
                [
                    ("o_id", Filter::Eq(&Integer::new(3001))),
                    ("o_d_id", Filter::Eq(&Integer::new(1))),
                    ("o_w_id", Filter::Eq(&Integer::new(4))),
                ]
                .into_iter(),
            )
            .get(0)
            .unwrap();
        assert_eq!(
            Numeric::new(4),
            *table_order.get("o_ol_cnt").unwrap().get(o)
        );
        assert_eq!(
            Numeric::new(0),
            *table_order.get("o_all_local").unwrap().get(o)
        );

        // look up the inserted tuples in orderline and assert that ol_quantity, ol_amount, and ol_dist_info are correct
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 1, ol_i_id = 2000, ol_supply_w_id = 2, ol_delivery_d = 0, ol_quantity = 2, ol_amount = 103.89, ol_dist_info = BNtvegAMKuMUjTFs4DsVSpcN]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 2, ol_i_id = 4000, ol_supply_w_id = 3, ol_delivery_d = 0, ol_quantity = 4, ol_amount = 47.74, ol_dist_info = qPGVnI55KQLBPVsupnpx2DVv]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 3, ol_i_id = 6000, ol_supply_w_id = 4, ol_delivery_d = 0, ol_quantity = 6, ol_amount = 287.73, ol_dist_info = KMBpiXpYSwaMYEYlN4FGtwsa]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 4, ol_i_id = 8000, ol_supply_w_id = 1, ol_delivery_d = 0, ol_quantity = 8, ol_amount = 247.29, ol_dist_info = OGRIrXrkKCQkL2Y4aZILws20]
        let table_ol = db.get_table("orderline").unwrap();
        for (ol_number, (ol_quantity, ol_amount, ol_dist_info)) in zip(
            1..=4,
            [
                (2, 103_89, "BNtvegAMKuMUjTFs4DsVSpcN"),
                (4, 47_74, "qPGVnI55KQLBPVsupnpx2DVv"),
                (6, 287_73, "KMBpiXpYSwaMYEYlN4FGtwsa"),
                (8, 247_29, "OGRIrXrkKCQkL2Y4aZILws20"),
            ]
            .into_iter(),
        ) {
            let ol = *table_ol
                .rowid_where(
                    [
                        ("ol_o_id", Filter::Eq(&Integer::new(3001))),
                        ("ol_d_id", Filter::Eq(&Integer::new(1))),
                        ("ol_w_id", Filter::Eq(&Integer::new(4))),
                        ("ol_number", Filter::Eq(&Integer::new(ol_number))),
                    ]
                    .into_iter(),
                )
                .get(0)
                .unwrap();
            assert_eq!(
                Numeric::new(ol_quantity),
                *table_ol.get("ol_quantity").unwrap().get(ol)
            );
            assert_eq!(
                Numeric::new(ol_amount),
                *table_ol.get("ol_amount").unwrap().get(ol)
            );
            assert_eq!(
                Text::input(ol_dist_info, Type::new_text()).unwrap(),
                *table_ol.get("ol_dist_info").unwrap().get(ol)
            );
        }

        // assert that s_quantity was updated in stock
        //  - [s_w_id = 2, s_i_id = 2000]: 58
        //  - [s_w_id = 3, s_i_id = 4000]: 22
        //  - [s_w_id = 4, s_i_id = 6000]: 56
        //  - [s_w_id = 1, s_i_id = 8000]: 5
        let table_stock = db.get_table("stock").unwrap();
        for (s_w_id, s_i_id, s_quantity) in
            [(2, 2000, 58), (3, 4000, 22), (4, 6000, 56), (1, 8000, 5)]
        {
            let stock = *table_stock
                .rowid_where(
                    [
                        ("s_w_id", Filter::Eq(&Integer::new(s_w_id))),
                        ("s_i_id", Filter::Eq(&Integer::new(s_i_id))),
                    ]
                    .into_iter(),
                )
                .get(0)
                .unwrap();
            assert_eq!(
                Numeric::new(s_quantity),
                *table_stock.get("s_quantity").unwrap().get(stock)
            );
        }
    }
}

impl TPCC {
    fn create_tables_hardcoded(db: &mut Database) -> Result<(), Box<dyn Error>> {
        // Warehouse
        db.create_table(ast::Table {
            id: "warehouse".to_string(),
            primary_key: vec!["w_id".to_string()],
            columns: vec![
                ast::Column {
                    id: "w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_name".to_string(),
                    r#type: Type::new_varchar(10),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_street_1".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_street_2".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_city".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_state".to_string(),
                    r#type: Type::new_char(2),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_zip".to_string(),
                    r#type: Type::new_char(9),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_tax".to_string(),
                    r#type: Type::new_numeric(4, 4),
                    primary_key: false,
                },
                ast::Column {
                    id: "w_ytd".to_string(),
                    r#type: Type::new_numeric(12, 2),
                    primary_key: false,
                },
            ],
        })?;

        // District
        db.create_table(ast::Table {
            id: "district".to_string(),
            primary_key: vec!["d_w_id".to_string(), "d_id".to_string()],
            columns: vec![
                ast::Column {
                    id: "d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_name".to_string(),
                    r#type: Type::new_varchar(10),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_street_1".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_street_2".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_city".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_state".to_string(),
                    r#type: Type::new_char(2),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_zip".to_string(),
                    r#type: Type::new_char(9),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_tax".to_string(),
                    r#type: Type::new_numeric(4, 4),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_ytd".to_string(),
                    r#type: Type::new_numeric(12, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "d_next_o_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
            ],
        })?;

        // Customer
        db.create_table(ast::Table {
            id: "customer".to_string(),
            primary_key: vec![
                "c_w_id".to_string(),
                "c_d_id".to_string(),
                "c_id".to_string(),
            ],
            columns: vec![
                ast::Column {
                    id: "c_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_first".to_string(),
                    r#type: Type::new_varchar(16),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_middle".to_string(),
                    r#type: Type::new_char(2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_last".to_string(),
                    r#type: Type::new_varchar(16),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_street_1".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_street_2".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_city".to_string(),
                    r#type: Type::new_varchar(20),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_state".to_string(),
                    r#type: Type::new_char(2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_zip".to_string(),
                    r#type: Type::new_char(9),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_phone".to_string(),
                    r#type: Type::new_char(16),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_since".to_string(),
                    r#type: Type::new_timestamp(),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_credit".to_string(),
                    r#type: Type::new_char(2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_credit_lim".to_string(),
                    r#type: Type::new_numeric(12, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_discount".to_string(),
                    r#type: Type::new_numeric(4, 4),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_balance".to_string(),
                    r#type: Type::new_numeric(12, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_ytd_paymenr".to_string(),
                    r#type: Type::new_numeric(12, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_payment_cnt".to_string(),
                    r#type: Type::new_numeric(4, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_delivery_cnt".to_string(),
                    r#type: Type::new_numeric(4, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "c_data".to_string(),
                    r#type: Type::new_varchar(500),
                    primary_key: false,
                },
            ],
        })?;

        // History
        db.create_table(ast::Table {
            id: "history".to_string(),
            primary_key: vec![],
            columns: vec![
                ast::Column {
                    id: "h_c_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_c_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_c_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_date".to_string(),
                    r#type: Type::new_timestamp(),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_amount".to_string(),
                    r#type: Type::new_numeric(6, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "h_data".to_string(),
                    r#type: Type::new_varchar(24),
                    primary_key: false,
                },
            ],
        })?;

        // NewOrder
        db.create_table(ast::Table {
            id: "neworder".to_string(),
            primary_key: vec![
                "no_w_id".to_string(),
                "no_d_id".to_string(),
                "no_o_id".to_string(),
            ],
            columns: vec![
                ast::Column {
                    id: "no_o_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "no_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "no_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
            ],
        })?;

        // Order
        db.create_table(ast::Table {
            id: "order".to_string(),
            primary_key: vec![
                "o_w_id".to_string(),
                "o_d_id".to_string(),
                "o_id".to_string(),
            ],
            columns: vec![
                ast::Column {
                    id: "o_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_c_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_entry_d".to_string(),
                    r#type: Type::new_timestamp(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_carrier_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_ol_cnt".to_string(),
                    r#type: Type::new_numeric(2, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "o_all_local".to_string(),
                    r#type: Type::new_numeric(1, 0),
                    primary_key: false,
                },
            ],
        })?;

        // OrderLine
        db.create_table(ast::Table {
            id: "orderline".to_string(),
            primary_key: vec![
                "ol_w_id".to_string(),
                "ol_d_id".to_string(),
                "ol_o_id".to_string(),
                "ol_number".to_string(),
            ],
            columns: vec![
                ast::Column {
                    id: "ol_o_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_d_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_number".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_i_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_supply_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_delivery_d".to_string(),
                    r#type: Type::new_timestamp(),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_quantity".to_string(),
                    r#type: Type::new_numeric(2, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_amount".to_string(),
                    r#type: Type::new_numeric(6, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "ol_dist_info".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
            ],
        })?;

        // Item
        db.create_table(ast::Table {
            id: "item".to_string(),
            primary_key: vec!["i_id".to_string()],
            columns: vec![
                ast::Column {
                    id: "i_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "i_im_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "i_name".to_string(),
                    r#type: Type::new_varchar(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "i_price".to_string(),
                    r#type: Type::new_numeric(5, 2),
                    primary_key: false,
                },
                ast::Column {
                    id: "i_data".to_string(),
                    r#type: Type::new_varchar(50),
                    primary_key: false,
                },
            ],
        })?;

        // Stock
        db.create_table(ast::Table {
            id: "stock".to_string(),
            primary_key: vec!["s_w_id".to_string(), "s_i_id".to_string()],
            columns: vec![
                ast::Column {
                    id: "s_i_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_w_id".to_string(),
                    r#type: Type::new_integer(),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_quantity".to_string(),
                    r#type: Type::new_numeric(4, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_01".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_02".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_03".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_04".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_05".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_06".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_07".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_08".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_09".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_dist_10".to_string(),
                    r#type: Type::new_char(24),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_ytd".to_string(),
                    r#type: Type::new_numeric(8, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_order_cnt".to_string(),
                    r#type: Type::new_numeric(4, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_remote_cnt".to_string(),
                    r#type: Type::new_numeric(4, 0),
                    primary_key: false,
                },
                ast::Column {
                    id: "s_data".to_string(),
                    r#type: Type::new_varchar(50),
                    primary_key: false,
                },
            ],
        })?;

        Ok(())
    }
}
