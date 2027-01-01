package convert

import (
	"fmt"
	"go/types"
	"slices"
	"strconv"
	"strings"

	"github.com/ivov/lisette/bindgen/internal/extract"
)

type SkipReason struct {
	Code           string
	Message        string
	EmitOpaqueType bool
}

type TypeResult struct {
	LisetteType          string
	SkipReason           *SkipReason
	CommaOk              bool // true when return type comes from a (T, bool) comma-ok pattern
	IsDirectError        bool // true when *T where T implements error was auto-detected as error value
	NilableReturnApplied bool // set when per-element wrapping already occurred; callers must skip whole-return wrap to avoid double-wrapping
}

func ToLisette(t types.Type, conv *Converter) TypeResult {
	return toLisetteRecursive(t, make(map[types.Type]bool), conv, nil)
}

func toLisetteWithSubstitutions(t types.Type, conv *Converter, substitutions map[string]string) TypeResult {
	return toLisetteRecursive(t, make(map[types.Type]bool), conv, substitutions)
}

// ToLisetteNilable converts a Go type to Lisette, wrapping pointer and
// interface types in Option<>. Used for struct fields and collection elements
// where Go pointers/interfaces can be nil.
func ToLisetteNilable(t types.Type, conv *Converter) TypeResult {
	return toLisetteNilableRecursive(t, make(map[types.Type]bool), conv, nil)
}

// convertParamType wraps a `*T` parameter in `Option<>` when it was proven to
// accept nil, for Go APIs where nil means "use the default".
func convertParamType(t types.Type, optional bool, conv *Converter, substitutions map[string]string) TypeResult {
	if optional && isChanGoType(t) {
		return wrapOption(toLisetteWithSubstitutions(t, conv, substitutions))
	}
	if optional {
		return toLisetteNilableRecursive(t, make(map[types.Type]bool), conv, substitutions)
	}
	return toLisetteWithSubstitutions(t, conv, substitutions)
}

// isDemotableGoType reports whether a proven nil path demotes t to Option.
func isDemotableGoType(t types.Type) bool {
	if isNilableGoType(t) {
		return true
	}
	switch types.Unalias(t).Underlying().(type) {
	case *types.Map, *types.Chan:
		return true
	}
	return false
}

func isChanGoType(t types.Type) bool {
	_, ok := types.Unalias(t).Underlying().(*types.Chan)
	return ok
}

func isFuncOrChanGoType(t types.Type) bool {
	_, ok := types.Unalias(t).Underlying().(*types.Signature)
	return ok || isChanGoType(t)
}

// isNamedMap reports whether t is a named map type, such as url.Values.
func isNamedMap(t *types.Named) bool {
	_, ok := t.Underlying().(*types.Map)
	return ok
}

// isNilableGoType reports whether t is a Go-nilable type (pointer or non-empty non-error interface).
func isNilableGoType(t types.Type) bool {
	t = types.Unalias(t)
	switch t := t.(type) {
	case *types.Pointer:
		return true
	case *types.Interface:
		return !t.Empty() && !isErrorInterface(t)
	case *types.Named:
		switch u := t.Underlying().(type) {
		case *types.Pointer:
			return true
		case *types.Interface:
			return !u.Empty() && !isErrorInterface(u)
		}
	}
	return false
}
func toLisetteRecursive(t types.Type, seen map[types.Type]bool, conv *Converter, substitutions map[string]string) TypeResult {
	if seen[t] {
		return TypeResult{LisetteType: "Unknown"}
	}
	seen[t] = true
	defer delete(seen, t)

	switch t := t.(type) {
	case *types.Basic:
		if t.Kind() == types.UnsafePointer && conv != nil {
			return TypeResult{LisetteType: conv.unsafePointerType()}
		}
		return TypeResult{LisetteType: basicToLisette(t)}

	case *types.Slice:
		elem := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: sliceOf(elem.LisetteType)}

	case *types.Array:
		elem := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: arrayOf(elem.LisetteType, t.Len())}

	case *types.Map:
		key := toLisetteRecursive(t.Key(), seen, conv, substitutions)
		if key.SkipReason != nil {
			return key
		}
		val := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if val.SkipReason != nil {
			return val
		}
		return TypeResult{LisetteType: mapOf(key.LisetteType, val.LisetteType)}

	case *types.Pointer:
		elem := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: refOf(elem.LisetteType)}

	case *types.Chan:
		elem := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		switch t.Dir() {
		case types.SendRecv:
			return TypeResult{LisetteType: channelOf(elem.LisetteType)}
		case types.RecvOnly:
			return TypeResult{LisetteType: receiverOf(elem.LisetteType)}
		default: // types.SendOnly
			return TypeResult{LisetteType: senderOf(elem.LisetteType)}
		}

	case *types.Signature:
		return signatureToLisette(t, seen, conv, substitutions)

	case *types.Interface:
		if t.Empty() {
			return TypeResult{LisetteType: "Unknown"}
		}
		if isErrorInterface(t) {
			return TypeResult{LisetteType: "error"}
		}
		return TypeResult{LisetteType: "Unknown"}

	case *types.Named:
		return namedToLisette(t, seen, conv, substitutions, false)

	case *types.TypeParam:
		name := t.Obj().Name()
		if substituted, ok := substitutions[name]; ok {
			return TypeResult{LisetteType: substituted}
		}
		return TypeResult{LisetteType: name}

	case *types.Struct:
		if t.NumFields() == 0 {
			return TypeResult{LisetteType: "()"}
		}
		if conv == nil {
			return TypeResult{SkipReason: anonStructSkip()}
		}
		return conv.internAnonStruct(t)

	case *types.Alias:
		return toLisetteRecursive(t.Rhs(), seen, conv, substitutions)

	default:
		return TypeResult{SkipReason: &SkipReason{
			Code:    "unknown-type",
			Message: fmt.Sprintf("unknown type: %T", t),
		}}
	}
}

