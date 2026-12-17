# Benchmark history (numbers only)

Single runs, direction only. Raw runs were deleted. tokens = output tokens, cycles = check/test cycles.

| run | lane | phase | time s | out tok | cache read | turns | cycles | pass |
|---|---|---|---|---|---|---|---|---|
| nerva-before-docs-and-query | nerva | build | 290 | 33778 | 3124248 | 35 | 22 | 11/13 |
| nerva-before-docs-and-query | nerva | change | 51 | 5118 | 779556 | 14 | 3 | 12/14 |
| nerva-before-docs-and-query | nerva | build | 143 | 17881 | 1188591 | 16 | 6 | 0/0 |
| nerva-before-refactor-phase-rerun | nerva | build | 226 | 29111 | 1909843 | 25 | 17 | 13/13 |
| nerva-before-refactor-phase-rerun | nerva | change | 74 | 7632 | 801006 | 13 | 5 | 14/14 |
| nerva-before-refactor-phase-rerun | nerva | refactor | 17 | 1274 | 287190 | 6 | 2 | 16/17 |
| nerva-before-refactor-phase-rerun | nerva | build | 194 | 25614 | 1531699 | 20 | 11 | 13/13 |
| nerva-before-refactor-phase-rerun | nerva | change | 44 | 4883 | 558519 | 10 | 3 | 14/14 |
| nerva-before-refactor-phase-rerun | nerva | refactor | 36 | 2130 | 437437 | 8 | 3 | 17/17 |
| nerva-before-refactor-phase-rerun | nerva | build | 266 | 32254 | 2242304 | 27 | 18 | 13/13 |
| nerva-before-refactor-phase-rerun | nerva | change | 41 | 4069 | 488998 | 9 | 3 | 14/14 |
| nerva-before-refactor-phase-rerun | nerva | refactor | 25 | 1808 | 417346 | 8 | 3 | 17/17 |
| nerva-before-docs-all | nerva | build | 177 | 22516 | 1365922 | 20 | 13 | 13/13 |
| nerva-before-docs-all | nerva | change | 36 | 4111 | 496893 | 9 | 4 | 14/14 |
| nerva-before-docs-all | nerva | refactor | 14 | 1220 | 288697 | 6 | 1 | 17/17 |
| nerva-before-docs-all | nerva | build | 177 | 22120 | 1588578 | 23 | 13 | 13/13 |
| nerva-before-docs-all | nerva | change | 31 | 3284 | 296496 | 6 | 1 | 14/14 |
| nerva-before-docs-all | nerva | refactor | 24 | 1570 | 354318 | 7 | 2 | 16/17 |
| nerva-before-docs-all | nerva | build | 176 | 22837 | 1366018 | 19 | 11 | 13/13 |
| nerva-before-docs-all | nerva | change | 30 | 3206 | 373778 | 7 | 2 | 14/14 |
| nerva-before-docs-all | nerva | refactor | 16 | 1538 | 231277 | 5 | 1 | 17/17 |
| nerva-before-state | nerva | build | 126 | 18336 | 921602 | 14 | 7 | 13/13 |
| nerva-before-state | nerva | change | 18 | 2621 | 175296 | 4 | 1 | 14/14 |
| nerva-before-state | nerva | refactor | 12 | 1119 | 230433 | 5 | 1 | 17/17 |
| nerva-before-state | nerva | build | 107 | 14588 | 1118238 | 17 | 11 | 13/13 |
| nerva-before-state | nerva | change | 39 | 4390 | 491246 | 9 | 4 | 14/14 |
| nerva-before-state | nerva | refactor | 11 | 977 | 228723 | 5 | 1 | 17/17 |
| nerva-before-state | nerva | build | 136 | 18910 | 1045691 | 16 | 10 | 13/13 |
| nerva-before-state | nerva | change | 39 | 3628 | 367897 | 7 | 3 | 14/14 |
| nerva-before-state | nerva | refactor | 13 | 1142 | 233312 | 5 | 1 | 17/17 |
| go-python-before-haiku | go | build | 49 | 6457 | 212872 | 5 | 1 | 13/13 |
| go-python-before-haiku | go | change | 21 | 2538 | 222265 | 5 | 1 | 14/14 |
| go-python-before-haiku | go | refactor | 37 | 1905 | 378221 | 8 | 4 | 17/17 |
| go-python-before-haiku | python | build | 49 | 6252 | 280891 | 6 | 1 | 13/13 |
| go-python-before-haiku | python | change | 22 | 2328 | 225119 | 5 | 1 | 14/14 |
| go-python-before-haiku | python | refactor | 19 | 1109 | 220827 | 5 | 1 | 17/17 |
| nerva-before-memhttp | nerva | build | 349 | 69214 | 4781475 | 41 | 27 | 13/13 |
| haiku-after-hof-json | nerva | build | 257 | 56835 | 2036169 | 20 | 11 | 13/13 |
| haiku-after-hof-json | nerva | change | 73 | 14694 | 805799 | 12 | 3 | 14/14 |
| haiku-after-hof-json | nerva | refactor | 35 | 4608 | 613886 | 10 | 4 | 16/17 |
| haiku-gates-after-rfc046 | nerva | build | 260 | 56700 | 2737593 | 24 | 12 | 13/13 |
| haiku-gates-after-rfc046 | nerva | change | 95 | 15073 | 1292124 | 18 | 5 | 14/14 |
| haiku-gates-after-rfc046 | nerva | refactor | 39 | 4475 | 680897 | 11 | 3 | 17/17 |
| haiku-gates-after-rfc046 | go | build | 106 | 21315 | 514429 | 9 | 6 | 13/13 |
| haiku-gates-after-rfc046 | go | change | 66 | 8924 | 845905 | 14 | 2 | 14/14 |
| haiku-gates-after-rfc046 | go | refactor | 52 | 5876 | 599133 | 11 | 4 | 17/17 |
| haiku-gates-after-rfc046 | python | build | 152 | 22785 | 755498 | 12 | 4 | 13/13 |
| haiku-gates-after-rfc046 | python | change | 100 | 8623 | 773213 | 13 | 4 | 14/14 |
| haiku-gates-after-rfc046 | python | refactor | 92 | 4812 | 744194 | 13 | 5 | 17/17 |
| haiku-after-docs-split-1 (run.sh not executable, behaviour 14/14) | nerva | build | 214 | 43780 | 2902829 | 27 | 6 | 0/13 (run.sh mode) |
| haiku-after-docs-split-1 (run.sh not executable, behaviour 14/14) | nerva | change | 95 | 14726 | 1534759 | 21 | 6 | 0/14 (run.sh mode; 14/14 with +x) |
| haiku-after-docs-split-1 (run.sh not executable, behaviour 14/14) | nerva | refactor | 49 | 5650 | 590808 | 10 | 4 | static 3/3, suite not run |
| haiku-after-docs-split-2 | nerva | build | 216 | 46145 | 2766842 | 25 | 13 | 13/13 |
| haiku-after-docs-split-2 | nerva | change | 88 | 13212 | 1100826 | 16 | 5 | 14/14 |
| haiku-after-docs-split-2 | nerva | refactor | 36 | 4712 | 550427 | 9 | 3 | 17/17 |
| haiku-after-new-service-1 | nerva | build | 257 | 46379 | 2437864 | 22 | 6 | 13/13 |
| haiku-after-new-service-1 | nerva | change | 198 | 13528 | 1053255 | 15 | 4 | 14/14 |
| haiku-after-new-service-1 | nerva | refactor | 45 | 4545 | 544532 | 9 | 4 | 17/17 |
| haiku-after-new-service-2 | nerva | build | 198 | 39130 | 1811950 | 19 | 8 | 13/13 |
| haiku-after-new-service-2 | nerva | change | 125 | 20317 | 1656095 | 22 | 9 | 14/14 |
| haiku-after-new-service-2 | nerva | refactor | 47 | 6736 | 616652 | 10 | 2 | 17/17 |
