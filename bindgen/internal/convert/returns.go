package convert

import (
	"fmt"
	"go/importer"
	"go/types"
	"strings"
	"sync"
)

func ioInterfaceFromPackage(pkg *types.Package, name string) *types.Interface {
	if pkg == nil {
		return nil
	}
	seen := make(map[*types.Package]bool)
	var walk func(*types.Package) *types.Interface
	walk = func(p *types.Package) *types.Interface {
		if p == nil || seen[p] {
			return nil
		}
		seen[p] = true
		if p.Path() == "io" {
			obj := p.Scope().Lookup(name)
			if obj == nil {
				return nil
			}
			iface, _ := obj.Type().Underlying().(*types.Interface)
			return iface
		}
		for _, imp := range p.Imports() {
			if iface := walk(imp); iface != nil {
				return iface
			}
		}
		return nil
	}
	return walk(pkg)
}

// ReturnsToLisette converts a Go function's return types to Lisette.
// qualifiedName addresses config lookups. A nil obj skips nil-witness
// demotions.
func ReturnsToLisette(signature *types.Signature, conv *Converter, obj types.Object, qualifiedName string) TypeResult {
	return returnsToLisetteRecursive(signature, make(map[types.Type]bool), conv, obj, qualifiedName, nil)
}

func returnsToLisetteWithSubstitutions(signature *types.Signature, conv *Converter, obj types.Object, qualifiedName string, substitutions map[string]string) TypeResult {
	return returnsToLisetteRecursive(signature, make(map[types.Type]bool), conv, obj, qualifiedName, substitutions)
}

// maybeWrapNilableFunction wraps function-typed returns in Option.
//
// Bare signatures are wrapped by default (opt-out via non_nilable_return).
// Named function types are unwrapped by default (opt-in via nilable_return).
// The second return is true when wrapping occurred, signalling callers to skip
// the outer Option wrap in converters.go and avoid double-wrapping.
func maybeWrapNilableFunction(t types.Type, lisetteType string, conv *Converter, qualifiedName string) (string, bool) {
	switch t.(type) {
	case *types.Signature:
		if conv != nil && conv.cfg.IsNonNilableReturn(conv.currentPkgPath, qualifiedName) {
			return lisetteType, false
		}
		return optionOf(lisetteType), true
	case *types.Named:
		if _, ok := t.Underlying().(*types.Signature); !ok {
			return lisetteType, false
		}
		if conv != nil && conv.cfg.ShouldWrapNilableReturn(conv.currentPkgPath, qualifiedName) {
			return optionOf(lisetteType), true
		}
		return lisetteType, false
	default:
		return lisetteType, false
	}
}

