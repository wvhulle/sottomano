def --wrapped report-to-sottomano [...report_arguments: string]: nothing -> nothing {
  ^sottomanoctl shell report --shell nu --cwd $env.PWD ...$report_arguments
}

export def --env sottomano-command-started []: nothing -> nothing {
  let command_line = (commandline)
  $env.SOTTOMANO_COMMAND_LINE = $command_line
  if ($command_line | is-not-empty) {
    report-to-sottomano started -- $command_line
  }
}

export def --env sottomano-prompt-shown []: nothing -> nothing {
  let finished_command_line = $env.SOTTOMANO_COMMAND_LINE
  $env.SOTTOMANO_COMMAND_LINE = ""
  if ($finished_command_line | is-empty) {
    report-to-sottomano prompt
  } else {
    let command_duration = $"($env.CMD_DURATION_MS)ms"
    report-to-sottomano finished --exit-code ($env.LAST_EXIT_CODE | into string) --duration $command_duration -- $finished_command_line
  }
}

export-env {
  $env.SOTTOMANO_COMMAND_LINE = ""
  $env.config.hooks.pre_execution = ($env.config.hooks.pre_execution? | default []) ++ [sottomano-command-started]
  $env.config.hooks.pre_prompt = ($env.config.hooks.pre_prompt? | default []) ++ [sottomano-prompt-shown]
}
