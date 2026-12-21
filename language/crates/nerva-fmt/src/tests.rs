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
    assert_eq!(out, "class Calc satisfies Math {\n  // add\n\n  fn add(a: integer) -> integer { a }\n\n  test \"t\" {\n    assert Calc.add(1) == 1\n  }\n\n}\n");
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(src)), shape(&items(&out)));
}

#[test]
fn versioned_import_round_trips() {
    let src = "import usecase.rows from acme.mysql version \"0.2\" as mysql02\n";
    assert_eq!(fmt("import   usecase.rows  from acme.mysql version \"0.2\"  as mysql02"), src);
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
    let src = "class C {\n\n  private unsafe extern \"C\" fn g() -> integer needs X\n\n  // helper\n  private fn h() -> integer { 1 }\n\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn function_name_argument_is_idempotent() {
    let once = fmt("class A{fn f(s:text)->bool{true}\nfn g(xs:List<text>)->bool{any(xs,A.f)}}");
    assert!(once.contains("any(xs, self.f)"), "{once}");
    assert_eq!(fmt(&once), once);
}

const SCRAMBLED: &str = "class C {\n  private fn z() -> integer { 1 }\n\n  test \"t\" { assert true }\n\n  // about b\n  protected fn b() -> integer {\n    // inside\n    2\n  }  // after b\n\n  fn m() -> integer { 3 }\n\n  fn B() -> integer { 4 }\n\n  protected fn a() -> integer { 5 }\n  // last\n}\n";

#[test]
fn class_functions_are_ordered_and_comments_travel() {
    let out = fmt(SCRAMBLED);
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} missing in\n{out}"));
    assert!(at("fn B()") < at("fn m()") && at("fn m()") < at("protected fn a()"));
    assert!(at("protected fn a()") < at("protected fn b()") && at("protected fn b()") < at("private fn z()"));
    assert!(at("private fn z()") < at("test \"t\""));
    assert!(out.contains("  // about b\n  protected fn b() -> integer {\n    // inside\n    2\n  }  // after b\n"));
    assert!(out.ends_with("  // last\n\n}\n"), "{out}");
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(SCRAMBLED)), shape(&items(&out)));
}

#[test]
fn ordering_leaves_other_text_alone() {
    let src = "class C {\n\n  fn a() -> integer { 1 }\n\n}\n\n// next\nfn f() -> integer { 1 }\n";
    assert_eq!(fmt(src), src);
    assert_eq!(fmt("class C {\n  fn b_c() -> integer { 1 }\n\n  fn bC() -> integer { 1 }\n\n  fn b() -> integer { 1 }\n}\n"), "class C {\n\n  fn b() -> integer { 1 }\n\n  fn bC() -> integer { 1 }\n\n  fn b_c() -> integer { 1 }\n\n}\n");
}

#[test]
fn fields_come_first_in_declaration_order() {
    let src = "class C {\n  fn b(self) -> integer { self.y }\n\n  // the label\n  readonly field label: text\n\n  private field y: integer = 0\n  protected readonly field z: integer\n\n  fn a(self, k: integer) -> integer {\n    self.y = k\n    k\n  }\n}\n";
    let out = fmt(src);
    let want = "class C {\n  // the label\n\n  readonly field label: text\n  private field y: integer = 0\n  protected readonly field z: integer\n\n  fn a(self, k: integer) -> integer {\n    self.y = k\n    k\n  }\n\n  fn b(self) -> integer { self.y }\n\n}\n";
    assert_eq!(out, want);
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(src)), shape(&items(&out)));
}

#[test]
fn enum_fits_wraps_and_is_idempotent() {
    assert_eq!(fmt("type K=A|B|C"), "type K = A | B | C\n");
    assert_eq!(fmt("type K=\n | A\n | B"), "type K = A | B\n");
    let long = "type Kind = FirstVariantName | SecondVariantName | ThirdVariantName | FourthVariantName | FifthVariantName";
    let out = fmt(long);
    assert_eq!(out, "type Kind =\n  | FirstVariantName\n  | SecondVariantName\n  | ThirdVariantName\n  | FourthVariantName\n  | FifthVariantName\n");
    assert_eq!(fmt(&out), out);
    assert_eq!(shape(&items(long)), shape(&items(&out)));
}

#[test]
fn enum_keeps_a_comment_above() {
    assert_eq!(fmt("// kinds\ntype K=A|B"), "// kinds\ntype K = A | B\n");
}

#[test]
fn malformed_enums_stay_malformed() {
    assert_eq!(fmt("type K = A |"), "type K = A |\n");
    assert_eq!(fmt("type K = A(integer,text) | B"), "type K = A(integer, text) | B\n");
}

#[test]
fn a_payload_variant_prints_canonically() {
    assert_eq!(fmt("type K=A(integer)|B"), "type K = A(integer) | B\n");
}

#[test]
fn usecase_prints_canonically_with_run_first() {
    let out = fmt("usecase   Greet   \"Say hi\"{ private fn z()->unit{}\nfn b()->unit{}\nfn run()->unit{}\nfn a()->unit{} }");
    assert_eq!(out, "usecase Greet \"Say hi\" {\n\n  fn run() -> unit {}\n\n  fn a() -> unit {}\n\n  fn b() -> unit {}\n\n  private fn z() -> unit {}\n\n}\n");
    assert_eq!(fmt(&out), out);
}

