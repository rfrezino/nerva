use nerva_parser::Item;

fn fills(src: &str) -> Option<String> {
    let (toks, _) = nerva_lexer::lex("t.nrv", src);
    let it = nerva_parser::parse("t.nrv", toks).map_err(|e| format!("{e:?}")).unwrap();
    let Item::Class(c) = &it[0] else { panic!("class") };
    c.fills.clone()
}

#[test]
fn a_slot_id_is_the_blueprint_name_and_the_slot() {
    assert_eq!(fills("class C fills pg.order_repo {\n}\n").as_deref(), Some("pg.order_repo"));
    assert_eq!(fills("class C {\n}\n"), None);
}
