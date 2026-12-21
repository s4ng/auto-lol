; Tauri NSIS 설치 프로그램 훅.
; 시작 프로그램 값의 이름과 인자는 src/autostart.rs와 같아야 한다.

!define AUTOLOL_RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define AUTOLOL_RUN_VALUE "Auto LoL"

!macro NSIS_HOOK_POSTINSTALL
  ; 이미 등록돼 있으면(업데이트·재설치) 묻지 않고 새 경로로 고친다.
  ; 앱 안에서 업데이트할 때(/UPDATE)는 등록돼 있지 않아도 다시 묻지 않는다(전에 "아니요"를 고른 것).
  ReadRegStr $0 HKCU "${AUTOLOL_RUN_KEY}" "${AUTOLOL_RUN_VALUE}"
  ${If} $0 != ""
    WriteRegStr HKCU "${AUTOLOL_RUN_KEY}" "${AUTOLOL_RUN_VALUE}" '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
  ${ElseIf} $UpdateMode <> 1
  ${AndIfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION "Windows를 시작할 때 Auto LoL을 자동으로 실행할까요?$\r$\n$\r$\n창 없이 트레이에서 시작하며, 나중에 앱의 설정 탭에서 바꿀 수 있습니다." IDNO autolol_skip_autostart
    WriteRegStr HKCU "${AUTOLOL_RUN_KEY}" "${AUTOLOL_RUN_VALUE}" '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
    autolol_skip_autostart:
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; 업데이트 중의 제거에서는 등록을 남겨 둔다.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "${AUTOLOL_RUN_KEY}" "${AUTOLOL_RUN_VALUE}"
  ${EndIf}
!macroend
