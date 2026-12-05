// Copyright Amazon.com, Inc. or its affiliates. All Rights Reserved.
// SPDX-License-Identifier: Apache-2.0

use super::{json_v1::ReportV1, ReportResult};
use crate::Result;
use duvet_core::path::Path;
use std::{
    fs::File,
    io::{self, BufWriter, Write},
};

#[rustfmt::skip] // it gets really confused with macros that generate macros
macro_rules! writer {
    ($writer:ident) => {
        #[allow(unused_macros)]
        macro_rules! w {
            ($arg: expr) => {
                write!($writer, "{}", $arg)?
            };
        }
    };
}

pub fn report(report: &ReportResult, file: &Path) -> Result {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut file = BufWriter::new(File::create(file)?);

    report_writer(report, &mut file)
}

pub fn report_writer<Output: Write>(report: &ReportResult, output: &mut Output) -> Result {
    report_shell_writer(output, |mut output| {
        super::json::report_writer(report, &mut output)
    })
}

pub fn report_v1(report: &ReportV1, file: &Path) -> Result {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut file = BufWriter::new(File::create(file)?);

    report_v1_writer(report, &mut file)
}

pub fn report_v1_writer<Output: Write>(report: &ReportV1, output: &mut Output) -> Result {
    report_shell_writer(output, |output| {
        serde_json::to_writer(output, report)
            .map_err(|e| duvet_core::error!("failed to serialize v1 report: {}", e))
    })
}

fn report_shell_writer<Output, WriteJson>(output: &mut Output, write_json: WriteJson) -> Result
where
    Output: Write,
    WriteJson: FnOnce(&mut dyn Write) -> Result,
{
    writer!(output);

    w!("<!DOCTYPE html>\n");
    w!("<html>");
    w!("<head>");
    w!(r#"<meta charset="utf-8">"#);
    w!("<title>");
    w!("Compliance Coverage Report");
    w!("</title>");

    w!(r#"<script type="application/json" id=result>"#);
    write_json(&mut ScriptSafeWriter(output))?;
    w!("</script>");
    w!("</head>");
    w!("<body>");
    w!("<div id=root></div>");
    w!(r#"<script>"#);
    w!(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/www/public/script.js"
    )));
    w!(r#"</script>"#);
    w!("</body>");
    w!("</html>");
    Ok(())
}

struct ScriptSafeWriter<'a, Output>(&'a mut Output);

impl<Output: Write> Write for ScriptSafeWriter<'_, Output> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut start = 0;
        for (index, byte) in bytes.iter().enumerate() {
            if *byte == b'<' {
                self.0.write_all(&bytes[start..index])?;
                self.0.write_all(br"\u003c")?;
                start = index + 1;
            }
        }
        self.0.write_all(&bytes[start..])?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::report_v1_writer;
    use crate::report::json_v1::{AnnotationV1, ReportV1};

    #[test]
    fn report_v1_payload_escapes_script_closing_text_and_round_trips() {
        let report = ReportV1 {
            annotations: vec![AnnotationV1 {
                source: "</script><script>alert('unsafe')</script>".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut html = Vec::new();

        report_v1_writer(&report, &mut html).unwrap();

        let html = String::from_utf8(html).unwrap();
        let payload = html
            .split_once(r#"<script type="application/json" id=result>"#)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert!(!payload.contains('<'));
        assert!(payload.contains(r"\u003c/script>"));

        let round_tripped: ReportV1 = serde_json::from_str(payload).unwrap();
        assert_eq!(round_tripped, report);
    }
}
