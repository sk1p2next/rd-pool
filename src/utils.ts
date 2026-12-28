import type { DisplayStatus, Machine, ProbeResult, SessionInfo } from './types';

export function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

export function formatClock(ts?: number | null): string {
  if (!ts) return '—';
  const d = new Date(ts);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

export function formatDateTime(ts?: number | null): string {
  if (!ts) return '';
  const d = new Date(ts);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

export function isValidIpv4(value: string): boolean {
  return /^(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}$/.test(value.trim());
}

export function sessionStateLabel(state: string): string {
  switch (state) {
    case 'active':
      return '活动中';
    case 'connected':
      return '已连接';
    case 'connecting':
      return '连接中';
    case 'shadow':
      return '影子会话';
    case 'disconnected':
      return '已断开';
    case 'idle':
      return '空闲';
    default:
      return state;
  }
}

export function sessionKindLabel(kind: string): string {
  switch (kind) {
    case 'rdp':
      return '远程桌面';
    case 'console':
      return '控制台';
    default:
      return '其他会话';
  }
}

export function sessionSummary(sessions: SessionInfo[]): string {
  return sessions
    .map((s) => `${s.username ?? '登录中'}（${sessionKindLabel(s.kind)} · ${sessionStateLabel(s.state)}）`)
    .join('、');
}

export function displayName(machine: Machine): string {
  return machine.name || machine.ip;
}

export function fullLabel(machine: Machine): string {
  return machine.name ? `${machine.name}（${machine.ip}）` : machine.ip;
}

export function probeSubline(status: DisplayStatus, probe: ProbeResult | undefined): string {
  switch (status) {
    case 'checking':
      return '正在检测端口与会话状态…';
    case 'local':
      return '本机正在使用远程桌面';
    case 'idle':
      return probe?.reason ?? 'RDP 端口可达，未检测到登录会话';
    case 'busy':
      return probe && probe.sessions.length > 0 ? sessionSummary(probe.sessions) : '检测到登录会话';
    case 'offline':
      return probe?.reason ?? 'RDP 端口不可达';
    case 'unknown':
      return probe?.reason ?? '会话状态无法确认';
    default:
      return '';
  }
}

export function basename(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function cx(...values: Array<string | false | null | undefined>): string {
  return values.filter(Boolean).join(' ');
}