func returnsToLisetteRecursive(signature *types.Signature, seen map[types.Type]bool, conv *Converter, obj types.Object, qualifiedName string, substitutions map[string]string) TypeResult {
	results := signature.Results()
	callbackPinned := false
	if obj == nil && conv != nil {
		callbackPinned = conv.nilableCallbackReturn
		conv.nilableCallbackReturn = false
	}

	if results.Len() == 0 {
		if fn, ok := obj.(*types.Func); ok && isBuiltinDivergenceAxiom(fn) {
			return TypeResult{LisetteType: "Never"}
		}
		if conv != nil {
			if conv.cfg.IsNeverReturn(conv.currentPkgPath, qualifiedName) {
				return TypeResult{LisetteType: "Never"}
			}
			if diverges, ok := conv.divergence.Function(obj); ok && diverges {
				return TypeResult{LisetteType: "Never"}
			}
		}
		return TypeResult{LisetteType: "()"}
	}

	if results.Len() == 1 {
		if isErrorType(results.At(0).Type()) {
			if conv.cfg.HasDirectError(conv.currentPkgPath, qualifiedName) {
				return TypeResult{LisetteType: "error"}
			}
			if conv.cfg.HasNilableError(conv.currentPkgPath, qualifiedName) {
				return TypeResult{LisetteType: "Option<error>"}
			}
			if looksLikeNilableError(qualifiedName, signature) {
				return TypeResult{LisetteType: "Option<error>"}
			}
			return TypeResult{LisetteType: "Result<(), error>"}
		}
		// *T where T implements error → treat as error value
		if isPointerToErrorImpl(results.At(0).Type()) {
			return TypeResult{LisetteType: "error", IsDirectError: true}
		}
		elem := conv.resultType(obj, results, 0, seen, substitutions, qualifiedName)
		if elem.SkipReason == nil {
			wrapped, applied := maybeWrapNilableFunction(results.At(0).Type(), elem.LisetteType, conv, qualifiedName)
			elem.LisetteType = wrapped
			if applied {
				elem.NilableReturnApplied = true
			}
		}
		return elem
	}

	last := results.At(results.Len() - 1)

	if allErrorResults(results) {
		elems := make([]string, results.Len())
		for i := range elems {
			elems[i] = "Option<error>"
		}
		return TypeResult{LisetteType: fmt.Sprintf("(%s)", strings.Join(elems, ", "))}
	}

	if isErrorType(last.Type()) {
		partial := conv.cfg.IsPartialResult(conv.currentPkgPath, qualifiedName) ||
			isPartialIOMethod(signature, qualifiedName)
		var demoted map[int]bool
		if !partial {
			demoted = nilWitnessDemotions(conv, obj, results, 0, results.Len()-1, qualifiedName, true)
		}
		pinned := !partial && (callbackPinned || obj != nil && conv.cfg.ShouldWrapNilableReturn(conv.currentPkgPath, qualifiedName))
		if pinned {
			demoted = demoteNilableSlots(results, results.Len()-1, demoted)
		}
		inner := collectReturnTypes(results, 0, results.Len()-1, seen, conv, obj, qualifiedName, substitutions, demoted)
		innerType := inner.LisetteType
		if inner.SkipReason != nil {
			innerType = "Unknown"
		}
		wrapped := resultOf(innerType)
		if partial {
			wrapped = partialOf(innerType)
		}
		return TypeResult{
			LisetteType:          wrapped,
			SkipReason:           inner.SkipReason,
			NilableReturnApplied: inner.NilableReturnApplied || pinned,
		}
	}

	// (T, bool) -> Option<T> when bool indicates presence/success
	if types.Identical(last.Type(), types.Typ[types.Bool]) {
		nilable := results.Len() == 2 && isDemotableGoType(results.At(0).Type())
		if shouldConvertToOption(conv, obj, qualifiedName) && (!nilable || !nilWhenPresent(conv, obj, qualifiedName)) {
			inner := collectReturnTypes(results, 0, results.Len()-1, seen, conv, obj, qualifiedName, substitutions, nil)
			innerType := inner.LisetteType
			if inner.SkipReason != nil {
				innerType = "Unknown"
			}
			return TypeResult{
				LisetteType:          optionOf(innerType),
				SkipReason:           inner.SkipReason,
				CommaOk:              nilable,
				NilableReturnApplied: inner.NilableReturnApplied,
			}
		}
	}

	demoted := nilWitnessDemotions(conv, obj, results, 0, results.Len(), qualifiedName, false)
	if isBoolType(last.Type()) {
		demoted = unprovenDemotions(conv, results, qualifiedName, demoted)
	}
	return collectReturnTypes(results, 0, results.Len(), seen, conv, obj, qualifiedName, substitutions, demoted)
}

func demoteNilableSlots(results *types.Tuple, end int, demoted map[int]bool) map[int]bool {
	for i := 0; i < end; i++ {
		if isDemotableGoType(results.At(i).Type()) {
			if demoted == nil {
				demoted = make(map[int]bool)
			}
			demoted[i] = true
		}
	}
	return demoted
}

