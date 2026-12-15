!macro NSIS_HOOK_PREINSTALL
  ; Automatically close running Marco Companion & sensor helper so DLLs unlock with zero friction
  nsExec::ExecToLog 'taskkill /F /IM marco-companion.exe'
  nsExec::ExecToLog 'taskkill /F /IM marco-sensor-helper.exe'
  Sleep 450

  ; Clean up any legacy per-user (HKCU) install so users never end up with duplicate Marco Companion entries
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Marco Companion" "UninstallString"
  StrCmp $0 "" +2 0
    ExecWait '$0 /S'
!macroend
