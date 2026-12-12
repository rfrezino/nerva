# mysql

MySQL access over `libmysqlclient` through FFI. Needs the C library on the machine that runs the program.

Use it from a project's `nerva.toml`:

```toml
[packages]
mysql = "../../packages/mysql"
```

`MysqlRows` is a contract (`select`, `next`) for typed access to result rows; `ClientMysqlRows` implements it, so consumers `bind MysqlRows to ClientMysqlRows`. `FixedMysqlClient` is an in-memory fake for tests.
