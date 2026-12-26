; The look of the Windows installer: one large button per screen instead of a wizard.
;
; Tauri includes this file early in its own installer script. The page macros below
; replace the wizard pages of the same name. Everything that installs or removes
; files is still Tauri's. Its variables don't exist yet at this point, so code that
; uses them has to stay inside the macros.

!define PAPER F7F9F6
!define INK 17211D
!define SOFT 3F4C45
; Size of the inside of the window, before scaling for the screen.
!define WIDE 480
!define TALL 424

!define MUI_ICON "${TAURIDIR}\icons\icon.ico"
!define MUI_UNICON "${TAURIDIR}\icons\icon.ico"
!define MUI_CUSTOMFUNCTION_GUIINIT Look
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.Look

MiscButtonText Back Next Close Close

VIAddVersionKey "CompanyName" "Dit Happens"

Var Dpi
Var Logo
Var TitleFont
Var TextFont
Var ButtonFont
Var LinkFont
Var Page
Var Item
Var X
Var Y
Var W
Var H
Var Title
Var Words
Var Action
Var Installed     ; Version already on this computer, if any
Var WantIcon      ; Whether to put an icon on the desktop
Var IconBox
Var Pressed       ; 1 once Install was pressed, so this is not a silent install
Var WasUpdate
Var JustClose

; ---------- Drawing ----------

; Places a control in the middle: its top, width and height before scaling.
!macro Middle top width height
  IntOp $W ${width} * $Dpi
  IntOp $W $W / 96
  IntOp $H ${height} * $Dpi
  IntOp $H $H / 96
  IntOp $Y ${top} * $Dpi
  IntOp $Y $Y / 96
  IntOp $X ${WIDE} * $Dpi
  IntOp $X $X / 96
  IntOp $X $X - $W
  IntOp $X $X / 2
!macroend
!define Middle "!insertmacro Middle"

; Places a control in the middle that is just wide enough for its text.
!macro FitText top height text font extra
  ${Middle} ${top} 0 ${height}
  System::Call 'user32::GetDC(p $HWNDPARENT) p .s'
  Pop $Item
  System::Call 'gdi32::SelectObject(p $Item, p ${font}) p .s'
  Pop $Page
  StrLen $W "${text}"
  System::Call 'gdi32::GetTextExtentPoint32W(p $Item, w "${text}", i $W, @ .s)'
  Pop $X
  System::Call '*$X(i .s)'
  Pop $W
  System::Call 'gdi32::SelectObject(p $Item, p $Page)'
  System::Call 'user32::ReleaseDC(p $HWNDPARENT, p $Item)'
  IntOp $X ${extra} * $Dpi
  IntOp $X $X / 96
  IntOp $W $W + $X
  IntOp $X ${WIDE} * $Dpi
  IntOp $X $X / 96
  IntOp $X $X - $W
  IntOp $X $X / 2
!macroend

!macro Colours item colour font
  SetCtlColors ${item} ${colour} ${PAPER}
  SendMessage ${item} ${WM_SETFONT} ${font} 1
!macroend

; Starts a page with the logo, a title and a line or two of text.
!macro StartPage
  !insertmacro HideItem 2
  EnableWindow $Item 1
  System::Call 'user32::GetSystemMenu(p $HWNDPARENT, i 0) p .s'
  Pop $Item
  System::Call 'user32::EnableMenuItem(p $Item, i 0xF060, i 0)' ; the X in the corner
  nsDialogs::Create 1044
  Pop $Page
  SetCtlColors $Page "" ${PAPER}
  ${Middle} 36 96 96
  nsDialogs::CreateControl STATIC ${WS_VISIBLE}|${WS_CHILD}|${SS_ICON} 0 $X $Y $W $H ""
  Pop $Item
  SendMessage $Item 0x0170 $Logo 0 ; STM_SETICON
  SetCtlColors $Item "" ${PAPER}
  ${Middle} 146 440 46
  nsDialogs::CreateControl STATIC ${WS_VISIBLE}|${WS_CHILD}|${SS_CENTER}|${SS_NOPREFIX} 0 $X $Y $W $H "$Title"
  Pop $Item
  !insertmacro Colours $Item ${INK} $TitleFont
  ${Middle} 196 420 46
  nsDialogs::CreateControl STATIC ${WS_VISIBLE}|${WS_CHILD}|${SS_CENTER}|${SS_NOPREFIX} 0 $X $Y $W $H "$Words"
  Pop $Item
  !insertmacro Colours $Item ${SOFT} $TextFont
