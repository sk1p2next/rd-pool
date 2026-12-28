import { Loader2, Lock, Monitor, Pencil, RefreshCw, Trash2, User } from 'lucide-react';
import type { ActiveSession, DisplayStatus, Machine, ProbeResult } from '../types';
import { cx, formatClock, probeSubline } from '../utils';

interface MachineTableProps {
  machines: Machine[];
  probes: Record<string, ProbeResult>;
  probing: Record<string, boolean>;
  activeSessions: Record<string, ActiveSession>;
  connecting: Record<string, boolean>;
  onConnect: (machine: Machine, needsConfirm: boolean) => void;
  onProbe: (machine: Machine) => void;
  onEdit: (machine: Machine) => void;
  onDelete: (machine: Machine) => void;
}

const STATUS_META: Record<DisplayStatus, { label: string; tone: string }> = {
  checking: { label: '检测中', tone: 'blue' },
  idle: { label: '空闲', tone: 'green' },
  busy: { label: '使用中', tone: 'amber' },
  local: { label: '本机连接中', tone: 'teal' },
  offline: { label: '离线', tone: 'slate' },
  unknown: { label: '待确认', tone: 'violet' },
};

function StatusPill({ status }: { status: DisplayStatus }) {
  const meta = STATUS_META[status];
  return (
    <span className={cx('status-pill', `tone-${meta.tone}`)}>
      {status === 'checking' ? (
        <Loader2 size={12} className="spin" />
      ) : status === 'local' ? (
        <Monitor size={12} />
      ) : (
        <span className="pill-dot" aria-hidden="true" />
      )}
      {meta.label}
    </span>
  );
}

export function MachineTable({
  machines,
  probes,
  probing,
  activeSessions,
  connecting,
  onConnect,
  onProbe,
  onEdit,
  onDelete,
}: MachineTableProps) {
  return (
    <div className="table-scroll">
      <table className="machine-table">
        <colgroup>
          <col style={{ width: '24%' }} />
          <col style={{ width: '17%' }} />
          <col style={{ width: '25%' }} />
          <col style={{ width: '10%' }} />
          <col style={{ width: '24%' }} />
        </colgroup>
        <thead>
          <tr>
            <th>机器</th>
            <th>登录账号</th>
            <th>状态</th>
            <th>最近检测</th>
            <th className="th-actions">操作</th>
          </tr>
        </thead>
        <tbody>
          {machines.map((machine) => {
            const probe = probes[machine.id];
            const isLocal = Boolean(activeSessions[machine.id]);
            const isProbing = Boolean(probing[machine.id]);
            const isConnecting = Boolean(connecting[machine.id]);
            const status: DisplayStatus = isLocal
              ? 'local'
              : isProbing || !probe
                ? 'checking'
                : probe.state;
            const meta = STATUS_META[status];
            const isChecking = status === 'checking';
            const subline = probeSubline(status, probe);
            const secondaryTitle = [
              machine.name ? machine.ip : '',
              machine.remark || '',
            ]
              .filter(Boolean)
              .join(' · ');

            let connectButton;
            if (isConnecting) {
              connectButton = (
                <button type="button" className="btn btn-connect btn-sm" disabled>
                  <Loader2 size={15} className="spin" />
                  正在打开…
                </button>
              );
            } else if (status === 'local') {
              connectButton = (
                <button type="button" className="btn btn-connect btn-sm btn-connected" disabled>
                  <Monitor size={15} />
                  已连接
                </button>
              );
            } else if (status === 'checking') {
              connectButton = (
                <button type="button" className="btn btn-connect btn-sm btn-disabled" disabled>
                  <Loader2 size={15} className="spin" />
                  检测中
                </button>
              );
            } else if (status === 'idle') {
              connectButton = (
                <button
                  type="button"
                  className="btn btn-connect btn-sm"
                  onClick={() => onConnect(machine, false)}
                >
                  <Monitor size={15} />
                  连接
                </button>
              );
            } else if (status === 'unknown') {
              connectButton = (
                <button
                  type="button"
                  className="btn btn-outline btn-sm btn-force"
                  onClick={() => onConnect(machine, true)}
                >
                  <Monitor size={15} />
                  仍要连接
                </button>
              );
            } else {
              connectButton = (
                <button type="button" className="btn btn-connect btn-sm btn-disabled" disabled>
                  <Monitor size={15} />
                  {status === 'busy' ? '使用中' : '离线'}
                </button>
              );
            }

            return (
              <tr key={machine.id} className={cx(isLocal && 'row-local')}>
                <td>
                  <div className="machine-cell">
                    <span className={cx('machine-tile', `tile-${meta.tone}`)}>
                      <Monitor size={17} />
                    </span>
                    <div className="machine-text">
                      <div className="machine-primary" title={machine.name || machine.ip}>
                        {machine.name ? machine.name : <span className="mono">{machine.ip}</span>}
                      </div>
                      <div className="machine-secondary" title={secondaryTitle}>
                        {machine.name && (
                          <>
                            <span className="mono">{machine.ip}</span>
                            <span className="dot-sep">·</span>
                          </>
                        )}
                        {machine.name ? (
                          machine.remark || <span className="muted-soft">未填写备注</span>
                        ) : (
                          machine.remark || <span className="muted-soft">未设置名称</span>
                        )}
                      </div>
                    </div>
                  </div>
                </td>
                <td>
                  <div className="account-cell">
                    <div className="account-line" title={machine.username}>
                      <User size={14} />
                      <span className="account-name">{machine.username}</span>
                    </div>
                    <div className="account-pass" title="密码使用 Windows DPAPI 加密保存，不会回显">
                      <Lock size={12} />
                      <span className="pass-dots">••••••••</span>
                      <span className="pass-note">已加密</span>
                    </div>
                  </div>
                </td>
                <td>
                  <div className="status-cell">
                    <StatusPill status={status} />
                    <div className="status-sub" title={subline}>
                      {subline}
                    </div>
                  </div>
                </td>
                <td>
                  <div className="checked-cell">
                    <span className="checked-time">{probe ? formatClock(probe.checkedAt) : '—'}</span>
                    <span className="checked-latency">
                      {probe && probe.latencyMs != null ? `${probe.latencyMs} ms` : '\u00a0'}
                    </span>
                  </div>
                </td>
                <td>
                  <div className="row-actions">
                    {connectButton}
                    <div className="row-icons">
                      <button
                        type="button"
                        className="icon-btn"
                        title={isLocal ? '本机连接中，暂不可重新检测' : '重新检测'}
                        aria-label={`重新检测 ${machine.ip}`}
                        disabled={isLocal || isChecking || isConnecting}
                        onClick={() => onProbe(machine)}
                      >
                        <RefreshCw size={16} className={isChecking ? 'spin' : undefined} />
                      </button>
                      <button
                        type="button"
                        className="icon-btn"
                        title={isLocal ? '本机连接中，暂不可编辑' : '编辑'}
                        aria-label={`编辑 ${machine.ip}`}
                        disabled={isLocal || isConnecting}
                        onClick={() => onEdit(machine)}
                      >
                        <Pencil size={16} />
                      </button>
                      <button
                        type="button"
                        className="icon-btn icon-btn-danger"
                        title={isLocal ? '本机连接中，暂不可删除' : '删除'}
                        aria-label={`删除 ${machine.ip}`}
                        disabled={isLocal || isConnecting}
                        onClick={() => onDelete(machine)}
                      >
                        <Trash2 size={16} />
                      </button>
                    </div>
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
