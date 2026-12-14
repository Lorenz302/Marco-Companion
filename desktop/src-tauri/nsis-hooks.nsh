!macro NSIS_HOOK_PREINSTALL
  ; Automatically close running Marco Companion & sensor helper so DLLs unlock with zero friction
  nsExec::ExecToLog 'taskkill /F /IM marco-companion.exe'
  nsExec::ExecToLog 'taskkill /F /IM marco-sensor-helper.exe'
  Sleep 450
!macroend
