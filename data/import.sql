copy warehouse from 'data/tpcc/tpcc_warehouse.tbl';
copy district from 'data/tpcc/tpcc_district.tbl';
copy customer from 'data/tpcc/tpcc_customer.tbl';
copy history from 'data/tpcc/tpcc_history.tbl';
copy neworder from 'data/tpcc/tpcc_neworder.tbl';
copy "order" from 'data/tpcc/tpcc_order.tbl';
copy orderline from 'data/tpcc/tpcc_orderline.tbl';
copy item from 'data/tpcc/tpcc_item.tbl';
copy stock from 'data/tpcc/tpcc_stock.tbl';


create table orderline2 (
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
copy orderline2 from 'data/tpcc/tpcc_orderline2.tbl';
