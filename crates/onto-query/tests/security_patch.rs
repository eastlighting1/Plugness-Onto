use oxrdf::Literal;
use sparesults::{QueryResultsFormat, QueryResultsParser, ReaderQueryResultsParserOutput};
fn parse_literal(content: &str) -> Result<oxrdf::Term, Box<dyn std::error::Error>> {
    let xml = format!(
        r#"<sparql xmlns="http://www.w3.org/2005/sparql-results#"><head><variable name="v"/></head><results><result><binding name="v"><literal xml:lang="en">{content}</literal></binding></result></results></sparql>"#
    );
    let ReaderQueryResultsParserOutput::Solutions(mut rows) =
        QueryResultsParser::from_format(QueryResultsFormat::Xml).for_reader(xml.as_bytes())?
    else {
        panic!("solutions")
    };
    let row = rows.next().unwrap()?;
    Ok(row.get("v").unwrap().clone())
}
#[test]
fn patched_xml_preserves_split_entities_and_language() {
    for (source, expected) in [
        ("a&amp;b&lt;c&gt;d&quot;e&apos;f", "a&b<c>d\"e'f"),
        ("x&#65;&#x1F600;y", "xA😀y"),
        ("", ""),
        (" a &amp; b ", " a & b "),
    ] {
        assert_eq!(
            parse_literal(source).unwrap(),
            Literal::new_language_tagged_literal(expected, "en")
                .unwrap()
                .into()
        );
    }
    assert!(parse_literal("a&unknown;b").is_err());
}
#[test]
fn patched_xml_boolean_and_attribute_validation() {
    for (value, expected) in [("true", true), ("false", false), ("tr&#117;e", true)] {
        let xml = format!("<sparql><head/><boolean>{value}</boolean></sparql>");
        let ReaderQueryResultsParserOutput::Boolean(actual) =
            QueryResultsParser::from_format(QueryResultsFormat::Xml)
                .for_reader(xml.as_bytes())
                .unwrap()
        else {
            panic!("boolean")
        };
        assert_eq!(actual, expected);
    }
    let xml = br#"<sparql><head><variable name="not a valid variable"/></head><results/></sparql>"#;
    assert!(
        QueryResultsParser::from_format(QueryResultsFormat::Xml)
            .for_reader(xml.as_slice())
            .is_err()
    );
}
