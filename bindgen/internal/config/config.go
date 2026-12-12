package config

import (
	"encoding/json"
	"os"
	"slices"
	"strings"
)

// Config holds bindgen configuration loaded from a bindgen JSON config file.
type Config struct {
	Overrides Overrides `json:"overrides"`
}

// Overrides holds all override configurations.
type Overrides struct {
	Lints LintOverrides `json:"lints"`
	Types TypeOverrides `json:"types"`
}

// LintOverrides holds lint-suppression overrides.
type LintOverrides struct {
	AllowUnusedResult map[string][]string `json:"allow_unused_result"`
	AllowUnusedValue  map[string][]string `json:"allow_unused_value"`
	DenyUnusedValue   map[string][]string `json:"deny_unused_value"`
}

// TypeOverrides holds type-conversion overrides.
type TypeOverrides struct {
	NilableReturn    map[string][]string            `json:"nilable_return"`
	NonNilableReturn map[string][]string            `json:"non_nilable_return"`
	NonNilableVar    map[string][]string            `json:"non_nilable_var"`
	BoolAsFlag       map[string][]string            `json:"bool_as_flag"`
	BoolAsPresence   map[string][]string            `json:"bool_as_presence"`
	DirectError      map[string][]string            `json:"direct_error"`
	NilableError     map[string][]string            `json:"nilable_error"`
	NeverReturn      map[string][]string            `json:"never_return"`
	PartialResult    map[string][]string            `json:"partial_result"`
	MutatesParam     map[string]map[string][]string `json:"mutates_param"`
	// NonMutatingParam declares read-only contracts, overriding inferred writes,
	// name heuristics, and mutates_param entries for the named parameters.
	NonMutatingParam map[string]map[string][]string `json:"non_mutating_param"`
	// MutatesReceiver curates receiver writes the SSA walk cannot see, as "Type.Method".
	MutatesReceiver map[string][]string `json:"mutates_receiver"`
	// NonMutatingReceiver curates receivers that do not write, as "Type.Method".
	NonMutatingReceiver map[string][]string `json:"non_mutating_receiver"`
	// ReturnsViewOf curates view aliasing the SSA result walk cannot see:
	// "<result>:<param>" for whole-value sharing, "<result>:[<param>]" for
	// element-level, "recv" for the receiver, an empty list for fresh.
	ReturnsViewOf map[string]map[string][]string `json:"returns_view_of"`
	// WritableReturn curates results callers write, stating the permission
	// without an aliasing claim, as "Type.Method".
	WritableReturn map[string][]string `json:"writable_return"`
	// NilableParam declares pointer/interface parameters that accept nil in Go
	// (e.g. `nil` means "use the default"), so they should be `Option<Ref<T>>`
	// instead of `Ref<T>`.
	NilableParam map[string]map[string][]string `json:"nilable_param"`
	// NilableCallbackParam does the same for the parameters of a function
	// type, by name or position, keyed by the symbol that holds the type.
	NilableCallbackParam map[string]map[string][]string `json:"nilable_callback_param"`
	// NilableCallbackReturn does the same as NilableReturn for a function type.
	NilableCallbackReturn map[string][]string `json:"nilable_callback_return"`
	// NonNilableParam cancels a wrong inference, keeping a parameter `Ref<T>`
	// when the analysis proved it accepts nil.
	NonNilableParam map[string]map[string][]string `json:"non_nilable_param"`
	// SentinelMinusOne declares int-returning functions that signal
	// "absent" with `-1`. Bindgen rewrites the return to `Option<int>`
	// and emits `#[go(sentinel_minus_one)]`.
	SentinelMinusOne map[string][]string `json:"sentinel_minus_one"`
	// ReflectionDecode declares functions whose `interface{}` params reach
	// Go reflection; each such param is lifted to a fresh `T` and rewritten
	// to `Ref<T>`.
	ReflectionDecode map[string][]string `json:"reflection_decode"`
	// BitFlagSet forces named integer types to carry the #[go(bit_flag_set)]
	// attribute. Used for types that look like sequential const groups to the
	// heuristic but are semantically bit-flag sets.
	BitFlagSet map[string][]string `json:"bit_flag_set"`
	// ClosedDomain marks named primitive types whose valid values are a fixed
	// finite set, emitting #[go(closed_domain)]. Drives the out_of_domain_value lint.
	// Curated, never auto-detected; mutually exclusive with bit_flag_set.
	ClosedDomain map[string][]string `json:"closed_domain"`
	// SupersededBy maps each superseded symbol to its successor as "pkg.Name". Curated, never derived.
	SupersededBy map[string]map[string]string `json:"superseded_by"`
	// Skip maps each function, var or constant that Lisette cannot support to the reason given to the user. Curated, never derived.
	Skip map[string]map[string]string `json:"skip"`
	// UintConstant types an untyped constant above MaxInt64 as `uint`, not `uint64`.
	UintConstant map[string][]string `json:"uint_constant"`
	// Curated per type from Go's docs, never derived from field shape.
	// ZeroSafe admits zero construction of types with no visible fields,
	// which are refused by default. ZeroUnsafe denies it for structs with
	// visible fields, which are admitted by default.
	ZeroSafe   map[string][]string `json:"zero_safe"`
	ZeroUnsafe map[string][]string `json:"zero_unsafe"`
}

