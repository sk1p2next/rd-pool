import { CheckCircle2, Clock, HelpCircle, Server, WifiOff } from 'lucide-react';
import { cx } from '../utils';

interface Counts {
  total: number;
  idle: number;
  busy: number;
  offline: number;
  unknown: number;
  checking: number;
  local: number;
}

export function StatsRow({ counts }: { counts: Counts }) {
  return (
    <section className="stats-grid" aria-label="机器状态概览">
      <div className="stat-card stat-total">
        <div className="stat-top">
          <span className="stat-label">全部机器</span>
          <span className="stat-icon">
            <Server size={18} />
          </span>
        </div>
        <div className="stat-value">{counts.total}</div>
        <div className="stat-hint">
          {counts.checking > 0 ? `正在检测 ${counts.checking} 台…` : '台机器已纳管'}
        </div>
      </div>

      <div className={cx('stat-card', counts.idle > 0 && 'has-live')}>
        <div className="stat-top">
          <span className="stat-label">空闲可用</span>
          <span className="stat-icon tone-green">
            <CheckCircle2 size={18} />
          </span>
        </div>
        <div className="stat-value tone-green">{counts.idle}</div>
        <div className="stat-hint">{counts.idle > 0 ? '可一键打开远程桌面' : '暂无空闲机器'}</div>
      </div>

      <div className="stat-card">
        <div className="stat-top">
          <span className="stat-label">使用中</span>
          <span className="stat-icon tone-amber">
            <Clock size={18} />
          </span>
        </div>
        <div className="stat-value tone-amber">{counts.busy}</div>
        <div className="stat-hint">
          {counts.local > 0 ? `含本机连接 ${counts.local} 台` : '检测到登录会话'}
        </div>
      </div>

      <div className="stat-card">
        <div className="stat-top">
          <span className="stat-label">离线</span>
          <span className="stat-icon tone-slate">
            <WifiOff size={18} />
          </span>
        </div>
        <div className="stat-value tone-slate">{counts.offline}</div>
        <div className="stat-hint">RDP 端口 3389 不可达</div>
      </div>

      <div className="stat-card">
        <div className="stat-top">
          <span className="stat-label">待确认</span>
          <span className="stat-icon tone-violet">
            <HelpCircle size={18} />
          </span>
        </div>
        <div className="stat-value tone-violet">{counts.unknown}</div>
        <div className="stat-hint">会话探测受限，可确认后连接</div>
      </div>
    </section>
  );
}