// isScalarType returns true if *T should become Option<T> instead of
// Option<Ref<T>>. Excludes uint8/int8 (*byte is typically a raw C pointer).
func isScalarType(t types.Type) bool {
	basic, ok := t.Underlying().(*types.Basic)
	if !ok {
		return false
	}
	switch basic.Kind() {
	case types.Invalid, types.UnsafePointer, types.Uint8, types.Int8:
		return false
	default:
		return true
	}
}

func basicToLisette(t *types.Basic) string {
	switch t.Kind() {
	case types.Bool:
		return "bool"
	case types.Int:
		return "int"
	case types.Int8:
		return "int8"
	case types.Int16:
		return "int16"
	case types.Int32:
		if t.Name() == "rune" {
			return "rune"
		}
		return "int32"
	case types.Int64:
		return "int64"
	case types.Uint:
		return "uint"
	case types.Uint8:
		if t.Name() == "byte" {
			return "byte"
		}
		return "uint8"
	case types.Uint16:
		return "uint16"
	case types.Uint32:
		return "uint32"
	case types.Uint64:
		return "uint64"
	case types.Uintptr:
		return "uintptr"
	case types.Float32:
		return "float32"
	case types.Float64:
		return "float64"
	case types.Complex64:
		return "complex64"
	case types.Complex128:
		return "complex128"
	case types.String:
		return "string"
	case types.UnsafePointer:
		return "Unknown"
	default:
		return "Unknown"
	}
}

func signatureToLisette(signature *types.Signature, seen map[types.Type]bool, conv *Converter, substitutions map[string]string) TypeResult {
	var params []string

	param := signature.Params()
	var nilable []string
	top := conv != nil && !conv.inSignature
	if top {
		nilable = conv.cfg.NilableCallbackParams(conv.currentPkgPath, conv.symbolKey)
		conv.inSignature = true
		defer func() { conv.inSignature = false }()
	}
	for i, param := range slices.Collect(param.Variables()) {
		paramType := writableRecursive(param.Type(), seen, conv, substitutions, false)
		if paramType.SkipReason != nil {
			return paramType
		}
		if slices.Contains(nilable, param.Name()) || slices.Contains(nilable, strconv.Itoa(i)) {
			paramType.LisetteType = optionOf(paramType.LisetteType)
		}
		params = append(params, paramType.LisetteType)
	}

	if signature.Variadic() && param.Len() > 0 {
		lastIdx := len(params) - 1
		params[lastIdx] = sliceToVarArgs(params[lastIdx])
	}

	returnType := "()"
	if signature.Results().Len() > 0 {
		if top {
			conv.nilableCallbackReturn = conv.cfg.IsNilableCallbackReturn(conv.currentPkgPath, conv.symbolKey)
		}
		ret := returnsToLisetteRecursive(signature, seen, conv, nil, "", substitutions)
		if ret.SkipReason != nil {
			return ret
		}
		returnType = ret.LisetteType
	}

	return TypeResult{LisetteType: fmt.Sprintf("fn(%s) -> %s", strings.Join(params, ", "), returnType)}
}

