# sokkel-tui

sokkel's design system drawn in a terminal with ratatui: the third renderer of the sokkel-design
contract, after sokkel-ui (React) and sokkel-egui (egui). Early stage; `docs/plan.md` says what is
built and what comes next, `docs/proposals/sokkel-design-tui.md` what the terminal asks of the
contract.

## Layout

- A cargo workspace shaped like sokkel-egui's. `crates/core` is the package `sokkel-tui`: tokens,
  the look, text roles, cells, snapshots, and the parts as they come. Add-ons come later as crates
  of their own; the core never depends on an add-on. No empty placeholder crates.
- `crates/core/examples/` is a progression, numbered so `cargo run --example` lists it in order:
  `01_basic` (a button and a field) up to `07_runs` (the whole app) and `08_gallery` (every sheet,
  browsed in the terminal; with arguments it writes a sheet out for `make specimens`, one module per
  sheet). `06_shell` draws the frame to SVG and text; `07_runs --frame` draws a scripted frame.
  Run an interactive example in a real terminal (tmux) after a change to keys, mouse or layers.
- An example uses only the library's public parts; a part it lacks goes into the library.

## The contract

- `crates/core/tokens/` holds sokkel-design's `tokens.resolved.json`, `index.json` (`cells`,
  `colorDepth`), `glyphs.json` and `json-schema-2020-12.json` (the contract's
  `vendor/json-schema-2020-12.json`), fetched from GitHub by `make tokens` at the commit
  `sokkel-design.json` pins (`make tokens REF=<commit>` moves the pin). Never edit them, and never
  copy them from a local checkout: that can carry unfinished work. `make tokens-check` fails when
  one is not the pinned commit's.
- sokkel-ui, sokkel-design and sokkel-egui are read, never written: each has its own sessions. The
  specs are at https://winterop-com.github.io/sokkel-design/. A question for the contract, or a
  change it might want, is written into `docs/proposals/` here. The owner decides.
- Every color a part draws is a resolved paint in its opaque form (`look.paint(key, field)`, the
  paint's `flat`; `look.faded` for a disabled one) or an opaque color token, never a literal and
  never mixed here (principle 20). 256 colors follow `colorDepth.ansi256`. A part's cells (rows,
  padding, gaps) follow its spec's `cells` note and `cells.rules`; its glyphs come from
  `glyphs.json`. The terminal's open questions T1 to T5 are decided (sokkel-design's
  open-questions, 2026-11-17) and drawn as decided: sixteen colors by role, the scrim flattened
  under a layer, the one-row edge and the focus ring beside a control from glyphs.json. What the
  contract has not settled yet is asked in a proposal and marked where it is drawn.
- Words are the spec's keys with its English defaults; keyboard behavior is the spec's `keyboard`
  list. Text goes through `TextRole`, never a bold of its own.
- Keys are matched by the character they type. Mod is Ctrl in a terminal. No Alt chords, and no
  `[` or `]` as a part's primary key: with Option as Meta a Norwegian keyboard cannot type them.

## Rules carried over from sokkel-ui

- Never write the name of an app or product that uses the library. Examples use the fictional
  Tidevann workspace only (jobs nightly-export, sync-inventory, rebuild-index, send-digest,
  import-orders; run states; people ada, grace, linus, margaret; projects harbor, juniper,
  larkspur; hosts on example.org).
- Words a part says are fields with English defaults. American English. No emojis.
- Fix the part, never the example.

## Releases

- One release train: sokkel-tui's minor is the sokkel-design contract's. The contract tags `x.y.0`
  first; the same day a PR moves the pin to it (`make tokens REF=<commit>`), then
  `make release VERSION=x.y.0` on main cuts sokkel-tui's, its tag naming the sokkel-design commit
  it draws. `make release` refuses a minor that is not the pinned contract's.
- Patch versions are sokkel-tui's own. A breaking change here moves the whole train to the next
  minor, the contract first. No tags and no releases unless the owner asks for one.

## Gates

`make all` (fmt-check, clippy with warnings denied, every test). After a visual change run
`make specimens` and look at the PNGs before calling it done; a terminal picture is checked by eye,
in both schemes, at 80 and at 120 columns at least. Conventional commits, no attribution lines.
Work on a branch with a PR; ask before any other outward or hard-to-undo action.
