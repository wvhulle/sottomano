set -q __sottomano_hooked; and return
set -g __sottomano_hooked 1

set -g __sottomano_reported_finish 0

function __sottomano_report
    command sottomanoctl shell report --shell fish --cwd $PWD $argv
end

function __sottomano_preexec --on-event fish_preexec
    test -n "$argv[1]"; or return
    __sottomano_report started -- $argv[1]
end

function __sottomano_postexec --on-event fish_postexec
    set -l exit_code $status
    set -l duration_ms $CMD_DURATION
    test -n "$argv[1]"; or return
    __sottomano_report finished --exit-code $exit_code --duration {$duration_ms}ms -- $argv[1]
    set -g __sottomano_reported_finish 1
end

function __sottomano_prompt --on-event fish_prompt
    if test $__sottomano_reported_finish = 0
        __sottomano_report prompt
    end
    set -g __sottomano_reported_finish 0
end
