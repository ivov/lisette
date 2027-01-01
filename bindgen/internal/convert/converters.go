package convert

import (
	"fmt"
	"go/ast"
	"go/constant"
	"go/token"
	"go/types"
	"slices"
	"strings"

	"github.com/ivov/lisette/bindgen/internal/extract"
)

var ReservedKeywords = map[string]bool{
	"fn": true, "let": true, "if": true, "else": true,
	"match": true, "enum": true, "struct": true, "type": true,
	"interface": true, "impl": true, "const": true, "var": true,
	"return": true, "defer": true, "import": true, "mut": true,
	"pub": true, "for": true, "in": true, "while": true,
	"loop": true, "break": true, "continue": true, "select": true,
	"task": true, "try": true, "recover": true, "self": true,
	"as": true, "assert": true,
}

func sanitizeParamName(name string) string {
	if ReservedKeywords[name] {
		return name + "_"
	}

	if len(name) > 0 && name[0] >= 'A' && name[0] <= 'Z' {
		return strings.ToLower(name[:1]) + name[1:]
	}

	return name
}

// liftReflectionDecodeParams returns (specs, nil) when not whitelisted or no
// `interface{}` params are liftable; the index map encodes per-param
// `mut Ref<T>` rewrites for the caller to apply during the param loop.
func (c *Converter) liftReflectionDecodeParams(
	sig *types.Signature,
	qualifiedName string,
	specs TypeParamSpecs,
) (TypeParamSpecs, map[int]string) {
	if !c.cfg.IsReflectionDecode(c.currentPkgPath, qualifiedName) {
		return specs, nil
	}
	used := make(map[string]bool, len(specs))
	for _, s := range specs {
		used[s.Name] = true
	}
	var overrides map[int]string
	params := sig.Params()
	for i := 0; i < params.Len(); i++ {
		if sig.Variadic() && i == params.Len()-1 {
			continue
		}
		t := params.At(i).Type()
		for {
			alias, ok := t.(*types.Alias)
			if !ok {
				break
			}
			t = alias.Rhs()
		}
		iface, ok := t.(*types.Interface)
		if !ok || !iface.Empty() || isErrorInterface(iface) {
			continue
		}
		name := freshTypeParamName(used)
		used[name] = true
		specs = append(specs, TypeParamSpec{Name: name})
		if overrides == nil {
			overrides = make(map[int]string)
		}
		overrides[i] = "mut " + refOf(name)
	}
	return specs, overrides
}

func freshTypeParamName(used map[string]bool) string {
	if !used["T"] {
		return "T"
	}
	for n := 2; ; n++ {
		candidate := fmt.Sprintf("T%d", n)
		if !used[candidate] {
			return candidate
		}
	}
}

func (c *Converter) convertFunction(result *ConvertResult, symbolExport extract.SymbolExport) {
	if _, ok := symbolExport.Obj.(*types.Builtin); ok {
		result.SkipReason = &SkipReason{Code: "unrepresentable-builtin", Message: "Go expands this builtin at compile time, so it has no function signature"}
		return
	}
	signature, ok := symbolExport.GoType.(*types.Signature)
	if !ok {
		result.SkipReason = &SkipReason{Code: "invalid-signature", Message: "not a function signature"}
		return
	}

	// Scan first: param/return processing must observe `S ~[]E` substitutions.
	typeParams, substitutions, recipe, skip := collectTypeParams(signature.TypeParams(), false, c)
	if skip != nil {
		result.SkipReason = skip
		return
	}
	for i := range typeParams {
		if typeParams[i].Terms != "" {
			typeParams[i].Bound = ""
		}
	}
	result.TypeParams = typeParams
	if len(substitutions) > 0 {
		result.CollapsedTypeParamRecipe = recipe
	}
	c.applySupersededBy(result, result.Name)

	liftedSpecs, paramOverrides := c.liftReflectionDecodeParams(signature, result.Name, result.TypeParams)
	if len(liftedSpecs) > len(result.TypeParams) && result.CollapsedTypeParamRecipe == nil {
		result.CollapsedTypeParamRecipe = append([]string{}, recipe...)
	}
	result.TypeParams = liftedSpecs

	params, skip := c.convertParams(signature, symbolExport.Obj, result.Name, result.Name, paramOverrides, true, substitutions)
	if skip != nil {
		result.SkipReason = skip
		return
	}
	result.Params = params

	returnType := c.applyReturnType(result, signature, symbolExport.Obj, result.Name, substitutions)

	c.resolveNilability(result, signature, returnType, nilabilityDecision{
		obj:     symbolExport.Obj,
		lookups: []configKey{{c.currentPkgPath, result.Name}},
		heuristicNonNil: func(isSinglePointerReturn bool) bool {
			if looksLikeConstructor(result.Name) {
				return true
			}
			if isSinglePointerReturn && isPointerBoxingFunction(signature) {
				return true
			}
			if isSinglePointerReturn && isIteratorReturnType(signature) {
				return true
			}
			if isSinglePointerReturn && c.isManyToOneFactory(signature) {
				return true
			}
			if isSinglePointerReturn && c.hasMatchingSelfReturningMethod(result.Name, signature) {
				return true
			}
			return false
		},
	})
}

// applySentinelInt rewrites a bare `int` return into `Option<int>` when
// the config declares a sentinel; emit then writes the matching flag.
func (c *Converter) applySentinelInt(result *ConvertResult, qualifiedName string) {
	if result.ReturnType != "int" {
		return
	}
	value, ok := c.cfg.SentinelInt(c.currentPkgPath, qualifiedName)
	if !ok {
		return
	}
	result.ReturnType = "Option<int>"
	result.SentinelInt = &value
}

func (c *Converter) applySupersededBy(result *ConvertResult, qualifiedName string) {
	if successor, ok := c.cfg.SupersededBy(c.currentPkgPath, qualifiedName); ok {
		result.SupersededBy = successor
	}
}

func (c *Converter) convertParams(sig *types.Signature, obj types.Object, lookupName, methodName string, paramOverrides map[int]string, directEligible bool, substitutions map[string]string) ([]FunctionParameter, *SkipReason) {
	mutParams := c.cfg.MutatingParams(c.currentPkgPath, lookupName)
	nonMutParams := c.cfg.NonMutatingParams(c.currentPkgPath, lookupName)
	mutation, _ := c.mutation.Function(obj)
	declaring, _ := obj.(*types.Func)

	params := sig.Params()
	names := paramNames(sig)
	var out []FunctionParameter
	defer func(key string) { c.symbolKey = key }(c.symbolKey)
	for i := 0; i < params.Len(); i++ {
		param := params.At(i)
		c.symbolKey = lookupName + "." + param.Name()
		isVariadicTail := sig.Variadic() && i == params.Len()-1
		name := names[i]

		var paramType TypeResult
		directHandled := false
		optional := false
		if named, ok := c.directHandleIfEligible(param.Type(), directEligible); ok {
			paramType = TypeResult{LisetteType: named.Obj().Name()}
			directHandled = true
		} else {
			optional = declaring != nil && c.nilness.Params().Optional(declaring, i)
			paramType = convertParamType(param.Type(), optional, c, substitutions)
		}
		if paramType.SkipReason != nil {
			return nil, paramType.SkipReason
		}

		typeStr := paramType.LisetteType
		if !directHandled && !isVariadicTail &&
			isMutableParam(mutation.Mutates(i), mutParams, nonMutParams, name, param.Type(), methodName) {
			writable := writableParamType(param.Type(), optional, c, substitutions)
			if writable.SkipReason != nil {
				return nil, writable.SkipReason
			}
			typeStr = writable.LisetteType
		}
		if isVariadicTail {
			rendered, skip := c.variadicType(typeStr, param.Type(), mutation, mutParams, nonMutParams, i, name, substitutions)
			if skip != nil {
				return nil, skip
			}
			typeStr = rendered
		}
		if override, ok := paramOverrides[i]; ok {
			typeStr = override
		}

		out = append(out, FunctionParameter{Name: name, Type: typeStr})
	}
	return out, nil
}

func (c *Converter) applyReturnType(result *ConvertResult, sig *types.Signature, obj types.Object, lookupName string, substitutions map[string]string) TypeResult {
	returnType := returnsToLisetteWithSubstitutions(sig, c, obj, lookupName, substitutions)
	if returnType.LisetteType != "" {
		result.ReturnType = returnType.LisetteType
	} else if returnType.SkipReason != nil {
		result.ReturnType = "Unknown"
	}
	if returnType.SkipReason != nil {
		result.SkipNote = returnType.SkipReason
	}
	result.CommaOk = returnType.CommaOk
	c.applySentinelInt(result, lookupName)
	return returnType
}

type configKey struct {
	pkgPath string
	name    string
}

type nilabilityDecision struct {
	obj types.Object
	// lookups: config keys consulted in order, first match wins.
	lookups []configKey
	// heuristicNonNil: kind-specific rules, used only when there is no body to analyze.
	heuristicNonNil func(isSinglePointerReturn bool) bool
}