// LoadConfig loads bindgen configuration from the given path.
// Falls back to defaultData when configPath is empty.
func LoadConfig(configPath string, defaultData []byte) (Config, error) {
	var data []byte
	if configPath != "" {
		var err error
		data, err = os.ReadFile(configPath)
		if err != nil {
			return Config{}, err
		}
	} else if len(defaultData) > 0 {
		data = defaultData
	} else {
		return Config{}, nil
	}

	var cfg Config
	if err := json.Unmarshal(data, &cfg); err != nil {
		return Config{}, err
	}
	return cfg, nil
}

// InheritStdlibContracts adds the stdlib interface and write pins to a third-party config.
func (c *Config) InheritStdlibContracts(data []byte) error {
	var other Config
	if err := json.Unmarshal(data, &other); err != nil {
		return err
	}
	inheritPackages(&c.Overrides.Types.BoolAsPresence, other.Overrides.Types.BoolAsPresence)
	inheritPackages(&c.Overrides.Types.NilableParam, other.Overrides.Types.NilableParam)
	inheritPackages(&c.Overrides.Types.MutatesParam, other.Overrides.Types.MutatesParam)
	inheritPackages(&c.Overrides.Types.NonMutatingParam, other.Overrides.Types.NonMutatingParam)
	inheritPackages(&c.Overrides.Types.MutatesReceiver, other.Overrides.Types.MutatesReceiver)
	inheritPackages(&c.Overrides.Types.NonMutatingReceiver, other.Overrides.Types.NonMutatingReceiver)
	return nil
}

func inheritPackages[V any](own *map[string]V, stdlib map[string]V) {
	for pkg, entry := range stdlib {
		if _, ok := (*own)[pkg]; ok {
			continue
		}
		if *own == nil {
			*own = make(map[string]V)
		}
		(*own)[pkg] = entry
	}
}

// matchKind selects how a configured name list is matched against a query name.
type matchKind int

const (
	matchExact    matchKind = iota // exact name only
	matchStar                      // exact name or bare "*"
	matchWildcard                  // exact, bare "*", or "*.Method"
)

// matchField reports whether name matches the package's configured names under the given strategy.
func matchField(m map[string][]string, pkg, name string, kind matchKind) bool {
	names, ok := lookupWithGlob(m, pkg)
	if !ok {
		return false
	}
	switch kind {
	case matchWildcard:
		return matchesWildcard(names, name)
	case matchStar:
		return slices.Contains(names, "*") || slices.Contains(names, name)
	default:
		return slices.Contains(names, name)
	}
}

// nestedParams returns the configured parameter names for the given function.
func nestedParams(m map[string]map[string][]string, pkg, name string) []string {
	funcs, ok := lookupWithGlobNested(m, pkg)
	if !ok {
		return nil
	}
	return funcs[name]
}

// ShouldAllowUnusedResult returns true if the given function in the given
// package should be annotated with #[allow(unused_result)].
//
// Supports wildcards:
//   - "*" matches all functions and methods in the package
//   - "*.Method" matches Method on any type (e.g., "*.Write" for all Writer types)
func (c *Config) ShouldAllowUnusedResult(pkg, funcName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Lints.AllowUnusedResult, pkg, funcName, matchWildcard)
}

// ShouldAllowUnusedValue returns true if the given package-level function in
// the given package should be annotated with #[allow(unused_value)]. Used for
// fluent registration APIs (e.g. beego's `web.Get` returns `*HttpServer` for
// chaining but is idiomatically called for side effect).
//
// Supports the same wildcards as ShouldAllowUnusedResult.
func (c *Config) ShouldAllowUnusedValue(pkg, funcName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Lints.AllowUnusedValue, pkg, funcName, matchWildcard)
}

// ShouldDenyUnusedValue forces the AST fluent-method heuristic off for curated methods that match its shape but semantically return new values.
func (c *Config) ShouldDenyUnusedValue(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Lints.DenyUnusedValue, pkg, name, matchWildcard)
}