!macroend

!macro BigButton callback
  ${Middle} 258 270 54
  nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP}|${BS_DEFPUSHBUTTON} 0 $X $Y $W $H "$Action"
  Pop $Item
  SendMessage $Item ${WM_SETFONT} $ButtonFont 1
  ${NSD_OnClick} $Item ${callback}
  ${NSD_SetFocus} $Item
!macroend

; Text that can be clicked, or reached with Tab.
!macro SmallLink top text callback
  !insertmacro FitText ${top} 26 "${text}" $LinkFont 8
  nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP}|${BS_OWNERDRAW} 0 $X $Y $W $H "${text}"
  Pop $Item
  !insertmacro Colours $Item ${INK} $LinkFont
  ${NSD_OnClick} $Item ${callback}
!macroend

!macro CheckBox top text out
  !insertmacro FitText ${top} 26 "${text}" $TextFont 24
  nsDialogs::CreateControl BUTTON ${WS_VISIBLE}|${WS_CHILD}|${WS_TABSTOP}|${BS_AUTOCHECKBOX} 0 $X $Y $W $H "${text}"
  Pop ${out}
  !insertmacro Colours ${out} ${INK} $TextFont
!macroend

; Turns the wizard window into a plain one. UN is "" or "un."
!macro LookFunction UN
  Function ${UN}Look
    System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
    Pop $Dpi
    ${IfThen} $Dpi = 0 ${|} StrCpy $Dpi 96 ${|}

    CreateFont $TitleFont "Segoe UI Semibold" 24 600
    CreateFont $TextFont "Segoe UI" 11 400
    CreateFont $LinkFont "Segoe UI" 11 400 /UNDERLINE
    CreateFont $ButtonFont "Segoe UI Semibold" 13 600

    InitPluginsDir
    File "/oname=$PLUGINSDIR\logo.ico" "${TAURIDIR}\icons\icon.ico"
    ${Middle} 0 96 96
    System::Call 'comctl32::LoadIconWithScaleDown(p 0, w "$PLUGINSDIR\logo.ico", i $W, i $H, *p .s)'
    Pop $Logo

    ; Everything that makes it look like a wizard, including its buttons.
    !insertmacro HideItem 1
    !insertmacro HideItem 2
    GetDlgItem $Item $HWNDPARENT 3 ; NSIS would show this one again
    System::Call 'user32::DestroyWindow(p $Item)'
    !insertmacro HideItem 1028
    !insertmacro HideItem 1034
    !insertmacro HideItem 1035
    !insertmacro HideItem 1037
    !insertmacro HideItem 1038
    !insertmacro HideItem 1039
    !insertmacro HideItem 1045
    !insertmacro HideItem 1256
    SetCtlColors $HWNDPARENT "" ${PAPER}

    ; The window, in the middle of the screen, with the pages filling it.
    ${Middle} 0 ${WIDE} ${TALL}
    GetDlgItem $Item $HWNDPARENT 1018
    System::Call 'user32::SetWindowPos(p $Item, p 0, i 0, i 0, i $W, i $H, i 0x14)'
    GetDlgItem $Item $HWNDPARENT 1044
    System::Call 'user32::SetWindowPos(p $Item, p 0, i 0, i 0, i $W, i $H, i 0x14)'
    System::Call '*(i 0, i 0, i $W, i $H) p .s'
    Pop $Item
    System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -16) i .s'
    Pop $X
    System::Call 'user32::AdjustWindowRectExForDpi(p $Item, i $X, i 0, i 0, i $Dpi)'
    System::Call '*$Item(i .s, i .s, i .s, i .s)'
    Pop $X
    Pop $Y
    Pop $W
    Pop $H
    System::Free $Item
    IntOp $W $W - $X
    IntOp $H $H - $Y
    System::Call 'user32::GetSystemMetrics(i 0) i .s'
    Pop $X
    System::Call 'user32::GetSystemMetrics(i 1) i .s'
    Pop $Y
    IntOp $X $X - $W
    IntOp $X $X / 2
    IntOp $Y $Y - $H
    IntOp $Y $Y / 2
    System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i $X, i $Y, i $W, i $H, i 0x14)'
  FunctionEnd