// resolveNilability wraps the return in Option<> unless body proof, a name
// heuristic, or config pins it non-nilable (in that precedence).
func (c *Converter) resolveNilability(result *ConvertResult, sig *types.Signature, returnType TypeResult, d nilabilityDecision) {
	isSingleNilableReturn := isSingleNilableResult(sig)
	if isSingleNilableReturn && returnType.IsDirectError {
		isSingleNilableReturn = false
	}
	isSinglePointerReturn := isSingleNilableReturn && isSinglePointerResult(sig)

	witnessNilable := false
	if !isSingleNilableReturn && isSingleDemotableResult(sig) {
		facts, ok := c.nilness.Function(d.obj)
		witnessNilable = ok && facts.HasBody && facts.Single == ReturnHasNilPath
	}

	forceNonNilable := false
	if isSingleNilableReturn {
		if facts, ok := c.nilness.Function(d.obj); ok && facts.HasBody {
			forceNonNilable = facts.Single == ReturnProvenNonNil
		} else {
			forceNonNilable = d.heuristicNonNil(isSinglePointerReturn)
		}
	}
	for _, k := range d.lookups {
		if forceNonNilable {
			break
		}
		forceNonNilable = c.cfg.IsNonNilableReturn(k.pkgPath, k.name)
	}

	forceNilable := false
	for _, k := range d.lookups {
		if forceNilable {
			break
		}
		forceNilable = c.cfg.ShouldWrapNilableReturn(k.pkgPath, k.name)
	}

	if ((isSingleNilableReturn || witnessNilable) && !forceNonNilable) ||
		(forceNilable && !returnType.NilableReturnApplied) {
		result.ReturnType = optionOf(result.ReturnType)
	}
}

func (c *Converter) convertMethod(result *ConvertResult, symbolExport extract.SymbolExport) {
	signature, ok := symbolExport.GoType.(*types.Signature)
	if !ok {
		result.SkipReason = &SkipReason{Code: "invalid-signature", Message: "not a method signature"}
		return
	}

	if symbolExport.ReceiverVariable != nil {
		if symbolExport.IsPromoted {
			typeName := c.declaredName(symbolExport.BaseType)
			typeParams := extractReceiverTypeParams(symbolExport.BaseType, c)
			_, isPointerReceiver := symbolExport.ReceiverVariable.Type().(*types.Pointer)

			recvLisetteType := typeName
			if isPointerReceiver {
				recvLisetteType = refOf(typeName)
			}

			result.Receiver = &Receiver{
				Name:         symbolExport.ReceiverVariable.Name(),
				Type:         recvLisetteType,
				IsPointer:    isPointerReceiver,
				BaseTypeName: typeName,
				TypeParams:   typeParams,
			}
		} else {
			isPointerReceiver := false
			typeName := ""
			var typeParams TypeParamSpecs
			if pointer, ok := symbolExport.ReceiverVariable.Type().(*types.Pointer); ok {
				isPointerReceiver = true
				if named, ok := types.Unalias(pointer.Elem()).(*types.Named); ok {
					typeName = c.declaredName(named)
					typeParams = extractReceiverTypeParams(named, c)
				}
			} else if named, ok := types.Unalias(symbolExport.ReceiverVariable.Type()).(*types.Named); ok {
				typeName = c.declaredName(named)
				typeParams = extractReceiverTypeParams(named, c)
			}

			// An unexported same-package struct receiver renders by its bare name;
			// ToLisette has no name for it, so bypass it.
			var recvLisetteType string
			if _, ok := unexportedSamePkgStruct(symbolExport.ReceiverVariable.Type(), c); ok {
				recvLisetteType = typeName
				if isPointerReceiver {
					recvLisetteType = refOf(typeName)
				}
			} else {
				recvType := ToLisette(symbolExport.ReceiverVariable.Type(), c)
				if recvType.SkipReason != nil {
					result.SkipReason = recvType.SkipReason
					return
				}
				recvLisetteType = recvType.LisetteType
			}

			result.Receiver = &Receiver{
				Name:         symbolExport.ReceiverVariable.Name(),
				Type:         recvLisetteType,
				IsPointer:    isPointerReceiver,
				BaseTypeName: typeName,
				TypeParams:   typeParams,
			}
		}

		if result.Receiver != nil {
			if mutation, ok := c.mutation.Function(symbolExport.Obj); ok {
				if mutation.ReceiverMutates && !result.Receiver.IsPointer {
					result.Receiver.Mutable = true
				}
				if !mutation.ReceiverMutates {
					result.Receiver.ProvenReadOnly = true
				}
			}
		}
	}

	// A seal is recorded by identity and receiver only. Its params and return are
	// unused and may be unrepresentable.
	if symbolExport.Unexported || c.sealedByInternalType(signature) {
		result.SealId = sealIdentity(symbolExport.Obj, signature)
		return
	}

	qualifiedName := result.Name
	if result.Receiver != nil && result.Receiver.BaseTypeName != "" {
		qualifiedName = result.Receiver.BaseTypeName + "." + result.Name
	}
	c.symbolKey = qualifiedName
	if result.Receiver != nil && c.cfg.MutatesReceiver(c.currentPkgPath, qualifiedName) {
		result.Receiver.Mutable = true
		result.Receiver.ProvenReadOnly = false
	}
	c.applySupersededBy(result, qualifiedName)

	methodSpecs, _, _, skip := collectTypeParams(signature.TypeParams(), false, c)
	if skip != nil {
		result.SkipReason = skip
		return
	}
	liftedSpecs, paramOverrides := c.liftReflectionDecodeParams(signature, qualifiedName, methodSpecs)

	params, skip := c.convertParams(signature, symbolExport.Obj, qualifiedName, result.Name, paramOverrides, true, nil)
	if skip != nil {
		result.SkipReason = skip
		return
	}
	result.Params = params

	returnType := c.applyReturnType(result, signature, symbolExport.Obj, qualifiedName, nil)

	lookups := []configKey{{c.currentPkgPath, qualifiedName}}
	if symbolExport.IsPromoted && symbolExport.OriginalTypeName != "" {
		lookups = append(lookups, configKey{symbolExport.OriginalPkgPath, symbolExport.OriginalTypeName + "." + result.Name})
	}
	c.resolveNilability(result, signature, returnType, nilabilityDecision{
		obj:     symbolExport.Obj,
		lookups: lookups,
		heuristicNonNil: func(isSinglePointerReturn bool) bool {
			if looksLikeConstructor(result.Name) {
				return true
			}
			if isSinglePointerReturn && result.Receiver != nil && !looksLikeNavigationMethod(result.Name) {
				if isSelfReturning(signature, result.Receiver.BaseTypeName) ||
					c.isUniformPointerReturnType(result.Receiver.BaseTypeName) ||
					c.isMajorityPointerReturnType(result.Receiver.BaseTypeName) {
					return true
				}
			}
			if isSinglePointerReturn && symbolExport.IsPromoted && symbolExport.OriginalTypeName != "" {
				if isSelfReturning(signature, symbolExport.OriginalTypeName) {
					return true
				}
			}
			if isSinglePointerReturn && isIteratorReturnType(signature) {
				return true
			}
			return false
		},
	})

	if symbolExport.BaseType != nil {
		_, substitutions, _, skip := collectTypeParams(symbolExport.BaseType.TypeParams(), false, c)
		if skip != nil {
			result.SkipReason = skip
			return
		}
		if len(substitutions) > 0 {
			result.SkipReason = &SkipReason{
				Code:    "collapsed-type-param",
				Message: "receiver type has a shape-collapsed type parameter",
			}
			return
		}
	}

	result.TypeParams = liftedSpecs

	if isFluentBuilderCandidate(result, symbolExport, signature) {
		if fn := c.findFuncDecl(symbolExport.Obj); fn != nil && isFluentMethod(fn, ncGetReceiverName(fn)) {
			if !c.cfg.ShouldDenyUnusedValue(c.currentPkgPath, qualifiedName) {
				result.BuilderMethod = true
			}
		}
	}
}

// isFluentBuilderCandidate gates AST inspection. Clone/Copy return new values despite the fluent shape.
func isFluentBuilderCandidate(result *ConvertResult, exp extract.SymbolExport, sig *types.Signature) bool {
	if result.Receiver == nil || !result.Receiver.IsPointer {
		return false
	}
	if result.Name == "Clone" || result.Name == "Copy" {
		return false
	}
	return returnIsReceiverShaped(sig)
}

// leftmostIdent walks `recv.A(...).B(...)` chains so the receiver can be detected at the head.
func leftmostIdent(expr ast.Expr) *ast.Ident {
	switch e := expr.(type) {
	case *ast.Ident:
		return e
	case *ast.SelectorExpr:
		return leftmostIdent(e.X)
	case *ast.CallExpr:
		return leftmostIdent(e.Fun)
	}
	return nil
}

// returnIsReceiverShaped filters out delegation that returns unrelated types (e.g. `*Alpha.At -> color.Color`) and Result/Option-wrapped returns where unused_value cannot fire.
func returnIsReceiverShaped(sig *types.Signature) bool {
	recv := sig.Recv()
	if recv == nil {
		return false
	}
	results := sig.Results()
	if results.Len() != 1 {
		return false
	}
	recvPtr, ok := recv.Type().(*types.Pointer)
	if !ok {
		return false
	}
	recvNamed, ok := recvPtr.Elem().(*types.Named)
	if !ok {
		return false
	}

	if retNamed := singlePointerReturnNamed(sig); retNamed != nil && retNamed == recvNamed {
		return true
	}
	retNamed, ok := results.At(0).Type().(*types.Named)
	if !ok {
		return false
	}
	if retNamed == recvNamed {
		return true
	}
	if iface, ok := retNamed.Underlying().(*types.Interface); ok && !iface.Empty() {
		return types.Implements(recvPtr, iface)
	}
	return false
}

