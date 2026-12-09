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
| `utils/{simple,readers,filters,files,text,tools}.nrv` | dispatch groups (one `match` arm per utility name) |
| `utils/<name>.nrv` | class `Name`: `run(args) -> integer` plus pure helpers that return text |
| `utils/{flags,lines,paths,inputs,fsx,tabs}.nrv` | shared: option parser, line splitting, path pieces, file-or-stdin reading, filesystem helpers |
| `tests/**` | mirrors the sources; pure helpers are asserted directly, `run` under `MemFs` and `FixedStdin` doubles |

## Utilities shipped (46, and `[` as another spelling of `test`)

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
| `fold` | `-w N`, `-s`, `-b`; columns are characters (a tab counts one, so `-b` equals the default) |
| `expand` | `-t N`, `-t LIST`, `-N`, `-i`; past the last listed stop a tab is one space |
| `unexpand` | `-t N`, `-t LIST` (implies `-a`), `-a`, `--first-only`; a single space before a stop is left alone, as in GNU |
| `comm` | `-1 -2 -3` (also `-12`), `--output-delimiter`; unsorted input is a stderr note, exit 0 |
| `tsort` | pairs of words, queue order as GNU; a loop is named on stderr, one node is written to break it, exit 1 |
| `factor` | operands or stdin words, `N: p1 p2`; trial division on 64-bit integers (slow for a large prime), invalid input exits 1 |
| `pathchk` | `-p` (portable characters, 14 / 255), `-P` (empty name, leading `-`); default checks only the 255 / 4096 limits; an empty operand cannot be passed (the option parser drops it) |
| `join` | `-1 F -2 F -t C -a N -v N -e STR`, `-o` lists of `0` and `N.M`; sorted input, bytewise order, no `-i` |
| `expr` | `+ - * / %`, `< <= = == != >= >`, `\|`, `&`, `length`, `substr`, `index`, parentheses; exit 0/1/2/3; the `:` regex operator and `match` are not implemented |
| `split` | `-l N`, `-a N`, `-d`, `[FILE [PREFIX]]`; `-b` and `-C` are refused (they need bytes) |
| `ln` | hard link (`make_link`), `-f -n -v`, into a directory; `-s` and `-r` are refused (no symlink creation, and `MemFs` has no symlink model) |
| `shuf` | file or stdin lines, `-e`, `-i LO-HI`, `-n N`, `-r` (needs `-n`); the order comes from `random_int` (`Random`) |
| `mktemp` | `-d -u --suffix=S`, template ending in 3 or more `X`; the mode is the system default (GNU makes 0600) |
| `test`, `[` | `-e -f -d -s -z -n -L -h -r -w -x`, `= == !=`, `-eq -ne -lt -gt -le -ge`, `! ( ) -a -o`; exit 0, 1, 2 |

Errors follow the Rust utilities (`cat: x: No such file or directory`, then `Try 'cat --help'...` for a bad option) with the OS message, status 1 (`ls` and `test` use 2 where GNU does).

## Coverage of the 108 reference utilities

Counts: **46 done, 46 missing, 16 out of scope** (108 in the uutils reference, `checksum_common` is a library and not counted). `[` is a second spelling of `test` and is not counted. A test (`nerva-cli/tests/coreutils.rs`) checks that the rows marked done are exactly `Registry.all()` (plus `[`). `ln -s` is out of scope by choice: `MemFs` has no symlink model to test it with; `ln` ships as a hard link only.

