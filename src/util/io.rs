use std::{cmp::max, error::Error, io::Write, iter::zip};

use crossterm::style::Stylize;


pub trait SendWriter: std::io::Write + Send + Clone {}

/// Pretty Table to print query results
pub struct PrettyTable;

impl PrettyTable {
    pub fn print_rows(rows: &[Vec<String>], out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        let widths: Vec<usize> = (0..rows.first().map(|row| row.len()).unwrap_or(0))
            .map(|i| {
                rows.iter()
                    .map(|row| row.get(i).unwrap().len())
                    .max()
                    .unwrap_or(0)
            })
            .collect();

        for (header, width) in zip(&rows[0], &widths) {
            let header = format!("{: <width$}", header, width = width);
            out.write_fmt(format_args!("│ {} ", header.blue()))?;
        }
        out.write_all("│\n".as_bytes())?;
        for width in &widths {
            out.write_fmt(format_args!("├─{:─<width$}─", "", width = width))?;
        }
        out.write_all("┤\n".as_bytes())?;

        for row in rows.iter().skip(1) {
            for (v, width) in zip(row, &widths) {
                out.write_fmt(format_args!("│ {: <width$} ", v, width = width))?;
            }
            out.write_all("│\n".as_bytes())?;
        }
        out.write_all("\n".as_bytes())?;

        Ok(())
    }

    /// Print string values
    pub fn print(
        headers: &[&str],
        columns: &[Vec<&str>],
        out: &mut dyn Write,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let widths: Vec<_> = zip(headers, columns)
            .map(|(header, column)| {
                max(
                    column.iter().map(|s| s.len()).max().unwrap_or(0),
                    header.len(),
                )
            })
            .collect();
        for (header, width) in zip(headers, &widths) {
            let header = format!("{: <width$}", header, width = width);
            out.write_fmt(format_args!("| {} ", header.blue()))?;
        }
        out.write_all("|\n".as_bytes())?;
        for width in &widths {
            out.write_fmt(format_args!("|-{:-<width$}-", "", width = width))?;
        }
        out.write_all("|\n".as_bytes())?;
        for i in 0..columns[0].len() {
            for (column, width) in zip(columns, &widths) {
                out.write_fmt(format_args!("| {: <width$} ", column[i], width = width))?;
            }
            out.write_all("|\n".as_bytes())?;
        }
        out.write_all("\n".as_bytes())?;
        Ok(())
    }

    #[allow(clippy::needless_range_loop)]
    /// Print a table's column and types
    pub fn print_table(
        headers: &[&str],
        columns: &[Vec<String>],
        keys: &[String],
        out: &mut dyn Write,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let widths: Vec<_> = zip(headers, columns)
            .map(|(header, column)| {
                max(
                    column.iter().map(|s| s.len()).max().unwrap_or(0),
                    header.len(),
                )
            })
            .collect();
        for (header, width) in zip(headers, &widths) {
            let header = format!("{: <width$}", header, width = width);
            out.write_fmt(format_args!("| {} ", header.blue()))?;
        }
        out.write_all("|\n".as_bytes())?;
        for width in &widths {
            out.write_fmt(format_args!("|-{:-<width$}-", "", width = width))?;
        }
        out.write_all("|\n".as_bytes())?;
        for i in 0..columns[0].len() {
            // Write Column name
            let column_name = format!("{: <width$}", columns[0][i], width = widths[0]);
            if keys.contains(&columns[0][i]) {
                // Column is a key
                // Little hack to underline only the column_name
                if let Some((a, b)) = column_name.split_once(' ') {
                    out.write_fmt(format_args!("| {} {} ", a.underlined(), b))?;
                } else {
                    out.write_fmt(format_args!("| {} ", column_name.underlined()))?;
                }
            } else {
                // Normal Column
                out.write_fmt(format_args!("| {} ", column_name))?;
            }
            // Write Column Type
            let column_type = format!("{: <width$}", columns[1][i], width = widths[1]);
            out.write_fmt(format_args!("| {} ", column_type.dark_grey()))?;

            out.write_all("|\n".as_bytes())?;
        }
        out.write_all("\n".as_bytes())?;
        Ok(())
    }
}
