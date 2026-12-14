//! `nerva usecases`: the business cases of a project for a reader who is not reading code.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nerva-usecases-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir
}

fn usecases(dir: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).arg("usecases").arg(dir).args(extra).output().unwrap()
}

const TODOS: &[(&str, &str)] = &[
    ("usecase/todo.nrv", "type TodoId = integer\ntype Title = text\n\ncontract TodoStore {\n  fn add(title: Title) -> TodoId\n}\n"),
    ("usecase/add_todo.nrv", "import usecase.todo\n\nusecase AddTodo \"A person writes down something they need to do\" {\n  fn run(title: Title) -> TodoId needs TodoStore {\n    TodoStore.add(title)\n  }\n}\n"),
    ("usecase/plan_day.nrv", "import usecase.add_todo\nimport usecase.todo\n\nusecase PlanDay \"At the start of the day a person adds the first thing to do\" {\n  fn run(first: Title) -> TodoId needs TodoStore {\n    AddTodo.run(first)\n  }\n}\n"),
    ("infra/memory_todos.nrv", "import usecase.todo\n\ninfra MemoryTodos satisfies TodoStore {\n  fn add(title: Title) -> TodoId { TodoId(length(raw(title))) }\n}\n"),
    ("host/cli.nrv", "import usecase.plan_day\nimport usecase.todo\n\nhost Cli \"Plans the day from the command line\" {\n  fn run() needs Console, TodoStore { print(to_text(raw(PlanDay.run(Title(\"buy milk\"))))) }\n}\n"),
    ("composition/app.nrv", "import infra.memory_todos\nimport usecase.todo\nimport host.cli\n\ncomposition Todos {\n  bind TodoStore to MemoryTodos\n  start Cli\n}\n"),
    ("tests/usecase/add_todo.nrvt", "import usecase.add_todo\nimport usecase.todo\nimport infra.memory_todos\n\ntest for AddTodo {\n  test \"A written down todo gets an id\" {\n    bind TodoStore to MemoryTodos\n    assert AddTodo.run(Title(\"buy milk\")) == TodoId(8)\n  }\n}\n"),
];

#[test]
fn json_lists_each_usecase_with_what_a_reader_needs() {
    let dir = project("json", TODOS);
    let out = usecases(&dir, &["--format=json"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let list = v["result"]["usecases"].as_array().unwrap();
    let names: Vec<&str> = list.iter().map(|u| u["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["AddTodo", "PlanDay"]);
    let add = &list[0];
    assert_eq!(add["description"], "A person writes down something they need to do");
    assert_eq!(add["gives"], "TodoId");
    assert_eq!(add["takes"][0]["type"], "Title");
    assert_eq!(add["needs"][0], "TodoStore");
    assert_eq!(add["tests"][0], "A written down todo gets an id");
    assert_eq!(add["used_by"][0]["name"], "PlanDay");
    assert_eq!(add["used_by"][0]["kind"], "usecase");
    let plan = &list[1];
    assert_eq!(plan["calls"][0], "AddTodo");
    assert_eq!(plan["used_by"][0]["kind"], "host");
    assert_eq!(plan["tests"].as_array().unwrap().len(), 0);
}

#[test]
fn text_and_markdown_read_as_a_catalog() {
    let dir = project("text", TODOS);
    let text = String::from_utf8_lossy(&usecases(&dir, &[]).stdout).into_owned();
    for want in ["AddTodo  (usecase/add_todo.nrv)", "A person writes down something they need to do", "takes   title: Title", "calls   AddTodo", "used by Cli (host)", "tests   (1)"] {
        assert!(text.contains(want), "missing `{want}` in\n{text}");
    }
    let md = String::from_utf8_lossy(&usecases(&dir, &["--format=markdown"]).stdout).into_owned();
    for want in ["# Use cases", "## PlanDay", "- **Calls:** AddTodo", "- **Tests (1):**", "  - A written down todo gets an id"] {
        assert!(md.contains(want), "missing `{want}` in\n{md}");
    }
}

#[test]
fn a_project_without_usecases_says_so() {
    let dir = project("none", &[("main.nrv", "class Main {\n  fn one() -> integer { 1 }\n}\n")]);
    assert_eq!(String::from_utf8_lossy(&usecases(&dir, &[]).stdout), "no usecases\n");
}

#[test]
fn a_project_with_errors_exits_1() {
    let dir = project("broken", &[("main.nrv", "class Main {\n  fn one() -> integer { \"x\" }\n}\n")]);
    assert_eq!(usecases(&dir, &[]).status.code(), Some(1));
}
