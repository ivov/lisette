// Fixture: an import whose Go package name (`assert`) is a Lisette keyword
// must be aliased, because the parser rejects a keyword as a qualifier.
package keyword_package_name

import "github.com/ivov/lisette/bindgen/tests/testdata/fixtures/keyword_package_name/assert"

// Condition takes a type from the keyword-named package.
func Condition(comp assert.Comparison) bool { return comp() }

// Check has a parameter named after the keyword.
func Check(assert bool) bool { return assert }
