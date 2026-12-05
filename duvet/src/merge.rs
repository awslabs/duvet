// Copyright Amazon.com, Inc. or its affiliates. All Rights Reserved.
// SPDX-License-Identifier: Apache-2.0

//! `duvet merge` subcommand: combine v2 JSON reports and emit requested outputs.
//!
//! Each input must be a v2 JSON report produced by `duvet report --json-v2`
//! (or by a previous merge). The merge is purely deterministic — entity IDs
//! are content hashes, so the same input pair produces the same output
//! regardless of input order.

use crate::{
    report::{html, json_v2, json_v2_merge, json_v2_to_v1},
    Result,
};
use clap::Parser;
use duvet_core::path::Path;

#[derive(Debug, Parser)]
#[command(group(
    clap::ArgGroup::new("output")
        .required(true)
        .multiple(true)
        .args(["json_v2", "html"])
))]
pub struct Merge {
    /// One or more v2 JSON reports to merge. Repeat the flag per input.
    #[clap(long, required = true)]
    input: Vec<Path>,

    /// Output path for the merged v2 JSON report.
    #[clap(long)]
    json_v2: Option<Path>,

    /// Output path for the merged HTML report.
    #[clap(long)]
    html: Option<Path>,

    /// Override the issue tracker link in the HTML report.
    #[clap(long, requires = "html")]
    issue_link: Option<String>,
}

impl Merge {
    fn validate(&self) -> Result {
        if let (Some(json_v2), Some(html)) = (&self.json_v2, &self.html) {
            if json_v2 == html {
                return Err(duvet_core::error!(
                    "--json-v2 and --html must use different output paths"
                ));
            }
        }

        Ok(())
    }

    pub async fn exec(&self) -> Result {
        self.validate()?;

        let mut reports = Vec::with_capacity(self.input.len());
        for path in &self.input {
            let report = json_v2::read_report_v2(path.as_ref())?;
            reports.push(report);
        }

        let merged = json_v2_merge::merge_reports(reports)?;

        if let Some(path) = &self.json_v2 {
            json_v2::write_report_v2(&merged, path.as_ref())?;
        }

        if let Some(path) = &self.html {
            let (report, warning) = json_v2_to_v1::convert(&merged, self.issue_link.as_deref())?;
            if let Some(warning) = warning {
                eprintln!("warning: {warning}");
            }
            html::report_v1(&report, path)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Merge;
    use clap::Parser;

    #[test]
    fn parses_each_output_combination() {
        let json_only =
            Merge::try_parse_from(["merge", "--input", "input.json", "--json-v2", "merged.json"])
                .unwrap();
        assert!(json_only.json_v2.is_some());
        assert!(json_only.html.is_none());

        let html_only =
            Merge::try_parse_from(["merge", "--input", "input.json", "--html", "merged.html"])
                .unwrap();
        assert!(html_only.json_v2.is_none());
        assert!(html_only.html.is_some());

        let combined = Merge::try_parse_from([
            "merge",
            "--input",
            "input.json",
            "--json-v2",
            "merged.json",
            "--html",
            "merged.html",
            "--issue-link",
            "https://example.com/issues",
        ])
        .unwrap();
        assert!(combined.json_v2.is_some());
        assert!(combined.html.is_some());
        assert_eq!(
            combined.issue_link.as_deref(),
            Some("https://example.com/issues")
        );
    }

    #[test]
    fn requires_at_least_one_output() {
        let result = Merge::try_parse_from(["merge", "--input", "input.json"]);
        assert!(result.is_err());
    }

    #[test]
    fn issue_link_requires_html() {
        let result = Merge::try_parse_from([
            "merge",
            "--input",
            "input.json",
            "--json-v2",
            "merged.json",
            "--issue-link",
            "https://example.com/issues",
        ]);
        assert!(result.is_err());
    }

    #[test]
    fn rejects_identical_output_paths() {
        let merge = Merge::try_parse_from([
            "merge",
            "--input",
            "input.json",
            "--json-v2",
            "merged.out",
            "--html",
            "merged.out",
        ])
        .unwrap();

        let error = merge.validate().unwrap_err();
        assert_eq!(
            error.to_string(),
            "--json-v2 and --html must use different output paths"
        );
    }

    #[test]
    fn rejects_removed_output_option() {
        let result =
            Merge::try_parse_from(["merge", "--input", "input.json", "--output", "merged.json"]);
        assert!(result.is_err());
    }
}
