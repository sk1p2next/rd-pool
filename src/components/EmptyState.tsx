import { ArrowRight, Plus, ShieldCheck, Upload } from 'lucide-react';

interface EmptyStateProps {
  onImport: () => void;
  onAdd: () => void;
}

const STEPS = [
  { n: '01', title: '导入列表', desc: 'CSV / JSON / TXT' },
  { n: '02', title: '自动检测', desc: '端口 + 会话探测' },
  { n: '03', title: '一键连接', desc: '空闲时唤起远程桌面' },
  { n: '04', title: '自动收尾', desc: '会话结束即清理凭据' },
];

export function EmptyState({ onImport, onAdd }: EmptyStateProps) {
  return (
    <section className="empty-card">
      <div className="empty-art" aria-hidden="true">
        <svg viewBox="0 0 420 156" role="presentation">
          <defs>
            <linearGradient id="emptyScreen" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor="#0f1b2d" />
              <stop offset="1" stopColor="#134e5a" />
            </linearGradient>
            <linearGradient id="emptyAccent" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor="#14b8a6" />
              <stop offset="1" stopColor="#0f766e" />
            </linearGradient>
          </defs>
          <rect x="118" y="22" width="184" height="112" rx="16" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <rect x="132" y="36" width="156" height="70" rx="9" fill="url(#emptyScreen)" />
          <rect x="148" y="52" width="54" height="9" rx="4.5" fill="#5eead4" />
          <circle cx="264" cy="56.5" r="5" fill="#f8fafc" opacity="0.9" />
          <rect x="148" y="70" width="92" height="8" rx="4" fill="#f8fafc" opacity="0.78" />
          <rect x="148" y="86" width="62" height="7" rx="3.5" fill="#5eead4" opacity="0.45" />
          <rect x="196" y="120" width="28" height="9" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <rect x="174" y="128" width="72" height="10" rx="5" fill="#e2e8f0" />
          {/* left nodes */}
          <rect x="16" y="34" width="68" height="28" rx="8" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <circle cx="31" cy="48" r="4" fill="#10b981" />
          <rect x="41" y="45" width="30" height="6" rx="3" fill="#cbd5e1" />
          <path d="M84 48 H118" stroke="#94a3b8" strokeWidth="2" strokeDasharray="4 5" strokeLinecap="round" />
          <rect x="26" y="94" width="68" height="28" rx="8" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <circle cx="41" cy="108" r="4" fill="#f59e0b" />
          <rect x="51" y="105" width="30" height="6" rx="3" fill="#cbd5e1" />
          <path d="M94 108 C108 108 106 92 118 92" fill="none" stroke="#94a3b8" strokeWidth="2" strokeDasharray="4 5" strokeLinecap="round" />
          {/* right nodes */}
          <rect x="336" y="24" width="68" height="28" rx="8" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <circle cx="351" cy="38" r="4" fill="#94a3b8" />
          <rect x="361" y="35" width="30" height="6" rx="3" fill="#cbd5e1" />
          <path d="M302 48 H336" stroke="#94a3b8" strokeWidth="2" strokeDasharray="4 5" strokeLinecap="round" />
          <rect x="330" y="88" width="74" height="30" rx="8" fill="#ffffff" stroke="#dbe4ec" strokeWidth="2" />
          <circle cx="345" cy="103" r="4" fill="url(#emptyAccent)" />
          <rect x="355" y="100" width="36" height="6" rx="3" fill="#cbd5e1" />
          <path d="M302 94 C318 94 316 103 330 103" fill="none" stroke="#94a3b8" strokeWidth="2" strokeDasharray="4 5" strokeLinecap="round" />
        </svg>
      </div>

      <h2 className="empty-title">还没有跳板机</h2>
      <p className="empty-desc">
        导入机器列表后，RD Pool 会自动检测空闲状态，空闲时一键唤起 Windows 自带远程桌面。
      </p>

      <div className="empty-actions">
        <button type="button" className="btn btn-primary btn-lg" onClick={onImport}>
          <Upload size={17} />
          导入机器列表
        </button>
        <button type="button" className="btn btn-outline btn-lg" onClick={onAdd}>
          <Plus size={17} />
          手动添加一台
        </button>
      </div>

      <div className="empty-steps">
        {STEPS.map((step, index) => (
          <div className="empty-step-wrap" key={step.n}>
            <div className="empty-step">
              <span className="step-n">{step.n}</span>
              <div>
                <div className="step-title">{step.title}</div>
                <div className="step-desc">{step.desc}</div>
              </div>
            </div>
            {index < STEPS.length - 1 && <ArrowRight size={15} className="step-arrow" aria-hidden="true" />}
          </div>
        ))}
      </div>

      <div className="empty-format">
        <div className="empty-format-row">
          <code>ip,username,password,name,remark</code>
          <span className="empty-format-tags">CSV · JSON · TXT</span>
        </div>
        <div className="empty-format-note">
          <ShieldCheck size={14} />
          支持 UTF-8 / GBK 编码；密码经 Windows DPAPI 加密后仅保存在本机。
        </div>
      </div>
    </section>
  );
}
