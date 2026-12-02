package extract

import (
	"fmt"
	"go/doc"
	"go/types"
	"os"
	"runtime"
	"sort"
	"strings"

	"golang.org/x/tools/go/packages"
)

type SymbolExportKind int

const (
	ExportFunction SymbolExportKind = iota
	ExportType
	ExportConstant
	ExportMethod
	ExportVariable
)

type SymbolExport struct {
	Name             string
	Kind             SymbolExportKind
	Doc              string
	GoType           types.Type
	Obj              types.Object
	ReceiverVariable *types.Var
	BaseType         *types.Named // for methods
	IsPromoted       bool         // true if promoted from an embedded field
	OriginalTypeName string       // for promoted methods: declaring type name
	OriginalPkgPath  string       // for promoted methods: declaring type's package path
	Unexported       bool         // a directly-declared unexported method, recorded as a seal
}

func currentLoadConfig(targetGOOS, targetGOARCH string, cgo bool) *packages.Config {
	return &packages.Config{
		Mode: packages.NeedName |
			packages.NeedTypes |
			packages.NeedTypesInfo |
			packages.NeedSyntax |
			packages.NeedDeps |
			packages.NeedImports |
			packages.NeedModule,
		Env: buildLoaderEnv(targetGOOS, targetGOARCH, cgo),
	}
}

// buildLoaderEnv cross-compiles when targetGOOS/targetGOARCH are set, and an
// empty one keeps the ambient value. Stdlib generation keeps cgo off so the
// cross-target builds need no C cross-toolchains.
func buildLoaderEnv(targetGOOS, targetGOARCH string, cgo bool) []string {
	env := os.Environ()
	if targetGOOS != "" || targetGOARCH != "" {
		filtered := make([]string, 0, len(env))
		for _, e := range env {
			if (targetGOOS != "" && strings.HasPrefix(e, "GOOS=")) ||
				(targetGOARCH != "" && strings.HasPrefix(e, "GOARCH=")) {
				continue
			}
			filtered = append(filtered, e)
		}
		env = filtered
		if targetGOOS != "" {
			env = append(env, "GOOS="+targetGOOS)
		}
		if targetGOARCH != "" {
			env = append(env, "GOARCH="+targetGOARCH)
		}
	}

	cgoEnabled := "CGO_ENABLED=0"
	if cgo {
		cgoEnabled = "CGO_ENABLED=1"
	}
	return append(env, cgoEnabled, "GOFLAGS=-mod=mod")
}

// A zero target means the host, never the ambient GOOS. A cross load keeps cgo
// off, as `go build` does when it cross-compiles.
func packageLoadConfig(targetGOOS, targetGOARCH string) *packages.Config {
	if targetGOOS == "" {
		targetGOOS = runtime.GOOS
	}
	if targetGOARCH == "" {
		targetGOARCH = runtime.GOARCH
	}
	cgo := targetGOOS == runtime.GOOS && targetGOARCH == runtime.GOARCH
	return currentLoadConfig(targetGOOS, targetGOARCH, cgo)
}

func LoadPackage(path, targetGOOS, targetGOARCH string) (*packages.Package, error) {
	pkgs, err := packages.Load(packageLoadConfig(targetGOOS, targetGOARCH), path)
	if err != nil {
		return nil, err
	}

	if len(pkgs) == 0 {
		return nil, nil
	}

	if len(pkgs) > 1 {
		pkgs = pkgs[:1]
	}

	pkg := pkgs[0]

	for _, pkgErr := range pkg.Errors {
		if pkgErr.Kind == packages.ListError || pkgErr.Kind == packages.UnknownError {
			return nil, fmt.Errorf("failed to load package: %v", pkgErr)
		}
	}

	return pkg, nil
}

func LoadPackages(paths []string, targetGOOS, targetGOARCH string) ([]*packages.Package, error) {
	return loadCheckedPackages(paths, targetGOOS, targetGOARCH, nil)
}

