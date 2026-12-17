# Extending launchyard

All genres, components and file templates come from a **pack**. The built-in pack
lives in [`packs/default`](../packs/default) and is bundled into the binary by
`src/pack/builtin.rs`. A pack in any folder works the same way and is selected with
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
      "files": [
        { "template": "shared/Cargo.toml.tpl", "output": "Cargo.toml" },
        { "template": "tools/main.rs.tpl", "output": "src/main.rs" }
      ]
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
- `files` lists every file written for the genre. Output paths must be relative
  and stay inside the project.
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
3. If you edit the built-in pack, add the new file to `src/pack/builtin.rs`. A
   unit test fails if the list and the folder disagree.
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
