# Fabric Desktop shell integration for zsh
# Emits OSC 633 sequences for terminal-shell communication

# Prevent double-sourcing
[[ -n "$__FABRIC_SHELL_INTEGRATION" ]] && return
__FABRIC_SHELL_INTEGRATION=1

# Load required modules
autoload -Uz add-zsh-hook

# Mark prompt start (OSC 633 ; A)
__fabric_prompt_start() {
    printf '\033]633;A\007'
}

# Mark prompt end (OSC 633 ; B)
__fabric_prompt_end() {
    printf '\033]633;B\007'
}

# Mark command start (OSC 633 ; C) and report the command (OSC 633 ; E)
# Called before each command execution
__fabric_preexec() {
    printf '\033]633;C\007'
    printf '\033]633;E;%s\007' "${1//\\/\\\\}"
}

# Mark command end with exit code (OSC 633 ; D ; <code>) and set cwd (OSC 633 ; P ; Cwd=...)
# Called before each prompt
__fabric_precmd() {
    local EXIT_CODE=$?
    printf '\033]633;D;%s\007' "$EXIT_CODE"
    __fabric_prompt_start
    printf '\033]633;P;Cwd=%s\007' "$PWD"
}

# Install hooks
add-zsh-hook preexec __fabric_preexec
add-zsh-hook precmd __fabric_precmd

# Initial cwd report
printf '\033]633;P;Cwd=%s\007' "$PWD"