!macroend

!macro HideItem id
  GetDlgItem $Item $HWNDPARENT ${id}
  ShowWindow $Item ${SW_HIDE}
!macroend

; The progress screen. If something goes wrong, NSIS writes the reason in the line
; of text and enables its Cancel button, which says Close.
!macro ProgressScreen heading
  FindWindow $Page "#32770" "" $HWNDPARENT
  SetCtlColors $Page "" ${PAPER}
  ${Middle} 0 ${WIDE} 350
  System::Call 'user32::SetWindowPos(p $Page, p 0, i 0, i 0, i $W, i $H, i 0x14)'
  ${Middle} 36 96 96
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i ${WS_VISIBLE}|${WS_CHILD}|${SS_ICON}, i $X, i $Y, i $W, i $H, p $Page, p 0, p 0, p 0) p .s'
  Pop $Item
  SendMessage $Item 0x0170 $Logo 0
  SetCtlColors $Item "" ${PAPER}
  ${Middle} 146 440 46
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${heading}", i ${WS_VISIBLE}|${WS_CHILD}|${SS_CENTER}|${SS_NOPREFIX}, i $X, i $Y, i $W, i $H, p $Page, p 0, p 0, p 0) p .s'
  Pop $Item
  !insertmacro Colours $Item ${INK} $TitleFont
  GetDlgItem $Item $Page 1004 ; progress bar
  ${Middle} 214 360 18
  System::Call 'user32::SetWindowPos(p $Item, p 0, i $X, i $Y, i $W, i $H, i 0x14)'
  GetDlgItem $Item $Page 1006 ; what is happening
  System::Call 'user32::SetWindowLong(p $Item, i -16, i ${WS_VISIBLE}|${WS_CHILD}|${SS_CENTER}|${SS_NOPREFIX})'
  ${Middle} 246 400 90
  System::Call 'user32::SetWindowPos(p $Item, p 0, i $X, i $Y, i $W, i $H, i 0x14)'
  !insertmacro Colours $Item ${SOFT} $TextFont
  GetDlgItem $Item $Page 1027 ; details button and list
  ShowWindow $Item ${SW_HIDE}
  GetDlgItem $Item $Page 1016
  ShowWindow $Item ${SW_HIDE}
  !insertmacro HideItem 1
  GetDlgItem $Item $HWNDPARENT 2
  ${Middle} 360 130 38
  System::Call 'user32::SetWindowPos(p $Item, p 0, i $X, i $Y, i $W, i $H, i 0x54)'
  SendMessage $Item ${WM_SETFONT} $TextFont 1
!macroend

!macro NextPage
  Pop $Item
  SendMessage $HWNDPARENT 0x408 1 0
!macroend

; ---------- Installing ----------