func nilWhenPresent(conv *Converter, obj types.Object, qualifiedName string) bool {
	if presencePinned(conv, obj, qualifiedName) {
		return false
	}
	facts, ok := conv.nilness.Function(obj)
	return ok && facts.HasBody && facts.NilWhenPresent
}

// unprovenDemotions: no fact proves a value next to a trailing bool non-nil,
// so a nilable one stays Option.
func unprovenDemotions(conv *Converter, results *types.Tuple, qualifiedName string, demoted map[int]bool) map[int]bool {
	if conv.cfg.IsNonNilableReturn(conv.currentPkgPath, qualifiedName) {
		return demoted
	}
	for i := 0; i < results.Len()-1; i++ {
		t := results.At(i).Type()
		if _, isFunction := t.Underlying().(*types.Signature); isFunction || isDemotableGoType(t) {
			if demoted == nil {
				demoted = make(map[int]bool)
			}
			demoted[i] = true
		}
	}
	return demoted
}

// nilWitnessDemotions: result indices demoted to Option by a witnessed nil
// return. A non_nilable_return pin cancels.
func nilWitnessDemotions(conv *Converter, obj types.Object, results *types.Tuple, start, end int, qualifiedName string, withNilError bool) map[int]bool {
	if conv == nil || obj == nil {
		return nil
	}
	facts, ok := conv.nilness.Function(obj)
	if !ok || !facts.HasBody {
		return nil
	}
	// promoted methods record pins under the declaring type's key
	if conv.cfg.IsNonNilableReturn(conv.currentPkgPath, qualifiedName) {
		return nil
	}
	if fn, ok := obj.(*types.Func); ok && fn.Pkg() != nil &&
		conv.cfg.IsNonNilableReturn(fn.Pkg().Path(), qualifiedFunctionName(fn)) {
		return nil
	}
	witnesses := facts.NilWitness
	if withNilError {
		witnesses = facts.NilWithNilError
	}
	var demoted map[int]bool
	for i := start; i < end && i < len(witnesses); i++ {
		if witnesses[i] && isDemotableGoType(results.At(i).Type()) {
			if demoted == nil {
				demoted = make(map[int]bool)
			}
			demoted[i] = true
		}
	}
	return demoted
}

// shouldConvertToOption determines if a (T, bool) return should become Option<T>.
func shouldConvertToOption(conv *Converter, obj types.Object, qualifiedName string) bool {
	key := qualifiedName
	if obj == nil {
		key = conv.symbolKey
	}
	if conv.cfg.HasBoolAsFlag(conv.currentPkgPath, key) {
		return false
	}
	if conv.cfg.HasBoolAsPresence(conv.currentPkgPath, key) {
		return true
	}
	fn, ok := obj.(*types.Func)
	if !ok {
		return false
	}
	if presence, ok := conv.contractPresence(fn); ok {
		return presence
	}
	return conv.nilness.ReportsPresence(fn)
}

// contractPresence: an interface method is Option only when pinned, and a
// method that implements one takes its shape, so the two still conform.
func (c *Converter) contractPresence(fn *types.Func) (bool, bool) {
	sig, ok := fn.Type().(*types.Signature)
	if !ok || sig.Recv() == nil {
		return false, false
	}
	if types.IsInterface(sig.Recv().Type()) {
		return c.pinnedPresence(fn), true
	}
	recv := sig.Recv().Type()
	if _, isPointer := recv.(*types.Pointer); !isPointer {
		recv = types.NewPointer(recv)
	}
	found, presence := false, true
	for _, named := range c.collectInterfaceCandidates() {
		iface := named.Underlying().(*types.Interface)
		if !types.Implements(recv, iface) {
			continue
		}
		for method := range iface.Methods() {
			if method.Name() == fn.Name() {
				found = true
				presence = presence && c.pinnedPresence(method)
			}
		}
	}
	return presence, found
}

