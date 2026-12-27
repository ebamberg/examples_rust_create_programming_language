#![allow(clippy::upper_case_acronyms, clippy::result_large_err)]

use pest::{self, Parser};

#[derive(pest_derive::Parser)]
#[grammar = "parser/grammar.pest"]
struct MyLanguageParser;

pub fn parse_source(
    source: &str,
) -> Result<pest::iterators::Pairs<'_, Rule>, pest::error::Error<Rule>> {
    MyLanguageParser::parse(Rule::Program, source)
}

#[allow(dead_code)]
pub fn print_parsed_source(source: &str) {
    match parse_source(source) {
        Ok(pairs) => {
            for pair in pairs {
                println!("Parsed: {:?}", pair);
            }
        }
        Err(e) => {
            eprintln!("Error parsing source: {}", e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_source, Rule};

    fn collect_pairs(pair: pest::iterators::Pair<'_, Rule>, output: &mut Vec<(Rule, String)>) {
        if pair.as_rule() != Rule::EOI {
            output.push((pair.as_rule(), pair.as_str().to_owned()));
        }
        for inner in pair.into_inner() {
            collect_pairs(inner, output);
        }
    }

    fn assert_parse_tree(source: &str, expected: &[(Rule, &str)]) {
        let mut actual = Vec::new();
        for pair in parse_source(source).expect("source should parse") {
            collect_pairs(pair, &mut actual);
        }

        let expected: Vec<_> = expected
            .iter()
            .map(|(rule, text)| (*rule, (*text).to_owned()))
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn parses_single_integer() {
        assert_parse_tree(
            "1",
            &[
                (Rule::Expr, "1"),
                (Rule::Comparison, "1"),
                (Rule::Additive, "1"),
                (Rule::Multiplicative, "1"),
                (Rule::UnaryExpr, "1"),
                (Rule::Primary, "1"),
                (Rule::Int, "1"),
            ],
        );
    }

    #[test]
    fn parses_chained_function_calls() {
        assert!(parse_source("getFunction()()").is_ok());
        assert!(parse_source("let result = getFunction()(1) + 2").is_ok());
    }

    #[test]
    fn parses_semicolon_separated_expressions() {
        let expressions: Vec<_> = parse_source("1+2;\n3*4")
            .expect("semicolon-separated expressions should parse")
            .filter(|pair| pair.as_rule() == Rule::Expr)
            .map(|pair| pair.as_str().to_owned())
            .collect();

        assert_eq!(expressions, ["1+2", "3*4"]);
    }

    #[test]
    fn parses_expressions_with_empty_lines_between_them() {
        let expressions: Vec<_> = parse_source("1+2;\n\n\n3*4")
            .expect("empty lines between expressions should be accepted")
            .filter(|pair| pair.as_rule() == Rule::Expr)
            .map(|pair| pair.as_str().to_owned())
            .collect();

        assert_eq!(expressions, ["1+2", "3*4"]);
    }

    #[test]
    fn parses_trailing_whitespace_and_blank_lines() {
        assert!(parse_source("1;\n\n   \t\n\n").is_ok());
    }

    #[test]
    fn parses_positive_unary_integer() {
        assert_parse_tree(
            "+1",
            &[
                (Rule::Expr, "+1"),
                (Rule::Comparison, "+1"),
                (Rule::Additive, "+1"),
                (Rule::Multiplicative, "+1"),
                (Rule::UnaryExpr, "+1"),
                (Rule::Prefix, "+"),
                (Rule::Primary, "1"),
                (Rule::Int, "1"),
            ],
        );
    }

    #[test]
    fn parses_subtraction() {
        assert_parse_tree(
            "2-1",
            &[
                (Rule::Expr, "2-1"),
                (Rule::Comparison, "2-1"),
                (Rule::Additive, "2-1"),
                (Rule::Multiplicative, "2"),
                (Rule::UnaryExpr, "2"),
                (Rule::Primary, "2"),
                (Rule::Int, "2"),
                (Rule::AddOperator, "-"),
                (Rule::Multiplicative, "1"),
                (Rule::UnaryExpr, "1"),
                (Rule::Primary, "1"),
                (Rule::Int, "1"),
            ],
        );
    }

    #[test]
    fn parses_unary_minus_followed_by_addition() {
        assert_parse_tree(
            "-1+2",
            &[
                (Rule::Expr, "-1+2"),
                (Rule::Comparison, "-1+2"),
                (Rule::Additive, "-1+2"),
                (Rule::Multiplicative, "-1"),
                (Rule::UnaryExpr, "-1"),
                (Rule::Prefix, "-"),
                (Rule::Primary, "1"),
                (Rule::Int, "1"),
                (Rule::AddOperator, "+"),
                (Rule::Multiplicative, "2"),
                (Rule::UnaryExpr, "2"),
                (Rule::Primary, "2"),
                (Rule::Int, "2"),
            ],
        );
    }

    #[test]
    fn parses_chain_of_addition_and_subtraction() {
        assert_parse_tree(
            "-1+2+4-7",
            &[
                (Rule::Expr, "-1+2+4-7"),
                (Rule::Comparison, "-1+2+4-7"),
                (Rule::Additive, "-1+2+4-7"),
                (Rule::Multiplicative, "-1"),
                (Rule::UnaryExpr, "-1"),
                (Rule::Prefix, "-"),
                (Rule::Primary, "1"),
                (Rule::Int, "1"),
                (Rule::AddOperator, "+"),
                (Rule::Multiplicative, "2"),
                (Rule::UnaryExpr, "2"),
                (Rule::Primary, "2"),
                (Rule::Int, "2"),
                (Rule::AddOperator, "+"),
                (Rule::Multiplicative, "4"),
                (Rule::UnaryExpr, "4"),
                (Rule::Primary, "4"),
                (Rule::Int, "4"),
                (Rule::AddOperator, "-"),
                (Rule::Multiplicative, "7"),
                (Rule::UnaryExpr, "7"),
                (Rule::Primary, "7"),
                (Rule::Int, "7"),
            ],
        );
    }
}
