import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open } from '@tauri-apps/plugin-dialog';
import {
  AlertCircle,
  CheckCircle2,
  ClipboardPaste,
  FileText,
  FolderOpen,
  Loader2,
  Lock,
  RotateCw,
  Upload,
  XCircle,
} from 'lucide-react';
import { api, errText } from '../api';
import type { ImportMode, ImportPreview, ImportPreviewRow, ImportResult, RowStatus } from '../types';
import { basename, cx } from '../utils';
import { Modal } from './Modal';

type Source = { kind: 'file'; path: string; name: string } | { kind: 'text' };
type Tab = 'file' | 'text';

interface ImportModalProps {
  onClose: () => void;
  onImported: (result: ImportResult) => void;
}

const SAMPLE_TEXT = `ip,username,password,name,remark
192.0.2.10,Administrator,Example-Pass-01,研发跳板 A,示例数据，请替换
192.0.2.11,Administrator,Example-Pass-02,研发跳板 B,示例数据，请替换
198.51.100.20,Administrator,Example-Pass-03,测试跳板 C,示例数据，请替换`;

const ROW_META: Record<RowStatus, { label: string; tone: string }> = {
  ok: { label: '可导入', tone: 'green' },
  duplicate_existing: { label: '已存在', tone: 'amber' },
  invalid: { label: '无效', tone: 'red' },
  duplicate_in_file: { label: '文件内重复', tone: 'slate' },
};

function PreviewStatus({ row }: { row: ImportPreviewRow }) {
  const meta = ROW_META[row.status];
  return (
    <div className="preview-status">
      <span className={cx('status-pill', `tone-${meta.tone}`)}>
        {row.status === 'ok' ? (
          <CheckCircle2 size={12} />
        ) : row.status === 'invalid' ? (
          <XCircle size={12} />
        ) : (
          <AlertCircle size={12} />
        )}
        {meta.label}
      </span>
      {row.message && <span className="preview-msg">{row.message}</span>}
    </div>
  );
}