func (c *Converter) finalizeInterfaceBuilders(symbols []convertedSymbol) {
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}

	concreteBuilders := make(map[string]map[string]bool)
	for _, symbol := range symbols {
		r := symbol.result
		if r.Kind != extract.ExportMethod || r.Receiver == nil || !r.BuilderMethod {
			continue
		}
		methods, ok := concreteBuilders[r.Receiver.BaseTypeName]
		if !ok {
			methods = make(map[string]bool)
			concreteBuilders[r.Receiver.BaseTypeName] = methods
		}
		methods[r.Name] = true
	}
	if len(concreteBuilders) == 0 {
		return
	}

	scope := c.pkg.Types.Scope()
	for i := range symbols {
		result := &symbols[i].result
		if result.Kind != extract.ExportType || !result.IsInterface || len(result.InterfaceMethods) == 0 {
			continue
		}
		ifaceObj := scope.Lookup(result.Name)
		if ifaceObj == nil {
			continue
		}
		ifaceNamed, ok := ifaceObj.Type().(*types.Named)
		if !ok {
			continue
		}
		iface, ok := ifaceNamed.Underlying().(*types.Interface)
		if !ok {
			continue
		}
		for mi := range result.InterfaceMethods {
			methodName := result.InterfaceMethods[mi].Name
			for concreteName, builderMethods := range concreteBuilders {
				if !builderMethods[methodName] {
					continue
				}
				concreteObj := scope.Lookup(concreteName)
				if concreteObj == nil {
					continue
				}
				concreteNamed, ok := concreteObj.Type().(*types.Named)
				if !ok {
					continue
				}
				if types.Implements(types.NewPointer(concreteNamed), iface) {
					result.InterfaceMethods[mi].BuilderMethod = true
					break
				}
			}
		}
	}
}

// isFluentMethod excludes trivial `return self` getters — real fluent setters either do work before returning or delegate via a method call on the receiver.
func isFluentMethod(fn *ast.FuncDecl, recvName string) bool {
	if fn == nil || fn.Body == nil || recvName == "" {
		return false
	}

	hasReturn := false
	allMatchRecv := true
	anyCallOnRecv := false
	ast.Inspect(fn.Body, func(n ast.Node) bool {
		if _, ok := n.(*ast.FuncLit); ok {
			return false
		}
		ret, ok := n.(*ast.ReturnStmt)
		if !ok {
			return true
		}
		if len(ret.Results) != 1 {
			allMatchRecv = false
			return true
		}
		hasReturn = true
		switch r := ret.Results[0].(type) {
		case *ast.Ident:
			if r.Name != recvName {
				allMatchRecv = false
			}
		case *ast.CallExpr:
			if id := leftmostIdent(r); id != nil && id.Name == recvName {
				anyCallOnRecv = true
				return true
			}
			allMatchRecv = false
		default:
			allMatchRecv = false
		}
		return true
	})

	if !hasReturn || !allMatchRecv {
		return false
	}
	return len(fn.Body.List) > 1 || anyCallOnRecv
}

func (c *Converter) convertType(result *ConvertResult, exp extract.SymbolExport) {
	if obj, ok := exp.Obj.(*types.TypeName); ok {
		if named, ok := extract.AliasTarget(obj, c.aliases()); ok {
			exp.GoType = named
		}
	}
	if alias, ok := exp.GoType.(*types.Alias); ok {
		if isGenericAlias(alias) {
			result.SkipReason = &SkipReason{
				Code:    "generic-alias",
				Message: "generic type aliases are not yet representable",
			}
			return
		}
		rhs := alias.Rhs()
		t := ToLisette(rhs, c)
		if t.SkipReason != nil {
			if newtype, ok := c.salvageInternalAlias(rhs, t.SkipReason); ok {
				result.LisetteType = newtype
				return
			}
			result.SkipReason = withOpaqueType(t.SkipReason)
			return
		}
		result.LisetteType = t.LisetteType
		result.IsTypeAlias = true
		return
	}

	if basic, ok := exp.GoType.(*types.Basic); ok && basic.Kind() == types.UnsafePointer {
		result.SkipReason = &SkipReason{
			Code:           "unrepresentable-builtin",
			Message:        "Lisette has no untyped pointer type, so it passes the value through as an opaque type",
			EmitOpaqueType: true,
		}
		return
	}

	named, ok := exp.GoType.(*types.Named)
	if !ok {
		result.SkipReason = &SkipReason{Code: "not-named-type", Message: "expected named type"}
		return
	}
	result.Incomparable, result.ComparableIf = comparability(named)

	typeParams, substitutions, _, skip := collectTypeParams(named.TypeParams(), true, c)
	if skip != nil {
		result.TypeParams = bareTypeParamSpecs(named.TypeParams())
		result.SkipReason = skip
		return
	}
	// Shape collapse (`S ~[]E`) is only supported for functions, not types.
	if len(substitutions) > 0 {
		result.TypeParams = bareTypeParamSpecs(named.TypeParams())
		result.SkipReason = &SkipReason{
			Code:           "collapsed-type-param",
			Message:        "generic type with a shape-collapsed type parameter is not representable",
			EmitOpaqueType: true,
		}
		return
	}
	result.TypeParams = typeParams
	result.UnexportedType = exp.Unexported

	underlying := named.Underlying()

	switch u := underlying.(type) {
	case *types.Struct:
		fields, hasHidden := convertStructFields(u, result.Name, c)
		result.Fields = fields
		result.HasHiddenEmbed = structHasHiddenEmbed(u, result.Fields)
		result.HasHiddenFields = hasHidden
		result.ZeroSafe = c.cfg.IsCuratedZeroSafe(c.currentPkgPath, result.Name)
		result.ZeroUnsafe = c.cfg.IsCuratedZeroUnsafe(c.currentPkgPath, result.Name)

	case *types.Interface:
		result.Constraint = !u.IsMethodSet()
		if isErrorInterface(u) {
			result.LisetteType = "error"
		} else if u.Empty() {
			result.LisetteType = "Unknown"
			result.IsTypeAlias = true
		} else if methods, ok := c.extractInterfaceMethods(u, result.Name); ok {
			result.IsInterface = true
			result.InterfaceMethods = methods
		}

	case *types.Basic:
		result.LisetteType = ToLisette(u, c).LisetteType

	default:
		t := ToLisette(underlying, c)
		if carriesWritePermission(underlying) {
			t = writableRecursive(underlying, make(map[types.Type]bool), c, nil, false)
		}
		if t.SkipReason != nil {
			result.SkipReason = withOpaqueType(t.SkipReason)
			return
		}
		result.LisetteType = t.LisetteType
	}
}

func carriesWritePermission(t types.Type) bool {
	return writableCapability(t, make(map[types.Type]bool), false)
}

func writableCapability(t types.Type, seen map[types.Type]bool, nilable bool) bool {
	if seen[t] {
		return false
	}
	seen[t] = true
	defer delete(seen, t)
	switch u := t.(type) {
	case *types.Alias:
		return writableCapability(u.Rhs(), seen, nilable)
	case *types.Named:
		if fields, ok := u.Underlying().(*types.Struct); ok {
			return structFieldsCarryWrite(fields, seen)
		}
		return writableCapability(u.Underlying(), seen, false)
	case *types.Pointer:
		if nilable && isScalarType(u.Elem()) {
			return false
		}
		return fieldTypeRenders(u.Elem(), make(map[types.Type]bool))
	case *types.Slice, *types.Map:
		return fieldTypeRenders(u, make(map[types.Type]bool))
	case *types.Array:
		return writableCapability(u.Elem(), seen, nilable)
	case *types.Struct:
		return fieldTypeRenders(u, make(map[types.Type]bool)) && structFieldsCarryWrite(u, seen)
	}
	return false
}

func structFieldsCarryWrite(fields *types.Struct, seen map[types.Type]bool) bool {
	emitted, writable := structFieldsRendering(fields, seen)
	return writable || (!emitted && goStorageWritable(fields))
}

func structFieldsRendering(fields *types.Struct, seen map[types.Type]bool) (emitted, writable bool) {
	for field := range fields.Fields() {
		if field.Embedded() {
			shown, embedWritable := embedRendering(field, seen)
			emitted = emitted || shown
			if embedWritable {
				return emitted, true
			}
		} else if field.Exported() && fieldTypeRenders(field.Type(), make(map[types.Type]bool)) {
			emitted = true
			if writableCapability(field.Type(), seen, true) {
				return emitted, true
			}
		}
	}
	return emitted, false
}

func writesOnlyThroughTypeArguments(t types.Type) bool {
	named, ok := types.Unalias(t).(*types.Named)
	if !ok || named.TypeArgs().Len() == 0 || carriesWritePermission(named.Origin()) {
		return false
	}
	fields, ok := named.Origin().Underlying().(*types.Struct)
	if !ok {
		return true
	}
	emitted, _ := structFieldsRendering(fields, make(map[types.Type]bool))
	return emitted
}

func goStorageWritable(t types.Type) bool {
	return storageWritable(t, make(map[types.Type]bool))
}

func storageWritable(t types.Type, seen map[types.Type]bool) bool {
	if seen[t] {
		return false
	}
	seen[t] = true
	switch u := t.Underlying().(type) {
	case *types.Slice, *types.Map, *types.Pointer:
		return true
	case *types.Struct:
		for field := range u.Fields() {
			if storageWritable(field.Type(), seen) {
				return true
			}
		}
	case *types.Array:
		return storageWritable(u.Elem(), seen)
	}
	return false
}

func embedRendering(field *types.Var, seen map[types.Type]bool) (emitted, writable bool) {
	target := field.Type()
	pointer := false
	if ptr, ok := target.(*types.Pointer); ok {
		target, pointer = ptr.Elem(), true
	}
	if named, ok := target.(*types.Named); ok && !named.Obj().Exported() {
		fields, faithful := unexportedEmbedFields(named)
		if !faithful {
			return false, false
		}
		return true, pointer || structFieldsCarryWrite(fields, seen)
	}
	if isGenericAlias(target) || !fieldTypeRenders(target, make(map[types.Type]bool)) {
		return false, false
	}
	return true, pointer || (!embedsReadOnlyAlias(target) && writableCapability(target, seen, true))
}

