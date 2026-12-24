; Tauri の NSIS インストーラーに足す処理（tauri.windows.conf.json の bundle.windows.nsis.installerHooks）。
; .mld の関連付けを書いたあと・消したあとに、エクスプローラーに関連付けが変わったことを知らせる。
; Tauri のインストーラーは知らせないので、そのままだとエクスプローラーがアイコンを読み直さず、.mld に modelab のアイコンが出ない。
; （UTF-8 の BOM 付きで保存する。NSIS は BOM のないファイルを Windows の既定の文字コードとして読む）

; SHChangeNotify(SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0, NULL, NULL)
!macro MODELAB_NOTIFY_ASSOCIATION_CHANGED
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro MODELAB_NOTIFY_ASSOCIATION_CHANGED
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro MODELAB_NOTIFY_ASSOCIATION_CHANGED
!macroend
