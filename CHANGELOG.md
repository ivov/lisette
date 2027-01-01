# Changelog

Lisette is under active development. Any version before 1.0.0 may include breaking changes.

## [0.14.0](https://github.com/ivov/lisette/compare/lisette-v0.13.2...lisette-v0.14.0) - 2027-01-01

### Features

- feat!: idiomatic Go for ranges [#1848](https://github.com/ivov/lisette/pull/1848) [`42c96f9`](https://github.com/ivov/lisette/commit/42c96f925fad81eb36676afc4959d2d22cb101df)
- feat!: idiomatic Go for tuples [#1845](https://github.com/ivov/lisette/pull/1845) [`f5edbc9`](https://github.com/ivov/lisette/commit/f5edbc94d5c6bcba479f95c5a93861341bf209ef)
- feat: idiomatic Go for adapter type names [#1844](https://github.com/ivov/lisette/pull/1844) [`50ec527`](https://github.com/ivov/lisette/commit/50ec527c565e22c2feedc7c01674fd553a4c8891)
- feat: idiomatic Go for `let` with early exits [#1841](https://github.com/ivov/lisette/pull/1841) [`231aa76`](https://github.com/ivov/lisette/commit/231aa769a55d74ecd7c5074ca13827cd08d39d1b)
- feat: idiomatic Go for `int` interpolation [#1840](https://github.com/ivov/lisette/pull/1840) [`32c5d96`](https://github.com/ivov/lisette/commit/32c5d9666a4c25ef29ec686abc7c381e9bc04d5a)
- feat!: idiomatic Go for private type names [#1837](https://github.com/ivov/lisette/pull/1837) [`4cc1652`](https://github.com/ivov/lisette/commit/4cc16528d6fb2156f45ba846d941770f43b55dea)
- feat!: idiomatic Go for enums without payloads [#1834](https://github.com/ivov/lisette/pull/1834) [`1e09510`](https://github.com/ivov/lisette/commit/1e09510f78aa3b8953710b1405d535691e59083f)
- feat!: idiomatic Go for constructors of private enums [#1831](https://github.com/ivov/lisette/pull/1831) [`73f10af`](https://github.com/ivov/lisette/commit/73f10af38d9e4530eaae0aa33c39425dae64dee9)
- feat!: `Self` in value positions [#1826](https://github.com/ivov/lisette/pull/1826) [`16a1622`](https://github.com/ivov/lisette/commit/16a16225be93bc3d9d2a4202f04a19bc8d763ab7)
- feat!: `as` for rest pattern capture [#1811](https://github.com/ivov/lisette/pull/1811) [`0359482`](https://github.com/ivov/lisette/commit/0359482ea6500ac14737dd88793e29696367e181)
- feat: idiomatic Go for function values [#1797](https://github.com/ivov/lisette/pull/1797) [`4dfdde1`](https://github.com/ivov/lisette/commit/4dfdde1e54c78be9e68d73e1edf1545d4bbf0b3e)

### Fixes

- fix!: correct `mut` position for generic structs in Go bindings [#1859](https://github.com/ivov/lisette/pull/1859) [`8257366`](https://github.com/ivov/lisette/commit/8257366d466e6f430a40ac0d4a55dba2986e7ce6)
- fix: omit project path from `-trimpath` builds [#1858](https://github.com/ivov/lisette/pull/1858) [`0f28a9b`](https://github.com/ivov/lisette/commit/0f28a9bd6919a2ed1f15097c027410b769988764)
- fix: stop emitting type args for reflection decoders [#1857](https://github.com/ivov/lisette/pull/1857) [`ab431ca`](https://github.com/ivov/lisette/commit/ab431caf0378d206b3b1292e4cfc8086b2561de5)
- fix: allow explicit type args on `mut Ref` receivers [#1855](https://github.com/ivov/lisette/pull/1855) [`4b73f02`](https://github.com/ivov/lisette/commit/4b73f029ee27c37e104632c840f6a47ce3a9e623)
- fix: reject declarations as assignment targets [#1854](https://github.com/ivov/lisette/pull/1854) [`c78d5be`](https://github.com/ivov/lisette/commit/c78d5bee300d79cb14c7231bd2e300cb134dd882)
- fix!: derive `mut` for stored and variadic Go params [#1849](https://github.com/ivov/lisette/pull/1849) [`f989c25`](https://github.com/ivov/lisette/commit/f989c25b35dace519604ffc58fea35d31aa67b10)
- fix: disambiguate promoted field access on name collision [#1847](https://github.com/ivov/lisette/pull/1847) [`85f1cd1`](https://github.com/ivov/lisette/commit/85f1cd1629870264931e0aa0be609ebdf039b118)
- fix: reject constant shift counts that do not fit `uint` [#1843](https://github.com/ivov/lisette/pull/1843) [`7eca7b8`](https://github.com/ivov/lisette/commit/7eca7b85f2554196d4d749a0d9b102f0aa0d9d0d)
- fix: write local Go version in third-party typedef headers [#1839](https://github.com/ivov/lisette/pull/1839) [`1994dc4`](https://github.com/ivov/lisette/commit/1994dc40689c0d0658e86241fbba223e0a01d6bf)
- fix!: raise Go version of Lisette libraries to 1.26 [#1838](https://github.com/ivov/lisette/pull/1838) [`5261e45`](https://github.com/ivov/lisette/commit/5261e45e5c0daa22f46152c1a03792b3342a36eb)
- fix: reject field-only tag options on structs [#1836](https://github.com/ivov/lisette/pull/1836) [`510a4ad`](https://github.com/ivov/lisette/commit/510a4ad9f3ee85a067e24faa0c1f9955c59a7010)
- fix: support rune literals in integer expressions [#1830](https://github.com/ivov/lisette/pull/1830) [`2d2e67b`](https://github.com/ivov/lisette/commit/2d2e67b2d220835c782c5e82f2a178ffa229d298)
- fix: generate valid bindings for Go function types with methods [#1824](https://github.com/ivov/lisette/pull/1824) [`df3b8ba`](https://github.com/ivov/lisette/commit/df3b8ba2533e10055880300aefd44863ab262835)
- fix: access inner value of Go named types [#1823](https://github.com/ivov/lisette/pull/1823) [`46ceeb6`](https://github.com/ivov/lisette/commit/46ceeb6508bccc9944a2f9217d17e61c973c7778)
- fix: prevent crash on block that never finishes inside tuple [#1816](https://github.com/ivov/lisette/pull/1816) [`58e8819`](https://github.com/ivov/lisette/commit/58e881978f51b567cb5f46e1b998dd071bd70554)
- fix: skip fixes that delete comments in `lis check --fix` [#1810](https://github.com/ivov/lisette/pull/1810) [`9616171`](https://github.com/ivov/lisette/commit/9616171718b73c715b6ae3acc14ba8631d751960)
- fix: convert between named Go function types [#1809](https://github.com/ivov/lisette/pull/1809) [`265d5fa`](https://github.com/ivov/lisette/commit/265d5fa8e8903483c4adc120a2c578215ddc101d)
- fix: restore method call form for qualified interface calls [#1808](https://github.com/ivov/lisette/pull/1808) [`cf04145`](https://github.com/ivov/lisette/commit/cf0414545b12d21e39dfcc25b0a60c1b45fbb2c6)
- fix: accept Go typedefs with `Unknown` type arguments [#1803](https://github.com/ivov/lisette/pull/1803) [`73405b6`](https://github.com/ivov/lisette/commit/73405b6395a36a3f3cad16a87d4aa20c2a56ba02)
- fix: handle variadic and aliased Go function values in locals [#1799](https://github.com/ivov/lisette/pull/1799) [`1bbdeea`](https://github.com/ivov/lisette/commit/1bbdeea5244c1c8149dec53020f074d50c553e7f)
- fix: handle `(&x).*` inside parens and struct fields [#1794](https://github.com/ivov/lisette/pull/1794) [`4248aae`](https://github.com/ivov/lisette/commit/4248aae3d68a91f71988cd952d52d92f879b0157)
- fix: reject types as values inside blocks and f-strings [#1793](https://github.com/ivov/lisette/pull/1793) [`b42b416`](https://github.com/ivov/lisette/commit/b42b4169e4b31eae790c7890264c33b02ad16562)
- fix: convert closures sent via channel as Go functions [#1792](https://github.com/ivov/lisette/pull/1792) [`acb4cb8`](https://github.com/ivov/lisette/commit/acb4cb850922d51ea361daaaadf448ba323959fd)
- fix: reject `const` declaration as block result [#1791](https://github.com/ivov/lisette/pull/1791) [`0c3e039`](https://github.com/ivov/lisette/commit/0c3e039e4b4ef22da7038a4928fbfb60de6cb00a)
- fix: check public fields and methods for leaked private types [#1790](https://github.com/ivov/lisette/pull/1790) [`50b2ed4`](https://github.com/ivov/lisette/commit/50b2ed4b0464c26b29db96ed63870b3581ff9d34)
- fix: apply multi-pass fixes in one `lis check --fix` run [#1785](https://github.com/ivov/lisette/pull/1785) [`b8807cd`](https://github.com/ivov/lisette/commit/b8807cd30f55f441045b6926b4c95b3069c18296)

### Internals

- docs: polish documentation site [#1860](https://github.com/ivov/lisette/pull/1860) [`a835c26`](https://github.com/ivov/lisette/commit/a835c26e39f955ab79eb81413d7a72fa3329cf71)
- test: mark task panic snapshot as typecheck-only [#1856](https://github.com/ivov/lisette/pull/1856) [`64b7f99`](https://github.com/ivov/lisette/commit/64b7f99c5fcaa4f2dfa17cb7b040069e973c5015)
- chore: share clippy lints across workspace [#1846](https://github.com/ivov/lisette/pull/1846) [`eaa60cd`](https://github.com/ivov/lisette/commit/eaa60cd74973ad5be6f5542beb1c6c4e01cc2d0a)
- refactor: consolidate enum declarations in emit [#1835](https://github.com/ivov/lisette/pull/1835) [`f50b7ea`](https://github.com/ivov/lisette/commit/f50b7ea227597a03f57992880efc111f43f3ea65)
- refactor: move struct tag assembly from emit to syntax [#1833](https://github.com/ivov/lisette/pull/1833) [`cf084fb`](https://github.com/ivov/lisette/commit/cf084fb4190073969aa2ab6e3b7b9c6ca84247ce)
- refactor: polish diagnostics [#1832](https://github.com/ivov/lisette/pull/1832) [`1a2c1ac`](https://github.com/ivov/lisette/commit/1a2c1acc28241cb0beaa96002b20347f30da74a0)
- refactor: tidy up LSP crate [#1829](https://github.com/ivov/lisette/pull/1829) [`f564864`](https://github.com/ivov/lisette/commit/f564864ce534993b3d270a20c8746fb6f0c9ac1c)
- refactor: share underlying type of newtypes across crates [#1827](https://github.com/ivov/lisette/pull/1827) [`d9c141b`](https://github.com/ivov/lisette/commit/d9c141b1c7dbfc83d06373f850625843754e9e02)
- refactor: centralize Go form of newtypes in emit [#1825](https://github.com/ivov/lisette/pull/1825) [`9c30667`](https://github.com/ivov/lisette/commit/9c30667d8f8c34ab444cbb9027fec852ad909169)
- refactor: tidy up format crate [#1820](https://github.com/ivov/lisette/pull/1820) [`77a2a66`](https://github.com/ivov/lisette/commit/77a2a66c028d7e248e2de85cfbb4744c57744193)
- refactor: treat aliases uniformly in value positions [#1819](https://github.com/ivov/lisette/pull/1819) [`0e65d79`](https://github.com/ivov/lisette/commit/0e65d797cd04b3a787bce602c2a8f1c06f64c7f9)
- refactor: tidy up deps crate [#1818](https://github.com/ivov/lisette/pull/1818) [`192102b`](https://github.com/ivov/lisette/commit/192102b046dcd2a2201c9d078db47cb943976726)
- refactor: enforce structure in syntax crate [#1817](https://github.com/ivov/lisette/pull/1817) [`4fe1819`](https://github.com/ivov/lisette/commit/4fe18192c0d23e3d874364698de7a15eca215a50)
- refactor: tighten emit crate boundaries [#1814](https://github.com/ivov/lisette/pull/1814) [`9c6019d`](https://github.com/ivov/lisette/commit/9c6019db20a4cc8aeeac89c63ebff42f83c50876)
- perf: stop re-resolving settled facts per file [#1813](https://github.com/ivov/lisette/pull/1813) [`bd6116c`](https://github.com/ivov/lisette/commit/bd6116ca6b8b43cd0397e31a5360313dc473b99d)
- refactor: move adapter unwrapping for casts into emit [#1812](https://github.com/ivov/lisette/pull/1812) [`13420cf`](https://github.com/ivov/lisette/commit/13420cfe3ac59edae5f3cd084fc76cd85307ecd3)
- refactor: centralize slicing, inlining and block tails in emit [#1807](https://github.com/ivov/lisette/pull/1807) [`45b39ec`](https://github.com/ivov/lisette/commit/45b39ecdcb7d32624cf1d879ef788ac698fef4e1)
- ci: group nightly metamorphic findings by cause [#1806](https://github.com/ivov/lisette/pull/1806) [`a4e0c0b`](https://github.com/ivov/lisette/commit/a4e0c0b0cfc6bd6b0a8dd589c88d6c595aebe6f9)
- refactor: centralize Go form of function values in emit [#1804](https://github.com/ivov/lisette/pull/1804) [`3b9f45a`](https://github.com/ivov/lisette/commit/3b9f45a836b7dd606a19bf0e718af5cff15b2919)
- refactor: resolve type paths once during inference [#1802](https://github.com/ivov/lisette/pull/1802) [`d554acf`](https://github.com/ivov/lisette/commit/d554acf811dd6acd208d3887bd5ed770c653f348)
- chore: upgrade `serde_json` to 1.0.157 [#1800](https://github.com/ivov/lisette/pull/1800) [`5a494fc`](https://github.com/ivov/lisette/commit/5a494fc2ae8232ad52cff167a55a3c714654dca8)
- ci: speed up PR checks [#1796](https://github.com/ivov/lisette/pull/1796) [`c02bf10`](https://github.com/ivov/lisette/commit/c02bf10d598f311e6129fb79c8e5b06c25a8013f)
- refactor: derive static method and enum tag names from owning type [#1795](https://github.com/ivov/lisette/pull/1795) [`5e36a8c`](https://github.com/ivov/lisette/commit/5e36a8c1825750eb24be6ea041bcd654cb118ce0)
- refactor: centralize Go spelling of user-defined types [#1789](https://github.com/ivov/lisette/pull/1789) [`19ed7d5`](https://github.com/ivov/lisette/commit/19ed7d5364252199a7a7f800237edb92ac195d6f)
- refactor: enforce structure in diagnostics crate [#1788](https://github.com/ivov/lisette/pull/1788) [`453d4c1`](https://github.com/ivov/lisette/commit/453d4c18bb4f93021e252639a8a614b3bc26cafc)
- ci: allow version bumps in satellite lock files [#1782](https://github.com/ivov/lisette/pull/1782) [`0ff6f58`](https://github.com/ivov/lisette/commit/0ff6f588acb7fb2262d6b2f946b9433d794f05fc)


## [0.13.2](https://github.com/ivov/lisette/compare/lisette-v0.13.1...lisette-v0.13.2) - 2026-12-05

### Features

- feat: add missing Go dependencies via `lis sync` [#1770](https://github.com/ivov/lisette/pull/1770) [`3280668`](https://github.com/ivov/lisette/commit/32806684e410964ce79eddf3360f8ca62021ab90)
- feat: remove unused Go dependencies via `lis sync` [#1767](https://github.com/ivov/lisette/pull/1767) [`292e030`](https://github.com/ivov/lisette/commit/292e03074bf8ffd799d4b494182776997f3e35c4)
- feat: extend printf diagnostics beyond string literals [#1758](https://github.com/ivov/lisette/pull/1758) [`8a84eb0`](https://github.com/ivov/lisette/commit/8a84eb03543238a73e1e6b0b5f92a07d6bf574c6)
- feat: idiomatic Go for enum variant constructors [#1743](https://github.com/ivov/lisette/pull/1743) [`9f4f17c`](https://github.com/ivov/lisette/commit/9f4f17ca3a799ff49cb4bbdd508b8ce569c415ab)
- feat: idiomatic Go for type conversions [#1737](https://github.com/ivov/lisette/pull/1737) [`1bf90fc`](https://github.com/ivov/lisette/commit/1bf90fc5288f5c18e188edfb4852e5ac88a1f836)
- feat: nested or-patterns [#1709](https://github.com/ivov/lisette/pull/1709) [`1ba9eac`](https://github.com/ivov/lisette/commit/1ba9eace60bf3476fcf51bdfff2bd591ac32e8b6)

### Fixes

- fix: handle Go package names that conflict with Lisette keywords [#1781](https://github.com/ivov/lisette/pull/1781) [`c51ca52`](https://github.com/ivov/lisette/commit/c51ca525473bac10f77b0e2a94f306db20349c3d)
- fix: allow LSP rename despite unrelated errors [#1779](https://github.com/ivov/lisette/pull/1779) [`3a1b296`](https://github.com/ivov/lisette/commit/3a1b296e3899fc091493fba6ef475af463eb3fdf)
- fix: accept nested Go modules as direct dependencies [#1769](https://github.com/ivov/lisette/pull/1769) [`e3ed057`](https://github.com/ivov/lisette/commit/e3ed0576919f9be59b3f311e50b6c5be0eeaf84c)
- fix: highlight f-string braces in tree-sitter grammar [#1763](https://github.com/ivov/lisette/pull/1763) [`5d0ed98`](https://github.com/ivov/lisette/commit/5d0ed986855549f8f0f47fce2f6db598106c2abf)
- fix: UX papercuts in diagnostics, `match` subjects, and unit aliases [#1748](https://github.com/ivov/lisette/pull/1748) [`f8b7f43`](https://github.com/ivov/lisette/commit/f8b7f436e4d2d9f3b9951cc3d71d74c1fcbdd26e)
- fix: enforce type parameter order in prelude methods [#1741](https://github.com/ivov/lisette/pull/1741) [`08b5f1e`](https://github.com/ivov/lisette/commit/08b5f1e813d50bc6e07fae66d4cefdb7c51287e5)
- fix: align generic interface conformance with Go [#1736](https://github.com/ivov/lisette/pull/1736) [`a2ee5f7`](https://github.com/ivov/lisette/commit/a2ee5f7a0cc714a85c7b79966b6df2fc5908b131)
- fix: narrow gap between `lis check` and `go build` [#1730](https://github.com/ivov/lisette/pull/1730) [`0e25a97`](https://github.com/ivov/lisette/commit/0e25a97d0b55d0900cb599d5a22c6db66256dbca)
- fix: evaluate constants as Go does [#1728](https://github.com/ivov/lisette/pull/1728) [`e44d47b`](https://github.com/ivov/lisette/commit/e44d47be80621982c275efb8b13493a5f1eba231)
- fix: detect instantiation cycles as Go does [#1723](https://github.com/ivov/lisette/pull/1723) [`0c2657d`](https://github.com/ivov/lisette/commit/0c2657da339c677e6d216f704210645a36fb04a0)
- fix: enforce Go union constraints [#1722](https://github.com/ivov/lisette/pull/1722) [`1d150de`](https://github.com/ivov/lisette/commit/1d150de3579077a9c6d43870e766e8eba2933f40)
- fix: declare platform-specific Go dependencies [#1720](https://github.com/ivov/lisette/pull/1720) [`f70f099`](https://github.com/ivov/lisette/commit/f70f099bae678345c74c4003f636dcce7e713605)
- fix: convert `break` values to type of enclosing `loop` [#1717](https://github.com/ivov/lisette/pull/1717) [`6e10fda`](https://github.com/ivov/lisette/commit/6e10fda11de3821c10532d7a8829d8073dcd8033)
- fix: reject `.d.lis` files in project packages [#1707](https://github.com/ivov/lisette/pull/1707) [`d608699`](https://github.com/ivov/lisette/commit/d608699a02211c9af02cab39c0591fcc675bb810)
- fix: reject casts of fractional float constants to integers [#1706](https://github.com/ivov/lisette/pull/1706) [`938ebd4`](https://github.com/ivov/lisette/commit/938ebd4784b01981496331917411a9d2b7c5b505)
- fix: emit no value for `return` of a `Never` call [#1705](https://github.com/ivov/lisette/pull/1705) [`9f9452e`](https://github.com/ivov/lisette/commit/9f9452e830bc91f069dbc412e55073985fac9bdc)
- fix: skip sibling files for a script in LSP [#1703](https://github.com/ivov/lisette/pull/1703) [`185a02b`](https://github.com/ivov/lisette/commit/185a02bf7552c702ad3a4fb083a2ff1a0147c4a2)
- fix: derive `mut` on `dst` params from writes [#1702](https://github.com/ivov/lisette/pull/1702) [`05a6e6b`](https://github.com/ivov/lisette/commit/05a6e6be6573c19d578a28b64e276bfa17cadc05)

### Internals

- refactor: polish diagnostics [#1780](https://github.com/ivov/lisette/pull/1780) [`c0523cb`](https://github.com/ivov/lisette/commit/c0523cba8aa862a9ff5697f73ebc0c2efa0a2b8a)
- refactor: resolve LSP names from checker record [#1778](https://github.com/ivov/lisette/pull/1778) [`dbf7807`](https://github.com/ivov/lisette/commit/dbf7807f797eb1429b6fa0b61bf58f266c3ce43e)
- perf: lower checker memory and CPU cost [#1777](https://github.com/ivov/lisette/pull/1777) [`54b84b9`](https://github.com/ivov/lisette/commit/54b84b938321599a3d678ac803e2eda7b44d5d1a)
- refactor: enforce structure in semantics crate [#1776](https://github.com/ivov/lisette/pull/1776) [`5a3da1e`](https://github.com/ivov/lisette/commit/5a3da1e36c19673cd97ac044c5b6148560a08c2b)
- test: allow running test suite offline [#1771](https://github.com/ivov/lisette/pull/1771) [`8829101`](https://github.com/ivov/lisette/commit/88291013ee4fefe6cfb9cd051c096cdb15bc8226)
- docs: correct `lis sync` description [#1761](https://github.com/ivov/lisette/pull/1761) [`f11bcd1`](https://github.com/ivov/lisette/commit/f11bcd1d2226c99dfc0354772b096a6ff90b5623)
- refactor: treat constant f-strings as Go constants [#1757](https://github.com/ivov/lisette/pull/1757) [`aac3ba0`](https://github.com/ivov/lisette/commit/aac3ba0741cc9a8ce6cc1bccc194b0d9c1aaabb5)
- perf: speed up checks of large enums [#1752](https://github.com/ivov/lisette/pull/1752) [`d1ef364`](https://github.com/ivov/lisette/commit/d1ef36469c64e157ffe0e5b54d52cdb09611e46b)
- chore: deny `clippy::allow_attributes` [#1751](https://github.com/ivov/lisette/pull/1751) [`868de5d`](https://github.com/ivov/lisette/commit/868de5d040bbdb9ec49d28c184c5aca28bb8580d)
- ci: tune fuzzing settings [#1750](https://github.com/ivov/lisette/pull/1750) [`52d4fd9`](https://github.com/ivov/lisette/commit/52d4fd9e1bea152c4a7c7f913d55189f85b7bc52)
- perf: parallelize emit within a package [#1749](https://github.com/ivov/lisette/pull/1749) [`df26bec`](https://github.com/ivov/lisette/commit/df26bec7fe3c192cfe6b6fb3d6035b673f851169)
- chore: add helptext for unchecked Go build settings [#1747](https://github.com/ivov/lisette/pull/1747) [`503fde2`](https://github.com/ivov/lisette/commit/503fde2be7ccef8848788f70727fa15b7fc94a09)
- refactor: make every local rename reach into closures [#1746](https://github.com/ivov/lisette/pull/1746) [`93225ea`](https://github.com/ivov/lisette/commit/93225eaad1f651938655195c1082e86c0c1e9305)
- refactor: reject rare constructs to simplify emit crate [#1745](https://github.com/ivov/lisette/pull/1745) [`52c7f88`](https://github.com/ivov/lisette/commit/52c7f88ebe7c00b42b2d0884e8ae289f9c87474c)
- refactor: close gap in emit crate layer checks [#1744](https://github.com/ivov/lisette/pull/1744) [`cb652a5`](https://github.com/ivov/lisette/commit/cb652a52bad8bdedf9d3b84bba4bd002a0d1a59e)
- refactor: move layout of slice and map literals out of lowering [#1742](https://github.com/ivov/lisette/pull/1742) [`89ef4f7`](https://github.com/ivov/lisette/commit/89ef4f7d276cb6be827ad4f6a7cfeee86f381487)
- ci: tidy test time limits and nightly reports [#1740](https://github.com/ivov/lisette/pull/1740) [`b586ecb`](https://github.com/ivov/lisette/commit/b586ecbaabe7b868b5df900fb7bade134157024e)
- perf: speed up checks of long alias chains [#1739](https://github.com/ivov/lisette/pull/1739) [`423c166`](https://github.com/ivov/lisette/commit/423c166a0f68d6298ce93fd72401a7616a69ec15)
- test: compare aliased Go by syntax tree [#1738](https://github.com/ivov/lisette/pull/1738) [`098db62`](https://github.com/ivov/lisette/commit/098db62cc62bcbcff1e3c142d97782f961b0bc82)
- refactor: move value conversions out of emit callsites [#1734](https://github.com/ivov/lisette/pull/1734) [`5b7d558`](https://github.com/ivov/lisette/commit/5b7d5589706e0c0333ca177f07fde6beace64cff)
- ci: consolidate nightly findings into one issue [#1733](https://github.com/ivov/lisette/pull/1733) [`cf359f1`](https://github.com/ivov/lisette/commit/cf359f16f7e4d437db707e4d103273084d0c8571)
- refactor: enforce structure in emit crate [#1732](https://github.com/ivov/lisette/pull/1732) [`6d1ccc5`](https://github.com/ivov/lisette/commit/6d1ccc576f3b3252a2488e8df7fb99dc5d08a3dd)
- ci: speed up Go rejection tests [#1729](https://github.com/ivov/lisette/pull/1729) [`b379c93`](https://github.com/ivov/lisette/commit/b379c93b50405fd9af40a0537514a4e6c85480d1)
- ci: reformat fuzz run report [#1727](https://github.com/ivov/lisette/pull/1727) [`65f1856`](https://github.com/ivov/lisette/commit/65f1856391d3d77eeccdc530a46f0b2b84b4255e)
- test: reorganize tests into groups by prefix [#1724](https://github.com/ivov/lisette/pull/1724) [`993ccbf`](https://github.com/ivov/lisette/commit/993ccbf6e94d0ad85e78864aa971496d210f0d23)
- refactor: centralize Go type decisions in emit [#1721](https://github.com/ivov/lisette/pull/1721) [`bd2f25f`](https://github.com/ivov/lisette/commit/bd2f25f7974d0fbad6255373e5e42559aab7a85e)
- ci: run satellite lints in their own job [#1719](https://github.com/ivov/lisette/pull/1719) [`d63192e`](https://github.com/ivov/lisette/commit/d63192eaa07efdea204103f0711c59cc4c4bce62)
- refactor: remove fact derivation from emit [#1718](https://github.com/ivov/lisette/pull/1718) [`47da55f`](https://github.com/ivov/lisette/commit/47da55fa305dac01749b51bd1a00108fd24b976c)
- refactor: tidy emit crate [#1716](https://github.com/ivov/lisette/pull/1716) [`d71b5ad`](https://github.com/ivov/lisette/commit/d71b5ad929e696e9180ba0a5f8f2586bf4234f49)
- refactor: record remaining emit choices in checker [#1714](https://github.com/ivov/lisette/pull/1714) [`56e626b`](https://github.com/ivov/lisette/commit/56e626b58f0000977724ceaac1d1f291ade98ce7)
- refactor: record implicit conversions and method choices in checker [#1713](https://github.com/ivov/lisette/pull/1713) [`42c3e11`](https://github.com/ivov/lisette/commit/42c3e11446bf9b123e14dc6aa728f1e1a1c8ed3b)
- chore: update `infer` fuzz target [#1712](https://github.com/ivov/lisette/pull/1712) [`f3f4f0b`](https://github.com/ivov/lisette/commit/f3f4f0b00a512a8d4a2a6cd9c04eeb1e4f6b3358)
- refactor: record checker results for emit [#1710](https://github.com/ivov/lisette/pull/1710) [`16ead62`](https://github.com/ivov/lisette/commit/16ead620f3e875ac09459c531262f7e9554874f5)
- refactor: deduplicate logic across checker and emit [#1708](https://github.com/ivov/lisette/pull/1708) [`0b499bb`](https://github.com/ivov/lisette/commit/0b499bb0d7db0d62f4f8948663e5cbbac81997b8)


## [0.13.1](https://github.com/ivov/lisette/compare/lisette-v0.13.0...lisette-v0.13.1) - 2026-11-15

### Features

- feat: full IDE features in playground [#1701](https://github.com/ivov/lisette/pull/1701) [`66391a7`](https://github.com/ivov/lisette/commit/66391a71dd20f33bbe93a12173545e613730660b)
- feat: expression-level sourcemap positions [#1681](https://github.com/ivov/lisette/pull/1681) [`75a2258`](https://github.com/ivov/lisette/commit/75a2258b9174dc9fbb399729ad9ce8d8f6008eae)
- feat: idiomatic Go for shadowed locals and error variables [#1680](https://github.com/ivov/lisette/pull/1680) [`2bbf751`](https://github.com/ivov/lisette/commit/2bbf7515cffb24517f365972f8cc8f57adb33b4c)
- feat: idiomatic Go for methods called on `Ref` parameters [#1679](https://github.com/ivov/lisette/pull/1679) [`37b748e`](https://github.com/ivov/lisette/commit/37b748e1ee27ad00447b318cc5fb7511655b83d9)
- feat: idiomatic Go for short-circuit right operands [#1678](https://github.com/ivov/lisette/pull/1678) [`c303f00`](https://github.com/ivov/lisette/commit/c303f00aa9d3770e0f6c2b9114aae4e23c019506)
- feat: idiomatic Go for calls in `match` guards [#1676](https://github.com/ivov/lisette/pull/1676) [`d1476dc`](https://github.com/ivov/lisette/commit/d1476dce414493599af500b733c151b4a9d1d24b)
- feat: idiomatic Go for closures ending in a statement [#1675](https://github.com/ivov/lisette/pull/1675) [`1e74bf5`](https://github.com/ivov/lisette/commit/1e74bf552f6122294279ee2a8ea1fdfdec24b313)
- feat: idiomatic Go for test handle names [#1674](https://github.com/ivov/lisette/pull/1674) [`72f95ce`](https://github.com/ivov/lisette/commit/72f95ce4e540ad3cbdc1a7117143a121e454b1aa)
- feat: idiomatic Go for `*new(T)` zero values [#1673](https://github.com/ivov/lisette/pull/1673) [`6bce745`](https://github.com/ivov/lisette/commit/6bce745f5a0d6c087526e59da5f24a1340731705)
- feat: idiomatic Go for empty `match` receives in `select` [#1672](https://github.com/ivov/lisette/pull/1672) [`bd32b2a`](https://github.com/ivov/lisette/commit/bd32b2a2ddc43e374477bd6993cf71c0c891b625)
- feat: idiomatic Go for escaped local names [#1671](https://github.com/ivov/lisette/pull/1671) [`255951c`](https://github.com/ivov/lisette/commit/255951c1aa48fdaf945cf91cdc606a8343c01ac2)
- feat: idiomatic Go for `Partial` matches on Go calls [#1670](https://github.com/ivov/lisette/pull/1670) [`e54db68`](https://github.com/ivov/lisette/commit/e54db6874003e493970ab379ba7899a3855d00be)
- feat: diagnostic for redundant `_` in pipelines [#1669](https://github.com/ivov/lisette/pull/1669) [`36ad20a`](https://github.com/ivov/lisette/commit/36ad20a3d350d2493e6c2bd954d90bf5b97d1096)
- feat: idiomatic Go for local names [#1665](https://github.com/ivov/lisette/pull/1665) [`f7daa45`](https://github.com/ivov/lisette/commit/f7daa458e8c108521ca2e2456854e5b3a8af7ab1)
- feat: idiomatic Go for associated functions [#1663](https://github.com/ivov/lisette/pull/1663) [`8a266d5`](https://github.com/ivov/lisette/commit/8a266d5a8a6b3d80c7ae5ebb854ccef9a1abeb58)
- feat: stack long labels for type mismatch diagnostics [#1661](https://github.com/ivov/lisette/pull/1661) [`264b4e4`](https://github.com/ivov/lisette/commit/264b4e42a3518883ca741cccffc41d2830884c69)
- feat: idiomatic Go for field assignments through references [#1662](https://github.com/ivov/lisette/pull/1662) [`70efd01`](https://github.com/ivov/lisette/commit/70efd01a844c5c72824350de335ab1b8a2da30bc)
- feat: idiomatic Go for function values in slice loops [#1657](https://github.com/ivov/lisette/pull/1657) [`2136b99`](https://github.com/ivov/lisette/commit/2136b99d527c7e4205a017d14aa3e1c29255bda8)
- feat: idiomatic Go for `match` arms that exit early [#1653](https://github.com/ivov/lisette/pull/1653) [`8a5939f`](https://github.com/ivov/lisette/commit/8a5939f2308be63c710d8b93ec3db86b297cb3d1)
- feat: idiomatic Go for doc comment names [#1650](https://github.com/ivov/lisette/pull/1650) [`28a88ef`](https://github.com/ivov/lisette/commit/28a88efc1aa972f11331daf2c34c49487ac5de0e)
- feat: idiomatic Go for `unwrap_or` on slices [#1651](https://github.com/ivov/lisette/pull/1651) [`8bb2d32`](https://github.com/ivov/lisette/commit/8bb2d3246625b84acfc875ffaf28e915a9d98a97)
- feat: idiomatic Go for numbered temp names [#1649](https://github.com/ivov/lisette/pull/1649) [`585857c`](https://github.com/ivov/lisette/commit/585857cbea93a43b0c203bc3eda1ffd5defc56b3)
- feat: idiomatic Go for import blocks [#1648](https://github.com/ivov/lisette/pull/1648) [`6064b10`](https://github.com/ivov/lisette/commit/6064b10bc867ea2910958e56441ae1bee61a45c4)
- feat: idiomatic Go for `map_err` on tagged results [#1645](https://github.com/ivov/lisette/pull/1645) [`0d777a5`](https://github.com/ivov/lisette/commit/0d777a571cdadc22451c126ae3c1ba666237121a)

### Fixes

- fix: keep unused Go modules out of `lisette.toml` [#1700](https://github.com/ivov/lisette/pull/1700) [`9f97514`](https://github.com/ivov/lisette/commit/9f975143fff37284cbf618bf21959320f6681dc4)
- fix: stop LSP rename from breaking shorthand struct fields [#1699](https://github.com/ivov/lisette/pull/1699) [`33c77d9`](https://github.com/ivov/lisette/commit/33c77d9b2c8a1004f29d372f56f03595404d5ede)
- fix: display unit as `()` instead of `{}` [#1698](https://github.com/ivov/lisette/pull/1698) [`b6fa2bf`](https://github.com/ivov/lisette/commit/b6fa2bf54f6bc3208135db30dc61fe4607ee71ef)
- fix: UX papercuts in diagnostics, build cache, and emitted Go [#1696](https://github.com/ivov/lisette/pull/1696) [`af90c24`](https://github.com/ivov/lisette/commit/af90c2476a690cac8e9314980d7495ed2e6a0ee9)
- fix: retry guard for each matching or-pattern alternative [#1690](https://github.com/ivov/lisette/pull/1690) [`8065564`](https://github.com/ivov/lisette/commit/80655647b31d7842fdc5173475b03b366f6b2917)
- fix: treat nullable Go package vars like nullable Go fields [#1687](https://github.com/ivov/lisette/pull/1687) [`409e549`](https://github.com/ivov/lisette/commit/409e5493552ea220c88fc8ef0255a1aaa9b21991)
- fix: reject unsupported Go symbols with a reason [#1684](https://github.com/ivov/lisette/pull/1684) [`026bc56`](https://github.com/ivov/lisette/commit/026bc56981d708d8a8b8f954b82781ec0945bc13)
- fix: anchor `assert` statements at their own line [#1682](https://github.com/ivov/lisette/pull/1682) [`b03a96d`](https://github.com/ivov/lisette/commit/b03a96dd21e588cd2cee712d51d46c447475dd70)
- fix: prevent sourcemap line drift for multiline Go output [#1667](https://github.com/ivov/lisette/pull/1667) [`e91814b`](https://github.com/ivov/lisette/commit/e91814b51fd51d506b92d5cfa506e86fc6d54f3e)
- fix: align nil channel semantics with Go [#1656](https://github.com/ivov/lisette/pull/1656) [`0772516`](https://github.com/ivov/lisette/commit/07725168cefb08cbb87904dd1f0660d08fb5f819)
- fix: restore `t.run` subtests [#1655](https://github.com/ivov/lisette/pull/1655) [`345d282`](https://github.com/ivov/lisette/commit/345d282e84731aaf65992b518144171ba47efa54)
- fix: anchor test panics at their panic line [#1654](https://github.com/ivov/lisette/pull/1654) [`4c33d8f`](https://github.com/ivov/lisette/commit/4c33d8f1af33bb726c85de92df44c54eeafccccd)
- fix: expand `Option` aliases at Go boundaries [#1647](https://github.com/ivov/lisette/pull/1647) [`f298bd2`](https://github.com/ivov/lisette/commit/f298bd2dec9bf036034846af54ce5f65fdc6d298)

### Internals

- docs: improve search indexing of site [#1697](https://github.com/ivov/lisette/pull/1697) [`d011d90`](https://github.com/ivov/lisette/commit/d011d901fe63f08ad4d36251d9ca7c0b109e15b4)
- test: skip snapshot programs importing non-stdlib Go packages [#1695](https://github.com/ivov/lisette/pull/1695) [`3b14737`](https://github.com/ivov/lisette/commit/3b1473782e90a042b70278905e0691797ff6103e)
- refactor: revamp diagnostics copy [#1692](https://github.com/ivov/lisette/pull/1692) [`3ed0487`](https://github.com/ivov/lisette/commit/3ed0487244663b27a515cb4a79170cdd06a57e65)
- docs: clarify wording and examples [#1691](https://github.com/ivov/lisette/pull/1691) [`1de8837`](https://github.com/ivov/lisette/commit/1de8837932d6fa857c0e0c64ceae2e1f9eed653b)
- chore: mark more third-party Go lib vars as non-nilable [#1689](https://github.com/ivov/lisette/pull/1689) [`4d2181a`](https://github.com/ivov/lisette/commit/4d2181a00c7a82e6a34d588e873c169eb2a0880c)
- docs: lazy-load older changelog releases [#1688](https://github.com/ivov/lisette/pull/1688) [`3e2c06d`](https://github.com/ivov/lisette/commit/3e2c06db9a67bc9c92042a0252efa9b45be6a7ce)
- chore: upgrade `toml_edit` to 0.25 [#1686](https://github.com/ivov/lisette/pull/1686) [`1dcccdd`](https://github.com/ivov/lisette/commit/1dcccdd3464d41545b1291c1e555682429ea39e6)
- perf: reduce memory of write analysis in Go bindings [#1685](https://github.com/ivov/lisette/pull/1685) [`dbc5669`](https://github.com/ivov/lisette/commit/dbc5669be1f47d64a261396a60b13ea49db614b9)
- perf: speed up write analysis in Go bindings [#1683](https://github.com/ivov/lisette/pull/1683) [`7c7c012`](https://github.com/ivov/lisette/commit/7c7c012710416b31c154e622a39acdbc2789f155)
- refactor: render statements without intermediate expression strings [#1677](https://github.com/ivov/lisette/pull/1677) [`964c92b`](https://github.com/ivov/lisette/commit/964c92b25059fbc68945270c4546a2d37506d2a6)
- chore: remove unused `ecow` dependency from playground [#1668](https://github.com/ivov/lisette/pull/1668) [`8c421b3`](https://github.com/ivov/lisette/commit/8c421b3183700f106e35ccfe98be5438badd5099)
- refactor: record span of `_` arms in `select` [#1666](https://github.com/ivov/lisette/pull/1666) [`df539dd`](https://github.com/ivov/lisette/commit/df539ddbd841a3914c71bcb4299eb6ea40b8543a)
- chore: upgrade Rust toolchain to 1.99 [#1664](https://github.com/ivov/lisette/pull/1664) [`1b140ff`](https://github.com/ivov/lisette/commit/1b140ff88c0e9165eef5d082e9855323a771db90)
- refactor: polish diagnostic help and spans [#1660](https://github.com/ivov/lisette/pull/1660) [`fd40f0d`](https://github.com/ivov/lisette/commit/fd40f0de425505c2e7ee27a0994a505f12f421af)
- refactor: simplify semantics state and inference [#1659](https://github.com/ivov/lisette/pull/1659) [`3df90b4`](https://github.com/ivov/lisette/commit/3df90b48d5e926492bc1edd4041ddca08f18b94a)
- refactor: simplify emit state and lowering [#1658](https://github.com/ivov/lisette/pull/1658) [`1f6ef72`](https://github.com/ivov/lisette/commit/1f6ef724dc246561615fdbe4fb39863468bb8b55)


## [0.13.0](https://github.com/ivov/lisette/compare/lisette-v0.12.5...lisette-v0.13.0) - 2026-11-09

### Features

- feat: add `_` placeholder to choose position of piped value [#1628](https://github.com/ivov/lisette/pull/1628) [`79e2c00`](https://github.com/ivov/lisette/commit/79e2c005dfedf9f5780dace9e0129b2219fc9f11)
- feat: idiomatic Go for `if` and `match` branches that exit early [#1626](https://github.com/ivov/lisette/pull/1626) [`dfda91a`](https://github.com/ivov/lisette/commit/dfda91ac74722f1b4646fa56679a981160b0d1d2)
- feat: idiomatic Go for struct updates and rebinds [#1624](https://github.com/ivov/lisette/pull/1624) [`fd4d035`](https://github.com/ivov/lisette/commit/fd4d0356d49d4f796627503b2f8e2842448ff2c3)
- feat: idiomatic Go for `&&` in `if` conditions without an `else` [#1621](https://github.com/ivov/lisette/pull/1621) [`abf7d40`](https://github.com/ivov/lisette/commit/abf7d40a2a019204e025c2a889288812498cadf5)
- feat: idiomatic Go for named functions passed as Go callbacks [#1619](https://github.com/ivov/lisette/pull/1619) [`4e13fbc`](https://github.com/ivov/lisette/commit/4e13fbc00b3215bf7c933484cabf3dc3c0187983)
- feat: idiomatic Go for f-strings in fields and call arguments [#1617](https://github.com/ivov/lisette/pull/1617) [`90cec46`](https://github.com/ivov/lisette/commit/90cec46c80e411da0593afea575ce77cd4786dfb)
- feat: idiomatic Go for comma-ok calls used as `Option` values [#1616](https://github.com/ivov/lisette/pull/1616) [`60ea1b4`](https://github.com/ivov/lisette/commit/60ea1b462161c685f691312e21a0db10a5fb662d)
- feat: idiomatic Go for `is_empty` on strings [#1615](https://github.com/ivov/lisette/pull/1615) [`c486c93`](https://github.com/ivov/lisette/commit/c486c933369a85136c202955117e0d6931a381f5)

### Fixes

- fix!: sound Go bindings for nil visitor nodes and proxy URLs [#1640](https://github.com/ivov/lisette/pull/1640) [`5f76363`](https://github.com/ivov/lisette/commit/5f76363e7fed5e28e30f716500828808cd47ca65)
- fix: reject bool ordering and field reads through nested refs [#1639](https://github.com/ivov/lisette/pull/1639) [`8253008`](https://github.com/ivov/lisette/commit/8253008a6b4e890df61fad565072ae55a3c6c0ef)
- fix!: align function alias semantics with Go [#1636](https://github.com/ivov/lisette/pull/1636) [`480274f`](https://github.com/ivov/lisette/commit/480274fa45ce21417532060a334dd67f2713e491)
- fix: UX papercuts in diagnostics, number literals, and formatting [#1633](https://github.com/ivov/lisette/pull/1633) [`1981bd4`](https://github.com/ivov/lisette/commit/1981bd48ca596d10c5ed9fceb76da2c78043fa6e)
- fix!: sound Go bindings for writes through interface method calls [#1630](https://github.com/ivov/lisette/pull/1630) [`3329f32`](https://github.com/ivov/lisette/commit/3329f32f0b6d21ea9c939497b35e56eb8f6c6225)
- fix!: sound Go bindings for writes through arguments and receivers [#1625](https://github.com/ivov/lisette/pull/1625) [`9ea4b8e`](https://github.com/ivov/lisette/commit/9ea4b8e8a87f901663a34ef5cf4b6bee260a3bf5)
- fix: allow writes to fresh slices from stdlib functions [#1623](https://github.com/ivov/lisette/pull/1623) [`5110f33`](https://github.com/ivov/lisette/commit/5110f335e8dcfd13ef2eded34bb7b1792481b399)
- fix: stop double-wrapping callbacks typed as aliases of Go fn types [#1622](https://github.com/ivov/lisette/pull/1622) [`583672b`](https://github.com/ivov/lisette/commit/583672bebb0aa00b20df655ce2958923f69ff978)
- fix!: sound Go bindings for unproven nilness [#1618](https://github.com/ivov/lisette/pull/1618) [`1440a83`](https://github.com/ivov/lisette/commit/1440a83916218f481e8873019c89265a41260522)
- fix!: sound Go bindings for trailing bools in third-party modules [#1614](https://github.com/ivov/lisette/pull/1614) [`ea1dfb7`](https://github.com/ivov/lisette/commit/ea1dfb786f9487e4b7573352d557b24b53d771d9)
- fix: satisfy Go interfaces whose methods name internal package types [#1605](https://github.com/ivov/lisette/pull/1605) [`e592964`](https://github.com/ivov/lisette/commit/e592964090ed637104820824fbcc165719623ba8)
- fix!: sound Go bindings for constant types [#1604](https://github.com/ivov/lisette/pull/1604) [`044673d`](https://github.com/ivov/lisette/commit/044673d26b2fc7a07ad0cc3e8496d0c3c48ccd6a)
- fix: avoid unused imports from omitted autofill fields [#1602](https://github.com/ivov/lisette/pull/1602) [`94242fc`](https://github.com/ivov/lisette/commit/94242fc966e12a3fd1b2d82d4407898c845fa04d)
- fix!: sound Go bindings for nil in function and channel parameters [#1599](https://github.com/ivov/lisette/pull/1599) [`c244824`](https://github.com/ivov/lisette/commit/c2448245b30ed4d3536f0da26807a016076488b2)
- fix: wrap callbacks in `Some` for named Go function types [#1598](https://github.com/ivov/lisette/pull/1598) [`acf49ac`](https://github.com/ivov/lisette/commit/acf49aca91625c0f54a1f4dad18af18998ee3d45)
- fix!: sound Go bindings for values with a trailing bool [#1597](https://github.com/ivov/lisette/pull/1597) [`2cbd650`](https://github.com/ivov/lisette/commit/2cbd650f2fbdb1a630a958e9270620b5aaaf3dac)
- fix!: sound Go bindings for nil in method results [#1596](https://github.com/ivov/lisette/pull/1596) [`52edcc1`](https://github.com/ivov/lisette/commit/52edcc1e2394009cfa1e48ab08bdc73153ce354e)
- fix!: sound Go bindings for nil in interface parameters [#1594](https://github.com/ivov/lisette/pull/1594) [`5c47b35`](https://github.com/ivov/lisette/commit/5c47b3542891cd257844f58ce334afa57e7e810f)

### Internals

- chore: move macOS release builds to `macos-15` [#1643](https://github.com/ivov/lisette/pull/1643) [`dc7e22b`](https://github.com/ivov/lisette/commit/dc7e22b3b8a214baf9d368049b78b927a47cbbb8)
- chore: add helptext for `Option` use on `(T, bool)` values [#1642](https://github.com/ivov/lisette/pull/1642) [`a7eb2cf`](https://github.com/ivov/lisette/commit/a7eb2cf8736e26ed85468a5ecd1009e7c73c45b0)
- chore: pin `CSTNode.ChildByFieldName` in `capp-parse` to `Option` [#1641](https://github.com/ivov/lisette/pull/1641) [`7bd01a0`](https://github.com/ivov/lisette/commit/7bd01a0d53829e23d7024414d381c069e4d695c2)
- refactor: propagate error types through inference [#1637](https://github.com/ivov/lisette/pull/1637) [`68652fb`](https://github.com/ivov/lisette/commit/68652fb208c418cedc53151b79855ce5b961d61b)
- chore: deny `clippy::map_err_ignore` [#1635](https://github.com/ivov/lisette/pull/1635) [`6e03add`](https://github.com/ivov/lisette/commit/6e03add94d9755777532e759c0d739284a755e44)
- chore: bump `actions/cache` and `setup-just` [#1634](https://github.com/ivov/lisette/pull/1634) [`f2e6455`](https://github.com/ivov/lisette/commit/f2e64552789d2a2cc73acfd041cb4bf14e117105)
- chore: bump `cargo-shear` and `install-action` [#1631](https://github.com/ivov/lisette/pull/1631) [`c13daee`](https://github.com/ivov/lisette/commit/c13daee795ef253e0cc1347e56f0af99ee8c55e4)
- docs: polish reference examples and callouts [#1629](https://github.com/ivov/lisette/pull/1629) [`451447c`](https://github.com/ivov/lisette/commit/451447c895a0b83c837a3a2bb1861ad40b26e23c)
- refactor: locate signature help parameter by source tokens [#1627](https://github.com/ivov/lisette/pull/1627) [`a9a6845`](https://github.com/ivov/lisette/commit/a9a68450e1f4feffcdb88c196834ffc4f6deaf81)
- chore: refine helptext in diagnostics [#1612](https://github.com/ivov/lisette/pull/1612) [`2036dbe`](https://github.com/ivov/lisette/commit/2036dbeb07aafcb70b82e20979e6fd2bb2cae759)
- docs: tighten prose in intro and language reference [#1611](https://github.com/ivov/lisette/pull/1611) [`bb86cba`](https://github.com/ivov/lisette/commit/bb86cba882f7c69074414991cc4ff9af955cb59a)
- perf: parse only imports when scanning sources for typedefs [#1609](https://github.com/ivov/lisette/pull/1609) [`121e5ea`](https://github.com/ivov/lisette/commit/121e5eaddac4a0c7818ed4777cfdbdde2df0a786)
- perf: free spent syntax trees on background thread after compile [#1608](https://github.com/ivov/lisette/pull/1608) [`618287f`](https://github.com/ivov/lisette/commit/618287f6250f5906ef1f8351dbeaeaf4f4ebe81a)
- perf: keep stdlib cache across projects and decode it per package [#1607](https://github.com/ivov/lisette/pull/1607) [`f1e79a8`](https://github.com/ivov/lisette/commit/f1e79a8929a42a773e158abba11d554507ad82ec)
- perf: reuse stdlib cache for Go imports of third-party typedefs [#1606](https://github.com/ivov/lisette/pull/1606) [`c805f85`](https://github.com/ivov/lisette/commit/c805f85c41d2359afaddb5ce216f41553409506b)
- refactor: derive type imports from final emit tree [#1603](https://github.com/ivov/lisette/pull/1603) [`e349727`](https://github.com/ivov/lisette/commit/e349727c91522b694ea1c6ed83796919a1ff0b1b)


## [0.12.5](https://github.com/ivov/lisette/compare/lisette-v0.12.4...lisette-v0.12.5) - 2026-10-23

### Features

- feat: diagnostic for discarded lambdas [#1592](https://github.com/ivov/lisette/pull/1592) [`77c786b`](https://github.com/ivov/lisette/commit/77c786b5b9bef58b09cd1106ec867816b9996fe4)
- feat: idiomatic Go for guarded match fallbacks [#1589](https://github.com/ivov/lisette/pull/1589) [`e884659`](https://github.com/ivov/lisette/commit/e88465902a663590d0aee1fed892a91233e8310e)
- feat: idiomatic Go for tail propagation of tagged results [#1585](https://github.com/ivov/lisette/pull/1585) [`87b2466`](https://github.com/ivov/lisette/commit/87b24663d65d0782aa14b2251a5b716ddcb86226)
- feat: idiomatic Go for or-patterns as `switch` cases [#1583](https://github.com/ivov/lisette/pull/1583) [`bca59cf`](https://github.com/ivov/lisette/commit/bca59cf802eed5a089f9d91f3892d159f4fd2219)
- feat: idiomatic Go for call receivers of Go value-receiver methods [#1581](https://github.com/ivov/lisette/pull/1581) [`3ce3acb`](https://github.com/ivov/lisette/commit/3ce3acb037ee21d1e0a497dac6604a8d34736804)
- feat: idiomatic Go for `Channel.split` bindings [#1580](https://github.com/ivov/lisette/pull/1580) [`29b6b85`](https://github.com/ivov/lisette/commit/29b6b85e3d262fdd7a3745d0158bc2ee014e0f2f)
- feat: idiomatic Go for slice capacity clips before `append` [#1579](https://github.com/ivov/lisette/pull/1579) [`25ef48b`](https://github.com/ivov/lisette/commit/25ef48ba8207c667d954330e841a2d9593f15e04)
- feat: idiomatic Go for adapted functions and closures [#1578](https://github.com/ivov/lisette/pull/1578) [`40e179a`](https://github.com/ivov/lisette/commit/40e179a062ca0b70bd6c46a4f23295aebac09983)
- feat: adapt integer literal expressions to destination type [#1577](https://github.com/ivov/lisette/pull/1577) [`c9e35a7`](https://github.com/ivov/lisette/commit/c9e35a74af0fd1d3d1e406aa3eb04df015f6ac13)
- feat: idiomatic Go for closures in nullable Go function fields [#1576](https://github.com/ivov/lisette/pull/1576) [`d1a1d06`](https://github.com/ivov/lisette/commit/d1a1d068a380db766228929927800813d7974266)
- feat: idiomatic Go for enum variants named through their package [#1575](https://github.com/ivov/lisette/pull/1575) [`55bbbcd`](https://github.com/ivov/lisette/commit/55bbbcd322473fbef520558276233a35fab4278d)
- feat: diagnostic for unreachable `Partial.Err` on Go calls [#1555](https://github.com/ivov/lisette/pull/1555) [`3b1f267`](https://github.com/ivov/lisette/commit/3b1f267a9748ecdaf4bca888613db6a1323a4623)

### Fixes

- fix: skip unused `const` that names a pruned function [#1591](https://github.com/ivov/lisette/pull/1591) [`6356e7f`](https://github.com/ivov/lisette/commit/6356e7f43fe23b2af3421834be00cbcf190255f2)
- fix: reject overflowing literals inside negated expressions [#1590](https://github.com/ivov/lisette/pull/1590) [`6e02cbc`](https://github.com/ivov/lisette/commit/6e02cbcad81d964542c47071621884ee17401fed)
- fix: bridge function values passed to Go pointer option callbacks [#1588](https://github.com/ivov/lisette/pull/1588) [`65e9ecc`](https://github.com/ivov/lisette/commit/65e9ecc33cbe7dfa91564eb6e6e3e18881451d1d)
- fix: allow `panic` at end of lambda bodies [#1586](https://github.com/ivov/lisette/pull/1586) [`8e946e7`](https://github.com/ivov/lisette/commit/8e946e7c1480c50083bd700e2fccf588c20fdd59)
- fix: UX papercuts in diagnostics, sourcemap paths, and `lis add` [#1584](https://github.com/ivov/lisette/pull/1584) [`73e3d40`](https://github.com/ivov/lisette/commit/73e3d405d093e11810553e0897721c1cb5e798a0)
- fix: skip unused imports for omitted `None` fields in emitted Go [#1574](https://github.com/ivov/lisette/pull/1574) [`b30a9ca`](https://github.com/ivov/lisette/commit/b30a9ca049a02e54a218c14ff76ee1053c7a3215)
- fix: stop program when `lis run` is stopped on unix [#1573](https://github.com/ivov/lisette/pull/1573) [`a7493c0`](https://github.com/ivov/lisette/commit/a7493c0b80d149f9bc8d34f36be87be777616611)
- fix: include additional type metadata in Go bindings [#1572](https://github.com/ivov/lisette/pull/1572) [`bdbc6bf`](https://github.com/ivov/lisette/commit/bdbc6bff3b0b8031cf690593c955ec10a2795dae)
- fix: resolve member access on Go types and writable embeds [#1571](https://github.com/ivov/lisette/pull/1571) [`c99eb83`](https://github.com/ivov/lisette/commit/c99eb8314959cea3f3feb21cc64787eaca38c7cd)
- fix: detect overflow in arithmetic on named constants [#1570](https://github.com/ivov/lisette/pull/1570) [`a43c323`](https://github.com/ivov/lisette/commit/a43c32326fc71be011417eceb5c76e57a1a5d2fa)
- fix: handle writes into Go pointer slice and array fields [#1569](https://github.com/ivov/lisette/pull/1569) [`1e45bbd`](https://github.com/ivov/lisette/commit/1e45bbdd885b55fb601d3428b3bd00773d782445)
- fix: resolve type aliases in edge cases [#1568](https://github.com/ivov/lisette/pull/1568) [`e3d2ca7`](https://github.com/ivov/lisette/commit/e3d2ca76c0d1cdc9cbc2461579fa63611e7174de)
- fix: keep declared type of `try` and `recover` blocks that panic [#1567](https://github.com/ivov/lisette/pull/1567) [`2c904bb`](https://github.com/ivov/lisette/commit/2c904bb5dabcb68c2791b2d68ad66372d8271299)
- fix: preserve Go return types of methods named in generic interfaces [#1566](https://github.com/ivov/lisette/pull/1566) [`fba730c`](https://github.com/ivov/lisette/commit/fba730c5628e23c814fe686da2e52d9823144005)
- fix: run interface conformance checks on `as` casts [#1565](https://github.com/ivov/lisette/pull/1565) [`c4b2b25`](https://github.com/ivov/lisette/commit/c4b2b25e92c17c5d76829cbd0e0cde1e60d12b3d)
- fix: convert function in a block to annotated `let` type [#1564](https://github.com/ivov/lisette/pull/1564) [`8a3c52e`](https://github.com/ivov/lisette/commit/8a3c52ed7d339d1c5a95c3e3e0528a613ff94a69)
- fix: resolve type aliases in unit checks and array widening [#1562](https://github.com/ivov/lisette/pull/1562) [`2c135db`](https://github.com/ivov/lisette/commit/2c135dbaec234f867eb7ac1bd0ea87bbbaff1d05)
- fix: allow `fold` callback parameter to reuse a captured name [#1561](https://github.com/ivov/lisette/pull/1561) [`a74a860`](https://github.com/ivov/lisette/commit/a74a860e30c5c49e76b45f167a70a24cbbca2618)
- fix: convert block and loop values to annotated `let` type [#1560](https://github.com/ivov/lisette/pull/1560) [`908db86`](https://github.com/ivov/lisette/commit/908db8608630f6b524e54e5643f1c3bb8604efaa)
- fix: start diagnostic spans for index and `.*` at receiver [#1559](https://github.com/ivov/lisette/pull/1559) [`1e4e963`](https://github.com/ivov/lisette/commit/1e4e963169d0d3148d72534abf31e0fcc173aea7)
- fix: iterate referenced collection in loops over a reference [#1558](https://github.com/ivov/lisette/pull/1558) [`c5db3dc`](https://github.com/ivov/lisette/commit/c5db3dc6c63f94549696af18b6d399646f5260d5)
- fix: keep function value layouts through containers and `any` [#1553](https://github.com/ivov/lisette/pull/1553) [`e280484`](https://github.com/ivov/lisette/commit/e280484eefd6704751c223a87ad53581e740c427)
- fix: prevent slice aliasing on zero growth [#1547](https://github.com/ivov/lisette/pull/1547) [`5fb831c`](https://github.com/ivov/lisette/commit/5fb831c39f95858ca9a179902cfcad876eaa52cc)
- fix: separate struct field keys from locals [#1545](https://github.com/ivov/lisette/pull/1545) [`8155fce`](https://github.com/ivov/lisette/commit/8155fcef4402de86e0722b367fdcd8894c631aae)

### Internals

- chore: rebuild playground [#1593](https://github.com/ivov/lisette/pull/1593) [`692b269`](https://github.com/ivov/lisette/commit/692b269903511af20a040caf0695ea037c0770f6)
- docs: replace inline favicon on home page with linked file [#1587](https://github.com/ivov/lisette/pull/1587) [`fec2910`](https://github.com/ivov/lisette/commit/fec2910c8e2376d58b1731c6cc6e644827984ebb)
- chore: remove early preview notice from test runner [#1582](https://github.com/ivov/lisette/pull/1582) [`d6b5918`](https://github.com/ivov/lisette/commit/d6b59183c804f9ae19ed66147dec6d362f74ff44)
- test: add nightly rewrite suite [#1563](https://github.com/ivov/lisette/pull/1563) [`b104b9a`](https://github.com/ivov/lisette/commit/b104b9a45af9cae66ea9240c94ae04e93930559f)
- perf: format Go output in batches on macOS to speed up cold builds [#1557](https://github.com/ivov/lisette/pull/1557) [`9b85ec8`](https://github.com/ivov/lisette/commit/9b85ec82482e63e3ffe9c82431d0d02172ee44f0)
- refactor: drop import lookup cache and type parameter indices [#1556](https://github.com/ivov/lisette/pull/1556) [`5839b1b`](https://github.com/ivov/lisette/commit/5839b1bdb621a0a110cadac07a5d1e1a8efb5ef9)
- perf: compact collections for analysis facts and scopes [#1554](https://github.com/ivov/lisette/pull/1554) [`93cf76c`](https://github.com/ivov/lisette/commit/93cf76ca3fe9c52fcbf3c6bbb56448fcee051b5e)
- refactor: track every emitted Go local by ID [#1552](https://github.com/ivov/lisette/pull/1552) [`9d1b463`](https://github.com/ivov/lisette/commit/9d1b46323b9279e6fcc3d2c2c6e3612db482ff43)
- refactor: plan tagged function adapters from declared slot layouts [#1551](https://github.com/ivov/lisette/pull/1551) [`c918ffb`](https://github.com/ivov/lisette/commit/c918ffbb6abea5aa20a7963c31203c6d2a2278d3)
- perf: build `cargo install lisette` with dist profile settings [#1550](https://github.com/ivov/lisette/pull/1550) [`bb8c0eb`](https://github.com/ivov/lisette/commit/bb8c0eb0270fb77c69b5df86949692814869b3c8)


## [0.12.4](https://github.com/ivov/lisette/compare/lisette-v0.12.3...lisette-v0.12.4) - 2026-10-11

### Features

- feat: idiomatic Go for struct update copies [#1530](https://github.com/ivov/lisette/pull/1530) [`76ca217`](https://github.com/ivov/lisette/commit/76ca217f6fd23a1318f2f876daba20ae05c88662)
- feat: idiomatic Go for nullable Go fields in patterns [#1529](https://github.com/ivov/lisette/pull/1529) [`b2de03d`](https://github.com/ivov/lisette/commit/b2de03d8eca216554aa9e1127cbe59f4c338a7c4)
- feat: idiomatic Go for returning a Go error call [#1528](https://github.com/ivov/lisette/pull/1528) [`37c46a9`](https://github.com/ivov/lisette/commit/37c46a91486883909dd99d4794b7161e20128bd3)
- feat: idiomatic Go for range slices spread into append [#1527](https://github.com/ivov/lisette/pull/1527) [`7ae4689`](https://github.com/ivov/lisette/commit/7ae4689839e61645caf05616ae2eee686f33aa06)
- feat: idiomatic Go for patterns on a propagated payload [#1526](https://github.com/ivov/lisette/pull/1526) [`c427253`](https://github.com/ivov/lisette/commit/c427253d6009b2f6b37048dac5770d3904218c5f)
- feat: idiomatic Go for empty wildcard arms in a switch [#1525](https://github.com/ivov/lisette/pull/1525) [`6e12ff6`](https://github.com/ivov/lisette/commit/6e12ff6473bcc4ffb4a22bfb21937bb5e1cfe35e)
- feat: idiomatic Go for map loops over field paths [#1524](https://github.com/ivov/lisette/pull/1524) [`24dc4c1`](https://github.com/ivov/lisette/commit/24dc4c1eb6535d7ea629716998b1e5051ab9a895)
- feat: idiomatic Go for indexing a call result [#1523](https://github.com/ivov/lisette/pull/1523) [`d974cc0`](https://github.com/ivov/lisette/commit/d974cc0b7e99e4512cad116714ee964f87fc94b4)
- feat: idiomatic Go for zero defaults on map lookups [#1522](https://github.com/ivov/lisette/pull/1522) [`42d51e7`](https://github.com/ivov/lisette/commit/42d51e7e0b41e56a4c02313991ad073eeb67c2d9)
- feat: idiomatic Go for Go calls that return a sentinel [#1521](https://github.com/ivov/lisette/pull/1521) [`78c43bc`](https://github.com/ivov/lisette/commit/78c43bcc7b0b08108b9bb19fef816c433663b562)
- feat: idiomatic Go for comparisons with unit enum variants [#1520](https://github.com/ivov/lisette/pull/1520) [`e52626b`](https://github.com/ivov/lisette/commit/e52626bac2fcea0926b8904658149b52c3ea96d2)
- feat: idiomatic Go for range loops counting from zero [#1519](https://github.com/ivov/lisette/pull/1519) [`57105e3`](https://github.com/ivov/lisette/commit/57105e3471442cfef872e448be63ceb3b9d62c2b)
- feat: idiomatic Go for returning a tuple-returning call [#1517](https://github.com/ivov/lisette/pull/1517) [`1b814c7`](https://github.com/ivov/lisette/commit/1b814c73c684e34856fa5026cdd9175e92e8919b)
- feat: idiomatic Go for zero fields in struct autofill [#1516](https://github.com/ivov/lisette/pull/1516) [`df5ab32`](https://github.com/ivov/lisette/commit/df5ab3250214d4539d0a4f444dc093ee5efd27f5)
- feat: idiomatic Go for values built from stable operands [#1514](https://github.com/ivov/lisette/pull/1514) [`c2430fc`](https://github.com/ivov/lisette/commit/c2430fc3d85df3db816667d01bd446308a5bad58)
- feat: idiomatic Go for `?` in struct literal fields [#1513](https://github.com/ivov/lisette/pull/1513) [`6b30d58`](https://github.com/ivov/lisette/commit/6b30d58e2b7e9daac4105352ed88c2712846d236)
- feat: idiomatic Go for package constants and functions [#1512](https://github.com/ivov/lisette/pull/1512) [`a6bb453`](https://github.com/ivov/lisette/commit/a6bb4537294a8773c1741b2bb05902b4ad619848)

### Fixes

- fix: keep let-else or-patterns from hiding captured locals [#1543](https://github.com/ivov/lisette/pull/1543) [`88bc20f`](https://github.com/ivov/lisette/commit/88bc20f742727b876525a1503436f055c274ecb0)
- fix: keep closure lets from shadowing the locals they read [#1539](https://github.com/ivov/lisette/pull/1539) [`8aea670`](https://github.com/ivov/lisette/commit/8aea6703d8daa0a9bc03a85b7cbf8eea0a035b2e)
- fix: bridge Go slot types in emitted function adapters [#1538](https://github.com/ivov/lisette/pull/1538) [`27f0af1`](https://github.com/ivov/lisette/commit/27f0af13e946f03de3d657a0d791303b08618310)
- fix: preserve local IDs in assignment targets [#1535](https://github.com/ivov/lisette/pull/1535) [`fb57b2d`](https://github.com/ivov/lisette/commit/fb57b2d258242eadc27390229892229c6d14f6ca)
- fix: match percent-encoded file URIs from client in LSP [#1515](https://github.com/ivov/lisette/pull/1515) [`9433391`](https://github.com/ivov/lisette/commit/9433391d2d19b18de88487dfa5bee907ef6dffe5)
- fix: alias a Go import when a package name is already taken [#1511](https://github.com/ivov/lisette/pull/1511) [`1c99f36`](https://github.com/ivov/lisette/commit/1c99f361ea66536a90379fb825c509473732f736)
- fix: keep unit values and assignment targets in emitted Go [#1510](https://github.com/ivov/lisette/pull/1510) [`dca136e`](https://github.com/ivov/lisette/commit/dca136edd9f2158df4a6007e6bcd5d92357e5107)
- fix: include closed packages in LSP references and rename [#1505](https://github.com/ivov/lisette/pull/1505) [`22c3b37`](https://github.com/ivov/lisette/commit/22c3b37821757ffe305aed3c615ec57109459977)
- fix: keep LSP responsive during analysis and honor cancellation [#1503](https://github.com/ivov/lisette/pull/1503) [`d79b94e`](https://github.com/ivov/lisette/commit/d79b94e3cee9798e2e51d9975346404ddf597d40)
- fix: refresh LSP analysis after disk and configuration changes [#1502](https://github.com/ivov/lisette/pull/1502) [`7f02b36`](https://github.com/ivov/lisette/commit/7f02b36aa80b30d96a7e0c4ce3b5452ec56748b1)
- fix: keep LSP analysis separate across projects and scripts [#1501](https://github.com/ivov/lisette/pull/1501) [`7992960`](https://github.com/ivov/lisette/commit/79929600e9f36e671589749040954eddc7a6e73e)
- fix: reject LSP navigation and rename inside strings and comments [#1499](https://github.com/ivov/lisette/pull/1499) [`f294150`](https://github.com/ivov/lisette/commit/f294150e7a2a9d1a7d16ccc6d5e903cc1158237e)

### Internals

- chore: rebuild playground [#1542](https://github.com/ivov/lisette/pull/1542) [`a970cfa`](https://github.com/ivov/lisette/commit/a970cfaca3a12cd73b151d711e36605d7a9077c4)
- refactor: record call purity where emit builds the call [#1541](https://github.com/ivov/lisette/pull/1541) [`795b1eb`](https://github.com/ivov/lisette/commit/795b1eb0ae1d38c14f992f7519b66936f83987b5)
- refactor: resolve emitted locals by ID instead of spelling [#1540](https://github.com/ivov/lisette/pull/1540) [`e59b8c7`](https://github.com/ivov/lisette/commit/e59b8c7eb62513ff2c431b9519bb6b101d63e347)
- refactor: mark read-only calls in the emitted Go tree [#1537](https://github.com/ivov/lisette/pull/1537) [`49e6356`](https://github.com/ivov/lisette/commit/49e63569c47591c1fa617f1d692d640f5702bd08)
- refactor: replace emit plan flags with explicit kinds [#1536](https://github.com/ivov/lisette/pull/1536) [`d11690b`](https://github.com/ivov/lisette/commit/d11690be99dc63830ba95b8d559f8626a9b3d92a)
- refactor: simplify emit plan representation [#1534](https://github.com/ivov/lisette/pull/1534) [`3192fcd`](https://github.com/ivov/lisette/commit/3192fcd6d9fd5707cde73e7825534e9befd1425b)
- refactor: simplify emit name resolution [#1533](https://github.com/ivov/lisette/pull/1533) [`684c1a7`](https://github.com/ivov/lisette/commit/684c1a7de015236722bdaa9e3fccc1a79284bada)
- refactor: deduplicate emit decisions [#1532](https://github.com/ivov/lisette/pull/1532) [`199bd28`](https://github.com/ivov/lisette/commit/199bd28fe8d3a39f52a6aefc96350dce85176e65)
- chore: upgrade `ecow` to 0.3 to replace yanked 0.2.7 [#1518](https://github.com/ivov/lisette/pull/1518) [`117df46`](https://github.com/ivov/lisette/commit/117df4659a52766c0387cd07ca362cf53051b42e)
- refactor: unify bound `Option` and `Result` values in emit [#1509](https://github.com/ivov/lisette/pull/1509) [`d7732e2`](https://github.com/ivov/lisette/commit/d7732e2f9b727e896dd12f4fdc291008eaf222d4)
- refactor: centralize evaluation safety checks in emit [#1508](https://github.com/ivov/lisette/pull/1508) [`76dcd40`](https://github.com/ivov/lisette/commit/76dcd40f6ab2d79105523bbadd82d012fcf85745)
- refactor: centralize unreachable panic insertion in emit [#1507](https://github.com/ivov/lisette/pull/1507) [`786c4a9`](https://github.com/ivov/lisette/commit/786c4a91751e1666160fabe4f222cbd5931437a7)
- perf: cache dependency warnings to speed up LSP analysis [#1506](https://github.com/ivov/lisette/pull/1506) [`09cf67a`](https://github.com/ivov/lisette/commit/09cf67ab990377ce5934538d02aff8d905589668)
- perf: avoid rebuilding unrelated LSP packages after edits [#1504](https://github.com/ivov/lisette/pull/1504) [`97c4ce3`](https://github.com/ivov/lisette/commit/97c4ce3938386df42eefe007195ef301452e76b9)
- refactor: give each emitted Go local a stable ID [#1498](https://github.com/ivov/lisette/pull/1498) [`1ba6ac5`](https://github.com/ivov/lisette/commit/1ba6ac5ddc087cd09518711a0ffd81c61f71ae1c)
- chore: bump IntelliJ plugin to 0.1.2 [#1496](https://github.com/ivov/lisette/pull/1496) [`9259b1f`](https://github.com/ivov/lisette/commit/9259b1fc5cfd5f59e74660189ba4b598f67f5e93)
- ci: restore default runners for Windows release builds [#1495](https://github.com/ivov/lisette/pull/1495) [`d66a214`](https://github.com/ivov/lisette/commit/d66a214ee92fa4d58ddae777d457c992e87fd7cf)


## [0.12.3](https://github.com/ivov/lisette/compare/lisette-v0.12.2...lisette-v0.12.3) - 2026-09-27

### Features

- feat: idiomatic Go for a `Result` call used as a value [#1492](https://github.com/ivov/lisette/pull/1492) [`ecb270f`](https://github.com/ivov/lisette/commit/ecb270ff47fbd12722694d539a5f6f0570f76bee)
- feat: idiomatic Go for a `try` block bound to a local [#1491](https://github.com/ivov/lisette/pull/1491) [`4f69a15`](https://github.com/ivov/lisette/commit/4f69a15aa32bcc6c09f58ccb943a7b4f71fbc9ab)
- feat: idiomatic Go for values that need no copy [#1490](https://github.com/ivov/lisette/pull/1490) [`01885a0`](https://github.com/ivov/lisette/commit/01885a0af8e7091a906dcc3dc166a09ffc2b988f)
- feat: idiomatic Go for `Some` tuple payloads from Lisette functions [#1489](https://github.com/ivov/lisette/pull/1489) [`c5c1f99`](https://github.com/ivov/lisette/commit/c5c1f99edcc71cf55f3d965da22cb9d8a08e9be2)
- feat: idiomatic Go for patterns inside `Ok` arms [#1488](https://github.com/ivov/lisette/pull/1488) [`5f8174c`](https://github.com/ivov/lisette/commit/5f8174c1c7ff322edb0a8c4fde040cd8dfa0becf)
- feat: idiomatic Go for `map_err` and `ok_or` under `?` [#1487](https://github.com/ivov/lisette/pull/1487) [`697b263`](https://github.com/ivov/lisette/commit/697b263fe9a088a9287eeef692be72441b24f211)
- feat: idiomatic Go for a `match` subject read only in the header [#1486](https://github.com/ivov/lisette/pull/1486) [`d77f610`](https://github.com/ivov/lisette/commit/d77f610afeda5c5e4245ed4424ad6a7159f1c0ec)
- feat: idiomatic Go for `Map.from` with integer keys [#1485](https://github.com/ivov/lisette/pull/1485) [`e0b8769`](https://github.com/ivov/lisette/commit/e0b8769100dfb94ee3167ba9033f914fc9c42891)
- feat: idiomatic Go for a tuple-returning call bound to a local [#1479](https://github.com/ivov/lisette/pull/1479) [`934f9b1`](https://github.com/ivov/lisette/commit/934f9b181c570991fd8af1d704df1316438e7d4c)
- feat: idiomatic Go for a local read natively and as one value [#1478](https://github.com/ivov/lisette/pull/1478) [`e20aa00`](https://github.com/ivov/lisette/commit/e20aa0013a09f5e3a66d0ee81712264f3736a754)
- feat: idiomatic Go for a fallible call bound to a local [#1477](https://github.com/ivov/lisette/pull/1477) [`0175f2b`](https://github.com/ivov/lisette/commit/0175f2b51a4d0ae47f31ef65cc2b026ae6276bbc)
- feat: idiomatic Go for a map lookup bound to a local [#1476](https://github.com/ivov/lisette/pull/1476) [`28a7666`](https://github.com/ivov/lisette/commit/28a7666e71d86769550bee84a5e2b51ba6485efc)
- feat: idiomatic Go for locals that need no numeric suffix [#1475](https://github.com/ivov/lisette/pull/1475) [`57b9b71`](https://github.com/ivov/lisette/commit/57b9b71f4bbcf16da2772e2a5ecbc01e2a4b2345)
- feat: idiomatic Go for generated local names [#1474](https://github.com/ivov/lisette/pull/1474) [`72d0183`](https://github.com/ivov/lisette/commit/72d0183712924fdc42d35960d1a11389f206c62c)
- feat: idiomatic Go for a `try` block bound then returned [#1473](https://github.com/ivov/lisette/pull/1473) [`cebceec`](https://github.com/ivov/lisette/commit/cebceecff53a6ce610f81ab9d524f02077f9e4ed)
- feat: idiomatic Go for a `find` that returns inside its loop [#1472](https://github.com/ivov/lisette/pull/1472) [`0f934b4`](https://github.com/ivov/lisette/commit/0f934b43f6442f045fedd7b7ce9816c539ce54f8)
- feat: idiomatic Go for returning branches and their aliases [#1471](https://github.com/ivov/lisette/pull/1471) [`0dab2f6`](https://github.com/ivov/lisette/commit/0dab2f601c4bb7f96eb444d7815ac55776464d93)
- feat: idiomatic Go for accumulator assignments [#1470](https://github.com/ivov/lisette/pull/1470) [`8a9a262`](https://github.com/ivov/lisette/commit/8a9a2624f80bd4f8ce6640ade907877c3e52a97d)
- feat: idiomatic Go for discarded call results [#1469](https://github.com/ivov/lisette/pull/1469) [`b650510`](https://github.com/ivov/lisette/commit/b6505107038a8386e82b7e6a272ddcf9b7074ddc)
- feat: idiomatic Go for casts between an alias and its target [#1468](https://github.com/ivov/lisette/pull/1468) [`f0b39f1`](https://github.com/ivov/lisette/commit/f0b39f15e5cee544288df23a4a0e7c3e5c74d05e)
- feat: idiomatic Go for `for` loops over a channel [#1466](https://github.com/ivov/lisette/pull/1466) [`db52b51`](https://github.com/ivov/lisette/commit/db52b51ab20e1a52b48c1a9087dadfc0cb971d17)
- feat: idiomatic Go for `find` returned from a function [#1465](https://github.com/ivov/lisette/pull/1465) [`a94365f`](https://github.com/ivov/lisette/commit/a94365f328f97154eaec4e9e8afdb0d4766e1a4e)
- feat: idiomatic Go for nested patterns in `Some` arms [#1464](https://github.com/ivov/lisette/pull/1464) [`ca4a802`](https://github.com/ivov/lisette/commit/ca4a8021de417f71be194cf73d72f3bd3e256dd5)
- feat: idiomatic Go for `None` fields in new structs [#1463](https://github.com/ivov/lisette/pull/1463) [`43b8a2b`](https://github.com/ivov/lisette/commit/43b8a2bafc1c1188b6289980f3b0dce78cf06278)
- feat: idiomatic Go for tuples from `Channel.split` [#1462](https://github.com/ivov/lisette/pull/1462) [`a55c786`](https://github.com/ivov/lisette/commit/a55c7862efbddd2797a5169184486a7264afa674)
- feat: idiomatic Go for `try` blocks in tail position [#1461](https://github.com/ivov/lisette/pull/1461) [`f016b56`](https://github.com/ivov/lisette/commit/f016b569d9d72e1784f23e31a67000874bb725d2)
- feat: idiomatic Go for pointer-receiver calls with call arguments [#1460](https://github.com/ivov/lisette/pull/1460) [`a3016cd`](https://github.com/ivov/lisette/commit/a3016cd74beecd32c549aea036514d5f1e181340)
- feat: idiomatic Go for `get` and `find` under `?` [#1459](https://github.com/ivov/lisette/pull/1459) [`538c056`](https://github.com/ivov/lisette/commit/538c056bc98efb73d0462361fc04a9df2f34ece7)
- feat: idiomatic Go for values already bound to a name [#1458](https://github.com/ivov/lisette/pull/1458) [`d938f29`](https://github.com/ivov/lisette/commit/d938f298164697f4b24723aa9f33c6970f5bf83c)
- feat: idiomatic Go for `?` on a value of the return type [#1457](https://github.com/ivov/lisette/pull/1457) [`6917e4d`](https://github.com/ivov/lisette/commit/6917e4dca40c4dc65f55e5de75a4903aa6315017)
- feat: idiomatic Go for `let` tuples from Lisette tuple returns [#1456](https://github.com/ivov/lisette/pull/1456) [`c163a0e`](https://github.com/ivov/lisette/commit/c163a0edd67b4335a92cde59bbe9f8a999e33e1a)

### Fixes

- fix: locals read in an assignment target in emitted Go [#1494](https://github.com/ivov/lisette/pull/1494) [`a4c6ae7`](https://github.com/ivov/lisette/commit/a4c6ae7da7d8b2613878e5424b688d300f4dcea6)
- fix: locals bound to call results in emitted Go [#1493](https://github.com/ivov/lisette/pull/1493) [`22f3c79`](https://github.com/ivov/lisette/commit/22f3c79c291eee976fd94614bbba0c8a00ec7a54)
- fix: shadowed and dropped locals in emitted Go [#1484](https://github.com/ivov/lisette/pull/1484) [`77faff0`](https://github.com/ivov/lisette/commit/77faff0bc0c0d87a6527a211fc9bb83d972d01ae)
- fix: keep `else` blocks in `else if` chains in emitted Go [#1483](https://github.com/ivov/lisette/pull/1483) [`2056f62`](https://github.com/ivov/lisette/commit/2056f625b912c0264891c1a6715c1e7020858348)
- fix: report a non-UTF-8 CLI argument instead of crashing [#1482](https://github.com/ivov/lisette/pull/1482) [`048170f`](https://github.com/ivov/lisette/commit/048170f6fe4daea78eece27b768bd2ecd5cd41a5)
- fix: stop parser looping on excessively nested source [#1453](https://github.com/ivov/lisette/pull/1453) [`fda50f1`](https://github.com/ivov/lisette/commit/fda50f1e19dc10d07ae08ffc3e14fb7e3ec544d1)

### Internals

- chore: rebuild playground [#1481](https://github.com/ivov/lisette/pull/1481) [`f04ab98`](https://github.com/ivov/lisette/commit/f04ab98f8a51945d556d41bdd03bf5ad58767a13)
- refactor: unify bindings and argument lowering [#1480](https://github.com/ivov/lisette/pull/1480) [`c17f8a8`](https://github.com/ivov/lisette/commit/c17f8a82665144d9343a382248114d8b26c96e2c)
- docs: style `zero()` cross-references as reference lines [#1467](https://github.com/ivov/lisette/pull/1467) [`aa3d276`](https://github.com/ivov/lisette/commit/aa3d2768b39baacdc3781a4d5ee1662a3f2af0ee)
- ci: build Windows binaries on Linux runners [#1449](https://github.com/ivov/lisette/pull/1449) [`d86a3cd`](https://github.com/ivov/lisette/commit/d86a3cde3bad94405682e44a1e4f47a8b65ad941)


## [0.12.2](https://github.com/ivov/lisette/compare/lisette-v0.12.1...lisette-v0.12.2) - 2026-09-18

### Features

- feat: `zero<T: Zeroable>()` for the zero value of a type [#1439](https://github.com/ivov/lisette/pull/1439) [`abc5d4c`](https://github.com/ivov/lisette/commit/abc5d4c2d60e61ad1584cd46a40ba61de76e0184)
- feat: idiomatic Go for parens and temps [#1434](https://github.com/ivov/lisette/pull/1434) [`e01a9ad`](https://github.com/ivov/lisette/commit/e01a9adfcaacb4e5a283ebc6ad83f9aa3f8f3def)
- feat: idiomatic Go for casts, zero fills, and zero values [#1429](https://github.com/ivov/lisette/pull/1429) [`7025769`](https://github.com/ivov/lisette/commit/702576931c718031d6d8c71e4054c14ce53fa1a3)
- feat: idiomatic Go for `get` and `find` in binding sites [#1428](https://github.com/ivov/lisette/pull/1428) [`7e2422d`](https://github.com/ivov/lisette/commit/7e2422d2ea8a683c5394757c17016732c732f4e6)
- feat: idiomatic Go for call operands with stable values [#1427](https://github.com/ivov/lisette/pull/1427) [`6505a3c`](https://github.com/ivov/lisette/commit/6505a3c4b7ca1b231ce548851b440e5b1caa060b)
- feat: idiomatic Go for slice lengths and `let` map results [#1426](https://github.com/ivov/lisette/pull/1426) [`7dfd2f3`](https://github.com/ivov/lisette/commit/7dfd2f3f70d1dec551e3076022b8c13ea40a3cdb)
- feat: idiomatic Go for `match` on field paths and loop results [#1425](https://github.com/ivov/lisette/pull/1425) [`b1f5b9d`](https://github.com/ivov/lisette/commit/b1f5b9d64822e24f27fde2356caff9659cf7ff9c)
- feat: idiomatic Go for `Some` and `None` in nullable Go slots [#1424](https://github.com/ivov/lisette/pull/1424) [`c98c4ab`](https://github.com/ivov/lisette/commit/c98c4abad42deb5a19bc47210dd0237ce999034a)
- feat: idiomatic Go for `unwrap_or` and `map_or` on Go calls [#1423](https://github.com/ivov/lisette/pull/1423) [`839e132`](https://github.com/ivov/lisette/commit/839e13284d6114ea4b133952a3c99cea877e7463)
- feat: idiomatic Go for `wrap_err` on Go calls [#1422](https://github.com/ivov/lisette/pull/1422) [`25cd3fb`](https://github.com/ivov/lisette/commit/25cd3fb6cd37e23fc44d8cc29b22170fedcb4815)
- feat: idiomatic Go for `is_err` and `is_some` on Go calls [#1420](https://github.com/ivov/lisette/pull/1420) [`698f91a`](https://github.com/ivov/lisette/commit/698f91a2f9fcd5e867afd1f13641bbabef437866)
- feat: idiomatic Go for `let` bound from a matched Go call [#1419](https://github.com/ivov/lisette/pull/1419) [`60f880d`](https://github.com/ivov/lisette/commit/60f880dc31c1b17e0e80b3eba0a4a147c0591fb2)
- feat: idiomatic Go for two-arm `match` on Go calls [#1418](https://github.com/ivov/lisette/pull/1418) [`d0028d9`](https://github.com/ivov/lisette/commit/d0028d9050aca4e03b38daa3d5cc68e455a981ff)
- feat: idiomatic Go for error variables of fallible Go calls [#1417](https://github.com/ivov/lisette/pull/1417) [`495a4bb`](https://github.com/ivov/lisette/commit/495a4bb444ebd38243ef1315f5161a027b59fe63)
- feat: `Self` as receiver shorthand [#1413](https://github.com/ivov/lisette/pull/1413) [`2a37ed3`](https://github.com/ivov/lisette/commit/2a37ed373ffc2fce591c5c37e05e86072246d4d9)

### Fixes

- fix: emission of generic type aliases [#1446](https://github.com/ivov/lisette/pull/1446) [`2c127d4`](https://github.com/ivov/lisette/commit/2c127d40ed7ae57cf35d8edf59c1ff7c401ede43)
- fix: keep same-line statement and param comments when formatting [#1445](https://github.com/ivov/lisette/pull/1445) [`d037b57`](https://github.com/ivov/lisette/commit/d037b57a75c3084386c2883ed6c697fbe5f93bc4)
- fix: return `Option` as one value from generic interface methods [#1443](https://github.com/ivov/lisette/pull/1443) [`749bbce`](https://github.com/ivov/lisette/commit/749bbceb0e28718192de0007ced2dbbfa372ebf8)
- fix: keep pointer on a `Ref<T>` param when `T` has a bound [#1442](https://github.com/ivov/lisette/pull/1442) [`319f450`](https://github.com/ivov/lisette/commit/319f4508f932940c667621de240202c0f77522e5)
- fix: let a local binding shadow a prelude builtin name [#1441](https://github.com/ivov/lisette/pull/1441) [`142001b`](https://github.com/ivov/lisette/commit/142001bdc431cb3d991ddf163f15c971d377541e)
- fix: accept `mut` params when implementing a Go interface [#1440](https://github.com/ivov/lisette/pull/1440) [`8c18a53`](https://github.com/ivov/lisette/commit/8c18a5375793e7bc7f35ac41f2bfba8da5342588)
- fix: widen `mut` on Go interface params across packages [#1421](https://github.com/ivov/lisette/pull/1421) [`8f5b717`](https://github.com/ivov/lisette/commit/8f5b7171860bbfba03a2a2b4b6cb79d3c0fe0224)
- fix: pass function values to Go callbacks that return a tuple [#1415](https://github.com/ivov/lisette/pull/1415) [`9fc631a`](https://github.com/ivov/lisette/commit/9fc631aec31a3890be4d8c2b13f4939ff4d3c450)
- fix: drop `mut` on structs with no writable field in bindgen [#1414](https://github.com/ivov/lisette/pull/1414) [`17812eb`](https://github.com/ivov/lisette/commit/17812ebff007b49816bc4eea5bf6c16e9305f4d8)

### Internals

- test: support building tests on Windows [#1448](https://github.com/ivov/lisette/pull/1448) [`c40ba21`](https://github.com/ivov/lisette/commit/c40ba21a1c4c5ca53f4e96460ccd373639220727)
- refactor: scope LSP completions and caret boundaries [#1447](https://github.com/ivov/lisette/pull/1447) [`400414b`](https://github.com/ivov/lisette/commit/400414b62b769d0f09f5250c3e23270ff5bf26ec)
- refactor: stop parse recovery from discarding next statement [#1444](https://github.com/ivov/lisette/pull/1444) [`3c4a83f`](https://github.com/ivov/lisette/commit/3c4a83f796027cf6ec905b775d112c4d3b0443bf)
- refactor: simplify statement plans [#1437](https://github.com/ivov/lisette/pull/1437) [`21b76fd`](https://github.com/ivov/lisette/commit/21b76fd1fcd3f04dcf0ae8ebe40000ea4448c0f4)
- docs: update stale example in agents template [#1436](https://github.com/ivov/lisette/pull/1436) [`2c2b39c`](https://github.com/ivov/lisette/commit/2c2b39cb9235d3d650f93c4f10fe145c3f6d7e11)
- refactor: lower pattern subjects and labels to `GoExpressionNode` [#1435](https://github.com/ivov/lisette/pull/1435) [`1a00f7b`](https://github.com/ivov/lisette/commit/1a00f7be0348fa54e700b3ee0d1b83df2cc64a76)
- refactor: derive pins, imports, and uses from `GoExpressionNode` [#1433](https://github.com/ivov/lisette/pull/1433) [`14bcd4c`](https://github.com/ivov/lisette/commit/14bcd4c97a5fbc13fa55a752ecaf4215183e55ff)
- refactor: build statements from `GoExpressionNode` [#1432](https://github.com/ivov/lisette/pull/1432) [`b667a22`](https://github.com/ivov/lisette/commit/b667a22efc9c0b25f4c06abcc7e96bd54e25a606)
- refactor: lower expression producers to `GoExpressionNode` trees [#1431](https://github.com/ivov/lisette/pull/1431) [`047ecd4`](https://github.com/ivov/lisette/commit/047ecd4cae9165786df293a26cf21e69d458782e)
- refactor: represent Go expressions as a tree inside `GoExpression` [#1430](https://github.com/ivov/lisette/pull/1430) [`13206e1`](https://github.com/ivov/lisette/commit/13206e146a45be1bc7fc2cca7402489af26ed778)
- docs: move callouts above their lines and align wording [#1416](https://github.com/ivov/lisette/pull/1416) [`5c39da0`](https://github.com/ivov/lisette/commit/5c39da0c31f40ebda153be5dac2c489657803d17)
- refactor: flatten tuple payloads in Go function wrappers [#1410](https://github.com/ivov/lisette/pull/1410) [`95a48ce`](https://github.com/ivov/lisette/commit/95a48ce2ccbc6b376275427a885ee8a058d173b8)
- refactor: share lowered-return and arg-slot utils in `emit` crate [#1408](https://github.com/ivov/lisette/pull/1408) [`d7e4e0e`](https://github.com/ivov/lisette/commit/d7e4e0e44f205567120d3bdfb9723fdc7d5f38d2)


## [0.12.1](https://github.com/ivov/lisette/compare/lisette-v0.12.0...lisette-v0.12.1) - 2026-09-06

### Features

- feat: diagnostic for `mut` inside a read-only container [#1405](https://github.com/ivov/lisette/pull/1405) [`a3d24f9`](https://github.com/ivov/lisette/commit/a3d24f94e1cacfc30f5c718f9fd97f2dd70a69c6)
- feat: diagnostic for eager calls in `task` arguments [#1403](https://github.com/ivov/lisette/pull/1403) [`d8badf9`](https://github.com/ivov/lisette/commit/d8badf9d160b81802b74d40f7b1a6c6e1d13eb4a)
- feat: restyle playground to match docs [#1388](https://github.com/ivov/lisette/pull/1388) [`ddd6758`](https://github.com/ivov/lisette/commit/ddd6758d4b81be2809ba7abeccabfd64969d0076)
- feat: `#[default]` for enum zero values [#1376](https://github.com/ivov/lisette/pull/1376) [`a019453`](https://github.com/ivov/lisette/commit/a0194532a0937efc6de2609e16a5725c62119d1e)
- feat: upgrade Go toolchain to 1.26.7 [#1371](https://github.com/ivov/lisette/pull/1371) [`2f057a9`](https://github.com/ivov/lisette/commit/2f057a9cf8291a9417327443cd3b2a99936729e0)
- feat: `Array.from` for slice-to-array conversion [#1368](https://github.com/ivov/lisette/pull/1368) [`be1f34f`](https://github.com/ivov/lisette/commit/be1f34fe0b4a8693207b262dbc786ab5173a9341)
- feat: diagnostic for `fmt.Printf` verb and arg type mismatch [#1369](https://github.com/ivov/lisette/pull/1369) [`a560b90`](https://github.com/ivov/lisette/commit/a560b904537729b97599e8ae5a2f8e0d8fd5474b)
- feat: `--target` for cross compilation [#1366](https://github.com/ivov/lisette/pull/1366) [`54d9411`](https://github.com/ivov/lisette/commit/54d9411f43cf9b0ecfbef55363f708f6b9b60a2f)
- feat: diagnostic for unserialized private fields [#1359](https://github.com/ivov/lisette/pull/1359) [`6fd672a`](https://github.com/ivov/lisette/commit/6fd672a30ba68353f86782d3995773e171dac40b)
- feat: diagnostic for superseded Go stdlib APIs [#1358](https://github.com/ivov/lisette/pull/1358) [`059e863`](https://github.com/ivov/lisette/commit/059e8639cacc23129ee278d63af7a0c57cebe5e9)
- feat: diagnostic for manual `min()` and `max()` [#1355](https://github.com/ivov/lisette/pull/1355) [`fce10d0`](https://github.com/ivov/lisette/commit/fce10d0cbb4fa20d3d42d30f4436a888dd5dc97f)
- feat: diagnostic for needless `strings` slice in loop [#1353](https://github.com/ivov/lisette/pull/1353) [`e7cc3d4`](https://github.com/ivov/lisette/commit/e7cc3d4cab4ad2215df64137d7449bffcc6978df)
- feat: diagnostic for manual `WaitGroup.Go` [#1354](https://github.com/ivov/lisette/pull/1354) [`ca3f653`](https://github.com/ivov/lisette/commit/ca3f653e4eae9c89d4834bee6ba737d3ad0b371c)
- feat: `omitzero` option and diagnostic for ineffective `omitempty` [#1352](https://github.com/ivov/lisette/pull/1352) [`9a904f0`](https://github.com/ivov/lisette/commit/9a904f0a8368cbb5303b83d7f97e8d2035c65ad4)
- feat: documentation site [#1341](https://github.com/ivov/lisette/pull/1341) [`423c5e4`](https://github.com/ivov/lisette/commit/423c5e4059dc28dacaa05df0608efa58eac720ed)

### Fixes

- fix: widen Go interface params that an implementer writes [#1406](https://github.com/ivov/lisette/pull/1406) [`4f98f39`](https://github.com/ivov/lisette/commit/4f98f399a48fb73016dcec49c6bdd6309b8fa9d0)
- fix: writable callback params from Go interop [#1404](https://github.com/ivov/lisette/pull/1404) [`b47bbef`](https://github.com/ivov/lisette/commit/b47bbef9928b9037d58599c920c94098ed467d16)
- fix: newtype field access through type alias [#1395](https://github.com/ivov/lisette/pull/1395) [`0cf8326`](https://github.com/ivov/lisette/commit/0cf83263969c044d284c9e22f5995128d5fece74)
- fix: keep untyped literals at their checked type in emitted go [#1387](https://github.com/ivov/lisette/pull/1387) [`d6fe290`](https://github.com/ivov/lisette/commit/d6fe290d546b341e0414d2d295240fa08f692ac2)
- fix: match arms that spell the same value differently [#1391](https://github.com/ivov/lisette/pull/1391) [`d95e304`](https://github.com/ivov/lisette/commit/d95e304152c6df8dfaf522d8403d7e907cd20fc3)
- fix: count wide characters as two columns when formatting [#1390](https://github.com/ivov/lisette/pull/1390) [`c088476`](https://github.com/ivov/lisette/commit/c088476c2e887633ca78e84d931651d98d7bc542)
- fix: tighten `for mut` diagnostics [#1385](https://github.com/ivov/lisette/pull/1385) [`368e74d`](https://github.com/ivov/lisette/commit/368e74d3c2cde60a952501d9a9383f5ec73cb300)
- fix: inaccurate write permission error on struct literals [#1384](https://github.com/ivov/lisette/pull/1384) [`5744ea1`](https://github.com/ivov/lisette/commit/5744ea171848b3c625df60524639f26826266dd6)
- fix: skip project `target` dir when formatting [#1379](https://github.com/ivov/lisette/pull/1379) [`f4feb82`](https://github.com/ivov/lisette/commit/f4feb82cf21f660f2c4f9af64efe968a0200e299)
- fix: write permission for `&` on call result [#1375](https://github.com/ivov/lisette/pull/1375) [`c0a302f`](https://github.com/ivov/lisette/commit/c0a302f8c0a6eb5d1f3bfafe2c23cf838d55b0f8)
- fix: bindgen crash on Go 1.27 promoted field literals [#1363](https://github.com/ivov/lisette/pull/1363) [`fce8846`](https://github.com/ivov/lisette/commit/fce884611968e7216d9611636a0913cbc4a8f869)
- fix: preserve return-less function types when formatting [#1356](https://github.com/ivov/lisette/pull/1356) [`0427c4a`](https://github.com/ivov/lisette/commit/0427c4aa2b65dd4cf8018aa53bda064b6851ec2a)
- fix: wrap `slices` index returns with `Option` [#1350](https://github.com/ivov/lisette/pull/1350) [`e72f0e8`](https://github.com/ivov/lisette/commit/e72f0e8d49d37e6624d0ae95fb20e173199ff6ce)

### Internals

- refactor: align function cast diagnostics with assignment [#1407](https://github.com/ivov/lisette/pull/1407) [`b6eac9e`](https://github.com/ivov/lisette/commit/b6eac9e16ca3f88868f96b3161ff5efdbb2cf217)
- refactor: collapse duplicate lowering paths in `emit` crate [#1401](https://github.com/ivov/lisette/pull/1401) [`fc4eff4`](https://github.com/ivov/lisette/commit/fc4eff429fb94909e81da0716a6ad3fffc15c317)
- refactor: simplify stdlib registry and reuse child traversal [#1400](https://github.com/ivov/lisette/pull/1400) [`930c45c`](https://github.com/ivov/lisette/commit/930c45c8f8fbc17eccbf386ede14fabe4dc8869a)
- perf: concatenate f-strings whose operands are all strings [#1399](https://github.com/ivov/lisette/pull/1399) [`f643f2d`](https://github.com/ivov/lisette/commit/f643f2df2f8dc824c3e569a508e63256255e738d)
- refactor: list all missing `match` cases in a single diagnostic [#1398](https://github.com/ivov/lisette/pull/1398) [`8e4e7f6`](https://github.com/ivov/lisette/commit/8e4e7f699561df68b22785ca026e8f0d25d95c97)
- perf: reduce enum tags from `int` to `uint8` [#1397](https://github.com/ivov/lisette/pull/1397) [`93e211b`](https://github.com/ivov/lisette/commit/93e211be9d09a0e5eb1324b4439f57ae48230d77)
- refactor: simplify binding scopes in `emit` crate [#1396](https://github.com/ivov/lisette/pull/1396) [`7132ba7`](https://github.com/ivov/lisette/commit/7132ba7209f366285a3038ae9b570ab6fb52d877)
- refactor: unify literal typing where Go infers a type [#1394](https://github.com/ivov/lisette/pull/1394) [`b729f75`](https://github.com/ivov/lisette/commit/b729f75db637afb5cd7cbb021c682a38e3d00f9e)
- refactor: simplify state ownership in `semantics` [#1393](https://github.com/ivov/lisette/pull/1393) [`ed48a14`](https://github.com/ivov/lisette/commit/ed48a1429758b33cc66b167d1cad0f449ccae554)
- perf: skip redundant LSP rebuilds on open [#1392](https://github.com/ivov/lisette/pull/1392) [`ab1ec11`](https://github.com/ivov/lisette/commit/ab1ec11fa5fcbd4079d8f7a09c2c53affe761481)
- refactor: fit data structures to access patterns [#1389](https://github.com/ivov/lisette/pull/1389) [`e13eaa3`](https://github.com/ivov/lisette/commit/e13eaa3990d38220ddc88e889c7d6d5222f806e5)
- refactor: emit direct nil and error checks when matching Go calls [#1383](https://github.com/ivov/lisette/pull/1383) [`a4ae7ea`](https://github.com/ivov/lisette/commit/a4ae7eae4b38602e8fb24e597953055b470483c8)
- perf: reuse source scan when reading package folders [#1377](https://github.com/ivov/lisette/pull/1377) [`4592b18`](https://github.com/ivov/lisette/commit/4592b18265a8c4c4b95d3edc51675eb5619ffaa1)
- refactor: parse attributes on enum variants [#1372](https://github.com/ivov/lisette/pull/1372) [`1309601`](https://github.com/ivov/lisette/commit/13096013a42b82a8dec563b23ba2caebce884ec4)
- docs: simplify `Array.from` example [#1370](https://github.com/ivov/lisette/pull/1370) [`66548fd`](https://github.com/ivov/lisette/commit/66548fdf37d344c80a3113ca7f92906075f92757)
- refactor: split Go version into `go-toolchain` and `go-language` [#1367](https://github.com/ivov/lisette/pull/1367) [`50ef125`](https://github.com/ivov/lisette/commit/50ef125d2064a29e47c9544030b26e64c0bcb414)
- perf: avoid redundant lint traversals [#1365](https://github.com/ivov/lisette/pull/1365) [`f3cb576`](https://github.com/ivov/lisette/commit/f3cb576e6df1123cb91fcac5d3914119f9894004)
- chore: rename `go-version` to `go-toolchain` [#1364](https://github.com/ivov/lisette/pull/1364) [`21b0cdc`](https://github.com/ivov/lisette/commit/21b0cdc498d50918b31f60865e60fa6b1f240f60)
- refactor: bracket missing-arg values at the source [#1362](https://github.com/ivov/lisette/pull/1362) [`174ae1d`](https://github.com/ivov/lisette/commit/174ae1dbe23b140fe1ae720439c7152fb91462a8)
- perf: skip intermediate copy in `Array.to_slice()` chains [#1361](https://github.com/ivov/lisette/pull/1361) [`93b8310`](https://github.com/ivov/lisette/commit/93b831001ef8b1696bdb6749c6f1033143e2c63f)
- docs: tweak safety page prose [#1357](https://github.com/ivov/lisette/pull/1357) [`8875ee4`](https://github.com/ivov/lisette/commit/8875ee4737adea20232e7192e06b5ffb47b1a634)
- refactor: dedupe comparison and lint helpers [#1351](https://github.com/ivov/lisette/pull/1351) [`696542a`](https://github.com/ivov/lisette/commit/696542a0e45499e0d25e3bb27404130dfcc0c874)
- ci: build Intel Mac binary on Apple Silicon runner [#1349](https://github.com/ivov/lisette/pull/1349) [`5ee940b`](https://github.com/ivov/lisette/commit/5ee940b0c4f5fec25705cf8cce1d351b90e7c6fb)
- chore: rebuild playground [#1348](https://github.com/ivov/lisette/pull/1348) [`3d4a0cb`](https://github.com/ivov/lisette/commit/3d4a0cb1cf46d4fd92b91a716acd2077467d47c9)
- ci: select jobs by changed paths [#1346](https://github.com/ivov/lisette/pull/1346) [`1a0b390`](https://github.com/ivov/lisette/commit/1a0b3900188babaaf99a918b94a3df1e5066adf0)
- refactor: suggest import alias in shadowing helptext [#1345](https://github.com/ivov/lisette/pull/1345) [`a01c40f`](https://github.com/ivov/lisette/commit/a01c40fc20bf9b8d2155caebbc3def85393213e2)
- chore: remove unused component from docs site [#1343](https://github.com/ivov/lisette/pull/1343) [`55bf4ef`](https://github.com/ivov/lisette/commit/55bf4ef7d444de9039d957ce46e24bffad5dd0b9)


## [0.12.0](https://github.com/ivov/lisette/compare/lisette-v0.11.3...lisette-v0.12.0) - 2026-08-29

### Features

- feat: add Go stdlib typedefs for `windows/arm64` [#1318](https://github.com/ivov/lisette/pull/1318) [`fc5f3e0`](https://github.com/ivov/lisette/commit/fc5f3e0f17467477c07bced7f27cd78ef15c57fe)
- feat: parse write permission in editor grammar [#1292](https://github.com/ivov/lisette/pull/1292) [`0c74a0f`](https://github.com/ivov/lisette/commit/0c74a0f621b6f9cacfd692aada15fd2b81bcafb6)
- feat!: write permission in types [#1287](https://github.com/ivov/lisette/pull/1287) [`ed50946`](https://github.com/ivov/lisette/commit/ed5094653a72953674dcc2f1264a87f1cad2a417)
- feat: `lis upgrade` [#1282](https://github.com/ivov/lisette/pull/1282) [`c7c5831`](https://github.com/ivov/lisette/commit/c7c5831772c0de29a71d054d1bb83ad5089faabe)
- feat: bind `VarArgs<T>` as `Slice<T>` in function bodies [#1275](https://github.com/ivov/lisette/pull/1275) [`9bb37df`](https://github.com/ivov/lisette/commit/9bb37df5c0d828dc933646436d1fa64ed9735f39)
- feat: emit typedef write permission in type position [#1274](https://github.com/ivov/lisette/pull/1274) [`1e6ff39`](https://github.com/ivov/lisette/commit/1e6ff39027eb9fcb02fc35e73120b71f9140be3f)
- feat: autofix for writes to immutable bindings [#1273](https://github.com/ivov/lisette/pull/1273) [`3f3e05a`](https://github.com/ivov/lisette/commit/3f3e05aa1e6b13f85c1663df1ae0b9111aa80aa5)

### Fixes

- fix: missing return on guarded match [#1340](https://github.com/ivov/lisette/pull/1340) [`ed5030a`](https://github.com/ivov/lisette/commit/ed5030a68836a01fe6ee00cf9c7500318842a623)
- fix: parenthesize newtype conversions [#1332](https://github.com/ivov/lisette/pull/1332) [`4576c01`](https://github.com/ivov/lisette/commit/4576c019d583205e990feb15f96bbde5cdf7a965)
- fix: align import scanner whitespace with the lexer [#1338](https://github.com/ivov/lisette/pull/1338) [`c36488d`](https://github.com/ivov/lisette/commit/c36488da250a2f3cb402833665c9b606e5245125)
- fix: reject non-identifier package dir [#1326](https://github.com/ivov/lisette/pull/1326) [`d1bae30`](https://github.com/ivov/lisette/commit/d1bae30543abb4da4d6288c570d3f442460e6e49)
- fix: align write permission on interface declarations [#1321](https://github.com/ivov/lisette/pull/1321) [`77a175a`](https://github.com/ivov/lisette/commit/77a175a8872a6bceb83fa552a8a71554c734c101)
- fix: emit Go-imported type and field names verbatim [#1320](https://github.com/ivov/lisette/pull/1320) [`28bbb03`](https://github.com/ivov/lisette/commit/28bbb035c1c69d245a546687c1fcada82fcd6d28)
- fix: emit a Go newtype autofill as its zero value [#1319](https://github.com/ivov/lisette/pull/1319) [`1fbbc77`](https://github.com/ivov/lisette/commit/1fbbc77aff41543c6de9fb4176df52f2011922a3)
- fix: lsp auto-complete on embedded structs [#1313](https://github.com/ivov/lisette/pull/1313) [`fa6f4ef`](https://github.com/ivov/lisette/commit/fa6f4ef2eb8ff6b8999029f024efb3073727d7f6)
- fix: allow a handler to set a response header [#1317](https://github.com/ivov/lisette/pull/1317) [`c3e6523`](https://github.com/ivov/lisette/commit/c3e6523edf97300c99ac8bb5dabb65d15fd59a1d)
- fix: exempt `#[iterate]` variants from unused variant lint [#1316](https://github.com/ivov/lisette/pull/1316) [`02cdac4`](https://github.com/ivov/lisette/commit/02cdac467ac76edbb17a793575397c5abb37a6e5)
- fix: wrap function and interface signatures at width limit [#1315](https://github.com/ivov/lisette/pull/1315) [`91973b6`](https://github.com/ivov/lisette/commit/91973b6abcd5dcdb364c923adeef50efd870a127)
- fix: drop unsafe autofixes [#1312](https://github.com/ivov/lisette/pull/1312) [`33edb94`](https://github.com/ivov/lisette/commit/33edb94a613d0fe9060973c77ebc01a1e6809130)
- fix: reject constant arithmetic Go would refuse [#1311](https://github.com/ivov/lisette/pull/1311) [`2ced85d`](https://github.com/ivov/lisette/commit/2ced85db598da4bc1a0c5ba15c3705e8573489fc)
- fix: emit promoted Go fields against their declaring type [#1310](https://github.com/ivov/lisette/pull/1310) [`9b37b91`](https://github.com/ivov/lisette/commit/9b37b91e5cde1194b196b75f1a1c7bdba2f28693)
- fix: reject `defer` inside `try` and `recover` [#1309](https://github.com/ivov/lisette/pull/1309) [`abc0a29`](https://github.com/ivov/lisette/commit/abc0a296ca2cbc622d52ada4a4dd9d6fbb0dc608)
- fix: align `Slice.contains` with `Slice.equals` [#1307](https://github.com/ivov/lisette/pull/1307) [`1490820`](https://github.com/ivov/lisette/commit/1490820099d8b4401bad3d1bdfa3aeb1d073cbbe)
- fix: align unused warnings across `lis` commands [#1306](https://github.com/ivov/lisette/pull/1306) [`602eb07`](https://github.com/ivov/lisette/commit/602eb076c75dcd2563635cdb67a34b88502e5f45)
- fix: stop inferred `Unknown` from absorbing branch mismatches [#1304](https://github.com/ivov/lisette/pull/1304) [`2ff0e94`](https://github.com/ivov/lisette/commit/2ff0e947cb4746a8537d71fc8ac25e7fafa3a0b1)
- fix: wrap nilable Go map fields in `Option` [#1300](https://github.com/ivov/lisette/pull/1300) [`47a329f`](https://github.com/ivov/lisette/commit/47a329f4ab8793dea61803f42678d31715312f6a)
- fix: reject map reads that yield a nil map [#1299](https://github.com/ivov/lisette/pull/1299) [`efc9a30`](https://github.com/ivov/lisette/commit/efc9a30ce4aacd6acead21af555010a40cb30312)
- fix: carry write permission through interface satisfaction [#1295](https://github.com/ivov/lisette/pull/1295) [`b45e036`](https://github.com/ivov/lisette/commit/b45e036cee022bc74b4d16cd15fcad72f1b9ad8c)
- fix: refuse `mut` on `impl` target [#1291](https://github.com/ivov/lisette/pull/1291) [`150c0a8`](https://github.com/ivov/lisette/commit/150c0a884abd1e9c1e0af121c31d7a741c7bf94e)
- fix: type aliases to `Option`, `Result` and `Partial` [#1289](https://github.com/ivov/lisette/pull/1289) [`d26d796`](https://github.com/ivov/lisette/commit/d26d796ef18af1814bb3f4f56c9cc39fab2a3539)
- fix: element-depth write permission on Go returns [#1280](https://github.com/ivov/lisette/pull/1280) [`90a278b`](https://github.com/ivov/lisette/commit/90a278b6d738550ce36e432cfed3107831589dfe)
- fix: stack overflow on undefined type inside generic [#1277](https://github.com/ivov/lisette/pull/1277) [`9785800`](https://github.com/ivov/lisette/commit/97858004f19c768a288299a06308b20a7bc0e305)

### Internals

- refactor: reword helptext in receiver diagnostics [#1339](https://github.com/ivov/lisette/pull/1339) [`06f852e`](https://github.com/ivov/lisette/commit/06f852e17063fd6dd4e1e6055751c43e4bf20afb)
- chore: enforce max nesting depth lint [#1336](https://github.com/ivov/lisette/pull/1336) [`c69dd64`](https://github.com/ivov/lisette/commit/c69dd6420b514193024deade705e50ca184e6b5d)
- refactor: tighten diagnostic detection [#1335](https://github.com/ivov/lisette/pull/1335) [`e62ae32`](https://github.com/ivov/lisette/commit/e62ae323fd02bb4d1ae64eed37251136e21193b5)
- docs: rework prelude, doc groups and CLI help [#1328](https://github.com/ivov/lisette/pull/1328) [`814cf23`](https://github.com/ivov/lisette/commit/814cf23f5ccefeabd614bf9c9e237f65c8e05854)
- chore: reword the immutable variable help [#1327](https://github.com/ivov/lisette/pull/1327) [`c528ebb`](https://github.com/ivov/lisette/commit/c528ebbbae1c5188daa9ef299315b2efe1f511c2)
- chore: simplify `lis learn` store package [#1325](https://github.com/ivov/lisette/pull/1325) [`2d8da06`](https://github.com/ivov/lisette/commit/2d8da06ef7ef40241bd086d89ea562d6ff170c09)
- chore: rename cast diagnostics to conversion [#1324](https://github.com/ivov/lisette/pull/1324) [`0f0d9e2`](https://github.com/ivov/lisette/commit/0f0d9e28255fb84b168ea0d6b21cd118597f4ee1)
- perf: plan each emitted call once [#1323](https://github.com/ivov/lisette/pull/1323) [`7af9a71`](https://github.com/ivov/lisette/commit/7af9a71b0ef4d39a032d6bd38fa12ba32e52fe37)
- perf: cut redundant definition clones and method-set builds [#1322](https://github.com/ivov/lisette/pull/1322) [`9a573dc`](https://github.com/ivov/lisette/commit/9a573dc6cffe3befa659351ea09cc0a7eb49eab5)
- test: restore `copylocks` in emit `vet` check [#1305](https://github.com/ivov/lisette/pull/1305) [`2343771`](https://github.com/ivov/lisette/commit/2343771bca78a3e90c9c880f5b63ecdfa62ff772)
- refactor: decouple bindgen's target from environment [#1303](https://github.com/ivov/lisette/pull/1303) [`4b23091`](https://github.com/ivov/lisette/commit/4b230910bdc5c48685e84e44c306df63da75884d)
- refactor: consolidate duplicated semantics logic and state [#1302](https://github.com/ivov/lisette/pull/1302) [`6e104aa`](https://github.com/ivov/lisette/commit/6e104aa0730aab9c552ad146307cb038ea83495f)
- chore: tighten missing bound diagnostic [#1301](https://github.com/ivov/lisette/pull/1301) [`812291d`](https://github.com/ivov/lisette/commit/812291daa3b454786f4d13288e3de61e3f0bd434)
- refactor: pass build target through build path [#1298](https://github.com/ivov/lisette/pull/1298) [`4336693`](https://github.com/ivov/lisette/commit/433669302ff38eab29723e1e6bfdf3ce478c6e44)
- refactor: consolidate duplicated emitter logic and state [#1296](https://github.com/ivov/lisette/pull/1296) [`cc95a9c`](https://github.com/ivov/lisette/commit/cc95a9cbe8ae4cc12177cd969bfeffe06702815b)
- chore: reword verbose diagnostics [#1294](https://github.com/ivov/lisette/pull/1294) [`d640178`](https://github.com/ivov/lisette/commit/d6401781fd8ff41dd6ef49b6b60dd01a05682980)
- chore: extend syntax highlighting and refresh editor icons [#1293](https://github.com/ivov/lisette/pull/1293) [`e750c84`](https://github.com/ivov/lisette/commit/e750c843c81d5744e566fae2ba64d2115e3f862a)
- refactor: emit direct error checks for fallible Go calls [#1290](https://github.com/ivov/lisette/pull/1290) [`2073873`](https://github.com/ivov/lisette/commit/2073873290d6a52ad96598ae11ceaa7c8423f07c)
- chore: blank line before fix summary [#1288](https://github.com/ivov/lisette/pull/1288) [`8cb0d5d`](https://github.com/ivov/lisette/commit/8cb0d5d82b4ff24fc9e9da18738149fb4552eb06)
- test: stop assuming `target/debug` in shebang test [#1281](https://github.com/ivov/lisette/pull/1281) [`554c64d`](https://github.com/ivov/lisette/commit/554c64d06ad221bdbb93082ca76eb1eec930cd8d)
- chore: clearer diagnostic copy [#1279](https://github.com/ivov/lisette/pull/1279) [`24e2ae5`](https://github.com/ivov/lisette/commit/24e2ae5d2c44ba10cfa89c354a97fe7a229c085d)
- refactor: collapse representations of `mut` in annotations [#1278](https://github.com/ivov/lisette/pull/1278) [`5a5701f`](https://github.com/ivov/lisette/commit/5a5701ff4a11d2faea4cd31bf749593a75860f43)
- refactor: derive enum constructors after type bodies register [#1271](https://github.com/ivov/lisette/pull/1271) [`ef1198e`](https://github.com/ivov/lisette/commit/ef1198e5ed4bae97e90697d4a899bb6a9ca5c59b)


## [0.11.3](https://github.com/ivov/lisette/compare/lisette-v0.11.2...lisette-v0.11.3) - 2026-08-16

### Features

- feat: integer constant in `Array` size [#1268](https://github.com/ivov/lisette/pull/1268) [`01209ee`](https://github.com/ivov/lisette/commit/01209ee21aa9332cd2b9571ec9850b4fd9b85394)
- feat: SSA return view analysis for bindgen [#1254](https://github.com/ivov/lisette/pull/1254) [`3a37c9c`](https://github.com/ivov/lisette/commit/3a37c9ca53c2a9cbabdd4c19bcec975ac00ee8aa)

### Fixes

- fix: reject mixed-width numeric comparisons [#1258](https://github.com/ivov/lisette/pull/1258) [`8271727`](https://github.com/ivov/lisette/commit/82717279ceb622315743b9b709aa32357d557b35)
- fix: emit explicit tuple type arguments for adapted literals [#1248](https://github.com/ivov/lisette/pull/1248) [`4da8bbd`](https://github.com/ivov/lisette/commit/4da8bbdcc8bd0f326eeb90d7868fff20f584e39e)

### Internals

- chore: enforce short paths at callsites [#1270](https://github.com/ivov/lisette/pull/1270) [`d713d2f`](https://github.com/ivov/lisette/commit/d713d2fe0df8b6b0fe5be26ecf6bc8e5ea115391)
- refactor: match tuple subjects without building tuple [#1267](https://github.com/ivov/lisette/pull/1267) [`7145c37`](https://github.com/ivov/lisette/commit/7145c378919514eb8d24fa1ed5819ed43b1e22d1)
- refactor: emit `map`, `filter`, `fold` and `find` as Go loops [#1265](https://github.com/ivov/lisette/pull/1265) [`8f2415d`](https://github.com/ivov/lisette/commit/8f2415dda35e549f4f7278be4f8c3efd69caf961)
- refactor: drop unreachable `if` in `let ... else` [#1264](https://github.com/ivov/lisette/pull/1264) [`b0e2689`](https://github.com/ivov/lisette/commit/b0e26897ff6e9321eb15a842afe6902b0871e781)
- refactor: drop the underscore prefix on live emit temps [#1263](https://github.com/ivov/lisette/pull/1263) [`b45f842`](https://github.com/ivov/lisette/commit/b45f842b3b3c59411db850bb9beff889ae1b05a6)
- refactor: emit `errors.New` instead of verb-free `fmt.Errorf` [#1262](https://github.com/ivov/lisette/pull/1262) [`bfc6e45`](https://github.com/ivov/lisette/commit/bfc6e457f11cad1c8dde09e147fc568d1bc4a4b2)
- refactor: elide redundant element types in Go composite literals [#1261](https://github.com/ivov/lisette/pull/1261) [`e6b7e21`](https://github.com/ivov/lisette/commit/e6b7e216651ed12f6df407dc68db7b417f272464)
- refactor: emit counted loops as `for i := range n` [#1260](https://github.com/ivov/lisette/pull/1260) [`17a2789`](https://github.com/ivov/lisette/commit/17a278947dce3486a3990bb59a88c1a2cf5c3a77)
- refactor: emit guarded matches as a `switch` without a jump target [#1259](https://github.com/ivov/lisette/pull/1259) [`90b0ede`](https://github.com/ivov/lisette/commit/90b0ede516eecf96994a1ea720c5c4614e6a91b4)
- refactor: parse and represent `mut` in type position [#1257](https://github.com/ivov/lisette/pull/1257) [`ff861e4`](https://github.com/ivov/lisette/commit/ff861e4bea8d5d6a6e47fb54d779564c8982fd5d)
- refactor: reuse stable names instead of copying them into temps [#1256](https://github.com/ivov/lisette/pull/1256) [`04e6995`](https://github.com/ivov/lisette/commit/04e69957ffb1f569ce86feeb99de27d502ecce20)
- refactor: emit assertions as a direct failure test without temps [#1255](https://github.com/ivov/lisette/pull/1255) [`27ec06d`](https://github.com/ivov/lisette/commit/27ec06dec4880f94d293ebec94774ff59bbcebdd)
- refactor: lower branch-assigned temps to direct returns and `:=` [#1253](https://github.com/ivov/lisette/pull/1253) [`0827ae3`](https://github.com/ivov/lisette/commit/0827ae334bc10897cd551897836ea4bfd9115180)
- refactor: emit `v, ok :=` when matching on comma-ok calls [#1252](https://github.com/ivov/lisette/pull/1252) [`ce2c0a5`](https://github.com/ivov/lisette/commit/ce2c0a54226d682cb30365a2f38ee0eab8d688d2)
- refactor: emit `if err != nil` when propagating with `?` [#1251](https://github.com/ivov/lisette/pull/1251) [`314a555`](https://github.com/ivov/lisette/commit/314a555a13ba336d4ef912b81d5ff26cefb89a33)
- refactor: collapse duplicated emit and checker state [#1250](https://github.com/ivov/lisette/pull/1250) [`dc060ec`](https://github.com/ivov/lisette/commit/dc060ecd16224ad01cdb8d7bafe89230e477446a)
- refactor: lower `Map.from` to a Go map literal [#1249](https://github.com/ivov/lisette/pull/1249) [`d0dc1de`](https://github.com/ivov/lisette/commit/d0dc1ded10acd406da4aee76a7fd8acc2b614f50)
- refactor: reword the `Map<K, Unknown>` type mismatch help [#1246](https://github.com/ivov/lisette/pull/1246) [`23b237c`](https://github.com/ivov/lisette/commit/23b237c3ad821ee7db3bfd2a330689a32182890c)


## [0.11.2](https://github.com/ivov/lisette/compare/lisette-v0.11.1...lisette-v0.11.2) - 2026-08-09

### Features

- feat: widen concrete error types through `?` [#1237](https://github.com/ivov/lisette/pull/1237) [`a816e9b`](https://github.com/ivov/lisette/commit/a816e9b059331eb40244bbf4a4fab3f6bb3020b4)
- feat: third-party Go dependencies for scripts [#1234](https://github.com/ivov/lisette/pull/1234) [`3a3ed27`](https://github.com/ivov/lisette/commit/3a3ed27408cedde269f6ac2b2ce397719e80e396)
- feat: auto-import Go package completions in LSP [#1229](https://github.com/ivov/lisette/pull/1229) [`f5ee837`](https://github.com/ivov/lisette/commit/f5ee837b6e587926bc292684b843c6dd3746b7b2)
- feat: SSA parameter nilability analysis for bindgen [#1226](https://github.com/ivov/lisette/pull/1226) [`4334810`](https://github.com/ivov/lisette/commit/43348100ae5640427e49f94960ab92d8a62c4d90)
- feat: allow same-named enum payload fields across variants [#1220](https://github.com/ivov/lisette/pull/1220) [`0e77c71`](https://github.com/ivov/lisette/commit/0e77c71497ffd8cbcc24f035136b454b14f3a075)
- feat: allow bare constants as match patterns [#1219](https://github.com/ivov/lisette/pull/1219) [`7b80e14`](https://github.com/ivov/lisette/commit/7b80e14fd399926168d8d8c3eb5c866a6cf0045b)
- feat: shebang line for scripts [#1218](https://github.com/ivov/lisette/pull/1218) [`ff0c6e2`](https://github.com/ivov/lisette/commit/ff0c6e2fa495e1fddb62080194e8cfff12291898)
- feat: qualify type names in diagnostics [#1214](https://github.com/ivov/lisette/pull/1214) [`894a7d6`](https://github.com/ivov/lisette/commit/894a7d61aca5871de2e3b0145b750b1e7ded8c36)
- feat: diagnostic for unprefixed f-strings [#1208](https://github.com/ivov/lisette/pull/1208) [`76de974`](https://github.com/ivov/lisette/commit/76de9745ed3bade65f0c286b183f6a3179e5541e)
- feat: `lis build` and `lis emit` for scripts [#1207](https://github.com/ivov/lisette/pull/1207) [`28d2f13`](https://github.com/ivov/lisette/commit/28d2f13ba74ce6b49b14b882c8ea9f4e67db5458)

### Fixes

- fix: drop `else` arms that render no output [#1240](https://github.com/ivov/lisette/pull/1240) [`23300c4`](https://github.com/ivov/lisette/commit/23300c4d79a33fb2e0f68e21baf07789c4fecacb)
- fix: prevent cascading parse errors from missing tokens [#1236](https://github.com/ivov/lisette/pull/1236) [`3332ef1`](https://github.com/ivov/lisette/commit/3332ef1f6ada1958936644e7fd35bfe71dcc4cdc)
- fix: reject dependency paths Go would refuse [#1230](https://github.com/ivov/lisette/pull/1230) [`2dff0c8`](https://github.com/ivov/lisette/commit/2dff0c800dae2f124cea8445987056fb8aa04299)
- fix: treat `Unknown` as a Go interface when emitting [#1222](https://github.com/ivov/lisette/pull/1222) [`037ddb8`](https://github.com/ivov/lisette/commit/037ddb889f0ed1ca6fddeb7135e9bbdf46ad3ccb)
- fix: ignore local-only `mut` in function unification [#1223](https://github.com/ivov/lisette/pull/1223) [`6413acf`](https://github.com/ivov/lisette/commit/6413acf1f7d4b53bafdfa04952e483e1d089e5b5)
- fix: prune a script build dir against its own emit [#1217](https://github.com/ivov/lisette/pull/1217) [`8970c34`](https://github.com/ivov/lisette/commit/8970c340849742c83c88da6cb9933e4a9a245ab3)
- fix: stop suggesting `let mut` on function parameters [#1212](https://github.com/ivov/lisette/pull/1212) [`55132fd`](https://github.com/ivov/lisette/commit/55132fdb1b98a1df6474dfd3a5fb67e4a9a710b4)
- fix: suggest `?` in diagnostic only for matching error types [#1211](https://github.com/ivov/lisette/pull/1211) [`671178b`](https://github.com/ivov/lisette/commit/671178b2df91365ddaeec68a046f5adde0caa665)
- fix: reject dot-named package dirs [#1210](https://github.com/ivov/lisette/pull/1210) [`f67d36d`](https://github.com/ivov/lisette/commit/f67d36d59e304a1e199c9520735e9ce76d4eb27e)
- fix: anchor import cycle diagnostic on its imports [#1206](https://github.com/ivov/lisette/pull/1206) [`d2625ee`](https://github.com/ivov/lisette/commit/d2625eeb3f80fa02916eb54afa7995ae22de53ec)

### Internals

- refactor: flatten multi-line help in three diagnostics [#1244](https://github.com/ivov/lisette/pull/1244) [`3156b02`](https://github.com/ivov/lisette/commit/3156b02d568f51dbb68a4320f6e556917446ed06)
- refactor: reshape interface conformance diagnostics [#1243](https://github.com/ivov/lisette/pull/1243) [`988fe65`](https://github.com/ivov/lisette/commit/988fe65ad0b4e45fa4ccc46f7880f101985f3cc4)
- refactor: color operands in test failure labels [#1241](https://github.com/ivov/lisette/pull/1241) [`af53422`](https://github.com/ivov/lisette/commit/af534224f9a277ff515cffc77c8afea21f43ffea)
- refactor: make bindgen failure messages clearer [#1239](https://github.com/ivov/lisette/pull/1239) [`f3ce3d6`](https://github.com/ivov/lisette/commit/f3ce3d65ef50cda8b1664d80bf9129ba40fb4744)
- perf: share one LSP analysis per package [#1238](https://github.com/ivov/lisette/pull/1238) [`93ae3e6`](https://github.com/ivov/lisette/commit/93ae3e6450232b78febfe94679b2d4454fda3a65)
- refactor: consolidate semantic state into single owners [#1233](https://github.com/ivov/lisette/pull/1233) [`b14b667`](https://github.com/ivov/lisette/commit/b14b6673fe4c6098db47e735f272b2fb603d5d01)
- refactor: resolve script imports from declared dependencies [#1232](https://github.com/ivov/lisette/pull/1232) [`f4601b1`](https://github.com/ivov/lisette/commit/f4601b11f2cd6ead96573e9f8a1c09c318d20eff)
- refactor: separate manifest writes from reconciliation [#1231](https://github.com/ivov/lisette/pull/1231) [`4d22a43`](https://github.com/ivov/lisette/commit/4d22a43e3c050a831f5d72dc3630e452c538cc1c)
- refactor: move the typedef package directive into stdlib [#1228](https://github.com/ivov/lisette/pull/1228) [`d5d1b38`](https://github.com/ivov/lisette/commit/d5d1b380fb7721186ad4b60875583f48bed0fffd)
- perf: index file IDs by owning package in large stores [#1227](https://github.com/ivov/lisette/pull/1227) [`e588a41`](https://github.com/ivov/lisette/commit/e588a41009417550f604d432823077bf17e81a94)
- refactor: move brace scanning into lexer [#1216](https://github.com/ivov/lisette/pull/1216) [`c6917d2`](https://github.com/ivov/lisette/commit/c6917d2fc4740fd5f5847bc1f51cbc3a48129bab)
- test: locate `lis` binary via cargo in `lis learn` test [#1213](https://github.com/ivov/lisette/pull/1213) [`18b3f84`](https://github.com/ivov/lisette/commit/18b3f84d5487da0130356dcea2a4e0857e5982b9)
- refactor: align package and module terminology with Go [#1209](https://github.com/ivov/lisette/pull/1209) [`251750a`](https://github.com/ivov/lisette/commit/251750a8e1eb3b39a6da4db8d6a108698170cbc6)
- docs: update stale type param bounds section [#1205](https://github.com/ivov/lisette/pull/1205) [`350e190`](https://github.com/ivov/lisette/commit/350e190dc2e75af07b60e2bf500317686c7ee717)
- refactor: consolidate type-argument scanning [#1203](https://github.com/ivov/lisette/pull/1203) [`86afd24`](https://github.com/ivov/lisette/commit/86afd242fc2dee3dd21a3c555bb0effb8828e4d9)
- ci: mark breaking release via PR label [#1201](https://github.com/ivov/lisette/pull/1201) [`0a7fe2b`](https://github.com/ivov/lisette/commit/0a7fe2b72e5803efc084a523a578131e2fb26907)
- refactor: rename single-file compilation from standalone to script [#1199](https://github.com/ivov/lisette/pull/1199) [`c55b6a6`](https://github.com/ivov/lisette/commit/c55b6a6bcc616ffb3d17a7413dc642abcaa6d68d)


## [0.11.1](https://github.com/ivov/lisette/compare/lisette-v0.11.0...lisette-v0.11.1) - 2026-08-02

### Fixes

- fix: allow autofill of Go structs with hidden fields by default [#1198](https://github.com/ivov/lisette/pull/1198) [`0ab5f68`](https://github.com/ivov/lisette/commit/0ab5f68607a27d304b14ba8504462577b629c320)

### Internals

- chore: version releases by commits, not internal crate APIs [#1196](https://github.com/ivov/lisette/pull/1196) [`4255d9d`](https://github.com/ivov/lisette/commit/4255d9d919e7dc370e1796e2ca51f3158a6de2f1)
- refactor: shed `tokio` [#1195](https://github.com/ivov/lisette/pull/1195) [`8a0ad45`](https://github.com/ivov/lisette/commit/8a0ad453596f4bf3f93245b3292747cc977244a6)
- refactor: simplify `passes` crate data flow [#1194](https://github.com/ivov/lisette/pull/1194) [`169e59c`](https://github.com/ivov/lisette/commit/169e59cbb9cfb93bdbe8f3e73e82b5091b9f1262)
- chore: restore lowercase commit subject enforcement [#1190](https://github.com/ivov/lisette/pull/1190) [`178666a`](https://github.com/ivov/lisette/commit/178666ab1382446535d844a633b8ad34aab302ae)
- chore: upgrade Rust toolchain to 1.97 [#1189](https://github.com/ivov/lisette/pull/1189) [`4b6dd29`](https://github.com/ivov/lisette/commit/4b6dd29b28ecccd74ca470dfd0fc478c4b42fb61)
- refactor: take over diagnostic rendering [#1188](https://github.com/ivov/lisette/pull/1188) [`fbc5f3a`](https://github.com/ivov/lisette/commit/fbc5f3a13c080ed8386c1f58e2a880786dfbb5d2)


## [0.11.0](https://github.com/ivov/lisette/compare/lisette-v0.10.0...lisette-v0.11.0) - 2026-08-02

### Features

- feat: expand `lis check --output unix` [#1181](https://github.com/ivov/lisette/pull/1181) [`59561fe`](https://github.com/ivov/lisette/commit/59561fe12c41e37c8cc88ca8081032f58c55a6b5)
- feat: diagnostic for shadowed lambda captures [#1173](https://github.com/ivov/lisette/pull/1173) [`75967cf`](https://github.com/ivov/lisette/commit/75967cfe4348469686d26b5acd20db133b5e723d)
- feat: diagnostic for redundant import alias [#1164](https://github.com/ivov/lisette/pull/1164) [`7a2bcc7`](https://github.com/ivov/lisette/commit/7a2bcc71002bc7ee4e04b088f71b82a9e69c6a6e)
- feat: SSA divergence analysis for bindgen [#1163](https://github.com/ivov/lisette/pull/1163) [`90c0d38`](https://github.com/ivov/lisette/commit/90c0d3884e665332633f3b97a5151ff186e4c2f2)
- feat: diagnostic for infallible test assertions [#1157](https://github.com/ivov/lisette/pull/1157) [`7d742d9`](https://github.com/ivov/lisette/commit/7d742d968bbc9a4292d461ff768414ba4ea6d0e2)
- feat: diagnostic for needless `continue` [#1156](https://github.com/ivov/lisette/pull/1156) [`8f73e6a`](https://github.com/ivov/lisette/commit/8f73e6a05273026adf58ed30a54537bab3e4a18c)
- feat: SSA parameter mutability analysis for bindgen [#1149](https://github.com/ivov/lisette/pull/1149) [`055001a`](https://github.com/ivov/lisette/commit/055001af14ef9cf0cea521dfa10d88f5b89f76c7)
- feat: diagnostic for redundant `strings` trim guard [#1147](https://github.com/ivov/lisette/pull/1147) [`4623457`](https://github.com/ivov/lisette/commit/46234577dcc796b461d12f5d7b471d289ddead33)
- feat: diagnostic for manual slice extend [#1146](https://github.com/ivov/lisette/pull/1146) [`27cb3bd`](https://github.com/ivov/lisette/commit/27cb3bd1cdf27462bbd024e9304bd825eeb8273d)
- feat: diagnostic for duplicate map keys [#1145](https://github.com/ivov/lisette/pull/1145) [`d1fedd0`](https://github.com/ivov/lisette/commit/d1fedd04290d74f058dd5f5ff8eca32313b85dd4)
- feat: diagnostic for zero-count `strings.Replace` [#1144](https://github.com/ivov/lisette/pull/1144) [`0085e4d`](https://github.com/ivov/lisette/commit/0085e4d6c5959c76412ba2c34b0e3b4c62d4044a)
- feat: `lis add --path` for local interop [#1142](https://github.com/ivov/lisette/pull/1142) [`4138d3d`](https://github.com/ivov/lisette/commit/4138d3d28b4b0c1151ad3965f5424d6efb86952f)
- feat: diagnostic for `fmt.Printf` arity mismatch [#1141](https://github.com/ivov/lisette/pull/1141) [`8c0f9e1`](https://github.com/ivov/lisette/commit/8c0f9e126130ed35887dc523be43ee6284a788d7)
- feat: diagnostic for unconditional recursion [#1140](https://github.com/ivov/lisette/pull/1140) [`0b4229e`](https://github.com/ivov/lisette/commit/0b4229e0c02828db74ca7b7e220d619b61537b55)
- feat: diagnostic for constant cast overflow [#1139](https://github.com/ivov/lisette/pull/1139) [`ae97090`](https://github.com/ivov/lisette/commit/ae97090c504cd63218f9fe7d30aea5f32782ea3c)
- feat: diagnostic for always-true disjunction [#1137](https://github.com/ivov/lisette/pull/1137) [`17fdc60`](https://github.com/ivov/lisette/commit/17fdc6080f1d6add09b49d7ba68853d5983ff084)
- feat: SSA nilability analysis for bindgen [#1133](https://github.com/ivov/lisette/pull/1133) [`0bd658e`](https://github.com/ivov/lisette/commit/0bd658e29df39cc41a73c25e47adc99d6cda477e)

### Fixes

- fix: unify single-file dispatch across commands [#1185](https://github.com/ivov/lisette/pull/1185) [`e779916`](https://github.com/ivov/lisette/commit/e779916aaa1070d507e8e30c158622a64aff4607)
- fix: extend SSA nilability derivation to maps and channels [#1183](https://github.com/ivov/lisette/pull/1183) [`b25d797`](https://github.com/ivov/lisette/commit/b25d7973376759ad91b58c80d02424894da0d062)
- fix: stop exempting `defer` and `task` from discard lints [#1182](https://github.com/ivov/lisette/pull/1182) [`0f2859f`](https://github.com/ivov/lisette/commit/0f2859fedcef737267f0fee1dc10296ce9c1fb0a)
- fix: enforce import placement at the top of the file [#1178](https://github.com/ivov/lisette/pull/1178) [`1f096b5`](https://github.com/ivov/lisette/commit/1f096b5c8f2e539788a4ee12661ef553c52fd235)
- fix: adjust formatting for long control-flow headers [#1174](https://github.com/ivov/lisette/pull/1174) [`c15cca5`](https://github.com/ivov/lisette/commit/c15cca5ffdc79cb65c483a2e7c3f034f9f6e8772)
- fix: extend SSA mutation derivation to interface dispatch [#1172](https://github.com/ivov/lisette/pull/1172) [`aacc2ff`](https://github.com/ivov/lisette/commit/aacc2ff7ce8a33029c4a3fcaed2da6e82bc5ee6a)
- fix: reject Go types whose zero value is unsafe [#1171](https://github.com/ivov/lisette/pull/1171) [`39ab76c`](https://github.com/ivov/lisette/commit/39ab76cabaaeb17103e627750e5c9c96f7f3f8e7)
- fix: derive equality for generics bound by custom interfaces [#1160](https://github.com/ivov/lisette/pull/1160) [`a21935b`](https://github.com/ivov/lisette/commit/a21935b484a6ef353ee0a7c3d7a2bc1ca2ed4af0)
- fix: extend SSA mutation derivation to value receivers [#1158](https://github.com/ivov/lisette/pull/1158) [`ca2f669`](https://github.com/ivov/lisette/commit/ca2f669a6f642ea828f1dde96c0276e231a5bbab)
- fix: inconsistent escape sequence lexing [#1143](https://github.com/ivov/lisette/pull/1143) [`5fe7420`](https://github.com/ivov/lisette/commit/5fe7420ab14e11340a2bf90d223a315dd2304839)

### Internals

- perf: scan imports instead of parsing cache-hit modules [#1187](https://github.com/ivov/lisette/pull/1187) [`98b7d0c`](https://github.com/ivov/lisette/commit/98b7d0cb4aeab3520564b6d2a35d6604106ac6a3)
- refactor: reword diagnostic labels that restate their titles [#1186](https://github.com/ivov/lisette/pull/1186) [`49fa955`](https://github.com/ivov/lisette/commit/49fa955367602100fae2ba180940e02bc9790634)
- refactor: drop the source-cache fallback to a default file [#1184](https://github.com/ivov/lisette/pull/1184) [`c18f0cb`](https://github.com/ivov/lisette/commit/c18f0cbac533f8fef7a2b5e68ea888724ae7cbfa)
- refactor: tailor type-mismatch diagnostic to container widening [#1180](https://github.com/ivov/lisette/pull/1180) [`3021a2d`](https://github.com/ivov/lisette/commit/3021a2d12150980c754c62e86cb629848815aef9)
- chore: use `error` and `wrap_err` in `lis learn` project [#1179](https://github.com/ivov/lisette/pull/1179) [`91be43b`](https://github.com/ivov/lisette/commit/91be43bd99f9e62db7ecdce3f9db68dc01c7356a)
- chore: clean up clippy exemptions and extend lint coverage [#1177](https://github.com/ivov/lisette/pull/1177) [`55f823a`](https://github.com/ivov/lisette/commit/55f823ac9aabcebd8438cab045a6be6b68e4dbd3)
- refactor: reorganize `semantics` crate into smaller modules [#1176](https://github.com/ivov/lisette/pull/1176) [`8e956c8`](https://github.com/ivov/lisette/commit/8e956c8eced484f8afdedfcf232b1da379f66414)
- refactor: simplify semantic state and module discovery [#1175](https://github.com/ivov/lisette/pull/1175) [`84a2318`](https://github.com/ivov/lisette/commit/84a23185a656bf83c682502a30917752499c09f7)
- refactor: simplify pipeline boundaries [#1170](https://github.com/ivov/lisette/pull/1170) [`f3de2dc`](https://github.com/ivov/lisette/commit/f3de2dc91894ebd2cb4cea2e802be7f122d784f8)
- refactor: move entry parsing into analysis [#1169](https://github.com/ivov/lisette/pull/1169) [`e070629`](https://github.com/ivov/lisette/commit/e070629f3c450eb4d77bbd0e56147e1190a470e0)
- refactor: remove desugaring phase [#1168](https://github.com/ivov/lisette/pull/1168) [`9415bff`](https://github.com/ivov/lisette/commit/9415bff3e6746047548c995c2329b16800363fff)
- refactor: tailor comparable-bound diagnostic to equatable types [#1167](https://github.com/ivov/lisette/pull/1167) [`01986c0`](https://github.com/ivov/lisette/commit/01986c0258f05c50a39c15ab63b7a9c312c9981d)
- test: reuse prelude setup across tests [#1166](https://github.com/ivov/lisette/pull/1166) [`cf36674`](https://github.com/ivov/lisette/commit/cf366740b59f31eb03aafcd20011b00d87c22281)
- perf: parallelize `lis format` and cut pretty-printer overhead [#1165](https://github.com/ivov/lisette/pull/1165) [`d1eb039`](https://github.com/ivov/lisette/commit/d1eb0399ea2e860bd6f1d1e6063772428580fd78)
- perf: inline terminal width detection [#1162](https://github.com/ivov/lisette/pull/1162) [`efc10c2`](https://github.com/ivov/lisette/commit/efc10c2a4ecf22d075484e643b0787458645b328)
- perf: shed more dependencies [#1161](https://github.com/ivov/lisette/pull/1161) [`682d0d4`](https://github.com/ivov/lisette/commit/682d0d4e73505cb297d84cad656118f52a758251)
- perf: replace `tower-lsp` with hand-rolled LSP protocol [#1159](https://github.com/ivov/lisette/pull/1159) [`b6feb50`](https://github.com/ivov/lisette/commit/b6feb5009bcdfde1566d4db09a92263677834eb6)
- perf: reduce dependencies [#1155](https://github.com/ivov/lisette/pull/1155) [`9f57693`](https://github.com/ivov/lisette/commit/9f5769345cd787393f36be94290fd1bcabaadb35)
- perf: reduce binary size 20% by skipping stack unwinding [#1154](https://github.com/ivov/lisette/pull/1154) [`525e414`](https://github.com/ivov/lisette/commit/525e4145ee2a064c6e46ecba0af6ad21462ff1ac)
- docs: update stale claim about fresh values [#1151](https://github.com/ivov/lisette/pull/1151) [`2fac42b`](https://github.com/ivov/lisette/commit/2fac42b1c93f708afccfb59540b36f9ee950a9d5)
- perf: remove eager Go version check [#1150](https://github.com/ivov/lisette/pull/1150) [`a41f25e`](https://github.com/ivov/lisette/commit/a41f25e0f898b7607e1a6594ab3964b0be8fe651)
- chore: rebuild playground [#1148](https://github.com/ivov/lisette/pull/1148) [`14b7cc6`](https://github.com/ivov/lisette/commit/14b7cc6da70512fec6dcb08a81ab0eb7f108cbfe)
- ci: report fuzz crashes and job failures separately [#1138](https://github.com/ivov/lisette/pull/1138) [`2853f11`](https://github.com/ivov/lisette/commit/2853f1124fcf14467fda0379b090939cd0eeaf58)
- refactor: derive semantics facts on demand [#1135](https://github.com/ivov/lisette/pull/1135) [`9d03836`](https://github.com/ivov/lisette/commit/9d038362530ef7512f3d2dcc89478d2b17ce7688)


## [0.10.0](https://github.com/ivov/lisette/compare/lisette-v0.9.0...lisette-v0.10.0) - 2026-07-26

### Features

- feat: external tests [#1119](https://github.com/ivov/lisette/pull/1119) [`f31d29d`](https://github.com/ivov/lisette/commit/f31d29db48f8cd39ba7ddfc189d2dded7b4f5bd2)
- feat: add LSP restart command and label-first diagnostics [#1106](https://github.com/ivov/lisette/pull/1106) [`1ac30e2`](https://github.com/ivov/lisette/commit/1ac30e21c58d2d0b8477dd8ae76e53a472ec76ab)
- feat: library projects [#1094](https://github.com/ivov/lisette/pull/1094) [`afb405e`](https://github.com/ivov/lisette/commit/afb405e067f8d45b02b9f361217cbf023875c444)
- feat: flag safe-to-rename interface-satisfying methods [#1093](https://github.com/ivov/lisette/pull/1093) [`c0d5d45`](https://github.com/ivov/lisette/commit/c0d5d45efe452cce6796647ee8be8c91eff7957c)
- feat: interface satisfaction by emitted Go name [#1092](https://github.com/ivov/lisette/pull/1092) [`45ed646`](https://github.com/ivov/lisette/commit/45ed646e1ba501a50145aea77a7b10392d48e4f1)
- feat: bind generics bounded by embedding interfaces or error [#1080](https://github.com/ivov/lisette/pull/1080) [`b1ea902`](https://github.com/ivov/lisette/commit/b1ea9024e797b49b49b60d0286b8a1aa94ac606e)
- feat: `lis check` for orphan modules [#1075](https://github.com/ivov/lisette/pull/1075) [`185ff66`](https://github.com/ivov/lisette/commit/185ff660fdf7f5ead1186e9b370e022870dcc8f4)

### Fixes

- fix: never split a lambda param list to fit a long call [#1118](https://github.com/ivov/lisette/pull/1118) [`ab62199`](https://github.com/ivov/lisette/commit/ab6219925c6ed20c2ce21032191a283ff52a5c36)
- fix: rebuild arrays and tuples whose elements widen to interfaces [#1117](https://github.com/ivov/lisette/pull/1117) [`93bb898`](https://github.com/ivov/lisette/commit/93bb8985386dd0bf4e7d758d0b9fe146fdaaa8a6)
- fix: check function types invariantly at param and return [#1116](https://github.com/ivov/lisette/pull/1116) [`b0f81f1`](https://github.com/ivov/lisette/commit/b0f81f109cf8db5b069533155672d620b108da4b)
- fix: accept Go function values in prelude combinators [#1115](https://github.com/ivov/lisette/pull/1115) [`e0b4879`](https://github.com/ivov/lisette/commit/e0b487998678b46d2a771d1f49afa12e371ff461)
- fix: reject embedding a non-interface in an interface [#1114](https://github.com/ivov/lisette/pull/1114) [`ef984d8`](https://github.com/ivov/lisette/commit/ef984d8494ff237248d95f968b28eb6019870719)
- fix: bound AST depth for long operator chains [#1105](https://github.com/ivov/lisette/pull/1105) [`5a0fccc`](https://github.com/ivov/lisette/commit/5a0fcccdb2a92e8177ad1fc378f0b57ee7f24256)
- fix: emit idiomatic Go casing for constants and private names [#1098](https://github.com/ivov/lisette/pull/1098) [`ab71731`](https://github.com/ivov/lisette/commit/ab717310ebe17e3fac04a3aac82e6a62db2ac0b9)
- fix: stack overflow on circular aliases with growing arguments [#1090](https://github.com/ivov/lisette/pull/1090) [`be4a595`](https://github.com/ivov/lisette/commit/be4a595820856662b87239761b03bea89bf39d60)
- fix: parse `fn` types in tuple struct fields [#1089](https://github.com/ivov/lisette/pull/1089) [`95ba748`](https://github.com/ivov/lisette/commit/95ba74805c184eaa30416f7ecbfa13ce907b1bc6)
- fix: false positives in lints [#1085](https://github.com/ivov/lisette/pull/1085) [`0e8dca4`](https://github.com/ivov/lisette/commit/0e8dca4f0bf5f6fd6f705e4f819c3be53c8166d7)
- fix: preserve tuple type aliases at use sites [#1082](https://github.com/ivov/lisette/pull/1082) [`ce9d275`](https://github.com/ivov/lisette/commit/ce9d2751ce037166eee03eb7e06da803f5767f7a)
- fix: shadowed variable in `else` leaking past diverging `if` [#1084](https://github.com/ivov/lisette/pull/1084) [`03d598e`](https://github.com/ivov/lisette/commit/03d598eaa80817925e01ebaeaf05fbc5d9a507ed)
- fix: enforce generic bounds on nested return types [#1081](https://github.com/ivov/lisette/pull/1081) [`74d1e5a`](https://github.com/ivov/lisette/commit/74d1e5a5293742e9553d15aa73a5cd4eeb42fd42)
- fix: resolve forward-referenced type aliases [#1074](https://github.com/ivov/lisette/pull/1074) [`4564597`](https://github.com/ivov/lisette/commit/4564597d46c4198a8a0d36366652a11d25cc29b0)
- fix: reject variable shadowing imported module [#1073](https://github.com/ivov/lisette/pull/1073) [`4e2c006`](https://github.com/ivov/lisette/commit/4e2c006122d0c979b5e152b6be8d506bc4ac5f4d)
- fix: refresh LSP diagnostics in other open files post-edit [#1070](https://github.com/ivov/lisette/pull/1070) [`c2f92e5`](https://github.com/ivov/lisette/commit/c2f92e55641b849804c7c28e4299f3c5ed0dce8b)

### Internals

- refactor: decompose complex functions [#1132](https://github.com/ivov/lisette/pull/1132) [`ec23a60`](https://github.com/ivov/lisette/commit/ec23a60dd2f26f445f3c12bd259ce935d231154b)
- refactor: remove and forbid `too_many_arguments` exemptions [#1131](https://github.com/ivov/lisette/pull/1131) [`0b5fdfd`](https://github.com/ivov/lisette/commit/0b5fdfda8a2f7af1b26cad579fed25505338cc5d)
- refactor: replace raw LSP test positions with cursor markers [#1130](https://github.com/ivov/lisette/pull/1130) [`abc1cf5`](https://github.com/ivov/lisette/commit/abc1cf50478eb1ca285dbcc7a63facc185d404b1)
- perf: scan project sources once per check [#1129](https://github.com/ivov/lisette/pull/1129) [`23eb82c`](https://github.com/ivov/lisette/commit/23eb82c5fb1109ff49be379a00aef719cf498304)
- refactor: model more semantics state with types [#1128](https://github.com/ivov/lisette/pull/1128) [`575af7e`](https://github.com/ivov/lisette/commit/575af7eee3ce44e4294a66e0d238ede534e518d1)
- refactor: enforce build sequencing in CLI [#1127](https://github.com/ivov/lisette/pull/1127) [`2479b51`](https://github.com/ivov/lisette/commit/2479b51205bd9a9a3fa228cdc06c321a56e42a65)
- refactor: simplify diagnostics collection [#1126](https://github.com/ivov/lisette/pull/1126) [`42ef2b7`](https://github.com/ivov/lisette/commit/42ef2b7cfa61a9656f44248399487589f7bed432)
- refactor: simplify LSP's state model [#1125](https://github.com/ivov/lisette/pull/1125) [`2a085e3`](https://github.com/ivov/lisette/commit/2a085e3257e83de8cc6a3d8bae70bb57b6b8d6d0)
- refactor: simplify diagnostic passes [#1124](https://github.com/ivov/lisette/pull/1124) [`baed5fd`](https://github.com/ivov/lisette/commit/baed5fdd57917192e66f416b2a736999feb24aeb)
- refactor: simplify bindgen [#1123](https://github.com/ivov/lisette/pull/1123) [`26aa2b7`](https://github.com/ivov/lisette/commit/26aa2b7d705a4aa6f4839ac15dd8652abc483722)
- chore: sample LoC backfill at week and month ends in UTC [#1122](https://github.com/ivov/lisette/pull/1122) [`68e7c4e`](https://github.com/ivov/lisette/commit/68e7c4e2e5d88656ba42021e9ca579161aa72569)
- refactor: unify formatter trivia handling [#1121](https://github.com/ivov/lisette/pull/1121) [`e9a613b`](https://github.com/ivov/lisette/commit/e9a613b5e32f0c4494abae36defd81b76f41751d)
- refactor: remove trivia duplication and flatten select arms [#1120](https://github.com/ivov/lisette/pull/1120) [`6f46024`](https://github.com/ivov/lisette/commit/6f46024ff9e886cade8f9f48cf0bc41be6609404)
- refactor: reduce redundant representation state [#1113](https://github.com/ivov/lisette/pull/1113) [`2319347`](https://github.com/ivov/lisette/commit/2319347682d8fea943b0e516b182ee0322e05bad)
- refactor: encode more invariants in type system [#1109](https://github.com/ivov/lisette/pull/1109) [`4550708`](https://github.com/ivov/lisette/commit/45507087b5ac0f4b4681a9f4d2ecb5f593aff66a)
- refactor: restyle test report [#1108](https://github.com/ivov/lisette/pull/1108) [`fc853fb`](https://github.com/ivov/lisette/commit/fc853fbb69ade05b7548f367e0c4341b25ed874d)
- ci: seed fuzz targets and cover missing operators [#1107](https://github.com/ivov/lisette/pull/1107) [`bb5f6b4`](https://github.com/ivov/lisette/commit/bb5f6b47575d96972d6158a810e1d279000a4b70)
- refactor: polish arithmetic, type name, and interface diagnostics [#1104](https://github.com/ivov/lisette/pull/1104) [`852d210`](https://github.com/ivov/lisette/commit/852d2102e606f2c779199137d8ee28a8ab1cb382)
- refactor: emit idiomatic Go for chains, errors, and key-only loops [#1103](https://github.com/ivov/lisette/pull/1103) [`0773678`](https://github.com/ivov/lisette/commit/077367874e1825d574d760409f2344275419397d)
- refactor: simplify syntax representations [#1100](https://github.com/ivov/lisette/pull/1100) [`5135b35`](https://github.com/ivov/lisette/commit/5135b35807bbc210bc211a9626391a767943afa8)
- refactor: remodel emit invariants [#1099](https://github.com/ivov/lisette/pull/1099) [`02b13a0`](https://github.com/ivov/lisette/commit/02b13a0ea7a23bbb1824e1435084d36ac1d23393)
- refactor: simplify inference flows [#1097](https://github.com/ivov/lisette/pull/1097) [`8fef96b`](https://github.com/ivov/lisette/commit/8fef96b3111d59cecb57f8178142470a1195a8e8)
- chore: sample month-end commits in LoC backfill [#1096](https://github.com/ivov/lisette/pull/1096) [`a52895d`](https://github.com/ivov/lisette/commit/a52895d4ebc28abcc8f38ee3f6ea660ee1fbdb7b)
- refactor: tighten visibility and remove dead code [#1095](https://github.com/ivov/lisette/pull/1095) [`1acd340`](https://github.com/ivov/lisette/commit/1acd3408bbd3bb585d8707872318528bb3a7f217)
- refactor: extract check-handler compile and report helpers [#1091](https://github.com/ivov/lisette/pull/1091) [`c0ed9c4`](https://github.com/ivov/lisette/commit/c0ed9c46d96b921cac40c94f52edb46d3fa93491)
- refactor: suggest `error` for `Err` in type position [#1088](https://github.com/ivov/lisette/pull/1088) [`43ded48`](https://github.com/ivov/lisette/commit/43ded482f2760b9bee83e797382e241c9811016c)
- ci: enforce block-style snapshot descriptions [#1086](https://github.com/ivov/lisette/pull/1086) [`af6c3ee`](https://github.com/ivov/lisette/commit/af6c3ee226783a820884a715a80001c2c46a8a2b)
- refactor: model project kind and shared project layout [#1083](https://github.com/ivov/lisette/pull/1083) [`f0b34c6`](https://github.com/ivov/lisette/commit/f0b34c6bc71572efe75b76e60c57273b08b3d3b6)
- refactor: drop getters that mirror public fields [#1079](https://github.com/ivov/lisette/pull/1079) [`1cccc2f`](https://github.com/ivov/lisette/commit/1cccc2f40610970d972d717af4c2dd7ac356abd6)
- refactor: simplify cache persistence [#1078](https://github.com/ivov/lisette/pull/1078) [`4ac94a2`](https://github.com/ivov/lisette/commit/4ac94a265c77577f7577a4e094900e6e12a573be)
- refactor: simplify select channel handling [#1077](https://github.com/ivov/lisette/pull/1077) [`96286bc`](https://github.com/ivov/lisette/commit/96286bc3f55e5399f45bca020e60a519902218c2)
- refactor: unify generic bound handling [#1072](https://github.com/ivov/lisette/pull/1072) [`5a3f855`](https://github.com/ivov/lisette/commit/5a3f8554acf570c21727eb7a346db947a19a0a48)


## [0.9.0](https://github.com/ivov/lisette/compare/lisette-v0.8.0...lisette-v0.9.0) - 2026-07-19

### Features

- feat: lint for discarding a unit expression [#1064](https://github.com/ivov/lisette/pull/1064) [`4171e63`](https://github.com/ivov/lisette/commit/4171e6398f9e14a3ff758a7da0d1939f4c409862)
- feat: `lis check --deny warnings` [#1042](https://github.com/ivov/lisette/pull/1042) [`a1aa9da`](https://github.com/ivov/lisette/commit/a1aa9da4304a0dae70768d52fd9cfb7ad3f61a6b)
- feat: `Slice.make` and `Slice.reserve` [#1026](https://github.com/ivov/lisette/pull/1026) [`616025f`](https://github.com/ivov/lisette/commit/616025fb2db664b01e43264e6f7b9880ad79b807)
- feat: file comments [#1013](https://github.com/ivov/lisette/pull/1013) [`85a7242`](https://github.com/ivov/lisette/commit/85a72423d892ad450f1746f1a2e3f7603d5e0ec2)

### Fixes

- fix: enforce generic bounds on indirect uses of bounded types [#1066](https://github.com/ivov/lisette/pull/1066) [`b8e8d6c`](https://github.com/ivov/lisette/commit/b8e8d6c5323425b2aa8f874a58da62ee2927d3cf)
- fix: collision between built-in `Array` and third-party `Array` [#1065](https://github.com/ivov/lisette/pull/1065) [`2856c2e`](https://github.com/ivov/lisette/commit/2856c2e2dc1ed752b8348be8f1ae3a60cd387938)
- fix: reject generic function used as a value with uninferable type [#1060](https://github.com/ivov/lisette/pull/1060) [`443df9f`](https://github.com/ivov/lisette/commit/443df9fdd3a6ceccec212f531715e0be55737a4d)
- fix: reject uninferred bounded type args in construction [#1053](https://github.com/ivov/lisette/pull/1053) [`50774c7`](https://github.com/ivov/lisette/commit/50774c79254d599dd085f2369ca4c7fabb3e16d6)
- fix: tighten `reference_aliases_sibling` lint [#1050](https://github.com/ivov/lisette/pull/1050) [`ab72f1b`](https://github.com/ivov/lisette/commit/ab72f1b23b76fdc0aa6bb12ed3e0e874e05a8940)
- fix: interface satisfaction for generic `Result` methods [#1046](https://github.com/ivov/lisette/pull/1046) [`7745077`](https://github.com/ivov/lisette/commit/7745077902de90cfde6d1b91cb8c526befd69ef7)
- fix: allow suppressing unused symbol lints [#1044](https://github.com/ivov/lisette/pull/1044) [`0fb4dce`](https://github.com/ivov/lisette/commit/0fb4dce2a39d68768084219e895995003b27e4bd)
- fix: make `#[json]` struct field capitalization consistent [#1043](https://github.com/ivov/lisette/pull/1043) [`523fbbb`](https://github.com/ivov/lisette/commit/523fbbb417454b4eb743449cd8de3e5067672645)
- fix: reject missing transitive generic bounds [#1039](https://github.com/ivov/lisette/pull/1039) [`48c6883`](https://github.com/ivov/lisette/commit/48c68835ffdaa11621c2f47ff8486db7f2eb57ef)
- fix: aliased import whose name conflicts with a Go import [#1038](https://github.com/ivov/lisette/pull/1038) [`3783b52`](https://github.com/ivov/lisette/commit/3783b52a0474ad681f2b26824bbf41ab0dd49781)
- fix: preserve interface type in optional field [#1037](https://github.com/ivov/lisette/pull/1037) [`06e939a`](https://github.com/ivov/lisette/commit/06e939ae3e77d7f3bb0a82af59b368293b41312c)
- fix!: reject `self` on interface methods [#1033](https://github.com/ivov/lisette/pull/1033) [`101fd72`](https://github.com/ivov/lisette/commit/101fd72ebf24c266fd2869eb5042f7a95e49a138)
- fix: preserve mutations through `Ref` method receivers [#1032](https://github.com/ivov/lisette/pull/1032) [`b99edd6`](https://github.com/ivov/lisette/commit/b99edd6deb91b4fd603d0a29d785583ecba1463a)
- fix: reject non-constructor names in match patterns [#1029](https://github.com/ivov/lisette/pull/1029) [`7519a70`](https://github.com/ivov/lisette/commit/7519a7008c5fdb1f46fb6a921a07ca89e9ff9763)
- fix: stop rejecting generic returns constrained by builtins [#1028](https://github.com/ivov/lisette/pull/1028) [`f8973d3`](https://github.com/ivov/lisette/commit/f8973d39f46736dc94819a247e5e823799e144d1)
- fix: reject references to interface values [#1023](https://github.com/ivov/lisette/pull/1023) [`ba506a3`](https://github.com/ivov/lisette/commit/ba506a32a018995b70964382adcfdec2262db1bb)
- fix: prevent unintended mutation from `append` aliasing [#1017](https://github.com/ivov/lisette/pull/1017) [`4ff43be`](https://github.com/ivov/lisette/commit/4ff43be9787045886ec9aea68c385fb853d95366)
- fix: require `mut` for `copy_from` [#1014](https://github.com/ivov/lisette/pull/1014) [`7debe4e`](https://github.com/ivov/lisette/commit/7debe4e0de82ef96f87e8ebdb115fbf91277b50e)
- fix: make empty slice literals consistent with constructors [#1011](https://github.com/ivov/lisette/pull/1011) [`8ad90fa`](https://github.com/ivov/lisette/commit/8ad90fa4828caed917317c399f5a43fffe65bf0e)
- fix: stop rejecting valid self-referential generic types [#1010](https://github.com/ivov/lisette/pull/1010) [`735f6e1`](https://github.com/ivov/lisette/commit/735f6e176801cd6086bb6cceae7dbcda0e40359a)

### Internals

- refactor: reword `reference_aliases_sibling` helptext [#1063](https://github.com/ivov/lisette/pull/1063) [`327c8b0`](https://github.com/ivov/lisette/commit/327c8b032f6570431f06df57394c4203a31e159f)
- perf: drop raw Go-stdlib cache before inference [#1052](https://github.com/ivov/lisette/pull/1052) [`26c92e7`](https://github.com/ivov/lisette/commit/26c92e7ca027f18d143ab8fe572e75a32cad00c6)
- refactor: reword mutable receiver interface diagnostic [#1031](https://github.com/ivov/lisette/pull/1031) [`cf3502d`](https://github.com/ivov/lisette/commit/cf3502d373b7916c22c136c60e9ed1f334637dd8)
- perf: resolve display paths without per-file syscalls [#1018](https://github.com/ivov/lisette/pull/1018) [`3c1837a`](https://github.com/ivov/lisette/commit/3c1837a6deaa204ce70ca8c699e1ee6083c4bf77)
- docs: improve `lis doc` formatting [#1016](https://github.com/ivov/lisette/pull/1016) [`f2290e6`](https://github.com/ivov/lisette/commit/f2290e6f9cdb003e6f1fc0093c3597c65e8f3274)
- docs: expand prelude docs [#1015](https://github.com/ivov/lisette/pull/1015) [`14e7636`](https://github.com/ivov/lisette/commit/14e7636aa255b08a7d7d83f89ebf801f9a7e0578)
- docs: expand array coverage [#1005](https://github.com/ivov/lisette/pull/1005) [`fdbffb8`](https://github.com/ivov/lisette/commit/fdbffb83f4de2a621e9ec95db0f50f5b7aa245e7)


## [0.8.0](https://github.com/ivov/lisette/compare/lisette-v0.7.0...lisette-v0.8.0) - 2026-07-11

### Features

- feat: polish array API, diagnostics, tooling [#996](https://github.com/ivov/lisette/pull/996) [`0efc0be`](https://github.com/ivov/lisette/commit/0efc0bec291c56990e30b02a9d6d16a5c3b2af1d)
- feat!: interop for fixed-size arrays [#977](https://github.com/ivov/lisette/pull/977) [`ba91e4c`](https://github.com/ivov/lisette/commit/ba91e4c69acb145dd950ffbdf98cf4ac7c99880e)
- feat: fixed-size arrays [#938](https://github.com/ivov/lisette/pull/938) [`7cd5cda`](https://github.com/ivov/lisette/commit/7cd5cda4b5e3a4d2c66ab22346c78cdd00286124)

### Fixes

- fix: close tree-sitter grammar gaps [#1002](https://github.com/ivov/lisette/pull/1002) [`2ec24b1`](https://github.com/ivov/lisette/commit/2ec24b148397803174d0dac5c9bce56a958be53e)
- fix: shut down language server gracefully [#1001](https://github.com/ivov/lisette/pull/1001) [`a9ea2f8`](https://github.com/ivov/lisette/commit/a9ea2f856505113708150ab17ee853a43f3a94f3)
- fix!: reject generic bounds that were never declared [#999](https://github.com/ivov/lisette/pull/999) [`a4141d0`](https://github.com/ivov/lisette/commit/a4141d0c3872aeb42612a6d641189ce6c7a7042f)
- fix: let Go infer method call type arguments [#993](https://github.com/ivov/lisette/pull/993) [`5bae4a4`](https://github.com/ivov/lisette/commit/5bae4a43c827e88907a9e7e7cb335286210385cf)
- fix: convert `Option` values across Go callable boundaries [#991](https://github.com/ivov/lisette/pull/991) [`8fbbd1b`](https://github.com/ivov/lisette/commit/8fbbd1bc2989f5f1b47215a86c0f3c912f7ef252)
- fix: distinguish between same-named structs in unused field lint [#987](https://github.com/ivov/lisette/pull/987) [`b850c8b`](https://github.com/ivov/lisette/commit/b850c8bbdf395ea9512400fd3e491dd619b5118e)
- fix: follow embed promotion in unused struct field lint [#985](https://github.com/ivov/lisette/pull/985) [`31fdd72`](https://github.com/ivov/lisette/commit/31fdd727c2f3a77d02f2e9eae6d2f94eb5d5fe2f)
- fix: reject built-in types as interface values [#984](https://github.com/ivov/lisette/pull/984) [`72f90b5`](https://github.com/ivov/lisette/commit/72f90b5ff4332ea97a3df682bc6fd4aceb2aabbf)
- fix: reject enum variant spread when fields may be absent [#979](https://github.com/ivov/lisette/pull/979) [`075d708`](https://github.com/ivov/lisette/commit/075d708ac4af71325eceb601b4ba3e04de7226c4)
- fix: `#[display]` for embeddings [#975](https://github.com/ivov/lisette/pull/975) [`2b18e84`](https://github.com/ivov/lisette/commit/2b18e84e6654900be74acc0b419f7b2884fc9a55)
- fix: preserve Go's `uintptr` in typedefs [#971](https://github.com/ivov/lisette/pull/971) [`084c309`](https://github.com/ivov/lisette/commit/084c3090c34c1242e0f1350c6558c83f54e59b4e)
- fix: sentinel-returning Go functions as values [#970](https://github.com/ivov/lisette/pull/970) [`88065b7`](https://github.com/ivov/lisette/commit/88065b7ebd48c4223b61cd552b42fabf412ac544)
- fix: equality on recursive enums [#969](https://github.com/ivov/lisette/pull/969) [`680f8a0`](https://github.com/ivov/lisette/commit/680f8a06c3fbcf2acd359358d93a40744795ccbc)
- fix: `fmt.Println` for concatenated f-strings [#968](https://github.com/ivov/lisette/pull/968) [`6cc85b0`](https://github.com/ivov/lisette/commit/6cc85b0d47056c4277939d55ea2b85156317bb24)
- fix: emit pointer indirection for indirect enum recursion [#966](https://github.com/ivov/lisette/pull/966) [`039eb73`](https://github.com/ivov/lisette/commit/039eb73d60dd20267479aa134a14f15ba729849d)

### Internals

- chore: rebuild playground [#1000](https://github.com/ivov/lisette/pull/1000) [`f34a066`](https://github.com/ivov/lisette/commit/f34a066083fdbceac357b2db17ad4a305f6af155)
- docs: surface fixed-size arrays [#998](https://github.com/ivov/lisette/pull/998) [`75673b4`](https://github.com/ivov/lisette/commit/75673b48490ae8ee6e45bc5110f885eed77d1b5e)
- refactor: derive emit facts upstream [#997](https://github.com/ivov/lisette/pull/997) [`c6f515b`](https://github.com/ivov/lisette/commit/c6f515b7cfe4f24b18677161574a880ce2ebf85a)
- refactor: preserve lexical control targets when lowering [#995](https://github.com/ivov/lisette/pull/995) [`7325e75`](https://github.com/ivov/lisette/commit/7325e759329bb2365bdecf95141b129b23dfd632)
- refactor: give each emitted file its own package namespace [#994](https://github.com/ivov/lisette/pull/994) [`32723ee`](https://github.com/ivov/lisette/commit/32723ee250ad0ca0662b505dac0e6e68b8b769fd)
- refactor: model recursive Go slot layouts with provenance [#990](https://github.com/ivov/lisette/pull/990) [`01cb446`](https://github.com/ivov/lisette/commit/01cb446f9271fa366b6c94dba271508e891f0b27)
- refactor: record side effects when lowering expressions [#989](https://github.com/ivov/lisette/pull/989) [`6c99aa5`](https://github.com/ivov/lisette/commit/6c99aa5dbfff87812a4914e2bc9e771a3e34def7)
- refactor: unify how calls resolve their Go signature [#988](https://github.com/ivov/lisette/pull/988) [`1e6516b`](https://github.com/ivov/lisette/commit/1e6516bfccb12a5334e2d4d66a28519fdfe6b3a6)
- perf: parallelize source hashing and test-module discovery [#986](https://github.com/ivov/lisette/pull/986) [`f5dde91`](https://github.com/ivov/lisette/commit/f5dde91a6b61c96b1be84f6e2f3b0c338f471cfd)
- ci: rename LoC action [#982](https://github.com/ivov/lisette/pull/982) [`7123691`](https://github.com/ivov/lisette/commit/7123691f88839f427965bbf75d454413d47588e5)
- ci: track production lines of code over time [#981](https://github.com/ivov/lisette/pull/981) [`7c9da0e`](https://github.com/ivov/lisette/commit/7c9da0ea24d3117af8fc5bef095efd882126b015)
- perf: skip and parallelize the typedef import scan [#980](https://github.com/ivov/lisette/pull/980) [`07fcbaf`](https://github.com/ivov/lisette/commit/07fcbafe15992d35c37a5854548420ba91c0c052)
- refactor: walk pattern decision trees directly in emit [#978](https://github.com/ivov/lisette/pull/978) [`03dd153`](https://github.com/ivov/lisette/commit/03dd1530c22ad2f5be03bf6252427de47267e6b4)
- refactor: rename zero-fill to autofill [#976](https://github.com/ivov/lisette/pull/976) [`3361559`](https://github.com/ivov/lisette/commit/3361559adec844d3d39b739128a026b5a73dbe4b)
- refactor: unify reserved-name escaping [#974](https://github.com/ivov/lisette/pull/974) [`9975cb3`](https://github.com/ivov/lisette/commit/9975cb353d3ac53d0fb1754113d7354307ee30df)
- refactor: rework generic type param name tracking [#972](https://github.com/ivov/lisette/pull/972) [`5e70796`](https://github.com/ivov/lisette/commit/5e707965ed0b4d619c09cdac42cce5b1017cf72e)
- chore: bump crossbeam-epoch for RUSTSEC-2026-0204 [#973](https://github.com/ivov/lisette/pull/973) [`df9ae84`](https://github.com/ivov/lisette/commit/df9ae84c150bfa28b3de19962ed990424324fd01)
- refactor: simplify `mut` aliasing protection [#967](https://github.com/ivov/lisette/pull/967) [`6d86cc5`](https://github.com/ivov/lisette/commit/6d86cc5aef201c166cf5950d0da66be8729541fb)
- refactor: skip `Result` for Go-interop `?` in `try` blocks [#965](https://github.com/ivov/lisette/pull/965) [`6b9ce9d`](https://github.com/ivov/lisette/commit/6b9ce9dbe7043eca38d0b59eedefeadb43e2924c)
- refactor: report signed lower bound in overflow helptext [#963](https://github.com/ivov/lisette/pull/963) [`6fde535`](https://github.com/ivov/lisette/commit/6fde535050cc130a6c42c4669748f30fc26fd3cd)
- test: cover prelude channel close safety [#962](https://github.com/ivov/lisette/pull/962) [`ca5f8d4`](https://github.com/ivov/lisette/commit/ca5f8d41bcf4224ad33cdc3c7ea44f6b722cb7e8)


## [0.7.0](https://github.com/ivov/lisette/compare/lisette-v0.6.0...lisette-v0.7.0) - 2026-07-04

### Features

- feat: extend `mut` aliasing protection to collection wrappers [#957](https://github.com/ivov/lisette/pull/957) [`066984a`](https://github.com/ivov/lisette/commit/066984a065f0ce893da7e7b53021119ff15afaaa)
- feat: mutable bindings must own their value [#951](https://github.com/ivov/lisette/pull/951) [`2244b8b`](https://github.com/ivov/lisette/commit/2244b8b8fd0b05fa29023523100ce4893b640294)
- feat: autofix collapsible match lint [#948](https://github.com/ivov/lisette/pull/948) [`ae1ccf8`](https://github.com/ivov/lisette/commit/ae1ccf82d89a3d9e47f07f893f22b511c01df7b3)
- feat: autofix five more lints [#947](https://github.com/ivov/lisette/pull/947) [`95561e1`](https://github.com/ivov/lisette/commit/95561e1521bfe336a3cd91b36c44caeca6721c3b)
- feat: autofix 25 more lints [#941](https://github.com/ivov/lisette/pull/941) [`97c4719`](https://github.com/ivov/lisette/commit/97c471952575d46a15dc9439514d4dbc63ec8bac)
- feat: report all missing cases and redundant match arms [#935](https://github.com/ivov/lisette/pull/935) [`b62bc84`](https://github.com/ivov/lisette/commit/b62bc842d8ebaa1f4504924aa3c4f846dedc7b1a)
- feat: autofix seven more lints [#932](https://github.com/ivov/lisette/pull/932) [`120eb8e`](https://github.com/ivov/lisette/commit/120eb8e8a987911f19ab20fc0b5177ade32d5a8f)
- feat: autofix nine more lints [#930](https://github.com/ivov/lisette/pull/930) [`e819ec0`](https://github.com/ivov/lisette/commit/e819ec010fe9f3758d45e961a0d9a11acb3dd26f)
- feat: `lis add --replace` to substitute Go dependencies [#925](https://github.com/ivov/lisette/pull/925) [`4b5d2d4`](https://github.com/ivov/lisette/commit/4b5d2d4ac2233a7d6d7dbdc074981c88feffe933)
- feat: `lis check --fix` to autofix diagnostics [#924](https://github.com/ivov/lisette/pull/924) [`2161f4a`](https://github.com/ivov/lisette/commit/2161f4a80d4657fefda12948e0e3a0aea39171a0)

### Fixes

- fix: reject type names in value position [#960](https://github.com/ivov/lisette/pull/960) [`989b7c9`](https://github.com/ivov/lisette/commit/989b7c9bb2f7eb9d1f8b36914040d366d0229025)
- fix: silence unused `mut` warning inside erroring functions [#956](https://github.com/ivov/lisette/pull/956) [`a9680cb`](https://github.com/ivov/lisette/commit/a9680cb453176900ae320eaf2b2495a974121f9e)
- fix: keep options tagged when crossing into Go's `any` [#955](https://github.com/ivov/lisette/pull/955) [`2913cd9`](https://github.com/ivov/lisette/commit/2913cd91abd0e58eeb3dfdc207ff3365e15573d1)
- fix: reject polymorphic recursion [#953](https://github.com/ivov/lisette/pull/953) [`1f4ecdf`](https://github.com/ivov/lisette/commit/1f4ecdf312e4f57eb5dcaba13cfb24c418393c94)
- fix: correct division-by-zero help text for float divisors [#952](https://github.com/ivov/lisette/pull/952) [`3cbcbf2`](https://github.com/ivov/lisette/commit/3cbcbf24a441f32662bca499f2dd9a7b0ab21b13)
- fix: reject map bracket reads when type has no zero value [#950](https://github.com/ivov/lisette/pull/950) [`76d6cf0`](https://github.com/ivov/lisette/commit/76d6cf079abae371b38d96795fdbdf0c1e387e30)
- fix: parenthesize nested negation to avoid Go decrement token [#946](https://github.com/ivov/lisette/pull/946) [`bec4fae`](https://github.com/ivov/lisette/commit/bec4faebf392006ed5b5bb4d1917dece44e53608)
- fix: interpolate rune type aliases as characters [#945](https://github.com/ivov/lisette/pull/945) [`92e9a1d`](https://github.com/ivov/lisette/commit/92e9a1dd5f8176d74d7c3b707b8bbe435b92f851)
- fix: preserve NaN semantics in negated comparisons [#944](https://github.com/ivov/lisette/pull/944) [`b94de0e`](https://github.com/ivov/lisette/commit/b94de0efc6b18be2945960f581d34b3c631325e1)
- fix: enforce left-to-right eval order [#943](https://github.com/ivov/lisette/pull/943) [`87c2487`](https://github.com/ivov/lisette/commit/87c248712ff374803f1eb0fd409ef244733ca592)
- fix: label continue in select arms to target user loop [#942](https://github.com/ivov/lisette/pull/942) [`1e030a1`](https://github.com/ivov/lisette/commit/1e030a1024c593c5975db3bb3a62ddac69bdb953)
- fix: `#[json(omitempty)]` on `Option` fields [#939](https://github.com/ivov/lisette/pull/939) [`11d40db`](https://github.com/ivov/lisette/commit/11d40dbc783ac85d95e709c0861b87bcf9283690)
- fix: follow type-var chains iteratively to avoid stack overflow [#936](https://github.com/ivov/lisette/pull/936) [`316e663`](https://github.com/ivov/lisette/commit/316e663797ab10f6521017ff1874e19893ab279f)
- fix!: align `Slice.append` with Go semantics [#933](https://github.com/ivov/lisette/pull/933) [`89389e5`](https://github.com/ivov/lisette/commit/89389e51ad8dbe6cf4114667e8b1eed60857b57d)
- fix: lint unused value as loop body's final statement [#931](https://github.com/ivov/lisette/pull/931) [`f54073c`](https://github.com/ivov/lisette/commit/f54073c7d84b3f15260532488c57f2a564f60a0d)
- fix: missing write-back for bare-statement slice append/extend [#926](https://github.com/ivov/lisette/pull/926) [`df26dea`](https://github.com/ivov/lisette/commit/df26dea27e01abeb65e8e90035df87f2097ff51e)
- fix: unused import warning for interface and const uses [#919](https://github.com/ivov/lisette/pull/919) [`15201a9`](https://github.com/ivov/lisette/commit/15201a9269d139edb47ccc7c39d785ca08509e9a)
- fix: allow `mut` parsing in function types [#916](https://github.com/ivov/lisette/pull/916) [`3ec2e8f`](https://github.com/ivov/lisette/commit/3ec2e8fd7b53885c33f7d91f93a281d4d6fffbe0)

### Internals

- test: normalize snapshot descriptions to block style [#959](https://github.com/ivov/lisette/pull/959) [`73bde11`](https://github.com/ivov/lisette/commit/73bde111c21e574c5bea70dfd1627630e9bdcd15)
- chore: no false foreign-type errors when editing prelude source [#958](https://github.com/ivov/lisette/pull/958) [`389aa1e`](https://github.com/ivov/lisette/commit/389aa1e5068c1ead2c12113b4d50aa9ef7521d98)
- docs: update stale examples [#954](https://github.com/ivov/lisette/pull/954) [`d69352f`](https://github.com/ivov/lisette/commit/d69352fbb6bac85dae23df9bce6dec2903efb55c)
- refactor: share Go name computation between checker and emit [#940](https://github.com/ivov/lisette/pull/940) [`c35c334`](https://github.com/ivov/lisette/commit/c35c33482c27e91d60b51a06fee82866ca52c76d)
- test: exercise uncovered prelude methods in e2e tests [#934](https://github.com/ivov/lisette/pull/934) [`1ab95e5`](https://github.com/ivov/lisette/commit/1ab95e50642cd413aa9f7ce3f895a1e013674465)
- refactor: accept integer literals in type argument position [#928](https://github.com/ivov/lisette/pull/928) [`634c483`](https://github.com/ivov/lisette/commit/634c483329f627d77fed973d9b6a6d4107a57d50)
- ci: allow initial backticks in PR title check [#917](https://github.com/ivov/lisette/pull/917) [`4b6bf10`](https://github.com/ivov/lisette/commit/4b6bf1050c9a4dbc1b57048438080c123b33cc05)
- refactor: reduce cyclomatic complexity in emit crate [#914](https://github.com/ivov/lisette/pull/914) [`b1206f2`](https://github.com/ivov/lisette/commit/b1206f2741f40ea5c82b20c039aa184bf124285c)


## [0.6.0](https://github.com/ivov/lisette/compare/lisette-v0.5.0...lisette-v0.6.0) - 2026-06-28

### Features

- feat: clearer errors for generic syntax and missing block value [#912](https://github.com/ivov/lisette/pull/912) [`f6319be`](https://github.com/ivov/lisette/commit/f6319be703f2b54fd1bd58ea4e41b8085051e989)
- feat: add `.lis` file icon to VSCode and IntelliJ extensions [#905](https://github.com/ivov/lisette/pull/905) [`60db9b2`](https://github.com/ivov/lisette/commit/60db9b26ddae447af102f2589513ed910dfff56e)
- feat: autocomplete struct field names [#888](https://github.com/ivov/lisette/pull/888) [`d07c32e`](https://github.com/ivov/lisette/commit/d07c32e8ca06a8abc939752213a04d641d977041)
- feat: inline subscript assignment targets [#890](https://github.com/ivov/lisette/pull/890) [`b42764b`](https://github.com/ivov/lisette/commit/b42764b9b5b132bad4492fe68549fc99482334fc)
- feat: suggest tuple for bare multi-value return [#873](https://github.com/ivov/lisette/pull/873) [`72566ea`](https://github.com/ivov/lisette/commit/72566eaa7d2f30aa8fff2abfef0220eb8f729059)
- feat: lint to suggest `+= 1` for `foo++` [#872](https://github.com/ivov/lisette/pull/872) [`cd9b594`](https://github.com/ivov/lisette/commit/cd9b594348251ede8c80769d842e533f8c195bb9)
- feat: emit compact go for nil-guarded result/partial calls [#870](https://github.com/ivov/lisette/pull/870) [`b5d5908`](https://github.com/ivov/lisette/commit/b5d59087cac54263bb3681536c93006df5777bd9)

### Fixes

- fix: flag public PascalCase methods in snake_case lint [#904](https://github.com/ivov/lisette/pull/904) [`a9276a9`](https://github.com/ivov/lisette/commit/a9276a956631730ef842b2d9f5fa02fb50b0ee07)
- fix: keep a single lhs copy in compound assignments [#896](https://github.com/ivov/lisette/pull/896) [`5f4c80e`](https://github.com/ivov/lisette/commit/5f4c80e67c51fb193a96a67cf1bdadc14379c6df)
- fix: widen snake_case and PascalCase lint coverage [#883](https://github.com/ivov/lisette/pull/883) [`df01f8c`](https://github.com/ivov/lisette/commit/df01f8c9e21b0ffa5bb31e9c03d12aa822d34e74)
- fix: allow imported constants in const expressions [#871](https://github.com/ivov/lisette/pull/871) [`b6aee9f`](https://github.com/ivov/lisette/commit/b6aee9fd52f0e702d2772c93cd4f08e66b66ee35)

### Internals

- ci: allow initial backticks in commit msg subjects [#907](https://github.com/ivov/lisette/pull/907) [`00c4126`](https://github.com/ivov/lisette/commit/00c41269bc1bed04cc663c6587a093711033b4c8)
- perf: parallelize cache writes [#906](https://github.com/ivov/lisette/pull/906) [`8659a7b`](https://github.com/ivov/lisette/commit/8659a7bc05e0336bc611b1ced56b4d913c3266ba)
- perf: one-pass typedef generation for Go dependencies [#903](https://github.com/ivov/lisette/pull/903) [`7e695c6`](https://github.com/ivov/lisette/commit/7e695c61691a28cef5c1804ecd45baffab91897e)
- chore: bump intellij plugin to 0.1.1 [#901](https://github.com/ivov/lisette/pull/901) [`0771dc8`](https://github.com/ivov/lisette/commit/0771dc8bdda100aff7971ee639afb9a353bd4991)
- perf: batch typedef generation for faster cold builds [#897](https://github.com/ivov/lisette/pull/897) [`df23d0b`](https://github.com/ivov/lisette/commit/df23d0b41bf1c65d6eb36164652e80ce05093850)
- test: dogfood test runner via e2e suite [#891](https://github.com/ivov/lisette/pull/891) [`2798ce5`](https://github.com/ivov/lisette/commit/2798ce5f0284abef331facb04b66dbcbcba30445)
- chore: add zed-release recipe [#885](https://github.com/ivov/lisette/pull/885) [`f422086`](https://github.com/ivov/lisette/commit/f4220866c6fb44ac030226615158421e8a52b63e)
- refactor: extract dep reconciliation [#884](https://github.com/ivov/lisette/pull/884) [`4cd4be7`](https://github.com/ivov/lisette/commit/4cd4be7c9426041baa14a1b375b514016d9dc5f7)
- refactor: share type classification between checker and emit [#875](https://github.com/ivov/lisette/pull/875) [`7f90e36`](https://github.com/ivov/lisette/commit/7f90e36ff2a834f9ce0a84cc9d21d418ba850be9)
- perf: free discarded cache-hit parses in parallel [#874](https://github.com/ivov/lisette/pull/874) [`8ba205c`](https://github.com/ivov/lisette/commit/8ba205cc17ec985c2a284cb4c84edd606e964bfb)
- test: make report rendering independent of terminal width [#867](https://github.com/ivov/lisette/pull/867) [`f228c3a`](https://github.com/ivov/lisette/commit/f228c3a49c454f52e7c967adb190bace9f9a481a)


## [0.5.0](https://github.com/ivov/lisette/compare/lisette-v0.4.4...lisette-v0.5.0) - 2026-06-24

### Fixes

- fix: treat ref-type aliases as underlying ref [#858](https://github.com/ivov/lisette/pull/858) [`ab1d9fd`](https://github.com/ivov/lisette/commit/ab1d9fda9d1b311de2ab57e41c66d688bb869314)
- fix: point go name collision at import alias not path [#854](https://github.com/ivov/lisette/pull/854) [`bbad1ee`](https://github.com/ivov/lisette/commit/bbad1ee2aeb21f60456d8ce0af0e4ee962733c35)
- fix: pin internal crate deps exactly and enable semver check [#851](https://github.com/ivov/lisette/pull/851) [`3e7f019`](https://github.com/ivov/lisette/commit/3e7f0195777bc678666103942751103da6675944)
- fix: infer ref binding type when a match arm diverges [#849](https://github.com/ivov/lisette/pull/849) [`5aaad1e`](https://github.com/ivov/lisette/commit/5aaad1ebd3c61f1d0b49c7abfa967734d93ac1b1)

### Internals

- refactor: unify pattern-collection effect channel [#857](https://github.com/ivov/lisette/pull/857) [`38d16b7`](https://github.com/ivov/lisette/commit/38d16b7a4118fd4bd17a0d444a89a8c494d1f804)
- refactor: dedupe lsp and passes walks via `children()` [#856](https://github.com/ivov/lisette/pull/856) [`95e8c9a`](https://github.com/ivov/lisette/commit/95e8c9af0711971ae9c30abc716235af8119085e)
- perf: parallelize source-tree dir walk [#855](https://github.com/ivov/lisette/pull/855) [`eacc21e`](https://github.com/ivov/lisette/commit/eacc21e60e9713f8bfc033a474161fb52845e564)
- chore: rebuild playground and fix stale wasm bindings [#852](https://github.com/ivov/lisette/pull/852) [`4b78ffc`](https://github.com/ivov/lisette/commit/4b78ffc54e62aad74fe256f902daa73aa0adabdf)


## [0.4.4](https://github.com/ivov/lisette/compare/lisette-v0.4.3...lisette-v0.4.4) - 2026-06-23

### Features

- feat: capstone test runner [#844](https://github.com/ivov/lisette/pull/844) [`a8c2a70`](https://github.com/ivov/lisette/commit/a8c2a70fa8c7abd553b73a6069d11e73408518d6)
- feat: in-test logging with `t.log` [#841](https://github.com/ivov/lisette/pull/841) [`9c124a5`](https://github.com/ivov/lisette/commit/9c124a59dc1a3f252e8bb2ad0aa987d57bc881ef)
- feat: group test report sections by source file [#838](https://github.com/ivov/lisette/pull/838) [`14b6d73`](https://github.com/ivov/lisette/commit/14b6d73e58eecfa91ea4e079bb60c34b435f6958)
- feat: discover tests in unimported modules [#833](https://github.com/ivov/lisette/pull/833) [`3b7da4e`](https://github.com/ivov/lisette/commit/3b7da4e3960fc7f4f492df1237319a86f5112413)
- feat: expose unexported go structs as opaque handles [#826](https://github.com/ivov/lisette/pull/826) [`4d377ce`](https://github.com/ivov/lisette/commit/4d377ce47501c795f136d73efa602b191589c20e)
- feat: use geometric glyphs for diagnostics [#824](https://github.com/ivov/lisette/pull/824) [`20515fe`](https://github.com/ivov/lisette/commit/20515feb0641ea18c3ab9a19e2be1b291c284da1)
- feat: add `--failed` flag to `lis test` [#823](https://github.com/ivov/lisette/pull/823) [`6df3852`](https://github.com/ivov/lisette/commit/6df385269041998bce347317a2099de6d021da66)
- feat: lint manual bit rotation [#822](https://github.com/ivov/lisette/pull/822) [`9f7c383`](https://github.com/ivov/lisette/commit/9f7c383fe129794ded054a6afbd58a3697cf6a6d)
- feat: lints for redundant f-string nesting and conversions [#820](https://github.com/ivov/lisette/pull/820) [`b8c78a4`](https://github.com/ivov/lisette/commit/b8c78a410e6da6513de901272c51e1fec85e339b)
- feat: support skipping tests with `t.skip` [#819](https://github.com/ivov/lisette/pull/819) [`aa29884`](https://github.com/ivov/lisette/commit/aa298840f1cd446115521109fd20af36b9be979a)
- feat: infer `TestContext` for bare test function param [#816](https://github.com/ivov/lisette/pull/816) [`22f4980`](https://github.com/ivov/lisette/commit/22f498024e6c30429df68dcdd01786b9b05e528b)
- feat: lint for needless negative count in `strings.SplitN` [#815](https://github.com/ivov/lisette/pull/815) [`0a14d5b`](https://github.com/ivov/lisette/commit/0a14d5bb44e161459341cc1e7d23eb7b919a45e6)
- feat: rework test report aesthetics [#812](https://github.com/ivov/lisette/pull/812) [`efda033`](https://github.com/ivov/lisette/commit/efda033358f5fc26535808f3f4e0c8827ab98cfc)
- feat: lints for enum-name and constructor-name repetition [#811](https://github.com/ivov/lisette/pull/811) [`2c20bc0`](https://github.com/ivov/lisette/commit/2c20bc06a1cf7511f5f5732a20440e20009f545a)
- feat: lints for redundant field names and needless struct updates [#805](https://github.com/ivov/lisette/pull/805) [`e9038b5`](https://github.com/ivov/lisette/commit/e9038b514466d02b6d76fa4288715e76acafc664)
- feat: add `--filter` to `lis test` and support test titles [#802](https://github.com/ivov/lisette/pull/802) [`7515779`](https://github.com/ivov/lisette/commit/75157798c75d603ebac8823262167b43ca80d5ea)
- feat: add `let assert` for refutable test bindings [#800](https://github.com/ivov/lisette/pull/800) [`1dcb5fa`](https://github.com/ivov/lisette/commit/1dcb5fa4e3c75dc5fbb607d23ede2b217c162d0c)
- feat: decompose failing asserts into operand values [#797](https://github.com/ivov/lisette/pull/797) [`066e252`](https://github.com/ivov/lisette/commit/066e2529b36388d23386c1d84cf83b3490435923)
- feat: recognize `assert` keyword [#796](https://github.com/ivov/lisette/pull/796) [`3f859ce`](https://github.com/ivov/lisette/commit/3f859ce652574b046536704e3160a8a360e1d9bf)
- feat: lint redundant rebinding of a variable to itself [#793](https://github.com/ivov/lisette/pull/793) [`c8ed3d7`](https://github.com/ivov/lisette/commit/c8ed3d780fca56936fc0e2e7324ce58665bb93e3)
- feat: lint if-let used as an equality check [#792](https://github.com/ivov/lisette/pull/792) [`e3e4edf`](https://github.com/ivov/lisette/commit/e3e4edfb0c4804fda22e9ddf0e7b9cbdf3641351)
- feat: targeted diagnostic for go's `make()` syntax [#791](https://github.com/ivov/lisette/pull/791) [`904ef20`](https://github.com/ivov/lisette/commit/904ef20fb1079d299b16b88bc17a2bf3d34ea444)
- feat: lints for while-let, bool-assign, single-element loops [#789](https://github.com/ivov/lisette/pull/789) [`240c9af`](https://github.com/ivov/lisette/commit/240c9af9e7e31d480cb1c75239067a8928ecf4d9)
- feat: render failing `#[test]` results as source diagnostics [#788](https://github.com/ivov/lisette/pull/788) [`e583f2c`](https://github.com/ivov/lisette/commit/e583f2c61b9b1c4f9197db2d8db77ffb39b67a83)
- feat: improve DX for `for` and `while` loops in value position [#785](https://github.com/ivov/lisette/pull/785) [`e318ada`](https://github.com/ivov/lisette/commit/e318ada6bda6996f92fcd7be6f5f85e43aa5293a)
- feat: lints for redundant guards, wildcards, duplicate match arms [#784](https://github.com/ivov/lisette/pull/784) [`b8a5c7b`](https://github.com/ivov/lisette/commit/b8a5c7b53169c6b4df1c8bba39b0f9ff3312d33c)
- feat: introduce `TestContext` for test functions [#783](https://github.com/ivov/lisette/pull/783) [`630ef8c`](https://github.com/ivov/lisette/commit/630ef8ce7b3005413fcdad0c6dc9fd975e71a386)
- feat: support iterating over `iter.Seq` and `iter.Seq2` in for loops [#782](https://github.com/ivov/lisette/pull/782) [`62b3239`](https://github.com/ivov/lisette/commit/62b32393a1d3e4571f6b3cf7d279a9a09976cb75)
- feat: tighten emitted go output for go-interop result calls [#780](https://github.com/ivov/lisette/pull/780) [`bb7091d`](https://github.com/ivov/lisette/commit/bb7091dc26507fc553dc57af6dca9854e5cce665)
- feat: lints for collapsible match and else-if nesting [#779](https://github.com/ivov/lisette/pull/779) [`dab7d5d`](https://github.com/ivov/lisette/commit/dab7d5d1acacb61e94d46879dd1b7e8deb7b3e27)
- feat: glow up `lis doc` [#778](https://github.com/ivov/lisette/pull/778) [`451f97a`](https://github.com/ivov/lisette/commit/451f97accc143c7d8b7866b1a677c06eb86d73fb)
- feat: render a grouped report for `lis test` [#777](https://github.com/ivov/lisette/pull/777) [`4881724`](https://github.com/ivov/lisette/commit/48817248d86e8d971fd676227c78a6f08400d554)
- feat: lints for multiply-by-minus-one and misrefactored assignment [#770](https://github.com/ivov/lisette/pull/770) [`d24755f`](https://github.com/ivov/lisette/commit/d24755f60d195f5983f76e9182d28b39cf7d548d)
- feat: run test functions via `lis test` [#769](https://github.com/ivov/lisette/pull/769) [`f27d2ec`](https://github.com/ivov/lisette/commit/f27d2ec4e04ca9d461154c222256f37cb1ae8745)

### Fixes

- fix: allow if/else branches to widen to an interface [#843](https://github.com/ivov/lisette/pull/843) [`8016767`](https://github.com/ivov/lisette/commit/80167673a2c1afe9bdda16c2c6d2aacc0c24fafb)
- fix: catch mismatched match/select arms in value position [#842](https://github.com/ivov/lisette/pull/842) [`703754a`](https://github.com/ivov/lisette/commit/703754a15e926020c4ac5f60ad46da27a3ec84c8)
- fix: improve type-argument handling for VarArgs<T> [#831](https://github.com/ivov/lisette/pull/831) [`b53cf2f`](https://github.com/ivov/lisette/commit/b53cf2f086162be4efb1c3d81d79c38b87e4f043)
- fix: recover from invalid attribute arguments [#836](https://github.com/ivov/lisette/pull/836) [`0933af3`](https://github.com/ivov/lisette/commit/0933af31f8f1d3d575aa825e7ca38856d1212fb3)
- fix: print test report to stdout like `go test` [#835](https://github.com/ivov/lisette/pull/835) [`3e2769b`](https://github.com/ivov/lisette/commit/3e2769b59b33c5d1a4eb21076d06329aecea3e1c)
- fix: wrap long `t.skip` reasons instead of overflowing [#834](https://github.com/ivov/lisette/pull/834) [`383fe03`](https://github.com/ivov/lisette/commit/383fe03d05cd493741f354b176d518f2a3710838)
- fix: derive subtest tree from `t.run` source names [#832](https://github.com/ivov/lisette/pull/832) [`94ea076`](https://github.com/ivov/lisette/commit/94ea0769740679546057262e8af0cad92e4b5100)
- fix: truncate large assert operand values in test reports [#830](https://github.com/ivov/lisette/pull/830) [`16f7c1c`](https://github.com/ivov/lisette/commit/16f7c1cc44f7539daa71bf4e5be9842d6064b637)
- fix: reserve test wrapper handle names to avoid shadowing [#829](https://github.com/ivov/lisette/pull/829) [`173d7b8`](https://github.com/ivov/lisette/commit/173d7b81b9b77fe6edc5636249edc73bd00698d2)
- fix: render subtest panics with a source frame [#827](https://github.com/ivov/lisette/pull/827) [`5e154cc`](https://github.com/ivov/lisette/commit/5e154cc52215c5309a1f4eaacd4ff9f64901a7df)
- fix: resolve go subpackage import after cache clear [#821](https://github.com/ivov/lisette/pull/821) [`7726cb4`](https://github.com/ivov/lisette/commit/7726cb48410aed174f4ed69bed92f484115f739c)
- fix: preserve value-less const declarations when formatting [#817](https://github.com/ivov/lisette/pull/817) [`1c39c0a`](https://github.com/ivov/lisette/commit/1c39c0a576348c920da097a54ff46cb2c2a7d29f)
- fix: stop versioned go imports colliding on version segment [#807](https://github.com/ivov/lisette/pull/807) [`643e38f`](https://github.com/ivov/lisette/commit/643e38f916fe9ef0234446150eca44f46009c30e)
- fix: relax length comparison lint to skip non-empty checks [#806](https://github.com/ivov/lisette/pull/806) [`95767d4`](https://github.com/ivov/lisette/commit/95767d40836af96305012929e6dbf0ae0091539b)
- fix: make stdlib typedef extraction concurrency-safe [#799](https://github.com/ivov/lisette/pull/799) [`e95f500`](https://github.com/ivov/lisette/commit/e95f50023cf9a8de5baf2e2afb425e5195b2b81d)
- fix: reconstruct go type args for collapsed generics [#781](https://github.com/ivov/lisette/pull/781) [`98ea506`](https://github.com/ivov/lisette/commit/98ea506bfe1923882da0dded7477ffa59209f6ca)
- fix: emit valid go for a shift expression cast to float [#775](https://github.com/ivov/lisette/pull/775) [`a84f102`](https://github.com/ivov/lisette/commit/a84f102f438736b576eab62bae0bbdb882b6b75d)
- fix: emit plain go functions for stored function values [#774](https://github.com/ivov/lisette/pull/774) [`1c07f56`](https://github.com/ivov/lisette/commit/1c07f56fef62493458a9ea50815ed1a5641899e1)
- fix: scope emitted go import aliases to each file [#773](https://github.com/ivov/lisette/pull/773) [`f331b05`](https://github.com/ivov/lisette/commit/f331b0581ca60942c6641204821f1d2500e0555c)
- fix: drop loop label and labeled continue for unguarded matches [#772](https://github.com/ivov/lisette/pull/772) [`a637535`](https://github.com/ivov/lisette/commit/a637535251f786347a48033383f4fe11c4f6ba0a)

### Internals

- perf: parallelize module-graph file reads [#840](https://github.com/ivov/lisette/pull/840) [`3fda743`](https://github.com/ivov/lisette/commit/3fda74390f5742be6590fe7041d3de02a9df0994)
- test: add tests for `lis learn` project [#837](https://github.com/ivov/lisette/pull/837) [`30467ff`](https://github.com/ivov/lisette/commit/30467ffe02b54f87f42fac1afc68497053e52989)
- perf: stop cloning emit generic constraints per module [#828](https://github.com/ivov/lisette/pull/828) [`be764a4`](https://github.com/ivov/lisette/commit/be764a437c8fd0ee49d051b47d41b125168d37c8)
- perf: parallelize cached module loading [#825](https://github.com/ivov/lisette/pull/825) [`6d77866`](https://github.com/ivov/lisette/commit/6d7786680c065ae2170abe4fae3ed6d3a19905a6)
- refactor: make cli help text consistent across commands [#809](https://github.com/ivov/lisette/pull/809) [`a83577b`](https://github.com/ivov/lisette/commit/a83577b00ea0c981d7358b65fc7be3063df2c3b4)
- refactor: keep if-let native instead of desugaring [#801](https://github.com/ivov/lisette/pull/801) [`86b5f4e`](https://github.com/ivov/lisette/commit/86b5f4e9d60b05526aa06cd84f8fc2601aa99aa0)
- refactor: centralize emit type and field-export resolution [#798](https://github.com/ivov/lisette/pull/798) [`33a84ff`](https://github.com/ivov/lisette/commit/33a84ff8d9363ea7cf4b523fb0fcf4303561c619)
- refactor: emit type args and bounds from resolved types [#794](https://github.com/ivov/lisette/pull/794) [`4b4347b`](https://github.com/ivov/lisette/commit/4b4347b5ea6605b556def7cbc6cb3e7b15b8e153)
- ci: group changelog and release notes by commit type [#795](https://github.com/ivov/lisette/pull/795) [`1022416`](https://github.com/ivov/lisette/commit/10224160ed7995b3e1381f973da96d018d008fbb)
- refactor: simplify emit value and directive representation [#790](https://github.com/ivov/lisette/pull/790) [`8e8d63a`](https://github.com/ivov/lisette/commit/8e8d63a5f2c2a573230d74c1e4c706ae00ba371e)
- ci: cache go build artifacts in e2e smoke job [#787](https://github.com/ivov/lisette/pull/787) [`f67952d`](https://github.com/ivov/lisette/commit/f67952deff78903c96be31d97186562f7cc4b008)
- ci: parallelize e2e suite re-emit loop [#786](https://github.com/ivov/lisette/pull/786) [`dcdfdfc`](https://github.com/ivov/lisette/commit/dcdfdfc950755a47696e21bfcf0a6892a14aeedb)


## [0.4.3](https://github.com/ivov/lisette/compare/lisette-v0.4.2...lisette-v0.4.3) - 2026-06-17

### Features

- feat: enable cgo for third-party go packages [#760](https://github.com/ivov/lisette/pull/760) [`f097c20`](https://github.com/ivov/lisette/commit/f097c203034e6c872333b7f3b2472338c7710521)
- feat: lint for an operand and its own negation [#759](https://github.com/ivov/lisette/pull/759) [`c2d91fb`](https://github.com/ivov/lisette/commit/c2d91fb31fde359c903957f90de7912d8cbea3e0)
- feat: recognize and validate `#[test]` functions [#758](https://github.com/ivov/lisette/pull/758) [`ad379b2`](https://github.com/ivov/lisette/commit/ad379b22b35066919b21a7ee3690eaf5ec68bd30)
- feat: discover `.test.lis` files and isolate them from production [#756](https://github.com/ivov/lisette/pull/756) [`8d4390b`](https://github.com/ivov/lisette/commit/8d4390bda1213e97ce5c95ad7d88e6675c10bbdd)
- feat: lints for slice membership and emptiness checks [#755](https://github.com/ivov/lisette/pull/755) [`519f424`](https://github.com/ivov/lisette/commit/519f4240462da8785f1e4debd9f424eb8f19105c)
- feat: lints for unnecessary eager and lazy evaluation [#754](https://github.com/ivov/lisette/pull/754) [`0bd336e`](https://github.com/ivov/lisette/commit/0bd336e8b72538a3f26a48114817de5ee599c97b)
- feat: go-to-definition for prelude symbols [#748](https://github.com/ivov/lisette/pull/748) [`a56fd02`](https://github.com/ivov/lisette/commit/a56fd02e688736ed5972c9028da1f98d7996e0e6)
- feat: inlay hint additons [#742](https://github.com/ivov/lisette/pull/742) [`ebd6ef2`](https://github.com/ivov/lisette/commit/ebd6ef22e5351ca4c01c687bfe67ca5b7bb8af36)
- feat: introduce `#[equality]` attribute [#746](https://github.com/ivov/lisette/pull/746) [`3a273a3`](https://github.com/ivov/lisette/commit/3a273a38efaf2efb33d604718d53f6d31cea7447)
- feat: lints for needless question mark and manual option zip [#744](https://github.com/ivov/lisette/pull/744) [`4a40051`](https://github.com/ivov/lisette/commit/4a400510c1c37ed9653aa886e537a55ddef453a7)

### Fixes

- fix: fall back to constructor heuristic on inconclusive nil analysis [#761](https://github.com/ivov/lisette/pull/761) [`50ab4e0`](https://github.com/ivov/lisette/commit/50ab4e0a9a8a161dbf0ff99d321a4af75b3dd951)
- fix: take recursive-enum constructor fields by value [#751](https://github.com/ivov/lisette/pull/751) [`1de2f4e`](https://github.com/ivov/lisette/commit/1de2f4e328ed9cadcb38870c2353f86812fb3b91)
- fix: reject VarArgs in non-last parameter position [#743](https://github.com/ivov/lisette/pull/743) [`ab535ad`](https://github.com/ivov/lisette/commit/ab535ad7d221f200c88856c4c7e0d843e75fab1e)

### Internals

- refactor: drop the string-setup path from emit [#757](https://github.com/ivov/lisette/pull/757) [`d30936d`](https://github.com/ivov/lisette/commit/d30936d321d1e3a1c023746c2b26d903d8b2cc99)
- chore: update fuzz lockfile [#750](https://github.com/ivov/lisette/pull/750) [`33d6fbe`](https://github.com/ivov/lisette/commit/33d6fbed44e1f02f227ba19e96b9f94dc47851f8)
- refactor: extract the post-inference passes into their own crate [#749](https://github.com/ivov/lisette/pull/749) [`4c41014`](https://github.com/ivov/lisette/commit/4c4101446e3b51e96bb33424f08f0718335acf70)
- refactor: decouple inference from the post-inference passes [#747](https://github.com/ivov/lisette/pull/747) [`ac3a457`](https://github.com/ivov/lisette/commit/ac3a45707a00990e71806ce3204c9b08f1f47f1a)


## [0.4.2](https://github.com/ivov/lisette/compare/lisette-v0.4.1...lisette-v0.4.2) - 2026-06-15

### Features

- feat: inlay hints for parameter names at call sites [#740](https://github.com/ivov/lisette/pull/740) [`70fb4a1`](https://github.com/ivov/lisette/commit/70fb4a13c3994e41019caf283526f2c2a6f761d8)
- feat: show parameter names in LSP signature help [#738](https://github.com/ivov/lisette/pull/738) [`0bc93c7`](https://github.com/ivov/lisette/commit/0bc93c72bafbfd970ca441233e7ee147f6e3651e)
- feat: lints for option/result combinator simplifications [#737](https://github.com/ivov/lisette/pull/737) [`63807bf`](https://github.com/ivov/lisette/commit/63807bf08c74b17c59fcda2220f43af029800192)
- feat: deep equality for slices and maps of equatable types [#735](https://github.com/ivov/lisette/pull/735) [`f331d8f`](https://github.com/ivov/lisette/commit/f331d8ffe86e6c97382b39c47e5b8e1899281d99)
- feat: lints for option/result match simplifications [#733](https://github.com/ivov/lisette/pull/733) [`6fccf25`](https://github.com/ivov/lisette/commit/6fccf256b39489d61fec13a62c5e97a449f96bd3)
- feat: lint for botched variable swaps [#728](https://github.com/ivov/lisette/pull/728) [`c5a4cc6`](https://github.com/ivov/lisette/commit/c5a4cc66096736a5bfdf2cfd219621c6959e9ce5)
- feat: lint for min/max clamp mistakes [#726](https://github.com/ivov/lisette/pull/726) [`4b54e8a`](https://github.com/ivov/lisette/commit/4b54e8ad23be9fe8c0263ce70e1e64258d1d4026)

### Fixes

- fix: track equals liveness per receiver type [#731](https://github.com/ivov/lisette/pull/731) [`edb638c`](https://github.com/ivov/lisette/commit/edb638c72c04af59312515a06053a668f9fe1931)
- fix: reject unrepresentable receiver method bounds [#730](https://github.com/ivov/lisette/pull/730) [`8a18611`](https://github.com/ivov/lisette/commit/8a186110a50d4564ef18587c1031d301859b3eb7)

### Internals

- refactor: rename info summary count label to advisories [#741](https://github.com/ivov/lisette/pull/741) [`410b75e`](https://github.com/ivov/lisette/commit/410b75e059082b98833dcca537dee16f94688e06)
- ci: build bindgen unoptimized to speed up stdlib check [#739](https://github.com/ivov/lisette/pull/739) [`4d8d558`](https://github.com/ivov/lisette/commit/4d8d55822568651aac5aaa2bffdb7f3add9ae5e6)
- ci: cache the go build output for e2e suite [#736](https://github.com/ivov/lisette/pull/736) [`6a004df`](https://github.com/ivov/lisette/commit/6a004df2dfec091daa8f18d4787cae8fbec7d8ab)
- ci: run on main to warm the pull request cache [#734](https://github.com/ivov/lisette/pull/734) [`7b727d1`](https://github.com/ivov/lisette/commit/7b727d1a98decc8c583ec0f62164b72e0cd1ca5e)
- ci: split unit tests from main suite [#732](https://github.com/ivov/lisette/pull/732) [`559b60c`](https://github.com/ivov/lisette/commit/559b60c53b1d1d1c66302173092ce32cc9c3aada)
- refactor: prep for semantics crate split [#729](https://github.com/ivov/lisette/pull/729) [`bc16ce7`](https://github.com/ivov/lisette/commit/bc16ce7584a2253dcf4828083ab689ccad10444a)


## [0.4.1](https://github.com/ivov/lisette/compare/lisette-v0.4.0...lisette-v0.4.1) - 2026-06-14

### Features

- feat: lint for float comparison hazards and NaN casts [#723](https://github.com/ivov/lisette/pull/723) [`6a316fe`](https://github.com/ivov/lisette/commit/6a316fe2181eef8e00b9446d2b20325785e79482)
- feat: add LSP inlay type hints for `let` bindings [#722](https://github.com/ivov/lisette/pull/722) [`c61d141`](https://github.com/ivov/lisette/commit/c61d141660f0070cba0c35b8d31654d94c255b7b)
- feat: lint for faulty bit masks and equal operands [#721](https://github.com/ivov/lisette/pull/721) [`b23d692`](https://github.com/ivov/lisette/commit/b23d692127e85ae24071e468ff549ff8f3e6eca6)
- feat: add `equals` method for slices and maps [#715](https://github.com/ivov/lisette/pull/715) [`2c69536`](https://github.com/ivov/lisette/commit/2c69536dafdd22f9514133edf5983bdaff080e33)
- feat: flag impossible, redundant, and combinable comparisons [#712](https://github.com/ivov/lisette/pull/712) [`8fbcb7f`](https://github.com/ivov/lisette/commit/8fbcb7fd50677637ca3558cb07ed691d3c77ff2a)

### Fixes

- fix: correct UFCS lowering and generic type args [#724](https://github.com/ivov/lisette/pull/724) [`2ce2570`](https://github.com/ivov/lisette/commit/2ce25702968f5046418715ffb9848521fdc2d472)

### Internals

- test: render remaining emit snapshot descriptions as yaml blocks [#725](https://github.com/ivov/lisette/pull/725) [`414e81b`](https://github.com/ivov/lisette/commit/414e81ba162c568c06cb660b7549c9ba2fe4acc9)
- refactor: tighten bindgen for maintainability [#720](https://github.com/ivov/lisette/pull/720) [`efde06b`](https://github.com/ivov/lisette/commit/efde06b5b8731acc923f493fa2af0204c8cffcfb)
- ci: stop requiring zed extension version bump on grammar change [#718](https://github.com/ivov/lisette/pull/718) [`13a3231`](https://github.com/ivov/lisette/commit/13a3231cd245c3e1c531b8bc3dc077c69261829d)
- refactor: rework cli styling [#717](https://github.com/ivov/lisette/pull/717) [`27d427e`](https://github.com/ivov/lisette/commit/27d427ea21c5885c956460d41e5e31ede0673528)
- chore: rebuild playground [#716](https://github.com/ivov/lisette/pull/716) [`66677a1`](https://github.com/ivov/lisette/commit/66677a1d4fd88d9a20a0dc816b628d83b8abafda)


## [0.4.0](https://github.com/ivov/lisette/compare/lisette-v0.3.4...lisette-v0.4.0) - 2026-06-13

### Features

- feat: advise against recompiling a regexp in a loop [#710](https://github.com/ivov/lisette/pull/710) [`b88540d`](https://github.com/ivov/lisette/commit/b88540d712bc493d764484ca3f86f152a3889d23)
- feat: go-to-definition for go stdlib symbols [#684](https://github.com/ivov/lisette/pull/684) [`5126fad`](https://github.com/ivov/lisette/commit/5126fadfdcc97f3dfa1fb1cf025b0f87950e68b9)
- feat: warn on leaked context from uncalled cancel func [#708](https://github.com/ivov/lisette/pull/708) [`b39bc39`](https://github.com/ivov/lisette/commit/b39bc390b4122f7e47a97dc236406369f3d28be4)
- feat: support method expressions on promoted methods [#707](https://github.com/ivov/lisette/pull/707) [`6dc0e2c`](https://github.com/ivov/lisette/commit/6dc0e2cf007f69451c1a4f48940faa2b83430397)
- feat!: make `lis build` produce a binary [#706](https://github.com/ivov/lisette/pull/706) [`6f0b0f5`](https://github.com/ivov/lisette/commit/6f0b0f5fd746e6503e3171a5c383a238840eee18)
- feat: warn on use of deprecated Go APIs [#705](https://github.com/ivov/lisette/pull/705) [`252aade`](https://github.com/ivov/lisette/commit/252aade0b572b11e17e32a71ad765f5579a2fbb3)
- feat: allow suppressing more lints via `#[allow]` [#702](https://github.com/ivov/lisette/pull/702) [`ce4c0fa`](https://github.com/ivov/lisette/commit/ce4c0fa84b45e6990c612ac9e8278dbf79efe808)
- feat: warn when `os.Exit` skips a `defer` [#700](https://github.com/ivov/lisette/pull/700) [`2d22251`](https://github.com/ivov/lisette/commit/2d22251ae635473eaa8397837f4362d00f30588f)

### Fixes

- fix: stop generated imports from colliding with user names [#709](https://github.com/ivov/lisette/pull/709) [`d627ae1`](https://github.com/ivov/lisette/commit/d627ae1d6e4068ff0c2477990b0e6a9897e3f873)

### Internals

- chore: remove benchmark crate [#704](https://github.com/ivov/lisette/pull/704) [`9885735`](https://github.com/ivov/lisette/commit/98857359bd264731aeb194d50a6d970261679d0e)
- refactor!: rename `--debug` to `--sourcemap` [#703](https://github.com/ivov/lisette/pull/703) [`c5245f4`](https://github.com/ivov/lisette/commit/c5245f4289ffc71382d872e4057e5f27dce8bc1c)
- refactor!: drop `impl` for interface embedding in favor of `embed` [#701](https://github.com/ivov/lisette/pull/701) [`15563f9`](https://github.com/ivov/lisette/commit/15563f95f28a84ab027e443450ac559192e1e8cb)
- refactor: finish migrating emit statements to structured IR [#699](https://github.com/ivov/lisette/pull/699) [`e3701db`](https://github.com/ivov/lisette/commit/e3701dbce1d8b05d5ad4976ece032bc74d2167cd)
- perf: run independent pass groups concurrently [#698](https://github.com/ivov/lisette/pull/698) [`06a0aa2`](https://github.com/ivov/lisette/commit/06a0aa25f23be5c4d07db2f17ee623db06801777)
- perf: stop cloning function bodies during emit [#696](https://github.com/ivov/lisette/pull/696) [`cbe4d70`](https://github.com/ivov/lisette/commit/cbe4d709585bbe5a13f0c863b964f329f7309971)


## [0.3.4](https://github.com/ivov/lisette/compare/lisette-v0.3.3...lisette-v0.3.4) - 2026-06-11

### Features

- feat: promote methods through unexported Go embeds [#693](https://github.com/ivov/lisette/pull/693) [`14e9316`](https://github.com/ivov/lisette/commit/14e9316e8671b9bff0dfa2bc73a2b2302d3a4570)
- feat: add `lis emit` to CLI [#689](https://github.com/ivov/lisette/pull/689) [`f130d63`](https://github.com/ivov/lisette/commit/f130d637e2e92effb117d373f0de530ae1faaa27)
- feat: broaden imported types accepted as embed targets [#687](https://github.com/ivov/lisette/pull/687) [`a3edafa`](https://github.com/ivov/lisette/commit/a3edafaee78dbcfb70a1b7e2bfd1f00c229d0b33)
- feat: broaden match-to-if-let lint coverage [#680](https://github.com/ivov/lisette/pull/680) [`244fe2a`](https://github.com/ivov/lisette/commit/244fe2a1d913a0984d43c06916a631413deca981)
- feat: embedding for generic structs [#674](https://github.com/ivov/lisette/pull/674) [`2fef804`](https://github.com/ivov/lisette/commit/2fef804c25897eb32ac48ed05d06fd21fa606a70)
- feat: hover and go-to-definition on promoted members [#667](https://github.com/ivov/lisette/pull/667) [`f181b25`](https://github.com/ivov/lisette/commit/f181b25a1bd16f7978aa51cc77b1ec1123934a0c)

### Fixes

- fix: adjust diagnostics for `var` [#694](https://github.com/ivov/lisette/pull/694) [`8617a15`](https://github.com/ivov/lisette/commit/8617a159bc39d8e924a95bad3fb675d655ee5e41)
- fix: enforce sealing of imported Go interfaces [#692](https://github.com/ivov/lisette/pull/692) [`b1db049`](https://github.com/ivov/lisette/commit/b1db049e9ea419202a1ce8e915fa06015891eb55)
- fix: reject non-comparable interface and unknown equality [#682](https://github.com/ivov/lisette/pull/682) [`ddd6bc0`](https://github.com/ivov/lisette/commit/ddd6bc0a77c406a3594b38ba87c1c8e855362a0f)
- fix: reject namespace used as a value [#671](https://github.com/ivov/lisette/pull/671) [`c9e1eec`](https://github.com/ivov/lisette/commit/c9e1eecd2a257d019dddbacd798c81999e9a981d)

### Internals

- docs: document embedding imported Go types [#695](https://github.com/ivov/lisette/pull/695) [`d027dbd`](https://github.com/ivov/lisette/commit/d027dbd8ec971099ddf9961b01c36fc205c2c4de)
- test: render snapshot descriptions as yaml literal blocks [#691](https://github.com/ivov/lisette/pull/691) [`ff2c70a`](https://github.com/ivov/lisette/commit/ff2c70a8c33826036d1ceacfca74f8c127080a71)
- refactor: reshape `lis run` onto build-then-exec [#688](https://github.com/ivov/lisette/pull/688) [`bd807f9`](https://github.com/ivov/lisette/commit/bd807f9c8feadc49745987782d37ce62ae90073d)
- chore: upgrade to `insta` 1.48.0 [#686](https://github.com/ivov/lisette/pull/686) [`eb77a81`](https://github.com/ivov/lisette/commit/eb77a815657c2c8322a183ee5fb99d0591f52c31)
- perf: parallelize module registration [#685](https://github.com/ivov/lisette/pull/685) [`d197b78`](https://github.com/ivov/lisette/commit/d197b784586764656ab9370612084da6635c416f)
- refactor: replace text-scanned liveness with structural tracking [#683](https://github.com/ivov/lisette/pull/683) [`35aa700`](https://github.com/ivov/lisette/commit/35aa700eddbb79300640c57501fc4e8fb372625d)
- refactor: de-flatten imported struct embeds [#681](https://github.com/ivov/lisette/pull/681) [`1bd8dfc`](https://github.com/ivov/lisette/commit/1bd8dfc792cfc4cd08c6161c4cee5a4d7096f11c)
- perf: dispatch ast walk checks by expression kind [#679](https://github.com/ivov/lisette/pull/679) [`202244a`](https://github.com/ivov/lisette/commit/202244a7b4508d756c45a27dff094ba355997be0)
- perf: memoize global enum layouts and generic constraints in emit [#677](https://github.com/ivov/lisette/pull/677) [`1827dc0`](https://github.com/ivov/lisette/commit/1827dc074299531db010307c295872ef8cb6e196)
- test: add imported types to embed harness [#676](https://github.com/ivov/lisette/pull/676) [`aeeca19`](https://github.com/ivov/lisette/commit/aeeca1901c8f80b540d7d2ccad7447fab31911bd)
- perf: freeze types in place instead of rebuilding the ast [#673](https://github.com/ivov/lisette/pull/673) [`156652c`](https://github.com/ivov/lisette/commit/156652c8a3b90159ea8980d2fa8a158ac67c04d2)


## [0.3.3](https://github.com/ivov/lisette/compare/lisette-v0.3.2...lisette-v0.3.3) - 2026-06-08

### Features

- feat: support embedding in native structs [#666](https://github.com/ivov/lisette/pull/666) [`eec2ea2`](https://github.com/ivov/lisette/commit/eec2ea2e9154af0209afefe183f9522eb7c4e2aa)
- feat: add `Result.wrap_err` to attach context to errors [#658](https://github.com/ivov/lisette/pull/658) [`668cab7`](https://github.com/ivov/lisette/commit/668cab75790dec794d65bbd90c50d5216f4cf0f0)

### Fixes

- fix: skip `manual_map_or` lint on side-effecting match arms [#662](https://github.com/ivov/lisette/pull/662) [`ecb5ed8`](https://github.com/ivov/lisette/commit/ecb5ed88879a4df169d36771bdc4787898e4a66f)
- fix: type unexported singleton vars by their implemented interface [#661](https://github.com/ivov/lisette/pull/661) [`be8e0f2`](https://github.com/ivov/lisette/commit/be8e0f25064fd1c7b4c8d396ab1f6557929f3718)
- fix: prevent go types from shadowing prelude generics [#660](https://github.com/ivov/lisette/pull/660) [`e0f036b`](https://github.com/ivov/lisette/commit/e0f036b24ae7720562e957c6f58d39b16abc14d6)
- fix: keep f-string interpolations single-line [#657](https://github.com/ivov/lisette/pull/657) [`ee4f66a`](https://github.com/ivov/lisette/commit/ee4f66a18635437ec5dc7013332ee675d8d4fa9e)

### Internals

- refactor: replace `impl` with `embed` for interface embedding [#664](https://github.com/ivov/lisette/pull/664) [`18d7902`](https://github.com/ivov/lisette/commit/18d79026991e050a0cd5374446afe516e96faabf)
- test: differential harness for struct and interface embedding [#663](https://github.com/ivov/lisette/pull/663) [`b580f92`](https://github.com/ivov/lisette/commit/b580f923dd102c51add906243c1f33ed22770e76)


## [0.3.2](https://github.com/ivov/lisette/compare/lisette-v0.3.1...lisette-v0.3.2) - 2026-06-07

### Features

- feat: lint for type limit comparison [#648](https://github.com/ivov/lisette/pull/648) [`f8757f5`](https://github.com/ivov/lisette/commit/f8757f544fe3ee4e2c6feb47ac0571b38d621799)
- feat: bind go anonymous struct types [#644](https://github.com/ivov/lisette/pull/644) [`3a44617`](https://github.com/ivov/lisette/commit/3a44617f42e92ef9f78f30f68242b82ecd4f9a49)
- feat: add redundant else lint [#643](https://github.com/ivov/lisette/pull/643) [`8f8b584`](https://github.com/ivov/lisette/commit/8f8b584ccc306e5e97a3e02712c2fcf30a2cc62e)
- feat: add manual find simplification lint [#642](https://github.com/ivov/lisette/pull/642) [`6e44a27`](https://github.com/ivov/lisette/commit/6e44a2756a23130fc3425cb390b60e84bfe522ab)

### Fixes

- fix: cross-module reference tracking in unused lints [#651](https://github.com/ivov/lisette/pull/651) [`64b9dc7`](https://github.com/ivov/lisette/commit/64b9dc7568da079be41bd55e30fa6bfcec6689a2)
- fix: classify compound wrappers by qualified id [#646](https://github.com/ivov/lisette/pull/646) [`192df75`](https://github.com/ivov/lisette/commit/192df7584e18dfd9d2a5b6dc99c50b9415a8e357)
- fix: tuple-struct and newtype pattern exhaustiveness [#641](https://github.com/ivov/lisette/pull/641) [`1fd5350`](https://github.com/ivov/lisette/commit/1fd5350668096e4b5db576fa2350fef326393fc0)
- fix: zero-fill emit for newtype and tuple-struct fields [#637](https://github.com/ivov/lisette/pull/637) [`8b68e65`](https://github.com/ivov/lisette/commit/8b68e65e20fd477c0b3b879f929cac2700c638fe)

### Internals

- refactor: introduce `embed` keyword [#650](https://github.com/ivov/lisette/pull/650) [`cd78bfb`](https://github.com/ivov/lisette/commit/cd78bfb99d3cced87bbc8a5608056bf42d40730b)
- refactor: store type attributes as a map [#647](https://github.com/ivov/lisette/pull/647) [`7063de2`](https://github.com/ivov/lisette/commit/7063de2914f225f5d5dcfbc88b55ee673b8d22d3)
- test: move sync tests in-process [#640](https://github.com/ivov/lisette/pull/640) [`85d8c44`](https://github.com/ivov/lisette/commit/85d8c443f23f4269e0297043226637ad38351795)


## [0.3.1](https://github.com/ivov/lisette/compare/lisette-v0.3.0...lisette-v0.3.1) - 2026-06-06

### Features

- feat: add map_or_else to Result [#633](https://github.com/ivov/lisette/pull/633) [`d5939f7`](https://github.com/ivov/lisette/commit/d5939f7ecfe7321a90ed017f9d0f95a693c75d74)
- feat: add manual map_or simplification lint [#632](https://github.com/ivov/lisette/pull/632) [`fc4e772`](https://github.com/ivov/lisette/commit/fc4e772e3a85623d773222d2014c7280fb984289)
- feat: add collapsible if lint [#625](https://github.com/ivov/lisette/pull/625) [`fc77943`](https://github.com/ivov/lisette/commit/fc77943b875b76ce8f087933e2b8a2e461e79ad7)
- feat: reject legacy octal integer literals [#624](https://github.com/ivov/lisette/pull/624) [`94c1747`](https://github.com/ivov/lisette/commit/94c17471f433c8c96787d2584a174037137fb2f7)
- feat: add single-arm select lint [#622](https://github.com/ivov/lisette/pull/622) [`80e1837`](https://github.com/ivov/lisette/commit/80e183784dcb98257517070fe0cc90c2bb909c72)
- feat: add manual `strings.ReplaceAll` lint [#621](https://github.com/ivov/lisette/pull/621) [`2a88406`](https://github.com/ivov/lisette/commit/2a88406db09d5663ed3b1199f89d0ce6a37f0cfd)
- feat: add redundant slice bounds lint [#620](https://github.com/ivov/lisette/pull/620) [`eb6f3f4`](https://github.com/ivov/lisette/commit/eb6f3f40a796fc1574ed13ca1ba641d5919bb2e4)
- feat: add redundant `Sprintf` lint [#619](https://github.com/ivov/lisette/pull/619) [`e515873`](https://github.com/ivov/lisette/commit/e515873756b2820e66f455acd9df9f0b1c6e2000)
- feat: add manual `bytes.Equal` lint [#616](https://github.com/ivov/lisette/pull/616) [`d909ca0`](https://github.com/ivov/lisette/commit/d909ca089fc681dd872bd3bf80a1ae234e03b9cd)
- feat: add manual `time.Until` lint [#615](https://github.com/ivov/lisette/pull/615) [`1d8000d`](https://github.com/ivov/lisette/commit/1d8000d78bbac70679cf9bd96fc8bd603572cb47)
- feat: add manual `time.Since` lint [#614](https://github.com/ivov/lisette/pull/614) [`375a226`](https://github.com/ivov/lisette/commit/375a2266950de3696cb4f69457232e2f0a974fb5)
- feat: offer lsp attribute completions on `#[` [#613](https://github.com/ivov/lisette/pull/613) [`9f28fff`](https://github.com/ivov/lisette/commit/9f28fff98c1dc0b0b09a371b39c3c75e57daba12)
- feat: add inefficient comparison lint [#609](https://github.com/ivov/lisette/pull/609) [`d67fda2`](https://github.com/ivov/lisette/commit/d67fda275d412b64b73ed5ddf4d4492e4eba578c)
- feat: add goos/goarch unknown-value comparison lint [#602](https://github.com/ivov/lisette/pull/602) [`9e7a38f`](https://github.com/ivov/lisette/commit/9e7a38ff65211613bd3cb1a902f3ea7ba9e70c90)
- feat: add integer division to zero lint [#599](https://github.com/ivov/lisette/pull/599) [`814bbb3`](https://github.com/ivov/lisette/commit/814bbb316d116806a169b8d479d07a0814d0d043)

### Fixes

- fix: exclude `#[display]` struct fields from the unused-field lint [#631](https://github.com/ivov/lisette/pull/631) [`100d37d`](https://github.com/ivov/lisette/commit/100d37d2a19011c62236d6c5dcfa4c5504cec7c2)
- fix: stop `lis doc` mangling third-party module paths [#630](https://github.com/ivov/lisette/pull/630) [`f376290`](https://github.com/ivov/lisette/commit/f3762909242c7c0ab95138efee5117952bb2ec19)
- fix: suggest `cmp.Ordered` bound when comparing unbounded generics [#629](https://github.com/ivov/lisette/pull/629) [`a17a67a`](https://github.com/ivov/lisette/commit/a17a67a8cf13452b8062376c522a3fd940102b6a)
- fix: resolve shadowed builtin types in type position [#627](https://github.com/ivov/lisette/pull/627) [`3109a37`](https://github.com/ivov/lisette/commit/3109a376efe5dceec9d3c66f36e25a23ac0a495b)
- fix: stack overflow when zero-filling a function-alias field [#626](https://github.com/ivov/lisette/pull/626) [`127d4e1`](https://github.com/ivov/lisette/commit/127d4e1e79f1bf6f25ce06211eae7c0925c509e4)
- fix: pin generic impl type params during interface satisfaction [#608](https://github.com/ivov/lisette/pull/608) [`f7b8201`](https://github.com/ivov/lisette/commit/f7b8201e242a9a141bb9c77faf15dd813a386ba9)
- fix: enforce pointer-receiver rule through generic bounds [#606](https://github.com/ivov/lisette/pull/606) [`8c46015`](https://github.com/ivov/lisette/commit/8c46015a7f7bccc20dbb6ca1e1d21e05f779d04e)

### Internals

- refactor: continue collapsing emit layer into IR [#628](https://github.com/ivov/lisette/pull/628) [`ae8ca07`](https://github.com/ivov/lisette/commit/ae8ca07654fe01d7188514559530b4f0bb3d7e4d)
- refactor: dedupe emit coercion, call, and abi helpers [#618](https://github.com/ivov/lisette/pull/618) [`f3db058`](https://github.com/ivov/lisette/commit/f3db058646de9fba61392c13a86efc98f2b074fa)
- docs: clarify interop directions [#617](https://github.com/ivov/lisette/pull/617) [`6b78dba`](https://github.com/ivov/lisette/commit/6b78dba579be5358c676a796b7ca24dbecfe0613)
- refactor: make the scope stack the single source for return context [#611](https://github.com/ivov/lisette/pull/611) [`244a089`](https://github.com/ivov/lisette/commit/244a089b9568af2f014645597d1841465208a595)
- perf: share function signatures via Arc instead of deep-cloning [#610](https://github.com/ivov/lisette/pull/610) [`3687940`](https://github.com/ivov/lisette/commit/368794037ce152df9884964799c210ecad427fbd)
- perf: cache module field projections, skip redundant type resolves [#607](https://github.com/ivov/lisette/pull/607) [`267f64f`](https://github.com/ivov/lisette/commit/267f64f7c09e0c6e98567941a4bb4a8f5ebd759b)
- refactor: add misplaced attribute diagnostic [#605](https://github.com/ivov/lisette/pull/605) [`ae95f55`](https://github.com/ivov/lisette/commit/ae95f55bf300c8682f15772a309f5fc78926c8d9)
- perf: stop cloning function and lambda signatures twice [#604](https://github.com/ivov/lisette/pull/604) [`63987ec`](https://github.com/ivov/lisette/commit/63987ec10814beb5d4a021c801bc06ab0a56b0f3)
- refactor: rebuild tree-sitter parser if stale in nvim [#603](https://github.com/ivov/lisette/pull/603) [`84b56f6`](https://github.com/ivov/lisette/commit/84b56f61afbbd2f99c32a517106504af0a2bda87)
- perf: cut allocations in semantic analysis hot paths [#601](https://github.com/ivov/lisette/pull/601) [`cdfa21c`](https://github.com/ivov/lisette/commit/cdfa21c49623f8459cd9cf59e63f3e0b51531ff2)


## [0.3.0](https://github.com/ivov/lisette/compare/lisette-v0.2.17...lisette-v0.3.0) - 2026-06-04

### Features

- feat: add out-of-domain value lint for closed named primitives [#596](https://github.com/ivov/lisette/pull/596) [`c434c3a`](https://github.com/ivov/lisette/commit/c434c3ab45e929a2e1e53b1a386f00fdf4ca1297)
- feat: add non-negative length comparison lint [#593](https://github.com/ivov/lisette/pull/593) [`c268079`](https://github.com/ivov/lisette/commit/c2680798dfb5ddc02339a2f3da0fec9128f47913)
- feat: catch x % 1 in redundant operation lint [#592](https://github.com/ivov/lisette/pull/592) [`7f26440`](https://github.com/ivov/lisette/commit/7f264408bfc85009116e1cb2afe15c4d00a3f3f4)
- feat: add redundant operation simplification lint [#589](https://github.com/ivov/lisette/pull/589) [`5b834b0`](https://github.com/ivov/lisette/commit/5b834b0b3c59e9e074e401946775d06da3a03989)
- feat: add negated equality simplification lint [#586](https://github.com/ivov/lisette/pull/586) [`6edc4bf`](https://github.com/ivov/lisette/commit/6edc4bffaf48817b82bac2b4dc91fbcc7c6c99fc)
- feat: add let-and-return simplification lint [#585](https://github.com/ivov/lisette/pull/585) [`fde3b5b`](https://github.com/ivov/lisette/commit/fde3b5bb304ef9b918f1fb10d2df45151eac3a96)
- feat: lint match on bool that should be if/else [#584](https://github.com/ivov/lisette/pull/584) [`b08193d`](https://github.com/ivov/lisette/commit/b08193d3f80fd6b8fea54efb6b3f64a0dfc6d15f)
- feat: add match-to-let simplification lint [#582](https://github.com/ivov/lisette/pull/582) [`e27c9b7`](https://github.com/ivov/lisette/commit/e27c9b70b9cbf5e9c4ea100b451d8e7ddc1a161b)
- feat: add redundant assert_type lint [#580](https://github.com/ivov/lisette/pull/580) [`802bbfd`](https://github.com/ivov/lisette/commit/802bbfd03170e47679591d957081f235aaf567ba)

### Fixes

- fix: lsp hover improvements [#583](https://github.com/ivov/lisette/pull/583) [`c536ba2`](https://github.com/ivov/lisette/commit/c536ba2d58d7d654e78ecd82570dbdd55a6e3c1b)

### Internals

- refactor: stop threading store through inference signatures [#597](https://github.com/ivov/lisette/pull/597) [`4890ad5`](https://github.com/ivov/lisette/commit/4890ad5be004222b4dfaf7f6ebe7ef8367e7874e)
- refactor: share context and walk across checks and lints [#595](https://github.com/ivov/lisette/pull/595) [`40f5264`](https://github.com/ivov/lisette/commit/40f5264746c45021c1a54fd12bd9c230e56d0bd0)
- ci: flag breaking changes in github release notes [#591](https://github.com/ivov/lisette/pull/591) [`823ba05`](https://github.com/ivov/lisette/commit/823ba05269cddfd1e39e80ca7ef317f53a96287e)
- refactor!: rename `--format` to `--output` in `lis check` [#590](https://github.com/ivov/lisette/pull/590) [`6b886fe`](https://github.com/ivov/lisette/commit/6b886fe9bae5d42939c9c9db999fd2f0c05a409d)
- refactor!: remove value enums [#588](https://github.com/ivov/lisette/pull/588) [`260463c`](https://github.com/ivov/lisette/commit/260463cff8b0cd6cb6f4de675ff2694b8aba99ba)
- refactor!: rename attributes to `#[iterate]` and `#[display]` [#578](https://github.com/ivov/lisette/pull/578) [`ba0503e`](https://github.com/ivov/lisette/commit/ba0503e982bf21b76afa27f4f2d931600bd09afa)


## [0.2.17](https://github.com/ivov/lisette/compare/lisette-v0.2.16...lisette-v0.2.17) - 2026-06-02

### Features

- feat: add manual emptiness check lint [#577](https://github.com/ivov/lisette/pull/577) [`6dd1cb1`](https://github.com/ivov/lisette/commit/6dd1cb16c933e952f5eaec1aff1e5bb915cce389)
- feat: add manual compound assignment lint [#576](https://github.com/ivov/lisette/pull/576) [`3e569d9`](https://github.com/ivov/lisette/commit/3e569d9a02b3cb8c3b9a53beac002acccc430acf)
- feat: gate stringer synthesis on `#[displayable]` [#574](https://github.com/ivov/lisette/pull/574) [`a9333a9`](https://github.com/ivov/lisette/commit/a9333a90d2fa4b2804e2d64fa7890d5cc4a8657b)
- feat: introduce `#[displayable]` attribute [#571](https://github.com/ivov/lisette/pull/571) [`d7acbed`](https://github.com/ivov/lisette/commit/d7acbedbe93a4466cd05404d1d78be4b20743d56)
- feat: advisory `info` diagnostics [#565](https://github.com/ivov/lisette/pull/565) [`bb13b0a`](https://github.com/ivov/lisette/commit/bb13b0a1ab42dd48758df4a13c8e39b150e11024)
- feat: warn on lost url query mutation [#564](https://github.com/ivov/lisette/pull/564) [`a5f94c6`](https://github.com/ivov/lisette/commit/a5f94c60d530ef9943a2d26c48db921ebdb5c34d)
- feat: warn on match with identical arms [#562](https://github.com/ivov/lisette/pull/562) [`1a44853`](https://github.com/ivov/lisette/commit/1a448531a6b8f301a08538fc4a1d7c9c06a02e8a)
- feat: warn on closures replaceable by the function itself [#561](https://github.com/ivov/lisette/pull/561) [`07fd58a`](https://github.com/ivov/lisette/commit/07fd58a508743bca410be434fed5bfa7dcce0f0b)
- feat: add manual_map lint [#560](https://github.com/ivov/lisette/pull/560) [`4c0bcd3`](https://github.com/ivov/lisette/commit/4c0bcd32d6dbfb204d7c1709e1e7751cb7ff8069)
- feat: add manual_unwrap_or lint [#558](https://github.com/ivov/lisette/pull/558) [`0c19819`](https://github.com/ivov/lisette/commit/0c198199910e2e1512b143e39c74c4c13431fd8a)

### Fixes

- fix: make newtype structs and bool-backed named types nominal [#575](https://github.com/ivov/lisette/pull/575) [`c3b2f75`](https://github.com/ivov/lisette/commit/c3b2f7586e67829cc02e4bdb384586923f893c01)
- fix: lsp goto-def on type alias with same name as origin type name [#569](https://github.com/ivov/lisette/pull/569) [`801ce11`](https://github.com/ivov/lisette/commit/801ce118b5f3d58fe49391076bbe72197a164fa5)
- fix: make string value enums nominal [#573](https://github.com/ivov/lisette/pull/573) [`6066322`](https://github.com/ivov/lisette/commit/6066322f6ad46d3ffa7656c092d1850aa31deb09)
- fix: make numeric value enums nominal [#572](https://github.com/ivov/lisette/pull/572) [`081757a`](https://github.com/ivov/lisette/commit/081757aec41dd92d4181dfc789f095a3f6476d60)
- fix: lsp autocomplete via non-generic type aliases [#563](https://github.com/ivov/lisette/pull/563) [`3ea55c0`](https://github.com/ivov/lisette/commit/3ea55c0d3bc9920d0a9fc352dda969e072294fac)

### Internals

- refactor: suggest WaitGroup.Go in waitgroup warning [#570](https://github.com/ivov/lisette/pull/570) [`190180b`](https://github.com/ivov/lisette/commit/190180b880b40f9552417c9f4f957d0febd2fb86)
- refactor: route stringer synthesis through a single gate [#568](https://github.com/ivov/lisette/pull/568) [`e60bde0`](https://github.com/ivov/lisette/commit/e60bde0d0731076688dda49366ed2983b1564679)
- refactor: set up opt-in stringer capability [#567](https://github.com/ivov/lisette/pull/567) [`1557c7c`](https://github.com/ivov/lisette/commit/1557c7cd37bfcb41cbe43d0dead61632c81b744f)
- refactor: reclassify diagnostics [#566](https://github.com/ivov/lisette/pull/566) [`afc5027`](https://github.com/ivov/lisette/commit/afc50275bbf94ddbd98a7929b17febed2387237f)


## [0.2.16](https://github.com/ivov/lisette/compare/lisette-v0.2.15...lisette-v0.2.16) - 2026-05-31

### Features

- feat: add `#[iterable]` for enum iteration [#557](https://github.com/ivov/lisette/pull/557) [`6a0db29`](https://github.com/ivov/lisette/commit/6a0db29d8bed754e9125196a243121ed220850ea)
- feat: suggest is_some/is_ok over match-to-bool [#552](https://github.com/ivov/lisette/pull/552) [`0a34bf2`](https://github.com/ivov/lisette/commit/0a34bf29fddac6740e7c62fdb2bdf825ec447119)
- feat: warn on range loop that only indexes a slice [#549](https://github.com/ivov/lisette/pull/549) [`69e5f43`](https://github.com/ivov/lisette/commit/69e5f43d04974b9cc4343b960b3dc53423b9e8e2)
- feat: warn on loop that runs at most once [#545](https://github.com/ivov/lisette/pull/545) [`d3b1d9e`](https://github.com/ivov/lisette/commit/d3b1d9e923ac008a661a2dd654e39dee9ec59ac6)
- feat: reject loop with unchanging condition [#540](https://github.com/ivov/lisette/pull/540) [`80a0f1e`](https://github.com/ivov/lisette/commit/80a0f1ea8f6fb1f784d3817d439b19e4a1ffa8b2)
- feat: warn on WaitGroup.Add inside a task [#535](https://github.com/ivov/lisette/pull/535) [`186ed22`](https://github.com/ivov/lisette/commit/186ed221df9f9379c3438a6d52056c50cbe24142)
- feat: warn on needless boolean if-else [#534](https://github.com/ivov/lisette/pull/534) [`36a2a2a`](https://github.com/ivov/lisette/commit/36a2a2ad158426cb512e782ee6ac67d5c11837a2)
- feat: warn on needless return in tail position [#530](https://github.com/ivov/lisette/pull/530) [`2128a29`](https://github.com/ivov/lisette/commit/2128a296dfa4ef10af47c70ee0363b6e9b2b4b56)

### Fixes

- fix: reject value names in type annotations [#555](https://github.com/ivov/lisette/pull/555) [`c4dabbd`](https://github.com/ivov/lisette/commit/c4dabbd9d1a400cdcb08557b4874c5e193154696)
- fix: emit remaining pattern checks in switch case bodies [#554](https://github.com/ivov/lisette/pull/554) [`0cd4e5f`](https://github.com/ivov/lisette/commit/0cd4e5fe834aaa5967293b2cd1ef3c6a5283ebdf)
- fix: validate unknown attributes on enums [#551](https://github.com/ivov/lisette/pull/551) [`00fcbf4`](https://github.com/ivov/lisette/commit/00fcbf48de22d2acb1850f3b96fe389052616e5f)
- fix: reject enum and module types used as runtime values [#532](https://github.com/ivov/lisette/pull/532) [`30a5e73`](https://github.com/ivov/lisette/commit/30a5e7303b39f19534c361937df2f3df00849f98)
- fix: resolve enum variant access through a type alias [#537](https://github.com/ivov/lisette/pull/537) [`701d20b`](https://github.com/ivov/lisette/commit/701d20be7f10b3b3f7d609cbac0dfff117748bc9)
- fix: stop flattening tuple payloads of fallible calls [#533](https://github.com/ivov/lisette/pull/533) [`611906c`](https://github.com/ivov/lisette/commit/611906c179e6259f7b22b86ab0403ba014c82e0b)

### Internals

- refactor: share ufcs methods across inference [#556](https://github.com/ivov/lisette/pull/556) [`f4a635b`](https://github.com/ivov/lisette/commit/f4a635b0648bc7f052ff4622730a0d857fa35244)
- refactor: render enums as bare variant names [#550](https://github.com/ivov/lisette/pull/550) [`4d817a4`](https://github.com/ivov/lisette/commit/4d817a4c308503169929fd80efca69c6034aacf5)
- perf: box function variant to shrink type enum [#548](https://github.com/ivov/lisette/pull/548) [`9b679d9`](https://github.com/ivov/lisette/commit/9b679d94ce1011ba6c4b4721f8c1adf4a0a973f5)
- perf: avoid per-node allocations in ast traversal [#544](https://github.com/ivov/lisette/pull/544) [`e6ca8c2`](https://github.com/ivov/lisette/commit/e6ca8c2f3d5f43db1c1b1eba2dadcc0a4510bb6d)
- test: check lis learn project e2e [#543](https://github.com/ivov/lisette/pull/543) [`6dff023`](https://github.com/ivov/lisette/commit/6dff0239d9bdcdb0b0e7319855cf5adc00ec57e5)
- refactor: consolidate context-free checks onto shared visitor [#542](https://github.com/ivov/lisette/pull/542) [`a116b4b`](https://github.com/ivov/lisette/commit/a116b4b7cde0cfc5a2abde8ff8ed5c59aef946f7)
- test: build no-entry emit snapshots in e2e suite [#541](https://github.com/ivov/lisette/pull/541) [`b0bae23`](https://github.com/ivov/lisette/commit/b0bae2333efb5f324cd9d2ab22ec513a32295e8e)
- test: check emitted Go with go vet [#539](https://github.com/ivov/lisette/pull/539) [`09d6c96`](https://github.com/ivov/lisette/commit/09d6c9638fffbdd933c97a5a58a26ae28b32d5fa)
- refactor: unify unit enum variant emission via constructor [#538](https://github.com/ivov/lisette/pull/538) [`a694be0`](https://github.com/ivov/lisette/commit/a694be0236644142b95cd589ba3e52e0cd84dcb0)
- ci: run in-crate unit tests [#536](https://github.com/ivov/lisette/pull/536) [`bde0e25`](https://github.com/ivov/lisette/commit/bde0e254d35aa72830c17379893e0dc02f66c5c8)


## [0.2.15](https://github.com/ivov/lisette/compare/lisette-v0.2.14...lisette-v0.2.15) - 2026-05-28

### Features

- feat: reject channel and function fields in json types [#525](https://github.com/ivov/lisette/pull/525) [`317647b`](https://github.com/ivov/lisette/commit/317647b224de687e1d451ef3b9c75049235382ac)
- feat: flag charset misuse in strings.Trim calls [#523](https://github.com/ivov/lisette/pull/523) [`b6b3d43`](https://github.com/ivov/lisette/commit/b6b3d43ec4c61ddffa9f5edd5c12b0b97f755276)
- feat: flag duplicate args in stdlib calls [#520](https://github.com/ivov/lisette/pull/520) [`6b5e3e4`](https://github.com/ivov/lisette/commit/6b5e3e4199f03a92d6213dae3db6547274483a4b)
- feat: reject decimal file mode literals [#518](https://github.com/ivov/lisette/pull/518) [`b8a2bdd`](https://github.com/ivov/lisette/commit/b8a2bdd45ecd31c59b52edbe0a43effbbc5c24e7)

### Fixes

- fix: emit middle index for capped range-from slice [#527](https://github.com/ivov/lisette/pull/527) [`00f3b56`](https://github.com/ivov/lisette/commit/00f3b562a9e0887655766e7ebaf75828fe85da72)
- fix: enforce consistent evaluation order in emit [#526](https://github.com/ivov/lisette/pull/526) [`749ada5`](https://github.com/ivov/lisette/commit/749ada5067df054f62a08e4a563621aaa6450fb5)
- fix: evaluate deferred native-method operands at defer site [#524](https://github.com/ivov/lisette/pull/524) [`c905f1c`](https://github.com/ivov/lisette/commit/c905f1cc94e630b6324c315bc51eec9cb937106a)
- fix: track function return context for nested ? propagation [#517](https://github.com/ivov/lisette/pull/517) [`00316bf`](https://github.com/ivov/lisette/commit/00316bf8f68467895407f9868800fca414867afd)

### Internals

- ci: harden release body and notes generation [#522](https://github.com/ivov/lisette/pull/522) [`5dd023e`](https://github.com/ivov/lisette/commit/5dd023e89b9d970075a95f64af883a57a5159cd4)
- docs: restore blank lines between changelog releases [#521](https://github.com/ivov/lisette/pull/521) [`e9f267e`](https://github.com/ivov/lisette/commit/e9f267e6c3a0485c900ceca46f58a108d2d68544)


## [0.2.14](https://github.com/ivov/lisette/compare/lisette-v0.2.13...lisette-v0.2.14) - 2026-05-27

### Features

- feat: reject empty select default arm in loop [#515](https://github.com/ivov/lisette/pull/515) [`68e1881`](https://github.com/ivov/lisette/commit/68e1881b9cb1905041103f6debf0a17e52f7088d)
- feat: reject empty infinite loop [#511](https://github.com/ivov/lisette/pull/511) [`fafb988`](https://github.com/ivov/lisette/commit/fafb988a5472e6a2f6b0354c1da865a9a0fccb1c)
- feat: reject repeated condition in if else if chain [#510](https://github.com/ivov/lisette/pull/510) [`024aab4`](https://github.com/ivov/lisette/commit/024aab48996d8c84c89a7fb9d0478bb64de8e05f)
- feat: reject shift exceeding integer width [#509](https://github.com/ivov/lisette/pull/509) [`b45378f`](https://github.com/ivov/lisette/commit/b45378f047a8c5d30bb9a0f060057507937796ae)
- feat: reject out-of-bounds slice indexing [#506](https://github.com/ivov/lisette/pull/506) [`7ab94ec`](https://github.com/ivov/lisette/commit/7ab94ecc68bd904c6c0dd4172221d59d08c60487)

### Fixes

- fix: translate `unknown` to any in explicit type arguments [#513](https://github.com/ivov/lisette/pull/513) [`7d6687a`](https://github.com/ivov/lisette/commit/7d6687a8ae52f122aef8b6341d3de707d01a667f)
- fix: unwrap nested option-slice at Go boundary [#508](https://github.com/ivov/lisette/pull/508) [`4500702`](https://github.com/ivov/lisette/commit/45007023f21ce97cee49e72f593ff3a0b7a7a22a)
- fix: preserve type args from non-generic alias in struct calls [#507](https://github.com/ivov/lisette/pull/507) [`e9f7161`](https://github.com/ivov/lisette/commit/e9f71616682b06f337e4a294dcbb4ac2054a37df)
- fix: preserve type args on generic interface bounds in bindgen [#503](https://github.com/ivov/lisette/pull/503) [`39ac1b7`](https://github.com/ivov/lisette/commit/39ac1b7729026259d221b3430250277547d6eb83)

### Internals

- ci: split lsp tests from main suite [#514](https://github.com/ivov/lisette/pull/514) [`470d511`](https://github.com/ivov/lisette/commit/470d511e07b68f3e20ae5f796f44632e24557687)
- ci: drop redundant job, cache golangci-lint, run lsp tests [#512](https://github.com/ivov/lisette/pull/512) [`45c2388`](https://github.com/ivov/lisette/commit/45c2388fdcbe040ae16e495b9577ee185593da31)
- perf: avoid cloning function definition in non-builtin emit path [#505](https://github.com/ivov/lisette/pull/505) [`560678c`](https://github.com/ivov/lisette/commit/560678cb186f7c1c4f3fdf81534d4c93e7e2bc1c)
- perf: skip desugar pass when parser produced no desugarables [#502](https://github.com/ivov/lisette/pull/502) [`af8156c`](https://github.com/ivov/lisette/commit/af8156c1531645da32fcd39154ee7f0c52f8056f)


## [0.2.13](https://github.com/ivov/lisette/compare/lisette-v0.2.12...lisette-v0.2.13) - 2026-05-26

### Features

- feat: reject empty range [#499](https://github.com/ivov/lisette/pull/499) [`d74f193`](https://github.com/ivov/lisette/commit/d74f1930e60bf2ec8ccd83f03a72baf794481fcc)
- feat: reject comparison against math.NaN() [#497](https://github.com/ivov/lisette/pull/497) [`e853566`](https://github.com/ivov/lisette/commit/e8535667b80a4e00965bc811d145e51e7f055a6c)
- feat: warn on verbose failure propagation [#496](https://github.com/ivov/lisette/pull/496) [`0aef44a`](https://github.com/ivov/lisette/commit/0aef44a04095c82dd12f80b2ce34a89b1c9bd7b6)
- feat: warn on invisible and bidi chars in strings [#493](https://github.com/ivov/lisette/pull/493) [`24abe4c`](https://github.com/ivov/lisette/commit/24abe4c9263cded785880f4bf1a5a9dbd7900b48)
- feat: reject deferring a mutex lock [#490](https://github.com/ivov/lisette/pull/490) [`04a8a2b`](https://github.com/ivov/lisette/commit/04a8a2bdcf72775d24317428a947b17ff1c34f04)
- feat: warn on unsigned integer compared against zero [#486](https://github.com/ivov/lisette/pull/486) [`d3fb542`](https://github.com/ivov/lisette/commit/d3fb542aeb214a173fb411e8b658247a86f22071)

### Fixes

- fix: guard interface parent walks against embedding cycles [#492](https://github.com/ivov/lisette/pull/492) [`a1e2001`](https://github.com/ivov/lisette/commit/a1e20019d2468130e0a732f80ee681eb61f7701e)
- fix: complete interface methods in lsp [#491](https://github.com/ivov/lisette/pull/491) [`079daa1`](https://github.com/ivov/lisette/commit/079daa1a954557818db5c6465a6ae14cc991e79f)

### Internals

- perf: skip synthetic EOF in token lookup [#500](https://github.com/ivov/lisette/pull/500) [`c9bbdeb`](https://github.com/ivov/lisette/commit/c9bbdeb9f7fb83108d46780998b8c497c57b844f)
- perf: introduce simple benchmarking setup [#498](https://github.com/ivov/lisette/pull/498) [`47dd262`](https://github.com/ivov/lisette/commit/47dd2624ba678495305b6a2609f7b80d4d351c18)
- refactor: consolidate in-memory loader impls [#495](https://github.com/ivov/lisette/pull/495) [`207da7f`](https://github.com/ivov/lisette/commit/207da7f4f8a7cb7269c495cc9d649a7dd55e1dda)
- refactor: prep lint setup for upcoming diagnostics [#494](https://github.com/ivov/lisette/pull/494) [`f0b06b6`](https://github.com/ivov/lisette/commit/f0b06b6743283d09815cc33e98b8f889c720d62d)
- ci: catch lockfile drift [#489](https://github.com/ivov/lisette/pull/489) [`b64b576`](https://github.com/ivov/lisette/commit/b64b576d3ef16f6f806487991ea4d594d872d814)
- chore: update lockfile [#487](https://github.com/ivov/lisette/pull/487) [`7c175d2`](https://github.com/ivov/lisette/commit/7c175d267f36f04ce65d1beade181f6f9e15225e)
- refactor: restructure emit layer [#484](https://github.com/ivov/lisette/pull/484) [`f4757af`](https://github.com/ivov/lisette/commit/f4757af591949eb4650be4d1791c5cb762656740)


## [0.2.12](https://github.com/ivov/lisette/compare/lisette-v0.2.11...lisette-v0.2.12) - 2026-05-25

### Fixes

- fix: disambiguate EcoString as_ref calls with as_str [#482](https://github.com/ivov/lisette/pull/482) [`9f16eef`](https://github.com/ivov/lisette/commit/9f16eef49df5a174c9139656ec5e128611758ec1)


## [0.2.11](https://github.com/ivov/lisette/compare/lisette-v0.2.10...lisette-v0.2.11) - 2026-05-23

### Fixes

- fix: reject public types with non-exportable names [#480](https://github.com/ivov/lisette/pull/480) [`2226da8`](https://github.com/ivov/lisette/commit/2226da8489f515d510048cb6cd9bf69dc65d3476)
- fix: reject any/comparable as type or generic names [#479](https://github.com/ivov/lisette/pull/479) [`d3ed928`](https://github.com/ivov/lisette/commit/d3ed9280f8ff6a11cd4563eda66c316d87c0f791)
- fix: diagnose duplicate json methods on #[json] enums [#477](https://github.com/ivov/lisette/pull/477) [`5fcc6b0`](https://github.com/ivov/lisette/commit/5fcc6b08c6c0bef2172f99325d0c686fe88d4b89)

### Internals

- ci: drop release.yml fork guard [#476](https://github.com/ivov/lisette/pull/476) [`865b74c`](https://github.com/ivov/lisette/commit/865b74c4af9329d36f1ccf7134fd927c2eb06a1d)


## [0.2.10](https://github.com/ivov/lisette/compare/lisette-v0.2.9...lisette-v0.2.10) - 2026-05-23

### Features

- feat: unix diagnostic format for lis check [#470](https://github.com/ivov/lisette/pull/470) [`308e859`](https://github.com/ivov/lisette/commit/308e85939326a85e0b5caf053c4dbac0e60462dd)
- feat: relative paths in diagnostics [#467](https://github.com/ivov/lisette/pull/467) [`39830a0`](https://github.com/ivov/lisette/commit/39830a045e3c9c1023fadf69f975e028d9450b31)
- feat: bare variants in match arms [#465](https://github.com/ivov/lisette/pull/465) [`2faa0f6`](https://github.com/ivov/lisette/commit/2faa0f6bbcecefc20bcdb7cfb767c8335a72260a)

### Fixes

- fix: bind more value-plus-error returns as Partial [#475](https://github.com/ivov/lisette/pull/475) [`e1c3772`](https://github.com/ivov/lisette/commit/e1c377254a1bd844d49fb5d4297fc362fb76b70c)
- fix: bind WriteString, ReadFrom and WriteTo as Partial [#474](https://github.com/ivov/lisette/pull/474) [`36ab5d3`](https://github.com/ivov/lisette/commit/36ab5d33b4907b8f92073bbc2e4e0bc658191e38)
- fix: interface not implemented diagnostic for wrapper types [#473](https://github.com/ivov/lisette/pull/473) [`25b2035`](https://github.com/ivov/lisette/commit/25b20359005700d4676b65e5652b5375a780612a)
- fix: bound global prelude and stdlib defs cache [#471](https://github.com/ivov/lisette/pull/471) [`bb0bf4f`](https://github.com/ivov/lisette/commit/bb0bf4ffab25bd397ea3b9d4186510ee40d502f0)
- fix: prune go output and caches for removed modules [#469](https://github.com/ivov/lisette/pull/469) [`d6a2232`](https://github.com/ivov/lisette/commit/d6a2232f88a03f12a06863c982ce53756ddbd729)

### Internals

- test: gate e2e suite on zero re-emit failures [#472](https://github.com/ivov/lisette/pull/472) [`2dfb714`](https://github.com/ivov/lisette/commit/2dfb714a3fb56107ad8f7923aa2b00ca3da8cccb)
- ci: skip fuzz and release workflows on forks [#468](https://github.com/ivov/lisette/pull/468) [`2a8a152`](https://github.com/ivov/lisette/commit/2a8a152290163a86faa7b5086415f4448ade0a49)


## [0.2.9](https://github.com/ivov/lisette/compare/lisette-v0.2.8...lisette-v0.2.9) - 2026-05-20

### Fixes

- fix: drop redundant block around irrefutable match arm [#464](https://github.com/ivov/lisette/pull/464) [`6e3e211`](https://github.com/ivov/lisette/commit/6e3e2112860d3183ecf51757987ae9e85a3b5fc5)
- fix: derive generic method call shapes from declarations [#463](https://github.com/ivov/lisette/pull/463) [`b4c22b5`](https://github.com/ivov/lisette/commit/b4c22b593da837f60698ea513b1c45ee4ec84ff9)
- fix: classify generic callee shape from its declaration [#461](https://github.com/ivov/lisette/pull/461) [`07914a1`](https://github.com/ivov/lisette/commit/07914a1bda37687197c4fe254e01f567324b003b)


## [0.2.8](https://github.com/ivov/lisette/compare/lisette-v0.2.7...lisette-v0.2.8) - 2026-05-19

### Features

- feat: bitwise operators [#382](https://github.com/ivov/lisette/pull/382) [`bb5de34`](https://github.com/ivov/lisette/commit/bb5de3434223f0ef4fa62cabf7ed11519c87dfdc)

### Fixes

- fix: adapt lowered fn arg shape at generic call boundary [#459](https://github.com/ivov/lisette/pull/459) [`ee69def`](https://github.com/ivov/lisette/commit/ee69deff9510071418c1ac66c104606af0507f36)
- fix: wrap go interface returns as option [#458](https://github.com/ivov/lisette/pull/458) [`79892a4`](https://github.com/ivov/lisette/commit/79892a426ed11a59df43329a0470214dfdf85e02)
- fix: bitwise tokens missing from tree-sitter parser [#453](https://github.com/ivov/lisette/pull/453) [`1748f26`](https://github.com/ivov/lisette/commit/1748f26d221c5f2f10f86cb3f7e7bfb373d9e7dc)
- fix: align Go interface and impl pointer-return nilability [#451](https://github.com/ivov/lisette/pull/451) [`dba4c74`](https://github.com/ivov/lisette/commit/dba4c741a38086fbae97d85e6f9f0fc170df3732)
- fix: terminate generics parser at eof [#450](https://github.com/ivov/lisette/pull/450) [`6a8d718`](https://github.com/ivov/lisette/commit/6a8d7184ec1646d067a10819742a81fc5c0ebe7f)
- fix: allow mutually recursive function-type aliases [#445](https://github.com/ivov/lisette/pull/445) [`14ac9f4`](https://github.com/ivov/lisette/commit/14ac9f40e7a904ae1436aae970ca46397dffaa71)
- fix: qualify imported enum in variant-not-found diagnostic [#442](https://github.com/ivov/lisette/pull/442) [`4a02f60`](https://github.com/ivov/lisette/commit/4a02f60db605731729688f21644fd8b8c8754033)

### Internals

- ci: require IDE extension version bump on grammar change [#457](https://github.com/ivov/lisette/pull/457) [`d6613a0`](https://github.com/ivov/lisette/commit/d6613a072757418585868cf5a65ec10fd3bb6a60)
- ci: add tree-sitter drift and test checks [#454](https://github.com/ivov/lisette/pull/454) [`5469274`](https://github.com/ivov/lisette/commit/5469274bebe8d452a8a10ed19233a55bd6593f1e)
- chore: rebuild playground [#446](https://github.com/ivov/lisette/pull/446) [`126dd8e`](https://github.com/ivov/lisette/commit/126dd8e56aa62c66b6580a4b0536e8e3c30fb3c6)
- ci: guard release workflows from running on forks [#444](https://github.com/ivov/lisette/pull/444) [`7f9c583`](https://github.com/ivov/lisette/commit/7f9c58357fbdc4e882bc1c7c67dd6d8774554642)


## [0.2.7](https://github.com/ivov/lisette/compare/lisette-v0.2.6...lisette-v0.2.7) - 2026-05-17

### Fixes

- fix: unwrap option at go any and honor tail-return hints [#437](https://github.com/ivov/lisette/pull/437) [`afcf72c`](https://github.com/ivov/lisette/commit/afcf72ccfc6258e0c986de233cb299485c161f05)
- fix: lower direct Err(...)? and None? propagation [#434](https://github.com/ivov/lisette/pull/434) [`9620f8a`](https://github.com/ivov/lisette/commit/9620f8a51e413ba67442e85c14f3924e0aa9e3f7)
- fix: suppress unused locals in fused Result match emit [#433](https://github.com/ivov/lisette/pull/433) [`cd93588`](https://github.com/ivov/lisette/commit/cd935888a6c984434625f2bcb7660592a3121ba2)
- fix: require screaming snake case for constants [#432](https://github.com/ivov/lisette/pull/432) [`ac5cdca`](https://github.com/ivov/lisette/commit/ac5cdca88f8ea3e1add257f9cec0c8b9fc4c663e)
- fix: clearer error for typed binding missing initializer [#429](https://github.com/ivov/lisette/pull/429) [`ab431c9`](https://github.com/ivov/lisette/commit/ab431c9e0740e85b6a72dd6015d1f4edd5e5b819)
- fix: correct bindgen overrides for sourcegraph/conc [#428](https://github.com/ivov/lisette/pull/428) [`83297ba`](https://github.com/ivov/lisette/commit/83297ba35ecbcf8791d6692fad50cd8557a4b821)
- fix: suppress unused-value cascades on errored expressions [#427](https://github.com/ivov/lisette/pull/427) [`04a5822`](https://github.com/ivov/lisette/commit/04a5822d64855f6752b337e4877d13940d1ab5ae)
- fix: pointer receiver promotion in bindgen [#426](https://github.com/ivov/lisette/pull/426) [`96abad6`](https://github.com/ivov/lisette/commit/96abad60b42a6cbecb168c1adf97774d6ae42e2e)
- fix: detect map literal attempts at parse time [#425](https://github.com/ivov/lisette/pull/425) [`52508e7`](https://github.com/ivov/lisette/commit/52508e748ea2f671e5993b4bda1086f6cd379221)
- fix: suppress unused-field lint on pub fields [#424](https://github.com/ivov/lisette/pull/424) [`cc241a7`](https://github.com/ivov/lisette/commit/cc241a7b96eec4250dd77a80223278e558289546)

### Internals

- refactor: collect generic constraints before emit [#436](https://github.com/ivov/lisette/pull/436) [`7671020`](https://github.com/ivov/lisette/commit/7671020249d3b4606c31f7caa5ebc84e61b8419d)
- refactor: centralize alias-aware emit shape queries [#435](https://github.com/ivov/lisette/pull/435) [`7fcdfc3`](https://github.com/ivov/lisette/commit/7fcdfc390b5f367a349cbbf9b66b5b68761e7ade)
- docs: mention mise install path [#431](https://github.com/ivov/lisette/pull/431) [`046b3b0`](https://github.com/ivov/lisette/commit/046b3b0c533393207c87a6bc1230198b1c23885b)
- docs: mention homebrew install path [#430](https://github.com/ivov/lisette/pull/430) [`19d6493`](https://github.com/ivov/lisette/commit/19d6493424cf01f7d28ac6db8786a51dbbf56f9d)
- refactor: reduce emit complexity [#423](https://github.com/ivov/lisette/pull/423) [`bcc574b`](https://github.com/ivov/lisette/commit/bcc574b373d4257cb0c4eee7c2295fecdbc2e3fd)
- docs: add section on typed nil at the boundary [#422](https://github.com/ivov/lisette/pull/422) [`045e502`](https://github.com/ivov/lisette/commit/045e502b90a54591aaffa763c366e39ba5295ea3)
- refactor: emit idiomatic fmt verbs in interpolations [#420](https://github.com/ivov/lisette/pull/420) [`5121f0d`](https://github.com/ivov/lisette/commit/5121f0de48c9bdd8f6c00bb73f5b6311918b9834)


## [0.2.6](https://github.com/ivov/lisette/compare/lisette-v0.2.5...lisette-v0.2.6) - 2026-05-16

### Fixes

- fix: resolve dotted go import paths [#419](https://github.com/ivov/lisette/pull/419) [`d22fdfa`](https://github.com/ivov/lisette/commit/d22fdfaa0bc78850c07c0130769379999294042f)
- fix: tighten bit-flag detection in bindgen [#418](https://github.com/ivov/lisette/pull/418) [`7a3c6fd`](https://github.com/ivov/lisette/commit/7a3c6fd20034195fb28d32175ba43b6cb2a0f306)
- fix: dedupe blank-import diagnostic [#415](https://github.com/ivov/lisette/pull/415) [`6aa882b`](https://github.com/ivov/lisette/commit/6aa882b04b58195f209113b23f151eaef1aed3eb)

### Internals

- refactor: restore emit cosmetics [#416](https://github.com/ivov/lisette/pull/416) [`57f60eb`](https://github.com/ivov/lisette/commit/57f60ebda8ad332de8e77434f97620a4f44b0136)
- refactor: drop last cosmetic emit cleanup pass [#414](https://github.com/ivov/lisette/pull/414) [`8e41a3a`](https://github.com/ivov/lisette/commit/8e41a3a9195374606918f872b6352e4bca8b2e0d)
- refactor: drop four cosmetic emit cleanup passes [#413](https://github.com/ivov/lisette/pull/413) [`ed30007`](https://github.com/ivov/lisette/commit/ed300078ea67500655a10e7bfd5bfae205280b63)
- refactor: ast-level emit negation and fmt collapse [#411](https://github.com/ivov/lisette/pull/411) [`f0b3966`](https://github.com/ivov/lisette/commit/f0b3966580b23a38cd536211f181bbe8286c06a2)


## [0.2.5](https://github.com/ivov/lisette/compare/lisette-v0.2.4...lisette-v0.2.5) - 2026-05-14

### Fixes

- fix: track go import usage during emit [#410](https://github.com/ivov/lisette/pull/410) [`00d1b7a`](https://github.com/ivov/lisette/commit/00d1b7ab37daa2e0af24fb55e84622cb6e10a18c)
- fix: cache no longer hides internal_type_leak warnings [#405](https://github.com/ivov/lisette/pull/405) [`d820e1d`](https://github.com/ivov/lisette/commit/d820e1d8472f35cd56a578d40c9c62d9d2b2329d)

### Internals

- perf: emit nil for empty Slice literals [#409](https://github.com/ivov/lisette/pull/409) [`1155da5`](https://github.com/ivov/lisette/commit/1155da531aa7e536c256c7460e611209f58e8e12)
- refactor: emit architecture overhaul [#407](https://github.com/ivov/lisette/pull/407) [`01c7c34`](https://github.com/ivov/lisette/commit/01c7c3443a8f7e41ed94fd6fc2dda8b082278d47)
- perf: skip unchanged emit/gofmt/tidy work on rebuilds [#403](https://github.com/ivov/lisette/pull/403) [`3ef0961`](https://github.com/ivov/lisette/commit/3ef096162bba93a595c84c711962607082a29295)


## [0.2.4](https://github.com/ivov/lisette/compare/lisette-v0.2.3...lisette-v0.2.4) - 2026-05-12

### Fixes

- fix: honor allow attributes on interface methods [#402](https://github.com/ivov/lisette/pull/402) [`3e2e5c2`](https://github.com/ivov/lisette/commit/3e2e5c2ddba766bd8a81c4451877845c2c1909f2)
- fix: shrink bindgen skip surface [#401](https://github.com/ivov/lisette/pull/401) [`56948a2`](https://github.com/ivov/lisette/commit/56948a23da241b967758b52ff8e8a3b268610ba7)
- fix: reject member access on uninferred receiver [#398](https://github.com/ivov/lisette/pull/398) [`3a0c98c`](https://github.com/ivov/lisette/commit/3a0c98c9e6e292300bb509c543eeea14a44b2940)
- fix: solve more emit edge cases [#396](https://github.com/ivov/lisette/pull/396) [`c738613`](https://github.com/ivov/lisette/commit/c738613d6acc63c5c65c3cc4906bbcc4d26dd857)
- fix: prevent emit corner cases [#395](https://github.com/ivov/lisette/pull/395) [`c656a66`](https://github.com/ivov/lisette/commit/c656a6651049fb358b8102023aeb7ca9db61cfe0)
- fix: prevent silent emit miscompilations [#394](https://github.com/ivov/lisette/pull/394) [`f786d47`](https://github.com/ivov/lisette/commit/f786d47902399bdbb40f14443a627e6b3f68cc28)
- fix: type-assert tuple/newtype patterns against go interfaces [#393](https://github.com/ivov/lisette/pull/393) [`f65d99a`](https://github.com/ivov/lisette/commit/f65d99a2ac9a1e312daec1867f77fe5205ecc24b)
- fix: prevent go const eligibility from leaking across scopes [#392](https://github.com/ivov/lisette/pull/392) [`f3a09b8`](https://github.com/ivov/lisette/commit/f3a09b80f4b7a24bba39c3e879e30a12b9adf1f7)
- fix: emit tail panic as statement in fallible function [#391](https://github.com/ivov/lisette/pull/391) [`5f77c90`](https://github.com/ivov/lisette/commit/5f77c90ffb73f18f723ba6fbded237880dfe85b0)
- fix: monomorphize generic interface adapters per instantiation [#389](https://github.com/ivov/lisette/pull/389) [`563c642`](https://github.com/ivov/lisette/commit/563c642cc89d8b475555d629d3d11c242d70f333)

### Internals

- refactor: consolidate fallible lowering and coercion dispatch [#400](https://github.com/ivov/lisette/pull/400) [`32325a2`](https://github.com/ivov/lisette/commit/32325a20238b0ffeb5ee8ed41d9be7ba494a6d5b)
- refactor: consolidate recurring emit patterns [#399](https://github.com/ivov/lisette/pull/399) [`a0a60ca`](https://github.com/ivov/lisette/commit/a0a60ca05251c62ff1a738956c16a5418a070742)
- refactor: polish diagnostics [#397](https://github.com/ivov/lisette/pull/397) [`941c61b`](https://github.com/ivov/lisette/commit/941c61b23ac7c2e95b7c8f962f1fdbcca1d8775e)


## [0.2.3](https://github.com/ivov/lisette/compare/lisette-v0.2.2...lisette-v0.2.3) - 2026-05-11

### Fixes

- fix: detect fluent builders on promoted methods [#388](https://github.com/ivov/lisette/pull/388) [`50190aa`](https://github.com/ivov/lisette/commit/50190aa4a29c1dc45159d4a627296cfb4dacf646)
- fix: derive bindgen param names from types [#385](https://github.com/ivov/lisette/pull/385) [`40ff880`](https://github.com/ivov/lisette/commit/40ff880da2cb0756910699a72be6d71ed7f9ef0f)
- fix: support Option<T> when T is a fn type alias [#379](https://github.com/ivov/lisette/pull/379) [`417a247`](https://github.com/ivov/lisette/commit/417a24717d77ad40ba504c7783bb188742217ab3)

### Internals

- ci: auto-publish vsix to marketplace and open-vsx registry [#387](https://github.com/ivov/lisette/pull/387) [`49ec00a`](https://github.com/ivov/lisette/commit/49ec00a326716b23900e38590bec2b43986c393c)
- refactor: improve diagnostics for keyword-named bindings [#386](https://github.com/ivov/lisette/pull/386) [`7dff8db`](https://github.com/ivov/lisette/commit/7dff8dbe8d88faa9793d18470876bf0674f75be8)
- perf: parallelize module-graph parsing [#384](https://github.com/ivov/lisette/pull/384) [`89d0b74`](https://github.com/ivov/lisette/commit/89d0b74f70214f8f7b0990d3c38df69066146758)
- refactor: trim dead temps and discards from emitted Go [#383](https://github.com/ivov/lisette/pull/383) [`69179a9`](https://github.com/ivov/lisette/commit/69179a98a55b1438a51959d4e0d82c8e1fca1b74)
- perf: skip per-file gofmt during build [#381](https://github.com/ivov/lisette/pull/381) [`3f7a395`](https://github.com/ivov/lisette/commit/3f7a395a77c2dab18cda281997a873ec43eeb65f)


## [0.2.2](https://github.com/ivov/lisette/compare/lisette-v0.2.1...lisette-v0.2.2) - 2026-05-10

### Features

- feat: third-party Go dependencies [#374](https://github.com/ivov/lisette/pull/374) [`5276b12`](https://github.com/ivov/lisette/commit/5276b12f3897f2a33bca1eab0dab2947d27a443a)
- feat: add allow_unused_value bindgen override for fluent APIs [#356](https://github.com/ivov/lisette/pull/356) [`1f18bcf`](https://github.com/ivov/lisette/commit/1f18bcff52cb654e39f38a0924cc800640b55005)

### Fixes

- fix: mut param correctness [#371](https://github.com/ivov/lisette/pull/371) [`4bb4369`](https://github.com/ivov/lisette/commit/4bb4369cb927d78396b166f461b663b97aa6fa02)
- fix: honor allow_unused_value config on bindgen methods [#361](https://github.com/ivov/lisette/pull/361) [`3ae673c`](https://github.com/ivov/lisette/commit/3ae673cf80ff71ab1615e0862fff6762bb97bf9f)
- fix: skip foreign-typed const in bindgen enum detection [#360](https://github.com/ivov/lisette/pull/360) [`c6b19d0`](https://github.com/ivov/lisette/commit/c6b19d000c1cb42b50ead2860fcbfb7ba337e739)
- fix: emit recursive fn-type aliases as opaque types [#358](https://github.com/ivov/lisette/pull/358) [`be7cc99`](https://github.com/ivov/lisette/commit/be7cc9948b56656fd99bc13f9e24f0decaa6fbd1)
- fix: salvage bindgen aliases to internal-package types [#354](https://github.com/ivov/lisette/pull/354) [`76ce06e`](https://github.com/ivov/lisette/commit/76ce06e7a294b40b04b1e2af01bdfce423c3394e)
- fix: emit never-bodied lambda as func() into unknown arg [#353](https://github.com/ivov/lisette/pull/353) [`7e357ce`](https://github.com/ivov/lisette/commit/7e357ceaed320bb8e3803a2a70f528f1c307c5e7)
- fix: exempt tag-attributed fields from unused_struct_field lint [#351](https://github.com/ivov/lisette/pull/351) [`cc4a0ac`](https://github.com/ivov/lisette/commit/cc4a0acc5e854438c522c374f9ecbe5279aabb5a)
- fix: preserve generic arity on skipped opaque type placeholders [#349](https://github.com/ivov/lisette/pull/349) [`6adc0b8`](https://github.com/ivov/lisette/commit/6adc0b8e8ef082f167242e233eb12a2dc3fee7d5)
- fix: preserve bindgen docs on funcs returning a local type [#347](https://github.com/ivov/lisette/pull/347) [`29e953b`](https://github.com/ivov/lisette/commit/29e953b9852d9836d1b95c4745d07d3ff6bed302)
- fix: bridge Option<T> on scalar args to *scalar at callsites [#346](https://github.com/ivov/lisette/pull/346) [`321abdc`](https://github.com/ivov/lisette/commit/321abdc856ff9bef746cd29a35efd0d74a60868a)

### Internals

- perf: parallelize codegen [#376](https://github.com/ivov/lisette/pull/376) [`17085bb`](https://github.com/ivov/lisette/commit/17085bbefb8b18a03b3b193e9f87aa4196e3fe05)
- chore: update vscode extension publish instructions [#375](https://github.com/ivov/lisette/pull/375) [`e050f20`](https://github.com/ivov/lisette/commit/e050f20f6f42cf7b58b9b48b47dcf7527cfe2eb9)
- chore: update vscode extension to 0.2.0 [#373](https://github.com/ivov/lisette/pull/373) [`162d62b`](https://github.com/ivov/lisette/commit/162d62b3001e94cfbec0ce00323d342c7ea8d4fd)
- perf: lazy third-party typedefs [#372](https://github.com/ivov/lisette/pull/372) [`5b4a849`](https://github.com/ivov/lisette/commit/5b4a84938722002b4f3dacee6e6f7b8bf926a253)
- ci: speed up e2e smoke project [#368](https://github.com/ivov/lisette/pull/368) [`a44fe7e`](https://github.com/ivov/lisette/commit/a44fe7e0bb7c4e042d9f749b197c7ae89f9121c2)
- perf: parallelize post-inference checks [#366](https://github.com/ivov/lisette/pull/366) [`3172bf1`](https://github.com/ivov/lisette/commit/3172bf123b16a55689d49a3b03d9f2b0e227f813)
- refactor: structure post-inference passes by role [#365](https://github.com/ivov/lisette/pull/365) [`0c1f2f5`](https://github.com/ivov/lisette/commit/0c1f2f5f0a5a2ff2320453b031c59702e847bf43)
- perf: parallelize inference [#364](https://github.com/ivov/lisette/pull/364) [`62e6798`](https://github.com/ivov/lisette/commit/62e6798f1de61c351ef2d9734aaeed9d03b27a26)
- refactor: make inference borrow the store immutably [#363](https://github.com/ivov/lisette/pull/363) [`d12a0d0`](https://github.com/ivov/lisette/commit/d12a0d04f701cac8ae2848152cc348e1740b78c6)
- ci: cut redundancy and speed up PR checks [#357](https://github.com/ivov/lisette/pull/357) [`891a835`](https://github.com/ivov/lisette/commit/891a835949ee8cd5d0c917fb1acd932bc1e2c61c)
- refactor: extend fn-as-lambda diagnostic to expressions [#359](https://github.com/ivov/lisette/pull/359) [`208d034`](https://github.com/ivov/lisette/commit/208d0344bd44b410ae00513b8db1ccc301a411a8)
- refactor: improve ref qualifier misuse diagnostic [#355](https://github.com/ivov/lisette/pull/355) [`ecb4245`](https://github.com/ivov/lisette/commit/ecb42458dd83001565e8ac24f634639aa28abdd2)
- refactor: improve function type mismatch diagnostic [#352](https://github.com/ivov/lisette/pull/352) [`d19b9f5`](https://github.com/ivov/lisette/commit/d19b9f583b31f6d8f5f18921ab88496f2d003060)
- chore: upgrade to go 1.25.10 [#350](https://github.com/ivov/lisette/pull/350) [`f8763e9`](https://github.com/ivov/lisette/commit/f8763e9b9145c890caf364782816e097532207df)


## [0.2.1](https://github.com/ivov/lisette/compare/lisette-v0.2.0...lisette-v0.2.1) - 2026-05-07

### Fixes

- fix: snapshot bytes-loop receiver to survive body reassignment [#344](https://github.com/ivov/lisette/pull/344) [`1eda7c8`](https://github.com/ivov/lisette/commit/1eda7c83360ca712eabfe0ec081878ea647c5d94)
- fix: freshen rest binding in let-else or-pattern [#343](https://github.com/ivov/lisette/pull/343) [`f88c1ef`](https://github.com/ivov/lisette/commit/f88c1efc04ec425748004e2e955ad5dbae639f60)
- fix: freshen go-escaped names that clash with siblings [#342](https://github.com/ivov/lisette/pull/342) [`36b6de2`](https://github.com/ivov/lisette/commit/36b6de2eac3ed929c3acd02235cba8bb77928d52)
- fix: declare local const in go scope for let/const shadowing [#341](https://github.com/ivov/lisette/pull/341) [`f7d8afb`](https://github.com/ivov/lisette/commit/f7d8afb898060786ec8ee944baae19e379fa637e)
- fix: ignore string literal contents in emit text scans [#337](https://github.com/ivov/lisette/pull/337) [`eaa4e69`](https://github.com/ivov/lisette/commit/eaa4e696d7badb625eb5632d6c8f7ae5d697bda0)
- fix: assign bindings in irrefutable let-else or-patterns [#338](https://github.com/ivov/lisette/pull/338) [`6362b34`](https://github.com/ivov/lisette/commit/6362b344ef9a4b17245d4ecdea92c553819867fc)
- fix: capture mutable reads before later sibling setup runs [#336](https://github.com/ivov/lisette/pull/336) [`ead1048`](https://github.com/ivov/lisette/commit/ead1048e55e08eb0bb9f8bf840912cf9d048e38b)
- fix: sequence receiver before range value in substring and slice [#334](https://github.com/ivov/lisette/pull/334) [`4559d27`](https://github.com/ivov/lisette/commit/4559d27f0d433fd18b5ebf8cfa036bf0b0b60884)
- fix: dereference Ref<string> receiver in substring call [#333](https://github.com/ivov/lisette/pull/333) [`855ae00`](https://github.com/ivov/lisette/commit/855ae00886ddb88b543b8ca5de16ef717a0041d3)
- fix: preserve & on UFCS composite literal receivers [#331](https://github.com/ivov/lisette/pull/331) [`589a9fa`](https://github.com/ivov/lisette/commit/589a9fad527778f17e89de446876406828677ecf)
- fix: parenthesize pointer newtype cast in match patterns [#332](https://github.com/ivov/lisette/pull/332) [`4035606`](https://github.com/ivov/lisette/commit/403560667e43c4b7d74ac311114ea81d6e790133)
- fix: camel-case snake_case names in receiver-method UFCS calls [#330](https://github.com/ivov/lisette/pull/330) [`06d098e`](https://github.com/ivov/lisette/commit/06d098e148ffa23642b185f8d9b3799666f62207)
- fix: export camel-case method names in interface adapters [#329](https://github.com/ivov/lisette/pull/329) [`d35f8d3`](https://github.com/ivov/lisette/commit/d35f8d3113ff9c9089f3f90719e206a669be0a51)
- fix: handle escaped quotes in fmt.Println f-string collapse [#328](https://github.com/ivov/lisette/pull/328) [`a798d21`](https://github.com/ivov/lisette/commit/a798d218279b08e0d201fc5e05a830bf9dc9590e)
- fix: preserve short-circuit when && or || RHS needs setup [#326](https://github.com/ivov/lisette/pull/326) [`4126b50`](https://github.com/ivov/lisette/commit/4126b50af7cd378fdc0730fe3ca8ef23e0a7ff75)

### Internals

- ci: pass missing expression to fix build [#340](https://github.com/ivov/lisette/pull/340) [`495a95b`](https://github.com/ivov/lisette/commit/495a95bf8fc73b735b2a9a7977b30abc6d93e7e9)
- ci: skip pr-specific checks on release-plz prs [#339](https://github.com/ivov/lisette/pull/339) [`1b0a0ec`](https://github.com/ivov/lisette/commit/1b0a0ec0508c14239f642885a06894a324cacc5a)
- docs: show project layout in lis new and lis learn help [#335](https://github.com/ivov/lisette/pull/335) [`e16d7cf`](https://github.com/ivov/lisette/commit/e16d7cfc1138350b28a35add04e1f5155351c36e)


## [0.2.0](https://github.com/ivov/lisette/compare/lisette-v0.1.26...lisette-v0.2.0) - 2026-05-06

### Features

- feat: add substring, bytes, and runes methods on string [#320](https://github.com/ivov/lisette/pull/320) [`ebd679d`](https://github.com/ivov/lisette/commit/ebd679deed12383da5cbeffc9b60b0b3770c3104)

### Fixes

- fix: allow rune to string cast, block rune to byte cast [#318](https://github.com/ivov/lisette/pull/318) [`3ce2fb6`](https://github.com/ivov/lisette/commit/3ce2fb6b8c8859ee10ef9508b093fff1bc62cb3c)
- fix: disambiguate bindgen aliases on shared trailing segments [#312](https://github.com/ivov/lisette/pull/312) [`cc2f820`](https://github.com/ivov/lisette/commit/cc2f820039f6c8dd0551dbc27b922eb91eef1295)
- fix: suggest `..` zero-fill in missing-fields help [#311](https://github.com/ivov/lisette/pull/311) [`219cf0a`](https://github.com/ivov/lisette/commit/219cf0ab8f5f062320eabbf6fd4d5e195d328dc2)
- fix: preserve all returns when trailing bool is a flag [#307](https://github.com/ivov/lisette/pull/307) [`227e61e`](https://github.com/ivov/lisette/commit/227e61e7e23246ee08e69e671d2df53be5708c17)

### Internals

- refactor!: reject positional access on string [#323](https://github.com/ivov/lisette/pull/323) [`a7c7245`](https://github.com/ivov/lisette/commit/a7c7245aab153ad88d44ef5ea93529c26cad2d8c)
- refactor!: switch variadic spread to postfix syntax [#322](https://github.com/ivov/lisette/pull/322) [`8f597b2`](https://github.com/ivov/lisette/commit/8f597b2ae00b68a6cf48df63077d66e382496865)
- docs: add snippet sharing to playground [#319](https://github.com/ivov/lisette/pull/319) [`0234b42`](https://github.com/ivov/lisette/commit/0234b42056f50951226d60d76735bc33945886a0)
- docs: add link to WASM playground in index.html [#310](https://github.com/ivov/lisette/pull/310) [`38d46b6`](https://github.com/ivov/lisette/commit/38d46b648b9678b94fe4a4bef7189648b985d02b)
- refactor: add rune-indexed string access to prelude [#317](https://github.com/ivov/lisette/pull/317) [`5395a8d`](https://github.com/ivov/lisette/commit/5395a8db2fbd2e85826cfbe11e5ea3c168b9449d)
- refactor: move third-party typedefs into project [#315](https://github.com/ivov/lisette/pull/315) [`d7d8adc`](https://github.com/ivov/lisette/commit/d7d8adcfaf5c87e109ba3bc135e49876c9793d53)
- refactor: thread target through third-party typedef cache paths [#314](https://github.com/ivov/lisette/pull/314) [`e3d6ed2`](https://github.com/ivov/lisette/commit/e3d6ed2bb8324144a188de7baf55846dd1addf16)
- ci: lint bindgen and prelude with golangci-lint [#313](https://github.com/ivov/lisette/pull/313) [`48e57b8`](https://github.com/ivov/lisette/commit/48e57b8eab6d034242173b5d1651fb640db11b46)


## [0.1.26](https://github.com/ivov/lisette/compare/lisette-v0.1.25...lisette-v0.1.26) - 2026-05-04

### Fixes

- fix: tailor nil and member-not-found help to context [#306](https://github.com/ivov/lisette/pull/306) [`aa12647`](https://github.com/ivov/lisette/commit/aa12647673d779dad69b6142b3b61b681611a205)
- fix: preserve byte and rune aliases in bindgen output [#305](https://github.com/ivov/lisette/pull/305) [`90601ad`](https://github.com/ivov/lisette/commit/90601ad0f2d472e7177285f3ad024d0198d2354c)
- fix: fixes to lsp and formatting [#293](https://github.com/ivov/lisette/pull/293) [`d50732f`](https://github.com/ivov/lisette/commit/d50732fd634225042d2f12b9d55aca61d03ab0e2)
- fix: hint parent module when lis add hits a sub-package [#304](https://github.com/ivov/lisette/pull/304) [`60f3f10`](https://github.com/ivov/lisette/commit/60f3f10c9078db67820781db94711a65e24ee3d6)
- fix: tailor diagnostics for `Self` in impl and `mut` struct fields [#303](https://github.com/ivov/lisette/pull/303) [`ce0869f`](https://github.com/ivov/lisette/commit/ce0869fe20c4997a8cd452d887ee76e7484161e4)
- fix: alias empty named interfaces to Unknown [#302](https://github.com/ivov/lisette/pull/302) [`34a48a8`](https://github.com/ivov/lisette/commit/34a48a81f9e657f2296cbdc832773857d6f912db)
- fix: bind unexported error sentinels as error [#301](https://github.com/ivov/lisette/pull/301) [`b0fb981`](https://github.com/ivov/lisette/commit/b0fb98134364f14b42f04158341204b96f703e40)
- fix: suppress duplicate type mismatch on `?` in non-carrier function [#300](https://github.com/ivov/lisette/pull/300) [`cb4545d`](https://github.com/ivov/lisette/commit/cb4545dff1816f808e7a7fcede4873315b2edf37)
- fix: align select arm type inference with match [#297](https://github.com/ivov/lisette/pull/297) [`2603c6f`](https://github.com/ivov/lisette/commit/2603c6f23f38468da6e5b166df34e6355222c110)
- fix: lead native_method_value help with call-direct form [#296](https://github.com/ivov/lisette/pull/296) [`192cdd6`](https://github.com/ivov/lisette/commit/192cdd6868b7d0adba9c668ed9440c1dbdd35c2d)
- fix: reach pointer-receiver methods on package-var struct fields [#295](https://github.com/ivov/lisette/pull/295) [`21bc10f`](https://github.com/ivov/lisette/commit/21bc10fa0b2b2195b80738ea1d24dd2ed3ef3ab1)
- fix: redirect unwrap/expect diagnostic on Option/Result/Partial [#294](https://github.com/ivov/lisette/pull/294) [`9b99b08`](https://github.com/ivov/lisette/commit/9b99b08ae61f666d8437e9eedad6b454dc83f118)
- fix: ship per-target stdlib typedefs [#291](https://github.com/ivov/lisette/pull/291) [`8f635cc`](https://github.com/ivov/lisette/commit/8f635cceae09fb0bf47100b46c0adfa9b3276b90)

### Internals

- ci: fix pr title trigger [#292](https://github.com/ivov/lisette/pull/292) [`40e55b3`](https://github.com/ivov/lisette/commit/40e55b32fa028597a3427b78340b0497153bf40c)
- refactor: consolidate checker definitions and walkers [#290](https://github.com/ivov/lisette/pull/290) [`c895586`](https://github.com/ivov/lisette/commit/c8955865b2c1cf1330f3229ef85edff045f4a0fa)
- refactor: thread target argument through stdlib typedef lookups [#289](https://github.com/ivov/lisette/pull/289) [`0b7570c`](https://github.com/ivov/lisette/commit/0b7570c7a767ff1b577adc67dc984277b279d9c5)
- refactor: consolidate checker cursor and scope setup [#287](https://github.com/ivov/lisette/pull/287) [`ce653c9`](https://github.com/ivov/lisette/commit/ce653c9bf32e618458ba737f3d56bc29e6a6439a)


## [0.1.25](https://github.com/ivov/lisette/compare/lisette-v0.1.24...lisette-v0.1.25) - 2026-05-03

### Features

- feat: add nilable_param bindgen override [#273](https://github.com/ivov/lisette/pull/273) [`b54a42d`](https://github.com/ivov/lisette/commit/b54a42df5e6968e8392639aae9d7da221260a74f)
- feat: lift ban on userland unknown [#270](https://github.com/ivov/lisette/pull/270) [`dc69354`](https://github.com/ivov/lisette/commit/dc693542dcfa70ca75a44ff704f935c5862902e6)
- feat: revamp CLI surface [#265](https://github.com/ivov/lisette/pull/265) [`100a91b`](https://github.com/ivov/lisette/commit/100a91b5ce81faca24ebb1813155e6b0a5446fe2)
- feat: add beginner-friendly diagnostics [#263](https://github.com/ivov/lisette/pull/263) [`063a155`](https://github.com/ivov/lisette/commit/063a1550301372100814cdc416f74bd40cef26e9)

### Fixes

- fix: propagate expected type through generic positions [#286](https://github.com/ivov/lisette/pull/286) [`9777eec`](https://github.com/ivov/lisette/commit/9777eec86c5fc3d3b636f6820f5b7cadcc561d8c)
- fix: bridge option<T> backed by go *T across reads and writes [#284](https://github.com/ivov/lisette/pull/284) [`cebbe84`](https://github.com/ivov/lisette/commit/cebbe84d52d4096d58061fae5b73b2f22f46867e)
- fix: show lsp completions through ref types [#282](https://github.com/ivov/lisette/pull/282) [`0b39743`](https://github.com/ivov/lisette/commit/0b39743312f9f4c67aa0345f5659c8fe1fad547b)
- fix: skip subpackage check for multi-module monorepo siblings [#280](https://github.com/ivov/lisette/pull/280) [`0a270b7`](https://github.com/ivov/lisette/commit/0a270b72c2ecbac4accc1d90d3751fcc8c02aa54)
- fix: lower paired Go errors as tuple of Option<error> [#279](https://github.com/ivov/lisette/pull/279) [`1393aaa`](https://github.com/ivov/lisette/commit/1393aaabf77b6309b6568c37bf443811530b1994)
- fix: tolerate transitive bindgen failures in lis add [#278](https://github.com/ivov/lisette/pull/278) [`fcad1a0`](https://github.com/ivov/lisette/commit/fcad1a0fdf8be16efe2a863df0a18ec8734f10b7)
- fix: inherit invocation cwd in lis run [#275](https://github.com/ivov/lisette/pull/275) [`fbe12d2`](https://github.com/ivov/lisette/commit/fbe12d25b1e32a175ffa80202ab4323b6d2e4d12)
- fix: hint unwrap for member access on Option/Result [#271](https://github.com/ivov/lisette/pull/271) [`cb8c6c0`](https://github.com/ivov/lisette/commit/cb8c6c0ee68a7c3cd028cd9739afe52a3d3dee51)
- fix: suppress cascading diagnostics for error type [#269](https://github.com/ivov/lisette/pull/269) [`7824122`](https://github.com/ivov/lisette/commit/7824122e0c7bd86d306618b7dbdc331ccf60fca7)
- fix: hint as-cast for numeric type mismatches [#267](https://github.com/ivov/lisette/pull/267) [`db3e352`](https://github.com/ivov/lisette/commit/db3e35225846952de3af0785276c40773306737a)
- fix: improve diagnostic for backticks outside attribute position [#264](https://github.com/ivov/lisette/pull/264) [`569e309`](https://github.com/ivov/lisette/commit/569e309926be460265508e2b881fa5956fcf016d)
- fix: stop double-wrapping callbacks bound to Go fn aliases [#261](https://github.com/ivov/lisette/pull/261) [`6b8894c`](https://github.com/ivov/lisette/commit/6b8894cb0674008e8c9feba41822c56154a22c96)

### Internals

- chore: parameterize stdlib typedef regen target [#285](https://github.com/ivov/lisette/pull/285) [`6eccca3`](https://github.com/ivov/lisette/commit/6eccca3954ce7597618ba7aa715ee1113a11e766)
- refactor: drop stale Nominal type uses in lsp [#283](https://github.com/ivov/lisette/pull/283) [`2dc196c`](https://github.com/ivov/lisette/commit/2dc196cb1baca598173aad871f6ef24d1b0f9f67)
- ci: pin bindgen target platform [#276](https://github.com/ivov/lisette/pull/276) [`62f22ea`](https://github.com/ivov/lisette/commit/62f22eabc46ea897d785f5ca55ce406cb2f10066)
- ci: detect stdlib typedef drift [#274](https://github.com/ivov/lisette/pull/274) [`67dbb9b`](https://github.com/ivov/lisette/commit/67dbb9bdafc51b2edd0c1f741ab8ea3979bc773d)
- chore: strip blank line above skipped-field comments in typedefs [#272](https://github.com/ivov/lisette/pull/272) [`81b4497`](https://github.com/ivov/lisette/commit/81b4497818d8a4fd1b104ed411446967df20ec0e)
- docs: refresh agents.md template [#268](https://github.com/ivov/lisette/pull/268) [`9e20b00`](https://github.com/ivov/lisette/commit/9e20b00f013cc9f5fde105e94402de181171ed75)
- ci: drop changelog tripwire from release gates [#266](https://github.com/ivov/lisette/pull/266) [`51d3ec3`](https://github.com/ivov/lisette/commit/51d3ec3cc430ffa31dbbf60ce16d64b639e2ebf7)


## [0.1.24](https://github.com/ivov/lisette/compare/lisette-v0.1.23...lisette-v0.1.24) - 2026-05-01

### Fixes

- fix: recognize alias of interface constraints in bindgen [#256](https://github.com/ivov/lisette/pull/256) [`4b897b2`](https://github.com/ivov/lisette/commit/4b897b2965d9e73001708108130d3429c3b36f33)
- fix: skip generated Go files when pruning orphans [#255](https://github.com/ivov/lisette/pull/255) [`fee93e5`](https://github.com/ivov/lisette/commit/fee93e53c7f20a75c2a6113699715cac9d92403e)
- fix: report tail-position return-value mismatches [#254](https://github.com/ivov/lisette/pull/254) [`47ada42`](https://github.com/ivov/lisette/commit/47ada42712c709f30d1021184c541e486afbdf99)
- fix: preserve substitution through generic alias peeling [#250](https://github.com/ivov/lisette/pull/250) [`3ad1ed2`](https://github.com/ivov/lisette/commit/3ad1ed23cb02d8459e58416aca162dbf422fd5ca)
- fix: preserve comment placement in formatter [#247](https://github.com/ivov/lisette/pull/247) [`d2b4ca2`](https://github.com/ivov/lisette/commit/d2b4ca2ee109ac71a2f07fb467594236d07ced44)

### Internals

- refactor: clean up diagnostics taxonomy [#260](https://github.com/ivov/lisette/pull/260) [`608b213`](https://github.com/ivov/lisette/commit/608b2136b2ad799405c86fb3267b13b85b56f2f7)
- ci: skip release gates on release-plz tmp branches [#259](https://github.com/ivov/lisette/pull/259) [`23678d4`](https://github.com/ivov/lisette/commit/23678d47a306c957c225fba745f3b513485cf8c5)
- test: refresh snapshots [#258](https://github.com/ivov/lisette/pull/258) [`57060a4`](https://github.com/ivov/lisette/commit/57060a413d59994c0a58e32a32d1dc1fa2df1fcb)
- test: make discarded value tails explicit in lint fixtures [#253](https://github.com/ivov/lisette/pull/253) [`d6cec38`](https://github.com/ivov/lisette/commit/d6cec38ca318c23778ee5e055debf504bd847127)
- chore: rebuild playground against ab8933d [#249](https://github.com/ivov/lisette/pull/249) [`c28b2a2`](https://github.com/ivov/lisette/commit/c28b2a24e7781c142d19a7225fd698f8c90e7ee2)
- ci: parallelize checks and reorganize e2e tests [#248](https://github.com/ivov/lisette/pull/248) [`ab8933d`](https://github.com/ivov/lisette/commit/ab8933d6431c391bda59dcfeb4539130eaa73180)
- ci: skip regen step when release-plz returns no PR [#246](https://github.com/ivov/lisette/pull/246) [`a11466e`](https://github.com/ivov/lisette/commit/a11466ebe80507608852c5cd225e79a97dc7655f)
- ci: fix release-publish iteration on workspace crates [#245](https://github.com/ivov/lisette/pull/245) [`3a3ab02`](https://github.com/ivov/lisette/commit/3a3ab0215942b344a7bfc4882c74db74dd4f8d1a)


## [0.1.23](https://github.com/ivov/lisette/compare/lisette-v0.1.22...lisette-v0.1.23) - 2026-04-30

### Features

- feat: recognize named-interface bounds in bindgen generics [#224](https://github.com/ivov/lisette/pull/224) [`6a41b27`](https://github.com/ivov/lisette/commit/6a41b272cf3ff55d777dc2a4ac87cd68a888d407)

### Fixes

- fix: lsp completion for built-in prelude types [#240](https://github.com/ivov/lisette/pull/240) [`abe54cb`](https://github.com/ivov/lisette/commit/abe54cbd76151c65776cb86bb5e6601a7114cf0c)
- fix: skip arrays in bindgen [#244](https://github.com/ivov/lisette/pull/244) [`7f9ce5c`](https://github.com/ivov/lisette/commit/7f9ce5c105a34dbabebe4bd521900938f0193ff8)
- fix: keep struct-field comments on their own line [#243](https://github.com/ivov/lisette/pull/243) [`8add90c`](https://github.com/ivov/lisette/commit/8add90cbdacff26c82b60ab54329f3518c83a4de)
- fix: preserve underscores in go-imported member names [#242](https://github.com/ivov/lisette/pull/242) [`d10f4ef`](https://github.com/ivov/lisette/commit/d10f4ef6ae8e05addc74b536a40ce833c159f18c)
- fix: preserve comments between method chain segments [#234](https://github.com/ivov/lisette/pull/234) [`ed4e502`](https://github.com/ivov/lisette/commit/ed4e502f136bd540c36d2ec5706fffa54ecc2f7b)
- fix: name unhinted type vars without panicking [#239](https://github.com/ivov/lisette/pull/239) [`4153114`](https://github.com/ivov/lisette/commit/4153114477b107932c1f27dfe67af1b9633abc1f)
- fix: emit pub on exported go constants in typedefs [#231](https://github.com/ivov/lisette/pull/231) [`8fec935`](https://github.com/ivov/lisette/commit/8fec93520915dfacf9f91d2d21f92c73cbea27c9)
- fix: detect colliding go imports at emit time [#230](https://github.com/ivov/lisette/pull/230) [`e13c215`](https://github.com/ivov/lisette/commit/e13c2158a5b9f44d3c9f1458b6cf54e42e2fa024)
- fix: render unreachable unexported go types as unknown [#229](https://github.com/ivov/lisette/pull/229) [`c3bd761`](https://github.com/ivov/lisette/commit/c3bd761ef54e1262cdad0b79387a3eddca3f5060)
- fix: reject unknown vs concrete inside invariant generic positions [#228](https://github.com/ivov/lisette/pull/228) [`91bddaa`](https://github.com/ivov/lisette/commit/91bddaa055290a754fbf565c39a787ad119668ab)
- fix: pascalcase exported go names [#227](https://github.com/ivov/lisette/pull/227) [`d91785e`](https://github.com/ivov/lisette/commit/d91785eb0d0aee9a0ee49914b2b11dcea20c5e06)
- fix: allow assignment to pub var through import alias [#225](https://github.com/ivov/lisette/pull/225) [`2df0d3e`](https://github.com/ivov/lisette/commit/2df0d3ece32e17bd57321c507429d93145cc981a)

### Internals

- perf: run bindgen once per module [#241](https://github.com/ivov/lisette/pull/241) [`130908d`](https://github.com/ivov/lisette/commit/130908d0eed93c3a12a78b2650d6a34ff82a93fd)
- ci: bot-author regen and restore upcoming heading [#237](https://github.com/ivov/lisette/pull/237) [`323e2b4`](https://github.com/ivov/lisette/commit/323e2b4b60754a2219eb807bc84453a6a99dddcf)
- ci: include off-crate commits in release changelog [#235](https://github.com/ivov/lisette/pull/235) [`804e691`](https://github.com/ivov/lisette/commit/804e691359fcbb1174973b0f54b73fe60e940d48)
- ci: skip autogenerated release.yml in ratchet recipes [#222](https://github.com/ivov/lisette/pull/222) [`3e203c9`](https://github.com/ivov/lisette/commit/3e203c9e6600eb9179f130cb72502bb66eeba898)


## [0.1.22](https://github.com/ivov/lisette/compare/lisette-v0.1.21...lisette-v0.1.22) - 2026-04-28

### Features

- feat: multi-line string literals [#208](https://github.com/ivov/lisette/pull/208) [`05127d9`](https://github.com/ivov/lisette/commit/05127d9af9a29c60eadde2b9856ec3cce6bd1179)
- feat: lift interface{} params to Ref<T> for reflection decoders [#219](https://github.com/ivov/lisette/pull/219) [`6f7b04a`](https://github.com/ivov/lisette/commit/6f7b04a4b6e0f00145c011dbe05609f5893fd67f)
- feat: silence unused_value on fluent-builder method returns [#218](https://github.com/ivov/lisette/pull/218) [`1266fde`](https://github.com/ivov/lisette/commit/1266fdebdfc8dc3fff6cbd0ae4de570c167852d7)
- feat: do not require trailing () in unit-context lambdas [#216](https://github.com/ivov/lisette/pull/216) [`49e44be`](https://github.com/ivov/lisette/commit/49e44be0bfc47578dd63a803694bb4a5dfa30fbb)
- feat: suggest go prefix for unprefixed declared go deps [#215](https://github.com/ivov/lisette/pull/215) [`490709e`](https://github.com/ivov/lisette/commit/490709ef90048cc525c014bea04e20a4048bd744)
- feat: zero-fill spread [#210](https://github.com/ivov/lisette/pull/210) [`9681887`](https://github.com/ivov/lisette/commit/9681887c997b4c3d6e63e4107d883294edf3e679)
- feat: support sql.Scanner and driver.Valuer on option [#206](https://github.com/ivov/lisette/pull/206) [`6091db8`](https://github.com/ivov/lisette/commit/6091db8e03b00bb0d765f52586a483c9da29a8de)

### Fixes

- fix: alias single-segment paths colliding with longer external paths [#217](https://github.com/ivov/lisette/pull/217) [`efd89d3`](https://github.com/ivov/lisette/commit/efd89d330115c0a3dbab95b8c30562d74f7973b9)
- fix: alias bindgen imports that collide on package name [#212](https://github.com/ivov/lisette/pull/212) [`fbf4f74`](https://github.com/ivov/lisette/commit/fbf4f746c9b0e45f78bd362f8674b69b01a1ce8b)
- fix: bind variadic interface methods to VarArgs [#211](https://github.com/ivov/lisette/pull/211) [`500865b`](https://github.com/ivov/lisette/commit/500865be30ad6b3c33a16c66bcd3b965c7a30375)
- fix: avoid cloning lhs on compound assign with invalid target [#209](https://github.com/ivov/lisette/pull/209) [`e481af2`](https://github.com/ivov/lisette/commit/e481af2e5562e96cbb788b696aec5b600407eb30)

### Internals

- ci: unpin release.yml so cargo-dist can regenerate it [#221](https://github.com/ivov/lisette/pull/221) [`b81058f`](https://github.com/ivov/lisette/commit/b81058f85509d5e12ded66085af309464851e45e)
- ci: pin workflow actions to immutable SHAs [#220](https://github.com/ivov/lisette/pull/220) [`30c05ea`](https://github.com/ivov/lisette/commit/30c05ead8613c3435c79da9bc27023adc8b17650)


## [0.1.21](https://github.com/ivov/lisette/compare/lisette-v0.1.20...lisette-v0.1.21) - 2026-04-26

### Features

- feat: add min and max prelude builtins [#200](https://github.com/ivov/lisette/pull/200) [`4c3d8d5`](https://github.com/ivov/lisette/commit/4c3d8d5125f3ac875f685ab7feab93166099980f)
- feat: forbid shadowing prelude functions [#199](https://github.com/ivov/lisette/pull/199) [`f908124`](https://github.com/ivov/lisette/commit/f9081241ca2fdff0ec0337820aa59090295ba633)
- feat: recognize M ~map[K]V as type-parameter shape [#198](https://github.com/ivov/lisette/pull/198) [`b22621e`](https://github.com/ivov/lisette/commit/b22621e2e44b9d7b661e624f2c9337a3d387016e)
- feat: support Comparable and cmp.Ordered as type-parameter bounds [#197](https://github.com/ivov/lisette/pull/197) [`e762d8c`](https://github.com/ivov/lisette/commit/e762d8c659f610b1f947b58c775037daf29e564a)
- feat: reject String/GoString impl methods with wrong signature [#191](https://github.com/ivov/lisette/pull/191) [`4097a1b`](https://github.com/ivov/lisette/commit/4097a1b8cd6fad1799edd0aaec6af83824aeaff7)

### Fixes

- fix: alias transparency with generics [#203](https://github.com/ivov/lisette/pull/203) [`5b10e59`](https://github.com/ivov/lisette/commit/5b10e5927827738666e048d0f7a4c23a156b149e)
- fix: option-wrap nilable go fn-typed struct fields [#201](https://github.com/ivov/lisette/pull/201) [`1ce66e0`](https://github.com/ivov/lisette/commit/1ce66e039a599565fe95daedaba2e6dc4395d16f)
- fix: emit address-of for option fields at go struct literals [#196](https://github.com/ivov/lisette/pull/196) [`8958143`](https://github.com/ivov/lisette/commit/8958143ac567c75d14fa17eb4104a576a1b81e79)
- fix: convert fn values to match prelude callback abi [#194](https://github.com/ivov/lisette/pull/194) [`18d093b`](https://github.com/ivov/lisette/commit/18d093bf81c7503dc4aebd819d80e1e381257e21)
- fix: preserve fn-alias type on let-bound lambdas [#192](https://github.com/ivov/lisette/pull/192) [`a931695`](https://github.com/ivov/lisette/commit/a93169581c6611c4674f4ef05334d9b7ea02f8fc)
- fix: avoid unused go bindings in select-recv and while-let [#189](https://github.com/ivov/lisette/pull/189) [`7be8550`](https://github.com/ivov/lisette/commit/7be8550fda99cb3b75227aa331c64b41b058459e)
- fix: use %p for func-typed fields in auto-stringers [#188](https://github.com/ivov/lisette/pull/188) [`6331009`](https://github.com/ivov/lisette/commit/633100914497636b78e55ee57f76c6f0a6fc11cd)
- fix: do not lower-classify prelude-fn callees [#186](https://github.com/ivov/lisette/pull/186) [`8ad9926`](https://github.com/ivov/lisette/commit/8ad992603b33817b773eae9221ab2ab94a6e428f)

### Internals

- ci: add emit-runtime suite and restructure release gates [#185](https://github.com/ivov/lisette/pull/185) [`02f6e09`](https://github.com/ivov/lisette/commit/02f6e0951415d370cadfedd0d87cde2a81fb4de4)


## [0.1.20](https://github.com/ivov/lisette/compare/lisette-v0.1.19...lisette-v0.1.20) - 2026-04-25

### Features

- feat: add sentinel-int hint and lower any nilable err type [`c11e1de`](https://github.com/ivov/lisette/commit/c11e1de139756c1a324e9dd345a4bc05c6e6ca12)
- feat: add lis sync to reconcile manifest with source [#183](https://github.com/ivov/lisette/pull/183) [`3d694a8`](https://github.com/ivov/lisette/commit/3d694a844817a96e53bdccc273d88d26cfe40000)
- feat: introduce raw string literals [#179](https://github.com/ivov/lisette/pull/179) [`4dcd1cb`](https://github.com/ivov/lisette/commit/4dcd1cbefbefb786ea4d8342c25a7d5802adbd2e)

### Fixes

- fix: normalize string escapes when comparing patterns [#182](https://github.com/ivov/lisette/pull/182) [`22b0157`](https://github.com/ivov/lisette/commit/22b015769cd4fe1ab068b40624462adf295502ad)
- fix: harden go interface dispatch for user impl methods [#175](https://github.com/ivov/lisette/pull/175) [`9194ef5`](https://github.com/ivov/lisette/commit/9194ef52825ca3b47a02bf1bba8e501c666e5e1a)

### Internals

- refactor: lower wrapping types to go-native abi at function boundaries [#184](https://github.com/ivov/lisette/pull/184) [`541e21d`](https://github.com/ivov/lisette/commit/541e21dfd9d15cb7c50dbbe8fe72e19efc4dc205)
- docs: surface lis lsp in help and quickstart [#181](https://github.com/ivov/lisette/pull/181) [`61da796`](https://github.com/ivov/lisette/commit/61da796c876ff1b9dfacd07229f7061d638099bd)
- docs: add prebuilt install path [#174](https://github.com/ivov/lisette/pull/174) [`65fd842`](https://github.com/ivov/lisette/commit/65fd8421d7b139346b5ed6ba96fe8014afa9374f)


## [0.1.19](https://github.com/ivov/lisette/compare/lisette-v0.1.18...lisette-v0.1.19) - 2026-04-24

### Fixes

- fix: place enum constructors beside their enum definition [#172](https://github.com/ivov/lisette/pull/172) [`e367406`](https://github.com/ivov/lisette/commit/e3674063d070d130d53be9b43525d4a7fcd41b86)
- fix: suppress auto-stringer when user method uses Go casing [#171](https://github.com/ivov/lisette/pull/171) [`6c4bb49`](https://github.com/ivov/lisette/commit/6c4bb490bd5402b82677743e8dff28d45e0af5cc)

### Internals

- refactor: prep parallel semantics [#170](https://github.com/ivov/lisette/pull/170) [`54a2a0c`](https://github.com/ivov/lisette/commit/54a2a0cf07d34f1f9bea6205fb963114351790a1)
- ci: ship prebuilt binaries [#165](https://github.com/ivov/lisette/pull/165) [`a11eda1`](https://github.com/ivov/lisette/commit/a11eda1696aa2e0c9b3e7cc311d8031125a17529)
- ci: rename release.yml to release-plz.yml [`92c3ba7`](https://github.com/ivov/lisette/commit/92c3ba7f4da9b90f66045cccea47d0bf73bc1167)


## [0.1.18](https://github.com/ivov/lisette/compare/lisette-v0.1.17...lisette-v0.1.18) - 2026-04-23

### Fixes

- fix: bolster misuse diagnostics [#164](https://github.com/ivov/lisette/pull/164) [`11c86eb`](https://github.com/ivov/lisette/commit/11c86eb1c0c4b3f6d8189bf5eb147fafcfd3f51f)
- fix: align const semantics with Go [#162](https://github.com/ivov/lisette/pull/162) [`db32264`](https://github.com/ivov/lisette/commit/db32264e14e1bb9748c5c597192abe316fb4e741)

### Internals

- refactor: overhaul type representation and inference state [#161](https://github.com/ivov/lisette/pull/161) [`8468519`](https://github.com/ivov/lisette/commit/84685195a0e777ae01835d68969eb11c69516a6a)
- refactor: consolidate emit coercions and decision walkers [#157](https://github.com/ivov/lisette/pull/157) [`ed1cf48`](https://github.com/ivov/lisette/commit/ed1cf48f37b7f8c33f79bc660c636306d1fea27c)


## [0.1.17](https://github.com/ivov/lisette/compare/lisette-v0.1.16...lisette-v0.1.17) - 2026-04-21

### Fixes

- fix: auto-address struct literal receivers for ref methods [#156](https://github.com/ivov/lisette/pull/156) [`4f4f065`](https://github.com/ivov/lisette/commit/4f4f065484795310e901c29c6b47eb45a503d2a3)
- fix: always break multi-step pipelines [#147](https://github.com/ivov/lisette/pull/147) [`fbcf877`](https://github.com/ivov/lisette/commit/fbcf877c419749bcec9ba85822ae7e3d8a4af0e5)
- fix: omit match label when all guarded arms diverge [#155](https://github.com/ivov/lisette/pull/155) [`0b61fd6`](https://github.com/ivov/lisette/commit/0b61fd6dff511fe7d1bcdc60c3cb8e5cee40c417)
- fix: reset emit scope between impl methods to prevent name leak [#154](https://github.com/ivov/lisette/pull/154) [`259a32c`](https://github.com/ivov/lisette/commit/259a32c9498c4323f1259ffbcd4fd1fe2b165488)
- fix: reject bare record struct names used as values [#153](https://github.com/ivov/lisette/pull/153) [`a057965`](https://github.com/ivov/lisette/commit/a0579651d6ed5219b4f5b1d83cc55fd146aec978)

### Internals

- refactor: simplify emit layer readability and structure [#151](https://github.com/ivov/lisette/pull/151) [`4dc768e`](https://github.com/ivov/lisette/commit/4dc768ef45a196f1d9f532f95856d15b0e7f582f)


## [0.1.16](https://github.com/ivov/lisette/compare/lisette-v0.1.15...lisette-v0.1.16) - 2026-04-20

### Features

- feat: as pattern bindings [#145](https://github.com/ivov/lisette/pull/145) [`4688fd6`](https://github.com/ivov/lisette/commit/4688fd67f6a774fa4857a088a90825f70b8175ae)

### Fixes

- fix: guard else-strip against duplicate var declarations [`6a73446`](https://github.com/ivov/lisette/commit/6a7344659e06543b67f1418c3eb377fa97302b3b)
- fix: avoid duplicate var declarations in interface match arms [`c601bf9`](https://github.com/ivov/lisette/commit/c601bf9b341ddb0203c6683cbb50ee7be34d0da5)
- fix: emit explicit guard failure in type switch chain case bodies [`199cdbc`](https://github.com/ivov/lisette/commit/199cdbcf3120628eddc3c8151a70a0a81eefee9d)
- fix: emit type switch for or-pattern on interface with field checks [`d8352ca`](https://github.com/ivov/lisette/commit/d8352ca9d2a060a474205c2e2776d43166069c62)
- fix: emit Go type switch case for or-pattern on interface [#143](https://github.com/ivov/lisette/pull/143) [`478d1bd`](https://github.com/ivov/lisette/commit/478d1bdb0417c37fab0cbc25535360e13ebc66dc)
- fix: emit type switch when matching on aliased go interface [#142](https://github.com/ivov/lisette/pull/142) [`97f7f5a`](https://github.com/ivov/lisette/commit/97f7f5a83f6118c33e01d4853947a2f6f3daaa16)

### Internals

- refactor: flatten guard else in type switch case bodies [`2351ae5`](https://github.com/ivov/lisette/commit/2351ae55fac9f85e78156721506109d5e1d43994)


## [0.1.15](https://github.com/ivov/lisette/compare/lisette-v0.1.14...lisette-v0.1.15) - 2026-04-19

### Fixes

- fix: emit Go type switch when matching on an interface type [#138](https://github.com/ivov/lisette/pull/138) [`9803025`](https://github.com/ivov/lisette/commit/9803025475bfd7efb70e91176784887a8387d023)


## [0.1.14](https://github.com/ivov/lisette/compare/lisette-v0.1.13...lisette-v0.1.14) - 2026-04-19

### Features

- feat: add ..expr spread argument syntax for variadic calls [#124](https://github.com/ivov/lisette/pull/124) [`8348b5d`](https://github.com/ivov/lisette/commit/8348b5dab0dc8b2685271796beacc8dafa899a71)
- feat: add never_return bindgen override for os.Exit and log.Fatal* [`1f78da7`](https://github.com/ivov/lisette/commit/1f78da7bef130afbc264daa7344179e76bc80199)

### Fixes

- fix: embed external config in bindgen binary as default [#136](https://github.com/ivov/lisette/pull/136) [`ef30543`](https://github.com/ivov/lisette/commit/ef305432fc7893da03cbf4e480263db3fd0f08c2)
- fix: unit-body lambda emits nil [#135](https://github.com/ivov/lisette/pull/135) [`ceb7c21`](https://github.com/ivov/lisette/commit/ceb7c2137d21cdf5d53373567381bed1b420d651)
- fix: keep transitive go imports whose package name differs from path [#134](https://github.com/ivov/lisette/pull/134) [`9843014`](https://github.com/ivov/lisette/commit/9843014edb72cbf47a6f8f80b5e9561e8873cee6)
- fix: peel type aliases in interface and field checks [#133](https://github.com/ivov/lisette/pull/133) [`3245d95`](https://github.com/ivov/lisette/commit/3245d95be8b8a5e2985b5d1d02c406deab847db9)
- fix: off-by-one in struct-literal lookahead skipped empty {} [#132](https://github.com/ivov/lisette/pull/132) [`f419749`](https://github.com/ivov/lisette/commit/f4197492391b1bec1dcafedaf9c32ff96e4470a3)
- fix: support building from source on windows [#130](https://github.com/ivov/lisette/pull/130) [`35c0437`](https://github.com/ivov/lisette/commit/35c04379bf2f4a527ab6d4972ac09af2fe8a2503)

### Internals

- ci: sort changelog commits by timestamp [`f7fdc64`](https://github.com/ivov/lisette/commit/f7fdc64a18a38ff1b391253ce49313f3f7d7cfbb)


## [0.1.13](https://github.com/ivov/lisette/compare/lisette-v0.1.12...lisette-v0.1.13) - 2026-04-18

### Features

- feat: add byte_at and rune_at to string [#123](https://github.com/ivov/lisette/pull/123) [`c2188a3`](https://github.com/ivov/lisette/commit/c2188a3aa29f7f15595c50d7aedf35a1f152a2e3)

### Fixes

- fix: allow closures returning concrete types as Go function aliases [`96b5a31`](https://github.com/ivov/lisette/commit/96b5a3122c85c542176ef7303c63ea70901145cf)
- fix: reverse commit order in changelog template [`9bb906a`](https://github.com/ivov/lisette/commit/9bb906a5dade4e66583177c6011f84fffa374974)
- fix: classify nullable Go function aliases as NullableReturn [`d2fd7f6`](https://github.com/ivov/lisette/commit/d2fd7f61022c66aad3cbf755849162c61d96bd1f)
- fix: desugar pipeline operator inside slice literals [`198bfaa`](https://github.com/ivov/lisette/commit/198bfaacfd2b644ad7785fcecc9488669c673e58)
- fix: preserve Go interface and alias types in match-arm tuple slots [`d73fdbe`](https://github.com/ivov/lisette/commit/d73fdbe6ae6fe076a6a8fe94799443f0d98a5800)
- fix: treat .d.lis types as public in register_module [`95d5704`](https://github.com/ivov/lisette/commit/95d5704fefecc4c68dfff9bb42f835dc20004cf3)
- fix: preserve type alias names in emitter output [#122](https://github.com/ivov/lisette/pull/122) [`49a0817`](https://github.com/ivov/lisette/commit/49a081719deeb679dd247b68a984c218bb92705b)
- fix: don't flag wildcard as redundant in interface match [#121](https://github.com/ivov/lisette/pull/121) [`86dcafd`](https://github.com/ivov/lisette/commit/86dcafd04ab5217137ea5d888a919f46da30743c)
- fix: type os.Exit and log.Fatal* as Never [#120](https://github.com/ivov/lisette/pull/120) [`7dd3e71`](https://github.com/ivov/lisette/commit/7dd3e71960ca51d1477f269d7b17e388f862f9b8)
- fix: widen panic parameter from string to Unknown [#117](https://github.com/ivov/lisette/pull/117) [`489b2db`](https://github.com/ivov/lisette/commit/489b2db09a6ee71bb4a5904e0fb79f299b1fda1e)
- fix: formatter moves comments into impl, try, and recover blocks [#115](https://github.com/ivov/lisette/pull/115) [`b7d1f3a`](https://github.com/ivov/lisette/commit/b7d1f3a9508f1fd75eac2cdeaaf151ab6efc08dd)
- fix: emit value equality for Go sentinel patterns like Err(io.EOF) [#108](https://github.com/ivov/lisette/pull/108) [`bf3d0da`](https://github.com/ivov/lisette/commit/bf3d0dab4bd990c80b305453df2212edc51c4cb6)
- fix: use declared package name over path segment as Go qualifier [#106](https://github.com/ivov/lisette/pull/106) [`09a76f0`](https://github.com/ivov/lisette/commit/09a76f0be5ca203f98b3bbfe94dccdf6c7afc234)
- fix: emit break after switch in guarded match [#104](https://github.com/ivov/lisette/pull/104) [`1644ca0`](https://github.com/ivov/lisette/commit/1644ca04959b517743c299a025a0619d5cfa8a4f)
- fix: don't wrap named function type returns in Option [#103](https://github.com/ivov/lisette/pull/103) [`0e31195`](https://github.com/ivov/lisette/commit/0e311953357d3a7df4dac182dee7693e2bc7caa7)
- fix: value enum match arms and interface-slotted tuple returns [#101](https://github.com/ivov/lisette/pull/101) [`2791a57`](https://github.com/ivov/lisette/commit/2791a5720d8b42dc79d736f9e7d90925ce8304c7)

### Internals

- ci: open github issue on fuzz crash [`997f63c`](https://github.com/ivov/lisette/commit/997f63c4c42ba25fa9986b835e36c7712db9d4ab)
- docs: add Channel<()> signaling example to concurrency reference [#105](https://github.com/ivov/lisette/pull/105) [`1618bb3`](https://github.com/ivov/lisette/commit/1618bb302873008f3ec69c7af98330c107a22799)


## [0.1.12](https://github.com/ivov/lisette/compare/lisette-v0.1.11...lisette-v0.1.12) - 2026-04-15

### Fixes

- fix: synthesize Go interface adapters for Lisette impls [#92](https://github.com/ivov/lisette/pull/92) [`ccea037`](https://github.com/ivov/lisette/commit/ccea03769210d8995102686e58065710f7318d41)
- fix: emit missing imports for enum variant payload types [#83](https://github.com/ivov/lisette/pull/83) [`c663661`](https://github.com/ivov/lisette/commit/c6636612d7da8f5933f222484655bebc80750251)
- fix: regenerate missing Go typedefs before check/build/run [#88](https://github.com/ivov/lisette/pull/88) [`cc6912b`](https://github.com/ivov/lisette/commit/cc6912be7cd3ef069468d1b668c81d72dff58bcb)
- fix: emit named empty Go interfaces as Lisette interfaces [#86](https://github.com/ivov/lisette/pull/86) [`029bb6e`](https://github.com/ivov/lisette/commit/029bb6e55888f0ac59acc9293250e1a88f4ee9b8)

### Internals

- refactor: extract shared go output + finalize helpers [#91](https://github.com/ivov/lisette/pull/91) [`b4ceb49`](https://github.com/ivov/lisette/commit/b4ceb49c7914a926590fd2fd5b505f55e5238c02)
- docs: note that goland extension is available [#89](https://github.com/ivov/lisette/pull/89) [`bad3dee`](https://github.com/ivov/lisette/commit/bad3deea6fd89ddd38ba583f06822f78f7f92ecf)


## [0.1.11](https://github.com/ivov/lisette/compare/lisette-v0.1.10...lisette-v0.1.11) - 2026-04-14

### Fixes

- fix: emit unloadable stub when bindgen hits cgo type errors [`82d1022`](https://github.com/ivov/lisette/commit/82d10222af3d2788dd1d5292817e5a507a6b5a9d)
- fix: cap bindgen return-tuple arity at parser limit [`a599e19`](https://github.com/ivov/lisette/commit/a599e193875ea0718da2958750be0a263f5b58fa)
- fix: only translate invalid version errors pinned to user target [`76c0037`](https://github.com/ivov/lisette/commit/76c0037a584f22b1d9835e935d5a61b37397ec4d)
- fix: reject unparseable bindgen output before caching in lis add [`e6fbc1f`](https://github.com/ivov/lisette/commit/e6fbc1f34a7314561980f7007eae8e946d8c5ade)
- fix: emit opaque placeholder for skipped top-level types in bindgen [`e1ef036`](https://github.com/ivov/lisette/commit/e1ef036c88a6610e4ec3560cb8d5eb0fe746dc9b)
- fix: prune stale .go files from target on rebuild [#82](https://github.com/ivov/lisette/pull/82) [`25c1d58`](https://github.com/ivov/lisette/commit/25c1d5807f04c032d24376e400208dcebe3d01dd)
- fix: distinguish package-local Option/Result/Partial from prelude [`3342aa8`](https://github.com/ivov/lisette/commit/3342aa8360830474a035f70a58c3cb071cb6cccb)
- fix: stop prefixing commit hashes with v in lis add [`47196ec`](https://github.com/ivov/lisette/commit/47196ecf0bd4fb4a1bc932f2eae6b9b6db53d2d6)
- fix: preserve snake_case field name on ref receiver access [#80](https://github.com/ivov/lisette/pull/80) [`1fa6205`](https://github.com/ivov/lisette/commit/1fa6205d26c5ea94996091660f90caca6eb39842)
- fix: report missing repo segment in github.com module path [`00f297c`](https://github.com/ivov/lisette/commit/00f297c7f9bdf7b5738375705cb9bdce6c29fdab)

### Internals

- docs: mention goland in changelog [`56aaff5`](https://github.com/ivov/lisette/commit/56aaff581355f85cc29634d32f250bc48fda6198)


## [0.1.10](https://github.com/ivov/lisette/compare/lisette-v0.1.9...lisette-v0.1.10) - 2026-04-14

### Features

- feat: goland support [#76](https://github.com/ivov/lisette/pull/76) [`59ef661`](https://github.com/ivov/lisette/commit/59ef6616272b29483f5ef5edfd6edac159c1176d)

### Fixes

- fix: accept \a \b \f \v escape sequences in string and rune literals [#73](https://github.com/ivov/lisette/pull/73) [`7b7d7ce`](https://github.com/ivov/lisette/commit/7b7d7ce4d8bd8b8d5ae1c8dc828fcc4a5377dee5)
- fix: default Go import alias to declared package name [#72](https://github.com/ivov/lisette/pull/72) [`af71eca`](https://github.com/ivov/lisette/commit/af71ecacc5fbe85ec02851aa12244be3202f6b59)

### Internals

- docs: mention goland in homepage [`834c1d3`](https://github.com/ivov/lisette/commit/834c1d31e734012da93f77af18f851376ce12b39)
- chore: adjust release PR title [`c692dd8`](https://github.com/ivov/lisette/commit/c692dd8360055dd6950f5a0756985c226df6d493)
- chore: simplify release PR body template [#75](https://github.com/ivov/lisette/pull/75) [`bd2fd9b`](https://github.com/ivov/lisette/commit/bd2fd9b1083b4237838de1901d99a03517a6445c)


## [0.1.9](https://github.com/ivov/lisette/compare/lisette-v0.1.8...lisette-v0.1.9) - 2026-04-13

### Fixes

- fix: reject static method called on an instance [#69](https://github.com/ivov/lisette/pull/69) [`efacd5f`](https://github.com/ivov/lisette/commit/efacd5f42a9f349806c7fd2c8096abe017ebebe7)
- fix: erase self-referential bounds on interface type parameters [#68](https://github.com/ivov/lisette/pull/68) [`a92f8df`](https://github.com/ivov/lisette/commit/a92f8df96afa360f1b5fb3ee3450b30f44d94379)
- fix: allow type alias to fn as type conversion [#65](https://github.com/ivov/lisette/pull/65) [`b806427`](https://github.com/ivov/lisette/commit/b806427096288fc2b39051eae4aaa7e518c06298)
- fix: harden lis add command [#64](https://github.com/ivov/lisette/pull/64) [`f8df4fb`](https://github.com/ivov/lisette/commit/f8df4fb9a35c01d5ec4f00d8345cfa0bde464a50)
- fix: integer literal edge cases and unicode escape validation [`3b7a2b9`](https://github.com/ivov/lisette/commit/3b7a2b9ca650984bf2547ebc8c24a72f51a7abd5)
- fix: skip bindgen exports referencing internal package types [#59](https://github.com/ivov/lisette/pull/59) [`3956c00`](https://github.com/ivov/lisette/commit/3956c00b34c3aa3c03f9d1995d7ffd0d87128140)

### Internals

- docs: note Zed extension is available [`e97d75c`](https://github.com/ivov/lisette/commit/e97d75c17fcd3c0173ebd9c82fd8d85422227057)
- ci: drop wasm32-wasip2 target from rust-toolchain.toml [`22b4a06`](https://github.com/ivov/lisette/commit/22b4a0648de9ad0acc5dedb0b55e826a51f73a2b)
- ci: add wasm32-wasip2 target for zed extension build [`f80e651`](https://github.com/ivov/lisette/commit/f80e651a1880267d271d6e8a11748ea416696c93)
- chore: symlink license into zed extension folder [`f98a844`](https://github.com/ivov/lisette/commit/f98a844ef3f4b63108d4c97f3a62d8dd4b032c16)
- ci: rename publish job to cover Go modules [`e65bb69`](https://github.com/ivov/lisette/commit/e65bb69b012132eaf1649fd1756d6705a1ba7bc1)
- chore: normalize changelog and fix template format [`e51e64e`](https://github.com/ivov/lisette/commit/e51e64e8aa9abcce40a2a5f52a34eb590acf5aa8)


## [0.1.8](https://github.com/ivov/lisette/compare/lisette-v0.1.7...lisette-v0.1.8) - 2026-04-12

### Features

- feat: groundwork for lis add command [#55](https://github.com/ivov/lisette/pull/55) [`e4a15e7`](https://github.com/ivov/lisette/commit/e4a15e7a4937ad498d21f67a20b0e86f1e717596)

### Fixes

- fix: reject relative-path imports with clear diagnostic [#58](https://github.com/ivov/lisette/pull/58) [`21389f0`](https://github.com/ivov/lisette/commit/21389f0264e60da9d7dcf8eb6d8398bd2c82c810)
- fix: register impl blocks after sibling-file type definitions [#57](https://github.com/ivov/lisette/pull/57) [`85a0d5f`](https://github.com/ivov/lisette/commit/85a0d5fe72f1c226fe8a59eacb33c2d7a9667359)

### Internals

- chore: render changelog as flat list of all commits [`08d6a72`](https://github.com/ivov/lisette/commit/08d6a72e6f83d97b1a9e531b639554432f7eefde)
- refactor: reorganize deps crate [`09beac3`](https://github.com/ivov/lisette/commit/09beac374f09f4766d67598a203d41eabf8a70bd)
- refactor: simplify bindgen invocation [`262cc20`](https://github.com/ivov/lisette/commit/262cc20c20cad53d61415b0538f4cf9be7a65dc2)
- refactor: simplify typedef resolver [#50](https://github.com/ivov/lisette/pull/50) [`07a7a45`](https://github.com/ivov/lisette/commit/07a7a453b2deeef6660a5e2f56f66801af3012bc)


## [0.1.7](https://github.com/ivov/lisette/compare/lisette-v0.1.6...lisette-v0.1.7) - 2026-04-11

### Features

- feat: publish bindgen as a Go module [#47](https://github.com/ivov/lisette/pull/47) [`0c2b480`](https://github.com/ivov/lisette/commit/0c2b4800bad2933c9832106963dc77c629c39138)
- feat: compiler awareness of third-party Go deps [#44](https://github.com/ivov/lisette/pull/44) [`88ff1a6`](https://github.com/ivov/lisette/commit/88ff1a6acf3d535eda6b21f178861a0bb51160dd)

### Fixes

- fix: validate type parameter bounds on type definitions [#43](https://github.com/ivov/lisette/pull/43) [`0191647`](https://github.com/ivov/lisette/commit/0191647e20a5f19d3b0b2782992b8f56ee3d5a23)
- fix: use program::Visibility in fuzz infer target [`41ca5bb`](https://github.com/ivov/lisette/commit/41ca5bb2b796ddd30bd9f46b475da034dc1e3ee2)
- fix: resolve Forall gracefully and add registration to fuzz target [`480ca6e`](https://github.com/ivov/lisette/commit/480ca6e32810d9e6b002a387a14face4934cd8c2)

### Internals

- chore: include license file in published crates [#48](https://github.com/ivov/lisette/pull/48) [`e7a6205`](https://github.com/ivov/lisette/commit/e7a62053f6f34f41a68a679286cab1f63fcfbbf7)
- chore: update fuzz lockfile versions to v0.1.6 [`1423dca`](https://github.com/ivov/lisette/commit/1423dcab49b4ee15ad9b8b82177f38d8243984d3)


## [0.1.6](https://github.com/ivov/lisette/compare/lisette-v0.1.5...lisette-v0.1.6) - 2026-04-09

### Features

- feat: add `completions` CLI command [#39](https://github.com/ivov/lisette/pull/39) [`907b630`](https://github.com/ivov/lisette/commit/907b6304d904e306a88118a9d951a3c76e0e5fa2)

### Fixes

- fix: deduplicate diagnostics for const type annotations [`09f7d2c`](https://github.com/ivov/lisette/commit/09f7d2c536f21be76bd4cd5ec62783ce966f5d5b)
- fix: deduplicate diagnostics for function signature annotations [`a5f70a7`](https://github.com/ivov/lisette/commit/a5f70a74302b335586a28715c7ac2f9f5980fd6c)
- fix: minor cli adjustments [#40](https://github.com/ivov/lisette/pull/40) [`ef2d431`](https://github.com/ivov/lisette/commit/ef2d4311d62b1195e67f6ba34b23ad6ddd033902)
- fix: resolve non-generic type aliases as qualifiers cross-module [#37](https://github.com/ivov/lisette/pull/37) [`1a4c743`](https://github.com/ivov/lisette/commit/1a4c7439fe1144fb08caf40d47bf7ee9a1df4d6d)

### Internals

- docs: add favicon [`f5ef52c`](https://github.com/ivov/lisette/commit/f5ef52c7ef7c6438ddfbafb33e7123d33cadff62)
- chore: exclude stdlib typedef bumps from changelog [`a55f520`](https://github.com/ivov/lisette/commit/a55f52030c35ec9e390d08e6324b6f98e9e59a14)
- ci: guard release comment calls against transient failures [`2b90fe0`](https://github.com/ivov/lisette/commit/2b90fe0ef3a37c606b85ab3bc8a712c5c348906d)
- ci: add issues write permission for release comments [`f4ed6b1`](https://github.com/ivov/lisette/commit/f4ed6b13484ff66be49eda84d46316ea9f0162e6)
- chore: auto-commit stdlib typedefs in regeneration recipe [`aebc6a2`](https://github.com/ivov/lisette/commit/aebc6a26edc7bfde3283b3a0ef55f2c37bb810b7)


## [0.1.5](https://github.com/ivov/lisette/compare/lisette-v0.1.4...lisette-v0.1.5) - 2026-04-08

### Features

- feat: add playground to docs site [#27](https://github.com/ivov/lisette/pull/27) [`d917711`](https://github.com/ivov/lisette/commit/d917711bd556bd6e8e747e4000ec2454686d42a7)

### Fixes

- fix: skip pattern analysis on import cycle [#34](https://github.com/ivov/lisette/pull/34) [`88eb7fa`](https://github.com/ivov/lisette/commit/88eb7fae5cf4ef71ee205722d16e7ab7c4d0039b)
- fix: interface subtype satisfaction through type variables [#31](https://github.com/ivov/lisette/pull/31) [`020c407`](https://github.com/ivov/lisette/commit/020c407a88e5556151afe173286fada1f26a1b8b)

### Internals

- ci: comment on closed issues in release workflow [`73143dc`](https://github.com/ivov/lisette/commit/73143dc4bb5a3936da2da82e25ec72b435250dd7)
- ci: skip check job on release-plz commits [`2497b62`](https://github.com/ivov/lisette/commit/2497b62e6531a9a201f1facc2df8e90c997ee3a4)


## [0.1.4](https://github.com/ivov/lisette/compare/lisette-v0.1.3...lisette-v0.1.4) - 2026-04-07

### Features

- feat(editors): add info for helix [#21](https://github.com/ivov/lisette/pull/21) [`7f9cd3c`](https://github.com/ivov/lisette/commit/7f9cd3c9ea2f6d2007f825e27e762d72a311d325)

### Fixes

- fix: skip auto-generated stringer on user string + goString [`cc45b35`](https://github.com/ivov/lisette/commit/cc45b35af73496476e5ed77e6b9f0809f962ccdb)
- fix: swap string method for go string method [#17](https://github.com/ivov/lisette/pull/17) [`891cf8d`](https://github.com/ivov/lisette/commit/891cf8d9c49d98b3c12156858fd6579a9e75fffc)
- fix: ice when calling generic type as function [#28](https://github.com/ivov/lisette/pull/28) [`02ec377`](https://github.com/ivov/lisette/commit/02ec377932aea690e949257f171a4e6b014dc15a)
- fix: support octal escape sequences [#22](https://github.com/ivov/lisette/pull/22) [`a9a5872`](https://github.com/ivov/lisette/commit/a9a5872374f9d582c2cd18c5585b95b2e2d02188)
- fix: add typo suggestions for CLI subcommands [#23](https://github.com/ivov/lisette/pull/23) [`befe96a`](https://github.com/ivov/lisette/commit/befe96aa284c41b3d55f2b18e22525980eaa24f4)

### Internals

- ci: comment on PRs included in a release [`04b5a82`](https://github.com/ivov/lisette/commit/04b5a8273a75079c500abb9d1fd15157413a043d)
- docs: update Zed extension PR link [`2f76686`](https://github.com/ivov/lisette/commit/2f76686f3bd4d54ca99303a8d5e20a3f1609e354)


## [0.1.3](https://github.com/ivov/lisette/compare/lisette-v0.1.2...lisette-v0.1.3) - 2026-04-06

### Features

- feat: add version override to bindgen stdlib command [`5e2cba4`](https://github.com/ivov/lisette/commit/5e2cba43fd3d76fa46508777618ea12c85ece83f)

### Fixes

- fix: add Partial<T, E> for non-exclusive (T, error) returns [#18](https://github.com/ivov/lisette/pull/18) [`9887612`](https://github.com/ivov/lisette/commit/98876122ecc5c7c4b72417233005c6088c6102c4)
- fix: make prelude variant name registration collision-safe [`0cc21aa`](https://github.com/ivov/lisette/commit/0cc21aa98fdf2256ef10f168d4f09ed6e6cb6565)
- fix: decouple diagnostic coloring from environment [#6](https://github.com/ivov/lisette/pull/6) [`b5164b3`](https://github.com/ivov/lisette/commit/b5164b398265a567605b5a7311248886d347dc74)
- fix: guard against stack overflow from chained postfix operators [`7d66c55`](https://github.com/ivov/lisette/commit/7d66c555ebe1ac6029f760c5adee063cac9c81cf)
- fix: wrap interface globals in Option when not provably non-nil [`2703398`](https://github.com/ivov/lisette/commit/270339884ed000af61225a2af297c6d3ce951025)
- fix: detect typed nils in Go interface wrapping [`7325047`](https://github.com/ivov/lisette/commit/73250472dbf48e4d527ba5f499794717e0759ed3)

### Internals

- chore: add pre-1.0 breaking changes policy [`9ccebaa`](https://github.com/ivov/lisette/commit/9ccebaa7a495beb8f5aaa7c739a51850981ef0c6)
- docs: note Zed extension is pending review [`f2cdfa3`](https://github.com/ivov/lisette/commit/f2cdfa3cc20224d8389668087d523ac21953e90f)
- refactor: replace DiscardedTailFact boolean with enum [`d7e9103`](https://github.com/ivov/lisette/commit/d7e91033ae2be001b029b2f310eb25af6d395243)
- chore: remove .cargo from gitignore [`a1836f4`](https://github.com/ivov/lisette/commit/a1836f40d5ada27db809193801ce5dddfdba92e7)
- chore: remove stale comment [`6e17d01`](https://github.com/ivov/lisette/commit/6e17d015aec8d6592538dff3235f75fd09137e0c)
- ci: add cargo-deny for dependency auditing [`a377264`](https://github.com/ivov/lisette/commit/a3772645d29f74173d2559134db5ad4491946fd0)
- ci: pin Rust toolchain via rust-toolchain.toml [`fb092e5`](https://github.com/ivov/lisette/commit/fb092e5fe245ce3efc7e09da393127c23ceffefb)
- chore: clean up changelog and release-plz config [`d8cd590`](https://github.com/ivov/lisette/commit/d8cd590c2390a65dc68a552c9ba4be9cfc917cea)
- chore: match nested files in lefthook format check glob [`b1afdcc`](https://github.com/ivov/lisette/commit/b1afdccee07aede687060517b7206527c58aa163)
- chore: regenerate stdlib typedefs [`b7324fb`](https://github.com/ivov/lisette/commit/b7324fb8bea0f1c9cd8feb642c6bff021569450d)


## [0.1.2](https://github.com/ivov/lisette/compare/lisette-v0.1.1...lisette-v0.1.2) - 2026-03-31

### Features

- feat: add quickstart link to CLI help and redirect page [`62ef1fe`](https://github.com/ivov/lisette/commit/62ef1fe5b53c90a51d4cae35b34d15e21a730c05)
- feat: show nil diagnostic for null, Nil, and undefined [`29f68a0`](https://github.com/ivov/lisette/commit/29f68a0ecef93afc3630c5939943a7765e062d1d)

### Fixes

- fix: fold Range sub-expressions in AstFolder [`2d357f1`](https://github.com/ivov/lisette/commit/2d357f179f8f4536b5bc723fad55b438dc2113cf)
- fix: prevent OOM by lowering max parser errors to 50 [`c123f33`](https://github.com/ivov/lisette/commit/c123f33fc5c674d96dff66f60622e9bb802b4059)
- fix: prevent subtraction overflow in span calculation [`b47b218`](https://github.com/ivov/lisette/commit/b47b2180bde5b112f6c2365c2f4ad94431c0e61c)
- fix: remove unnecessary borrow in nil diagnostic format [`7e576be`](https://github.com/ivov/lisette/commit/7e576beaee77f68f46093327941a05d0ad39ed31)
- fix: improve doc help text colors, examples, and description [`ac3554a`](https://github.com/ivov/lisette/commit/ac3554a6e7003271412ff3fe937aedacfb7d58cb)
- fix: lower parser max depth to 64 to prevent stack overflow [`1ab2b6c`](https://github.com/ivov/lisette/commit/1ab2b6cff453f6484dc504e5e09debcf8048b3f5)
- fix: lower parser max depth to prevent stack overflow under asan [`97ebe8b`](https://github.com/ivov/lisette/commit/97ebe8bd7a3473aae8febf7b023a8bef883763b4)

### Internals

- refactor: improve CLI help consistency and hide internal commands [`b0aa140`](https://github.com/ivov/lisette/commit/b0aa14063ef1117fa3feb8708ecd08b7348b0032)
- chore: update fuzz lockfile to workspace version 0.1.1 [`612b97c`](https://github.com/ivov/lisette/commit/612b97cf241f839a48461d6d1ba1e2cf6b73bc09)
- ci: enable changelog for main crate with cross-crate commits [`32d8819`](https://github.com/ivov/lisette/commit/32d8819407e7ce7f0bdf622258fcdb89d7509bb1)
- docs: open GitHub links in new tab and clean up repo URL [`809a73f`](https://github.com/ivov/lisette/commit/809a73f21e74349bce4b5a41276fdbd62b885736)
- ci: only create git tags and releases for main crate [`de15d96`](https://github.com/ivov/lisette/commit/de15d96e0dd75985da76d9cc9556572adda27191)
- docs: remove stray middot [`95589ab`](https://github.com/ivov/lisette/commit/95589ab87bea73c605d4559d54c1be95d109bc81)
- docs: trim unused font weights from Google Fonts request [`6b5c5f3`](https://github.com/ivov/lisette/commit/6b5c5f358431434fe47a4aca96807c7db810d0e8)
- docs: make homepage mobile-responsive [`b3c7dad`](https://github.com/ivov/lisette/commit/b3c7dad8b4676a6b9c810ce5587eb331718ea620)
- ci: restore release-plz prepare job and push trigger [`6789dab`](https://github.com/ivov/lisette/commit/6789dabb023746d54f60c94424f98cbe942600bf)


## [0.1.1](https://github.com/ivov/lisette/compare/lisette-v0.1.0...lisette-v0.1.1) - 2026-03-21

### Fixes

- fix: ensure complete go.sum before running go build [`316b799`](https://github.com/ivov/lisette/commit/316b7993cc2b7edbb9d23b6577f207d95dec1612)
- fix: resolve prelude path for crates.io packaging [`c8b0960`](https://github.com/ivov/lisette/commit/c8b09606eebc7ec01d9df1d75b6169f738e14a5d)

### Internals

- chore: bump version to 0.1.1 [`318e9a4`](https://github.com/ivov/lisette/commit/318e9a4093c8c47c87b9aa916a019bb066c317ff)
- chore: add readme path for crates.io [`95ecb00`](https://github.com/ivov/lisette/commit/95ecb009a8c174070a9e7a407facd406184bebb8)
- docs: fix neovim plugin installation instructions [`fa234a6`](https://github.com/ivov/lisette/commit/fa234a62c20b2b595d8c59895f709d4870554b95)
- chore: include bindgen go.mod in version sync check [`fce89ab`](https://github.com/ivov/lisette/commit/fce89ab29cdad0d12dc9727f45aa82bd146ee8dc)
- refactor: move go version to standalone file [`6d61563`](https://github.com/ivov/lisette/commit/6d61563c8686e761d8bb75ce7ddc038abd0a1f5a)
- chore: update zed extension grammar rev [`64004e2`](https://github.com/ivov/lisette/commit/64004e2d1b97c1e33ec3204ffb0d4028bef3c488)


## [0.1.0](https://github.com/ivov/lisette/compare/...lisette-v0.1.0) - 2026-03-21

### Features

- feat: initial release v0.1.0 [`a2fbd9d`](https://github.com/ivov/lisette/commit/a2fbd9d956ba38f52a456c5ad51da30e4bacdd1f)

