# Extending launchyard

All genres, components and file templates come from a **pack**. The built-in pack
lives in [`packs/default`](../packs/default) and is bundled into the binary by
`build.rs`, which embeds every file under `packs/default/templates`. A pack in any folder works the same way and is selected with
`--pack DIR` or `LAUNCHYARD_PACK`.

## Pack layout

```text
my-pack/
  pack.json
  templates/
    <genre>/main.rs.tpl          whole-file templates
    <genre>/<slot>/<id>.snip     one snippet per component
    shared/Cargo.toml.tpl        anything the genres share
```

## pack.json

```json
{
  "name": "my-pack",
  "version": "0.1.0",
  "language": "rust",
  "genres": {
    "tools": {
      "label": "Small tools",
      "description": "@@title@@ is a tool that @@slot.core.desc@@.",
      "nouns": ["widget", "gadget"],
      "params": { "limit": { "min": 5, "max": 50 } },
      "slots": {
        "core": [
          { "id": "alpha", "name": "Alpha", "desc": "does alpha things" },
          { "id": "beta", "name": "Beta", "desc": "does beta things" }
        ]
      },
      "editions": {
        "rust-web": {
          "label": "Rust, browser window",
          "language": "rust",
          "weight": 3,
          "files": [
            { "template": "shared/Cargo.toml.tpl", "output": "Cargo.toml" },
            { "template": "tools/main.rs.tpl", "output": "src/main.rs" }
          ]
        }
      }
    }
  }
}
```

- `nouns` are the second half of generated names (`amber-widget`). Lowercase letters only.
- `params` are integers sampled per project and available as `@@param.limit@@`.
- `slots` are interchangeable components. Ids match `[a-z][a-z0-9_]*`.
  Extra keys on a component (such as `accent` or `file`) are available as
  `@@slot.<slot>.<key>@@`. A `#RRGGBB` value also gets `@@slot.<slot>.<key>_rgb@@`
  (`R;G;B`), ready for terminal colour escapes.
- `editions` are the ways a genre can be built, for example another language or
  another kind of window. Each edition has a `label`, a `language`, a `weight`
  (how often a mixed batch picks it), its own `files` and an optional
  `snippets` folder (default: the genre key) that holds the `<slot>/<id>.snip`
  files for that language. The signature that keeps projects unique includes the
  edition. Output paths may use template variables (`@@snake@@/ui.py`), must be
  relative and must stay inside the project.
- A `style` slot with `font`, `radius` and similar extras changes how a project
  looks. The `hue_shift` and `tone_shift` params move every `#RRGGBB` extra of
  the `theme` slot a little, so two projects with the same theme still differ.
- Platform variables for templates: `@@platform.label@@`, `@@platform.ci_runners@@`,
  `@@platform.rust_guard@@` (a `compile_error!` for the wrong system, empty for
  all), `@@platform.python_supported@@` and `@@platform.exclusive@@`. `@@edition@@`,
  `@@edition.label@@` and `@@language@@` are also set.
- Editions for other languages (for example Java) are added the same way: write the
  templates and snippets, list them in a new edition and add a check for the
  language in `diagnostics`. Only Rust and Python are bundled and tested.
- `description` is rendered and must be 1 to 350 characters (GitHub's limit).

## Templates

| Tag | Meaning |
| --- | --- |
| `@@name@@` | Insert a variable. Unknown names are an error. |
| `@@> slot@@` | Insert the snippet of the component chosen for `slot`. Snippets may use variables. |

Available variables: `slug`, `name`, `snake`, `upper`, `title`, `description`,
`genre`, `seed`, `version`, `param.*`, `slot.<slot>.id|name|desc|<extra>`.

A slot that a template includes needs a snippet for **every** component, at
`templates/<genre>/<slot>/<id>.snip`. Pack validation checks this on load.

## Adding a component to a genre

1. Add the entry to the slot in `pack.json`.
2. Add `templates/<genre>/<slot>/<id>.snip`, implementing the same functions or
   constants as the other snippets of that slot (see the existing ones; each
   template documents the interface its slot expects).
3. Built-in files are picked up by `build.rs` on the next build; nothing to register.
4. Run `cargo test`. The integration tests build real generated projects.

## Quality bar for templates

Generated Rust must be warning-free under `cargo clippy --all-targets -- -D warnings`
and unchanged by `cargo fmt`, because the generated CI workflow enforces both.
To check a new component against many combinations, generate a large batch into a
folder, add a workspace `Cargo.toml` listing the projects as members, and run
`cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.

## Keeping output unique

Two projects count as the same code when their files are identical after the name
is normalized. If a pack has few combinations and no `params`, repeated requests
will eventually fail with "could not produce a unique project". Add components or
tunables that change the generated source.

## What every genre has to provide

Generated projects are GUI first. A genre lists these files in `pack.json`:

- `src/gui.rs` from `shared/gui.rs.tpl`: the small loopback web server (token, `Host`
  check, content security policy). Shared by all genres; do not fork it per genre.
- `src/app.rs`: maps requests to the project's own library functions and returns JSON.
  Keep it free of business logic so the library stays testable without a window.
- `assets/index.html`: one page, no external resources, using the theme colours
  (`@@slot.theme.bg@@`, `accent`, `danger`, `text`). It must explain itself: say what to do
  first, preview before changing anything, and show readable errors.
- `tests/gui.rs`: starts the real server on a free port and talks to it over TCP.
- `main.rs` handles `--smoke`, `--no-open`, `--port`, `--help` and `--version`, and opens the
  window by default.

Games also need sound: `arcade/audio.rs.tpl` synthesizes every effect and the music from the
theme's wave, root note, scale and tempo (`wave`, `root`, `scale`, `tempo` on a theme) and the
game seed, so projects with the same theme still sound different. No audio files are shipped.

Genres can belong to a family: give each member `"family": "arcade"` in `pack.json` and asking for
the family builds a random member per project. Arcade kinds share `shared/arcade_base.rs.tpl`
(`src/base.rs`: `Game`, `Input`, `Hazard`, shared tests) and `shared/py/arcade_base.py.tpl`. Each kind's
`lib` template defines `WIDTH`, `HEIGHT`, `TURN_LIMIT`, `TICK_MS`, `LEVEL_NAME`, `REALTIME`, `JUMPING`,
`DEFAULT_SEED` and `Game::{new, step, tick_ms, auto_input}`. Every rules snippet defines `MAX_LIVES` and
`TIMER_LABEL`, and rules components carry `intro` and `controls` extras for the page and README.
Sound varies per seed: a voice (key, lead wave, three designs per effect, bass, drums, tempo) is
derived from the seed in both editions.

A genre that is meant for experts can keep a terminal interface next to the window, as `utility`
and `workflow` do.
