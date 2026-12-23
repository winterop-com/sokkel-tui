# The resolved tokens, the index (cells, color depth) and the glyphs are sokkel-design's, fetched
# from GitHub at the commit sokkel-design.json pins, so only committed contract work lands here.
# Read, never written.

TOKENS := crates/core/tokens
FILES := tokens/tokens.resolved.json index.json glyphs.json vendor/json-schema-2020-12.json
PIN := $(shell python3 -c "import json;print(json.load(open('sokkel-design.json'))['commit'])")
REF ?= $(PIN)
FETCH = gh api -H "Accept: application/vnd.github.raw" "repos/winterop-com/sokkel-design/contents/$(1)?ref=$(2)"

.PHONY: help tokens tokens-check fmt fmt-check check test specimens release all clean

help:
	@echo "make tokens        fetch sokkel-design's tokens, index, glyphs and meta-schema at the pin (REF=<commit> moves it)"
	@echo "make tokens-check  fail when the copy is not sokkel-design's"
	@echo "make fmt           format the workspace"
	@echo "make check         clippy with warnings denied"
	@echo "make test          every test"
	@echo "make specimens     draw the spike and the parts sheet into specimens/ as SVG, PNG and text"
	@echo "make release       cut release VERSION=X.Y.Z: version, changelog, gates, signed commit and tag (pushes nothing)"
	@echo "make all           fmt-check, check and test"
	@echo "make clean         remove the build and the specimens"

tokens:
	for f in $(FILES); do $(call FETCH,$$f,$(REF)) > $(TOKENS)/$$(basename $$f) || exit 1; done
	python3 -c "import json;p='sokkel-design.json';d=json.load(open(p));d['commit']='$$(gh api repos/winterop-com/sokkel-design/commits/$(REF) -q .sha)';open(p,'w').write(json.dumps(d,indent=4)+'\\n')"

tokens-check:
	@for f in $(FILES); do $(call FETCH,$$f,$(PIN)) | cmp -s - $(TOKENS)/$$(basename $$f) \
		|| { echo "$(TOKENS)/$$(basename $$f) is not sokkel-design's at $(PIN): run make tokens"; exit 1; }; done

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

check:
	cargo clippy --workspace --all-targets -- -D warnings

test:
	cargo test --workspace