func namedToLisette(t *types.Named, seen map[types.Type]bool, conv *Converter, substitutions map[string]string, writableArguments bool) TypeResult {
	obj := t.Obj()
	pkg := obj.Pkg()

	if obj.Name() == "error" && pkg == nil {
		return TypeResult{LisetteType: "error"}
	}

	isExternal := false
	pkgPrefix := ""
	if pkg != nil && conv != nil && pkg.Path() != conv.currentPkgPath {
		if extract.IsInternalPackagePath(pkg.Path()) {
			return TypeResult{SkipReason: &SkipReason{
				Code:    "internal-package-ref",
				Message: fmt.Sprintf("references type from internal package %q", pkg.Path()),
			}}
		}
		isExternal = true
		// Sentinel-wrapped path; the emitter resolves it after collision detection.
		pkgPrefix = PkgRef(pkg.Path())
		conv.trackExternalPkg(pkg.Path(), pkg.Name())
	}

	if !isExternal && !obj.Exported() {
		if conv != nil {
			if alias, ok := conv.aliases()[obj]; ok {
				return TypeResult{LisetteType: SelfQualify(pkg.Name(), alias.Name(), 0)}
			}
		}
		if conv != nil && !conv.hasReachableUnexportedType(t) {
			return TypeResult{LisetteType: "Unknown"}
		}
		if namedImplementsError(t) {
			return TypeResult{LisetteType: "error"}
		}
		if conv != nil {
			if iface := conv.bestImplementedInterface(t); iface != nil {
				return toLisetteRecursive(iface, seen, conv, substitutions)
			}
		}
		if s, ok := t.Underlying().(*types.Struct); ok && s.NumFields() > 0 {
			return TypeResult{SkipReason: &SkipReason{
				Code:    "opaque-unexported-struct",
				Message: fmt.Sprintf("underlying type %q is unexported", obj.Name()),
			}}
		}
		return toLisetteRecursive(t.Underlying(), seen, conv, substitutions)
	}

	typeName := obj.Name()

	typeArgs := t.TypeArgs()
	if typeArgs != nil && typeArgs.Len() > 0 {
		var args []string
		for arg := range typeArgs.Types() {
			var result TypeResult
			if writableArguments {
				result = writableRecursive(arg, seen, conv, substitutions, false)
			} else {
				result = toLisetteRecursive(arg, seen, conv, substitutions)
			}
			if result.SkipReason != nil {
				return result
			}
			args = append(args, result.LisetteType)
		}
		if isExternal {
			typeName = pkgPrefix + "." + obj.Name()
		} else if pkg != nil {
			typeName = SelfQualify(pkg.Name(), obj.Name(), t.Origin().TypeParams().Len())
		}
		return TypeResult{LisetteType: fmt.Sprintf("%s<%s>", typeName, strings.Join(args, ", "))}
	}

	if pkg == nil {
		return TypeResult{LisetteType: obj.Name()}
	}

	if isExternal {
		return TypeResult{LisetteType: pkgPrefix + "." + obj.Name()}
	}

	return TypeResult{LisetteType: SelfQualify(pkg.Name(), obj.Name(), 0)}
}

// preludeGenericArity lists the prelude generics that an own type of the same name and arity shadows.
var preludeGenericArity = map[string]int{
	"Option": 1, "Result": 2, "Partial": 2,
	"Ref": 1, "Slice": 1, "EnumeratedSlice": 1, "Map": 2,
	"Channel": 1, "Sender": 1, "Receiver": 1, "VarArgs": 1,
}

// builtinNameCollisions bind at every arity, so a package's own type of that name
// always needs qualifying. Only `Array` (the checker's fixed-size `Array<T, N>`).
var builtinNameCollisions = map[string]bool{"Array": true}

// CollidesWithBuiltinType reports whether a bare `name` at `arity` binds to a built-in.
func CollidesWithBuiltinType(typeName string, arity int) bool {
	if builtinNameCollisions[typeName] {
		return true
	}
	a, ok := preludeGenericArity[typeName]
	return ok && a == arity
}

// SelfQualify qualifies a colliding type name with its package (declarations stay bare).
func SelfQualify(pkgName, typeName string, arity int) string {
	if CollidesWithBuiltinType(typeName, arity) {
		return pkgName + "." + typeName
	}
	return typeName
}