func presencePinned(conv *Converter, obj types.Object, qualifiedName string) bool {
	if conv.cfg.HasBoolAsPresence(conv.currentPkgPath, qualifiedName) {
		return true
	}
	fn, ok := obj.(*types.Func)
	if !ok {
		return false
	}
	presence, found := conv.contractPresence(fn)
	return found && presence
}

func (c *Converter) pinnedPresence(method *types.Func) bool {
	named, ok := types.Unalias(method.Type().(*types.Signature).Recv().Type()).(*types.Named)
	if !ok || method.Pkg() == nil {
		return false
	}
	key := named.Obj().Name() + "." + method.Name()
	return c.cfg.HasBoolAsPresence(method.Pkg().Path(), key) && !c.cfg.HasBoolAsFlag(method.Pkg().Path(), key)
}

// maxReturnTupleArity mirrors MAX_TUPLE_ARITY in
// crates/syntax/src/parse/mod.rs.
const maxReturnTupleArity = 5

func concreteResultType(t types.Type) types.Type {
	if typeParam, ok := types.Unalias(t).(*types.TypeParam); ok {
		if core := coreType(typeParam); core != nil {
			return core
		}
	}
	return t
}

// resultPermission is how much of one logical result may be written.
type resultPermission uint8

const (
	resultReadOnly resultPermission = iota
	resultOuterWritable
	resultFullyWritable
)

// permissionFor keeps the container around element sharing fresh, since the
// shared storage sits inside the result.
func permissionFor(depth ViewDepth) resultPermission {
	if depth == DepthElement {
		return resultOuterWritable
	}
	return resultReadOnly
}

// resultPermissionOf reports how much of one logical result is writable: a
// pointer, a curated writable return, or a container that is fresh or views
// only mutated storage.
func (c *Converter) resultPermissionOf(obj types.Object, results *types.Tuple, index int, qualifiedName string) resultPermission {
	t := concreteResultType(results.At(index).Type())
	if !carriesWritePermission(t) {
		return resultReadOnly
	}
	if _, isPointer := t.Underlying().(*types.Pointer); isPointer {
		return resultFullyWritable
	}
	if c != nil && c.cfg.HasWritableReturn(c.currentPkgPath, qualifiedName) {
		return resultFullyWritable
	}
	if c == nil || c.mutation == nil || obj == nil {
		return resultReadOnly
	}
	fn, isFunc := obj.(*types.Func)
	if !isFunc {
		return resultReadOnly
	}
	sig, isSig := fn.Type().(*types.Signature)
	if !isSig {
		return resultReadOnly
	}
	views, recorded := c.mutation.Views(obj)
	overrides, hasOverride := c.cfg.ViewOverrides(c.currentPkgPath, qualifiedName)
	if (!recorded || !views.Analyzed) && !hasOverride {
		return resultReadOnly
	}
	views, _ = ResolveViews(views, overrides, hasOverride, sig)
	if index >= len(views.Results) {
		return resultReadOnly
	}
	view := views.Results[index]
	if view.Opaque || view.Shared {
		return resultReadOnly
	}
	mutation, _ := c.mutation.Function(obj)
	mutParams := c.cfg.MutatingParams(c.currentPkgPath, qualifiedName)
	nonMutParams := c.cfg.NonMutatingParams(c.currentPkgPath, qualifiedName)
	params := sig.Params()
	names := paramNames(sig)
	permission := resultFullyWritable
	for i, depth := range view.Params {
		if depth == DepthNone {
			continue
		}
		if i >= params.Len() {
			permission = min(permission, permissionFor(depth))
			continue
		}
		if sig.Variadic() && i == params.Len()-1 {
			if !variadicSliceWritten(mutation, nonMutParams, i, names[i]) {
				permission = min(permission, permissionFor(depth))
			}
			continue
		}
		source := params.At(i)
		if !isMutableParam(mutation.Mutates(i), mutParams, nonMutParams, names[i], source.Type(), fn.Name()) {
			permission = min(permission, permissionFor(depth))
		}
	}
	if view.Receiver != DepthNone && !mutation.ReceiverMutates &&
		!c.cfg.MutatesReceiver(c.currentPkgPath, qualifiedName) {
		permission = min(permission, permissionFor(view.Receiver))
	}
	return permission
}