!macroundef MUI_PAGE_WELCOME
!macro MUI_PAGE_WELCOME
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_PRE
  !insertmacro MUI_SET MUI_WELCOMEPAGE ""
  !insertmacro LookFunction ""
  PageEx custom
    PageCallbacks StartScreen StartScreenDone
    Caption " "
  PageExEnd

  Function StartScreen
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    StrCpy $Pressed 0
    ReadRegStr $Installed SHCTX "${UNINSTKEY}" "DisplayVersion"
    StrCpy $Title "${PRODUCTNAME}"
    ${If} $Installed == ""
      StrCpy $Words "Morse callsign trainer"
      StrCpy $Action "Install"
      ${IfThen} $WantIcon == "" ${|} StrCpy $WantIcon 1 ${|}
    ${Else}
      nsis_tauri_utils::SemverCompare "${VERSION}" $Installed
      Pop $VersionCompareResult
      ${If} $VersionCompareResult = 0
        StrCpy $Words "Version ${VERSION} is already on this computer.$\nInstalling it again keeps your scores."
        StrCpy $Action "Install again"
      ${ElseIf} $VersionCompareResult = -1
        StrCpy $Words "You already have a newer version, $Installed."
        StrCpy $Action "Go back to ${VERSION}"
      ${Else}
        StrCpy $Words "Version ${VERSION} is ready. You have $Installed.$\nYour scores are kept."
        StrCpy $Action "Update"
      ${EndIf}
      ${If} $WantIcon == ""
      ${AndIf} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
        StrCpy $WantIcon 1
      ${EndIf}
    ${EndIf}
    !insertmacro StartPage
    !insertmacro BigButton StartScreenNext
    !insertmacro CheckBox 326 "Put an icon on my desktop" $IconBox
    ${IfThen} $WantIcon = 1 ${|} SendMessage $IconBox ${BM_SETCHECK} ${BST_CHECKED} 0 ${|}
    ${If} $Installed == "" ; moving an installed copy would leave the old one behind
      !insertmacro SmallLink 368 "Choose another folder" StartScreenFolder
    ${EndIf}
    nsDialogs::Show
  FunctionEnd

  Function StartScreenNext
    !insertmacro NextPage
  FunctionEnd

  Function StartScreenFolder
    Pop $Item
    nsDialogs::SelectFolderDialog "Where should ${PRODUCTNAME} go? It gets its own folder there." "$INSTDIR"
    Pop $Item
    ${If} $Item != error
    ${AndIf} $Item != $INSTDIR
      StrCpy $INSTDIR "$Item\${PRODUCTNAME}"
      MessageBox MB_OK "${PRODUCTNAME} will be installed in:$\n$\n$INSTDIR"
    ${EndIf}
  FunctionEnd

  Function StartScreenDone
    ; Ask now, while pressing Cancel can still come back to this screen.
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    ${NSD_GetState} $IconBox $WantIcon
    ; The pages that follow ask about earlier versions, folders and menus. These
    ; two settings make them step aside, until ProgressPre puts them back.
    StrCpy $Pressed 1
    StrCpy $WasUpdate $UpdateMode
    StrCpy $PassiveMode 1
    StrCpy $UpdateMode 1
  FunctionEnd
!macroend

!macroundef MUI_PAGE_INSTFILES
!macro MUI_PAGE_INSTFILES
  !insertmacro MUI_PAGE_INIT
  !define MUI_PAGE_CUSTOMFUNCTION_PRE ProgressPre
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW ProgressShow
  !insertmacro MUI_PAGEDECLARATION_INSTFILES
  AutoCloseWindow true

  Function ProgressPre
    ${If} $Pressed = 1
      StrCpy $PassiveMode 0
      StrCpy $UpdateMode $WasUpdate
    ${EndIf}
  FunctionEnd

  Function ProgressShow
    !insertmacro ProgressScreen "Installing"
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $Pressed = 1
  ${AndIf} $WantIcon = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
!macroend