export function ImportModal({ onClose, onImported }: ImportModalProps) {
  const [tab, setTab] = useState<Tab>('file');
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [source, setSource] = useState<Source | null>(null);
  const [pasteText, setPasteText] = useState('');
  const [mode, setMode] = useState<ImportMode>('skip');
  const [busy, setBusy] = useState<'pick' | 'parse' | 'commit' | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);

  const busyRef = useRef(busy);
  useEffect(() => {
    busyRef.current = busy;
  }, [busy]);

  const loadFile = useCallback(async (path: string) => {
    setBusy('parse');
    setError(null);
    try {
      const result = await api.previewImportFile(path);
      setPreview(result);
      setSource({ kind: 'file', path, name: basename(path) });
      setMode('skip');
      setTab('file');
    } catch (e) {
      setPreview(null);
      setSource(null);
      setError(errText(e));
    } finally {
      setBusy(null);
    }
  }, []);

  const loadFileRef = useRef(loadFile);
  useEffect(() => {
    loadFileRef.current = loadFile;
  }, [loadFile]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (disposed) return;
        const payload = event.payload;
        if (payload.type === 'drop') {
          setDragOver(false);
          const path = payload.paths?.[0];
          if (path && busyRef.current !== 'commit') {
            void loadFileRef.current(path);
          }
        } else if (payload.type === 'enter' || payload.type === 'over') {
          setDragOver(true);
        } else if (payload.type === 'leave') {
          setDragOver(false);
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // Drag & drop events are a convenience; the file picker remains available.
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const pickFile = async () => {
    if (busy) return;
    setError(null);
    try {
      setBusy('pick');
      const selected = await open({
        multiple: false,
        directory: false,
        title: '选择机器列表文件',
        filters: [{ name: '机器列表', extensions: ['csv', 'tsv', 'txt', 'json'] }],
      });
      if (typeof selected === 'string') {
        setBusy(null);
        await loadFile(selected);
      } else {
        setBusy(null);
      }
    } catch (e) {
      setBusy(null);
      setError(errText(e));
    }
  };

  const parsePaste = async () => {
    if (!pasteText.trim()) {
      setError('请先粘贴机器列表内容');
      return;
    }
    setBusy('parse');
    setError(null);
    try {
      const result = await api.previewImportText(pasteText);
      setPreview(result);
      setSource({ kind: 'text' });
      setMode('skip');
    } catch (e) {
      setPreview(null);
      setSource(null);
      setError(errText(e));
    } finally {
      setBusy(null);
    }
  };

  const switchTab = (next: Tab) => {
    if (busy === 'commit') return;
    setTab(next);
    setPreview(null);
    setSource(null);
    setError(null);
  };

  const resetPreview = () => {
    setPreview(null);
    setSource(null);
    setError(null);
  };

  const importCount = preview
    ? mode === 'skip'
      ? preview.newCount
      : preview.newCount + preview.existingCount
    : 0;

  const commit = async () => {
    if (!preview || !source || importCount === 0 || busy) return;
    setBusy('commit');
    setError(null);
    try {
      const result =
        source.kind === 'file'
          ? await api.commitImportFile(source.path, mode)
          : await api.commitImportText(pasteText, mode);
      onImported(result);
    } catch (e) {
      setError(errText(e));
      setBusy(null);
    }
  };

  const busyLabel = busy === 'parse' ? '正在解析…' : busy === 'pick' ? '正在打开…' : '正在导入…';
  const footer = preview && source ? (
    <>
      <button type="button" className="btn btn-ghost modal-left-btn" onClick={resetPreview} disabled={busy === 'commit'}>
        <RotateCw size={15} />
        重新选择
      </button>
      <button type="button" className="btn btn-outline" onClick={onClose} disabled={busy === 'commit'}>
        取消
      </button>
      <button
        type="button"
        className="btn btn-primary"
        onClick={commit}
        disabled={importCount === 0 || busy !== null}
      >
        {busy === 'commit' ? <Loader2 size={16} className="spin" /> : <Upload size={16} />}
        {busy === 'commit' ? '正在导入…' : `导入 ${importCount} 台机器`}
      </button>
    </>
  ) : (
    <>
      <button type="button" className="btn btn-outline" onClick={onClose} disabled={busy === 'commit'}>
        取消
      </button>
    </>
  );

  return (
    <Modal
      title="导入机器列表"
      subtitle="支持 CSV、TSV、JSON 与 TXT；导入前会先校验并预览，密码不会回显。"
      size="xl"
      onClose={onClose}
      closeDisabled={busy === 'commit'}
      footer={footer}
    >
      {!preview && (
        <>
          <div className="import-tabs" role="tablist" aria-label="导入方式">
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'file'}
              className={cx('import-tab', tab === 'file' && 'active')}
              onClick={() => switchTab('file')}
            >
              <FileText size={15} />
              选择文件
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === 'text'}
              className={cx('import-tab', tab === 'text' && 'active')}
              onClick={() => switchTab('text')}
            >
              <ClipboardPaste size={15} />
              粘贴文本
            </button>
          </div>

          {tab === 'file' ? (
            <div className={cx('dropzone', dragOver && 'dragover')}>
              <span className="dropzone-icon">
                {busy === 'parse' ? <Loader2 size={26} className="spin" /> : <Upload size={26} />}
              </span>
              <div className="dropzone-title">
                {busy === 'parse'
                  ? '正在解析文件…'
                  : dragOver
                    ? '松开鼠标，解析这个文件'
                    : '拖拽机器列表文件到此处'}
              </div>
              <div className="dropzone-hint">支持 .csv / .tsv / .json / .txt，UTF-8 或 GBK 编码</div>
              <button
                type="button"
                className="btn btn-outline"
                onClick={pickFile}
                disabled={busy !== null}
              >
                {busy === 'pick' ? <Loader2 size={16} className="spin" /> : <FolderOpen size={16} />}
                选择文件
              </button>
            </div>
          ) : (
            <div className="paste-box">
              <textarea
                className="paste-area"
                value={pasteText}
                onChange={(event) => setPasteText(event.target.value)}
                placeholder={SAMPLE_TEXT}
                spellCheck={false}
                aria-label="粘贴机器列表内容"
                disabled={busy === 'parse'}
              />
              <div className="paste-actions">
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => setPasteText(SAMPLE_TEXT)}
                  disabled={busy === 'parse'}
                >
                  填入示例数据
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={parsePaste}
                  disabled={busy === 'parse' || !pasteText.trim()}
                >
                  {busy === 'parse' ? <Loader2 size={15} className="spin" /> : <FileText size={15} />}
                  {busy === 'parse' ? '正在解析…' : '解析并预览'}
                </button>
              </div>
            </div>
          )}

          {error && (
            <div className="form-error" role="alert">
              <AlertCircle size={15} />
              <span>{error}</span>
            </div>
          )}

          <div className="format-guide">
            <div className="format-guide-title">支持的格式</div>
            <div className="format-grid">
              <div className="format-item">
                <div className="format-label">CSV / TSV（带表头，列顺序不限）</div>
                <code>ip,username,password,name,remark</code>
                <p>支持中文表头（IP地址、用户名、密码、名称、备注）；无表头时按 IP、用户名、密码、名称、备注 顺序解析。</p>
              </div>
              <div className="format-item">
                <div className="format-label">TXT（空白分隔，每行一台）</div>
                <code>192.0.2.10 Administrator Example-Pass-01 研发跳板A</code>
                <p>以 # 开头的行会被忽略；密码含空格时请改用 CSV 或 JSON 格式。</p>
              </div>
              <div className="format-item">
                <div className="format-label">JSON（对象数组或 machines 字段）</div>
                <code>{'[{"ip":"192.0.2.10","username":"Administrator","password":"Example-Pass-01"}]'}</code>
                <p>字段别名可用 host / user / pass；域账号请写 DOMAIN\用户名 或 用户名@域。</p>
              </div>
            </div>
          </div>
        </>
      )}

      {preview && source && (
        <>
          <div className="preview-source">
            <span className="source-chip">
              <FileText size={14} />
              {source.kind === 'file' ? source.name : '粘贴的文本'}
            </span>
            <span className="preview-summary">
              <span className="sum-chip format-chip">{preview.format}</span>
              <span className="sum-chip">
                共 <b>{preview.total}</b> 条
              </span>
              <span className="sum-chip tone-green">
                可导入 <b>{preview.valid}</b>
              </span>
              <span className="sum-chip">
                新增 <b>{preview.newCount}</b>
              </span>
              {preview.existingCount > 0 && (
                <span className="sum-chip tone-amber">
                  已存在 <b>{preview.existingCount}</b>
                </span>
              )}
              {preview.invalid > 0 && (
                <span className="sum-chip tone-red">
                  无效 <b>{preview.invalid}</b>
                </span>
              )}
              {preview.duplicateInFileCount > 0 && (
                <span className="sum-chip tone-slate">
                  文件内重复 <b>{preview.duplicateInFileCount}</b>
                </span>
              )}
            </span>
          </div>

          {preview.existingCount > 0 && (
            <div className="mode-box">
              <div className="mode-title">
                文件中有 {preview.existingCount} 台机器与现有 IP 重复，导入时如何处理？
              </div>
              <div className="mode-options">
                <label className={cx('mode-option', mode === 'skip' && 'selected')}>
                  <input
                    type="radio"
                    name="import-mode"
                    checked={mode === 'skip'}
                    onChange={() => setMode('skip')}
                  />
                  <span>
                    <span className="mode-name">
                      跳过已存在的机器 <span className="mode-rec">推荐</span>
                    </span>
                    <span className="mode-desc">只新增不存在的 IP，保留原有账号与密码</span>
                  </span>
                </label>
                <label className={cx('mode-option', mode === 'overwrite' && 'selected')}>
                  <input
                    type="radio"
                    name="import-mode"
                    checked={mode === 'overwrite'}
                    onChange={() => setMode('overwrite')}
                  />
                  <span>
                    <span className="mode-name">覆盖已存在的机器</span>
                    <span className="mode-desc">用文件中的账号、密码与名称更新已有记录</span>
                  </span>
                </label>
              </div>
            </div>
          )}

          <div className="preview-table-wrap">
            <table className="preview-table">
              <thead>
                <tr>
                  <th style={{ width: 42 }}>#</th>
                  <th style={{ width: 132 }}>IP 地址</th>
                  <th style={{ width: 130 }}>用户名</th>
                  <th style={{ width: 76 }}>密码</th>
                  <th style={{ width: 150 }}>名称 / 备注</th>
                  <th>校验结果</th>
                </tr>
              </thead>
              <tbody>
                {preview.rows.map((row) => (
                  <tr key={row.index} className={cx(row.status === 'invalid' && 'row-invalid')}>
                    <td className="preview-index">{row.index}</td>
                    <td>
                      <span className={cx('mono', row.status === 'invalid' && 'text-red')}>
                        {row.ip || '—'}
                      </span>
                    </td>
                    <td title={row.username}>{row.username || <span className="muted-soft">—</span>}</td>
                    <td>
                      {row.hasPassword ? (
                        <span className="preview-pass">
                          <Lock size={12} />
                          已填写
                        </span>
                      ) : (
                        <span className="text-red">未填写</span>
                      )}
                    </td>
                    <td title={[row.name, row.remark].filter(Boolean).join(' · ')}>
                      {row.name || row.remark ? (
                        <>
                          {row.name && <span>{row.name}</span>}
                          {row.name && row.remark && <span className="dot-sep">·</span>}
                          {row.remark && <span className="muted-soft">{row.remark}</span>}
                        </>
                      ) : (
                        <span className="muted-soft">—</span>
                      )}
                    </td>
                    <td>
                      <PreviewStatus row={row} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {error && (
            <div className="form-error" role="alert">
              <AlertCircle size={15} />
              <span>{error}</span>
            </div>
          )}

          {importCount === 0 && (
            <div className="preview-empty-note">
              没有可导入的新记录。{preview.existingCount > 0 ? '可将重复处理方式切换为“覆盖已存在的机器”。' : '请检查文件内容后重新选择。'}
            </div>
          )}
          {busy === 'commit' && <div className="sr-only">{busyLabel}</div>}
        </>
      )}
    </Modal>
  );
}