// resultType renders one logical result, writable at every layer when the facts allow.
func (c *Converter) resultType(obj types.Object, results *types.Tuple, index int, seen map[types.Type]bool, substitutions map[string]string, qualifiedName string) TypeResult {
	t := results.At(index).Type()
	switch c.resultPermissionOf(obj, results, index, qualifiedName) {
	case resultFullyWritable:
		return writableRecursive(t, seen, c, substitutions, false)
	case resultOuterWritable:
		return outerWritableType(t, seen, c, substitutions)
	}
	return toLisetteRecursive(t, seen, c, substitutions)
}

func collectReturnTypes(results *types.Tuple, start, end int, seen map[types.Type]bool, conv *Converter, obj types.Object, qualifiedName string, substitutions map[string]string, demoted map[int]bool) TypeResult {
	count := end - start

	if count == 0 {
		return TypeResult{LisetteType: "()"}
	}

	if count == 1 {
		elem := conv.resultType(obj, results, start, seen, substitutions, qualifiedName)
		if elem.SkipReason == nil {
			wrapped, applied := maybeWrapNilableFunction(results.At(start).Type(), elem.LisetteType, conv, qualifiedName)
			if demoted[start] && !applied {
				wrapped = optionOf(wrapped)
			}
			elem.LisetteType = wrapped
			if applied {
				elem.NilableReturnApplied = true
			}
		}
		return elem
	}

	if count > maxReturnTupleArity {
		return TypeResult{SkipReason: &SkipReason{
			Code:    "tuple-too-large",
			Message: fmt.Sprintf("%d-element return tuple exceeds Lisette's %d-element limit", count, maxReturnTupleArity),
		}}
	}

	var elems []string
	anyApplied := false
	for i := start; i < end; i++ {
		elem := conv.resultType(obj, results, i, seen, substitutions, qualifiedName)
		if elem.SkipReason != nil {
			return elem
		}
		wrapped, applied := maybeWrapNilableFunction(results.At(i).Type(), elem.LisetteType, conv, qualifiedName)
		if applied {
			anyApplied = true
		} else if demoted[i] {
			wrapped = optionOf(wrapped)
		}
		elems = append(elems, wrapped)
	}

	return TypeResult{
		LisetteType:          fmt.Sprintf("(%s)", strings.Join(elems, ", ")),
		NilableReturnApplied: anyApplied,
	}
}

func allErrorResults(results *types.Tuple) bool {
	if results.Len() < 2 {
		return false
	}
	for v := range results.Variables() {
		if !isErrorType(v.Type()) {
			return false
		}
	}
	return true
}

func isErrorType(t types.Type) bool {
	if _, ok := t.(*types.TypeParam); ok {
		return false
	}

	if named, ok := t.(*types.Named); ok {
		if named.Obj().Name() == "error" && named.Obj().Pkg() == nil {
			return true
		}
	}

	if iface, ok := t.Underlying().(*types.Interface); ok {
		return isErrorInterface(iface)
	}

	return false
}

// looksLikeNilableError returns true for methods like Err, Unwrap, and Cause
// that return nil when there is no error.
func looksLikeNilableError(qualifiedName string, sig *types.Signature) bool {
	if sig.Params().Len() != 0 {
		return false
	}
	return strings.HasSuffix(qualifiedName, ".Err") ||
		strings.HasSuffix(qualifiedName, ".Unwrap") ||
		strings.HasSuffix(qualifiedName, ".Cause")
}