!macroundef MUI_PAGE_FINISH
!macro MUI_PAGE_FINISH
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_PRE
  !insertmacro MUI_SET MUI_FINISHPAGE ""
  PageEx custom
    PageCallbacks ReadyScreen ReadyScreenDone
    Caption " "
  PageExEnd

  Function ReadyScreen
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    StrCpy $JustClose 0
    StrCpy $Title "Ready to go"
    ${If} $WantIcon = 1
      StrCpy $Words "${PRODUCTNAME} is installed. You'll find it on your desktop and in the Start menu."
    ${Else}
      StrCpy $Words "${PRODUCTNAME} is installed. You'll find it in the Start menu."
    ${EndIf}
    StrCpy $Action "Open ${PRODUCTNAME}"
    !insertmacro StartPage
    !insertmacro BigButton ReadyScreenOpen
    !insertmacro SmallLink 332 "Close" ReadyScreenClose
    nsDialogs::Show
  FunctionEnd

  Function ReadyScreenOpen
    !insertmacro NextPage
  FunctionEnd

  Function ReadyScreenClose
    StrCpy $JustClose 1
    !insertmacro NextPage
  FunctionEnd

  Function ReadyScreenDone
    ${IfThen} $JustClose = 0 ${|} Call RunMainBinary ${|}
  FunctionEnd
!macroend

; ---------- Removing ----------

!macroundef MUI_UNPAGE_CONFIRM
!macro MUI_UNPAGE_CONFIRM
  ; Tauri's own version of this page, which this one replaces.
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_PRE
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_SHOW
  !insertmacro MUI_UNSET MUI_PAGE_CUSTOMFUNCTION_LEAVE
  !insertmacro MUI_SET MUI_UNCONFIRMPAGE ""
  !insertmacro LookFunction "un."
  PageEx un.custom
    PageCallbacks un.StartScreen un.StartScreenDone
    Caption " "
  PageExEnd

  Function un.StartScreen
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    StrCpy $Title "Remove ${PRODUCTNAME}?"
    StrCpy $Words "Your scores and settings stay on this computer,$\nunless you tick the box."
    StrCpy $Action "Remove"
    !insertmacro StartPage
    !insertmacro BigButton un.StartScreenNext
    !insertmacro CheckBox 326 "Delete my scores and settings too" $DeleteAppDataCheckbox
    ${If} $DeleteAppDataCheckboxState = 1
      SendMessage $DeleteAppDataCheckbox ${BM_SETCHECK} ${BST_CHECKED} 0
    ${EndIf}
    !insertmacro SmallLink 368 "Keep it" un.StartScreenKeep
    nsDialogs::Show
  FunctionEnd

  Function un.StartScreenNext
    !insertmacro NextPage
  FunctionEnd

  Function un.StartScreenKeep
    Pop $Item
    SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
  FunctionEnd

  Function un.StartScreenDone
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
    ${NSD_GetState} $DeleteAppDataCheckbox $DeleteAppDataCheckboxState
  FunctionEnd
!macroend

!macroundef MUI_UNPAGE_INSTFILES
!macro MUI_UNPAGE_INSTFILES
  !insertmacro MUI_UNPAGE_INIT
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ProgressShow
  !insertmacro MUI_PAGEDECLARATION_INSTFILES

  PageEx un.custom
    PageCallbacks un.GoneScreen
    Caption " "
  PageExEnd

  Function un.ProgressShow
    !insertmacro ProgressScreen "Removing"
  FunctionEnd

  Function un.GoneScreen
    ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
    StrCpy $Title "All removed"
    ${If} $DeleteAppDataCheckboxState = 1
      StrCpy $Words "${PRODUCTNAME} and your scores are gone."
    ${Else}
      StrCpy $Words "Your scores are still here if you ever install ${PRODUCTNAME} again."
    ${EndIf}
    StrCpy $Action "Close"
    !insertmacro StartPage
    !insertmacro BigButton un.StartScreenNext
    nsDialogs::Show
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  SetAutoClose true
!macroend
