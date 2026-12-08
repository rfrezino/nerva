# mysql

MySQL access over `libmysqlclient` through FFI. Needs the C library on the machine that runs the program.

Use it from a project's `nerva.toml`:

```toml
[packages]
mysql = "../../packages/mysql"
```

`MysqlRows.select` and `MysqlRows.next` give typed access to result rows; `FixedMysqlClient` is an in-memory fake for tests.