func embedsReadOnlyAlias(target types.Type) bool {
	_, isAlias := target.(*types.Alias)
	_, isStruct := target.Underlying().(*types.Struct)
	return isAlias && isStruct && writesOnlyThroughTypeArguments(target)
}

func unexportedEmbedFields(named *types.Named) (*types.Struct, bool) {
	if named.TypeParams().Len() > 0 || named.TypeArgs().Len() > 0 {
		return nil, false
	}
	fields, ok := named.Underlying().(*types.Struct)
	if !ok {
		return nil, false
	}
	for field := range fields.Fields() {
		if !field.Embedded() {
			continue
		}
		target := field.Type()
		if ptr, ok := target.(*types.Pointer); ok {
			target = ptr.Elem()
		}
		embedded, ok := target.(*types.Named)
		if !ok {
			return nil, false
		}
		if embedded.Obj().Exported() {
			_, isStruct := embedded.Underlying().(*types.Struct)
			if !isStruct || isGenericAlias(field.Type()) || !fieldTypeRenders(embedded, make(map[types.Type]bool)) {
				return nil, false
			}
			continue
		}
		if _, faithful := unexportedEmbedFields(embedded); !faithful {
			return nil, false
		}
	}
	return fields, true
}

func fieldTypeRenders(t types.Type, seen map[types.Type]bool) bool {
	if seen[t] {
		return true
	}
	seen[t] = true
	defer delete(seen, t)
	switch u := t.(type) {
	case *types.Alias:
		return fieldTypeRenders(u.Rhs(), seen)
	case *types.Named:
		obj := u.Obj()
		if pkg := obj.Pkg(); pkg != nil && extract.IsInternalPackagePath(pkg.Path()) {
			return false
		}
		if fields, ok := u.Underlying().(*types.Struct); ok && !obj.Exported() && fields.NumFields() > 0 && !unexportedStructRenders(u) {
			return false
		}
		for i := range u.TypeArgs().Len() {
			if !fieldTypeRenders(u.TypeArgs().At(i), seen) {
				return false
			}
		}
		return true
	case *types.Pointer:
		return fieldTypeRenders(u.Elem(), seen)
	case *types.Slice:
		return fieldTypeRenders(u.Elem(), seen)
	case *types.Array:
		return fieldTypeRenders(u.Elem(), seen)
	case *types.Chan:
		return fieldTypeRenders(u.Elem(), seen)
	case *types.Map:
		return fieldTypeRenders(u.Key(), seen) && fieldTypeRenders(u.Elem(), seen)
	case *types.Signature:
		return fieldTypeRenders(u.Params(), seen) && fieldTypeRenders(u.Results(), seen)
	case *types.Tuple:
		for variable := range u.Variables() {
			if !fieldTypeRenders(variable.Type(), seen) {
				return false
			}
		}
		return true
	case *types.Struct:
		for i := range u.NumFields() {
			if !u.Field(i).Exported() || u.Tag(i) != "" || !fieldTypeRenders(u.Field(i).Type(), seen) {
				return false
			}
		}
		return true
	}
	return true
}

func unexportedStructRenders(named *types.Named) bool {
	if namedImplementsError(named) {
		return true
	}
	pkg := named.Obj().Pkg()
	if named.TypeParams().Len() > 0 || pkg == nil {
		return false
	}
	candidates := interfaceCandidatesIn(pkg.Scope(), nil)
	for _, imported := range pkg.Imports() {
		candidates = interfaceCandidatesIn(imported.Scope(), candidates)
	}
	for _, candidate := range candidates {
		if types.Implements(named, candidate.Underlying().(*types.Interface)) {
			return true
		}
	}
	return false
}

// withOpaqueType clones reason with EmitOpaqueType set, so a skipped top-level
// type still leaves a `pub type X` placeholder for downstream references.
func withOpaqueType(reason *SkipReason) *SkipReason {
	copied := *reason
	copied.EmitOpaqueType = true
	return &copied
}

func (c *Converter) convertConstant(result *ConvertResult, exp extract.SymbolExport) {
	constObj, ok := exp.Obj.(*types.Const)
	if !ok {
		result.SkipReason = &SkipReason{Code: "invalid-const", Message: "not a constant"}
		return
	}

	val := constObj.Val()
	if val != nil {
		if original := c.getOriginalLiteral(constObj); original != "" {
			result.ConstValue = original
		} else {
			result.ConstValue = formatConstantValue(val)
		}
	}

	actualType := exp.GoType
	if isBasicType(exp.GoType) {
		if rhsType := c.inferRhsType(constObj); rhsType != nil && !isBasicType(rhsType) {
			actualType = rhsType
		}
	}

	if basic, ok := types.Unalias(actualType).(*types.Basic); ok && basic.Info()&types.IsUntyped != 0 {
		switch {
		case basic.Kind() == types.UntypedRune:
			result.LisetteType = "rune"
			return
		case basic.Kind() == types.UntypedInt && val != nil && !fitsInt64(val):
			result.LisetteType = "uint64"
			if c.cfg.IsUintConstant(c.currentPkgPath, result.Name) {
				result.LisetteType = "uint"
			}
			return
		}
	}

	t := ToLisette(actualType, c)
	if t.SkipReason != nil {
		// Const typed by an internal package stays referenceable as an opaque
		// value; the rendered Lisette code emits the qualified name verbatim,
		// and Go preserves the original const's type at the call site. Mirrors
		// the function-return fallback in convertFunction.
		if t.SkipReason.Code == "internal-package-ref" {
			result.LisetteType = "Unknown"
			result.ConstValue = ""
			result.SkipNote = t.SkipReason
			return
		}
		result.SkipReason = t.SkipReason
		return
	}
	result.LisetteType = t.LisetteType
}

func (c *Converter) convertVariable(result *ConvertResult, exp extract.SymbolExport) {
	if named, ok := c.directHandle(exp.GoType); ok {
		result.LisetteType = named.Obj().Name()
		return
	}

	t := ToLisette(exp.GoType, c)
	if t.SkipReason != nil && t.SkipReason.Code != "internal-package-ref" {
		result.SkipReason = t.SkipReason
		return
	}
	if t.SkipReason != nil {
		result.LisetteType = "Unknown"
		result.SkipNote = t.SkipReason
	} else {
		result.LisetteType = t.LisetteType
		if carriesWritePermission(exp.GoType) {
			writable := writableRecursive(exp.GoType, make(map[types.Type]bool), c, nil, false)
			if writable.SkipReason == nil {
				result.LisetteType = writable.LisetteType
			}
		}
	}

	result.ReadOnly = c.hidesGoType(exp.GoType)

	isNilable := isNilableGoType(exp.GoType)
	forceNonNilable := c.cfg.IsNonNilableVar(c.currentPkgPath, result.Name) || c.cfg.IsNonNilableReturn(c.currentPkgPath, result.Name)
	if !forceNonNilable && isNilable {
		forceNonNilable = c.isProvenNonNilVar(exp.Obj)
	}
	if isNilable && !forceNonNilable {
		result.LisetteType = optionOf(result.LisetteType)
	}
}

// comparability reports whether Go never compares a type, or else which type parameters must be comparable.
func comparability(named *types.Named) (incomparable bool, comparableIf []string) {
	required := map[*types.TypeParam]bool{}
	if !canCompare(named.Underlying(), required, map[*types.TypeParam]bool{}) {
		return true, nil
	}
	for i := range named.TypeParams().Len() {
		if param := named.TypeParams().At(i); required[param] {
			comparableIf = append(comparableIf, param.Obj().Name())
		}
	}
	return false, comparableIf
}

// canCompare records the type parameters that must be comparable. A shape can name itself, so it expands once.
func canCompare(t types.Type, required, expanded map[*types.TypeParam]bool) bool {
	switch t := types.Unalias(t).(type) {
	case *types.TypeParam:
		if types.Comparable(t) {
			return true
		}
		if shape, ok := singleTildeTerm(t.Constraint()); ok {
			if expanded[t] {
				return true
			}
			expanded[t] = true
			return canCompare(shape, required, expanded)
		}
		required[t] = true
		return true
	case *types.Named:
		return canCompare(t.Underlying(), required, expanded)
	case *types.Struct:
		for field := range t.Fields() {
			if !canCompare(field.Type(), required, expanded) {
				return false
			}
		}
		return true
	case *types.Array:
		return canCompare(t.Elem(), required, expanded)
	case *types.Slice, *types.Map, *types.Signature:
		return false
	default:
		return true
	}
}

// hidesGoType reports whether t is an unexported type of this package with no exported alias.
func (c *Converter) hidesGoType(t types.Type) bool {
	if pointer, ok := t.(*types.Pointer); ok {
		t = pointer.Elem()
	}
	named, ok := types.Unalias(t).(*types.Named)
	if !ok || named.Obj().Exported() || named.Obj().Pkg() == nil || named.Obj().Pkg().Path() != c.currentPkgPath {
		return false
	}
	_, aliased := c.aliases()[named.Obj()]
	return !aliased
}