// ShouldWrapNilableReturn returns true if the given function or method in the given
// package should be wrapped in Option<> because it can return nil.
// Uses "Type.Method" dot notation for methods.
func (c *Config) ShouldWrapNilableReturn(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NilableReturn, pkg, name, matchExact)
}

// IsNonNilableReturnreturns true if the given function or method in the given
// package is known to never return nil, suppressing automatic Option<> wrapping.
// Uses "Type.Method" dot notation for methods.
//
// Supports wildcards:
//   - "*" matches all functions and methods in the package
//   - "*.Method" matches Method on any type (e.g., "*.Header" for all RR types)
func (c *Config) IsNonNilableReturn(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NonNilableReturn, pkg, name, matchWildcard)
}

// IsNonNilableVar returns true if the given package-level variable in the given
// package is known to always be initialized, suppressing automatic Option<> wrapping.
func (c *Config) IsNonNilableVar(pkg, varName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NonNilableVar, pkg, varName, matchStar)
}

// HasBoolAsFlag returns true if the given function or method returns (T, bool)
// where the bool is a flag (not presence), so it should NOT be converted to Option<T>.
// Uses "Type.Method" dot notation for methods.
func (c *Config) HasBoolAsFlag(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.BoolAsFlag, pkg, name, matchExact)
}

func (c *Config) HasBoolAsPresence(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.BoolAsPresence, pkg, name, matchExact)
}

// MutatingParams returns the list of parameter names that are mutated by the
// given function or method, or nil if none are configured.
func (c *Config) MutatingParams(pkg, name string) []string {
	if c == nil {
		return nil
	}
	return nestedParams(c.Overrides.Types.MutatesParam, pkg, name)
}

// NonMutatingParams declares parameters whose public contract forbids writes.
func (c *Config) NonMutatingParams(pkg, name string) []string {
	if c == nil {
		return nil
	}
	return nestedParams(c.Overrides.Types.NonMutatingParam, pkg, name)
}

// MutatesReceiver returns true if the "Type.Method" is curated as writing through its receiver.
func (c *Config) MutatesReceiver(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.MutatesReceiver, pkg, name, matchExact)
}

// NonMutatingReceiver returns true if the "Type.Method" is curated as not writing through its receiver.
func (c *Config) NonMutatingReceiver(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NonMutatingReceiver, pkg, name, matchExact)
}

// ViewOverrides returns the curated view-aliasing entries, and whether an
// entry exists at all, since an empty entry asserts freshness.
func (c *Config) ViewOverrides(pkg, name string) ([]string, bool) {
	if c == nil {
		return nil, false
	}
	funcs, ok := lookupWithGlobNested(c.Overrides.Types.ReturnsViewOf, pkg)
	if !ok {
		return nil, false
	}
	entries, ok := funcs[name]
	return entries, ok
}

// HasWritableReturn returns true if the "Type.Method" is curated as returning a value its callers write.
func (c *Config) HasWritableReturn(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.WritableReturn, pkg, name, matchExact)
}

// NilableParams returns the list of parameter names that should be wrapped in
// `Option<>` for the given function or method, or nil if none are configured.
func (c *Config) NilableParams(pkg, name string) []string {
	if c == nil {
		return nil
	}
	return nestedParams(c.Overrides.Types.NilableParam, pkg, name)
}

func (c *Config) NilableCallbackParams(pkg, name string) []string {
	if c == nil {
		return nil
	}
	return nestedParams(c.Overrides.Types.NilableCallbackParam, pkg, name)
}

func (c *Config) IsNilableCallbackReturn(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NilableCallbackReturn, pkg, name, matchExact)
}

// NonNilableParams returns the list of parameter names that must stay `Ref<>`
// for the given function or method, cancelling an inference, or nil if none
// are configured.
func (c *Config) NonNilableParams(pkg, name string) []string {
	if c == nil {
		return nil
	}
	return nestedParams(c.Overrides.Types.NonNilableParam, pkg, name)
}

// IsPartialResult returns true if the given function or method in the given
// package returns (T, error) where both values may be simultaneously meaningful,
// so the return type should be Partial<T, error> instead of Result<T, error>.
func (c *Config) IsPartialResult(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.PartialResult, pkg, name, matchWildcard)
}

// HasDirectError returns true if the given function returns error as a value
// (e.g., errors.New), not as a fallible indicator. These should return `error`
// directly instead of `Result<(), error>`.
func (c *Config) HasDirectError(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.DirectError, pkg, name, matchExact)
}

