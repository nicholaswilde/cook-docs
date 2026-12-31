# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_cook_docs_global_optspecs
    string join \n v/version C/config= d/dry-run no-dry-run j/jsonify json-array jobs= i/ignore-file= c/recipe-search-root= l/log-level= t/template-files= w/word-wrap= o/output-dir= assets-dir= image-ext= image-ext-map= convert-images= no-convert-images image-quality= optimize-png no-optimize-png optimize-png-level= emoji-file= weights-file= link-dirs= link-in-steps no-link-in-steps note-style= required-metadata= ignored-ingredients-file= nav-file= no-nav-sync prune-nav no-prune-nav merge no-merge force watch debounce= h/help
end

function __fish_cook_docs_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_cook_docs_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_cook_docs_using_subcommand
    set -l cmd (__fish_cook_docs_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c cook-docs -n "__fish_cook_docs_needs_command" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l debounce -d 'debounce delay in milliseconds for watch mode (default 300)' -r
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s v -l version -d 'version for cook-docs'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -l watch -d 'watch recipes and templates and re-render automatically on changes'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "watch" -d 'Watch recipes and templates and re-render automatically on changes'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "completions" -d 'Generate shell autocompletions script'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "man" -d 'Generate UNIX roff man page'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "doctor" -d 'Validate configuration, inputs, templates, and output permissions'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "nav" -d 'Audit, prune, deduplicate, or sync a Zensical/MkDocs navigation file'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "self-update" -d 'Check for and install the latest cook-docs release from GitHub'
complete -c cook-docs -n "__fish_cook_docs_needs_command" -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l debounce -d 'debounce delay in milliseconds for watch mode (default 300)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand watch" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand completions" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand man" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l only -d 'Comma-separated recipe check categories to run (syntax,images,metadata,emojis,ignored,references,nav)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l ignore-rule -d 'Comma-separated category, rule, or nav sub-kind names to ignore (e.g. deprecated_metadata_syntax,nav_missing)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l strict-only -d 'Comma-separated categories, rules, or nav sub-kinds whose warnings fail health (e.g. emojis,nav_duplicate)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l json -d 'Output doctor report in JSON format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l check-recipes -d 'Validate recipe syntax, companion images, required metadata, emoji mappings, ignored ingredients, and recipe references'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l strict -d 'Treat warnings as unhealthy and exit non-zero'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l ignore-warnings -d 'Suppress warning checks from output and health evaluation'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l include-unbacked-docs -d 'Warn on Markdown files in output_dir absent from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand doctor" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l docs-dir -d 'Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l json -d 'Emit machine-readable JSON output'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -f -a "audit" -d 'Audit nav_file for broken, duplicate, missing, or unbacked entries'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -f -a "prune" -d 'Remove broken local Markdown entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -f -a "dedupe" -d 'Remove duplicate entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -f -a "sync" -d 'Sync discovered .cook recipes into nav_file without rendering Markdown'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and not __fish_seen_subcommand_from audit prune dedupe sync help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l ignore-rule -d 'Comma-separated nav rules to ignore (nav_broken,nav_duplicate,nav_missing,nav_unbacked)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l strict-only -d 'Comma-separated nav rules whose warnings fail health (nav_duplicate,nav_missing,nav_unbacked)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l ignore-unbacked -d 'Comma-separated glob patterns to ignore when scanning unbacked docs (merged with nav_ignore)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l docs-dir -d 'Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l strict -d 'Exit non-zero on duplicate, missing, or unbacked warnings'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l include-unbacked-docs -d 'Warn on Markdown files in output_dir absent from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l json -d 'Emit machine-readable JSON output'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from audit" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l docs-dir -d 'Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l include-index -d 'Also prune broken index.md landing-page entries (preserved by default)'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l json -d 'Emit machine-readable JSON output'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from prune" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l docs-dir -d 'Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l json -d 'Emit machine-readable JSON output'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from dedupe" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l docs-dir -d 'Explicit documentation root directory for nav subcommands (overrides -o/output_dir and nav_file docs_dir)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l prune -d 'Also prune broken local Markdown entries during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l include-index -d 'Also prune broken index.md landing-page entries when pruning'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l json -d 'Emit machine-readable JSON output'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from sync" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from help" -f -a "audit" -d 'Audit nav_file for broken, duplicate, missing, or unbacked entries'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from help" -f -a "prune" -d 'Remove broken local Markdown entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from help" -f -a "dedupe" -d 'Remove duplicate entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from help" -f -a "sync" -d 'Sync discovered .cook recipes into nav_file without rendering Markdown'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand nav; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l version -d 'Target a specific release version or tag (e.g. 0.9.1 or v0.9.1)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s C -l config -d 'path to configuration file (TOML, YAML, or JSON)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l jobs -d 'maximum concurrent worker threads for rendering recipes' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s i -l ignore-file -d 'filename to use as an ignore file to exclude recipe directories (default ".cookdocsignore")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s c -l recipe-search-root -d 'directory to search recursively within for recipes (default ".")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s l -l log-level -d 'level of logs that should printed, one of (panic, fatal, error, warning, info, debug, trace) (default "info")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s t -l template-files -d 'gotemplate file paths relative to each recipe directory from which documentation will be generated (default "recipe.md.gotmpl")' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s w -l word-wrap -d 'word wrap line length for recipe steps section (default 120)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s o -l output-dir -d 'custom output directory to write generated markdown documentation' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l assets-dir -d 'optional directory to copy companion recipe images into (slug-named)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l image-ext -d 'optional image extension override for Info.ImageSlug (e.g. webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l image-ext-map -d 'comma-separated source=target image extension mappings for Info.ImageSlug (e.g. jpg=webp,jpeg=webp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l convert-images -d 'convert matching companion images when copying to --assets-dir (supports \'webp\' via cwebp)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l image-quality -d 'output image quality (1-100) for --convert-images (default 80)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l optimize-png-level -d 'oxipng optimization level preset (0-6) passed via -o <level>' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l emoji-file -d 'optional YAML/TOML/JSON file mapping ingredients and cookware to emojis' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l weights-file -d 'optional YAML/TOML/JSON ingredient density file for toGrams volume-to-weight conversion' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l link-dirs -d 'comma-separated recipe subdirectories eligible for linkRecipe cross-linking' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l note-style -d 'how Cooklang \'>\' notes render: section, admonition, or inline-admonition' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l required-metadata -d 'comma-separated metadata keys required by doctor --check-recipes (e.g. source,serves)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l ignored-ingredients-file -d 'optional YAML/TOML/JSON list of ingredients that should not be tagged with \'@\' (checked by doctor --check-recipes)' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l nav-file -d 'optional Zensical (zensical.toml) or MkDocs (mkdocs.yml) nav file to sync rendered recipes into' -r
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l check -d 'Check for available updates without installing'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s y -l yes -d 'Skip confirmation prompt before installing'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s d -l dry-run -d 'don\'t actually render any markdown files just print to stdout passed'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-dry-run -d 'override dry_run = true from config/env and write markdown files'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s j -l jsonify -d 'parse the recipe and display it in json format'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l json-array -d 'always emit a JSON array for --jsonify even when rendering one recipe'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-convert-images -d 'disable convert_images configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l optimize-png -d 'optimize copied .png companion images using oxipng when available'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-optimize-png -d 'disable optimize_png configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l link-in-steps -d 'cross-link matching @ingredient references inside step directions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-link-in-steps -d 'disable link_in_steps configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-nav-sync -d 'disable nav_file syncing configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l prune-nav -d 'remove broken local Markdown entries from --nav-file during sync'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-prune-nav -d 'disable prune_nav configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l merge -d 'merge generated content into existing Markdown files without clobbering manual edits'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l no-merge -d 'disable merge mode configured in config file or environment'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -l force -d 'force full overwrite of existing Markdown files even when --merge / merge is enabled'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand self-update" -s h -l help -d 'Print help'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "watch" -d 'Watch recipes and templates and re-render automatically on changes'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "completions" -d 'Generate shell autocompletions script'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "man" -d 'Generate UNIX roff man page'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "doctor" -d 'Validate configuration, inputs, templates, and output permissions'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "nav" -d 'Audit, prune, deduplicate, or sync a Zensical/MkDocs navigation file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "self-update" -d 'Check for and install the latest cook-docs release from GitHub'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and not __fish_seen_subcommand_from watch completions man doctor nav self-update help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and __fish_seen_subcommand_from nav" -f -a "audit" -d 'Audit nav_file for broken, duplicate, missing, or unbacked entries'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and __fish_seen_subcommand_from nav" -f -a "prune" -d 'Remove broken local Markdown entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and __fish_seen_subcommand_from nav" -f -a "dedupe" -d 'Remove duplicate entries from nav_file'
complete -c cook-docs -n "__fish_cook_docs_using_subcommand help; and __fish_seen_subcommand_from nav" -f -a "sync" -d 'Sync discovered .cook recipes into nav_file without rendering Markdown'
