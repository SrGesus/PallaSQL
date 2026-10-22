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
use std::time::{Duration, Instant};

use rand::RngExt;

use imlab::db::{Database, Table};
use imlab::types::prelude::*;

/// Number of warehouses in the TPC-C dataset
const WAREHOUSES: usize = 5;

/// Wrapper for the TPC-C related functions.
#[derive(Default)]
#[allow(clippy::upper_case_acronyms)]
struct TPCC;

impl TPCC {
    /// Creates the TPC-C tables specified in data/schema.sql, including their primary keys.
    fn create_tables(db: &mut Database) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads the TPC-C tables from CSV files in the specified directory.
    ///
    /// Expected files: warehouse.tbl, district.tbl, customer.tbl, history.tbl,
    /// neworder.tbl, order.tbl, orderline.tbl, item.tbl, stock.tbl
    fn load(db: &mut Database, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads customer table data from customer.tbl file.
    fn load_customer(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads district table data from district.tbl file.
    fn load_district(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads history table data from history.tbl file.
    fn load_history(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads item table data from item.tbl file.
    fn load_item(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads neworder table data from neworder.tbl file.
    fn load_neworder(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads order table data from order.tbl file.
    fn load_order(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads orderline table data from orderline.tbl file.
    fn load_orderline(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads stock table data from stock.tbl file.
    fn load_stock(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    /// Loads warehouse table data from warehouse.tbl file.
    fn load_warehouse(table: &mut Table, path: &str) -> Result<(), Box<dyn Error>> {
        todo!()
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

        // TODO: Retrieve the actual tables from the database
        let mut tables = vec![];

        let now = Instant::now();
        TPCC::new_order(
            &mut tables,
            w_id,
            d_id,
            c_id,
            ol_cnt,
            &supware,
            &itemid,
            &qty,
            ts,
        )?;
        let elapsed = now.elapsed();

        Ok(elapsed)
    }

    /// Executes a New Order transaction.
    #[allow(clippy::too_many_arguments)]
    fn new_order(
        tables: &mut [Table],
        w_id: Integer,
        d_id: Integer,
        c_id: Integer,
        items: Integer,
        supware: &[Integer; 15],
        itemid: &[Integer; 15],
        qty: &[Integer; 15],
        datetime: Timestamp,
    ) -> Result<(), Box<dyn Error>> {
        // TODO: Implement the New Order transaction. You are allowed to modify the tables argument if you want, e.g., replace it with one mutable reference per column (for column-store).
        todo!()
    }
}

/// Main entry point for the TPC-C benchmark program.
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
    use super::*;

    #[test]
    fn create_tables() {
        // todo: create the tables and assert that they exist with the following number of columns
        //  - customer:  21 columns
        //  - district:  11 columns
        //  - history:    8 columns
        //  - item:       5 columns
        //  - neworder:   3 columns
        //  - order:      8 columns
        //  - orderline: 10 columns
        //  - stock:     17 columns
        //  - warehouse:  9 columns

        todo!()
    }

    #[test]
    // not tested with CI as it needs the TPC-C data
    fn load() {
        // todo: create the tables, load the data, and assert that you loaded all tuples
        //  - customer:   150000 tuples
        //  - district:       50 tuples
        //  - history:    150000 tuples
        //  - item:       100000 tuples
        //  - neworder:    45000 tuples
        //  - order:      150000 tuples
        //  - orderline: 1425564 tuples
        //  - stock:      500000 tuples
        //  - warehouse:       5 tuples

        // todo: look up [no_o_id = 2101, no_d_id = 1, no_w_id = 4] in neworder

        // todo: assert that o_ol_cnt = 14 for [o_id = 2101, o_d_id = 1, o_w_id = 4] in order

        // todo: assert that [no_o_id = 3001, no_d_id = 1, no_w_id = 4] is not in neworder yet

        todo!()
    }

    #[test]
    fn insert() {
        // todo: create the tables and insert the following tuples into orderline
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 1, ol_i_id = 2000, ol_supply_w_id = 2, ol_delivery_d = 0, ol_quantity = 2, ol_amount = 103.89, ol_dist_info = BNtvegAMKuMUjTFs4DsVSpcN]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 2, ol_i_id = 4000, ol_supply_w_id = 3, ol_delivery_d = 0, ol_quantity = 4, ol_amount = 47.74, ol_dist_info = qPGVnI55KQLBPVsupnpx2DVv]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 3, ol_i_id = 6000, ol_supply_w_id = 4, ol_delivery_d = 0, ol_quantity = 6, ol_amount = 287.73, ol_dist_info = KMBpiXpYSwaMYEYlN4FGtwsa]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 4, ol_i_id = 8000, ol_supply_w_id = 1, ol_delivery_d = 0, ol_quantity = 8, ol_amount = 247.29, ol_dist_info = OGRIrXrkKCQkL2Y4aZILws20]

        // todo: look up the inserted tuples and assert that ol_quantity is correct

        todo!()
    }

    #[test]
    // not tested with CI as it needs the TPC-C data
    fn new_order() {
        // todo: create the tables, load the data, and run the new order transaction with
        //  w_id = 4, d_id = 1, c_id = 1, items = 4, supware = [2, 3, 4, 1], itemid = [2000, 4000, 6000, 8000], qty = [2, 4, 6, 8], datetime = 0

        // todo: assert that the transaction inserted one tuple into neworder and order each, four tuples into orderline, and
        //  did not change the number of tuples in the other tables

        // todo: assert that d_next_o_id = 3002 for [d_id = 1, d_w_id = 4] in district

        // todo: look up [no_o_id = 3001, no_d_id = 1, no_w_id = 4] in neworder

        // todo: assert that o_ol_cnt = 4 and o_all_local = 0 for [o_id = 3001, o_d_id = 1, o_w_id = 4] in order

        // todo: look up the inserted tuples in orderline and assert that ol_quantity, ol_amount, and ol_dist_info are correct
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 1, ol_i_id = 2000, ol_supply_w_id = 2, ol_delivery_d = 0, ol_quantity = 2, ol_amount = 103.89, ol_dist_info = BNtvegAMKuMUjTFs4DsVSpcN]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 2, ol_i_id = 4000, ol_supply_w_id = 3, ol_delivery_d = 0, ol_quantity = 4, ol_amount = 47.74, ol_dist_info = qPGVnI55KQLBPVsupnpx2DVv]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 3, ol_i_id = 6000, ol_supply_w_id = 4, ol_delivery_d = 0, ol_quantity = 6, ol_amount = 287.73, ol_dist_info = KMBpiXpYSwaMYEYlN4FGtwsa]
        //  - [ol_o_id = 3001, ol_d_id = 1, ol_w_id = 4, ol_number = 4, ol_i_id = 8000, ol_supply_w_id = 1, ol_delivery_d = 0, ol_quantity = 8, ol_amount = 247.29, ol_dist_info = OGRIrXrkKCQkL2Y4aZILws20]

        // todo: assert that s_quantity was updated in stock
        //  - [s_w_id = 2, s_i_id = 2000]: 58
        //  - [s_w_id = 3, s_i_id = 4000]: 22
        //  - [s_w_id = 4, s_i_id = 6000]: 56
        //  - [s_w_id = 1, s_i_id = 8000]: 5

        todo!()
    }
}
