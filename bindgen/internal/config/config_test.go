package config

import "testing"

func TestShouldTreatAsBitFlagSet(t *testing.T) {
	cfg := &Config{
		Overrides: Overrides{
			Types: TypeOverrides{
				BitFlagSet: map[string][]string{
					"io/fs":     {"FileMode"},
					"debug/elf": {"DynamicVersionFlag", "ProgFlag", "SectionFlag"},
				},
			},
		},
	}

	cases := []struct {
		pkg      string
		typeName string
		want     bool
	}{
		{"io/fs", "FileMode", true},
		{"debug/elf", "ProgFlag", true},
		{"debug/elf", "SectionFlag", true},
		{"debug/elf", "ProgType", false}, // not listed
		{"io/fs", "FileInfo", false},     // not listed
		{"net/http", "FileMode", false},  // wrong package
	}
	for _, c := range cases {
		got := cfg.ShouldTreatAsBitFlagSet(c.pkg, c.typeName)
		if got != c.want {
			t.Errorf("ShouldTreatAsBitFlagSet(%q, %q) = %v, want %v", c.pkg, c.typeName, got, c.want)
		}
	}
}

func TestShouldTreatAsBitFlagSet_NilConfig(t *testing.T) {
	var cfg *Config
	if cfg.ShouldTreatAsBitFlagSet("io/fs", "FileMode") {
		t.Error("nil config should return false")
	}
}

func TestNilConfigAccessorsDoNotPanic(t *testing.T) {
	var cfg *Config

	if cfg.ShouldAllowUnusedResult("io", "Foo") {
		t.Error("ShouldAllowUnusedResult")
	}
	if cfg.ShouldAllowUnusedValue("io", "Foo") {
		t.Error("ShouldAllowUnusedValue")
	}
	if cfg.ShouldDenyUnusedValue("io", "Foo") {
		t.Error("ShouldDenyUnusedValue")
	}
	if cfg.ShouldWrapNilableReturn("io", "Foo") {
		t.Error("ShouldWrapNilableReturn")
	}
	if cfg.IsNonNilableReturn("io", "Foo") {
		t.Error("IsNonNilableReturn")
	}
	if cfg.IsNonNilableVar("io", "Foo") {
		t.Error("IsNonNilableVar")
	}
	if cfg.HasBoolAsFlag("io", "Foo") {
		t.Error("HasBoolAsFlag")
	}
	if cfg.HasBoolAsPresence("io", "Foo") {
		t.Error("HasBoolAsPresence")
	}
	if cfg.MutatingParams("io", "Foo") != nil {
		t.Error("MutatingParams")
	}
	if cfg.NonMutatingParams("io", "Foo") != nil {
		t.Error("NonMutatingParams")
	}
	if cfg.NonMutatingReceiver("io", "Foo") {
		t.Error("NonMutatingReceiver")
	}
	if cfg.NilableParams("io", "Foo") != nil {
		t.Error("NilableParams")
	}
	if cfg.NilableCallbackParams("io", "Foo") != nil {
		t.Error("NilableCallbackParams")
	}
	if cfg.IsPartialResult("io", "Foo") {
		t.Error("IsPartialResult")
	}
	if cfg.HasDirectError("io", "Foo") {
		t.Error("HasDirectError")
	}
	if cfg.HasNilableError("io", "Foo") {
		t.Error("HasNilableError")
	}
	if _, ok := cfg.SentinelInt("io", "Foo"); ok {
		t.Error("SentinelInt")
	}
	if cfg.IsReflectionDecode("io", "Foo") {
		t.Error("IsReflectionDecode")
	}
	if cfg.IsNeverReturn("io", "Foo") {
		t.Error("IsNeverReturn")
	}
	if cfg.IsClosedDomain("io", "Foo") {
		t.Error("IsClosedDomain")
	}
	if _, ok := cfg.ViewOverrides("io", "Foo"); ok {
		t.Error("ViewOverrides")
	}
	if cfg.HasWritableReturn("io", "Foo") {
		t.Error("HasWritableReturn")
	}
	if _, ok := cfg.SupersededBy("io", "Foo"); ok {
		t.Error("SupersededBy")
	}
	if _, ok := cfg.SkipReason("io", "Foo"); ok {
		t.Error("SkipReason")
	}
	if cfg.IsUintConstant("io", "Foo") {
		t.Error("IsUintConstant")
	}
}

func TestSkipReason(t *testing.T) {
	cfg := &Config{
		Overrides: Overrides{
			Types: TypeOverrides{
				Skip: map[string]map[string]string{
					"errors": {"As": "Use errors.AsType"},
				},
			},
		},
	}

	cases := []struct {
		pkg  string
		name string
		want string
		ok   bool
	}{
		{"errors", "As", "Use errors.AsType", true},
		{"errors", "Is", "", false},
		{"io", "As", "", false},
	}
	for _, c := range cases {
		got, ok := cfg.SkipReason(c.pkg, c.name)
		if got != c.want || ok != c.ok {
			t.Errorf("SkipReason(%q, %q) = %q, %v; want %q, %v", c.pkg, c.name, got, ok, c.want, c.ok)
		}
	}
}

