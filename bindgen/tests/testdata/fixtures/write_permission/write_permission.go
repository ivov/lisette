package write_permission

func Fill(xs ...int) { xs[0] = 9 }

func FillVia(xs ...int) { Fill(xs...) }

func Count(xs ...int) int { return len(xs) }