// LoadStdPackages loads the `std` pattern, dropping roots matched by skip.
// Load errors fail the call only for kept roots: internal packages may not
// type-check on every platform and are never converted. `std` leaves out runtime/cgo when cgo is off.
func LoadStdPackages(targetGOOS, targetGOARCH string, skip func(string) bool) ([]*packages.Package, error) {
	return loadCheckedPackages([]string{"std", "runtime/cgo"}, targetGOOS, targetGOARCH, skip)
}

func loadCheckedPackages(patterns []string, targetGOOS, targetGOARCH string, skip func(string) bool) ([]*packages.Package, error) {
	pkgs, err := packages.Load(currentLoadConfig(targetGOOS, targetGOARCH, false), patterns...)
	if err != nil {
		return nil, err
	}

	var kept []*packages.Package
	var failures []string
	for _, pkg := range pkgs {
		if skip != nil && skip(pkg.PkgPath) {
			continue
		}
		if len(pkg.Errors) > 0 {
			failures = append(failures, fmt.Sprintf("%s: %v", pkg.PkgPath, pkg.Errors))
			continue
		}
		kept = append(kept, pkg)
	}
	if len(failures) > 0 {
		return nil, fmt.Errorf("packages.Load reported errors:\n  %s", strings.Join(failures, "\n  "))
	}

	return kept, nil
}

// Like LoadPackages but keeps errored packages so the caller can classify them.
func LoadPackagesAll(paths []string, targetGOOS, targetGOARCH string) ([]*packages.Package, error) {
	return packages.Load(packageLoadConfig(targetGOOS, targetGOARCH), paths...)
}

func ExtractExports(pkg *packages.Package, embedFaithful func(*types.Var) bool) []SymbolExport {
	if pkg == nil || pkg.Types == nil {
		return nil
	}

	var exports []SymbolExport

	docPkg := buildDocPackage(pkg)

	pkgScope := pkg.Types.Scope()
	pkgNames := pkgScope.Names()
	sealNames := sealMethodNames(pkgScope)
	aliased := AliasedTypes(pkg.Types)

	for _, name := range pkgNames {
		obj := pkgScope.Lookup(name)
		if obj == nil || !obj.Exported() {
			continue
		}

		doc := getDocForObject(docPkg, name)

		switch o := obj.(type) {
		case *types.Func, *types.Builtin:
			exports = append(exports, SymbolExport{
				Name:   name,
				Kind:   ExportFunction,
				Doc:    doc,
				GoType: o.Type(),
				Obj:    o,
			})

		case *types.TypeName:
			exports = append(exports, SymbolExport{
				Name:   name,
				Kind:   ExportType,
				Doc:    doc,
				GoType: o.Type(),
				Obj:    o,
			})

			if named, ok := o.Type().(*types.Named); ok {
				methodExports := extractMethods(named, pkg, docPkg, sealNames, embedFaithful)
				exports = append(exports, methodExports...)
			} else if named, ok := AliasTarget(o, aliased); ok {
				exports = append(exports, extractMethods(named, pkg, docPkg, sealNames, embedFaithful)...)
			}

		case *types.Const:
			exports = append(exports, SymbolExport{
				Name:   name,
				Kind:   ExportConstant,
				Doc:    doc,
				GoType: o.Type(),
				Obj:    o,
			})

		case *types.Var:
			exports = append(exports, SymbolExport{
				Name:   name,
				Kind:   ExportVariable,
				Doc:    doc,
				GoType: o.Type(),
				Obj:    o,
			})
		}
	}

	for _, named := range unexportedEmbedTargets(pkg, embedFaithful) {
		obj := named.Obj()
		exports = append(exports, SymbolExport{
			Name:       obj.Name(),
			Kind:       ExportType,
			Doc:        getDocForObject(docPkg, obj.Name()),
			GoType:     named,
			Obj:        obj,
			Unexported: true,
		})
		exports = append(exports, extractMethods(named, pkg, docPkg, sealNames, embedFaithful)...)
	}

	sort.Slice(exports, func(i, j int) bool {
		if exports[i].Kind != exports[j].Kind {
			return exports[i].Kind < exports[j].Kind
		}
		return exports[i].Name < exports[j].Name
	})

	return exports
}

