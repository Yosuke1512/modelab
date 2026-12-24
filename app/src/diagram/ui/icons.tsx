// 線画のアイコン（16px、色は文字の色）。

import type { ReactNode } from "react";

function Icon({ children, size = 16 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const IconFolder = () => (
  <Icon>
    <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
  </Icon>
);

export const IconFile = () => (
  <Icon>
    <path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
    <path d="M14 3v6h6" />
  </Icon>
);

// 新しいファイル
export const IconFilePlus = () => (
  <Icon>
    <path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
    <path d="M14 3v6h6" />
    <path d="M12 12v6M9 15h6" />
  </Icon>
);

// 新しいフォルダ
export const IconFolderPlus = () => (
  <Icon>
    <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    <path d="M12 10v6M9 13h6" />
  </Icon>
);

// 名前の変更（鉛筆）
export const IconRename = () => (
  <Icon>
    <path d="M4 20h4L19 9l-4-4L4 16z" />
    <path d="m13.5 6.5 4 4" />
  </Icon>
);

// コピー（重ねた 2 枚）
export const IconCopy = () => (
  <Icon>
    <rect x="9" y="9" width="11" height="11" rx="2" />
    <path d="M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1" />
  </Icon>
);

// 切り取り（はさみ）
export const IconCut = () => (
  <Icon>
    <circle cx="6" cy="18" r="3" />
    <circle cx="18" cy="18" r="3" />
    <path d="M8.1 15.9 18 4M15.9 15.9 6 4" />
  </Icon>
);

// 貼り付け（クリップボード）
export const IconPaste = () => (
  <Icon>
    <path d="M9 4H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2h-2" />
    <rect x="9" y="2.5" width="6" height="3.5" rx="1" />
  </Icon>
);

// フォルダの開閉の印（開いたら 90° 回して下向きにする）
export const IconChevron = () => (
  <Icon>
    <path d="m9 6 6 6-6 6" />
  </Icon>
);

export const IconRefresh = () => (
  <Icon>
    <path d="M20 11a8 8 0 1 0-2.34 5.66" />
    <path d="M20 4v7h-7" />
  </Icon>
);

export const IconSave = () => (
  <Icon>
    <path d="M5 3h11l3 3v13a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" />
    <path d="M8 3v5h7V3" />
    <path d="M7 21v-6h10v6" />
  </Icon>
);

export const IconSaveAs = () => (
  <Icon>
    <path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z" />
    <path d="M14 3v6h6" />
    <path d="M12 12v6M9 15h6" />
  </Icon>
);

export const IconUndo = () => (
  <Icon>
    <path d="M9 14 4 9l5-5" />
    <path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
  </Icon>
);

export const IconRedo = () => (
  <Icon>
    <path d="m15 14 5-5-5-5" />
    <path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13" />
  </Icon>
);

export const IconImage = () => (
  <Icon>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <circle cx="9" cy="10" r="1.5" />
    <path d="m21 16-5-5-8 9" />
  </Icon>
);

export const IconChart = () => (
  <Icon>
    <path d="M3 3v18h18" />
    <path d="m7 15 4-4 3 3 5-6" />
  </Icon>
);

export const IconClose = () => (
  <Icon>
    <path d="M6 6l12 12M18 6 6 18" />
  </Icon>
);

export const IconUpload = () => (
  <Icon>
    <path d="M12 15V4" />
    <path d="m7 9 5-5 5 5" />
    <path d="M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4" />
  </Icon>
);

export const IconDownload = () => (
  <Icon>
    <path d="M12 4v11" />
    <path d="m7 10 5 5 5-5" />
    <path d="M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4" />
  </Icon>
);

export const IconPlus = () => (
  <Icon>
    <path d="M12 5v14M5 12h14" />
  </Icon>
);

// その他の操作（メニュー）
export const IconMore = () => (
  <Icon>
    <circle cx="5" cy="12" r="1.3" fill="currentColor" stroke="none" />
    <circle cx="12" cy="12" r="1.3" fill="currentColor" stroke="none" />
    <circle cx="19" cy="12" r="1.3" fill="currentColor" stroke="none" />
  </Icon>
);

export const IconTrash = () => (
  <Icon>
    <path d="M4 7h16" />
    <path d="M9 7V4h6v3" />
    <path d="M6 7l1 13h10l1-13" />
  </Icon>
);

// 範囲選択（点線の枠）
export const IconSelect = () => (
  <Icon>
    <path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3" />
    <path d="M11 4h2M11 20h2M4 11v2M20 11v2" />
  </Icon>
);

// ---- ブロック線図の要素 ----

export const IconInput = () => (
  <Icon>
    <circle cx="4" cy="12" r="1.6" fill="currentColor" stroke="none" />
    <path d="M7 12h12" />
    <path d="m15 8 4 4-4 4" />
  </Icon>
);

export const IconOutput = () => (
  <Icon>
    <path d="M3 12h13" />
    <path d="m12 8 4 4-4 4" />
    <path d="M20 5v14" />
  </Icon>
);

export const IconBlock = () => (
  <Icon>
    <rect x="6" y="7" width="12" height="10" rx="1.5" />
    <path d="M2 12h4M18 12h4" />
  </Icon>
);

// ワークスペースの表から信号へ、信号からワークスペースの表へ
export const IconFromWorkspace = () => (
  <Icon>
    <rect x="2" y="6" width="10" height="12" rx="1.5" />
    <path d="M2 10h10M7 10v8" />
    <path d="M12 14h9M18 11l3 3-3 3" />
  </Icon>
);

export const IconToWorkspace = () => (
  <Icon>
    <rect x="12" y="6" width="10" height="12" rx="1.5" />
    <path d="M12 10h10M17 10v8" />
    <path d="M2 14h9M8 11l3 3-3 3" />
  </Icon>
);

// 右側のパネル
export const IconSidePanel = () => (
  <Icon>
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <path d="M14 4v16" />
    <path d="M16.5 8.5h2M16.5 12h2" />
  </Icon>
);

export const IconRun = () => (
  <Icon>
    <path d="M7 5v14l12-7z" fill="currentColor" />
  </Icon>
);

export const IconSum = () => (
  <Icon>
    <circle cx="12" cy="12" r="7" />
    <path d="M12 9v6M9 12h6" />
  </Icon>
);

export const IconBranch = () => (
  <Icon>
    <path d="M3 12h18M12 12v8" />
    <circle cx="12" cy="12" r="2.4" fill="currentColor" stroke="none" />
  </Icon>
);

// アプリのロゴ（フィードバックの輪）
export const LogoMark = () => (
  <span className="lc-logo" aria-hidden="true">
    <svg viewBox="0 0 24 24" width={16} height={16} fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round">
      <path d="M18 12a6 6 0 1 1-1.76-4.24" />
      <path d="M18 4.5v3.5h-3.5" />
    </svg>
  </span>
);