| Utility | Status | Blocker or reason |
|---|---|---|
| `arch` | missing | system information (users, groups, host, load, terminals) has no capability |
| `b2sum` | missing | hashing and a byte type |
| `base32` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `base64` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `basename` | done | - |
| `basenc` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `cat` | done | - |
| `chcon` | out of scope | SELinux contexts |
| `chgrp` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `chmod` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `chown` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `chroot` | missing | processes: no `Process` built-ins yet |
| `cksum` | missing | hashing and a byte type |
| `comm` | done | - |
| `cp` | done | - |
| `csplit` | missing | context patterns need regular expressions |
| `cut` | done | - |
| `date` | missing | time formatting and parsing |
| `dd` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `df` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `dir` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `dircolors` | out of scope | colour databases without a terminal; low value |
| `dirname` | done | - |
| `du` | out of scope | deferred by choice: only apparent size is possible, a partial version would mislead |
| `echo` | done | - |
| `env` | out of scope | deferred by choice: without running a command it duplicates `printenv` |
| `expand` | done | - |
| `expr` | done | - |
| `factor` | done | - |
| `false` | done | - |
| `fmt` | out of scope | deferred by choice: a layout engine, low value as a language probe |
| `fold` | done | - |
| `groups` | missing | system information (users, groups, host, load, terminals) has no capability |
| `head` | done | - |
| `hostid` | missing | system information (users, groups, host, load, terminals) has no capability |
| `hostname` | missing | system information (users, groups, host, load, terminals) has no capability |
| `id` | missing | system information (users, groups, host, load, terminals) has no capability |
| `install` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `join` | done | - |
| `kill` | missing | processes: no `Process` built-ins yet |
| `link` | done | - |
| `ln` | done | - |
| `logname` | missing | system information (users, groups, host, load, terminals) has no capability |
| `ls` | done | - |
| `md5sum` | missing | hashing and a byte type |
| `mkdir` | done | - |
| `mkfifo` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `mknod` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `mktemp` | done | - |
| `more` | out of scope | needs a terminal or the login database (utmp); the language has neither |
| `mv` | done | - |
| `nice` | missing | processes: no `Process` built-ins yet |
| `nl` | done | - |
| `nohup` | missing | processes: no `Process` built-ins yet |
| `nproc` | missing | system information (users, groups, host, load, terminals) has no capability |
| `numfmt` | missing | decimal and SI formatting beyond the `decimal` type |
| `od` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `paste` | done | - |
| `pathchk` | done | - |
| `pinky` | out of scope | needs a terminal or the login database (utmp); the language has neither |
| `pr` | out of scope | deferred by choice: a layout engine, low value as a language probe |
| `printenv` | done | - |
| `printf` | out of scope | deferred by choice: a large format-spec engine, low value as a language probe |
| `ptx` | out of scope | permuted index with its own layout engine; low value as a language probe |
| `pwd` | done | - |
| `readlink` | done | - |
| `realpath` | done | - |
| `rm` | done | - |
| `rmdir` | done | - |
| `runcon` | out of scope | SELinux contexts |
| `seq` | done | - |
| `sha1sum` | missing | hashing and a byte type |
| `sha224sum` | missing | hashing and a byte type |
| `sha256sum` | missing | hashing and a byte type |
| `sha384sum` | missing | hashing and a byte type |
| `sha512sum` | missing | hashing and a byte type |
| `shred` | missing | bytes: `text` is UTF-8 only, no byte read/write or seek |
| `shuf` | done | - |
| `sleep` | done | - |
| `sort` | done | - |
| `split` | done | - |
| `stat` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `stdbuf` | missing | processes: no `Process` built-ins yet |
| `stty` | out of scope | needs a terminal or the login database (utmp); the language has neither |
| `sum` | missing | hashing and a byte type |
| `sync` | out of scope | needs a flush built-in; no data to show |
| `tac` | done | - |
| `tail` | done | - |
| `tee` | done | - |
| `test` | done | - |
| `timeout` | missing | processes: no `Process` built-ins yet |
| `touch` | done | - |
| `tr` | done | - |
| `true` | done | - |
| `truncate` | out of scope | deferred by choice: ASCII only without bytes, a partial version would mislead |
| `tsort` | done | - |
| `tty` | out of scope | needs a terminal or the login database (utmp); the language has neither |
| `uname` | missing | system information (users, groups, host, load, terminals) has no capability |
| `unexpand` | done | - |
| `uniq` | done | - |
| `unlink` | done | - |
| `uptime` | missing | system information (users, groups, host, load, terminals) has no capability |
| `users` | missing | system information (users, groups, host, load, terminals) has no capability |
| `vdir` | missing | file modes, owners, devices or metadata beyond kind and size (`dir` and `vdir` also need `ls -C` and `ls -l`) |
| `wc` | done | - |
| `who` | out of scope | needs a terminal or the login database (utmp); the language has neither |
| `whoami` | missing | system information (users, groups, host, load, terminals) has no capability |
| `yes` | missing | an unbounded loop: output has no way to see a closed pipe |

## Known limits

- `random_int` (used by `shuf` and `mktemp`) is a clock-seeded xorshift: fine for shuffling and temporary names, not for secrets (`Crypto` is for those). A test binds `Random` to `FixedRandom("3 1 2")` (the values in order, then the last repeated).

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