#[test]
fn usecase_descriptions_print_canonically() {
    let one = "usecase U \"one line\" {\n\n  fn run() -> unit {}\n\n}\n";
    // by value, not by source form: a one-line `"""` description prints as a quoted string
    assert_eq!(fmt("usecase U \"\"\"one line\"\"\" {\n  fn run() -> unit {}\n}\n"), one);
    assert_eq!(fmt(one), one);
    let multi = "usecase U \"\"\"\n  Line one\n  Line two\n\"\"\" {\n\n  fn run() -> unit {}\n\n}\n";
    assert_eq!(fmt(multi), multi);
    // a value with a newline escape prints as the block
    let escaped = fmt("usecase U \"a\\nb\" {\n  fn run() -> unit {}\n}\n");
    assert_eq!(escaped, "usecase U \"\"\"\n  a\n  b\n\"\"\" {\n\n  fn run() -> unit {}\n\n}\n");
    // a block is re-indented one level under the declaration, keeping relative indentation
    let deep = "usecase U \"\"\"\n      deep\n        more\n      \"\"\" {\n  fn run() -> unit {}\n}\n";
    assert_eq!(fmt(deep), "usecase U \"\"\"\n  deep\n    more\n\"\"\" {\n\n  fn run() -> unit {}\n\n}\n");
    for src in [one, multi, escaped.as_str()] {
        assert_eq!(fmt(&fmt(src)), fmt(src), "idempotent: {src}");
    }
}

#[test]
fn usecase_comments_around_the_declaration_stay() {
    let src = "// above\nusecase U \"d\" {\n\n  fn run() -> unit {}\n\n}\n\n// below\nfn f() -> unit {}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn usecase_shape_sees_kind_and_description_not_member_order() {
    let a = "usecase U \"d\" { fn run() -> unit {}\nfn a() -> unit {} }";
    let b = "usecase U \"d\" { fn a() -> unit {}\nfn run() -> unit {} }";
    assert_eq!(shape(&items(a)), shape(&items(b)));
    assert_ne!(shape(&items(a)), shape(&items("usecase U \"e\" { fn run() -> unit {}\nfn a() -> unit {} }")));
    assert_ne!(shape(&items(a)), shape(&items("class U { fn run() -> unit {}\nfn a() -> unit {} }")));
}

#[test]
fn infra_prints_canonically_with_and_without_a_description() {
    let out = fmt("infra   Db  satisfies   Store{ private fn z()->unit{}\nfn get()->unit{} }");
    assert_eq!(out, "infra Db satisfies Store {\n\n  fn get() -> unit {}\n\n  private fn z() -> unit {}\n\n}\n");
    assert_eq!(fmt(&out), out);
    let d = fmt("infra Db \"Postgres store\" satisfies Store { fn get()->unit{} }");
    assert_eq!(d, "infra Db \"Postgres store\" satisfies Store {\n\n  fn get() -> unit {}\n\n}\n");
    assert_eq!(fmt(&d), d);
}

#[test]
fn host_prints_canonically_and_start_keeps_its_form() {
    let out = fmt("host   Http \"d\" { private fn z()->unit{}\nfn run()->unit{} }");
    assert_eq!(out, "host Http \"d\" {\n\n  fn run() -> unit {}\n\n  private fn z() -> unit {}\n\n}\n");
    assert_eq!(fmt(&out), out);
    let app = fmt("composition   App { start Http }");
    assert_eq!(app, "composition App {\n  start Http\n}\n");
    assert_eq!(fmt(&app), app);
}

#[test]
fn a_contract_operation_keeps_its_needs() {
    let src = "contract Reader {\n  fn read(path: text) -> text needs Filesystem\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn a_class_level_needs_prints_back() {
    let src = "usecase Copy \"Copies\" needs Reader, Writer {\n\n  fn run() -> integer { 1 }\n\n}\n";
    assert_eq!(fmt(src), src);
}

#[test]
fn list_literals_are_canonical() {
    assert_eq!(fmt("fn f()->List<integer>{[ ]}"), "fn f() -> List<integer> { [] }\n");
    assert_eq!(fmt("fn f()->List<integer>{[1,2 ,3,]}"), "fn f() -> List<integer> { [1, 2, 3] }\n");
    let once = fmt("fn f()->integer{count([1+2,g([3])])}");
    assert_eq!(once, "fn f() -> integer { count([1 + 2, g([3])]) }\n");
    assert_eq!(fmt(&once), once);
}

#[test]
fn a_call_that_does_not_fit_breaks_one_argument_per_line() {
    let long = "x".repeat(60);
    let src = format!("class A {{\n  fn f() -> integer {{\n    g(first: \"{long}\", second: \"{long}\")\n  }}\n}}\n");
    let out = fmt(&src);
    assert!(out.lines().all(|l| l.len() <= 100), "{out}");
    assert!(out.contains("    g(\n      first: \""), "{out}");
    assert_eq!(fmt(&out), out);
}

#[test]
fn a_bare_argument_name_is_written_out() {
    let out = fmt("class A {\n  fn f(x: integer, y: integer) -> integer {\n    g(x:, y: 2)\n  }\n}\n");
    assert!(out.contains("g(x: x, y: 2)"), "{out}");
}

#[test]
fn a_record_prints_one_field_per_line() {
    assert_eq!(fmt("type P { x: integer, y: integer }"), "type P {\n  x: integer,\n  y: integer,\n}\n");
}

#[test]
fn an_if_else_prints_on_several_lines() {
    let out = fmt("fn f(t: integer) -> text { if t > 0 { \"a\" } else { \"b\" } }");
    assert_eq!(out, "fn f(t: integer) -> text {\n  if t > 0 {\n    \"a\"\n  } else {\n    \"b\"\n  }\n}\n");
    assert_eq!(fmt(&out), out);
}

#[test]
fn a_comment_that_opens_a_class_sits_under_the_brace() {
    let out = fmt("usecase U \"d\" {\n  // why\n  fn run() -> unit {}\n}\n");
    assert_eq!(out, "usecase U \"d\" {\n  // why\n\n  fn run() -> unit {}\n\n}\n");
    assert_eq!(fmt(&out), out);
}
