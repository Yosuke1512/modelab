// ボタンを押すと開く、操作の一覧（スマホの画面のヘッダと、作業フォルダの一覧の行で使う）。
// HTML の popover で開閉する（外を押すか Esc で閉じる）。

import { useId, useRef, type ComponentType } from "react";

export type MenuItem = { label: string; icon: ComponentType; onSelect: () => void; disabled?: boolean; title?: string };

type Props = {
  label: string;
  icon: ComponentType;
  items: MenuItem[];
  // ボタンに名前も出すか（出さなければアイコンだけ）
  showLabel?: boolean;
  // ボタンのすぐ下に、右端をそろえて出すか（出さなければ、ヘッダのすぐ下の右端）
  anchored?: boolean;
  // アイコンだけのボタンのクラス
  buttonClassName?: string;
};

export function Menu({ label, icon: ButtonIcon, items, showLabel = false, anchored = false, buttonClassName = "lc-icon-button" }: Props) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const popover = useRef<HTMLDivElement>(null);

  // 開く直前にボタンのすぐ下に置き、開いてから画面の下にはみ出していれば、ボタンのすぐ上に移す
  const place = (opened: boolean) => {
    const rect = button.current?.getBoundingClientRect();
    const menu = popover.current;
    if (!rect || !menu) return;
    const above = opened && menu.getBoundingClientRect().bottom > window.innerHeight;
    menu.style.top = above ? "auto" : `${rect.bottom + 4}px`;
    menu.style.bottom = above ? `${window.innerHeight - rect.top + 4}px` : "auto";
    menu.style.right = `${window.innerWidth - rect.right}px`;
    menu.style.left = "auto";
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className={showLabel ? undefined : buttonClassName}
        popoverTarget={id}
        aria-label={showLabel ? undefined : label}
        title={label}
      >
        <ButtonIcon />
        {showLabel && label}
      </button>
      <div
        ref={popover}
        id={id}
        popover="auto"
        className={anchored ? "lc-menu lc-menu--anchored" : "lc-menu"}
        aria-label={label}
        onBeforeToggle={anchored ? (event) => event.newState === "open" && place(false) : undefined}
        onToggle={anchored ? (event) => event.newState === "open" && place(true) : undefined}
      >
        {items.map(({ label: itemLabel, icon: ItemIcon, onSelect, disabled, title }) => (
          <button
            key={itemLabel}
            type="button"
            disabled={disabled}
            title={title}
            onClick={() => {
              popover.current?.hidePopover();
              onSelect();
            }}
          >
            <ItemIcon />
            {itemLabel}
          </button>
        ))}
      </div>
    </>
  );
}
