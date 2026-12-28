import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { AlertCircle, Loader2, RefreshCw, Search, ShieldCheck, X } from 'lucide-react';
import { api, errText } from './api';
import type {
  ActiveSession,
  DisplayStatus,
  ImportResult,
  Machine,
  ProbeResult,
  SessionEndedPayload,
  ToastItem,
  ToastKind,
} from './types';
import { cx, formatClock, fullLabel } from './utils';
import { ConfirmModal, type ConfirmRequest } from './components/ConfirmModal';
import { EmptyState } from './components/EmptyState';
import { HelpModal } from './components/HelpModal';
import { ImportModal } from './components/ImportModal';
import { MachineFormModal } from './components/MachineFormModal';
import { MachineTable } from './components/MachineTable';
import { StatsRow } from './components/StatsRow';
import { Toasts } from './components/Toasts';
import { TopBar } from './components/TopBar';

const AUTO_REFRESH_MS = 60_000;
const PROBE_CONCURRENCY = 6;

type StatusFilter = 'all' | 'idle' | 'busy' | 'offline' | 'unknown';
type FormModalState = { mode: 'add' } | { mode: 'edit'; machine: Machine } | null;

export default function App() {
  const [machines, setMachines] = useState<Machine[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [probes, setProbes] = useState<Record<string, ProbeResult>>({});
  const [probing, setProbing] = useState<Record<string, boolean>>({});
  const [activeSessions, setActiveSessions] = useState<Record<string, ActiveSession>>({});
  const [connecting, setConnecting] = useState<Record<string, boolean>>({});
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<StatusFilter>('all');
  const [checkingAll, setCheckingAll] = useState(false);
  const [lastFullCheckAt, setLastFullCheckAt] = useState<number | null>(null);
  const [importOpen, setImportOpen] = useState(false);
  const [formModal, setFormModal] = useState<FormModalState>(null);
  const [confirmState, setConfirmState] = useState<ConfirmRequest | null>(null);
  const [helpOpen, setHelpOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const machinesRef = useRef<Machine[]>([]);
  const probesRef = useRef<Record<string, ProbeResult>>({});
  const activeSessionsRef = useRef<Record<string, ActiveSession>>({});
  const probingRef = useRef<Set<string>>(new Set());
  const mountedRef = useRef(true);

  useEffect(() => {
    probesRef.current = probes;
  }, [probes]);

  const applyMachines = useCallback((next: Machine[]) => {
    machinesRef.current = next;
    setMachines(next);
  }, []);

  const pushToast = useCallback((kind: ToastKind, title: string, message?: string) => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    setToasts((prev) => [...prev.slice(-3), { id, kind, title, message }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((toast) => toast.id !== id));
    }, 4600);
  }, []);

  const probeOne = useCallback(async (id: string): Promise<void> => {
    if (probingRef.current.has(id) || activeSessionsRef.current[id]) return;
    probingRef.current.add(id);
    setProbing((prev) => ({ ...prev, [id]: true }));
    try {
      const result = await api.probeMachine(id);
      if (mountedRef.current && machinesRef.current.some((m) => m.id === id)) {
        setProbes((prev) => ({ ...prev, [id]: result }));
      }
    } catch (e) {
      if (mountedRef.current && machinesRef.current.some((m) => m.id === id)) {
        setProbes((prev) => ({
          ...prev,
          [id]: {
            machineId: id,
            state: 'unknown',
            checkedAt: Date.now(),
            latencyMs: null,
            sessions: [],
            reason: `检测失败：${errText(e)}`,
            code: 'internal_error',
          },
        }));
      }
    } finally {
      probingRef.current.delete(id);
      if (mountedRef.current) {
        setProbing((prev) => {
          if (!(id in prev)) return prev;
          const next = { ...prev };
          delete next[id];
          return next;
        });
      }
    }
  }, []);

  const probeOneRef = useRef(probeOne);
  probeOneRef.current = probeOne;

  const probeMany = useCallback(
    async (ids: string[]): Promise<void> => {
      const queue = ids.filter((id) => !activeSessionsRef.current[id] && !probingRef.current.has(id));
      let cursor = 0;
      const worker = async () => {
        while (cursor < queue.length) {
          const id = queue[cursor];
          cursor += 1;
          await probeOne(id);
        }
      };
      const workers = Array.from({ length: Math.min(PROBE_CONCURRENCY, queue.length) }, () => worker());
      await Promise.all(workers);
    },
    [probeOne],
  );

  const checkAll = useCallback(async () => {
    if (checkingAll) return;
    const ids = machinesRef.current.map((m) => m.id).filter((id) => !activeSessionsRef.current[id]);
    setCheckingAll(true);
    try {
      if (ids.length > 0) await probeMany(ids);
      if (mountedRef.current) setLastFullCheckAt(Date.now());
    } finally {
      if (mountedRef.current) setCheckingAll(false);
    }
  }, [checkingAll, probeMany]);

  const loadInitial = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const [list, active] = await Promise.all([api.listMachines(), api.listActiveSessions()]);
      if (!mountedRef.current) return;
      applyMachines(list);
      const activeMap: Record<string, ActiveSession> = {};
      for (const session of active) activeMap[session.machineId] = session;
      activeSessionsRef.current = activeMap;
      setActiveSessions(activeMap);
      setProbes({});
      setLoading(false);

      const ids = list.map((m) => m.id).filter((id) => !activeMap[id]);
      if (ids.length > 0) {
        setCheckingAll(true);
        void probeMany(ids).then(() => {
          if (mountedRef.current) {
            setLastFullCheckAt(Date.now());
            setCheckingAll(false);
          }
        });
      } else {
        setLastFullCheckAt(Date.now());
      }
    } catch (e) {
      if (mountedRef.current) {
        setLoadError(errText(e));
        setLoading(false);
      }
    }
  }, [applyMachines, probeMany]);

  useEffect(() => {
    mountedRef.current = true;
    void loadInitial();
    return () => {
      mountedRef.current = false;
    };
  }, [loadInitial]);

  useEffect(() => {
    let disposed = false;
    let unlisten: UnlistenFn | undefined;
    listen<SessionEndedPayload>('session-ended', (event) => {
      const { machineId, ip } = event.payload;
      const next = { ...activeSessionsRef.current };
      delete next[machineId];
      activeSessionsRef.current = next;
      setActiveSessions(next);
      pushToast('info', '远程桌面会话已结束', `${ip} 已断开，正在重新检测空闲状态`);
      window.setTimeout(() => {
        if (mountedRef.current) void probeOneRef.current(machineId);
      }, 900);
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // Ignore listener registration failures; manual refresh still works.
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [pushToast]);

  useEffect(() => {
    const timer = window.setInterval(() => {
      const ids = machinesRef.current.map((m) => m.id).filter((id) => !activeSessionsRef.current[id]);
      if (ids.length === 0) return;
      void probeMany(ids).then(() => {
        if (mountedRef.current) setLastFullCheckAt(Date.now());
      });
    }, AUTO_REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [probeMany]);

  const statusById = useMemo(() => {
    const map: Record<string, DisplayStatus> = {};
    for (const machine of machines) {
      if (activeSessions[machine.id]) map[machine.id] = 'local';
      else if (probing[machine.id] || !probes[machine.id]) map[machine.id] = 'checking';
      else map[machine.id] = probes[machine.id].state;
    }
    return map;
  }, [machines, activeSessions, probing, probes]);

  const counts = useMemo(() => {
    const result = {
      total: machines.length,
      idle: 0,
      busy: 0,
      offline: 0,
      unknown: 0,
      checking: 0,
      local: Object.keys(activeSessions).length,
    };
    for (const machine of machines) {
      const status = statusById[machine.id] ?? 'checking';
      if (status === 'local') result.busy += 1;
      else result[status] += 1;
    }
    return result;
  }, [machines, statusById, activeSessions]);

  const filtered = useMemo(() => {
    const keyword = query.trim().toLowerCase();
    return machines.filter((machine) => {
      const status = statusById[machine.id] ?? 'checking';
      if (filter === 'idle' && status !== 'idle') return false;
      if (filter === 'busy' && status !== 'busy' && status !== 'local') return false;
      if (filter === 'offline' && status !== 'offline') return false;
      if (filter === 'unknown' && status !== 'unknown') return false;
      if (!keyword) return true;
      return (
        machine.ip.toLowerCase().includes(keyword) ||
        machine.name.toLowerCase().includes(keyword) ||
        machine.username.toLowerCase().includes(keyword) ||
        machine.remark.toLowerCase().includes(keyword)
      );
    });
  }, [machines, query, filter, statusById]);

  const doConnect = useCallback(
    async (machine: Machine, rethrow = false) => {
      setConnecting((prev) => ({ ...prev, [machine.id]: true }));
      try {
        const result = await api.connectMachine(machine.id);
        const session: ActiveSession = {
          machineId: result.machineId,
          ip: result.ip,
          pid: result.pid,
          startedAt: result.startedAt,
        };
        const next = { ...activeSessionsRef.current, [machine.id]: session };
        activeSessionsRef.current = next;
        setActiveSessions(next);
        pushToast('success', '已打开远程桌面', `${result.ip} 的远程桌面窗口正在启动`);
      } catch (e) {
        pushToast('error', '无法打开远程桌面', errText(e));
        if (rethrow) throw e;
      } finally {
        if (mountedRef.current) {
          setConnecting((prev) => {
            const next = { ...prev };
            delete next[machine.id];
            return next;
          });
        }
      }
    },
    [pushToast],
  );

  const handleConnectClick = useCallback(
    (machine: Machine, needsConfirm: boolean) => {
      if (!needsConfirm) {
        void doConnect(machine);
        return;
      }
      const probe = probesRef.current[machine.id];
      const label = fullLabel(machine);
      setConfirmState({
        title: '会话状态未知，仍要连接？',
        tone: 'warning',
        confirmLabel: '仍要连接',
        body: (
          <>
            <p>
              无法确认<strong>{label}</strong>是否空闲{probe?.reason ? `：${probe.reason}` : '。'}
            </p>
            <p className="confirm-warn">继续连接可能会接管或断开他人正在使用的远程桌面会话。</p>
          </>
        ),
        onConfirm: async () => {
          await doConnect(machine, true);
        },
      });
    },
    [doConnect],
  );

  const handleProbe = useCallback(
    (machine: Machine) => {
      if (activeSessionsRef.current[machine.id]) return;
      void probeOne(machine.id);
    },
    [probeOne],
  );

  const handleEdit = useCallback(
    (machine: Machine) => {
      if (activeSessionsRef.current[machine.id]) {
        pushToast('warning', '暂时无法编辑', '本机正在连接该机器，请先关闭远程桌面窗口');
        return;
      }
      setFormModal({ mode: 'edit', machine });
    },
    [pushToast],
  );

  const handleDelete = useCallback(
    (machine: Machine) => {
      if (activeSessionsRef.current[machine.id]) {
        pushToast('warning', '暂时无法删除', '本机正在连接该机器，请先关闭远程桌面窗口');
        return;
      }
      const label = fullLabel(machine);
      setConfirmState({
        title: '删除这台跳板机？',
        tone: 'danger',
        confirmLabel: '删除机器',
        body: (
          <p>
            将从本机删除<strong>{label}</strong>及其加密保存的凭据，此操作不可撤销。
          </p>
        ),
        onConfirm: async () => {
          await api.deleteMachine(machine.id);
          applyMachines(machinesRef.current.filter((m) => m.id !== machine.id));
          setProbes((prev) => {
            const next = { ...prev };
            delete next[machine.id];
            return next;
          });
          pushToast('success', '已删除机器', label);
        },
      });
    },
    [applyMachines, pushToast],
  );

  const handleSaved = useCallback(
    async (machine: Machine) => {
      const existed = machinesRef.current.some((m) => m.id === machine.id);
      setFormModal(null);
      try {
        const list = await api.listMachines();
        applyMachines(list);
        if (existed) {
          setProbes((prev) => {
            const next = { ...prev };
            delete next[machine.id];
            return next;
          });
        }
        pushToast('success', existed ? '机器信息已更新' : '已添加机器', fullLabel(machine));
        void probeOne(machine.id).then(() => {
          if (mountedRef.current) setLastFullCheckAt(Date.now());
        });
      } catch (e) {
        pushToast('error', '刷新机器列表失败', errText(e));
      }
    },
    [applyMachines, probeOne, pushToast],
  );

  const handleImported = useCallback(
    async (result: ImportResult) => {
      setImportOpen(false);
      try {
        const list = await api.listMachines();
        applyMachines(list);
        const parts: string[] = [];
        if (result.updated > 0) parts.push(`更新 ${result.updated} 台`);
        if (result.skippedExisting > 0) parts.push(`跳过已存在 ${result.skippedExisting} 台`);
        if (result.skippedInvalid > 0) parts.push(`忽略无效 ${result.skippedInvalid} 行`);
        if (result.skippedDuplicate > 0) parts.push(`忽略文件内重复 ${result.skippedDuplicate} 行`);
        pushToast('success', `导入完成：新增 ${result.added} 台`, parts.join(' · ') || undefined);
        if (result.affectedIds.length > 0) {
          setProbes((prev) => {
            const next = { ...prev };
            for (const id of result.affectedIds) delete next[id];
            return next;
          });
          void probeMany(result.affectedIds).then(() => {
            if (mountedRef.current) setLastFullCheckAt(Date.now());
          });
        }
      } catch (e) {
        pushToast('error', '导入后刷新列表失败', errText(e));
      }
    },
    [applyMachines, probeMany, pushToast],
  );

  const tabs: { key: StatusFilter; label: string; count: number }[] = [
    { key: 'all', label: '全部', count: counts.total },
    { key: 'idle', label: '空闲', count: counts.idle },
    { key: 'busy', label: '使用中', count: counts.busy },
    { key: 'offline', label: '离线', count: counts.offline },
    { key: 'unknown', label: '待确认', count: counts.unknown },
  ];
  const hasFilter = query.trim().length > 0 || filter !== 'all';

  return (
    <div className="app">
      <TopBar
        onOpenHelp={() => setHelpOpen(true)}
        onOpenAdd={() => setFormModal({ mode: 'add' })}
        onOpenImport={() => setImportOpen(true)}
      />

      <main className="main">
        <div className="page-head">
          <div>
            <div className="eyebrow">MACHINE POOL</div>
            <h1>跳板机池</h1>
            <p className="page-sub">自动检测空闲状态，空闲时一键唤起 Windows 自带远程桌面。</p>
          </div>
          <div className="page-head-actions">
            <span className="auto-pill">
              <span className="auto-dot" aria-hidden="true" />
              每 60 秒自动检测
            </span>
            <button
              type="button"
              className="btn btn-outline"
              onClick={() => void checkAll()}
              disabled={checkingAll || loading || machines.length === 0}
            >
              <RefreshCw size={16} className={checkingAll ? 'spin' : undefined} />
              {checkingAll ? '正在检测…' : '全部检测'}
            </button>
          </div>
        </div>

        {loading ? (
          <div className="state-card">
            <Loader2 size={26} className="spin state-spinner" />
            <div className="state-title">正在加载机器列表…</div>
            <div className="state-desc">从本机加密存储中读取数据</div>
          </div>
        ) : loadError ? (
          <div className="state-card state-error">
            <span className="state-icon">
              <AlertCircle size={24} />
            </span>
            <div className="state-title">无法加载数据</div>
            <div className="state-desc">{loadError}</div>
            <button type="button" className="btn btn-primary" onClick={() => void loadInitial()}>
              <RefreshCw size={16} />
              重试
            </button>
          </div>
        ) : machines.length === 0 ? (
          <EmptyState onImport={() => setImportOpen(true)} onAdd={() => setFormModal({ mode: 'add' })} />
        ) : (
          <>
            <StatsRow counts={counts} />

            <section className="panel" aria-label="跳板机列表">
              <div className="panel-toolbar">
                <div className="filter-tabs" role="tablist" aria-label="按状态筛选">
                  {tabs.map((tab) => (
                    <button
                      key={tab.key}
                      type="button"
                      role="tab"
                      aria-selected={filter === tab.key}
                      className={cx('filter-tab', filter === tab.key && 'active')}
                      onClick={() => setFilter(tab.key)}
                    >
                      {tab.label}
                      <span className="filter-count">{tab.count}</span>
                    </button>
                  ))}
                </div>
                <div className="search-box">
                  <Search size={15} />
                  <input
                    type="text"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    placeholder="搜索 IP、名称、账号或备注"
                    aria-label="搜索机器"
                    spellCheck={false}
                  />
                  {query && (
                    <button
                      type="button"
                      className="search-clear"
                      aria-label="清除搜索"
                      onClick={() => setQuery('')}
                    >
                      <X size={14} />
                    </button>
                  )}
                </div>
              </div>

              <div className="panel-subbar">
                <span>
                  {lastFullCheckAt ? `上次全量检测 ${formatClock(lastFullCheckAt)}` : '尚未完成全量检测'}
                </span>
                <span>{hasFilter ? `筛选出 ${filtered.length} / ${machines.length} 台` : `共 ${machines.length} 台机器`}</span>
              </div>

              {filtered.length > 0 ? (
                <MachineTable
                  machines={filtered}
                  probes={probes}
                  probing={probing}
                  activeSessions={activeSessions}
                  connecting={connecting}
                  onConnect={handleConnectClick}
                  onProbe={handleProbe}
                  onEdit={handleEdit}
                  onDelete={handleDelete}
                />
              ) : (
                <div className="no-results">
                  <div className="no-results-icon">
                    <Search size={22} />
                  </div>
                  <div className="no-results-title">没有符合条件的机器</div>
                  <div className="no-results-desc">换个关键词，或清除筛选条件查看全部机器。</div>
                  <button
                    type="button"
                    className="btn btn-outline btn-sm"
                    onClick={() => {
                      setQuery('');
                      setFilter('all');
                    }}
                  >
                    清除筛选条件
                  </button>
                </div>
              )}
            </section>
          </>
        )}

        <footer className="app-foot">
          <ShieldCheck size={14} />
          <span>密码使用 Windows DPAPI 加密保存在本机 · 远程桌面凭据仅在会话期间写入凭据管理器，会话结束自动清理</span>
        </footer>
      </main>

      {importOpen && <ImportModal onClose={() => setImportOpen(false)} onImported={handleImported} />}
      {formModal && (
        <MachineFormModal
          mode={formModal.mode}
          machine={formModal.mode === 'edit' ? formModal.machine : undefined}
          onClose={() => setFormModal(null)}
          onSaved={handleSaved}
        />
      )}
      {confirmState && <ConfirmModal request={confirmState} onClose={() => setConfirmState(null)} />}
      {helpOpen && <HelpModal onClose={() => setHelpOpen(false)} />}
      <Toasts
        toasts={toasts}
        onDismiss={(id) => setToasts((prev) => prev.filter((toast) => toast.id !== id))}
      />
    </div>
  );
}
