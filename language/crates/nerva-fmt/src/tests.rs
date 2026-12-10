use crate::{format, shape};
use nerva_parser::*;

fn fmt(src: &str) -> String {
    format("t.nrv", src).unwrap()
}

fn items(src: &str) -> Vec<Item> {
    let (toks, _) = nerva_lexer::lex("t.nrv", src);
    nerva_parser::parse("t.nrv", toks).unwrap()
}

#[test]
fn canonical_layout() {
    let out = fmt("fn   add(a:integer,b:integer)->integer{a+b}\n\n\n// note\nfn f()->integer{\nlet x=-1\nx}");
    assert_eq!(out, "fn add(a: integer, b: integer) -> integer { a + b }\n\n// note\nfn f() -> integer {\n  let x = -1\n  x\n}\n");
}

#[test]
fn parentheses_survive_only_where_needed() {
    assert_eq!(fmt("fn f()->integer{(1+2)*3-(4)}"), "fn f() -> integer { (1 + 2) * 3 - 4 }\n");
    assert_eq!(fmt("fn f()->integer{1-(2-3)}"), "fn f() -> integer { 1 - (2 - 3) }\n");
    assert_eq!(fmt("fn f()->integer{(-x)?}"), "fn f() -> integer { (-x)? }\n");
}

#[test]
fn idempotent_and_shape_preserving() {
    let src = "type P{x:integer,y:integer}\nfn f(p:P)->integer{match Some(p.x){Some(v)=>v,None=>if p.y>1{2}else{3}}}\ntest \"t\"{bind Clock to FixedClock(1)\nassert f(P(0,2))==0}";
    let once = fmt(src);
    assert_eq!(fmt(&once), once);
    assert_eq!(shape(&items(src)), shape(&items(&once)));
}

#[test]
fn comments_are_kept() {
    let out = fmt("// top\nfn f()->integer{\n// inside\n1+1\n// last\n}\n");
    assert_eq!(out, "// top\nfn f() -> integer {\n  // inside\n  1 + 1\n  // last\n}\n");
}

#[test]
fn classes_with_tests_and_comments() {
    let src = "class   Calc satisfies Math{\n// add\nfn add(a:integer)->integer{a}\ntest \"t\"{assert Calc.add(1)==1}\n}";
    let out = fmt(src);
    assert_eq!(out, "class Calc satisfies Math {\n  // add\n  fn add(a: integer) -> integer { a }\n\n  test \"t\" {\n    assert Calc.add(1) == 1\n  }\n}\n");
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(src)), shape(&items(&out)));
}

#[test]
fn versioned_import_round_trips() {
    let src = "import application.rows from acme.mysql version \"0.2\" as mysql02\n";
    assert_eq!(fmt("import   application.rows  from acme.mysql version \"0.2\"  as mysql02"), src);
    assert_eq!(fmt(src), src);
}

#[test]
fn import_words_stay_identifiers_and_partial_forms_fail() {
    let parse = |s: &str| {
        let (toks, _) = nerva_lexer::lex("t.nrv", s);
        nerva_parser::parse("t.nrv", toks)
    };
    assert!(parse("fn f() -> integer {\n  let from = 1\n  let version = 2\n  let as = 3\n  from + version + as\n}").is_ok());
    for bad in [
        "import a.b from acme.x",
        "import a.b from acme.x version \"0.1\"",
        "import a.b version \"0.1\" as q",
        "import a.b as q",
        "import a.b from acme.x version 0.1 as q",
        "import a.b from acme.x version \"0.1\" as fn",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    let e = parse("import a.b from acme.x").unwrap_err();
    assert!(e.message.contains("needs `version` and `as`"), "{}", e.message);
}

#[test]
fn literal_patterns_round_trip() {
    let src = "fn f(n:integer,t:text)->integer{match n{0=>1,-2=>3,_=>match t{\"a\\tb \\\"q\\\"\"=>4,_=>5}}}";
    let once = fmt(src);
    assert!(once.contains("-2 => 3") && once.contains("\"a\\tb \\\"q\\\"\" => 4"), "{once}");
    assert_eq!(fmt(&once), once);
    assert_eq!(shape(&items(src)), shape(&items(&once)));
}

#[test]
fn a_contract_list_prints_back_unchanged() {
    let src = "class  Both  satisfies A,B from \"lib\"{\nfn a()->integer{1}\n}";
    let out = fmt(src);
    assert!(out.starts_with("class Both satisfies A, B from \"lib\" {\n"), "{out}");
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(src)), shape(&items(&out)));
}

#[test]
fn private_modifier_round_trips_with_comment() {
    let src = "class C {\n  // helper\n  private fn h() -> integer { 1 }\n\n  private unsafe extern \"C\" fn g() -> integer needs X\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn function_name_argument_is_idempotent() {
    let once = fmt("class A{fn f(s:text)->bool{true}\nfn g(xs:List<text>)->bool{any(xs,A.f)}}");
    assert!(once.contains("any(xs, A.f)"), "{once}");
    assert_eq!(fmt(&once), once);
}
