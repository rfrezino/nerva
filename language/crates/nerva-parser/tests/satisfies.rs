use nerva_parser::{lower, parse, Item, Program, SourceFile};

fn items(src: &str) -> Result<Vec<Item>, String> {
    let (toks, _) = nerva_lexer::lex("t.nrv", src);
    parse("t.nrv", toks).map_err(|e| format!("{e:?}"))
}

#[test]
fn a_class_names_one_or_more_contracts_in_order() {
    let it = items("class C satisfies A, B, D {\n  fn a() -> integer { 1 }\n}\n").unwrap();
    let Item::Class(c) = &it[0] else { panic!("class") };
    assert_eq!(c.satisfies.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["A", "B", "D"]);
    let program = lower(&Program { files: vec![SourceFile { name: "t.nrv".into(), items: it, external: false }] });
    let imp = program.files[0].items.iter().find_map(|i| if let Item::Implementation(d) = i { Some(d) } else { None }).unwrap();
    assert_eq!(imp.contracts.len(), 3);
}

#[test]
fn a_trailing_comma_or_a_missing_name_is_a_parse_error() {
    assert!(items("class C satisfies A, {\n}\n").is_err());
    assert!(items("class C satisfies , A {\n}\n").is_err());
    assert!(items("class C satisfies A B {\n}\n").is_err());
}

#[test]
fn a_plain_class_has_no_contracts() {
    let it = items("class C {\n  fn a() -> integer { 1 }\n}\n").unwrap();
    let Item::Class(c) = &it[0] else { panic!("class") };
    assert!(c.satisfies.is_empty());
}
