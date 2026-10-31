use std::{cmp::max, io::Write, iter::zip};

use crossterm::style::Stylize;

pub struct Output<'a> {
    f: &'a mut dyn Write,
}

impl<'a> Output<'a> {
    pub fn new(f: &'a mut dyn Write) -> Self {
        Self { f }
    }

    pub fn write(&mut self, s: &str) -> std::io::Result<()> {
        write!(self.f, "{s}")
    }

    pub fn writeln(&mut self, s: &str) -> std::io::Result<()> {
        writeln!(self.f, "{s}")
    }
}

impl Write for Output<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.f.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.f.flush()
    }
}

/// Pretty Table to print query results
pub struct PrettyTable;

impl PrettyTable {
    /// Print string values
    pub fn print(
        headers: &Vec<&str>,
        columns: &Vec<Vec<&str>>,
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

    /// Print a table's column and types
    pub fn print_table(
        headers: &Vec<&str>,
        columns: &Vec<Vec<String>>,
        keys: &Vec<String>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufWriter;

    #[test]
    fn test_buffer() {
        let mut buf = BufWriter::new(Vec::new());
        let mut out = Output::new(&mut buf);

        // test macro usage
        write!(out, "hello").unwrap();

        // test write functions
        Output::write(&mut out, " world").unwrap();
        Output::writeln(&mut out, "!").unwrap();

        let bytes = buf.into_inner().unwrap();
        let string = String::from_utf8(bytes).unwrap();
        assert_eq!(string, "hello world!\n");
    }
}
