# coreutils in Nerva

A subset of the Rust [uutils coreutils](https://github.com/uutils/coreutils) rewritten as Nerva code, to prove the language is usable for real programs and to find what it lacks. Nothing was copied from the Rust sources: each utility was written against their documented behavior (GNU semantics) for the flag subset listed below. One project, one class per utility, one multicall entry point like uutils' `coreutils <utility> [args...]`.

## Run it

```
nerva run examples/coreutils -- echo hi              # interpreter: edit and rerun, no build step
nerva run examples/coreutils -- sort -nr numbers.txt
nerva build examples/coreutils --out=coreutils       # delivery: one self-contained executable
./coreutils echo hi
printf 'b\na\nb\n' | ./coreutils uniq -c
nerva test examples/coreutils
```

Everything after `--` goes to the program (`args()`); the first one names the utility. With no argument the available utilities are listed. The exit status is what `main` returns. Both modes behave the same: `language/crates/nerva-cli/tests/coreutils.rs` runs a table of cases through `nerva run` and through a built binary and compares stdout, stderr and exit code.

## Layout

| Path | What |
|---|---|
| `main.nrv` | `Main.main`: reads `args()`, picks the utility |
| `utils/registry.nrv` | which utilities exist and which dispatch group runs them |
| `utils/{simple,readers,filters,files}.nrv` | dispatch groups (one `match` arm per utility name) |
| `utils/<name>.nrv` | class `Name`: `run(args) -> integer` plus pure helpers that return text |
| `utils/{flags,lines,paths,inputs,fsx}.nrv` | shared: option parser, line splitting, path pieces, file-or-stdin reading, filesystem helpers |
| `tests/**` | mirrors the sources; pure helpers are asserted directly, `run` under `MemFs` and `FixedStdin` doubles |

## Utilities shipped (33, and `[` as another spelling of `test`)

| Utility | Supported |
|---|---|
| `true`, `false` | no options |
| `echo` | `-n -e -E`; escapes `\\ \a \b \c \e \f \n \r \t \v \0NNN \xHH` |
| `printenv` | `NAME...` (exit 1 if one is unset), no names lists the environment, `-0` |
| `sleep` | `N`, `N.F`, suffixes `s m h d`, several summed |
| `basename` | `NAME [SUFFIX]`, `-a`, `-s SUFFIX`, `--multiple`, `--suffix` |
| `dirname` | several names |
| `seq` | `[FIRST [INCR]] LAST` integers, `-s SEP`, `-w` |
| `cat` | `-n -b -s -E -T -A -e -t`, files and `-` |
| `tac` | files and `-` |
| `head`, `tail` | `-n N`, `-N`, `-n -N` (head), `-n +N` (tail), `-c N` (characters), `-q -v`, headers for several files |
| `wc` | `-l -w -m -c`, totals line, GNU column widths |
| `nl` | `-b a\|t\|n -n ln\|rn\|rz -w -s -v -i` |
| `uniq` | `-c -d -u -i` |
| `cut` | `-f -d -c -b` with lists `N N-M N- -M`, `-s`, `--output-delimiter` |
| `tr` | `SET1 SET2`, `-d`, `-s`, ranges, `[:lower:] [:upper:] [:digit:] [:alpha:] [:alnum:] [:space:] [:blank:]`, `\n \t \r \\` |
| `paste` | `-d LIST`, `-s`, files and `-` |
| `sort` | `-r -n -u -f` (stable, ties by whole line as GNU) |
| `tee` | `-a`, files plus stdout |
| `pwd` | `-L -P` |
| `mkdir` | `-p -v` |
| `rmdir` | `-p -v` |
| `rm` | `-r -R -f -v -d`, refuses `/` and `.`/`..` |
| `touch` | `-c`, creates or updates the modification time |
| `cp` | `-r -R -f -v -n`, file to file, files into a directory, trees |
| `mv` | `-f -v -n`, rename with a copy fallback for plain files |
| `ls` | `-a -A -1 -r`, one name per line (a tty cannot be detected), files then directories, headers for several operands |
| `realpath` | `-e -q -z`; the path must exist |
| `readlink` | `-f -e -m -n -q -s -v -z` |
| `link`, `unlink` | one operand pair / one operand |
| `test`, `[` | `-e -f -d -s -z -n -L -h -r -w -x`, `= == !=`, `-eq -ne -lt -gt -le -ge`, `! ( ) -a -o`; exit 0, 1, 2 |

Errors follow the Rust utilities (`cat: x: No such file or directory`, then `Try 'cat --help'...` for a bad option) with the OS message, status 1 (`ls` and `test` use 2 where GNU does).

## Not shipped, and what blocks each

| Utilities | Missing in Nerva |
|---|---|
| `b2sum`, `md5sum`, `sha*sum`, `cksum`, `sum` | hashing and a byte type |
| `base32`, `base64`, `basenc`, `od`, `dd`, `split`, `csplit`, `truncate`, `shred` | bytes: `text` is UTF-8 only; no byte read/write, no seek |
| `chmod`, `chown`, `chgrp`, `mkfifo`, `mknod`, `install`, `ln -s`, `stat`, `df`, `du` | file modes, owners, devices, symlink creation, metadata beyond kind and size |
| `id`, `groups`, `users`, `who`, `whoami`, `logname`, `uname`, `hostname`, `hostid`, `uptime`, `pinky`, `tty`, `stty`, `nproc` | users, groups, system information, terminals |
| `date`, `touch -d` | time formatting and parsing |
| `chroot`, `nohup`, `nice`, `timeout`, `stdbuf`, `runcon`, `chcon`, `kill`, `env` | processes |
| `yes` | an unbounded loop: output has no way to see a closed pipe |
| `printf`, `expr`, `numfmt`, `factor`, `fmt`, `fold`, `expand`, `unexpand`, `ptx`, `comm`, `join`, `tsort`, `shuf`, `pathchk`, `mktemp`, `dircolors`, `more`, `sync` | not attempted: they need formatting, decimals or randomness beyond this proof (`Random`, `Process` have no built-ins yet) |

## Known limits

- UTF-8 only: a file that is not valid UTF-8 is an error (`read_file` reads text). `head -c`/`tail -c` count characters, not bytes; `wc -c` counts bytes (`text_bytes`).
- Loops over unbounded data (`uniq`, `nl`, `cat`, `paste`, `wc`) are tail recursion, which the interpreter runs in constant stack: 100 000 lines work. Other recursion is capped at 20 000 calls deep (`stack overflow`).
- A whole input is read before it is processed (no streaming from a pipe); `tail -f`, `head` on endless input and `tee` of large streams are not supported.
- `sort -n` reads a leading decimal number (no exponent, no thousands separators); `sort` has no `-k`, `-t`, `-o`, `-c`, `-m`.
- `ls` has no `-l`, `-R`, `-d`, colours or locale collation (names sort by byte order).
- `touch` takes no `-d`/`-t`; `rm` has no `-i`; `cp`/`mv` have no `-p`, `-a`, `-u`, symlink handling.
- `realpath` requires the path to exist (`-m` and `-s` need path arithmetic that is not built).
- A speed note: the interpreter is a tree walker; a debug build handles `cut` at about 3 000 lines per second, a release build far more.

## What building it showed about Nerva

Added to the language for this (RFC-024): argv, stdin, stdout without a newline, stderr, exit status; text, integer and list helpers; filesystem calls; `div`/`rem`; deeper recursion and tail calls; shared lists; `match` on text and integer literals. Still awkward, recorded for later RFCs:

- No early return and no `while`: loops over unbounded data are recursion; dispatch is a `match` on the utility name (literal patterns; the cyclomatic cap of 10 splits `Files` in two functions). There are no enums, so a group is a text name.
- A `match` arm is an expression: statements before a value need a helper function.
- `start` is a reserved word (a parameter cannot be called `start`); test names are global to the project (prefix them with the class).
- No first-class functions, so there is no `map`/`filter`/`fold`; engines for `sort`, `tr`, `paste` and `ls -a` are built-ins (`sort_lines`, `translate`, `zip_text`, `reject_prefix`).
