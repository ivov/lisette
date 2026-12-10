package nt

type Node struct{ V int }

type Ptr *Node

type Handle *Node

type Chan chan int

type Strs []string

type Nested Strs

type IntMap map[string]int

type PtrSlice []*Node

type Arr [3]int

type Num int

func (n Num) Double() Num { return n * 2 }

type Stack[T any] []T

func (s Stack[T]) Size() int { return len(s) }

func NewChan() Chan {
	c := make(chan int, 1)
	c <- 3
	return c
}