func isBoolType(t types.Type) bool {
	if basic, ok := t.Underlying().(*types.Basic); ok {
		return basic.Kind() == types.Bool
	}
	return false
}

// isPointerToErrorImpl returns true if t is *T where T implements the error
// interface. These return `error` instead of `Ref<T>`.
func isPointerToErrorImpl(t types.Type) bool {
	ptr, ok := t.Underlying().(*types.Pointer)
	if !ok {
		return false
	}
	elem := ptr.Elem()
	named, ok := elem.(*types.Named)
	if !ok {
		return false
	}
	if _, isIface := named.Underlying().(*types.Interface); isIface {
		return false
	}
	errorIface := universeErrorInterface()
	if errorIface == nil {
		return false
	}
	return types.Implements(types.NewPointer(named), errorIface)
}

var errorIfaceOnce sync.Once
var cachedErrorIface *types.Interface

func universeErrorInterface() *types.Interface {
	errorIfaceOnce.Do(func() {
		errorObj := types.Universe.Lookup("error")
		if errorObj == nil {
			return
		}
		cachedErrorIface, _ = errorObj.Type().Underlying().(*types.Interface)
	})
	return cachedErrorIface
}

// partialIOMethod maps io interface names to their methods that return
// non-exclusive (T, error) results.
var partialIOMethods = map[string]string{
	"io.Reader":       "Read",
	"io.Writer":       "Write",
	"io.ReaderAt":     "ReadAt",
	"io.WriterAt":     "WriteAt",
	"io.StringWriter": "WriteString",
	"io.ReaderFrom":   "ReadFrom",
	"io.WriterTo":     "WriteTo",
}

// isPartialIOMethod returns true if the method's receiver type implements one
// of the io partial-progress interfaces and the method name matches the
// corresponding interface method. These methods return (T, error) where both
// values may be simultaneously meaningful.
func isPartialIOMethod(signature *types.Signature, qualifiedName string) bool {
	recv := signature.Recv()
	if recv == nil {
		return false
	}

	dot := strings.IndexByte(qualifiedName, '.')
	if dot < 0 {
		return false
	}
	methodName := qualifiedName[dot+1:]

	recvType := recv.Type()
	if ptr, ok := recvType.(*types.Pointer); ok {
		recvType = ptr.Elem()
	}
	named, ok := recvType.(*types.Named)
	if !ok {
		return false
	}

	for ifacePath, ifaceMethod := range partialIOMethods {
		if methodName != ifaceMethod {
			continue
		}
		// ReaderFrom/WriterTo reference other io types, so the importer-loaded
		// interface fails types.Implements; fall back to the receiver's import graph.
		if iface := lookupIOInterface(ifacePath); iface != nil &&
			(types.Implements(named, iface) || types.Implements(types.NewPointer(named), iface)) {
			return true
		}
		ifaceName := ifacePath[strings.LastIndexByte(ifacePath, '.')+1:]
		if iface := ioInterfaceFromPackage(named.Obj().Pkg(), ifaceName); iface != nil &&
			(types.Implements(named, iface) || types.Implements(types.NewPointer(named), iface)) {
			return true
		}
	}

	return false
}

var cachedIOInterfaces sync.Map

func lookupIOInterface(qualifiedName string) *types.Interface {
	if val, ok := cachedIOInterfaces.Load(qualifiedName); ok {
		return val.(*types.Interface)
	}

	dot := strings.LastIndexByte(qualifiedName, '.')
	if dot < 0 {
		return nil
	}
	pkgPath := qualifiedName[:dot]
	name := qualifiedName[dot+1:]

	pkg, err := importer.Default().Import(pkgPath)
	if err != nil {
		return nil
	}

	obj := pkg.Scope().Lookup(name)
	if obj == nil {
		return nil
	}

	iface, _ := obj.Type().Underlying().(*types.Interface)
	if iface != nil {
		cachedIOInterfaces.Store(qualifiedName, iface)
	}
	return iface
}