// AliasedTypes maps each unexported type that exactly one exported alias names to that alias.
// An embedded type keeps its own name, because Go names the embedded field after it.
func AliasedTypes(pkg *types.Package) map[*types.TypeName]*types.TypeName {
	aliases := map[*types.TypeName]*types.TypeName{}
	counts := map[*types.TypeName]int{}
	scope := pkg.Scope()
	embedded := embeddedTypes(scope)
	for _, name := range scope.Names() {
		alias, ok := scope.Lookup(name).(*types.TypeName)
		if !ok || !alias.Exported() {
			continue
		}
		t, ok := alias.Type().(*types.Alias)
		if !ok || t.TypeParams().Len() > 0 {
			continue
		}
		named, ok := t.Rhs().(*types.Named)
		if !ok || named.Obj().Exported() || named.Obj().Pkg() != pkg || named.TypeParams().Len() > 0 || embedded[named.Obj()] {
			continue
		}
		aliases[named.Obj()] = alias
		counts[named.Obj()]++
	}
	for target, count := range counts {
		if count > 1 {
			delete(aliases, target)
		}
	}
	return aliases
}

// embeddedTypes collects the types that some struct type of scope embeds.
func embeddedTypes(scope *types.Scope) map[*types.TypeName]bool {
	embedded := map[*types.TypeName]bool{}
	for _, name := range scope.Names() {
		tn, ok := scope.Lookup(name).(*types.TypeName)
		if !ok {
			continue
		}
		st, ok := tn.Type().Underlying().(*types.Struct)
		if !ok {
			continue
		}
		for field := range st.Fields() {
			if !field.Embedded() {
				continue
			}
			t := field.Type()
			if ptr, ok := t.(*types.Pointer); ok {
				t = ptr.Elem()
			}
			if named, ok := t.(*types.Named); ok {
				embedded[named.Obj()] = true
			}
		}
	}
	return embedded
}

// AliasTarget returns the unexported type that the alias stands in for, if any.
func AliasTarget(alias *types.TypeName, aliased map[*types.TypeName]*types.TypeName) (*types.Named, bool) {
	t, ok := alias.Type().(*types.Alias)
	if !ok {
		return nil, false
	}
	named, ok := t.Rhs().(*types.Named)
	if !ok || aliased[named.Obj()] != alias {
		return nil, false
	}
	return named, true
}

// unexportedEmbedTargets returns the same-package unexported struct types reached
// as faithful embed targets from exported types, in deterministic name order.
func unexportedEmbedTargets(pkg *packages.Package, embedFaithful func(*types.Var) bool) []*types.Named {
	recorded := map[string]*types.Named{}
	visited := map[string]bool{}

	var visit func(named *types.Named)
	visit = func(named *types.Named) {
		st, ok := named.Underlying().(*types.Struct)
		if !ok {
			return
		}
		if visited[named.Obj().Name()] {
			return
		}
		visited[named.Obj().Name()] = true
		for field := range st.Fields() {
			if !field.Embedded() {
				continue
			}
			t := field.Type()
			if ptr, ok := t.(*types.Pointer); ok {
				t = ptr.Elem()
			}
			embedded, ok := t.(*types.Named)
			if !ok {
				continue
			}
			obj := embedded.Obj()
			if obj.Pkg() == nil || obj.Pkg().Path() != pkg.PkgPath {
				continue
			}
			if !obj.Exported() && embedFaithful(field) {
				recorded[obj.Name()] = embedded
			}
			visit(embedded)
		}
	}

	scope := pkg.Types.Scope()
	for _, name := range scope.Names() {
		if tn, ok := scope.Lookup(name).(*types.TypeName); ok && tn.Exported() {
			if named, ok := tn.Type().(*types.Named); ok {
				visit(named)
			}
		}
	}

	names := make([]string, 0, len(recorded))
	for name := range recorded {
		names = append(names, name)
	}
	sort.Strings(names)
	out := make([]*types.Named, 0, len(names))
	for _, name := range names {
		out = append(out, recorded[name])
	}
	return out
}