// convertStructFields reports whether any real Go field went unrepresented.
func convertStructFields(s *types.Struct, typeName string, c *Converter) ([]StructField, bool) {
	var fields []StructField
	hasHidden := false
	defer func() { c.symbolKey = typeName }()
	for field := range s.Fields() {
		c.symbolKey = typeName + "." + field.Name()
		if !field.Exported() {
			if field.Embedded() && c.EmbedIsFaithful(field) {
				fields = append(fields, embeddedStructField(field, c))
			} else {
				hasHidden = true
			}
			continue
		}
		if field.Embedded() {
			fields = append(fields, embeddedStructField(field, c))
			continue
		}
		fieldType := WritableFieldType(field.Type(), c)
		if fieldType.SkipReason != nil {
			fields = append(fields, StructField{
				Name:       field.Name(),
				SkipReason: fieldType.SkipReason,
			})
			hasHidden = true
			continue
		}
		if isErrorType(field.Type()) && c.cfg.HasNilableError(c.currentPkgPath, c.symbolKey) {
			fieldType.LisetteType = optionOf(fieldType.LisetteType)
		}
		fields = append(fields, StructField{
			Name: field.Name(),
			Type: fieldType.LisetteType,
		})
	}
	return fields, hasHidden
}

// EmbedIsFaithful reports whether bindgen emits field as an `embed`.
func (c *Converter) EmbedIsFaithful(field *types.Var) bool {
	if !field.Exported() {
		named, ok := unexportedSamePkgStruct(field.Type(), c)
		if !ok {
			return false
		}
		st := named.Underlying().(*types.Struct)
		for embed := range st.Fields() {
			if embed.Embedded() && !c.EmbedIsFaithful(embed) {
				return false
			}
		}
		return true
	}
	probe := c.forkProbe()
	return embeddedStructField(field, probe).IsEmbedded
}

// unexportedSamePkgStruct returns the named type behind t (peeling one pointer)
// when it is an unexported struct declared in the package being generated, which
// is emitted as an opaque `#[go(unexported)]` type the outer struct can embed.
func unexportedSamePkgStruct(t types.Type, c *Converter) (*types.Named, bool) {
	if ptr, ok := t.(*types.Pointer); ok {
		t = ptr.Elem()
	}
	named, ok := t.(*types.Named)
	if !ok {
		return nil, false
	}
	obj := named.Obj()
	if obj.Exported() || obj.Pkg() == nil || obj.Pkg().Path() != c.currentPkgPath {
		return nil, false
	}
	if _, ok := named.Underlying().(*types.Struct); !ok {
		return nil, false
	}
	if named.TypeParams().Len() > 0 || named.TypeArgs().Len() > 0 {
		return nil, false
	}
	return named, true
}

func embeddedStructField(field *types.Var, c *Converter) StructField {
	target := field.Type()
	isPointer := false
	if ptr, ok := target.(*types.Pointer); ok {
		target = ptr.Elem()
		isPointer = true
	}
	if named, ok := unexportedSamePkgStruct(target, c); ok {
		ref := named.Obj().Name()
		if isPointer {
			ref = "mut " + refOf(ref)
		} else if carriesWritePermission(named) {
			ref = "mut " + ref
		}
		return StructField{Name: field.Name(), Type: ref, IsEmbedded: true}
	}
	// Generic type aliases are not yet representable, so do not embed one.
	if isGenericAlias(target) {
		return StructField{Name: field.Name(), SkipReason: &SkipReason{
			Code:    "generic-alias-embed",
			Message: "generic type alias embedding is not yet representable",
		}}
	}
	elem := ToLisetteNilable(target, c)
	if elem.SkipReason != nil {
		return StructField{Name: field.Name(), SkipReason: elem.SkipReason}
	}
	_, isStruct := target.Underlying().(*types.Struct)
	bare := elem.LisetteType
	// Keep the alias spelling as the embed target (h.Alias, not its RHS h.Base).
	if isStruct {
		alias, ok := target.(*types.Alias)
		if !ok {
			writable := writableRecursive(field.Type(), make(map[types.Type]bool), c, nil, false)
			return StructField{Name: field.Name(), Type: writable.LisetteType, IsEmbedded: true}
		}
		bare = aliasEmbedTarget(alias, c)
	}
	ref := bare
	if isPointer {
		ref = "mut " + refOf(ref)
	} else if carriesWritePermission(target) && !embedsReadOnlyAlias(target) {
		if isStruct {
			ref = "mut " + ref
		} else {
			writable := WritableFieldType(target, c)
			if writable.SkipReason == nil {
				ref = writable.LisetteType
			}
		}
	}
	if !isStruct {
		return StructField{Name: field.Name(), Type: ref}
	}
	return StructField{Name: field.Name(), Type: ref, IsEmbedded: true}
}

// aliasEmbedTarget returns the alias's own name (qualified when external), not its RHS.
func aliasEmbedTarget(alias *types.Alias, c *Converter) string {
	obj := alias.Obj()
	if pkg := obj.Pkg(); pkg != nil && pkg.Path() != c.currentPkgPath {
		c.trackExternalPkg(pkg.Path(), pkg.Name())
		return fmt.Sprintf("%s.%s", PkgRef(pkg.Path()), obj.Name())
	}
	return obj.Name()
}

// isGenericAlias reports whether t is a generic type alias (or an instantiation of one).
func isGenericAlias(t types.Type) bool {
	alias, ok := t.(*types.Alias)
	if !ok {
		return false
	}
	return alias.TypeParams().Len() > 0 || alias.TypeArgs().Len() > 0
}

// structHasHiddenEmbed reports whether s has an embed bindgen did not emit, so it looks flat but is not.
func structHasHiddenEmbed(s *types.Struct, emitted []StructField) bool {
	goEmbeds := 0
	for field := range s.Fields() {
		if field.Embedded() {
			goEmbeds++
		}
	}
	faithful := 0
	for _, f := range emitted {
		if f.IsEmbedded {
			faithful++
		}
	}
	return goEmbeds > faithful
}

func (c *Converter) getOriginalLiteral(constObj *types.Const) string {
	entry, ok := c.valueSpecFor(constObj)
	if !ok || entry.index >= len(entry.spec.Values) {
		return ""
	}

	var literal string
	switch v := entry.spec.Values[entry.index].(type) {
	case *ast.BasicLit:
		if v.Kind == token.INT {
			literal = v.Value
		}
	case *ast.UnaryExpr:
		// Handle negative numbers: -0x8000
		if v.Op == token.SUB {
			if lit, ok := v.X.(*ast.BasicLit); ok && lit.Kind == token.INT {
				literal = "-" + lit.Value
			}
		}
	}
	if literal == "" {
		return ""
	}
	return normalizeLegacyOctal(literal)
}

func normalizeLegacyOctal(literal string) string {
	sign := ""
	digits := literal
	if strings.HasPrefix(digits, "-") {
		sign = "-"
		digits = digits[1:]
	}
	if len(digits) < 2 || digits[0] != '0' {
		return literal
	}
	switch digits[1] {
	case 'x', 'X', 'o', 'O', 'b', 'B':
		return literal
	}
	return sign + "0o" + digits[1:]
}

func isBasicType(t types.Type) bool {
	_, ok := t.(*types.Basic)
	return ok
}

// inferRhsType tries to infer the actual type of a constant by examining its RHS
// in the AST. For example, for `const ModePerm = fs.ModePerm`, it returns
// the type of fs.ModePerm (which is fs.FileMode), not the inferred int type.
func (c *Converter) inferRhsType(constObj *types.Const) types.Type {
	if c.pkg == nil || c.pkg.TypesInfo == nil {
		return nil
	}
	entry, ok := c.valueSpecFor(constObj)
	if !ok || entry.index >= len(entry.spec.Values) {
		return nil
	}
	if tv, ok := c.pkg.TypesInfo.Types[entry.spec.Values[entry.index]]; ok {
		return tv.Type
	}
	return nil
}

func isSinglePointerResult(sig *types.Signature) bool {
	results := sig.Results()
	if results.Len() != 1 {
		return false
	}
	_, ok := results.At(0).Type().Underlying().(*types.Pointer)
	return ok
}

// isSingleNilableResult reports whether sig has exactly one Go-nilable result.
func isSingleNilableResult(sig *types.Signature) bool {
	results := sig.Results()
	return results.Len() == 1 && isNilableGoType(results.At(0).Type())
}

// isSingleDemotableResult reports whether sig has exactly one demotable result.
func isSingleDemotableResult(sig *types.Signature) bool {
	results := sig.Results()
	return results.Len() == 1 && isDemotableGoType(results.At(0).Type())
}

func sliceToVarArgs(typeStr string) string {
	base, writable := strings.CutPrefix(typeStr, "mut ")
	elem, ok := unwrapSlice(base)
	if !ok {
		return typeStr
	}
	if writable {
		return "mut " + varArgsOf(elem)
	}
	return varArgsOf(elem)
}

func formatConstantValue(val constant.Value) string {
	switch val.Kind() {
	case constant.Float:
		// ExactString() might produce fractions like "18/5" - use %g for valid literals
		f64, _ := constant.Float64Val(val)
		return fmt.Sprintf("%g", f64)

	case constant.Complex:
		realPart := constant.Real(val)
		imagPart := constant.Imag(val)
		realF64, _ := constant.Float64Val(realPart)
		imagF64, _ := constant.Float64Val(imagPart)

		if realF64 == 0 {
			return fmt.Sprintf("%gi", imagF64)
		}
		if imagF64 == 0 {
			return fmt.Sprintf("%g", realF64)
		}
		if imagF64 < 0 {
			return fmt.Sprintf("%g - %gi", realF64, -imagF64)
		}
		return fmt.Sprintf("%g + %gi", realF64, imagF64)

	default:
		return val.ExactString()
	}
}

