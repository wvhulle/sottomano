(( ${+__sottomano_hooked} )) && return
typeset -g __sottomano_hooked=1

zmodload zsh/datetime
autoload -Uz add-zsh-hook

typeset -g __sottomano_command_line=""
typeset -gF __sottomano_started_at=0

__sottomano_report() {
  command sottomanoctl shell report --shell zsh --cwd "$PWD" "$@"
}

__sottomano_preexec() {
  __sottomano_command_line=$1
  __sottomano_started_at=$EPOCHREALTIME
  __sottomano_report started -- "$1"
}

__sottomano_precmd() {
  local exit_code=$?
  if [[ -n $__sottomano_command_line ]]; then
    local -i duration_ms=$(( (EPOCHREALTIME - __sottomano_started_at) * 1000 ))
    __sottomano_report finished --exit-code "$exit_code" \
      --duration "${duration_ms}ms" -- "$__sottomano_command_line"
  else
    __sottomano_report prompt
  fi
  __sottomano_command_line=""
}

add-zsh-hook preexec __sottomano_preexec
precmd_functions=(__sottomano_precmd ${precmd_functions[@]})
