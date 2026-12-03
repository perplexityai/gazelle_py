package ffi_symbols_test

import (
	"flag"
	"os"
	"strings"
	"testing"

	"github.com/bazelbuild/rules_go/go/runfiles"
)

var symbolsPath = flag.String("symbols", "", "rlocationpath to nm output for the import_extractor staticlib")

func TestStaticlibExportsNamespacedFFISymbols(t *testing.T) {
	if *symbolsPath == "" {
		t.Fatal("-symbols is required")
	}
	path, err := runfiles.Rlocation(*symbolsPath)
	if err != nil {
		t.Fatalf("resolve runfile %s: %v", *symbolsPath, err)
	}
	out, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read %s: %v", path, err)
	}

	symbols := string(out)
	for _, symbol := range []string{"gazelle_py_ie_dispatch", "gazelle_py_ie_free"} {
		if !definesSymbol(symbols, symbol) {
			t.Fatalf("expected exported symbol %q in %s", symbol, path)
		}
	}
	for _, symbol := range []string{"ie_dispatch", "ie_free"} {
		if definesSymbol(symbols, symbol) {
			t.Fatalf("generic exported symbol %q must not be present in %s", symbol, path)
		}
	}
}

func definesSymbol(nmOutput, symbol string) bool {
	for _, line := range strings.Split(nmOutput, "\n") {
		fields := strings.Fields(line)
		if len(fields) < 2 {
			continue
		}
		name := fields[len(fields)-1]
		kind := fields[len(fields)-2]
		if kind == "U" {
			continue
		}
		if name == symbol || name == "_"+symbol {
			return true
		}
	}
	return false
}