// HasNilableError returns true if the given function returns error as an
// optional value (e.g., errors.Unwrap), where nil means "absent" rather than
// "success". These should return `Option<error>` instead of `Result<(), error>`.
// A "Type.Field" key makes an error field `Option<error>`.
func (c *Config) HasNilableError(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NilableError, pkg, name, matchExact)
}

// SentinelInt returns (value, true) when the given function signals
// "absent" with a magic int (e.g. -1 for strings.Index).
func (c *Config) SentinelInt(pkg, name string) (int, bool) {
	if c == nil {
		return 0, false
	}
	if matchField(c.Overrides.Types.SentinelMinusOne, pkg, name, matchWildcard) {
		return -1, true
	}
	return 0, false
}

// IsReflectionDecode reports whether the given function or method is
// configured to lift its `interface{}` params to `Ref<T>`. Uses "Type.Method"
// dot notation for methods.
func (c *Config) IsReflectionDecode(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.ReflectionDecode, pkg, name, matchWildcard)
}

// IsNeverReturn returns true if the given function or method in the given
// package never returns normally (e.g., os.Exit, log.Fatal).
func (c *Config) IsNeverReturn(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.NeverReturn, pkg, name, matchWildcard)
}

func (c *Config) ShouldTreatAsBitFlagSet(pkg, typeName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.BitFlagSet, pkg, typeName, matchExact)
}

// IsClosedDomain reports whether the given named type is curated as a closed
// domain, so it should carry #[go(closed_domain)].
func (c *Config) IsClosedDomain(pkg, typeName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.ClosedDomain, pkg, typeName, matchExact)
}

func (c *Config) SupersededBy(pkg, name string) (string, bool) {
	if c == nil {
		return "", false
	}
	successor, ok := c.Overrides.Types.SupersededBy[pkg][name]
	return successor, ok
}

func (c *Config) SkipReason(pkg, name string) (string, bool) {
	if c == nil {
		return "", false
	}
	reason, ok := c.Overrides.Types.Skip[pkg][name]
	return reason, ok
}

func (c *Config) IsUintConstant(pkg, name string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.UintConstant, pkg, name, matchExact)
}

func (c *Config) IsCuratedZeroSafe(pkg, typeName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.ZeroSafe, pkg, typeName, matchExact)
}

func (c *Config) IsCuratedZeroUnsafe(pkg, typeName string) bool {
	if c == nil {
		return false
	}
	return matchField(c.Overrides.Types.ZeroUnsafe, pkg, typeName, matchExact)
}

// lookupWithGlob returns all matching names for a package from a map,
// combining exact matches with glob pattern matches. Keys ending in "/**"
// match any package under that prefix (e.g., "cloud.google.com/go/**"
// matches "cloud.google.com/go/storage").
func lookupWithGlob(m map[string][]string, pkg string) ([]string, bool) {
	exact := m[pkg]
	var merged []string
	for key, names := range m {
		if strings.HasSuffix(key, "/**") {
			prefix := key[:len(key)-2] // keep trailing "/"
			if strings.HasPrefix(pkg, prefix) {
				if merged == nil {
					merged = append(merged, exact...)
				}
				merged = append(merged, names...)
			}
		}
	}
	if merged != nil {
		return merged, true
	}
	return exact, len(exact) > 0
}

// lookupWithGlobNested is like lookupWithGlob but for map[string]map[string][]string.
// It merges function-level maps from exact and glob matches.
func lookupWithGlobNested(m map[string]map[string][]string, pkg string) (map[string][]string, bool) {
	exact := m[pkg]
	var merged map[string][]string
	for key, funcs := range m {
		if strings.HasSuffix(key, "/**") {
			prefix := key[:len(key)-2]
			if strings.HasPrefix(pkg, prefix) {
				if merged == nil {
					merged = make(map[string][]string)
					for k, v := range exact {
						merged[k] = slices.Clone(v)
					}
				}
				for fn, params := range funcs {
					merged[fn] = append(merged[fn], params...)
				}
			}
		}
	}
	if merged != nil {
		return merged, true
	}
	return exact, len(exact) > 0
}

// matchesWildcard checks if name matches any entry in names, supporting:
//   - "*" matches everything
//   - "*.Method" matches "AnyType.Method"
//   - exact match
func matchesWildcard(names []string, name string) bool {
	if slices.Contains(names, "*") || slices.Contains(names, name) {
		return true
	}
	if dot := strings.IndexByte(name, '.'); dot >= 0 {
		methodName := name[dot+1:]
		if slices.Contains(names, "*."+methodName) {
			return true
		}
	}
	return false
}