// sealMethodNames collects the unexported method names that seal some exported
// interface in the package. Only these are recorded on concrete types (so an
// embedder can satisfy the seal). Other unexported helpers stay out.
func sealMethodNames(scope *types.Scope) map[string]bool {
	seal := map[string]bool{}
	for _, name := range scope.Names() {
		tn, ok := scope.Lookup(name).(*types.TypeName)
		if !ok || !tn.Exported() {
			continue
		}
		iface, ok := tn.Type().Underlying().(*types.Interface)
		if !ok || !iface.IsMethodSet() {
			continue
		}
		for m := range iface.Methods() {
			if !m.Exported() {
				seal[m.Name()] = true
			}
		}
	}
	return seal
}

func extractMethods(named *types.Named, pkg *packages.Package, docPkg *doc.Package, sealNames map[string]bool, embedFaithful func(*types.Var) bool) []SymbolExport {
	var exports []SymbolExport

	ptrMethodSet := types.NewMethodSet(types.NewPointer(named))

	docPkgCache := map[string]*doc.Package{pkg.PkgPath: docPkg}

	for sel := range ptrMethodSet.Methods() {
		methodObj := sel.Obj()

		fn, ok := methodObj.(*types.Func)
		if !ok {
			continue
		}

		index := sel.Index()
		isPromoted := len(index) > 1

		if !methodObj.Exported() {
			// Record a directly-declared unexported method only when it seals an
			// exported interface here. Helpers and promoted ones (slice 5) are skipped.
			if isPromoted || !sealNames[methodObj.Name()] {
				continue
			}
			sig := fn.Type().(*types.Signature)
			exports = append(exports, SymbolExport{
				Name:             methodObj.Name(),
				Kind:             ExportMethod,
				GoType:           fn.Type(),
				Obj:              fn,
				ReceiverVariable: sig.Recv(),
				BaseType:         named,
				Unexported:       true,
			})
			continue
		}

		if isPromoted {
			if st, ok := named.Underlying().(*types.Struct); ok && embedFaithful(st.Field(index[0])) {
				continue
			}
		}

		sig := fn.Type().(*types.Signature)
		recv := sig.Recv()

		lookupDocPkg := docPkg
		docTypeName := named.Obj().Name()
		var originalTypeName, originalPkgPath string
		if isPromoted && recv != nil {
			t := recv.Type()
			if ptr, ok := t.(*types.Pointer); ok {
				t = ptr.Elem()
			}
			if n, ok := t.(*types.Named); ok {
				docTypeName = n.Obj().Name()
				originalTypeName = n.Obj().Name()
				if objPkg := n.Obj().Pkg(); objPkg != nil {
					originalPkgPath = objPkg.Path()
					if objPkg.Path() != pkg.PkgPath {
						lookupDocPkg = resolveDocPkg(docPkgCache, pkg, objPkg.Path())
					}
				}
			}
		}

		methodDoc := getMethodDoc(lookupDocPkg, docTypeName, methodObj.Name())

		exports = append(exports, SymbolExport{
			Name:             methodObj.Name(),
			Kind:             ExportMethod,
			Doc:              methodDoc,
			GoType:           fn.Type(),
			Obj:              fn,
			ReceiverVariable: recv,
			BaseType:         named,
			IsPromoted:       isPromoted,
			OriginalTypeName: originalTypeName,
			OriginalPkgPath:  originalPkgPath,
		})
	}

	return exports
}

// IsInternalPackagePath reports whether path is a Go internal package.
func IsInternalPackagePath(path string) bool {
	if path == "internal" {
		return true
	}
	if strings.HasPrefix(path, "internal/") {
		return true
	}
	if strings.HasSuffix(path, "/internal") {
		return true
	}
	return strings.Contains(path, "/internal/")
}

func resolveDocPkg(cache map[string]*doc.Package, pkg *packages.Package, path string) *doc.Package {
	if cached, ok := cache[path]; ok {
		return cached
	}
	if importedPkg, ok := pkg.Imports[path]; ok {
		dp := buildDocPackage(importedPkg)
		cache[path] = dp
		return dp
	}
	return nil
}