specimens:
	mkdir -p specimens
	cargo build -q -p sokkel-tui --examples
	cargo build -q -p sokkel-tui-scene --examples
	for s in "tidevann dark 120 30" "tidevann dark 80 24" "tidevann light 120 30" "tidevann light 80 24" \
		"terminal dark 120 30" "tidevann dark 80 24 drawer" "tidevann light 120 30 collapsed compact" \
		"tidevann dark 120 30 strip" "tidevann light 120 30 strip" "tidevann dark 120 30 body panel" \
		"tidevann light 80 24 panel" "tidevann light 160 30 body panel" "tidevann dark 160 30 panel" \
		"tidevann dark 120 30 strip panel" "tidevann light 120 30 strip panel" "tidevann light 120 30 collapsed panel" \
		"terminal dark 160 30 panel" "tidevann light 80 24 drawer panel" "tidevann dark 80 24 drawer panel" \
		"tidevann dark 120 30 panel ansi16" "tidevann light 120 30 panel ansi16" "tidevann dark 80 24 panel ansi16" \
		"tidevann light 80 24 panel ansi16" "tidevann dark 120 30 ansi16" "tidevann light 80 24 ansi16" \
		"tidevann dark 80 24 tabs" "tidevann light 80 24 tabs" "tidevann dark 80 24 tabs panel" "tidevann light 80 24 tabs panel" \
		"tidevann dark 80 24 tabs panel ansi16" "tidevann light 80 24 tabs panel ansi16" "tidevann dark 140 30 panel" \
		"tidevann light 140 30 panel" "tidevann dark 120 30 icons" "tidevann light 120 30 icons" \
		"tidevann light 120 30 icons compact panel" "tidevann dark 120 30 icons ansi16" "tidevann light 120 30 icons ansi16" \
		"tidevann dark 120 30 strip ansi16" "tidevann light 120 30 strip ansi16" "tidevann dark 80 24 drawer icons" \
		"tidevann light 80 24 drawer icons ansi16" "tidevann dark 120 30 hidden" "tidevann light 80 24 norail" \
		"tidevann light 100 24 panel" "tidevann dark 120 30 nofoot" "tidevann light 120 30 nofoot" \
		"tidevann dark 80 24 nofoot" "tidevann light 80 24 nofoot" "tidevann dark 120 30 nofoot ansi16" \
		"tidevann light 80 24 nofoot ansi16" "tidevann dark 120 30 nofoot ascii nocolor" \
		"tidevann light 80 24 drawer nofoot"; do \
		set -- $$s; t=$$1; m=$$2; c=$$3; r=$$4; shift 4; \
		out=specimens/$$t-$$m-$$c$$(for f in "$$@"; do printf -- '-%s' $$f; done); \
		target/debug/examples/06_shell $$t $$m $$c $$r $$out "$$@" || exit 1; \
		if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
	done
	target/debug/examples/08_gallery sheets | while read -r sheet tall narrow; do \
		for v in "tidevann dark 120 $$tall" "tidevann dark 80 $$narrow" "tidevann light 120 $$tall" "tidevann light 80 $$narrow" "terminal dark 120 $$tall"; do \
			set -- $$v; \
			target/debug/examples/08_gallery $$sheet $$1 $$2 $$3 $$4 specimens/$$sheet-$$1-$$2-$$3 || exit 1; \
			if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 specimens/$$sheet-$$1-$$2-$$3.svg -o specimens/$$sheet-$$1-$$2-$$3.png; fi; \
		done; \
		target/debug/examples/08_gallery $$sheet tidevann dark 80 $$narrow specimens/$$sheet-ascii-nocolor-80 ascii nocolor || exit 1; \
		for m in dark light; do \
			for w in "80 $$narrow" "120 $$tall"; do \
				set -- $$w; \
				target/debug/examples/08_gallery $$sheet tidevann $$m $$1 $$2 specimens/$$sheet-ansi16-$$m-$$1 ansi16 || exit 1; \
				if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 specimens/$$sheet-ansi16-$$m-$$1.svg -o specimens/$$sheet-ansi16-$$m-$$1.png; fi; \
			done; \
		done; \
	done
	for s in "dark 120 30" "dark 80 24" "light 120 30" "light 80 24"; do \
		set -- $$s; \
		for k in "rest" "palette ctrl-k"; do \
			set -- $$s $$k; m=$$1; c=$$2; r=$$3; name=$$4; shift 4; \
			out=specimens/runs-$$m-$$c-$$name; \
			target/debug/examples/07_runs $$m --frame $$c $$r $$out "$$@" || exit 1; \
			if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
		done; \
	done
	for s in "dark 120 40" "dark 80 40" "light 120 40" "light 80 40" "dark 160 48"; do \
		set -- $$s; out=specimens/dashboard-$$1-$$2; \
		target/debug/examples/09_dashboard $$1 --frame $$2 $$3 $$out || exit 1; \
		if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
	done
	for s in "dark 120 40" "light 120 40" "dark 80 40" "light 80 40"; do \
		for d in color ansi16; do \
			for k in "moved ." "size tab tab enter" "sixth tab tab enter home enter esc"; do \
				set -- $$s; m=$$1; c=$$2; r=$$3; set -- $$k; name=$$1; shift; \
				out=specimens/dashboard-$$m-$$c-$$d-arrange-$$name; \
				target/debug/examples/09_dashboard $$m $$d arrange --frame $$c $$r $$out "$$@" || exit 1; \
				if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
			done; \
		done; \
	done
	# A panel and a widget carried by the keyboard, the page tall enough to show where they land.
	for s in "dark 160 72" "light 120 110"; do \
		for k in "carry enter right" "widget shift-tab space up"; do \
			set -- $$s; m=$$1; c=$$2; r=$$3; set -- $$k; name=$$1; shift; \
			out=specimens/dashboard-$$m-$$c-arrange-$$name; \
			target/debug/examples/09_dashboard $$m arrange --frame $$c $$r $$out "$$@" || exit 1; \
			if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
		done; \
	done
	for s in "dark 120 24" "light 80 24"; do \
		set -- $$s; out=specimens/dashboard-$$1-$$2-disconnected; \
		target/debug/examples/09_dashboard $$1 --frame $$2 $$3 $$out d || exit 1; \
		if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
	done
	for s in "dark 120 40" "light 80 30"; do \
		set -- $$s; out=specimens/dashboard-$$1-$$2-ansi16-prompt; \
		target/debug/examples/09_dashboard $$1 ansi16 --frame $$2 $$3 $$out t a b c || exit 1; \
		if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
		out=specimens/dashboard-$$1-$$2-prompt; \
		target/debug/examples/09_dashboard $$1 --frame $$2 $$3 $$out t a b c || exit 1; \
		if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 $$out.svg -o $$out.png; fi; \
	done
	# The scene add-on's sheet, from its own example.
	target/debug/examples/01_sheet | while read -r sheet tall narrow; do \
		for v in "tidevann dark 120 $$tall" "tidevann dark 80 $$narrow" "tidevann light 120 $$tall" "tidevann light 80 $$narrow" "terminal dark 120 $$tall"; do \
			set -- $$v; \
			target/debug/examples/01_sheet $$1 $$2 $$3 $$4 specimens/$$sheet-$$1-$$2-$$3 || exit 1; \
			if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 specimens/$$sheet-$$1-$$2-$$3.svg -o specimens/$$sheet-$$1-$$2-$$3.png; fi; \
		done; \
		target/debug/examples/01_sheet tidevann dark 80 $$narrow specimens/$$sheet-ascii-nocolor-80 ascii nocolor || exit 1; \
		for m in dark light; do \
			for w in "80 $$narrow" "120 $$tall"; do \
				set -- $$w; \
				target/debug/examples/01_sheet tidevann $$m $$1 $$2 specimens/$$sheet-ansi16-$$m-$$1 ansi16 || exit 1; \
				if command -v rsvg-convert >/dev/null; then rsvg-convert -z 2 specimens/$$sheet-ansi16-$$m-$$1.svg -o specimens/$$sheet-ansi16-$$m-$$1.png; fi; \
			done; \
		done; \
	done

release:
	scripts/release.sh "$(VERSION)"

all: fmt-check check test

clean:
	cargo clean
	rm -rf specimens
