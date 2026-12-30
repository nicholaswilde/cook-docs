# Recipe Examples

Sample [Cooklang](https://cooklang.org/) recipes demonstrating `cook-docs` features:

- `Neapolitan Pizza.cook`: YAML frontmatter, named sections (`== ... ==`), prep notes, step comments (`--`), cookware, timers, and recipe notes (`>`).
- `Garlic Butter Pasta.cook`: Metadata aliases (`serves`, `prep_time`, `cook_time`, `total_time`), fractional quantities, inline comments (`[- ... -]`), and sub-minute timers.
- `custom-template/`: Overrides the default layout with a per-directory `recipe.md.gotmpl` template (`Sourdough Pancakes.cook`).

## Try It

Preview generated Markdown without writing files:

```bash
cook-docs -c recipe-examples --dry-run
```

Render to a temporary output directory:

```bash
cook-docs -c recipe-examples -o /tmp/cook-docs-examples
```

Validate recipe syntax in strict mode:

```bash
cook-docs -c recipe-examples doctor --check-recipes --only syntax --strict
```

Run via Docker (read-only mount):

```bash
docker run --rm -v "$PWD/recipe-examples:/recipes:ro" ghcr.io/nicholaswilde/cook-docs --dry-run
```