// `S ~[]E`, `M ~map[K]V`, and `A ~[N]E` shapes go into substitutions (caller
// rewrites `S` to `Slice<E>`, `M` to `Map<K, V>`, or `A` to `Array<E, N>`)
// rather than into specs. Recognized bounds register their imports on conv.
// `recipe` is Go's full type-parameter list in declaration order, each entry as
// a Lisette type (collapsed entries as their shape, kept entries as the bare
// name), so emit can rebuild Go's type arguments when inference cannot.
func collectTypeParams(
	typeParams *types.TypeParamList,
	emitOpaque bool,
	conv *Converter,
) (specs TypeParamSpecs, substitutions map[string]string, recipe []string, skip *SkipReason) {
	if typeParams == nil {
		return nil, nil, nil, nil
	}

	for tp := range typeParams.TypeParams() {
		if shape, ok := collapsedShape(tp.Constraint()); ok {
			if substitutions == nil {
				substitutions = make(map[string]string)
			}
			substitutions[tp.Obj().Name()] = shape
		}
	}

	for tp := range typeParams.TypeParams() {
		name := tp.Obj().Name()
		constraint := tp.Constraint()

		if shape, ok := substitutions[name]; ok {
			recipe = append(recipe, shape)
			continue
		}

		if isAnyConstraint(constraint) {
			specs = append(specs, TypeParamSpec{Name: name})
			recipe = append(recipe, name)
			continue
		}

		if boundExpr, ok := recognizeBound(constraint, conv, substitutions); ok {
			terms, _ := constraintTypeTerms(constraint)
			specs = append(specs, TypeParamSpec{Name: name, Bound: boundExpr, Terms: terms})
			recipe = append(recipe, name)
			continue
		}

		iface, _ := constraint.Underlying().(*types.Interface)
		return nil, nil, nil, &SkipReason{
			Code:           "constraint:" + describeConstraint(iface),
			Message:        fmt.Sprintf("type constraint %s cannot be represented", name),
			EmitOpaqueType: emitOpaque,
		}
	}
	return specs, substitutions, recipe, nil
}

func extractReceiverTypeParams(named *types.Named, conv *Converter) TypeParamSpecs {
	origin := named.Origin()
	typeParams := origin.TypeParams()
	if typeParams == nil || typeParams.Len() == 0 {
		return nil
	}

	specs, substitutions, _, skip := collectTypeParams(typeParams, false, conv)
	if skip != nil || len(substitutions) > 0 {
		// Base type emits the skip; impl block falls back to bare names.
		return bareTypeParamSpecs(typeParams)
	}
	return specs
}

func isAnyConstraint(constraint types.Type) bool {
	if constraint == nil {
		return true
	}
	iface, ok := constraint.Underlying().(*types.Interface)
	if !ok {
		return false
	}
	return iface.Empty()
}

func describeConstraint(constraint *types.Interface) string {
	if constraint == nil || constraint.Empty() {
		return "any"
	}

	if constraint.NumMethods() > 0 {
		return "interface-method"
	}

	if constraint.IsComparable() {
		return "comparable"
	}

	if constraint.NumEmbeddeds() > 0 {
		return "union"
	}

	return "complex"
}

func variadicSliceWritten(mutation FunctionMutation, nonMutParams []string, index int, name string) bool {
	return mutation.mode(index)&reachDirect != 0 && !slices.Contains(nonMutParams, name)
}

func (c *Converter) variadicType(rendered string, t types.Type, mutation FunctionMutation, mutParams, nonMutParams []string, index int, name string, substitutions map[string]string) (string, *SkipReason) {
	if !slices.Contains(nonMutParams, name) && (slices.Contains(mutParams, name) || mutation.mode(index)&reachThroughLoad != 0) {
		elem := writableParamType(t.(*types.Slice).Elem(), false, c, substitutions)
		if elem.SkipReason != nil {
			return "", elem.SkipReason
		}
		rendered = varArgsOf(elem.LisetteType)
	} else {
		rendered = sliceToVarArgs(rendered)
	}
	if variadicSliceWritten(mutation, nonMutParams, index, name) {
		rendered = "mut " + rendered
	}
	return rendered, nil
}

// isMutableParam lets an explicit read-only contract override all write signals.
// The writable renderer neutralizes a signal on a type Go cannot write through.
func isMutableParam(derivedMutates bool, mutParams, nonMutParams []string, name string, t types.Type, funcName string) bool {
	if slices.Contains(nonMutParams, name) {
		return false
	}
	return slices.Contains(mutParams, name) ||
		derivedMutates ||
		looksLikeMutableParam(t, funcName)
}

// looksLikeMutableParam returns true if the parameter is likely written into.
func looksLikeMutableParam(t types.Type, funcName string) bool {
	if isByteSlice(t) {
		switch funcName {
		case "Read", "ReadAt", "ReadFull", "ReadFrom", "ReadMsgUDP", "Recv", "ReadPixels":
			return true
		}
	}
	return false
}

func isByteSlice(t types.Type) bool {
	slice, ok := types.Unalias(t).(*types.Slice)
	if !ok {
		return false
	}
	basic, ok := slice.Elem().(*types.Basic)
	return ok && basic.Kind() == types.Uint8
}

var constructorPrefixes = [...]string{
	"New", "Must", "Default", "Open", "Create",
	"Init", "Make", "Connect", "Dial", "Build",
	"Acquire", "Start", "With", "QueryRow",
}

// looksLikeConstructor reports whether the name matches a constructor
// prefix at a word boundary.
func looksLikeConstructor(name string) bool {
	for _, prefix := range constructorPrefixes {
		if !strings.HasPrefix(name, prefix) {
			continue
		}
		rest := name[len(prefix):]
		if rest == "" {
			return true
		}
		first := rune(rest[0])
		if first >= 'A' && first <= 'Z' || first >= '0' && first <= '9' {
			return true
		}
	}
	return name == "Clone" || name == "Copy"
}

// looksLikeNavigationMethod returns true if a method name suggests a
// traversal or lookup that commonly returns nil.
func looksLikeNavigationMethod(name string) bool {
	switch name {
	case "Next", "Prev", "Parent", "Get", "Innermost":
		return true
	}
	return strings.Contains(name, "Lookup") || strings.Contains(name, "Find")
}

// isSelfReturning returns true if a method's single pointer return type
// matches the receiver's base type name.
func isSelfReturning(sig *types.Signature, receiverTypeName string) bool {
	results := sig.Results()
	if results.Len() != 1 || receiverTypeName == "" {
		return false
	}
	ptr, ok := results.At(0).Type().Underlying().(*types.Pointer)
	if !ok {
		return false
	}
	named, ok := ptr.Elem().(*types.Named)
	if !ok {
		return false
	}
	return named.Obj().Name() == receiverTypeName
}

// isPointerBoxingFunction returns true if a function takes a single value-type
// parameter and returns a pointer to the same type (e.g., func Bool(v bool) *bool).
func isPointerBoxingFunction(sig *types.Signature) bool {
	if sig.Params().Len() != 1 || sig.Results().Len() != 1 {
		return false
	}
	if sig.TypeParams().Len() > 0 {
		return false
	}
	param := sig.Params().At(0).Type()
	if _, isPtr := param.Underlying().(*types.Pointer); isPtr {
		return false
	}
	ptr, ok := sig.Results().At(0).Type().Underlying().(*types.Pointer)
	if !ok {
		return false
	}
	return types.Identical(ptr.Elem(), param)
}

// singlePointerReturnNamed returns the *types.Named for a signature with
// exactly one *T return, or nil.
func singlePointerReturnNamed(sig *types.Signature) *types.Named {
	results := sig.Results()
	if results.Len() != 1 {
		return nil
	}
	ptr, ok := results.At(0).Type().Underlying().(*types.Pointer)
	if !ok {
		return nil
	}
	named, ok := ptr.Elem().(*types.Named)
	if !ok {
		return nil
	}
	return named
}

// isIteratorReturnType returns true if the return type is *T where T's name
// ends with "Iterator".
func isIteratorReturnType(sig *types.Signature) bool {
	named := singlePointerReturnNamed(sig)
	return named != nil && strings.HasSuffix(named.Obj().Name(), "Iterator")
}

// isManyToOneFactory returns true if 10+ free functions in the same package
// return the same pointer type.
const (
	manyToOneFactoryThreshold      = 10
	uniformPointerMethodThreshold  = 10
	majorityPointerMethodThreshold = 20
	majorityPointerRatio           = 0.9
)

func (c *Converter) isManyToOneFactory(sig *types.Signature) bool {
	if c.manyToOneTypes == nil {
		c.analyzeManyToOneFactories()
	}
	named := singlePointerReturnNamed(sig)
	if named == nil {
		return false
	}
	return c.manyToOneTypes[named.Obj().Name()]
}

func (c *Converter) analyzeManyToOneFactories() {
	c.manyToOneTypes = make(map[string]bool)
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}

	counts := make(map[string]int)
	scope := c.pkg.Types.Scope()
	for _, name := range scope.Names() {
		obj := scope.Lookup(name)
		fn, ok := obj.(*types.Func)
		if !ok {
			continue
		}
		sig, ok := fn.Type().(*types.Signature)
		if !ok || sig.Recv() != nil {
			continue // skip methods
		}
		named := singlePointerReturnNamed(sig)
		if named == nil {
			continue
		}
		counts[named.Obj().Name()]++
	}

	for typeName, count := range counts {
		if count >= manyToOneFactoryThreshold {
			c.manyToOneTypes[typeName] = true
		}
	}
}

