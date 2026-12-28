import { BookOpen, Plus, Upload } from 'lucide-react';

interface TopBarProps {
  onOpenHelp: () => void;
  onOpenAdd: () => void;
  onOpenImport: () => void;
}

export function TopBar({ onOpenHelp, onOpenAdd, onOpenImport }: TopBarProps) {
  return (
    <header className="topbar">
      <div className="topbar-inner">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            <svg viewBox="0 0 64 64" width="36" height="36">
              <defs>
                <linearGradient id="brandBg" x1="0" y1="0" x2="1" y2="1">
                  <stop offset="0" stopColor="#0b1829" />
                  <stop offset="1" stopColor="#0f6b6b" />
                </linearGradient>
              </defs>
              <rect width="64" height="64" rx="16" fill="url(#brandBg)" />
              <rect x="12" y="14" width="40" height="27" rx="5" fill="none" stroke="#f8fafc" strokeWidth="4" />
              <rect x="19" y="21" width="15" height="4" rx="2" fill="#5eead4" />
              <rect x="37" y="21" width="8" height="4" rx="2" fill="#f8fafc" />
              <rect x="19" y="29" width="26" height="4" rx="2" fill="#f8fafc" opacity="0.55" />
              <path d="M28 41v5h8v-5" fill="none" stroke="#f8fafc" strokeWidth="4" strokeLinejoin="round" />
              <rect x="21" y="46" width="22" height="4" rx="2" fill="#f8fafc" />
            </svg>
          </span>
          <div className="brand-text">
            <span className="brand-name">RD Pool</span>
            <span className="brand-divider" aria-hidden="true" />
            <span className="brand-tag">团队跳板机调度台</span>
          </div>
        </div>

        <div className="topbar-actions">
          <span className="topbar-chip">
            <span className="chip-dot" aria-hidden="true" />
            Windows 远程桌面
          </span>
          <button type="button" className="btn btn-ghost" onClick={onOpenHelp}>
            <BookOpen size={16} />
            使用说明
          </button>
          <button type="button" className="btn btn-outline" onClick={onOpenAdd}>
            <Plus size={16} />
            添加机器
          </button>
          <button type="button" className="btn btn-primary" onClick={onOpenImport}>
            <Upload size={16} />
            导入机器
          </button>
        </div>
      </div>
    </header>
  );
}
