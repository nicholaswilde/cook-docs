_cook__docs() {
    local i cur prev opts cmd
    COMPREPLY=()
    if [[ "${BASH_VERSINFO[0]}" -ge 4 ]]; then
        cur="$2"
    else
        cur="${COMP_WORDS[COMP_CWORD]}"
    fi
    prev="$3"
    cmd=""
    opts=""

    for i in "${COMP_WORDS[@]:0:COMP_CWORD}"
    do
        case "${cmd},${i}" in
            ",$1")
                cmd="cook__docs"
                ;;
            cook__docs,completions)
                cmd="cook__docs__subcmd__completions"
                ;;
            cook__docs,doctor)
                cmd="cook__docs__subcmd__doctor"
                ;;
            cook__docs,help)
                cmd="cook__docs__subcmd__help"
                ;;
            cook__docs,man)
                cmd="cook__docs__subcmd__man"
                ;;
            cook__docs,nav)
                cmd="cook__docs__subcmd__nav"
                ;;
            cook__docs,self-update)
                cmd="cook__docs__subcmd__self__subcmd__update"
                ;;
            cook__docs,watch)
                cmd="cook__docs__subcmd__watch"
                ;;
            cook__docs__subcmd__help,completions)
                cmd="cook__docs__subcmd__help__subcmd__completions"
                ;;
            cook__docs__subcmd__help,doctor)
                cmd="cook__docs__subcmd__help__subcmd__doctor"
                ;;
            cook__docs__subcmd__help,help)
                cmd="cook__docs__subcmd__help__subcmd__help"
                ;;
            cook__docs__subcmd__help,man)
                cmd="cook__docs__subcmd__help__subcmd__man"
                ;;
            cook__docs__subcmd__help,nav)
                cmd="cook__docs__subcmd__help__subcmd__nav"
                ;;
            cook__docs__subcmd__help,self-update)
                cmd="cook__docs__subcmd__help__subcmd__self__subcmd__update"
                ;;
            cook__docs__subcmd__help,watch)
                cmd="cook__docs__subcmd__help__subcmd__watch"
                ;;
            cook__docs__subcmd__help__subcmd__nav,audit)
                cmd="cook__docs__subcmd__help__subcmd__nav__subcmd__audit"
                ;;
            cook__docs__subcmd__help__subcmd__nav,dedupe)
                cmd="cook__docs__subcmd__help__subcmd__nav__subcmd__dedupe"
                ;;
            cook__docs__subcmd__help__subcmd__nav,prune)
                cmd="cook__docs__subcmd__help__subcmd__nav__subcmd__prune"
                ;;
            cook__docs__subcmd__help__subcmd__nav,sync)
                cmd="cook__docs__subcmd__help__subcmd__nav__subcmd__sync"
                ;;
            cook__docs__subcmd__nav,audit)
                cmd="cook__docs__subcmd__nav__subcmd__audit"
                ;;
            cook__docs__subcmd__nav,dedupe)
                cmd="cook__docs__subcmd__nav__subcmd__dedupe"
                ;;
            cook__docs__subcmd__nav,help)
                cmd="cook__docs__subcmd__nav__subcmd__help"
                ;;
            cook__docs__subcmd__nav,prune)
                cmd="cook__docs__subcmd__nav__subcmd__prune"
                ;;
            cook__docs__subcmd__nav,sync)
                cmd="cook__docs__subcmd__nav__subcmd__sync"
                ;;
            cook__docs__subcmd__nav__subcmd__help,audit)
                cmd="cook__docs__subcmd__nav__subcmd__help__subcmd__audit"
                ;;
            cook__docs__subcmd__nav__subcmd__help,dedupe)
                cmd="cook__docs__subcmd__nav__subcmd__help__subcmd__dedupe"
                ;;
            cook__docs__subcmd__nav__subcmd__help,help)
                cmd="cook__docs__subcmd__nav__subcmd__help__subcmd__help"
                ;;
            cook__docs__subcmd__nav__subcmd__help,prune)
                cmd="cook__docs__subcmd__nav__subcmd__help__subcmd__prune"
                ;;
            cook__docs__subcmd__nav__subcmd__help,sync)
                cmd="cook__docs__subcmd__nav__subcmd__help__subcmd__sync"
                ;;
            *)
                ;;
        esac
    done

    case "${cmd}" in
        cook__docs)
            opts="-v -C -d -j -i -c -l -t -w -o -h --version --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --watch --debounce --help watch completions man doctor nav self-update help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 1 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --debounce)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__completions)
            opts="-C -d -j -i -c -l -t -w -o -h --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help bash elvish fish powershell zsh"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__doctor)
            opts="-C -d -j -i -c -l -t -w -o -h --json --check-recipes --only --strict --ignore-warnings --ignore-rule --strict-only --include-unbacked-docs --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --only)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-rule)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --strict-only)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help)
            opts="watch completions man doctor nav self-update help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__completions)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__doctor)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__help)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__man)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__nav)
            opts="audit prune dedupe sync"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__nav__subcmd__audit)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__nav__subcmd__dedupe)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__nav__subcmd__prune)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__nav__subcmd__sync)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__self__subcmd__update)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__help__subcmd__watch)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__man)
            opts="-C -d -j -i -c -l -t -w -o -h --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav)
            opts="-C -d -j -i -c -l -t -w -o -h --json --docs-dir --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help audit prune dedupe sync help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --docs-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__audit)
            opts="-C -d -j -i -c -l -t -w -o -h --strict --include-unbacked-docs --ignore-rule --strict-only --ignore-unbacked --json --docs-dir --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --ignore-rule)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --strict-only)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-unbacked)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --docs-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__dedupe)
            opts="-C -d -j -i -c -l -t -w -o -h --json --docs-dir --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --docs-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help)
            opts="audit prune dedupe sync help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help__subcmd__audit)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help__subcmd__dedupe)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help__subcmd__help)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help__subcmd__prune)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__help__subcmd__sync)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__prune)
            opts="-C -d -j -i -c -l -t -w -o -h --include-index --json --docs-dir --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --docs-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__nav__subcmd__sync)
            opts="-C -d -j -i -c -l -t -w -o -h --prune --include-index --json --docs-dir --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --docs-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__self__subcmd__update)
            opts="-y -C -d -j -i -c -l -t -w -o -h --check --yes --version --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --version)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        cook__subcmd__docs__subcmd__watch)
            opts="-C -d -j -i -c -l -t -w -o -h --debounce --config --dry-run --no-dry-run --jsonify --json-array --jobs --ignore-file --recipe-search-root --log-level --template-files --word-wrap --output-dir --assets-dir --image-ext --image-ext-map --convert-images --no-convert-images --image-quality --optimize-png --no-optimize-png --optimize-png-level --emoji-file --weights-file --link-dirs --link-in-steps --no-link-in-steps --note-style --required-metadata --ignored-ingredients-file --nav-file --no-nav-sync --prune-nav --no-prune-nav --merge --no-merge --force --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --debounce)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -C)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignore-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -i)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --recipe-search-root)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -c)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --log-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -l)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --template-files)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -t)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --word-wrap)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -w)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --output-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -o)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --assets-dir)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-ext-map)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --convert-images)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --image-quality)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --optimize-png-level)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --emoji-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --weights-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --link-dirs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --note-style)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --required-metadata)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --ignored-ingredients-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --nav-file)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
    esac
}

if [[ "${BASH_VERSINFO[0]}" -eq 4 && "${BASH_VERSINFO[1]}" -ge 4 || "${BASH_VERSINFO[0]}" -gt 4 ]]; then
    complete -F _cook__docs -o nosort -o bashdefault -o default cook-docs
else
    complete -F _cook__docs -o bashdefault -o default cook-docs
fi