// hasMatchingSelfReturningMethod returns true if a free function F(args) -> *T
// has a corresponding self-returning method T.F(self, args) -> *T.
func (c *Converter) hasMatchingSelfReturningMethod(funcName string, sig *types.Signature) bool {
	named := singlePointerReturnNamed(sig)
	if named == nil {
		return false
	}

	typeName := named.Obj().Name()
	ptrMethodSet := types.NewMethodSet(types.NewPointer(named))
	for method := range ptrMethodSet.Methods() {
		if method.Obj().Name() != funcName || !method.Obj().Exported() {
			continue
		}
		methodSig, ok := method.Type().(*types.Signature)
		if !ok {
			continue
		}
		if isSelfReturning(methodSig, typeName) {
			return true
		}
	}

	return false
}

// isUniformPointerReturnType returns true if the named type has 10+ methods
// that return a single pointer to a type other than the receiver.
func (c *Converter) isUniformPointerReturnType(typeName string) bool {
	if c.uniformPointerTypes == nil {
		c.analyzeUniformPointerTypes()
	}
	return c.uniformPointerTypes[typeName]
}

func (c *Converter) analyzeUniformPointerTypes() {
	c.uniformPointerTypes = make(map[string]bool)
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}

	scope := c.pkg.Types.Scope()
	for _, name := range scope.Names() {
		obj := scope.Lookup(name)
		tn, ok := obj.(*types.TypeName)
		if !ok {
			continue
		}
		named, ok := tn.Type().(*types.Named)
		if !ok {
			continue
		}

		ptrMethodSet := types.NewMethodSet(types.NewPointer(named))
		count := 0
		var firstReturnType types.Type
		distinctTypes := false
		for method := range ptrMethodSet.Methods() {
			methodName := method.Obj().Name()
			if !method.Obj().Exported() {
				continue
			}
			sig, ok := method.Type().(*types.Signature)
			if !ok {
				continue
			}
			results := sig.Results()
			if results.Len() != 1 {
				continue
			}
			ptr, ok := results.At(0).Type().Underlying().(*types.Pointer)
			if !ok {
				continue
			}
			// Exclude self-returning methods (already handled by builder chain heuristic)
			if retNamed, ok := ptr.Elem().(*types.Named); ok {
				if retNamed.Obj().Name() == named.Obj().Name() {
					continue
				}
			}
			// Exclude Get* accessors (genuinely return nil for unset fields).
			if len(methodName) > 3 && methodName[:3] == "Get" && methodName[3] >= 'A' && methodName[3] <= 'Z' {
				continue
			}
			count++
			if firstReturnType == nil {
				firstReturnType = ptr.Elem()
			} else if !distinctTypes && !types.Identical(firstReturnType, ptr.Elem()) {
				distinctTypes = true
			}
			// Early exit once both thresholds are met
			if count >= uniformPointerMethodThreshold && distinctTypes {
				break
			}
		}

		// Require 10+ methods AND 2+ distinct return types.
		if count >= uniformPointerMethodThreshold && distinctTypes {
			c.uniformPointerTypes[named.Obj().Name()] = true
		}
	}
}

// isMajorityPointerReturnType returns true if the named type has ≥20 methods
// returning the same *T, representing >90% of single-pointer-returning methods.
func (c *Converter) isMajorityPointerReturnType(typeName string) bool {
	if c.majorityPointerTypes == nil {
		c.analyzeMajorityPointerTypes()
	}
	return c.majorityPointerTypes[typeName]
}

func (c *Converter) analyzeMajorityPointerTypes() {
	c.majorityPointerTypes = make(map[string]bool)
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}

	scope := c.pkg.Types.Scope()
	for _, name := range scope.Names() {
		obj := scope.Lookup(name)
		tn, ok := obj.(*types.TypeName)
		if !ok {
			continue
		}
		named, ok := tn.Type().(*types.Named)
		if !ok {
			continue
		}

		ptrMethodSet := types.NewMethodSet(types.NewPointer(named))
		counts := make(map[string]int) // return type name → count
		total := 0
		for method := range ptrMethodSet.Methods() {
			if !method.Obj().Exported() {
				continue
			}
			sig, ok := method.Type().(*types.Signature)
			if !ok {
				continue
			}
			results := sig.Results()
			if results.Len() != 1 {
				continue
			}
			ptr, ok := results.At(0).Type().Underlying().(*types.Pointer)
			if !ok {
				continue
			}
			retNamed, ok := ptr.Elem().(*types.Named)
			if !ok {
				continue
			}
			// Skip self-returning (already handled)
			if retNamed.Obj().Name() == named.Obj().Name() {
				continue
			}
			counts[retNamed.Obj().Name()]++
			total++
		}

		for _, count := range counts {
			if count >= majorityPointerMethodThreshold && total > 0 && float64(count)/float64(total) > majorityPointerRatio {
				c.majorityPointerTypes[named.Obj().Name()] = true
				break
			}
		}
	}
}

// bestImplementedInterface returns the most specific interface (largest method
// set; ties prefer same-package, then smaller qualified name) that the unexported
// value type `t` satisfies, or nil for none.
func (c *Converter) bestImplementedInterface(t *types.Named) *types.Named {
	if t.TypeParams().Len() > 0 {
		return nil
	}
	var best *types.Named
	for _, candidate := range c.collectInterfaceCandidates() {
		if !types.Implements(t, candidate.Underlying().(*types.Interface)) {
			continue
		}
		if !c.interfaceRepresentable(candidate) {
			continue
		}
		if best == nil || c.moreSpecificInterface(candidate, best) {
			best = candidate
		}
	}
	return best
}

// interfaceRepresentable reports whether bindgen can emit `named` as a Lisette
// interface, so a marker var is never typed by one that would dangle or be
// skipped.
func (c *Converter) interfaceRepresentable(named *types.Named) bool {
	if c.ifaceRepresentable == nil {
		c.ifaceRepresentable = make(map[*types.Named]bool)
		c.ifaceProbing = make(map[*types.Named]bool)
	}
	if verdict, ok := c.ifaceRepresentable[named]; ok {
		return verdict
	}
	if c.ifaceProbing[named] {
		return true
	}
	c.ifaceProbing[named] = true
	defer delete(c.ifaceProbing, named)

	iface := named.Underlying().(*types.Interface)
	probe := c.forkProbe()
	_, representable := probe.extractInterfaceMethods(iface, named.Obj().Name())
	c.ifaceRepresentable[named] = representable
	return representable
}

func (c *Converter) moreSpecificInterface(a, b *types.Named) bool {
	am := a.Underlying().(*types.Interface).NumMethods()
	bm := b.Underlying().(*types.Interface).NumMethods()
	if am != bm {
		return am > bm
	}
	aSame := a.Obj().Pkg().Path() == c.currentPkgPath
	bSame := b.Obj().Pkg().Path() == c.currentPkgPath
	if aSame != bSame {
		return aSame
	}
	return qualifiedName(a) < qualifiedName(b)
}

func qualifiedName(named *types.Named) string {
	return named.Obj().Pkg().Path() + "." + named.Obj().Name()
}

func (c *Converter) collectInterfaceCandidates() []*types.Named {
	if c.ifaceCandidates != nil {
		return c.ifaceCandidates
	}
	candidates := []*types.Named{}
	if c.pkg != nil && c.pkg.Types != nil {
		candidates = interfaceCandidatesIn(c.pkg.Types.Scope(), candidates)
		for _, imported := range c.pkg.Imports {
			if imported != nil && imported.Types != nil {
				candidates = interfaceCandidatesIn(imported.Types.Scope(), candidates)
			}
		}
	}

	c.ifaceCandidates = candidates
	return c.ifaceCandidates
}

func interfaceCandidatesIn(scope *types.Scope, candidates []*types.Named) []*types.Named {
	for _, name := range scope.Names() {
		typeName, ok := scope.Lookup(name).(*types.TypeName)
		if !ok || !typeName.Exported() || typeName.Pkg() == nil {
			continue
		}
		if extract.IsInternalPackagePath(typeName.Pkg().Path()) {
			continue
		}
		named, ok := typeName.Type().(*types.Named)
		if !ok || named.TypeParams().Len() > 0 {
			continue
		}
		// IsMethodSet excludes constraint interfaces (unions, `~T` terms).
		iface, ok := named.Underlying().(*types.Interface)
		if !ok || iface.NumMethods() == 0 || !iface.IsMethodSet() {
			continue
		}
		candidates = append(candidates, named)
	}
	return candidates
}

// hasReachableUnexportedType reports whether any exported declaration in the
// current package surfaces a value of the given unexported named type.
func (c *Converter) hasReachableUnexportedType(named *types.Named) bool {
	if c.reachableUnexportedTypes == nil {
		c.computeReachableUnexportedTypes()
	}
	return c.reachableUnexportedTypes[named.Obj().Name()]
}

func (c *Converter) computeReachableUnexportedTypes() {
	c.reachableUnexportedTypes = make(map[string]bool)
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}
	seen := make(map[types.Type]bool)
	scope := c.pkg.Types.Scope()
	for _, name := range scope.Names() {
		obj := scope.Lookup(name)
		if !obj.Exported() {
			continue
		}
		switch o := obj.(type) {
		case *types.Const, *types.Var, *types.Func:
			c.markUnexportedNamesIn(o.Type(), seen)
		case *types.TypeName:
			named, ok := o.Type().(*types.Named)
			if !ok {
				continue
			}
			for method := range types.NewMethodSet(types.NewPointer(named)).Methods() {
				if method.Obj().Exported() {
					c.markUnexportedNamesIn(method.Type(), seen)
				}
			}
			if s, ok := named.Underlying().(*types.Struct); ok {
				for i := 0; i < s.NumFields(); i++ {
					if f := s.Field(i); f.Exported() {
						c.markUnexportedNamesIn(f.Type(), seen)
					}
				}
			}
		}
	}
}

