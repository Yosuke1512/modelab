// 右クリックのメニュー。外を押すか Esc で閉じる。

import { useEffect, useRef } from "react";

export type MenuItem = { label: string; onSelect: () => void; disabled?: boolean; danger?: boolean } | "separator";

export type MenuState = { x: number; y: number; items: MenuItem[] };

export function ContextMenu({ menu, onClose }: { menu: MenuState; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent && event.key !== "Escape") return;
      if (event instanceof MouseEvent && ref.current?.contains(event.target as Node)) return;
      onClose();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", close);
    window.addEventListener("blur", onClose);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", close);
      window.removeEventListener("blur", onClose);
    };
  }, [onClose]);

  // 画面の外にはみ出さないように
  const left = Math.min(menu.x, window.innerWidth - 220);
  const top = Math.min(menu.y, window.innerHeight - menu.items.length * 30 - 16);

  return (
    <div className="ml-menu" ref={ref} style={{ left, top }} role="menu">
      {menu.items.map((item, i) =>
        item === "separator" ? (
          <div key={i} className="ml-menu-separator" />
        ) : (
          <button
            key={i}
            type="button"
            role="menuitem"
            className={item.danger ? "ml-menu-item ml-menu-item--danger" : "ml-menu-item"}
            disabled={item.disabled}
            onClick={() => {
              onClose();
              item.onSelect();
            }}
          >
            {item.label}
          </button>
        ),
      )}
    </div>
  );
}
