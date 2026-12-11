//! RFC-035 phase 2: a class with fields runs the same under `nerva run` and in a built binary.
use std::process::Command;

fn nerva(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nerva")).args(args).output().unwrap()
}

const ACCOUNT: &str = r#"class Account {
  readonly field owner: text
  private field cents: integer
  field fee: integer = 2

  fn blank(i: integer) -> Account { Account("none", i) }

  fn create(owner: text, cents: integer) -> Result<Account, text> {
    if cents < 0 {
      Err("negative balance")
    } else {
      Ok(Account(owner, cents))
    }
  }

  fn deposit(self, n: integer) -> integer {
    self.cents = self.cents + n - self.fee
    self.cents
  }

  fn total(accounts: List<Account>) -> integer {
    fold(map(accounts, Account.balance), 0, Account.plus)
  }

  fn balance(self) -> integer { self.cents }

  fn plus(acc: integer, n: integer) -> integer { acc + n }
}
"#;

const MAIN: &str = r#"import account

type Wallet { primary: Account, spare: Account }

class Main {
  fn main() -> Result<unit, text> needs Console {
    let a = Account.create("ada", 10)?
    let alias = a
    let b = Account.create("bob", 5)?
    alias.deposit(10)
    b.fee = 0
    b.deposit(1)
    let w = Wallet(a, b)
    print(to_text(w.primary.balance()))
    print(to_text(Account.total(append(append(map(range(2), Account.blank), a), b))))
    print(a.owner)
    match Account.create("eve", -1) {
      Ok(x) => print("created"),
      Err(e) => print(e),
    }
    Ok(())
  }
}
"#;

#[test]
fn fields_behave_the_same_interpreted_and_built() {
    let d = std::env::temp_dir().join(format!("nerva-fields-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("account.nrv"), ACCOUNT).unwrap();
    std::fs::write(d.join("main.nrv"), MAIN).unwrap();
    let p = d.to_str().unwrap();
    let check = nerva(&["check", p]);
    assert!(check.status.success(), "{}{}", String::from_utf8_lossy(&check.stdout), String::from_utf8_lossy(&check.stderr));
    let run = nerva(&["run", p]);
    let out = d.join("app");
    assert!(nerva(&["build", p, &format!("--out={}", out.display())]).status.success());
    let built = Command::new(&out).output().unwrap();
    let text = String::from_utf8_lossy(&run.stdout).to_string();
    assert_eq!(text, "18\n25\nada\nnegative balance\n", "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(run.stdout, built.stdout);
}

#[test]
fn rename_covers_fields_reads_assignments_and_methods() {
    let d = std::env::temp_dir().join(format!("nerva-fields-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("account.nrv"), ACCOUNT).unwrap();
    std::fs::write(d.join("main.nrv"), MAIN).unwrap();
    let p = d.to_str().unwrap();
    assert!(nerva(&["check", p]).status.success());
    let before = (std::fs::read_to_string(d.join("account.nrv")).unwrap(), std::fs::read_to_string(d.join("main.nrv")).unwrap());
    for (sym, new, back_sym, old) in [("Account.fee", "levy", "Account.levy", "fee"), ("Account.deposit", "pay", "Account.pay", "deposit"), ("Account.cents", "pennies", "Account.pennies", "cents"), ("Account", "Acct", "Acct", "Account")] {
        let r = nerva(&["rename", p, sym, new]);
        assert!(r.status.success(), "{sym}: {}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr));
        let run = nerva(&["run", p]);
        assert_eq!(String::from_utf8_lossy(&run.stdout), "18\n25\nada\nnegative balance\n", "after renaming {sym}: {}", String::from_utf8_lossy(&run.stderr));
        let r = nerva(&["rename", p, back_sym, old]);
        assert!(r.status.success(), "{back_sym}: {}", String::from_utf8_lossy(&r.stdout));
    }
    let after = (std::fs::read_to_string(d.join("account.nrv")).unwrap(), std::fs::read_to_string(d.join("main.nrv")).unwrap());
    assert_eq!(before, after, "renaming and renaming back is byte-identical from canonical files");
}
