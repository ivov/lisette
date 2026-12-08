package lisette

import "reflect"

type AdapterInner struct {
	value any
}

func WrapAdapterInner(value any) AdapterInner {
	return AdapterInner{value: value}
}

type Adapter interface {
	LisetteAdapterInner() AdapterInner
}

func adapterInner(value any) (any, bool) {
	adapter, ok := value.(Adapter)
	if !ok {
		return nil, false
	}
	if v := reflect.ValueOf(value); v.Kind() == reflect.Pointer && v.IsNil() {
		return nil, false
	}
	return adapter.LisetteAdapterInner().value, true
}

func Cast[T any](value any) (T, bool) {
	for {
		if v, ok := value.(T); ok {
			return v, true
		}
		inner, ok := adapterInner(value)
		if !ok {
			var zero T
			return zero, false
		}
		value = inner
	}
}

func AssertedValue[T any](value any) T {
	v, _ := Cast[T](value)
	return v
}

func Underlying(value any) any {
	for {
		inner, ok := adapterInner(value)
		if !ok {
			return value
		}
		value = inner
	}
}

func isNil[T any](value T) bool {
	v := reflect.ValueOf(&value).Elem()
	switch v.Kind() {
	case reflect.Pointer, reflect.Map, reflect.Chan, reflect.Func, reflect.Interface:
		return v.IsNil()
	default:
		return false
	}
}

func CastNonNil[T any](value any) (T, bool) {
	v, ok := Cast[T](value)
	if ok && isNil(v) {
		var zero T
		return zero, false
	}
	return v, ok
}

func CastMap[T any](value any) (T, bool) {
	v, ok := Cast[T](value)
	if ok && isNil(v) {
		v = reflect.MakeMap(reflect.TypeOf(v)).Interface().(T)
	}
	return v, ok
}

func AssertedMap[T any](value any) T {
	v, _ := CastMap[T](value)
	return v
}

func optionOf[T any](v T, ok bool) Option[T] {
	if ok {
		return Option[T]{Tag: OptionSome, SomeVal: v}
	}
	return Option[T]{Tag: OptionNone}
}

func AssertType[T any](value any) Option[T] {
	return optionOf(Cast[T](value))
}

func AssertNonNil[T any](value any) Option[T] {
	return optionOf(CastNonNil[T](value))
}

func AssertMap[T any](value any) Option[T] {
	return optionOf(CastMap[T](value))
}

func AssertEitherNonNil[S, G any](value any, convert func(G) S) Option[S] {
	if v, ok := Cast[S](value); ok {
		return optionOf(v, !isNil(v))
	}
	if v, ok := CastNonNil[G](value); ok {
		return Option[S]{Tag: OptionSome, SomeVal: convert(v)}
	}
	return Option[S]{Tag: OptionNone}
}