// wrapOption wraps a converted type in `Option<...>`, propagating SkipReason.
func wrapOption(r TypeResult) TypeResult {
	if r.SkipReason != nil {
		return r
	}
	return TypeResult{LisetteType: optionOf(r.LisetteType)}
}

// WritableFieldType renders a struct-field or newtype-underlying type with `mut` at every writable layer.
func WritableFieldType(t types.Type, conv *Converter) TypeResult {
	return writableRecursive(t, make(map[types.Type]bool), conv, nil, true)
}

// writableParamType renders a mutated parameter's type with `mut` at every writable layer.
func writableParamType(t types.Type, optional bool, conv *Converter, substitutions map[string]string) TypeResult {
	// Option<T> would pass a copy, so the write would not reach the caller.
	if ptr, ok := types.Unalias(t).(*types.Pointer); ok && optional && isScalarType(ptr.Elem()) {
		return wrapOption(writableRecursive(t, make(map[types.Type]bool), conv, substitutions, false))
	}
	if iface, ok := t.Underlying().(*types.Interface); ok && iface.Empty() {
		rendered := writableBase(t, make(map[types.Type]bool), conv, substitutions, optional)
		if rendered.SkipReason == nil {
			rendered.LisetteType = "mut " + rendered.LisetteType
		}
		return rendered
	}
	return writableRecursive(t, make(map[types.Type]bool), conv, substitutions, optional)
}

// outerWritableType carries `mut` on the outermost layer only. A named type
// is left alone, since its qualifier unlocks the whole declaration rather
// than one layer, and the shared storage sits inside.
func outerWritableType(t types.Type, seen map[types.Type]bool, conv *Converter, substitutions map[string]string) TypeResult {
	rendered := toLisetteRecursive(t, seen, conv, substitutions)
	concrete := concreteResultType(t)
	if rendered.SkipReason != nil || !carriesWritePermission(concrete) {
		return rendered
	}
	if _, named := types.Unalias(concrete).(*types.Named); named {
		return rendered
	}
	return TypeResult{LisetteType: "mut " + rendered.LisetteType}
}

// writableBase is the read-only rendering the writable one decorates.
func writableBase(t types.Type, seen map[types.Type]bool, conv *Converter, substitutions map[string]string, nilable bool) TypeResult {
	if nilable {
		return toLisetteNilableRecursive(t, seen, conv, substitutions)
	}
	return toLisetteRecursive(t, seen, conv, substitutions)
}

func writableRecursive(t types.Type, seen map[types.Type]bool, conv *Converter, substitutions map[string]string, nilable bool) TypeResult {
	switch u := t.(type) {
	case *types.Pointer:
		if nilable && isScalarType(u.Elem()) {
			return toLisetteNilableRecursive(t, seen, conv, substitutions)
		}
		var elem TypeResult
		if _, isNamed := types.Unalias(u.Elem()).(*types.Named); isNamed && !writesOnlyThroughTypeArguments(u.Elem()) {
			elem = writableBase(u.Elem(), seen, conv, substitutions, false)
		} else {
			elem = writableRecursive(u.Elem(), seen, conv, substitutions, false)
		}
		if elem.SkipReason != nil {
			return elem
		}
		rendered := "mut " + refOf(elem.LisetteType)
		if nilable {
			rendered = optionOf(rendered)
		}
		return TypeResult{LisetteType: rendered}

	case *types.Slice:
		elem := writableRecursive(u.Elem(), seen, conv, substitutions, nilable)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: "mut " + sliceOf(elem.LisetteType)}

	case *types.Map:
		key := writableRecursive(u.Key(), seen, conv, substitutions, false)
		if key.SkipReason != nil {
			return key
		}
		val := writableRecursive(u.Elem(), seen, conv, substitutions, nilable)
		if val.SkipReason != nil {
			return val
		}
		rendered := "mut " + mapOf(key.LisetteType, val.LisetteType)
		if nilable {
			rendered = optionOf(rendered)
		}
		return TypeResult{LisetteType: rendered}

	case *types.Array:
		elem := writableRecursive(u.Elem(), seen, conv, substitutions, nilable)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: arrayOf(elem.LisetteType, u.Len())}

	case *types.Named:
		if carriesWritePermission(u) {
			if writesOnlyThroughTypeArguments(u) {
				return namedToLisette(u, seen, conv, substitutions, true)
			}
			// Option goes outside `mut`: Option<mut url.Values>.
			wrapNil := nilable && isNamedMap(u)
			rendered := writableBase(t, seen, conv, substitutions, nilable && !wrapNil)
			if rendered.SkipReason != nil {
				return rendered
			}
			rendered.LisetteType = "mut " + rendered.LisetteType
			if wrapNil {
				rendered.LisetteType = optionOf(rendered.LisetteType)
			}
			return rendered
		}
		return writableBase(t, seen, conv, substitutions, nilable)

	case *types.TypeParam:
		rendered := writableBase(t, seen, conv, substitutions, nilable)
		if rendered.SkipReason != nil {
			return rendered
		}
		if core := coreType(u); core != nil && carriesWritePermission(core) {
			rendered.LisetteType = "mut " + rendered.LisetteType
		}
		return rendered

	case *types.Struct:
		rendered := writableBase(t, seen, conv, substitutions, nilable)
		if rendered.SkipReason == nil && carriesWritePermission(u) {
			rendered.LisetteType = "mut " + rendered.LisetteType
		}
		return rendered

	case *types.Alias:
		return writableRecursive(u.Rhs(), seen, conv, substitutions, nilable)

	default:
		return writableBase(t, seen, conv, substitutions, nilable)
	}
}