func (c *Converter) isOpaqueHandleStruct(named *types.Named) bool {
	obj := named.Obj()
	if obj == nil || obj.Exported() {
		return false
	}
	if obj.Pkg() == nil || obj.Pkg().Path() != c.currentPkgPath {
		return false
	}
	if named.TypeParams().Len() > 0 || named.TypeArgs().Len() > 0 {
		return false
	}
	s, ok := named.Underlying().(*types.Struct)
	if !ok || s.NumFields() == 0 {
		return false
	}
	if namedImplementsError(named) {
		return false
	}
	return c.bestImplementedInterface(named) == nil
}

func (c *Converter) computeDirectProducers() {
	c.directProducers = make(map[string]bool)
	if c.pkg == nil || c.pkg.Types == nil {
		return
	}
	scope := c.pkg.Types.Scope()
	for _, name := range scope.Names() {
		obj := scope.Lookup(name)
		if obj == nil || !obj.Exported() {
			continue
		}
		v, ok := obj.(*types.Var)
		if !ok {
			continue
		}
		named, ok := types.Unalias(v.Type()).(*types.Named)
		if !ok {
			continue
		}
		if c.isOpaqueHandleStruct(named) {
			c.directProducers[named.Obj().Name()] = true
		}
	}
}

// directHandle resolves t to an eligible opaque handle only when t is a bare
// *types.Named, so nested occurrences (`[]chest`, `func(chest)`, `...chest`)
// keep skipping through the normal conversion path.
func (c *Converter) directHandle(t types.Type) (*types.Named, bool) {
	if c.directProducers == nil {
		c.computeDirectProducers()
	}
	named, ok := types.Unalias(t).(*types.Named)
	if !ok {
		return nil, false
	}
	obj := named.Obj()
	if obj.Pkg() == nil || obj.Pkg().Path() != c.currentPkgPath {
		return nil, false
	}
	if !c.directProducers[obj.Name()] {
		return nil, false
	}
	return named, true
}

func (c *Converter) directHandleIfEligible(t types.Type, directEligible bool) (*types.Named, bool) {
	if !directEligible {
		return nil, false
	}
	return c.directHandle(t)
}

func (c *Converter) opaqueHandles() []ConvertResult {
	if c.directProducers == nil {
		c.computeDirectProducers()
	}
	out := make([]ConvertResult, 0, len(c.directProducers))
	for name := range c.directProducers {
		out = append(out, ConvertResult{
			Name:           name,
			Kind:           extract.ExportType,
			UnexportedType: true,
		})
	}
	slices.SortFunc(out, func(a, b ConvertResult) int { return strings.Compare(a.Name, b.Name) })
	return out
}

// markUnexportedNamesIn walks `t` and marks any unexported named types from
// the current package as reachable. Recurses through wrapper types
// (Pointer/Slice/Array/Map/Chan) and through Signature results — the latter
// so that `func() level` counts as evidence that `level` is reachable.
func (c *Converter) markUnexportedNamesIn(t types.Type, seen map[types.Type]bool) {
	if t == nil || seen[t] {
		return
	}
	seen[t] = true

	switch t := t.(type) {
	case *types.Named:
		obj := t.Obj()
		if obj.Pkg() != nil && obj.Pkg().Path() == c.currentPkgPath && !obj.Exported() {
			c.reachableUnexportedTypes[obj.Name()] = true
		}
	case *types.Pointer:
		c.markUnexportedNamesIn(t.Elem(), seen)
	case *types.Slice:
		c.markUnexportedNamesIn(t.Elem(), seen)
	case *types.Array:
		c.markUnexportedNamesIn(t.Elem(), seen)
	case *types.Map:
		c.markUnexportedNamesIn(t.Key(), seen)
		c.markUnexportedNamesIn(t.Elem(), seen)
	case *types.Chan:
		c.markUnexportedNamesIn(t.Elem(), seen)
	case *types.Signature:
		results := t.Results()
		for i := 0; i < results.Len(); i++ {
			c.markUnexportedNamesIn(results.At(i).Type(), seen)
		}
	}
}

func sealQualifier(p *types.Package) string {
	if p == nil {
		return ""
	}
	return p.Path()
}

// sealIdentity is a seal method's name and signature, with its package when the name is unexported.
func sealIdentity(method types.Object, sig *types.Signature) string {
	var b strings.Builder
	if !method.Exported() {
		b.WriteString(sealQualifier(method.Pkg()))
		b.WriteString(".")
	}
	b.WriteString(method.Name())
	b.WriteString("(")
	if sig != nil {
		params := sig.Params()
		for i := 0; i < params.Len(); i++ {
			if i > 0 {
				b.WriteString(",")
			}
			if sig.Variadic() && i == params.Len()-1 {
				b.WriteString("...")
			}
			b.WriteString(types.TypeString(params.At(i).Type(), sealQualifier))
		}
	}
	b.WriteString(")")
	if sig != nil && sig.Results().Len() > 0 {
		b.WriteString(" ")
		results := sig.Results()
		for i := 0; i < results.Len(); i++ {
			if i > 0 {
				b.WriteString(",")
			}
			b.WriteString(types.TypeString(results.At(i).Type(), sealQualifier))
		}
	}
	return b.String()
}

// A type parameter or an anonymous unexported member has no exact identity, so such a signature is not sealed.
func (c *Converter) sealedByInternalType(sig *types.Signature) bool {
	return c.mentionsInternalType(sig) && !hasInexactSealIdentity(sig)
}

func (c *Converter) mentionsInternalType(t types.Type) bool {
	return anyType(t, func(t types.Type) bool {
		named, ok := t.(*types.Named)
		if !ok {
			return false
		}
		pkg := named.Obj().Pkg()
		return pkg != nil && pkg.Path() != c.currentPkgPath && extract.IsInternalPackagePath(pkg.Path())
	})
}

func hasInexactSealIdentity(t types.Type) bool {
	return anyType(t, func(t types.Type) bool {
		switch t := t.(type) {
		case *types.TypeParam:
			return true
		case *types.Struct:
			for field := range t.Fields() {
				if !field.Exported() {
					return true
				}
			}
		case *types.Interface:
			for method := range t.Methods() {
				if !method.Exported() {
					return true
				}
			}
		}
		return false
	})
}

func anyType(t types.Type, pred func(types.Type) bool) bool {
	t = types.Unalias(t)
	if pred(t) {
		return true
	}
	switch t := t.(type) {
	case *types.Named:
		for arg := range t.TypeArgs().Types() {
			if anyType(arg, pred) {
				return true
			}
		}
	case *types.Pointer:
		return anyType(t.Elem(), pred)
	case *types.Slice:
		return anyType(t.Elem(), pred)
	case *types.Array:
		return anyType(t.Elem(), pred)
	case *types.Chan:
		return anyType(t.Elem(), pred)
	case *types.Map:
		return anyType(t.Key(), pred) || anyType(t.Elem(), pred)
	case *types.Signature:
		return anyType(t.Params(), pred) || anyType(t.Results(), pred)
	case *types.Tuple:
		for v := range t.Variables() {
			if anyType(v.Type(), pred) {
				return true
			}
		}
	case *types.Struct:
		for field := range t.Fields() {
			if anyType(field.Type(), pred) {
				return true
			}
		}
	case *types.Interface:
		for method := range t.Methods() {
			if anyType(method.Type(), pred) {
				return true
			}
		}
	}
	return false
}

// extractInterfaceMethods walks a Go interface's method set and converts each to
// a Lisette InterfaceMethod. The second return value is false when an embedded
// union or an unrepresentable exported param/return type is encountered.
// Seal methods are recorded by their seal identity only.
func (c *Converter) extractInterfaceMethods(_interface *types.Interface, typeName string) ([]InterfaceMethod, bool) {
	if _interface.NumEmbeddeds() > 0 {
		for embedded := range _interface.EmbeddedTypes() {
			if _, isUnion := embedded.(*types.Union); isUnion {
				return nil, false
			}
		}
	}

	var methods []InterfaceMethod

	defer func(key string) { c.symbolKey = key }(c.symbolKey)
	for method := range _interface.Methods() {
		signature, ok := method.Type().(*types.Signature)
		if !ok {
			return nil, false
		}
		if !method.Exported() || c.sealedByInternalType(signature) {
			methods = append(methods, InterfaceMethod{Name: method.Name(), SealId: sealIdentity(method, signature)})
			continue
		}

		qualifiedName := typeName + "." + method.Name()
		c.symbolKey = qualifiedName
		params, skip := c.convertParams(signature, method, qualifiedName, method.Name(), nil, false, nil)
		if skip != nil {
			return nil, false
		}

		returnType := ReturnsToLisette(signature, c, method, qualifiedName)
		if returnType.SkipReason != nil {
			return nil, false
		}

		// Interface methods are contracts; any nilable return permits nil.
		if isSingleNilableResult(signature) && !returnType.IsDirectError &&
			!c.cfg.IsNonNilableReturn(c.currentPkgPath, qualifiedName) {
			returnType.LisetteType = optionOf(returnType.LisetteType)
		}

		methods = append(methods, InterfaceMethod{
			Name:       method.Name(),
			Params:     params,
			ReturnType: returnType.LisetteType,
			CommaOk:    returnType.CommaOk,
		})
	}

	return methods, true
}

func fitsInt64(val constant.Value) bool {
	_, exact := constant.Int64Val(val)
	return exact
}
