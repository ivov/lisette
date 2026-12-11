package lisette

type Tuple2[T any, U any] = struct {
	First  T
	Second U
}

type Tuple3[T any, U any, V any] = struct {
	First  T
	Second U
	Third  V
}

type Tuple4[T any, U any, V any, W any] = struct {
	First  T
	Second U
	Third  V
	Fourth W
}

type Tuple5[T any, U any, V any, W any, X any] = struct {
	First  T
	Second U
	Third  V
	Fourth W
	Fifth  X
}