func TestSupersededBy(t *testing.T) {
	cfg := &Config{
		Overrides: Overrides{
			Types: TypeOverrides{
				SupersededBy: map[string]map[string]string{
					"sort": {
						"Ints":  "slices.Sort",
						"Slice": "slices.SortFunc",
					},
				},
			},
		},
	}

	cases := []struct {
		pkg  string
		name string
		want string
		ok   bool
	}{
		{"sort", "Ints", "slices.Sort", true},
		{"sort", "Slice", "slices.SortFunc", true},
		{"sort", "Search", "", false}, // not listed
		{"slices", "Ints", "", false}, // wrong package
	}
	for _, c := range cases {
		got, ok := cfg.SupersededBy(c.pkg, c.name)
		if got != c.want || ok != c.ok {
			t.Errorf("SupersededBy(%q, %q) = %q, %v; want %q, %v", c.pkg, c.name, got, ok, c.want, c.ok)
		}
	}
}

func TestViewOverridesDistinguishEmptyFromAbsent(t *testing.T) {
	cfg := &Config{
		Overrides: Overrides{
			Types: TypeOverrides{
				ReturnsViewOf: map[string]map[string][]string{
					"syscall": {
						"Aliasing": {"0:buf", "1:[recv]"},
						"Fresh":    {},
					},
				},
			},
		},
	}

	entries, ok := cfg.ViewOverrides("syscall", "Aliasing")
	if !ok || len(entries) != 2 {
		t.Errorf("Aliasing: got %v, %v", entries, ok)
	}
	entries, ok = cfg.ViewOverrides("syscall", "Fresh")
	if !ok || len(entries) != 0 {
		t.Errorf("Fresh: got %v, %v", entries, ok)
	}
	if _, ok := cfg.ViewOverrides("syscall", "Absent"); ok {
		t.Error("Absent: expected no entry")
	}
	if _, ok := cfg.ViewOverrides("os", "Aliasing"); ok {
		t.Error("wrong package: expected no entry")
	}
}

func TestInheritStdlibContractsKeepsOwnPackages(t *testing.T) {
	cfg := Config{Overrides: Overrides{Types: TypeOverrides{
		BoolAsPresence: map[string][]string{"context": {"Own.Get"}},
	}}}
	stdlib := []byte(`{"overrides": {"types": {"bool_as_presence": {
		"context": ["Context.Deadline"],
		"os": ["LookupEnv"]
	}}}}`)
	if err := cfg.InheritStdlibContracts(stdlib); err != nil {
		t.Fatal(err)
	}
	if !cfg.HasBoolAsPresence("os", "LookupEnv") {
		t.Error("os.LookupEnv: expected inherited pin")
	}
	if !cfg.HasBoolAsPresence("context", "Own.Get") || cfg.HasBoolAsPresence("context", "Context.Deadline") {
		t.Error("context: expected own pins only")
	}
}

func TestInheritStdlibContractsAddsNilableParams(t *testing.T) {
	cfg := Config{}
	stdlib := []byte(`{"overrides": {"types": {"nilable_param": {
		"go/ast": {"Visitor.Visit": ["node"]}
	}}}}`)
	if err := cfg.InheritStdlibContracts(stdlib); err != nil {
		t.Fatal(err)
	}
	if got := cfg.NilableParams("go/ast", "Visitor.Visit"); len(got) != 1 || got[0] != "node" {
		t.Errorf("go/ast Visitor.Visit: expected inherited pin, got %v", got)
	}
}

func TestInheritStdlibContractsAddsWritePins(t *testing.T) {
	cfg := Config{}
	stdlib := []byte(`{"overrides": {"types": {
		"mutates_param": {"fmt": {"Sscan": ["a"]}},
		"non_mutating_param": {"net/http/httputil": {"ClientConn.Write": ["req"]}},
		"mutates_receiver": {"sync": ["Mutex.Lock"]},
		"non_mutating_receiver": {"go/token": ["FileSet.File"]}
	}}}`)
	if err := cfg.InheritStdlibContracts(stdlib); err != nil {
		t.Fatal(err)
	}
	if got := cfg.MutatingParams("fmt", "Sscan"); len(got) != 1 || got[0] != "a" {
		t.Errorf("fmt.Sscan: expected inherited pin, got %v", got)
	}
	if got := cfg.NonMutatingParams("net/http/httputil", "ClientConn.Write"); len(got) != 1 || got[0] != "req" {
		t.Errorf("httputil.ClientConn.Write: expected inherited pin, got %v", got)
	}
	if !cfg.MutatesReceiver("sync", "Mutex.Lock") {
		t.Error("sync.Mutex.Lock: expected inherited pin")
	}
	if !cfg.NonMutatingReceiver("go/token", "FileSet.File") {
		t.Error("go/token.FileSet.File: expected inherited pin")
	}
}