// toLisetteNilableRecursive converts a Go type to Lisette in a nilable context.
// Pointers become Option<Ref<T>>, named non-error interfaces become Option<Name>,
// function types (including named func aliases) become Option<fn(...)> /
// Option<Name>, and maps (including named map types) become Option<Map<K,V>> /
// Option<Name>. Those Go values are nilable, and zero-value (nil) is meaningful
// in struct literals.
// The nilable flag propagates into collection element types (Slice, Map values).
func toLisetteNilableRecursive(t types.Type, seen map[types.Type]bool, conv *Converter, substitutions map[string]string) TypeResult {
	switch t := t.(type) {
	case *types.Pointer:
		elem := toLisetteRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		if isScalarType(t.Elem()) {
			return TypeResult{LisetteType: optionOf(elem.LisetteType)}
		}
		return TypeResult{LisetteType: optionOf(refOf(elem.LisetteType))}

	case *types.Signature:
		return wrapOption(toLisetteRecursive(t, seen, conv, substitutions))

	case *types.Named:
		switch u := t.Underlying().(type) {
		case *types.Interface:
			if !u.Empty() && !isErrorInterface(u) {
				return wrapOption(namedToLisette(t, seen, conv, substitutions, false))
			}
		case *types.Signature, *types.Map:
			return wrapOption(namedToLisette(t, seen, conv, substitutions, false))
		}
		return namedToLisette(t, seen, conv, substitutions, false)

	case *types.Slice:
		elem := toLisetteNilableRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: sliceOf(elem.LisetteType)}

	case *types.Array:
		elem := toLisetteNilableRecursive(t.Elem(), seen, conv, substitutions)
		if elem.SkipReason != nil {
			return elem
		}
		return TypeResult{LisetteType: arrayOf(elem.LisetteType, t.Len())}

	case *types.Map:
		key := toLisetteRecursive(t.Key(), seen, conv, substitutions)
		if key.SkipReason != nil {
			return key
		}
		val := toLisetteNilableRecursive(t.Elem(), seen, conv, substitutions)
		if val.SkipReason != nil {
			return val
		}
		return TypeResult{LisetteType: mapOf(key.LisetteType, val.LisetteType)}

	case *types.Alias:
		return toLisetteNilableRecursive(t.Rhs(), seen, conv, substitutions)

	default:
		return toLisetteRecursive(t, seen, conv, substitutions)
	}
}

func namedImplementsError(t *types.Named) bool {
	errorIface := universeErrorInterface()
	if errorIface == nil {
		return false
	}
	return types.Implements(t, errorIface) || types.Implements(types.NewPointer(t), errorIface)
}

func isErrorInterface(_interface *types.Interface) bool {
	if _interface.NumMethods() != 1 {
		return false
	}

	method := _interface.Method(0)
	if method.Name() != "Error" {
		return false
	}

	signature, ok := method.Type().(*types.Signature)
	if !ok {
		return false
	}

	if signature.Params().Len() != 0 {
		return false
	}

	if signature.Results().Len() != 1 {
		return false
	}

	returnType, ok := signature.Results().At(0).Type().(*types.Basic)
	if !ok {
		return false
	}

	return returnType.Kind() == types.String
}
