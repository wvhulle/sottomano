[[ -n ${__sottomano_hooked-} ]] && return
__sottomano_hooked=1

__sottomano_command_line=""
__sottomano_started_at=""
__sottomano_last_status=0
__sottomano_inside_prompt_command=1

__sottomano_report() {
  command sottomanoctl shell report --shell bash --cwd "$PWD" "$@"
}

__sottomano_save_status() {
  __sottomano_last_status=$?
  __sottomano_inside_prompt_command=1
}

__sottomano_preexec() {
  [[ $BASH_COMMAND == __sottomano_save_status ]] && return
  [[ $__sottomano_inside_prompt_command == 1 || -n $COMP_LINE ]] && return
  [[ -n $__sottomano_command_line ]] && return
  __sottomano_command_line=$(HISTTIMEFORMAT='' builtin history 1 | sed -e 's/^ *[0-9]* *//')
  __sottomano_started_at=${EPOCHREALTIME/[.,]/}
  __sottomano_report started -- "$__sottomano_command_line"
}

__sottomano_precmd() {
  if [[ -n $__sottomano_command_line ]]; then
    local finished_at=${EPOCHREALTIME/[.,]/}
    __sottomano_report finished --exit-code "$__sottomano_last_status" \
      --duration "$(( (finished_at - __sottomano_started_at) / 1000 ))ms" -- "$__sottomano_command_line"
  else
    __sottomano_report prompt
  fi
  __sottomano_command_line=""
  __sottomano_inside_prompt_command=0
}

trap '__sottomano_preexec' DEBUG
PROMPT_COMMAND="__sottomano_save_status${PROMPT_COMMAND:+;$PROMPT_COMMAND};__sottomano_precmd"
