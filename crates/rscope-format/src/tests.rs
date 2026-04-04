#[cfg(test)]
mod tests {
    use crate::formatter::FormatConfig;
    use crate::text::TextFormatter;
    use crate::types::{BlastRadiusResult, Direction, DisplayNode};
    use crate::OutputFormatter;

    fn sample_blast_radius() -> BlastRadiusResult {
        BlastRadiusResult {
            function_name: "process_data".to_string(),
            file_path: Some("src/engine.rs".to_string()),
            depth: 2,
            direction: Direction::Both,
            signature: Some("pub fn process_data(input: &[u8]) -> Result<Output>".to_string()),
            callers: vec![DisplayNode {
                name: "handle_request".to_string(),
                file: "src/server.rs".to_string(),
                line: 42,
                signature: None,
                resolved: true,
                children: vec![DisplayNode {
                    name: "main".to_string(),
                    file: "src/main.rs".to_string(),
                    line: 10,
                    signature: None,
                    resolved: true,
                    children: vec![],
                }],
            }],
            callees: vec![
                DisplayNode {
                    name: "validate_input".to_string(),
                    file: "src/validate.rs".to_string(),
                    line: 15,
                    signature: None,
                    resolved: true,
                    children: vec![],
                },
                DisplayNode {
                    name: "transform".to_string(),
                    file: "src/transform.rs".to_string(),
                    line: 88,
                    signature: None,
                    resolved: false,
                    children: vec![],
                },
            ],
            touched_types: vec!["Output".to_string(), "Input".to_string()],
            files_touched: 4,
        }
    }

    #[test]
    fn text_formatter_blast_radius_header() {
        let formatter = TextFormatter;
        let result = sample_blast_radius();
        let config = FormatConfig {
            token_budget: None,
            ..Default::default()
        };
        let output = formatter.format_blast_radius(&result, &config);

        assert!(output.starts_with("# blast-radius: process_data\n"));
        assert!(output.contains("depth: 2"));
        assert!(output.contains("direction: both"));
        assert!(output.contains("files-touched: 4"));
    }

    #[test]
    fn text_formatter_blast_radius_sections() {
        let formatter = TextFormatter;
        let result = sample_blast_radius();
        let config = FormatConfig {
            token_budget: None,
            ..Default::default()
        };
        let output = formatter.format_blast_radius(&result, &config);

        assert!(output.contains("## CALLERS"));
        assert!(output.contains("## CALLEES"));
        assert!(output.contains("## SIGNATURE"));
        assert!(output.contains("## TOUCHED TYPES"));
        assert!(output.contains("handle_request [src/server.rs:42]"));
        assert!(output.contains("validate_input [src/validate.rs:15]"));
        assert!(output.contains("transform [src/transform.rs:88]"));
        assert!(output.contains("[unresolved]"));
    }

    #[test]
    fn text_formatter_blast_radius_tree_characters() {
        let formatter = TextFormatter;
        let result = sample_blast_radius();
        let config = FormatConfig {
            token_budget: None,
            ..Default::default()
        };
        let output = formatter.format_blast_radius(&result, &config);

        // Should use tree drawing characters
        assert!(output.contains('\u{2514}') || output.contains('\u{251c}'));
    }

    #[test]
    fn json_formatter_roundtrip() {
        let result = sample_blast_radius();
        let formatter = crate::JsonFormatter;
        let config = FormatConfig::default();
        let json_output = formatter.format_blast_radius(&result, &config);

        // Should be valid JSON
        let parsed: serde_json::Value = serde_json::from_str(&json_output)
            .expect("JSON formatter should produce valid JSON");
        assert_eq!(parsed["function_name"], "process_data");
        assert_eq!(parsed["files_touched"], 4);
    }
}
